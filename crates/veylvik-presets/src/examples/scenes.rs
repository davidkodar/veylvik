//! The examples beyond motion design: a 3D title, particles forming a word, and two
//! simulations (rigid bodies and cloth), each a small graph that reads node by node.
use super::Build;
use serde_json::{Value, json};
use veylvik_document::{Composition, NodeId, Result};

/// A placement at `position` pixels, turned by `rotation` degrees (about x, then y, then z).
fn place(position: [f32; 3], rotation: [f32; 3]) -> Value {
    json!({"position": position, "rotation": rotation, "scale": [1.0, 1.0, 1.0]})
}
/// A node chosen in a setting such as Aim at or Focus on.
fn chosen(id: NodeId) -> Value {
    json!(id.to_string())
}
fn ground(build: &mut Build, colour: [f32; 3]) -> Result<NodeId> {
    build.add(
        "Background",
        "solid",
        json!({"color": [colour[0], colour[1], colour[2], 1.0]}),
        &[],
    )
}
fn glow(build: &mut Build, image: NodeId, intensity: f32, threshold: f32) -> Result<NodeId> {
    build.add(
        "Glow",
        "bloom",
        json!({"intensity": intensity, "radius": 30.0, "threshold": threshold}),
        &[("image", image)],
    )
}
/// A floor: a plane laid flat `height` pixels below the frame's middle.
fn floor(
    build: &mut Build,
    height: f32,
    size: [f32; 2],
    colour: [f32; 3],
    rough: f32,
) -> Result<NodeId> {
    build.add(
        "Floor",
        "shape_3d",
        json!({"kind": "plane", "size_x": size[0], "size_y": size[1], "colour": colour,
            "roughness": rough, "placement": place([0.0, height, 0.0], [90.0, 0.0, 0.0])}),
        &[],
    )
}
fn sun(
    build: &mut Build,
    label: &str,
    intensity: f32,
    colour: [f32; 3],
    turn: [f32; 2],
) -> Result<NodeId> {
    build.add(
        label,
        "light_3d",
        json!({"kind": "sun", "intensity": intensity, "colour": colour, "shadows": true,
            "placement": place([0.0, 0.0, 0.0], [turn[0], turn[1], 0.0])}),
        &[],
    )
}
/// The scene parts merged in order (at most eight) and filmed by its camera.
fn filmed(build: &mut Build, parts: &[NodeId], render: Value) -> Result<NodeId> {
    let ports = [
        "scene", "scene_2", "scene_3", "scene_4", "scene_5", "scene_6", "scene_7", "scene_8",
    ];
    let wired: Vec<_> = ports.iter().copied().zip(parts.iter().copied()).collect();
    let scene = build.add("Scene", "merge_scenes", json!({}), &wired)?;
    build.add("Render", "render_scene", render, &[("scene", scene)])
}

/// Gold 3D letters drop into place one by one beside a chrome ball, on a dark floor, while the
/// camera pushes in, aimed at the title and focused on it.
pub(super) fn gold_letters() -> Result<Composition> {
    let mut b = Build::new(8)?;
    let back = ground(&mut b, [0.02, 0.022, 0.03])?;
    let words = b.add(
        "Words",
        "text",
        json!({"content": "VEYLVIK", "size": 230.0, "x": 960.0, "y": 560.0}),
        &[],
    )?;
    let title = b.add(
        "Title in 3D",
        "text_3d",
        json!({"depth": 60.0, "bevel": 7.0, "colour": [1.0, 0.72, 0.32], "metallic": 1.0,
            "roughness": 0.22,
            "letters": {"motion": "drop", "unit": "character", "start": 0.3, "duration": 0.9,
                "stagger": 0.08, "exit": null, "distance": 500.0, "ease": true}}),
        &[("outline", words)],
    )?;
    let ball = b.add(
        "Chrome ball",
        "shape_3d",
        json!({"kind": "sphere", "size_x": 200.0, "size_y": 200.0, "size_z": 200.0,
            "colour": [0.9, 0.9, 0.92], "metallic": 1.0, "roughness": 0.06,
            "placement": place([560.0, 5.0, 380.0], [0.0; 3])}),
        &[],
    )?;
    let under = floor(&mut b, 105.0, [6000.0, 5000.0], [0.06, 0.06, 0.07], 0.35)?;
    let light = sun(&mut b, "Sun", 2.2, [1.0, 0.94, 0.85], [40.0, -35.0])?;
    let studio = b.add("Studio", "environment_3d", json!({"intensity": 0.8}), &[])?;
    let at = |seconds: f32| json!({"ticks": (seconds * 24.0).round() as i64, "rate": 24});
    let camera = b.add(
        "Camera",
        "camera_3d",
        json!({"f_stop": 2.8, "focus_on": chosen(title), "aim_at": chosen(title),
        "placement": {"rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0],
            "position": {"interpolation": "smooth", "keys": [
                {"time": at(0.0), "value": [-420.0, -160.0, 200.0]},
                {"time": at(8.0), "value": [-120.0, -60.0, -1100.0]},
            ]}}}),
        &[],
    )?;
    let render = filmed(
        &mut b,
        &[title, ball, under, light, studio, camera],
        json!({}),
    )?;
    let all = b.over(back, render)?;
    let all = glow(&mut b, all, 0.5, 1.0)?;
    b.finish(all)
}

