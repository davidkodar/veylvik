//! Reading a NanoVDB file's density grid (float, uncompressed) into a dense grid of at most 256 cells a side for a Volume node: every offset is checked against the file, every count against a bound, so a damaged or hostile file is refused, never read past.
use std::sync::Arc;
use veylvik_scene::VolumeGrid;

/// The most cells a side of the dense grid made of a file's grid; larger grids are
/// averaged down by whole voxels.
pub const SIDE_MOST: u32 = 256;
/// The most a file may hold.
pub const FILE_MOST: u64 = 2 << 30;
/// Grids span at most this many voxels a side.
const SPAN_MOST: i64 = 1 << 20;
/// The most voxels the tiles of a grid may make us visit.
const VISITS_MOST: u64 = 1 << 29;

const MAGIC_OLD: u64 = 0x3042_4456_6f6e_614e; // "NanoVDB0"
const MAGIC_GRID: u64 = 0x3142_4456_6f6e_614e; // "NanoVDB1"
const MAGIC_FILE: u64 = 0x3242_4456_6f6e_614e; // "NanoVDB2"
/// Bytes of a grid's header, of a file's header and of the metadata for each grid in it.
const GRID_HEADER: usize = 672;
const FILE_HEADER: usize = 16;
const META: usize = 176;
/// A float grid's nodes (PNanoVDB's constants for its grid type 1): their sizes, and where
/// their tables start.
const LEAF_SIZE: usize = 2144;
const LEAF_TABLE: usize = 96;
const LOWER_SIZE: usize = 33856;
const LOWER_TABLE: usize = 1088;
const LOWER_CHILDREN: usize = 544;
const UPPER_SIZE: usize = 270400;
const UPPER_TABLE: usize = 8256;
const UPPER_CHILDREN: usize = 4128;
const MASKS: usize = 32;

