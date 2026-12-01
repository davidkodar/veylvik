//! After a GPU failure Studio goes on instead of staying "renderer unavailable". On a device that still takes work it makes a new renderer (at most three times a minute, so a fault that keeps coming back is told, not looped). A lost device is the window's too and cannot be made again inside the process, so a Studio with a window of its own keeps the unsaved work as a recovery copy and starts again with it, at the same frame. A host's renderer and device are the host's to replace.
use crate::{Studio, project::Project};
use eframe::egui;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use veylvik_document::NodeId;
use veylvik_preview::GpuPreviewScheduler;
use veylvik_render::Renderer;

/// Set by the device's lost callback (standalone Studio only): the card was lost even
/// if no render has failed yet.
static LOST: AtomicBool = AtomicBool::new(false);
/// What a Studio started again after a lost device is to take up.
static RESUME: OnceLock<Resume> = OnceLock::new();
/// New renderers made within a minute before Studio stops making more.
const RENEWALS_A_MINUTE: usize = 3;

#[derive(Debug, Clone)]
pub(crate) struct Resume {
    /// The unsaved work's recovery copy, when there was unsaved work.
    pub recovery: Option<NodeId>,
    pub path: Option<PathBuf>,
    pub frame: i64,
}
/// Tells Studio when the device it was given is lost (it then starts again).
pub(crate) fn watch_device(device: &wgpu::Device) {
    device.set_device_lost_callback(|reason, _| {
        if reason != wgpu::DeviceLostReason::Destroyed {
            LOST.store(true, Ordering::SeqCst);
        }
    });
}
/// Kept from the command line of a Studio started again; taken once at creation.
pub(crate) fn set_resume(resume: Resume) {
    let _ = RESUME.set(resume);
}
pub(crate) fn resume() -> Option<Resume> {
    RESUME.get().cloned()
}
/// A renderer of the editor's own on `device`, with the preferences' memory budget and,
/// in a window of its own, the compiled programs kept between runs.
pub(crate) fn own_renderer(
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: wgpu::AdapterInfo,
    preferences: &crate::preferences::Values,
    own_window: bool,
) -> Result<Arc<Renderer>, Box<dyn std::error::Error>> {
    let limits = veylvik_io::runtime::RenderLimits::from_env_with_default(
        (!preferences.gpu_budget_auto).then_some(preferences.gpu_budget_mib),
    )?;
    let mut renderer = Renderer::from_device(device, queue, adapter)?;
    limits.apply(&mut renderer);
    if own_window && let Some(folder) = veylvik_render::default_pipeline_folder() {
        let _ = renderer.use_pipeline_cache(&folder);
    }
    Ok(Arc::new(renderer))
}
/// Gives a renderer the 3D engine and the OpenFX host the editor's projects may use.
pub(crate) fn equip(renderer: &Arc<Renderer>) {
    renderer.ensure_scene_renderer(|| {
        Arc::new(veylvik_render3d::Engine::with_cache(
            renderer.device(),
            renderer.pipeline_cache().as_ref(),
        ))
    });
    renderer.ensure_effect_host(|| Arc::new(veylvik_io::ofx::Runner::new()));
}

#[derive(Default)]
pub(crate) struct Renewals {
    /// The renderer is the editor's own (not the host's), so the editor may replace it.
    pub own: bool,
    made: VecDeque<Instant>,
    /// Told the artist it cannot go on; nothing more is tried this session.
    stopped: bool,
}
impl Renewals {
    pub(crate) fn new(own: bool) -> Self {
        Self {
            own,
            ..Default::default()
        }
    }
    /// Whether another renderer may be made now; counts it if so.
    fn allow(&mut self, now: Instant) -> bool {
        while self
            .made
            .front()
            .is_some_and(|at| now.duration_since(*at) > Duration::from_secs(60))
        {
            self.made.pop_front();
        }
        if self.made.len() >= RENEWALS_A_MINUTE {
            return false;
        }
        self.made.push_back(now);
        true
    }
}

