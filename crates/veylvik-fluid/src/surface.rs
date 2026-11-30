//! The surface round a liquid's droplets: a smooth field summed from a kernel round each droplet on a sparse grid (only blocks near droplets exist), turned into a mesh by surface nets where the field crosses its level, smoothed without shrinking and lit by its faces' normals.
use crate::*;
use std::collections::HashMap;

/// A liquid's surface as a mesh in the world.
#[derive(Debug, Clone, Default)]
pub struct Surface {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub indices: Vec<u32>,
}
/// Grid points a block holds along each side.
const BLOCK: i32 = 8;
/// Vertices a surface may hold.
const MOST_VERTICES: usize = 4_000_000;

struct Field {
    blocks: HashMap<u64, Vec<f32>>,
}
impl Field {
    fn block_of(g: [i32; 3]) -> (u64, usize) {
        let b = g.map(|v| v.div_euclid(BLOCK));
        let l = g.map(|v| v.rem_euclid(BLOCK) as usize);
        let side = BLOCK as usize;
        (pack(b), (l[2] * side + l[1]) * side + l[0])
    }
    fn get(&self, g: [i32; 3]) -> f32 {
        let (b, i) = Self::block_of(g);
        self.blocks.get(&b).map_or(0.0, |v| v[i])
    }
}
/// The surface round `points` (droplets `spacing` apart), with `smooth` rounds of
/// smoothing (0 to 8).
pub fn surface(points: &[V3], spacing: f32, smooth: usize) -> Surface {
    let spacing = spacing.max(0.5);
    let cell = 0.5 * spacing;
    let reach = 2.0 * spacing;
    let kernel = |r2: f32| {
        let q = 1.0 - r2 / (reach * reach);
        if q > 0.0 { q * q * q } else { 0.0 }
    };
    // The field inside a resting lattice of droplets, and the level the surface sits at.
    let mut full = 0.0;
    for i in -2i32..=2 {
        for j in -2i32..=2 {
            for k in -2i32..=2 {
                let d = [i, j, k].map(|c| c as f32 * spacing);
                full += kernel(dot(d, d));
            }
        }
    }
    let level = 0.3 * full;
    let mut field = Field {
        blocks: HashMap::new(),
    };
    let span = (reach / cell).ceil() as i32;
    let side = BLOCK as usize;
    for p in points {
        let c = cell_of(*p, cell);
        // Blocks one cell lower too, so every cell the surface crosses has its own.
        let (lo, hi) = (c.map(|v| v - span - 1), c.map(|v| v + span + 1));
        let (blo, bhi) = (
            lo.map(|v| v.div_euclid(BLOCK)),
            hi.map(|v| v.div_euclid(BLOCK)),
        );
        for bx in blo[0]..=bhi[0] {
            for by in blo[1]..=bhi[1] {
                for bz in blo[2]..=bhi[2] {
                    field
                        .blocks
                        .entry(pack([bx, by, bz]))
                        .or_insert_with(|| vec![0.0; side * side * side]);
                }
            }
        }
        for x in c[0] - span..=c[0] + span + 1 {
            for y in c[1] - span..=c[1] + span + 1 {
                for z in c[2] - span..=c[2] + span + 1 {
                    let g = [x, y, z];
                    let d = sub(g.map(|v| v as f32 * cell), *p);
                    let w = kernel(dot(d, d));
                    if w > 0.0 {
                        let (b, i) = Field::block_of(g);
                        if let Some(block) = field.blocks.get_mut(&b) {
                            block[i] += w;
                        }
                    }
                }
            }
        }
    }
    let mut keys: Vec<u64> = field.blocks.keys().copied().collect();
    keys.sort_unstable();
    let unpack = |k: u64| {
        let part = |s: u32| ((k >> s) & ((1 << 21) - 1)) as i32 - (1 << 20);
        [part(42), part(21), part(0)]
    };
    const CORNERS: [[i32; 3]; 8] = [
        [0, 0, 0],
        [1, 0, 0],
        [0, 1, 0],
        [1, 1, 0],
        [0, 0, 1],
        [1, 0, 1],
        [0, 1, 1],
        [1, 1, 1],
    ];
    const EDGES: [[usize; 2]; 12] = [
        [0, 1],
        [2, 3],
        [4, 5],
        [6, 7],
        [0, 2],
        [1, 3],
        [4, 6],
        [5, 7],
        [0, 4],
        [1, 5],
        [2, 6],
        [3, 7],
    ];
    let mut out = Surface::default();
    let mut vertex_of: HashMap<u64, u32> = HashMap::new();
    let at = |g: [i32; 3]| g.map(|v| v as f32 * cell);
    for &key in &keys {
        let base = unpack(key).map(|v| v * BLOCK);
        for lz in 0..BLOCK {
            for ly in 0..BLOCK {
                for lx in 0..BLOCK {
                    let g = [base[0] + lx, base[1] + ly, base[2] + lz];
                    let v: [f32; 8] =
                        CORNERS.map(|c| field.get([g[0] + c[0], g[1] + c[1], g[2] + c[2]]));
                    let inside = v.iter().filter(|x| **x > level).count();
                    if inside == 0 || inside == 8 || out.positions.len() >= MOST_VERTICES {
                        continue;
                    }
                    let mut sum = [0.0f32; 3];
                    let mut count = 0.0;
                    for e in EDGES {
                        let (a, b) = (v[e[0]], v[e[1]]);
                        if (a > level) != (b > level) {
                            let t = (level - a) / (b - a);
                            let (ca, cb) = (CORNERS[e[0]], CORNERS[e[1]]);
                            let pa = at([g[0] + ca[0], g[1] + ca[1], g[2] + ca[2]]);
                            let pb = at([g[0] + cb[0], g[1] + cb[1], g[2] + cb[2]]);
                            sum = add(sum, lerp(pa, pb, t));
                            count += 1.0;
                        }
                    }
                    vertex_of.insert(pack(g), out.positions.len() as u32);
                    out.positions.push(scaled(sum, 1.0 / count));
                }
            }
        }
    }
    // A quad across every grid edge the surface crosses, facing out of the liquid.
    let cellv = |g: [i32; 3]| vertex_of.get(&pack(g)).copied();
    for &key in &keys {
        let base = unpack(key).map(|v| v * BLOCK);
        for lz in 0..BLOCK {
            for ly in 0..BLOCK {
                for lx in 0..BLOCK {
                    let g = [base[0] + lx, base[1] + ly, base[2] + lz];
                    let here = field.get(g) > level;
                    for axis in 0..3 {
                        let mut e = [0; 3];
                        e[axis] = 1;
                        let there = field.get([g[0] + e[0], g[1] + e[1], g[2] + e[2]]) > level;
                        if here == there {
                            continue;
                        }
                        // The four cells round the edge, going round it.
                        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                        let around = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[du, dw]| {
                            let mut c = g;
                            c[u] -= 1 - du;
                            c[w] -= 1 - dw;
                            cellv(c)
                        });
                        let [Some(a), Some(b), Some(c), Some(d)] = around else {
                            continue;
                        };
                        let outward = if here { 1.0 } else { -1.0 };
                        for t in [[a, b, c], [a, c, d]] {
                            let [p, q, r] = t.map(|k| out.positions[k as usize]);
                            let n = cross3(sub(q, p), sub(r, p));
                            if n[axis] * outward >= 0.0 {
                                out.indices.extend(t);
                            } else {
                                out.indices.extend([t[0], t[2], t[1]]);
                            }
                        }
                    }
                }
            }
        }
    }
    // Smoothed without shrinking: a step towards the neighbours, then a slightly larger
    // one back (Taubin).
    if smooth > 0 && !out.indices.is_empty() {
        let mut links: Vec<Vec<u32>> = vec![Vec::new(); out.positions.len()];
        for t in out.indices.as_chunks::<3>().0 {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                links[a as usize].push(b);
                links[b as usize].push(a);
            }
        }
        for _ in 0..smooth.min(8) {
            for factor in [0.5f32, -0.53] {
                let moved: Vec<V3> = (0..out.positions.len())
                    .map(|i| {
                        let p = out.positions[i];
                        let l = &links[i];
                        if l.is_empty() {
                            return p;
                        }
                        let mean = scaled(
                            l.iter()
                                .fold([0.0; 3], |m, &j| add(m, out.positions[j as usize])),
                            1.0 / l.len() as f32,
                        );
                        add(p, scaled(sub(mean, p), factor))
                    })
                    .collect();
                out.positions = moved;
            }
        }
    }
    let mut normals = vec![[0.0f32; 3]; out.positions.len()];
    for t in out.indices.as_chunks::<3>().0 {
        let [p, q, r] = [t[0], t[1], t[2]].map(|k| out.positions[k as usize]);
        let n = cross3(sub(q, p), sub(r, p));
        for &k in t {
            normals[k as usize] = add(normals[k as usize], n);
        }
    }
    out.normals = normals
        .into_iter()
        .map(|n| {
            let l = length(n);
            if l > 1e-12 {
                scaled(n, 1.0 / l)
            } else {
                [0.0, -1.0, 0.0]
            }
        })
        .collect();
    out
}
fn cross3(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_ball_of_droplets_gets_a_closed_round_surface_about_its_size_facing_out() {
        let mut points = Vec::new();
        for i in -6i32..=6 {
            for j in -6i32..=6 {
                for k in -6i32..=6 {
                    let p = [i, j, k].map(|c| c as f32 * 10.0);
                    if length(p) <= 60.0 {
                        points.push(p);
                    }
                }
            }
        }
        let s = surface(&points, 10.0, 2);
        assert!(s.indices.len() > 300, "{}", s.indices.len());
        // Every vertex about the ball's radius (60, plus about half a spacing) from its middle.
        for p in &s.positions {
            let r = length(*p);
            assert!(r > 55.0 && r < 75.0, "a vertex {r} from the middle");
        }
        // Every face turned away from the middle.
        let outward = s
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|k| s.positions[k as usize]);
                let middle = scaled(add(add(a, b), c), 1.0 / 3.0);
                dot(cross3(sub(b, a), sub(c, a)), middle) > 0.0
            })
            .count();
        assert_eq!(outward, s.indices.len() / 3);
        // Closed: every edge is shared by two faces.
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in s.indices.as_chunks::<3>().0 {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        assert!(edges.values().all(|n| *n == 2));
    }
}
