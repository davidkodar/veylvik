//! Drops a ball of liquid on a box given by its triangles and counts droplets that end up inside the box.
use veylvik_fluid::*;
fn main() {
    let spacing = 9.0;
    let cohesion: f32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0.4);
    let mut inside = Vec::new();
    for i in -12i32..=12 {
        for j in -12i32..=12 {
            for k in -12i32..=12 {
                let p = [i as f32 * spacing, j as f32 * spacing, k as f32 * spacing];
                if (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() <= 110.0 {
                    inside.push(p);
                }
            }
        }
    }
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (hx, hy, hz) = (210.0f32, 80.0f32, 150.0f32);
    let v: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            [
                if i & 1 == 1 { hx } else { -hx },
                if i & 2 == 2 { hy } else { -hy },
                if i & 4 == 4 { hz } else { -hz },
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
    let mut block = identity;
    block[1][3] = 400.0;
    let mut ball = identity;
    ball[1][3] = 0.0;
    let settings = Settings {
        gravity: [0.0, 3000.0, 0.0],
        spacing,
        viscosity: 0.25,
        cohesion,
        friction: 1.0,
        floor: Some(480.0),
        scale: 1.0,
        seed: 0,
    };
    let mut world = World::new(
        settings,
        vec![Source {
            inside,
            world: ball,
            velocity: [0.0; 3],
            pour: None,
        }],
        vec![Collider {
            shape: ColliderShape::Mesh {
                vertices: v,
                triangles: t,
            },
            world: block,
        }],
    );
    for s in [0.2f32, 0.3, 0.4, 0.5, 0.7, 1.0, 1.5] {
        world.advance(s, &mut |_| (vec![block], Vec::new()));
        let p = world.pose(s);
        let within = p
            .iter()
            .filter(|q| q[0].abs() < hx && (q[1] - 400.0).abs() < hy && q[2].abs() < hz)
            .count();
        let on_top = p
            .iter()
            .filter(|q| q[0].abs() < hx && q[2].abs() < hz && q[1] < 320.0)
            .count();
        let low = p.iter().map(|q| q[1]).fold(f32::MIN, f32::max);
        let top: Vec<[f32; 3]> = p
            .iter()
            .copied()
            .filter(|q| q[0].abs() < hx && q[2].abs() < hz && q[1] < 320.0)
            .collect();
        let mut near = 0.0;
        for a in top.iter().step_by(13) {
            near += top
                .iter()
                .filter(|b| *b != a)
                .map(|b| {
                    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
                })
                .fold(f32::MAX, f32::min);
        }
        let n = top.len().div_ceil(13).max(1) as f32;
        let hi = top.iter().map(|q| q[1]).fold(f32::MAX, f32::min);
        let surf = surface(&top, spacing, 2);
        println!(
            "{s} s: {} droplets, {within} inside the box, {on_top} above its top (top y {hi:.0}, nearest {:.1}), lowest {low:.0}; their surface {} triangles",
            p.len(),
            near / n,
            surf.indices.len() / 3
        );
    }
}
