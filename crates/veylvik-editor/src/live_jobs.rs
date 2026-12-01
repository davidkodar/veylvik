//! Long analyses requested over live MCP run on the editor's own windows and jobs, so the
//! user sees their progress; one record per Studio reports them through `inspect`.
use crate::Studio;
use eframe::egui;
use serde_json::{Value, json};
use veylvik_document::NodeId;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct LiveJob {
    tool: &'static str,
    session: NodeId,
    outcome: Option<std::result::Result<Value, String>>,
}
impl Studio {
    fn live_job_ready(&self, args: &Value) -> Result<()> {
        crate::control::identity(&self.project, args)?;
        if let Some(busy) = self.busy() {
            return Err(busy.message().into());
        }
        if self.planar.active.is_some()
            || self.subject.active.is_some()
            || self.solve.active.is_some()
        {
            return Err("a tracking or segmentation job is already running".into());
        }
        if self.draft_dirty {
            return Err("Apply or revert the inspector draft before live edits".into());
        }
        Ok(())
    }
    fn live_job_started(&mut self, tool: &'static str, running: bool) -> Result<Value> {
        if !running {
            return Err(if self.error {
                self.status.clone()
            } else {
                format!("{tool} could not start")
            }
            .into());
        }
        self.begin_live_job(tool);
        Ok(json!({"started": true, "session": self.project.session}))
    }
    /// Records a started job, so `inspect` reports it until the next one.
    pub(crate) fn begin_live_job(&mut self, tool: &'static str) {
        self.live_job = Some(LiveJob {
            tool,
            session: self.project.session,
            outcome: None,
        });
    }
    pub(crate) fn live_solve_camera(&mut self, args: &Value, ctx: &egui::Context) -> Result<Value> {
        self.live_job_ready(args)?;
        let doc = self.project.document.snapshot();
        let request = veylvik_track::camera::Request::from_json(args, doc.frame_count)?;
        request.check(doc)?;
        self.solve.configure_live(&request);
        self.run_solve_camera(ctx);
        let running = self.solve.active.is_some();
        self.live_job_started("solve_camera", running)
    }
    pub(crate) fn live_track_surface(
        &mut self,
        args: &Value,
        ctx: &egui::Context,
    ) -> Result<Value> {
        self.live_job_ready(args)?;
        let mut request = veylvik_track::request::Request::from_json(args)?;
        // Back to the first frame from the first frame: there is nothing to track back.
        if request.back_to == Some(0) && request.frames[0] == 0 {
            request.back_to = None;
        }
        // Live, back_to can only be 0: Studio's window tracks backward to the first frame.
        if request.back_to.is_some_and(|f| f != 0) {
            return Err("live back_to must be 0: Studio tracks backward to the first frame".into());
        }
        request.check(self.project.document.snapshot())?;
        self.project.frame = request.frames[0];
        self.planar.configure_live(&request);
        self.run_planar(ctx);
        let running = self.planar.active.is_some();
        self.live_job_started("track_surface", running)
    }
    pub(crate) fn live_segment_subject(
        &mut self,
        args: &Value,
        ctx: &egui::Context,
    ) -> Result<Value> {
        self.live_job_ready(args)?;
        let doc = self.project.document.snapshot();
        let mut request = veylvik_segment::request::Request::from_json(args, doc.frame_count)?;
        // Back to the first frame from the first frame: there is nothing to track back.
        if request.analysis.back_to == Some(0) && request.analysis.frames[0] == 0 {
            request.analysis.back_to = None;
        }
        if request.analysis.back_to.is_some_and(|f| f != 0) {
            return Err("live back_to must be 0: Studio tracks backward to the first frame".into());
        }
        request.check(doc)?;
        self.subject.configure_live(&request)?;
        self.project.frame = request.analysis.frames[0];
        self.track_subject(ctx);
        let running = self.subject.active.is_some();
        self.live_job_started("segment_subject", running)
    }
    /// Called by the windows' completion handlers; ignored when no live job is running.
    pub(crate) fn finish_live_job(
        &mut self,
        tool: &str,
        outcome: std::result::Result<Value, String>,
    ) {
        if let Some(job) = &mut self.live_job
            && job.tool == tool
            && job.outcome.is_none()
        {
            job.outcome = Some(outcome);
        }
    }
    pub(crate) fn live_job_report(&self) -> Value {
        // A finished job of a project that is no longer open is not this project's news.
        let Some(job) = self
            .live_job
            .as_ref()
            .filter(|job| job.session == self.project.session || job.outcome.is_none())
        else {
            return Value::Null;
        };
        let active = match job.tool {
            "track_surface" => self.planar.active.as_ref(),
            "solve_camera" => self.solve.active.as_ref(),
            "outline_text" => None,
            _ => self.subject.active.as_ref(),
        };
        let progress = |p: &crate::sequence::Progress| {
            use std::sync::atomic::Ordering::Relaxed;
            json!({"completed": p.completed.load(Relaxed), "total": p.total.load(Relaxed)})
        };
        let mut report = json!({"tool": job.tool, "session": job.session});
        match (&job.outcome, active) {
            (Some(Ok(result)), _) => {
                report["status"] = json!("done");
                report["result"] = result.clone();
            }
            (Some(Err(error)), _) => {
                report["status"] = json!("failed");
                report["error"] = json!(error);
            }
            (None, Some(p)) => {
                report["status"] = json!("running");
                report["progress"] = progress(p);
            }
            // The job ended without publishing: cancelled, or failed before completion.
            (None, None) if self.files.busy() => report["status"] = json!("running"),
            (None, None) => {
                report["status"] = json!("failed");
                report["error"] = json!(if self.error {
                    self.status.as_str()
                } else {
                    "cancelled"
                });
            }
        }
        report
    }
}
