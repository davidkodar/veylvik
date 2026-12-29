//! Keep the inspector and viewer in sync with the current project.
use crate::Studio;
use veylvik_document::{Command, NodeId};

impl Studio {
    /// Commit one undo step. Rejected edits leave the current draft and preview intact.
    pub(super) fn apply_edit(&mut self, commands: &[Command], focus: Option<NodeId>) -> bool {
        if let Err(error) = self.project.apply(commands) {
            self.fail(error);
            return false;
        }
        self.refresh_from_project(focus);
        true
    }

    /// Show saved values after a change or a discarded draft. A focus node becomes
    /// both the inspector selection and the viewer source.
    pub(super) fn refresh_from_project(&mut self, focus: Option<NodeId>) {
        if let Some(id) = focus {
            self.project.selected = id;
            self.project.preview = Some(id);
        }
        self.refresh_draft();
        self.request_preview();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use crate::{Capabilities, Editor, HOST_INTERFACE, LiveControl, Opens, Setup};
    use veylvik_document::{Node, Operation, TextFont, Time, nodes};

    pub(crate) fn title_editor() -> Editor {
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
        Editor::new(Setup {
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
        .unwrap()
    }

    #[test]
    #[ignore = "requires Vulkan"]
    fn font_and_outline_edits_keep_the_inspector_and_preview_in_sync() {
        let mut editor = title_editor();
        let s = &mut editor.studio;
        let title = s.project.selected;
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
        assert_eq!(s.preview.ticket().unwrap().revision, 1);

        let path = Node::new(
            "Outline",
            serde_json::from_value(nodes::PATH.default_operation()).unwrap(),
            &[],
        );
        let id = path.id;
        let mut invalid = path.clone();
        invalid.inputs.insert("unknown".into(), title);
        let before = s.preview.ticket();
        s.outlined(Box::new(invalid));
        assert!(s.outline_controls.open);
        assert_eq!(s.project.document.revision(), 1);
        assert_eq!(s.preview.ticket(), before);
        assert_eq!(s.project.preview, None);
        assert_eq!(s.project.selected, title);
        assert_eq!(s.draft.id, title);

        s.outlined(Box::new(path));
        assert!(!s.outline_controls.open);
        assert_eq!(s.project.selected, id);
        assert_eq!(s.project.preview, Some(id));
        assert_eq!(s.draft.id, id);
        assert_eq!(s.preview.ticket().unwrap().revision, 2);
        s.history(false);
        assert!(!s.project.document.snapshot().nodes.contains_key(&id));
        assert_eq!(s.draft.id, title);
        assert_eq!(s.project.preview, None);
        assert_eq!(s.preview.ticket().unwrap().revision, 3);
    }
    #[test]
    #[ignore = "requires Vulkan"]
    fn paste_keeps_the_group_selected_and_auto_key_uses_the_playhead() {
        use veylvik_document::{NodePosition, clipboard::NodeClipboard};
        let mut editor = title_editor();
        let s = &mut editor.studio;
        let doc = s.project.document.snapshot();
        let original = doc.nodes.keys().copied().collect();
        let clip = NodeClipboard::capture(doc, s.project.session, original, doc.output).unwrap();
        s.transport.playing = true;
        s.paste_graph_nodes(&clip.encode().unwrap(), NodePosition { x: 10., y: 20. });
        let pasted = s.graph.selected_nodes(s.project.document.snapshot());
        assert_eq!(pasted.len(), 2);
        assert!(pasted.is_disjoint(&clip.selected));
        assert!(pasted.contains(&s.draft.id));
        assert_eq!(s.project.preview, Some(s.draft.id));
        assert!(!s.transport.playing);
        assert_eq!(s.preview.ticket().unwrap().revision, 1);

        s.preferences.values.auto_key = true;
        s.project.frame = 12;
        let time = s.project.time().unwrap();
        let Operation::Text(text) = &mut s.draft.operation else {
            panic!()
        };
        text.size.set_key_at(time, 42.).unwrap();
        s.draft_dirty = true;
        s.autokey_tick(&Default::default());
        assert!(s.apply_draft());
        let Operation::Text(text) = &s.draft.operation else {
            panic!()
        };
        assert!(
            text.size.keys().unwrap()[0]
                .time
                .compare(time)
                .unwrap()
                .is_eq()
        );
        assert_eq!(s.preview.ticket().unwrap().revision, 2);

        s.autokey_tick(&Default::default());
        s.preferences.values.auto_key = false;
        s.project.frame = 18;
        let Operation::Text(text) = &mut s.draft.operation else {
            panic!()
        };
        text.size
            .set_key_at(s.project.time().unwrap(), 60.)
            .unwrap();
        s.draft_dirty = true;
        s.autokey_tick(&Default::default());
        assert!(s.drop_tryout());
        assert_eq!(s.project.document.revision(), 2);
        assert_eq!(crate::autokey::keys(&s.draft.operation), 1);
    }

    #[test]
    #[ignore = "requires Vulkan"]
    fn live_edits_refresh_once_and_validation_leaves_the_view_alone() {
        use serde_json::json;
        use veylvik_document::Command;
        let mut editor = title_editor();
        let s = &mut editor.studio;
        let ctx = Default::default();
        let session = s.project.session;
        let mut node = s.draft.clone();
        node.label = "Updated".into();
        let mut args = json!({"session":session,"revision":0,"commands":[Command::Put {node:Box::new(node)}],"dry_run":true});
        s.request_preview();
        let first = s.preview.ticket().unwrap();
        s.request_preview();
        let before = s.preview.ticket().unwrap();
        let one_request = before.generation - first.generation;
        s.transport.playing = true;
        crate::control::call(s, "apply", &args, &ctx).unwrap();
        assert_eq!(s.project.document.revision(), 0);
        assert_eq!(s.preview.ticket(), Some(before));
        assert!(s.transport.playing);
        args["dry_run"] = json!(false);
        crate::control::call(s, "apply", &args, &ctx).unwrap();
        assert!(!s.transport.playing);
        let applied = s.preview.ticket().unwrap();
        assert_eq!(applied.generation - before.generation, one_request);
        assert_eq!(s.draft.label, "Updated");
        assert!(crate::control::call(s, "apply", &args, &ctx).is_err());
        assert_eq!(s.preview.ticket(), Some(applied));
        for (tool, revision, label) in [("undo", 1, "Title"), ("redo", 2, "Updated")] {
            crate::control::call(
                s,
                tool,
                &json!({"session":session,"revision":revision}),
                &ctx,
            )
            .unwrap();
            assert_eq!(s.draft.label, label);
            assert_eq!(s.preview.ticket().unwrap().revision, revision + 1);
        }
        crate::control::call(
            s,
            "preview",
            &json!({"session":session,"revision":3,"frame":9}),
            &ctx,
        )
        .unwrap();
        assert_eq!(s.project.frame, 9);
        assert_eq!(s.project.document.revision(), 3);
    }
}
