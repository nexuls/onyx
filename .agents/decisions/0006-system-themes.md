# 0006: Take colours and icons from system themes, not widgets

- **Status:** Accepted
- **Date:** 2026-12-24
- **Made by:** user: support system themes and icon packs beside built-in ones. Agent: how

## Context

The user wants Onyx to use themes made for GTK, Qt or whatever the system has, and installed icon packs. Built-in themes stay, and the user picks.

GPUI draws every widget itself. A GTK theme is a style sheet for GTK's widgets, and a Qt style is a compiled plugin, so neither can draw ours. What both do carry is a set of colours. Icon packs are plain image files with a common naming standard, and can be used as they are.

System themes also vary in quality. Some have grey text that is barely readable, or no accent colour at all.

## Decision

- Read a few colours from a theme: window, view, text, and accent and danger if present. `Palette::derive` builds all the others and corrects any that would be hard to read. Every palette keeps the [contrast promise](../architecture/design-system.md#accessibility), which a test checks with random themes.
- Colours and icons are chosen separately. Each can follow the system, come with Onyx, or be one installed theme or pack.
- The default is Strata with the Onyx icons, in light or dark like the desktop (chosen by the user).
- **System** can be chosen for either. Where the system has no theme we can read, it means Strata in the system's light or dark.
- The choice is stored in `appearance.json` in the settings folder. A theme that is missing is replaced on screen and reported, but stays in the file.
- Themes are read again when the user returns to the window. There is no signal that covers every tool that edits theme files.

## Where the system's colours come from

| Desktop | Source |
| --- | --- |
| Plasma | `kdeglobals`, or the colour scheme it names |
| Everything else on Linux | Adwaita, then the GTK theme from `gsettings` or `settings.ini`, then the user's own `gtk.css` |
| Windows, macOS | light or dark only, until APP-15 |

## Consequences

- Onyx fits in with a themed desktop, including tools that colour it after the wallpaper, but its buttons keep their own shape. Say "colours" and not "looks like GTK" when describing this.
- Views may assume nothing about colours beyond the contrast promise. They must take every colour from the palette.
- A new source needs one parser in `onyx-theme` and one place to look in `onyx-platform`.

## Alternatives

- **Draw with GTK or Qt:** would need another UI framework.
- **Use a theme's colours unchanged:** simpler and closer to the original, but some themes would be unreadable.
