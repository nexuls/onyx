# Upcoming

The working queue, in order. Take from the top. Details are in the linked plan.

## Now: [M0 foundation](../plans/m0-foundation.md)

- [x] 1. Workspace
- [x] 2. Lints
- [x] 3. `cargo xtask check`
- [x] 4. First domain types
- [x] 5. Theme and gallery
- [x] 6. App shell
- [ ] 7. Continuous integration: taken up again on 2026-12-29. The workflows for checks, the bug hunt and releases are written and were tried as far as that is possible on one Linux computer. macOS was dropped, [0024](../decisions/0024-linux-and-windows.md). **Next step:** start Release with "dry run": the Windows installer and the packages for ARM were never made before, see [maintenance](../guides/maintenance.md#continuous-integration)

## Also: [M1 browse](../plans/m1-browse.md#still-open)

Every feature is built. What is left is looking at it:

- [ ] 1. Frames on a real screen while scrolling and dragging, in a release build

## Now as well: updates from inside the app

Built, [0025](../decisions/0025-updates.md), and tried on Linux with a server on this computer.

- [x] 1. The user made the key with `packaging/make-key.sh`, and `key.der` is committed
- [x] 2. The first release, then a test version, and the update from one to the other on Linux
- [ ] 3. The same on Windows. Onyx did not come back there, see [progress](progress.md). Install the next version by hand, then update from that to another one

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

## Also: [M13 a small browser](../plans/m13-browser.md#still-open)

Built. What is left is using it:

- [ ] 1. Daily use by the user, with an input method and real logins
- [x] 2. The download of an engine from the settings
- [ ] 3. Chromium as the engine on Windows
- [ ] 4. The downloaded Chromium on Ubuntu, which may forbid its sandbox. Onyx should at least say so

## Also: Onyx as the default file manager

Built, [0029](../decisions/0029-default-file-manager.md). What is left is using it:

- [ ] 1. Daily use in the real session of the user: switch both on, log in again, and save from a browser and from a GTK program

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

## Then: [M8 archives](../plans/m8-archives.md)

Everything is built: archives are extracted, made and looked into, also with passwords, RAR is read, and programs show their own icon. What is left is [trying it](../plans/m8-archives.md#still-open) on Windows and with very large files.

- [x] 1. Prototypes: a helper with a pipe is fast enough, [0027](../decisions/0027-archives.md)
- [x] 2. Reading
- [x] 3. A safe way in
- [x] 4. Extracting
- [x] 5. Passwords for reading
- [x] 6. Compressing
- [x] 7. Looking inside
- [x] 8. Icons of apps: APK, AppImage, EXE
- [x] 9. RAR
- [x] 10. Together

## Waiting for the user

- [Guests in a talk](../plans/m11-guests.md): deploy the page with the cards, the numbers of the connection, the signals and the drawings (`web/meeting/README.md`). The user has tried the one before on `onyx.nexul.in`. Still to try: [task 4](../plans/m11-guests.md#4-guests-in-the-browser) with a phone on mobile data, in the network of a college or company, and in Safari.
- A talk on Wayland and on two real screens: `F5`, `X`, `F` and `P`.

- Whether the limits proposed for the new features are right: an editor without autocomplete, and FTP last. See the [roadmap](../plans/roadmap.md).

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

- Onyx can crash in the NVIDIA driver while it closes, after everything was saved (seen once on 2026-12-28, with a film playing). A thread of GPUI, `WgpuAtlas::schedule_reclaim_poll_with`, lets the last hold on the graphics card go while the program already ends. To be reported to GPUI, or avoided by keeping the device until the end.

- The slowest frames of `draw` are slower than on 2026-12-25: 3.5 to 3.9 ms instead of 1.6 ms for rows while scrolling slowly, and up to 9.7 ms for tiles with pictures. Usual frames are as fast as before. Seen in two runs on 2026-12-28, with the processor in `powersave`. Not looked into yet.
- Notes of GitHub in Markdown, such as `> [!WARNING]`, are shown as a quote that begins with "[!WARNING]". Seen in our README on 2026-12-28.
- Windows: the bug hunt called Onyx frozen three times on 2026-12-30 (seeds 52711059603, 52711059614 and 52711059637), each after a right click. Probably no fault: a menu of the system over a text holds the main thread until it is closed. The hunt closes such menus now and says so. **Next step:** run it again with seed 52711059603, and see whether they are gone.
- Unsaved text may not be asked about before git changes files, if its file was opened through another path than the one git names: a link, or a short name on Windows. The editor still does not write over the new file.
