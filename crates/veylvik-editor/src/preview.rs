//! The viewer keeps its last picture while a newer request is pending or has failed.
//! Only the pending ticket can replace it. A direct tracking picture supersedes any job.
use crate::{Studio, viewer, viewer_source, viewport3d};
use std::time::{Duration, Instant};
use veylvik_document::Time;
use veylvik_preview::PreviewTicket;
use veylvik_render::RenderRequest;

const RETRY_DELAY: Duration = Duration::from_secs(3);

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Pending(PreviewTicket, Instant),
    Current,
    Retry(Instant),
}

pub(super) struct Preview<F> {
    state: State,
    shown: Option<(F, Time)>,
    rough: bool,
    count: u64,
    last_render: Option<Duration>,
}

impl<F> Default for Preview<F> {
    fn default() -> Self {
        Self {
            state: State::Idle,
            shown: None,
            rough: false,
            count: 0,
            last_render: None,
        }
    }
}

impl<F> Preview<F> {
    pub(super) fn clear(&mut self) {
        // The picture counter is cumulative for the editor's lifetime.
        *self = Self {
            count: self.count,
            ..Self::default()
        };
    }

    pub(super) fn invalidate(&mut self) {
        self.state = State::Idle;
        self.rough = false;
    }

    fn submitted(&mut self, ticket: PreviewTicket, rough: bool) {
        self.state = State::Pending(ticket, Instant::now());
        self.rough = rough;
    }

    pub(super) fn ticket(&self) -> Option<PreviewTicket> {
        match self.state {
            State::Pending(ticket, _) => Some(ticket),
            _ => None,
        }
    }

    pub(super) fn pending(&self) -> bool {
        self.ticket().is_some()
    }

    pub(super) fn current(&self) -> bool {
        matches!(self.state, State::Current)
    }

    pub(super) fn rough(&self) -> bool {
        self.rough
    }
    pub(super) fn count(&self) -> u64 {
        self.count
    }
    pub(super) fn shown(&self) -> Option<&F> {
        self.shown.as_ref().map(|(frame, _)| frame)
    }
    pub(super) fn time(&self) -> Option<Time> {
        self.shown.as_ref().map(|(_, time)| *time)
    }
    pub(super) fn last_ms(&self) -> Option<f64> {
        self.last_render.map(|d| d.as_secs_f64() * 1000.)
    }
    pub(super) fn waiting(&self) -> Option<Duration> {
        match self.state {
            State::Pending(_, start) => Some(start.elapsed()),
            _ => None,
        }
    }

    /// Redrawing after a pan or zoom does not make an older picture current.
    pub(super) fn redraw(&mut self, frame: F) {
        if let Some((shown, _)) = &mut self.shown {
            *shown = frame;
        }
    }

    pub(super) fn direct(&mut self, frame: F, time: Time) {
        self.shown = Some((frame, time));
        self.state = State::Current;
        self.rough = false;
    }

    /// Ignore stale results before binding GPU resources or reporting errors.
    fn complete(
        &mut self,
        ticket: PreviewTicket,
        time: Time,
        elapsed: Option<Duration>,
        make_frame: impl FnOnce() -> veylvik_render::Result<F>,
    ) -> Option<veylvik_render::Result<&F>> {
        if self.ticket() != Some(ticket) {
            return None;
        }
        match make_frame() {
            Ok(frame) => {
                self.state = State::Current;
                self.count += 1;
                if elapsed.is_some() {
                    self.last_render = elapsed;
                }
                let (frame, _) = self.shown.insert((frame, time));
                Some(Ok(frame))
            }
            Err(error) => {
                self.state = if error.is_out_of_memory() {
                    State::Retry(Instant::now() + RETRY_DELAY)
                } else {
                    State::Idle
                };
                Some(Err(error))
            }
        }
    }

    pub(super) fn cancel_retry(&mut self) {
        if matches!(self.state, State::Retry(_)) {
            self.invalidate();
        }
    }

    fn retry_in(&mut self, now: Instant) -> Option<Duration> {
        let State::Retry(at) = self.state else {
            return None;
        };
        if now >= at {
            self.invalidate();
        }
        Some(at.saturating_duration_since(now))
    }
}

