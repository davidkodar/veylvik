use std::{path::PathBuf, process::Command};
use veylvik_document::{Operation, Time};
use veylvik_io::video_export::{self, Codec, Settings};
use veylvik_render::{ImageInputs, Plan, RenderRequest, Renderer};
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "veylvik-export-{}",
            veylvik_document::NodeId::new_v4()
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn export_timing_keeps_duration_when_rate_changes_and_rejects_invalid_ranges() {
    let mut doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 48;
    let mut s = Settings::for_document(&doc);
    s.start = 24;
    s.end = 47;
    s.frame_rate = Time::new(30000, 1001).unwrap();
    let t = s.times(&doc).unwrap();
    assert_eq!(t.len(), 30);
    assert_eq!(t[0].checked_sub(Time::new(1, 1).unwrap()).unwrap().ticks, 0);
    assert_eq!(
        t[29]
            .checked_sub(Time::new(59029, 30000).unwrap())
            .unwrap()
            .ticks,
        0
    );
    s.width = 321;
    assert!(s.times(&doc).is_err());
    s.width = 320;
    s.end = 48;
    assert!(s.times(&doc).is_err());
    s.end = 47;
    s.frame_rate = Time::new(241, 1).unwrap();
    assert!(s.times(&doc).is_err());
}
#[test]
#[ignore = "requires Vulkan, NVIDIA NVENC and FFmpeg"]
fn gpu_planes_and_nvenc_mp4_are_correct_and_cancellation_is_atomic() {
    let dir = Scratch::new();
    let renderer = Renderer::new().unwrap();
    let mut doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 8;
    let inputs = ImageInputs::default();
    // GPU transfer/limited-range/bit placement: transparent over white and black.
    let plan = Plan::compile(&doc).unwrap();
    let frame = renderer
        .render_gpu_cached(
            &plan,
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &inputs,
        )
        .unwrap();
    for ten in [false, true] {
        for (matte, y) in [
            ([0.; 3], if ten { 64u16 << 6 } else { 16 }),
            ([1.; 3], if ten { 940u16 << 6 } else { 235 }),
        ] {
            let bytes = renderer
                .encode_video_planes(&frame, 322, 182, ten, matte)
                .unwrap();
            if ten {
                let samples = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>();
                assert!(samples[..322 * 182].iter().all(|v| *v == y));
                assert!(samples[322 * 182..].iter().all(|v| *v == 512 << 6));
            } else {
                assert!(bytes[..322 * 182].iter().all(|v| *v == y as u8));
                assert!(bytes[322 * 182..].iter().all(|v| *v == 128));
            }
        }
    }
    // Mid-grey distinguishes Rec.709 transfer from sRGB; red checks matrix/chroma.
    for (matte, expected) in [
        ([0.18; 3], [106u8, 128, 128]),
        ([1., 0., 0.], [63, 102, 240]),
    ] {
        let bytes = renderer
            .encode_video_planes(&frame, 320, 180, false, matte)
            .unwrap();
        assert!(
            bytes[..320 * 180]
                .iter()
                .all(|v| v.abs_diff(expected[0]) <= 1)
        );
        assert!(
            bytes[320 * 180..]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|v| v[0].abs_diff(expected[1]) <= 1 && v[1].abs_diff(expected[2]) <= 1)
        );
    }
    // P010 at 4K spans more than Vulkan's minimum 65535 workgroups in X.
    let bytes = renderer
        .encode_video_planes(&frame, 3840, 2160, true, [1.; 3])
        .unwrap();
    assert_eq!(bytes.len(), 3840 * 2160 * 3);
    assert!(
        bytes[..3840 * 2160 * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .all(|p| u16::from_le_bytes([p[0], p[1]]) == 940 << 6)
    );
    drop(frame);
    // White opaque composition catches wrong transfer/range in actual MP4 too.
    doc.nodes.get_mut(&doc.output).unwrap().operation =
        Operation::Solid(veylvik_document::nodes::Solid {
            color: [1., 1., 1., 1.],
        });
    for codec in [Codec::H264, Codec::Hevc10] {
        let mut settings = Settings::for_document(&doc);
        settings.codec = codec;
        settings.frame_rate = Time::new(30, 1).unwrap();
        settings.width = 640;
        settings.height = 360;
        let output = dir.0.join(format!("{codec:?}.mp4"));
        let mut observed = false;
        let result = video_export::render(&renderer, &doc, &inputs, &output, &settings, |p| {
            observed |= p.backend == "NVIDIA NVENC";
            true
        })
        .unwrap();
        assert!(!result.cancelled && result.hardware && observed);
        assert!(!result.host_staging, "{:?}", result.interop_fallback);
        assert_eq!(result.direct_gpu_transfers, 10);
        assert_eq!(result.staged_frames, 0);
        assert!(result.interop_fallback.is_none());
        assert_eq!(result.frames, 10);
        assert_eq!(result.backend, "NVIDIA NVENC");
        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_streams",
                "-of",
                "json",
            ])
            .arg(&output)
            .output()
            .unwrap();
        assert!(probe.status.success());
        let info: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let info = &info["streams"][0];
        assert_eq!(info["width"], 640);
        assert_eq!(info["height"], 360);
        assert_eq!(info["nb_frames"], "10");
        assert_eq!(info["avg_frame_rate"], "30/1");
        assert_eq!(info["color_transfer"], "bt709");
        assert_eq!(info["color_range"], "tv");
        assert_eq!(
            info["pix_fmt"],
            if codec == Codec::H264 {
                "yuv420p"
            } else {
                "yuv420p10le"
            }
        );
        let decode = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&output)
            .args([
                "-frames:v",
                "1",
                "-pix_fmt",
                "rgb24",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .output()
            .unwrap();
        assert!(decode.status.success());
        assert!(decode.stdout.iter().all(|v| *v >= 250));
        let original = std::fs::read(&output).unwrap();
        assert!(
            video_export::render(&renderer, &doc, &inputs, &output, &settings, |_| true).is_err()
        );
        assert_eq!(std::fs::read(&output).unwrap(), original); // When the user agreed to replace it, the finished video takes the old
        // file's place, and nothing is left behind beside it.
        std::fs::write(&output, b"an older file").unwrap();
        let mut replacing = settings.clone();
        replacing.replace = true;
        let replaced =
            video_export::render(&renderer, &doc, &inputs, &output, &replacing, |_| true).unwrap();
        assert!(!replaced.cancelled);
        assert_eq!(std::fs::read(&output).unwrap(), original);
        assert!(std::fs::read_dir(&dir.0).unwrap().all(|e| {
            !e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".veylvik-export")
        }));
    }
    let settings = Settings::for_document(&doc);
    let output = dir.0.join("cancelled.mp4");
    let before = std::fs::read_dir(&dir.0).unwrap().count();
    let cancelled = video_export::render(&renderer, &doc, &inputs, &output, &settings, |p| {
        p.completed < 2
    })
    .unwrap();
    assert!(cancelled.cancelled);
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), before);
    let cancelled = video_export::render(&renderer, &doc, &inputs, &output, &settings, |p| {
        p.phase != "Joining the parts"
    })
    .unwrap();
    assert!(cancelled.cancelled);
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), before);
}

