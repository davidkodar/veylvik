use veylvik_document::*;
use veylvik_render::*;
#[test]
#[ignore = "requires Vulkan"]
fn text_renders_premultiplied_and_cache_tracks_content_font_and_animation() {
    let renderer = Renderer::new().unwrap();
    let mut doc = demo();
    doc.width = 160;
    doc.height = 100;
    let mut op: Operation = serde_json::from_value(registry::TEXT.default_operation()).unwrap();
    if let Operation::Text(veylvik_document::nodes::Text {
        content,
        size,
        x,
        y,
        color,
        ..
    }) = &mut op
    {
        *content = "Åffi".into();
        *size = 48.0.into();
        *x = 80.0.into();
        *y = 65.0.into();
        *color = [2.0, 0.5, 0.25, 0.5];
    }
    let node = Node::new("Editable title", op, &[]);
    doc.output = node.id;
    doc.nodes = [(node.id, node)].into();
    doc.groups.clear();
    let request = RenderRequest::full(Time::new(0, 1).unwrap());
    let inputs = ImageInputs::default();
    let plan = Plan::compile(&doc).unwrap();
    let frame = renderer.render_gpu_cached(&plan, request, &inputs).unwrap();
    let pixels = renderer.read_frame(&frame).unwrap().pixels;
    assert!(pixels.iter().any(|p| p[3] == 0.5));
    assert!(pixels.iter().any(|p| p[3] > 0.0 && p[3] < 0.5));
    for p in &pixels {
        assert_eq!(p[0], 2.0 * p[3]);
        assert_eq!(p[1], 0.5 * p[3]);
    }
    assert!(std::sync::Arc::ptr_eq(
        &frame,
        &renderer.render_gpu_cached(&plan, request, &inputs).unwrap()
    ));
    if let Operation::Text(veylvik_document::nodes::Text { content, .. }) =
        &mut doc.nodes.get_mut(&doc.output).unwrap().operation
    {
        *content = "New".into();
    }
    let changed = renderer
        .render_gpu_cached(&Plan::compile(&doc).unwrap(), request, &inputs)
        .unwrap();
    assert_ne!(pixels, renderer.read_frame(&changed).unwrap().pixels);
    if let Operation::Text(veylvik_document::nodes::Text { font, x, .. }) =
        &mut doc.nodes.get_mut(&doc.output).unwrap().operation
    {
        **font = TextFont::Italic {};
        *x = Scalar::Linear {
            keys: vec![
                Key {
                    time: Time::new(0, 1).unwrap(),
                    value: 60.0,
                    segment: None,
                },
                Key {
                    time: Time::new(1, 1).unwrap(),
                    value: 100.0,
                    segment: None,
                },
            ],
        };
    }
    let animated = Plan::compile(&doc).unwrap();
    let first = renderer
        .render_gpu_cached(&animated, request, &inputs)
        .unwrap();
    let second = renderer
        .render_gpu_cached(
            &animated,
            RenderRequest::full(Time::new(1, 1).unwrap()),
            &inputs,
        )
        .unwrap();
    assert_ne!(
        renderer.read_frame(&first).unwrap().pixels,
        renderer.read_frame(&second).unwrap().pixels
    );
    assert!(std::sync::Arc::ptr_eq(
        &first,
        &renderer
            .render_gpu_cached(&animated, request, &inputs)
            .unwrap()
    ));
    let mut large = doc.clone();
    large.width = 3840;
    large.height = 2160;
    let full = renderer
        .render_frame(&Plan::compile(&large).unwrap(), request, &inputs)
        .unwrap();
    assert_eq!(full.pixels.len(), 3840 * 2160);
    assert!(full.pixels.iter().any(|p| p[3] > 0.0));
    if let Operation::Text(veylvik_document::nodes::Text { content, .. }) =
        &mut doc.nodes.get_mut(&doc.output).unwrap().operation
    {
        content.clear();
    }
    let blank = renderer
        .render_frame(&Plan::compile(&doc).unwrap(), request, &inputs)
        .unwrap();
    assert!(blank.pixels.iter().all(|p| *p == [0.0; 4]));
}