impl Studio {
    pub(super) fn request_preview(&mut self) {
        self.playback_controls.warming = None;
        self.request_preview_inner();
    }
    pub(super) fn request_preview_inner(&mut self) {
        if let Some(render) = self
            .project
            .preview
            .and_then(|id| viewport3d::scene_preview(self.project.document.snapshot(), id))
        {
            self.project.preview = Some(render);
        }
        self.preview.invalidate();
        let rough =
            self.dragging && !self.transport.playing && self.playback_controls.warming.is_none();
        let result = (|| {
            let output = self
                .project
                .preview
                .unwrap_or(self.project.document.snapshot().output);
            let plan = match self.viewer_source() {
                viewer_source::Source::KeyPreview(commands)
                | viewer_source::Source::Draft(commands) => {
                    let doc = self
                        .project
                        .document
                        .prepare(self.project.document.revision(), &commands)?;
                    std::sync::Arc::new(veylvik_render::Plan::compile_output(&doc, output)?)
                }
                viewer_source::Source::Saved => self.project.plan()?,
            };
            let scheduler = self
                .scheduler
                .as_ref()
                .ok_or("Preview worker unavailable")?;
            scheduler.cancel()?;
            // While playing or caching a range, frames may be kept and answered as the
            // screen shows them with the viewer's look; otherwise every frame is the
            // renderer's own.
            scheduler.playback_cache().set_playing(
                (self.transport.playing || self.playback_controls.warming.is_some())
                    .then(|| self.screen_look()),
            );
            Ok::<_, Box<dyn std::error::Error>>(scheduler.submit(
                self.project.document.revision(),
                plan,
                RenderRequest {
                    scene_view: self.scene_view.filter(|_| self.viewed_scene().is_some()),
                    scene_reflections: self.scene_reflections && self.viewed_scene().is_some(),
                    // Rough only while dragging and never while playing (played frames
                    // may be kept).
                    scene_rough: rough,
                    ..RenderRequest::full(self.project.time()?)
                },
                self.project.inputs.clone(),
            )?)
        })();
        match result {
            Ok(ticket) => {
                self.preview.submitted(ticket, rough);
                // The status line is left as it is: a render that holds the viewer up is
                // named by the status bar itself while it lasts, so nothing written here
                // can outlive it (written over a notice, it used to stay for good).
                self.error = false;
            }
            Err(e) => {
                self.transport.pause();
                self.fail(e);
            }
        }
    }
    pub(super) fn poll_preview(&mut self, ctx: &eframe::egui::Context) {
        if let Some(scheduler) = &self.scheduler {
            match scheduler.try_take() {
                Ok(Some(result)) => {
                    let settings = self.effective_view();
                    let elapsed = (!self.error && !self.files.busy()).then_some(result.elapsed);
                    let shown =
                        self.preview
                            .complete(result.ticket, result.request.time, elapsed, || {
                                self.display.frame(
                                    &self.renderer,
                                    result.frame?,
                                    settings,
                                    viewer::ViewTransform::default(),
                                )
                            });
                    match shown {
                        None => {}
                        Some(Ok(shown)) => {
                            let flow_report = shown.frame.pixels().flow_report();
                            if !self.error && !self.files.busy() && !self.holds_notice() {
                                self.status = if let Some(report) = flow_report {
                                    if report.scene_cut {
                                        "Flow: cut detected, using source frame".into()
                                    } else {
                                        format!(
                                            "Flow: {:3.0}% source fallback",
                                            report.fallback_fraction * 100.
                                        )
                                    }
                                } else {
                                    if self.transport.playing {
                                        "Playing"
                                    } else {
                                        "Ready"
                                    }
                                    .into()
                                };
                            }
                        }
                        Some(Err(e)) => {
                            self.transport.pause();
                            self.error = true;
                            self.status = if e.is_out_of_memory() {
                                format!(
                                    "{e}. Another program may be holding the card's memory; trying again every few seconds"
                                )
                            } else {
                                e.to_string()
                            };
                        }
                    }
                }
                Err(e) => {
                    self.preview.invalidate();
                    self.transport.pause();
                    self.fail(e);
                }
                Ok(None) => {}
            }
        }
        if let Some(wait) = self.preview.retry_in(Instant::now()) {
            if wait.is_zero() {
                self.request_preview();
            } else {
                ctx.request_repaint_after(wait);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veylvik_render::Error;

    fn ticket(generation: u64) -> PreviewTicket {
        PreviewTicket {
            generation,
            revision: 0,
        }
    }

    #[test]
    fn only_the_newest_request_can_finish_even_at_the_same_revision() {
        let mut preview = Preview::default();
        let time = Time::new(1, 24).unwrap();
        preview.direct("old", time);
        preview.submitted(ticket(1), true);
        preview.submitted(ticket(2), false);
        assert!(
            preview
                .complete(ticket(1), time, None, || panic!("stale frame bound"))
                .is_none()
        );
        assert!(preview.pending() && !preview.current());
        assert_eq!(preview.shown(), Some(&"old"));
        assert!(preview.waiting().is_some());
        preview
            .complete(ticket(2), time, Some(Duration::from_millis(12)), || {
                Ok("new")
            })
            .unwrap()
            .unwrap();
        assert!(preview.current() && !preview.pending());
        assert_eq!(preview.last_ms(), Some(12.));
        assert_eq!(preview.count(), 1);
        assert!(
            preview
                .complete(ticket(1), time, None, || Ok("late"))
                .is_none()
        );
        assert_eq!(preview.shown(), Some(&"new"));
        preview.submitted(ticket(3), false);
        preview.direct("tracking", time);
        assert!(
            preview
                .complete(ticket(3), time, None, || Ok("late"))
                .is_none()
        );
        assert_eq!(preview.shown(), Some(&"tracking"));
    }

    #[test]
    fn a_memory_retry_fires_once_and_new_work_supersedes_it() {
        let mut preview = Preview::default();
        let time = Time::new(0, 1).unwrap();
        preview.direct("last good", time);
        let fail = |preview: &mut Preview<&str>, id, error| {
            preview.submitted(ticket(id), false);
            assert!(
                preview
                    .complete(ticket(id), time, None, || Err(error))
                    .unwrap()
                    .is_err()
            );
            assert!(!preview.pending() && !preview.current());
            assert_eq!(preview.shown(), Some(&"last good"));
        };
        let before = Instant::now();
        fail(&mut preview, 1, Error::OutOfMemory("full".into()));
        assert!(preview.retry_in(before).unwrap() >= RETRY_DELAY);
        let later = Instant::now() + RETRY_DELAY;
        assert_eq!(preview.retry_in(later), Some(Duration::ZERO));
        assert_eq!(preview.retry_in(later), None);
        fail(&mut preview, 2, Error::OutOfMemory("full".into()));
        preview.submitted(ticket(3), false);
        assert_eq!(preview.retry_in(Instant::now() + RETRY_DELAY), None);
        assert!(preview.pending());
        fail(&mut preview, 4, Error::Message("bad input".into()));
        assert_eq!(preview.retry_in(Instant::now() + RETRY_DELAY), None);
    }

    #[test]
    #[ignore = "requires Vulkan"]
    fn switching_projects_discards_the_picture_and_outstanding_request() {
        let mut editor = crate::edit::tests::title_editor();
        let ctx = eframe::egui::Context::default();
        let studio = &mut editor.studio;
        studio.request_preview();
        let until = Instant::now() + Duration::from_secs(30);
        while studio.preview.pending() {
            assert!(Instant::now() < until);
            studio.poll_preview(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(studio.preview.current(), "{}", studio.status);
        studio.request_preview();
        let old = studio.preview.ticket().unwrap();
        let doc = veylvik_document::blank(32, 32, Time::new(24, 1).unwrap()).unwrap();
        editor
            .set_composition(&ctx, doc, std::env::temp_dir())
            .unwrap();
        let preview = &mut editor.studio.preview;
        let new = preview.ticket().unwrap();
        assert_eq!(old.revision, new.revision);
        assert_ne!(old, new);
        assert!(preview.shown().is_none() && preview.time().is_none());
        assert!(
            preview
                .complete(old, Time::new(0, 1).unwrap(), None, || panic!(
                    "old project"
                ))
                .is_none()
        );
        assert_eq!(preview.ticket(), Some(new));
    }
}