#[test]
#[ignore = "requires Vulkan, CUDA external memory and NVIDIA NVENC"]
fn direct_cuda_encoder_planes_match_staged_planes_exactly() {
    let dir = Scratch::new();
    let renderer = Renderer::new().unwrap();
    let doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    let inputs = ImageInputs::default();
    let plan = Plan::compile(&doc).unwrap();
    let gpu = renderer
        .render_gpu_cached(
            &plan,
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &inputs,
        )
        .unwrap();
    for (width, height) in [(322, 182), (3840, 2160)] {
        for ten_bit in [false, true] {
            let path = dir.0.join(format!("native-{width}-{ten_bit}.mp4"));
            let mut encoder = veylvik_decode::encode::Encoder::open(
                &path,
                veylvik_decode::encode::Settings {
                    width,
                    height,
                    fps: [30000, 1001],
                    ten_bit,
                    quality: 20,
                    fast: false,
                },
            )
            .unwrap();
            assert!(encoder.send(encoder.frame().unwrap()).is_err());
            for n in 0..8 {
                let matte = [n as f32 / 8., 0.18, 0.75];
                let mut frame = encoder.frame().unwrap();
                assert!(frame.stage().is_err());
                assert!(frame.fill(|_| Ok(())).is_err());
                frame
                    .fill(|destination| Ok(renderer.encode_video_cuda(&gpu, matte, destination)?))
                    .unwrap();
                let diagnostic = frame.stage().unwrap();
                let staged = renderer
                    .encode_video_planes(&gpu, width, height, ten_bit, matte)
                    .unwrap();
                assert_eq!(
                    diagnostic, staged,
                    "{width}x{height} ten_bit={ten_bit} frame={n}"
                );
                encoder.send(frame).unwrap();
            }
            encoder.finish().unwrap();
            let probe = Command::new("ffprobe")
                .args(["-v", "error", "-show_streams", "-of", "json"])
                .arg(&path)
                .output()
                .unwrap();
            assert!(probe.status.success());
            let info: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
            assert_eq!(info["streams"][0]["nb_frames"], "8");
            assert_eq!(info["streams"][0]["avg_frame_rate"], "30000/1001");
            assert_eq!(info["streams"][0]["color_transfer"], "bt709");
            assert_eq!(
                info["streams"][0]["pix_fmt"],
                if ten_bit { "yuv420p10le" } else { "yuv420p" }
            );
        }
    }
}

