//! The Paint node's inspector: the brush the viewer paints with (kept for the session, not in the project), and the strokes laid so far, newest first, each removable.
use super::{Inspect, InspectCx};
use eframe::egui;
use veylvik_document::nodes::StrokeKind;

/// How long a new stroke shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Lifetime {
    /// Only on the frame it is painted on.
    #[default]
    ThisFrame,
    /// From the frame it is painted on to the end.
    FromHere,
    /// On every frame.
    Always,
}
impl Lifetime {
    const ALL: [Self; 3] = [Self::ThisFrame, Self::FromHere, Self::Always];
    /// What a stroke showing from `from` until `until` is, when it is one of these (a
    /// stroke for one frame runs to the next frame; any other span is none of them).
    fn of(
        from: Option<veylvik_document::Time>,
        until: Option<veylvik_document::Time>,
        frame_rate: veylvik_document::Time,
    ) -> Option<Self> {
        match (from, until) {
            (None, None) => Some(Self::Always),
            (Some(_), None) => Some(Self::FromHere),
            (Some(from), Some(until)) => {
                let frames =
                    (until.seconds().ok()? - from.seconds().ok()?) * frame_rate.seconds().ok()?;
                ((frames - 1.0).abs() < 1e-6).then_some(Self::ThisFrame)
            }
            (None, Some(_)) => None,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::ThisFrame => "This frame",
            Self::FromHere => "From here on",
            Self::Always => "All frames",
        }
    }
}
/// The brush the viewer paints with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Brush {
    pub kind: StrokeKind,
    pub size: f32,
    pub softness: f32,
    pub opacity: f32,
    pub colour: [f32; 3],
    pub lifetime: Lifetime,
    /// Where clone strokes copy from, relative to the brush, once a source is picked.
    pub offset: Option<[f32; 2]>,
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            kind: StrokeKind::Clone,
            size: 40.0,
            softness: 0.5,
            opacity: 1.0,
            colour: [1.0; 3],
            lifetime: Lifetime::default(),
            offset: None,
        }
    }
}
impl Brush {
    fn id() -> egui::Id {
        egui::Id::new("paint-brush")
    }
    pub(crate) fn get(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(Self::id())).unwrap_or_default()
    }
    pub(crate) fn set(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::id(), self));
    }
    /// The frames a stroke painted at `time` shows on: (from, until).
    pub(crate) fn span(
        &self,
        time: veylvik_document::Time,
        frame_rate: veylvik_document::Time,
    ) -> (
        Option<veylvik_document::Time>,
        Option<veylvik_document::Time>,
    ) {
        match self.lifetime {
            Lifetime::Always => (None, None),
            Lifetime::FromHere => (Some(time), None),
            Lifetime::ThisFrame => {
                let next = frame_rate.seconds().ok().and_then(|fps| {
                    let frame = (time.seconds().ok()? * fps).round() as i64;
                    veylvik_document::Time::at_frame(frame + 1, frame_rate).ok()
                });
                (Some(time), next)
            }
        }
    }
}

