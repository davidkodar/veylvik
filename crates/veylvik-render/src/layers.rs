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
/// Added to a node's index (with `PART` times the part), the key of one part (a fill or a
/// stroke) of a Shapes node's shapes.
pub(crate) const SHAPE: usize = 1 << 29;
const PART: usize = 1 << 20;
pub(crate) fn part_key(index: usize, part: usize) -> usize {
    index + SHAPE + part * PART
}
/// A part of a Shapes node at one moment: its outline, how it is drawn, its straight colour,
/// its shape's opacity and whether it is its shape's last part.
pub(crate) struct ShapePart {
    pub geometry: veylvik_document::vector::PathMask,
    pub drawing: crate::outline::Drawing,
    pub colour: [f32; 4],
    pub opacity: f32,
    pub last: bool,
}
/// A Shapes node's parts at `time`, in the order they are laid: each shape's fill then its
/// stroke. A shape's parts are laid together first, then the shape at its opacity.
pub(crate) fn shape_parts(
    plan: &Plan,
    index: usize,
    time: veylvik_document::Time,
) -> Result<Vec<ShapePart>> {
    let node = &plan.nodes[index];
    // A Growth: each generation one round-capped line of its own width, laid on its own
    // (generations meet only at their forks).
    if let Operation::Growth(growth) = &node.operation {
        let named = |e: veylvik_document::Error| error(format!("{}: {}", node.label, e.0));
        return Ok(growth
            .at(time)
            .map_err(named)?
            .into_iter()
            .filter(|g| g.width > 0.0 && growth.color[3] > 0.0)
            .map(|g| ShapePart {
                geometry: g.lines,
                drawing: crate::outline::Drawing {
                    fill: false,
                    stroke: g.width,
                    caps: veylvik_document::vector::LineCap::Round,
                    joins: veylvik_document::vector::LineJoin::Round,
                    ..crate::outline::Drawing::FILLED
                },
                colour: growth.color,
                opacity: 1.0,
                last: true,
            })
            .collect());
    }
    let Operation::Shapes(shapes) = &node.operation else {
        return Err(error("not a Shapes node"));
    };
    let mut parts: Vec<ShapePart> = Vec::new();
    for (i, shape) in shapes.shapes.iter().enumerate() {
        let named =
            |e: veylvik_document::Error| error(format!("{} shape {}: {}", node.label, i + 1, e.0));
        let opacity = shape.opacity.at(time).map_err(named)?.clamp(0.0, 1.0);
        if opacity <= 0.0 {
            continue;
        }
        let geometry = shape.geometry.at(time).map_err(named)?;
        let drawing = crate::outline::Drawing::of_outline(shape.outline(), time).map_err(named)?;
        let first = parts.len();
        if shape.fill && shape.fill_color[3] > 0.0 {
            parts.push(ShapePart {
                geometry: geometry.clone(),
                drawing: crate::outline::Drawing {
                    stroke: 0.0,
                    ..drawing
                },
                colour: shape.fill_color,
                opacity,
                last: false,
            });
        }
        if drawing.stroke > 0.0 && shape.stroke_color[3] > 0.0 {
            parts.push(ShapePart {
                geometry,
                drawing: crate::outline::Drawing {
                    fill: false,
                    ..drawing
                },
                colour: shape.stroke_color,
                opacity,
                last: false,
            });
        }
        if parts.len() > first {
            parts.last_mut().unwrap().last = true;
        }
    }
    Ok(parts)
}
/// Added to a node's index (with `LEVEL` times the level), the key of a blurring text's
/// coverage at one of its blur levels.
pub(crate) const BLUR: usize = 1 << 28;
const LEVEL: usize = 1 << 26;
/// How many blur levels a blurring text is drawn at, each half the one before.
pub(crate) const LEVELS: usize = 4;
pub(crate) fn level_key(index: usize, level: usize) -> usize {
    index + BLUR + level * LEVEL
}
/// The node and level a blur level's key belongs to.
fn level_of(key: usize) -> Option<(usize, usize)> {
    (BLUR..STROKE)
        .contains(&key)
        .then(|| ((key - BLUR) % LEVEL, (key - BLUR) / LEVEL))
}
/// A text whose letters start blurred: the most they blur, in pixels.
pub(crate) fn blurs(op: &Operation) -> Option<f32> {
    match op {
        Operation::Text(text) => text
            .typography
            .letters
            .map(|letters| letters.blur)
            .filter(|blur| *blur > 0.0),
        _ => None,
    }
}
/// The blur of level `level` for a text that blurs up to `most` pixels.
pub(crate) fn level_radius(most: f32, level: usize) -> f32 {
    most / (1u32 << level) as f32
}
/// How much of a piece blurred `blur` pixels is drawn at each level (and, last, sharp):
/// split between the two levels either side of it, so it softens without a step.
pub(crate) fn level_weights(blur: f32, most: f32) -> [f32; LEVELS + 1] {
    let mut weights = [0.0; LEVELS + 1];
    let radius = |level: usize| {
        if level < LEVELS {
            level_radius(most, level)
        } else {
            0.0
        }
    };
    if blur >= most {
        weights[0] = 1.0;
        return weights;
    }
    for level in 0..LEVELS {
        let (high, low) = (radius(level), radius(level + 1));
        if blur <= high && blur > low {
            let share = (blur - low) / (high - low);
            weights[level] = share;
            weights[level + 1] = 1.0 - share;
            return weights;
        }
    }
    weights[LEVELS] = 1.0;
    weights
}
/// A pass's own parameters where they are not its node's: a stroke laid over its fill, and
/// a blurring text's levels (each placed in the frame, blurred and added to the text).
pub(crate) fn own_params(
    plan: &Plan,
    at: usize,
    evaluated: &[Params],
    vectors: &BTreeMap<usize, (Arc<GpuFrame>, [u32; 2])>,
) -> Option<Params> {
    let pass = &plan.passes[at];
    let index = pass.node;
    let p = &evaluated[index];
    if pass.kernel == crate::Kernel::StrokeOver {
        return Some(stroke_params(p, plan, index, vectors));
    }
    let most = blurs(&plan.nodes[index].operation)?;
    // The node's passes: the text, then four (place, across, down, add) for each level.
    let first = (0..=at)
        .rev()
        .take_while(|i| plan.passes[*i].node == index)
        .last()?;
    let step = at.checked_sub(first + 1)?;
    let (level, part) = (step / 4, step % 4);
    if level >= LEVELS {
        return None;
    }
    let mut own = *p;
    match part {
        0 => {
            let (frame, corner) = vectors.get(&level_key(index, level))?;
            own.values = [
                frame.width() as f32,
                frame.height() as f32,
                corner[0] as f32,
                corner[1] as f32,
            ];
            own.extra = [frame.width() as f32, 0.0, 0.0, 0.0];
            own.size_op[3] = 0;
        }
        1 | 2 => own.values = [level_radius(most, level).round(), 1.0, 0.0, 0.0],
        _ => own.extra = p.values,
    }
    Some(own)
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
        // A stroke's and a blur level's passes are told their boxes as they run (see
        // `own_params`).
        if *index >= BLUR {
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
    // A stroke and blurred letters reach beyond the fill: the layer is all of them.
    let mut whole = area(vectors.get(&index)?);
    let reaching = (0..LEVELS)
        .map(|level| level_key(index, level))
        .chain([index + STROKE]);
    for key in reaching {
        if let Some(part) = vectors.get(&key) {
            whole = whole.union(area(part));
        }
    }
    Some(whole)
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
    if index < plan.nodes.len()
        && matches!(
            plan.nodes[index].operation,
            Operation::Shapes(_) | Operation::Growth(_)
        )
    {
        for part in shape_parts(plan, index, time)? {
            part.drawing.words(words);
            words.extend([8, part.opacity.to_bits(), u32::from(part.last)]);
            words.extend(part.colour.map(f32::to_bits));
            geometry_words(&part.geometry, words);
        }
        return Ok(());
    }
    if let Some((node, level)) = level_of(index) {
        words.extend([7, level as u32]);
        return identity_words(plan, node, time, words);
    }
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_blur_is_shared_between_the_levels_either_side_and_changes_without_a_step() {
        let most = 32.0;
        let mut before = level_weights(most, most);
        assert_eq!(before, [1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(level_weights(0.0, most), [0.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(level_weights(8.0, most), [0.0, 0.0, 1.0, 0.0, 0.0]);
        let mut blur = most;
        while blur > 0.0 {
            blur -= 0.01;
            let now = level_weights(blur.max(0.0), most);
            assert!(
                (now.iter().sum::<f32>() - 1.0).abs() < 1e-5,
                "{blur} {now:?}"
            );
            assert!(now.iter().filter(|w| **w > 0.0).count() <= 2);
            for (a, b) in now.iter().zip(before) {
                assert!(
                    (a - b).abs() < 0.01,
                    "a step at {blur}: {before:?} -> {now:?}"
                );
            }
            before = now;
        }
    }
}
