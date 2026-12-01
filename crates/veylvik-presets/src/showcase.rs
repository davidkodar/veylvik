//! Portable, editable scenes built around the same presets offered by the library.
mod art_direction;
mod design;
mod looks;
mod surface_paint;
use veylvik_document::{
    Composition, Document, Key, Node, NodeId, NodePosition, Operation, Result, Scalar, Time,
    vector::{FillRule, PathCommand, PathMask},
};

pub struct Scene {
    pub composition: Composition,
    /// The composition before the effect, for a time-matched comparison.
    pub before: NodeId,
}
/// A template's name: its headline, in title case.
pub fn title(id: &str) -> String {
    if id == "surface_paint" {
        return "Stay Curious".into();
    }
    looks::design(id)
        .headline
        .split_whitespace()
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or(String::new(), |first| {
                first
                    .to_uppercase()
                    .chain(letters.flat_map(char::to_lowercase))
                    .collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// What a template shows, in a sentence.
pub fn description(id: &str) -> String {
    let effect = veylvik_document::presets::builtin::ALL
        .iter()
        .find(|e| e.id == id)
        .map_or("An effect", |e| e.label);
    if id == "surface_paint" {
        return format!(
            "{effect}: lettering painted onto a brick wall, following its bricks and mortar."
        );
    }
    let look = looks::design(id);
    let setting = match id {
        "embers" => "over rising fire and its reflection",
        "metallic_shine" => "in carved gold with a sweeping highlight",
        "dust_motes" => "in sandstone above a dune",
        "snowfall" => "in ice over snowy mountains",
        "starfield" => "across an eclipsed star",
        _ if veylvik_document::presets::builtin::category(id) == "Atmosphere" => {
            "in a landscape with the air moving over it"
        }
        _ => look.backdrop.phrase(),
    };
    format!(
        "{effect} on a title that {}, {setting}. Change the words in the Headline node; the small line above it is its own node.",
        look.entrance.phrase(),
    )
}
fn cycle(a: f32, b: f32) -> Scalar {
    Scalar::Smooth {
        keys: [(0, a), (2, b), (4, a)]
            .into_iter()
            .map(|(ticks, value)| Key {
                time: Time { ticks, rate: 1 },
                value,
                segment: None,
            })
            .collect(),
    }
}
fn add(
    doc: &mut Composition,
    label: &str,
    operation: Operation,
    inputs: &[(&str, NodeId)],
) -> NodeId {
    let mut node = Node::new(label, operation, inputs);
    let i = doc.nodes.len();
    node.position = Some(NodePosition {
        x: (i % 5) as f32 * 230.0,
        y: (i / 5) as f32 * 145.0,
    });
    let id = node.id;
    doc.nodes.insert(id, node);
    id
}
fn polygon(commands: &mut Vec<PathCommand>, points: &[[f32; 2]]) {
    commands.push(PathCommand::Move { to: points[0] });
    commands.extend(points[1..].iter().map(|p| PathCommand::Line { to: *p }));
    commands.push(PathCommand::Close {});
}
/// The template's backdrop with its small line laid over it, marked as the scene's background.
fn backdrop_with_kicker(doc: &mut Composition, look: &design::Design) -> NodeId {
    let mut background = design::backdrop(doc, look);
    if let Some(kicker) = design::kicker(doc, look) {
        background = add(
            doc,
            "Backdrop and small line",
            Operation::Merge(veylvik_document::nodes::Merge {}),
            &[("background", background), ("foreground", kicker)],
        );
    }
    doc.nodes.get_mut(&background).unwrap().scene_background = true;
    background
}
/// The library's effects loop every four seconds; in a longer template their keys are
/// repeated so they go on moving instead of stopping. One-way changes (burning, rusting,
/// drying) keep their end.
fn keep_looping(composition: &mut Composition, id: &str) -> Result<()> {
    if veylvik_document::presets::builtin::ANIMATED.contains(&id)
        || matches!(id, "paper_burn" | "switch_off" | "dissolve_to_dust")
    {
        return Ok(());
    }
    let length = (design::LENGTH * 2400.0) as i64;
    for node in composition.nodes.values_mut() {
        let mut value = serde_json::to_value(&node.operation)
            .map_err(|e| veylvik_document::Error(e.to_string()))?;
        if repeat_in(&mut value, length) {
            node.operation = serde_json::from_value(value)
                .map_err(|e| veylvik_document::Error(e.to_string()))?;
        }
    }
    Ok(())
}
/// Repeats every keyed setting under `value` that runs exactly from 0 to 4 seconds, up to
/// `length` (in 1/2400 s). Whether anything changed.
fn repeat_in(value: &mut serde_json::Value, length: i64) -> bool {
    let mut changed = false;
    match value {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::Array(keys)) = map.get_mut("keys") {
                let at = |k: &serde_json::Value| {
                    let (t, r) = (k["time"]["ticks"].as_i64()?, k["time"]["rate"].as_i64()?);
                    (r > 0 && (t * 2400) % r == 0).then(|| t * 2400 / r)
                };
                let times: Option<Vec<i64>> = keys.iter().map(at).collect();
                if let Some(times) = times
                    && keys.len() >= 2
                    && times[0] == 0
                    && *times.last().unwrap() == 4 * 2400
                {
                    let period: Vec<(i64, serde_json::Value)> =
                        times.into_iter().zip(keys.iter().cloned()).collect();
                    let same_ends = period[0].1["value"] == period.last().unwrap().1["value"];
                    let mut out: Vec<(i64, serde_json::Value)> = period.clone();
                    let mut offset = 4 * 2400;
                    while offset < length {
                        for (i, (t, key)) in period.iter().enumerate() {
                            // A loop whose ends differ starts over a moment after it ends.
                            let t = t
                                + offset
                                + if i == 0 {
                                    if same_ends { continue } else { 1 }
                                } else {
                                    0
                                };
                            let mut key = key.clone();
                            key["time"] = serde_json::json!({"ticks": t, "rate": 2400});
                            out.push((t, key));
                        }
                        offset += 4 * 2400;
                    }
                    *keys = out.into_iter().map(|(_, k)| k).collect();
                    for key in keys.iter_mut() {
                        if let Some(t) = at(key) {
                            key["time"] = serde_json::json!({"ticks": t, "rate": 2400});
                        }
                    }
                    changed = true;
                }
            }
            for (key, inner) in map.iter_mut() {
                if key != "keys" {
                    changed |= repeat_in(inner, length);
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                changed |= repeat_in(item, length);
            }
        }
        _ => {}
    }
    changed
}
/// The same operation happening `seconds` later: its keys, start times and timings moved on.
fn later(operation: &Operation, seconds: f64) -> Result<Operation> {
    fn shift_time(time: &mut serde_json::Value, seconds: f64) {
        let (Some(ticks), Some(rate)) = (time["ticks"].as_i64(), time["rate"].as_i64()) else {
            return;
        };
        let rate = rate * 120;
        time["ticks"] = (ticks * 120 + (seconds * rate as f64).round() as i64).into();
        time["rate"] = rate.into();
    }
    fn walk(value: &mut serde_json::Value, seconds: f64, top: bool) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, inner) in map.iter_mut() {
                    match (key.as_str(), &*inner) {
                        // A time on the timeline, as {ticks, rate}.
                        ("time" | "from" | "start", serde_json::Value::Object(t))
                            if t.contains_key("ticks") =>
                        {
                            shift_time(inner, seconds)
                        }
                        // A particle system's start, in plain seconds.
                        ("start", serde_json::Value::Number(n)) if top => {
                            *inner = (n.as_f64().unwrap_or(0.0) + seconds).into()
                        }
                        _ => walk(inner, seconds, false),
                    }
                }
            }
            serde_json::Value::Array(items) => {
                items.iter_mut().for_each(|v| walk(v, seconds, false))
            }
            _ => {}
        }
    }
    let mut value =
        serde_json::to_value(operation).map_err(|e| veylvik_document::Error(e.to_string()))?;
    walk(&mut value, seconds, true);
    serde_json::from_value(value).map_err(|e| veylvik_document::Error(e.to_string()))
}
/// Effects shown on the artwork alone and then laid over the background: material recipes,
/// and effects that need the artwork's own shape (a dissolve breaks only the lettering up).
fn on_art(id: &str) -> bool {
    veylvik_document::presets::builtin::is_recipe(id) || id == "dissolve_to_dust"
}
pub fn build(id: &str) -> Result<Scene> {
    if id == "surface_paint" {
        return surface_paint::build();
    }
    if matches!(
        veylvik_document::presets::builtin::category(id),
        "Materials" | "Atmosphere"
    ) || matches!(
        id,
        "condensation"
            | "wet_drips"
            | "water_drips"
            | "metallic_shine"
            | "sun_glints"
            | "embers"
            | "fireflies"
            | "liquid_shimmer"
            | "dust_motes"
            | "snowfall"
            | "starfield"
    ) {
        let mut scene = art_direction::build(id)?;
        keep_looping(&mut scene.composition, id)?;
        veylvik_document::presets::resolution::map_graph(
            &mut scene.composition.nodes,
            &mut scene.composition.groups,
            [960, 540],
            [1920, 1080],
            veylvik_document::presets::resolution::Sizing::Fit,
        )?;
        scene.composition.width = 1920;
        scene.composition.height = 1080;
        scene.composition.validate()?;
        return Ok(scene);
    }
    let preset = veylvik_document::presets::builtin::build(id)?;
    let look = looks::design(id);
    let mut doc = veylvik_document::blank(960, 540, Time::new(design::RATE, 1)?)?;
    doc.frame_count = (design::LENGTH * design::RATE as f32) as u32;
    doc.nodes.clear();
    let background = backdrop_with_kicker(&mut doc, &look);
    let art = design::title(&mut doc, &look).coloured;
    // The two motion-blur and retiming demonstrations need the title moving fast.
    let swing = |keys: &[(i64, f32)]| Scalar::Linear {
        keys: keys
            .iter()
            .map(|&(frame, value)| Key {
                time: Time::new(frame, 24).unwrap(),
                value,
                segment: None,
            })
            .collect(),
    };
    let art = match id {
        "smooth_slow_motion" => add(
            &mut doc,
            "Fast swing",
            Operation::Affine(veylvik_document::nodes::Affine {
                x: Scalar::Smooth {
                    keys: (0..=8)
                        .map(|i| Key {
                            time: Time::new(i * 24, 24).unwrap(),
                            value: if i % 2 == 0 { -110.0 } else { 110.0 },
                            segment: None,
                        })
                        .collect(),
                },
                pivot_x: 480.0.into(),
                pivot_y: 270.0.into(),
                ..Default::default()
            }),
            &[("image", art)],
        ),
        "shutter_motion" => add(
            &mut doc,
            "Fast swing",
            Operation::Affine(veylvik_document::nodes::Affine {
                // Continues past both ends, where the shutter samples, without a seam.
                x: swing(
                    &(-1..=4)
                        .flat_map(|period| {
                            [(0, 0.), (18, -120.), (30, 120.)]
                                .map(|(frame, value)| (frame + period * 48, value))
                        })
                        .chain([(240, 0.)])
                        .collect::<Vec<_>>(),
                ),
                pivot_x: 480.0.into(),
                pivot_y: 270.0.into(),
                ..Default::default()
            }),
            &[("image", art)],
        ),
        _ => art,
    };
    let before = add(
        &mut doc,
        "Before · title on its backdrop",
        Operation::Merge(veylvik_document::nodes::Merge {}),
        &[("background", background), ("foreground", art)],
    );
    doc.output = before;
    let instance = preset.instantiate(
        &doc,
        &[("input_1".into(), if on_art(id) { art } else { before })].into(),
        Some(NodePosition { x: 0.0, y: 500.0 }),
    )?;
    let earlier: std::collections::BTreeSet<NodeId> = doc.nodes.keys().copied().collect();
    let document = Document::new(doc)?;
    let mut composition = document.prepare(0, &instance.commands)?;
    // Effects that take the title away wait until it has arrived and been read.
    let wait = match id {
        "paper_burn" => 3.0,
        "switch_off" => 4.0,
        "dissolve_to_dust" => 3.4,
        _ => 0.0,
    };
    if wait > 0.0 {
        for (node_id, node) in composition.nodes.iter_mut() {
            if !earlier.contains(node_id) {
                node.operation = later(&node.operation, wait)?;
            }
        }
    }
    keep_looping(&mut composition, id)?;
    composition.output = if on_art(id) {
        add(
            &mut composition,
            "Material title over neutral background",
            Operation::Merge(veylvik_document::nodes::Merge {}),
            &[("background", background), ("foreground", instance.output)],
        )
    } else {
        instance.output
    };
    let before = if id == "smooth_slow_motion" {
        for node in composition.nodes.values_mut() {
            if let Operation::OpticalFlow(flow) = &mut node.operation {
                flow.source_rate = Time::new(12, 1)?;
            }
        }
        // Compare the same half-speed timestamps with nearest-source hold frames.
        add(
            &mut composition,
            "Before: nearest source frames at half speed",
            Operation::TimeRemap(veylvik_document::nodes::TimeRemap {
                rate: 0.0.into(),
                source_time: Scalar::Step {
                    keys: (0..=96)
                        .map(|ticks| Key {
                            time: Time { ticks, rate: 24 },
                            value: ((ticks as f32 / 4.).round()) / 12.,
                            segment: None,
                        })
                        .collect(),
                },
            }),
            &[("image", before)],
        )
    } else {
        before
    };
    // Authored at 960x540 and mapped up, so every showcase opens at full HD.
    veylvik_document::presets::resolution::map_graph(
        &mut composition.nodes,
        &mut composition.groups,
        [960, 540],
        [1920, 1080],
        veylvik_document::presets::resolution::Sizing::Fit,
    )?;
    composition.width = 1920;
    composition.height = 1080;
    composition.validate()?;
    Ok(Scene {
        composition,
        before,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn examples_are_portable_editable_and_use_the_library_effects() {
        for entry in veylvik_document::presets::builtin::ALL {
            let scene = build(entry.id).unwrap();
            let doc = &scene.composition;
            doc.validate().unwrap();
            assert_ne!(scene.before, doc.output);
            assert!(doc.nodes.values().all(|n| !matches!(
                n.operation,
                Operation::Image(veylvik_document::nodes::Image { .. })
            )));
            let group = doc
                .groups
                .values()
                .find(|g| {
                    g.label
                        == if matches!(entry.id, "fireflies" | "liquid_shimmer") {
                            "Wet Ink Drips"
                        } else {
                            entry.label
                        }
                })
                .unwrap();
            assert_eq!(
                group.label,
                if matches!(entry.id, "fireflies" | "liquid_shimmer") {
                    "Wet Ink Drips"
                } else {
                    entry.label
                }
            );
            if matches!(
                entry.id,
                "condensation" | "fireflies" | "liquid_shimmer" | "wet_drips" | "water_drips"
            ) || entry.id == "metallic_shine"
                || entry.id == "sun_glints"
                || veylvik_document::presets::builtin::category(entry.id) == "Materials"
                || super::on_art(entry.id)
            {
                assert_eq!(doc.nodes[&doc.output].inputs["foreground"], group.output);
            } else {
                assert_eq!(group.output, doc.output);
            }
            assert_eq!(
                group.members.len(),
                veylvik_document::presets::builtin::build(
                    if matches!(entry.id, "fireflies" | "liquid_shimmer") {
                        "wet_drips"
                    } else {
                        entry.id
                    }
                )
                .unwrap()
                .nodes
                .len()
            );
            if matches!(
                entry.id,
                "water_drips"
                    | "surface_paint"
                    | "surface_reflection"
                    | "clear_glass"
                    | "frosted_glass_material"
            ) {
                for input in group.inputs.values() {
                    let sources: std::collections::BTreeSet<_> = input
                        .targets
                        .iter()
                        .map(|p| doc.nodes[&p.node].inputs[&p.port])
                        .collect();
                    assert_eq!(sources.len(), 1);
                    assert!(sources.iter().all(|n| !group.members.contains(n)));
                }
                continue;
            }
            assert!(group.inputs.values().flat_map(|i| &i.targets).all(
                |p| doc.nodes[&p.node].inputs[&p.port]
                    == if matches!(
                        entry.id,
                        "condensation"
                            | "fireflies"
                            | "liquid_shimmer"
                            | "wet_drips"
                            | "water_drips"
                    ) || entry.id == "metallic_shine"
                        || entry.id == "sun_glints"
                        || veylvik_document::presets::builtin::category(entry.id) == "Materials"
                        || super::on_art(entry.id)
                    {
                        doc.nodes[&scene.before].inputs["foreground"]
                    } else if entry.id == "smooth_slow_motion" {
                        doc.nodes[&scene.before].inputs["image"]
                    } else {
                        scene.before
                    }
            ));
        }
        assert!(build("missing").is_err());
    }
    #[test]
    fn a_four_second_effect_keeps_moving_through_the_whole_template() {
        let scene = build("embers").unwrap().composition;
        let fire = scene
            .nodes
            .values()
            .find(|n| matches!(n.operation, Operation::Fire(_)))
            .unwrap();
        let evolution = fire.operation.scalar("evolution").unwrap();
        let at = |s: i64| evolution.at(Time::new(s, 1).unwrap()).unwrap();
        assert_ne!(at(5), at(7), "the fire stops after four seconds");
        assert!((at(2) - at(6)).abs() < 0.01);
        // A one-way change keeps its end.
        let burn = build("paper_burn").unwrap().composition;
        assert!(burn.nodes.values().all(|n| {
            serde_json::to_string(&n.operation).map_or(true, |s| !s.contains("\"rate\":2400"))
        }));
    }
}
