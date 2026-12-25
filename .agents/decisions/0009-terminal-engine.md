# 0009: `alacritty_terminal` behind the terminal tab

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

A terminal in a tab (TRM-01) needs a pseudoterminal on three systems, a parser for a large and badly documented set of escape codes, a screen that breaks lines anew when it is resized, and a way to select text. Writing that well takes years.

## Decision

- `onyx-terminal` uses **`alacritty_terminal`**, the library inside the Alacritty terminal. It is under Apache-2.0, written in Rust, and used by several other apps.
- Nothing of it shows outside of our crate. The interface gets a `Screen` of plain rows and colours, and sends keys, text and places.
- We draw the screen ourselves, and turn keys and the mouse into codes ourselves, since the library does neither.
- `$TERM` is `xterm-256color`, which every program knows, also on other computers.

## Consequences

- A thread of the library reads what the shell writes and holds a lock on the screen meanwhile. We copy the visible part under that lock and draw without it.
- The library ends the whole process if the size of a terminal cannot be set. That does not happen on a terminal that exists.
- Windows does not tell which program runs in a terminal, so there Onyx closes one without asking.
- Programs may put text on the clipboard, but cannot read it.

## Alternatives

- **`vt100`:** smaller, but without a pseudoterminal, and long lines are cut when the window gets narrow.
- **`libghostty-vt`:** fast and complete, but still changes often, and every build would need the Zig compiler.
- **Only opening the terminal of the system:** stays possible with Shift+F4, but is not what the user asked for.
