//! What a page adds to the reading of Markdown: empty space at its end, where its words in
//! italics are, and whether it has pictures from the web.
//!
//! The Kit scrolls no further than the last block, and has no colour for italics. It shows
//! each block to its plugins, though, which is enough for all of it.

use std::ops::Range;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::component::text::markdown_ast::Node;
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin};
use gpui_kit::prelude::*;
use gpui_kit::{App, Pixels, Window, div, px};

/// A paragraph that nobody can see. Where a text ends inside an open block of code it
/// becomes a part of that, and only the space is missing.
const END: &str = "\n\n\u{2060}";

/// The text as it is given to the Kit. All places in it stay the same.
pub(super) fn with_end(mut text: String) -> String {
    text.push_str(END);
    text
}

/// Shared by a page and the plugin, which works on another thread.
#[derive(Clone, Default)]
pub(super) struct Marks {
    /// The height of the space at the end, in whole pixels.
    space: Arc<AtomicU32>,
    /// Nothing until a text was read again.
    found: Arc<Mutex<Option<Found>>>,
}

/// What was found in a text.
#[derive(Default)]
pub(super) struct Found {
    /// The places of words in italics, with the marks around them.
    pub(super) italics: Vec<Range<usize>>,
    has_web_pictures: bool,
    /// A picture may name an address that stands elsewhere in the text.
    has_named_pictures: bool,
    has_named_addresses: bool,
}

impl Found {
    /// Whether some picture comes from the web. It may say so for a text that only links
    /// there, which does no harm.
    pub(super) const fn has_web_pictures(&self) -> bool {
        self.has_web_pictures || self.has_named_pictures && self.has_named_addresses
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the enum of Markdown is not ours, and most of it does not matter here"
    )]
    fn note(&mut self, node: &Node, offset: usize) {
        match node {
            Node::Emphasis(_) => {
                if let Some(place) = node.position() {
                    let range = place.start.offset + offset..place.end.offset + offset;
                    // Blocks within blocks are shown more than once, one after the other.
                    if !self.italics.iter().rev().take(64).any(|it| *it == range) {
                        self.italics.push(range);
                    }
                }
            }
            Node::Image(image) => self.has_web_pictures |= is_web(&image.url),
            Node::ImageReference(_) => self.has_named_pictures = true,
            Node::Definition(place) => self.has_named_addresses |= is_web(&place.url),
            Node::Html(html) => {
                let html = html.value.to_ascii_lowercase();
                self.has_web_pictures |= html.contains("<img") && html.contains("http");
            }
            _ => {}
        }
        for child in node.children().into_iter().flatten() {
            self.note(child, offset);
        }
    }
}

fn is_web(address: &str) -> bool {
    let start = address.get(..4);
    start.is_some_and(|start| start.eq_ignore_ascii_case("http"))
}

impl Marks {
    /// Takes the height, and returns whether it is a new one.
    pub(super) fn set_space(&self, height: Pixels) -> bool {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a height in pixels is small, and never less than nothing here"
        )]
        let height = height.max(px(0.0)).as_f32() as u32;
        self.space.swap(height, Ordering::Relaxed) != height
    }

    /// Whether the text was read again since the last time.
    pub(super) fn is_new(&self) -> bool {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.is_some()
    }

    /// What was found since the last time. `None` if the text was not read again.
    pub(super) fn take(&self) -> Option<Found> {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl MarkdownPlugin for Marks {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "end-of-page"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        if cx.node_source(node) == Some(END.trim_start()) {
            return Some(MarkdownNode::new(self.name(), ()));
        }
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found
            .get_or_insert_with(Found::default)
            .note(node, cx.offset());
        None
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a height in pixels is a small number"
    )]
    fn render(&self, _: &MarkdownNode, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().h(px(self.space.load(Ordering::Relaxed) as f32))
    }
}
