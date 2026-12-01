//! Baking simulations (rigid bodies, cloth and liquids): their motion worked out over the whole composition on the file worker and written to a file beside the project, then read instead of simulated, so an approved simulation stays exactly as it is.
use crate::{Studio, files::Completed, sequence::Progress};
use eframe::egui;
use std::sync::Arc;
use veylvik_document::{Command, NodeId, Operation};

/// A recorded motion of any kind.
enum Recording {
    Rigid(Arc<veylvik_rigid::Recording>),
    Cloth(Arc<veylvik_cloth::Recording>),
    Fluid(Arc<veylvik_fluid::Recording>),
}
/// A finished bake, to point its node at on the UI thread.
pub struct Baked {
    node: NodeId,
    /// The settings it was made with.
    settings: Option<serde_json::Value>,
    /// The file, as the node names it (relative to the project).
    name: String,
    recording: Recording,
}
/// The bake a simulation node names, and what it calls what it moves.
fn baked_by(operation: &Operation) -> Option<(&str, &'static str)> {
    match operation {
        Operation::RigidBodies3d(r) => Some((&r.bake, "pieces")),
        Operation::Cloth3d(c) => Some((&c.bake, "sheets")),
        Operation::Fluid3d(f) => Some((&f.bake, "solids")),
        _ => None,
    }
}
impl Studio {
    /// What the selected simulation node's bake is, in a line (None: not one).
    pub(crate) fn simulation_bake_status(&self) -> Option<String> {
        let (bake, moves) = baked_by(&self.draft.operation)?;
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
        let state = match &self.draft.operation {
            Operation::Cloth3d(_) => veylvik_scene::cloth_bake_state(doc, self.draft.id),
            Operation::Fluid3d(_) => veylvik_scene::fluid_bake_state(doc, self.draft.id),
            _ => veylvik_scene::rigid_bake_state(doc, self.draft.id),
        };
        Some(match state {
            Ok(Simulated) => "Simulated: it moves the same way in this version of Veylvik. Bake it to keep it exactly as it is.".into(),
            Ok(Unread) => format!("The bake {bake} cannot be read: it is simulated"),
            Ok(Stale) => format!("The {moves} changed since it was baked: it is simulated until you bake it again"),
            Ok(Changed) => "Its settings changed since it was baked: it is simulated with them until you bake it again (or put them back)".into(),
            Ok(Baked(seconds)) => format!("Baked: {seconds:.1} seconds from Start, read from {bake}"),
            Err(e) => e.0,
        })
    }
    /// Bakes the selected simulation node over the whole composition.
    pub(crate) fn bake_simulation(&mut self, ctx: &egui::Context) {
        if self.flock_baking.active.is_some() {
            return self.fail("Something is being baked already");
        }
        let Some(project) = self.project.path.clone() else {
            return self.fail("Save the project first: the bake is written beside it");
        };
        let kind = match self.draft.operation {
            Operation::Cloth3d(_) => "veycloth",
            Operation::Fluid3d(_) => "veyfluid",
            _ => "veyrigid",
        };
        let doc = self.project.document.snapshot().clone();
        let node = self.draft.id;
        let settings = doc
            .nodes
            .get(&node)
            .and_then(|n| veylvik_scene::bake_settings(&n.operation));
        let label = doc
            .nodes
            .get(&node)
            .map_or("simulation".to_string(), |n| n.label.clone());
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
        let name = format!("{stem}.{safe}.{kind}");
        let folder = project
            .parent()
            .map_or_else(|| self.project.base.clone(), |p| p.to_path_buf());
        let file = folder.join(&name);
        let seconds = f64::from(doc.frame_count) * doc.frame_rate.rate as f64
            / doc.frame_rate.ticks.max(1) as f64;
        let session = self.project.session;
        let ctx = ctx.clone();
        let work = self.files.start(move || {
            let (bytes, recording) = match kind {
                "veycloth" => {
                    let r = veylvik_scene::bake_cloth(&doc, node, seconds).map_err(|e| e.0)?;
                    (r.to_bytes(), Recording::Cloth(Arc::new(r)))
                }
                "veyfluid" => {
                    let r = veylvik_scene::bake_fluid(&doc, node, seconds).map_err(|e| e.0)?;
                    (r.to_bytes(), Recording::Fluid(Arc::new(r)))
                }
                _ => {
                    let r = veylvik_scene::bake_rigid(&doc, node, seconds).map_err(|e| e.0)?;
                    (r.to_bytes(), Recording::Rigid(Arc::new(r)))
                }
            };
            veylvik_document::atomic_write(&file, &bytes)
                .map_err(|e| format!("{}: {}", file.display(), e.0))?;
            ctx.request_repaint();
            let baked = Baked {
                node,
                settings,
                name,
                recording,
            };
            // A bake for a project that is no longer open is simply not read.
            Ok(Completed::then(move |s, _| s.simulation_baked(baked)).in_session(session, ""))
        });
        if work.is_ok() {
            self.flock_baking.active = Some((node, Arc::new(Progress::default())));
        }
        self.file_started(work);
    }
    /// A finished bake: the node reads it from now on.
    pub(crate) fn simulation_baked(&mut self, baked: Baked) {
        let seconds = match baked.recording {
            Recording::Rigid(r) => {
                let s = r.seconds();
                veylvik_scene::keep_bake(&baked.name, r);
                s
            }
            Recording::Cloth(r) => {
                let s = r.seconds();
                veylvik_scene::keep_cloth_bake(&baked.name, r);
                s
            }
            Recording::Fluid(r) => {
                let s = r.seconds();
                veylvik_scene::keep_fluid_bake(&baked.name, r);
                s
            }
        };
        self.set_simulation_bake(baked.node, baked.name.clone(), baked.settings);
        self.status = format!("Baked {seconds:.1} seconds of motion to {}", baked.name);
    }
    /// Back to simulating the selected node (the file is left where it is).
    pub(crate) fn unbake_simulation(&mut self) {
        self.set_simulation_bake(self.draft.id, String::new(), None);
    }
    fn set_simulation_bake(
        &mut self,
        id: NodeId,
        bake: String,
        settings: Option<serde_json::Value>,
    ) {
        let doc = self.project.document.snapshot();
        let Some(mut node) = doc.nodes.get(&id).cloned() else {
            return;
        };
        match &mut node.operation {
            Operation::RigidBodies3d(r) => (r.bake, r.baked_with) = (bake, settings),
            Operation::Cloth3d(c) => (c.bake, c.baked_with) = (bake, settings),
            Operation::Fluid3d(f) => (f.bake, f.baked_with) = (bake, settings),
            _ => return,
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
