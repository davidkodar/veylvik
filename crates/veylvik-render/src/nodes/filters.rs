//! GPU passes and uniforms for spatial filters and transforms.
#[allow(unused_imports)]
use super::{Cx, Passes, RenderNode};
#[allow(unused_imports)]
use crate::{Kernel, Params, Result, error};
#[allow(unused_imports)]
use veylvik_document::{Operation, Scalar};

impl RenderNode for veylvik_document::nodes::Blur {
    // Each pixel is an average over its radius, along the row and then the column.
    fn reach(&self, sample: &dyn Fn(&str) -> Result<f32>, _: &str) -> Result<crate::nodes::Reach> {
        Ok(crate::nodes::Reach::Around(
            sample("radius")?.max(0.0).ceil() as u32,
        ))
    }
    fn extent(
        &self,
        sample: &dyn Fn(&str) -> Result<f32>,
        input: &dyn Fn(&str) -> crate::nodes::Extent,
    ) -> Result<crate::nodes::Extent> {
        Ok(input("image").grown(sample("radius")?.max(0.0).ceil() as i32))
    }
    fn passes(&self) -> Passes {
        Passes::Separable(Kernel::BlurHorizontal, Kernel::BlurVertical)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        let zero = |value: &Scalar| matches!(value, Scalar::Constant { value } if *value == 0.0);
        let veylvik_document::nodes::Blur { radius, .. } = self;
        zero(radius)
    }
    #[allow(unused_variables)]
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let Cx {
            node,
            nodes,
            width,
            height,
            time,
            ..
        } = *cx;
        {
            p.values[0] = sample("radius")?;
            p.values[1] = match self.filter {
                veylvik_document::nodes::BlurFilter::Box => 0.0,
                veylvik_document::nodes::BlurFilter::Gaussian => 1.0,
            };
        }
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::LensBlur {
    fn passes(&self) -> Passes {
        use super::{From, Step};
        // Boost and prefilter to the sample spacing, then gather over the disc.
        static STEPS: [Step; 3] = [
            Step {
                kernel: Kernel::LensPrefilterHorizontal,
                inputs: [From::Port(0), From::None, From::None, From::None],
            },
            Step {
                kernel: Kernel::LensPrefilterVertical,
                inputs: [From::Step(0), From::None, From::None, From::None],
            },
            Step {
                kernel: Kernel::LensBlur,
                inputs: [From::Step(1), From::None, From::None, From::None],
            },
        ];
        Passes::chain(&STEPS)
    }
    fn passes_for(&self, node: &veylvik_document::Node) -> Passes {
        use super::{From, Step};
        if !node.inputs.contains_key("depth") {
            return self.passes();
        }
        // Each pixel's disc comes from the depth pass on the second input.
        static STEPS: [Step; 3] = [
            Step {
                kernel: Kernel::LensDepthPrefilterHorizontal,
                inputs: [From::Port(0), From::Port(1), From::None, From::None],
            },
            Step {
                kernel: Kernel::LensDepthPrefilterVertical,
                inputs: [From::Step(0), From::Port(1), From::None, From::None],
            },
            Step {
                kernel: Kernel::LensDepthBlur,
                inputs: [From::Step(1), From::Port(1), From::None, From::None],
            },
        ];
        Passes::chain(&STEPS)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        matches!(self.radius, Scalar::Constant { value } if value < 0.5)
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values[0] = sample("radius")?;
        p.values[1] = sample("highlights")?;
        p.values[2] = sample("threshold")?;
        p.values[3] = sample("focus")?;
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Morphology {
    fn passes(&self) -> Passes {
        Passes::Separable(Kernel::MorphologyHorizontal, Kernel::MorphologyVertical)
    }
    fn shareable(&self) -> bool {
        true
    }
    #[allow(unused_variables)]
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let Cx {
            node,
            nodes,
            width,
            height,
            time,
            ..
        } = *cx;
        {
            p.values[0] = sample("radius")?.round();
        }
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Displace {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::Displace)
    }
    fn shareable(&self) -> bool {
        true
    }
    #[allow(unused_variables)]
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let Cx {
            node,
            nodes,
            width,
            height,
            time,
            ..
        } = *cx;
        {
            p.values[0] = sample("x")?;
            p.values[1] = sample("y")?;
        }
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Repeat {
    fn passes(&self) -> Passes {
        // A grid as it always was; the other layouts place each copy from a table.
        if self.mode == veylvik_document::nodes::RepeatMode::Grid {
            Passes::One(Kernel::Repeat)
        } else {
            Passes::One(Kernel::RepeatCopies)
        }
    }
    fn has_data(&self) -> bool {
        self.mode != veylvik_document::nodes::RepeatMode::Grid
    }
    fn data(&self, cx: &Cx<'_>) -> Result<Option<std::sync::Arc<crate::Image>>> {
        if self.mode == veylvik_document::nodes::RepeatMode::Grid {
            return Ok(None);
        }
        let copies = copies(self, cx)?;
        // A texel for the count, then three for each copy: where an output point is read
        // from (two rows of the inverse placement) and how strongly it is drawn.
        let mut texels = vec![[copies.len() as f32, 0.0, 0.0, 1.0]];
        for (placed, weight) in &copies {
            let [a, b, c, d, e, f] = *placed;
            let det = a * d - b * c;
            let (m, t) = if det.abs() < 1e-12 {
                ([0.0; 4], [f64::MAX; 2])
            } else {
                let m = [d / det, -b / det, -c / det, a / det];
                (m, [-(m[0] * e + m[1] * f), -(m[2] * e + m[3] * f)])
            };
            // A copy too small to see is read from nowhere.
            let far = |v: f64| v.clamp(-1e9, 1e9) as f32;
            texels.push([m[0] as f32, m[1] as f32, far(t[0]), 1.0]);
            texels.push([m[2] as f32, m[3] as f32, far(t[1]), 1.0]);
            texels.push([*weight as f32, 0.0, 0.0, 1.0]);
        }
        let width = texels.len() as u32;
        Ok(Some(std::sync::Arc::new(crate::Image::data(
            width, 1, texels,
        )?)))
    }
    fn shareable(&self) -> bool {
        true
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [
            sample("columns")?.round(),
            sample("rows")?.round(),
            sample("step_x")?,
            sample("step_y")?,
        ];
        p.extra[0] = sample("fade")?;
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Transform {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::Transform)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        let zero = |value: &Scalar| matches!(value, Scalar::Constant { value } if *value == 0.0);
        let veylvik_document::nodes::Transform { x, y } = self;
        zero(x) && zero(y)
    }
    #[allow(unused_variables)]
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let Cx {
            node,
            nodes,
            width,
            height,
            time,
            ..
        } = *cx;
        {
            p.values[0] = sample("x")?;
            p.values[1] = sample("y")?;
        }
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Affine {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::Affine)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        // Following nothing: the way back worked out directly, as it always has been.
        if !cx.node.inputs.contains_key("path") && !cx.node.inputs.contains_key("parent") {
            let (sx, sy) = (sample("scale_x")? as f64, sample("scale_y")? as f64);
            if sx.abs() >= 1e-6_f32 as f64 && sy.abs() >= 1e-6_f32 as f64 {
                let radians = (sample("rotation")? as f64).rem_euclid(360.0).to_radians();
                let (sin, cos) = radians.sin_cos();
                let (px, py) = (sample("pivot_x")? as f64, sample("pivot_y")? as f64);
                let (tx, ty) = (px + sample("x")? as f64, py + sample("y")? as f64);
                let m = [cos / sx, sin / sx, -sin / sy, cos / sy];
                p.values = m.map(|v| v as f32);
                p.extra = [
                    (px - m[0] * tx - m[1] * ty) as f32,
                    (py - m[2] * tx - m[3] * ty) as f32,
                    1.0,
                    0.0,
                ];
            }
            return Ok(());
        }
        // Where the image's points go (its path and parents included), then the way back
        // for the kernel, which looks up each output pixel's source.
        let [a, b, c, d, e, f] = placement(cx.node, cx.data, cx.time, 0)?;
        let det = a * d - b * c;
        if det.abs() >= 1e-12 {
            let m = [d / det, -b / det, -c / det, a / det];
            p.values = m.map(|v| v as f32);
            p.extra = [
                (-(m[0] * e + m[1] * f)) as f32,
                (-(m[2] * e + m[3] * f)) as f32,
                1.0,
                0.0,
            ];
        }
        Ok(())
    }
}
/// Each copy of a Repeat node in the Steps or Path layout: where it puts the image's
/// points (as `placement` gives them) and how strongly it is drawn.
fn copies(repeat: &veylvik_document::nodes::Repeat, cx: &Cx<'_>) -> Result<Vec<([f64; 6], f64)>> {
    use veylvik_document::nodes::RepeatMode;
    let at = |s: &Scalar| -> Result<f64> {
        s.at(cx.time)
            .map(f64::from)
            .map_err(|e| crate::error(format!("{}: {}", cx.node.label, e.0)))
    };
    let count = at(&repeat.count)?.round().clamp(1.0, 256.0) as usize;
    let fade = at(&repeat.fade)?.clamp(0.0, 1.0);
    let (ax, ay) = (at(&repeat.anchor_x)?, at(&repeat.anchor_y)?);
    let weight = |i: usize| (1.0 - fade).powi(i as i32);
    let mut found = Vec::with_capacity(count);
    match repeat.mode {
        RepeatMode::Path => {
            let path = cx
                .node
                .inputs
                .get("path")
                .and_then(|id| cx.data.iter().find(|n| n.id == *id));
            let shape = match path.map(|n| &n.operation) {
                Some(veylvik_document::Operation::Path(p)) => Some(p.geometry.at(cx.time)),
                Some(veylvik_document::Operation::Shapes(s)) => {
                    s.shapes.first().map(|s| s.geometry.at(cx.time))
                }
                _ => None,
            };
            let Some(shape) = shape else {
                // Nothing to follow: the image once, where it is.
                return Ok(vec![([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 1.0)]);
            };
            let shape = shape.map_err(|e| crate::error(format!("{}: {}", cx.node.label, e.0)))?;
            let (spread, slide) = (at(&repeat.spread)?, at(&repeat.slide)?);
            // Round a closed outline the last copy stops a step short of the first.
            let closed = shape.is_closed();
            let gaps = if closed {
                count
            } else {
                count.saturating_sub(1).max(1)
            };
            for i in 0..count {
                let share = slide + spread * i as f64 / gaps as f64;
                let Some((point, direction)) = crate::outline::along(&shape, share as f32) else {
                    continue;
                };
                let degrees = if repeat.orient {
                    f64::from(direction)
                } else {
                    0.0
                };
                let (sin, cos) = degrees.to_radians().sin_cos();
                let (px, py) = (f64::from(point[0]), f64::from(point[1]));
                found.push((
                    [
                        cos,
                        -sin,
                        sin,
                        cos,
                        px - cos * ax + sin * ay,
                        py - sin * ax - cos * ay,
                    ],
                    weight(i),
                ));
            }
        }
        _ => {
            // One step: turned and sized about the anchor, then moved by the step.
            let (sin, cos) = at(&repeat.turn)?.to_radians().sin_cos();
            let grow = at(&repeat.grow)?;
            let (dx, dy) = (at(&repeat.step_x)?, at(&repeat.step_y)?);
            let (a, b, c, d) = (cos * grow, -sin * grow, sin * grow, cos * grow);
            let step = [
                a,
                b,
                c,
                d,
                ax - a * ax - b * ay + dx,
                ay - c * ax - d * ay + dy,
            ];
            let mut placed = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
            for i in 0..count {
                found.push((placed, weight(i)));
                placed = then(placed, step);
            }
        }
    }
    Ok(found)
}
/// Where an Affine transform puts its image's points, as `[a, b, c, d, e, f]`: a point
/// (x, y) goes to (a x + b y + e, c x + d y + f). Its own scale and turn about the pivot,
/// the pivot carried to its place (on its path, when it follows one), then its parent's
/// placement, and that one's parent's.
pub(crate) fn placement(
    node: &veylvik_document::Node,
    data: &[veylvik_document::Node],
    time: veylvik_document::Time,
    depth: usize,
) -> Result<[f64; 6]> {
    let veylvik_document::Operation::Affine(t) = &node.operation else {
        return Err(crate::error("not an Affine transform"));
    };
    let at = |s: &Scalar| -> Result<f64> {
        s.at(time)
            .map(f64::from)
            .map_err(|e| crate::error(format!("{}: {}", node.label, e.0)))
    };
    let (sx, sy) = (at(&t.scale_x)?, at(&t.scale_y)?);
    if sx.abs() < 1e-6_f32 as f64 || sy.abs() < 1e-6_f32 as f64 {
        return Ok([0.0; 6]);
    }
    let found = |port: &str| {
        node.inputs
            .get(port)
            .and_then(|id| data.iter().find(|n| n.id == *id))
    };
    let (px, py) = (at(&t.pivot_x)?, at(&t.pivot_y)?);
    let mut degrees = at(&t.rotation)?;
    let mut to = [px, py];
    if let Some(path) = found("path") {
        let shape = match &path.operation {
            veylvik_document::Operation::Path(path) => Some(path.geometry.at(time)),
            veylvik_document::Operation::Shapes(shapes) => {
                shapes.shapes.first().map(|s| s.geometry.at(time))
            }
            _ => None,
        };
        if let Some(shape) = shape {
            let shape = shape.map_err(|e| crate::error(format!("{}: {}", path.label, e.0)))?;
            if let Some((point, direction)) = crate::outline::along(&shape, at(&t.along)? as f32) {
                to = [f64::from(point[0]), f64::from(point[1])];
                if t.turn {
                    degrees += f64::from(direction);
                }
            }
        }
    }
    let (sin, cos) = degrees.rem_euclid(360.0).to_radians().sin_cos();
    let (a, b, c, d) = (cos * sx, -sin * sy, sin * sx, cos * sy);
    let (qx, qy) = (to[0] + at(&t.x)?, to[1] + at(&t.y)?);
    let own = [a, b, c, d, qx - a * px - b * py, qy - c * px - d * py];
    match found("parent") {
        Some(parent) if depth < 32 => Ok(then(own, placement(parent, data, time, depth + 1)?)),
        Some(_) => Err(crate::error(format!(
            "{}: parents are nested more than 32 deep",
            node.label
        ))),
        None => Ok(own),
    }
}
/// `first`, then `second`.
fn then(first: [f64; 6], second: [f64; 6]) -> [f64; 6] {
    let [a, b, c, d, e, f] = first;
    let [p, q, r, s, u, v] = second;
    [
        p * a + q * c,
        p * b + q * d,
        r * a + s * c,
        r * b + s * d,
        p * e + q * f + u,
        r * e + s * f + v,
    ]
}

impl RenderNode for veylvik_document::nodes::ContactShadow {
    fn passes(&self) -> Passes {
        use super::{From, Step};
        // A gaussian of the layer's alpha over the reach carries the soft outer
        // falloff; the occlusion pass adds the tight contact from the sharp alpha.
        Passes::chain(&[
            Step {
                kernel: Kernel::BlurHorizontal,
                inputs: [From::Port(0), From::None, From::None, From::None],
            },
            Step {
                kernel: Kernel::BlurVertical,
                inputs: [From::Step(0), From::None, From::None, From::None],
            },
            Step {
                kernel: Kernel::ContactShadow,
                inputs: [From::Port(0), From::Step(1), From::None, From::None],
            },
        ])
    }
    fn shareable(&self) -> bool {
        true
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let reach = sample("reach")?;
        // values.x/y are the blur's radius (its visible reach) and gaussian flag.
        p.values = [reach.clamp(0.0, 256.0), 1.0, reach, sample("strength")?];
        let follows = crate::shadow_lighting::material(cx.node, cx.nodes).is_some();
        p.extra = [
            sample("lean")?,
            sample("angle")?.to_radians(),
            f32::from(follows),
            0.,
        ];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Shadow {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::Shadow)
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [
            sample("x")?,
            sample("y")?,
            sample("softness")?,
            sample("strength")?,
        ];
        p.extra = [
            sample("distance")?,
            f32::from(self.follow_lighting),
            sample("light")?.round(),
            0.,
        ];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::MatchGrain {
    /// The plate is only measured, in Studio; rendering never reads it.
    fn idle_inputs(
        &self,
        _sample: &dyn Fn(&str) -> Result<f32>,
        _time: veylvik_document::Time,
    ) -> Result<&'static [&'static str]> {
        Ok(&["plate"])
    }
    fn identity(&self) -> bool {
        matches!(self.amount, Scalar::Constant { value } if value == 0.0)
    }
    fn passes(&self) -> Passes {
        use super::{From, Step};
        // White noise, made and blurred across in one pass, blurred down to the grain
        // size, added by brightness.
        Passes::chain(&[
            Step {
                kernel: Kernel::GrainNoiseHorizontal,
                inputs: [From::Port(0), From::None, From::None, From::None],
            },
            Step {
                kernel: Kernel::BlurVertical,
                inputs: [From::Step(0), From::None, From::None, From::None],
            },
            Step {
                kernel: Kernel::GrainApply,
                inputs: [From::Port(0), From::Step(1), From::None, From::None],
            },
        ])
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        // Fresh grain every frame: the seed counts 240ths of a second.
        let seconds = cx.time.seconds().map_err(|e| error(e.to_string()))?;
        p.size_op[2] = (seconds * 240.0).round().rem_euclid(f64::from(u32::MAX)) as u32;
        let amount = sample("amount")?;
        p.values = [
            sample("size")?.round().clamp(0.0, 9.0),
            1.0,
            sample("colour")?,
            sample("red")?,
        ];
        p.extra = [
            sample("shadows")? * amount,
            sample("midtones")? * amount,
            sample("highlights")? * amount,
            sample("blue")?,
        ];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::LensDistortion {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::LensDistortion)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        let zero = |s: &Scalar| matches!(s, Scalar::Constant { value } if *value == 0.0);
        zero(&self.k1) && zero(&self.k2)
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let (k1, k2) = (sample("k1")?, sample("k2")?);
        let zoom = if self.fill {
            Self::fill_zoom(k1, k2, self.redistort, cx.width, cx.height)
        } else {
            1.0
        };
        p.values = [k1, k2, f32::from(self.redistort), zoom];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Bloom {
    fn passes(&self) -> Passes {
        use super::{From, Step};
        const fn step(kernel: Kernel, a: From, b: From, c: From) -> Step {
            Step {
                kernel,
                inputs: [a, b, c, From::None],
            }
        }
        // The combine also takes the sideways-only blur, for lens streaks.
        const COMBINE: Step = Step {
            kernel: Kernel::BloomCombine,
            inputs: [From::Port(0), From::Step(3), From::Step(8), From::Step(6)],
        };
        // The bright part; its wide glow and its streak worked out on cells (see
        // bloom.wgsl `bloom_step`), its tight glow pixel by pixel; all added to the image.
        // The order keeps few results alive at once.
        static STEPS: [Step; 10] = [
            step(Kernel::BloomBright, From::Port(0), From::None, From::None),
            step(Kernel::BloomWideDown, From::Step(0), From::None, From::None),
            step(
                Kernel::BloomWideCellsHorizontal,
                From::Step(1),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomWideCellsVertical,
                From::Step(2),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomStreakDown,
                From::Step(0),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomStreakCellsHorizontal,
                From::Step(4),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomStreakCellsVertical,
                From::Step(5),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomTightHorizontal,
                From::Step(0),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomTightVertical,
                From::Step(7),
                From::None,
                From::None,
            ),
            COMBINE,
        ];
        Passes::chain(&STEPS)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        matches!(self.intensity, Scalar::Constant { value } if value == 0.0)
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [
            sample("radius")?,
            sample("intensity")?,
            sample("threshold")?,
            sample("knee")?,
        ];
        p.extra = [self.tint[0], self.tint[1], self.tint[2], sample("streak")?];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::ZoomBlur {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::ZoomBlur)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        matches!(self.amount, Scalar::Constant { value } if value == 0.0)
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [sample("amount")?, sample("x")?, sample("y")?, 0.0];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::DiffractionSpikes {
    fn passes(&self) -> Passes {
        use super::{From, Step};
        static STEPS: [Step; 2] = [
            Step {
                kernel: Kernel::SpikesScatter,
                inputs: [From::None, From::Port(0), From::None, From::None],
            },
            Step {
                kernel: Kernel::SpikesResolve,
                inputs: [From::Step(0), From::Port(0), From::None, From::None],
            },
        ];
        Passes::chain(&STEPS)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        matches!(self.intensity, Scalar::Constant { value } if value == 0.0)
            || matches!(self.length, Scalar::Constant { value } if value < 1.0)
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [
            sample("threshold")?,
            sample("length")?,
            sample("intensity")?,
            sample("angle")?.to_radians(),
        ];
        p.extra = [
            self.points as f32,
            sample("secondary")?,
            sample("fringe")?,
            0.0,
        ];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::LightWrap {
    fn passes(&self) -> Passes {
        use super::{From, Step};
        const fn step(kernel: Kernel, a: From, b: From, c: From) -> Step {
            Step {
                kernel,
                inputs: [a, b, c, From::None],
            }
        }
        // The glow's wide blur, on cells (see bloom.wgsl): here it blurs the background
        // (port 1), then the foreground (port 0), for the combine.
        static STEPS: [Step; 7] = [
            step(Kernel::BloomWideDown, From::Port(1), From::None, From::None),
            step(
                Kernel::BloomWideCellsHorizontal,
                From::Step(0),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomWideCellsVertical,
                From::Step(1),
                From::None,
                From::None,
            ),
            step(Kernel::BloomWideDown, From::Port(0), From::None, From::None),
            step(
                Kernel::BloomWideCellsHorizontal,
                From::Step(3),
                From::None,
                From::None,
            ),
            step(
                Kernel::BloomWideCellsVertical,
                From::Step(4),
                From::None,
                From::None,
            ),
            step(
                Kernel::LightWrapCombine,
                From::Port(0),
                From::Step(2),
                From::Step(5),
            ),
        ];
        Passes::chain(&STEPS)
    }
    fn shareable(&self) -> bool {
        true
    }
    fn identity(&self) -> bool {
        matches!(self.amount, Scalar::Constant { value } if value == 0.0)
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [sample("radius")?, sample("amount")?, 0.0, 0.0];
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::Shader {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::Custom)
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        // The frame's time, for a shader that reads it; one that does not is the same
        // picture at every time and is told none, so its result can be kept.
        let seconds = if veylvik_shader::reads_time(&self.code) {
            cx.time.seconds().map_err(|e| error(e.to_string()))?
        } else {
            0.0
        };
        p.size_op[2] = (seconds as f32).to_bits();
        p.size_op[3] = u32::from(cx.node.inputs.contains_key("image"))
            | u32::from(cx.node.inputs.contains_key("second")) << 1;
        p.values = [sample("p1")?, sample("p2")?, sample("p3")?, sample("p4")?];
        p.extra = [sample("p5")?, sample("p6")?, sample("p7")?, sample("p8")?];
        for (value, name) in p
            .more
            .iter_mut()
            .zip(["p9", "p10", "p11", "p12", "p13", "p14", "p15", "p16"])
        {
            *value = sample(name)?;
        }
        // Where the followed object is in the frame, through the scene's first camera.
        if let Some(target) = self.follow {
            p.anchor = [0.0, 0.0, -1.0, 0.0];
            if let Some(root) = cx.node.inputs.get("scene") {
                let by_id: std::collections::BTreeMap<_, _> =
                    cx.nodes.iter().map(|n| (n.id, n)).collect();
                let lookup = |id| by_id.get(&id).copied();
                let scene = veylvik_scene::evaluate_in(
                    &veylvik_scene::Graph {
                        width: cx.width,
                        height: cx.height,
                        node: &lookup,
                    },
                    *root,
                    cx.time,
                )
                .map_err(error)?;
                let camera = scene.camera(1, cx.width, cx.height);
                if let Some(centre) = scene.centre(target)
                    && let Some((at, _)) = camera.project(centre, cx.width, cx.height)
                {
                    // How much of it shows past the scene's other solid objects.
                    let eye = veylvik_scene::math::point(&camera.world, [0.0; 3]);
                    let seen =
                        veylvik_scene::pick::seen(&scene, eye, centre, target).map_err(error)?;
                    p.anchor = [at[0], at[1], 1.0, seen];
                }
            }
        }
        Ok(())
    }
}
impl RenderNode for veylvik_document::nodes::GridWarp {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::GridWarp)
    }
    fn identity(&self) -> bool {
        self.points.iter().all(|p| *p == [0.0; 2])
            || matches!(self.amount, Scalar::Constant { value } if value == 0.0)
    }
    /// The mesh's offsets as a columns x rows image; one image per distinct mesh.
    fn has_data(&self) -> bool {
        true
    }
    fn data(&self, _cx: &Cx<'_>) -> Result<Option<std::sync::Arc<crate::Image>>> {
        Ok(grid_mesh(self))
    }
    fn params(
        &self,
        _cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        p.values = [
            self.columns as f32,
            self.rows as f32,
            sample("amount")?,
            0.0,
        ];
        Ok(())
    }
}
/// The mesh's offsets as a columns x rows image; one image per distinct mesh.
fn grid_mesh(warp: &veylvik_document::nodes::GridWarp) -> Option<std::sync::Arc<crate::Image>> {
    type Kept = Vec<((u32, Vec<[f32; 2]>), std::sync::Arc<crate::Image>)>;
    static MESHES: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let key = (warp.columns, warp.points.clone());
    let mut kept = MESHES.lock().ok()?;
    if let Some((_, image)) = kept.iter().find(|(k, _)| *k == key) {
        return Some(image.clone());
    }
    let image = std::sync::Arc::new(
        crate::Image::data(
            warp.columns,
            warp.rows,
            warp.points.iter().map(|p| [p[0], p[1], 0.0, 1.0]).collect(),
        )
        .ok()?,
    );
    if kept.len() >= 64 {
        kept.remove(0);
    }
    kept.push((key, image.clone()));
    Some(image)
}
impl RenderNode for veylvik_document::nodes::ShapeWarp {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::GridWarp)
    }
    fn identity(&self) -> bool {
        (self.from.keys.is_empty()
            && self.to.keys.is_empty()
            && self.from.commands == self.to.commands)
            || matches!(self.amount, Scalar::Constant { value } if value == 0.0)
    }
    fn has_data(&self) -> bool {
        true
    }
    /// The mesh that carries the start shape onto the end shape at `time`; the same
    /// shapes give the same image, so a still warp stays cached.
    fn data(&self, cx: &Cx<'_>) -> Result<Option<std::sync::Arc<crate::Image>>> {
        let (time, width, height) = (cx.time, cx.width, cx.height);
        type Key = (
            Vec<veylvik_document::vector::PathCommand>,
            Vec<veylvik_document::vector::PathCommand>,
            [u32; 3],
        );
        static FIELDS: std::sync::Mutex<Vec<(Key, std::sync::Arc<crate::Image>)>> =
            std::sync::Mutex::new(Vec::new());
        let (from, to) = (self.from.at(time)?, self.to.at(time)?);
        let reach = self.reach.at(time)?;
        let key = (
            from.commands.clone(),
            to.commands.clone(),
            [width, height, reach.to_bits()],
        );
        let mut kept = FIELDS
            .lock()
            .map_err(|_| error("warp field lock poisoned"))?;
        if let Some((_, image)) = kept.iter().find(|(k, _)| *k == key) {
            return Ok(Some(image.clone()));
        }
        let field = veylvik_warp::field(&from, &to, width, height, reach).map_err(error)?;
        let image = std::sync::Arc::new(crate::Image::data(
            field.columns,
            field.rows,
            field
                .offsets
                .iter()
                .map(|o| [o[0], o[1], 0.0, 1.0])
                .collect(),
        )?);
        if kept.len() >= 16 {
            kept.remove(0);
        }
        kept.push((key, image.clone()));
        Ok(Some(image))
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let (columns, rows) = veylvik_warp::sides(cx.width, cx.height);
        p.values = [columns as f32, rows as f32, sample("amount")?, 0.0];
        Ok(())
    }
}

/// Computed by the registered effect host (see `effect_hook`); with no plugin chosen the
/// source passes on.
impl RenderNode for veylvik_document::nodes::OfxEffect {
    fn passes(&self) -> Passes {
        Passes::One(Kernel::External)
    }
    fn identity(&self) -> bool {
        self.plugin.is_empty()
    }
}
