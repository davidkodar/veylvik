//! Text coverage is rasterized by the vector pass; the kernel reads its colour.
#[allow(unused_imports)]
use super::{Cx, Passes, RenderNode};
#[allow(unused_imports)]
use crate::{Kernel, Params, Result, error};
#[allow(unused_imports)]
use veylvik_document::{Operation, Scalar};

impl RenderNode for veylvik_document::nodes::Text {
    #[allow(unused_variables)]
    fn params(
        &self,
        cx: &Cx<'_>,
        sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let Cx {
            node,
            nodes,
            width,
            height,
            time,
            ..
        } = *cx;
        let veylvik_document::nodes::Text { color, fill, .. } = self;
        {
            p.values = *color;
            // Fill off: only the outlines (their own pass) are drawn.
            if !fill {
                p.values[3] = 0.0;
            }
        }
        Ok(())
    }
}
