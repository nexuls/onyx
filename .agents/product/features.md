# Feature catalogue

The single source for scope and status. Refer to features by ID in plans, commits and tests.

**Status:** `planned` · `building` · `done` · `later` (wanted, not scheduled)

Milestones are described in the [roadmap](../plans/roadmap.md).

## Browse (`browse`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| BRW-01 | List a folder, streaming entries as they arrive | M1 | done |
| BRW-02 | List view with resizable, sortable columns | M1 | done |
| BRW-03 | Grid view with adjustable icon size | M1 | done |
| BRW-04 | Back, forward, up; history kept per tab | M1 | done |
| BRW-05 | Path bar: breadcrumbs that turn into a text field with completion | M1 | done |
| BRW-06 | Selection by mouse, keyboard and rubber band | M1 | done |
| BRW-07 | Natural sort, folders first, hidden files toggle | M1 | done |
| BRW-08 | Live updates when files change on disk | M1 | done |
| BRW-09 | Type-to-find and quick filter in the current folder | M1 | done |
| BRW-10 | Clear loading, empty, denied and missing-folder states | M1 | done |
| BRW-11 | Miller column view | M9 | planned |
| BRW-12 | Group by kind, date or size; remember view per folder | M9 | planned |
| BRW-13 | Folder size calculation on request | M6 | done |
| BRW-14 | Number of entries in each folder, in the size column | M1 | done |

## Workbench: tabs, panes, windows (`workbench`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| WRK-01 | Multiple tabs: open, close, reorder, reopen closed | M1 | done |
| WRK-02 | Restore tabs, panes, sidebar and window size on start | M2 | done |
| WRK-03 | Split view: any number of panes, side by side or stacked; drag tabs between them | M1 | done |
| WRK-04 | Multiple windows; move a tab between windows | M9 | planned |
| WRK-05 | Sidebar that can be resized and closed | M1 | done |
| WRK-06 | Tabs that hold anything: folders, files, terminals; reopened and restored alike | M3 | done |

## Geode, a folder as a workspace (`geode`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| GEO-01 | Turn the window into a workspace for one folder, with a tree in the sidebar, and back | M3 | done |
| GEO-02 | Tabs and panes of its own, which return with the folder; those of the explorer stay as they are | M3 | done |
| GEO-03 | Change files in the tree: new, rename, copy, move, trash, drag and drop | M3 | done |
| GEO-04 | Mark the file on screen in the tree, and follow files that are moved or renamed | M3 | done |
| GEO-05 | Choose several files in the tree, and find a line by typing | later | later |
| GEO-06 | Several folders open together, in a menu at the top of the sidebar | M3 | done |
| GEO-07 | One click shows a text in a passing tab, which the next one replaces; two clicks keep it | M3 | done |
| GEO-08 | The tree dims what git ignores, and leaves out names that the user chooses | M9 | done |
| GEO-09 | Take closed folders off the menu, one or all | M9 | done |

## Places: sidebar and volumes (`places`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PLC-01 | Standard folders (Home, Documents, and so on) from the OS | M1 | done |
| PLC-02 | Pinned folders, reordered by drag | M2 | done |
| PLC-03 | List volumes with capacity, updating on plug and unplug | M1 | done |
| PLC-04 | Mount, unmount, eject | M6 | done |
| PLC-05 | Unlock encrypted volumes | M6 | done |
| PLC-06 | Trash: browse, restore, empty | M2 | done |
| PLC-07 | Recent files | M9 | planned |

## Transfer: file operations (`transfer`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| TRN-01 | Create folder, create empty file | M2 | done |
| TRN-02 | Rename in place, with extension left unselected | M2 | done |
| TRN-03 | Cut, copy, paste, including to and from other apps | M2 | done |
| TRN-04 | Copy and move with progress, speed, pause and cancel | M2 | done |
| TRN-05 | Conflict choices: keep both, replace, merge, skip, apply to all | M2 | done |
| TRN-06 | Move to trash; permanent delete with confirmation | M2 | done |
| TRN-07 | Undo and redo | M2 | done |
| TRN-08 | Drag and drop inside the app and with other apps | M2 | done |
| TRN-09 | Duplicate; create symbolic link | M2 | done |
| TRN-10 | Bulk rename with live preview | M9 | planned |
| TRN-11 | Act on protected files with elevated rights | M9 | planned |

