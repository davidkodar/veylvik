//! Audio for video export: the sound of every Footage node feeding the output, placed by its
//! timeline timing and trims, plus optional music, mixed and muxed by one bounded FFmpeg run.
//! The encoded video stream is copied, never re-encoded.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use veylvik_document::Composition;
pub use veylvik_media::audio::{Clip, Probe, clips, clips_within, graph, is_audio, place, probe};

/// Export audio choices. The default mixes footage sound into the video.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audio {
    /// Export without any audio track.
    #[serde(default)]
    pub mute: bool,
    /// An extra track, such as music, starting at the first exported frame.
    #[serde(default)]
    pub music: Option<PathBuf>,
    /// Level of the extra track in decibels (−60…+12).
    #[serde(default)]
    pub music_gain_db: f32,
    /// Directory relative footage assets resolve against; supplied by the host, never saved.
    #[serde(skip)]
    pub base: Option<PathBuf>,
}
/// Mixes `clips` and optional music into `video`, writing `output`. Returns false when cancelled.
pub fn mux(
    video: &Path,
    output: &Path,
    clips: &[Clip],
    music: Option<(&Path, f32)>,
    duration: f64,
    mut keep: impl FnMut() -> bool,
) -> Result<bool> {
    let mut command = Command::new("ffmpeg");
    command
        .args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(video);
    for clip in clips {
        command.arg("-i").arg(&clip.path);
    }
    if let Some((path, _)) = music {
        command.arg("-i").arg(path);
    }
    command
        .arg("-filter_complex")
        .arg(graph(
            clips,
            music.map(|(path, gain)| (gain, probe(path).is_ok_and(|p| p.channels == Some(1)))),
            duration,
        ))
        .args([
            "-map", "0:v", "-map", "[aout]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-ar",
            "48000",
        ])
        .args(["-t", &format!("{duration:.6}"), "-movflags", "+faststart"])
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| format!("Could not start FFmpeg to mix audio: {e}"))?;
    let stderr = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut stderr) = stderr {
            let _ = std::io::Read::read_to_string(&mut stderr, &mut text);
        }
        text.chars()
            .rev()
            .take(4000)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>()
    });
    // Audio work is a small fraction of the export; allow generously, but never hang.
    let limit = Duration::from_secs_f64((duration * 4.).max(120.));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if !keep() || started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let errors = errors.join().unwrap_or_default();
    match status {
        None if started.elapsed() > limit => {
            Err("Mixing audio took too long; export without audio or shorten the range".into())
        }
        None => Ok(false),
        Some(status) if status.success() => Ok(true),
        Some(_) => Err(format!("Could not mix audio: {}", errors.trim()).into()),
    }
}
/// Gives a finished export the composition's sound as it now is: `video`'s picture is
/// copied as it stands (not rendered or encoded again) into the new file `output` with
/// the sound of `doc`'s footage and Sound nodes mixed for `seconds` from the start.
pub fn resound(
    doc: &Composition,
    base: &Path,
    video: &Path,
    output: &Path,
    seconds: f64,
) -> Result<Vec<String>> {
    if output.exists() {
        return Err(format!("{} already exists; choose a new file", output.display()).into());
    }
    if !probe(video)
        .map_err(|e| format!("Cannot read {}: {e}", video.display()))?
        .has_video
    {
        return Err(format!("{} has no picture", video.display()).into());
    }
    let clips = clips(doc, base, [0.0, seconds])?;
    if clips.is_empty() {
        return Err(
            "The composition has no sound to give the video: add a Sound node or footage with sound"
                .into(),
        );
    }
    if !mux(video, output, &clips, None, seconds, || true)? {
        return Err("Mixing the sound was stopped".into());
    }
    Ok(clips.iter().map(|c| c.path.display().to_string()).collect())
}
