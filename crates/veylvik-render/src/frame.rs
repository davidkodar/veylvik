//! Explicit CPU/GPU image and render-request contracts. No filesystem access.
use crate::{Result, error};
use std::{collections::BTreeMap, sync::Arc};
use veylvik_document::Time;

pub(crate) fn next_identity() -> Result<u64> {
    static NEXT_RESOURCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let ordering = std::sync::atomic::Ordering::Relaxed;
    let mut identity = NEXT_RESOURCE.load(ordering);
    loop {
        let next = identity
            .checked_add(1)
            .ok_or_else(|| error("image identity exhausted"))?;
        match NEXT_RESOURCE.compare_exchange_weak(identity, next, ordering, ordering) {
            Ok(_) => break,
            Err(current) => identity = current,
        }
    }
    Ok(identity)
}

/// Scene-linear Rec.709 premultiplied pixels. RGB may be negative or exceed one.
#[derive(Debug)]
pub struct Image {
    identity: u64,
    width: u32,
    height: u32,
    pixels: Vec<[f32; 4]>,
}
/// Identities given by name live apart from those counted out, so the two never meet.
const NAMED: u64 = 1 << 63;
/// Whether an identity is a name of the maker's and not a count of this session's.
pub(crate) fn is_named(identity: u64) -> bool {
    identity & NAMED != 0
}
impl Image {
    /// The same picture under a name of the maker's: two images with one name are taken
    /// for the same pixels, so a picture made of one is known again when the other
    /// comes. Name only what cannot differ: a file's frame, with the file's stamp, the
    /// frame's number and everything that decides how it is read.
    pub fn named(mut self, name: u64) -> Self {
        self.identity = name | NAMED;
        self
    }
    /// A small image of data a node made (a mesh, a table of settings), named by its
    /// own content: the same data is the same image whenever and wherever it is made.
    pub fn data(width: u32, height: u32, pixels: Vec<[f32; 4]>) -> Result<Self> {
        let name = crate::fnv(
            bytemuck::cast_slice(&pixels),
            u64::from(width) << 32 | u64::from(height),
        );
        Ok(Self::new(width, height, pixels)?.named(name))
    }
    pub fn new(width: u32, height: u32, pixels: Vec<[f32; 4]>) -> Result<Self> {
        if width == 0
            || height == 0
            || width > 8192
            || height > 8192
            || pixels.len() as u64 != width as u64 * height as u64
        {
            return Err(error("invalid image dimensions or pixel count"));
        }
        if pixels.iter().any(|p| {
            p.iter().any(|v| !v.is_finite())
                || !(0.0..=1.0).contains(&p[3])
                || (p[3] == 0.0 && p[..3].iter().any(|v| *v != 0.0))
        }) {
            return Err(error(
                "image pixels must be finite and premultiplied, with alpha in [0,1] and zero RGB at zero alpha",
            ));
        }
        let identity = next_identity()?;
        Ok(Self {
            identity,
            width,
            height,
            pixels,
        })
    }
    pub(crate) fn identity(&self) -> u64 {
        self.identity
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn pixels(&self) -> &[[f32; 4]] {
        &self.pixels
    }
    pub fn byte_size(&self) -> u64 {
        self.pixels.len() as u64 * 16
    }
}
/// Time-aware host source. Decoding runs on the render worker, never the UI thread.
/// The host must bound its cache and return immutable frames with stable identities.
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub width: u32,
    pub height: u32,
    pub duration: Option<Time>,
    pub frame_rate: Option<Time>,
    pub frames: Option<u32>,
    pub description: String,
}
pub trait FrameSource: Send + Sync {
    fn info(&self) -> Option<SourceInfo> {
        None
    }
    fn frame(&self, time: Time) -> Result<Arc<Image>>;
    fn gpu_frame(&self, _time: Time, _renderer: &crate::Renderer) -> Result<Option<Arc<GpuFrame>>> {
        Ok(None)
    }
    /// A frame no larger than `target` (rotated width and height), when the source can reduce
    /// during conversion; otherwise the full-size frame. Placement scales either correctly.
    fn gpu_frame_sized(
        &self,
        time: Time,
        renderer: &crate::Renderer,
        _target: Option<[u32; 2]>,
    ) -> Result<Option<Arc<GpuFrame>>> {
        self.gpu_frame(time, renderer)
    }
    /// As [`FrameSource::gpu_frame_sized`] with the Footage node's input colour; only sources
    /// that can reinterpret their code values (video) honour a non-automatic choice.
    fn gpu_frame_with(
        &self,
        time: Time,
        renderer: &crate::Renderer,
        target: Option<[u32; 2]>,
        colour: veylvik_document::media::InputColour,
    ) -> Result<Option<Arc<GpuFrame>>> {
        let _ = colour;
        self.gpu_frame_sized(time, renderer, target)
    }
    /// As [`FrameSource::frame`] with the Footage node's input colour.
    fn frame_with(
        &self,
        time: Time,
        colour: veylvik_document::media::InputColour,
    ) -> Result<Arc<Image>> {
        let _ = colour;
        self.frame(time)
    }
    /// Files whose changes invalidate a playback frame. Unknown/custom sources opt out.
    fn cache_dependencies(&self) -> Option<Vec<std::path::PathBuf>> {
        None
    }
    fn byte_budget(&self) -> u64;
    /// The name the frame at `time` would carry, when the source can tell without
    /// decoding it (see [`Image::named`]); then what a picture is made of can be told
    /// without reading its footage. `target` and `colour` are as for the frame itself.
    fn frame_name(
        &self,
        _time: Time,
        _target: Option<[u32; 2]>,
        _colour: veylvik_document::media::InputColour,
    ) -> Option<u64> {
        None
    }
    /// Whether the names [`FrameSource::frame_name`] gives mean the same frame in every
    /// session (so pictures made of them may be kept between sessions), or only here.
    fn names_last(&self) -> bool {
        true
    }
    /// Whether a frame asked for again is known as the frame given before, for as long
    /// as its content is the same (it is the very frame, or carries the same name:
    /// [`Image::named`]): then a picture made of it can be known again by what it is made
    /// of. A source that makes a new, unnamed frame for every request says no.
    fn steady(&self) -> bool {
        false
    }
}
/// The host supplies immutable images; a later render can supply new content under the same key.
#[derive(Default, Clone)]
pub struct ImageInputs(
    BTreeMap<String, Arc<Image>>,
    BTreeMap<String, Arc<GpuFrame>>,
    BTreeMap<String, Arc<dyn FrameSource>>,
    std::path::PathBuf,
    /// Imported 3D models by file path.
    BTreeMap<String, Arc<veylvik_scene::Model>>,
    /// Where the composition's files may be (see `veylvik_document::access`).
    veylvik_document::access::Reach,
    /// Baked flocks by file path (a Particles node's `bake`).
    BTreeMap<String, Arc<dyn crate::BakedFlock>>,
    /// Gaussian splats by file path (a Gaussian splats node's `file`).
    BTreeMap<String, Arc<veylvik_splat::Splats>>,
);
impl ImageInputs {
    /// Whether both hold exactly the same images, frames, sources and models.
    pub fn same_sources(&self, other: &Self) -> bool {
        self.3 == other.3
            && self.0.len() == other.0.len()
            && self.1.len() == other.1.len()
            && self.2.len() == other.2.len()
            && self
                .0
                .iter()
                .all(|(k, v)| other.0.get(k).is_some_and(|w| Arc::ptr_eq(v, w)))
            && self
                .1
                .iter()
                .all(|(k, v)| other.1.get(k).is_some_and(|w| Arc::ptr_eq(v, w)))
            && self
                .2
                .iter()
                .all(|(k, v)| other.2.get(k).is_some_and(|w| Arc::ptr_eq(v, w)))
            && self.4.len() == other.4.len()
            && self
                .4
                .iter()
                .all(|(k, v)| other.4.get(k).is_some_and(|w| Arc::ptr_eq(v, w)))
            && self.7.len() == other.7.len()
            && self
                .7
                .iter()
                .all(|(k, v)| other.7.get(k).is_some_and(|w| Arc::ptr_eq(v, w)))
            && self.6.len() == other.6.len()
            && self
                .6
                .iter()
                .all(|(k, v)| other.6.get(k).is_some_and(|w| Arc::ptr_eq(v, w)))
    }
    /// Hold an imported model under its file path.
    pub fn insert_model(&mut self, path: impl Into<String>, model: Arc<veylvik_scene::Model>) {
        self.4.insert(path.into(), model);
    }
    pub fn model(&self, path: &str) -> Option<&Arc<veylvik_scene::Model>> {
        self.4.get(path)
    }
    pub fn insert_splats(&mut self, path: impl Into<String>, splats: Arc<veylvik_splat::Splats>) {
        self.7.insert(path.into(), splats);
    }
    /// Gaussian splats read from `path`, when loaded.
    pub fn splats(&self, path: &str) -> Option<&Arc<veylvik_splat::Splats>> {
        self.7.get(path)
    }
    pub fn all_splats(&self) -> &BTreeMap<String, Arc<veylvik_splat::Splats>> {
        &self.7
    }
    pub fn insert_flock(&mut self, path: impl Into<String>, flock: Arc<dyn crate::BakedFlock>) {
        self.6.insert(path.into(), flock);
    }
    /// The baked flock read from `path`, when loaded.
    pub fn flock(&self, path: &str) -> Option<&Arc<dyn crate::BakedFlock>> {
        self.6.get(path)
    }
    pub fn models(&self) -> &BTreeMap<String, Arc<veylvik_scene::Model>> {
        &self.4
    }
    /// The files a cache of rendered frames depends on; None when a source cannot
    /// name its files, so its frames must not be cached.
    /// Whether every source `plan` reads gives the same frame again for the same content
    /// ([`FrameSource::steady`]); stills always do.
    pub fn steady(&self, plan: &crate::Plan) -> bool {
        plan.required_assets().iter().all(|key| {
            self.2
                .get(key.as_ref())
                .is_none_or(|source| source.steady())
        })
    }
    pub fn playback_dependencies(&self) -> Option<Vec<std::path::PathBuf>> {
        let mut paths = Vec::new();
        for source in self.2.values() {
            paths.extend(source.cache_dependencies()?);
        }
        Some(paths)
    }