## Properties (`properties`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PRP-01 | Name, kind, size, dates, location, link target | M6 | done |
| PRP-02 | View and edit Unix permissions (switches and octal) | M6 | done |
| PRP-03 | Change owner and group where allowed | M6 | done |
| PRP-04 | Apply permissions to folder contents, with separate file and folder rules | M6 | done |
| PRP-05 | Properties for many selected items, showing mixed values | M6 | done |
| PRP-06 | Checksums (BLAKE3, SHA-256, MD5) and compare | M6 | done |
| PRP-07 | Choose the default app for a type | M6 | done |
| PRP-08 | View Windows ACLs; edit read-only and hidden | M10 | planned |
| PRP-09 | Extended attributes and POSIX ACLs | later | later |
| PRP-10 | Details from the content of pictures, music, films, PDFs and texts | M6 | done |

## Preview and viewers (`preview`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PRV-01 | Sidebar inside a folder tab with preview and properties of what is chosen; switched, resized, only for looking | M7 | done |
| PRV-02 | Quick preview in a dialog on Space | M7 | done |
| PRV-03 | Images, including SVG and animated GIF: zoom, pan, rotate view | M7 | building |
| PRV-04 | Text and code with syntax highlighting, changed right in the sidebar and the quick preview | M7 | done |
| PRV-05 | Markdown (GFM) as a page, with a button to its source. Pictures for dark and light themes (`<picture>`) follow the theme. Images from the web only after a click, for each file, until Onyx ends | M7 | done |
| PRV-06 | PDF: pages, zoom, small pages, outline, find, choose and copy text, links, password | M7 | done |
| PRV-07 | Audio playback with cover art and tags | M7 | done |
| PRV-08 | Video playback | M7 | done |
| PRV-09 | Thumbnails for images, PDF and video, cached | M7 | building |
| PRV-10 | Folder summaries, hex view for unknown files (M7); archive summaries (M8) | M7 | done |
| PRV-11 | CSV and similar texts as a table: sort, find, copy, widths, also edited as text | M7 | done |
| PRV-12 | Office documents, read-only: spreadsheets (xlsx, xls, xlsb, ods) as the same table with all sheets, texts (docx, odt) as one long page, with search. As pages, and doc and rtf, through LibreOffice | M7 | done |
| PRV-13 | Open supported files in a tab, with everything their viewer can do. Onyx is the default app for them, changed per type in "Open with" or the properties | M7 | building |
| PRV-14 | Present PDFs and slides: full screen, laser, black screen, grid, drawing on slides, speaker view (see TLK-01). PDFs, slides and other documents | M7 | done |
| PRV-15 | Slides (pptx, ppt, odp) with their notes, through LibreOffice | M7 | done |
| PRV-16 | APKs, AppImages and Windows programs show their own icon | M8 | done |

## Guests in a talk (`guests`)

Planned in [M11](../plans/m11-guests.md). The first one is part of `preview`.

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| TLK-01 | Speaker view in the tab, presenting only from tabs | M11 | done |
| TLK-02 | Remote control with code, link and QR code | M11 | done |
| TLK-03 | Asking to join, admitting, refusing and removing | M11 | done |
| TLK-04 | Speaker view in a browser, on computers and phones | M11 | done |
| TLK-05 | Handing control to one guest or to nobody, with a list that all see | M11 | done |
| TLK-06 | Quality of the connection in the status bar | M11 | done |
| TLK-07 | Joining from Onyx with the code | M11 | done |
| TLK-08 | Buttons of the host that send a signal | M11 | done |
| TLK-09 | Laser and drawing by the guest | M11 | done |
| TLK-10 | Chat, the same as SHR-08 | M12 | later |

## A PDF for many hands

Planned in [M12](../plans/m12-shared-pdf.md), after M11. The first two are useful alone.

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| SHR-01 | Draw, write and highlight on a PDF | M12 | planned |
| SHR-02 | Save that as a new PDF, with annotations that other programs know | M12 | planned |
| SHR-03 | Share a PDF with code, link and door | M12 | planned |
| SHR-04 | Draw together, with marks that know who drew them | M12 | planned |
| SHR-05 | Allow drawing for each guest | M12 | planned |
| SHR-06 | See who is on which page, and follow somebody | M12 | planned |
| SHR-07 | Comments on a place, with answers | M12 | planned |
| SHR-08 | Chat | M12 | planned |
| SHR-09 | Send guests the file, and keep the marks on it in step | M12 | planned |

