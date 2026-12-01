//! The route a layer travels: an Affine transform reading a Path or Shapes on its Path input has that route drawn in the viewer, where its pivot goes, with a handle where the layer is now; dragging the handle slides Along to the nearest point of the route (keyed at the playhead when Along is animated).
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use std::collections::BTreeMap;
use veylvik_document::{Composition, NodeId, Operation, Result, Time, vector::PathMask};

/// Points the route is drawn and searched with.
const SAMPLES: usize = 240;

/// The outline a layer with these inputs follows at `time`, as the renderer reads it.
fn route(
    doc: &Composition,
    inputs: &BTreeMap<String, NodeId>,
    time: Time,
) -> Option<Result<PathMask>> {
    match &doc.nodes.get(inputs.get("path")?)?.operation {
        Operation::Path(path) => Some(path.geometry.at(time)),
        Operation::Shapes(shapes) => shapes.shapes.first().map(|s| s.geometry.at(time)),
        _ => None,
    }
}
/// Draws the route of a selected Affine transform that follows a path and lets its
/// handle slide the layer along it. True when Along changed.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &egui::Ui,
    canvas: Rect,
    transform: crate::viewer::ViewTransform,
    image: Vec2,
    doc: &Composition,
    operation: &mut Operation,
    inputs: &BTreeMap<String, NodeId>,
    time: Time,
) -> Result<bool> {
    let Operation::Affine(affine) = operation else {
        return Ok(false);
    };
    let Some(shape) = route(doc, inputs, time) else {
        return Ok(false);
    };
    let shape = shape?;
    let [ox, oy, sx, sy] = transform.0;
    let scale = egui::vec2(
        canvas.width() * sx / image.x,
        canvas.height() * sy / image.y,
    );
    let origin = canvas.min + egui::vec2(canvas.width() * ox, canvas.height() * oy);
    // The pivot travels the route moved by X and Y.
    let offset = egui::vec2(affine.x.at(time)?, affine.y.at(time)?);
    let screen = |p: [f32; 2]| origin + (egui::vec2(p[0], p[1]) + offset) * scale;
    let samples: Vec<(f32, Pos2)> = (0..=SAMPLES)
        .filter_map(|i| {
            let share = i as f32 / SAMPLES as f32;
            veylvik_render::outline::along(&shape, share).map(|(p, _)| (share, screen(p)))
        })
        .collect();
    if samples.len() < 2 {
        return Ok(false);
    }
    let accent = crate::design::accent(ui.ctx());
    let painter = ui.painter().with_clip_rect(canvas);
    painter.add(egui::Shape::dashed_line(
        &samples.iter().map(|(_, p)| *p).collect::<Vec<_>>(),
        Stroke::new(1.5_f32, accent.gamma_multiply(0.7)),
        8.0,
        5.0,
    ));
    let along = affine.along.at(time)?;
    let Some((now, _)) = veylvik_render::outline::along(&shape, along) else {
        return Ok(false);
    };
    let point = screen(now);
    let hit = Rect::from_center_size(point, Vec2::splat(18.0)).intersect(canvas);
    if !hit.is_positive() {
        return Ok(false);
    }
    let response = crate::handles::interact(ui, hit, ui.id().with("motion-route"))
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(
            "Where the layer is on its route: drag along the route to move it (Along). Apply commits; Revert discards.",
        );
    let size = 6.0;
    painter.add(egui::Shape::convex_polygon(
        vec![
            point + egui::vec2(0.0, -size),
            point + egui::vec2(size, 0.0),
            point + egui::vec2(0.0, size),
            point + egui::vec2(-size, 0.0),
        ],
        Color32::from_gray(25),
        Stroke::new(1.5_f32, accent),
    ));
    if !response.dragged() {
        return Ok(false);
    }
    let Some(pointer) = response.interact_pointer_pos() else {
        return Ok(false);
    };
    let nearest = samples
        .iter()
        .min_by(|a, b| {
            a.1.distance_sq(pointer)
                .total_cmp(&b.1.distance_sq(pointer))
        })
        .map_or(0.0, |(share, _)| *share);
    let closed = shape
        .commands
        .iter()
        .any(|c| matches!(c, veylvik_document::vector::PathCommand::Close {}));
    // Round a closed route the laps already made are kept.
    let wanted = if closed {
        let lap = along.floor();
        let mut next = lap + nearest;
        if next - along > 0.5 {
            next -= 1.0;
        } else if along - next > 0.5 {
            next += 1.0;
        }
        next
    } else {
        nearest
    };
    if (wanted - along).abs() < 1e-6 {
        return Ok(false);
    }
    crate::handles::edit(&mut affine.along, time, wanted - along, -1000.0, 1000.0)?;
    Ok(true)
}