impl Inspect for veylvik_document::nodes::Paint {
    fn inspect(&mut self, ui: &mut egui::Ui, cx: &mut InspectCx<'_>) {
        let mut brush = Brush::get(ui.ctx());
        ui.weak(
            "Paint in the viewer with this node selected. Clone copies the picture from beside the brush: Ctrl-click where to copy from first. Reveal brings back the picture as it came in.",
        );
        ui.horizontal(|ui| {
            for kind in StrokeKind::ALL {
                ui.selectable_value(&mut brush.kind, kind, kind.label());
            }
        });
        egui::Grid::new("paint-brush")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Size");
                ui.add(
                    egui::Slider::new(&mut brush.size, 1.0..=400.0)
                        .logarithmic(true)
                        .suffix(" px"),
                );
                ui.end_row();
                ui.label("Softness");
                ui.add(egui::Slider::new(&mut brush.softness, 0.0..=1.0));
                ui.end_row();
                ui.label("Opacity");
                ui.add(egui::Slider::new(&mut brush.opacity, 0.0..=1.0));
                ui.end_row();
                // Always there (greyed unless painting), so choosing a kind never moves
                // the rows below it under the pointer.
                ui.label("Colour");
                ui.add_enabled_ui(brush.kind == StrokeKind::Paint, |ui| {
                    ui.color_edit_button_rgb(&mut brush.colour)
                })
                .response
                .on_disabled_hover_text(
                    "Paint strokes only: clone and reveal take the picture's colours",
                );
                ui.end_row();
                ui.label("New strokes show");
                ui.horizontal(|ui| {
                    for lifetime in Lifetime::ALL {
                        ui.selectable_value(&mut brush.lifetime, lifetime, lifetime.label());
                    }
                });
                ui.end_row();
            });
        if brush.kind == StrokeKind::Clone {
            match brush.offset {
                Some([x, y]) => ui.weak(format!(
                    "Copies from {:.0}, {:.0} px away. Ctrl-click to pick again.",
                    x, y
                )),
                None => ui.weak("Ctrl-click the picture where clone strokes copy from."),
            };
        }
        brush.set(ui.ctx());
        if cx.wired.contains_key("track") {
            ui.weak("Follows the planar track: strokes ride the tracked surface.");
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(match self.strokes.len() {
                1 => "1 stroke".to_owned(),
                n => format!("{n} strokes"),
            });
            if ui
                .add_enabled(
                    !self.strokes.is_empty(),
                    egui::Button::new("Remove the last"),
                )
                .clicked()
            {
                self.strokes.pop();
                cx.dirty = true;
                cx.preview_soon = true;
            }
        });
        let mut removed = None;
        egui::ScrollArea::vertical()
            .max_height(180.0)
            .show(ui, |ui| {
                for (n, stroke) in self.strokes.iter_mut().enumerate().rev() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{} · {:.0} px · {} points",
                            stroke.kind.label(),
                            stroke.size,
                            stroke.points.len()
                        ))
                        .on_hover_text("Size is in the frame the stroke was painted against (a tracked stroke: the track's first frame)");
                        // Each stroke keeps its own frames, changed here at any time.
                        let now = Lifetime::of(stroke.from, stroke.until, cx.frame_rate);
                        let mut chosen = now;
                        egui::ComboBox::from_id_salt(("paint-stroke-frames", n))
                            .selected_text(now.map_or("Some frames", Lifetime::label))
                            .show_ui(ui, |ui| {
                                for lifetime in Lifetime::ALL {
                                    ui.selectable_value(&mut chosen, Some(lifetime), lifetime.label());
                                }
                            });
                        if chosen != now
                            && let Some(lifetime) = chosen
                        {
                            let at = stroke.from.unwrap_or(cx.time);
                            (stroke.from, stroke.until) = Brush {
                                lifetime,
                                ..Brush::default()
                            }
                            .span(at, cx.frame_rate);
                            cx.dirty = true;
                            cx.preview_soon = true;
                        }
                        if ui.small_button("Remove").clicked() {
                            removed = Some(n);
                        }
                    });
                }
            });
        if let Some(n) = removed {
            self.strokes.remove(n);
            cx.dirty = true;
            cx.preview_soon = true;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use veylvik_document::Time;
    #[test]
    fn a_strokes_frames_read_back_as_the_choice_that_made_them() {
        let rate = Time { ticks: 24, rate: 1 };
        let at = Time::at_frame(10, rate).unwrap();
        for lifetime in Lifetime::ALL {
            let (from, until) = Brush {
                lifetime,
                ..Brush::default()
            }
            .span(at, rate);
            assert_eq!(Lifetime::of(from, until, rate), Some(lifetime));
        }
        let longer = Time::at_frame(13, rate).unwrap();
        assert_eq!(Lifetime::of(Some(at), Some(longer), rate), None);
    }
}
