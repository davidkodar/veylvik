//! Inspector controls for filters and transforms.
#[allow(unused_imports)]
use super::{Inspect, InspectCx};
#[allow(unused_imports)]
use crate::{animation, media_controls, shape_animation};
use eframe::egui;

impl Inspect for veylvik_document::nodes::Blur {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.horizontal(|ui| {
            ui.label("Filter");
            egui::ComboBox::from_id_salt("blur-filter")
                .selected_text(self.filter.label())
                .show_ui(ui, |ui| {
                    for choice in veylvik_document::nodes::BlurFilter::ALL {
                        cx.dirty |= ui
                            .selectable_value(&mut self.filter, choice, choice.label())
                            .changed();
                    }
                });
        });
        ui.label("Gaussian is smooth and round; box is fastest but squares bright points.");
    }
}
impl Inspect for veylvik_document::nodes::LensBlur {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.label("Round bokeh: lights brighter than Threshold bloom into discs.");
        ui.label("Animate Radius for a rack focus.");
    }
}
impl Inspect for veylvik_document::nodes::Morphology {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        {
            ui.label("Positive radius grows alpha; negative shrinks it.");
            ui.label("Square neighborhood, transparent borders, white mask output.");
        }
    }
}
impl Inspect for veylvik_document::nodes::Displace {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        {
            ui.label("Map red drives X, green drives Y.");
            ui.label("Mid-gray is neutral; alpha controls strength.");
        }
    }
}
impl Inspect for veylvik_document::nodes::Transform {}
impl Inspect for veylvik_document::nodes::Repeat {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        use veylvik_document::nodes::RepeatMode;
        ui.horizontal(|ui| {
            ui.label("Layout");
            egui::ComboBox::from_id_salt("repeat-mode")
                .selected_text(self.mode.label())
                .show_ui(ui, |ui| {
                    for mode in RepeatMode::ALL {
                        cx.dirty |= ui
                            .selectable_value(&mut self.mode, mode, mode.label())
                            .changed();
                    }
                });
        });
        match self.mode {
            RepeatMode::Grid => {
                ui.weak("Columns across and rows down, each a step from the one before.");
            }
            RepeatMode::Steps => {
                ui.weak("Each copy one step on from the last: turned and sized about the anchor, then moved by the step. A turn of 360 / count makes a ring; add a step for a spiral.");
            }
            RepeatMode::Path => {
                cx.dirty |= ui
                    .checkbox(&mut self.orient, "Orient")
                    .on_hover_text("Turn each copy to the path's direction where it sits")
                    .changed();
                if cx.is_wired("path") {
                    ui.weak("Copies spread over Spread of the path, slid along by Slide (key it and they march); each copy's anchor point sits on the path.");
                } else {
                    ui.weak("Connect a Path or Shapes node to Path to spread the copies along it.");
                }
            }
        }
    }
}
impl Inspect for veylvik_document::nodes::Affine {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        if cx.is_wired("path") {
            cx.dirty |= ui
                .checkbox(&mut self.turn, "Turn with path")
                .on_hover_text("Turn the layer to the path's direction as it travels")
                .changed();
            ui.weak("The pivot rides the path: key Along from 0 to 1 to travel the whole way (a closed outline goes round and round); X and Y offset it from the path.");
        } else {
            ui.weak("Connect a Path or Shapes node to Path and the layer travels along it.");
        }
        if cx.is_wired("parent") {
            ui.weak("Moves with its parent: this transform first, then the parent's.");
        } else {
            ui.weak("Connect another Affine transform to Parent and this layer moves with it.");
        }
    }
}

