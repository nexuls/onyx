# Upcoming

The working queue, in order. Take from the top. Details are in the linked plan.

## Now: [M0 foundation](../plans/m0-foundation.md)

- [x] 1. Workspace
- [x] 2. Lints
- [x] 3. `cargo xtask check`
- [x] 4. First domain types
- [x] 5. Theme and gallery
- [x] 6. App shell
- [ ] 7. Continuous integration: paused by the user on 2026-12-25, to be taken up later. It runs only when started by hand, see `.github/workflows/ci.yml`. A run of an M1 commit passed on Linux and failed in three places, see [bugs](#bugs). Nothing newer has run to its end

## Also: [M1 browse](../plans/m1-browse.md#still-open)

Every feature is built. What is left is looking at it:

- [ ] 1. Frames on a real screen while scrolling and dragging, in a release build

## Also: [M2 transfer](../plans/m2-transfer.md#still-open)

Every feature is built. What is left is trying it with other programs:

- [ ] 1. Exchange files with the file managers of GNOME and KDE

## Also: [M3 workspace tools](../plans/m3-workspace-tools.md#still-open)

Every feature is built. What is left is trying two things by hand:

- [ ] 1. Writing with an input method, in the editor and in a terminal
- [ ] 2. Dropping files on a terminal

## Then: [M4 git](../plans/m4-git.md)

- [x] 1. Running git safely
- [x] 2. State of a repository, kept current
- [x] 3. Marks in listings
- [x] 4. Diffs
- [x] 5. Graph and history
- [x] 6. The tabs
- [ ] 7. Stage and unstage: whole files are done, hunks and lines are left
- [ ] 8. Commit and discard: amending, discarding and the output of a hook that lets a commit pass are left
- [ ] 9. Branches and stash
- [ ] 10. Fetch, pull and push: built. Left are a merge when both sides have commits, and trying it over SSH and HTTPS

## Waiting for the user

- Whether the limits proposed for the new features are right: an editor without autocomplete, and FTP last. See the [roadmap](../plans/roadmap.md).

- Whether a crate under MPL-2.0 is allowed. It matters again when CI is turned on, see [bugs](#bugs).

## To investigate

| Question | When |
| --- | --- |
| Are figures really of equal width? `EntryRow` asks for the `tnum` font feature, but "1.1" still looks narrow | when someone is bothered |
| Moving through 60 theme cards with Tab is slow. Arrow keys within a group would be better | M1, with list navigation |
| Folders of the list could open when dragged files rest on them, as tabs do | when someone misses it |
| The trash could open in a tab, with its own menu, and files could be dragged out of it | when someone misses it |
| Files in the trash without a note of where they were are not listed | when someone misses them |
| Several chosen files and typing to find a line, in the tree of Geode | when someone misses it |
| The history of one folder or file is built, but nothing in the app opens it yet. A line in the menu of a file could | with task 9 of M4, or when someone misses it |
| Choosing part of a line in a diff, and searching whole messages of commits | when someone misses it |
| Search and links in a terminal | when someone misses them |
| Steps of the path bar shrink to "…" in very narrow panes | when someone is bothered |
| Do the system colours look right in real Plasma and GNOME sessions? | before the daily use checkpoint |
| Should Onyx also change which app opens a type for good? It would write `mimeapps.list`, which belongs to the whole desktop | when someone misses it |
| How to play video smoothly on Linux? | M7, before other viewers |

## Bugs

- The test `files_travel_between_folders` failed once on 2026-12-26 while everything else was being built: after pasting, the files were still where they had been. It passed in 90 further runs, 72 of them with six programs at once. Probably the test does not wait for something.

From CI on 2026-12-24, not looked into yet:

- Windows: the test `ids_survive_a_round_trip` in `onyx-theme` fails with `ThemeIdError`.
- macOS: the test `names_that_are_not_text_are_listed` in `onyx-fs` fails while it makes such a file. Probably its file system refuses the name, and the test should be for Linux only.
- Licenses: `cargo deny` rejects `dwrote` 0.11.5 under MPL-2.0. It comes with GPUI and reads fonts on Windows, so it cannot be avoided there.
