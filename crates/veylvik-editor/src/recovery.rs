//! One active and one latest pending recovery write, independent of file dialogs.
use crate::project::Project;
use eframe::egui;
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use veylvik_document::{Composition, NodeId};
use veylvik_io::recovery::{Entry, Store};
enum Action {
    /// The work, the folder relative paths are taken from, and its project file.
    Save(Box<Composition>, PathBuf, Option<PathBuf>),
    Clear,
}
#[derive(Default)]
struct State {
    pending: Option<Action>,
    stop: bool,
    completed: Option<Result<(), String>>,
}
struct Worker {
    shared: Arc<(Mutex<State>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}
impl Worker {
    fn new(
        store: Store,
        id: NodeId,
        mut origin: Option<NodeId>,
        ctx: egui::Context,
    ) -> std::io::Result<Self> {
        let lease = store.claim(id)?;
        let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let state = shared.clone();
        let thread = std::thread::Builder::new()
            .name("veylvik-recovery".into())
            .spawn(move || {
                let _lease = lease;
                loop {
                    let action = {
                        let (lock, wake) = &*state;
                        let mut state = lock.lock().unwrap();
                        while state.pending.is_none() && !state.stop {
                            state = wake.wait(state).unwrap();
                        }
                        match state.pending.take() {
                            Some(action) => action,
                            None => break,
                        }
                    };
                    let result = match action {
                        Action::Save(document, base, file) => {
                            store
                                .write_from(id, &document, &base, file.as_deref())
                                .and_then(|()| {
                                    // Restored work now has a copy of its own, holding all the
                                    // one it came from held: that one is let go, so a crash
                                    // after a restore does not list the same work twice.
                                    match origin.take() {
                                        Some(old) if store.available(old)? => store.remove(old),
                                        _ => Ok(()),
                                    }
                                })
                        }
                        Action::Clear => store.remove(id).and_then(|()| {
                            if let Some(origin) = origin {
                                if store.available(origin)? {
                                    store.remove(origin)
                                } else {
                                    Ok(())
                                }
                            } else {
                                Ok(())
                            }
                        }),
                    };
                    state.0.lock().unwrap().completed =
                        Some(result.map_err(|error| error.to_string()));
                    ctx.request_repaint();
                }
            })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }
    fn submit(&self, action: Action) {
        let mut state = self.shared.0.lock().unwrap();
        if !state.stop {
            state.pending = Some(action);
            self.shared.1.notify_one();
        }
    }
    fn take_result(&self) -> Option<Result<(), String>> {
        self.shared.0.lock().unwrap().completed.take()
    }
    fn finish(&mut self, clean: bool) {
        if self.thread.is_none() {
            return;
        }
        {
            let mut state = self.shared.0.lock().unwrap();
            if clean {
                state.pending = Some(Action::Clear);
            }
            state.stop = true;
            self.shared.1.notify_one();
        }
        if self.thread.take().unwrap().join().is_err() {
            self.shared.0.lock().unwrap().completed = Some(Err("recovery worker failed".into()));
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.finish(false);
    }
}
pub struct Recovery {
    pub enabled: bool,
    pub interval: Duration,
    pub store: Store,
    pub open: bool,
    entries: Vec<Entry>,
    worker: Option<Worker>,
    id: NodeId,
    origin: Option<NodeId>,
    clean: bool,
    confirm_discard_all: bool,
    last_revision: Option<u64>,
    last_request: Instant,
    error: Option<String>,
}
impl Recovery {
    pub fn new(store: Store, project: &Project, ctx: egui::Context) -> Self {
        let (worker, failure) =
            match Worker::new(store.clone(), project.session, project.recovery_origin, ctx) {
                Ok(worker) => (Some(worker), None),
                Err(error) => (
                    None,
                    Some(format!(
                        "Recovery is unavailable: {error}. You can still save projects normally."
                    )),
                ),
            };
        let (entries, error) = match store.list() {
            Ok(entries) => (entries, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };
        let error = failure.or(error);
        // Opens by itself for copies it has not offered before: once offered, a copy
        // waits under File > Recover unsaved work instead of covering every start.
        let offered = offered(&store);
        let others: Vec<NodeId> = entries
            .iter()
            .map(|entry| entry.id)
            .filter(|id| *id != project.session && Some(*id) != project.recovery_origin)
            .collect();
        let new = others.iter().any(|id| !offered.contains(id));
        if new {
            remember_offered(&store, &others);
        }
        Self {
            enabled: true,
            interval: Duration::from_secs(10),
            store,
            open: new || error.is_some(),
            entries,
            worker,
            id: project.session,
            origin: project.recovery_origin,
            clean: true,
            confirm_discard_all: false,
            last_revision: None,
            last_request: Instant::now(),
            error,
        }
    }
    pub fn tick(&mut self, project: &Project) -> Option<String> {
        let worker = self.worker.as_ref()?;
        match worker.take_result() {
            Some(Err(error)) => {
                self.error = Some(error.clone());
                self.last_revision = None;
                self.last_request = Instant::now();
                return Some(format!("Recovery copy could not be updated: {error}"));
            }
            Some(Ok(())) => self.error = None,
            None => {}
        }
        if !project.dirty() {
            if !self.clean {
                worker.submit(Action::Clear);
            }
            self.clean = true;
            self.last_revision = None;
        } else {
            self.clean = false;
            if self.enabled
                && self.last_revision != Some(project.document.revision())
                && self.last_request.elapsed() >= self.interval
            {
                worker.submit(Action::Save(
                    Box::new(project.document.snapshot().clone()),
                    project.base.clone(),
                    project.path.clone(),
                ));
                self.last_revision = Some(project.document.revision());
                self.last_request = Instant::now();
            }
        }
        None
    }
    pub fn refresh(&mut self) {
        match self.store.list() {
            Ok(entries) => self.entries = entries,
            Err(error) => self.error = Some(error.to_string()),
        }
    }
    pub fn finish(&mut self, clean: bool) {
        if let Some(worker) = &mut self.worker {
            worker.finish(clean);
        }
    }
    fn discard_entries(&mut self, ids: &[NodeId]) {
        self.error = None;
        for &id in ids {
            if id == self.id || Some(id) == self.origin {
                continue;
            }
            if let Err(error) = self.store.discard(id) {
                self.error = Some(format!("Could not discard recovery copy: {error}"));
            }
        }
        self.confirm_discard_all = false;
        self.refresh();
        if self
            .entries
            .iter()
            .all(|entry| entry.id == self.id || Some(entry.id) == self.origin)
            && self.error.is_none()
        {
            self.open = false;
        }
    }
    pub fn show(&mut self, ctx: &egui::Context, enabled: bool) -> Option<NodeId> {
        let mut restore = None;
        let mut discard = Vec::new();
        if self.open {
            egui::Window::new("Recover unsaved work").open(&mut self.open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.label("Restore an unsaved composition or discard copies you no longer need.");
                ui.weak("Discarding recovery copies does not delete saved projects.");
                if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                let entries: Vec<_> = self.entries.iter().filter(|entry| entry.id != self.id && Some(entry.id) != self.origin).collect();
                for entry in &entries {
                    ui.push_id(entry.id, |ui| {
                        ui.horizontal(|ui| {
                            let age = entry.modified.elapsed().unwrap_or_default().as_secs() / 60;
                            // Named after its project; work never saved is "Unsaved composition".
                            let name = entry.origin.as_deref().and_then(|p| p.file_stem()).map_or_else(|| "Unsaved composition".to_owned(), |n| n.to_string_lossy().into_owned());
                            ui.label(format!("{name} · {age} min ago")).on_hover_text(entry.origin.as_ref().map_or_else(|| format!("Recovery copy {}", entry.id), |p| format!("{}\nRestored, saving writes it back there", p.display())));
                            if ui.add_enabled(enabled, egui::Button::new("Restore")).clicked() { restore = Some(entry.id); }
                            if ui.add_enabled(enabled, egui::Button::new("Discard")).on_hover_text("Delete this unsaved recovery copy; keep saved project files").clicked() { discard.push(entry.id); }
                        });
                    });
                }
                if entries.is_empty() { ui.label("No previous recovery copies."); }
                if entries.len() > 1 {
                    ui.separator();
                    if self.confirm_discard_all {
                        ui.label(format!("Discard all {} listed recovery copies?", entries.len()));
                        ui.horizontal(|ui| {
                            if ui.button("Keep copies").clicked() { self.confirm_discard_all = false; }
                            if ui.add_enabled(enabled, egui::Button::new("Discard all copies")).clicked() { discard.extend(entries.iter().map(|entry| entry.id)); }
                        });
                    } else if ui.add_enabled(enabled, egui::Button::new("Discard all…")).clicked() { self.confirm_discard_all = true; }
                }
            });
        } else {
            self.confirm_discard_all = false;
        }
        if !discard.is_empty() {
            self.discard_entries(&discard);
        }
        restore
    }
}
/// The file naming the copies already offered at a start.
fn offered_file(store: &Store) -> PathBuf {
    store.directory().join("offered.txt")
}
fn offered(store: &Store) -> std::collections::BTreeSet<NodeId> {
    std::fs::read_to_string(offered_file(store))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect()
}
fn remember_offered(store: &Store, ids: &[NodeId]) {
    let text: String = ids.iter().map(|id| format!("{id}\n")).collect();
    let _ = std::fs::write(offered_file(store), text);
}
pub fn default_store() -> Result<Store, String> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".local/state"))
                .filter(|path| path.is_absolute())
        })
        .ok_or("Cannot locate local state directory for recovery")?;
    Ok(Store::new(base.join("veylvik/recovery")))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discarding_listed_copies_prevents_next_launch_prompt() {
        let root =
            std::env::temp_dir().join(format!("veylvik-discard-dialog-{}", NodeId::new_v4()));
        let store = Store::new(root.clone());
        let ids = [NodeId::new_v4(), NodeId::new_v4()];
        for id in ids {
            store.write(id, &veylvik_document::demo(), &root).unwrap();
        }
        let project = Project::open(None).unwrap();
        let mut recovery = Recovery::new(store.clone(), &project, egui::Context::default());
        assert!(recovery.open);
        recovery.discard_entries(&ids[..1]);
        assert_eq!(recovery.entries.len(), 1);
        assert!(recovery.open);
        recovery.discard_entries(&ids[1..]);
        assert!(recovery.entries.is_empty());
        assert!(!recovery.open);
        recovery.finish(true);
        drop(recovery);
        let mut next = Recovery::new(store, &project, egui::Context::default());
        assert!(!next.open);
        next.finish(true);
        drop(next);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copies_offered_once_do_not_open_the_window_again() {
        let root =
            std::env::temp_dir().join(format!("veylvik-recovery-offered-{}", NodeId::new_v4()));
        let store = Store::new(root.clone());
        store
            .write(NodeId::new_v4(), &veylvik_document::demo(), &root)
            .unwrap();
        let project = Project::open(None).unwrap();
        let first = Recovery::new(store.clone(), &project, egui::Context::default());
        assert!(first.open);
        drop(first);
        let project = Project::open(None).unwrap();
        let again = Recovery::new(store.clone(), &project, egui::Context::default());
        assert!(!again.open, "an offered copy opened the window again");
        // A new copy opens it again.
        drop(again);
        store
            .write(NodeId::new_v4(), &veylvik_document::demo(), &root)
            .unwrap();
        let project = Project::open(None).unwrap();
        assert!(Recovery::new(store.clone(), &project, egui::Context::default()).open);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn restored_work_keeps_one_copy_once_it_has_its_own() {
        let root =
            std::env::temp_dir().join(format!("veylvik-recovery-restored-{}", NodeId::new_v4()));
        let store = Store::new(root.clone());
        let (crashed, restored) = (NodeId::new_v4(), NodeId::new_v4());
        store
            .write(crashed, &veylvik_document::demo(), &root)
            .unwrap();
        let mut worker = Worker::new(
            store.clone(),
            restored,
            Some(crashed),
            egui::Context::default(),
        )
        .unwrap();
        worker.submit(Action::Save(
            Box::new(veylvik_document::demo()),
            root.clone(),
            None,
        ));
        worker.finish(false);
        let left: Vec<_> = store.list().unwrap().iter().map(|e| e.id).collect();
        assert_eq!(left, vec![restored]);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unavailable_recovery_storage_does_not_prevent_project_editing() {
        let blocked =
            std::env::temp_dir().join(format!("veylvik-recovery-blocked-{}", NodeId::new_v4()));
        std::fs::write(&blocked, b"not a directory").unwrap();
        let mut project = Project::open(None).unwrap();
        let mut recovery = Recovery::new(
            Store::new(blocked.join("recovery")),
            &project,
            egui::Context::default(),
        );
        assert!(recovery.worker.is_none());
        assert!(recovery.open && recovery.error.is_some());
        project
            .apply(&[veylvik_document::Command::Resize {
                width: 100,
                height: 80,
            }])
            .unwrap();
        assert!(recovery.tick(&project).is_none());
        assert_eq!(project.document.snapshot().width, 100);
        std::fs::remove_file(blocked).unwrap();
    }
    #[test]
    fn recovery_worker_flushes_latest_snapshot_and_cleans_only_when_requested() {
        let root =
            std::env::temp_dir().join(format!("veylvik-recovery-worker-{}", NodeId::new_v4()));
        let store = Store::new(root.clone());
        let id = NodeId::new_v4();
        let doc = veylvik_document::demo();
        let mut worker = Worker::new(store.clone(), id, None, egui::Context::default()).unwrap();
        for width in [10, 20, 30] {
            let mut copy = doc.clone();
            copy.width = width;
            worker.submit(Action::Save(Box::new(copy), root.clone(), None));
        }
        worker.finish(false);
        assert_eq!(store.read(id).unwrap().width, 30);
        let second = NodeId::new_v4();
        let mut worker =
            Worker::new(store.clone(), second, Some(id), egui::Context::default()).unwrap();
        worker.submit(Action::Save(Box::new(doc), root.clone(), None));
        worker.finish(true);
        assert!(store.list().unwrap().is_empty());
        let active = store.claim(id).unwrap();
        store.write(id, &veylvik_document::demo(), &root).unwrap();
        let mut worker = Worker::new(
            store.clone(),
            NodeId::new_v4(),
            Some(id),
            egui::Context::default(),
        )
        .unwrap();
        worker.finish(true);
        drop(active);
        assert!(
            store.read(id).is_ok(),
            "cleanup must not consume a running editor's copy"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
