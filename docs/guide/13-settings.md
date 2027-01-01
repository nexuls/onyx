# Settings

`Ctrl+,` opens them, and so does the button at the bottom of the sidebar. They take effect at once; there is nothing to save.

- **Search** finds single settings, not only pages. A number beside a page says how much it found there.
- **A small arrow** stands beside everything you have changed. It puts that one setting back. **Reset page** does it for the whole page.

## The pages

| Page | What is there |
| --- | --- |
| **General** | what opens at the start and in a new tab; how dates, times and sizes are written; [updates](01-install.md#update-and-remove) |
| **Appearance** | light or dark, themes, accent colour, the layout of the window (cards, or edge to edge), fonts and their sizes, height of rows, animations |
| **Icons** | those of Onyx, of your desktop, or any installed icon pack |
| **Sidebar and layout** | which places and drives are listed, status bars, what is told at the bottom of the sidebar, and which buttons are there |
| **Folders** | list or grid, order, columns, hidden files, single or double click, endings of names, which names Geode hides |
| **File operations** | whether to ask before the trash, what dragging does, what happens when a name is taken |
| **Default apps** | whether Onyx is [the default file manager](#onyx-as-the-default), and which types of files open elsewhere |
| **Preview** | when the panel comes, small pictures, limits for large files, your name, the meeting point and the [signals](08-presenting.md#signals) for guests of a talk |
| **Editor** | wrapping, line numbers, indentation, saving by itself, Markdown |
| **Terminal** | which shell, whether a tab or your terminal app opens "here", which app that is, history, cursor, copying |
| **Player** | volume, speed, what happens at the end, subtitles, the small player |
| **Git** | marks in folders, asking servers for news, pictures of authors, how changes are shown, repositories you allowed |
| **Keyboard shortcuts** | every key, and how to change it |
| **Advanced** | export, import, resetting everything, the log |

Two things are never asked away. Deleting for good always needs your yes, and no setting lets Onyx replace files without asking.

## Themes

![The themes](../images/settings-appearance.png)

- **System** follows the colours of your desktop, light and dark.
- **Built in:** Strata (the usual one), GitHub, Basalt and High Contrast.
- **Yours:** every GTK, KDE and Qt theme that is installed. Onyx takes the colours, not the shape of buttons.

Most themes come in light and in dark, and their picture shows both. **Light or dark** decides which one you see: as your desktop wants it, or always the same. The button at the bottom of the sidebar switches between them. Some installed themes are only one of the two, and stay as they are.

## Buttons in the sidebar

At the bottom of the sidebar, the button for the settings is always the first. Which others follow is up to you: **Sidebar and layout** has three boxes for them. Geode has the same buttons as Onyx, until you switch off **Same as in Onyx** there and give it boxes of its own.

- **Buttons in the sidebar** stand there as icons, in this order. Those that have no room are in the menu `…` at the end, until the sidebar is wider.
- **Always in the menu** never take room in the sidebar.
- **Hidden** are in neither. What is about the files in a folder, such as "New folder", is here at first.

Drag a button to its place, also into another box. A click moves it to the next box. With the keyboard, `Tab` leads to the buttons, `Enter` moves one to the next box, and `Alt` with the arrows changes the order. Buttons for git are only there in a repository.

## Folders

These change every open folder at once. The same commands *in* a folder change only that one.

With **Remember the view of each folder**, a folder keeps what you change in it, also after the next start.

## Onyx as the default

On Linux, the page **Default apps** begins with two switches. Both can be switched off again, and then everything is as before.

- **Open folders in Onyx.** Folders from other programs open in a tab of Onyx, and so does "Show in folder", for example for a download in your browser.
- **Choose files with Onyx.** When another program opens or saves a file, a small window of Onyx asks for it. It works after you have logged in again.

![The window that chooses files for other programs, with a preview beside them](../images/choose-files-dark.png)

In that window:

- Two clicks or `Enter` take a file, `Ctrl+Enter` takes what is chosen, and `Esc` cancels.
- `Space` shows the chosen file large, and the arrow keys go to the next one.
- `Alt+P`, or the button at the top right, shows it beside the files. This preview is off in each new window, and hides while the window is too narrow.
- It always looks the same, with round corners, also if you chose "edge to edge" for Onyx itself.
- When you save, a click on a file takes over its name. Before a file is replaced, you are asked.

Some programs have a window of their own for this and keep it. Firefox uses that of Onyx when `widget.use-xdg-desktop-portal.file-picker` is `1` in `about:config`, and many GTK programs when they are started with `GTK_USE_PORTAL=1`.

With niri, this rule lets the window float:

```kdl
window-rule {
    match app-id="^onyx\\.picker$"
    open-floating true
}
```

**Links** such as `onyx:///home/me/Pictures` open that folder in Onyx, from notes or from a website. They only show a place, and never open or change a file.

## Keyboard shortcuts

`F1` opens the list. The pencil beside a line changes its keys:

1. Press **Add a key**, then the keys you want.
2. If another command has them, Onyx says which one and asks before it takes them.
3. **Usual keys** brings the old ones back.

Single letters cannot be used where you type.

## On another computer

**Export** on the page **Advanced** writes everything into one file, and **Import** reads it. It holds no open tabs, pinned folders or allowed repositories.

Import only files that you trust: they can name the programs that Onyx starts as shell or terminal.

## Where they are kept

In `~/.config/onyx`, as readable files. If you delete that folder, Onyx starts as new. Your files are not touched.
