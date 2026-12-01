//! The example projects in the repository's `examples` folder, built from document nodes so
//! they can be made again whenever the format moves on: each shows one way of working (motion
//! design here, 3D, particles and simulations in `scenes`), small enough to read node by node.
use serde_json::{Value, json};
use veylvik_document::{Composition, Node, NodeId, Operation, Result, Time, registry};

mod scenes;

/// Every example: its file name and its composition.
pub fn all() -> Result<Vec<(&'static str, Composition)>> {
    Ok(vec![
        ("title-draw-on.veylvik", title_draw_on()?),
        ("shapes-and-rings.veylvik", shapes_and_rings()?),
        ("growing-tree.veylvik", growing_tree()?),
        ("along-a-path.veylvik", along_a_path()?),
        ("gold-letters.veylvik", scenes::gold_letters()?),
        ("particle-word.veylvik", scenes::particle_word()?),
        ("breaking-word.veylvik", scenes::breaking_word()?),
        ("cloth.veylvik", scenes::cloth()?),
    ])
}

/// A composition being put together: nodes added one by one, laid out left to right.
struct Build {
    composition: Composition,
    column: f32,
}
impl Build {
    fn new(seconds: u32) -> Result<Self> {
        let mut composition = veylvik_document::blank(1920, 1080, Time::new(24, 1)?)?;
        composition.frame_count = 24 * seconds;
        composition.nodes.clear();
        composition.groups.clear();
        Ok(Self {
            composition,
            column: 0.0,
        })
    }
    /// A node of `kind` as the registry starts it, with `set` laid over its settings (a plain
    /// number is a constant setting).
    fn add(
        &mut self,
        label: &str,
        kind: &str,
        set: Value,
        inputs: &[(&str, NodeId)],
    ) -> Result<NodeId> {
        let mut value = registry::TYPES
            .iter()
            .find(|t| t.type_id == kind)
            .ok_or_else(|| veylvik_document::Error(format!("no node type {kind}")))?
            .default_operation();
        for (key, field) in set.as_object().into_iter().flatten() {
            value[key] = match field.as_f64() {
                Some(v) if value[key].is_object() => json!({"kind": "constant", "value": v}),
                _ => field.clone(),
            };
        }
        let operation: Operation = serde_json::from_value(value)
            .map_err(|e| veylvik_document::Error(format!("{label}: {e}")))?;
        let mut node = Node::new(label, operation, inputs);
        node.position = Some(veylvik_document::NodePosition {
            x: self.column * 230.0,
            y: 0.0,
        });
        self.column += 1.0;
        let id = node.id;
        self.composition.nodes.insert(id, node);
        Ok(id)
    }
    /// `foreground` laid over `background`.
    fn over(&mut self, background: NodeId, foreground: NodeId) -> Result<NodeId> {
        self.add(
            "Over",
            "merge",
            json!({}),
            &[("background", background), ("foreground", foreground)],
        )
    }
    fn finish(mut self, output: NodeId) -> Result<Composition> {
        self.composition.output = output;
        self.composition.validate()?;
        Ok(self.composition)
    }
}
/// A setting keyed from `from` at `start` seconds to `to` at `end`, eased.
fn keyed(from: f32, to: f32, start: f32, end: f32) -> Value {
    let at = |seconds: f32| json!({"ticks": (seconds * 24.0).round() as i64, "rate": 24});
    json!({"kind": "smooth", "keys": [
        {"time": at(start), "value": from},
        {"time": at(end), "value": to},
    ]})
}
fn background(build: &mut Build) -> Result<NodeId> {
    build.add(
        "Background",
        "solid",
        json!({"color": [0.012, 0.014, 0.022, 1.0]}),
        &[],
    )
}

/// A plate's outline draws itself on, then the title's letters come into focus one by one.
fn title_draw_on() -> Result<Composition> {
    let mut b = Build::new(5)?;
    let ground = background(&mut b)?;
    let plate = b.add(
        "Plate",
        "rectangle",
        json!({
            "x": 960.0, "y": 540.0, "width": 1100.0, "height": 300.0, "corner": 40.0,
            "fill": false, "stroke_width": 6.0, "stroke_color": [2.0, 1.1, 0.35, 1.0],
            "line": {"caps": "round", "joins": "round"},
            "trim_end": keyed(0.0, 1.0, 0.0, 1.6),
        }),
        &[],
    )?;
    let title = b.add(
        "Title",
        "text",
        json!({
            "content": "VEYLVIK", "size": 190.0, "x": 960.0, "y": 610.0, "tracking": 24.0,
            "typography": {
                "unit": "character", "start": 0.9, "duration": 0.9, "stagger": 0.09,
                "letters": {"opacity": 0.0, "offset": [0.0, 60.0], "scale": 1.0, "rotation": 0.0,
                    "blur": 24.0, "order": "middle", "seed": 0, "ease": "out"}
            }
        }),
        &[],
    )?;
    let with_plate = b.over(ground, plate)?;
    let all = b.over(with_plate, title)?;
    b.finish(all)
}

