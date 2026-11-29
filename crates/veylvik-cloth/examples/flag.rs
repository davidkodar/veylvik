//! Prints where a flag pinned on its left edge streams in the wind, second by second.
use veylvik_cloth::*;
fn main() {
    let (c, r) = (40usize, 24usize);
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut local = Vec::new();
    for j in 0..r {
        for i in 0..c {
            local.push([
                i as f32 / (c - 1) as f32 * 460.0,
                j as f32 / (r - 1) as f32 * 280.0,
                0.0,
            ]);
        }
    }
    let sheet = Sheet {
        columns: c,
        rows: r,
        pinned: (0..c * r).map(|k| k % c == 0).collect(),
        local,
        world: identity,
        velocity: Vec::new(),
    };
    let gusts: f32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0.35);
    let settings = Settings {
        gravity: [0.0, 3000.0, 0.0],
        drag: 0.0,
        air: 1.5,
        wind: [
            std::env::args()
                .nth(2)
                .and_then(|a| a.parse().ok())
                .unwrap_or(1400.0),
            0.0,
            250.0,
        ],
        gusts,
        stretch: 0.05,
        bend: 0.15,
        friction: 0.5,
        thickness: 3.0,
        floor: None,
        self_collision: true,
        scale: 1.0,
        seed: 0,
    };
    let mut world = World::new(settings, vec![sheet], Vec::new());
    let t = std::time::Instant::now();
    world.advance(5.0, &mut |_| (Vec::new(), Vec::new()));
    println!("5 s in {:.2} s", t.elapsed().as_secs_f32());
    for s in [0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0] {
        let p = world.pose(0, s);
        let tip = p[(r / 2) * c + c - 1];
        let mean = p
            .iter()
            .fold([0.0f32; 3], |m, q| [m[0] + q[0], m[1] + q[1], m[2] + q[2]])
            .map(|v| v / p.len() as f32);
        println!("{s} s: free corner {tip:?}  mean {mean:?}");
    }
}
