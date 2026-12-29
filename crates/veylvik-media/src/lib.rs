//! Media preparation shared by playback and export without a renderer or audio device.
use std::path::Path;

pub mod audio;
pub mod process;
pub mod sounds;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Sequence manifests describe pictures and must never be probed as audio or video.
pub fn is_sequence(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("veyseq"))
        || path.file_name().is_some_and(|n| n == "sequence.json")
}
