//! Files in the hand of the user, on their way from one place to another
//! (TRN-08).
//!
//! Several slices take part: a list of files hands them out, and lists, places
//! and tabs take them. The slices do not know each other, so what they share is
//! here. Files from other apps arrive in a shape of their own, and [`Held`] makes
//! both look the same.
//!
//! - [`CarryFiles`] lets files be picked up from an element.
//! - [`FileTarget`] lets files be dropped on one.

use std::cell::OnceCell;
use std::rc::Rc;

use gpui_kit::{App, AppContext as _, ExternalDragPayload, FileDragPaths, Global};
use gpui_kit::{Entity, StatefulInteractiveElement, WeakEntity, Window};
use onyx_core::{AbsPath, Category, NonEmpty};

use self::hand::Hand;
pub use self::held::{FileDrop, Held, Wish};
pub use self::target::FileTarget;

mod hand;
mod held;
mod target;

/// One of the files being carried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarriedFile {
    /// Where it lies.
    pub path: AbsPath,
    /// The family it belongs to, for its icon.
    pub category: Category,
}

/// Files that were picked up in Onyx.
///
/// Empty until then: every chosen row can be picked up and has one of these, and
/// listing thousands of files for each of them would be slow.
#[derive(Clone, Debug, Default)]
pub struct CarriedFiles(Rc<OnceCell<NonEmpty<CarriedFile>>>);

/// What follows the pointer. It lives as long as the files are held.
struct InHand(WeakEntity<Hand>);

impl Global for InHand {}

/// Lets files be picked up.
pub trait CarryFiles: StatefulInteractiveElement {
    /// Dragging this element carries what `pick` returns, also to other apps
    /// where the system can do that.
    #[must_use]
    fn carry_files(
        self,
        pick: impl Fn(&mut App) -> Option<NonEmpty<CarriedFile>> + 'static,
    ) -> Self {
        self.on_drag(CarriedFiles::default(), move |files, grab, _, cx| {
            if let Some(picked) = pick(cx) {
                // Only the first drag of this element gets here.
                let _ = files.0.set(picked);
            }
            let files = files.clone();
            let hand: Entity<Hand> = cx.new(|_| Hand { files, grab });
            cx.set_global(InHand(hand.downgrade()));
            hand
        })
        .external_drag_payload(|files: &CarriedFiles, _, _| {
            let files = files.0.get()?.iter();
            let paths = files.map(|file| {
                let path = file.path.as_path().to_path_buf();
                (path, file.category == Category::Folder)
            });
            Some(ExternalDragPayload::Files(FileDragPaths::new(paths)))
        })
    }
}

impl<E: StatefulInteractiveElement> CarryFiles for E {}

/// Leaves the files where they are, if any are being carried. Says whether.
pub fn let_go_of_files(window: &mut Window, cx: &mut App) -> bool {
    let held = cx
        .try_global::<InHand>()
        .is_some_and(|hand| hand.0.upgrade().is_some());
    held && cx.stop_active_drag(window)
}
