//! Editable mural example. Camera motion is authored, not claimed as an analyzed track.
use super::*;
use veylvik_document::planar::{Sample, Track, WarpMode};
pub(super) fn build() -> Result<Scene> {
    let mut doc = veylvik_document::blank(960, 540, Time::new(super::design::RATE, 1)?)?;
    doc.frame_count = (super::design::LENGTH * super::design::RATE as f32) as u32;
    let white = doc.output;
    doc.nodes.get_mut(&white).unwrap().operation =
        Operation::Solid(veylvik_document::nodes::Solid { color: [1.; 4] });
    let plate = add(
        &mut doc,
        "Brick wall",
        Operation::Material(veylvik_document::nodes::Material {
            smooth_edges: true,
            brushing: Default::default(),
            colours: None,
            optics: None,
            studio: Default::default(),
            kind: veylvik_document::MaterialKind::BrickRed,
            scale: 150.0.into(),
            bevel: 3.0.into(),
            roughness: 0.8.into(),
            lighting: 0.0.into(),
            grain: 0.8.into(),
            emission: 1.0.into(),
            shot: 1.0.into(),
            normal_strength: 1.0.into(),
            height_depth: 4.0.into(),
            normal_directx: false,
            brush_angle: 0.0.into(),
            ridges: 0.0.into(),
            imperfections: 0.0.into(),
        }),
        &[("image", white)],
    );
    doc.nodes.get_mut(&plate).unwrap().scene_background = true;
    let reference = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    // A slow sideways sway along the wall and back, at one size: the wall is held a little
    // larger than the frame so its edges never show.
    let wide = [[-0.07, -0.04], [1.07, -0.04], [1.07, 1.04], [-0.07, 1.04]];
    let along = [[-0.13, -0.03], [1.01, -0.05], [1.01, 1.05], [-0.13, 1.03]];
    let track = add(
        &mut doc,
        "Authored camera motion (example)",
        Operation::PlanarTrack(veylvik_document::nodes::PlanarTrack {
            data: Box::new(Track {
                reference_time: Time::new(0, 1)?,
                reference,
                region: None,
                samples: [(0, wide), (4, along), (8, wide)]
                    .into_iter()
                    .map(|(ticks, corners)| Sample {
                        time: Time { ticks, rate: 1 },
                        corners,
                        features: vec![],
                        rms_pixels: 0.,
                        motion: None,
                    })
                    .collect(),
            }),
        }),
        &[("image", plate)],
    );
    let moving_plate = add(
        &mut doc,
        "Wall follows camera",
        Operation::PlanarWarp(veylvik_document::nodes::PlanarWarp {
            mode: WarpMode::Follow,
        }),
        &[("image", plate), ("track", track)],
    );
    // Painted on a letter at a time, held, then faded back into the wall.
    let text = super::design::op(
        "text",
        serde_json::json!({
            "content": "STAY\nCURIOUS",
            "font": {"source": "condensed"},
            "alignment": "center",
            "size": super::design::c(150.0),
            "x": super::design::c(480.0),
            "y": super::design::c(262.0),
            "tracking": super::design::c(4.0),
            "line_height": super::design::c(0.92),
            "color": [0.95, 0.8, 0.45, 1.0],
            "typography": {
                "anchor": [0.5, 0.5],
                "unit": "character",
                "start": 0.4,
                "duration": 0.35,
                "stagger": 0.09,
                "exit": 4.6,
                "letters": {"opacity": 0.0, "offset": [0.0, 0.0], "scale": 1.08, "rotation": 0.0, "blur": 5.0, "order": "forward", "seed": 0, "ease": "out"},
            },
        }),
    );
    let title = add(&mut doc, "Headline · edit the words here", text, &[]);
    let moving_title = add(
        &mut doc,
        "Lettering follows same camera",
        Operation::PlanarWarp(veylvik_document::nodes::PlanarWarp {
            mode: WarpMode::Follow,
        }),
        &[("image", title), ("track", track)],
    );
    let before = add(
        &mut doc,
        "Before: clean lettering on wall",
        Operation::Merge(veylvik_document::nodes::Merge {}),
        &[("background", moving_plate), ("foreground", moving_title)],
    );
    doc.output = before;
    let preset = veylvik_document::presets::builtin::build("surface_paint")?;
    let bindings = preset
        .group
        .inputs
        .iter()
        .map(|(key, input)| {
            let source = if input.targets[0].port == "background" {
                moving_plate
            } else {
                moving_title
            };
            (key.clone(), source)
        })
        .collect();
    let instance = preset.instantiate(&doc, &bindings, None)?;
    let mut composition = Document::new(doc)?.prepare(0, &instance.commands)?;
    composition.output = instance.output;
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
