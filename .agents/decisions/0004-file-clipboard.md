# 0004: Our own file clipboard on Linux

- **Status:** Proposed. The first task of M2 is a prototype that settles it.
- **Date:** 2026-12-24

## Context

Copy and paste with other file managers is a basic feature (TRN-03). The GPUI 0.3.0 sources show that on Linux it cannot carry files:

- Wayland: `Clipboard::read` tries text, then images. `Clipboard::send` writes only text, whatever type was asked for.
- X11: the `text/uri-list` atom is commented out.

## Decision

Define a `FileClipboard` service in `onyx-platform` that reads and writes a `FileClip { intent: Copy | Move, items }`. On Linux, provide our own implementation that offers `text/uri-list`, `x-special/gnome-copied-files` and `application/x-kde-cutselection`.

Copy and paste inside Onyx uses the same `FileClip` value in memory, so it works even if the system clipboard does not.

## To find out in the prototype

1. Can `wl-clipboard-rs` do this on GNOME, KDE, wlroots compositors and niri? It relies on data-control protocols, and support differs by compositor. **Unverified.**
2. Does a second Wayland connection conflict with GPUI's ownership of the clipboard, for example when text is copied afterwards?
3. Would upstream accept file support in `gpui_platform_linux`? That is the better long-term answer, since the window already holds the seat and serial needed.

## Consequences

- One more platform adapter to maintain until GPUI supports it.
- If neither route works on a compositor, files can still be pasted inside Onyx, and other apps receive the paths as text.
