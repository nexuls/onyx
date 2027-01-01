# Changelog

What changes for the people who use Onyx. Write under "Unreleased" what they should know.
A release adds the new features and fixes from the commits by itself, see
[maintenance](.agents/guides/maintenance.md#releases).

## Unreleased

- Archives can be extracted from the menu: zip, 7z, RAR, and tar with gz, xz, zst or bz2, also with a password.
- "Compress…" in the menu makes zip, tar.zst, tar.gz and 7z, with a password if you like.
- `Enter` on an archive looks inside, in a tab. Files open from there, and what you choose is extracted alone. The sidebar and the quick preview show the list too.
- The bottom of the sidebar has two lines: what is going on, and below it buttons that you choose. Arrange them in the settings under "Sidebar and layout", for Geode on its own if you like. What has no room is in the menu at the end, and others can be hidden. If you had switched off some of the old buttons, hide them there.
- "Join a presentation" moved from the menu of folders to these buttons.
- HTML files can be seen as pages: a button above the text leads there, and one on the page leads back. The menu of the right mouse button has both ways too. What opens first is a setting.
- Websites open in tabs of Onyx. The globe at the bottom of the sidebar or `Ctrl+Alt+B` opens one. If you have arranged those buttons yourself, the globe is in the menu beside them.
- Pages are drawn by the WebKit of your system (package `wpewebkit`), by a Chromium browser that you have, or by one that Onyx downloads if you ask. Or they open in your default browser. Choose in the settings under "Browser".
- To make room for the globe, the button for keyboard shortcuts is in the menu now, and in Geode the one for light and dark.
- APKs, AppImages and Windows programs show their own icon.
- Geode dims the files that git ignores, and no longer those that start with a dot. Names such as `.git` and `node_modules` can be hidden in the settings under "Folders".
- Closed folders can be taken off the menu of Geode, one by one or all at once.
- The window can be shown from edge to edge, without gaps and round corners. Choose in the settings under "Appearance".
- Onyx can be your default file manager on Linux. Two switches in the settings under "Default apps" do it: one for folders, "Show in folder" and `onyx://` links, and one for the window in which other programs open and save files. `Space` shows a file large there too, and `Alt+P` shows it beside the others.
- Opening a folder from elsewhere adds a tab to the Onyx that is open, and no longer a second window.
- See what takes the room on your drives. The pie at the bottom of the sidebar or `Ctrl+Alt+U` lists your home folder and all drives. Choose one, and Onyx shows the largest folders and files as a list, as rings or as a treemap. To make room for the button, the one for light and dark is in the menu now, unless you have arranged the buttons yourself.

## 0.1.0 (2026-12-30)

The first release. Onyx is early: keep backups, and read the
[limitations](https://github.com/nexuls/onyx/blob/main/docs/guide/16-limitations.md).

- Linux is where Onyx is developed and used.
- Windows is there to try. Much is missing or faulty.
- Onyx tells you about new versions, and installs them when you say yes. This can be switched off.

What Onyx can do is in [the guide](https://github.com/nexuls/onyx/blob/main/docs/guide/README.md).
