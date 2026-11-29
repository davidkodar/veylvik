//! Path coverage is rasterized by the vector pass.
#[allow(unused_imports)]
use super::{Cx, Passes, RenderNode};
#[allow(unused_imports)]
use crate::{Kernel, Params, Result, error};
#[allow(unused_imports)]
use veylvik_document::{Operation, Scalar};

impl RenderNode for veylvik_document::nodes::Path {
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
        {
            p.values = [width as f32, height as f32, 0.0, 0.0];
            p.extra[0] = width as f32;
        }
        Ok(())
    }
}
/// Drawn apart (see `vector`), each shape's coverage in one picture with a table of where
/// each lies and its colour, which one pass lays together.
impl RenderNode for veylvik_document::nodes::Shapes {}
/// Drawn as a Shapes node's parts are, one for each generation (see `layers::shape_parts`).
impl RenderNode for veylvik_document::nodes::Growth {}
