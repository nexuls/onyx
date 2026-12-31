# Data safety

Read this before touching any code that creates, changes, moves or removes files. These rules outrank every other goal.

## Rules

1. **Never overwrite silently.** A name collision becomes a question to the user, or an explicit policy they chose earlier.
2. **Delete means trash.** Permanent deletion is a separate command that needs `ConfirmedDelete`, or `ConfirmedErase` for what is in the trash. Putting something back never replaces what has its name now. If a volume has no trash, ask; do not fall back to permanent deletion.
3. **No half-written files under the final name.** Write to a temporary sibling, then rename into place.
4. **Let the OS decide, not a prior check.** Use exclusive operations. "Check that it is absent, then write" is a race.
5. **A move across volumes is copy, verify, then remove the source,** file by file. A file is removed only after its copy is complete and only if it did not change meanwhile. Size and time show a change, except for two writes in one tick of the clock, so a file that was younger than ten seconds when its copy began is compared with the copy before it goes. Whatever fails stays at its source.
6. **Never follow symlinks when deleting or changing permissions recursively.** Remove the link, not its target.
7. **Cancel is safe at any point.** Remove the temporary file in progress, keep completed files, and report both.
8. **Nothing is hidden.** Skipped or failed items appear in the job summary by name.

## Primitives

All destructive work goes through these `onyx-fs` functions. Slices do not call `std::fs` write functions; clippy's `disallowed-methods` enforces that. Onyx itself is replaced only by `own_program.rs`: the new program is written beside the old one, then renamed over it, so there is always a whole one.

| Primitive | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Rename, fail if the target exists | `renameat2` + `RENAME_NOREPLACE` | `renamex_np` + `RENAME_EXCL` | `MoveFileExW` without replace |
| Create, fail if it exists | `O_CREAT` + `O_EXCL` | same | `CREATE_NEW` |
| Fast copy | reflink, then `copy_file_range`, then a loop | `clonefile` | `CopyFileExW` |
| New content for a file | temporary sibling, sync, then `renameat2` + `RENAME_EXCHANGE` | sibling, sync, then write into the file | same as macOS |

Some file systems do not support the exclusive rename flag. The fallback must keep rule 1: for files, hard-link then unlink where possible; otherwise tell the user that the volume cannot guarantee it. Test this on FAT and network mounts.

## Copying

- Refuse to copy or move a folder into itself or its descendants. Compare file identity (device and inode, or the Windows file ID), not only path text, because of bind mounts and links.
- Copying a file onto itself is a no-op or a duplicate, never a truncation.
- Keep modification time, permissions and extended attributes where the target supports them. Report what could not be kept.
- Copy symlinks as symlinks by default.
- Check free space first as a courtesy. Still handle "disk full" at any write.
- Names differing only by case collide on some volumes. Treat the OS's answer as final.

## Dropped files

- Within a volume they move, to another one they are copied. Ctrl asks for a copy and Shift for a move (Option and Command on macOS).
- If the volumes cannot be looked at, they are copied, because that leaves the originals alone.
- Files from other apps are always copied. The other app was promised a copy.

## Replace

When the user chooses "replace", the old item goes to the trash first and the new one is then renamed in without overwriting. A crash between those steps leaves the old file in the trash and the new one under its temporary name, so nothing is lost. If the volume has no trash, nothing is replaced and the job reports it.

"Merge" applies to folders only and asks again for each colliding file, unless the user picked "apply to all".

## Saving a text

`rewrite` in `onyx-fs` is the only way in which a file of the user gets new content.

- It needs a `Seen`, which only reading the file gives. If the content on the disk is another one now, nothing is written and the user decides. The content itself is compared: two writes within one tick of the clock leave the same time, and a tick takes up to 16 ms on Windows and 2 s on FAT.
- The new content is complete and synced under a hidden name before the old file is touched.
- On Linux both files are then exchanged in one step. If the old one changed in the last moment, they are exchanged back.
- Where an exchange would lose something, the content is written into the file: with several hard links, with another owner, in a folder that cannot be changed, and on Windows and macOS because of access rules and tags. If that stops half way, the hidden file stays and the message names it.
- A file that is write-protected is refused, although replacing it would work.

## Discarding changes

A changed file goes to the trash, and git writes the original in its place. Both are one job, so one undo takes both back.

- The transfer slice owns the trash and the journal, the git slice writes the originals, and the app connects them.
- Programs of the repository are asked about before anything moves.
- Git writes into a `Staging` folder of `onyx-fs`, inside of `.git`. On a full drive it leaves half a file and only then fails, so files get their names once it is done with all of them. If it fails, no original appears and the changes come back from the trash.
- Without a trash nothing is discarded until the user agrees to lose it. A folder where a file was is left alone.

## Things that are made

What comes out of an archive, or a new archive, goes through `Request::Make` of the transfer slice. It does not know what is made.

- The maker writes only into a `Staging` folder of `onyx-fs`: hidden, beside the target, and closed to other users.
- When it is done, everything there is renamed into place, with the usual questions about taken names. If it fails, is stopped or breaks down, the folder goes and nothing had a name.
- `Site` has a second folder for unfinished work, which goes in any case. Archives are unpacked there first, since a password can turn out wrong late.
- For undo these things are new, so they go to the trash. They are never put back into the hidden folder.
- Only a crash of Onyx itself, or a target that is renamed meanwhile, can leave the hidden folder. Its name begins with `.onyx-`.

### What comes out of an archive

It can come from anybody, so `unpack.rs` in the archive slice believes nothing of it.

