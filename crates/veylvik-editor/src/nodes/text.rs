//! Text is edited by `editable_text`, which needs the whole editor context; here only its
//! outline (fill, stroke, dashes and trim), on the Style tab.
#[allow(unused_imports)]
use super::{Inspect, InspectCx};
#[allow(unused_imports)]
use crate::{animation, media_controls, shape_animation};
use eframe::egui;

impl Inspect for veylvik_document::nodes::Text {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        if !crate::editable_text::on_style_tab(ui) {
            return;
        }
        ui.separator();
        ui.strong("Outline");
        super::vector::outline_controls(
            ui,
            cx,
            "text",
            &mut self.fill,
            &self.stroke_width,
            &mut self.line,
            Some(&mut self.stroke_color),
        );
        // The amounts, keyable: a Text shows its own rows rather than every setting.
        for (name, min, max, unit) in veylvik_document::nodes::SHAPE_SETTINGS {
            if name == "opacity" {
                continue;
            }
            use veylvik_document::nodes::NodeOp;
            let label = crate::names::setting(name, unit);
            if let Some(scalar) = self.scalar_mut(name) {
                cx.dirty |= animation::scalar(ui, &label, scalar, min..=max, cx.time);
            }
        }
    }
}
