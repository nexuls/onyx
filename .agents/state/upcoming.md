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

## Also: [M11 guests in a talk](../plans/m11-guests.md#the-real-talk)

Every feature is built. What is left needs people in two places:

- [ ] 1. The real talk: another home, mobile data, Safari, the network of a college or company

## Then: [M4 git](../plans/m4-git.md)

- [x] 1. Running git safely
- [x] 2. State of a repository, kept current
- [x] 3. Marks in listings
- [x] 4. Diffs
- [x] 5. Graph and history
- [x] 6. The tabs
- [x] 7. Stage and unstage
- [x] 8. Commit and discard
- [x] 9. Branches and stash
- [x] 10. Fetch, pull and push
- [x] 11. Together

What is left is [using it for a day of real work](../plans/m4-git.md#still-open), also with a real hosting service.

## Then: [M6 properties and volumes](../plans/m6-properties.md)

The user put it before M5. Everything is built. What is left is trying it with real things:

- [ ] 1. A USB stick and an encrypted drive, see [still open](../plans/m6-properties.md#still-open)

## Next: [M7 preview](../plans/m7-preview.md)

- [x] 1. Prototypes
- [x] 2. Safe decoding
- [x] 3. Thumbnails
- [x] 4. The sidebar
- [x] 5. Quick preview and tabs, with pictures
- [x] 6. Texts, Markdown and bytes
- [x] 7. PDF
- [x] 8. Presenting. A talk on two real screens is still to be tried
- [x] 9. Slides and office documents
- [x] 9a. Tables
- [ ] 9b. Office documents without LibreOffice
  - [x] Texts of Word and Writer
  - [ ] Slides, in a simple form
- [ ] 10. [The player](../plans/m7-player.md#tasks)
  - [x] 1. Clock and stream
  - [x] 2. The player with its keys. To be watched on a real screen, with real films
  - [x] 3. Music with its cover
  - [x] 4. Small pictures on the bar, subtitles
  - [x] 5. The small player
  - [x] 6. Comfort
  - [x] 7. Hard cases
  - [ ] The [exit criteria](../plans/m7-player.md#exit-criteria) that need real films, a real screen, headphones and a USB stick

The other tasks are in the plan.

## Waiting for the user

- [Guests in a talk](../plans/m11-guests.md): deploy the page with the cards, the numbers of the connection, the signals and the drawings (`web/meeting/README.md`). The user has tried the one before on `onyx.nexul.in`. Still to try: [task 4](../plans/m11-guests.md#4-guests-in-the-browser) with a phone on mobile data, in the network of a college or company, and in Safari.
- A talk on Wayland and on two real screens: `F5`, `X`, `F` and `P`.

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
| Choosing part of a line in a diff, and searching whole messages of commits | when someone misses it |
| Search and links in a terminal | when someone misses them |
| Steps of the path bar shrink to "…" in very narrow panes | when someone is bothered |
| Does opening a large file in a tab, starting a shell or unfolding a large folder in Geode hold up a frame? | before the daily use checkpoint |
| Do the system colours look right in real Plasma and GNOME sessions? | before the daily use checkpoint |

## Bugs

- The test `files_travel_between_folders` failed once on 2026-12-26 while everything else was being built: after pasting, the files were still where they had been. It passed in 90 further runs, 72 of them with six programs at once. Probably the test does not wait for something.

- The test `changes_go_to_the_trash_and_come_back` fails in about one of twenty runs while the computer is busy (seen 2026-12-26; 6 of 42 on 2026-12-28, also without the changes of that day). After `git reset`, "Discard all changes" does nothing, and the changes are still there 20 seconds later. Not looked into yet; perhaps the click comes before Onyx has noticed the reset.
- The test `every_area_is_named_for_screen_readers` fails in about one of a hundred runs while the computer is busy (seen 2026-12-26). It looks for the status before the folder was read, and should wait for it.
- Onyx can crash in the NVIDIA driver while it closes, after everything was saved (seen once on 2026-12-28, with a film playing). A thread of GPUI, `WgpuAtlas::schedule_reclaim_poll_with`, lets the last hold on the graphics card go while the program already ends. To be reported to GPUI, or avoided by keeping the device until the end.

- `zbus` has a known vulnerability, [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724): another program on the bus can cut Onyx off from it. `cargo update -p zbus@6.8.0` brings 6.9.0, which is fixed. Version 5.19.0 comes with GPUI (`accesskit_unix`) and has to be fixed there. Found by running `cargo deny` by hand on 2026-12-28, since `cargo xtask check` does not run it.
- The slowest frames of `draw` are slower than on 2026-12-25: 3.5 to 3.9 ms instead of 1.6 ms for rows while scrolling slowly, and up to 9.7 ms for tiles with pictures. Usual frames are as fast as before. Seen in two runs on 2026-12-28, with the processor in `powersave`. Not looked into yet.
- Notes of GitHub in Markdown, such as `> [!WARNING]`, are shown as a quote that begins with "[!WARNING]". Seen in our README on 2026-12-28.
- `ci.yml` leaves out five crates of the interface by name on Windows and macOS. There are more now, which would be tested there.

From CI on 2026-12-24, not looked into yet:

- Windows: the test `ids_survive_a_round_trip` in `onyx-theme` fails with `ThemeIdError`.
- macOS: the test `names_that_are_not_text_are_listed` in `onyx-fs` fails while it makes such a file. Probably its file system refuses the name, and the test should be for Linux only.
- Licenses: `cargo deny` rejects `dwrote` 0.11.5 under MPL-2.0. It comes with GPUI and reads fonts on Windows, so it cannot be avoided there.
