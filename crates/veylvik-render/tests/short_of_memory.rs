//! A render that runs out of graphics memory is answered with an error and leaves the renderer usable, whichever way it was asked for: it never hangs.
use std::sync::{Arc, atomic::AtomicU32, atomic::Ordering};
use std::time::Duration;
use veylvik_document::*;
use veylvik_render::*;
use veylvik_render::{Error, Result};

/// A 3D renderer that finds the card full a set number of times, then draws nothing.
struct Full {
    short: AtomicU32,
    released: AtomicU32,
}
impl SceneRenderer for Full {
    fn render(&self, _: SceneJob<'_>) -> Result<()> {
        if self.short.load(Ordering::Relaxed) > 0 {
            self.short.fetch_sub(1, Ordering::Relaxed);
            return Err(Error::OutOfMemory("full".into()));
        }
        Ok(())
    }
    fn release(&self) {
        self.released.fetch_add(1, Ordering::Relaxed);
    }
}

fn operation(type_id: &str) -> Operation {
    let kind = registry::TYPES
        .iter()
        .find(|kind| kind.type_id == type_id)
        .unwrap();
    serde_json::from_value(kind.default_operation()).unwrap()
}

#[test]
#[ignore = "requires Vulkan"]
fn a_kept_render_that_runs_out_of_memory_says_so_and_does_not_hang() {
    let rate = Time { ticks: 24, rate: 1 };
    let mut doc = blank(64, 48, rate).unwrap();
    let shape = Node::new("shape", operation("shape_3d"), &[]);
    let render = Node::new("render", operation("render_scene"), &[("scene", shape.id)]);
    doc.output = render.id;
    doc.nodes.insert(shape.id, shape);
    doc.nodes.insert(render.id, render);
    let plan = Plan::compile(&doc).unwrap();
    let renderer = Arc::new(Renderer::new().unwrap());
    let engine = Arc::new(Full {
        short: AtomicU32::new(2),
        released: AtomicU32::new(0),
    });
    renderer.set_scene_renderer(engine.clone());
    // Asked for through the frame cache, as the preview asks: the shortage frees every
    // cache, the frame cache too, while that render is under way.
    let (tell, told) = std::sync::mpsc::channel();
    let asking = renderer.clone();
    std::thread::spawn(move || {
        let request = RenderRequest::full(Time::at_frame(1, rate).unwrap());
        let first = asking.render_gpu_cached(&plan, request, &ImageInputs::default());
        let then = asking.render_gpu_cached(&plan, request, &ImageInputs::default());
        let _ = tell.send((first.map(|_| ()), then.map(|_| ())));
    });
    let (first, then) = told
        .recv_timeout(Duration::from_secs(60))
        .expect("the render waited on itself");
    assert!(first.is_err_and(|e| e.is_out_of_memory()));
    assert!(!renderer.device_failed());
    // Freed after each shortage, then the card has room again and the frame is made.
    assert_eq!(engine.released.load(Ordering::Relaxed), 2);
    then.unwrap();
}
