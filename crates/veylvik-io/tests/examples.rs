//! The example projects in the repository's `examples` folder open in this build, are what
//! `veylvik_presets::examples` makes (so they are made again, not edited by hand), and render.
use std::path::PathBuf;
use veylvik_document::{Composition, Time};

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
#[test]
fn the_example_projects_open_and_are_made_by_the_examples_builder() {
    for (name, built) in veylvik_presets::examples::all().unwrap() {
        let path = folder().join(name);
        let opened =
            Composition::load(&path).unwrap_or_else(|e| panic!("{name} does not open: {}", e.0));
        // Compared without node ids, which are new each time the builder runs: a setting
        // that names a node (Aim at, Focus on) is compared by that node's label.
        let shape = |c: &Composition| {
            let mut nodes: Vec<_> = c
                .nodes
                .values()
                .map(|n| {
                    let mut operation = serde_json::to_string(&n.operation).unwrap();
                    for (id, named) in &c.nodes {
                        operation = operation.replace(&id.to_string(), &named.label);
                    }
                    (n.label.clone(), operation)
                })
                .collect();
            nodes.sort();
            nodes
        };
        assert_eq!(
            shape(&opened),
            shape(&built),
            "{name} differs from what the builder makes: run `cargo run -p veylvik-presets --example write_examples -- examples`"
        );
        assert_eq!(
            opened.nodes[&opened.output].label,
            built.nodes[&built.output].label
        );
    }
}
#[test]
#[ignore = "requires Vulkan"]
fn the_example_projects_render() {
    let renderer = veylvik_render::Renderer::new().unwrap();
    renderer.set_scene_renderer(std::sync::Arc::new(veylvik_render3d::Engine::with_cache(
        renderer.device(),
        None,
    )));
    for (name, _) in veylvik_presets::examples::all().unwrap() {
        let composition = Composition::load(&folder().join(name)).unwrap();
        let plan = veylvik_render::Plan::compile(&composition).unwrap();
        let frame = renderer
            .render_frame(
                &plan,
                veylvik_render::RenderRequest::full(Time::new(2, 1).unwrap()),
                &veylvik_render::ImageInputs::default(),
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        // Something is drawn over the dark background.
        assert!(
            frame.pixels.iter().any(|p| p[0] > 0.5),
            "{name} shows nothing at two seconds"
        );
    }
}
