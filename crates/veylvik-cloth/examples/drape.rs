//! Times a cloth draped over a ball and folding on a bar, and prints how it lies.
use veylvik_cloth::*;
fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(48);
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut local = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let (u, v) = (i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32);
            local.push([(u - 0.5) * 900.0, 0.0, (v - 0.5) * 900.0]);
        }
    }
    let sheet = Sheet {
        columns: n,
        rows: n,
        pinned: vec![false; n * n],
        local,
        world: identity,
        velocity: Vec::new(),
    };
    let mut ball = identity;
    ball[1][3] = 300.0;
    let settings = Settings {
        gravity: [0.0, 3000.0, 0.0],
        drag: 0.0,
        air: 1.0,
        wind: [0.0; 3],
        gusts: 0.0,
        stretch: 0.05,
        bend: 0.1,
        friction: 0.5,
        thickness: 3.0,
        floor: Some(700.0),
        self_collision: true,
        scale: 1.0,
        seed: 0,
    };
    let mut world = World::new(
        settings,
        vec![sheet],
        vec![Collider {
            shape: ColliderShape::Ball { radius: 200.0 },
            world: ball,
        }],
    );
    let t = std::time::Instant::now();
    world.advance(4.0, &mut |_| (vec![ball], Vec::new()));
    println!("{n}x{n}: 4 s in {:.2} s", t.elapsed().as_secs_f32());
    for s in [0.5, 1.0, 2.0, 4.0] {
        let p = world.pose(0, s);
        let lowest = p.iter().map(|q| q[1]).fold(f32::MIN, f32::max);
        let middle = p[(n / 2) * n + n / 2];
        let corner = p[0];
        println!("{s} s: middle {middle:?} corner {corner:?} lowest y {lowest}");
    }
}