fn error(text: impl Into<String>) -> Box<dyn std::error::Error> {
    format!("NanoVDB: {}", text.into()).into()
}
struct Bytes<'a>(&'a [u8]);
impl Bytes<'_> {
    fn get<const N: usize>(&self, at: usize) -> crate::Result<[u8; N]> {
        at.checked_add(N)
            .and_then(|end| self.0.get(at..end))
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| error("the file ends early (damaged?)"))
    }
    fn u16(&self, at: usize) -> crate::Result<u16> {
        Ok(u16::from_le_bytes(self.get(at)?))
    }
    fn u32(&self, at: usize) -> crate::Result<u32> {
        Ok(u32::from_le_bytes(self.get(at)?))
    }
    fn u64(&self, at: usize) -> crate::Result<u64> {
        Ok(u64::from_le_bytes(self.get(at)?))
    }
    fn i32(&self, at: usize) -> crate::Result<i32> {
        Ok(i32::from_le_bytes(self.get(at)?))
    }
    fn f32(&self, at: usize) -> crate::Result<f32> {
        Ok(f32::from_le_bytes(self.get(at)?))
    }
    /// Bit `n` of the mask at `at`.
    fn bit(&self, at: usize, n: usize) -> crate::Result<bool> {
        Ok(self.u64(at + (n >> 6) * 8)? >> (n & 63) & 1 == 1)
    }
}
/// The grids a file holds: each one's name and bytes.
fn grids(bytes: &[u8]) -> crate::Result<Vec<(String, &[u8])>> {
    let b = Bytes(bytes);
    let magic = b.u64(0)?;
    let mut out = Vec::new();
    if magic == MAGIC_GRID {
        // Raw grids, one after another.
        let mut at = 0usize;
        while at < bytes.len() && out.len() < 64 {
            let size = usize::try_from(b.u64(at + 32)?).map_err(|_| error("a grid too large"))?;
            let grid = at
                .checked_add(size)
                .and_then(|end| bytes.get(at..end))
                .filter(|_| size >= GRID_HEADER)
                .ok_or_else(|| error("a grid's size is past the file's end"))?;
            let name = grid[40..296].split(|&c| c == 0).next().unwrap_or_default();
            out.push((String::from_utf8_lossy(name).into_owned(), grid));
            at += size;
        }
        return Ok(out);
    }
    if magic != MAGIC_OLD && magic != MAGIC_FILE {
        return Err(error("this is not a NanoVDB file"));
    }
    // Segments: a header, then each grid's metadata and name, then the grids.
    let mut at = 0usize;
    while at + FILE_HEADER <= bytes.len() && out.len() < 64 {
        if !matches!(b.u64(at)?, MAGIC_OLD | MAGIC_FILE) {
            break;
        }
        let count = usize::from(b.u16(at + 12)?);
        if b.u16(at + 14)? != 0 {
            return Err(error(
                "the file is compressed (Zip or Blosc), which is not read yet: save it uncompressed",
            ));
        }
        at += FILE_HEADER;
        let mut entries = Vec::new();
        for _ in 0..count {
            let size = usize::try_from(b.u64(at + 8)?).map_err(|_| error("a grid too large"))?;
            let name_size = b.u32(at + 136)? as usize;
            if name_size > 4096 {
                return Err(error("a grid's name is too long"));
            }
            let name =
                b.0.get(at + META..at + META + name_size)
                    .ok_or_else(|| error("the file ends early (damaged?)"))?;
            let name = name.split(|&c| c == 0).next().unwrap_or_default();
            entries.push((String::from_utf8_lossy(name).into_owned(), size));
            at += META + name_size;
        }
        for (name, size) in entries {
            let grid = at
                .checked_add(size)
                .and_then(|end| bytes.get(at..end))
                .ok_or_else(|| error("a grid's size is past the file's end"))?;
            out.push((name, grid));
            at += size;
        }
    }
    Ok(out)
}
/// Densities of a grid, sparse: each run is a cube of `side` voxels from `at` holding
/// one value, or (side 8) a leaf's 512 values.
enum Run {
    Leaf([i32; 3], usize),
    Tile([i32; 3], i32, f32),
}
/// The grid named "density", or else the first float grid, made dense.
pub fn read(bytes: &[u8]) -> crate::Result<VolumeGrid> {
    if bytes.len() as u64 > FILE_MOST {
        return Err(error("the file is larger than 2 GiB"));
    }
    let all = grids(bytes)?;
    if all.is_empty() {
        return Err(error("the file holds no grid"));
    }
    let is_float = |g: &[u8]| Bytes(g).u32(636).is_ok_and(|t| t == 1);
    let (_, grid) = all
        .iter()
        .find(|(name, g)| name == "density" && is_float(g))
        .or_else(|| all.iter().find(|(_, g)| is_float(g)))
        .ok_or_else(|| {
            let kinds: Vec<String> = all
                .iter()
                .map(|(name, g)| format!("{name} (type {})", Bytes(g).u32(636).unwrap_or(0)))
                .collect();
            error(format!(
                "no grid of plain floats (type 1) in it, only {}: save the density as 32-bit floats, not quantised",
                kinds.join(", ")
            ))
        })?;
    let g = Bytes(grid);
    if !matches!(g.u64(0)?, MAGIC_GRID | MAGIC_OLD) {
        return Err(error("a grid's header is damaged"));
    }
    let major = g.u32(16)? >> 21;
    if major != 32 {
        return Err(error(format!("version {major} grids are not read (32 is)")));
    }
    let tree = GRID_HEADER;
    let node = |level: usize| -> crate::Result<(usize, usize)> {
        let offset = usize::try_from(g.u64(tree + level * 8)?).map_err(|_| error("damaged"))?;
        let count = g.u32(tree + 32 + level * 4)? as usize;
        Ok((tree + offset, count))
    };
    let (leaves, leaf_count) = node(0)?;
    let (lowers, lower_count) = node(1)?;
    let (uppers, upper_count) = node(2)?;
    let within = |start: usize, count: usize, size: usize| {
        count
            .checked_mul(size)
            .and_then(|n| n.checked_add(start))
            .is_some_and(|end| end <= grid.len())
    };
    if !within(leaves, leaf_count, LEAF_SIZE)
        || !within(lowers, lower_count, LOWER_SIZE)
        || !within(uppers, upper_count, UPPER_SIZE)
    {
        return Err(error("its nodes reach past the grid's end (damaged?)"));
    }
    let origin = |at: usize, mask: i32| -> crate::Result<[i32; 3]> {
        Ok([
            g.i32(at)? & !mask,
            g.i32(at + 4)? & !mask,
            g.i32(at + 8)? & !mask,
        ])
    };
    let mut runs = Vec::new();
    for k in 0..leaf_count {
        let at = leaves + k * LEAF_SIZE;
        runs.push(Run::Leaf(origin(at, 7)?, at));
    }
    // Tiles: a whole child's worth of one value where a node has no child.
    let mut tiles = |base: usize,
                     count: usize,
                     size: usize,
                     mask: i32,
                     bits: u32,
                     side: i32,
                     children: usize,
                     table: usize|
     -> crate::Result<()> {
        let n_most = 1usize << (3 * bits);
        for k in 0..count {
            let at = base + k * size;
            let o = origin(at, mask)?;
            for n in 0..n_most {
                if g.bit(at + MASKS, n)? && !g.bit(at + children, n)? {
                    let value = g.f32(at + table + n * 8)?;
                    if value != 0.0 {
                        let m = (1usize << bits) - 1;
                        let c = [(n >> (2 * bits)) & m, (n >> bits) & m, n & m]
                            .map(|c| c as i32 * side);
                        runs.push(Run::Tile(
                            [o[0] + c[0], o[1] + c[1], o[2] + c[2]],
                            side,
                            value,
                        ));
                    }
                }
            }
        }
        Ok(())
    };
    tiles(
        lowers,
        lower_count,
        LOWER_SIZE,
        127,
        4,
        8,
        LOWER_CHILDREN,
        LOWER_TABLE,
    )?;
    tiles(
        uppers,
        upper_count,
        UPPER_SIZE,
        4095,
        5,
        128,
        UPPER_CHILDREN,
        UPPER_TABLE,
    )?;
    // The span of what it holds.
    let mut lo = [i64::MAX; 3];
    let mut hi = [i64::MIN; 3];
    let mut grow = |p: [i32; 3], side: i32| {
        for a in 0..3 {
            lo[a] = lo[a].min(i64::from(p[a]));
            hi[a] = hi[a].max(i64::from(p[a]) + i64::from(side) - 1);
        }
    };
    let leaf_value = |at: usize, n: usize| g.f32(at + LEAF_TABLE + n * 4);
    for run in &runs {
        match run {
            Run::Leaf(o, at) => {
                for n in 0..512 {
                    if g.bit(at + 16, n)? && leaf_value(*at, n)? != 0.0 {
                        grow(
                            [
                                o[0] + (n >> 6) as i32,
                                o[1] + ((n >> 3) & 7) as i32,
                                o[2] + (n & 7) as i32,
                            ],
                            1,
                        );
                    }
                }
            }
            Run::Tile(o, side, _) => grow(*o, *side),
        }
    }
    if lo[0] > hi[0] {
        return Err(error("its density grid is empty"));
    }
    let span = [0, 1, 2].map(|a| hi[a] - lo[a] + 1);
    if span.iter().any(|&s| s > SPAN_MOST) {
        return Err(error("its grid spans more than a million voxels a side"));
    }
    let step = span
        .iter()
        .map(|&s| (s + i64::from(SIDE_MOST) - 1) / i64::from(SIDE_MOST))
        .max()
        .unwrap_or(1)
        .max(1);
    let cells = span.map(|s| ((s + step - 1) / step) as u32);
    let mut values = vec![0.0f32; cells.iter().map(|&c| c as usize).product()];
    let share = 1.0 / (step * step * step) as f32;
    // Index j points up; the grid's rows run top first.
    let mut add = |p: [i64; 3], value: f32| {
        let c = [0, 1, 2].map(|a| ((p[a] - lo[a]) / step) as usize);
        let y = cells[1] as usize - 1 - c[1];
        values[c[0] + cells[0] as usize * (y + cells[1] as usize * c[2])] += value * share;
    };
    let mut visits = 0u64;
    for run in &runs {
        match run {
            Run::Leaf(o, at) => {
                for n in 0..512 {
                    if g.bit(at + 16, n)? {
                        let v = leaf_value(*at, n)?;
                        if v != 0.0 && v.is_finite() {
                            add(
                                [
                                    i64::from(o[0]) + (n >> 6) as i64,
                                    i64::from(o[1]) + ((n >> 3) & 7) as i64,
                                    i64::from(o[2]) + (n & 7) as i64,
                                ],
                                v,
                            );
                        }
                    }
                }
            }
            Run::Tile(o, side, v) => {
                visits += (*side as u64).pow(3);
                if visits > VISITS_MOST {
                    return Err(error("its grid holds too many voxels in tiles"));
                }
                if !v.is_finite() {
                    continue;
                }
                for i in 0..*side {
                    for j in 0..*side {
                        for k in 0..*side {
                            add(
                                [
                                    i64::from(o[0] + i),
                                    i64::from(o[1] + j),
                                    i64::from(o[2] + k),
                                ],
                                *v,
                            );
                        }
                    }
                }
            }
        }
    }
    let mut words: Vec<u8> = cells.iter().flat_map(|c| c.to_le_bytes()).collect();
    words.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    Ok(VolumeGrid {
        id: veylvik_render::fnv(&words, 0x0076_d6b0),
        cells,
        voxels: span.map(|s| s as u32),
        values,
    })
}
/// Reads the file at `path` (see [`read`]).
pub fn open(path: &std::path::Path) -> crate::Result<Arc<VolumeGrid>> {
    let size = std::fs::metadata(path)?.len();
    if size > FILE_MOST {
        return Err(error("the file is larger than 2 GiB"));
    }
    Ok(Arc::new(read(&std::fs::read(path)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_density_grid_made_by_nanovdb_is_read_upright_and_whole() {
        // 24 x 16 x 8 voxels, 0.25 at the bottom row rising to 1 at the top (made with
        // NanoVDB's own tools: tests/fixtures/nvdb/make.cpp).
        let bytes = include_bytes!("../tests/fixtures/nvdb/ramp.nvdb");
        let grid = read(bytes).unwrap();
        assert_eq!(grid.cells, [24, 16, 8]);
        assert_eq!(grid.voxels, [24, 16, 8]);
        let at = |x: usize, y: usize, z: usize| grid.values[x + 24 * (y + 16 * z)];
        assert!(
            (at(5, 0, 3) - 1.0).abs() < 1e-6,
            "top row first: {}",
            at(5, 0, 3)
        );
        assert!((at(5, 15, 3) - 0.25).abs() < 1e-6, "{}", at(5, 15, 3));
        assert!((at(23, 8, 7) - (0.25 + 0.75 * 7.0 / 15.0)).abs() < 1e-6);
        // Damaged: cut short, or a node count past the end.
        for cut in [10, 200, 700, bytes.len() / 2, bytes.len() - 1] {
            assert!(read(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut broken = bytes.to_vec();
        let leaf_count = 16 + 176 + 8 + 672 + 32;
        broken[leaf_count..leaf_count + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&broken).is_err());
        assert!(read(b"not a NanoVDB file at all").is_err());
    }
}
