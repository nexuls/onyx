# M2: Transfer

**Goal:** manage files for real, without ever being afraid of losing one.
**Features:** TRN-01 to TRN-09, PLC-02, PLC-06, WRK-02, APP-07

**Status:** files can be copied, moved, renamed, deleted and brought back. What is left is under [Still open](#still-open).

## Exit criteria

- [x] Copy, move, rename, trash and undo work in the running app
- [x] Every case in the [data safety list](../architecture/data-safety.md#tests-required-for-any-new-write-path) has a test
- [ ] Files can be exchanged with another file manager. Seen so far: `wl-paste` reads what Onyx copied, and Onyx reads files that another program offers

## Still open

- [ ] Drag and drop inside Onyx and with other apps (TRN-08). First decide which part of a row takes the file and which draws the selection box
- [ ] Trash: browse, restore, empty (PLC-06)
- [ ] Pinned folders (PLC-02)
- [ ] Tabs and panes return at the next start (WRK-02)
- [ ] Open a terminal in this folder (APP-07)
- [ ] Create a symbolic link (the rest of TRN-09)
- [ ] Show which files were cut, by drawing them fainter

## Tasks

Tasks 1 to 5 are done, except drag and drop.

### 1. Clipboard prototype

- Offer and read files on Wayland, which GPUI cannot do ([0004](../decisions/0004-file-clipboard.md)).

### 2. Safe primitives

- Create, rename, copy, delete and trash in `onyx-fs`. None of them replaces anything.
- **Done when:** the data safety list passes, also on a small second volume.

### 3. Jobs

- `onyx-jobs`: a thread for each job, with progress, pause, cancel and questions.

### 4. Transfer logic

- Requests, conflicts, a journal of what was done, undo and redo.
- **Done when:** every kind of job but permanent deletion can be undone and redone in a test.

### 5. Interface

- Cards for running jobs, the question about a taken name, naming in place, the menu, drag and drop.

### 6. Around it

- Trash view, pinned folders, session restore, "open terminal here".

## Risks

| Risk | Plan |
| --- | --- |
| Losing data | The primitives and their tests came before any interface that calls them |
| A desktop whose clipboard refuses us | Files still move inside Onyx; try GNOME and KDE before the daily use checkpoint |
| Dragging and the selection box want the same gesture | Decide with a prototype. One idea: chosen entries are dragged, others start the box |

## Not included

- Bulk rename and protected files: M6.
- Restoring a job that was running when the computer went off. Whatever was half copied stays as a hidden file, `.onyx-….part`.
