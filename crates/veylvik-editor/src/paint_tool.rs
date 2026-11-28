//! Painting in the viewer on the selected Paint node: the brush shows as a circle at the pointer, Ctrl-click picks where clone strokes copy from (then a second circle shows there), and a drag lays one stroke, kept on release as one undo step. A stroke is drawn where it is seen; on a tracked Paint node it goes back through the track to the moment the strokes are drawn against.
use crate::nodes::paint::Brush;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke as Line, Vec2};
use veylvik_document::nodes::{Paint, Stroke, StrokeKind};

/// The points of the stroke being dragged, in composition pixels as seen.
fn dragging(ctx: &egui::Context) -> Option<Vec<[f32; 2]>> {
    ctx.data(|d| d.get_temp(egui::Id::new("paint-stroke")))
}
fn set_dragging(ctx: &egui::Context, points: Option<Vec<[f32; 2]>>) {
    let id = egui::Id::new("paint-stroke");
    ctx.data_mut(|d| {
        if let Some(points) = points {
            d.insert_temp(id, points);
        } else {
            d.remove::<Vec<[f32; 2]>>(id);
        }
    });
}
/// Shows the brush and takes strokes; returns a finished one, ready to keep.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    ui: &egui::Ui,
    canvas: Rect,
    transform: crate::viewer::ViewTransform,
    image: Vec2,
    paint: &Paint,
    track: Option<&veylvik_document::planar::Track>,
    time: veylvik_document::Time,
    frame_rate: veylvik_document::Time,
) -> veylvik_document::Result<Option<Stroke>> {
    let [ox, oy, sx, sy] = transform.0;
    let scale = egui::vec2(
        canvas.width() * sx / image.x,
        canvas.height() * sy / image.y,
    );
    if !scale.is_finite() || scale.x <= 0.0 || scale.y <= 0.0 {
        return Ok(None);
    }
    let origin = canvas.min + egui::vec2(canvas.width() * ox, canvas.height() * oy);
    let screen = |p: [f32; 2]| origin + egui::vec2(p[0], p[1]) * scale;
    let local = |p: Pos2| {
        let v = (p - origin) / scale;
        [v.x, v.y]
    };
    let ctx = ui.ctx().clone();
    let mut brush = Brush::get(&ctx);
    let painter = ui.painter().with_clip_rect(canvas);
    let radius = brush.size * 0.5 * scale.x;
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let over =
        pointer.filter(|p| canvas.contains(*p) && ctx.layer_id_at(*p) == Some(ui.layer_id()));
    let ring = |at: Pos2, colour: Color32| {
        painter.circle_stroke(
            at,
            radius.max(2.0),
            Line::new(2.0_f32, Color32::from_black_alpha(160)),
        );
        painter.circle_stroke(at, radius.max(2.0), Line::new(1.0_f32, colour));
    };
    let accent = crate::design::accent(&ctx);
    if let Some(p) = over {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        ring(p, accent);
        if brush.kind == StrokeKind::Clone
            && let Some(offset) = brush.offset
        {
            let from = p + egui::vec2(offset[0], offset[1]) * scale;
            ring(from, Color32::from_white_alpha(160));
            painter.line_segment([p, from], Line::new(1.0_f32, Color32::from_white_alpha(70)));
        }
    }
    // Ctrl-click picks where clone strokes copy from: the offset is the picked point minus
    // where the next stroke begins.
    let (pressed, down, released, ctrl) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.modifiers.command,
        )
    });
    let picking = egui::Id::new("paint-clone-source");
    if let Some(p) = over
        && pressed
        && ctrl
    {
        brush.kind = StrokeKind::Clone;
        brush.offset = None;
        brush.set(&ctx);
        ctx.data_mut(|d| d.insert_temp(picking, local(p)));
        return Ok(None);
    }
    let mut points = dragging(&ctx);
    if let Some(p) = over
        && pressed
        && points.is_none()
    {
        if brush.kind == StrokeKind::Clone && brush.offset.is_none() {
            match ctx.data(|d| d.get_temp::<[f32; 2]>(picking)) {
                Some(source) => {
                    let start = local(p);
                    brush.offset = Some([source[0] - start[0], source[1] - start[1]]);
                    brush.set(&ctx);
                }
                None => return Ok(None),
            }
        }
        points = Some(vec![local(p)]);
    }
    let Some(mut points) = points else {
        return Ok(None);
    };
    if down && let Some(p) = pointer {
        let here = local(p);
        let last = points[points.len() - 1];
        if (here[0] - last[0]).hypot(here[1] - last[1]) >= 1.0
            && points.len() < veylvik_document::nodes::MAX_STROKE_POINTS
        {
            points.push(here);
        }
    }
    // The stroke so far, drawn as the brush's width.
    let shown: Vec<Pos2> = points.iter().map(|p| screen(*p)).collect();
    let width = (brush.size * scale.x).max(1.0);
    let wash = match brush.kind {
        StrokeKind::Paint => {
            let [r, g, b] = brush
                .colour
                .map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
            Color32::from_rgba_unmultiplied(r, g, b, (brush.opacity * 150.0) as u8)
        }
        _ => accent.gamma_multiply(0.35),
    };
    if shown.len() == 1 {
        painter.circle_filled(shown[0], width * 0.5, wash);
    } else {
        painter.add(egui::Shape::line(shown, Line::new(width, wash)));
    }
    if !released && down {
        set_dragging(&ctx, Some(points));
        ctx.request_repaint();
        return Ok(None);
    }
    set_dragging(&ctx, None);
    // Kept against the moment the strokes are drawn against: back through the track.
    let (width_px, height_px) = (image.x as u32, image.y as u32);
    let back = match track {
        Some(track) => Some(
            paint
                .track_motion(track, time, width_px, height_px)?
                .inverse()
                .ok_or_else(|| veylvik_document::Error("the track cannot be undone here".into()))?,
        ),
        None => None,
    };
    let undo = |p: [f32; 2]| -> veylvik_document::Result<[f32; 2]> {
        match back {
            None => Ok(p),
            Some(m) => m
                .project([f64::from(p[0]), f64::from(p[1])])
                .map(|[x, y]| [x as f32, y as f32])
                .ok_or_else(|| {
                    veylvik_document::Error(
                        "the tracked surface turns past the horizon here".into(),
                    )
                }),
        }
    };
    let kept: Vec<[f32; 2]> = points.iter().map(|p| undo(*p)).collect::<Result<_, _>>()?;
    let offset = match (brush.kind, brush.offset) {
        (StrokeKind::Clone, Some(offset)) => {
            let start = points[0];
            let from = undo([start[0] + offset[0], start[1] + offset[1]])?;
            [from[0] - kept[0][0], from[1] - kept[0][1]]
        }
        _ => [0.0; 2],
    };
    // The brush as seen, at the size it is where the strokes are drawn against.
    let start = points[0];
    let across = undo([start[0] + 1.0, start[1]])?;
    let down = undo([start[0], start[1] + 1.0])?;
    let at = kept[0];
    let shrink = ((across[0] - at[0]) * (down[1] - at[1])
        - (across[1] - at[1]) * (down[0] - at[0]))
        .abs()
        .sqrt();
    let size = (brush.size * shrink).clamp(0.5, veylvik_document::nodes::MAX_BRUSH);
    let (from, until) = brush.span(time, frame_rate);
    let stroke = Stroke {
        kind: brush.kind,
        points: kept,
        size,
        softness: brush.softness,
        opacity: brush.opacity,
        colour: brush.colour,
        offset,
        from,
        until,
    };
    stroke.validate()?;
    Ok(Some(stroke))
}
