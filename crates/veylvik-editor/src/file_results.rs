//! What the editor's own file jobs do when they finish, on the UI thread; each runs only for the project it was started for (`files::Completed` checks that once).
use crate::{Studio, eyedropper, media_import, pages, project::Saved};
use eframe::egui;
use std::path::PathBuf;
use veylvik_document::{Command, NodeId, NodePosition};
use veylvik_io::footage::Media;

enum Focus {
    Keep,
    SelectAndPreview,
}

impl Studio {
    pub(crate) fn saved(&mut self, saved: Saved, ctx: &egui::Context) {
        self.tell(format!("Saved {}", saved.stamp.path().display()));
        self.project.mark_saved(saved);
        if let Some(action) = self.after_save.take() {
            self.leave_now(action, ctx);
        }
    }
    pub(crate) fn queued(&mut self, job: crate::render_queue::Job) {
        match self.render_queue.add(job) {
            Ok(()) => {
                let asked = std::mem::take(&mut self.start_queued);
                if asked || self.pages.page == pages::Page::Export {
                    // From the Export page, or asked for over live control, a chosen
                    // destination renders at once, with its progress shown there.
                    self.render_queue.start();
                    self.render_queue.open = false;
                    self.status = crate::EXPORTING.into();
                } else {
                    self.status = "Added snapshot to render queue".into();
                }
                self.error = false;
            }
            Err(e) => self.fail(e),
        }
    }
    pub(crate) fn exported(&mut self, path: PathBuf) {
        self.tell(format!("Exported {}", path.display()));
    }
    pub(crate) fn live_done(&mut self, tool: &'static str, result: serde_json::Value) {
        self.finish_live_job(tool, Ok(result));
        self.tell("Done");
    }
    pub(crate) fn font_added(&mut self, name: String, ctx: &egui::Context) {
        self.fonts.added(ctx);
        self.tell(format!("Added {name}. Choose it under Added fonts."));
    }
    fn apply_node_edit(&mut self, node: Box<veylvik_document::Node>, focus: Focus) -> bool {
        let id = node.id;
        if let Err(error) = self.project.apply(&[Command::Put { node }]) {
            self.fail(error);
            return false;
        }
        if let Focus::SelectAndPreview = focus {
            self.project.selected = id;
            self.project.preview = Some(id);
        }
        self.refresh_draft();
        self.request_preview();
        true
    }
    pub(crate) fn text_font(&mut self, node: Box<veylvik_document::Node>) {
        self.apply_node_edit(node, Focus::Keep);
    }
    pub(crate) fn outlined(&mut self, node: Box<veylvik_document::Node>) {
        self.outline_controls.open = !self.apply_node_edit(node, Focus::SelectAndPreview);
    }
    pub(crate) fn preset_listing(&mut self, listing: veylvik_io::presets::Listing) {
        self.library.listing = listing;
        self.tell("Effect library updated");
    }
    pub(crate) fn picked(&mut self, sample: eyedropper::Sampled) {
        if sample.session == self.project.session
            && sample.node == self.draft.id
            && eyedropper::apply(&mut self.draft.operation, sample.field, sample.rgb)
        {
            self.draft_dirty = true;
            self.transport.pause();
            let [r, g, b] = sample.rgb;
            self.tell(format!(
                "Sampled R {r:.4} G {g:.4} B {b:.4} (scene-linear) from {} pixels · Apply to keep",
                sample.pixels
            ));
        } else {
            self.fail("The sampled colour no longer matches the selected node; pick again.");
        }
    }
    pub(crate) fn sound_file(&mut self, position: NodePosition, path: PathBuf) {
        self.project.allow_added(&path);
        let mut node = veylvik_document::Node::new(
            path.file_name().and_then(|s| s.to_str()).unwrap_or("Sound"),
            veylvik_document::Operation::Sound(veylvik_document::nodes::Sound {
                file: path.to_string_lossy().into_owned(),
                timing: Default::default(),
                gain: 0.0.into(),
            }),
            &[],
        );
        node.position = Some(position);
        let id = node.id;
        match self.project.apply(&[Command::Put {
            node: Box::new(node),
        }]) {
            Ok(()) => {
                self.project.selected = id;
                self.status = if self.layer_bars.hidden {
                    "Sound added: it plays from the first frame; turn on View > Layer bars and drag its bar on the timeline to place it"
                } else {
                    "Sound added: it plays from the first frame; drag its bar on the timeline to place it"
                }
                .into();
                self.error = false;
                self.refresh_draft();
            }
            Err(error) => self.fail(error),
        }
    }
    pub(crate) fn drawing(
        &mut self,
        name: String,
        shapes: Vec<veylvik_io::svg::Shape>,
        skipped: usize,
    ) {
        let (commands, report) =
            veylvik_io::svg::commands(self.project.document.snapshot(), &name, &shapes);
        match self.project.apply(&commands) {
            Ok(()) => {
                if let Some(id) = report["result"].as_str().and_then(|id| id.parse().ok()) {
                    self.project.selected = id;
                    self.project.preview = Some(id);
                }
                self.tell(format!(
                    "Imported {name}: {} shapes{}. Connect it to 3D text's Outline to extrude it",
                    shapes.len(),
                    if skipped > 0 {
                        format!(" ({skipped} parts such as text or pictures left out)")
                    } else {
                        String::new()
                    }
                ));
                self.refresh_draft();
                self.request_preview();
            }
            Err(error) => self.fail(error),
        }
    }
    /// Media read for import; `matching` says whether an empty composition adopts the
    /// media's settings, `None` asks the person.
    pub(crate) fn imported(
        &mut self,
        path: PathBuf,
        image: Media,
        position: NodePosition,
        matching: Option<bool>,
    ) {
        self.project.allow_added(&path);
        if let Some(matching) = matching {
            let settings = matching
                .then(|| image.info())
                .flatten()
                .map(|info| media_import::matched_current(self.project.document.snapshot(), &info));
            self.finish_import(path, image, position, settings);
        } else if self.project.is_empty()
            && image.info().is_some_and(|i| {
                let doc = self.project.document.snapshot();
                i.width != doc.width
                    || i.height != doc.height
                    || i.frame_rate
                        .is_some_and(|r| r.compare(doc.frame_rate).is_ok_and(|o| !o.is_eq()))
            })
        {
            self.tell("Choose whether to match the imported media");
            self.media_import = image.info().map(|info| {
                media_import::Pending::new(&self.project, info, Some((path, image, position)))
            });
        } else {
            self.finish_import(path, image, position, None);
        }
    }
    pub(crate) fn reloaded(&mut self, inputs: veylvik_render::ImageInputs) {
        self.project.inputs = inputs;
        self.request_preview();
    }
    pub(crate) fn replaced(&mut self, node: NodeId, path: PathBuf, image: Media) {
        match self.project.replace_image(node, &path, image) {
            Ok(()) => {
                self.refresh_draft();
                self.request_preview();
            }
            Err(error) => self.fail(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Capabilities, Editor, HOST_INTERFACE, LiveControl, Opens, Setup};
    use veylvik_document::{Node, Operation, TextFont, Time, nodes};

    #[test]
    #[ignore = "requires Vulkan"]
    fn font_and_outline_edits_keep_the_inspector_and_preview_in_sync() {
        let mut doc = veylvik_document::blank(64, 36, Time::new(24, 1).unwrap()).unwrap();
        let text = Node::new(
            "Title",
            serde_json::from_value(nodes::TEXT.default_operation()).unwrap(),
            &[],
        );
        let title = text.id;
        doc.nodes.insert(title, text);
        doc.output = title;
        let (_, adapter, device, queue) = pollster::block_on(veylvik_render::create_gpu()).unwrap();
        let mut editor = Editor::new(Setup {
            interface: HOST_INTERFACE,
            context: Default::default(),
            device,
            queue,
            adapter: adapter.get_info(),
            target_format: wgpu::TextureFormat::Rgba8UnormSrgb,
            opens: Opens::Composition {
                composition: Box::new(doc),
                assets: std::env::temp_dir(),
            },
            live_control: LiveControl::Off,
            capabilities: Capabilities::embedded(),
            host: None,
            renderer: None,
        })
        .unwrap();
        let s = &mut editor.studio;
        let mut edited = s.draft.clone();
        let Operation::Text(text) = &mut edited.operation else {
            panic!()
        };
        *text.font = TextFont::Mono {};
        s.text_font(Box::new(edited));
        assert_eq!(s.project.selected, title);
        assert_eq!(s.project.preview, None);
        assert!(
            matches!(&s.draft.operation, Operation::Text(text) if *text.font == (TextFont::Mono {}))
        );
        assert_eq!(s.wanted.unwrap().revision, 1);

        let path = Node::new(
            "Outline",
            serde_json::from_value(nodes::PATH.default_operation()).unwrap(),
            &[],
        );
        let id = path.id;
        let mut invalid = path.clone();
        invalid.inputs.insert("unknown".into(), title);
        let before = s.wanted;
        s.outlined(Box::new(invalid));
        assert!(s.outline_controls.open);
        assert_eq!(s.project.document.revision(), 1);
        assert_eq!(s.wanted, before);
        assert_eq!(s.project.preview, None);
        assert_eq!(s.project.selected, title);
        assert_eq!(s.draft.id, title);

        s.outlined(Box::new(path));
        assert!(!s.outline_controls.open);
        assert_eq!(s.project.selected, id);
        assert_eq!(s.project.preview, Some(id));
        assert_eq!(s.draft.id, id);
        assert_eq!(s.wanted.unwrap().revision, 2);
        s.history(false);
        assert!(!s.project.document.snapshot().nodes.contains_key(&id));
        assert_eq!(s.draft.id, title);
        assert_eq!(s.project.preview, None);
        assert_eq!(s.wanted.unwrap().revision, 3);
    }
}
