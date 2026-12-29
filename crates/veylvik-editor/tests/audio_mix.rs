//! Exercise both consumers of the mix with real FFmpeg inputs and decoded export audio.
use std::{path::Path, process::Command};
use veylvik_document::{Node, Operation, Time, access::Reach, media::Timing, nodes};
use veylvik_io::export_audio;

fn ffmpeg(dir: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("ffmpeg")
        .current_dir(dir)
        .args(["-nostdin", "-v", "error"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
#[ignore = "requires FFmpeg with AAC and MPEG-4"]
fn preview_and_export_agree_on_trims_overlap_gain_and_silence() {
    let dir = std::env::temp_dir().join(format!(
        "veylvik-mix-{}",
        veylvik_document::NodeId::new_v4()
    ));
    std::fs::create_dir(&dir).unwrap();
    // The first quarter-second is silent. Both clips trim it off.
    ffmpeg(
        &dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=0.75",
            "-af",
            "adelay=250",
            "tone.wav",
        ],
    );
    ffmpeg(
        &dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=size=64x32:rate=24:duration=1",
            "-i",
            "tone.wav",
            "-c:v",
            "mpeg4",
            "-c:a",
            "pcm_s16le",
            "source.mkv",
        ],
    );
    let mut doc = veylvik_document::blank(64, 32, Time::new(24, 1).unwrap()).unwrap();
    let timing = |start| Timing {
        start: Time::new(start, 4).unwrap(),
        source_in: Time::new(1, 4).unwrap(),
        source_out: Some(Time::new(3, 4).unwrap()),
    };
    let footage = Node::new(
        "Footage",
        Operation::Footage(nodes::Footage {
            asset: "source.mkv".into(),
            timing: timing(1),
            placement: Default::default(),
            colour: Default::default(),
            layer: None,
            fallback: String::new(),
        }),
        &[],
    );
    doc.output = footage.id;
    doc.nodes.insert(footage.id, footage);
    let sound = Node::new(
        "Sound",
        Operation::Sound(nodes::Sound {
            file: "tone.wav".into(),
            timing: timing(2),
            gain: (-6.0).into(),
        }),
        &[],
    );
    doc.nodes.insert(sound.id, sound);
    let window = [0.125, 1.125];
    let pcm = veylvik_audio::mix(&doc, &dir, window, 48000, || true)
        .unwrap()
        .unwrap();
    assert_eq!(pcm.frames(), 48000);
    let clips = export_audio::clips(&doc, &dir, window).unwrap();
    assert!(
        export_audio::mux(
            &dir.join("source.mkv"),
            &dir.join("out.mp4"),
            &clips,
            None,
            1.,
            || true
        )
        .unwrap()
    );
    let bytes = ffmpeg(
        &dir,
        &["-i", "out.mp4", "-map", "0:a:0", "-f", "f32le", "pipe:1"],
    );
    let exported: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    // Allow a final AAC packet of padding. Check both channels independently.
    assert!((96000..98048).contains(&exported.len()));
    for samples in [&pcm.samples, &exported] {
        for channel in 0..2 {
            let rms = |start: usize, end: usize| {
                let sum: f32 = (start..end).map(|i| samples[2 * i + channel].powi(2)).sum();
                (sum / (end - start) as f32).sqrt()
            };
            // Audibility changes at frames 6000, 18000, 30000 and 42000.
            for (start, end, expected) in [
                (0, 5000, 0.),
                (7000, 17000, 0.0884),
                (19000, 29000, 0.1327),
                (31000, 41000, 0.0443),
                (43000, 48000, 0.),
            ] {
                let level = rms(start, end);
                assert!(
                    (level - expected).abs() < 0.004,
                    "channel {channel}, frames {start}..{end}: {level} vs {expected}"
                );
            }
        }
    }
    let error = pcm
        .samples
        .iter()
        .zip(&exported)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>();
    assert!(
        (error / 96000.).sqrt() < 0.005,
        "export and preview diverged"
    );
    assert!(
        veylvik_audio::mix(&doc, &dir, [2., 3.], 48000, || true)
            .unwrap()
            .is_none()
    );
    assert!(
        export_audio::clips(&doc, &dir, [2., 3.])
            .unwrap()
            .is_empty()
    );
    let inside = dir.join("inside");
    std::fs::create_dir(&inside).unwrap();
    std::os::unix::fs::symlink(dir.join("tone.wav"), inside.join("tone.wav")).unwrap();
    std::os::unix::fs::symlink(dir.join("source.mkv"), inside.join("source.mkv")).unwrap();
    let confined = Reach::Within(Vec::new());
    assert!(
        veylvik_audio::mix_within(&doc, &inside, &confined, window, 48000, || true)
            .unwrap()
            .is_none()
    );
    assert!(
        export_audio::clips_within(&doc, &inside, &confined, window)
            .unwrap()
            .is_empty()
    );
    // Missing footage may be host media. The standalone sound must still play.
    std::fs::remove_file(dir.join("source.mkv")).unwrap();
    let remaining = export_audio::clips(&doc, &dir, window).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].path, dir.join("tone.wav"));
    let sound_only = veylvik_audio::mix(&doc, &dir, window, 48000, || true)
        .unwrap()
        .unwrap();
    assert!(sound_only.samples[..35000].iter().all(|s| *s == 0.));
    assert!(
        sound_only.samples[37000..59000]
            .iter()
            .any(|s| s.abs() > 0.05)
    );
    // An explicit Sound file is required.
    std::fs::remove_file(dir.join("tone.wav")).unwrap();
    assert!(veylvik_audio::mix(&doc, &dir, window, 48000, || true).is_err());
    assert!(export_audio::clips(&doc, &dir, window).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
