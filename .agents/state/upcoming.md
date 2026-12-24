# Upcoming

The working queue, in order. Take from the top. Details are in the linked plan.

## Now: [M0 foundation](../plans/m0-foundation.md)

- [x] 1. Workspace
- [x] 2. Lints
- [x] 3. `cargo xtask check`
- [x] 4. First domain types
- [x] 5. Theme and gallery
- [x] 6. App shell
- [ ] 7. Continuous integration: the workflow and `deny.toml` are written but have never run. Needs a GitHub remote, then fix what Windows and macOS report

## Also now: [M1 browse](../plans/m1-browse.md#still-open)

- [ ] 1. Resizable columns
- [ ] 2. Path completion
- [ ] 3. Choose another app
- [ ] 4. Icons per file type
- [ ] 5. Frame rate while scrolling and dragging, and tiles as cheap as rows

## Then: M2, changing files

## Waiting for the user

- Creating the GitHub repository and pushing, which lets CI run.

## To investigate

| Question | When |
| --- | --- |
| Does file clipboard work across compositors? ([0004](../decisions/0004-file-clipboard.md)) | M2, first task |
| Are figures really of equal width? `EntryRow` asks for the `tnum` font feature, but "1.1" still looks narrow | M1, with resizable columns |
| Moving through 60 theme cards with Tab is slow. Arrow keys within a group would be better | M1, with list navigation |
| A drag that starts on a file draws a selection box today. Once files can be dragged, which part of a row or tile takes the file, and which draws the box? | M2, with drag and drop |
| Do the system colours look right in real Plasma and GNOME sessions? | before the daily use checkpoint |
| How to play video smoothly on Linux? | M4, before other viewers |

## Bugs

None known.
