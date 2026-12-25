//! [`FileTarget`]: elements that take files.

use std::rc::Rc;

use gpui_kit::{App, ExternalPaths, InteractiveElement, StyleRefinement, Styled as _, Window};

use super::{CarriedFiles, FileDrop, Held, Wish};
use crate::{ActiveStrata as _, ToHsla as _};

/// Lets files be dropped on an element, from this app or from others.
///
/// Never put one target inside another: GPUI takes the files out of the hand at
/// the innermost, even if that one refuses them.
pub trait FileTarget: InteractiveElement {
    /// Lights up while files are above that `accepts`, and calls `dropped` with
    /// them.
    #[must_use]
    fn take_files(
        self,
        accepts: impl Fn(&Held, Wish) -> bool + 'static,
        dropped: impl Fn(FileDrop, &mut Window, &mut App) + 'static,
    ) -> Self {
        let from_here = Rc::new(dropped);
        let from_elsewhere = Rc::clone(&from_here);
        let accepted = |style: StyleRefinement, cx: &App| {
            let palette = cx.strata().palette();
            style
                .bg(palette.selection.hsla())
                .border_color(palette.accent.hsla())
        };
        self.can_drop(move |held, window, _| {
            let held = held
                .downcast_ref::<CarriedFiles>()
                .map(Held::from)
                .or_else(|| held.downcast_ref::<ExternalPaths>().map(Held::from));
            held.is_some_and(|held| accepts(&held, Wish::held(window.modifiers())))
        })
        .drag_over::<CarriedFiles>(move |style, _, _, cx| accepted(style, cx))
        .drag_over::<ExternalPaths>(move |style, _, _, cx| accepted(style, cx))
        .on_drop::<CarriedFiles>(move |files, window, cx| {
            let wish = Wish::held(window.modifiers());
            if let Some(files) = Held::from(files).dropped(wish) {
                from_here(files, window, cx);
            }
        })
        .on_drop::<ExternalPaths>(move |files, window, cx| {
            if let Some(files) = Held::from(files).dropped(Wish::Copy) {
                from_elsewhere(files, window, cx);
            }
        })
    }
}

impl<E: InteractiveElement> FileTarget for E {}
