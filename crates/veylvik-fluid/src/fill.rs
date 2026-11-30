//! The droplets that fill a closed mesh: the points of an even lattice that lie inside it, found row by row from where each row crosses its surface.

use crate::*;

/// Points of a lattice `spacing` apart inside the closed mesh (`vertices`, `triangles`),
/// at most `most` (the rest are left out).
pub fn inside_points(
    vertices: &[V3],
    triangles: &[[u32; 3]],
    spacing: f32,
    most: usize,
) -> Vec<V3> {
    let spacing = spacing.max(1e-3);
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    if vertices.is_empty() || triangles.is_empty() {
        return Vec::new();
    }
    // Rows along x, offset off the lattice so no row runs exactly along an edge.
    let offset = [0.5, 0.5137, 0.4871].map(|o| o * spacing);
    let rows = [1, 2].map(|k| ((hi[k] - lo[k]) / spacing).ceil().max(1.0) as usize);
    let at = |k: usize, i: usize| lo[k] + offset[k] + i as f32 * spacing;
    let mut crossings: Vec<Vec<f32>> = vec![Vec::new(); rows[0] * rows[1]];
    for t in triangles {
        let [a, b, c] = t.map(|k| vertices.get(k as usize).copied().unwrap_or([0.0; 3]));
        let (y0, y1) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        let (z0, z1) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
        let first =
            |v: f32, k: usize| (((v - lo[k] - offset[k]) / spacing).ceil().max(0.0)) as usize;
        let last = |v: f32, k: usize| (((v - lo[k] - offset[k]) / spacing).floor()) as i64;
        let (jy, ly) = (first(y0, 1), last(y1, 1).min(rows[0] as i64 - 1));
        let (jz, lz) = (first(z0, 2), last(z1, 2).min(rows[1] as i64 - 1));
        for j in jy as i64..=ly {
            for k in jz as i64..=lz {
                let (y, z) = (at(1, j as usize), at(2, k as usize));
                // Where the row meets the triangle seen along x (barycentric in y, z).
                let d = (b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2]);
                if d.abs() < 1e-12 {
                    continue;
                }
                let u = ((y - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (z - a[2])) / d;
                let v = ((b[1] - a[1]) * (z - a[2]) - (y - a[1]) * (b[2] - a[2])) / d;
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let x = a[0] + u * (b[0] - a[0]) + v * (c[0] - a[0]);
                crossings[j as usize * rows[1] + k as usize].push(x);
            }
        }
    }
    let mut out = Vec::new();
    for j in 0..rows[0] {
        for k in 0..rows[1] {
            let row = &mut crossings[j * rows[1] + k];
            row.sort_by(f32::total_cmp);
            for pair in row.as_chunks::<2>().0 {
                let start = ((pair[0] - lo[0] - offset[0]) / spacing).ceil().max(0.0) as i64;
                let end = ((pair[1] - lo[0] - offset[0]) / spacing).floor() as i64;
                for i in start..=end {
                    if out.len() >= most {
                        return out;
                    }
                    out.push([at(0, i as usize), at(1, j), at(2, k)]);
                }
            }
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_cube_holds_as_many_points_as_its_volume_allows() {
        let v: Vec<V3> = (0..8)
            .map(|i| {
                [
                    (i & 1) as f32 * 100.0,
                    ((i >> 1) & 1) as f32 * 100.0,
                    ((i >> 2) & 1) as f32 * 100.0,
                ]
            })
            .collect();
        let quads = [
            [0, 1, 3, 2],
            [4, 6, 7, 5],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ];
        let t: Vec<[u32; 3]> = quads
            .iter()
            .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
            .collect();
        let p = inside_points(&v, &t, 10.0, 1_000_000);
        assert_eq!(p.len(), 1000);
        assert!(p.iter().all(|p| p.iter().all(|c| *c > 0.0 && *c < 100.0)));
    }
}
