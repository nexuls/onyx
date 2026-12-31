# M8: Archives

**Goal:** unpack, look into and make archives without another program, and without an archive from anywhere being able to do harm.
**Features:** ARC-01 to ARC-05, the archive half of PRV-10, and PRV-16

**Status:** built, see [0027](../decisions/0027-archives.md) for how and why. What nobody has tried is [below](#still-open). The user has [decided](#decided-by-the-user) what was open.

## Exit criteria

- [x] "Extract here" unpacks zip, 7z, and tar with gz, xz, zst or bz2. Many loose files get a folder of their own
- [x] Names that are taken lead to the usual question, and Ctrl+Z takes everything back
- [x] Stopping, a full drive or a crash leaves nothing under a final name
- [x] An archive made to write outside of its folder, or to fill the drive, does neither, and what was left out is named
- [x] A damaged archive gives what is whole, and names what is not
- [x] "Compress…" makes zip, tar.zst, tar.gz and 7z that `unzip`, `tar` and `7z` read
- [x] An archive with a password is unpacked and made
- [x] An archive opens in a tab. One file in it is looked at or taken out without unpacking the rest
- [x] An APK, an AppImage and a Windows program show their own icon in the list, the grid and the sidebar
- [x] RARs are read, whatever version made them
- [x] A helper that breaks down costs its job, and nothing else

## How it looks

| Where | What |
| --- | --- |
| Menu of one or more archives | **Extract here**, **Extract to a new folder** |
| Menu of any files and folders | **Compress…** |
| Enter or two clicks on an archive | A tab with what is in it, and a button to extract |
| Sidebar and quick preview | The same list, with the number of files, both sizes and whether there is a password |

- **APK, JAR and the like** are zips, but Enter opens them with their usual app. "Look inside" in the menu shows what is in them.
- **Extract here** looks first. With one item at the top of the archive, that item appears. With several, they get a folder named after the archive. The archive itself always stays.
- **Compress…** is a card with name, format, strength (fast, normal, small) and password. Zip is chosen at first, since every system opens it.
- Progress, pause, stop, questions and undo are those of every other job.

## How it is built

```text
archive file ──opened by the app──▶ helper, locked in ──pipe──▶ job in the app ──▶ hidden folder ──▶ final names
                                    unpacks, has no files        checks every name    beside the target    never replaces
```

- **The helper only decodes.** It is the locked process of [0013](../decisions/0013-decoding-process.md), and gets one opened file. It sends entries and their bytes through a pipe, and cannot write a file. `confined` gives one whole answer today, so it needs a second way that streams.
- **The app writes.** It parses each name and writes through `onyx-fs`. The ready-made `extract` and `unpack` functions of the libraries are never called: most of their security reports are about exactly those, for `zip`, `tar` and `sevenz-rust2` alike.
- **`transfer` gives the names.** Unpacked files are finished in a `Staging` folder beside the target. The engine then renames them into place with its questions, journal and undo. Making an archive goes the same way, with one file. As with discarding in git, `transfer` gets a function and does not know about archives.
- **Undo needs a new `Way`.** A plain rename would be noted as moved, and undo would put files back into a hidden folder that is gone. They are noted as created, so undo moves them to the trash.
- **Slice `archive`:** logic reads, writes and judges names; the interface has the tab, the card and the password. The app connects both with `transfer`.

### Libraries

| Format | Crate | License | Note |
| --- | --- | --- | --- |
| zip | `zip` 9.10.1 | MIT | in use; needs more features for AES and newer methods |
| tar | `tar` 0.4.47 | MIT or Apache | at least 0.4.46, for its fixes |
| 7z, xz | `sevenz-rust2` 0.30.0, `lzma-rust2` | Apache | has a limit for memory |
| zst | `zstd` 0.14.6 | BSD | C code, inside the helper when reading |
| gz | `flate2` | MIT or Apache | in use |
| bz2 | `bzip2` 0.6.1 | MIT or Apache | brings `libbz2-rs-sys` under the license of bzip2: permissive, but new in `deny.toml` |

Versions and advisories were looked up on 2026-12-30.

### What an archive may not do

| Trick | Answer |
| --- | --- |
| `../`, absolute paths, drive letters | The entry is left out and named |
| A link, then a file through it | Links are made last, after all files. None is followed while writing |
| A link that leads out of the archive | Left out and named. Links within it are kept |
| Hard links in tar | Only to a file of the same archive that is already there |
| Devices, pipes, sockets | Left out and named |
| Programs that run as their owner | Those bits and the owner are dropped. Dates and other permissions stay |
| The same name twice, or `A` and `a` on Windows | The first stays, the others are named |
| Names that Windows cannot have (`CON`, `a:b`) | Left out there and named |
| More bytes than an entry promised | The job ends |
| A bomb | Asks once above 10 GB and 200 times the size of the archive. Always stops while 1 GB is still free on the drive, or a twentieth of a small one |
| Millions of entries, huge dictionaries | Limits for entries, for the length of names, and for the memory of the helper |

On Windows, files from an archive that came from the web get the same mark (`Zone.Identifier`), or unpacking would switch off the warning of the system.

## Tasks

In order. Each one ends with the project building and tests passing.

### 1. Prototypes, thrown away afterwards

Done on 2026-12-30, with archives of up to 1 GB.

- **The pipe costs nothing that matters** once files are written. The numbers are in [0027](../decisions/0027-archives.md).
- **Old names in zips:** guessing from all names together was right for Japanese, Chinese, Russian and German of Windows. It was wrong for a single short Japanese name, and for German of DOS. So the tab lets the user choose the encoding.
- **Icons:** the one of an AppImage was found and read in 0.2 ms. For an APK, see [task 8](#8-icons-of-apps-prv-16).

### 2. Reading

Done on 2026-12-30. The reading of passwords from task 5 came along.

- A streaming answer in `onyx-platform::confined`, on Linux and in the portable form. A password goes through a pipe, never through the environment.
- Logic of `archive`: `ArchivePath`, `Entry`, and the format, told by content and not by name.
- **Done when:** all formats give the same list for the same tree, and property tests find no name that leads out.

### 3. A safe way in

Done on 2026-12-31.

- `Request::Make` of `transfer`: a maker gets a `Site`, which is a hidden folder beside the target. Afterwards everything at its top is renamed into place, or into folders that are there.
- **If a maker fails, is stopped or breaks down, nothing of it is kept.** With several archives, each has a maker of its own, and the others go on.
- **Folders must let their owner write,** or the system does not move them. So task 4 has to keep that permission, whatever the archive says.
- The new `Way` is `HandOver`: a rename that undo takes for something new.
- **Done when:** the [data safety list](../architecture/data-safety.md#tests-required-for-any-new-write-path) passes for it, also on a volume of 1 MB.

### 4. Extracting (ARC-01)

Done on 2026-12-31, together with task 5.

- Both commands in Onyx and Geode, several archives at once, and the report of what was left out.
- **Done when:** every row of the table above has an archive made for it, and a test.

### 5. Passwords for reading (ARC-04)

- Zip (AES and the old kind) and 7z, also when even the names are locked. A wrong password asks again. It is kept nowhere.

### 6. Compressing (ARC-02, ARC-04)

Done on 2026-12-31.

- The card and four formats. Links stay links. Files that changed while they were read are named, and the new archive never contains itself.
- With a password: AES-256. The card says that a zip still shows its names, and 7z hides them.
- **Done when:** `unzip`, `tar` and `7z` unpack the result to the same tree.

### 7. Looking inside (ARC-03, PRV-10)

Done on 2026-12-31.

- A tab that reads only: folders, path, sorting, finding, and the same list in the sidebar and quick preview. The list fills while a large tar is still being read.
- Extract what is chosen, by button, menu, or copying and pasting into a folder.
- A file opens as a write-protected copy that is gone when the tab closes.

### 8. Icons of apps (PRV-16)

Done on 2026-12-31.

It needs nothing of the tasks before it, so it can be done at any time. It belongs to `preview`: the icon is the small picture of the file, made by the same helper and kept in the same cache.

| File | Where its icon is |
| --- | --- |
| `.AppImage` | `.DirIcon` in the squashfs behind the program, often a link to another file. Read with `backhand` (MIT or Apache) |
| `.apk` | The manifest names it, and `resources.arsc` says which files those are. Their names are often scrambled, so guessing by name does not work |
| `.xapk`, `.apks`, `.apkm` | A picture beside the APKs, else the icon of the main one |
| `.exe` | Its resources, the largest one |

- The table of an APK gets a small reader of our own. `apk-info` was looked at: it reads the whole file into memory, and does not choose among sizes.
- Newer APKs may have their icon only as layers of pictures, colours and drawings. They become one SVG for `resvg`. A ready picture is taken instead if it has 144 pixels or more.
- Large files get their icon too, since only a few pieces are read. The limit for other small pictures does not count here.
- A file without an icon keeps the one of its type. Nothing is ever started to find one.
- **Done when:** each kind has a file made for its tests, broken ones included, and real ones show their icon in the running app.

### 9. RAR, reading only (ARC-05)

- `rars` (Apache), in the helper. It is young, so its results are checked against RAR's own checksums.
- It gives content only to writers that own all they need. So a second thread in the helper unpacks, in one go even if files are packed together, and the first one talks to the app.
- **Parts of an archive** open with the usual app, as before. Extracting one says why it does not work.
- **Done:** all versions, solid ones, passwords also for names, links, and broken ones. The 32 whole archives among the tests of libarchive, which the real program made, give the same as `bsdtar`.

### 10. Together

- Pictures in both themes, the running app, archives in the bug hunt, Clippy for Windows, and the guide in `docs/`.

## Risks

| Risk | Plan |
| --- | --- |
| Files land outside of the target | One parser for names, links last, own writing, a test for each trick |
| The pipe makes unpacking slow | It does not, see [0027](../decisions/0027-archives.md). To be measured again with the lock and the checks |
| One file of a large `.tar.zst` needs all before it to be read | It is said, with progress and stop. The list is kept while the tab is open |
| Windows locks its helper in less than Linux | The app checks all the same. Locking in is part of M10 |
| A crash leaves the hidden folder | Its name begins with `.onyx-`. Nothing in it has a final name |

## Still open

- Everything on Windows: extracting, the mark for files from the web, and opening our archives with its Explorer.
- FAT and network drives, a zip with files above 4 GB, and a real bomb of more than 10 GB.
- A real `.xapk`, `.apks` or `.apkm`, and AppImages packed with xz.
- The licenses, which `cargo deny` checks in CI: `bzip2-1.0.6` is new.

## Not included

- Changing an archive: adding, renaming or deleting in it.
- Archives in several parts, and ISO, DEB, RPM, CAB. They keep opening with the usual app.
- Archives in the path bar, as if they were folders. That needs places that are no local paths, which is the first step of [M5](roadmap.md#m5-remote).
- Icons of `.deb`, `.rpm`, `.msi`, `.ipa` and Flatpaks, and of the oldest kind of AppImage. They keep the icon of their type.
- "Extract to…" with a choice of folder. Onyx has no dialog for that; copying from the tab does the same.

## Decided by the user

On 2026-12-30:

- Looking inside has a tab of its own.
- RAR is read, as the last format.
- Enter on an archive looks inside. Nothing is unpacked without being asked for.
- APKs, AppImages and similar files show their own icon.
