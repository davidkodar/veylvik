//! What cloth is kept off: balls exactly, any other solid by its triangles as they move between two records, found through a grid of cells; a point inside the thickness is pushed back to the side it came from and slowed along the surface by friction.
use crate::*;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A thing cloth hits but never moves: its shape in its own frame.
#[derive(Debug, Clone)]
pub enum ColliderShape {
    /// A ball about its frame's middle.
    Ball { radius: f32 },
    /// Any other solid (or open surface) by its triangles.
    Mesh {
        vertices: Vec<V3>,
        triangles: Vec<[u32; 3]>,
    },
}
#[derive(Debug, Clone)]
pub struct Collider {
    pub shape: ColliderShape,
    /// Where it is when the simulation starts (later moments come from the caller).
    pub world: Mat4,
}

#[derive(Default)]
pub(crate) struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 {
            0xcbf2_9ce4_8422_2325
        } else {
            self.0
        };
        for b in bytes {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        self.0 = h;
    }
}
pub(crate) type Cells<T> = HashMap<[i32; 3], Vec<T>, BuildHasherDefault<Fnv>>;
/// Cells one triangle may be filed in before it is asked of every point instead.
const MOST_CELLS: usize = 512;

/// The colliders between two records, ready to be asked where they are in between (also
/// what other simulations, liquids among them, are kept off).
pub struct Obstacles {
    /// Each ball's middle at the first record and the next, and its radius.
    balls: Vec<(V3, V3, f32)>,
    /// Every triangle's corners at the first record and the next.
    from: Vec<V3>,
    to: Vec<V3>,
    triangles: Vec<[u32; 3]>,
    cell: f32,
    grid: Cells<u32>,
    /// Triangles too large to file: asked of every point.
    large: Vec<u32>,
}
fn largest_scale(m: &Mat4) -> f32 {
    (0..3)
        .map(|c| (m[0][c] * m[0][c] + m[1][c] * m[1][c] + m[2][c] * m[2][c]).sqrt())
        .fold(0.0, f32::max)
}
pub(crate) fn cell_of(p: V3, cell: f32) -> [i32; 3] {
    p.map(|v| (v / cell).floor() as i32)
}
impl Obstacles {
    /// The colliders as they are at two records (`from` and `to` give each one's frame),
    /// filed for points within `thickness` of them; `spacing` is the cloth's thread
    /// length, the smallest cell worth making.
    pub fn new(
        colliders: &[Collider],
        from: &[Mat4],
        to: &[Mat4],
        thickness: f32,
        spacing: f32,
    ) -> Self {
        let mut placed = Obstacles {
            balls: Vec::new(),
            from: Vec::new(),
            to: Vec::new(),
            triangles: Vec::new(),
            cell: 1.0,
            grid: Cells::default(),
            large: Vec::new(),
        };
        for (i, c) in colliders.iter().enumerate() {
            let (a, b) = (
                from.get(i).unwrap_or(&c.world),
                to.get(i).unwrap_or(&c.world),
            );
            match &c.shape {
                ColliderShape::Ball { radius } => placed.balls.push((
                    transform(a, [0.0; 3]),
                    transform(b, [0.0; 3]),
                    radius * largest_scale(a),
                )),
                ColliderShape::Mesh {
                    vertices,
                    triangles,
                } => {
                    let base = placed.from.len() as u32;
                    placed
                        .from
                        .extend(vertices.iter().map(|v| transform(a, *v)));
                    placed.to.extend(vertices.iter().map(|v| transform(b, *v)));
                    let n = vertices.len() as u32;
                    placed.triangles.extend(
                        triangles
                            .iter()
                            .filter(|t| t.iter().all(|&k| k < n))
                            .map(|t| t.map(|k| k + base)),
                    );
                }
            }
        }
        // Cells about as large as a typical triangle, never smaller than a thread.
        let mut edges: Vec<f32> = placed
            .triangles
            .iter()
            .map(|t| {
                let [p, q, r] = t.map(|k| placed.from[k as usize]);
                length(sub(q, p))
                    .max(length(sub(r, q)))
                    .max(length(sub(p, r)))
            })
            .collect();
        let typical = if edges.is_empty() {
            0.0
        } else {
            let middle = edges.len() / 2;
            *edges.select_nth_unstable_by(middle, f32::total_cmp).1
        };
        placed.cell = typical.max(spacing).max(4.0 * thickness).max(1e-3);
        let pad = thickness + 0.5 * placed.cell;
        for (index, t) in placed.triangles.iter().enumerate() {
            let corners = t
                .iter()
                .flat_map(|&k| [placed.from[k as usize], placed.to[k as usize]]);
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for p in corners {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k] - pad);
                    hi[k] = hi[k].max(p[k] + pad);
                }
            }
            let (l, h) = (cell_of(lo, placed.cell), cell_of(hi, placed.cell));
            let count: usize = (0..3).map(|k| (h[k] - l[k] + 1) as usize).product();
            if count > MOST_CELLS {
                placed.large.push(index as u32);
                continue;
            }
            for x in l[0]..=h[0] {
                for y in l[1]..=h[1] {
                    for z in l[2]..=h[2] {
                        placed.grid.entry([x, y, z]).or_default().push(index as u32);
                    }
                }
            }
        }
        placed
    }
    pub fn is_empty(&self) -> bool {
        self.balls.is_empty() && self.triangles.is_empty()
    }
    /// The point `x` (which was at `prev` a step ago) kept off every collider as they are
    /// `then` and `now` of the way from the first record to the next, `thickness` away
    /// from their surfaces, slowed along them by `friction`. Says whether it touched.
    pub fn resolve(
        &self,
        mut x: V3,
        prev: V3,
        then: f32,
        now: f32,
        thickness: f32,
        friction: f32,
    ) -> (V3, bool) {
        let mut touched = false;
        for &(a, b, radius) in &self.balls {
            let centre = lerp(a, b, now);
            let d = sub(x, centre);
            let l = length(d);
            let reach = radius + thickness;
            if l >= reach {
                continue;
            }
            let n = if l > 1e-6 {
                scaled(d, 1.0 / l)
            } else {
                [0.0, -1.0, 0.0]
            };
            let depth = reach - l;
            x = add(x, scaled(n, depth));
            let moved = sub(centre, lerp(a, b, then));
            x = slowed(x, prev, moved, n, depth, friction);
            touched = true;
        }
        if self.triangles.is_empty() {
            return (x, touched);
        }
        let near = self
            .grid
            .get(&cell_of(x, self.cell))
            .into_iter()
            .flatten()
            .chain(&self.large);
        let step = length(sub(x, prev));
        for &index in near {
            let t = self.triangles[index as usize];
            let p = t.map(|k| lerp(self.from[k as usize], self.to[k as usize], now));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let area = length(n);
            if area < 1e-9 {
                continue;
            }
            let n = scaled(n, 1.0 / area);
            let w = closest(x, p);
            let c = add(
                add(scaled(p[0], w[0]), scaled(p[1], w[1])),
                scaled(p[2], w[2]),
            );
            let e = sub(x, c);
            if length(e) > thickness + step + 1e-3 {
                continue;
            }
            // Back to the side it came from.
            let came = dot(sub(prev, c), n);
            let side = if came.abs() > 1e-6 {
                came.signum()
            } else if dot(e, n) < 0.0 {
                -1.0
            } else {
                1.0
            };
            let n = scaled(n, side);
            let depth = thickness - dot(e, n);
            if depth <= 0.0 {
                continue;
            }
            x = add(x, scaled(n, depth));
            let before = t.map(|k| lerp(self.from[k as usize], self.to[k as usize], then));
            let moved = (0..3).fold([0.0; 3], |m, k| add(m, scaled(sub(p[k], before[k]), w[k])));
            x = slowed(x, prev, moved, n, depth, friction);
            touched = true;
        }
        (x, touched)
    }
}
/// `x` with its slide along a surface (facing `n`, which moved by `moved` this step)
/// cut by friction in proportion to how far it was pushed out.
pub(crate) fn slowed(x: V3, prev: V3, moved: V3, n: V3, depth: f32, friction: f32) -> V3 {
    let slide = sub(sub(x, prev), moved);
    let along = sub(slide, scaled(n, dot(slide, n)));
    let l = length(along);
    if l < 1e-9 {
        return x;
    }
    sub(x, scaled(along, (friction * depth / l).min(1.0)))
}
/// The weights of the point of triangle `t` closest to `p`.
fn closest(p: V3, t: [V3; 3]) -> V3 {
    let [a, b, c] = t;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    [1.0 - v - w, v, w]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_closest_point_of_a_triangle_is_inside_it_or_on_its_edge() {
        let t = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let w = closest([2.0, 2.0, 5.0], t);
        assert!(
            (w[0] - 0.6).abs() < 1e-6 && (w[1] - 0.2).abs() < 1e-6 && (w[2] - 0.2).abs() < 1e-6
        );
        assert_eq!(closest([-5.0, -5.0, 0.0], t), [1.0, 0.0, 0.0]);
        let w = closest([5.0, -3.0, 0.0], t);
        assert!((w[0] - 0.5).abs() < 1e-6 && (w[1] - 0.5).abs() < 1e-6);
    }
}
