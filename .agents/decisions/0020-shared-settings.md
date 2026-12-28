# 0020: Each slice defines its settings, and the app shares and keeps them

- **Status:** Accepted
- **Date:** 2026-12-28

## Context

The user wished that nearly everything can be set. Until then each setting had its own way: a field in `Memory`, a method to change it, and an event from the view that owns it. With more than a hundred settings in ten places that is too much code, and views that are open at the same time have to hear of a change.

Slices may not depend on each other or on the settings dialog, and a logic crate may not depend on GPUI.

## Decision

- **A slice defines its settings as one plain struct** in its logic crate, with `onyx_fs::stored!`: name in the file, type and usual value on one line for each. Types that have limits are parsed once, `Within<LEAST, MOST>` for numbers.
- **`onyx-ui` holds one value of each such type for the whole app** (`cx.settings::<S>()`), as a GPUI global. Views read it when they draw. `follow_settings` is for those that must act on a change.
- **The app keeps them on the disk.** `memory/shared.rs` has the only list of kinds. Each is read in the background at the start, and written shortly after a change, whoever made it.
- **One file for each kind,** as before. A key that is missing has its usual value. A file with something that Onyx does not understand is kept beside the new one.
- **The dialog is a description.** A page lists lines (`Setting`) made from a field and a control. Search, count, "changed" and reset all follow from that list, so no line can be forgotten there.
- **Keys** are written down only where they differ, by the name of the command. They are bound after the usual ones.
- **An exported file** is a bundle of the same JSON files. What belongs to one computer or is a matter of trust is not in it: open tabs, pins, films, and repositories that may run programs.

## Consequences

- A new setting is one line in the slice and one on a page.
- Everything takes effect at once, and there is no button to save.
- A change draws every window again. That is a frame, not a problem.
- Two kinds of the same type cannot exist, since the type is the key.
- Some settings keep an owner that has to act: the look (`AppearanceModel`), how folders are shown (`Files`), and the apps for files (`OwnApp`). The dialog reaches them through the trait `Source`.
- An imported file can name programs (shell and terminal). The dialog says so beside the button.

## Alternatives

- **One large struct in the app:** slices could not read it without depending on the app.
- **Handing settings down through constructors, and events back up,** as before: every view on the way has to know of them.
- **One file for all:** one mistake by hand would cost all settings, and files of earlier versions would have to be moved.
- **A setting that lets Onyx replace files or delete for good without a question:** left out on purpose, see [data safety](../architecture/data-safety.md).