## Player (`player`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PLY-01 | Play, pause and jump, with sound and picture together | M7 | done |
| PLY-02 | Keys, clicks and signs as on YouTube | M7 | done |
| PLY-03 | Bar with chapters and small pictures | M7 | done |
| PLY-04 | Speed from 0.25 to 2 with the right pitch | M7 | done |
| PLY-05 | Subtitles from the film or a file beside it; several sound tracks | M7 | done |
| PLY-06 | Theatre, full screen, small player in the corner of the window | M7 | done |
| PLY-07 | Next film or song of the folder, repeat | M7 | done |
| PLY-08 | Go on where a film was left | M7 | done |
| PLY-09 | Even volume, HDR on ordinary screens, single pictures | M7 | done |
| PLY-10 | Stats for nerds | M7 | done |
| PLY-11 | The desktop shows what plays, and its media controls and media keys work | M7, M10 | done on Linux |

## Editor (`editor`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| EDT-01 | Edit text files in a tab: save, find, replace, go to line | M3 | done |
| EDT-02 | Keep encoding and line endings; atomic save | M3 | done |
| EDT-03 | Warn when the file changed on disk or has unsaved edits | M3 | done |
| EDT-04 | Syntax highlighting and line numbers | M3 | done |
| EDT-05 | Enter or a double click opens text files here, unless another app is the usual one for them | M3 | done |
| EDT-06 | A toolbar with the way to the file, saving, searching, and a menu for the rest | M3 | done |
| EDT-07 | Follow a file that Onyx moves or renames while it is open | M3 | done |

## Terminal (`terminal`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| TRM-01 | A shell in a tab, started in the current folder | M3 | done |
| TRM-02 | Colours of the theme, scrollback, select, copy and paste | M3 | done |
| TRM-03 | Ask before closing a tab in which a program still runs (not on Windows, where Onyx cannot tell) | M3 | done |
| TRM-04 | Reopen terminal tabs in their folder at the next start | M3 | done |

## Git (`git`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| GIT-01 | Branch and changed files marked in listings | M4 | done |
| GIT-02 | History of a repository, a folder or a file, with search | M4 | done |
| GIT-03 | A commit: message, author, changed files | M4 | done |
| GIT-04 | Diff of a file: not staged, staged, or in a commit; one column or side by side | M4 | done |
| GIT-05 | Stage and unstage files, hunks and lines | M4 | done |
| GIT-06 | Commit and amend, with hooks and signing as set up by the user | M4 | done |
| GIT-07 | Fetch, pull and push, with progress and cancel | M4 | done |
| GIT-08 | History as a graph of branches and merges | M4 | done |
| GIT-09 | In Onyx, all files of a diff below each other in one tab | M4 | done |
| GIT-10 | In Geode, Changes with the commit box and History in the sidebar | M4 | done |
| GIT-11 | In Geode, a commit in a tab of its own: list of files, and the diff of the chosen one beside it | M4 | done |
| GIT-12 | Make, switch, rename and delete branches | M4 | done |
| GIT-13 | Stash changes and get them back | M4 | done |
| GIT-14 | Discard changes to a file, which go to the trash first | M4 | done |
| GIT-15 | Insight: overview, contributors, languages and activity of a repository, in a tab | M4 | done |
| GIT-16 | Profiles and pictures of authors and committers from GitHub or GitLab | M4 | done |

## Browser (`web`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| WEB-01 | HTML files as pages, with a button from the text to the page and back, both ways in the menu of files, and the choice of what comes first | M13 | done |
| WEB-02 | Websites in tabs: address or search, back, forward, load again, stop, zoom, find | M13 | done |
| WEB-03 | A button in the sidebar and a key for a new browser tab | M13 | done |
| WEB-04 | Choice of the engine: WebKit of the system, an installed Chromium browser, a downloaded one, or the default browser | M13 | done |
| WEB-05 | Pages of this computer get only what is in their folder, and no hidden files | M13 | done |
| WEB-06 | Downloads go to the downloads folder and never replace a file | M13 | done |
| WEB-07 | Logins stay or are forgotten, and everything that websites stored can be deleted | M13 | done |
| WEB-08 | A page is loaded again when it, its styles or scripts are saved in Onyx | M13 | done |