#[test]
#[ignore = "requires Vulkan and NVIDIA NVENC"]
fn direct_bridge_budget_fallback_is_explicit_and_renderer_recovers() {
    let dir = Scratch::new();
    let mut renderer = Renderer::new().unwrap();
    let mut doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 1;
    let inputs = ImageInputs::default();
    let plan = Plan::compile(&doc).unwrap();
    let gpu = renderer
        .render_gpu_cached(
            &plan,
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &inputs,
        )
        .unwrap();
    let original_budget = renderer.budget_bytes;
    renderer.budget_bytes =
        renderer.resource_stats().unwrap().held_bytes + 320 * 180 * 3 + 64 + 2 * 1028 + 1024;
    let settings = Settings::for_document(&doc);
    let fallback = video_export::render(
        &renderer,
        &doc,
        &inputs,
        &dir.0.join("staged.mp4"),
        &settings,
        |_| true,
    )
    .unwrap();
    assert!(fallback.host_staging && fallback.hardware);
    assert_eq!(fallback.staged_frames, 1);
    assert_eq!(fallback.direct_gpu_transfers, 0);
    assert!(fallback.interop_fallback.unwrap().contains("budget"));
    renderer.budget_bytes = original_budget;
    let direct = video_export::render(
        &renderer,
        &doc,
        &inputs,
        &dir.0.join("direct.mp4"),
        &settings,
        |_| true,
    )
    .unwrap();
    assert!(!direct.host_staging);
    assert_eq!(direct.direct_gpu_transfers, 1);
    drop(gpu);
}

