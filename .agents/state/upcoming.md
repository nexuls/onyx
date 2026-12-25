# Upcoming

The working queue, in order. Take from the top. Details are in the linked plan.

## Now: [M0 foundation](../plans/m0-foundation.md)

- [x] 1. Workspace
- [x] 2. Lints
- [x] 3. `cargo xtask check`
- [x] 4. First domain types
- [x] 5. Theme and gallery
- [x] 6. App shell
- [ ] 7. Continuous integration: the workflow and `deny.toml` are written but have never run. Needs a push to GitHub, then fix what Windows and macOS report

## Also now: [M1 browse](../plans/m1-browse.md#still-open)

- [ ] 1. Resizable columns
- [ ] 2. Path completion
- [ ] 3. Choose another app
- [ ] 4. Icons per file type
- [ ] 5. Frame rate while scrolling and dragging, and tiles as cheap as rows

## Next: [M2 transfer](../plans/m2-transfer.md#still-open)

- [ ] 1. Trash: browse, restore, empty
- [ ] 2. Pinned folders
- [ ] 3. Tabs and panes return at the next start
- [ ] 4. Open a terminal here
- [ ] 5. Create a symbolic link; draw cut files fainter

## Waiting for the user

- Pushing to GitHub, which lets CI run. The remote `origin` exists and is far behind `main`.

## To investigate

| Question | When |
| --- | --- |
| Are figures really of equal width? `EntryRow` asks for the `tnum` font feature, but "1.1" still looks narrow | M1, with resizable columns |
| Moving through 60 theme cards with Tab is slow. Arrow keys within a group would be better | M1, with list navigation |
| Folders of the list could open when dragged files rest on them, as tabs do | when someone misses it |
| Do copy and paste work with the file managers of GNOME and KDE? | before the daily use checkpoint |
| Steps of the path bar shrink to "…" in very narrow panes | with path completion |
| Do the system colours look right in real Plasma and GNOME sessions? | before the daily use checkpoint |
| How to play video smoothly on Linux? | M4, before other viewers |

## Bugs

None known.
