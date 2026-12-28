# M7: Preview

**Goal:** know what a file is without opening another program, and present slides straight from the file manager.
**Features:** PRV-01 to PRV-10, PRV-12 to PRV-15, and PLY-01 to PLY-11 in the [plan of the player](m7-player.md)

**Status:** started on 2026-12-27 with the [prototypes](#1-prototypes-thrown-away-afterwards). The user has [decided](#decided-by-the-user) what was open.

## Exit criteria

- [ ] A folder of 1000 photos shows thumbnails while it scrolls without a stutter, and at once on the second visit
- [ ] One click on a file or folder opens the sidebar in its tab, with a preview and the properties in tabs
- [ ] Holding the down arrow in a mixed folder never delays the list, and the sidebar ends at the right file
- [ ] Two quick clicks open the file that was clicked, also when the first one opens the sidebar
- [ ] Space opens a quick preview, the arrows go on to the next file, and Space closes it (films and music have the [keys of YouTube](m7-player.md#keys) instead)
- [ ] Pictures, PDFs, music, films and slides open in a tab, which returns at the next start
- [ ] A PDF and a `.pptx` are presented in full screen, with notes and a clock in the tab
- [ ] A file made to crash or fill the memory costs its own preview and nothing else

## How it looks

There are four ways to see a file, from the lightest to the richest:

| Where | Opened with | What it can do |
| --- | --- | --- |
| **Thumbnail** | nothing, it is there | replaces the icon in grid and list |
| **Sidebar** | one click | tabs with a preview and all properties |
| **Quick preview** | Space | everything the viewer of that type can do, in a dialog |
| **Tab** | Enter or two clicks | the same viewer, to stay |

Quick preview and tab hold the same viewer, so every extra is built once.

### The sidebar

It lies inside the card of a folder tab, to the right of the files and below the path bar. It is not a pane: it takes no tabs, cannot be split off, and each folder tab has its own.

```text
╭─────────────╮──────────────────────────────────────────╮
│ Pictures    ╰ Downloads   +                            │
│ ‹ › ↑  / home / pictures                   ⌕ ◉ ▦ ◨     │
│ ┌──────┐ ┌──────┐ ┌──────┐  ┊  ▣   ⓘ   ⚿   #   ⌂    │
│ │▓▓▓▓▓▓│ │▓▓▓▓▓▓│ │▓▓▓▓▓▓│  ┊ ━━━━───────────────────  │
│ │▓▓▓▓▓▓│ │▓▓▓▓▓▓│ │▓▓▓▓▓▓│  ┊ ┌──────────────────────┐ │
│ └──────┘ └──────┘ └──────┘  ┊ │                      │ │
│ beach     forest   harbour  ┊ │       preview        │ │
│ ┌──────┐ ┌──────┐           ┊ │                      │ │
│ │▓▓▓▓▓▓│ │▓▓▓▓▓▓│           ┊ │                      │ │
│ │▓▓▓▓▓▓│ │▓▓▓▓▓▓│           ┊ └──────────────────────┘ │
│ └──────┘ └──────┘           ┊ 4032 × 3024   − 12% + ⛶  │
│ lake      dunes             ┊                          │
├────────────────────────────────────────────────────────┤
│ main  2 changed        beach.jpg, 2.1 MB               │
╰────────────────────────────────────────────────────────╯
```

- **Switching:** a button beside the path and Alt+P. It is on at first, and the choice is remembered for all folders. While it is off, a click only chooses.
- **Opening:** while it is on, the first click or arrow key in a tab slides it in. It then stays, so that the files do not jump at every click. If nothing is chosen, it shows the folder itself.
- **Size:** its edge is dragged, two clicks on the edge go back to the usual width, and pulling it far in switches it off, as with the left sidebar. The width is remembered.
- **Narrow panes:** if the files would get too little room, it stays away. Space still works.
- **Tabs,** wished by the user on 2026-12-27 after a first version that was only for looking: Preview, and then the pages of the properties dialog, which can be used here as well. The tab stays from file to file. A folder has no preview; what is in it is on top of General.
- **The preview fits the type.** Pictures start as a whole and can be zoomed and moved. A text is in the editor and can be changed; Markdown is a page with a button to its source. Each of the later tasks brings the view for its types here too: music, films, PDFs, slides.
- **Geode** has no folder tabs, and therefore no such sidebar. One click in its tree shows pictures, PDFs and the rest in the passing tab, as it does with texts today.

### What each viewer can do

| Type | In the tab and the quick preview |
| --- | --- |
| Every type | next and previous file in the folder, open with another app, properties, full screen |
| Picture | zoom to the pointer, fit or real size, pan, rotate the view, play GIFs, slideshow, copy |
| PDF | continuous pages, zoom, fit to width, strip of pages, outline, go to a page, find, choose and copy text, password, **present** |
| Slides | the same as a PDF, with the notes of each slide, **present** |
| Markdown | a page, and a button that turns it to its source and back, in tabs too |
| Text and code | the editor, everywhere |
| Music | the [player](m7-player.md) with cover and tags |
| Film | the [player](m7-player.md): chapters, subtitles, speed, theatre, small player |
| Anything else | bytes and letters side by side |

### Presenting

- F5 or a button starts at the current slide, in full screen. While a document is in front, F5 means this and not "read again".
- Arrows, Space, Page Up and Page Down (which remotes send), Home and End. A number and Enter goes to that slide.
- `B` and `W` make the screen black or white, `L` turns the pointer into a laser dot, `G` shows all slides as a grid, Escape ends.
- A toolbox floats over the slides while the pointer is near, and can be moved to six places.
- Pen, eraser, text and a few shapes draw on a slide. Drawings stay until they are cleared or the document is closed, and are never saved.
- `S` shows small slides on the left or below.
- The pointer hides after a moment, and the screen does not go to sleep.
- **Speaker view:** the tab, with the current slide, the next one, the notes, the time since the start and the clock. `P` goes there and back.
- PDFs and slides with links inside of the document follow them.

## How it is built

- **Slice `preview`.** Logic: which viewer fits a file, decoding, limits, the cache of thumbnails, and the state of each viewer (page, zoom, slide). UI: the sidebar, the viewers, presenting.
- **Slices stay apart.** The app puts the sidebar beside `BrowseView` in the folder tab. `browse` only says what is chosen, and gets thumbnails through a function that the app gives it, as it gets the marks of git. All tabs but the first are the pages of the dialog from `properties`.
- **`Viewer` is a closed enum**, one variant for each type, not a trait with plugins. Adding a format means that the compiler lists every place that must know it.
- **`TabContent` gets one more kind**, a file that is viewed. Restoring, closed tabs and passing tabs then work as they do for the others.
- **What a file is** is decided once, from its content where that is cheap, and not only from its name.

### Decoding in a process of its own

Files come from anywhere, and thumbnails are made without the user asking. A thread is enough against a panic, but a stack overflow or a lack of memory ends the whole app, with unsaved texts in it. Therefore:

- Onyx starts itself again as a helper that only decodes. It gets an opened file, and gives back pixels or text.
- It has a limit of memory and of time, and on Linux neither network nor other files (Landlock and seccomp, as far as the kernel has them).
- If it dies, the file gets its ordinary icon, a note prevents a second try, and a new helper starts.
- Two or three helpers at most, on this machine with 8 cores and 13 GB. The file in view goes before thumbnails, and thumbnails in sight go before the others.

### Thumbnails

- The cache is the shared one of the desktop, `~/.cache/thumbnails`, by the FreeDesktop rules. What other file managers have made is used, and the other way round. It is written through `onyx-fs`.
- Only for what is in sight, and cancelled when it scrolls away. Rows of the list use them from the size at which something can be recognised.
- Not for files on network drives, unless the user switches it on, since each one would have to be fetched. Not above a size limit.
- For drives that can be removed and encrypted ones, they stay in memory. Otherwise pictures of their files would be left behind in the home folder.
- For types that Onyx cannot decode, such as HEIC, the thumbnailers installed on the system are asked, inside `bwrap`. Without `bwrap` they are not.

## Tasks

In order. Each one ends with the project building and tests passing. After task 4 the sidebar is useful, after task 5 the quick preview, after task 8 presenting.

### 1. Prototypes, thrown away afterwards

Three choices are costly to reverse. Each gets a record in `decisions/`.

- **PDF:** `hayro` (Rust, MIT or Apache) against `pdfium-render` (needs a library of Google beside the app). Compare 20 real files: correct, speed, and whether the place of every letter can be had, which choosing text needs. MuPDF is out because of its license (AGPL).
- **Film and sound:** the installed `ffmpeg` program, as we use the installed git ([0011](../decisions/0011-installed-git.md)). It writes pictures and sound into pipes. Onyx plays the sound through `cpal` (Apache) and shows each picture when the sound has got there. GPUI takes video surfaces only on Apple systems, so every frame is uploaded as a picture. Decoding is [fast enough](#measured); what is left to find out is the upload, whether sound and picture stay together, and how a jump feels. Try 1080p at 60 and 4K at 30 frames.
- **Helper:** the time from a click to a picture through another process, with shared memory where a pipe is too slow.
- **Results:** [0013](../decisions/0013-decoding-process.md) for the helper, [0014](../decisions/0014-hayro.md) for PDF and [0015](../decisions/0015-ffmpeg.md) for films have the numbers. All three first choices hold.
- Films were also tried on a real screen, and play as in VLC. The smoothed clock that this asked for is part of the [player](m7-player.md#how-it-is-built).
- **Done when:** the numbers are in the decisions. If film is not smooth with FFmpeg, GStreamer is tried, which brings clock and sound of its own. If that is not smooth either, film gets a picture and "Open in player" instead, and the rest goes on.

### 2. Safe decoding

- The helper, its limits, the queue with priorities, and cancelling.
- Pictures: PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, AVIF if it can be had without a C library, and SVG without loading anything from outside. Large ones are made smaller while decoding, and turned as the camera says.
- **Built,** except for two things. AVIF needs a C library with the crate `image`, so it goes the way of HEIC or through FFmpeg. Only JPEGs get smaller *while* they are decoded. Other pictures are read whole, up to 512 MB of pixels, and larger ones are refused.
- **Done when:** a set of broken and hostile files (a picture of 60 000 × 60 000, an endless GIF, an SVG that includes itself, a named pipe) leaves the app running and its memory where it was.

### 3. Thumbnails

- The cache, then pictures in `EntryTile` and `EntryRow`, and a setting: local drives, everywhere, never.
- **Done when:** the example `draw` is as fast with thumbnails as without, and Nautilus or Dolphin shows those that Onyx made.
- **Built** for pictures and drawings. PDFs and films follow with their viewers, and HEIC with the thumbnailers of the system.

### 4. The sidebar

- The place in the folder tab, its edge, the button, Alt+P, and what is remembered.
- Previews of pictures, the beginning of texts, and folders. The other tabs are the pages of the `properties` slice.
- A new choice waits a moment before it is read, and only the last one counts. The old preview stays until the new one is there, so that nothing flashes.
- **It slides in only when no second click can follow.** Otherwise the tiles would move between two clicks, and the second would open another file. The files are laid out once, not in every frame.
- **Done when:** a test clicks twice at the edge of a grid and opens the right file, and holding an arrow key in a folder of 10 000 files skips no frame.

### 5. Quick preview and tabs, with pictures

- The frame around every viewer: title, buttons, next and previous. Then the picture viewer in it.
- Space opens it as a card over the dimmed window, as large as its content allows. The choice in the folder behind goes along with the arrows. Enter turns it into a tab.
- Enter and two clicks open supported types in a tab, unless another app is the usual one for the type. Onyx is an entry in the list of apps. If the file is already open, its tab comes to the front. Ctrl+Enter opens it behind.
- Viewers follow files that are moved, read again what changed, and say so when a file is gone.

### 6. Texts, Markdown and bytes

Built on 2026-12-27.

- **Texts are in the editor,** also in the sidebar and on the card, as the user wished. Whatever is changed there and not saved moves into a tab of its own before anything else takes its place, so it cannot be overlooked or lost. A file that is open in a tab is only looked at elsewhere.
- **Markdown** (GFM) is drawn by the Kit, and belongs to the `editor` slice since it is the same text. Its images on this computer are shown at once, those from the web after a click, see [0016](../decisions/0016-curl.md). Links open only on a click and never start a program.
- Bytes of any file, read where the user scrolls.

### 7. PDF

- Pages are drawn when they are near, at the size they are shown, and forgotten afterwards. While zooming, the old picture is stretched until the sharp one is there.
- First page as thumbnail and in the sidebar, then the viewer with everything in the table above.
- **Done when:** a document of 1000 pages opens as fast as one of ten, and memory stays level while scrolling through it.

Built on 2026-12-27.

- Each open document has a thread and a helper of its own. The helper keeps the file open, so turning a page costs only the drawing.
- A page is one picture up to 3072 pixels. Beyond that the whole page stays blurred, and the part in sight is drawn above it.
- With one page or two, only those are laid out, and only their size decides how large they are. A page is turned by the wheel after 40 pixels beyond its end, once for each swipe.
- The edges do not fade as they do elsewhere, since a dark shade over white paper looks like dirt.
- On the card and in the sidebar the keys stay with the files until the document is clicked.

### 8. Presenting

- Full screen, the keys, black and white, laser, grid, and the second window. The next slide is always drawn in advance.
- It works for every PDF, whatever its shape.
- **Done when:** a talk is given with a PDF on two real screens.

Built on 2026-12-27. The talk on two real screens is still to be given.

Changed on 2026-12-28: the speaker view is the tab now, and `X` moves the slides, see [0021](../decisions/0021-speaker-view-in-the-tab.md). As it was built first:

- A talk is a model with two windows of its own, so the window of the app stays as it is. Closing the slides or the app ends it.
- Drawings are kept in points of the page, so they fit every size, and belong to the document that is open, not to the talk.
- Either window can take either part, which is what `X` does. That replaces choosing the screen where the system does not allow it.

### 9. Slides and office documents

- `.pptx`, `.ppt` and `.odp` are turned into a PDF by the installed LibreOffice, without a window, with a profile of its own and without macros. The PDF is kept in the cache of Onyx until the file changes. Notes are read from the file itself.
- Documents and tables (`.docx`, `.odt`, `.xlsx`, `.ods`) take the same way at no extra cost, so PRV-12 moves here from "later".
- It takes 4 s the first time and 2 s afterwards for 44 slides, so the sidebar shows the picture stored in the file or made by the system, and converts nothing. The viewer says what it is doing and can be stopped.
- Without LibreOffice, it says so and offers the usual app.

Built on 2026-12-27, see [0017](../decisions/0017-libreoffice.md) for how LibreOffice is kept from doing harm.

- Every sheet of a table is one page, unless it is so long that nobody could read it.
- The quick preview makes the pages by itself, like a tab. Only the sidebar waits for a button.
- `.ppt` has no notes in Onyx, and documents with a password cannot be shown.

### 9a. Tables

The user wished on 2026-12-27 that office documents work without LibreOffice too, tables first, and that texts with values look the same. Built on the same day, see [0018](../decisions/0018-tables.md).

- The Kit's table draws only what is in sight. The app holds a sheet as one text with the ends of its cells, so a million cells take little.
- Sorting, finding and reading happen off the UI thread. The rows of the file never change, only the order in which they are shown.
- Spreadsheets can still be shown as pages by LibreOffice.

### 9b. Word files and slides without LibreOffice

Texts were built on 2026-12-28, after the player, see [0019](../decisions/0019-texts.md). Slides are left.

- `.docx` and `.odt` are one long page, like Markdown: headings, lists, tables, links, notes, pictures. LibreOffice shows their sheets, if it is installed.
- `.pptx` and `.odp` with their texts, pictures and notes, only where LibreOffice is missing.

### 10. The player for films and music

It has a [plan of its own](m7-player.md), with the features and keys of YouTube, as the user wished on 2026-12-27. What concerns the rest of the preview:

- Only one thing plays at a time. It stops when its tab closes.
- Before a drive is ejected, Onyx lets go of files that it plays from there.
- Thumbnails of films come from `ffmpeg` too, and covers from `lofty`. Without `ffmpeg`, the viewer says so and offers the usual app.

### 11. Together

- Pictures in both themes, the running app, the measurements, a line for each key in the list of shortcuts, and names for screen readers.

## Decided by the user

On 2026-12-27:

1. **Enter and two clicks open supported files in a tab of Onyx.** Onyx is the default app for them, and is changed like any other: "Open with" and the properties list Onyx among the apps. If another one is made the usual app for a type, files of that type open there. That Onyx is the choice is noted in its own settings, for each type, because `mimeapps.list` speaks for the whole desktop and may name another app. Making another app the usual one changes both, as today. Texts follow the same rule.
2. **LibreOffice** draws slides and office documents, if it is installed. Movements, and films inside of slides, are lost.
3. **FFmpeg instead of GStreamer**, which was the first proposal. As a program it needs no library to link, so its license (LGPL or GPL, depending on the build) does not reach Onyx, a crash stays outside, and the same code can serve Windows and macOS. The price is that keeping sound and picture together, and jumping, are ours to build. Linking its libraries is out: they change with each major version, and distributions differ.
4. **Texts can be changed in the sidebar,** with the basic buttons. Markdown is GFM, with a button to its source. Its images from the web are not loaded until a button is pressed, which is no setting: it counts for one file, until Onyx ends. Images on this computer are simply shown.
5. **Thumbnails go into the shared cache**, with the exceptions above.

## Measured

On 2026-12-27, on the development machine with FFmpeg 9.1 and made-up noisy H.264, written into a pipe as raw pictures:

| What | Time | Compared with playing |
| --- | --- | --- |
| 10 s of 1080p at 60 | 3.1 s | 3.2 times as fast |
| 6 s of 4K at 30, shown at 1080p | 1.7 s | 3.5 times as fast |
| 6 s of 4K at 30, in full size | 4.3 s | 1.4 times as fast |
| First picture after a jump, 1080p | 0.3 s | |
| First picture after a jump, 4K shown at 1080p | 0.9 s | |

`-hwaccel auto` was not faster, but halved the work of the processor for 4K shown at 1080p. The jumps went far behind a key picture, which is the slow case. H.265 and AV1 are in the [plan of the player](m7-player.md#measured).

## Risks

| Risk | Plan |
| --- | --- |
| Film is not smooth, since every frame is uploaded, or the sound drifts away | A prototype first, with a way out that costs nothing else |
| The sidebar moves files under the pointer | It waits for the second click, and then stays open |
| Memory: a photo of 48 megapixels takes about 190 MB | Decoded at the size it is shown, a limit for all together, and `drop_image` for what is out of sight |
| Hostile files | The helper, limits, and nothing is ever loaded from the web |
| `hayro` draws some PDFs wrongly | Compared with real files first, and `pdfium` as the alternative |
| On Wayland a window cannot choose its screen for certain | `X` opens the slides on the other screen, and with `F` they can be moved by hand |
| A viewer keeps a file open and blocks ejecting | Files are closed after reading. What plays is stopped first |

## Not included

- Changing anything: cropping, writing on PDFs, tags. Rotating turns only the view.
- What is inside of archives. It needs the readers of [M8](roadmap.md#m8-archives), so this half of PRV-10 moves there.
- Movements in slides, saving what was drawn on them, and presenting to another computer.