## Disk usage (`usage`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| USG-01 | A button in the sidebar and a key for a page with the home folder and all mounted drives, and how full they are | M6 | done |
| USG-02 | Analyse one of them, with the progress and a way to stop. Files with several names count once, other drives are left out, and what could not be read is said | M6 | done |
| USG-03 | The result as a tree, the largest first, with shares, sizes, counts and dates. A click goes into a folder, with an arrow and the path to go back; the arrow in front opens it in place | M6 | done |
| USG-04 | The same as rings or as a treemap; a click goes into a folder | M6 | done |
| USG-05 | Open a folder from there, or show a file in its folder | M6 | done |

## Remote servers (`remote`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| REM-01 | Saved connections in the sidebar; passwords in the keyring of the system | M5 | planned |
| REM-02 | SFTP, with keys, the SSH agent or a password | M5 | planned |
| REM-03 | S3 and services compatible with it | M5 | planned |
| REM-04 | FTP, with and without TLS | M5 | planned |
| REM-05 | Copy between local folders and servers, with progress and questions | M5 | planned |
| REM-06 | Create, rename and delete on servers, asking first where there is no trash | M5 | planned |

## Archive (`archive`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| ARC-01 | Extract zip, tar (gz, xz, zst, bz2) and 7z | M8 | done |
| ARC-02 | Create zip, tar.zst, tar.gz and 7z | M8 | done |
| ARC-03 | Browse inside an archive like a folder | M8 | done |
| ARC-04 | Password-protected zip and 7z | M8 | done |
| ARC-05 | Extract RAR | M8 | done |

## Search (`search`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| SRC-01 | Recursive search by name, results streaming in | M9 | planned |
| SRC-02 | Filters: kind, size, date, hidden | M9 | planned |
| SRC-03 | Search file contents | M9 | planned |
| SRC-04 | Saved searches in the sidebar | later | later |

## App-wide (`appearance`, `settings`, `palette`, `app`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| APP-01 | Light and dark themes that follow the system | M1 | done |
| APP-02 | Settings dialog with search, reset, export and import, and readable config files | M9 | done |
| APP-03 | Command palette | M9 | planned |
| APP-04 | Custom key bindings, with a warning when a key is taken | M9 | done |
| APP-05 | Custom themes, written by the user | M9 | planned |
| APP-06 | Open with the default app; choose another app (Linux) | M1 | done |
| APP-07 | Open a terminal here, in a tab or in the terminal app of the user | M2 | done |
| APP-08 | Screen-reader labels and full keyboard use | every | planned |
| APP-09 | Act as the default file manager on Linux: folders, "Show in folder" of other programs, `onyx://` links, one window for all | M10 | done |
| APP-10 | Translations | M10 | planned |
| APP-11 | Installers and packages for each platform | M10 | planned |
| APP-12 | Use the colours of the system or of any installed GTK, KDE or Qt theme (Linux) | M0 | done |
| APP-13 | Use the icon pack of the system or any installed one (Linux) | M0 | done |
| APP-14 | Built-in themes, and a page to pick theme and icons | M0 | done |
| APP-15 | Accent colour and theme of Windows | M10 | planned |
| APP-16 | Icons per file type from the pack, not only per category (Linux) | M1 | done |
| APP-17 | Use the interface font of the system | M9 | planned |
| APP-18 | List of all keyboard shortcuts, read from the keys in use | M1 | done |
| APP-19 | At the bottom of the sidebar: jobs, what plays, free space, and below them buttons that the user arranges or hides, if wanted for Geode apart | M9 | done |
| APP-20 | Themes with a light and a dark side, an accent colour, and fonts of the user's choice | M9 | done |
| APP-21 | Update from inside the app, also to test versions | M10 | in progress |
| APP-22 | Panes as cards or from edge to edge | M9 | done |
| APP-23 | Choose files for other programs, in a small window of its own (Linux) | M10 | done |

## Ideas, not scheduled

More remote sources (SMB, WebDAV) · tags and colour labels · duplicate finder · folder compare and sync · plugins and custom actions
