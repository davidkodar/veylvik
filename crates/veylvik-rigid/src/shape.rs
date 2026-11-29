//! Collision proxies: a solid stood in for by the balls of an even grid that fall inside it, from which its mass, middle and resistance to turning follow.
use crate::*;

/// How a body touches things and how it turns: balls of one radius inside it.
#[derive(Debug, Clone)]
pub struct Proxy {
    /// The balls' middles, relative to `centre`.
    pub balls: Vec<V3>,
    pub radius: f32,
    /// The middle of its mass, where it was built.
    pub centre: V3,
    /// Its volume in cubic pixels (it is of even density).
    pub mass: f32,
    /// Its inertia about `centre`, in the axes it was built in.
    pub inertia: [[f32; 3]; 3],
}
/// The proxy of the closed mesh `triangles` over `vertices`: balls `spacing` apart, or
/// further apart when that would make more than `most` of them. A solid too thin to
/// hold one grid point gets one ball as thick as it is.
pub fn proxy(vertices: &[V3], triangles: &[[u32; 3]], spacing: f32, most: usize) -> Proxy {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    if vertices.is_empty() {
        lo = [0.0; 3];
        hi = [0.0; 3];
    }
    let extent = sub(hi, lo);
    let mut step = spacing
        .max((extent[0] * extent[1] * extent[2] / most.max(1) as f32).cbrt())
        .max(1e-3);
    let mut balls = Vec::new();
    for _ in 0..12 {
        balls = samples(vertices, triangles, lo, extent, step);
        if balls.len() <= most.max(1) {
            break;
        }
        step *= 1.25;
    }
    let (radius, cell) = if balls.is_empty() {
        balls.push(scaled(add(lo, hi), 0.5));
        let thin = extent[0].min(extent[1]).min(extent[2]);
        let r = (thin * 0.5).max(0.5);
        (r, r * 2.0)
    } else {
        (step * 0.75, step)
    };
    let centre = scaled(
        balls.iter().fold([0.0; 3], |s, b| add(s, *b)),
        1.0 / balls.len() as f32,
    );
    let each = cell * cell * cell;
    let mut inertia = [[0.0f32; 3]; 3];
    for b in &mut balls {
        *b = sub(*b, centre);
        let r = *b;
        let rr = dot(r, r);
        for (i, row) in inertia.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                let own = if i == j { rr + cell * cell / 6.0 } else { 0.0 };
                *value += each * (own - r[i] * r[j]);
            }
        }
    }
    let mass = each * balls.len() as f32;
    // Its corners: inner balls fall short of a solid's sharp ends, so a ball goes just
    // inside each end it sticks out to along its eight diagonals and six axes, touching
    // that point (unless a ball is already about there); they shape how it touches
    // things, not how heavy it is.
    let mut ends: Vec<V3> = Vec::new();
    let mut directions: Vec<V3> = Vec::new();
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                directions.push([x, y, z]);
            }
        }
    }
    for k in 0..3 {
        for sign in [-1.0, 1.0] {
            let mut d = [0.0; 3];
            d[k] = sign;
            directions.push(d);
        }
    }
    for d in directions {
        let Some(far) = vertices
            .iter()
            .max_by(|a, b| dot(**a, d).total_cmp(&dot(**b, d)))
        else {
            continue;
        };
        let arm = sub(*far, centre);
        let reach = length(arm);
        if reach <= radius {
            continue;
        }
        let ball = scaled(arm, (reach - radius) / reach);
        if !ends
            .iter()
            .chain(&balls)
            .any(|b| length(sub(*b, ball)) < radius)
        {
            ends.push(ball);
        }
    }
    balls.extend(ends);
    Proxy {
        mass,
        balls,
        radius,
        centre,
        inertia,
    }
}
/// Grid points inside the mesh: one ray along x for each row of the grid, its
/// crossings paired into the stretches that lie inside.
fn samples(vertices: &[V3], triangles: &[[u32; 3]], lo: V3, extent: V3, step: f32) -> Vec<V3> {
    let count = |e: f32| ((e / step).floor() as usize).max(1);
    let (ny, nz) = (count(extent[1]), count(extent[2]));
    if ny * nz > 4_000_000 {
        return Vec::new();
    }
    // Rows sit in the middle of their cells, nudged so they miss edges and corners.
    let row_y = |j: usize| {
        lo[1] + (extent[1] - (ny - 1) as f32 * step) * 0.5 + j as f32 * step + step * 3.1e-5
    };
    let row_z = |k: usize| {
        lo[2] + (extent[2] - (nz - 1) as f32 * step) * 0.5 + k as f32 * step + step * 7.3e-5
    };
    let mut crossings: Vec<Vec<f32>> = vec![Vec::new(); ny * nz];
    for t in triangles {
        let Some([a, b, c]) = t
            .iter()
            .map(|i| vertices.get(*i as usize).copied())
            .collect::<Option<Vec<_>>>()
            .map(|v| [v[0], v[1], v[2]])
        else {
            continue;
        };
        let (y0, y1) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        let (z0, z1) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
        let first =
            |v0: f32, base: f32, n: usize| (((v0 - base) / step).ceil().max(0.0) as usize).min(n);
        let base_y = row_y(0);
        let base_z = row_z(0);
        let (j0, j1) = (first(y0, base_y, ny), first(y1 + step * 1e-3, base_y, ny));
        let (k0, k1) = (first(z0, base_z, nz), first(z1 + step * 1e-3, base_z, nz));
        // The triangle's yz shadow, by barycentric coordinates.
        let det = (b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2]);
        if det.abs() < 1e-12 {
            continue;
        }
        for j in j0..j1 {
            for k in k0..k1 {
                let (y, z) = (row_y(j), row_z(k));
                let u = ((y - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (z - a[2])) / det;
                let v = ((b[1] - a[1]) * (z - a[2]) - (y - a[1]) * (b[2] - a[2])) / det;
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                crossings[j * nz + k].push(a[0] + u * (b[0] - a[0]) + v * (c[0] - a[0]));
            }
        }
    }
    let nx = count(extent[0]);
    let x_at = |i: usize| lo[0] + (extent[0] - (nx - 1) as f32 * step) * 0.5 + i as f32 * step;
    let mut out = Vec::new();
    for j in 0..ny {
        for k in 0..nz {
            let row = &mut crossings[j * nz + k];
            row.sort_by(f32::total_cmp);
            for pair in row.as_chunks::<2>().0 {
                for i in 0..nx {
                    let x = x_at(i);
                    if x > pair[0] && x < pair[1] {
                        out.push([x, row_y(j), row_z(k)]);
                    }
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
    fn a_box_is_filled_with_balls_and_weighs_its_volume() {
        let mesh =
            veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, [100.0, 50.0, 20.0], 3).unwrap();
        let vertices: Vec<V3> = mesh.vertices.iter().map(|v| v.position).collect();
        let triangles: Vec<[u32; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        let p = proxy(&vertices, &triangles, 10.0, 1000);
        // The grid's balls; its corners are close enough to them to need none.
        assert_eq!(p.balls.len(), 10 * 5 * 2);
        // A long thin spike sticking out of a ball's reach gets one at its tip.
        let spike = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [80.0, 3.0, 3.0],
        ];
        let faces = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]];
        let thin = proxy(&spike, &faces, 4.0, 1000);
        let tip = thin
            .balls
            .iter()
            .map(|b| add(*b, thin.centre)[0] + thin.radius)
            .fold(0.0, f32::max);
        assert!((tip - 80.0).abs() < 1.0, "{tip}");
        assert!((p.mass - 100_000.0).abs() < 1.0, "{}", p.mass);
        assert!(length(p.centre) < 1e-3);
        // Hardest to turn about the thin axis, easiest about the long one.
        assert!(p.inertia[2][2] > p.inertia[1][1] && p.inertia[1][1] > p.inertia[0][0]);
        // Too many balls asked for: the grid opens up.
        let few = proxy(&vertices, &triangles, 1.0, 50);
        assert!(few.balls.len() <= 50 && !few.balls.is_empty());
    }
}
