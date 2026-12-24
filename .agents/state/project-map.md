# Project map

Where things are **today**. The intended layout is in the [overview](../architecture/overview.md#folders). Update this when files appear, move or go.

```text
onyx/
├── AGENTS.md            guide for agents, read first
├── CLAUDE.md            symlink to AGENTS.md
├── Cargo.toml           crates, dependency versions, lint levels
├── clippy.toml          lint details; bans std::fs writes outside onyx-fs
├── deny.toml            allowed licenses and sources
├── rust-toolchain.toml  pinned Rust version
├── app/onyx/            the program
├── foundation/          crates shared by slices
├── slices/              features, each with `logic/` and `ui/`
├── xtask/               `cargo xtask`: checks and automation
├── .github/workflows/   CI
├── .githooks/           commit-msg: enforces the git rules
├── .claude/             settings.json: no automatic commit attribution
├── .screenshots/        pictures of the interface, not in git
└── .agents/             plans, architecture, decisions, guides, state
```

## Crates

| Crate | Path | Holds | Key files |
| --- | --- | --- | --- |
| `onyx` | `app/onyx` | Startup, the window frame, and what connects the slices | `main.rs`, `shell.rs` and its folder (frame, sidebar, settings dialog, commands), `files.rs` (a folder view in each tab), `settings.rs` and its folder (the settings dialog and its pages), `memory.rs` (what is kept until the next start), `start.rs` (first folder) |
| `onyx-appearance` | `slices/appearance/logic` | Choice of theme and icons, settings file | `resolve.rs` (choice to look), `settings.rs`, `catalogue.rs` |
| `onyx-appearance-ui` | `slices/appearance/ui` | The pages to pick them | `model.rs` (keeps the look current), `pages.rs`, `card.rs`, `preview.rs` |
| `onyx-browse` | `slices/browse/logic` | One folder: rows, order, selection, history; how folders are shown | `feed.rs` and `feed/worker.rs` (the thread that lists and watches), `rows.rs`, `selection.rs`, `lattice.rs` (which entries a box touches), `history.rs`, `view_settings.rs`, `examples/measure.rs` |
| `onyx-browse-ui` | `slices/browse/ui` | The view of a folder | `browse_view.rs` (state), its folder (`commands.rs`, `render.rs`, `arrangement.rs`, `scrolling.rs`, `band.rs` (rubber band)), `list.rs`, `grid.rs`, `path_bar.rs`, `actions.rs` (keys), `shortcuts.rs` (what the list of keys says), `examples/draw.rs` (frame time) |
| `onyx-core` | `foundation/core` | Domain types, one per file | `abs_path.rs`, `entry_name.rs`, `entry.rs`, `place.rs` |
| `onyx-fs` | `foundation/fs` | Reading and watching folders; writing, so far only files of Onyx itself | `read.rs`, `watch.rs`, `category.rs`, `own_file.rs`, `settings_file.rs` (one for each slice that has settings) |
| `onyx-places` | `slices/places/logic` | Standard folders and volumes, kept current | `follow.rs`, `places.rs` |
| `onyx-places-ui` | `slices/places/ui` | The sidebar | `places_view.rs` and its folder (`keys.rs`, `render.rs`, `shortcuts.rs`) |
| `onyx-platform` | `foundation/platform` | OS services: themes, folders, volumes | `themes.rs` (the trait), `themes/freedesktop.rs`, `user_folders.rs`, `volumes.rs` and its folder |
| `onyx-testkit` | `foundation/testkit` | Folder trees for tests, always in a temporary folder | `lib.rs` |
| `onyx-theme` | `foundation/theme` | Colours, and readers for theme formats | `palette.rs` (Strata), `derive.rs`, `built_in.rs`, `gtk.rs`, `kde.rs`, `qt.rs`, `icon_theme.rs` |
| `onyx-ui` | `foundation/ui` | Design system on GPUI | `tokens/metrics.rs` (sizes), `tokens/motion.rs`, `glide.rs`, `hover.rs`, `theme.rs` (the active look), `shortcuts.rs` (describes a command and finds its keys), `kit_theme.rs` (maps onto the Kit), `components/`, `testing.rs`, `examples/gallery/` |
| `onyx-workbench` | `slices/workbench/logic` | Panes and their tabs, never empty; the width of the sidebar | `workspace.rs`, `layout.rs` (the tree of panes), `area.rs`, `landing.rs` (where a dragged tab goes), `tabs.rs`, `closed_tabs.rs`, `sidebar.rs` |
| `onyx-workbench-ui` | `slices/workbench/ui` | Draws the panes and their tabs, dragging, the keys | `workspace_view.rs` and its folder (`stage.rs` places the panes, `pane.rs`, `strip.rs`, `dragging.rs`, `overlay.rs`), `tab.rs`, `actions.rs`, `shortcuts.rs` |
| `xtask` | `xtask` | Repository checks | `check.rs`, `commits.rs`, `rules/` (one file per rule) |

## Finding things

| Looking for | Go to |
| --- | --- |
| What a feature ID means | [features](../product/features.md) |
| Which crate should own new code | [overview](../architecture/overview.md#what-each-layer-may-do) |
| Why something is the way it is | [decisions](../decisions/README.md) |
