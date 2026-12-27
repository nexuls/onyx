//! [`Space`]: empty space at the end of a page, so that its last lines need not be read at
//! the lower edge.
//!
//! The Kit scrolls no further than the last block. It shows each block to its plugins,
//! though, so the last one is a paragraph that this draws.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use gpui_kit::component::text::markdown_ast::Node;
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin};
use gpui_kit::prelude::*;
use gpui_kit::{App, Pixels, Window, div, px};

/// A paragraph that nobody can see. Where a text ends inside an open block of code it
/// becomes a part of that, and only the space is missing.
const END: &str = "\n\n\u{2060}";

/// The text as it is given to the Kit. All places in it stay the same.
#[must_use]
pub fn with_end(mut text: String) -> String {
    text.push_str(END);
    text
}

/// The height of the space, in whole pixels. Shared by a page and the plugin, which works on
/// another thread.
#[derive(Clone, Default)]
pub struct Space(Arc<AtomicU32>);

impl Space {
    /// Takes the height, and returns whether it is a new one.
    pub(super) fn set(&self, height: Pixels) -> bool {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a height in pixels is small, and never less than nothing here"
        )]
        let height = height.max(px(0.0)).as_f32() as u32;
        self.0.swap(height, Ordering::Relaxed) != height
    }
}

impl MarkdownPlugin for Space {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "end-of-page"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let is_end = cx.node_source(node) == Some(END.trim_start());
        is_end.then(|| MarkdownNode::new(self.name(), ()))
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a height in pixels is a small number"
    )]
    fn render(&self, _: &MarkdownNode, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().h(px(self.0.load(Ordering::Relaxed) as f32))
    }
}
