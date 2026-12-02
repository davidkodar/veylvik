//! What a node's controls ask of the editor (`nodes::Request`), done in one place once the inspector is drawn.
use crate::{Studio, eyedropper, nodes::Request, scene_focus};
use eframe::egui;
use veylvik_document::Operation;

/// Degrees a sheet laid flat is turned about x: nearly flat, its far edge a little
/// higher, so the camera sees its face.
const LYING_TILT: f32 = -75.0;

impl Studio {
    /// Does `request`. True when the inspector should stop drawing this frame (another
    /// node is selected, or the graph changed under it). `dirty`: the controls changed
    /// the draft this frame.
    pub(crate) fn inspector_request(
        &mut self,
        request: Request,
        ctx: &egui::Context,
        dirty: bool,
    ) -> bool {
        match request {
            Request::ReplaceImage => self.replace_image(),
            Request::ChooseSplats => self.choose_splats(),
            Request::ChooseVolumeFile => self.choose_volume_file(),
            Request::ChooseModel => self.choose_model(),
            Request::BakeFlock(true) => self.bake_flock(ctx),
            Request::BakeFlock(false) => self.unbake_flock(),
            Request::BakeSimulation(true) => self.bake_simulation(ctx),
            Request::BakeSimulation(false) => self.unbake_simulation(),
            Request::Select(id) => {
                if self.can_change_selection() {
                    self.project.selected = id;
                    self.project.preview = None;
                    self.refresh_draft();
                    return true;
                }
            }
            Request::SurroundLights { warm } => {
                self.surround_lights(warm, dirty);
                return true;
            }
            Request::DarkSurroundings => {
                self.dark_surroundings(dirty);
                return true;
            }
            Request::LayClothFlat => {
                self.lay_cloth_flat(dirty);
                return true;
            }
            Request::MeasureGrain => self.measure_grain(ctx),
            Request::PickFocus => scene_focus::set_picking(ctx, true),
            Request::MatchShot => self.match_shot(ctx),
            Request::ShareLights(true) => self.share_material_lights(),
            Request::ShareLights(false) => {
                // Keep the look: the surface takes over the rig's current lights.
                let rig = self
                    .draft
                    .inputs
                    .remove("lights")
                    .and_then(|id| self.project.document.snapshot().nodes.get(&id))
                    .and_then(|n| match &n.operation {
                        Operation::LightRig(rig) => Some(rig.studio.clone()),
                        _ => None,
                    });
                if let (Some(studio), Operation::Material(m)) = (rig, &mut self.draft.operation) {
                    m.studio = studio;
                }
                self.draft_dirty = true;
            }
            Request::ReflectShot(true) => {
                // The backdrop the material sits on becomes its surroundings.
                let doc = self.project.document.snapshot();
                match veylvik_document::presets::background::automatic(doc)
                    .filter(|id| *id != self.draft.id)
                {
                    Some(backdrop) => {
                        self.draft.inputs.insert("environment".into(), backdrop);
                        self.draft_dirty = true;
                    }
                    None => self.fail(
                        "No single backdrop found. Pick the shot in the Environment input below.",
                    ),
                }
            }
            Request::ReflectShot(false) => {
                self.draft.inputs.remove("environment");
                self.draft_dirty = true;
            }
            Request::SaveMaterial => {
                if let Operation::Material(material) = &self.draft.operation {
                    let label = self.draft.label.trim_start_matches("Text · ").to_owned();
                    self.materials.save(&label, material);
                }
            }
            Request::Pick(field) => {
                // A second press on the active field cancels, like Esc.
                let active = self
                    .picking
                    .as_ref()
                    .is_some_and(|p| p.node == self.draft.id && p.field == field);
                self.picking = (!active).then(|| eyedropper::Picking::new(self.draft.id, field));
                // The matte itself shows nothing until something is picked: while picking,
                // the viewer shows the scene's picture, so there is something to click.
                if !active
                    && field == "objects"
                    && let Some(picture) = crate::crypto_pick::picture_for(
                        self.project.document.snapshot(),
                        self.draft.inputs.get("objects").copied(),
                    )
                {
                    self.view_before_picking.get_or_insert(self.project.preview);
                    self.project.preview = Some(picture);
                    self.request_preview();
                }
                self.tell(match (active, field) {
                    (true, _) => "Picking cancelled",
                    (false, "objects") => {
                        "Click an object in the viewer to put it in the matte or take it out · Esc cancels"
                    }
                    (false, _) => {
                        "Eyedropper: click or drag in the viewer to sample a colour · Esc cancels"
                    }
                });
            }
        }
        false
    }
    /// Adds surround lighting to the selected Render scene, once the inspector is clean.
    /// The 3D shapes on the selected Cloth's scene that are not turned yet become planes
    /// tilted back to lie nearly flat (a little towards the camera, so they are seen): the
    /// cloth then falls on its face and drapes, one undo step.
    fn lay_cloth_flat(&mut self, dirty: bool) {
        if self.draft_dirty || dirty {
            self.status = "Apply or revert the inspector first".into();
            return;
        }
        let doc = self.project.document.snapshot();
        let mut commands = Vec::new();
        let mut todo: Vec<_> = self
            .draft
            .inputs
            .get("scene")
            .copied()
            .into_iter()
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(node) = doc.nodes.get(&id) else {
                continue;
            };
            todo.extend(node.inputs.values().copied());
            let Operation::Shape3d(shape) = &node.operation else {
                continue;
            };
            if shape.placement.rotation.constant() != Some([0.0; 3]) {
                continue;
            }
            let mut node = node.clone();
            if let Operation::Shape3d(shape) = &mut node.operation {
                shape.kind = veylvik_document::nodes::ShapeKind::Plane;
                shape.placement.rotation =
                    veylvik_document::track::Track3::Constant([LYING_TILT, 0.0, 0.0]);
            }
            commands.push(veylvik_document::Command::Put {
                node: Box::new(node),
            });
        }
        if commands.is_empty() {
            self.tell("Nothing to lay flat: the shapes are turned already");
            return;
        }
        match self.project.apply(&commands) {
            Ok(_) => {
                self.refresh_draft();
                self.request_preview();
                self.tell("Laid the sheet flat to drape");
            }
            Err(e) => self.fail(e),
        }
    }
    fn dark_surroundings(&mut self, dirty: bool) {
        if self.draft_dirty || dirty {
            self.status = "Apply or revert the inspector before changing the surroundings".into();
            return;
        }
        match veylvik_presets::dark_surroundings(self.project.document.snapshot(), self.draft.id)
            .and_then(|dark| {
                self.project
                    .apply(&dark.commands)
                    .map_err(|e| veylvik_document::Error(e.to_string()))
            }) {
            Ok(_) => {
                self.refresh_draft();
                self.request_preview();
                self.status = "The scene's surroundings are dark now, as in space".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn surround_lights(&mut self, warm: bool, dirty: bool) {
        if self.draft_dirty || dirty {
            self.status = "Apply or revert the inspector before adding lights".into();
            return;
        }
        match veylvik_presets::surround_lights(
            self.project.document.snapshot(),
            self.draft.id,
            warm,
        ) {
            Ok(rig) => match self.project.apply(&rig.commands) {
                Ok(_) => {
                    self.refresh_draft();
                    self.request_preview();
                    self.status = "Added surround lighting".into();
                }
                Err(e) => self.status = e.to_string(),
            },
            Err(e) => self.status = e.to_string(),
        }
    }
}
