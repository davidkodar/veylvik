//! Small, pre-rendered loops keep browsing independent of the composition renderer.
use eframe::egui;
use std::collections::{BTreeMap, VecDeque};

/// Pictures in a loop: eight seconds at twelve a second, eight to a row.
const FRAMES: usize = 96;
const ROWS: f32 = 12.0;
/// The picture a card rests on: the title fully arrived.
const REST: usize = 30;

pub struct Gallery {
    hover: Option<(&'static str, f64, f64)>,
    hover_texture: Option<(&'static str, egui::TextureHandle)>,
    tiles: BTreeMap<&'static str, egui::TextureHandle>,
    textures: BTreeMap<(&'static str, bool), egui::TextureHandle>,
    recent: VecDeque<(&'static str, bool)>,
    playing: bool,
    before: bool,
    frame: usize,
    last_time: Option<f64>,
    elapsed: f64,
}
impl Default for Gallery {
    fn default() -> Self {
        Self {
            hover: None,
            hover_texture: None,
            tiles: Default::default(),
            textures: Default::default(),
            recent: Default::default(),
            playing: true,
            before: false,
            frame: REST,
            last_time: None,
            elapsed: REST as f64 / 12.0,
        }
    }
}
fn bytes(id: &str, before: bool) -> &'static [u8] {
    match (id, before) {
        ("weathered_bronze", false) => {
            include_bytes!("../assets/showcase/weathered_bronze-after.jpg")
        }
        ("weathered_bronze", true) => {
            include_bytes!("../assets/showcase/weathered_bronze-before.jpg")
        }
        ("brushed_light_sweep", false) => {
            include_bytes!("../assets/showcase/brushed_light_sweep-after.jpg")
        }
        ("brushed_light_sweep", true) => {
            include_bytes!("../assets/showcase/brushed_light_sweep-before.jpg")
        }
        ("chrome_shine_sweep", false) => {
            include_bytes!("../assets/showcase/chrome_shine_sweep-after.jpg")
        }
        ("chrome_shine_sweep", true) => {
            include_bytes!("../assets/showcase/chrome_shine_sweep-before.jpg")
        }
        ("glint_reveal", false) => include_bytes!("../assets/showcase/glint_reveal-after.jpg"),
        ("glint_reveal", true) => include_bytes!("../assets/showcase/glint_reveal-before.jpg"),
        ("heat_to_embers", false) => include_bytes!("../assets/showcase/heat_to_embers-after.jpg"),
        ("heat_to_embers", true) => include_bytes!("../assets/showcase/heat_to_embers-before.jpg"),
        ("rust_spreading", false) => include_bytes!("../assets/showcase/rust_spreading-after.jpg"),
        ("rust_spreading", true) => include_bytes!("../assets/showcase/rust_spreading-before.jpg"),
        ("paper_burn", false) => include_bytes!("../assets/showcase/paper_burn-after.jpg"),
        ("paper_burn", true) => include_bytes!("../assets/showcase/paper_burn-before.jpg"),
        ("wet_to_dry", false) => include_bytes!("../assets/showcase/wet_to_dry-after.jpg"),
        ("wet_to_dry", true) => include_bytes!("../assets/showcase/wet_to_dry-before.jpg"),
        ("chipping_paint", false) => include_bytes!("../assets/showcase/chipping_paint-after.jpg"),
        ("chipping_paint", true) => include_bytes!("../assets/showcase/chipping_paint-before.jpg"),
        ("sky_lit_gold", false) => include_bytes!("../assets/showcase/sky_lit_gold-after.jpg"),
        ("sky_lit_gold", true) => include_bytes!("../assets/showcase/sky_lit_gold-before.jpg"),
        ("smooth_slow_motion", false) => {
            include_bytes!("../assets/showcase/smooth_slow_motion-after.jpg")
        }
        ("smooth_slow_motion", true) => {
            include_bytes!("../assets/showcase/smooth_slow_motion-before.jpg")
        }
        ("shutter_motion", false) => include_bytes!("../assets/showcase/shutter_motion-after.jpg"),
        ("shutter_motion", true) => include_bytes!("../assets/showcase/shutter_motion-before.jpg"),
        ("surface_paint", false) => include_bytes!("../assets/showcase/surface_paint-after.jpg"),
        ("surface_paint", true) => include_bytes!("../assets/showcase/surface_paint-before.jpg"),
        ("oak_light", false) => include_bytes!("../assets/showcase/oak_light-after.jpg"),
        ("oak_light", true) => include_bytes!("../assets/showcase/oak_light-before.jpg"),
        ("oak_dark", false) => include_bytes!("../assets/showcase/oak_dark-after.jpg"),
        ("oak_dark", true) => include_bytes!("../assets/showcase/oak_dark-before.jpg"),
        ("marble", false) => include_bytes!("../assets/showcase/marble-after.jpg"),
        ("marble", true) => include_bytes!("../assets/showcase/marble-before.jpg"),
        ("brick_light", false) => include_bytes!("../assets/showcase/brick_light-after.jpg"),
        ("brick_light", true) => include_bytes!("../assets/showcase/brick_light-before.jpg"),
        ("brick_red", false) => include_bytes!("../assets/showcase/brick_red-after.jpg"),
        ("brick_red", true) => include_bytes!("../assets/showcase/brick_red-before.jpg"),
        ("concrete", false) => include_bytes!("../assets/showcase/concrete-after.jpg"),
        ("concrete", true) => include_bytes!("../assets/showcase/concrete-before.jpg"),
        ("paper_clean", false) => include_bytes!("../assets/showcase/paper_clean-after.jpg"),
        ("paper_clean", true) => include_bytes!("../assets/showcase/paper_clean-before.jpg"),
        ("paper_aged", false) => include_bytes!("../assets/showcase/paper_aged-after.jpg"),
        ("paper_aged", true) => include_bytes!("../assets/showcase/paper_aged-before.jpg"),
        ("leather_red", false) => include_bytes!("../assets/showcase/leather_red-after.jpg"),
        ("leather_red", true) => include_bytes!("../assets/showcase/leather_red-before.jpg"),
        ("leather_brown", false) => include_bytes!("../assets/showcase/leather_brown-after.jpg"),
        ("leather_brown", true) => include_bytes!("../assets/showcase/leather_brown-before.jpg"),
        ("leather_tan", false) => include_bytes!("../assets/showcase/leather_tan-after.jpg"),
        ("leather_tan", true) => include_bytes!("../assets/showcase/leather_tan-before.jpg"),
        ("leather_dark", false) => include_bytes!("../assets/showcase/leather_dark-after.jpg"),
        ("leather_dark", true) => include_bytes!("../assets/showcase/leather_dark-before.jpg"),
        ("leather_black", false) => include_bytes!("../assets/showcase/leather_black-after.jpg"),
        ("leather_black", true) => include_bytes!("../assets/showcase/leather_black-before.jpg"),
        ("surface_reflection", false) => {
            include_bytes!("../assets/showcase/surface_reflection-after.jpg")
        }
        ("surface_reflection", true) => {
            include_bytes!("../assets/showcase/surface_reflection-before.jpg")
        }
        ("condensation", false) => include_bytes!("../assets/showcase/condensation-after.jpg"),
        ("condensation", true) => include_bytes!("../assets/showcase/condensation-before.jpg"),
        ("wet_drips", false) => include_bytes!("../assets/showcase/wet_drips-after.jpg"),
        ("wet_drips", true) => include_bytes!("../assets/showcase/wet_drips-before.jpg"),
        ("water_drips", false) => include_bytes!("../assets/showcase/water_drips-after.jpg"),
        ("water_drips", true) => include_bytes!("../assets/showcase/water_drips-before.jpg"),
        ("clear_glass", false) => include_bytes!("../assets/showcase/clear_glass-after.jpg"),
        ("clear_glass", true) => include_bytes!("../assets/showcase/clear_glass-before.jpg"),
        ("frosted_glass_material", false) => {
            include_bytes!("../assets/showcase/frosted_glass_material-after.jpg")
        }
        ("frosted_glass_material", true) => {
            include_bytes!("../assets/showcase/frosted_glass_material-before.jpg")
        }
        ("sun_glints", false) => include_bytes!("../assets/showcase/sun_glints-after.jpg"),
        ("sun_glints", true) => include_bytes!("../assets/showcase/sun_glints-before.jpg"),
        ("metal_patina", false) => include_bytes!("../assets/showcase/metal_patina-after.jpg"),
        ("metal_patina", true) => include_bytes!("../assets/showcase/metal_patina-before.jpg"),

        ("metallic_shine", false) => include_bytes!("../assets/showcase/metallic_shine-after.jpg"),
        ("metallic_shine", true) => include_bytes!("../assets/showcase/metallic_shine-before.jpg"),
        ("gold_text", false) => include_bytes!("../assets/showcase/gold_text-after.jpg"),
        ("gold_text", true) => include_bytes!("../assets/showcase/gold_text-before.jpg"),
        ("silver_text", false) => include_bytes!("../assets/showcase/silver_text-after.jpg"),
        ("silver_text", true) => include_bytes!("../assets/showcase/silver_text-before.jpg"),
        ("aluminium_text", false) => include_bytes!("../assets/showcase/aluminium_text-after.jpg"),
        ("aluminium_text", true) => include_bytes!("../assets/showcase/aluminium_text-before.jpg"),
        ("bronze_text", false) => include_bytes!("../assets/showcase/bronze_text-after.jpg"),
        ("bronze_text", true) => include_bytes!("../assets/showcase/bronze_text-before.jpg"),
        ("phosphor_text", false) => include_bytes!("../assets/showcase/phosphor_text-after.jpg"),
        ("phosphor_text", true) => include_bytes!("../assets/showcase/phosphor_text-before.jpg"),
        ("wood_text", false) => include_bytes!("../assets/showcase/wood_text-after.jpg"),
        ("wood_text", true) => include_bytes!("../assets/showcase/wood_text-before.jpg"),
        ("light_smoke", false) => include_bytes!("../assets/showcase/light_smoke-after.jpg"),
        ("light_smoke", true) => include_bytes!("../assets/showcase/light_smoke-before.jpg"),
        ("dense_smoke", false) => include_bytes!("../assets/showcase/dense_smoke-after.jpg"),
        ("dense_smoke", true) => include_bytes!("../assets/showcase/dense_smoke-before.jpg"),
        ("fog_layer", false) => include_bytes!("../assets/showcase/fog_layer-after.jpg"),
        ("fog_layer", true) => include_bytes!("../assets/showcase/fog_layer-before.jpg"),
        ("drifting_fog", false) => include_bytes!("../assets/showcase/drifting_fog-after.jpg"),
        ("drifting_fog", true) => include_bytes!("../assets/showcase/drifting_fog-before.jpg"),
        ("clouds", false) => include_bytes!("../assets/showcase/clouds-after.jpg"),
        ("clouds", true) => include_bytes!("../assets/showcase/clouds-before.jpg"),

        ("neon_outline", false) => include_bytes!("../assets/showcase/neon_outline-after.jpg"),
        ("neon_outline", true) => include_bytes!("../assets/showcase/neon_outline-before.jpg"),
        ("prismatic_glow", false) => include_bytes!("../assets/showcase/prismatic_glow-after.jpg"),
        ("prismatic_glow", true) => include_bytes!("../assets/showcase/prismatic_glow-before.jpg"),
        ("liquid_shimmer", false) => include_bytes!("../assets/showcase/liquid_shimmer-after.jpg"),
        ("liquid_shimmer", true) => include_bytes!("../assets/showcase/liquid_shimmer-before.jpg"),
        ("soft_bloom", false) => include_bytes!("../assets/showcase/soft_bloom-after.jpg"),
        ("soft_bloom", true) => include_bytes!("../assets/showcase/soft_bloom-before.jpg"),
        ("anamorphic_streaks", false) => {
            include_bytes!("../assets/showcase/anamorphic_streaks-after.jpg")
        }
        ("anamorphic_streaks", true) => {
            include_bytes!("../assets/showcase/anamorphic_streaks-before.jpg")
        }
        ("dream_focus", false) => include_bytes!("../assets/showcase/dream_focus-after.jpg"),
        ("dream_focus", true) => include_bytes!("../assets/showcase/dream_focus-before.jpg"),
        ("edge_engrave", false) => include_bytes!("../assets/showcase/edge_engrave-after.jpg"),
        ("edge_engrave", true) => include_bytes!("../assets/showcase/edge_engrave-before.jpg"),
        ("chromatic_echo", false) => include_bytes!("../assets/showcase/chromatic_echo-after.jpg"),
        ("chromatic_echo", true) => include_bytes!("../assets/showcase/chromatic_echo-before.jpg"),
        ("radial_echo", false) => include_bytes!("../assets/showcase/radial_echo-after.jpg"),
        ("radial_echo", true) => include_bytes!("../assets/showcase/radial_echo-before.jpg"),
        ("duotone_print", false) => include_bytes!("../assets/showcase/duotone_print-after.jpg"),
        ("duotone_print", true) => include_bytes!("../assets/showcase/duotone_print-before.jpg"),
        ("silver_relief", false) => include_bytes!("../assets/showcase/silver_relief-after.jpg"),
        ("silver_relief", true) => include_bytes!("../assets/showcase/silver_relief-before.jpg"),
        ("ink_bleed", false) => include_bytes!("../assets/showcase/ink_bleed-after.jpg"),
        ("ink_bleed", true) => include_bytes!("../assets/showcase/ink_bleed-before.jpg"),
        ("light_sweep", false) => include_bytes!("../assets/showcase/light_sweep-after.jpg"),
        ("light_sweep", true) => include_bytes!("../assets/showcase/light_sweep-before.jpg"),
        ("soft_vignette", false) => include_bytes!("../assets/showcase/soft_vignette-after.jpg"),
        ("soft_vignette", true) => include_bytes!("../assets/showcase/soft_vignette-before.jpg"),
        ("film_grain", false) => include_bytes!("../assets/showcase/film_grain-after.jpg"),
        ("film_grain", true) => include_bytes!("../assets/showcase/film_grain-before.jpg"),
        ("frosted_glass", false) => include_bytes!("../assets/showcase/frosted_glass-after.jpg"),
        ("frosted_glass", true) => include_bytes!("../assets/showcase/frosted_glass-before.jpg"),
        ("heat_haze", false) => include_bytes!("../assets/showcase/heat_haze-after.jpg"),
        ("heat_haze", true) => include_bytes!("../assets/showcase/heat_haze-before.jpg"),
        ("underwater", false) => include_bytes!("../assets/showcase/underwater-after.jpg"),
        ("underwater", true) => include_bytes!("../assets/showcase/underwater-before.jpg"),
        ("scanlines", false) => include_bytes!("../assets/showcase/scanlines-after.jpg"),
        ("scanlines", true) => include_bytes!("../assets/showcase/scanlines-before.jpg"),
        ("hologram", false) => include_bytes!("../assets/showcase/hologram-after.jpg"),
        ("hologram", true) => include_bytes!("../assets/showcase/hologram-before.jpg"),
        ("glitch_slices", false) => include_bytes!("../assets/showcase/glitch_slices-after.jpg"),
        ("glitch_slices", true) => include_bytes!("../assets/showcase/glitch_slices-before.jpg"),
        ("orbit_echo", false) => include_bytes!("../assets/showcase/orbit_echo-after.jpg"),
        ("orbit_echo", true) => include_bytes!("../assets/showcase/orbit_echo-before.jpg"),
        ("spotlight", false) => include_bytes!("../assets/showcase/spotlight-after.jpg"),
        ("spotlight", true) => include_bytes!("../assets/showcase/spotlight-before.jpg"),
        ("dust_motes", false) => include_bytes!("../assets/showcase/dust_motes-after.jpg"),
        ("dust_motes", true) => include_bytes!("../assets/showcase/dust_motes-before.jpg"),
        ("fireflies", false) => include_bytes!("../assets/showcase/fireflies-after.jpg"),
        ("fireflies", true) => include_bytes!("../assets/showcase/fireflies-before.jpg"),
        ("embers", false) => include_bytes!("../assets/showcase/embers-after.jpg"),
        ("embers", true) => include_bytes!("../assets/showcase/embers-before.jpg"),
        ("snowfall", false) => include_bytes!("../assets/showcase/snowfall-after.jpg"),
        ("snowfall", true) => include_bytes!("../assets/showcase/snowfall-before.jpg"),
        ("starfield", false) => include_bytes!("../assets/showcase/starfield-after.jpg"),
        ("starfield", true) => include_bytes!("../assets/showcase/starfield-before.jpg"),
        ("lens_flare", false) => include_bytes!("../assets/showcase/lens_flare-after.jpg"),
        ("lens_flare", true) => include_bytes!("../assets/showcase/lens_flare-before.jpg"),
        ("spiral_galaxy", false) => include_bytes!("../assets/showcase/spiral_galaxy-after.jpg"),
        ("spiral_galaxy", true) => include_bytes!("../assets/showcase/spiral_galaxy-before.jpg"),
        ("distant_sun", false) => include_bytes!("../assets/showcase/distant_sun-after.jpg"),
        ("distant_sun", true) => include_bytes!("../assets/showcase/distant_sun-before.jpg"),
        ("deep_sky", false) => include_bytes!("../assets/showcase/deep_sky-after.jpg"),
        ("deep_sky", true) => include_bytes!("../assets/showcase/deep_sky-before.jpg"),
        ("dissolve_to_dust", false) => {
            include_bytes!("../assets/showcase/dissolve_to_dust-after.jpg")
        }
        ("dissolve_to_dust", true) => {
            include_bytes!("../assets/showcase/dissolve_to_dust-before.jpg")
        }
        ("halation", false) => include_bytes!("../assets/showcase/halation-after.jpg"),
        ("halation", true) => include_bytes!("../assets/showcase/halation-before.jpg"),
        ("chromatic_fringe", false) => {
            include_bytes!("../assets/showcase/chromatic_fringe-after.jpg")
        }
        ("chromatic_fringe", true) => {
            include_bytes!("../assets/showcase/chromatic_fringe-before.jpg")
        }
        ("gravitational_lens", false) => {
            include_bytes!("../assets/showcase/gravitational_lens-after.jpg")
        }
        ("gravitational_lens", true) => {
            include_bytes!("../assets/showcase/gravitational_lens-before.jpg")
        }
        ("switch_off", false) => include_bytes!("../assets/showcase/switch_off-after.jpg"),
        ("switch_off", true) => include_bytes!("../assets/showcase/switch_off-before.jpg"),
        _ => unreachable!("only built-in gallery entries"),
    }
}
impl Gallery {
    fn tick(&mut self, ui: &egui::Ui) {
        let now = ui.input(|i| i.time);
        if self.playing {
            if let Some(last) = self.last_time {
                self.elapsed += (now - last).clamp(0.0, 0.25);
            }
            self.frame = ((self.elapsed * 12.0) as usize) % FRAMES;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(83));
        }
        self.last_time = Some(now);
    }
    pub(super) fn image(
        &mut self,
        ui: &mut egui::Ui,
        id: &'static str,
        before: bool,
        width: f32,
    ) -> egui::Response {
        self.tick(ui);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, width * 9.0 / 16.0), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let key = (id, before);
        self.recent.retain(|k| *k != key);
        self.recent.push_back(key);
        while self.recent.len() > 6 {
            if let Some(old) = self.recent.pop_front() {
                self.textures.remove(&old);
            }
        }
        let texture = self.textures.entry((id, before)).or_insert_with(|| {
            let image = image::load_from_memory(bytes(id, before))
                .expect("validated bundled preview")
                .to_rgba8();
            ui.ctx().load_texture(
                format!("{id}-{before}"),
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    image.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        let x = (self.frame % 8) as f32 / 8.0;
        let y = (self.frame / 8) as f32 / ROWS;
        ui.painter().image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(x, y), egui::pos2(x + 1.0 / 8.0, y + 1.0 / ROWS)),
            egui::Color32::WHITE,
        );
        response
    }

    fn hover_frame(&mut self, id: &'static str, now: f64, hovered: bool) -> Option<usize> {
        if !hovered {
            if self.hover.is_some_and(|(active, _, _)| active == id) {
                self.hover = None;
            }
            return None;
        }
        let start = match self.hover {
            Some((active, start, last)) if active == id && now - last <= 0.3 => start,
            _ => now,
        };
        self.hover = Some((id, start, now));
        Some((REST + ((now - start).max(0.) * 12.).floor() as usize) % FRAMES)
    }

    /// Idle cards upload one still. Only the hovered card uploads/plays an atlas,
    /// with a separate single-entry cache so browsing cannot accumulate animations.
    /// The fixed built-in catalogue bounds the still cache to about 14 MiB.
    pub(super) fn tile(
        &mut self,
        ui: &mut egui::Ui,
        id: &'static str,
        width: f32,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(width, width * 9. / 16.),
            egui::Sense::click_and_drag(),
        );
        if !ui.is_rect_visible(rect) {
            return response;
        }
        if let Some(frame) = self.hover_frame(
            id,
            ui.input(|i| i.time),
            response.hovered()
                && ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(egui::Id::new("animate-library-previews")))
                    .unwrap_or(true),
        ) {
            if self
                .hover_texture
                .as_ref()
                .is_none_or(|(active, _)| *active != id)
            {
                let atlas = image::load_from_memory(bytes(id, false))
                    .expect("bundled preview")
                    .to_rgba8();
                self.hover_texture = Some((
                    id,
                    ui.ctx().load_texture(
                        format!("hover-preview-{id}"),
                        egui::ColorImage::from_rgba_unmultiplied(
                            [atlas.width() as usize, atlas.height() as usize],
                            atlas.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    ),
                ));
            }
            let x = (frame % 8) as f32 / 8.;
            let y = (frame / 8) as f32 / ROWS;
            ui.painter().image(
                self.hover_texture.as_ref().unwrap().1.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(x, y), egui::pos2(x + 1. / 8., y + 1. / ROWS)),
                egui::Color32::WHITE,
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(83));
            return response;
        }
        let texture = self.tiles.entry(id).or_insert_with(|| {
            let atlas = image::load_from_memory(bytes(id, false))
                .expect("bundled preview")
                .to_rgba8();
            let image = image::imageops::crop_imm(
                &atlas,
                (REST % 8) as u32 * 320,
                (REST / 8) as u32 * 180,
                320,
                180,
            )
            .to_image();
            ui.ctx().load_texture(
                format!("library-tile-{id}"),
                egui::ColorImage::from_rgba_unmultiplied([320, 180], image.as_raw()),
                egui::TextureOptions::LINEAR,
            )
        });
        ui.painter().image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
        response
    }
    pub fn card(&mut self, ui: &mut egui::Ui, id: &'static str) -> egui::Response {
        self.tile(ui, id, 160.0)
    }
    pub fn detail(&mut self, ui: &mut egui::Ui, id: &'static str) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.before, true, "Before");
            ui.selectable_value(&mut self.before, false, "After");
            if ui
                .button(if self.playing { "Pause" } else { "Play" })
                .clicked()
            {
                self.playing = !self.playing;
            }
            ui.weak("Rendered preview · 12 fps");
        });
        self.image(ui, id, self.before, ui.available_width().min(560.0));
        if ui
            .add(egui::Slider::new(&mut self.frame, 0..=FRAMES - 1).text("Frame"))
            .changed()
        {
            self.playing = false;
            self.elapsed = self.frame as f64 / 12.0;
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn material_library_matches_current_shader_and_defaults() {
        assert_eq!(
            include_str!("../assets/showcase/material-render-version.txt").trim(),
            veylvik_render::material_preview_revision(),
            "Regenerate showcase_previews --materials"
        );
        assert_eq!(
            include_str!("../assets/materials/render-version.txt").trim(),
            veylvik_render::material_preview_revision(),
            "Regenerate material_swatches and affected showcase_previews before rebuilding the app"
        );
    }
    #[test]
    fn hover_playback_is_exclusive_loops_and_resets_on_exit() {
        use super::{FRAMES, REST};
        let mut gallery = super::Gallery::default();
        assert_eq!(gallery.hover_frame("heat_haze", 0., true), Some(REST));
        assert_eq!(gallery.hover_frame("heat_haze", 0.25, true), Some(REST + 3));
        assert_eq!(gallery.hover_frame("clouds", 0.25, false), None);
        assert_eq!(gallery.hover_frame("heat_haze", 0.5, true), Some(REST + 6));
        assert_eq!(gallery.hover_frame("clouds", 0.5, true), Some(REST));
        assert_eq!(gallery.hover_frame("clouds", 0.6, false), None);
        assert_eq!(gallery.hover_frame("clouds", 1.0, true), Some(REST));
        let lap = FRAMES as f64 / 12.0;
        for tick in 1..=(lap / 0.25) as u32 {
            gallery.hover_frame("clouds", 1.0 + f64::from(tick) * 0.25, true);
        }
        assert_eq!(gallery.hover_frame("clouds", 1.0 + lap, true), Some(REST));
        assert_eq!(
            gallery.hover_frame("clouds", 1.0 + 2.0 * lap, true),
            Some(REST)
        );
    }

    #[test]
    fn browsing_many_effects_bounds_textures_and_skips_clipped_cards() {
        use super::*;
        let ctx = egui::Context::default();
        let mut gallery = Gallery::default();
        for entry in veylvik_document::presets::builtin::ALL {
            let _ = ctx.run_ui(
                egui::RawInput {
                    max_texture_side: Some(8192),
                    ..Default::default()
                },
                |ui| {
                    gallery.image(ui, entry.id, false, 160.);
                },
            );
            assert!(gallery.textures.contains_key(&(entry.id, false)));
            assert!(gallery.textures.len() <= 6);
            assert_eq!(gallery.textures.len(), gallery.recent.len());
        }
        assert_eq!(gallery.textures.len(), 6);
        assert!(!gallery.textures.contains_key(&("prismatic_glow", false)));
        let _ = ctx.run_ui(
            egui::RawInput {
                max_texture_side: Some(8192),
                ..Default::default()
            },
            |ui| {
                ui.set_clip_rect(egui::Rect::NOTHING);
                gallery.image(ui, "prismatic_glow", false, 160.);
            },
        );
        assert!(!gallery.textures.contains_key(&("prismatic_glow", false)));
    }

    #[test]
    fn bundled_loops_have_complete_matching_frame_grids() {
        for entry in veylvik_document::presets::builtin::ALL {
            for before in [false, true] {
                let image = image::load_from_memory(super::bytes(entry.id, before)).unwrap();
                assert_eq!(
                    (image.width(), image.height()),
                    (2560, 180 * super::ROWS as u32)
                );
            }
        }
    }
}