    /// The folder the composition's relative file names are read from.
    pub fn base_directory(&self) -> &std::path::Path {
        &self.3
    }
    pub fn set_base_directory(&mut self, base: impl Into<std::path::PathBuf>) {
        self.3 = base.into();
    }
    /// Where this composition's files may be read from.
    pub fn set_reach(&mut self, reach: veylvik_document::access::Reach) {
        self.5 = reach;
    }
    pub fn reach(&self) -> &veylvik_document::access::Reach {
        &self.5
    }
    /// The OpenFX plugin bundle a composition names, if it may load it: one installed in
    /// the plugin folders, or one the composition may read like any file (see `set_reach`).
    pub fn resolve_plugin(&self, bundle: &str) -> Result<std::path::PathBuf> {
        let named = veylvik_document::access::Named {
            node: None,
            label: "OpenFX effect".into(),
            name: bundle.to_owned(),
            plugin: true,
        };
        veylvik_document::access::resolve_named(&self.3, &named, &self.5).map_err(error)
    }
    /// The file a colour configuration names, or the built-in it names. Refused when
    /// the composition may not read it (see `set_reach`).
    pub fn resolve_config(&self, config: &str) -> Result<String> {
        if config.starts_with("ocio://") {
            Ok(config.to_owned())
        } else {
            veylvik_document::access::resolve(&self.3, config, &self.5)
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(error)
        }
    }
    /// Declared CPU pixel bytes, counting shared images once.
    pub fn byte_size(&self) -> u64 {
        let mut seen = std::collections::BTreeSet::new();
        self.0
            .values()
            .filter(|image| seen.insert(image.identity()))
            .map(|image| image.byte_size())
            .sum::<u64>()
            + self
                .2
                .values()
                .map(|source| source.byte_budget())
                .sum::<u64>()
    }
    pub fn insert(&mut self, key: impl Into<String>, image: Arc<Image>) {
        let key = key.into();
        self.1.remove(&key);
        self.2.remove(&key);
        self.0.insert(key, image);
    }
    /// Retain a completed frame from the same renderer as a source. Its crop is
    /// presented at the image node's top-left, without packing or pixel readback.
    /// The renderer checks ownership before using it; held allocations remain budgeted.
    pub fn insert_gpu(&mut self, key: impl Into<String>, frame: Arc<GpuFrame>) {
        let key = key.into();
        self.0.remove(&key);
        self.2.remove(&key);
        self.1.insert(key, frame);
    }
    pub fn insert_source(&mut self, key: impl Into<String>, source: Arc<dyn FrameSource>) {
        let key = key.into();
        self.0.remove(&key);
        self.1.remove(&key);
        self.2.insert(key, source);
    }
    pub fn info(&self, key: &str) -> Option<SourceInfo> {
        self.2.get(key).and_then(|s| s.info()).or_else(|| {
            self.get(key).map(|i| SourceInfo {
                width: i.width(),
                height: i.height(),
                duration: None,
                frame_rate: None,
                frames: None,
                description: "Still image".into(),
            })
        })
    }
    pub fn source_budget(&self, key: &str) -> u64 {
        self.2.get(key).map_or_else(
            || self.get(key).map_or(0, |i| i.byte_size()),
            |s| s.byte_budget(),
        )
    }
    pub fn resolve(&self, plan: &crate::Plan, time: Time) -> Result<Self> {
        self.resolve_on(plan, time, None)
    }
    pub(crate) fn resolve_on(
        &self,
        plan: &crate::Plan,
        time: Time,
        renderer: Option<&crate::Renderer>,
    ) -> Result<Self> {
        self.resolve_named(plan, time, renderer, None)
    }
    /// As `resolve_on`. With `names`, footage whose source can name its frame without
    /// decoding it is not decoded: its key is given that name there instead, for telling
    /// what the picture is made of.
    pub(crate) fn resolve_named(
        &self,
        plan: &crate::Plan,
        time: Time,
        renderer: Option<&crate::Renderer>,
        mut names: Option<&mut BTreeMap<String, (u64, bool)>>,
    ) -> Result<Self> {
        let mut result = self.clone();
        let mut decoded_bytes = 0u64;
        // The footage of one frame may take half the renderer's budget, and never less
        // than 256 MiB; going over fails the frame and says by how much.
        let allowed = renderer.map_or(256 * 1024 * 1024, |r| {
            (r.budget_bytes / 2).max(256 * 1024 * 1024)
        });
        let mut sources = 0u32;
        let over = |bytes: u64, sources: u32| {
            error(format!(
                "the footage of this frame needs {} MiB for {sources} sources and {} MiB are allowed (half the GPU budget): use fewer or smaller sources, or raise the GPU budget",
                bytes.div_ceil(1024 * 1024),
                allowed / (1024 * 1024)
            ))
        };
        // Hidden branches (behind a fully transparent blend) get an empty stand-in, not a decode.
        let visible = plan.visible_at(time)?;
        // A node's data may read nodes the plan holds as data only (a Planar track a
        // Paint node follows).
        let everything: std::borrow::Cow<[veylvik_document::Node]> = if plan.light_data.is_empty() {
            std::borrow::Cow::Borrowed(&plan.nodes)
        } else {
            std::borrow::Cow::Owned(plan.nodes.iter().chain(&plan.light_data).cloned().collect())
        };
        for node in &plan.nodes {
            if let Some(data) = veylvik_document::each_node!(&node.operation, n => crate::nodes::RenderNode::data(n, &crate::nodes::Cx { node, nodes: &everything, data: &plan.light_data, width: plan.width, height: plan.height, time, models: Some(self.models()) }))?
            {
                result.insert(crate::plan::data_key(node.id), data);
                continue;
            }
            if let veylvik_document::Operation::Footage(veylvik_document::nodes::Footage {
                timing,
                placement,
                colour,
                ..
            }) = &node.operation
            {
                let source = node.operation.source_key().unwrap_or_default();
                let asset: &str = &source;
                let key = crate::plan::footage_key(node.id);
                if self.contains_key(&key) {
                    continue;
                }
                let info = self.info(asset);
                let target = info.as_ref().and_then(|i| {
                    placed_size(*placement, [i.width, i.height], [plan.width, plan.height])
                });
                let time = timing.source_time(time, info.and_then(|i| i.duration))?;
                let time = time.filter(|_| visible.contains(&node.id));
                let image = if let Some(time) = time {
                    if let Some(source) = self.2.get(asset) {
                        if let Some(names) = names.as_deref_mut()
                            && let Some(name) = source.frame_name(time, target, *colour)
                        {
                            names.insert(key, (name, source.names_last()));
                            continue;
                        }
                        if let Some(renderer) = renderer
                            && let Some(frame) =
                                source.gpu_frame_with(time, renderer, target, *colour)?
                        {
                            decoded_bytes += frame.byte_size();
                            sources += 1;
                            if decoded_bytes > allowed {
                                return Err(over(decoded_bytes, sources));
                            }
                            result.insert_gpu(key, frame);
                            continue;
                        }
                        source.frame_with(time, *colour)?
                    } else {
                        self.get(asset)
                            .cloned()
                            .ok_or_else(|| error(format!("missing footage: {asset}")))?
                    }
                } else {
                    static EMPTY: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new();
                    EMPTY
                        .get_or_init(|| {
                            // Named: nothing is the same nothing in every session.
                            Arc::new(Image::data(1, 1, vec![[0.0; 4]]).expect("valid empty image"))
                        })
                        .clone()
                };
                decoded_bytes += image.byte_size();
                sources += 1;
                if decoded_bytes > allowed {
                    return Err(over(decoded_bytes, sources));
                }
                result.insert(key, image);
            } else if let veylvik_document::Operation::Image(veylvik_document::nodes::Image {
                asset,
            }) = &node.operation
                && let Some(source) = self.2.get(asset)
                && visible.contains(&node.id)
            {
                if let Some(renderer) = renderer
                    && let Some(frame) = source.gpu_frame(time, renderer)?
                {
                    decoded_bytes += frame.byte_size();
                    sources += 1;
                    if decoded_bytes > allowed {
                        return Err(over(decoded_bytes, sources));
                    }
                    result.insert_gpu(asset, frame);
                    continue;
                }
                let image = source.frame(time)?;
                decoded_bytes += image.byte_size();
                sources += 1;
                if decoded_bytes > allowed {
                    return Err(over(decoded_bytes, sources));
                }
                result.insert(asset, image);
            }
        }
        Ok(result)
    }
    pub fn get_gpu(&self, key: &str) -> Option<&Arc<GpuFrame>> {
        self.1.get(key)
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key) || self.1.contains_key(key) || self.2.contains_key(key)
    }
    pub(crate) fn source(&self, key: &str) -> Option<Source<'_>> {
        self.0
            .get(key)
            .map(Source::Cpu)
            .or_else(|| self.1.get(key).map(Source::Gpu))
    }
    pub fn get(&self, key: &str) -> Option<&Arc<Image>> {
        self.0.get(key)
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Source<'a> {
    Cpu(&'a Arc<Image>),
    Gpu(&'a Arc<GpuFrame>),
}
impl Source<'_> {
    pub fn identity(self) -> u64 {
        match self {
            Self::Cpu(image) => image.identity(),
            Self::Gpu(frame) => frame.identity,
        }
    }
    pub fn byte_size(self) -> u64 {
        match self {
            Self::Cpu(image) => image.byte_size(),
            Self::Gpu(frame) => frame.byte_size(),
        }
    }
    pub fn storage_width(self) -> u32 {
        match self {
            Self::Cpu(image) => image.width(),
            Self::Gpu(frame) => frame.width,
        }
    }
    pub fn region(self) -> Region {
        match self {
            Self::Cpu(image) => Region {
                x: 0,
                y: 0,
                width: image.width(),
                height: image.height(),
            },
            Self::Gpu(frame) => frame.region,
        }
    }
}
/// A crop in composition pixels. The initial executor evaluates the whole graph before cropping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl Region {
    pub fn validate(self, width: u32, height: u32) -> Result<()> {
        if self.width == 0
            || self.height == 0
            || self.x.checked_add(self.width).is_none_or(|end| end > width)
            || self
                .y
                .checked_add(self.height)
                .is_none_or(|end| end > height)
        {
            return Err(error(
                "render region must be nonempty and inside the composition",
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy)]
pub struct RenderRequest {
    pub time: Time,
    pub region: Option<Region>,
    /// Films every Render scene through this camera instead of its own: the
    /// editor's free view while navigating a scene. Never set for output renders.
    pub scene_view: Option<veylvik_scene::Camera>,
    /// Shows every Render scene as a map of its lights' reflections, each light in a
    /// colour of its own, instead of the picture: the editor's view for placing lights.
    /// Never set for output renders.
    pub scene_reflections: bool,
    /// Draws volumes from their densities baked into a grid instead of working the
    /// noise out at every step: much quicker, the finest wisps a little softer. The
    /// editor's viewer and its playback; never set for output renders.
    pub scene_quick: bool,
    /// With `scene_quick`: volumes are also stepped through at half the resolution and
    /// brought back up along the solids' edges. The editor's viewer while something is
    /// dragged (scrubbing, a slider, the 3D view); never kept for playback.
    pub scene_rough: bool,
}
impl RenderRequest {
    pub fn full(time: Time) -> Self {
        Self {
            time,
            region: None,
            scene_view: None,
            scene_reflections: false,
            scene_quick: false,
            scene_rough: false,
        }
    }
}
pub struct RenderedFrame {
    pub region: Region,
    pub pixels: Vec<[f32; 4]>,
}

/// Completed, immutable scene-linear RGBA32F output on the renderer's device.
/// Retain this handle until all GPU consumers have completed their submissions.
/// Dropping it releases its allocation; it is never recycled as an intermediate.
/// A crop describes a view into the full-size buffer, not a packed allocation.
#[derive(Clone)]
pub struct GpuFrame {
    pub(crate) flow_report: Option<crate::flow::FlowReport>,
    pub(crate) identity: u64,
    pub(crate) storage: Arc<crate::pool::PinnedBuffer>,
    pub(crate) owner: Arc<DeviceIdentity>,
    pub(crate) region: Region,
    pub(crate) width: u32,
    pub(crate) height: u32,
}
pub(crate) struct DeviceIdentity;
impl GpuFrame {
    /// As [`Image::named`], for a frame on the graphics card.
    pub fn named(mut self, name: u64) -> Self {
        self.identity = name | NAMED;
        self
    }
    /// Carry a flow report on a frame rebuilt from stored pixels.
    pub fn set_flow_report(&mut self, report: Option<crate::flow::FlowReport>) {
        self.flow_report = report;
    }
    pub fn flow_report(&self) -> Option<crate::flow::FlowReport> {
        self.flow_report
    }
    pub fn region(&self) -> Region {
        self.region
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    /// Read-only storage buffer of row-major premultiplied `[f32; 4]` pixels.
    /// Use only with this renderer's device. Do not destroy or modify the buffer.
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.storage.buffer
    }
    pub fn byte_size(&self) -> u64 {
        self.width as u64 * self.height as u64 * 16
    }
}

/// Size to decode footage at for its placement on a `canvas`: never larger than the source,
/// and `None` when the placement needs native pixels or no reduction is possible.
pub(crate) fn placed_size(
    placement: veylvik_document::media::Placement,
    source: [u32; 2],
    canvas: [u32; 2],
) -> Option<[u32; 2]> {
    use veylvik_document::media::Placement;
    let [sw, sh] = source.map(f64::from);
    let [cw, ch] = canvas.map(f64::from);
    let (sx, sy) = match placement {
        Placement::Fit => {
            let s = (cw / sw).min(ch / sh);
            (s, s)
        }
        Placement::Fill => {
            let s = (cw / sw).max(ch / sh);
            (s, s)
        }
        Placement::Stretch => (cw / sw, ch / sh),
        Placement::Original | Placement::Legacy => return None,
    };
    let size = [
        (sw * sx.min(1.)).ceil() as u32,
        (sh * sy.min(1.)).ceil() as u32,
    ];
    (size != source && size.iter().all(|&v| v > 0)).then_some(size)
}

#[cfg(test)]
mod placement_tests {
    use super::placed_size;
    use veylvik_document::media::Placement;
    #[test]
    fn footage_decodes_at_the_size_its_placement_needs() {
        let phone = [2160, 3840];
        assert_eq!(
            placed_size(Placement::Fill, phone, [1080, 1920]),
            Some([1080, 1920])
        );
        // Fill covers the canvas, so a wider canvas keeps more source height.
        assert_eq!(
            placed_size(Placement::Fill, phone, [1920, 1080]),
            Some([1920, 3414])
        );
        assert_eq!(
            placed_size(Placement::Fit, phone, [1920, 1080]),
            Some([608, 1080])
        );
        assert_eq!(
            placed_size(Placement::Stretch, phone, [1920, 1080]),
            Some([1920, 1080])
        );
        // Native pixels are kept, and nothing is ever decoded larger than the source.
        assert_eq!(placed_size(Placement::Original, phone, [1080, 1920]), None);
        assert_eq!(placed_size(Placement::Legacy, phone, [1080, 1920]), None);
        assert_eq!(
            placed_size(Placement::Fill, [1280, 720], [3840, 2160]),
            None
        );
    }
}