#[test]
#[ignore = "requires Vulkan"]
fn procedural_text_motion_and_compound_bypass_render_correctly() {
    let renderer = Renderer::new().unwrap();
    let mut doc = blank(160, 100, Time::new(24, 1).unwrap()).unwrap();
    let mut op: Operation = serde_json::from_value(registry::TEXT.default_operation()).unwrap();
    if let Operation::Text(veylvik_document::nodes::Text {
        content,
        size,
        x,
        y,
        typography,
        ..
    }) = &mut op
    {
        *content = "Hi".into();
        *size = 40.0.into();
        *x = 80.0.into();
        *y = 65.0.into();
        typography.motion = text::TextMotion::Scale;
    }
    let title = Node::new("Title", op, &[]);
    let id = title.id;
    doc.nodes.insert(id, title);
    doc.output = id;
    let inputs = ImageInputs::default();
    let plan = Plan::compile(&doc).unwrap();
    let frame = |plan: &Plan, t| {
        renderer
            .read_frame(
                &renderer
                    .render_gpu_cached(plan, RenderRequest::full(Time::new(t, 1).unwrap()), &inputs)
                    .unwrap(),
            )
            .unwrap()
            .pixels
    };
    let start = frame(&plan, 0);
    let end = frame(&plan, 2);
    assert!(start.iter().all(|p| p[3] == 0.0));
    assert!(end.iter().any(|p| p[3] > 0.0));
    assert_eq!(frame(&plan, 0), start);
    let commands = presets::text_style::shadow(&doc, id).unwrap();
    let owner = Document::new(doc).unwrap();
    let mut shadow = owner.prepare(0, &commands).unwrap();
    assert_ne!(frame(&Plan::compile(&shadow).unwrap(), 2), end);
    shadow.nodes.get_mut(&shadow.output).unwrap().bypass = true;
    assert_eq!(frame(&Plan::compile(&shadow).unwrap(), 2), end);
}

#[test]
#[ignore = "requires Vulkan"]
fn letters_fade_and_move_in_one_after_another_and_their_outline_with_them() {
    use veylvik_document::text::{LetterMove, LetterOrder};
    let renderer = Renderer::new().unwrap();
    let (w, h) = (240u32, 100u32);
    let render = |letters: Option<LetterMove>, seconds: (i64, u32), stroke: f32| {
        let mut doc = blank(w, h, Time::new(24, 1).unwrap()).unwrap();
        let mut op: Operation = serde_json::from_value(registry::TEXT.default_operation()).unwrap();
        if let Operation::Text(text) = &mut op {
            text.content = "III".into();
            text.size = 80.0.into();
            text.x = 120.0.into();
            text.y = 80.0.into();
            text.tracking = 40.0.into();
            text.stroke_width = stroke.into();
            text.fill = stroke == 0.0;
            text.typography.letters = letters;
            text.typography.start = 0.0;
            text.typography.duration = 1.0;
            text.typography.stagger = 1.0;
        }
        let node = Node::new("Title", op, &[]);
        doc.output = node.id;
        doc.nodes = [(node.id, node)].into();
        doc.groups.clear();
        doc.validate().unwrap();
        let frame = renderer
            .render_gpu_cached(
                &Plan::compile(&doc).unwrap(),
                RenderRequest::full(Time::new(seconds.0, seconds.1).unwrap()),
                &ImageInputs::default(),
            )
            .unwrap();
        renderer.read_frame(&frame).unwrap().pixels
    };
    // Where the letters stand at rest: runs of columns with ink, one letter each.
    let columns = |p: &[[f32; 4]]| -> Vec<f32> {
        (0..w)
            .map(|x| {
                (0..h)
                    .map(|y| p[(y * w + x) as usize][3])
                    .fold(0.0, f32::max)
            })
            .collect()
    };
    let at_rest = columns(&render(None, (0, 1), 0.0));
    let mut letters: Vec<std::ops::Range<u32>> = Vec::new();
    for x in 0..w {
        if at_rest[x as usize] > 0.0 {
            match letters.last_mut() {
                Some(run) if run.end == x => run.end = x + 1,
                _ => letters.push(x..x + 1),
            }
        }
    }
    assert_eq!(letters.len(), 3, "{letters:?}");
    // The brightest coverage over each letter's columns.
    let thirds = |p: &[[f32; 4]]| -> [f32; 3] {
        let c = columns(p);
        [0, 1, 2].map(|i| {
            letters[i]
                .clone()
                .map(|x| c[x as usize])
                .fold(0.0, f32::max)
        })
    };
    let rest = thirds(&render(None, (0, 1), 0.0));
    assert!(rest.iter().all(|a| *a > 0.99), "{rest:?}");
    // Fading only, evenly, first to last: half a second in, the first letter is half
    // there, the others not yet.
    let fade = LetterMove {
        opacity: 0.0,
        offset: [0.0, 0.0],
        ease: veylvik_document::text::LetterEase::Linear,
        ..LetterMove::default()
    };
    let half = thirds(&render(Some(fade), (1, 2), 0.0));
    assert!((half[0] - 0.5).abs() < 0.02, "{half:?}");
    assert_eq!(half[1], 0.0);
    assert_eq!(half[2], 0.0);
    // Last to first: the last letter goes first.
    let back = thirds(&render(
        Some(LetterMove {
            order: LetterOrder::Backward,
            ..fade
        }),
        (3, 2),
        0.0,
    ));
    assert!(
        back[2] > 0.99 && (back[1] - 0.5).abs() < 0.02 && back[0] == 0.0,
        "{back:?}"
    );
    // The outlines fade with their letters.
    let outlined = thirds(&render(Some(fade), (1, 2), 3.0));
    assert!(
        (outlined[0] - 0.5).abs() < 0.02 && outlined[1] == 0.0,
        "{outlined:?}"
    );
    // Moved: a letter that starts 16 px lower is lower until it arrives.
    let low = |p: &[[f32; 4]]| {
        p.iter()
            .enumerate()
            .filter(|(i, px)| px[3] > 0.5 && letters[0].contains(&(*i as u32 % w)))
            .map(|(i, _)| i as u32 / w)
            .max()
            .unwrap()
    };
    let moved = LetterMove {
        opacity: 1.0,
        offset: [0.0, 16.0],
        ..fade
    };
    let resting = low(&render(None, (0, 1), 0.0));
    assert!(low(&render(Some(moved), (1, 4), 0.0)) >= resting + 10);
    assert_eq!(low(&render(Some(moved), (5, 1), 0.0)), resting);
}

