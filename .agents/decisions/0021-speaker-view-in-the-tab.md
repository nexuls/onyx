# 0021: The speaker view is the tab, and only the slides have a window

- **Status:** Accepted
- **Date:** 2026-12-28

## Context

A talk had two windows, and either could take either part. The speaker view opened by itself with a second screen and with `P` otherwise, and talks could be started from the sidebar and the quick view too. The user wished the speaker view in the app. [Guests](../plans/m11-guests.md) will see the same view, in Onyx or in a browser, so it has to be a view that can stand anywhere.

## Decision

- **A talk begins only in a tab.** Its slides open in a window, and the tab is the speaker view until the end.
- **The talk belongs to the tab.** It goes on behind other tabs. It ends when the tab, the window of the app or the slides close; closing the tab or the app asks first.
- **Escape in the tab never ends a talk.** In the slides it does.
- **`TalkCommand` is the only way to change a show.** Keys, buttons and later guests all use it.
- **The slides move by opening them again** on the other screen, and the old window closes when the new one is there.

## Consequences

- The speaker has files, notes in other tabs and the terminal at hand.
- With one screen the speaker view is there as well, behind the slides. `P` goes back and forth.
- `X` no longer swaps two windows, but moves the slides. Where GPUI sees all monitors as one (X11), it does nothing; the slides are taken out of full screen with `F` and moved by hand.
- The app has to know of talks: for the question before closing, the sign on the tab, and the line in the foot of the sidebar.

## Alternatives

- **The slides in the tab, the speaker view in a window:** the audience would see the tabs and the sidebar.
- **Both ways, by choice:** twice the cases to test, and two answers to what `P`, `X` and Escape do.
