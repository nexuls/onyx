# Architecture

This is the short version. The working documents are in [`.agents/architecture`](../../.agents/architecture/overview.md).

## The shape

Onyx is a Cargo workspace of 49 crates. Dependencies point down only.

```text
 app/onyx        the program: windows, and the wiring between features
     │
 slices/*        20 features, nearly all as two crates: ui ──► logic
     │           (no feature may depend on another)
 foundation/*    file system, jobs, platform, shared UI, theme
     │
 foundation/core domain types: pure, no I/O
```

`cargo xtask rules` reads the real dependency graph and fails if a crate breaks this. It is not left to review.

## Five ideas that shape the code

1. **Features are slices.** To change git, open `slices/git`. Slices talk through typed events, and only the app crate connects them.
2. **Logic knows nothing about the interface.** Every `logic` crate builds and is tested without GPUI, so rules can be tested without a window.
3. **Input is parsed once.** A path becomes an `AbsPath`, a branch a `BranchName`. Inside, nobody checks again. Dangerous actions need a token such as `ConfirmedDelete`, which only a confirmation creates.
4. **The UI thread never waits.** An open folder, a repository, a film and a copy each have threads of their own. There is no async runtime.
5. **One door for writing.** Only `onyx-fs` changes the user's files. Clippy rejects `std::fs::write`, `rename`, `remove_file` and eight similar functions everywhere else.

## The features

| Slice | Owns |
| --- | --- |
| `browse` | one folder: list, grid, sort, filter, selection |
| `workbench` | tabs, panes, session |
| `places` | sidebar, pinned folders, drives |
| `transfer` | copy, move, rename, trash, permissions, undo |
| `trash` | what was thrown away |
| `editor` | text files and Markdown |
| `terminal` | shells in tabs |
| `geode` | a folder as a workspace |
| `archive` | looking into archives, extracting and making them |
| `git` | status, diffs, history, commits, branches, servers |
| `properties` | details, permissions, checksums |
| `preview` | pictures, PDFs, tables, documents, presenting |
| `guests` | guests of a talk, control, their connection |
| `player` | films and music |
| `web` | browser tabs, the engine that draws them |
| `apps` | "open with", Onyx as the default |
| `picker` | choosing files for other programs |
| `updates` | new versions: find, check, replace |
| `appearance` | themes and icons |
| `settings` | the file that settings are kept in |

## Processes

Onyx keeps risky work outside of its own process.

```mermaid
flowchart LR
  App[Onyx window] -- opened file --> Helper[Helper: Onyx again, locked in]
  Helper -- pixels, text --> App
  App -- opened film --> F[ffmpeg in bwrap]
  App -- a copy --> L[LibreOffice in bwrap]
  L -- PDF --> Helper
  App -- arguments, never a shell --> Git[git]
  App -- addresses --> Curl[curl]
  Curl -- picture --> Helper
  App -- slides and notes, encrypted --> Guests[Guests of a talk]
```

When other programs choose files with Onyx, the window for that is one more process (`onyx --file-chooser`), started by the desktop. If it fails, the Onyx that is open goes on, see [0029](../../.agents/decisions/0029-default-file-manager.md).

[Security](03-security.md) says how strong each of these walls is.

## Main technology

| Need | Choice | Why |
| --- | --- | --- |
| Interface | GPUI through `gpui-kit` | [0001](../../.agents/decisions/0001-gpui-kit.md) |
| Git | the installed `git` | [0011](../../.agents/decisions/0011-installed-git.md) |
| Unknown files | a helper process | [0013](../../.agents/decisions/0013-decoding-process.md) |
| PDF | `hayro` | [0014](../../.agents/decisions/0014-hayro.md) |
| Films and music | the installed `ffmpeg` | [0015](../../.agents/decisions/0015-ffmpeg.md) |
| Guests of a talk | WebRTC with `str0m`, and a small meeting point | [0022](../../.agents/decisions/0022-webrtc-for-guests.md) |
| Terminal | `alacritty_terminal` | [0009](../../.agents/decisions/0009-terminal-engine.md) |

All 23 decisions, with their alternatives, are in the [decision log](../../.agents/decisions/README.md).
