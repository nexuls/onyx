# M7: The player

**Goal:** films and music play in Onyx as comfortably as on YouTube, with the same keys, whatever format they have.
**Features:** PRV-07, PRV-08, PLY-01 to PLY-10

**Status:** tasks 1 to 5 are built (2026-12-28). Part of [M7](m7-preview.md), which decodes with FFmpeg as the user [decided](m7-preview.md#decided-by-the-user). The user asked for a player of our own, with the features and keys of YouTube.

## Exit criteria

- [ ] H.264, H.265, VP9 and AV1 play at 1080p with 60 frames and at 4K with 30, without a dropped frame on the development machine
- [ ] After an hour, sound and picture are less than 40 ms apart
- [ ] After a jump, the new picture is there within half a second at 1080p, and the controls answer at once
- [ ] Someone who knows the keys of YouTube needs no list
- [ ] A film goes on in the small player while folders are opened, and later where it was left
- [x] A broken, cut off or hostile file ends with a sentence, not with a frozen window

## Which formats

Whatever the installed FFmpeg can decode. The one on the development machine (9.1) has 307 decoders for pictures, 229 for sound, 22 for subtitles, and reads 382 formats of files:

- **Films:** H.264, H.265, H.266, AV1, VP8, VP9, MPEG-2, MPEG-4, ProRes, Theora, WMV and VC-1, in MP4, MKV, WebM, MOV, AVI, TS and many more
- **Sound:** AAC, MP3, Opus, Vorbis, FLAC, ALAC, AC-3, E-AC-3, DTS, TrueHD
- **Subtitles:** SRT, WebVTT, ASS, MP4 text, and the pictures of Blu-ray and DVD

Three limits remain:

- Some distributions leave decoders out for legal reasons. Fedora's own build has no H.264 and H.265, for example. The player then names what is missing, instead of "cannot play".
- Films with copy protection do not play.
- Which file is a film is decided by asking `ffprobe`, not by a list of endings.

## How it looks

```text
╭──────────────────────────────────────────────────────╮
│                                                      │
│                                                      │
│                       picture                        │
│                                                      │
│               ┌────────┐                             │
│               │ picture│                             │
│               │ at 4:10│  Chapter 2                  │
│               └────────┘                             │
│ ━━━━━━━━━━━━━━━━━━●──────────────┊───────────┊────── │
│ ▶  ⏭  🔊 ━━●─  3:52 / 12:40 · The harbour  CC ⚙ ▣ ▭ ⛶ │
╰──────────────────────────────────────────────────────╯
```

- **The bar** is cut into chapters, grows under the pointer, and shows a small picture and the time of the place it points to. While it is dragged, the film follows too.
- **The controls** lie on the picture and leave after three seconds without a movement, together with the pointer. They stay while it is paused.
- **What a key did** is shown in the middle for a moment: play, "10 seconds", the volume, "1.5×".
- **The menu ⚙** has speed (0.25 to 2), subtitles, sound track, repeat, even volume, and playing the next file.
- **Three sizes** besides the tab: *theatre* gives it the whole window, *full screen* the whole screen, and the *small player* is a card in the corner of the window that stays while the user does something else.
- It has the colours of Onyx, jade for the part that was played, and not those of YouTube. Only behaviour and keys are the same.

Music has the same controls, with its cover instead of the picture.

## Features

| ID | Feature |
| --- | --- |
| PLY-01 | Play, pause, jump, with sound and picture together; play again at the end |
| PLY-02 | Keys, clicks and signs as on YouTube |
| PLY-03 | Bar with chapters and small pictures |
| PLY-04 | Speed from 0.25 to 2 with the right pitch, and twice as fast while the mouse or Space is held |
| PLY-05 | Subtitles from the film and from files beside it; size, strength of letters and ground; several sound tracks |
| PLY-06 | Theatre, full screen, small player |
| PLY-07 | Films and songs of the folder one after the other, on wish; repeat one |
| PLY-08 | Go on where a film was left, and mark in the folder how far it was seen |
| PLY-09 | Even volume, HDR shown rightly on ordinary screens, one picture back and forward |
| PLY-10 | "Stats for nerds": codec, size, dropped pictures, distance of sound and picture |
| PLY-11 | The desktop shows what plays, with title, cover and place, and its media controls and media keys work |

Left out, because they need a server: quality steps, likes, comments, casting.

## Keys

| Key | Does |
| --- | --- |
| `K`, Space | play and pause; Space held: twice as fast |
| `J`, `L` | 10 seconds back, forward |
| Left, Right | 5 seconds back, forward |
| Up, Down | 5 % louder, quieter |
| `M` | no sound |
| `0` to `9` | go to 0 % to 90 % |
| Home, End | beginning, end |
| `,` and `.` | one picture back, forward while paused |
| `<` and `>` | slower, faster |
| Ctrl+Left, Ctrl+Right | chapter before, next chapter |
| Shift+`P`, Shift+`N` | file before, next file |
| `C` | subtitles on and off |
| `+`, `-` | larger, smaller subtitles |
| `O`, `W` | how strong letters and ground of the subtitles are |
| `T`, `F`, `I` | theatre, full screen, small player |
| Escape | leaves the larger size, then closes the quick preview; in the small player it gives the keys back to the files |

With the mouse: one click plays and pauses, two clicks switch full screen, and the wheel over the loudspeaker changes the volume.

**Where these meet other keys of Onyx**

- In the quick preview, Space and the arrows belong to the film. Escape closes it, and Shift+`N` goes to the next file. For all other types, Space closes and the arrows go on.
- The keys work only while the player has the focus. In the small player that is after a click on it, so typing in a folder still finds files.
- `<` and `>` are bound as signs, never as Shift with a comma, which does not arrive on Linux (see [memory](../state/memory.md)).

## How it is built

A slice of its own, `player`, since it is larger than all other viewers together. The app puts it into the frame of the preview, into tabs, and into the corner of the window.

- **Logic:** starts and ends `ffmpeg`, keeps the queue of pictures, the clock, chapters, tracks, subtitles, places where films were left. All of it is tested without a window, with a clock that the test turns.
- **UI:** picture, bar, controls, keys.

```text
ffmpeg ─► pictures ─► queue (a few) ─► shown when the clock says so
ffmpeg ─► sound ────► queue ─► stretched for the speed ─► cpal ─► loudspeaker ─► the clock
```

- **Two programs, not one.** With one, a full queue of pictures would also hold back the sound. So another size or sound track starts only one of them anew, and the other goes on. Both count from the same place, which a test compares.
- **The speed is made by us** (`stretch.rs`), not by a filter of `ffmpeg`. It changes at once, without a jump.
- **A film goes on in the background,** for example behind another tab. It is only drawn when a new picture is due. Films with more than 40 pictures in a second look for theirs at each refresh of the screen.
- **The stage** in the app shows the same view over the whole window or screen. Its tab, card or sidebar stays empty meanwhile, so nothing is interrupted.

- **The small player** shows the same view once more, in a card that is pulled anywhere in the window by its title. The film keeps a tab, which says where it is, and one from the sidebar or the card gets a tab behind the others. So there is always a way back, and closing the tab or the card ends both. Opening the file again brings the film back too.

- **The other files of the folder** (`beside.rs`) are in the order of their names. A song is followed by songs and a film by films. The view stays the same and only changes its file, so the size, the speed and the small player stay too. That happens in tabs. In the quick preview the folder chooses the file, so there the keys choose the next one in it, and in the sidebar they do nothing.
- **At the end** it stops, repeats, or goes on with the next file. That is chosen in the menu, holds for all films, and lasts until Onyx is closed.
- **The desktop** is told by `now_playing.rs` in `onyx-platform`, which on Linux is MPRIS over D-Bus. Only the film that is heard, or was last, is told. The view may tell it often: only what nobody could calculate goes on, so a film that just plays sends nothing. What the desktop wants comes back as a `Wish`, and does the same as a key. When the film is closed, its controls go.
- **The picture for the desktop** has to be a file. It is a temporary one in `$XDG_RUNTIME_DIR`, which nobody else can read, and goes with the film. It is the cover, or the film at a tenth of its length.

- **Where films were left** is in `seen.rs`: noted every 5 s while one plays, whenever it stands still, and when Onyx is closed. A player that nobody has touched notes nothing, since the same film may have gone on elsewhere.

- **The sound is the clock,** smoothed, because the sound card tells its position unevenly ([0015](../decisions/0015-ffmpeg.md)). A picture that comes too late is dropped, one that comes too early waits. Without sound the clock of the system takes its place.
- **Pictures come at the size they are shown,** so 4K in a small tab costs little. After a change of size the stream starts anew, once the size rests.
- **Memory is bounded:** a queue of about eight pictures. A full queue makes `ffmpeg` wait by itself. Pictures are given back to the graphics card with `drop_image`.
- **Jumping** starts `ffmpeg` anew. Many jumps in a row count as one. The last pictures are kept, so that one picture back needs no jump while they last.
- **Small pictures for the bar** come from key pictures only, made in the background with low priority, and only once somebody points at the bar. One at a time is made, and always the one that is wanted now. A film has at most 200, at least 2 s apart, and they are kept until it is closed.
- **Subtitles** made of text are read once and drawn by Onyx, which makes size and colour changeable. Elaborate ASS styles are simplified. Those made of pictures are laid over the film by `ffmpeg`, so size and strength do not apply. After a jump, or when they are turned on, they begin with the next words, since `ffmpeg` does not see those that came before.
- **Files with subtitles** belong to a film when they are called like it: `film.srt`, `film.de.srt`, also `.vtt`, `.ass` and `.ssa`. Those that are not UTF-8 have the encoding of their country, which `chardetng` guesses.
- **HDR** is converted by Onyx (`dimmer.rs`), for PQ (HDR10) and HLG. `ffmpeg` hands over ten bits for each colour. Ordinary white stays nearly as bright as in other films, and what is brighter is pressed into the rest. The filters `zscale` and `tonemap` gave the same colours, but reached only 0.93 of real time for 4K at 30, and many builds of `ffmpeg` do not have them. Ours takes about 10 ms for a picture of 2560x1440.
- **Even volume** is the filter `dynaudnorm` of `ffmpeg`. It looks about two seconds ahead and leaves silence silent. Parts at -52 and -18 LUFS came out at -34 and -17.
- **When nothing more comes** (`breaking.rs`), the film is over, or it breaks off, or somebody still writes the file. It breaks off if the file says that the film is more than 2 s longer. Then the place is kept, nothing follows by itself, and playing tries again there. For formats without a written length, such as MP3 and recordings of the television, the end is the end.
- **A file that has grown** since it was opened is opened again after 2 s at the same place. So downloads and recordings play while they come.
- **Before a drive is ejected**, all films on it close their file (`letting_go.rs`), since one paused film in a tab would keep it busy. The sidebar asks a busy drive up to four times within a second.
- **The loudspeaker** is opened again when it is lost, or takes nothing for a second. Meanwhile the film goes on in silence. Which one is used after headphones were pulled out is decided by the system.
- **Security** is as in the [plan of M7](m7-preview.md#decoding-in-a-process-of-its-own): opened files instead of paths, no network, limits.

## Tasks

They take the place of task 10 in the plan of M7, and need tasks 1, 2 and 5 of it.

1. [x] **The clock and the stream.** Play, pause, jump and end, with sound, in a bare window. *Done when* a film with a flash and a beep each second is measured to be together after an hour, and at every speed. Tests compare both at the start, after jumps and at three speeds. An hour was not measured.
2. [x] **The player.** Picture, bar, controls, all keys, signs, full screen. In the tab and in the quick preview. *Done when* a test presses every key of the table.
3. [x] **Music.** The same with cover and tags. The cover is that in the file, or else a picture called `cover`, `folder`, `front` or `album` beside it.
4. [x] **Bar and tracks.** Chapters, small pictures, subtitles, sound tracks, speed in the menu.
5. [x] **Theatre and small player.** Changing the size does not interrupt the sound.
6. [x] **Comfort.** Next file and repeat, going on where it was left, no sleep while a film plays, the media controls of the desktop through MPRIS, even volume, HDR, a bar on the icons of films that were begun, stats.
7. [x] **Hard cases.** Pictures at uneven intervals, films filmed upright, no sound, sound only, damaged files, a file that is still being written, headphones pulled out, a drive that is ejected. Tried with 28 such files, made by us. `cargo run -p onyx-player --example play -- <files>` says how any film goes.

## Measured

On 2026-12-27, on the development machine: made-up noisy films with 10 bits, decoded into a pipe at 1080p. H.264 is in the [plan of M7](m7-preview.md#measured).

| What | By the processor | With `-hwaccel auto` |
| --- | --- | --- |
| H.265, 1080p at 60 | 2.6 times as fast as playing | 2.9 times |
| AV1, 1080p at 60 | 2.9 times | 2.9 times |
| H.265, 4K at 30 | 1.9 times | 3.2 times, with a quarter of the work |
| AV1, 4K at 30 | 1.9 times | 1.9 times |

So 4K at 60 is slightly too much for AV1, and twice the speed at 4K drops pictures. Drawing the pictures comes on top, see [0015](../decisions/0015-ffmpeg.md). AV1 gained nothing from `-hwaccel auto`, which a decoder named by hand may change.

## Risks

| Risk | Plan |
| --- | --- |
| Uploading each picture is too slow in GPUI | The prototype of M7 decides before anything here is built. The ways out are in its [plan](m7-preview.md#1-prototypes-thrown-away-afterwards) |
| Sound and picture drift apart | The sound is the clock, and a test measures it |
| Jumps feel slow in 4K, up to a second | Small pictures of the bar are shown at once, and the sharp one follows |
| Another version of `ffmpeg` behaves differently | Only options that exist since version 6, and what it can do is asked at the start |
| It grows without end | The order of the tasks. After task 2 it is a good player, and each later one can wait |

## Not included

- Playing addresses from the web, changing or converting films, lists of songs across folders.
- A small player outside of the window. Wayland does not let a program keep a window on top.
