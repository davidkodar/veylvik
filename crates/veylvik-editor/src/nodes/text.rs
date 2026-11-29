//! Text is edited by `editable_text`, which needs the whole editor context; here only its
//! outline (fill and stroke).
#[allow(unused_imports)]
use super::{Inspect, InspectCx};
#[allow(unused_imports)]
use crate::{animation, media_controls, shape_animation};
use eframe::egui;

impl Inspect for veylvik_document::nodes::Text {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        super::vector::outline_controls(
            ui,
            cx,
            "text",
            &mut self.fill,
            &self.stroke_width,
            &mut self.line,
            Some(&mut self.stroke_color),
        );
    }
}
