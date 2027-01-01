# Vertical slices

A slice is one user-facing capability with everything it needs: types, rules, side effects and views. To change a feature you should open one folder.

## Slice list

| Slice | Owns | First milestone |
| --- | --- | --- |
| `browse` | One folder view: listing, sort, filter, selection, history, path bar | M1 |
| `workbench` | Tabs, panes, windows, session restore | M1 |
| `places` | Sidebar, pinned folders, volumes, mounting and ejecting, the line that opens the trash | M1 |
| `picker` | Choosing files for other programs: which files fit, the name to save under, the answer | M10 |
| `transfer` | Create, rename, copy, move, trash, delete, change permissions, clipboard, undo | M2 |
| `trash` | What was thrown away: list, put back, delete for good | M2 |
| `apps` | Choosing the app that opens a file, once or for good | M1 |
| `editor` | One text file: its form on the disk, editing, saving, changes from outside | M3 |
| `terminal` | One shell: its screen, its keys, what runs in it | M3 |
| `geode` | One folder as a tree, for working in it | M3 |
| `git` | Status, history and its graph, diffs, commits, branches, stash, pull and push | M4 |
| `remote` | Connections to SFTP, S3 and FTP servers | M5 |
| `properties` | What is known about files, an edit of their permissions until it is applied, checksums | M6 |
| `preview` | Sidebar with the preview, quick preview, viewers, thumbnails, presenting | M7 |
| `guests` | Guests of a talk: who is in, who has control, what that allows, the network to them | M11 |
| `web` | Browser tabs: addresses, the engine and its choice, what a page may use, downloads | M13 |
| `usage` | What takes the room on a drive or in a folder: the scan, the tree, rings and treemap | M6 |
| `updates` | New versions of Onyx: look, download, check the signature, replace | M10 |
| `player` | Films and music: stream, clock, controls, subtitles | M7 |
| `archive` | Create, extract and browse archives | M8 |
| `search` | Recursive name and content search | M9 |
| `palette` | Command palette | M9 |
| `appearance` | Choosing theme and icons, and remembering it | M0 |
| `settings` | Other preferences, key bindings | M9 |

## Inside a slice

```text
slices/browse/
├── logic/                     onyx-browse (no GPUI)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs             module docs and the public surface only
│       ├── listing.rs         one concept per file
│       ├── sort.rs
│       ├── selection.rs
│       └── history.rs
└── ui/                        onyx-browse-ui
    ├── Cargo.toml
    └── src/
        ├── lib.rs
        ├── browse_view.rs     the GPUI entity: holds logic state, emits events
        ├── list_view.rs
        ├── path_bar.rs
        └── event.rs           BrowseEvent: everything the slice tells the app
```

Name files after the concept they hold. Do not create `utils.rs`, `helpers.rs`, `types.rs` or `common.rs`.

## Logic or UI?

| Logic crate | UI crate |
| --- | --- |
| State types and transitions | Layout, colour, animation |
| Decisions ("can this be pasted here?") | Turning keys and clicks into calls on logic |
| Parsing and errors | Turning errors into words and layout |
| Calls to `onyx-fs`, `onyx-platform` | Spawning tasks and calling `cx.notify()` |

A quick test: if a rule could be wrong and you would want a unit test for it, it belongs in logic. Logic state is plain Rust that a test can build and call without a window.

## How slices talk

Slices do not import each other. They have two ways out:

1. **Events up.** A view emits a typed event (`EventEmitter<BrowseEvent>`). The app crate subscribes and calls the other slice.
2. **Shared vocabulary down.** Types that several slices speak, such as `AbsPath` or `Entry`, live in `onyx-core`.

If two slices need the same behaviour, move that behaviour to `foundation/`. If one slice needs to show another's view, such as the preview panel beside the browser, the app places both.

Keep the wiring thin. When `app/onyx` gains an `if` about business rules, that rule belongs in a slice.

## When to share

- **Used once or twice:** write it in place. Duplicating a small piece is cheaper than a wrong abstraction.
- **Third use, or large and stable:** move it to `foundation/ui` or another foundation crate.
- **Anything that affects data safety** is shared from the first use. There is one copy routine and one delete routine in the whole project.
