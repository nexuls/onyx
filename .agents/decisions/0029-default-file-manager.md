# 0029: Onyx serves the desktop over D-Bus, and a small window of its own asks for files

- **Status:** Accepted
- **Date:** 2027-01-01

## Context

The user wants Onyx to be the default file manager: folders open in it, `onyx://` links lead to it, "Show in folder" of other programs reaches it, and other programs choose files with it. The dialog shall be simpler than the whole app.

## Decision

- **One Onyx for a session.** The first one owns the name `io.github.nexuls.onyx` on the session bus. A later start passes on its folders and the token of the click, and ends. Without a bus, each start has a window of its own.
- **"Show in folder"** is `org.freedesktop.FileManager1`. Onyx offers it while it runs, and the desktop starts `onyx --file-manager` otherwise.
- **`onyx://` only shows a place.** A link can come from any website. It never opens a file, runs or changes anything, and never leads to another computer.
- **The dialogs are a backend of `xdg-desktop-portal`,** in a process of its own (`onyx --file-chooser`), with a window of its own. It uses the same list of files and the same sidebar, and the slice `picker` has the bar below them. If it breaks, neither Onyx nor the program that asks is hurt.
- **It reads the settings of Onyx and never writes them,** since the other process would not know of it.
- **Two switches in the settings** turn both on and off, and nothing happens before. They write only files of the user. Ours carry a mark in the first line, and a file without it is never replaced.

## Consequences

- Programs that do not use the portal keep their own dialogs: GTK programs may need `GTK_USE_PORTAL=1`, Firefox its setting `widget.use-xdg-desktop-portal.file-picker`.
- The portal reads its settings at its start, so the dialogs come after the next login.
- Only one `portals.conf` counts. Our file of the user therefore begins as a copy of the one of the system, and does not hear of later changes there.
- The dialog is not tied to the window that asks. Its app ID is `onyx.picker`, for rules of the window manager.
- An AppImage that is moved has to be switched on again, because the files name its path.
- Nothing of this is on Windows, which has no such place for the dialogs of others.

## Alternatives

- **The whole window as a dialog:** tabs, git and settings are in the way, and a program that waits would hold the real window.
- **The dialog inside the running Onyx:** a fault in one would end both, and it needs the whole app in memory first.
- **A socket of our own instead of the bus:** the bus already has names, one owner for each, and starts programs.
