# Roadmap

Milestones are ordered so the app is usable as early as possible and data safety exists before anything can delete a file. Only the next one or two have detailed plans.

| Milestone | Result | Plan |
| --- | --- | --- |
| M0 Foundation | A window, the design tokens, and checks that enforce our rules | [plan](m0-foundation.md) |
| M1 Browse | A fast, good-looking, read-only file browser | [plan](m1-browse.md) |
| M2 Transfer | Real file management, with undo | [plan](m2-transfer.md) |
| M3 Workspace tools | Edit text and run a terminal in tabs | [plan](m3-workspace-tools.md) |
| M4 Git | See, commit and push changes without leaving the folder | below |
| **Checkpoint** | **Two weeks of daily use on Linux** | |
| M5 Remote | Browse and copy over SFTP, S3 and FTP | below |
| M6 Properties | Permissions, details and volume control | below |
| M7 Preview | See any common file without opening it | below |
| M8 Archives | Create, extract and browse archives | below |
| M9 Find and customise | Search, palette, settings | below |
| M10 Release | Windows and macOS parity, packages, translations | below |

## M2: Transfer

**Exit:** copy, move, rename, trash and undo work and pass every case in the data safety list. Files can be exchanged with another file manager.

1. Prototype the file clipboard and settle [0004](../decisions/0004-file-clipboard.md).
2. Safe primitives in `onyx-fs`, with fault-injection tests.
3. `onyx-jobs`: long jobs with progress, pause, cancel and questions.
4. `transfer` logic: requests, plans, conflicts, journal and undo.
5. Interface: job panel, conflict dialog, inline rename, context menu, drag and drop.
6. Trash view, pinned folders, session restore, "open terminal here".

**Main risk:** data loss. The primitives and their tests land before any interface can call them.

## M3: Workspace tools

**Exit:** edit a config file and save it without changing its encoding, line endings or permissions, with a terminal open in the pane beside it. Both return at the next start.

1. Tabs that hold anything, not only folders. Tabs, panes and dragging already work with any content; closed tabs and the saved session still assume a folder.
2. Editor: open, save, find, replace and highlighting, on the code editor of `gpui-kit`.
3. Terminal: a shell in the current folder. Splitting a pane already puts it beside or below the files.

- Saving goes through the safe primitives of `onyx-fs`. A file that changed on disk is never overwritten without asking, and a tab with unsaved text never closes silently.
- Files that are not text, or are very large, are refused with a reason instead of being damaged.
- No autocomplete and no language servers. Replacing a code editor is [not planned](../product/vision.md#scope).

**Main risk:** the terminal. Compare engines first, `alacritty_terminal` being the candidate, and measure drawing under heavy output. Windows needs ConPTY.

## M4: Git

**Exit:** in a real repository, read the log and any commit, see what changed, commit part of it and push, all without a terminal.

1. Read only: changed files marked in listings, the log, a commit with its files, and diffs.
2. Stage, unstage and commit.
3. Pull and push, as jobs that can be cancelled.

- Run the `git` the user has installed, so hooks, signing and logins behave as they do in a terminal. Settle this in a decision record before the first command that writes.
- Discarding changes loses work that git does not keep. It needs the same confirmation as deleting for good.
- No solving of merge conflicts and no rebasing. Say what state the repository is in and offer the terminal.

**Main risk:** large repositories. Reading the status must never delay a listing.

## Checkpoint: daily use

Pause features for two weeks of real use. Fix what annoys, measure against the [targets](../product/vision.md#performance-targets), and let the findings reorder M5 to M9. It comes before remote servers because those change the foundation, which has to be solid by then.

## M5: Remote

**Exit:** connect to an SFTP server, an S3 bucket and an FTP server, browse them in tabs, and copy files both ways. A lost connection never freezes the window and never leaves a broken file under its final name.

1. Decide how a place that is not a local path is represented. Most of the code takes an `AbsPath` today, so this needs a decision record and changes `onyx-core` and `onyx-fs` first.
2. Saved connections, with passwords and keys kept in the keyring of the system, never in our files.
3. SFTP, the closest to local files. Then S3, which has no real folders and no rename. Then FTP, with and without TLS.
4. Copying between local and remote, as jobs.

- Each kind of server states what it can do. Without a trash, deleting is for good and asks first; without live updates, the folder is refreshed.
- An unknown or changed host key is shown to the user, never accepted silently. Plain FTP sends passwords in the open, and the dialog says so.
- Tests run against servers started locally, never against real accounts.

**Main risk:** the first step touches every slice. It lands alone, with nothing changing for local files.

## M6: Properties

**Exit:** a user can inspect and change permissions on files and folders, singly and in bulk, and can mount and eject a USB drive.

- Recursive permission changes need separate rules for files and folders, or folders lose their execute bit and become unreadable.
- Mixed values across a selection are their own state, not an empty field.
- UDisks2 handles authorisation through polkit. We never ask for a password ourselves.

## M7: Preview

**Exit:** arrow through a mixed folder and see a correct preview for each type, without a stutter.

- A `Viewer` interface: a viewer says which kinds it handles, loads in the background and can be cancelled. New formats plug in here.
- Order: images, text and code, Markdown, PDF, audio, video.
- **Prototype video first.** GPUI's surface element takes frames only on Apple systems. Compare libmpv (LGPL) and GStreamer, decoding to images uploaded each frame, on 1080p and 4K files. If neither is smooth, ship a poster frame with "open in player".
- Files are untrusted input. Limit size, time and memory for every decoder, and consider a separate process for the risky ones.
- Thumbnails on Linux follow the FreeDesktop spec, so the cache is shared with other apps.

## M8: Archives

**Exit:** extract and create zip and tar.zst archives.

- Extraction must refuse entries that escape the target (`../`, absolute paths, links pointing outside), and must limit expansion to stop archive bombs.
- Extract to a temporary folder, then move into place through `transfer`'s safe primitives.

## M9: Find and customise

**Exit:** find a file anywhere under home quickly and run any command by name.

- Every user command is already an action, so the palette and key bindings mostly list what exists.
- Bulk rename needs a full plan before starting, including swaps and chains (`a → b`, `b → a`).

## M10: Release

**Exit:** installable packages for all three platforms, with the core features tested on each.

- Windows: Recycle Bin, ACL view, long paths. macOS: signing, consent prompts, bundles.
- Packages: AUR, `.deb`, `.rpm`, AppImage; MSI or MSIX; DMG. Decide on Flatpak after testing its limits.
- Accessibility review with a real screen reader on each platform.
