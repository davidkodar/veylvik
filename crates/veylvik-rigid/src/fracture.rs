//! Fracture: a closed mesh cut into Voronoi cells round seeded points inside it; each cell is clipped out of the mesh plane by plane and every cut is capped, so each piece is closed again.
use crate::*;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers, math::point,
    path::Path,
};
use std::collections::HashMap;
use veylvik_mesh::{Mesh, Vertex};

/// Most pieces one mesh may break into.
pub const MAX_PIECES: usize = 512;

/// One piece: its mesh centred on its own middle (the centre of its volume), and where
/// that middle is in the mesh it was cut from.
#[derive(Debug, Clone)]
pub struct Cut {
    /// Its faces from the outside of what was broken first, then its cut faces from
    /// `inside` on (indices).
    pub mesh: Mesh,
    pub centre: V3,
    pub inside: usize,
}
type Tri = [Vertex; 3];

/// `mesh` broken into about `pieces` pieces (fewer when some cells miss it), the cells
/// round points scattered inside it by `seed`. `focus` gathers the points round a place
/// in the mesh's own frame, by an amount from 0 (evenly) to 1 (mostly there), so the
/// pieces are small near it and large away from it. A mesh that is not closed comes
/// back whole. The mesh's triangles from index `inside` on are cut faces already (a
/// piece broken again): they stay inside faces.
pub fn fracture(
    mesh: &Mesh,
    inside: usize,
    pieces: usize,
    seed: u32,
    focus: Option<(V3, f32)>,
) -> Vec<Cut> {
    let soup: Vec<Tri> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            Some([
                *mesh.vertices.get(t[0] as usize)?,
                *mesh.vertices.get(t[1] as usize)?,
                *mesh.vertices.get(t[2] as usize)?,
            ])
        })
        .collect();
    let faces: Vec<bool> = (0..soup.len()).map(|t| t * 3 >= inside).collect();
    let whole = || {
        vec![centred(soup.clone(), faces.clone())]
            .into_iter()
            .flatten()
            .collect()
    };
    let volume = signed_volume(&soup);
    if pieces <= 1 || soup.is_empty() || volume.abs() < 1e-6 {
        return whole();
    }
    // Which way the mesh turns its triangles: caps must turn the same way.
    let orient = volume.signum();
    let (lo, hi) = bounds(&soup);
    let size = length(sub(hi, lo)).max(1e-6);
    let seeds = scatter(&soup, lo, hi, pieces.min(MAX_PIECES), seed, focus, size);
    if seeds.len() < 2 {
        return whole();
    }
    let mut cuts = Vec::new();
    for (i, &own) in seeds.iter().enumerate() {
        let mut others: Vec<(f32, V3)> = seeds
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, &p)| (length(sub(p, own)), p))
            .collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cell = soup.clone();
        let mut cut = faces.clone();
        let mut reach = farthest(&cell, own);
        for (distance, other) in others {
            // Every remaining bisector lies beyond the cell: it cannot cut it.
            if distance * 0.5 > reach {
                break;
            }
            let n = normalised(sub(other, own));
            let d = dot(n, scaled(add(own, other), 0.5));
            if cell.iter().flatten().all(|v| dot(n, v.position) <= d) {
                continue;
            }
            (cell, cut) = clip(&cell, &cut, n, d, orient, size);
            if cell.is_empty() {
                break;
            }
            reach = farthest(&cell, own);
        }
        cuts.extend(centred(cell, cut));
    }
    cuts
}
fn signed_volume(soup: &[Tri]) -> f32 {
    soup.iter()
        .map(|[a, b, c]| dot(a.position, cross(b.position, c.position)) / 6.0)
        .sum()
}
fn bounds(soup: &[Tri]) -> (V3, V3) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in soup.iter().flatten() {
        for k in 0..3 {
            lo[k] = lo[k].min(v.position[k]);
            hi[k] = hi[k].max(v.position[k]);
        }
    }
    (lo, hi)
}
fn farthest(soup: &[Tri], from: V3) -> f32 {
    soup.iter()
        .flatten()
        .map(|v| length(sub(v.position, from)))
        .fold(0.0, f32::max)
}
/// Whether `p` is inside the closed mesh: an odd number of crossings along one ray.
pub(crate) fn inside(soup: &[Tri], p: V3) -> bool {
    // A slightly slanted ray rarely runs exactly through an edge or a corner.
    const RAY: V3 = [1.0, 0.000_313_7, 0.000_721_9];
    let mut crossings = 0;
    for [a, b, c] in soup {
        let (e1, e2) = (sub(b.position, a.position), sub(c.position, a.position));
        let h = cross(RAY, e2);
        let det = dot(e1, h);
        if det.abs() < 1e-12 {
            continue;
        }
        let s = sub(p, a.position);
        let u = dot(s, h) / det;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = cross(s, e1);
        let v = dot(RAY, q) / det;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        if dot(e2, q) / det > 0.0 {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}
/// Points inside the mesh, gathered towards `focus` when it is given.
fn scatter(
    soup: &[Tri],
    lo: V3,
    hi: V3,
    count: usize,
    seed: u32,
    focus: Option<(V3, f32)>,
    size: f32,
) -> Vec<V3> {
    let mut random = Random::new(u64::from(seed).wrapping_mul(0x2545_f491_4f6c_dd1d) + 7);
    let mut seeds = Vec::with_capacity(count);
    for _ in 0..count * 40 {
        if seeds.len() == count {
            break;
        }
        let p: V3 = std::array::from_fn(|k| lo[k] + (hi[k] - lo[k]) * random.next());
        let keep = random.next();
        let weight = focus.map_or(1.0, |(at, amount)| {
            let d = length(sub(p, at)) / (0.3 * size);
            1.0 - amount.clamp(0.0, 1.0) * (1.0 - (-d * d).exp())
        });
        if keep <= weight && inside(soup, p) {
            seeds.push(p);
        }
    }
    seeds
}
/// The part of the closed mesh `soup` on the side `n . p <= d`, its cut capped.
/// Each triangle comes with whether it is a cut face; the new cap's are.
fn clip(
    soup: &[Tri],
    faces: &[bool],
    n: V3,
    d: f32,
    orient: f32,
    size: f32,
) -> (Vec<Tri>, Vec<bool>) {
    let mut out = Vec::with_capacity(soup.len());
    let mut cut = Vec::with_capacity(soup.len());
    let mut segments: Vec<[V3; 2]> = Vec::new();
    for (tri, &face) in soup.iter().zip(faces) {
        let s = tri.map(|v| dot(n, v.position) - d);
        let kept = s.map(|s| s <= 0.0);
        if kept.iter().all(|k| *k) {
            out.push(*tri);
            cut.push(face);
            continue;
        }
        if !kept.iter().any(|k| *k) {
            continue;
        }
        let mut polygon: Vec<Vertex> = Vec::with_capacity(4);
        let mut crossing: Vec<V3> = Vec::with_capacity(2);
        for k in 0..3 {
            let l = (k + 1) % 3;
            if kept[k] {
                polygon.push(tri[k]);
            }
            if kept[k] != kept[l] {
                let v = split(tri[k], tri[l], s[k], s[l]);
                crossing.push(v.position);
                polygon.push(v);
            }
        }
        for k in 1..polygon.len() - 1 {
            out.push([polygon[0], polygon[k], polygon[k + 1]]);
            cut.push(face);
        }
        if let [a, b] = crossing[..] {
            segments.push([a, b]);
        }
    }
    if !out.is_empty() {
        let caps = cap(&segments, n, d, orient, size);
        cut.extend(caps.iter().map(|_| true));
        out.extend(caps);
    }
    (out, cut)
}
/// The point where edge `a`-`b` meets the plane, worked out the same way from both
/// triangles sharing the edge so the two copies agree to the bit.
fn split(a: Vertex, b: Vertex, sa: f32, sb: f32) -> Vertex {
    let order = |v: &Vertex| v.position.map(f32::to_bits);
    let (a, b, sa, sb) = if order(&a) <= order(&b) {
        (a, b, sa, sb)
    } else {
        (b, a, sb, sa)
    };
    let t = (sa / (sa - sb)).clamp(0.0, 1.0);
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Vertex {
        position: std::array::from_fn(|k| mix(a.position[k], b.position[k])),
        normal: normalised(std::array::from_fn(|k| mix(a.normal[k], b.normal[k]))),
        uv: std::array::from_fn(|k| mix(a.uv[k], b.uv[k])),
    }
}
/// Triangles filling the loops the cut segments make, facing out of the kept side.
fn cap(segments: &[[V3; 2]], n: V3, d: f32, orient: f32, size: f32) -> Vec<Tri> {
    if segments.len() < 3 {
        return Vec::new();
    }
    let step = size * 1e-6;
    let key = |p: V3| p.map(|v| (v / step).round() as i64);
    let mut ends: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        for p in s {
            ends.entry(key(*p)).or_default().push(i);
        }
    }
    let mut used = vec![false; segments.len()];
    let mut loops: Vec<Vec<V3>> = Vec::new();
    for first in 0..segments.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let start = key(segments[first][0]);
        let mut chain = vec![segments[first][0]];
        let mut at = segments[first][1];
        while key(at) != start {
            chain.push(at);
            let next = ends
                .get(&key(at))
                .and_then(|list| list.iter().copied().find(|&i| !used[i]));
            let Some(next) = next else { break };
            used[next] = true;
            let [p, q] = segments[next];
            at = if key(p) == key(at) { q } else { p };
        }
        if chain.len() >= 3 {
            loops.push(chain);
        }
    }
    // A frame in the plane.
    let helper = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalised(cross(n, helper));
    let w = cross(n, u);
    let mut back: HashMap<[u32; 2], V3> = HashMap::new();
    let mut builder = Path::builder();
    for chain in &loops {
        for (i, p) in chain.iter().enumerate() {
            let flat = [dot(*p, u), dot(*p, w)];
            back.insert(flat.map(f32::to_bits), *p);
            if i == 0 {
                builder.begin(point(flat[0], flat[1]));
            } else {
                builder.line_to(point(flat[0], flat[1]));
            }
        }
        builder.end(true);
    }
    let path = builder.build();
    let mut filled: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    let options = FillOptions::tolerance(size * 1e-4).with_fill_rule(FillRule::EvenOdd);
    if FillTessellator::new()
        .tessellate_path(
            &path,
            &options,
            &mut BuffersBuilder::new(&mut filled, |v: FillVertex| v.position().to_array()),
        )
        .is_err()
    {
        return Vec::new();
    }
    let vertex = |flat: [f32; 2]| Vertex {
        position: back
            .get(&flat.map(f32::to_bits))
            .copied()
            .unwrap_or_else(|| add(scaled(n, d), add(scaled(u, flat[0]), scaled(w, flat[1])))),
        normal: n,
        uv: flat,
    };
    filled
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, mut b, mut c] = [0, 1, 2].map(|k| vertex(filled.vertices[t[k] as usize]));
            let facing = dot(
                cross(sub(b.position, a.position), sub(c.position, a.position)),
                n,
            );
            if facing * orient < 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
            [a, b, c]
        })
        .collect()
}
/// A piece's mesh moved so the centre of its volume is at the origin; None when empty.
/// Its outside faces come first, its cut faces after them.
fn centred(cell: Vec<Tri>, faces: Vec<bool>) -> Option<Cut> {
    if cell.is_empty() {
        return None;
    }
    let mut volume = 0.0;
    let mut middle = [0.0f32; 3];
    for [a, b, c] in &cell {
        let v = dot(a.position, cross(b.position, c.position)) / 6.0;
        volume += v;
        let sum = add(add(a.position, b.position), c.position);
        middle = add(middle, scaled(sum, v / 4.0));
    }
    let centre = if volume.abs() > 1e-9 {
        scaled(middle, 1.0 / volume)
    } else {
        let (lo, hi) = bounds(&cell);
        scaled(add(lo, hi), 0.5)
    };
    let mut mesh = Mesh::default();
    let (outer, inner): (Vec<_>, Vec<_>) = cell.into_iter().zip(faces).partition(|t| !t.1);
    let inside = outer.len() * 3;
    for v in outer.into_iter().chain(inner).flat_map(|t| t.0) {
        mesh.indices.push(mesh.vertices.len() as u32);
        mesh.vertices.push(Vertex {
            position: sub(v.position, centre),
            ..v
        });
    }
    Some(Cut {
        mesh,
        centre,
        inside,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube(side: f32) -> Mesh {
        veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, [side; 3], 3).unwrap()
    }
    fn volume(mesh: &Mesh) -> f32 {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let p = |i: u32| mesh.vertices[i as usize].position;
                dot(p(t[0]), cross(p(t[1]), p(t[2]))) / 6.0
            })
            .sum()
    }
    #[test]
    fn a_cube_breaks_into_closed_pieces_that_fill_it_exactly() {
        let mesh = cube(100.0);
        let whole = volume(&mesh);
        let cuts = fracture(&mesh, usize::MAX, 12, 3, None);
        assert!(cuts.len() >= 10, "{} pieces", cuts.len());
        let total: f32 = cuts.iter().map(|c| volume(&c.mesh)).sum();
        assert!((total - whole).abs() < whole * 1e-3, "{total} vs {whole}");
        for cut in &cuts {
            // Closed: its faces' area vectors cancel (cuts along a face may leave
            // zero-area slivers between points in a line, which cost nothing).
            let mut area = [0.0f32; 3];
            let mut total = 0.0;
            for t in cut.mesh.indices.as_chunks::<3>().0 {
                let p = |k: usize| cut.mesh.vertices[t[k] as usize].position;
                let a = cross(sub(p(1), p(0)), sub(p(2), p(0)));
                area = add(area, a);
                total += length(a);
            }
            assert!(
                length(area) < total * 1e-4,
                "an open piece: {area:?} of {total}"
            );
            // Its cut faces (after `inside`) all lie inside the cube, its outer ones on it.
            for (k, t) in cut.mesh.indices.as_chunks::<3>().0.iter().enumerate() {
                let p = add(cut.mesh.vertices[t[0] as usize].position, cut.centre);
                let q = add(cut.mesh.vertices[t[1] as usize].position, cut.centre);
                let r = add(cut.mesh.vertices[t[2] as usize].position, cut.centre);
                let mid = scaled(add(add(p, q), r), 1.0 / 3.0);
                let on_face = mid.iter().any(|v| (v.abs() - 50.0).abs() < 1e-3);
                // (Zero-area slivers between points in a line say nothing.)
                if length(cross(sub(q, p), sub(r, p))) < 1e-3 {
                    continue;
                }
                assert_eq!(k * 3 >= cut.inside, !on_face, "{mid:?}");
            }
            // Its middle is inside the cube and its volume positive.
            assert!(cut.centre.iter().all(|v| v.abs() < 50.0));
            assert!(volume(&cut.mesh) > 0.0);
        }
        // The same seed breaks it the same way.
        let again = fracture(&mesh, usize::MAX, 12, 3, None);
        assert_eq!(again.len(), cuts.len());
        assert!(again.iter().zip(&cuts).all(|(a, b)| a.centre == b.centre));
    }
    #[test]
    fn pieces_gather_where_the_focus_is() {
        let mesh = cube(100.0);
        let near = |cuts: &[Cut]| cuts.iter().filter(|c| c.centre[0] > 25.0).count();
        let even = fracture(&mesh, usize::MAX, 40, 1, None);
        let focused = fracture(&mesh, usize::MAX, 40, 1, Some(([45.0, 0.0, 0.0], 1.0)));
        assert!(
            near(&focused) > near(&even) + 4,
            "{} vs {}",
            near(&focused),
            near(&even)
        );
    }
}
