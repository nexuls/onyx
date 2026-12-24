# Roadmap

Milestones are ordered so the app is usable as early as possible and data safety exists before anything can delete a file. Only the next one or two have detailed plans.

| Milestone | Result | Plan |
| --- | --- | --- |
| M0 Foundation | A window, the design tokens, and checks that enforce our rules | [plan](m0-foundation.md) |
| M1 Browse | A fast, good-looking, read-only file browser | [plan](m1-browse.md) |
| M2 Transfer | Real file management, with undo | below |
| M3 Properties | Permissions, details and volume control | below |
| **Checkpoint** | **Two weeks of daily use on Linux** | |
| M4 Preview | See any common file without opening it | below |
| M5 Edit and archive | Change text files, work with archives | below |
| M6 Find and customise | Search, palette, split view, settings | below |
| M7 Release | Windows and macOS parity, packages, translations | below |

## M2: Transfer

**Exit:** copy, move, rename, trash and undo work and pass every case in the data safety list. Files can be exchanged with another file manager.

1. Prototype the file clipboard and settle [0004](../decisions/0004-file-clipboard.md).
2. Safe primitives in `onyx-fs`, with fault-injection tests.
3. `onyx-jobs`: long jobs with progress, pause, cancel and questions.
4. `transfer` logic: requests, plans, conflicts, journal and undo.
5. Interface: job panel, conflict dialog, inline rename, context menu, drag and drop.
6. Trash view, pinned folders, session restore, "open terminal here".

**Main risk:** data loss. The primitives and their tests land before any interface can call them.

## M3: Properties

**Exit:** a user can inspect and change permissions on files and folders, singly and in bulk, and can mount and eject a USB drive.

- Recursive permission changes need separate rules for files and folders, or folders lose their execute bit and become unreadable.
- Mixed values across a selection are their own state, not an empty field.
- UDisks2 handles authorisation through polkit. We never ask for a password ourselves.

## Checkpoint: daily use

Pause features for two weeks of real use. Fix what annoys, measure against the [targets](../product/vision.md#performance-targets), and let the findings reorder M4 to M6.

## M4: Preview

**Exit:** arrow through a mixed folder and see a correct preview for each type, without a stutter.

- A `Viewer` interface: a viewer says which kinds it handles, loads in the background and can be cancelled. New formats plug in here.
- Order: images, text and code, Markdown, PDF, audio, video.
- **Prototype video first.** GPUI's surface element takes frames only on Apple systems. Compare libmpv (LGPL) and GStreamer, decoding to images uploaded each frame, on 1080p and 4K files. If neither is smooth, ship a poster frame with "open in player".
- Files are untrusted input. Limit size, time and memory for every decoder, and consider a separate process for the risky ones.
- Thumbnails on Linux follow the FreeDesktop spec, so the cache is shared with other apps.

## M5: Edit and archive

**Exit:** edit a config file and save it without changing its encoding, line endings or permissions. Extract and create zip and tar.zst archives.

- Extraction must refuse entries that escape the target (`../`, absolute paths, links pointing outside), and must limit expansion to stop archive bombs.
- Extract to a temporary folder, then move into place through `transfer`'s safe primitives.

## M6: Find and customise

**Exit:** find a file anywhere under home quickly, run any command by name, and work in two panes.

- Every user command is already an action, so the palette and key bindings mostly list what exists.
- Bulk rename needs a full plan before starting, including swaps and chains (`a → b`, `b → a`).

## M7: Release

**Exit:** installable packages for all three platforms, with the core features tested on each.

- Windows: Recycle Bin, ACL view, long paths. macOS: signing, consent prompts, bundles.
- Packages: AUR, `.deb`, `.rpm`, AppImage; MSI or MSIX; DMG. Decide on Flatpak after testing its limits.
- Accessibility review with a real screen reader on each platform.
