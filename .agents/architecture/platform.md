# Platform support

Linux is where we develop and polish first. Windows compiles and passes tests from M0, so portability never becomes a rewrite.

| Platform | Role | Until M10 | From M10 |
| --- | --- | --- | --- |
| Linux, Wayland and X11 | primary | every feature | every feature |
| Windows 10 and 11 | supported | builds, core tests pass | parity except where noted |
| macOS | dropped, [0024](../decisions/0024-linux-and-windows.md) | its code stays, unchecked | nothing planned |

## Structure

`onyx-platform` holds each service of the system: plain functions where that is enough, and a trait where tests need a stand-in.

```text
foundation/platform/src/
├── lib.rs
├── themes.rs           trait ThemeService
├── user_folders.rs     Documents, Music and so on
├── volumes.rs          list volumes, wait for changes
├── volumes/linux.rs    the kernel's list of mounts
├── volumes/other.rs    Windows and macOS, through sysinfo
├── drives.rs           trait DriveService: mount, unlock, eject
├── drives/udisks.rs    the same through UDisks2
├── accounts.rs         users and groups by their numbers
├── confined.rs         a process of its own for files that nobody has checked
├── console.rs          no console window for programs that nobody should see
├── ffmpeg.rs           runs ffmpeg and ffprobe on a file that is open
├── lock_in.rs          bwrap around programs that read foreign files
├── awake.rs            keeps the screen on
├── now_playing.rs      shows what plays, and hears the media controls
├── clipboard.rs …
├── served.rs           a service on the session bus, on a thread of its own
├── together.rs         finds the Onyx that runs, and passes folders to it
├── file_manager.rs     "Show in folder" of other programs
├── file_chooser.rs     their questions for files, through the portal
├── default_app.rs      the files that make Onyx the default
├── foreground.rs       brings a window to the front
```

- `cfg(target_os)` appears only in `onyx-platform` and `onyx-fs`. Elsewhere, ask the platform for a capability.
- A service that may be missing says so in its type, for example `Capability::Unavailable(Reason)`. The UI then hides or explains the action.
- Slices receive services from the app crate, so tests can pass fakes from `onyx-testkit`.

## Services

What is planned here for macOS falls away with [0024](../decisions/0024-linux-and-windows.md).

| Service | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Volumes, listing | `/proc/self/mountinfo`, which also reports changes | `sysinfo`, every 2 s | `sysinfo`, every 2 s |
| Volumes, mounting and ejecting | UDisks2 over D-Bus, [0012](../decisions/0012-udisks2.md) | planned for M10: DiskArbitration | planned for M10: volume APIs |
| Trash | FreeDesktop trash spec | Finder trash | Recycle Bin |
| Open with | desktop entries, `mimeapps.list` | planned: Launch Services | planned: shell associations |
| File type | names in the shared MIME database; unknown names are checked for text | uniform type identifiers | extension registry, then content |
| Standard folders | XDG user dirs | fixed names in the home folder | fixed names; moved folders need Known Folders, not done yet |
| File clipboard | own adapter, see below | pasteboard file URLs | `CF_HDROP` |
| Themes and icons | GTK, KDE, Qt colour schemes, icon packs, [0006](../decisions/0006-system-themes.md) | planned, APP-15 | planned, APP-15 |
| Users and groups | `/etc/passwd`, `/etc/group`, and `getent` for others | the same files, which lack most accounts | not done |
| Reading unknown files | a helper locked in by Landlock, seccomp and limits, [0013](../decisions/0013-decoding-process.md) | a helper with a time limit; its lock is planned for M10 | the same as macOS |
| Office documents | LibreOffice from the `PATH`, locked in with `bwrap` if there is one, or from Flatpak with `--sandbox`; PDFs kept in `~/.cache/onyx/documents` | LibreOffice in Program Files, kept in `%LOCALAPPDATA%\onyx` | LibreOffice in Applications, kept in `~/Library/Caches/onyx` |
| Films and music | `ffmpeg` and `ffprobe` from the `PATH`, locked in with `bwrap` if there is one, [0015](../decisions/0015-ffmpeg.md); sound through ALSA, which PipeWire and PulseAudio answer | the same programs, not locked in; sound through CoreAudio | the same programs, not locked in; sound through WASAPI |
| Thumbnails | `~/.cache/thumbnails`, shared with all programs; nothing is kept about drives that can go or are encrypted | in memory only | in memory only |
| Keeping the screen on | `org.freedesktop.ScreenSaver`, or the portal | planned for M10 | planned for M10 |
| Media controls | MPRIS over D-Bus | planned for M10: `MPNowPlayingInfoCenter` | planned for M10: `SystemMediaTransportControls` |
| Updates, [0025](../decisions/0025-updates.md) | an AppImage replaces its own file; other copies get a link | a link | the installer runs silently; other copies get a link |
| One Onyx for a session, "Show in folder", dialogs for other programs, [0029](../decisions/0029-default-file-manager.md) | names on the session bus, `org.freedesktop.FileManager1`, and a backend of `xdg-desktop-portal` | not planned | every start has its own window; the rest is not offered |
| Coming to the front | `xdg_activation_v1` with the token of the click | not planned | by the window itself |
| Permissions | mode bits, owner, group | mode bits, owner, group | attributes, ACLs |