impl Inspect for veylvik_document::nodes::ContactShadow {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("Merge behind the layer so it sits on the surface: darkest at the edge, softer within Reach. Connect a material to Lighting to lean away from its lights; otherwise Angle sets the direction.");
    }
}
impl Inspect for veylvik_document::nodes::Shadow {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        cx.dirty |= crate::text_effects::shadow_controls(ui, self);
    }
}
impl Inspect for veylvik_document::nodes::LensDistortion {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.horizontal(|ui| {
            cx.dirty |= ui
                .selectable_value(&mut self.redistort, false, "Remove the lens")
                .on_hover_text("Straighten footage: lines bent by the lens come out straight")
                .changed();
            cx.dirty |= ui
                .selectable_value(&mut self.redistort, true, "Put the lens on")
                .on_hover_text(
                    "Bend 3D or graphics made in a straight frame the way the footage's lens does",
                )
                .changed();
        });
        cx.dirty |= ui
            .checkbox(&mut self.fill, "Fill the frame")
            .on_hover_text("Enlarge the picture just enough that the bend leaves no empty rim. Leave it off when the picture must line up with footage, as after a camera solve")
            .changed();
        ui.weak("Negative k1 is barrel distortion (wide lenses), positive is pincushion; k2 shapes the corners. Solve camera measures both and adds this node after Render scene.");
    }
}
impl Inspect for veylvik_document::nodes::Bloom {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("Bright light spreads as glow over its surroundings. Put it after the merge so titles light the background too; raise Threshold to keep it to the hottest highlights.");
    }
}
impl Inspect for veylvik_document::nodes::ZoomBlur {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("Streaks the picture away from a point, as flying fast towards it does. X and Y place the point; key Amount to speed up and slow down.");
    }
}
impl Inspect for veylvik_document::nodes::DiffractionSpikes {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("Rays from the brightest light, as a telescope gives a star. 4 points at 45 degrees looks like Hubble; 6 at 30 with Secondary 0.5 like JWST. Only light above Threshold makes rays: keep it above the ordinary picture.");
    }
}
impl Inspect for veylvik_document::nodes::LightWrap {
    fn inspect(&mut self, ui: &mut egui::Ui, _cx: &mut InspectCx<'_>) {
        ui.weak("The background's light spills onto the foreground's edges, so 3D or a cut-out subject sits in the shot. Connect the same background you merge it over afterwards.");
    }
}
impl Inspect for veylvik_document::nodes::Shader {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        cx.dirty |= crate::shader_editor::show(ui, cx.node_id, self);
        ui.horizontal(|ui| {
            ui.add_sized([88., 22.], egui::Label::new("Follow"));
            let shown = match self.follow {
                None => "Nothing".to_string(),
                Some(id) => cx
                    .things
                    .iter()
                    .find(|(o, _)| *o == id)
                    .map_or("Missing object".into(), |(_, label)| label.clone()),
            };
            egui::ComboBox::from_id_salt("shader-follow")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    cx.dirty |= ui.selectable_value(&mut self.follow, None, "Nothing").changed();
                    for (id, label) in cx.things {
                        cx.dirty |= ui.selectable_value(&mut self.follow, Some(*id), label).changed();
                    }
                })
                .response
                .on_hover_text("With a scene on the Scene input, the shader is told where this object is in the frame (follow) through the scene's first camera, so a flare or a glow stays on it as the camera moves");
        });
    }
}
impl Inspect for veylvik_document::nodes::GridWarp {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Drag the points in the viewer: the image under a point moves with it. View this node (Selected node) to see the mesh on the picture.");
        let (mut columns, mut rows) = (self.columns, self.rows);
        let sides = veylvik_document::nodes::GRID_SIDE;
        ui.horizontal(|ui| {
            ui.label("Points");
            ui.add(
                egui::DragValue::new(&mut columns)
                    .range(sides.clone())
                    .suffix(" across"),
            );
            ui.add(egui::DragValue::new(&mut rows).range(sides).suffix(" down"))
                .on_hover_text(
                    "A finer mesh allows smaller, more local moves; the warp so far is kept",
                );
        });
        if (columns, rows) != (self.columns, self.rows) {
            *self = self.resized(columns, rows);
            cx.dirty = true;
        }
        if ui
            .add_enabled(
                self.points.iter().any(|p| *p != [0.0; 2]),
                egui::Button::new("Reset the mesh"),
            )
            .on_hover_text("Put every point back, leaving the image as it was")
            .clicked()
        {
            self.points.fill([0.0; 2]);
            cx.dirty = true;
        }
    }
}
impl Inspect for veylvik_document::nodes::ShapeWarp {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        ui.weak("Put the start shape round the part to move, then shape the end shape where it should go. The picture inside follows; Reach is how far the surroundings stretch.");
        let mut end = crate::handles::editing_end_shape(ui.ctx());
        ui.horizontal(|ui| {
            ui.label("Edit in the viewer");
            let was = end;
            ui.selectable_value(&mut end, false, "Start shape");
            ui.selectable_value(&mut end, true, "End shape");
            if end != was {
                crate::handles::edit_end_shape(ui.ctx(), end);
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.to.keys.is_empty()
                        && self.from.keys.is_empty()
                        && self.to.commands != self.from.commands,
                    egui::Button::new("End shape like the start"),
                )
                .on_hover_text(
                    "Make the end shape a copy of the start shape, leaving the picture as it was",
                )
                .clicked()
            {
                self.to = self.from.clone();
                cx.dirty = true;
            }
        });
    }
}
/// The plugin's settings are drawn from its own description (see `ofx_inspector`).
impl Inspect for veylvik_document::nodes::OfxEffect {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        crate::ofx_inspector::inspect(self, ui, cx);
    }
}
