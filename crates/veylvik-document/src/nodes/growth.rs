//! Growth: lines that branch as they grow (a tree, lightning, veins, circuitry), from one root,
//! each generation forking into thinner, shorter branches; Growth draws them out over time.
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, other, scalar};
use crate::*;
use serde::{Deserialize, Serialize};

/// The most branches in the last generation (so the outline stays within its limits).
pub const MAX_TIPS: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    /// Which of the possible growths: each seed branches its own way.
    pub seed: u32,
    /// Where the root starts, in pixels, and the way it grows (degrees clockwise from
    /// right: -90 is up).
    pub x: Scalar,
    pub y: Scalar,
    pub angle: Scalar,
    /// The root's length in pixels; each generation's branches are `shrink` times as long.
    pub length: Scalar,
    pub shrink: Scalar,
    /// Generations of branches (1 to 10), each branch forking into `branches` (1 to 4).
    pub generations: u32,
    pub branches: u32,
    /// Degrees between the outermost children of a fork, and how far each turns at random.
    pub spread: Scalar,
    pub jitter: Scalar,
    /// How much a branch bows (0 straight, 1 strongly).
    pub bend: Scalar,
    /// The root's stroke width in pixels; each generation's is `taper` times as wide.
    pub width: Scalar,
    pub taper: Scalar,
    /// How much has grown, 0 to 1: the generations grow one after another, each branch from
    /// its fork outwards; key it to grow the whole thing.
    pub growth: Scalar,
    /// Straight scene-linear RGB (0..=64) and opacity.
    pub color: [f32; 4],
}
pub static GROWTH: NodeType = NodeType {
    type_id: "growth",
    version: 1,
    label: "Growth",
    description: "Lines that branch as they grow: a root from x, y heading Angle degrees (clockwise from right; -90 is up), Length pixels long, forking at its tip into Branches children Spread degrees apart (each turned up to Jitter degrees at random by the Seed), each Shrink times as long and Taper times as thin as its parent, for Generations generations (at most 2000 tips). Bend bows each branch. Growth, 0 to 1, is how much has grown: the generations grow one after another, each branch out from its fork; key it from 0 to 1 to grow a tree, lightning, veins or circuitry. Drawn as round-capped lines in Colour (straight scene-linear RGB, brighter than white allowed, and opacity).",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("seed", ParameterKind::Seed, "integer"),
        scalar("x", "pixels", -1_000_000.0, 1_000_000.0, 320.0),
        scalar("y", "pixels", -1_000_000.0, 1_000_000.0, 340.0),
        scalar("angle", "degrees", -36000.0, 36000.0, -90.0),
        scalar("length", "pixels", 0.0, 16384.0, 90.0),
        scalar("shrink", "factor", 0.05, 1.5, 0.72),
        crate::registry::integer("generations", "count", 1, 10, 6),
        crate::registry::integer("branches", "count", 1, 4, 2),
        scalar("spread", "degrees", 0.0, 360.0, 50.0),
        scalar("jitter", "degrees", 0.0, 180.0, 12.0),
        scalar("bend", "amount", 0.0, 1.0, 0.2),
        scalar("width", "pixels", 0.0, 4000.0, 8.0),
        scalar("taper", "factor", 0.05, 1.5, 0.7),
        scalar("growth", "share", 0.0, 1.0, 1.0),
        Parameter {
            default: 1.0,
            ..other("color", ParameterKind::Color, "linear RGBA")
        },
    ],
};
node!(
    Growth,
    GROWTH,
    [
        x, y, angle, length, shrink, spread, jitter, bend, width, taper, growth
    ],
    {
        fn validate(&self) -> Result<()> {
            if !(1..=10).contains(&self.generations) || !(1..=4).contains(&self.branches) {
                return fail("Growth needs 1 to 10 generations and 1 to 4 branches a fork");
            }
            if self.tips() > MAX_TIPS {
                return fail(format!(
                    "Growth would have {} tips; at most {MAX_TIPS} (fewer generations or branches)",
                    self.tips()
                ));
            }
            vector::validate_stroke_colour(self.color)
        }
    }
);
/// One generation of a growth at a moment: its branches as lines, and their width.
#[derive(Debug, Clone)]
pub struct Generation {
    pub lines: vector::PathMask,
    pub width: f32,
}
impl Growth {
    /// The branches of the last generation.
    pub fn tips(&self) -> usize {
        (self.branches as usize).saturating_pow(self.generations.saturating_sub(1))
    }
    /// What has grown at `time`, generation by generation (those not yet begun left out).
    pub fn at(&self, time: Time) -> Result<Vec<Generation>> {
        let v = |s: &Scalar| s.at(time);
        let (shrink, taper) = (v(&self.shrink)?, v(&self.taper)?);
        let (spread, jitter, bend) = (v(&self.spread)?, v(&self.jitter)?, v(&self.bend)?);
        let grown = v(&self.growth)?.clamp(0.0, 1.0) * self.generations as f32;
        let limit = vector::MAX_PATH_COORDINATE;
        let point = |p: [f32; 2]| p.map(|c| c.clamp(-limit, limit));
        // Each branch: where it starts and its heading in degrees.
        let mut forks = vec![([v(&self.x)?, v(&self.y)?], v(&self.angle)?)];
        let (mut length, mut width) = (v(&self.length)?, v(&self.width)?);
        let mut out = Vec::new();
        for generation in 0..self.generations {
            let share = (grown - generation as f32).clamp(0.0, 1.0);
            if share <= 0.0 {
                break;
            }
            let mut commands = Vec::new();
            let mut next = Vec::new();
            for (i, (start, heading)) in forks.iter().enumerate() {
                let random = |salt: u32| unit(self.seed, generation, i as u32, salt);
                let turn = heading + (random(0) * 2.0 - 1.0) * jitter;
                let (sin, cos) = turn.to_radians().sin_cos();
                let end = [start[0] + cos * length, start[1] + sin * length];
                // Bowed to one side by up to a third of its length.
                let side = (random(1) * 2.0 - 1.0) * bend * length / 3.0;
                let middle = [
                    (start[0] + end[0]) * 0.5 - sin * side,
                    (start[1] + end[1]) * 0.5 + cos * side,
                ];
                // Drawn out from the fork: the curve cut at `share` (de Casteljau).
                let lerp = |a: [f32; 2], b: [f32; 2]| {
                    [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share]
                };
                let (control, tip) = (
                    lerp(*start, middle),
                    lerp(lerp(*start, middle), lerp(middle, end)),
                );
                commands.push(vector::PathCommand::Move { to: point(*start) });
                commands.push(vector::PathCommand::Quad {
                    control: point(control),
                    to: point(tip),
                });
                let count = self.branches;
                for child in 0..count {
                    let along = if count == 1 {
                        0.0
                    } else {
                        child as f32 / (count - 1) as f32 - 0.5
                    };
                    next.push((end, turn + along * spread));
                }
            }
            out.push(Generation {
                lines: vector::PathMask {
                    keys: Vec::new(),
                    fill_rule: vector::FillRule::NonZero,
                    commands,
                },
                width,
            });
            forks = next;
            length *= shrink;
            width *= taper;
        }
        Ok(out)
    }
}
/// A repeatable value in 0..1 for a branch.
fn unit(seed: u32, generation: u32, index: u32, salt: u32) -> f32 {
    let mut v = seed
        ^ generation.wrapping_mul(0x9e37_79b9)
        ^ index.wrapping_mul(0x85eb_ca6b)
        ^ salt.wrapping_mul(0xc2b2_ae35);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
    v ^= v >> 16;
    (v >> 8) as f32 / (1u32 << 24) as f32
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tree() -> Growth {
        serde_json::from_value::<crate::Operation>(GROWTH.default_operation())
            .map(|op| match op {
                crate::Operation::Growth(g) => g,
                _ => unreachable!(),
            })
            .unwrap()
    }
    #[test]
    fn a_growth_forks_generation_by_generation_and_grows_out_over_time() {
        let t = Time::new(0, 1).unwrap();
        let mut g = tree();
        g.validate().unwrap();
        let all = g.at(t).unwrap();
        assert_eq!(all.len(), 6);
        // Each generation has twice the branches of the one before, thinner.
        for (k, generation) in all.iter().enumerate() {
            assert_eq!(generation.lines.commands.len(), 2 * 2usize.pow(k as u32));
            generation.lines.validate().unwrap();
        }
        assert!(all[1].width < all[0].width);
        // Halfway, three generations: the third whole, none begun after it.
        g.growth = 0.5.into();
        assert_eq!(g.at(t).unwrap().len(), 3);
        g.growth = 0.0.into();
        assert!(g.at(t).unwrap().is_empty());
        // Another seed branches another way; the same seed the same way.
        let tip = |g: &Growth| match g.at(t).unwrap().last().unwrap().lines.commands[1] {
            vector::PathCommand::Quad { to, .. } => to,
            _ => unreachable!(),
        };
        let mut other = tree();
        other.seed = 7;
        assert_ne!(tip(&tree()), tip(&other));
        assert_eq!(tip(&tree()), tip(&tree()));
        // Too many tips is refused.
        g.generations = 10;
        g.branches = 4;
        assert!(g.validate().is_err());
    }
}
