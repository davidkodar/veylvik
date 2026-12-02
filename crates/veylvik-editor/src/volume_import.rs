//! Choosing a NanoVDB file for a Volume node: picked with the desktop portal, read off the UI thread, then the node takes its path (and its box the file's proportions) as one undo step.
use crate::{Studio, files, files::Completed};
use std::path::PathBuf;
use std::sync::Arc;
use veylvik_document::{Command, NodeId, Operation};

/// A grid read for a node, to apply on the UI thread.
pub struct Chosen {
    node: NodeId,
    path: PathBuf,
    grid: Arc<veylvik_scene::VolumeGrid>,
}
impl Studio {
    /// Ask for a NanoVDB file for the selected Volume node and read it.
    pub(crate) fn choose_volume_file(&mut self) {
        if self.files.busy() || !self.apply_draft() {
            return;
        }
        let node = self.project.selected;
        let (folder, session, revision) = (
            self.project.base.clone(),
            self.project.session,
            self.project.document.revision(),
        );
        let result = self.files.start(move || {
            let Some(path) = files::select(files::Choice::Volume, &folder, "")? else {
                return Ok(Completed::cancelled());
            };
            let path = path.canonicalize().map_err(|e| e.to_string())?;
            let grid = veylvik_io::nvdb::open(&path).map_err(|e| e.to_string())?;
            let chosen = Chosen { node, path, grid };
            Ok(
                Completed::then(move |s, _| s.volume_file_chosen(chosen)).unless_changed(
                    session,
                    revision,
                    "The project changed while reading the volume; choose it again.",
                ),
            )
        });
        self.file_started(result);
    }
    pub(crate) fn volume_file_chosen(&mut self, chosen: Chosen) {
        let Some(path) = chosen.path.to_str().map(str::to_owned) else {
            return self.fail("The file's path is not UTF-8");
        };
        let Some(mut node) = self
            .project
            .document
            .snapshot()
            .nodes
            .get(&chosen.node)
            .cloned()
        else {
            return;
        };
        let Operation::Volume3d(v) = &mut node.operation else {
            return;
        };
        v.file = path.clone();
        fit_to_grid(v, &chosen.grid);
        if node.label == veylvik_document::nodes::VOLUME_3D.label
            && let Some(stem) = chosen.path.file_stem()
        {
            node.label = stem.to_string_lossy().into_owned();
        }
        let [x, y, z] = chosen.grid.voxels;
        self.project.allow_added(std::path::Path::new(&path));
        veylvik_scene::keep_volume_grid(&path, chosen.grid);
        match self.project.apply(&[Command::Put {
            node: Box::new(node),
        }]) {
            Ok(()) => {
                self.status = format!("Volume read: {x} x {y} x {z} voxels");
                self.error = false;
                self.refresh_draft();
                self.request_preview();
            }
            Err(e) => self.fail(e),
        }
    }
}
/// Gives the box the grid's proportions, keeping its width.
pub(crate) fn fit_to_grid(
    v: &mut veylvik_document::nodes::Volume3d,
    grid: &veylvik_scene::VolumeGrid,
) {
    let width = match v.size_x {
        veylvik_document::Scalar::Constant { value } => value,
        _ => 400.0,
    };
    let [x, y, z] = grid.voxels.map(|c| c.max(1) as f32);
    v.size_x = width.into();
    v.size_y = (width * y / x).into();
    v.size_z = (width * z / x).into();
}
