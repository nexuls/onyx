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
├── assets/brand/        logos and app icons, and the script that writes them
├── packaging/linux/     desktop entry and installer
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
| `onyx` | `app/onyx` | Startup, the window frame, and what connects the slices | `main.rs`, `shell.rs` and its folder (frame, sidebar, settings dialog, commands, `transfers.rs` which connects files and jobs), `menu.rs` (the menu of a file), `shell/geode.rs`, `shell/geode_heading.rs`, `shell/geode_list.rs`, `shell/geode_menu.rs` and `shell/tree.rs` (folders in Geode, their list and the line that folds it, the button for more, the tree), `shell/geode_folder.rs` (the views of one folder), `shell/geode_sidebar.rs` (Files, Changes and History in the sidebar), `shell/status_bar.rs` (the line at the bottom), `shell/repositories.rs` and `trust.rs` (the question before a repository runs programs), `files/peeking.rs` (passing tabs), `files/git.rs` (tabs with repositories, commits and changes), `shell/apps.rs` (opens files with another app), `shell/closing.rs` and `closing.rs` (the question before something is lost), `versions.rs` (connects each view with the repository around it), `terminal.rs` (opens the terminal of the system), `keys.rs` (binds every key; which ones the shell gets), `shell/geode.rs` (swaps the explorer for Geode, and back), `shell/places.rs`, `tab.rs` and its folder (what is in a tab: a folder, a file, a terminal, a repository, a commit, the current changes, or the start page of Geode), `files.rs` and its folder (all tabs of the explorer, or of Geode; `folders.rs`, `opening.rs`, `editing.rs`, `shells.rs`), `settings.rs` and its folder (the settings dialog and its pages), `memory.rs` (what is kept until the next start), `start.rs` (first folders, size of the window) |
| `onyx-appearance` | `slices/appearance/logic` | Choice of theme and icons, settings file | `resolve.rs` (choice to look), `settings.rs`, `catalogue.rs` |
| `onyx-appearance-ui` | `slices/appearance/ui` | The pages to pick them | `model.rs` (keeps the look current), `pages.rs`, `card.rs`, `preview.rs` |
| `onyx-apps` | `slices/apps/logic` | Which app shall open a file | `list.rs` (order, search, mark) |
| `onyx-apps-ui` | `slices/apps/ui` | The dialog that asks | `apps_view.rs` and its folder, `actions.rs` (keys) |
| `onyx-browse` | `slices/browse/logic` | One folder: rows, order, selection, history; how folders are shown | `feed.rs` and `feed/worker.rs` (the thread that lists and watches), `feed/counter.rs` (the thread that counts what is in folders), `rows.rs`, `selection.rs`, `lattice.rs` (which entries a box touches), `history.rs`, `view_settings.rs`, `columns.rs` (widths, and which fit), `completion.rs` (a path that is being typed), `examples/measure.rs` |
| `onyx-browse-ui` | `slices/browse/ui` | The view of a folder | `browse_view.rs` (state), its folder (`commands.rs`, `render.rs`, `arrangement.rs`, `scrolling.rs`, `band.rs` (rubber band), `naming.rs` (renaming in place), `dropping.rs` (dragged files), `edge.rs` (scrolling at the ends), `menu.rs`, `updates.rs`), `list.rs`, `grid.rs`, `header.rs`, `path_bar.rs` and its folder (`field.rs`, `suggestions.rs`), `actions.rs` (keys), `shortcuts.rs` (what the list of keys says), `examples/draw.rs` (frame time) |
| `onyx-core` | `foundation/core` | Domain types, one per file | `abs_path.rs`, `entry_name.rs`, `entry.rs`, `place.rs`, `file_types.rs` (guesses a type from a name), `name_key.rs` (sorts names naturally), `marks.rs` (what version control says about files on screen), `permissions.rs` (`rw-r--r--`) |
| `onyx-editor` | `slices/editor/logic` | A text file: opening it, and saving it in the form it had | `document.rs`, `form.rs` (encoding, line endings), `indent.rs`, `language.rs`, `sniff.rs` (is this file text?), `watch.rs` |
| `onyx-editor-ui` | `slices/editor/ui` | The view that edits one | `editor_view.rs` and its folder (`toolbar.rs`, `crumbs.rs` (the way to the file), `saving.rs`, `disk.rs` (changes from outside, new paths), `notice.rs`, `line.rs`, `status_line.rs` (the part of a text in the status bar), `edges.rs` (fades and the scrollbar)), `actions.rs` (keys) |
| `onyx-fs` | `foundation/fs` | Reading and watching folders; the only place that changes files | `read.rs`, `count.rs`, `watch.rs`, `watch_many.rs` (many folders at once), `watch_paths.rs` (folders or whole trees, with what changed), `change/` (new content for a file, create, copy, link, rename, delete, and `stamp.rs`, which notices changes), `trash/` (also lists and erases), `stored_path.rs` (paths in settings files), `category.rs`, `own_file.rs`, `settings_file.rs` (one for each slice that has settings) |
| `onyx-geode` | `slices/geode/logic` | A folder as a tree, kept current | `tree.rs` (which lines there are), `feed.rs` and `feed/worker.rs` (the thread that lists and watches the unfolded folders) |
| `onyx-geode-ui` | `slices/geode/ui` | Draws the tree and gives it the keys | `tree_view.rs` and its folder (`head.rs`, `line.rs`, `moving.rs`, `naming.rs`, `menu.rs`, `render.rs`), `actions.rs` (keys) |
| `onyx-git` | `slices/git/logic` | Git repositories, read with the installed git | `git.rs` (finds the program, starts every command), `settings.rs` (keeps a repository from running programs), `read.rs` (the closed list of questions), `repository.rs`, `look.rs` (finds one on a thread of its own), `vantage.rs` (a repository on the paths that the user sees), `status.rs` and its folder (branch, changed files and their marks), `diff.rs` and its folder (what changed in files: `parse.rs`, `header.rs` and `hunks.rs` read what git writes, `sheet.rs` prepares lines to be drawn, `shown.rs` their text, `words.rs` finds what differs in a line, `rows.rs` places lines in one column or two, `colors.rs` colours the code), `comparison.rs` (reads a diff on a thread of its own), `examples/diff.rs` (measures all that), `history.rs` and its folder (reads commits as a stream: `records.rs` and `commit.rs` read what git writes, `lanes.rs` works out the lines of the graph, `search.rs`), `examples/history.rs` (measures it), `unfinished.rs` (a merge or rebase that was stopped), `feed.rs` and its folder (keeps the state current: `worker.rs` is the thread, `watches.rs` decides which folders are watched, `places.rs` what a change means), `examples/follow.rs` (shows what the feed sees), `process.rs`, `commit_id.rs`, `branch_name.rs`, `repo_path.rs` (names that are safe to hand to git), `programs.rs` (lists what a repository would run), `known.rs` (accepted programs and unsent messages), `status/choices.rs` (what can be staged), `action.rs` and its folder (the closed list of changes: `run.rs` does them, `command.rs` and `stage.rs` write the commands, `push.rs` finds the server), `process/acting.rs` (runs a git that must not be killed), `tests/hostile/` (every known trap) |
| `onyx-git-ui` | `slices/git/ui` | Git as the user sees it; changed files with their lines, the history with its graph, and what other views show of a repository | `diff_view.rs` and its folder (`page.rs` knows where everything is, `render.rs` puts together what is in sight, `paint.rs` draws a row, `coloring.rs` fetches colours, `inks.rs` has those of each background), `examples/diff.rs` (shows any diff, also as pictures), `examples/scroll.rs` (measures frames), `history_view.rs` and its folder (`reading.rs` takes commits as they arrive, `finding.rs` searches, `commits.rs` holds them, `row.rs`, `graph.rs` and `badges.rs` draw one), `examples/history.rs` (shows any history, also as pictures), `examples/scroll_history.rs` (measures frames), `changes_view.rs` and its folder (the page of a commit, of the current changes or of one file), `repository_page.rs` and its folder (the tab of a repository), `repository_view.rs` and its folder (changes or history, for that page and for the sidebar), `commit_box.rs`, `status_line.rs` (the part of git in the status bar), `repository_model.rs` and its folder (an open repository; `acting.rs` does one thing after the other), `choice.rs` (one click or two), `file_list.rs` (changed files as a way to their diffs, with staging), `ground.rs` (what a view lies on), `testing.rs` (a window for the tests), `actions.rs` (keys), `folder.rs` (the repository around a folder), `repositories.rs` (each open one, once), `words.rs` (the branch in a few words) |
| `onyx-jobs` | `foundation/jobs` | Long work on a thread of its own | `job.rs`, `control.rs` (pause and cancel) |
| `onyx-places` | `slices/places/logic` | Standard folders, volumes and pinned folders, kept current | `follow.rs`, `places.rs`, `pins.rs`, `board.rs` (every line of the sidebar) |
| `onyx-places-ui` | `slices/places/ui` | The sidebar | `places_view.rs` and its folder (`keys.rs`, `render.rs`, `place.rs`, `drive.rs`, `shortcuts.rs`) |
| `onyx-platform` | `foundation/platform` | OS services: themes, folders, volumes, the clipboard for files, terminals, installed apps | `themes.rs` (the trait), `themes/freedesktop.rs`, `user_folders.rs`, `terminal.rs`, `launch.rs` (starts a program and lets go), `apps.rs` (the trait) and its folder, `file_types.rs` (the shared MIME database), `volumes.rs` and its folder, `clipboard.rs` and its folder (`service.rs` is the trait) |
| `onyx-terminal` | `slices/terminal/logic` | A shell and the screen it writes to | `terminal.rs`, `shell.rs` (which program, and what it is doing), `screen.rs`, `keys.rs` (key to bytes), `mouse.rs`, `colors.rs`, `quoting.rs` (paths dropped on it) |
| `onyx-terminal-ui` | `slices/terminal/ui` | Draws it and gives it the keys | `terminal_view.rs` and its folder (`paint.rs`, `grid.rs`, `typing.rs`, `mouse.rs`, `activity.rs`), `looks.rs` (its sixteen colours), `actions.rs` (keys) |
| `onyx-testkit` | `foundation/testkit` | Folder trees and git repositories for tests, always in a temporary folder | `tree.rs`, `repo.rs` |
| `onyx-theme` | `foundation/theme` | Colours, and readers for theme formats | `palette.rs` and its folder (`strata.rs`, `github.rs`), `change.rs` (behind changed lines), `derive.rs`, `built_in.rs`, `gtk.rs`, `kde.rs`, `qt.rs`, `icon_theme.rs`, `icons.rs` (the icon of a file) |
| `onyx-transfer` | `slices/transfer/logic` | Changing files as jobs that can be undone | `request.rs`, `engine.rs` and its folder (`place.rs` puts one item in its place, `link.rs`, `trash.rs`, `undo.rs`), `conflict.rs`, `journal.rs`, `history.rs`, `names.rs` ("photo (2)"), `dropped.rs` (move or copy), `report.rs` |
| `onyx-transfer-ui` | `slices/transfer/ui` | Cards of jobs, questions, commands | `model.rs` and its folder (`jobs.rs`, `notices.rs`, `clipboard.rs`), `view.rs` and its folder (`cards.rs`, `bell.rs` (the bell and its list), `question.rs`), `actions.rs` (keys), `words.rs`, `titles.rs` |
| `onyx-trash` | `slices/trash/logic` | What is in the trash of every local drive, kept current | `feed.rs` (the thread that lists and watches), `list.rs` |
| `onyx-trash-ui` | `slices/trash/ui` | The list of it, putting back, deleting for good | `trash_view.rs` and its folder, `row.rs`, `actions.rs` (keys) |
| `onyx-ui` | `foundation/ui` | Design system on GPUI | `logo.rs` (our marks, and all icons of the app), `tokens/metrics.rs` (sizes), `tokens/motion.rs`, `glide.rs`, `hover.rs`, `fade.rs` (edges of what scrolls), `menu.rs` (rows of menus), `theme.rs` (the active look), `carry.rs` and its folder (files dragged between slices), `shortcuts.rs` (describes a command and finds its keys), `kit_theme.rs` (maps onto the Kit), `components/`, `testing.rs`, `examples/gallery/` |
| `onyx-workbench` | `slices/workbench/logic` | Panes and their tabs, never empty; the width of the sidebar; what returns at the next start | `workspace.rs`, `layout.rs` (the tree of panes), `area.rs`, `landing.rs` (where a dragged tab goes), `tabs.rs`, `closed_tabs.rs`, `sidebar.rs`, `session.rs` (the file of open tabs), `geodes.rs` (what was open in each folder in Geode, and which part of its sidebar was in front) |
| `onyx-workbench-ui` | `slices/workbench/ui` | Draws the panes and their tabs, dragging, the keys | `workspace_view.rs` and its folder (`stage.rs` places the panes, `pane.rs`, `strip.rs`, `dragging.rs`, `files.rs` (files dropped on a tab), `overlay.rs`), `tab.rs`, `actions.rs`, `shortcuts.rs` |
| `xtask` | `xtask` | Repository checks | `check.rs`, `commits.rs`, `rules/` (one file per rule) |

## Finding things

| Looking for | Go to |
| --- | --- |
| What a feature ID means | [features](../product/features.md) |
| Logos and app icons | [assets/brand](../../assets/brand/README.md) |
| Which crate should own new code | [overview](../architecture/overview.md#what-each-layer-may-do) |
| Why something is the way it is | [decisions](../decisions/README.md) |
