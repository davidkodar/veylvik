//! Select and place composition audio and build the same FFmpeg mix for playback and export.
use crate::Result;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::Command,
};
use veylvik_document::{Composition, NodeId, Operation};

/// One audio clip placed within the requested window, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub path: PathBuf,
    /// Source span to play.
    pub from: f64,
    pub to: f64,
    /// Start time relative to the window.
    pub at: f64,
    /// Level in decibels (0 keeps the file's own).
    pub gain_db: f32,
    /// One channel: it plays at full level in both, as players play mono.
    pub mono: bool,
}
/// Whether `path` names an audio file by its extension.
pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        [
            "wav", "mp3", "flac", "ogg", "oga", "opus", "m4a", "aac", "aiff", "aif",
        ]
        .contains(&e.to_ascii_lowercase().as_str())
    })
}
/// Probed audio facts about a media file: whether it has sound, and its length.
pub struct Probe {
    pub has_audio: bool,
    pub has_video: bool,
    pub duration: Option<f64>,
    /// The first sound stream's channels.
    pub channels: Option<u32>,
}
/// Places a clip inside the requested window `[start, end)` (composition seconds).
/// `timing` is (timeline start, source in, optional source out); `duration` the file's length.
pub fn place(
    path: &Path,
    timing: (f64, f64, Option<f64>),
    duration: Option<f64>,
    [start, end]: [f64; 2],
) -> Option<Clip> {
    let (at, source_in, source_out) = timing;
    let source_end = match (source_out, duration) {
        (Some(out), Some(length)) => out.min(length),
        (Some(out), None) => out,
        (None, Some(length)) => length,
        (None, None) => return None,
    };
    let length = source_end - source_in;
    let (visible_from, visible_to) = (at.max(start), (at + length).min(end));
    (length > 0. && visible_to > visible_from + 1e-6).then(|| Clip {
        path: path.to_path_buf(),
        from: source_in + (visible_from - at),
        to: source_in + (visible_to - at),
        at: visible_from - start,
        gain_db: 0.0,
        mono: false,
    })
}
/// Footage nodes that feed the composition output, in graph order, each counted once.
fn footage_nodes(doc: &Composition) -> Vec<NodeId> {
    let mut seen = BTreeSet::new();
    let mut pending = vec![doc.output];
    let mut found = Vec::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(node) = doc.nodes.get(&id) else {
            continue;
        };
        if matches!(node.operation, Operation::Footage(_)) {
            found.push(id);
        }
        pending.extend(node.inputs.values().copied());
    }
    found
}
pub fn probe(path: &Path) -> Result<Probe> {
    let bytes = crate::process::capture(
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,channels:format=duration",
                "-of",
                "json",
            ])
            .arg(path),
        1024 * 1024,
    )?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    Ok(Probe {
        has_audio: value["streams"]
            .as_array()
            .is_some_and(|s| s.iter().any(|s| s["codec_type"] == "audio")),
        has_video: value["streams"]
            .as_array()
            .is_some_and(|s| s.iter().any(|s| s["codec_type"] == "video")),
        duration: value["format"]["duration"]
            .as_str()
            .and_then(|d| d.parse().ok()),
        channels: value["streams"].as_array().and_then(|s| {
            s.iter()
                .find(|s| s["codec_type"] == "audio")
                .and_then(|s| s["channels"].as_u64())
                .map(|c| c as u32)
        }),
    })
}
/// Every audible footage clip within the export window of `doc`.
pub fn clips(doc: &Composition, base: &Path, window: [f64; 2]) -> Result<Vec<Clip>> {
    clips_within(
        doc,
        base,
        &veylvik_document::access::Reach::Anywhere,
        window,
    )
}
/// As [`clips`], reading only the files `reach` allows (see `veylvik_document::access`).
pub fn clips_within(
    doc: &Composition,
    base: &Path,
    reach: &veylvik_document::access::Reach,
    window: [f64; 2],
) -> Result<Vec<Clip>> {
    let mut clips = Vec::new();
    for id in footage_nodes(doc) {
        let Operation::Footage(footage) = &doc.nodes[&id].operation else {
            continue;
        };
        // A file the composition may not read is left out, as it is from the picture.
        let Ok(path) = veylvik_document::access::resolve(base, &footage.asset, reach) else {
            continue;
        };
        // An image sequence is a manifest of pictures: it has no sound, and is no
        // media file to probe. Footage that is no file here is a host's own media (its
        // key names it, not a path): the host plays that sound itself, so it is not
        // mixed, nor the file kept beside the key, which would play it twice.
        if crate::is_sequence(&path) || !path.is_file() {
            continue;
        }
        let probe = probe(&path)?;
        if !probe.has_audio {
            continue;
        }
        let timing = (
            footage.timing.start.seconds()?,
            footage.timing.source_in.seconds()?,
            footage.timing.source_out.map(|t| t.seconds()).transpose()?,
        );
        clips.extend(
            place(&path, timing, probe.duration, window).map(|clip| Clip {
                mono: probe.channels == Some(1),
                ..clip
            }),
        );
    }
    // Every Sound node plays, wherever it sits in the graph; in id order so the mix
    // is the same every time.
    for node in doc.nodes.values() {
        let Operation::Sound(sound) = &node.operation else {
            continue;
        };
        if node.bypass || sound.file.trim().is_empty() {
            continue;
        }
        if !sound.file.starts_with(crate::sounds::PREFIX)
            && veylvik_document::access::resolve(base, &sound.file, reach).is_err()
        {
            continue;
        }
        let path = crate::sounds::resolve(base, &sound.file)?;
        let probe = probe(&path)?;
        if !probe.has_audio {
            return Err(format!("{}: {} has no sound", node.label, path.display()).into());
        }
        let timing = (
            sound.timing.start.seconds()?,
            sound.timing.source_in.seconds()?,
            sound.timing.source_out.map(|t| t.seconds()).transpose()?,
        );
        if let Some(mut clip) = place(&path, timing, probe.duration, window) {
            clip.gain_db = sound.gain.at(sound.timing.start)?.clamp(-60.0, 12.0);
            clip.mono = probe.channels == Some(1);
            clips.push(clip);
        }
    }
    Ok(clips)
}
/// FFmpeg filter graph: input 0 is the video, inputs 1.. the clips, then the music. The mix
/// starts from generated silence of exactly `duration` and follows it, so the track always
/// matches the video's length whatever the clips cover.
pub fn graph(clips: &[Clip], music: Option<(f32, bool)>, duration: f64) -> String {
    let mut parts = vec![format!(
        "anullsrc=r=48000:cl=stereo,atrim=end={duration:.6}[base]"
    )];
    let mut labels = String::from("[base]");
    for (i, clip) in clips.iter().enumerate() {
        let delay = (clip.at * 1000.).round() as u64;
        parts.push(format!(
            "[{}:a:0]atrim=start={:.6}:end={:.6},asetpts=PTS-STARTPTS,aresample=48000,{},volume={:.2}dB,adelay=delays={delay}:all=1[a{i}]",
            i + 1,
            clip.from,
            clip.to,
            to_stereo(clip.mono),
            clip.gain_db
        ));
        labels.push_str(&format!("[a{i}]"));
    }
    if let Some((gain, mono)) = music {
        let n = clips.len();
        parts.push(format!(
            "[{}:a:0]atrim=end={duration:.6},asetpts=PTS-STARTPTS,aresample=48000,{},volume={gain:.2}dB[a{n}]",
            n + 1,
            to_stereo(mono)
        ));
        labels.push_str(&format!("[a{n}]"));
    }
    let inputs = clips.len() + usize::from(music.is_some()) + 1;
    // No automatic level reduction: footage keeps its recorded loudness when mixed.
    parts.push(format!(
        "{labels}amix=inputs={inputs}:normalize=0:duration=first[aout]"
    ));
    parts.join(";")
}
/// The filter that makes a sound stereo. Mono is copied to both channels at full level, as
/// players play it (a plain upmix would spread it at -3 dB a side); more channels are mixed
/// down the usual way.
fn to_stereo(mono: bool) -> &'static str {
    if mono {
        "pan=stereo|c0=c0|c1=c0"
    } else {
        "aformat=channel_layouts=stereo"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A half-second 8 kHz tone as a WAV file.
    fn tone(path: &Path) {
        let samples: Vec<i16> = (0..4000)
            .map(|i| ((i as f32 * 0.2).sin() * 8000.0) as i16)
            .collect();
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(path, wav).unwrap();
    }
    #[test]
    fn a_hosts_footage_is_not_mixed_and_the_compositions_own_sound_is() {
        let folder = std::env::temp_dir().join(format!(
            "veylvik-host-mix-{}",
            veylvik_document::NodeId::new_v4()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        tone(&folder.join("whoosh.wav"));
        // Klipp's clip: a key the host answers, and a real file kept beside it.
        tone(&folder.join("the-clip.wav"));
        let mut doc = Composition::from_host_footage(
            "clip",
            "Handheld",
            Some(&folder.join("the-clip.wav")),
            [64, 36],
            veylvik_document::Time::new(24, 1).unwrap(),
            48,
        )
        .unwrap();
        let mut sound: Operation = serde_json::from_value(
            veylvik_document::registry::TYPES
                .iter()
                .find(|t| t.type_id == "sound")
                .unwrap()
                .default_operation(),
        )
        .unwrap();
        if let Operation::Sound(s) = &mut sound {
            s.file = "whoosh.wav".into();
        }
        let node = veylvik_document::Node::new("Whoosh", sound, &[]);
        doc.nodes.insert(node.id, node);
        let reach = veylvik_document::access::Reach::Within(Vec::new());
        let clips = clips_within(&doc, &folder, &reach, [0.0, 2.0]).unwrap();
        assert_eq!(clips.len(), 1, "{clips:?}");
        assert!(clips[0].path.ends_with("whoosh.wav"));
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn clips_follow_timeline_placement_trims_and_the_export_window() {
        let p = Path::new("clip.mov");
        // Placed at 2 s, source 1..4 s: plays 2..5 s of the composition.
        assert_eq!(
            place(p, (2., 1., Some(4.)), Some(10.), [0., 10.]),
            Some(Clip {
                path: p.into(),
                from: 1.,
                to: 4.,
                at: 2.,
                gain_db: 0.0,
                mono: false,
            })
        );
        // Exporting 3..4 s keeps only that second, starting at export time 0.
        assert_eq!(
            place(p, (2., 1., Some(4.)), Some(10.), [3., 4.]),
            Some(Clip {
                path: p.into(),
                from: 2.,
                to: 3.,
                at: 0.,
                gain_db: 0.0,
                mono: false,
            })
        );
        // Untrimmed clips end with the file; a source out beyond it is clamped.
        assert_eq!(
            place(p, (0., 0., None), Some(6.), [0., 10.]).unwrap().to,
            6.
        );
        assert_eq!(
            place(p, (0., 0., Some(9.)), Some(6.), [0., 10.])
                .unwrap()
                .to,
            6.
        );
        // Outside the window, or unknown length without a trim: nothing to play.
        assert_eq!(place(p, (20., 0., Some(3.)), Some(6.), [0., 10.]), None);
        assert_eq!(place(p, (0., 0., None), None, [0., 10.]), None);
    }
    #[test]
    fn an_image_sequence_feeding_the_output_has_no_sound_and_is_not_probed() {
        use veylvik_document::{Node, Time, nodes::Footage};
        let mut doc = veylvik_document::blank(64, 64, Time { ticks: 24, rate: 1 }).unwrap();
        // A matte sequence as a subject cutout leaves it; the file need not even exist.
        let matte = Node::new(
            "Subject matte",
            Operation::Footage(Footage {
                asset: "Subject mattes/abc/subject.veyseq".into(),
                timing: Default::default(),
                placement: Default::default(),
                colour: Default::default(),
                layer: None,
                fallback: String::new(),
            }),
            &[],
        );
        doc.output = matte.id;
        doc.nodes.insert(matte.id, matte);
        let clips = clips(&doc, Path::new("/nowhere"), [0., 10.]).unwrap();
        assert!(clips.is_empty());
    }
    #[test]
    fn graph_delays_each_clip_mixes_without_normalizing_over_exact_length_silence() {
        let clips = [
            Clip {
                path: "a.mov".into(),
                from: 1.,
                to: 4.,
                at: 2.5,
                gain_db: 0.0,
                mono: false,
            },
            Clip {
                path: "b.mov".into(),
                from: 0.,
                to: 3.,
                at: 0.,
                gain_db: 0.0,
                mono: false,
            },
        ];
        let mono = graph(
            &[Clip {
                mono: true,
                ..clips[0].clone()
            }],
            Some((0., true)),
            12.,
        );
        // Mono plays at full level in both channels, the music too.
        assert_eq!(mono.matches("pan=stereo|c0=c0|c1=c0").count(), 2, "{mono}");
        let graph = graph(&clips, Some((-6., false)), 12.);
        assert!(graph.contains("[1:a:0]atrim=start=1.000000:end=4.000000"));
        assert!(graph.contains("adelay=delays=2500:all=1[a0]"));
        assert!(graph.contains("[3:a:0]atrim=end=12.000000"));
        assert!(graph.contains("volume=-6.00dB[a2]"));
        assert!(graph.starts_with("anullsrc=r=48000:cl=stereo,atrim=end=12.000000[base]"));
        assert!(
            graph.ends_with("[base][a0][a1][a2]amix=inputs=4:normalize=0:duration=first[aout]")
        );
    }
}
