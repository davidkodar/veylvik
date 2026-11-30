//! GPU path coverage through Vello Hybrid. Geometry preparation runs on CPU.
use crate::{GpuFrame, Renderer, Result, TextureEncoding, error};
use vello_common::{
    kurbo::BezPath,
    peniko::{Color, Fill},
};
use veylvik_document::vector::{FillRule, PathCommand, PathMask};

pub const MAX_VECTOR_DIMENSION: u32 = 4096;
pub(crate) struct Backend {
    renderer: vello_hybrid::Renderer,
    resources: vello_hybrid::Resources,
}
impl Backend {
    fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let mut settings = vello_hybrid::RenderSettings::default();
        // Only plain filled geometry is admitted. No images, layers or filters.
        settings.memory_settings.layers_config.max_textures = Some(0);
        settings
            .memory_settings
            .image_atlas_config
            .initial_atlas_count = 0;
        settings.memory_settings.image_atlas_config.max_atlases = 1;
        settings.memory_settings.image_atlas_config.atlas_size = (16, 16);
        settings.memory_settings.image_atlas_config.auto_grow = false;
        let (renderer, resources) = vello_hybrid::Renderer::new_with(
            device,
            &vello_hybrid::RenderTargetConfig {
                format: wgpu::TextureFormat::Rgba8Unorm,
                width,
                height,
            },
            settings,
        );
        Self {
            renderer,
            resources,
        }
    }
}
impl Renderer {
    /// Rasterize closed vector contours into a white premultiplied alpha mask.
    /// Feed the returned frame to an Image node, then Mask a scene-linear color
    /// or image; this keeps HDR color separate from the 8-bit coverage target.
    /// Curves are prepared on CPU, while coverage rasterization runs on Vulkan.
    /// Vello's bounded-input scratch allocations are outside `resource_stats` and
    /// the compositor buffer budget. Call `release_vector_resources` to free them.
    pub fn render_path_mask(&self, path: &PathMask, width: u32, height: u32) -> Result<GpuFrame> {
        self.render_drawing(path, &crate::outline::Drawing::FILLED, width, height)
    }
    /// `path` drawn as `drawing` says: filled, stroked along its outline, or both, and
    /// trimmed to part of each contour.
    pub fn render_drawing(
        &self,
        path: &PathMask,
        drawing: &crate::outline::Drawing,
        width: u32,
        height: u32,
    ) -> Result<GpuFrame> {
        self.render_drawing_faded(path, drawing, &[], width, height)
    }
    /// The same, with runs of the path's commands drawn at their own opacity (a text's
    /// letters fading in): each run's coverage is its opacity times its shape.
    pub fn render_drawing_faded(
        &self,
        path: &PathMask,
        drawing: &crate::outline::Drawing,
        faded: &[veylvik_text::Faded],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame> {
        self.render_runs(path, drawing, faded, 1.0, width, height)
    }
    /// The runs at their opacity, and every command outside them at `rest` (0 draws only
    /// the runs: a blur level of a text holds only the letters blurred that much).
    fn render_runs(
        &self,
        path: &PathMask,
        drawing: &crate::outline::Drawing,
        faded: &[veylvik_text::Faded],
        rest: f32,
        width: u32,
        height: u32,
    ) -> Result<GpuFrame> {
        path.validate()?;
        if width == 0
            || height == 0
            || width > MAX_VECTOR_DIMENSION
            || height > MAX_VECTOR_DIMENSION
        {
            return Err(error("vector mask dimensions must be within 1..4096"));
        }
        // Reject impossible output allocations before preparing geometry or shaders.
        let needed = u64::from(width) * u64::from(height) * 16 + 24;
        if self.resource_stats()?.held_bytes.saturating_add(needed) > self.budget_bytes {
            return Err(error("vector mask output exceeds GPU buffer budget"));
        }
        let point = |p: [f32; 2]| (f64::from(p[0]), f64::from(p[1]));
        let bez = |commands: &mut dyn Iterator<Item = &PathCommand>| {
            let mut geometry = BezPath::new();
            for command in commands {
                match command {
                    PathCommand::Move { to } => geometry.move_to(point(*to)),
                    PathCommand::Line { to } => geometry.line_to(point(*to)),
                    PathCommand::Quad { control, to } => {
                        geometry.quad_to(point(*control), point(*to))
                    }
                    PathCommand::Cubic {
                        control1,
                        control2,
                        to,
                    } => geometry.curve_to(point(*control1), point(*control2), point(*to)),
                    PathCommand::Close {} => geometry.close_path(),
                }
            }
            geometry
        };
        // What is drawn at full opacity (every command outside a faded run), then each run.
        let in_run = |i: usize| faded.iter().any(|(run, _)| run.contains(&i));
        let mut parts = vec![(
            bez(&mut path
                .commands
                .iter()
                .enumerate()
                .filter(|(i, _)| !in_run(*i))
                .map(|(_, c)| c)),
            rest,
        )];
        for (run, opacity) in faded {
            if let Some(commands) = path.commands.get(run.clone()) {
                parts.push((bez(&mut commands.iter()), opacity.clamp(0.0, 1.0)));
            }
        }
        let mut scene = vello_hybrid::Scene::new(width as u16, height as u16);
        scene.set_fill_rule(match path.fill_rule {
            FillRule::NonZero => Fill::NonZero,
            FillRule::EvenOdd => Fill::EvenOdd,
        });
        for (geometry, opacity) in parts {
            let geometry = drawing.trimmed(&geometry);
            if geometry.is_empty() || opacity <= 0.0 {
                continue;
            }
            scene.set_paint(if opacity >= 1.0 {
                Color::from_rgb8(255, 255, 255)
            } else {
                Color::new([1.0, 1.0, 1.0, opacity])
            });
            if drawing.fill {
                scene.fill_path(&geometry);
            }
            if let Some(style) = drawing.stroke_style() {
                scene.set_stroke(style);
                scene.stroke_path(&geometry);
            }
        }
        let target = self.create_texture_target(width, height, wgpu::TextureFormat::Rgba8Unorm)?;
        let mut backend = self
            .vector_backend
            .lock()
            .map_err(|_| error("vector renderer poisoned"))?;
        // Serialize device error scopes with compositor work. Release this lock
        // before importing, which performs its own bounded buffer allocation.
        let mut pool = self.working_pool()?;
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let allocation = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let current = backend.get_or_insert_with(|| Backend::new(&self.device, width, height));
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let result = current
            .renderer
            .render(
                &scene,
                &mut current.resources,
                &self.device,
                &self.queue,
                &mut encoder,
                &vello_hybrid::RenderSize { width, height },
                &target.texture().create_view(&Default::default()),
                &vello_hybrid::TextureBindings::new(),
            )
            .map_err(error);
        let submission = self.queue.submit([encoder.finish()]);
        let completed = self.wait(submission);
        let allocation_error = pollster::block_on(allocation.pop());
        let validation_error = pollster::block_on(validation.pop());
        if let Some(e) = crate::gpu_session::caught(&mut pool, allocation_error, validation_error) {
            *backend = None;
            return Err(e);
        }
        if let Err(e) = completed {
            *backend = None;
            crate::gpu_session::unusable(&mut pool, &e);
            return Err(e);
        }
        result?;
        drop(pool);
        self.import_texture(&target, TextureEncoding::LinearPremultiplied)
    }

    /// Release persistent vector pipelines and scratch allocations after completed
    /// work. Existing output frames remain valid and are accounted by the pool.
    pub fn release_vector_resources(&self) -> Result<()> {
        *self
            .vector_backend
            .lock()
            .map_err(|_| error("vector renderer poisoned"))? = None;
        Ok(())
    }
}

/// The box a path can cover in a frame, `[left, top, width, height]`, a pixel wider on
/// every side for soft edges: its points and control points bound it. Never empty.
fn bounds(path: &PathMask, reach: f32, width: u32, height: u32) -> [u32; 4] {
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    let mut take = |point: [f32; 2]| {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    };
    for command in &path.commands {
        match command {
            PathCommand::Move { to } | PathCommand::Line { to } => take(*to),
            PathCommand::Quad { control, to } => {
                take(*control);
                take(*to);
            }
            PathCommand::Cubic {
                control1,
                control2,
                to,
            } => {
                take(*control1);
                take(*control2);
                take(*to);
            }
            PathCommand::Close {} => {}
        }
    }
    let frame = [width as f32, height as f32];
    let pad = 1.0 + reach;
    let left = (low[0] - pad).floor().clamp(0.0, frame[0] - 1.0) as u32;
    let top = (low[1] - pad).floor().clamp(0.0, frame[1] - 1.0) as u32;
    let right = ((high[0] + pad).ceil().clamp(0.0, frame[0]) as u32).max(left + 1);
    let bottom = ((high[1] + pad).ceil().clamp(0.0, frame[1]) as u32).max(top + 1);
    [left, top, right - left, bottom - top]
}
/// The same path with `area`'s corner as its origin.
fn moved(path: &PathMask, area: [u32; 4]) -> PathMask {
    let by = |point: [f32; 2]| [point[0] - area[0] as f32, point[1] - area[1] as f32];
    PathMask {
        keys: Vec::new(),
        fill_rule: path.fill_rule,
        commands: path
            .commands
            .iter()
            .map(|command| match command {
                PathCommand::Move { to } => PathCommand::Move { to: by(*to) },
                PathCommand::Line { to } => PathCommand::Line { to: by(*to) },
                PathCommand::Quad { control, to } => PathCommand::Quad {
                    control: by(*control),
                    to: by(*to),
                },
                PathCommand::Cubic {
                    control1,
                    control2,
                    to,
                } => PathCommand::Cubic {
                    control1: by(*control1),
                    control2: by(*control2),
                    to: by(*to),
                },
                PathCommand::Close {} => PathCommand::Close {},
            })
            .collect(),
    }
}
/// Each drawn node's picture and where its top left corner sits in the frame.
pub(crate) type Drawn = std::collections::BTreeMap<usize, (std::sync::Arc<GpuFrame>, [u32; 2])>;
#[derive(Clone, PartialEq)]
pub(crate) struct Key {
    geometry: PathMask,
    drawing: crate::outline::Drawing,
    /// Runs of the geometry drawn at their own opacity (a text's letters fading), and the
    /// opacity of the rest.
    faded: Vec<veylvik_text::Faded>,
    rest: f32,
    /// How far beyond the drawing its box reaches, in pixels (room for a blur).
    pad: f32,
    width: u32,
    height: u32,
}
impl Renderer {
    pub fn vector_cache_stats(&self) -> Result<crate::CacheStats> {
        Ok(self
            .vector_cache
            .lock()
            .map_err(|_| error("vector cache poisoned"))?
            .stats())
    }
    /// What drawn shapes and text may keep: the set limit, or what the last frame drew
    /// when that is more, up to half the budget.
    fn vector_room(&self) -> u64 {
        self.vector_cache_limit_bytes
            .max(
                self.vector_wanted
                    .load(std::sync::atomic::Ordering::Relaxed),
            )
            .min(self.budget_bytes / 2)
    }
    pub(crate) fn trim_vector_cache_to_budget(&self) -> Result<()> {
        let mut cache = self
            .vector_cache
            .lock()
            .map_err(|_| error("vector cache poisoned"))?;
        cache.trim(self.vector_room());
        while self.resource_stats()?.held_bytes > self.budget_bytes && cache.evict() {}
        Ok(())
    }
    pub(crate) fn vector_sources(
        &self,
        plan: &crate::Plan,
        request: crate::RenderRequest,
        inputs: &crate::ImageInputs,
        download: bool,
    ) -> Result<Drawn> {
        {
            drop(self.admit(0)?);
        }
        request.time.seconds()?;
        if let Some(region) = request.region {
            region.validate(plan.width, plan.height)?;
        }
        for (node, curves) in plan.nodes.iter().zip(&plan.curves) {
            crate::params(
                node,
                &plan.nodes,
                &plan.light_data,
                curves,
                plan.width,
                plan.height,
                request.time,
            )?;
        }
        let base = (if download {
            plan.working_bytes()
        } else {
            plan.gpu_working_bytes()
        }) - plan.vector_bytes()
            + self.source_bytes(plan, inputs)?;
        let mut keys = Vec::new();
        // Shapes nodes and their parts' colours, to put together once the parts are drawn.
        let mut shaped: Vec<(usize, Vec<Laid>)> = Vec::new();
        // A text or shape that cannot reach the picture at this time is not drawn: its
        // passes are skipped too (see `encode_and_read`).
        let visible = plan.visible_at(request.time)?;
        for (index, node) in plan.nodes.iter().enumerate() {
            if !visible.contains(&node.id) {
                continue;
            }
            // A Shapes node's parts are drawn apart, then put in one picture with their table.
            if let veylvik_document::Operation::Shapes(_) | veylvik_document::Operation::Growth(_) =
                &node.operation
            {
                let parts = crate::layers::shape_parts(plan, index, request.time)?;
                let mut colours = Vec::with_capacity(parts.len());
                for (at, part) in parts.into_iter().enumerate() {
                    keys.push((
                        crate::layers::part_key(index, at),
                        Key {
                            geometry: part.geometry,
                            drawing: part.drawing,
                            faded: Vec::new(),
                            rest: 1.0,
                            pad: 0.0,
                            width: plan.width,
                            height: plan.height,
                        },
                    ));
                    colours.push((part.colour, part.opacity, part.last));
                }
                shaped.push((index, colours));
                continue;
            }
            // A Rectangle, Ellipse or Text stroke is drawn apart and laid over its fill.
            if crate::layers::strokes(&node.operation).is_some() {
                let (geometry, drawing, faded) =
                    crate::layers::stroke_at(plan, index, request.time)?;
                keys.push((
                    index + crate::layers::STROKE,
                    Key {
                        geometry,
                        drawing,
                        faded,
                        rest: 1.0,
                        pad: 0.0,
                        width: plan.width,
                        height: plan.height,
                    },
                ));
            }
            let (geometry, drawing, faded) = match &node.operation {
                veylvik_document::Operation::Path(path) => (
                    crate::layers::path_at(plan, node, request.time)?,
                    crate::outline::Drawing::of(path, request.time)
                        .map_err(|e| error(format!("{}: {}", node.label, e.0)))?,
                    Vec::new(),
                ),
                veylvik_document::Operation::Text(veylvik_document::nodes::Text { .. }) => {
                    match crate::layers::blurs(&node.operation) {
                        Some(most) => {
                            // Blurred letters: each level holds its share of every piece
                            // blurred near it; the sharp text holds the rest.
                            let (geometry, pieces) =
                                veylvik_text::outline_pieces(&node.operation, request.time)
                                    .map_err(error)?;
                            let share = |at: usize| -> Vec<veylvik_text::Faded> {
                                pieces
                                    .iter()
                                    .map(|piece| {
                                        let w = crate::layers::level_weights(piece.blur, most);
                                        (piece.commands.clone(), piece.opacity * w[at])
                                    })
                                    .collect()
                            };
                            for level in 0..crate::layers::LEVELS {
                                keys.push((
                                    crate::layers::level_key(index, level),
                                    Key {
                                        geometry: geometry.clone(),
                                        drawing: crate::outline::Drawing::FILLED,
                                        faded: share(level),
                                        rest: 0.0,
                                        pad: crate::layers::level_radius(most, level).ceil() + 1.0,
                                        width: plan.width,
                                        height: plan.height,
                                    },
                                ));
                            }
                            (
                                geometry,
                                crate::outline::Drawing::FILLED,
                                share(crate::layers::LEVELS),
                            )
                        }
                        None => {
                            let (geometry, faded) =
                                veylvik_text::outline_faded(&node.operation, request.time)
                                    .map_err(error)?;
                            (geometry, crate::outline::Drawing::FILLED, faded)
                        }
                    }
                }
                _ => continue,
            };
            keys.push((
                index,
                Key {
                    geometry,
                    drawing,
                    faded,
                    rest: 1.0,
                    pad: 0.0,
                    width: plan.width,
                    height: plan.height,
                },
            ));
        }
        let frame_bytes = u64::from(plan.width) * u64::from(plan.height) * 16;
        let mut cache = self
            .vector_cache
            .lock()
            .map_err(|_| error("vector cache poisoned"))?;
        // Room for everything this one frame draws, up to half the budget: with room for
        // all but one, each shape drawn pushes out the one needed next, and all of them
        // are drawn again for every frame. It still gives way to rendering below.
        self.vector_wanted.store(
            (keys.len() as u64).saturating_mul(frame_bytes),
            std::sync::atomic::Ordering::Relaxed,
        );
        let limit = self.vector_room();
        cache.trim(limit);
        // A cached source is already a held buffer. Charge only missing masks,
        // and evict unused retained coverage before declaring the render too big.
        loop {
            let missing = keys.iter().filter(|(_, key)| !cache.contains(key)).count() as u64;
            let needed = self.resource_stats()?.held_bytes + base + missing * frame_bytes;
            if needed <= self.budget_bytes {
                break;
            }
            if !cache.evict() {
                let mib = |bytes: u64| bytes / (1024 * 1024);
                return Err(error(format!(
                    "this render needs {} MiB of GPU buffers and the budget is {} MiB ({} MiB are held by other work): lower the resolution, or raise the GPU budget in Preferences or with VEYLVIK_GPU_BUDGET_MIB",
                    mib(needed),
                    mib(self.budget_bytes),
                    mib(needed.saturating_sub(base + missing * frame_bytes))
                )));
            }
        }
        let mut frames = std::collections::BTreeMap::new();
        let mut prepared: Vec<(Key, std::sync::Arc<GpuFrame>)> = Vec::new();
        for (index, key) in keys {
            // A shape or a text is drawn and kept over its own box only: a logo's part
            // covers a thousandth of a 4K frame, a title a few percent. Moved to its box,
            // a curve is flattened with other rounding, so an edge pixel may come out one
            // step of 255 apart from drawing it over the whole frame.
            let area = bounds(
                &key.geometry,
                key.drawing.reach() + key.pad,
                key.width,
                key.height,
            );
            if let Some((_, frame)) = prepared.iter().find(|(candidate, _)| candidate == &key) {
                frames.insert(index, (frame.clone(), [area[0], area[1]]));
                continue;
            }
            let frame = if let Some(frame) = cache.lookup(&key) {
                frame
            } else {
                let frame = std::sync::Arc::new(if area == [0, 0, key.width, key.height] {
                    self.render_runs(
                        &key.geometry,
                        &key.drawing,
                        &key.faded,
                        key.rest,
                        key.width,
                        key.height,
                    )?
                } else {
                    let moved = moved(&key.geometry, area);
                    self.render_runs(&moved, &key.drawing, &key.faded, key.rest, area[2], area[3])?
                });
                cache.insert(key.clone(), frame.clone(), limit);
                frame
            };
            prepared.push((key, frame.clone()));
            frames.insert(index, (frame, [area[0], area[1]]));
        }
        drop(cache);
        for (index, colours) in shaped {
            let parts: Vec<_> = (0..colours.len())
                .map(|part| frames[&crate::layers::part_key(index, part)].clone())
                .collect();
            let atlas = self.shapes_picture(&parts, &colours)?;
            frames.insert(index, (std::sync::Arc::new(atlas), [0, 0]));
        }
        Ok(frames)
    }
}

/// How a Shapes node's part is laid: its straight colour, its shape's opacity, and whether
/// it is its shape's last part.
type Laid = ([f32; 4], f32, bool);
/// Texels at the head of a Shapes node's picture: the count, then three for each part (its
/// box, where its coverage starts, its colour).
pub(crate) const SHAPES_TABLE: usize = 1 + 3 * 2 * veylvik_document::nodes::MAX_SHAPES;
impl Renderer {
    /// One picture holding every part's coverage after a table of where each lies in the
    /// frame, where its coverage starts and its straight colour (see `shapes_over`).
    fn shapes_picture(
        &self,
        parts: &[(std::sync::Arc<GpuFrame>, [u32; 2])],
        colours: &[Laid],
    ) -> Result<GpuFrame> {
        let mut table = vec![[0u32; 4]; SHAPES_TABLE];
        table[0][0] = parts.len() as u32;
        let mut offset = SHAPES_TABLE as u64;
        for (i, ((frame, corner), (colour, opacity, last))) in parts.iter().zip(colours).enumerate()
        {
            table[1 + 3 * i] = [corner[0], corner[1], frame.width(), frame.height()];
            table[2 + 3 * i] = [offset as u32, opacity.to_bits(), u32::from(*last), 0];
            table[3 + 3 * i] = colour.map(f32::to_bits);
            offset += u64::from(frame.width()) * u64::from(frame.height());
        }
        if offset > u64::from(u32::MAX) {
            return Err(error("a Shapes node's shapes cover too much to keep"));
        }
        let size = offset * 16;
        let (mut pool, available) = self.admit(0)?;
        if size + 24 > available {
            return Err(error("a Shapes node's shapes exceed the GPU buffer budget"));
        }
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let allocation = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let result = (|| {
            let mut resources = pool.frame(self.budget_bytes);
            let output = resources.take(
                &self.device,
                size,
                wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                "shapes",
            )?;
            self.queue
                .write_buffer(&output, 0, bytemuck::cast_slice(&table));
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let mut at = SHAPES_TABLE as u64 * 16;
            for (frame, _) in parts {
                encoder.copy_buffer_to_buffer(frame.buffer(), 0, &output, at, frame.byte_size());
                at += frame.byte_size();
            }
            resources.submitted();
            self.wait(self.queue.submit([encoder.finish()]))?;
            resources.completed();
            let texels = offset as u32;
            Ok(GpuFrame {
                flow_report: None,
                identity: crate::frame::next_identity()?,
                storage: std::sync::Arc::new(resources.pin(&output)),
                owner: self.owner.clone(),
                width: texels,
                height: 1,
                region: crate::frame::Region {
                    x: 0,
                    y: 0,
                    width: texels,
                    height: 1,
                },
            })
        })();
        let allocation_error = pollster::block_on(allocation.pop());
        let validation_error = pollster::block_on(validation.pop());
        if let Some(e) = crate::gpu_session::caught(&mut pool, allocation_error, validation_error) {
            return Err(e);
        }
        self.settle(&mut pool);
        result
    }
}
