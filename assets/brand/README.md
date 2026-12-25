# Logos of Onyx and Geode

The mark is a stone with one clean cut through it, which forms an O. **Onyx** is the closed stone. **Geode** is the same stone opened: its halves have moved apart and show a crystal, in the jade of the Strata palette. Everything is flat, and only Geode has a colour.

Both folders, `onyx/` and `geode/`, hold the same files. Every SVG except `symbolic` and the icons has a PNG of the same name in `png/`.

These five come in four kinds: without an ending for dark surfaces, `-on-light` for light ones, and `-white` and `-black` in one colour for print, engraving and stencils.

| File | Use |
| --- | --- |
| `logo` | Mark and name side by side |
| `logo-stacked` | Name below the mark |
| `mark` | Mark alone, from about 64 px |
| `mark-small` | Mark alone below that, with a wider cut and a larger crystal |
| `wordmark` | Name alone. The letters are paths, so no font is needed |

The others:

| File | Use |
| --- | --- |
| `symbolic` | Toolbars and trays. Takes the colour of the text around it |
| `symbolic-stone`, `symbolic-crystal` | The two parts of Geode, which the app draws in two colours |
| `icon`, `icon-on-light` | App icon on a tile |
| `icon-small` | App icon up to 64 px |
| `icon-square` | Tile to its edges, for stores and launchers that cut the shape themselves |
| `png/icon-16` to `png/icon-1024` | App icon for Linux (hicolor) and the web |
| `onyx.ico`, `geode.ico` | Windows, also as a favicon |
| `onyx.icns`, `geode.icns` | macOS |

## Changing them

All files are written by `python3 assets/brand/build.py`, so do not edit them by hand. The mark is in `shapes.py`, the names in `letters.py`, colours and sizes in `build.py`. It needs `rsvg-convert` and Pillow.
