# M1: Browse

**Goal:** explore local files quickly and pleasantly. Nothing in this milestone can change a file.
**Features:** BRW-01 to BRW-10, WRK-01, WRK-03, WRK-05, PLC-01, PLC-03, APP-01, APP-06

**Status:** usable. What is left is under [Still open](#still-open).

## Exit criteria

- [ ] Browse the whole home folder by mouse alone, and by keyboard alone (the sidebar and the header cannot be reached by keyboard yet)
- [ ] A folder of 100,000 files opens (done) and scrolls (not measured) within the [targets](../product/vision.md#performance-targets), with measurements recorded
- [x] Creating, renaming and deleting files in a terminal shows up without a manual refresh
- [x] Denied, missing, empty and slow folders each show a clear state
- [x] Switching tabs keeps each tab's selection, scroll position and history

## Still open

- [ ] Rubber band selection (BRW-06)
- [ ] Resizable columns (BRW-02)
- [ ] Completion while typing a path (BRW-05)
- [ ] Choose another app to open a file (APP-06)
- [ ] Icons per file type (APP-16)
- [ ] Keyboard access to the sidebar and the header
- [ ] Remember grid or list, sorting, hidden files and the sidebar between starts
- [ ] Frame rate while scrolling 100,000 files, and while dragging

## Tasks

As planned at the start. Tasks 1, 2, 5, 6 and 7 are done, with one change: a thread for each open folder replaces the I/O pool ([0007](../decisions/0007-one-thread-per-open-folder.md)), so `onyx-jobs` moved to M2.

### 1. Listing

- `onyx-fs`: read a folder into batches of `Entry`, with cancellation. One unreadable entry does not fail the folder.
- `onyx-jobs`: the I/O pool and `CancelToken`.
- `onyx-testkit`: a fixture that builds a folder tree in a temporary directory.
- **Done when:** a benchmark lists 100,000 generated files, and tests cover links, non-UTF-8 names and denied folders.

### 2. Browse logic

- `Listing`, sorting with cached keys, filter, hidden files, `Selection` and `History`.
- **Done when:** property tests show that sorting is a total order and that selection survives re-sorting and live updates.

### 3. List view

- Virtual table with sortable, resizable columns, plus every state from the design system.
- Mouse and keyboard selection, including ranges, toggles and rubber band. Type-to-find.
- **Done when:** UI tests cover each way of selecting.

### 4. Navigation

- Path bar with breadcrumbs, editing and completion. Back, forward and up, including mouse buttons. A status line in each folder.
- Open files with the default app, or choose one.
- **Done when:** going back restores the selection and scroll position.

### 5. Tabs

- `workbench` slice: open, close, reorder, reopen closed. Each tab owns a browse view.
- Panes: split by key, menu or by dragging a tab to an edge (added at the user's request, moved here from M6, see [0008](../decisions/0008-panes-as-cards.md)).
- "At least one tab" is part of the type, so closing the last one is an explicit decision.
- **Done when:** the exit criterion on switching tabs passes in a UI test.

### 6. Sidebar

- Resizable and closable (added at the user's request).
- Standard folders, and volumes with capacity that update when a drive is plugged in.
- **Done when:** plugging in a USB drive shows it within two seconds, and the app still works without UDisks2.

### 7. Live updates

- Watch open folders, merge events, and list again after overflow or refocus.
- **Done when:** creating 10,000 files in a loop keeps the window responsive.

### 8. Grid view and finish

- Grid with adjustable size, using kind icons (thumbnails arrive in M4).
- Motion, light and dark, and a pass over all states with screenshots.

## Risks

| Risk | Plan |
| --- | --- |
| The Kit's table does not fit a file list (rubber band, inline rename, drag) | Test it first in task 3; fall back to `uniform_list` with our own columns |
| Reading metadata for every entry is slow | Show names first, then fill in metadata, starting with visible rows |

## Not included

- Any change to files, and cut, copy or paste: M2.
- Mounting volumes: M3.
- Previews and thumbnails: M4.
