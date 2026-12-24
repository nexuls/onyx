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
| `onyx` | `app/onyx` | Startup and the window frame | `main.rs`, `shell.rs` |
| `onyx-appearance` | `slices/appearance/logic` | Choice of theme and icons, settings file | `resolve.rs` (choice to look), `store.rs`, `catalogue.rs` |
| `onyx-appearance-ui` | `slices/appearance/ui` | The page to pick them | `model.rs` (keeps the look current), `view.rs`, `card.rs`, `preview.rs` |
| `onyx-core` | `foundation/core` | Domain types, one per file | `abs_path.rs`, `entry_name.rs`, `new_name.rs` |
| `onyx-fs` | `foundation/fs` | Safe writing; so far only files of Onyx itself | `own_file.rs` |
| `onyx-platform` | `foundation/platform` | OS services; so far themes and folders | `themes.rs` (the trait), `themes/freedesktop.rs` and its folder (Linux) |
| `onyx-theme` | `foundation/theme` | Colours, and readers for theme formats | `palette.rs` (Strata), `derive.rs`, `built_in.rs`, `gtk.rs`, `kde.rs`, `qt.rs`, `icon_theme.rs` |
| `onyx-ui` | `foundation/ui` | Design system on GPUI | `tokens/metrics.rs` (sizes), `theme.rs` (the active look), `kit_theme.rs` (maps onto the Kit), `components/`, `testing.rs`, `examples/gallery/` |
| `xtask` | `xtask` | Repository checks | `check.rs`, `commits.rs`, `rules/` (one file per rule) |

## Finding things

| Looking for | Go to |
| --- | --- |
| What a feature ID means | [features](../product/features.md) |
| Which crate should own new code | [overview](../architecture/overview.md#what-each-layer-may-do) |
| Why something is the way it is | [decisions](../decisions/README.md) |