/// A burst of dust gathers into a word, stands formed, and at five seconds is let go to blow
/// away on the wind.
pub(super) fn particle_word() -> Result<Composition> {
    let mut b = Build::new(8)?;
    let back = ground(&mut b, [0.012, 0.014, 0.024])?;
    let word = b.add(
        "Word to form",
        "text",
        json!({"content": "VEYLVIK", "size": 260.0, "x": 960.0, "y": 540.0}),
        &[],
    )?;
    let dust = b.add(
        "Dust",
        "particles",
        json!({
            "rate": 400000.0, "life": 2.0, "duration": 0.12, "start": 0.2,
            "x": 960.0, "y": 540.0, "width": 1920.0, "height": 1080.0,
            "speed": 180.0, "spread": 360.0, "gravity": 0.0,
            "turbulence": 390.0, "turbulence_scale": 390.0, "size": 1.5, "inherit": 1.0,
            "homing": 0.8, "fade": 0.0, "variation": 0.0, "streak": 0.03, "glow": 0.25,
            "colour": [0.7, 0.42, 0.16, 1.0], "end_colour": [0.25, 0.55, 0.7, 1.0],
            "release": 5.0, "release_life": 2.5, "wind": 900.0,
        }),
        &[("target", word)],
    )?;
    let all = b.over(back, dust)?;
    let all = glow(&mut b, all, 0.4, 1.0)?;
    b.finish(all)
}

/// A gold 3D word breaks into its letters and each letter into pieces with glowing cut faces;
/// a burst throws them, and they fall and settle on the floor.
pub(super) fn breaking_word() -> Result<Composition> {
    let mut b = Build::new(7)?;
    let back = ground(&mut b, [0.03, 0.03, 0.04])?;
    let words = b.add(
        "Words",
        "text",
        json!({"content": "VEYLVIK", "size": 280.0, "x": 960.0, "y": 560.0}),
        &[],
    )?;
    let solid = b.add(
        "Word in 3D",
        "text_3d",
        json!({"depth": 75.0, "bevel": 7.0, "colour": [0.95, 0.7, 0.32], "metallic": 1.0,
            "roughness": 0.28}),
        &[("outline", words)],
    )?;
    let broken = b.add(
        "Break",
        "fracture_3d",
        json!({"split": "letters_then_pieces", "pieces": 8, "seed": 4, "inside": true,
            "inside_colour": [0.9, 0.25, 0.05], "inside_glow": 2.5}),
        &[("scene", solid)],
    )?;
    let under = floor(&mut b, 200.0, [5000.0, 4000.0], [0.1, 0.1, 0.11], 0.6)?;
    // The floor is a collider, so the bodies land on it; the node's own endless floor (at
    // the frame's bottom edge) is turned off.
    let fall = b.add(
        "Fall",
        "rigid_bodies_3d",
        json!({"start": 1.2, "burst": 450.0, "burst_y": 150.0, "burst_z": -100.0,
            "burst_reach": 600.0, "spin": 1.5, "bounce": 0.25, "floor": false}),
        &[("scene", broken), ("colliders", under)],
    )?;
    let key = sun(&mut b, "Sun", 2.2, [1.0, 0.95, 0.88], [50.0, -25.0])?;
    let rim = b.add(
        "Rim",
        "light_3d",
        json!({"kind": "sun", "intensity": 0.8, "colour": [1.0, 0.7, 0.4], "reflections": 0.2,
            "placement": place([0.0; 3], [35.0, 150.0, 0.0])}),
        &[],
    )?;
    let studio = b.add("Studio", "environment_3d", json!({}), &[])?;
    // Aimed at the word itself, the camera would follow the middle of its scattering pieces;
    // a marker where it falls keeps the shot steady.
    let look_here = b.add(
        "Look here",
        "marker_3d",
        json!({"placement": place([0.0, 120.0, 0.0], [0.0; 3])}),
        &[],
    )?;
    let camera = b.add(
        "Camera",
        "camera_3d",
        json!({"placement": place([0.0, -260.0, 520.0], [0.0; 3]), "aim_at": chosen(look_here)}),
        &[],
    )?;
    let render = filmed(
        &mut b,
        &[fall, under, key, rim, camera, studio, look_here],
        json!({"motion_blur": 180.0, "blur_samples": 6.0}),
    )?;
    let all = b.over(back, render)?;
    let all = glow(&mut b, all, 0.4, 1.2)?;
    b.finish(all)
}

