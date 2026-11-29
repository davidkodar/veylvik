//! A Growth draws its branches out over time: nothing at 0, the root first, every
//! generation by 1, in its colour (brighter than white allowed), thinner as they fork.
use veylvik_document::*;
use veylvik_render::*;

const W: u32 = 160;
const H: u32 = 160;

fn render(renderer: &Renderer, growth: f32) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut value = registry::TYPES
        .iter()
        .find(|t| t.type_id == "growth")
        .unwrap()
        .default_operation();
    value["x"] = serde_json::json!({"kind": "constant", "value": 80.0});
    value["y"] = serde_json::json!({"kind": "constant", "value": 150.0});
    value["length"] = serde_json::json!({"kind": "constant", "value": 50.0});
    value["growth"] = serde_json::json!({"kind": "constant", "value": growth});
    // Straight branches, none turned at random, so the root runs straight up.
    value["jitter"] = serde_json::json!({"kind": "constant", "value": 0.0});
    value["bend"] = serde_json::json!({"kind": "constant", "value": 0.0});
    value["color"] = serde_json::json!([3.0, 1.5, 0.5, 1.0]);
    let node = Node::new("Tree", serde_json::from_value(value).unwrap(), &[]);
    doc.output = node.id;
    doc.nodes = [(node.id, node)].into_iter().collect();
    doc.validate().unwrap();
    let frame = renderer
        .render_gpu_cached(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap();
    renderer.read_frame(&frame).unwrap().pixels
}
fn lit(p: &[[f32; 4]]) -> usize {
    p.iter().filter(|p| p[3] > 0.5).count()
}

#[test]
#[ignore = "requires Vulkan"]
fn a_growth_draws_its_branches_out_over_time() {
    let renderer = Renderer::new().unwrap();
    assert_eq!(lit(&render(&renderer, 0.0)), 0);
    // A twelfth of six generations: half the root, straight up from (80, 150).
    let start = render(&renderer, 1.0 / 12.0);
    let at = |p: &[[f32; 4]], x: u32, y: u32| p[(y * W + x) as usize];
    assert!(at(&start, 80, 135)[3] > 0.5);
    assert_eq!(at(&start, 80, 110)[3], 0.0);
    // More grown, more drawn, all of it in the colour, three times brighter than white in red.
    let half = render(&renderer, 0.5);
    let whole = render(&renderer, 1.0);
    assert!(lit(&start) < lit(&half) && lit(&half) < lit(&whole));
    // Coverage is 8-bit, so colour is compared per unit of coverage.
    let solid = whole.iter().find(|p| p[3] > 0.99).unwrap();
    let ratio = |c: usize| solid[c] / solid[3];
    assert!(
        (ratio(0) - 3.0).abs() < 0.01 && (ratio(2) - 0.5).abs() < 0.01,
        "{solid:?}"
    );
}
