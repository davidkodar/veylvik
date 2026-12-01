//! Regenerate bundled gallery loops: cargo run -p veylvik-io --example showcase_previews -- <output-directory>
use veylvik_document::{Time, presets::builtin};
use veylvik_presets::showcase;
use veylvik_render::{Plan, Renderer, to_srgba8};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output =
        std::path::PathBuf::from(std::env::args().nth(1).ok_or("output directory required")?);
    std::fs::create_dir_all(&output)?;
    let renderer = Renderer::new()?;
    let filter = std::env::args().nth(2);
    let mode = std::env::args().nth(3);
    let still = mode.as_deref() == Some("--still");
    for entry in builtin::ALL {
        if filter
            .as_deref()
            .is_some_and(|id| id != "--materials" && id != entry.id)
        {
            continue;
        }
        let scene = showcase::build(entry.id)?;
        if filter.as_deref() == Some("--materials")
            && !scene
                .composition
                .nodes
                .values()
                .any(|node| matches!(node.operation, veylvik_document::Operation::Material(_)))
        {
            continue;
        }
        if mode.as_deref() == Some("--scene") {
            scene
                .composition
                .save(&output.join(format!("{}.veylvik", entry.id)))?;
            continue;
        }
        for (label, node) in [
            ("before", scene.before),
            ("after", scene.composition.output),
        ] {
            let plan = Plan::compile_output(&scene.composition, node)?;
            if still {
                let pixels = renderer.render(&plan, Time::new(2, 1)?)?;
                veylvik_io::save_png(
                    &output.join(format!("{}-{label}.png", entry.id)),
                    scene.composition.width,
                    scene.composition.height,
                    &pixels,
                )?;
                continue;
            }
            // Twelve pictures a second over the whole template, eight to a row.
            let frames = (f64::from(scene.composition.frame_count) * 12.0
                / scene.composition.frame_rate.seconds()?)
            .round() as i64;
            let mut atlas = image::RgbaImage::new(2560, (frames as u32).div_ceil(8) * 180);
            for frame in 0..frames {
                let pixels = renderer.render(&plan, Time::new(frame, 12)?)?;
                let full = image::RgbaImage::from_raw(
                    scene.composition.width,
                    scene.composition.height,
                    to_srgba8(&pixels),
                )
                .ok_or("invalid image")?;
                let thumb =
                    image::imageops::resize(&full, 320, 180, image::imageops::FilterType::Lanczos3);
                image::imageops::replace(&mut atlas, &thumb, (frame % 8) * 320, (frame / 8) * 180);
            }
            // Opaque pictures keep well as JPEG at a fraction of the size.
            let file = std::fs::File::create(output.join(format!("{}-{label}.jpg", entry.id)))?;
            image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 90)
                .encode_image(&image::DynamicImage::ImageRgba8(atlas).to_rgb8())?;
            println!("Rendered {} {label}", entry.id);
        }
    }
    if filter.as_deref() == Some("--materials") && !still {
        std::fs::write(
            output.join("material-render-version.txt"),
            format!("{}\n", veylvik_render::material_preview_revision()),
        )?;
    }
    Ok(())
}