/// One Shapes node holding a badge (a disc, a ring stroked over it, a square turned inside),
/// and a ring of dots made by repeating one dot in steps round the middle.
fn shapes_and_rings() -> Result<Composition> {
    use veylvik_document::nodes::{Shape, Shapes};
    use veylvik_document::vector::PathMask;
    let mut b = Build::new(5)?;
    let ground = background(&mut b)?;
    let disc = Shape::filled(
        "Disc",
        PathMask::ellipse([960.0, 540.0], [180.0, 180.0]),
        [0.05, 0.25, 0.6, 1.0],
    );
    let ring = Shape {
        fill: false,
        stroke_width: 10.0.into(),
        stroke_color: [1.6, 1.6, 1.8, 1.0],
        trim_end: serde_json::from_value(keyed(0.0, 1.0, 0.2, 1.8))
            .map_err(|e| veylvik_document::Error(e.to_string()))?,
        ..Shape::filled(
            "Ring",
            PathMask::ellipse([960.0, 540.0], [210.0, 210.0]),
            [1.0; 4],
        )
    };
    let square = Shape::filled(
        "Square",
        PathMask::rectangle([960.0, 540.0], [70.0, 70.0], 12.0),
        [1.0, 0.75, 0.3, 1.0],
    );
    let shapes = serde_json::to_value(Shapes {
        shapes: vec![disc, ring, square],
    })
    .map_err(|e| veylvik_document::Error(e.to_string()))?;
    let badge = b.add("Badge", "shapes", shapes, &[])?;
    let dot = b.add(
        "Dot",
        "ellipse",
        json!({"x": 1300.0, "y": 540.0, "radius_x": 14.0, "radius_y": 14.0}),
        &[],
    )?;
    let dots = b.add(
        "Ring of dots",
        "repeat",
        json!({
            "mode": "steps", "count": 12.0, "turn": 30.0, "step_x": 0.0, "step_y": 0.0,
            "anchor_x": 960.0, "anchor_y": 540.0, "fade": 0.04,
        }),
        &[("image", dot)],
    )?;
    // The whole ring turns: an Affine transform about the middle, keyed.
    let turning = b.add(
        "Turning",
        "affine",
        json!({"pivot_x": 960.0, "pivot_y": 540.0, "x": 0.0, "y": 0.0,
            "rotation": keyed(0.0, 90.0, 0.0, 5.0)}),
        &[("image", dots)],
    )?;
    let with_badge = b.over(ground, badge)?;
    let all = b.over(with_badge, turning)?;
    b.finish(all)
}

/// A tree grows from the bottom of the frame, generation by generation, and glows.
fn growing_tree() -> Result<Composition> {
    let mut b = Build::new(5)?;
    let ground = background(&mut b)?;
    let tree = b.add(
        "Tree",
        "growth",
        json!({
            "seed": 3, "x": 960.0, "y": 1040.0, "angle": -90.0, "length": 230.0,
            "shrink": 0.74, "generations": 8, "branches": 2, "spread": 46.0, "jitter": 14.0,
            "bend": 0.25, "width": 16.0, "taper": 0.68,
            "growth": keyed(0.0, 1.0, 0.2, 3.8), "color": [2.4, 1.5, 0.6, 1.0],
        }),
        &[],
    )?;
    let glow = b.add("Glow", "bloom", json!({}), &[("image", tree)])?;
    let all = b.over(ground, glow)?;
    b.finish(all)
}

/// A dot travels a dashed route, turned with it; a label moves with the dot as its child,
/// and a row of small marks marches along the same route.
fn along_a_path() -> Result<Composition> {
    let mut b = Build::new(6)?;
    let ground = background(&mut b)?;
    let route = b.add(
        "Route",
        "path",
        json!({
            "geometry": {"fill_rule": "non_zero", "keys": [], "commands": [
                {"command": "move", "to": [220.0, 820.0]},
                {"command": "cubic", "control1": [620.0, 120.0], "control2": [1100.0, 1000.0], "to": [1700.0, 260.0]},
            ]},
            "fill": false, "stroke_width": 4.0, "dash": 18.0, "gap": 14.0,
            "dash_offset": keyed(0.0, -192.0, 0.0, 6.0),
        }),
        &[],
    )?;
    let dot = b.add(
        "Dot",
        "rectangle",
        json!({"x": 300.0, "y": 300.0, "width": 56.0, "height": 28.0, "corner": 14.0,
            "color": [1.8, 0.9, 0.3, 1.0]}),
        &[],
    )?;
    let travel = b.add(
        "Travel",
        "affine",
        json!({"pivot_x": 300.0, "pivot_y": 300.0, "turn": true,
            "along": keyed(0.0, 1.0, 0.3, 5.3)}),
        &[("image", dot), ("path", route)],
    )?;
    let label = b.add(
        "Label",
        "text",
        json!({"content": "on the way", "size": 40.0, "x": 300.0, "y": 260.0}),
        &[],
    )?;
    // The label is the dot's child: drawn just above the dot (both well inside the frame:
    // a layer is cut to the frame before it is moved), it goes where the dot goes.
    let carried = b.add(
        "Carried",
        "affine",
        json!({"x": 0.0, "y": 0.0}),
        &[("image", label), ("parent", travel)],
    )?;
    let mark = b.add(
        "Mark",
        "ellipse",
        json!({"x": 300.0, "y": 300.0, "radius_x": 7.0, "radius_y": 7.0}),
        &[],
    )?;
    let marching = b.add(
        "Marching",
        "repeat",
        json!({"mode": "path", "count": 9.0, "anchor_x": 300.0, "anchor_y": 300.0,
            "spread": 1.0, "slide": keyed(0.0, 0.12, 0.0, 6.0), "fade": 0.06}),
        &[("image", mark), ("path", route)],
    )?;
    let a = b.over(ground, route)?;
    let a = b.over(a, marching)?;
    let a = b.over(a, travel)?;
    let a = b.over(a, carried)?;
    b.finish(a)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_example_is_a_valid_composition() {
        for (name, composition) in super::all().unwrap() {
            composition
                .validate()
                .unwrap_or_else(|e| panic!("{name}: {}", e.0));
            assert!(name.ends_with(".veylvik"));
        }
    }
}
