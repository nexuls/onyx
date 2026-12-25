# M3: Workspace tools

**Goal:** change a text file and run a command without leaving the window.
**Features:** WRK-06, EDT-01 to EDT-04, TRM-01 to TRM-04

**Status:** built on 2026-12-25.

## Exit criteria

- [x] A config file is edited and saved without changing its encoding, line endings or permissions
- [x] A terminal is open in the pane beside it
- [x] Both return at the next start
- [x] No way of closing a tab or the window loses unsaved text without asking

## Tasks

### 1. Tabs that hold anything

- The app decides what a tab holds: a folder, a file or a terminal. The `workbench` slice still knows only tabs.
- A tab can ask to be kept: unsaved text and running programs are not closed without a question.
- The session file and "reopen closed tab" know all kinds. Sessions of older versions are still read.
- **Done when:** folders behave as before, and commands about files do nothing in other tabs.

### 2. Saving text safely

- `onyx-fs` gets a way to give a file of the user new content. It never leaves half a file, keeps permissions, owner, tags and links, and refuses if the file is not the one that was read.
- **Done when:** the [data safety list](../architecture/data-safety.md#tests-required-for-any-new-write-path) passes for it.

### 3. Editor

- Logic: tell text from other files, find out encoding and line endings, and write both back the same way. What cannot be written back byte for byte is opened for reading only.
- Interface: the code editor of `gpui-kit`, a line about the file, and a notice when the file changed on the disk.
- Commands: edit, save, find, replace, go to line.

### 4. Terminal

- Logic: a shell in a folder, its screen, and the bytes for each key. No GPUI.
- Interface: draws the screen, with selection, copy, paste and scrolling.
- Nearly every key belongs to the shell. Those that Onyx keeps are listed with the shortcuts.
- **Done when:** heavy output, such as `cat` of a large file, does not make the window stutter.

### 5. Together

- Try both in the running app, look at pictures in both themes, measure drawing.

## Risks

| Risk | What we do |
| --- | --- |
| Drawing a terminal is slow | Measure it early, with a full screen that changes in every frame |
| Shortcuts of Onyx and of the shell collide | The shell wins inside a terminal. A few keys with Ctrl+Shift or Tab stay with Onyx |
| The editor of the Kit changes text on its own | Compare what it holds with what was read before saving is offered |

## Not included

- Autocomplete and language servers. Not planned at all. Opening a whole folder was not planned either, but the user asked for it after M3, see [Geode](../decisions/0010-geode.md).
- Getting unsaved text back after a crash. Worth a feature of its own if someone misses it.
- Themes for the terminal other than the one in use.

## Still open

- A file that another program renames or moves while it is open: the tab says that the file is gone, but does not follow it. It follows when Onyx does it.
- The tree of Geode has no choice of several files, and no search by typing.
- On Windows nothing tells which program runs in a shell, so closing such a tab does not ask.
- Not tried with a person at the keyboard: input methods for Chinese, Japanese and Korean, and dropping files on a terminal.
- No search in the text of a terminal, and links in it cannot be clicked.
