# Help

## Something is missing

| You see | Reason |
| --- | --- |
| Films open in another app | `ffmpeg` and `ffprobe` are not installed |
| Slides show only an icon or a small picture | LibreOffice is not installed. The snap version does not work, Flatpak does |
| No branch, no marks on files | `git` is not installed, or the folder is in no repository |
| Drives cannot be mounted | UDisks2 is not running |
| "Load images" does nothing | `curl` is not installed |
| No preview beside the files | press `Alt+P`, or make the pane wider |

After installing something, start Onyx again.

## Questions

**Where is search?** `Ctrl+F` filters the current folder. Searching below it [is planned](16-limitations.md#not-built-yet).

**I deleted something.** `Ctrl+Z`, or open **Trash** and press **Put back**.

**I moved something and closed Onyx.** Undo is gone then. Look in the folder you moved it to.

**A folder does not update.** Some network drives do not report changes. Press `F5`.

**My film does not play.** Onyx says which format your `ffmpeg` cannot read. Some distributions have a fuller version in an extra repository.

**`Ctrl+W` does not close the terminal.** The shell uses it. Take `Ctrl+Shift+W`.

**Can I make it look like my desktop?** Yes: [settings](13-settings.md), choose the theme **System** and the icons of your desktop.

**Can I use it on Windows or macOS?** On Windows not yet. macOS is not planned.

**Another program still shows its old window for files.** Log out and in again after you switched on **Choose files with Onyx**. Some programs [need a setting of their own](13-settings.md#onyx-as-the-default).

**How do I start fresh?** Close Onyx and rename `~/.config/onyx`.

**How do I remove it?** If Onyx is your default, first switch off both switches under **Default apps** in the settings. Then delete `~/.local/bin/onyx`, `~/.local/share/applications/onyx.desktop`, and the files named `onyx` in `~/.local/share/icons/hicolor`. Then, if you like, `~/.config/onyx` and `~/.cache/onyx`.

## Report a problem

Look at the [known limitations](16-limitations.md) first. Then [open an issue](https://github.com/nexuls/onyx/issues) with:

1. what you did, what you expected, and what happened
2. your distribution and desktop
3. the messages, if you can: close Onyx, and start it from a terminal with `ONYX_LOG=debug onyx`

These messages can contain names of your files. Read them before you post them.

**If a file was lost or damaged,** write "data loss" in the title.
