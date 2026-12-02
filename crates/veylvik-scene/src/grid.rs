//! Volume grids read from files (NanoVDB), kept by file name as io reads them, as bakes are: a Volume node naming a file fills its box with the grid's densities.
use std::sync::{Arc, Mutex};

/// A grid of densities filling a volume's box: `cells` across (x), down (y, top first)
/// and deep (z, far first), x fastest; `voxels` is how many voxels of the file it spans
/// along each side, and `id` names what it holds (the same id: the same densities).
pub struct VolumeGrid {
    pub cells: [u32; 3],
    pub voxels: [u32; 3],
    pub values: Vec<f32>,
    pub id: u64,
}
impl std::fmt::Debug for VolumeGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VolumeGrid({:?}, {:016x})", self.cells, self.id)
    }
}
/// At most this many grids are kept read.
const KEPT: usize = 16;
static GRIDS: Mutex<Vec<(String, Arc<VolumeGrid>)>> = Mutex::new(Vec::new());
/// Keeps the grid read from the file `name`, in place of one read from it before.
pub fn keep_volume_grid(name: &str, grid: Arc<VolumeGrid>) {
    if let Ok(mut kept) = GRIDS.lock() {
        kept.retain(|g| g.0 != name);
        kept.push((name.to_owned(), grid));
        let over = kept.len().saturating_sub(KEPT);
        kept.drain(..over);
    }
}
/// The grid read from the file `name`, once read.
pub fn volume_grid(name: &str) -> Option<Arc<VolumeGrid>> {
    let kept = GRIDS.lock().ok()?;
    kept.iter().find(|g| g.0 == name).map(|g| g.1.clone())
}
/// The kept grid holding `id`.
pub fn volume_grid_by_id(id: u64) -> Option<Arc<VolumeGrid>> {
    let kept = GRIDS.lock().ok()?;
    kept.iter().find(|g| g.1.id == id).map(|g| g.1.clone())
}