#[test]
#[ignore = "requires Vulkan"]
fn blurred_letters_come_into_focus_smoothly_and_end_sharp_as_plain_text() {
    use veylvik_document::text::{LetterEase, LetterMove};
    let renderer = Renderer::new().unwrap();
    let (w, h) = (200u32, 160u32);
    let render = |letters: Option<LetterMove>, ticks: i64| {
        let mut doc = blank(w, h, Time::new(24, 1).unwrap()).unwrap();
        let mut op: Operation = serde_json::from_value(registry::TEXT.default_operation()).unwrap();
        if let Operation::Text(text) = &mut op {
            text.content = "I".into();
            text.size = 80.0.into();
            text.x = 100.0.into();
            text.y = 110.0.into();
            text.typography.letters = letters;
            text.typography.start = 0.0;
            text.typography.duration = 1.0;
        }
        let node = Node::new("Title", op, &[]);
        doc.output = node.id;
        doc.nodes = [(node.id, node)].into();
        doc.groups.clear();
        doc.validate().unwrap();
        let frame = renderer
            .render_gpu_cached(
                &Plan::compile(&doc).unwrap(),
                RenderRequest::full(Time::new(ticks, 24).unwrap()),
                &ImageInputs::default(),
            )
            .unwrap();
        renderer.read_frame(&frame).unwrap().pixels
    };
    let blur = LetterMove {
        opacity: 1.0,
        offset: [0.0, 0.0],
        blur: 32.0,
        ease: LetterEase::Linear,
        ..LetterMove::default()
    };
    let plain = render(None, 0);
    let ink = |p: &[[f32; 4]]| p.iter().map(|p| p[3]).sum::<f32>();
    let spread = |p: &[[f32; 4]]| p.iter().filter(|p| p[3] > 0.01).count();
    // Blur 32, 24, 16, 12, 8, 4 px on the way in: the softer, the wider it spreads, never
    // with a step back, and the light it holds stays that of the letter.
    let steps: Vec<Vec<[f32; 4]>> = [0, 6, 12, 15, 18, 21].map(|t| render(Some(blur), t)).into();
    for pair in steps.windows(2) {
        assert!(
            spread(&pair[0]) > spread(&pair[1]),
            "{} {}",
            spread(&pair[0]),
            spread(&pair[1])
        );
    }
    for step in &steps {
        assert!(
            (ink(step) / ink(&plain) - 1.0).abs() < 0.05,
            "{} {}",
            ink(step),
            ink(&plain)
        );
    }
    assert!(spread(&steps[0]) > spread(&plain) * 2);
    // Arrived, it is the plain text, pixel for pixel.
    assert_eq!(render(Some(blur), 24), plain);
}