/// A sheet falls and drapes over a ball and a box, while a banner pinned to a pole streams
/// out in a gusting wind.
pub(super) fn cloth() -> Result<Composition> {
    let mut b = Build::new(8)?;
    let back = ground(&mut b, [0.035, 0.04, 0.055])?;
    let under = floor(&mut b, 540.0, [4500.0, 3500.0], [0.14, 0.13, 0.12], 0.85)?;
    let ball = b.add(
        "Ball",
        "shape_3d",
        json!({"kind": "sphere", "size_x": 280.0, "size_y": 280.0, "size_z": 280.0,
            "colour": [0.85, 0.8, 0.7], "roughness": 0.4,
            "placement": place([310.0, 400.0, 60.0], [0.0; 3])}),
        &[],
    )?;
    let cube = b.add(
        "Box",
        "shape_3d",
        json!({"kind": "cube", "size_x": 190.0, "size_y": 190.0, "size_z": 190.0,
            "colour": [0.45, 0.5, 0.58], "placement": place([570.0, 445.0, 110.0], [0.0, 30.0, 0.0])}),
        &[],
    )?;
    let pole = b.add(
        "Pole",
        "shape_3d",
        json!({"kind": "cylinder", "size_x": 17.0, "size_y": 750.0, "size_z": 17.0,
            "colour": [0.75, 0.75, 0.78], "metallic": 1.0, "roughness": 0.25,
            "placement": place([-210.0, 240.0, -450.0], [0.0; 3])}),
        &[],
    )?;
    let banner = b.add(
        "Banner",
        "shape_3d",
        json!({"kind": "plane", "size_x": 490.0, "size_y": 290.0, "colour": [0.75, 0.05, 0.04],
            "roughness": 0.7, "placement": place([43.0, 10.0, -450.0], [0.0; 3])}),
        &[],
    )?;
    let sheet = b.add(
        "Sheet",
        "shape_3d",
        json!({"kind": "plane", "size_x": 650.0, "size_y": 650.0, "colour": [0.08, 0.22, 0.7],
            "roughness": 0.75, "placement": place([430.0, -130.0, 80.0], [90.0, 0.0, 0.0])}),
        &[],
    )?;
    // What the sheet lands on goes to Colliders, so it is hit but does not become cloth.
    let solids = b.add(
        "Solids",
        "merge_scenes",
        json!({}),
        &[("scene", under), ("scene_2", ball), ("scene_3", cube)],
    )?;
    let flying = b.add(
        "Banner cloth",
        "cloth_3d",
        json!({"start": 0.0, "pin": "left_edge", "wind_x": 2800.0, "wind_z": 250.0,
            "gusts": 0.4, "floor": false, "detail": 44}),
        &[("scene", banner), ("colliders", pole)],
    )?;
    let draped = b.add(
        "Sheet cloth",
        "cloth_3d",
        json!({"start": 1.2, "detail": 52}),
        &[("scene", sheet), ("colliders", solids)],
    )?;
    let key = sun(&mut b, "Sun", 2.4, [1.0, 0.95, 0.88], [42.0, -35.0])?;
    let fill = b.add(
        "Fill",
        "light_3d",
        json!({"kind": "sun", "intensity": 0.5, "colour": [0.5, 0.65, 1.0],
            "placement": place([0.0; 3], [20.0, 140.0, 0.0])}),
        &[],
    )?;
    let camera = b.add(
        "Camera",
        "camera_3d",
        json!({"placement": place([150.0, -260.0, 125.0], [0.0; 3]), "aim_at": chosen(cube)}),
        &[],
    )?;
    let render = filmed(
        &mut b,
        &[draped, flying, key, camera, fill, solids, pole],
        json!({"motion_blur": 180.0, "blur_samples": 6.0}),
    )?;
    let all = b.over(back, render)?;
    b.finish(all)
}
