//! Paint strokes as dabs on the GPU: the strokes showing at the moment are spaced into round dabs along their points (carried along a Planar track when one is wired), and the dabs are sorted into square bins of the frame, so each pixel reads only the dabs that can reach it, in stroke order. All of it goes to the kernel as the node's data image.
use super::{Cx, From, Passes, RenderNode, Step};
use crate::{Kernel, Params, Result, error};
use veylvik_document::{Operation, nodes::StrokeKind};

/// The side of a bin, in pixels.
const BIN: u32 = 64;
/// Most dabs a frame's strokes make.
const MAX_DABS: usize = 1 << 20;
/// Most dab places in bins (a dab reaching several bins is in each).
const MAX_ENTRIES: usize = 1 << 22;
/// Dabs are spaced a quarter of the brush apart, so a stroke reads as one line.
const SPACING: f32 = 0.25;

const STEPS: &[Step] = &[Step {
    kernel: Kernel::Paint,
    inputs: [From::Port(0), From::Port(1), From::Data, From::None],
}];

/// One dab: where it is, what it reaches, where a clone copies from, and its stroke.
struct Dab {
    at: [f32; 2],
    radius: f32,
    from: [f32; 2],
    stroke: u32,
}

impl RenderNode for veylvik_document::nodes::Paint {
    fn passes(&self) -> Passes {
        Passes::chain(STEPS)
    }
    fn identity(&self) -> bool {
        self.strokes.is_empty()
    }
    fn has_data(&self) -> bool {
        true
    }
    fn data(&self, cx: &Cx<'_>) -> Result<Option<std::sync::Arc<crate::Image>>> {
        let track = cx
            .node
            .inputs
            .get("track")
            .and_then(|id| cx.nodes.iter().find(|n| n.id == *id))
            .and_then(|n| match &n.operation {
                Operation::PlanarTrack(track) => Some(&*track.data),
                _ => None,
            });
        let motion = track
            .map(|track| self.track_motion(track, cx.time, cx.width, cx.height))
            .transpose()
            .map_err(|e| error(format!("{}: {}", cx.node.label, e.0)))?;
        let carry = |p: [f32; 2]| -> Result<[f32; 2]> {
            match motion {
                None => Ok(p),
                Some(m) => m
                    .project([f64::from(p[0]), f64::from(p[1])])
                    .map(|[x, y]| [x as f32, y as f32])
                    .ok_or_else(|| {
                        error(format!(
                            "{}: the tracked surface turns past the horizon here, so the strokes cannot follow it",
                            cx.node.label
                        ))
                    }),
            }
        };
        // The strokes showing now, in order, and their dabs.
        let mut strokes = Vec::new();
        let mut dabs: Vec<Dab> = Vec::new();
        for stroke in &self.strokes {
            if !stroke.shows_at(cx.time)? {
                continue;
            }
            let index = strokes.len() as u32;
            strokes.push(stroke);
            let radius = stroke.size * 0.5;
            let step = (radius * SPACING).max(0.5);
            let mut places = vec![stroke.points[0]];
            for pair in stroke.points.windows(2) {
                let [a, b] = [pair[0], pair[1]];
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                let count = (length / step).ceil().max(1.0) as usize;
                for k in 1..=count {
                    let t = k as f32 / count as f32;
                    places.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                }
            }
            for p in places {
                let at = carry(p)?;
                // A brush grows and shrinks with the surface it follows.
                let across = carry([p[0] + 1.0, p[1]])?;
                let down = carry([p[0], p[1] + 1.0])?;
                let scale = ((across[0] - at[0]) * (down[1] - at[1])
                    - (across[1] - at[1]) * (down[0] - at[0]))
                    .abs()
                    .sqrt();
                let from = match stroke.kind {
                    StrokeKind::Clone => carry([p[0] + stroke.offset[0], p[1] + stroke.offset[1]])?,
                    _ => at,
                };
                dabs.push(Dab {
                    at,
                    radius: radius * scale,
                    from,
                    stroke: index,
                });
                if dabs.len() > MAX_DABS {
                    return Err(error(format!(
                        "{}: the strokes make over {MAX_DABS} dabs at this frame; use a larger brush or fewer strokes",
                        cx.node.label
                    )));
                }
            }
        }
        // Each bin lists the dabs that reach it, in order.
        let bins = [cx.width.div_ceil(BIN), cx.height.div_ceil(BIN)];
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); (bins[0] * bins[1]) as usize];
        let mut entries = 0usize;
        for (index, dab) in dabs.iter().enumerate() {
            let reach = dab.radius + 1.0;
            let span = |centre: f32, count: u32| -> Option<(u32, u32)> {
                let low = ((centre - reach) / BIN as f32).floor();
                let high = ((centre + reach) / BIN as f32).floor();
                if high < 0.0 || low >= count as f32 {
                    return None;
                }
                Some((low.max(0.0) as u32, (high as u32).min(count - 1)))
            };
            let (Some((x0, x1)), Some((y0, y1))) =
                (span(dab.at[0], bins[0]), span(dab.at[1], bins[1]))
            else {
                continue;
            };
            for y in y0..=y1 {
                for x in x0..=x1 {
                    lists[(y * bins[0] + x) as usize].push(index as u32);
                }
            }
            entries += ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize;
            if entries > MAX_ENTRIES {
                return Err(error(format!(
                    "{}: the strokes cover too much of the frame at once ({entries} dab places); use fewer or smaller strokes",
                    cx.node.label
                )));
            }
        }
        // The data image, three values a texel (alpha is 1): a header, the strokes, the
        // dabs, a start and count for each bin, then the bins' dab numbers.
        let mut texels: Vec<[f32; 4]> = Vec::new();
        let mut push = |v: [f32; 3]| texels.push([v[0], v[1], v[2], 1.0]);
        let stroke_start = 2;
        let dab_start = stroke_start + 2 * strokes.len();
        let bin_start = dab_start + 2 * dabs.len();
        let entry_start = bin_start + lists.len();
        push([bins[0] as f32, bins[1] as f32, BIN as f32]);
        push([dab_start as f32, bin_start as f32, entry_start as f32]);
        for stroke in &strokes {
            let kind = StrokeKind::ALL
                .iter()
                .position(|k| *k == stroke.kind)
                .unwrap_or(0) as f32;
            push([kind, stroke.opacity, stroke.softness]);
            push(stroke.colour);
        }
        for dab in &dabs {
            push([dab.at[0], dab.at[1], dab.radius]);
            push([dab.from[0], dab.from[1], dab.stroke as f32]);
        }
        let mut first = 0usize;
        for list in &lists {
            push([first as f32, list.len() as f32, 0.0]);
            first += list.len();
        }
        let numbers: Vec<f32> = lists.iter().flatten().map(|n| *n as f32).collect();
        for chunk in numbers.chunks(3) {
            push([
                chunk[0],
                chunk.get(1).copied().unwrap_or(0.0),
                chunk.get(2).copied().unwrap_or(0.0),
            ]);
        }
        let width = texels.len().min(4096) as u32;
        let height = texels.len().div_ceil(width as usize) as u32;
        texels.resize((width * height) as usize, [0.0, 0.0, 0.0, 1.0]);
        Ok(Some(std::sync::Arc::new(crate::Image::data(
            width, height, texels,
        )?)))
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        _sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        // Clones copy from the source input when it is wired, else from the image.
        p.values = [
            f32::from(u8::from(cx.node.inputs.contains_key("source"))),
            0.0,
            0.0,
            0.0,
        ];
        Ok(())
    }
}
