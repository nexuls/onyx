# Architecture overview

Onyx is a Cargo workspace of small crates in three layers, plus tooling. Features are vertical slices. Each slice splits into a logic crate and a UI crate.

```text
            ┌───────────────────────────────────────────────┐
 app/       │ onyx   the binary: wires slices, owns windows │
            └───────────────┬───────────────────────────────┘
                            ▼
            ┌───────────────────────────────────────────────┐
 slices/    │ browse  workbench  places  transfer  preview …│
            │   ui ──► logic      (no slice ──► other slice)│
            └───────┬───────────────────┬───────────────────┘
                    ▼                   ▼
            ┌──────────────┐  ┌───────────────────────────────┐
foundation/ │ ui (GPUI)    │  │ fs, jobs, platform             │
            └───────┬──────┘  └───────────────┬───────────────┘
                    ▼                         ▼
            ┌───────────────────────────────────────────────┐
            │ theme ──► core                      (both pure)│
            └───────────────────────────────────────────────┘
```

Dependencies point down only. `cargo xtask check` enforces this from `cargo metadata`, so it does not rely on review. The rule itself is in `xtask/src/rules/layers.rs`; keep it and the table below in step.

## Folders

```text
onyx/
├── app/onyx/                 binary, composition root
├── foundation/
│   ├── core/                 onyx-core: domain types; pure, no I/O
│   ├── fs/                   onyx-fs: read and write the file system safely
│   ├── jobs/                 onyx-jobs: long work, progress, cancel
│   ├── platform/             onyx-platform: OS services behind traits
│   ├── talk/                 onyx-talk: what host and guests of a talk say; pure, no I/O
│   ├── theme/                onyx-theme: palettes and theme file formats; pure, no I/O
│   ├── ui/                   onyx-ui: design tokens and shared components
│   └── testkit/              onyx-testkit: fixtures and fakes (dev only, from M1)
├── slices/<name>/logic/      onyx-<name>
├── slices/<name>/ui/         onyx-<name>-ui
└── xtask/                    repo automation
```

## What each layer may do

| Crate | May depend on | Must not |
| --- | --- | --- |
| `onyx-core` | small pure crates | do I/O, know GPUI or the OS |
| `onyx-theme` | `core` | do I/O, know GPUI or the OS |
| `onyx-talk` | nothing of Onyx, as the page for browsers is built from it | do I/O, know the rules of who may do what |
| `onyx-fs`, `onyx-jobs`, `onyx-platform` | `core`, `theme` | know GPUI or any slice |
| `onyx-ui` | `core`, `theme`, GPUI Kit | know any slice, do I/O |
| `onyx-<slice>` (logic) | foundation except `ui` | depend on GPUI or another slice |
| `onyx-<slice>-ui` | its own logic, `ui`, `talk`, `theme`, `core` | do I/O directly, depend on another slice |
| `onyx` (app) | everything | hold business rules |

The foundation crates have one internal rule: `fs`, `jobs` and `platform` depend on `core` and `theme`, not on each other. Long `onyx-fs` functions take a closure that hears about progress and may stop them, so they need not know about jobs.

## How a user action flows

Example: the user drops three files on a folder.

1. `onyx-browse-ui` receives the drop and emits `BrowseEvent::FilesDropped { files, into }`.
2. The app crate translates that into a `Request` for the transfer slice.
3. `onyx-transfer` starts it as a job on its own thread. What cannot be done, such as copying a folder into itself, is reported by name and does not stop the rest.
4. The job works through `onyx-fs`. Progress and questions arrive over channels; of the progress only the latest is kept.
5. `onyx-transfer-ui` shows progress. The file watcher tells `browse` that the folder changed.

`browse` never learns that `transfer` exists. That is what lets either be replaced.

## Technology

| Need | Choice | Status |
| --- | --- | --- |
| UI framework | GPUI through `gpui-kit` | decided, [0001](../decisions/0001-gpui-kit.md) |
| Errors | `thiserror` in libraries, `anyhow` only in `app` and `xtask` | decided |
| Trash | `trash` | planned, check restore support per OS in M2 |
| File watching | `notify` | planned |
| Drives on Linux | UDisks2 over D-Bus (`zbus`) | in use, [0012](../decisions/0012-udisks2.md) |
| Checksums | `blake3`, and `sha2` and `md-5` of RustCrypto | in use |
| Archives | `zip`, `tar` with codecs, `sevenz-rust2`, and `rars` for reading only, in a process of its own | in use, [0027](../decisions/0027-archives.md) |
| Text editor | the code editor of `gpui-kit`, with `syntect` for the colours | in use |
| Terminal | `alacritty_terminal` | decided, [0009](../decisions/0009-terminal-engine.md) |
| Git | the installed `git` program | decided, [0011](../decisions/0011-installed-git.md) |
| SFTP, S3 and FTP | undecided | compare in M5 |
| PDF | `hayro`, in a process of its own ([0013](../decisions/0013-decoding-process.md)) | decided, [0014](../decisions/0014-hayro.md) |
| Audio and video | the installed `ffmpeg` program, sound through `cpal` | decided, [0015](../decisions/0015-ffmpeg.md) |
| Fuzzy matching | `nucleo-matcher` | planned |
| Dates | `jiff` | planned |

Versions live in the root `Cargo.toml`. A planned entry becomes a decision when it is first added.