#[test]
#[ignore = "requires Vulkan; no AMD/Intel hardware needed"]
fn dma_plane_padding_matches_compact_gpu_output() {
    let renderer = Renderer::new().unwrap();
    let doc = veylvik_document::motion_demo();
    let plan = Plan::compile(&doc).unwrap();
    let gpu = renderer
        .render_gpu_cached(
            &plan,
            RenderRequest::full(Time::new(1, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap();
    for (w, h) in [(2, 2), (322, 182), (1920, 1080), (3840, 2160)] {
        for ten in [false, true] {
            let layout = veylvik_render::DmaLayout::new(w, h, ten).unwrap();
            let compact = renderer
                .encode_video_planes(&gpu, w, h, ten, [0.18; 3])
                .unwrap();
            let padded = renderer
                .encode_video_dma_planes(&gpu, layout, [0.18; 3])
                .unwrap();
            let row = w as usize * if ten { 2 } else { 1 };
            let mut expected = vec![0; layout.bytes as usize];
            for (source, offset, rows) in [
                (0, 0, h as usize),
                (row * h as usize, layout.uv_offset as usize, h as usize / 2),
            ] {
                for y in 0..rows {
                    expected[offset + y * layout.pitch as usize
                        ..offset + y * layout.pitch as usize + row]
                        .copy_from_slice(&compact[source + y * row..source + (y + 1) * row]);
                }
            }
            assert_eq!(padded, expected, "{w}x{h} ten_bit={ten}");
        }
    }
    let held = renderer.resource_stats().unwrap().held_bytes;
    assert!(
        renderer
            .encode_video_dma(
                &gpu,
                320,
                180,
                false,
                [0.; 3],
                std::path::Path::new("/dev/null")
            )
            .is_err()
    );
    assert_eq!(renderer.resource_stats().unwrap().held_bytes, held);
    assert!(
        renderer
            .encode_video_planes(&gpu, 320, 180, false, [0.; 3])
            .is_ok()
    );
}

#[test]
#[ignore = "pending AMD/Intel validation; set VEYLVIK_TEST_VAAPI_DEVICE to the matching render node"]
fn vaapi_dma_import_encode_and_retention_on_real_hardware() {
    // Opt-in: the full Vulkan suite must pass on machines without an AMD/Intel GPU.
    let Some(node) = std::env::var_os("VEYLVIK_TEST_VAAPI_DEVICE").map(PathBuf::from) else {
        eprintln!(
            "skipped: set VEYLVIK_TEST_VAAPI_DEVICE=/dev/dri/renderD128 to the Vulkan adapter's AMD/Intel node"
        );
        return;
    };
    let dir = Scratch::new();
    let renderer = Renderer::new().unwrap();
    let doc = veylvik_document::motion_demo();
    let plan = Plan::compile(&doc).unwrap();
    let inputs = ImageInputs::default();
    for (w, h) in [(322, 182), (1920, 1080), (3840, 2160)] {
        for ten in [false, true] {
            let path = dir.0.join(format!("vaapi-{w}-{ten}.mp4"));
            let settings = veylvik_decode::encode::Settings {
                width: w,
                height: h,
                ten_bit: ten,
                fps: [30000, 1001],
                quality: 20,
                fast: false,
            };
            let mut encoder = veylvik_decode::encode::Encoder::open_on(
                &path,
                settings,
                veylvik_decode::DeviceKind::Vaapi(node.clone()),
            )
            .unwrap();
            for n in 0..16 {
                let source = renderer
                    .render_gpu_cached(
                        &plan,
                        RenderRequest::full(Time::new(n, 24).unwrap()),
                        &inputs,
                    )
                    .unwrap();
                let held = renderer.resource_stats().unwrap().held_bytes;
                let dma = renderer
                    .encode_video_dma(&source, w, h, ten, [0.18; 3], &node)
                    .unwrap();
                assert!(
                    renderer.resource_stats().unwrap().held_bytes >= held + dma.allocation_size()
                );
                let frame = encoder.map_dma(dma.clone()).unwrap();
                drop(dma); // FFmpeg's mapped frame must retain the descriptor/allocation.
                let diagnostic = frame.stage().unwrap();
                let reference = renderer
                    .encode_video_planes(&source, w, h, ten, [0.18; 3])
                    .unwrap();
                assert_eq!(
                    diagnostic, reference,
                    "DMA import parity {w}x{h} ten_bit={ten} frame={n}"
                );
                encoder.send(frame).unwrap();
            }
            encoder.finish().unwrap();
            let probe = Command::new("ffprobe")
                .args(["-v", "error", "-show_streams", "-of", "json"])
                .arg(&path)
                .output()
                .unwrap();
            assert!(probe.status.success());
            let info: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
            assert_eq!(info["streams"][0]["nb_frames"], "16");
            assert_eq!(info["streams"][0]["avg_frame_rate"], "30000/1001");
            assert_eq!(info["streams"][0]["color_transfer"], "bt709");
            assert_eq!(
                info["streams"][0]["pix_fmt"],
                if ten { "yuv420p10le" } else { "yuv420p" }
            );
            assert!(
                Command::new("ffmpeg")
                    .args(["-v", "error", "-i"])
                    .arg(&path)
                    .args(["-f", "null", "-"])
                    .status()
                    .unwrap()
                    .success()
            );
        }
    }
}
/// A frame of one colour (linear, may be above 1) the size given.
fn solid(renderer: &Renderer, colour: [f32; 4]) -> std::sync::Arc<veylvik_render::GpuFrame> {
    let mut doc = veylvik_document::blank(64, 36, Time::new(24, 1).unwrap()).unwrap();
    doc.nodes.get_mut(&doc.output).unwrap().operation =
        Operation::Solid(veylvik_document::nodes::Solid { color: colour });
    renderer
        .render_gpu_cached(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap()
}
fn ten_bit_samples(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes([p[0], p[1]]) >> 6)
        .collect()
}
fn look(hdr: veylvik_render::Hdr) -> veylvik_render::Look {
    veylvik_render::Look {
        matte: [0.0; 3],
        display: Default::default(),
        hdr,
    }
}
#[test]
#[ignore = "requires Vulkan"]
fn hdr_planes_put_reference_white_at_203_nits_and_keep_the_colour_of_light_past_the_peak() {
    use veylvik_render::Hdr;
    let renderer = Renderer::new().unwrap();
    let pq = look(Hdr::Pq { peak: 1000.0 });
    // Codes worked out apart (ST 2084, BT.2100 HLG, BT.2087, BT.2020's luma weights,
    // limited range): white 1.0 is 203 nits, PQ 0.5807, Y 573; pure Rec.709 red is Y 392,
    // Cb 438, Cr 608; light ten times white (2030 nits) is held at the 1000-nit peak, Y 723,
    // and red ten times over is scaled down whole, keeping its colour (1000, 110, 26 nits).
    // HLG puts white at 75% signal (Y 721) and red at Y 360, Cb 405, Cr 705.
    for (hdr, colour, expected) in [
        (pq, [1.0, 1.0, 1.0, 1.0], [573u16, 512, 512]),
        (pq, [1.0, 0.0, 0.0, 1.0], [392, 438, 608]),
        (pq, [10.0, 10.0, 10.0, 1.0], [723, 512, 512]),
        (pq, [10.0, 0.0, 0.0, 1.0], [564, 421, 622]),
        (look(Hdr::Hlg), [1.0, 1.0, 1.0, 1.0], [721, 512, 512]),
        (look(Hdr::Hlg), [1.0, 0.0, 0.0, 1.0], [360, 405, 705]),
    ] {
        let frame = solid(&renderer, colour);
        let samples = ten_bit_samples(
            &renderer
                .encode_video_planes(&frame, 64, 36, true, hdr)
                .unwrap(),
        );
        let (y, uv) = samples.split_at(64 * 36);
        assert!(
            y.iter().all(|v| v.abs_diff(expected[0]) <= 1),
            "{:?} {colour:?}: Y {}",
            hdr.hdr,
            y[0]
        );
        for pair in uv.as_chunks::<2>().0 {
            assert!(
                pair[0].abs_diff(expected[1]) <= 1 && pair[1].abs_diff(expected[2]) <= 1,
                "{:?} {colour:?}: {pair:?}",
                hdr.hdr
            );
        }
    }
    // HDR10's light is measured as written: white is 203 nits throughout, light past the
    // peak is the peak.
    for (colour, brightest, average) in [
        ([1.0, 1.0, 1.0, 1.0], 203.0, 203.0),
        ([10.0, 10.0, 10.0, 1.0], 1000.0, 1000.0),
    ] {
        let frame = solid(&renderer, colour);
        let (_, light) = renderer
            .encode_video_planes_measured(&frame, 64, 36, true, pq)
            .unwrap();
        let light = light.unwrap();
        assert_eq!(light.brightest, brightest, "{colour:?}");
        assert!(
            (light.average - average).abs() < 0.5,
            "{colour:?}: {light:?}"
        );
    }
    // SDR is as it was: white at the top of limited range, and nothing measured.
    let white = solid(&renderer, [1.0; 4]);
    let (bytes, light) = renderer
        .encode_video_planes_measured(&white, 64, 36, true, [0.0; 3])
        .unwrap();
    assert!(light.is_none());
    assert!(ten_bit_samples(&bytes)[..64 * 36].iter().all(|v| *v == 940));
}
#[test]
#[ignore = "requires Vulkan and FFmpeg"]
fn hdr_and_dnxhr_files_are_tagged_and_encoded_as_they_say() {
    use video_export::Hdr;
    let dir = Scratch::new();
    let renderer = Renderer::new().unwrap();
    let mut doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 4;
    doc.nodes.get_mut(&doc.output).unwrap().operation =
        Operation::Solid(veylvik_document::nodes::Solid {
            color: [2.0, 1.0, 0.5, 1.0],
        });
    let probe = |path: &std::path::Path, entries: &str, frames: bool| -> String {
        let mut c = Command::new("ffprobe");
        c.args(["-v", "error", "-select_streams", "v:0"]);
        if frames {
            c.args(["-read_intervals", "%+#1", "-show_frames"]);
        }
        let out = c
            .args(["-show_entries", entries, "-of", "flat"])
            .arg(path)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    // [2, 1, 0.5] in Rec.2020 at 203 nits a unit: its brightest channel is 326 nits.
    let light = [
        "max_luminance=\"10000000/10000\"",
        "min_luminance=\"1/10000\"",
        "white_point_x=\"15635/50000\"",
        "max_content=326",
        "max_average=326",
    ];
    let hdr10 = [
        "color_transfer=\"smpte2084\"",
        "color_primaries=\"bt2020\"",
        "color_space=\"bt2020nc\"",
    ];
    for (codec, hdr, wanted, light_in_file) in [
        (Codec::Hevc10, Hdr::Pq, &["codec_name=\"hevc\""][..], true),
        (Codec::ProRes, Hdr::Pq, &["codec_name=\"prores\""][..], true),
        (
            Codec::DnxHrHqx,
            Hdr::Hlg,
            &["codec_name=\"dnxhd\"", "color_transfer=\"arib-std-b67\""][..],
            false,
        ),
        (
            Codec::DnxHr,
            Hdr::Sdr,
            &["profile=\"DNXHR HQ\"", "pix_fmt=\"yuv422p\""][..],
            false,
        ),
        (
            Codec::DnxHrHqx,
            Hdr::Sdr,
            &["profile=\"DNXHR HQX\"", "pix_fmt=\"yuv422p10le\""][..],
            false,
        ),
    ] {
        let mut settings = Settings::for_document(&doc);
        settings.codec = codec;
        settings.hdr = hdr;
        settings.allow_software = true;
        let output = dir
            .0
            .join(format!("{codec:?}-{hdr:?}.{}", codec.extension()));
        let result = video_export::render(
            &renderer,
            &doc,
            &ImageInputs::default(),
            &output,
            &settings,
            |_| true,
        )
        .unwrap();
        assert_eq!(result.frames, 4);
        let said = probe(
            &output,
            "stream=codec_name,profile,pix_fmt,color_transfer,color_primaries,color_space",
            false,
        );
        let tags = if hdr == Hdr::Pq { &hdr10[..] } else { &[][..] };
        for w in wanted.iter().chain(tags) {
            assert!(said.contains(w), "{codec:?} {hdr:?}: {w} not in {said}");
        }
        // HDR10 says what it was mastered for and the light it carries, measured from the
        // frames, in the file's own description.
        let described = probe(&output, "stream_side_data", false);
        for w in light {
            assert_eq!(
                described.contains(w),
                light_in_file,
                "{codec:?} {hdr:?}: {w} in {described} (backend {})",
                result.backend
            );
        }
        // HEVC carries the mastering display in the stream too, whichever encoder wrote it.
        if codec == Codec::Hevc10 {
            let frames = probe(&output, "frame=side_data_list", true);
            assert!(
                frames.contains("max_luminance=\"10000000/10000\""),
                "{frames} (backend {})",
                result.backend
            );
        }
    }
    // A codec that cannot carry HDR says so.
    let mut settings = Settings::for_document(&doc);
    settings.hdr = Hdr::Pq;
    let refused = video_export::render(
        &renderer,
        &doc,
        &ImageInputs::default(),
        &dir.0.join("refused.mp4"),
        &settings,
        |_| true,
    )
    .unwrap_err()
    .to_string();
    assert!(refused.contains("cannot carry HDR"), "{refused}");
}
#[test]
#[ignore = "requires Vulkan and FFmpeg"]
fn hdr_footage_goes_back_out_as_it_came_in() {
    use video_export::Hdr;
    // An HDR10 video made here, brought back in as footage and exported again as HDR10, is
    // the same picture: reference white means 203 nits both ways.
    let dir = Scratch::new();
    let renderer = Renderer::new().unwrap();
    let mut doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 4;
    doc.nodes.get_mut(&doc.output).unwrap().operation =
        Operation::Solid(veylvik_document::nodes::Solid {
            color: [3.0, 1.0, 0.25, 1.0],
        });
    let mut settings = Settings::for_document(&doc);
    settings.codec = Codec::Hevc10;
    settings.hdr = Hdr::Pq;
    settings.allow_software = true;
    settings.quality = video_export::Quality::Master;
    let first = dir.0.join("first.mp4");
    video_export::render(
        &renderer,
        &doc,
        &ImageInputs::default(),
        &first,
        &settings,
        |_| true,
    )
    .unwrap();
    let mut again = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    again.frame_count = 4;
    let key = first.to_str().unwrap().to_owned();
    let node = again.nodes.get_mut(&again.output).unwrap();
    node.version = veylvik_document::registry::TYPES
        .iter()
        .find(|t| t.type_id == "footage")
        .unwrap()
        .version;
    node.operation = Operation::Footage(veylvik_document::nodes::Footage {
        asset: key.clone(),
        timing: Default::default(),
        placement: Default::default(),
        colour: Default::default(),
        layer: None,
        fallback: String::new(),
    });
    let inputs = veylvik_io::load_inputs(&Plan::compile(&again).unwrap(), &dir.0, 2 << 30).unwrap();
    let second = dir.0.join("second.mp4");
    video_export::render(&renderer, &again, &inputs, &second, &settings, |_| true).unwrap();
    let plane = |path: &std::path::Path| -> Vec<u16> {
        let out = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "yuv420p10le",
                "-",
            ])
            .output()
            .unwrap();
        out.stdout
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes(*p))
            .collect()
    };
    let (a, b) = (plane(&first), plane(&second));
    assert_eq!(a.len(), b.len());
    let worst = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
    assert!(worst <= 2, "codes differ by up to {worst}");
}

#[test]
#[ignore = "requires Vulkan, a video encoder and FFmpeg"]
fn an_export_cut_short_goes_on_from_its_last_finished_part() {
    let dir = Scratch::new();
    let renderer = Renderer::new().unwrap();
    let mut doc = veylvik_document::blank(320, 180, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 300;
    let inputs = ImageInputs::default();
    let settings = Settings::for_document(&doc);
    let output = dir.0.join("long.mp4");
    let parts = dir.0.join(".long.mp4.veylvik-parts");
    let rendering = |p: &video_export::Progress| p.phase.contains("rendering");
    // Cut short in its second part, as a crash would: the first part (240 frames) stays.
    let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        video_export::render(&renderer, &doc, &inputs, &output, &settings, |p| {
            if rendering(&p) && p.completed >= 260 {
                panic!("the program stopped");
            }
            true
        })
    }));
    assert!(crashed.is_err());
    assert!(!output.exists());
    assert!(parts.join("parts.json").exists());
    // Started again, it renders from the second part on and finishes the whole video.
    let mut first_rendered = None;
    let done = video_export::render(&renderer, &doc, &inputs, &output, &settings, |p| {
        if rendering(&p) && first_rendered.is_none() {
            first_rendered = Some(p.completed);
        }
        true
    })
    .unwrap();
    assert!(!done.cancelled && done.frames == 300);
    assert_eq!(
        first_rendered,
        Some(240),
        "it rendered the first part again"
    );
    let probe = Command::new("ffprobe")
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args(["-show_entries", "stream=nb_read_frames", "-of", "csv=p=0"])
        .arg(&output)
        .output()
        .unwrap();
    assert!(probe.status.success());
    assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "300");
    // Published, its parts are gone.
    assert!(!parts.exists());
}
