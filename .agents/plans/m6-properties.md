# M6: Properties and volumes

**Goal:** see everything about a file, change who may do what with it, and use a drive from plugging it in to unplugging it.
**Features:** PRP-01 to PRP-07, PRP-10, BRW-13, PLC-04, PLC-05

The user put it before [M5](roadmap.md#m5-remote) on 2026-12-26. Nothing here needs remote servers.

## Exit criteria

- [x] Alt+Enter shows kind, size, dates, place and link target of a file, a folder, or many items at once
- [x] Permissions of files and folders are changed, singly and in bulk, and Ctrl+Z puts every one back
- [x] A folder with everything in it can be made readable for others without any folder becoming unusable
- [x] Where items differ, the dialog says so, and leaves the difference alone unless it is changed
- [x] The checksum of a download is compared with the one from its page
- [x] Another app becomes the usual one for a type, and the rest of `mimeapps.list` stays as it was
- [ ] A USB drive is mounted and ejected, and an encrypted one is unlocked: built, and tried only with a pretended UDisks2, see [still open](#still-open)

## Tasks

In order. Each one ends with the project building and tests passing.

### 1. Shared words

- `onyx-core` gets what several slices speak of: `Permissions` with an octal parser, `PermissionsEdit`, which bits to set, to clear and to leave, and `AccessEdit`, with rules of their own for files and for folders.
- **Done when:** property tests show that an edit never touches a bit it does not name.

### 2. Changing permissions safely

- One primitive in `onyx-fs`. It goes from folder to folder through what it has opened, as deleting does, never follows a link, and stays on the volume.
- A folder that is about to be closed is changed after what is in it, and one that is about to be opened before that.
- What the system accepted is read back, because some drives ignore the call.
- **Done when:** the lines of the [data safety list](../architecture/data-safety.md#tests-required-for-any-new-write-path) that apply pass for it.

### 3. As a job, with undo

- A request of the `transfer` slice. Progress, pause, stop, the list of what failed, and undo are there already, and this change needs all of them.
- Undo changes only what still has the permissions that the job gave it.

### 4. The slice `properties`

- Logic: reads the facts on a thread of its own, puts those of many items together, adds up folders, computes checksums, and holds an edit until it is applied.
- "Mixed" is a state of its own, not an empty field.
- Interface: a card with tabs on top: General, Permissions, Checksums, Details. Cancel and OK are on every page, as the user asked with a picture on 2026-12-27.

### 5. The usual app for a type

- The choice of an app gets a second use: from the properties, it changes the usual one.
- `mimeapps.list` belongs to the whole desktop. Only the lines about this type change, through `rewrite`, which refuses if another program was faster.

### 6. Drives

- UDisks2 lists what is not mounted, and mounts, unlocks, unmounts and ejects. See [0012](../decisions/0012-udisks2.md).
- The sidebar shows such drives below the others. A click mounts and opens one.

### 7. Together

- Pictures in both themes, and the running app.

## Decisions on the way

- **Changes wait for a button.** Settings act at once, but a click that changes ten thousand files should not. OK applies them and closes, and warnings are seen on every page.
- **Details come from the content** (PRP-10): `imagesize` and `nom-exif` for pictures and films, `lofty` for music, `lopdf` for PDFs. They read files from anywhere, so each runs on a thread that may fail alone, and only once the page is opened.
- **What is inside a folder is left alone** unless the user switches that on. Then files and folders have separate rules, which begin with "leave as it is".
- **Links have no permissions** of their own on Linux. They are shown and left out.
- **Folder sizes** count what is on the same drive, and a file with several names once. The dialog says what could not be read.
- **Passphrases** are handed to UDisks2 and kept nowhere. Rights are the business of polkit, which asks in a window of the system.

## Risks

| Risk | Plan |
| --- | --- |
| A recursive change makes folders unusable | Separate rules, a warning before it is applied, and undo |
| A link is put in the place of a file while we walk | Everything goes through opened folders, and files are opened without following links |
| UDisks2 is missing or hangs | Drives are then listed as before. Listing has a time limit, and runs beside the UI |
| Ejecting while something is written | UDisks2 refuses while a file is open. The message says so, and nothing is forced |

## Not included

- Access lists and extended attributes (PRP-09), and the rights of Windows (PRP-08, [M10](roadmap.md#m10-release)).
- Mounting on Windows and macOS. Both mount by themselves, and ejecting is left to M10.
- Changing files of others as an administrator (TRN-11, [M9](roadmap.md#m9-find-and-customise)).
- Formatting and partitioning. Not planned.

## Still open

- **A real USB stick and a real encrypted drive.** Making a drive out of a file needs the password of an administrator, so the running app was tried with a program that pretends to be UDisks2 on a bus of its own, and mounts for real in a namespace. Listing was tried with the real UDisks2.
- The words of UDisks2 for a wrong passphrase. It has no error of its own for that, so `drives/udisks.rs` looks for known words. If they are others, the message of the system is shown instead of ours.
- Changing the owner as an administrator was tested only for being refused, and for what a user may do.
