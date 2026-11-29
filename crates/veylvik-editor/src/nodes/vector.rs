//! Inspector controls for vector path masks.
#[allow(unused_imports)]
use super::{Inspect, InspectCx};
#[allow(unused_imports)]
use crate::{animation, media_controls, shape_animation};
use eframe::egui;
use std::time::Duration;

impl Inspect for veylvik_document::nodes::Path {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        let veylvik_document::nodes::Path {
            geometry,
            tracked_at,
            fill,
            stroke_width,
            line,
            ..
        } = self;
        // What is drawn: the inside, the outline as a line, or both. The amounts (width,
        // dashes, trim) are the sliders below and can be keyed to draw a line on.
        ui.horizontal(|ui| {
            cx.dirty |= ui
                .checkbox(fill, "Fill")
                .on_hover_text("Cover the inside; off, only the stroke is drawn")
                .changed();
            let stroked =
                stroke_width.at(cx.time).is_ok_and(|w| w > 0.0) || stroke_width.keys().is_some();
            if stroked {
                ui.label("Caps");
                egui::ComboBox::from_id_salt("path-caps")
                    .selected_text(line.caps.label())
                    .show_ui(ui, |ui| {
                        for cap in veylvik_document::vector::LineCap::ALL {
                            cx.dirty |= ui
                                .selectable_value(&mut line.caps, cap, cap.label())
                                .changed();
                        }
                    });
                ui.label("Corners");
                egui::ComboBox::from_id_salt("path-joins")
                    .selected_text(line.joins.label())
                    .show_ui(ui, |ui| {
                        for join in veylvik_document::vector::LineJoin::ALL {
                            cx.dirty |= ui
                                .selectable_value(&mut line.joins, join, join.label())
                                .changed();
                        }
                    });
            }
        });
        if !*fill
            && stroke_width.at(cx.time).is_ok_and(|w| w <= 0.0)
            && stroke_width.keys().is_none()
        {
            ui.weak("Nothing is drawn: turn Fill on or give it a Stroke width.");
        }
        ui.weak("Trim start and end draw part of each outline; key them to draw a line on. Dash and Gap break the stroke into dashes.");
        // On a Planar track the mask rides the surface; its handles show it where it is seen,
        // so it can be drawn and corrected on any frame.
        if cx.wired.contains_key("track") {
            let from = match tracked_at {
                Some(time) => match time.seconds() {
                    Ok(seconds) => format!(
                        "frame {}",
                        (seconds * cx.frame_rate.seconds().unwrap_or(24.0)).round() as i64
                    ),
                    Err(_) => "its frame".into(),
                },
                None => "the track's reference frame".into(),
            };
            ui.label(format!("Follows the planar track from {from}"));
            ui.weak(
                "The mask moves, turns, scales and leans with the tracked surface. Draw or correct it on any frame: the viewer shows it where it is, and its keys shape it on top of the track's motion where the track drifts.",
            );
            ui.add_space(4.0);
        } else {
            ui.weak("Connect a Planar track to the Track input to make this mask follow a tracked surface.");
        }
        {
            match shape_animation::edit(ui, geometry, cx.time) {
                Ok(true) => {
                    cx.dirty = true;
                    cx.preview_soon = true;
                    ui.ctx().request_repaint_after(Duration::from_millis(32));
                }
                Err(error) => cx.error = Some(error.to_string()),
                _ => {}
            }
        }
    }
}
