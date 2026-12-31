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

## Archives

### Look inside

`Enter` on an archive opens a tab with what is in it. Nothing is unpacked by that.

- `Enter` goes into folders, `Backspace` out again. `Ctrl+F` finds a name in this folder and all below.
- `Enter` on a file opens a copy to read. It is gone when you close the tab of the archive, and it cannot be changed, because that would not reach the archive.
- **Extract** (`Ctrl+Shift+E`) unpacks what you have chosen, or everything, beside the archive.
- `Ctrl+C` here and `Ctrl+V` in a folder unpacks it there.
- If names in an old zip or RAR look wrong, the button with the letters reads them in another way.

"Look inside" in the menu (`Ctrl+Alt+I`) does the same for files that are archives under another name, such as `.apk` and `.docx`.

### Unpack

The menu of an archive has two commands, for several at once if you like:

- **Extract here** (`Ctrl+Shift+E`). If there are several things at the top of the archive, they get a folder with its name.
- **Extract to a new folder** (`Ctrl+Alt+E`) always makes that folder.

Zip, 7z, RAR, and tar with gz, xz, zst or bz2 work, and so does a single packed file. An archive that is split into several files needs another program. If there is a password, Onyx asks for it and does not keep it. The archive always stays, and `Ctrl+Z` takes away what came out.

A card names what was left out: damaged files, and names or links that would lead out of the folder. When an archive becomes suspiciously large, Onyx asks before it goes on, and it always leaves some room on the drive.

### Pack

**Compress…** (`Ctrl+Alt+C`) in the menu of any files and folders asks for a name and:

- **Format.** Zip opens everywhere. Tar.zst is small and quick, for Linux. Tar.gz is for older Linux. 7z is the smallest, but slow to make.
- **Strength.** "Small" takes several times as long.
- **Password,** for zip and 7z. In a zip, anybody can still see the names of the files, and Windows needs a program such as 7-Zip to open it. In a 7z the names are locked too. Nobody can open the archive without the password, and Onyx does not keep it.

A card names files that could not be read, or that changed meanwhile. Look at it before you delete the originals.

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

`Ctrl+Z` takes back copying, extracting, moving, renaming, trashing, new files and folders, links and permissions.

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
