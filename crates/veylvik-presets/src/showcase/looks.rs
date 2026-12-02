//! What each template says and how it looks: its own words, type, entrance and palette.
use super::design::{Backdrop, Backdrop::*, Design, Entrance::*, Font::*};

const WARM_ROOM: Backdrop = Studio {
    top: [0.018, 0.0108, 0.006],
    bottom: [0.0024, 0.0012, 0.0006],
    pool: [0.036, 0.02, 0.008],
};
const COLD_ROOM: Backdrop = Studio {
    top: [0.0072, 0.012, 0.021],
    bottom: [0.0006, 0.0012, 0.003],
    pool: [0.012, 0.024, 0.044],
};
const GREY_ROOM: Backdrop = Studio {
    top: [0.015, 0.015, 0.0162],
    bottom: [0.0018, 0.0018, 0.0024],
    pool: [0.024, 0.024, 0.026],
};
const DARK_ROOM: Backdrop = Studio {
    top: [0.0036, 0.0036, 0.0048],
    bottom: [0.0003, 0.0003, 0.0006],
    pool: [0.008, 0.008, 0.01],
};
const VIOLET_ROOM: Backdrop = Studio {
    top: [0.0108, 0.0048, 0.018],
    bottom: [0.0012, 0.0006, 0.003],
    pool: [0.024, 0.008, 0.04],
};
/// A lighter wall, as for a product shot: dark materials read against it.
const SHOWROOM: Backdrop = Studio {
    top: [0.07, 0.066, 0.06],
    bottom: [0.012, 0.011, 0.01],
    pool: [0.09, 0.085, 0.075],
};
const COOL_LIGHTS: Backdrop = Bokeh {
    base: [0.006, 0.012, 0.025],
    lights: [[0.25, 0.4, 0.6], [0.5, 0.55, 0.65], [0.15, 0.3, 0.55]],
};
const SEA: Backdrop = Studio {
    top: [0.0024, 0.024, 0.03],
    bottom: [0.0, 0.0024, 0.0048],
    pool: [0.0, 0.032, 0.036],
};
const PAPER: Backdrop = Paper {
    tone: [0.62, 0.55, 0.43],
};
const WARM_LIGHTS: Backdrop = Bokeh {
    base: [0.02, 0.01, 0.006],
    lights: [[0.5, 0.25, 0.08], [0.35, 0.12, 0.05], [0.6, 0.42, 0.2]],
};
const CITY_LIGHTS: Backdrop = Bokeh {
    base: [0.008, 0.006, 0.02],
    lights: [[0.45, 0.04, 0.3], [0.02, 0.3, 0.45], [0.25, 0.08, 0.45]],
};
const PASTEL_LIGHTS: Backdrop = Bokeh {
    base: [0.03, 0.02, 0.035],
    lights: [[0.5, 0.25, 0.35], [0.3, 0.3, 0.55], [0.55, 0.45, 0.3]],
};
const SCREEN_GREEN: Backdrop = Lines {
    base: [0.003, 0.02, 0.012],
    line: [0.004, 0.025, 0.014],
};
const SCREEN_CYAN: Backdrop = Lines {
    base: [0.002, 0.016, 0.026],
    line: [0.004, 0.03, 0.045],
};
const SCREEN_RED: Backdrop = Lines {
    base: [0.02, 0.003, 0.004],
    line: [0.04, 0.004, 0.006],
};
const DAWN: Backdrop = Horizon {
    sky: [0.008, 0.014, 0.04],
    low: [0.12, 0.05, 0.03],
    glow: [0.6, 0.25, 0.08],
};
const NIGHT_SKY: Backdrop = Horizon {
    sky: [0.0, 0.002, 0.008],
    low: [0.01, 0.02, 0.05],
    glow: [0.05, 0.08, 0.16],
};
const DESERT: Backdrop = Horizon {
    sky: [0.12, 0.09, 0.07],
    low: [0.5, 0.28, 0.12],
    glow: [0.7, 0.4, 0.15],
};

const WHITE: [[f32; 3]; 2] = [[1.0, 1.0, 1.0], [0.7, 0.72, 0.78]];
const WARM_WHITE: [[f32; 3]; 2] = [[1.0, 0.93, 0.82], [0.72, 0.6, 0.48]];
const GOLD_INK: [[f32; 3]; 2] = [[1.0, 0.78, 0.4], [0.45, 0.25, 0.06]];
const COOL: [f32; 3] = [0.55, 0.65, 0.8];
const WARM: [f32; 3] = [0.8, 0.6, 0.38];
const SILVER: [f32; 3] = [0.68, 0.68, 0.7];

