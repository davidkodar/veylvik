//! Times a block of liquid collapsing onto a floor, and prints how it spreads and how densely it packs.
use veylvik_fluid::*;
fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(30);
    let viscosity: f32 = std::env::args()
        .nth(2)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0.02);
    let cohesion: f32 = std::env::args()
        .nth(3)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0.0);
    let friction: f32 = std::env::args()
        .nth(4)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0.1);
    let spacing = 10.0;
    let mut inside = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                inside.push([i as f32 * spacing, j as f32 * spacing, k as f32 * spacing]);
            }
        }
    }
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let settings = Settings {
        gravity: [0.0, 3000.0, 0.0],
        spacing,
        viscosity,
        cohesion,
        friction,
        floor: Some(800.0),
        scale: 1.0,
        seed: 0,
    };
    let mut world = World::new(
        settings,
        vec![Source {
            inside,
            world: identity,
            velocity: [0.0; 3],
            pour: None,
        }],
        Vec::new(),
    );
    let t = std::time::Instant::now();
    world.advance(3.0, &mut |_| (Vec::new(), Vec::new()));
    println!(
        "{} droplets: 3 s in {:.2} s",
        world.droplets(),
        t.elapsed().as_secs_f32()
    );
    for s in [0.25, 0.5, 1.0, 2.0, 3.0] {
        let p = world.pose(s);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for q in &p {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
        let mut near = 0.0;
        for i in (0..p.len()).step_by(97) {
            let mut best = f32::MAX;
            for j in 0..p.len() {
                if j != i {
                    let d = [0, 1, 2].map(|k| p[i][k] - p[j][k]);
                    best = best.min((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                }
            }
            near += best;
        }
        let samples = p.len().div_ceil(97) as f32;
        println!(
            "{s} s: x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0} nearest {:.2}",
            lo[0],
            hi[0],
            lo[1],
            hi[1],
            lo[2],
            hi[2],
            near / samples
        );
    }
    let t = std::time::Instant::now();
    let s = surface(&world.pose(1.0), spacing, 2);
    println!(
        "surface: {} vertices {} triangles in {:.0} ms",
        s.positions.len(),
        s.indices.len() / 3,
        t.elapsed().as_secs_f32() * 1000.0
    );
}
