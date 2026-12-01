//! Portable typography; fonts are bundled identities or bounded embedded bytes.
use crate::{Result, fail};
use base64::Engine;
use serde::{Deserialize, Serialize};
pub const MAX_FONT_BYTES: usize = 8 * 1024 * 1024;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum TextFont {
    Sans {},
    Italic {},
    BoldItalic {},
    #[default]
    // Unit variants keep builtin references small and portable.
    Display,
    Mono {},
    /// Inter Black: a heavy, clean sans for headlines.
    Heavy {},
    /// Inter Light: a thin, quiet sans.
    Light {},
    /// Inter SemiBold: a sturdy sans for small, spaced-out lines.
    Medium {},
    /// Bebas Neue: tall condensed capitals.
    Condensed {},
    /// DM Serif Display: a high-contrast serif for titles.
    Serif {},
    /// DM Serif Display Italic.
    SerifItalic {},
    Embedded {
        name: String,
        index: u32,
        data: String,
    },
    /// A font installed on the computer, named by its family and style (as fontconfig
    /// lists them): the project stays small, and renders only where that font is installed.
    Installed {
        family: String,
        style: String,
    },
}
impl TextFont {
    /// The fonts that come with Veylvik, family by family.
    pub fn bundled() -> [TextFont; 11] {
        [
            Self::Sans {},
            Self::Display,
            Self::Italic {},
            Self::BoldItalic {},
            Self::Mono {},
            Self::Light {},
            Self::Medium {},
            Self::Heavy {},
            Self::Condensed {},
            Self::Serif {},
            Self::SerifItalic {},
        ]
    }
    pub fn label(&self) -> &str {
        match self {
            Self::Sans {} => "Liberation Sans · Regular",
            Self::Italic {} => "Liberation Sans · Italic",
            Self::BoldItalic {} => "Liberation Sans · Bold Italic",
            Self::Display => "Liberation Sans · Bold",
            Self::Mono {} => "Hack · Regular",
            Self::Heavy {} => "Inter · Black",
            Self::Light {} => "Inter · Light",
            Self::Medium {} => "Inter · SemiBold",
            Self::Condensed {} => "Bebas Neue · Regular",
            Self::Serif {} => "DM Serif Display · Regular",
            Self::SerifItalic {} => "DM Serif Display · Italic",
            Self::Embedded { name, .. } => name,
            Self::Installed { family, .. } => family,
        }
    }
    pub fn embedded(name: String, index: u32, bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_FONT_BYTES {
            return fail("Font must contain 1..8 MiB");
        }
        let font = Self::Embedded {
            name,
            index,
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        };
        font.validate()?;
        Ok(font)
    }
    pub fn bytes(&self) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Embedded { data, .. } => {
                if data.len() > MAX_FONT_BYTES.div_ceil(3) * 4 {
                    return fail("Embedded font exceeds 8 MiB");
                }
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|_| crate::Error("Invalid embedded font encoding".into()))?;
                if bytes.is_empty() || bytes.len() > MAX_FONT_BYTES {
                    return fail("Font must contain 1..8 MiB");
                }
                Ok(Some(bytes))
            }
            _ => Ok(None),
        }
    }
    pub fn validate(&self) -> Result<()> {
        if let Self::Installed { family, style } = self {
            for (what, text) in [("family", family), ("style", style)] {
                if text.trim().is_empty()
                    || text.len() > 200
                    || text
                        .chars()
                        .any(|c| c.is_control() || matches!(c, ':' | '=' | '\\'))
                {
                    return fail(format!(
                        "An installed font's {what} must be 1..200 bytes of plain text"
                    ));
                }
            }
        }
        if let Self::Embedded { name, index, .. } = self {
            if name.is_empty() || name.len() > 256 {
                return fail("Font name must contain 1..256 bytes");
            }
            let bytes = self.bytes()?.unwrap();
            ttf_parser::Face::parse(&bytes, *index)
                .map_err(|_| crate::Error("Invalid font or font collection face index".into()))?;
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    #[default]
    Center,
    Right,
}
choices!(TextAlignment {
    Left,
    Center,
    Right
});
pub fn validate(content: &str, font: &TextFont, language: &str) -> Result<()> {
    if content
        .as_bytes()
        .iter()
        .enumerate()
        .any(|(i, b)| *b == b'\r' && content.as_bytes().get(i + 1) != Some(&b'\n'))
        || content.len() > 4096
        || content.split('\n').count() > 64
        || content.chars().any(|c| {
            (c.is_control() && c != '\n' && c != '\r')
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return fail(
            "Text supports up to 4096 UTF-8 bytes and 64 lines; control characters are not supported",
        );
    }
    if language.len() > 64
        || !language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return fail("Language must be an optional BCP-47 language tag");
    }
    font.validate()
}
pub fn font_schema() -> serde_json::Value {
    serde_json::json!({"oneOf":[
        {"type":"object","properties":{"source":{"enum":["sans","display","mono","italic","bold_italic","heavy","light","medium","condensed","serif","serif_italic"]}},"required":["source"],"additionalProperties":false},
        {"type":"object","properties":{"source":{"const":"embedded"},"name":{"type":"string","minLength":1,"maxLength":256},"index":{"type":"integer","minimum":0,"maximum":u32::MAX},"data":{"type":"string","maxLength":MAX_FONT_BYTES.div_ceil(3)*4}},"required":["source","name","index","data"],"additionalProperties":false}
    ]})
}

pub fn zero() -> crate::Scalar {
    0.0.into()
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vertical {
    #[default]
    Top,
    /// `center` is accepted too, matching horizontal `alignment`.
    #[serde(alias = "center")]
    Middle,
    Bottom,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextMotion {
    #[default]
    None,
    Typewriter,
    Rise,
    Scale,
    Spin,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextUnit {
    #[default]
    Character,
    Word,
    Line,
    Whole,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Typography {
    pub spans: Vec<TextSpan>,
    pub vertical: Vertical,
    pub auto_fit: bool,
    /// None preserves the historical baseline pivot. Normalized ink/box anchor otherwise.
    pub anchor: Option<[f32; 2]>,
    pub linked_scale: bool,
    pub motion: TextMotion,
    pub unit: TextUnit,
    pub start: f32,
    pub duration: f32,
    pub stagger: f32,
    /// None means hold indefinitely; otherwise start the exit at this time.
    pub exit: Option<f32>,
    pub ease: bool,
    /// A number the words show: every `{n}` in the text is replaced by this value at
    /// the frame's time, so a label can count with what it measures.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<crate::Scalar>,
    /// Digits after the decimal point of that number (0 to 6).
    #[serde(skip_serializing_if = "is_zero")]
    pub decimals: u8,
    /// Each piece (`unit`) entering from these values to rest over `duration`, one after
    /// another by `stagger` and in `order`; it takes the place of `motion`. Not written
    /// when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letters: Option<LetterMove>,
}
/// How pieces of a text enter (and, with an exit, leave): each starts at these values and
/// eases to the text as it is set.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LetterMove {
    /// Opacity a piece starts at (0 to 1).
    pub opacity: f32,
    /// How far from its place a piece starts, in pixels (x right, y down).
    pub offset: [f32; 2],
    /// Size a piece starts at, about its middle (1 = as set; 0 = from nothing).
    pub scale: f32,
    /// Turn a piece starts at, about its middle, in degrees.
    pub rotation: f32,
    /// How blurred a piece starts, in pixels (0 to 256): it comes into focus as it arrives.
    pub blur: f32,
    /// Which pieces go first.
    pub order: LetterOrder,
    /// For a random order: which one.
    pub seed: u32,
    /// How a piece moves between the two.
    pub ease: LetterEase,
}
impl Default for LetterMove {
    /// A fade up from below, the common title entrance.
    fn default() -> Self {
        Self {
            opacity: 0.0,
            offset: [0.0, 40.0],
            scale: 1.0,
            rotation: 0.0,
            blur: 0.0,
            order: LetterOrder::Forward,
            seed: 0,
            ease: LetterEase::Out,
        }
    }
}
/// The most a letter animation blurs a piece, in pixels.
pub const MAX_LETTER_BLUR: f32 = 256.0;
/// A piece of a text at one moment of its letter animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LetterLook {
    pub opacity: f32,
    pub offset: [f32; 2],
    pub scale: f32,
    /// Degrees.
    pub rotation: f32,
    /// Pixels.
    pub blur: f32,
}
/// The order pieces of a text go in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetterOrder {
    #[default]
    Forward,
    Backward,
    /// From the middle out to both ends.
    Middle,
    /// From both ends in to the middle.
    Edges,
    Random,
}
choices!(LetterOrder {
    Forward,
    Backward,
    Middle,
    Edges,
    Random
});
/// How a piece moves from where it starts to rest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetterEase {
    Linear,
    /// Fast, then settling.
    #[default]
    Out,
    /// Slow at both ends.
    InOut,
    /// Overshooting a little before it settles.
    Back,
}
choices!(LetterEase {
    Linear,
    Out,
    InOut,
    Back
});
impl LetterOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "First to last",
            Self::Backward => "Last to first",
            Self::Middle => "Middle out",
            Self::Edges => "Ends in",
            Self::Random => "Random",
        }
    }
    /// When piece `index` of `count` goes, counted in pieces (`seed` for Random).
    pub fn rank(self, index: usize, count: usize, seed: u32) -> f64 {
        let last = count.saturating_sub(1) as f64;
        let i = index as f64;
        match self {
            Self::Forward => i,
            Self::Backward => last - i,
            Self::Middle => (i - last * 0.5).abs(),
            Self::Edges => last * 0.5 - (i - last * 0.5).abs(),
            Self::Random => {
                // A shuffle: each piece's place in the order of its hash.
                let hash = |n: usize| {
                    let mut v = (n as u32) ^ seed.wrapping_mul(0x9e37_79b9);
                    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
                    v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
                    v ^ (v >> 16)
                };
                let mine = (hash(index), index);
                (0..count).filter(|&n| (hash(n), n) < mine).count() as f64
            }
        }
    }
}
impl LetterEase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Even",
            Self::Out => "Settle",
            Self::InOut => "Smooth",
            Self::Back => "Overshoot",
        }
    }
    /// The share of the way at `p` (0 to 1) of the time.
    pub fn at(self, p: f32) -> f32 {
        let p = p.clamp(0.0, 1.0);
        match self {
            Self::Linear => p,
            Self::Out => 1.0 - (1.0 - p).powi(3),
            Self::InOut => p * p * (3.0 - 2.0 * p),
            Self::Back => {
                let (c1, q) = (1.70158, p - 1.0);
                1.0 + (c1 + 1.0) * q * q * q + c1 * q * q
            }
        }
    }
}
impl LetterMove {
    pub fn validate(&self) -> Result<()> {
        let finite = [
            self.opacity,
            self.scale,
            self.rotation,
            self.blur,
            self.offset[0],
            self.offset[1],
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite
            || !(0.0..=1.0).contains(&self.opacity)
            || !(0.0..=100.0).contains(&self.scale)
            || self.rotation.abs() > 36000.0
            || self.offset.iter().any(|v| v.abs() > 100_000.0)
            || !(0.0..=MAX_LETTER_BLUR).contains(&self.blur)
        {
            return fail(
                "Letter animation needs opacity 0..1, scale 0..100, a turn within 36000 degrees, an offset within 100000 pixels and a blur of 0..256 pixels",
            );
        }
        Ok(())
    }
    /// A piece's look at share `p` of its way (0 = where it starts, 1 = at rest).
    pub fn at(&self, p: f32) -> LetterLook {
        let k = self.ease.at(p);
        let lerp = |from: f32, to: f32| from + (to - from) * k;
        LetterLook {
            opacity: lerp(self.opacity, 1.0).clamp(0.0, 1.0),
            offset: [lerp(self.offset[0], 0.0), lerp(self.offset[1], 0.0)],
            scale: lerp(self.scale, 1.0),
            rotation: lerp(self.rotation, 0.0),
            // An overshoot does not blur past sharp.
            blur: lerp(self.blur, 0.0).clamp(0.0, self.blur),
        }
    }
}
fn is_zero(value: &u8) -> bool {
    *value == 0
}
impl Typography {
    /// `content` with every `{n}` replaced by the number at `time`.
    pub fn counted(&self, content: &str, time: crate::Time) -> Result<String> {
        match &self.number {
            Some(number) if content.contains("{n}") => {
                let digits = usize::from(self.decimals.min(6));
                Ok(content.replace("{n}", &format!("{:.digits$}", number.at(time)?)))
            }
            _ => Ok(content.to_owned()),
        }
    }
}
impl Default for Typography {
    fn default() -> Self {
        Self {
            spans: vec![],
            vertical: Vertical::Top,
            auto_fit: false,
            anchor: None,
            linked_scale: false,
            motion: TextMotion::None,
            unit: TextUnit::Character,
            start: 0.0,
            duration: 0.5,
            stagger: 0.04,
            exit: None,
            ease: true,
            number: None,
            decimals: 0,
            letters: None,
        }
    }
}
impl Typography {
    pub fn validate(&self) -> Result<()> {
        if self.spans.len() > 32 {
            return fail("At most 32 character style ranges are supported");
        }
        let mut previous = 0;
        for span in &self.spans {
            if span.start >= span.end
                || span.start < previous
                || span.end > 4096
                || !span.scale.is_finite()
                || !(0.1..=8.0).contains(&span.scale)
            {
                return fail("Invalid or overlapping character styles");
            }
            if let Some(font) = &span.font {
                font.validate()?;
            }
            previous = span.end;
        }
        if self
            .anchor
            .is_some_and(|a| a.iter().any(|v| !v.is_finite() || !(0.0..=1.0).contains(v)))
            || !self.start.is_finite()
            || self.start.abs() > 86400.0
            || !self.duration.is_finite()
            || !(0.001..=3600.0).contains(&self.duration)
            || !self.stagger.is_finite()
            || !(0.0..=60.0).contains(&self.stagger)
            || self
                .exit
                .is_some_and(|v| !v.is_finite() || v < self.start || v > 86400.0)
        {
            return fail("Invalid text anchor or animation timing");
        }
        if let Some(letters) = &self.letters {
            letters.validate()?;
        }
        Ok(())
    }
    /// Whether the text's pieces move: it is drawn anew as time passes.
    pub fn moves(&self) -> bool {
        self.motion != TextMotion::None || self.letters.is_some()
    }
    /// The same text at rest: no piece moving (to measure or edit it as it is set).
    pub fn at_rest(&mut self) {
        self.motion = TextMotion::None;
        self.letters = None;
    }
    /// How far along its way piece `rank` (in the order it goes) is at `seconds`, 0 to 1,
    /// eased: by the letter animation's own ease when there is one.
    pub fn eased_progress(&self, seconds: f64, rank: f64) -> f32 {
        if !self.moves() {
            return 1.0;
        }
        let delay = rank * self.stagger as f64;
        let entrance =
            ((seconds - self.start as f64 - delay) / self.duration as f64).clamp(0.0, 1.0) as f32;
        let exit = self.exit.map_or(1.0, |at| {
            1.0 - ((seconds - at as f64 - delay) / self.duration as f64).clamp(0.0, 1.0) as f32
        });
        let p = entrance.min(exit);
        match &self.letters {
            // The letter animation eases in `LetterMove::at`.
            Some(_) => p,
            None if self.ease => p * p * (3.0 - 2.0 * p),
            None => p,
        }
    }
    pub fn progress(&self, seconds: f64, unit: usize) -> f32 {
        self.eased_progress(seconds, unit as f64)
    }
}
pub fn typography_schema() -> serde_json::Value {
    serde_json::json!({"type":"object","additionalProperties":false,"properties":{
        "spans":{"type":"array","maxItems":32,"items":{"type":"object","additionalProperties":false,"properties":{"start":{"type":"integer","minimum":0},"end":{"type":"integer","minimum":1,"maximum":4096},"scale":{"type":"number","minimum":0.1,"maximum":8},"font":{"anyOf":[{"type":"null"},font_schema()]}},"required":["start","end","scale","font"]}},
        "vertical":{"enum":["top","middle","center","bottom"],"description":"center is an alias for middle"},"auto_fit":{"type":"boolean"},"linked_scale":{"type":"boolean"},
        "anchor":{"anyOf":[{"type":"null"},{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":0,"maximum":1}}]},
        "motion":{"enum":["none","typewriter","rise","scale","spin"]},"unit":{"enum":["character","word","line","whole"]},
        "start":{"type":"number","minimum":-86400,"maximum":86400},"duration":{"type":"number","minimum":0.001,"maximum":3600},"stagger":{"type":"number","minimum":0,"maximum":60},"exit":{"anyOf":[{"type":"null"},{"type":"number","minimum":-86400,"maximum":86400}]},"ease":{"type":"boolean"},
        "letters":{"anyOf":[{"type":"null"},{"type":"object","additionalProperties":false,"properties":{
            "opacity":{"type":"number","minimum":0,"maximum":1},
            "offset":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":-100000,"maximum":100000}},
            "scale":{"type":"number","minimum":0,"maximum":100},
            "rotation":{"type":"number","minimum":-36000,"maximum":36000},
            "blur":{"type":"number","minimum":0,"maximum":256},
            "order":{"enum":LetterOrder::ALL},
            "seed":{"type":"integer","minimum":0,"maximum":4294967295u32},
            "ease":{"enum":LetterEase::ALL}}}]}
    }})
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSpan {
    /// UTF-8 byte boundaries in content. Later spans are not allowed to overlap.
    pub start: usize,
    pub end: usize,
    pub font: Option<TextFont>,
    pub scale: f32,
}

impl Typography {
    /// Preserve character formatting across one contiguous edit, including paste.
    pub fn remap(&mut self, before: &str, after: &str) {
        if before == after {
            return;
        }
        let mut prefix = before
            .bytes()
            .zip(after.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !before.is_char_boundary(prefix) || !after.is_char_boundary(prefix) {
            prefix -= 1;
        }
        let mut suffix = before[prefix..]
            .bytes()
            .rev()
            .zip(after[prefix..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !before.is_char_boundary(before.len() - suffix)
            || !after.is_char_boundary(after.len() - suffix)
        {
            suffix -= 1;
        }
        let old_end = before.len() - suffix;
        let new_end = after.len() - suffix;
        for span in &mut self.spans {
            span.start = if span.start >= old_end {
                new_end + span.start - old_end
            } else {
                span.start.min(prefix)
            };
            span.end = if span.end >= old_end {
                new_end + span.end - old_end
            } else if span.end > prefix {
                new_end
            } else {
                span.end
            };
        }
        let mut previous = 0;
        for span in &mut self.spans {
            span.start = span.start.max(previous);
            previous = previous.max(span.end);
        }
        self.spans
            .retain(|s| s.start < s.end && s.end <= after.len());
    }
    pub fn set_span(&mut self, span: TextSpan) {
        let mut retained = Vec::new();
        for old in self.spans.drain(..) {
            if old.end <= span.start || old.start >= span.end {
                retained.push(old);
                continue;
            }
            if old.start < span.start {
                let mut left = old.clone();
                left.end = span.start;
                retained.push(left);
            }
            if old.end > span.end {
                let mut right = old;
                right.start = span.end;
                retained.push(right);
            }
        }
        retained.push(span);
        retained.sort_by_key(|s| s.start);
        self.spans = retained;
    }
}
#[cfg(test)]
mod vertical_tests {
    #[test]
    fn letters_go_in_the_order_asked_and_come_to_rest() {
        use super::{LetterEase, LetterMove, LetterOrder};
        let ranks =
            |order: LetterOrder| -> Vec<f64> { (0..5).map(|i| order.rank(i, 5, 7)).collect() };
        assert_eq!(ranks(LetterOrder::Forward), [0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(ranks(LetterOrder::Backward), [4.0, 3.0, 2.0, 1.0, 0.0]);
        assert_eq!(ranks(LetterOrder::Middle), [2.0, 1.0, 0.0, 1.0, 2.0]);
        assert_eq!(ranks(LetterOrder::Edges), [0.0, 1.0, 2.0, 1.0, 0.0]);
        // Random: every piece gets its own place, and another seed shuffles anew.
        let mut random = ranks(LetterOrder::Random);
        random.sort_by(f64::total_cmp);
        assert_eq!(random, [0.0, 1.0, 2.0, 3.0, 4.0]);
        let other: Vec<f64> = (0..5).map(|i| LetterOrder::Random.rank(i, 5, 8)).collect();
        assert_ne!(ranks(LetterOrder::Random), other);
        for ease in LetterEase::ALL {
            assert_eq!(ease.at(0.0), 0.0, "{ease:?}");
            assert!((ease.at(1.0) - 1.0).abs() < 1e-6, "{ease:?}");
        }
        // Overshoot goes past rest before it settles.
        assert!(LetterEase::Back.at(0.8) > 1.0);
        let letters = LetterMove {
            opacity: 0.2,
            offset: [10.0, -30.0],
            scale: 0.5,
            rotation: 90.0,
            ..LetterMove::default()
        };
        let look = |opacity, offset, scale, rotation, blur| super::LetterLook {
            opacity,
            offset,
            scale,
            rotation,
            blur,
        };
        assert_eq!(letters.at(0.0), look(0.2, [10.0, -30.0], 0.5, 90.0, 0.0));
        assert_eq!(letters.at(1.0), look(1.0, [0.0, 0.0], 1.0, 0.0, 0.0));
        let blurred = LetterMove {
            blur: 40.0,
            ease: LetterEase::Back,
            ..letters
        };
        assert_eq!(blurred.at(0.0).blur, 40.0);
        assert_eq!(blurred.at(0.9).blur, 0.0);
        // Timing: the third piece starts two staggers after the first.
        let typography = super::Typography {
            letters: Some(letters),
            start: 1.0,
            duration: 1.0,
            stagger: 0.5,
            ..Default::default()
        };
        assert_eq!(typography.eased_progress(1.5, 0.0), 0.5);
        assert_eq!(typography.eased_progress(1.5, 2.0), 0.0);
        assert_eq!(typography.eased_progress(3.5, 2.0), 1.0);
    }

    #[test]
    fn center_reads_as_middle_and_saves_as_middle() {
        let v: super::Vertical = serde_json::from_str("\"center\"").unwrap();
        assert_eq!(v, super::Vertical::Middle);
        assert_eq!(serde_json::to_string(&v).unwrap(), "\"middle\"");
    }
}
