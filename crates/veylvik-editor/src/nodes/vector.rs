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
        } = self;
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