impl Studio {
    /// Once a frame: goes on after the renderer gave up or the device was lost.
    pub(crate) fn renderer_tick(&mut self, ctx: &egui::Context) {
        let lost = LOST.load(Ordering::SeqCst);
        if self.renewals.stopped || (!lost && !self.renderer.device_failed()) {
            return;
        }
        // The first failure, when a render failed; the driver alone may have told.
        let why = self
            .renderer
            .failure()
            .unwrap_or_else(|| "told by the graphics driver".into());
        self.transport.pause();
        if !self.renewals.own {
            self.renewals.stopped = true;
            self.fail(format!(
                "The graphics card failed ({why}). The program Veylvik runs in has to start \
                 its renderer again"
            ));
            return;
        }
        if !lost && self.renderer.device_works() {
            if !self.renewals.allow(Instant::now()) {
                self.renewals.stopped = true;
                self.fail(format!(
                    "The graphics card failed again ({why}): {RENEWALS_A_MINUTE} times in a \
                     minute. Save your work and start Veylvik again"
                ));
                return;
            }
            match self.renew_renderer(ctx) {
                Ok(()) => self.tell(format!(
                    "The graphics card gave up a render ({why}). Veylvik made a new renderer \
                     and goes on"
                )),
                Err(e) => {
                    self.renewals.stopped = true;
                    self.fail(format!(
                        "The graphics card failed ({why}) and a new renderer could not be \
                         made: {e}. Save your work and start Veylvik again"
                    ));
                }
            }
            return;
        }
        self.renewals.stopped = true;
        if self.capabilities.own_window {
            // The window draws with the same device: nothing more can be shown.
            let error = self.start_again(&why);
            eprintln!("Veylvik: the graphics card was lost ({why}); {error}");
            std::process::exit(1);
        }
        self.fail(format!(
            "The graphics card was lost ({why}). The program Veylvik runs in has to start again"
        ));
    }
    /// A new renderer and preview worker on the same device, in place of ones that gave up.
    fn renew_renderer(&mut self, ctx: &egui::Context) -> Result<(), Box<dyn std::error::Error>> {
        let old = &self.renderer;
        let renderer = own_renderer(
            old.device().clone(),
            old.queue().clone(),
            old.adapter_info().clone(),
            &self.preferences.values,
            self.capabilities.own_window,
        )?;
        equip(&renderer);
        let context = ctx.clone();
        let scheduler = GpuPreviewScheduler::with_renderer(renderer.clone(), move || {
            context.request_repaint()
        })?;
        self.scheduler = Some(scheduler);
        self.renderer = renderer;
        self.configure_playback();
        self.request_preview();
        Ok(())
    }
    /// Keeps the unsaved work (the draft too) and starts a new Studio that waits for this
    /// one to end and takes it up. Returns what went wrong; on success this never returns,
    /// the caller ends the process.
    fn start_again(&mut self, why: &str) -> String {
        let recovery = match self.keep_for_restart() {
            Ok(id) => id,
            Err(e) => return format!("the unsaved work could not be kept: {e}"),
        };
        let resume = Resume {
            recovery,
            path: self.project.path.clone(),
            frame: self.project.frame,
        };
        match spawn_again(&resume) {
            Ok(()) => {
                eprintln!("Veylvik: the graphics card was lost ({why}); starting again");
                std::process::exit(0);
            }
            Err(e) => match recovery {
                Some(_) => format!(
                    "Veylvik could not start again ({e}); the unsaved work is kept: start \
                     Veylvik and open Recover unsaved work"
                ),
                None => format!("Veylvik could not start again ({e})"),
            },
        }
    }
    /// Writes this session's recovery copy now, the draft included; `None` when nothing
    /// is unsaved.
    fn keep_for_restart(&mut self) -> Result<Option<NodeId>, String> {
        let commands = self.draft_commands();
        if !self.project.dirty() && commands.is_empty() {
            return Ok(None);
        }
        let revision = self.project.document.revision();
        let composition = if commands.is_empty() {
            self.project.document.snapshot().clone()
        } else {
            self.project
                .document
                .prepare(revision, &commands)
                .unwrap_or_else(|_| self.project.document.snapshot().clone())
        };
        let id = self.project.session;
        self.recovery
            .store
            .write_from(
                id,
                &composition,
                &self.project.base,
                self.project.path.as_deref(),
            )
            .map_err(|e| e.to_string())?;
        // Keep the copy when this process ends.
        self.recovery.finish(false);
        Ok(Some(id))
    }
}

/// The program that is running, even when the package was updated under it.
fn this_program() -> std::io::Result<PathBuf> {
    let path = std::env::current_exe()?;
    if path.exists() {
        return Ok(path);
    }
    let text = path.to_string_lossy();
    match text.strip_suffix(" (deleted)") {
        Some(original) if std::path::Path::new(original).exists() => Ok(original.into()),
        _ => Err(std::io::Error::other("the Veylvik program is gone")),
    }
}
/// Starts Studio again with this process's live-control choice and what to take up.
fn spawn_again(resume: &Resume) -> std::io::Result<()> {
    let mut command = std::process::Command::new(this_program()?);
    let original: Vec<_> = std::env::args_os().skip(1).collect();
    let mut index = 0;
    while index < original.len() {
        if original[index] == "--control-dir" && index + 1 < original.len() {
            command.arg(&original[index]).arg(&original[index + 1]);
            index += 2;
        } else {
            if original[index] == "--no-control" {
                command.arg(&original[index]);
            }
            index += 1;
        }
    }
    command
        .arg("--wait-for")
        .arg(std::process::id().to_string())
        .arg("--at-frame")
        .arg(resume.frame.to_string());
    if let Some(id) = resume.recovery {
        command.arg("--recover").arg(id.to_string());
    }
    if let Some(path) = &resume.path {
        command.arg(path);
    }
    command.spawn().map(|_| ())
}
/// Waits (up to fifteen seconds) for the Studio that started this one to end, so its
/// recovery copy and live-control socket are free.
pub(crate) fn wait_for(pid: u32) {
    let gone = PathBuf::from(format!("/proc/{pid}"));
    let until = Instant::now() + Duration::from_secs(15);
    while gone.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// The project a Studio started again takes up, and what to tell the artist.
pub(crate) fn resumed(resume: &Resume) -> Result<(Project, String), String> {
    let mut project = match resume.recovery {
        Some(id) => {
            let store = crate::recovery::default_store()?;
            Project::resumed(&store, id, resume.path.as_deref()).map_err(|e| e.to_string())?
        }
        None => Project::open(resume.path.as_deref()).map_err(|e| e.to_string())?,
    };
    let last = i64::from(project.document.snapshot().frame_count.max(1)) - 1;
    project.frame = resume.frame.clamp(0, last);
    let told = if resume.recovery.is_some() {
        "Veylvik started again after the graphics card was lost; your unsaved work is back"
    } else {
        "Veylvik started again after the graphics card was lost"
    };
    Ok((project, told.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_fault_that_keeps_coming_back_stops_new_renderers() {
        let mut renewals = Renewals::new(true);
        let start = Instant::now();
        for second in 0..3 {
            assert!(renewals.allow(start + Duration::from_secs(second)));
        }
        assert!(!renewals.allow(start + Duration::from_secs(10)));
        // A minute after the first, one more may be made.
        assert!(renewals.allow(start + Duration::from_secs(61)));
    }
}
