//! Drawn layers (Path and Text) and media sources, as the renderer gives them to the GPU: a drawn layer is rasterised apart and kept over its own box, so its pass is told that box, its area is that box, and what it is (its identity) is its geometry or its text; a source's pass is told the source's region and placement. One place for what these node kinds need beside the per-node `RenderNode` code.
use crate::{GpuFrame, ImageInputs, Params, Plan, Result, error};
use std::collections::BTreeMap;
use std::sync::Arc;
use veylvik_document::Operation;

/// Added to a node's index, the key of its stroke's coverage among the drawn layers: a
/// Rectangle, Ellipse or Text strokes its outline in a pass of its own over its fill.
pub(crate) const STROKE: usize = 1 << 30;
/// The outline settings of a node that strokes in a pass of its own (Rectangle, Ellipse,
/// Text), when it may draw a stroke at some moment. A Path draws its stroke into its mask.
pub(crate) fn strokes(op: &Operation) -> Option<veylvik_document::vector::Outline<'_>> {
    let outline = match op {
        Operation::Rectangle(n) => n.outline(),
        Operation::Ellipse(n) => n.outline(),
        Operation::Text(n) => n.outline(),
        _ => return None,
    };
    outline.may_stroke().then_some(outline)
}
/// The colour a node's stroke is drawn in (straight scene-linear RGB and opacity).
pub(crate) fn stroke_colour(op: &Operation) -> [f32; 4] {
    match op {
        Operation::Rectangle(n) => n.stroke_color,
        Operation::Ellipse(n) => n.stroke_color,
        Operation::Text(n) => n.stroke_color,
        _ => [0.0; 4],
    }
}
/// A stroking node's outline at `time` and how its stroke is drawn (no fill: the node's own
/// pass draws that).
pub(crate) fn stroke_at(
    plan: &Plan,
    index: usize,
    time: veylvik_document::Time,
) -> Result<(
    veylvik_document::vector::PathMask,
    crate::outline::Drawing,
    Vec<veylvik_text::Faded>,
)> {
    use veylvik_document::vector::PathMask;
    let node = &plan.nodes[index];
    let named = |e: veylvik_document::Error| error(format!("{}: {}", node.label, e.0));
    let outline = strokes(&node.operation).ok_or_else(|| error("not a stroked layer"))?;
    let at = |s: &veylvik_document::Scalar| s.at(time).map_err(named);
    let (geometry, faded) = match &node.operation {
        Operation::Rectangle(r) => (
            PathMask::rectangle(
                [at(&r.x)?, at(&r.y)?],
                [at(&r.width)? * 0.5, at(&r.height)? * 0.5],
                at(&r.corner)?,
            ),
            Vec::new(),
        ),
        Operation::Ellipse(e) => (
            PathMask::ellipse([at(&e.x)?, at(&e.y)?], [at(&e.radius_x)?, at(&e.radius_y)?]),
            Vec::new(),
        ),
        // A text's outlines fade with its letters.
        op => veylvik_text::outline_faded(op, time).map_err(error)?,
    };
    let drawing = crate::outline::Drawing {
        fill: false,
        ..crate::outline::Drawing::of_outline(outline, time).map_err(named)?
    };
    Ok((geometry, drawing, faded))
}
/// Tell drawn layers' and sources' passes their boxes, regions and placement.
pub(crate) fn place(
    evaluated: &mut [Params],
    plan: &Plan,
    vectors: &BTreeMap<usize, (Arc<GpuFrame>, [u32; 2])>,
    inputs: &ImageInputs,
) {
    // A drawn shape is kept over its own box: its pass is told the box.
    for (index, (frame, corner)) in vectors {
        // A stroke's pass is told its box as it runs (see `stroke_params`).
        if *index >= STROKE {
            continue;
        }
        if matches!(plan.nodes[*index].operation, Operation::Path(_)) {
            let p = &mut evaluated[*index];
            p.values = [
                frame.width() as f32,
                frame.height() as f32,
                corner[0] as f32,
                corner[1] as f32,
            ];
            p.extra[0] = frame.width() as f32;
        }
        // Text is drawn over its own box too: its pass reads the box (extra =
        // width, height, left, top) and is clear outside it.
        if matches!(plan.nodes[*index].operation, Operation::Text(_)) {
            evaluated[*index].extra = [
                frame.width() as f32,
                frame.height() as f32,
                corner[0] as f32,
                corner[1] as f32,
            ];
        }
    }
    for (node, p) in plan.nodes.iter().zip(evaluated.iter_mut()) {
        if let Some(asset) = node.operation.asset() {
            let key = if matches!(
                node.operation,
                Operation::Footage(veylvik_document::nodes::Footage { .. })
            ) {
                crate::plan::footage_key(node.id)
            } else {
                asset.to_owned()
            };
            let source = inputs.source(&key).unwrap();
            let region = source.region();
            if let Operation::Footage(veylvik_document::nodes::Footage { placement, .. }) =
                node.operation
            {
                use veylvik_document::media::Placement;
                p.size_op[3] = match placement {
                    Placement::Legacy => 0,
                    Placement::Fit => 1,
                    Placement::Fill => 2,
                    Placement::Original => 3,
                    Placement::Stretch => 4,
                };
            }
            p.values[0] = region.width as f32;
            p.values[1] = region.height as f32;
            p.extra = [
                source.storage_width() as f32,
                0.0,
                region.x as f32,
                region.y as f32,
            ];
        }
    }
}
/// A drawn layer's area in the frame: the box it was drawn over. None for other nodes.
pub(crate) fn extent(
    plan: &Plan,
    index: usize,
    vectors: &BTreeMap<usize, (Arc<GpuFrame>, [u32; 2])>,
) -> Option<crate::nodes::Extent> {
    if !matches!(
        plan.nodes[index].operation,
        Operation::Path(_) | Operation::Text(_)
    ) {
        return None;
    }
    let area = |(frame, [x, y]): &(Arc<GpuFrame>, [u32; 2])| {
        crate::nodes::Extent::Area([
            *x as i32,
            *y as i32,
            (*x + frame.width()) as i32,
            (*y + frame.height()) as i32,
        ])
    };
    let fill = area(vectors.get(&index)?);
    // A stroke reaches beyond the fill: the layer is both.
    Some(match vectors.get(&(index + STROKE)) {
        Some(stroke) => fill.union(area(stroke)),
        None => fill,
    })
}
/// A stroke's pass parameters: its coverage's box (values = width, height, left, top) and
/// its colour (extra).
pub(crate) fn stroke_params(
    p: &Params,
    plan: &Plan,
    index: usize,
    vectors: &BTreeMap<usize, (Arc<GpuFrame>, [u32; 2])>,
) -> Params {
    let mut own = *p;
    if let Some((frame, corner)) = vectors.get(&(index + STROKE)) {
        own.values = [
            frame.width() as f32,
            frame.height() as f32,
            corner[0] as f32,
            corner[1] as f32,
        ];
    }
    own.extra = stroke_colour(&plan.nodes[index].operation);
    own
}
/// A Path's shape at `time` as it is drawn: its own keys, then, with a Planar track on its
/// track input, carried along the surface (see `nodes::Path::shown_at`).
pub(crate) fn path_at(
    plan: &Plan,
    node: &veylvik_document::Node,
    time: veylvik_document::Time,
) -> Result<veylvik_document::vector::PathMask> {
    let Operation::Path(path) = &node.operation else {
        return Err(error("not a path"));
    };
    let track = node
        .inputs
        .get("track")
        .and_then(|id| plan.light_data.iter().find(|n| n.id == *id))
        .and_then(|n| match &n.operation {
            Operation::PlanarTrack(track) => Some(&*track.data),
            _ => None,
        });
    path.shown_at(track, time, plan.width, plan.height)
        .map_err(|e| error(format!("{}: {}", node.label, e.0)))
}
/// What a drawn layer is at `time`, as words for the frame cache's key: a text by its
/// whole settings (and the time when it moves), a path by its geometry as it is drawn.
pub(crate) fn identity_words(
    plan: &Plan,
    index: usize,
    time: veylvik_document::Time,
    words: &mut Vec<u32>,
) -> Result<()> {
    if index >= STROKE {
        let (geometry, drawing, faded) = stroke_at(plan, index - STROKE, time)?;
        drawing.words(words);
        words.push(faded.len() as u32);
        for (run, opacity) in &faded {
            words.extend([run.start as u32, run.end as u32, opacity.to_bits()]);
        }
        words.push(6);
        words.extend(stroke_colour(&plan.nodes[index - STROKE].operation).map(f32::to_bits));
        geometry_words(&geometry, words);
        return Ok(());
    }
    let op = &plan.nodes[index].operation;
    if let veylvik_document::Operation::Text(veylvik_document::nodes::Text { .. }) = op {
        if let veylvik_document::Operation::Text(veylvik_document::nodes::Text {
            typography, ..
        }) = op
            && typography.moves()
        {
            let seconds = time.seconds()?.to_bits();
            words.extend([seconds as u32, (seconds >> 32) as u32]);
        }
        let bytes = serde_json::to_vec(op).map_err(error)?;
        words.extend([4, bytes.len() as u32]);
        for chunk in bytes.chunks(4) {
            let mut word = [0u8; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            words.push(u32::from_le_bytes(word));
        }
        for parameter in op.descriptor().parameters {
            if let Some(value) = op.scalar(parameter.name) {
                words.push(value.at(time)?.to_bits());
            }
        }
        return Ok(());
    }
    let geometry = path_at(plan, &plan.nodes[index], time)?;
    // How it is drawn (fill, stroke, dashes, trim) belongs to what it is.
    if let Operation::Path(path) = &plan.nodes[index].operation {
        crate::outline::Drawing::of(path, time)
            .map_err(|e| error(e.0))?
            .words(words);
    }
    geometry_words(&geometry, words);
    Ok(())
}
/// A shape's points as words for the frame cache's key.
fn geometry_words(geometry: &veylvik_document::vector::PathMask, words: &mut Vec<u32>) {
    use veylvik_document::vector::PathCommand::*;
    words.extend([3, geometry.fill_rule as u32, geometry.commands.len() as u32]);
    for command in &geometry.commands {
        match command {
            Move { to } => {
                words.push(0);
                words.extend(to.map(f32::to_bits));
            }
            Line { to } => {
                words.push(1);
                words.extend(to.map(f32::to_bits));
            }
            Quad { control, to } => {
                words.push(2);
                words.extend(control.map(f32::to_bits));
                words.extend(to.map(f32::to_bits));
            }
            Cubic {
                control1,
                control2,
                to,
            } => {
                words.push(3);
                words.extend(control1.map(f32::to_bits));
                words.extend(control2.map(f32::to_bits));
                words.extend(to.map(f32::to_bits));
            }
            Close {} => words.push(4),
        }
    }
}
