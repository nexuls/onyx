# Limitations

What does not work, is missing, or was never tried. For your files and your privacy, read [safety](15-safety-and-privacy.md) too. The technical gaps are under [loopholes](../project/03-security.md#loopholes).

## Platforms

| | State |
| --- | --- |
| Linux, Wayland | developed and used here |
| Linux, X11 | runs, mostly tried in a virtual screen; files cannot be dragged out to other apps |
| Windows | not usable yet. It was tried once, with many faults |
| macOS | not planned |

## Never tried

Collected from the project log. These may work, but nobody has looked.

- A day of real work with git in Onyx, or a real hosting service
- Exchanging files with the file managers of GNOME and KDE
- A real USB stick, an encrypted drive, a network drive
- A real screen reader. Labels exist, and tests look for them
- Input methods, for example for Chinese or Japanese, in the editor and terminal
- Files written by Microsoft Word, Excel and PowerPoint themselves
- Real HDR films, an hour of film in one piece, and presenting on two real screens
- FAT drives
- Choosing files with Onyx for programs in Flatpak, and in GNOME and KDE
- Archives on Windows, and single ones of many gigabytes
- The browser on Windows, and with input methods
- Guests in the network of a college or company, and guests with Safari

## Not built yet

The codes are [milestones](../../.agents/plans/roadmap.md). There are no dates.

| | Planned |
| --- | --- |
| Search in folders below, command palette, custom keys, bulk rename | M9 |
| SFTP, S3, FTP | M5 |
| Several windows | M9 |
| Slides without LibreOffice | next |
| Packages for the package managers of distributions, translations | M10 |

The full list with its status is in the [feature catalogue](../../.agents/product/features.md). Not planned at all: cloud sync, language servers in the editor, solving merge conflicts and rebasing.

## Known bugs

| Bug | How often |
| --- | --- |
| Onyx can crash in the NVIDIA driver while closing, after everything was saved | seen once |

## Limits by design

- In the window that chooses files for other programs, the quick preview and the sidebar only show files and change nothing. Films, music and archives have just an icon there.
- Locked drives cannot be unlocked in the window that chooses files for other programs. Unlock them in Onyx first.
- If the path of Onyx has spaces or signs such as brackets in it, programs that use `xdg-open` may open folders with another app. Put Onyx into a folder with a plain name.
- If you move the AppImage, switch "Open folders in Onyx" and "Choose files with Onyx" off and on again.
- Never more than 20 guests can join a talk.
- Guests cannot draw without end. After some minutes of drawing without a rest, a slide counts as full for them, until something is erased.
- Text files above 16 MB are not opened, and above 1 MB they have no colours.
- Of a file shown as bytes, the first 16 MB can be seen.
- Tables stop at 12 million cells or 64 MB of text, and say so.
- Pictures with more than 512 MB of pixels are refused. AVIF is not supported.
- Word and Writer texts lose colours, columns and charts, unless you choose "Show as pages".
