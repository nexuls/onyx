# 0010: Geode, a folder as a workspace with tabs of its own

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

The user wants to turn the file manager into something like an IDE for the open folder: a tree in the sidebar, files and terminals in tabs, and a close button that leads back. The explorer should stay as it is. They asked for a cool name.

## Decision

- It is called **Geode**: a plain stone that shows its crystals once it is opened.
- Geode takes the place of the explorer **in the same window**. The sidebar holds the tree, and its close button leads back.
- **Several folders are open together** (added later the same day, at the wish of the user). They are tabs in the sidebar, which are there in the explorer as well. Each stays alive below the others, so its terminals go on. Going back to the explorer therefore loses nothing and never asks. Closing the tab of a folder ends it.
- Geode has **panes and tabs of its own**. The explorer waits below, with everything that is open in it.
- Each folder is remembered as it was left: its tabs, its panes, and what was unfolded. The last twelve folders are kept, and those that were open return at the next start.
- **One click shows a text in a passing tab.** The next one takes its place. Two clicks on the file or on the tab, or a change to the text, keep it.
- Tabs in Geode hold files and terminals, not folders, since the tree shows those. A **start page** fills a pane in which nothing is open.
- The tree is a slice, `geode`. What it needs from others, such as deleting files, the app connects as it does for `browse`.

## Consequences

- `Files` in the app exists once for the explorer and once for each folder that was on screen. Whatever concerns all open files, such as closing the window or following a rename, has to ask all of them (`Shell::all_files`).
- A file can be open in the explorer and in Geode at once. The editor notices changes of the file, so neither text is overwritten without a question.
- After a start, only the folder on screen is loaded. The others follow when they are visited.
- Passing tabs return as kept ones at the next start.
- Terminals of a folder end when its tab is closed, after a question if something runs in them.

## Alternatives

- **The same tabs, with only the sidebar changed:** less code, but tabs of unrelated folders would lie among the files of a project, and closing could not lead back to where the user was.
- **A second window:** clear, but not what was asked for, and Onyx has only one window so far (WRK-04).
