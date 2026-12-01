//! A 3D text reads its outline as data: the words are extruded, their picture is never made.
use veylvik_document::*;
use veylvik_render::*;

fn defaults(type_id: &str) -> Operation {
    let kind = registry::TYPES
        .iter()
        .find(|kind| kind.type_id == type_id)
        .unwrap();
    serde_json::from_value(kind.default_operation()).unwrap()
}
#[test]
fn words_used_only_as_a_3d_texts_outline_are_never_drawn_as_a_picture() {
    let mut doc = blank(320, 180, Time { ticks: 24, rate: 1 }).unwrap();
    let words = Node::new("Words", defaults("text"), &[]);
    let title = Node::new("Title", defaults("text_3d"), &[("outline", words.id)]);
    let render = Node::new(
        "Render scene",
        defaults("render_scene"),
        &[("scene", title.id)],
    );
    doc.output = render.id;
    let (words_id, render_id) = (words.id, render.id);
    for node in [words, title, render] {
        doc.nodes.insert(node.id, node);
    }
    let plan = Plan::compile(&doc).unwrap();
    let passes = plan.passes();
    assert!(passes.iter().any(|pass| pass.node == render_id));
    assert!(
        passes.iter().all(|pass| pass.node != words_id),
        "the words are drawn as a picture"
    );
}