pub(super) fn design(id: &str) -> Design {
    let d = Design::new;
    let [top, foot] = WHITE;
    match id {
        // Light
        "soft_bloom" => d("AFTERGLOW", "A NIGHT TO REMEMBER", Light, Focus)
            .ink([1.6, 1.3, 0.95], [0.9, 0.55, 0.32])
            .accent(WARM)
            .on(WARM_LIGHTS),
        "anamorphic_streaks" => d("HYPERION", "IN CINEMAS THIS WINTER", Heavy, Wipe)
            .ink([1.5, 1.7, 2.1], [0.35, 0.5, 0.9])
            .accent(COOL)
            .on(COLD_ROOM),
        "dream_focus" => d("Daydream", "A SHORT FILM", SerifItalic, Focus)
            .ink([1.0, 0.86, 0.9], [0.7, 0.55, 0.72])
            .accent([0.75, 0.6, 0.7])
            .on(PASTEL_LIGHTS),
        "light_sweep" => d("MERIDIAN", "ESTABLISHED 2026", Serif, Rise)
            .ink([0.95, 0.96, 1.0], [0.5, 0.55, 0.62])
            .accent(SILVER)
            .on(COLD_ROOM),
        "soft_vignette" => d("The Quiet Hours", "CHAPTER ONE", Serif, Focus)
            .ink([0.95, 0.88, 0.76], [0.66, 0.55, 0.42])
            .accent(WARM)
            .on(WARM_ROOM),
        "spotlight" => d("ON STAGE", "LIVE TONIGHT", Heavy, Swing)
            .ink(WARM_WHITE[0], WARM_WHITE[1])
            .accent(WARM)
            .on(DARK_ROOM),
        "prismatic_glow" => d("SPECTRUM", "LIGHT IN EVERY COLOUR", Light, Unfold)
            .ink([1.0, 1.0, 1.0], [0.75, 0.7, 0.95])
            .accent([0.7, 0.6, 0.9])
            .on(VIOLET_ROOM),
        "neon_outline" => d("NEON NIGHTS", "OPEN TILL DAWN", Condensed, Type)
            .ink([0.3, 1.6, 2.0], [0.1, 0.8, 1.4])
            .accent([0.8, 0.2, 0.6])
            .on(CITY_LIGHTS),
        "lens_flare" => d("SOLSTICE", "THE LONGEST DAY", Heavy, Rise)
            .ink([1.2, 1.0, 0.8], [0.7, 0.42, 0.25])
            .accent(WARM)
            .on(DAWN),
        "spiral_galaxy" => d(
            "ANDROMEDA",
            "TWO AND A HALF MILLION LIGHT YEARS",
            Light,
            Focus,
        )
        .ink([0.85, 0.9, 1.05], [0.5, 0.58, 0.8])
        .accent(COOL)
        .on(Void),
        "distant_sun" => d("FIRST LIGHT", "A NEW DAY BEGINS", Light, Rise)
            .ink([1.0, 0.9, 0.78], [0.7, 0.55, 0.45])
            .accent(WARM)
            .on(NIGHT_SKY)
            .at(480.0, 300.0),
        "deep_sky" => d("BEYOND", "AN EXPEDITION INTO THE DARK", Light, Unfold)
            .ink([0.9, 0.93, 1.0], [0.55, 0.6, 0.75])
            .accent(COOL)
            .on(Void),
        "halation" => d("Golden Hour", "SHOT ON FILM", Serif, Rise)
            .ink([1.3, 1.0, 0.7], [0.85, 0.52, 0.3])
            .accent(WARM)
            .on(WARM_LIGHTS),
        "chromatic_fringe" => d("DISTORTION", "SIGNAL / NOISE", Heavy, Scatter)
            .ink(top, foot)
            .accent(SILVER)
            .on(GREY_ROOM)
            .size(1.1),
        // Surface
        "edge_engrave" => d("ARCHIVE", "VOLUME THREE", Serif, Rise)
            .ink([0.75, 0.72, 0.66], [0.4, 0.37, 0.33])
            .accent(WARM)
            .on(GREY_ROOM),
        "duotone_print" => d("MANIFESTO", "ISSUE NO. 7", Condensed, Drop)
            .ink([0.03, 0.025, 0.02], [0.01, 0.01, 0.01])
            .accent([0.12, 0.08, 0.05])
            .on(PAPER),
        "silver_relief" => d("STERLING", "SINCE 1924", Serif, Focus)
            .ink([0.95, 0.96, 1.0], [0.45, 0.47, 0.52])
            .accent(SILVER)
            .on(GREY_ROOM),
        "ink_bleed" => d("LETTERS", "A STORY IN INK", Serif, Rise)
            .ink([1.0, 0.92, 0.8], [0.75, 0.62, 0.48])
            .accent(WARM)
            .on(WARM_ROOM),
        "film_grain" => d("NOIR", "A CITY OF SHADOWS", Condensed, Focus)
            .ink([0.85, 0.85, 0.85], [0.35, 0.35, 0.35])
            .accent(SILVER)
            .on(GREY_ROOM),
        "scanlines" => d("BROADCAST", "CHANNEL 9  LIVE", Condensed, Type)
            .ink([0.5, 1.4, 0.8], [0.2, 0.7, 0.4])
            .accent([0.3, 0.8, 0.5])
            .on(SCREEN_GREEN),
        "hologram" => d("PROJECTION", "INCOMING TRANSMISSION", Light, Unfold)
            .ink([0.4, 1.3, 1.6], [0.15, 0.55, 0.9])
            .accent([0.3, 0.8, 1.0])
            .on(SCREEN_CYAN),
        "weathered_bronze" => d("MONUMENT", "CAST IN BRONZE", Serif, Rise)
            .accent(WARM)
            .on(WARM_ROOM),
        "brushed_light_sweep" => d("PRECISION", "ENGINEERED TO LAST", Heavy, Wipe)
            .accent(SILVER)
            .on(GREY_ROOM),
        "sky_lit_gold" => d("AURUM", "THE GOLD STANDARD", Serif, Focus)
            .accent(WARM)
            .on(WARM_ROOM),
        "chrome_shine_sweep" => d("CHROME", "FULL THROTTLE", Heavy, Drop)
            .accent(SILVER)
            .on(COLD_ROOM),
        "glint_reveal" => d("PRESTIGE", "AN EVENING OF HONOURS", Serif, Focus)
            .accent(WARM)
            .on(DARK_ROOM),
        "heat_to_embers" => d("FORGED", "IN FIRE", Heavy, Rise)
            .accent([0.9, 0.4, 0.15])
            .on(WARM_ROOM),
        "rust_spreading" => d("ABANDONED", "NOTHING LASTS FOREVER", Condensed, Rise)
            .accent([0.6, 0.35, 0.2])
            .on(SHOWROOM),
        "paper_burn" => d("Last Letter", "BURN AFTER READING", SerifItalic, Rise)
            .accent(WARM)
            .on(DARK_ROOM),
        "wet_to_dry" => d("AFTER THE RAIN", "", Heavy, Focus)
            .accent(COOL)
            .on(COLD_ROOM),
        "chipping_paint" => d("WORKSHOP", "HAND PAINTED SIGNS", Condensed, Swing)
            .accent(WARM)
            .on(SHOWROOM),
        // Distortion
        "frosted_glass" => d("WINTER", "COLLECTION 2026", Light, Focus)
            .ink([0.9, 0.97, 1.05], [0.55, 0.68, 0.82])
            .accent(COOL)
            .on(COLD_ROOM),
        "heat_haze" => d("MIRAGE", "THE DESERT ROAD", Condensed, Rise)
            .ink([1.0, 0.92, 0.8], [0.75, 0.55, 0.38])
            .accent([0.95, 0.75, 0.5])
            .on(DESERT)
            .at(480.0, 270.0),
        "underwater" => d("THE DEEP", "BELOW THE SURFACE", Light, Glide(60.0))
            .ink([0.6, 1.0, 1.0], [0.2, 0.55, 0.6])
            .accent([0.3, 0.75, 0.8])
            .on(SEA),
        "gravitational_lens" => d("EVENT HORIZON", "WHERE LIGHT BENDS", Light, Focus)
            .ink([0.95, 0.9, 1.05], [0.55, 0.55, 0.75])
            .accent(COOL)
            .on(COOL_LIGHTS),
        "glitch_slices" => d("SYSTEM ERROR", "REBOOTING", Mono, Type)
            .ink([1.0, 0.25, 0.25], [0.6, 0.08, 0.1])
            .accent([0.9, 0.3, 0.3])
            .on(SCREEN_RED),
        "liquid_shimmer" => d("MELT", "SUMMER SORBET", Heavy, Drop)
            .accent([0.9, 0.5, 0.7])
            .on(PASTEL_LIGHTS),
        // Motion
        "chromatic_echo" => d("MOMENTUM", "KEEP MOVING", Heavy, Glide(140.0))
            .ink(top, foot)
            .accent(SILVER)
            .on(DARK_ROOM),
        "radial_echo" => d("IMPACT", "HIT HARD", Heavy, Glide(120.0))
            .ink([1.0, 0.85, 0.6], [0.8, 0.35, 0.15])
            .accent(WARM)
            .on(WARM_ROOM),
        "orbit_echo" => d("ORBIT", "AROUND AND AROUND", Light, Glide(140.0))
            .ink([0.8, 0.9, 1.1], [0.45, 0.55, 0.85])
            .accent(COOL)
            .on(VIOLET_ROOM),
        "shutter_motion" => d("VELOCITY", "ZERO TO ONE HUNDRED", Heavy, Focus)
            .still()
            .ink(top, foot)
            .accent(SILVER)
            .on(DARK_ROOM)
            .size(0.75),
        "smooth_slow_motion" => d("SLOW DOWN", "", Heavy, Focus)
            .pace(2.0)
            .ink([0.9, 0.95, 1.05], [0.5, 0.58, 0.75])
            .accent(COOL)
            .on(COLD_ROOM)
            .size(0.75),
        "switch_off" => d("THAT'S ALL", "SEE YOU NEXT TIME", Serif, Rise)
            .ink(WARM_WHITE[0], WARM_WHITE[1])
            .accent(WARM)
            .on(WARM_ROOM),
        "dissolve_to_dust" => d("MEMORIES", "NOTHING STAYS THE SAME", Serif, Focus)
            .ink([1.0, 0.9, 0.75], [0.7, 0.55, 0.4])
            .accent(WARM)
            .on(WARM_ROOM),
        // Materials
        "gold_text" => d("GOLDEN", "AWARDS 2026", Serif, Focus)
            .accent(WARM)
            .on(WARM_ROOM),
        "silver_text" => d("SILVER", "TWENTY FIVE YEARS", Serif, Rise)
            .accent(SILVER)
            .on(GREY_ROOM),
        "aluminium_text" => d("ALLOY", "LIGHTWEIGHT AND STRONG", Heavy, Wipe)
            .accent(SILVER)
            .on(COLD_ROOM),
        "bronze_text" => d("HERITAGE", "SINCE 1890", Serif, Rise)
            .accent(WARM)
            .on(WARM_ROOM),
        "phosphor_text" => d("AFTER DARK", "THE LATE SHOW", Condensed, Type)
            .accent([0.4, 0.9, 0.6])
            .on(SCREEN_GREEN),
        "wood_text" => d("TIMBER", "HANDCRAFTED", Serif, Rise)
            .accent(WARM)
            .on(SHOWROOM),
        "oak_light" => d("OAKWOOD", "FURNITURE STUDIO", Heavy, Focus)
            .accent(WARM)
            .on(SHOWROOM),
        "oak_dark" => d("CABIN", "NORTHERN RETREAT", Heavy, Drop)
            .accent(WARM)
            .on(SHOWROOM),
        "marble" => d("ATELIER", "MILANO", Serif, Focus)
            .accent(SILVER)
            .on(SHOWROOM),
        "brick_light" => d("WAREHOUSE", "ESTABLISHED 1902", Condensed, Rise)
            .accent(WARM)
            .on(SHOWROOM),
        "brick_red" => d("RED BRICK", "BREWING COMPANY", Condensed, Drop)
            .accent(WARM)
            .on(SHOWROOM),
        "concrete" => d("BRUTAL", "ARCHITECTURE WEEK", Heavy, Rise)
            .accent(SILVER)
            .on(SHOWROOM),
        "paper_clean" => d("NOTEBOOK", "IDEAS START HERE", Heavy, Type)
            .accent(SILVER)
            .on(SHOWROOM),
        "paper_aged" => d("CHRONICLE", "FROM THE ARCHIVES", Serif, Rise)
            .accent(WARM)
            .on(SHOWROOM),
        "leather_red" => d("ROUGE", "MAISON DE CUIR", Serif, Focus)
            .accent([0.8, 0.4, 0.35])
            .on(SHOWROOM),
        "leather_brown" => d("SADDLE", "LEATHER GOODS", Serif, Rise)
            .accent(WARM)
            .on(SHOWROOM),
        "leather_tan" => d("WANDER", "TRAVEL JOURNAL", Heavy, Slide)
            .accent(WARM)
            .on(SHOWROOM),
        "leather_dark" => d("VINTAGE", "BOUND BY HAND", Serif, Rise)
            .accent(WARM)
            .on(SHOWROOM),
        "leather_black" => d("OBSIDIAN", "LIMITED EDITION", Heavy, Focus)
            .accent(SILVER)
            .on(SHOWROOM),
        "condensation" => d("CHILLED", "SERVED ICE COLD", Heavy, Drop)
            .accent(COOL)
            .on(COLD_ROOM),
        "wet_drips" => d("WET PAINT", "DO NOT TOUCH", Heavy, Drop)
            .accent(SILVER)
            .on(GREY_ROOM),
        "water_drips" => d("FRESH", "PURE SPRING WATER", Heavy, Rise)
            .accent(COOL)
            .on(COOL_LIGHTS),
        "surface_reflection" => d("REFLECT", "MIRROR FINISH", Heavy, Focus)
            .accent(WARM)
            .on(WARM_ROOM),
        "clear_glass" => d("CLARITY", "SEE IT CLEARLY", Heavy, Focus)
            .accent(COOL)
            .on(COOL_LIGHTS),
        "frosted_glass_material" => d("FROST", "NORDIC DESIGN", Heavy, Rise)
            .accent(COOL)
            .on(COOL_LIGHTS),
        "sun_glints" => d("RADIANT", "SUMMER EDITION", Serif, Focus)
            .accent(WARM)
            .on(SHOWROOM),
        "metal_patina" => d("RELIC", "TIME TELLS", Serif, Rise)
            .accent([0.4, 0.7, 0.6])
            .on(SHOWROOM),
        // Art-directed scenes
        "metallic_shine" => d("LEGACY", "A DYNASTY RISES", Serif, Focus)
            .ink(GOLD_INK[0], GOLD_INK[1])
            .accent(WARM)
            .on(WARM_ROOM),
        "embers" => d("INFERNO", "", Serif, Rise)
            .accent([0.95, 0.5, 0.2])
            .on(WARM_ROOM),
        "fireflies" => d("TOXIC", "HANDLE WITH CARE", Heavy, Drop)
            .accent([0.5, 0.85, 0.3])
            .on(DARK_ROOM),
        "dust_motes" => d("ERODED", "THE DESERT REMEMBERS", Heavy, Rise)
            .accent([0.9, 0.65, 0.35])
            .on(WARM_ROOM),
        "snowfall" => d("WHITEOUT", "A WINTER TALE", Heavy, Focus)
            .accent([0.7, 0.85, 1.0])
            .on(COLD_ROOM),
        "starfield" => d("SUPERNOVA", "A STAR IS BORN", Light, Unfold)
            .ink([1.1, 1.3, 1.8], [0.6, 0.7, 1.1])
            .accent([0.7, 0.6, 1.0])
            .on(Void),
        // Atmosphere: the title sits in the landscape and the air moves over it.
        "light_smoke" => d("SILENCE", "THE CALM BEFORE", Light, Focus)
            .ink(WHITE[0], WHITE[1])
            .accent(SILVER)
            .at(190.0, 468.0)
            .size(0.42),
        "dense_smoke" => d("WILDFIRE", "NO WAY OUT", Heavy, Rise)
            .ink([1.0, 0.7, 0.45], [0.6, 0.3, 0.15])
            .accent(WARM)
            .at(190.0, 468.0)
            .size(0.42),
        "fog_layer" => d("THE HOLLOW", "A GHOST STORY", Serif, Focus)
            .ink([0.75, 0.82, 0.85], [0.4, 0.46, 0.5])
            .accent(SILVER),
        "drifting_fog" => d("MISTWOOD", "ENTER IF YOU DARE", Serif, Rise)
            .ink([0.75, 0.82, 0.85], [0.4, 0.46, 0.5])
            .accent(SILVER),
        "clouds" => d("SKYWARD", "ABOVE IT ALL", Heavy, Rise)
            .ink(WHITE[0], WHITE[1])
            .accent(COOL)
            .at(480.0, 462.0)
            .size(0.6),
        _ => d("YOUR TITLE", "YOUR LINE HERE", Heavy, Rise),
    }
}
