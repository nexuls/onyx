# Copying, moving, deleting

## The basics

| Do | Keys |
| --- | --- |
| Copy, cut, paste | `Ctrl+C`, `Ctrl+X`, `Ctrl+V` |
| Duplicate here | `Ctrl+D` |
| Rename | `F2` |
| New folder, new empty file | `Ctrl+Shift+N`, `Ctrl+Alt+N` |
| Move to the trash | `Delete` |
| Undo, do again | `Ctrl+Z`, `Ctrl+Shift+Z` |

All of this is in the menu of the right mouse button too.

![The menu of a file](../images/menu-file.png)

## Dragging

Drop files on a folder, a tab, a step of the path or a place in the sidebar. Rest on a tab to open it.

- On the **same drive** they move. To **another drive** they are copied.
- Hold `Ctrl` to copy, `Shift` to move.
- Files from **other apps** are always copied.

## When a name is taken

![The question when a name is taken](../images/conflict-file.png)

Onyx never replaces a file without asking.

| Choice | Result |
| --- | --- |
| **Keep both** | the new one gets a number |
| **Replace** | the old one goes to the trash, the new one takes its place |
| **Skip** | this one stays where it was |
| **Merge** (folders) | puts the content of both together, and asks again for each file that is in both |
| **Stop** | ends here. What is done stays done |

Tick the box to give the same answer for all the rest.

## Long jobs

After a moment a card shows the progress, speed and time left. You can pause or stop it. When you stop, finished files stay, and nothing is left half-written. If some files failed, the card names them.

If you close Onyx while a job runs, it asks first.

## Undo

`Ctrl+Z` takes back copying, moving, renaming, trashing, new files and folders, links and permissions.

- A file that somebody changed since is left alone, and you are told.
- **It works until you close Onyx.** After that, files are still in the trash, but moves and renames are for good.
- Deleting for good cannot be undone.

## The trash

![The trash](../images/trash-dark.png)

Open **Trash** in the sidebar. It shows where each file was and when it was deleted.

- **Put back** returns the chosen files to where they were.
- **Delete for good…** and **Empty the trash…** ask first. After that they are gone.

`Shift+Delete` in a folder skips the trash, after a question.

On a drive without a trash, "Replace" is refused, and deleting always asks.

## Links

`Ctrl+Shift+L` makes a link beside the file. To make it elsewhere, copy the file and press `Ctrl+Shift+V` there. Deleting a link never touches the file it leads to.
