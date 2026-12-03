//! Volumes' densities in one grid (volume.wgsl's `medium_grid`): each volume read from a file has a slab holding its file's grid, in every render; for the viewer's quick look each noisy volume also has a slab of voxels shaped like its box (about as fine along every side), baked again only when its shape, noise or drift changes, so a ray's steps read the grid instead of working out layers of noise each time (output renders and path tracing work the noise out in full). Slabs lie one after another along z.
use crate::{Engine, error};
use veylvik_render::Result;
use veylvik_trace::{Medium, Slab};

/// The most voxels the whole grid may hold, its unused corners counted (4 bytes each:
/// 128 MiB).
pub(crate) const VOXELS_MOST: u64 = 32 * 1024 * 1024;
/// The most voxels one volume's slab may hold.
const SLAB_MOST: u64 = 16 * 1024 * 1024;
/// The deepest a grid may be (slabs one after another along z), and the most voxels a
/// slab may have along a side (the packing's ten bits).
const DEPTH_MOST: u32 = 2048;
const SIDE_MOST: u32 = 1023;

/// The grid as it is now: its texture, its slabs, and what each slab holds.
pub(crate) struct Grid {
    texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    slabs: Vec<Slab>,
    keys: Vec<Option<u64>>,
}
/// Voxels need be no finer than half the finest layer of a medium's noise is across.
const LAYERS: i32 = 6;
/// Slabs for volumes of these sizes (pixels along x, y and z) and noise sizes: each shaped
/// like its box with voxels about as long every way, as fine as its coarse layers need
/// and the budgets allow; and the grid's size.
/// A volume wanting a slab: its size, its noise size, and the cells of a file's grid.
pub(crate) type Wants = ([f32; 3], f32, Option<[u32; 3]>);
pub(crate) fn layout(volumes: &[Wants]) -> (Vec<Slab>, [u32; 3]) {
    let count = volumes.len().max(1) as u64;
    let mut budget = (VOXELS_MOST / count).min(SLAB_MOST) as f64;
    loop {
        let mut z = 0;
        let slabs: Vec<Slab> = volumes
            .iter()
            .map(|&(size, noise_size, fixed)| {
                // A file's grid keeps its own cells.
                if let Some(cells) = fixed {
                    let slab = Slab {
                        z,
                        cells: cells.map(|c| c.clamp(1, SIDE_MOST)),
                    };
                    z += slab.cells[2];
                    return slab;
                }
                let size = size.map(|s| s.max(1.0) as f64);
                let needed = f64::from(noise_size.max(1.0)) / (2.0 * 2.03f64.powi(LAYERS - 1));
                let voxel = (size[0] * size[1] * size[2] / budget).cbrt().max(needed);
                let cells = size.map(|s| ((s / voxel).round() as u32).clamp(4, SIDE_MOST));
                let slab = Slab { z, cells };
                z += cells[2];
                slab
            })
            .collect();
        let extent = [
            slabs.iter().map(|s| s.cells[0]).max().unwrap_or(1),
            slabs.iter().map(|s| s.cells[1]).max().unwrap_or(1),
            z.max(1),
        ];
        let voxels = extent.iter().map(|&v| u64::from(v)).product::<u64>();
        if (voxels <= VOXELS_MOST && extent[2] <= DEPTH_MOST) || budget < 64.0 {
            return (slabs, extent);
        }
        budget *= 0.8;
    }
}
/// What decides a medium's baked densities: its size and shape, its fade and noise, its
/// slab, and where its noise has drifted to (not its density, colours, glow or placing,
/// which apply after the grid is read).
fn key(m: &Medium, slab: Slab) -> u64 {
    let mut words: Vec<u32> = vec![slab.z, m.shape as u32, m.seed];
    words.extend(slab.cells);
    words.extend(m.size.map(f32::to_bits));
    words.extend(m.drift.map(f32::to_bits));
    words.extend(
        [
            m.softness,
            m.noise,
            m.noise_size,
            m.detail,
            m.wisps,
            m.swirl,
            m.swirl_falloff,
            m.coverage,
            m.ragged,
            m.hollow,
            m.arms as f32,
            m.arm_pitch,
            m.arm_width,
            m.between_arms,
        ]
        .map(f32::to_bits),
    );
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    veylvik_render::fnv(&bytes, 0x005e_ed0f_9a1d)
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Bake {
    medium: u32,
    pad: [u32; 3],
}
impl Engine {
    fn bake_pipeline(&self, device: &wgpu::Device) -> &wgpu::ComputePipeline {
        self.bake_pass.get_or_init(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("3D volume grid"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "{}\n{}",
                        veylvik_trace::VOLUME_WGSL,
                        include_str!("volume_bake.wgsl")
                    )
                    .into(),
                ),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("3D volume grid"),
                layout: None,
                module: &module,
                entry_point: Some("bake_medium"),
                compilation_options: Default::default(),
                cache: None,
            })
        })
    }
    /// A one-voxel grid, for scenes with nothing to bake (every binding must be filled).
    pub(crate) fn empty_grid(&self, device: &wgpu::Device) -> wgpu::TextureView {
        self.empty_grid
            .get_or_init(|| grid_texture(device, [1, 1, 1]).create_view(&Default::default()))
            .clone()
    }
    /// The scene's volumes packed for the shared WGSL, each noisy one given its slab of
    /// the grid (baked now if what it holds is out of date, in `encoder` before anything
    /// reads it), and the grid.
    pub(crate) fn media(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &veylvik_scene::Scene,
        quick: bool,
    ) -> Result<(
        Vec<[[f32; 4]; veylvik_trace::MEDIUM_VEC4S]>,
        wgpu::TextureView,
    )> {
        let mut media: Vec<(Medium, Option<std::sync::Arc<veylvik_scene::VolumeGrid>>)> =
            Vec::new();
        for v in &scene.volumes {
            let medium = crate::volumes::medium(v);
            if medium.packed().is_none() {
                continue;
            }
            let grid = match v.grid {
                Some(id) => Some(
                    veylvik_scene::volume_grid_by_id(id)
                        .ok_or_else(|| error("a volume's file grid is no longer read"))?,
                ),
                None => None,
            };
            media.push((medium, grid));
        }
        if media.len() > 64 {
            return Err(error("a scene may hold at most 64 volumes"));
        }
        let baking = quick && self.bake_volumes.load(std::sync::atomic::Ordering::Relaxed);
        // Those given a slab: every volume read from a file, and noisy ones when baking.
        let noisy: Vec<usize> = (0..media.len())
            .filter(|&i| media[i].1.is_some() || (baking && media[i].0.noise > 0.0))
            .collect();
        if noisy.is_empty() {
            let packed = media.iter().filter_map(|m| m.0.packed()).collect();
            return Ok((packed, self.empty_grid(device)));
        }
        let volumes: Vec<Wants> = noisy
            .iter()
            .map(|&i| {
                let (m, grid) = &media[i];
                (m.size, m.noise_size, grid.as_ref().map(|g| g.cells))
            })
            .collect();
        let (slabs, extent) = layout(&volumes);
        let mut kept = self
            .volume_grid
            .lock()
            .map_err(|_| error("volume grid lock poisoned"))?;
        if kept.as_ref().is_none_or(|g| g.slabs != slabs) {
            let texture = grid_texture(device, extent);
            *kept = Some(Grid {
                view: texture.create_view(&Default::default()),
                texture,
                keys: vec![None; slabs.len()],
                slabs: slabs.clone(),
            });
        }
        let grid = kept.as_mut().expect("made above");
        for (slab, &i) in slabs.iter().zip(&noisy) {
            media[i].0.field = Some(*slab);
        }
        let packed: Vec<[[f32; 4]; veylvik_trace::MEDIUM_VEC4S]> =
            media.iter().filter_map(|m| m.0.packed()).collect();
        let stale: Vec<(usize, usize, u64)> = noisy
            .iter()
            .enumerate()
            .map(|(slot, &i)| {
                let k = match &media[i].1 {
                    Some(file) => file.id ^ u64::from(slabs[slot].z).rotate_left(40),
                    None => key(&media[i].0, slabs[slot]),
                };
                (slot, i, k)
            })
            .filter(|&(slot, _, k)| grid.keys[slot] != Some(k))
            .collect();
        // A file's grid is copied in as it is.
        for &(slot, i, k) in &stale {
            let Some(file) = &media[i].1 else { continue };
            let slab = slabs[slot];
            if file.values.len() as u64 != slab.cells.iter().map(|&c| u64::from(c)).product::<u64>()
            {
                return Err(error("a volume's file grid does not fit its slab"));
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &grid.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: slab.z,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&file.values),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(slab.cells[0] * 4),
                    rows_per_image: Some(slab.cells[1]),
                },
                wgpu::Extent3d {
                    width: slab.cells[0],
                    height: slab.cells[1],
                    depth_or_array_layers: slab.cells[2],
                },
            );
            grid.keys[slot] = Some(k);
        }
        let stale: Vec<(usize, usize, u64)> = stale
            .into_iter()
            .filter(|&(_, i, _)| media[i].1.is_none())
            .collect();
        if !stale.is_empty() {
            let pipeline = self.bake_pipeline(device);
            let flat: Vec<[f32; 4]> = packed.iter().flatten().copied().collect();
            let media_buffer = veylvik_render::filled(
                device,
                queue,
                "3D media to bake",
                bytemuck::cast_slice(&flat),
                wgpu::BufferUsages::STORAGE,
            )?;
            let grid_view = grid.texture.create_view(&Default::default());
            let noise = self
                .noise
                .get_or_init(|| veylvik_trace::NoiseLattice::new(device, queue));
            for &(slot, i, k) in &stale {
                let uniform = veylvik_render::filled(
                    device,
                    queue,
                    "3D volume grid",
                    bytemuck::bytes_of(&Bake {
                        medium: i as u32,
                        pad: [0; 3],
                    }),
                    wgpu::BufferUsages::UNIFORM,
                )?;
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("3D volume grid"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: media_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&grid_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&noise.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Sampler(&noise.sampler),
                        },
                    ],
                });
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("3D volume grid"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &bind, &[]);
                let [x, y, z] = slabs[slot].cells.map(|c| c.div_ceil(4));
                pass.dispatch_workgroups(x, y, z);
                grid.keys[slot] = Some(k);
            }
        }
        Ok((packed, grid.view.clone()))
    }
    /// The volumes' noise table, made the first time a volume is drawn.
    pub(crate) fn noise(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> &veylvik_trace::NoiseLattice {
        self.noise
            .get_or_init(|| veylvik_trace::NoiseLattice::new(device, queue))
    }
    /// What the grid holds on the card, in bytes.
    pub(crate) fn grid_bytes(&self) -> u64 {
        self.volume_grid
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref().map(|g| {
                    let s = g.texture.size();
                    u64::from(s.width)
                        * u64::from(s.height)
                        * u64::from(s.depth_or_array_layers)
                        * 4
                })
            })
            .unwrap_or(0)
    }
    /// Lets the grid go (memory is short); it is made again when next needed.
    pub(crate) fn release_grid(&self) {
        if let Ok(mut g) = self.volume_grid.lock() {
            *g = None;
        }
    }
}
fn grid_texture(device: &wgpu::Device, [width, height, depth]: [u32; 3]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("3D volume grid"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: depth,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slabs_follow_their_boxes_and_the_grid_stays_within_its_budgets() {
        // A huge noise needs no fine voxels.
        let (slabs, _) = layout(&[([1700.0, 1000.0, 900.0], 30000.0, None)]);
        let voxel = 1700.0 / slabs[0].cells[0] as f32;
        assert!(voxel > 400.0, "{voxel}");
        // A long thin dust lane gets long thin slabs: voxels about as long every way.
        let (slabs, _) = layout(&[([2400.0, 520.0, 500.0], 20.0, None)]);
        let c = slabs[0].cells;
        let voxel = [
            2400.0 / c[0] as f32,
            520.0 / c[1] as f32,
            500.0 / c[2] as f32,
        ];
        assert!(
            voxel.iter().all(|v| (v - voxel[0]).abs() < 0.15 * voxel[0]),
            "{voxel:?}"
        );
        for count in 1..=64usize {
            let volumes: Vec<Wants> = (0..count)
                .map(|i| {
                    (
                        [600.0 + 97.0 * i as f32, 400.0, 300.0 + 31.0 * i as f32],
                        5.0,
                        None,
                    )
                })
                .collect();
            let (slabs, extent) = layout(&volumes);
            let voxels = extent.iter().map(|&v| u64::from(v)).product::<u64>();
            assert!(
                voxels <= VOXELS_MOST && extent[2] <= DEPTH_MOST,
                "{count}: {extent:?}"
            );
            // Slabs lie one after another without overlapping.
            let mut z = 0;
            for s in &slabs {
                assert_eq!(s.z, z);
                assert!(s.cells.iter().all(|&n| (4..=SIDE_MOST).contains(&n)));
                z += s.cells[2];
            }
        }
    }
}
