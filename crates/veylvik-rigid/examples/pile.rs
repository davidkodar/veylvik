//! Times a pile: a cube broken into PIECES pieces (200 if not given) dropped onto a floor, worked out for SECONDS seconds (5): `cargo run --release -p veylvik-rigid --example pile -- 200 5`.
fn main() {
    let pieces: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let seconds: usize = std::env::args()
        .nth(2)
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let mesh = veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, [400.0; 3], 3).unwrap();
    let clock = std::time::Instant::now();
    let cuts = veylvik_rigid::fracture(&mesh, usize::MAX, pieces, 5, None);
    println!("{} pieces cut in {:?}", cuts.len(), clock.elapsed());
    let starts: Vec<veylvik_rigid::Start> = cuts
        .iter()
        .map(|cut| {
            let vertices: Vec<[f32; 3]> = cut
                .mesh
                .vertices
                .iter()
                .map(|v| {
                    let p = v.position;
                    [
                        p[0] + cut.centre[0],
                        p[1] + cut.centre[1] + 300.0,
                        p[2] + cut.centre[2],
                    ]
                })
                .collect();
            let triangles: Vec<[u32; 3]> = cut
                .mesh
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| [t[0], t[1], t[2]])
                .collect();
            veylvik_rigid::Start {
                proxy: veylvik_rigid::proxy(&vertices, &triangles, 10.0, 48),
                velocity: [0.0; 3],
                spin: [0.0; 3],
            }
        })
        .collect();
    let settings = veylvik_rigid::Settings {
        gravity: [0.0, 2000.0, 0.0],
        bounce: 0.2,
        friction: 0.6,
        floor: Some(1000.0),
        drag: 0.0,
        scale: 1.0,
    };
    let mut world = veylvik_rigid::World::new(settings, starts, vec![]);
    let clock = std::time::Instant::now();
    for k in 1..=seconds {
        world.advance(k as f32, &mut |_| vec![]);
        println!(
            "{k} s worked out after {:?}, {} resting",
            clock.elapsed(),
            world.resting()
        );
    }
}