## Known limits of GPUI

Found by reading the 0.3.0 sources on 2026-12-24. Check again after each upgrade.

| Area | Finding | Consequence |
| --- | --- | --- |
| File clipboard, Wayland | Reads text and images only; sends only text | We need our own adapter, [0004](../decisions/0004-file-clipboard.md) |
| File clipboard, X11 | `text/uri-list` is commented out | Same |
| Drag files out, Wayland | Supported (`external_drag_payload`) | Used by `CarryFiles` in `onyx-ui` |
| Drag files out, X11 | Not implemented; the default returns `false` | Dragging out is unavailable on X11 until fixed upstream |
| Screenshot of a live window | Fails on both Wayland and X11 (run, not only read) | Use off-screen rendering, [testing](../guides/testing.md#seeing-the-ui) |
| Sleep | `prevent_idle_sleep` keeps the computer awake, but on Linux not the screen | `onyx-platform` asks the desktop itself |
| Hiding the pointer | Only when a key is pressed, until it moves | A talk sends a key that no keyboard has, with the laser after every move |
| Full screen, Wayland | Passed on when a window opens in full screen, but not when one that is open goes there (read, not run) | A talk opens its slides again on the other screen |
| Screens, X11 | All monitors count as one | The slides cannot be sent to another monitor. They leave full screen and are moved by hand |
| Windows without the focus | Drawn at most 30 times in a second, and the same with an energy saver | The app turns both off, or films would stutter while the user works in another window |
| Video surface | The `surface` element accepts frames only on Apple systems | Linux and Windows video must upload frames as images, or needs upstream work |

## Linux notes

- Desktops differ. Test on at least GNOME, KDE and one tiling compositor. Do not assume a system tray, server-side decorations or a portal.
- Cut and paste between file managers uses more than `text/uri-list`: GNOME-family apps use `x-special/gnome-copied-files`, and KDE marks cuts with `application/x-kde-cutselection`. Support reading and writing all of them.
- Flatpak limits file access and system services. Native packages come first.
- **Drives.** Listing asks UDisks2 with a limit of 5 seconds, and works without it, only with less. Mounting has no limit, because polkit may be asking the user. `HintIgnore` hides partitions of the system, and `HintSystem` tells built-in drives from those that can be unplugged. A drive with the system or the home folder on it gets no button.
- **The usual app for a type** is a line in `mimeapps.list` in the settings folder of the user. Only the lines about that type change.
- `gsettings` is run as a program, with a limit of one second, since not every desktop has it.
- An icon pack marked `Hidden=true` is not offered, but is honoured when it is the system's. Tools that generate packs do this.

## Windows notes

- **The top of a window.** Windows asks what is below the mouse, and moves the window by whatever is a title. A window button inside a title is dead, and any other button too unless it stops the press. So rows at the top are a `WindowBar`, and only their empty parts are a `grip`. Clippy refuses the `TitleBar` of the Kit.
- **Programs without a window** are started with `onyx_platform::without_console`, or a black window flashes up.
- Support paths longer than 260 characters, drive letters and UNC paths.
- Reserved names (`CON`, `NUL`, and so on) and trailing dots or spaces are illegal for new names.
- Files in use often cannot be deleted. Show that as its own error.
- Git needs symlink support enabled for `CLAUDE.md` to check out as a link. Without it, it is a text file containing `AGENTS.md`.

## macOS notes

- Folders such as Documents need user consent. Treat a refusal as `Denied`, with guidance on where to grant access.
- Bundles such as `.app` are folders that behave like files. Show them as one item, with "Show contents".
