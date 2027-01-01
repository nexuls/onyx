# Editor and terminal

## Editing texts

![A source file in the editor](../images/text-dark.png)

`Enter` opens a text file in a tab. `Ctrl+E` opens any chosen text file as text, also a CSV or Markdown.

| Key | Does |
| --- | --- |
| `Ctrl+S` | save |
| `Ctrl+F` | find. The menu of the toolbar has the rest, such as replacing |
| `Ctrl+G` | go to a line |
| `Alt+Z` | break long lines, or not |

- **A dot on the tab** means that it is not saved. Closing asks first.
- **If another program changed the file**, Onyx says so and you decide whose text stays.
- **Encoding and line endings** stay as they were. The status bar shows them.
- Files above 16 MB are not opened.

It is a good editor for notes, settings and quick changes. It has no autocomplete, and does not want to replace your code editor.

## Pages and websites

The globe above an HTML file shows it as a page, with its styles and scripts. The button with the brackets leads back. Both ways are also in the menu of the right mouse button, as **Edit as text** and **View as a page**. When you save, the page is loaded again. In the [settings](13-settings.md) under "Browser" you can have such files open as pages right away.

The globe at the bottom of the sidebar or `Ctrl+Alt+B` opens a tab for the web.

| Key | Does |
| --- | --- |
| `Ctrl+L` | write an address, or words to search for |
| `Alt+Left`, `Alt+Right` | page before and after |
| `Ctrl+R` | load again |
| `Ctrl+F` | find on the page |
| `Ctrl+Shift+O` | open the page in your default browser |
| `Ctrl+E` | edit the source of an HTML file |

- **Onyx has no browser inside.** It uses the WebKit of your system, which is in the package `wpewebkit`. In the settings you can choose Chrome or another Chromium browser that you have, let Onyx download one, or use your default browser for everything.
- **An HTML file gets only what is in its folder,** or in the project around it, and never hidden files.
- It is good for a look. There are no bookmarks, extensions or saved passwords.

## A terminal in a tab

![Files above, a terminal below](../images/terminal-split.png)

`F4` opens your shell in the current folder. To have it below your files, press `Shift+F3` first.

| Key | Does |
| --- | --- |
| `Ctrl+Shift+C`, `Ctrl+Shift+V` | copy, paste |
| `Shift+Page Up`, `Shift+Page Down` | look back |
| `Ctrl+Shift+W` | close the tab |

Most other keys go to the shell, so `Ctrl+W` and `Ctrl+T` do there what your shell does with them. If a program still runs, closing asks first.

`Shift+F4` opens your terminal app instead. In the [settings](13-settings.md) you can name that app, and let `F4` open it too.
