# Looking into files

Three ways to see a file, from a glance to the whole window.

| | How | Good for |
| --- | --- | --- |
| **Beside the files** | choose a file; `Alt+P` switches it | going through a folder |
| **Quick preview** | `Space` | one good look |
| **In a tab** | `Enter` | reading, watching, working |

## Beside the files

![A table shown beside the files](../images/preview-table.png)

The icons on top lead to the preview, general facts, permissions, checksums and details. The part you chose stays while you go from file to file.

Drag its edge to change the width. It hides by itself when the pane is too narrow.

**You can edit here.** Texts are changed right in the sidebar. If you go to another file without saving, your text moves to a tab and nothing is lost.

## Quick preview

![A picture in the quick preview](../images/quick-preview.png)

- `Space` or `Esc` closes it, `Enter` opens the file in a tab.
- The arrows go to the next file. In [films](09-films-and-music.md), arrows and `Space` belong to the player, and `Shift+N` goes on.

## When other programs choose files

Onyx can also be the window in which [other programs open and save files](13-settings.md#onyx-as-the-default) (Linux). Both previews work there: `Space` for a large one, `Alt+P` or the button at the top right for one beside the files. They only show the file, and films, music and archives have just an icon.

## What can be shown

| Kind | Formats |
| --- | --- |
| Pictures | PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, SVG |
| Texts and code | nearly any, with colours |
| [Documents](07-documents.md) | PDF, Markdown, Word and Writer, slides |
| [Tables](07-documents.md#tables) | Excel, Calc, CSV |
| [Films and music](09-films-and-music.md) | whatever your `ffmpeg` can play |
| Folders, [archives](04-changing-files.md#archives) | what is inside |
| Anything else | its raw bytes |

GIFs do not move yet, and AVIF is not supported.

## Pictures

![A picture in a tab](../images/picture-tab.png)

| Key | Does |
| --- | --- |
| Left, Right | previous, next picture of the folder |
| `+`, `-`, or the wheel | closer, further |
| `0`, `1` | whole picture, real size |
| `R`, `Shift+R` | turn the view |

Drag to move around. **Your file is never changed**, not even by turning.

## Small pictures in folders

Images, PDFs and documents show themselves instead of an icon. APKs, AppImages and Windows programs show their own one. The settings under **Preview** let you allow this everywhere, only on this computer (the default, so network drives stay fast), or never.
