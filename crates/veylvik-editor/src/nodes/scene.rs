//! Inspector controls for 3D scene nodes: kinds, keyable placement and colour.
use super::{Inspect, InspectCx};
use eframe::egui;
use veylvik_document::nodes::*;

/// Position, rotation and scale rows, each keyable as a whole vector.
fn placement(ui: &mut egui::Ui, placement: &mut Placement, cx: &InspectCx<'_>) -> bool {
    let mut changed = false;
    ui.weak("Offsets from where it naturally sits (pixels); rotation in degrees, X then Y then Z.");
    changed |= crate::animation::vector_track(
        ui,
        "Position",
        ["X", "Y", "Z"],
        &mut placement.position,
        -1.0e6..=1.0e6,
        cx.time,
    );
    changed |= crate::animation::vector_track(
        ui,
        "Rotation",
        ["X", "Y", "Z"],
        &mut placement.rotation,
        -1.0e5..=1.0e5,
        cx.time,
    );
    changed |= crate::animation::vector_track(
        ui,
        "Scale",
        ["X", "Y", "Z"],
        &mut placement.scale,
        -1000.0..=1000.0,
        cx.time,
    );
    // Shown at this frame; a keyed one is edited with its keys in the timeline.
    match &mut placement.shown {
        veylvik_document::Scalar::Constant { value } => {
            let mut shown = *value >= 0.5;
            if ui
                .checkbox(&mut shown, "In the scene")
                .on_hover_text("Untick to leave it out of the scene. Key it (step keys) to make it appear or vanish on a frame")
                .changed()
            {
                *value = f32::from(u8::from(shown));
                changed = true;
            }
        }
        keyed => {
            let there = keyed.at(cx.time).is_ok_and(|v| v >= 0.5);
            ui.weak(if there {
                "In the scene at this frame (keyed)"
            } else {
                "Left out of the scene at this frame (keyed)"
            });
        }
    }
    changed
}
/// The surface's library look, or a pointer to the library when it is plain.
fn look(
    ui: &mut egui::Ui,
    look: &mut Option<Box<veylvik_document::nodes::Material>>,
    cx: &InspectCx<'_>,
) -> bool {
    let mut changed = false;
    match look {
        Some(material) => {
            ui.horizontal(|ui| {
                ui.label(format!("Look: {}", material.kind.label()));
                if ui
                    .small_button("Plain surface")
                    .on_hover_text("Remove the look and shade with colour, roughness and metallic")
                    .clicked()
                {
                    changed = true;
                }
            });
            if changed {
                *look = None;
                return true;
            }
            changed |= super::look_slider(ui, material);
            changed |= super::colour_controls(ui, material, cx.time);
        }
        None => {
            ui.weak(
                "Pick a material in Library > Materials and Apply to selection to give it a look.",
            );
        }
    }
    changed
}
fn kind<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    choices: &[(T, &str)],
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        let current = choices
            .iter()
            .find(|(c, _)| c == value)
            .map_or("", |(_, l)| *l);
        // Tall enough that every choice shows without scrolling.
        egui::ComboBox::from_id_salt(label)
            .selected_text(current)
            .height(f32::INFINITY)
            .show_ui(ui, |ui| {
                for (choice, name) in choices {
                    changed |= ui.selectable_value(value, *choice, *name).changed();
                }
            });
    });
    changed
}
impl Inspect for Shape3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use ShapeKind::*;
        cx.dirty |= kind(
            ui,
            "Shape",
            &mut self.kind,
            &[
                (Cube, "Cube"),
                (Sphere, "Sphere"),
                (Plane, "Plane"),
                (Cylinder, "Cylinder"),
                (Cone, "Cone"),
                (Torus, "Torus"),
                (Ring, "Ring"),
            ],
        );
        cx.dirty |= ui
            .checkbox(&mut self.shadow_catcher, "Shadow catcher")
            .on_hover_text("Invisible except for the shadows falling on it: lay a plane on the ground of your footage so 3D objects shadow the real floor. Shadow strength below sets how dark they are")
            .changed();
        cx.dirty |= look(ui, &mut self.look, cx);
        if self.look.is_none() {
            cx.dirty |= crate::animation::colour_track(ui, "Colour", &mut self.colour, cx.time);
        }
        cx.dirty |= placement(ui, &mut self.placement, cx);
        face_row(ui, &mut self.aim_at, cx);
    }
}
impl Inspect for veylvik_document::nodes::Figure3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("A walking person. Key Distance (pixels walked) to make it walk; a relaxed walk covers about 0.7 of its height a second. Turn it about Y with Placement to walk another way. Set a Particles node's Emit from to it for a body made of particles.");
        cx.dirty |= look(ui, &mut self.look, cx);
        if self.look.is_none() {
            cx.dirty |= crate::animation::colour_track(ui, "Colour", &mut self.colour, cx.time);
        }
        cx.dirty |= placement(ui, &mut self.placement, cx);
    }
}
impl Inspect for Text3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Extrudes the Text or Path on its Outline input; Depth sets how deep.");
        if let Some(outline) = cx.outline
            && ui
                .button("Edit the words…")
                .on_hover_text("Select the Text or Path node this 3D text is made from, to change its words, font and size")
                .clicked()
        {
            cx.ask(super::Request::Select(outline));
        }
        cx.dirty |= ui
            .checkbox(&mut self.round_bevel, "Round bevel")
            .on_hover_text(
                "Rounded edges catch soft highlights; untick for a crisp 45-degree chamfer",
            )
            .changed();
        cx.dirty |= look(ui, &mut self.look, cx);
        if self.look.is_none() {
            cx.dirty |= crate::animation::colour_track(ui, "Colour", &mut self.colour, cx.time);
        }
        cx.dirty |= placement(ui, &mut self.placement, cx);
        face_row(ui, &mut self.aim_at, cx);
        cx.dirty |= letters(ui, &mut self.letters);
    }
}
/// The per-letter animation of a 3D text.
fn letters(ui: &mut egui::Ui, l: &mut veylvik_document::nodes::Letters) -> bool {
    use veylvik_document::{nodes::LetterMotion::*, text::TextUnit};
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([88., 22.], egui::Label::new("Letters"));
        let name = |m| match m {
            None => "Stay together",
            Fly => "Fly in",
            Drop => "Drop in",
            Turn => "Turn in",
            Grow => "Grow",
        };
        egui::ComboBox::from_id_salt("letters-motion")
            .selected_text(name(l.motion))
            .show_ui(ui, |ui| {
                for motion in veylvik_document::nodes::LetterMotion::ALL {
                    changed |= ui.selectable_value(&mut l.motion, motion, name(motion)).changed();
                }
            })
            .response
            .on_hover_text("Bring the text in piece by piece in 3D. Needs a Text node on Outline; a Path stays whole");
        if l.motion != None {
            let unit = |u| match u {
                TextUnit::Character => "By letter",
                TextUnit::Word => "By word",
                TextUnit::Line => "By line",
                TextUnit::Whole => "All at once",
            };
            egui::ComboBox::from_id_salt("letters-unit")
                .selected_text(unit(l.unit))
                .show_ui(ui, |ui| {
                    for u in [TextUnit::Character, TextUnit::Word, TextUnit::Line, TextUnit::Whole] {
                        changed |= ui.selectable_value(&mut l.unit, u, unit(u)).changed();
                    }
                });
        }
    });
    if l.motion == None {
        return changed;
    }
    let mut row = |ui: &mut egui::Ui,
                   label: &str,
                   value: &mut f32,
                   range: std::ops::RangeInclusive<f32>,
                   suffix: &str,
                   hint: &str| {
        ui.horizontal(|ui| {
            ui.add_sized([88., 22.], egui::Label::new(label));
            changed |= ui
                .add(
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(0.01)
                        .suffix(suffix),
                )
                .on_hover_text(hint)
                .changed();
        });
    };
    row(
        ui,
        "Starts at",
        &mut l.start,
        -86400.0..=86400.0,
        " s",
        "When the first piece starts to arrive, in seconds on the timeline",
    );
    row(
        ui,
        "Takes",
        &mut l.duration,
        0.001..=3600.0,
        " s",
        "How long each piece takes to arrive",
    );
    row(
        ui,
        "Apart",
        &mut l.stagger,
        0.0..=60.0,
        " s",
        "How long after the piece before it each piece starts",
    );
    if matches!(l.motion, Fly | Drop) {
        row(
            ui,
            "From",
            &mut l.distance,
            -100000.0..=100000.0,
            " px",
            "How far away the pieces start: towards the viewer for Fly in, above for Drop in; negative for the other side",
        );
    }
    ui.horizontal(|ui| {
        ui.add_sized([88., 22.], egui::Label::new("Leaves"));
        let mut leaves = l.exit.is_some();
        if ui
            .checkbox(&mut leaves, "")
            .on_hover_text("Send the pieces away again, the way they came")
            .changed()
        {
            l.exit = leaves.then_some(l.start + l.duration + 3.0);
            changed = true;
        }
        if let Some(at) = &mut l.exit {
            changed |= ui
                .add(
                    egui::DragValue::new(at)
                        .range(-86400.0..=86400.0)
                        .speed(0.01)
                        .suffix(" s"),
                )
                .changed();
        }
    });
    changed |= ui.checkbox(&mut l.ease, "Ease in and out").changed();
    changed
}
impl Inspect for ImageCard {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Untouched, the card covers the frame and renders like the 2D image.");
        cx.dirty |= crate::animation::colour_track(ui, "Tint", &mut self.colour, cx.time);
        cx.dirty |= placement(ui, &mut self.placement, cx);
        face_row(ui, &mut self.aim_at, cx);
    }
}
impl Inspect for OwnSize {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("What is connected here is made at this size instead of the composition's, so a small picture costs little. An Image card, a 3D shape's Texture and a scene Environment use it at this size; anything else gets it placed in the frame.");
        ui.horizontal(|ui| {
            ui.add_sized([88., 22.], egui::Label::new("Size"));
            for (value, hint) in [
                (&mut self.width, "Width in pixels"),
                (&mut self.height, "Height in pixels"),
            ] {
                cx.dirty |= ui
                    .add(egui::DragValue::new(value).range(1..=OWN_SIZE_MAX).speed(8))
                    .on_hover_text(hint)
                    .changed();
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, width, height) in [
                ("256", 256, 256),
                ("512", 512, 512),
                ("1024", 1024, 1024),
                ("2048", 2048, 2048),
                ("2048 by 1024", 2048, 1024),
                ("4096 by 2048", 4096, 2048),
            ] {
                if ui
                    .selectable_label((self.width, self.height) == (width, height), label)
                    .clicked()
                {
                    (self.width, self.height) = (width, height);
                    cx.dirty = true;
                }
            }
        });
        cx.dirty |= kind(
            ui,
            "In the frame",
            &mut self.fit,
            &[
                (Fit::Actual, "Actual size"),
                (Fit::Fit, "Fit inside"),
                (Fit::Fill, "Fill"),
                (Fit::Stretch, "Stretch"),
            ],
        );
        ui.weak("Inside this branch, pixel settings are in this picture's pixels.");
    }
}
impl Inspect for Transform3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Moves, turns and scales the whole scene, cameras and lights included, about the frame centre.");
        cx.dirty |= placement(ui, &mut self.placement, cx);
    }
}
impl Inspect for veylvik_document::nodes::Marker3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("An empty point: it draws nothing. Set a camera's or light's Aim at, a camera's Focus on or an object's Face to it, then key its position to steer where they look.");
        cx.dirty |= placement(ui, &mut self.placement, cx);
    }
}
impl Inspect for veylvik_document::nodes::Volume3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use veylvik_document::nodes::VolumeShape::*;
        ui.weak("Smoke, mist or haze: lit by the scene's lights and shaded where objects block them, so light shafts show through it. Higher Forward makes it glow looking towards a light.");
        let width = cx.frame[0];
        ui.menu_button("Start from a look", |ui| {
            for look in &veylvik_presets::volumes::LOOKS {
                if ui.button(look.name).on_hover_text(look.hint).clicked() {
                    look.apply(self, width);
                    cx.dirty = true;
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Set every setting for ready-made haze or smoke, scaled to this frame, keeping where it is; then adjust");
        ui.weak("In space: on the Render scene choose Dark surroundings, or the studio round the scene lights the gas. Lower Coverage leaves clumps with clear space between them, which is what gives a flight through it depth.");
        ui.horizontal(|ui| {
            ui.label("File");
            cx.dirty |= ui
                .add(egui::TextEdit::singleline(&mut self.file).hint_text("none: its shape and noise"))
                .on_hover_text("A NanoVDB file (.nvdb, uncompressed, its density grid as 32-bit floats) that fills the box in place of its shape and noise; relative to the project or absolute")
                .changed();
            if ui.button("Choose…").clicked() {
                cx.ask(super::Request::ChooseVolumeFile);
            }
            if !self.file.is_empty() && ui.button("Clear").clicked() {
                self.file.clear();
                cx.dirty = true;
            }
        });
        if !self.file.is_empty() {
            match veylvik_scene::volume_grid(&self.file) {
                Some(grid) => {
                    let [x, y, z] = grid.voxels;
                    ui.horizontal(|ui| {
                        ui.weak(format!(
                            "{x} x {y} x {z} voxels fill the box; Shape and Noise are not used."
                        ));
                        if ui
                            .button("Fit the box")
                            .on_hover_text("Give the box the file's proportions, keeping its width")
                            .clicked()
                        {
                            crate::volume_import::fit_to_grid(self, &grid);
                            cx.dirty = true;
                        }
                    });
                }
                None => {
                    ui.weak("The file is not read yet (or could not be: see the messages).");
                }
            }
        }
        cx.dirty |= kind(
            ui,
            "Shape",
            &mut self.shape,
            &[(Box, "Box"), (Sphere, "Sphere"), (Ground, "Ground mist")],
        );
        cx.dirty |= crate::animation::colour_track(ui, "Colour", &mut self.colour, cx.time);
        cx.dirty |= placement(ui, &mut self.placement, cx);
    }
}
impl Inspect for veylvik_document::nodes::Flutter3d {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("Waves through everything on its Scene input, like a banner in wind. Give flat shapes enough Detail to bend smoothly; particles born on them ride the waves.");
    }
}
impl Inspect for veylvik_document::nodes::Fracture3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use veylvik_document::nodes::FractureSplit::*;
        ui.weak("Breaks the solids on its Scene input into closed pieces. They stay in place until a Rigid bodies node lets them fall.");
        cx.dirty |= kind(
            ui,
            "Split",
            &mut self.split,
            &[
                (Pieces, "Into shards"),
                (Letters, "Into letters"),
                (LettersThenPieces, "Letters, then shards"),
            ],
        );
        // Whole numbers, not animatable settings: shown here, not as rows.
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.split != Letters, |ui| {
                ui.label("Pieces");
                cx.dirty |= ui
                    .add(egui::DragValue::new(&mut self.pieces).range(2..=512))
                    .on_hover_text("About how many shards each solid or letter breaks into")
                    .changed();
            });
            ui.label("Seed");
            cx.dirty |= ui.add(egui::DragValue::new(&mut self.seed)).changed();
            if ui
                .button("Another")
                .on_hover_text("Break it another way")
                .clicked()
            {
                self.seed = self.seed.wrapping_add(1);
                cx.dirty = true;
            }
        });
        cx.dirty |= ui
            .checkbox(&mut self.inside, "Inside look")
            .on_hover_text("The cut faces get a colour, roughness and glow of their own (gold outside, dark stone or glowing embers inside); else they look like the outside")
            .changed();
        if self.inside {
            cx.dirty |= crate::animation::colour_track(
                ui,
                "Inside colour",
                &mut self.inside_colour,
                cx.time,
            );
        }
    }
}
impl Inspect for veylvik_document::nodes::RigidBodies3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("From Start on, the solids on its Scene input fall, collide and pile up; before it they move as their scene says. Shapes on Colliders are hit but never moved. Settings are read once, at Start.");
        ui.horizontal(|ui| {
            cx.dirty |= ui.checkbox(&mut self.floor, "Floor").changed();
            ui.label("Detail");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.detail).range(4..=256))
                .on_hover_text("The most collision balls standing in for one piece: more follow its shape more closely and cost more")
                .changed();
            ui.label("Seed");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.seed))
                .on_hover_text("Which random turns Spin gives")
                .changed();
        });
        if let Some(status) = cx.flock_bake {
            ui.weak(status);
            ui.horizontal(|ui| {
                if ui
                    .button(if self.bake.is_empty() { "Bake" } else { "Bake again" })
                    .on_hover_text("Works the motion out over the whole composition once and writes it to a file beside the project; it is read from there from now on, exactly as it is")
                    .clicked()
                {
                    cx.ask(super::Request::BakeSimulation(true));
                }
                if !self.bake.is_empty()
                    && ui
                        .button("Simulate again")
                        .on_hover_text("Stops reading the bake (the file stays) and simulates")
                        .clicked()
                {
                    cx.ask(super::Request::BakeSimulation(false));
                }
            });
        }
    }
}
impl Inspect for veylvik_document::nodes::Cloth3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use veylvik_document::nodes::ClothPin::*;
        ui.weak("From Start on, the planes and image cards on its Scene input are cloth: they hang, drape over the other solids and the Colliders, fold and blow in the wind. Settings are read once, at Start.");
        match cx.sheets_and_solids {
            Some((0, 0, _)) | Option::None => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Nothing to make cloth of: connect a scene with a plane or an image card.",
                );
            }
            Some((0, _, _)) => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Nothing here becomes cloth: only planes and image cards do. Solids stay solid, and the cloth drapes over them.",
                );
            }
            _ => {}
        }
        if cx
            .sheets_and_solids
            .is_some_and(|(_, _, unturned)| unturned > 0)
            && ui
                .button("Lay it flat to drape")
                .on_hover_text("Makes the 3D shapes on its Scene input that are not turned yet planes lying nearly flat, so the cloth falls on its face and drapes over what is below (an upright sheet lands on its edge and crumples)")
                .clicked()
        {
            cx.ask(super::Request::LayClothFlat);
        }
        cx.dirty |= kind(
            ui,
            "Pin",
            &mut self.pin,
            &[
                (None, "Nothing: it falls"),
                (TopEdge, "Top edge: a curtain"),
                (TopCorners, "Top corners: on a line"),
                (LeftEdge, "Left edge: a flag"),
                (Corners, "All four corners"),
                (AllEdges, "Every edge: a drum skin"),
            ],
        );
        ui.horizontal(|ui| {
            cx.dirty |= ui
                .checkbox(&mut self.self_collision, "Keep off itself")
                .on_hover_text(
                    "Folds lie on each other instead of passing through; costs a little more",
                )
                .changed();
            cx.dirty |= ui.checkbox(&mut self.floor, "Floor").changed();
        });
        ui.horizontal(|ui| {
            ui.label("Detail");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.detail).range(8..=160))
                .on_hover_text("Points across a sheet's longer side: more fold finer and cost more")
                .changed();
            ui.label("Seed");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.seed))
                .on_hover_text("Which gusts")
                .changed();
        });
        if let Some(status) = cx.flock_bake {
            ui.weak(status);
            ui.horizontal(|ui| {
                if ui
                    .button(if self.bake.is_empty() { "Bake" } else { "Bake again" })
                    .on_hover_text("Works the motion out over the whole composition once and writes it to a file beside the project; it is read from there from now on, exactly as it is")
                    .clicked()
                {
                    cx.ask(super::Request::BakeSimulation(true));
                }
                if !self.bake.is_empty()
                    && ui
                        .button("Simulate again")
                        .on_hover_text("Stops reading the bake (the file stays) and simulates")
                        .clicked()
                {
                    cx.ask(super::Request::BakeSimulation(false));
                }
            });
        }
    }
}
impl Inspect for veylvik_document::nodes::Fluid3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use veylvik_document::nodes::FluidSource::*;
        ui.weak("From Start on, the closed solids on its Scene input are liquid in their own look: filled with it, or pouring it out. It flows over the other solids and the Colliders. Settings are read once, at Start.");
        cx.dirty |= kind(
            ui,
            "Source",
            &mut self.source,
            &[
                (Fill, "Fill: each solid turns to liquid"),
                (Pour, "Pour: each solid pours it out"),
            ],
        );
        ui.horizontal(|ui| {
            cx.dirty |= ui.checkbox(&mut self.floor, "Floor").changed();
            ui.label("Smooth");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.smooth).range(0..=8))
                .on_hover_text("Rounds of smoothing on the liquid's surface")
                .changed();
            ui.label("Seed");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.seed))
                .on_hover_text("Which droplets pour first")
                .changed();
        });
        // Droplet is in pixels: small for a large frame, the liquid breaks into beads
        // and takes far longer to work out. The line is always there (warning when the
        // droplet is small), so typing a droplet never moves the field being typed in.
        let suits = crate::node_palette::FLUID_DROPLET * cx.frame[0] as f32 / 1920.0;
        let small = self
            .droplet
            .at(cx.time)
            .is_ok_and(|d| d < 0.75 * suits && suits >= 4.0);
        let line = format!(
            "For a {} pixel wide frame a Droplet of about {suits:.0} keeps it flowing as one liquid; much smaller beads and works out slowly.",
            cx.frame[0]
        );
        if small {
            ui.colored_label(ui.visuals().warn_fg_color, line);
        } else {
            ui.weak(line);
        }
        if let Some(status) = cx.flock_bake {
            ui.weak(status);
            ui.horizontal(|ui| {
                if ui
                    .button(if self.bake.is_empty() { "Bake" } else { "Bake again" })
                    .on_hover_text("Works the motion out over the whole composition once and writes it to a file beside the project; it is read from there from now on, exactly as it is")
                    .clicked()
                {
                    cx.ask(super::Request::BakeSimulation(true));
                }
                if !self.bake.is_empty()
                    && ui
                        .button("Simulate again")
                        .on_hover_text("Stops reading the bake (the file stays) and simulates")
                        .clicked()
                {
                    cx.ask(super::Request::BakeSimulation(false));
                }
            });
        }
    }
}
impl Inspect for MergeScenes {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("Combines up to eight scenes; depth decides what is in front.");
    }
}
/// A row choosing a 3D object to aim at, or none.
/// What an object keeps its front turned towards: the camera, a light or another object.
fn face_row(
    ui: &mut egui::Ui,
    aim_at: &mut Option<veylvik_document::NodeId>,
    cx: &mut InspectCx<'_>,
) {
    ui.horizontal(|ui| {
        ui.add_sized([88., 22.], egui::Label::new("Face"));
        let shown = match *aim_at {
            None => "Its own rotation".to_string(),
            Some(id) => cx
                .things
                .iter()
                .find(|(o, _)| *o == id)
                .map_or("Missing object".into(), |(_, label)| label.clone()),
        };
        egui::ComboBox::from_id_salt("face")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                cx.dirty |= ui
                    .selectable_value(aim_at, None, "Its own rotation")
                    .on_hover_text("Turn it with the rotation above")
                    .changed();
                for (id, label) in cx.things.iter().filter(|(id, _)| *id != cx.node_id) {
                    cx.dirty |= ui.selectable_value(aim_at, Some(*id), label).changed();
                }
            })
            .response
            .on_hover_text("Keep its front turned towards this camera, light or object wherever both move; the rotation above is then not used");
    });
}
fn aim_row(
    ui: &mut egui::Ui,
    aim_at: &mut Option<veylvik_document::NodeId>,
    cx: &mut InspectCx<'_>,
    what: &str,
) {
    ui.horizontal(|ui| {
        ui.add_sized([88., 22.], egui::Label::new("Aim at"));
        let shown = match *aim_at {
            None => "Its own rotation".to_string(),
            Some(id) => cx
                .things
                .iter()
                .find(|(o, _)| *o == id)
                .map_or("Missing object".into(), |(_, label)| label.clone()),
        };
        egui::ComboBox::from_id_salt("aim_at")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                cx.dirty |= ui
                    .selectable_value(aim_at, None, "Its own rotation")
                    .on_hover_text("Turn it with the rotation above")
                    .changed();
                for (id, label) in cx.things.iter().filter(|(id, _)| *id != cx.node_id) {
                    cx.dirty |= ui.selectable_value(aim_at, Some(*id), label).changed();
                }
            })
            .response
            .on_hover_text(format!(
                "Keep the {what} pointed at this object (or at the middle of what a 3D transform moves, or a marker) wherever both move; the rotation above is then not used"
            ));
    });
}
impl Inspect for Camera3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Untouched, the camera sees exactly the 2D frame at depth 0. Move and turn it from there.");
        // Its position counts from that home view, not from the frame: say how far that is.
        if let (
            veylvik_document::Scalar::Constant { value: focal },
            veylvik_document::Scalar::Constant { value: sensor },
        ) = (&self.focal_length, &self.sensor_width)
        {
            let home = veylvik_scene::home_distance(cx.frame[0], *focal, *sensor);
            ui.weak(format!(
                "Position counts from this home view, {home:.0} px in front of the frame: z 0 is there, z {:.0} is on the frame.",
                -home
            ));
        }
        ui.add_enabled_ui(!self.orbit.is_some_and(|o| o.enabled), |ui| {
            cx.dirty |= placement(ui, &mut self.placement, cx);
        });
        aim_row(ui, &mut self.aim_at, cx, "camera");
        super::camera_orbit::controls(self, ui, cx);
        ui.weak("Only what is in the scene turns and moves with the camera. A sky or backdrop composited outside the scene stays fixed to the screen: put it in an Environment with Background on.");
        ui.horizontal(|ui| {
            ui.add_sized([88., 22.], egui::Label::new("Focus on"));
            let name = |id: Option<veylvik_document::NodeId>| match id {
                None => "Focus distance".to_string(),
                Some(id) => cx
                    .targets
                    .iter()
                    .find(|(o, _)| *o == id)
                    .map_or("Missing object".into(), |(_, label)| label.clone()),
            };
            egui::ComboBox::from_id_salt("focus_on")
                .selected_text(name(self.focus_on))
                .show_ui(ui, |ui| {
                    cx.dirty |= ui
                        .selectable_value(&mut self.focus_on, None, "Focus distance")
                        .on_hover_text("Focus at Focus distance; 0 focuses on whatever is at the frame centre")
                        .changed();
                    for (id, label) in cx.targets {
                        cx.dirty |= ui
                            .selectable_value(&mut self.focus_on, Some(*id), label)
                            .changed();
                    }
                })
                .response
                .on_hover_text("Keep this object sharp wherever it and the camera move (depth of field needs an F-stop above 0)");
            if ui
                .button("Pick in viewer")
                .on_hover_text("Click an object in the viewer to focus on it")
                .clicked()
            {
                cx.ask(super::Request::PickFocus);
            }
        });
    }
}
impl Inspect for Light3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use LightKind::*;
        cx.dirty |= kind(
            ui,
            "Light",
            &mut self.kind,
            &[
                (Point, "Point"),
                (Spot, "Spot"),
                (Sun, "Sun"),
                (Area, "Area"),
            ],
        );
        cx.dirty |= ui
            .checkbox(&mut self.shadows, "Shadows")
            .on_hover_text("Cast shadows from this light (up to four lights per scene); Softness blurs their edges")
            .changed();
        cx.dirty |= crate::animation::colour_track(ui, "Colour", &mut self.colour, cx.time);
        if self.kind == Sun && self.aim_at.is_none() {
            // A sun's light is parallel: where it stands changes nothing, only where it points.
            ui.weak("A sun shines the same everywhere: only its Rotation counts, not its Position. It points along -z (from the camera into the scene) until it is turned, or set Aim at to have it shine from where it stands towards an object.");
        }
        cx.dirty |= placement(ui, &mut self.placement, cx);
        aim_row(ui, &mut self.aim_at, cx, "light");
    }
}
impl Inspect for veylvik_document::nodes::MatchGrain {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Adds grain like the plate's to a clean image, such as 3D over footage. Connect the footage to Plate, then measure.");
        if ui
            .add_enabled(cx.plated, egui::Button::new("Measure from plate"))
            .on_hover_text("Measure the plate's grain at this frame: its strength in shadows, midtones and highlights, colour and size")
            .clicked()
        {
            cx.ask(super::Request::MeasureGrain);
        }
    }
}
impl Inspect for veylvik_document::nodes::Model3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        let name = std::path::Path::new(&self.model)
            .file_name()
            .map_or("No model chosen".to_string(), |n| {
                n.to_string_lossy().into_owned()
            });
        ui.horizontal(|ui| {
            ui.label(name).on_hover_text(&self.model);
            if ui
                .button("Choose model file…")
                .on_hover_text("A glTF 2.0 model (.glb, or .gltf with its files) or a USD scene (.usd, .usda, .usdc, .usdz)")
                .clicked()
            {
                cx.ask(super::Request::ChooseModel);
            }
        });
        // The file's cameras, read on import.
        if !self.cameras.is_empty() {
            let names: Vec<&str> = self.cameras.iter().map(|c| c.name.as_str()).collect();
            ui.weak(format!(
                "Brings {} camera{} from the file ({}): Render scene films through them by number, counting cameras in the scene's node order; they move with this model and play with its animation.",
                names.len(),
                if names.len() == 1 { "" } else { "s" },
                names.join(", ")
            ));
            if ui
                .small_button("Leave the file's cameras out")
                .on_hover_text("Forget the cameras read from the file; choosing the model file again reads them again")
                .clicked()
            {
                self.cameras.clear();
                cx.dirty = true;
            }
        }
        // The file's own animations, read on import; a model added another way (MCP, a
        // script) lists them from the file as it is loaded, and keeps them once one is picked.
        let listed: Vec<veylvik_document::nodes::ModelClip> = if self.clips.is_empty() {
            cx.inputs
                .model(&self.model)
                .map(|model| {
                    model
                        .clips
                        .iter()
                        .take(veylvik_document::nodes::MAX_MODEL_CLIPS)
                        .map(|c| veylvik_document::nodes::ModelClip {
                            name: c.name.chars().take(256).collect(),
                            seconds: c.seconds(),
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            self.clips.clone()
        };
        if !listed.is_empty() {
            ui.horizontal(|ui| {
                ui.label("Animation");
                let shown = match self.clip {
                    0 => "None (at rest)".to_string(),
                    n => listed
                        .get(n as usize - 1)
                        .map_or("Missing animation".into(), |c| format!("{} ({:.1} s)", c.name, c.seconds)),
                };
                let before = self.clip;
                egui::ComboBox::from_id_salt("model-clip")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.clip, 0, "None (at rest)");
                        for (k, c) in listed.iter().enumerate() {
                            ui.selectable_value(&mut self.clip, k as u32 + 1, format!("{} ({:.1} s)", c.name, c.seconds));
                        }
                    })
                    .response
                    .on_hover_text("Play one of the file's animations: its parts move, turn and scale as the file keys them (skinned characters and shape morphs are not played)");
                if self.clip != before {
                    self.clips = listed.clone();
                    cx.dirty = true;
                }
                if self.clip > 0 {
                    cx.dirty |= ui
                        .checkbox(&mut self.clip_loop, "Loop")
                        .on_hover_text("Round and round; unticked, it holds its last pose once it ends")
                        .changed();
                }
            });
        }
        cx.dirty |= look(ui, &mut self.look, cx);
        cx.dirty |= placement(ui, &mut self.placement, cx);
        face_row(ui, &mut self.aim_at, cx);
    }
}
impl Inspect for PointCloud {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.label(format!("{} points", self.points.len()));
        ui.weak("Shown as dots in the 3D viewer. Select a 3D object and click a dot to put the object there.");
    }
}
impl Inspect for Environment3d {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Connect a panorama (an HDR or EXR sky, any image or footage) to light and reflect in the scene; without one the studio is used.");
        cx.dirty |= ui
            .checkbox(&mut self.background, "Show as backdrop")
            .on_hover_text("Also fill the sky behind the objects; Blur softens it")
            .changed();
        cx.dirty |= ui
            .checkbox(&mut self.frame, "A frame of the shot")
            .on_hover_text("The image is ordinary footage, not a panorama: the top of the picture lights from above, the bottom from below and the sides from the sides, so 3D put into footage takes the shot's own light")
            .changed();
    }
}
impl Inspect for RenderScene {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.label(egui::RichText::new("3D scene to 2D image").strong()).on_hover_text("Only objects inside the Scene input respond to its camera. Images merged after this render are screen-fixed overlays.");
        ui.menu_button("Add surround lighting", |ui| {
            for (warm, label) in [(false, "Neutral studio"), (true, "Warm product studio")] {
                if ui.button(label).on_hover_text("Add four editable softboxes around the scene for reflections throughout a full orbit; preserves current lights").clicked() {
                    cx.ask(super::Request::SurroundLights { warm }); ui.close();
                }
            }
        });
        if ui
            .button("Dark surroundings (space)")
            .on_hover_text("Without an Environment the scene stands in a studio whose light fills any gas; this adds one that gives no light, so only the scene's own lights and glowing gas light it")
            .clicked()
        {
            cx.ask(super::Request::DarkSurroundings);
        }
        ui.weak("Films the scene on its Scene input. Camera 1 is the first camera in the scene; 0 is the home view that matches 2D. Occlusion shades the environment light where surfaces meet, so objects sit on the floor (0 = off).");
        use veylvik_document::nodes::ScenePass;
        // One choice of what it outputs: the picture, its depth, or another render pass.
        let outputs: [(Option<ScenePass>, &str, &str); 7] = [
            (Some(ScenePass::Picture), "Picture", "The lit picture"),
            (
                None,
                "Depth",
                "Each pixel's distance from the camera, for the Depth input of Particles or a Lens blur",
            ),
            (
                Some(ScenePass::Normals),
                "Normals",
                "Which way each surface faces, in the scene's frame (x right, y down, z towards the viewer), -1 to 1: for relighting",
            ),
            (
                Some(ScenePass::Position),
                "Position",
                "Where each surface is in the scene, in scene units: for placing things and masks in 3D",
            ),
            (
                Some(ScenePass::Motion),
                "Motion",
                "How far each surface moves on screen to the next frame (red, green) and from the last (blue, alpha), in pixels, x right and y up: for motion blur in compositing",
            ),
            (
                Some(ScenePass::Objects),
                "Objects",
                "Cryptomatte: each pixel's two most covering objects and their shares, named by the nodes' labels: pick objects into mattes",
            ),
            (
                Some(ScenePass::ObjectsMore),
                "Objects, third and fourth",
                "Cryptomatte: each pixel's third and fourth most covering objects",
            ),
        ];
        let current = if self.depth { None } else { Some(self.pass) };
        let shown = outputs
            .iter()
            .find(|o| o.0 == current)
            .map_or("Picture", |o| o.1);
        ui.horizontal(|ui| {
            ui.label("Output");
            egui::ComboBox::from_id_salt("render-scene-output")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (output, label, hint) in outputs {
                        if ui
                            .selectable_label(current == output, label)
                            .on_hover_text(hint)
                            .clicked()
                            && current != output
                        {
                            self.depth = output.is_none();
                            self.pass = output.unwrap_or(ScenePass::Picture);
                            cx.dirty = true;
                        }
                    }
                });
        });
        if !self.shows_picture() {
            if !self.depth {
                ui.weak("Made from 16 rays through each pixel, without lighting, lens blur or motion blur. Export it in a layered EXR, or use it in the graph.");
            }
            return;
        }
        use veylvik_document::nodes::SceneQuality;
        cx.dirty |= kind(
            ui,
            "Quality",
            &mut self.quality,
            &[
                (SceneQuality::Preview, "Preview"),
                (SceneQuality::PathTraced, "Path traced"),
            ],
        );
        if self.quality != SceneQuality::PathTraced {
            cx.dirty |= ui
                .checkbox(&mut self.half_volumes, "Volumes at half resolution")
                .on_hover_text("Steps through smoke, mist and nebulae at half the resolution and brings them back up along objects' edges: about four times faster for volumes, and gas rarely shows the difference. Stars, particles and objects stay sharp")
                .changed();
            return;
        }
        ui.horizontal(|ui| {
            ui.label("Samples");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.samples).range(1..=16384).speed(1.0))
                .on_hover_text("Paths through each pixel: more is cleaner and slower. With Denoise, 16 to 64 is usually enough; motion blur shares them between its moments")
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("Bounces");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.bounces).range(0..=16).speed(0.05))
                .on_hover_text("How many times light bounces after the first surface: more lights corners and lets reflections show reflections")
                .changed();
        });
        cx.dirty |= ui
            .checkbox(&mut self.denoise, "Denoise")
            .on_hover_text("Smooth away the noise left after the paths, keeping edges, textures and shadows. Turn it off for close-ups of sparkling detail such as car paint flakes, and raise Samples")
            .changed();
        ui.weak("Path traced: surfaces reflect one another, area lights cast soft shadows and light bounces between surfaces. It takes longer than Preview; the Preview quality is the quick look at the same framing and light.");
    }
}
impl Inspect for veylvik_document::nodes::ParticleInstances {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Puts a copy of the objects connected to Scene at every particle of the Particles node connected to Particles. Merge it into a scene and film it with Render scene.");
        cx.dirty |= ui
            .checkbox(&mut self.tumble, "Tumble")
            .on_hover_text("Each copy starts turned every way at random; unticked, all start as the object is. They turn at the particles' Spin either way")
            .changed();
    }
}
impl Inspect for veylvik_document::nodes::CameraProjection {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Casts the picture on Image through the Camera onto the objects on Scene: lay footage back onto rough geometry of the place and film it again from elsewhere.");
        cx.dirty |= ui
            .checkbox(&mut self.lit, "Lit by the scene")
            .on_hover_text("The picture becomes the surfaces' colour and takes the scene's lights; unticked it shows as it is")
            .changed();
        cx.dirty |= ui
            .checkbox(&mut self.hold, "Hold the camera")
            .on_hover_text("The projecting camera stays where it was at Hold time, while the picture is whatever Image gives: connect a still or a held frame to project one moment")
            .changed();
        cx.dirty |= ui
            .checkbox(&mut self.hide_unseen, "Leave out what the camera did not see")
            .on_hover_text("Parts outside the camera's view or turned away from it are left out; unticked they keep their own look")
            .changed();
    }
}
impl Inspect for veylvik_document::nodes::GaussianSplats {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("A scanned place or object as Gaussian splats, from a .ply or .splat file. Merge it into a scene and film it with Render scene; turn it with Placement if it comes in turned.");
        ui.horizontal(|ui| {
            ui.label("File");
            cx.dirty |= ui
                .add(egui::TextEdit::singleline(&mut self.file).hint_text("scan.ply"))
                .on_hover_text(
                    "The splat file (.ply or .splat), relative to the project or absolute",
                )
                .changed();
            if ui.button("Choose…").clicked() {
                cx.ask(super::Request::ChooseSplats);
            }
        });
        cx.dirty |= placement(ui, &mut self.placement, cx);
    }
}
