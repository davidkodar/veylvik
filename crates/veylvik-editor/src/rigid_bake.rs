//! Baking rigid bodies: their motion worked out over the whole composition on the file worker and written to a file beside the project, then read instead of simulated, so an approved break stays exactly as it is.
use crate::{Studio, files::Completed, sequence::Progress};
use eframe::egui;
use std::sync::Arc;
use veylvik_document::{Command, NodeId, Operation};

/// A finished bake, to point its node at on the UI thread.
pub struct Baked {
    node: NodeId,
    /// The file, as the node names it (relative to the project).
    name: String,
    recording: Arc<veylvik_rigid::Recording>,
}
impl Studio {
    /// What the selected Rigid bodies node's bake is, in a line (None: not one).
    pub(crate) fn rigid_bake_status(&self) -> Option<String> {
        let Operation::RigidBodies3d(r) = &self.draft.operation else {
            return None;
        };
        if self
            .flock_baking
            .active
            .as_ref()
            .is_some_and(|(node, _)| *node == self.draft.id)
        {
            return Some("Baking… working the motion out over the whole composition".into());
        }
        let doc = self.project.document.snapshot();
        use veylvik_scene::BakeState::*;
        Some(match veylvik_scene::rigid_bake_state(doc, self.draft.id) {
            Ok(Simulated) => "Simulated: it moves the same way in this version of Veylvik. Bake it to keep it exactly as it is.".into(),
            Ok(Unread) => format!("The bake {} cannot be read: it is simulated", r.bake),
            Ok(Stale) => "The pieces changed since it was baked: it is simulated until you bake it again".into(),
            Ok(Baked(seconds)) => format!(
                "Baked: {seconds:.1} seconds from Start, read from {}",
                r.bake
            ),
            Err(e) => e.0,
        })
    }
    /// Bakes the selected Rigid bodies node over the whole composition.
    pub(crate) fn bake_rigid(&mut self, ctx: &egui::Context) {
        if self.flock_baking.active.is_some() {
            return self.fail("Something is being baked already");
        }
        let Some(project) = self.project.path.clone() else {
            return self.fail("Save the project first: the bake is written beside it");
        };
        let doc = self.project.document.snapshot().clone();
        let node = self.draft.id;
        let label = doc
            .nodes
            .get(&node)
            .map_or("rigid".to_string(), |n| n.label.clone());
        let stem = project
            .file_stem()
            .map_or("project".into(), |s| s.to_string_lossy().into_owned());
        let safe: String = label
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let name = format!("{stem}.{safe}.veyrigid");
        let folder = project
            .parent()
            .map_or_else(|| self.project.base.clone(), |p| p.to_path_buf());
        let file = folder.join(&name);
        let seconds = f64::from(doc.frame_count) * doc.frame_rate.rate as f64
            / doc.frame_rate.ticks.max(1) as f64;
        let session = self.project.session;
        let ctx = ctx.clone();
        let work = self.files.start(move || {
            let recording = veylvik_scene::bake_rigid(&doc, node, seconds).map_err(|e| e.0)?;
            veylvik_document::atomic_write(&file, &recording.to_bytes())
                .map_err(|e| format!("{}: {}", file.display(), e.0))?;
            ctx.request_repaint();
            let baked = Baked {
                node,
                name,
                recording: Arc::new(recording),
            };
            // A bake for a project that is no longer open is simply not read.
            Ok(Completed::then(move |s, _| s.rigid_baked(baked)).in_session(session, ""))
        });
        if work.is_ok() {
            self.flock_baking.active = Some((node, Arc::new(Progress::default())));
        }
        self.file_started(work);
    }
    /// A finished bake: the node reads it from now on.
    pub(crate) fn rigid_baked(&mut self, baked: Baked) {
        let seconds = baked.recording.seconds();
        veylvik_scene::keep_bake(&baked.name, baked.recording);
        self.set_rigid_bake(baked.node, baked.name.clone());
        self.status = format!("Baked {seconds:.1} seconds of motion to {}", baked.name);
    }
    /// Back to simulating the selected Rigid bodies (the file is left where it is).
    pub(crate) fn unbake_rigid(&mut self) {
        self.set_rigid_bake(self.draft.id, String::new());
    }
    fn set_rigid_bake(&mut self, id: NodeId, bake: String) {
        let doc = self.project.document.snapshot();
        let Some(mut node) = doc.nodes.get(&id).cloned() else {
            return;
        };
        if let Operation::RigidBodies3d(r) = &mut node.operation {
            r.bake = bake;
        }
        match self.project.apply(&[Command::Put {
            node: Box::new(node),
        }]) {
            Ok(_) => {
                self.refresh_draft();
                self.request_preview();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }
}
