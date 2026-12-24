# Feature catalogue

The single source for scope and status. Refer to features by ID in plans, commits and tests.

**Status:** `planned` · `building` · `done` · `later` (wanted, not scheduled)

Milestones are described in the [roadmap](../plans/roadmap.md).

## Browse (`browse`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| BRW-01 | List a folder, streaming entries as they arrive | M1 | done |
| BRW-02 | List view with resizable, sortable columns | M1 | building |
| BRW-03 | Grid view with adjustable icon size | M1 | done |
| BRW-04 | Back, forward, up; history kept per tab | M1 | done |
| BRW-05 | Path bar: breadcrumbs that turn into a text field with completion | M1 | building |
| BRW-06 | Selection by mouse, keyboard and rubber band | M1 | done |
| BRW-07 | Natural sort, folders first, hidden files toggle | M1 | done |
| BRW-08 | Live updates when files change on disk | M1 | done |
| BRW-09 | Type-to-find and quick filter in the current folder | M1 | done |
| BRW-10 | Clear loading, empty, denied and missing-folder states | M1 | done |
| BRW-11 | Miller column view | M6 | planned |
| BRW-12 | Group by kind, date or size; remember view per folder | M6 | planned |
| BRW-13 | Folder size calculation on request | M3 | planned |

## Workbench: tabs, panes, windows (`workbench`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| WRK-01 | Multiple tabs: open, close, reorder, reopen closed | M1 | done |
| WRK-02 | Restore tabs, panes, sidebar and window size on start | M2 | planned |
| WRK-03 | Split view: any number of panes, side by side or stacked; drag tabs between them | M1 | done |
| WRK-04 | Multiple windows; move a tab between windows | M6 | planned |
| WRK-05 | Sidebar that can be resized and closed | M1 | done |

## Places: sidebar and volumes (`places`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PLC-01 | Standard folders (Home, Documents, and so on) from the OS | M1 | done |
| PLC-02 | Pinned folders, reordered by drag | M2 | planned |
| PLC-03 | List volumes with capacity, updating on plug and unplug | M1 | done |
| PLC-04 | Mount, unmount, eject | M3 | planned |
| PLC-05 | Unlock encrypted volumes | M3 | planned |
| PLC-06 | Trash: browse, restore, empty | M2 | planned |
| PLC-07 | Recent files | M6 | planned |

## Transfer: file operations (`transfer`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| TRN-01 | Create folder, create empty file | M2 | planned |
| TRN-02 | Rename in place, with extension left unselected | M2 | planned |
| TRN-03 | Cut, copy, paste, including to and from other apps | M2 | planned |
| TRN-04 | Copy and move with progress, speed, pause and cancel | M2 | planned |
| TRN-05 | Conflict choices: keep both, replace, merge, skip, apply to all | M2 | planned |
| TRN-06 | Move to trash; permanent delete with confirmation | M2 | planned |
| TRN-07 | Undo and redo | M2 | planned |
| TRN-08 | Drag and drop inside the app and with other apps | M2 | planned |
| TRN-09 | Duplicate; create symbolic link | M2 | planned |
| TRN-10 | Bulk rename with live preview | M6 | planned |
| TRN-11 | Act on protected files with elevated rights | M6 | planned |

## Properties (`properties`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PRP-01 | Name, kind, size, dates, location, link target | M3 | planned |
| PRP-02 | View and edit Unix permissions (switches and octal) | M3 | planned |
| PRP-03 | Change owner and group where allowed | M3 | planned |
| PRP-04 | Apply permissions to folder contents, with separate file and folder rules | M3 | planned |
| PRP-05 | Properties for many selected items, showing mixed values | M3 | planned |
| PRP-06 | Checksums (BLAKE3, SHA-256, MD5) and compare | M3 | planned |
| PRP-07 | Choose the default app for a type | M3 | planned |
| PRP-08 | View Windows ACLs; edit read-only and hidden | M7 | planned |
| PRP-09 | Extended attributes and POSIX ACLs | later | later |

## Preview and viewers (`preview`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| PRV-01 | Preview panel that follows the selection | M4 | planned |
| PRV-02 | Quick look overlay on Space | M4 | planned |
| PRV-03 | Images, including SVG and animated GIF: zoom, pan, rotate view | M4 | planned |
| PRV-04 | Text and code with syntax highlighting | M4 | planned |
| PRV-05 | Markdown, rendered | M4 | planned |
| PRV-06 | PDF: pages, zoom, text selection | M4 | planned |
| PRV-07 | Audio playback with cover art and tags | M4 | planned |
| PRV-08 | Video playback | M4 | planned |
| PRV-09 | Thumbnails for images, PDF and video, cached | M4 | planned |
| PRV-10 | Folder and archive summaries; hex view for unknown files | M4 | planned |
| PRV-11 | CSV as a table | M6 | planned |
| PRV-12 | Office documents (docx, xlsx, odt), read-only | later | later |

## Editor (`editor`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| EDT-01 | Edit text files in a tab: save, find, replace, go to line | M5 | planned |
| EDT-02 | Keep encoding and line endings; atomic save | M5 | planned |
| EDT-03 | Warn when the file changed on disk or has unsaved edits | M5 | planned |

## Archive (`archive`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| ARC-01 | Extract zip, tar (gz, xz, zst, bz2) and 7z | M5 | planned |
| ARC-02 | Create zip, tar.zst, tar.gz and 7z | M5 | planned |
| ARC-03 | Browse inside an archive like a folder | M5 | planned |
| ARC-04 | Password-protected zip and 7z | M5 | planned |
| ARC-05 | Extract RAR, if licensing allows | later | later |

## Search (`search`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| SRC-01 | Recursive search by name, results streaming in | M6 | planned |
| SRC-02 | Filters: kind, size, date, hidden | M6 | planned |
| SRC-03 | Search file contents | M6 | planned |
| SRC-04 | Saved searches in the sidebar | later | later |

## App-wide (`appearance`, `settings`, `palette`, `app`)

| ID | Feature | Milestone | Status |
| --- | --- | --- | --- |
| APP-01 | Light and dark themes that follow the system | M1 | done |
| APP-02 | Settings dialog with search, and readable config files | M6 | building |
| APP-03 | Command palette | M6 | planned |
| APP-04 | Custom key bindings | M6 | planned |
| APP-05 | Custom themes, written by the user | M6 | planned |
| APP-06 | Open with the default app; choose another app | M1 | building |
| APP-07 | Open a terminal here | M2 | planned |
| APP-08 | Screen-reader labels and full keyboard use | every | planned |
| APP-09 | Act as the default file manager on Linux | M7 | planned |
| APP-10 | Translations | M7 | planned |
| APP-11 | Installers and packages for each platform | M7 | planned |
| APP-12 | Use the colours of the system or of any installed GTK, KDE or Qt theme (Linux) | M0 | done |
| APP-13 | Use the icon pack of the system or any installed one (Linux) | M0 | done |
| APP-14 | Built-in themes, and a page to pick theme and icons | M0 | done |
| APP-15 | Accent colour and theme of Windows and macOS | M7 | planned |
| APP-16 | Icons per file type from the pack, not only per category | M1 | planned |
| APP-17 | Use the interface font of the system | M6 | planned |
| APP-18 | List of all keyboard shortcuts, read from the keys in use | M1 | done |

## Ideas, not scheduled

Remote sources (SFTP, SMB, WebDAV) · tags and colour labels · git status in listings · duplicate finder · disk usage map · folder compare and sync · plugins and custom actions · file picker portal backend for Linux