- **Names** become an `ArchivePath` or are left out. It cannot lead up, to the root or to another drive.
- **Links are made at the very end,** and only those that stay within the archive. So nothing is ever written through one.
- Files are written with `NewFile`, which never replaces anything and takes away what is not finished. Of a name that comes twice, the first stays.
- **Size:** above 10 GB and 200 times the archive the user is asked once. 1 GB, or a twentieth of a small drive, always stays free.
- What was left out is named in the report. Bits that run a program as somebody else are dropped, and on Windows files get the mark of the web from their archive.

**A part of an archive** goes the same way, described by a `Choice`:

- A link is made only if what it leads to was chosen too. Otherwise it could lead to a file of the user beside it.
- A file that is only looked at becomes a copy in a temporary folder that nobody else can open. It is write-protected, since changes would not reach the archive, and `Copies` takes it away with the tab. What a crash leaves goes after a week. Such a tab never comes back at the next start.

### What goes into an archive

The user may delete the originals afterwards, so a gap must never be silent.

- A file that cannot be read, that became shorter or that changed while it was read is named in the report. It does not cost the others.
- Links stay links. The folder in which the archive is made is left out, so an archive never contains itself.
- Names that are no text are kept in tar. Zip and 7z cannot hold them, so the report names those that were changed.

## Branches and stash

- Git refuses to switch if a changed file would be overwritten. We never force it.
- Git takes ignored files for worthless and replaces them without a word. Switching is told not to (`--no-overwrite-ignore`). For pulling, merging, aborting, and putting changes aside or getting them back that setting is missing or not enough, so `action/in_the_way.rs` looks first and stops with the name of the file. It also stops if a folder or another repository stands where git would write or delete. Which files git would write is asked of git itself (`git merge-tree`, in `action/foretold.rs`), since it also puts files into folders that were renamed, or under names such as `a~HEAD`. Only an [old git](../plans/m4-git.md#still-open) cannot tell.
- Commits that no branch, tag or server has are listed before a branch is deleted. Leaving such commits by switching is refused.
- Changes that were put aside stay there when they are brought back. Dropping them needs a `ConfirmedDrop`.
- Nothing is forced on a server. Every push names its branch and its place, so settings cannot force it. Before a branch goes to a server for the first time, the user sees where.
- Pulling merges only after a yes. Aborting a merge needs `ConfirmedAbort`, and first takes out of the index what the merge has no part in, because git would delete that.
- Before git changes files, the app asks about unsaved text in editors below that folder. `RepositoryModel::act` does not start such an action, so no button can forget it. If a text cannot be saved, git does not run.

## Permissions

`change_access` in `onyx-fs` is the only way in which permissions and owners change.

- It goes from folder to folder through what it has opened, never follows a link, and stays on the volume.
- Files and folders have separate rules, so that a folder never loses the right to be entered by accident. A folder that is about to be closed is changed after its content, and one that is about to be opened before it.
- The result is read back, because some drives accept the call and ignore it. That is reported as a failure.
- The job writes down what each item had. Undo gives it back only where the item still has what the job gave it.
- Changing the owner clears the bits that let a program run as somebody else.

## Files of the desktop

`mimeapps.list` belongs to all programs. Onyx reads it, changes the lines about one type, and writes it with `rewrite`, which refuses if another program was faster. Everything else in it stays as it was, to the byte.

## Drives

- Nothing is ever unmounted by force. If a file is open, the drive stays, and the message says so.
- A device goes with all its volumes: they are unmounted, encrypted parts are locked, and only then it is switched off. UDisks2 answers when everything is written.

## Undo

- Each finished job records its inverse in a journal: what moved from where to where.
- Undo compares the disk with what the job left. A file that changed since stays as it is now and is reported by name; the others are taken back. This is safe because no step ever replaces anything.
- Undo writes a journal too, and undoing that is redo. What a cancelled undo did not reach can still be undone.
- Undoing a copy moves the copies to the trash. Undo never deletes permanently.
- Undoing a link moves the link to the trash, never what it leads to.
- Permanent deletion has no undo, and its dialog says so.

## Tests required for any new write path

M2 has a test for each line. They are in `foundation/fs/src/change/`, `foundation/fs/tests/volume.rs` and `slices/transfer/logic/src/engine/tests/`. Those for ignored files are named `what_git_does_not_know_is_never_replaced`, in `slices/git/logic/src/action/tests/`. Those for permissions are in `foundation/fs/src/change/access/tests.rs` and `slices/transfer/logic/src/engine/tests/access.rs`. Those for things that are made are in `make.rs` and `make_apart.rs` there, which also has two for a small volume, with their command. Those for discarding are in `discard.rs` there and in `slices/git/logic/src/action/tests/restoring.rs`. Repeat the list for every new write path.

- [ ] Target already exists, as a file and as a folder
- [ ] Source disappears midway
- [ ] Permission denied on the source, on the target, and on one item among many
- [ ] Cancelled midway: no temporary files left, source intact
- [ ] Symlink to a file, to a folder, broken, and in a loop
- [ ] Name that is not UTF-8 (Linux), and one that is 255 bytes long
- [ ] Source and target on different volumes
- [ ] Disk full, on a real volume of 1 MB

The tests on a small volume are ignored by default, because they need a mount. The command, which needs no root, is at the top of `volume.rs`. Run them after changing `onyx-fs`; CI does not. Run them on FAT too when you can.

Tests work only inside `tempfile::TempDir`. A test must never use the real home folder or trash.
