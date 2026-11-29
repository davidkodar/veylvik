//! Inspector controls for a Shapes node: its list of shapes, each with its fill, stroke,
//! trim and opacity, and buttons to add, reorder and remove shapes.
use super::{Inspect, InspectCx};
use crate::animation;
use eframe::egui;
use veylvik_document::nodes::{MAX_SHAPES, SHAPE_SETTINGS, Shape};
use veylvik_document::vector::PathMask;

impl Inspect for veylvik_document::nodes::Shapes {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        let [width, height] = cx.frame;
        let middle = [width as f32 * 0.5, height as f32 * 0.5];
        let side = width.min(height) as f32 * 0.2;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} of {MAX_SHAPES} shapes", self.shapes.len()));
            let room = self.shapes.len() < MAX_SHAPES;
            if ui
                .add_enabled(room, egui::Button::new("Add rectangle"))
                .clicked()
            {
                let n = self.shapes.len() + 1;
                self.shapes.push(Shape::filled(
                    format!("Rectangle {n}"),
                    PathMask::rectangle(middle, [side, side], 0.0),
                    [1.0; 4],
                ));
                cx.dirty = true;
            }
            if ui
                .add_enabled(room, egui::Button::new("Add ellipse"))
                .clicked()
            {
                let n = self.shapes.len() + 1;
                self.shapes.push(Shape::filled(
                    format!("Ellipse {n}"),
                    PathMask::ellipse(middle, [side, side]),
                    [1.0; 4],
                ));
                cx.dirty = true;
            }
        });
        ui.weak("Shapes lie over one another first to last. Trim draws part of each outline, fill and stroke alike; key it to draw a shape on.");
        let mut action = None;
        let count = self.shapes.len();
        for (i, shape) in self.shapes.iter_mut().enumerate() {
            let title = if shape.label.is_empty() {
                format!("Shape {}", i + 1)
            } else {
                shape.label.clone()
            };
            egui::CollapsingHeader::new(title)
                .id_salt(("shape", i))
                .show(ui, |ui| {
                    let editing = crate::handles::editing_shape(ui.ctx()) == i;
                    if ui
                        .selectable_label(editing, "Edit its points in the viewer")
                        .clicked()
                    {
                        crate::handles::edit_shape(ui.ctx(), i);
                    }
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        cx.dirty |= ui
                            .add(egui::TextEdit::singleline(&mut shape.label).desired_width(140.0))
                            .changed();
                        if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                            action = Some((i, -1));
                        }
                        if ui
                            .add_enabled(i + 1 < count, egui::Button::new("Down"))
                            .clicked()
                        {
                            action = Some((i, 1));
                        }
                        if ui.button("Remove").clicked() {
                            action = Some((i, 0));
                        }
                    });
                    ui.label("Fill colour (linear RGB and opacity)");
                    cx.dirty |= animation::color(ui, &mut shape.fill_color);
                    super::vector::outline_controls(
                        ui,
                        cx,
                        &format!("shape-{i}"),
                        &mut shape.fill,
                        &shape.stroke_width,
                        &mut shape.line,
                        Some(&mut shape.stroke_color),
                    );
                    for (name, min, max, unit) in SHAPE_SETTINGS {
                        let label = crate::names::setting(name, unit);
                        let scalar = shape.setting_mut(name).unwrap();
                        cx.dirty |= animation::scalar(ui, &label, scalar, min..=max, cx.time);
                    }
                });
        }
        match action {
            Some((i, 0)) => {
                self.shapes.remove(i);
                cx.dirty = true;
            }
            Some((i, step)) => {
                self.shapes.swap(i, (i as isize + step) as usize);
                cx.dirty = true;
            }
            None => {}
        }
    }
}

impl Inspect for veylvik_document::nodes::Growth {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        // The counts are whole numbers, not animatable settings: shown here, not as rows.
        ui.horizontal(|ui| {
            ui.label("Generations");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.generations).range(1..=10))
                .changed();
            ui.label("Branches");
            cx.dirty |= ui
                .add(egui::DragValue::new(&mut self.branches).range(1..=4))
                .on_hover_text("Children at each fork")
                .changed();
        });
        // More tips than can be drawn: fewer branches until it fits.
        while self.tips() > veylvik_document::nodes::MAX_TIPS && self.branches > 1 {
            self.branches -= 1;
        }
        ui.horizontal(|ui| {
            ui.label("Seed");
            cx.dirty |= ui.add(egui::DragValue::new(&mut self.seed)).changed();
            if ui
                .button("Another")
                .on_hover_text("Branch another way")
                .clicked()
            {
                self.seed = self.seed.wrapping_add(1);
                cx.dirty = true;
            }
        });
        ui.label("Colour (linear RGB and opacity)");
        cx.dirty |= animation::color(ui, &mut self.color);
        ui.weak(format!(
            "{} tips. Key Growth from 0 to 1 to grow it: the generations grow one after another.",
            self.tips()
        ));
    }
}
