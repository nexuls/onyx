# 0004: Our own file clipboard on Linux

- **Status:** Accepted, after a prototype
- **Date:** 2026-12-24, settled 2026-12-25

## Context

Copy and paste with other file managers is a basic feature (TRN-03). The GPUI 0.3.0 sources show that on Linux it cannot carry files:

- Wayland: `Clipboard::read` tries text, then images. `Clipboard::send` writes only text, whatever type was asked for.
- X11: the `text/uri-list` atom is commented out.

## Decision

`FileClipboard` in `onyx-platform` reads and writes a `FileClip { intent: Copy | Move, items }`.

- **Wayland:** `wl-clipboard-rs`, over a connection of its own. We offer `text/uri-list`, `x-special/gnome-copied-files`, `application/x-kde-cutselection` and plain text.
- **X11, Windows, macOS:** `arboard`, which lists files but cannot say that they were cut.
- What Onyx wrote last is kept in memory too, so copying and pasting inside Onyx works even if the system refuses.

Both libraries are MIT or Apache-2.0.

## What the prototype showed

Tried with `cargo run -p onyx-platform --example clipboard` against niri 26.04, nested in a virtual X server so that the real clipboard was left alone.

1. Files, the wish to cut them, and names with spaces and non-English letters arrive in every offered form. Files offered by another program are read.
2. A second connection is no problem. Text copied afterwards by another program takes over, and Onyx then finds no files.
3. `arboard` replaces links by their targets and refuses missing files. Onyx therefore compares its answer with what it wrote.

## Consequences

- **Not tried:** GNOME, KDE and wlroots compositors, Windows and macOS. A compositor without the `data-control` protocol, as GNOME was for long, gives an error, and files then stay inside Onyx.
- On X11 other apps copy files that were cut in Onyx, instead of moving them. Nothing is lost, but it is not what was asked.
- Copied files leave the clipboard when Onyx closes, unless a clipboard manager keeps them.
- File support in GPUI itself would still be the better answer, since the window already holds the seat.
