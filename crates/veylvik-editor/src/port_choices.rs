//! Which nodes an input may take: those the project accepts there (right kind, no loop, a
//! track where a track is wanted), tried on a copy and kept until the project or the node
//! being edited changes, so an open list costs one check per node, once.
use eframe::egui;
use veylvik_document::{Document, Node, NodeId};

/// The nodes `port` of `draft` may be wired to, in the project's order. A node is offered
/// when wiring it leaves the project valid, or no worse than it already is.
pub(crate) fn fitting(
    ctx: &egui::Context,
    document: &Document,
    draft: &Node,
    port: &str,
) -> Vec<NodeId> {
    let fingerprint = (
        document.revision(),
        draft.id,
        port.to_owned(),
        serde_json::to_string(&draft.operation).unwrap_or_default(),
    );
    let id = egui::Id::new(("port-choices", draft.id, port));
    type Kept = (u64, NodeId, String, String, Vec<NodeId>);
    if let Some(kept) = ctx.data(|d| d.get_temp::<std::sync::Arc<Kept>>(id))
        && (kept.0, kept.1, kept.2.clone(), kept.3.clone()) == fingerprint
    {
        return kept.4.clone();
    }
    let list = check(document, draft, port);
    let kept: Kept = (
        fingerprint.0,
        fingerprint.1,
        fingerprint.2,
        fingerprint.3,
        list.clone(),
    );
    ctx.data_mut(|d| d.insert_temp(id, std::sync::Arc::new(kept)));
    list
}

fn check(document: &Document, draft: &Node, port: &str) -> Vec<NodeId> {
    let base = document.snapshot();
    let error_with = |source: Option<NodeId>| {
        let mut doc = base.clone();
        let mut node = draft.clone();
        match source {
            Some(source) => {
                node.inputs.insert(port.to_owned(), source);
            }
            None => {
                node.inputs.remove(port);
            }
        }
        doc.nodes.insert(node.id, node);
        doc.validate().err().map(|e| e.0)
    };
    // What is wrong already (another input still missing, say) does not count against a node.
    let already = error_with(None);
    base.nodes
        .keys()
        .copied()
        .filter(|id| *id != draft.id)
        .filter(|id| match error_with(Some(*id)) {
            None => true,
            Some(error) => already.as_ref() == Some(&error),
        })
        .collect()
}
