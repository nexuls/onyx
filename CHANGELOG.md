# Changelog

What changes for the people who use Onyx. Write under "Unreleased" what they should know.
A release adds the new features and fixes from the commits by itself, see
[maintenance](.agents/guides/maintenance.md#releases).

## Unreleased

## 0.2.1 (2027-01-01)

- The dock shows the icon of Onyx again when an AppImage is your default file manager. Switch "Open folders in Onyx" on once more in the settings under "Default apps": it is off after this update if the icon is missing.

### Fixed

- **apps:** show the icon of an AppImage in the dock

## 0.2.0 (2027-01-01)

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

### New

- **usage:** go into a folder with a click
- **app:** open the disk usage from the sidebar
- **usage:** show drives and what fills them
- **usage:** add up what takes the room in a folder
- **fs:** tell how much room each thing in a folder takes
- **platform:** find where a drive is mounted again inside itself
- **app:** show a preview beside files chosen for others
- **app:** show files large while choosing for others
- **settings:** add switches that make Onyx the default
- **apps:** make Onyx the default, and take that back
- **fs:** remove a file that Onyx has made
- **platform:** know what makes Onyx the default
- **app:** show a window that chooses files for others
- **picker:** add the bar that answers
- **picker:** decide which files a program can open
- **browse:** let a folder be used to pick files
- **browse:** show only some kinds of files
- **platform:** answer programs that ask for files
- **app:** open folders from elsewhere in the same window
- **platform:** bring a window to the front on Wayland
- **platform:** hear of "Show in folder"
- **platform:** find the Onyx that runs already
- **core:** read places from paths, file:// and onyx://
- **appearance:** show panes from edge to edge
- **geode:** forget closed folders
- **geode:** hide chosen names in the tree
- **geode:** dim what git ignores
- **menu:** offer to view an HTML file as a page
- **shell:** give the bar of the sidebar a button for the browser
- **shell:** open pages and websites in tabs
- **settings:** choose what draws pages
- **web:** show a page in a view
- **web:** hold the rules of the browser
- **platform:** draw pages with the engines of the system
- **platform:** know where the data of Onyx belongs
- **fs:** keep folders that only Onyx uses
- **settings:** arrange the buttons of the sidebar
- **shell:** give the bottom of the sidebar a line of buttons
- **settings:** describe the buttons of the sidebar
- **archive:** read RAR
- **preview:** show a program's own icon in the sidebar
- **preview:** read the icons of programs
- **app:** look into archives in a tab, the sidebar and on the card
- **workbench:** remember tabs with archives
- **archive:** look inside and take out a part
- **fs:** protect a file from writing
- **app:** compress files from the menu
- **archive:** pack files as zip, tar.zst, tar.gz and 7z
- **fs:** let a new file be written like any other stream
- **app:** extract archives from the menu
- **archive:** unpack into a folder without trusting the archive
- **transfer:** give makers a workshop, and measure by size
- **platform:** tell the capacity of the drive of a folder
- **fs:** write files piece by piece, and links as they are given
- **transfer:** place things that somebody else makes
- **fs:** clear a staging folder that locks out its owner
- **archive:** read zip, 7z and tar without trusting them
- **platform:** let a locked helper answer in pieces
- **app:** open Git insight from menus, sidebar and keys
- **git:** draw the insight of a repository
- **git:** show pictures of authors and committers
- **git:** find authors on GitHub and GitLab
- **git:** count what the commits of a repository tell
- **git:** read who committed, and the address of each author

### Fixed

- **usage:** import nothing unused in the tests on Windows
- **app:** always show the dialogs for other programs as cards
- **platform:** let xdg-open find Onyx as the default
- **platform:** show what Chromium complains about when debugging
- **fs:** wait for whoever has a new file open on Windows
- **browse:** ask for pictures of every file that may have one
- **app:** finish writing and start the update before Onyx ends

## 0.1.0 (2026-12-30)

The first release. Onyx is early: keep backups, and read the
[limitations](https://github.com/nexuls/onyx/blob/main/docs/guide/16-limitations.md).

- Linux is where Onyx is developed and used.
- Windows is there to try. Much is missing or faulty.
- Onyx tells you about new versions, and installs them when you say yes. This can be switched off.

What Onyx can do is in [the guide](https://github.com/nexuls/onyx/blob/main/docs/guide/README.md).
