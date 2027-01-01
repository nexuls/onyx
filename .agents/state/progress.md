# Progress

**Now:** Onyx browses files: panes with draggable tabs, list and grid, sidebar with drives, live updates. Files open with the usual app or another one. It copies, moves, links, renames, trashes and deletes them, and takes that back. In a git repository it marks changed files, shows the changes, commits and the history with its graph, tells who wrote it and when, stages files, hunks and single lines, commits and amends, discards changes, switches and edits branches, puts changes aside, fetches, pulls, merges and pushes. A status bar in each pane tells about what is in it. Text files are edited in tabs, and shells run in others. Geode turns the window into a workspace for one folder. The properties of files show everything about them, change permissions, compare checksums and choose the usual app. Archives are extracted, made and looked into. Drives are mounted, unlocked and ejected from the sidebar. Films go on in a small player in the corner. A sidebar in each folder tab previews what is chosen and has its properties. Texts can be changed right there, and Markdown is shown as a page. Space shows it large on a card, and pictures, PDFs, tables, office documents, films and music open in tabs. PDFs and slides are presented from tabs, which become the speaker view. Open tabs and pinned folders return at the next start. Nearly everything can be set in a dialog with search, also the keys, and the foot of the sidebar tells what is going on, above buttons that the user arranges.
**Milestone:** [M6](../plans/m6-properties.md), built, before M5 as the user wished. [M1](../plans/m1-browse.md), [M2](../plans/m2-transfer.md) [M3](../plans/m3-workspace-tools.md), [M4](../plans/m4-git.md) and [M8](../plans/m8-archives.md) are built as well; M2 was not yet tried with other file managers. CI from M0 is written anew, see [upcoming](upcoming.md).
**Next step:** slides without LibreOffice, the second half of [9b](../plans/m7-preview.md#9b-word-files-and-slides-without-libreoffice). For the player, real films on a real screen are left, and its [exit criteria](../plans/m7-player.md#exit-criteria). Also a talk with a PDF on two real screens. Also open: a real USB stick and an encrypted drive, using git in Onyx for a day of real work, or trying M2 with other file managers, see [upcoming](upcoming.md).

Newest entry first. Each entry says what changed, how it was checked, and what was left open.

## Log

### 2027-01-01: Going into folders in the disk usage

- **A click goes into a folder** (USG-03, USG-04), as the user wished: the list and the chart show only that folder, which is the first row. The arrow at the top goes out by one folder, then to the drives, and the path beside it leads to any folder on the way. The arrow in front of a row still opens it in place, and no longer changes the chart.
- **Double clicks:** after the first click another row lies below the pointer, so a click within 0.3 s of entering a folder does nothing. The count of clicks could not decide that: the largest folder is always at the same place, so going down quickly looked like a double click. `Ctrl+Enter` and the button open the files.
- **Checked:** `cargo xtask check`, pictures in light and dark, and the real app with the driver on a virtual screen.
- **Left out:** "Analyse again" starts at the top, not in the folder that was shown.

### 2027-01-01: Disk usage

- **The slice `usage`** (USG-01 to USG-05): a button and `Ctrl+Alt+U` open a tab with the home folder and all mounted drives. One is analysed and shown as a tree beside rings or a treemap. A `TabContent::Usage` starts with the drives again, so no start of Onyx scans anything.
- **Counted is the room on the drive,** as `du -x` does. Subvolumes of btrfs on the same drive are entered, bind mounts are not (`volumes/linux/joined.rs`). Files below 1 MB are only sums, which keeps a tree of millions of files small.
- **Measured** on the user's computer (ext4, 4 workers, development build): `/usr` with 490 000 items 0.32 s, `du` 1.08 s, both from the cache, and the sums differ only by the 4096 bytes of `/usr` itself. `/` with 2.7 million items 11 s.
- **The button is in the bar of everyone,** also of those who have arranged theirs. In the usual bar it took the place of the one for light and dark, as only five fit.
- **Checked:** tests, pictures in light and dark, and the real app with the driver on a virtual screen.
- **Left out:** trashing from there, folders that are not home or a drive, and following changes. Not tried: a real btrfs drive with subvolumes, and Windows.

### 2027-01-01: Folders from `xdg-open`, and cards in the dialogs

- **`xdg-open` opened Nautilus** although Onyx was the default. The entry had the program in quotes, which the standard allows and GIO reads, but `xdg-mime` and `xdg-open` take them for a part of the name. Now there are quotes only if the path needs them. The services of the bus keep theirs.
- **After the update, "Open folders in Onyx" is off once,** as the old entry has another text. Switching it on writes the new one.
- **The dialogs are always cards** (APP-23), whatever "Layout of the window" says, as the user wished.
- **Checked:** the real `xdg-mime` and `xdg-open` with both forms, in folders of their own, and a dialog with "edge to edge" in the settings.

### 2027-01-01: The previews when choosing files for other programs

- **`Space` in the dialogs** (APP-23) shows the file in question on a card, as PRV-02 does in a folder. It uses `GlanceView` and not `Reader`: a text that is changed on the card of Onyx moves into a tab, and here are none. So it is only to look at.
- **The sidebar** (PRV-01) is `picker/window/beside.rs`, not `aside.rs`: that one has tabs, an editor and settings. It uses the same `Panel` for its width, is off in every new dialog, as a dialog never writes settings, and leaves when the files would have less than 280 px. It has no background of its own, which would stick out of the round corner.
- **Checked:** `cargo xtask check`, pictures in light and dark, and a picture through the real portal in a private session. CI passed on Linux and Windows for everything before this.
- **The documents** for people outside follow: the guide, the README, the list of slices and the page on security, which had missed the links and the dialogs.
- **Left out:** films, music and archives have only an icon. They need the player and the list of `onyx-archive-ui`.

### 2027-01-01: The default file manager, and files for other programs

- **One Onyx for a session** (APP-09): a later start passes its folders on, which open as tabs. A file is chosen in its folder. The window comes to the front.
- **"Show in folder" and `onyx://`** arrive in the same way. A link only shows a place.
- **Dialogs for other programs** (APP-23): the slice `picker`, and `picker.rs` in the app. They open one or many files, choose folders, and save, with a question before a file is replaced. `BrowseView` got `pick` and `show_only` for it.
- **Two switches** under "Default apps" turn it on. See [0029](../decisions/0029-default-file-manager.md).
- **Checked:** `cargo xtask check`, pictures in light and dark, and programs in a private session: both switches, then the real `xdg-desktop-portal`, which started Onyx and got a file, a name to save under, a folder and a refusal. In a private niri, a folder from a later start brought the window to the front.
- **Not checked yet:** the real session of the user, GNOME and KDE, and programs in a sandbox (Flatpak).


### 2027-01-01: The first run of the browser in CI

- **Four tests failed on Windows,** all because they expected Linux: a home folder without a drive, and WebKit as the usual engine. The tests now say which engine they want, and that WebKit is not offered elsewhere.
- **On Linux, Chromium said nothing for 12 seconds** in the test `browsing`. The log did not say why, since its complaints were thrown away. They are now shown when the log level is `debug`, as with WebKit, and the test asks for that.
- **`zbus` and `zgvariant`** were updated for RUSTSEC-2026-0751 and RUSTSEC-2026-0752.
- **The reason was the sandbox:** Ubuntu forbids it to programs without an AppArmor profile, and Chromium then ends at once. CI lifts that for its tests, so that Chromium runs there as it does in Onyx.
- **With the sandbox, Chromium was only slow:** its first words came after 6.5 seconds, and the 12 seconds of the test were too few. It now waits up to 60. With 2% of a processor the old limit fails with the same words as in CI, and the new one passes.
- **Checked:** Clippy and all tests on Linux, and the tests on Windows in CI.
- **Still open:** the Chromium that Onyx downloads has no profile either, so it probably does not start on Ubuntu 23.10 and later. Not tried yet.

### 2027-01-01: Ignored files, closed folders, and panes from edge to edge

- **Geode dims what git ignores** (GEO-08), and `.git`, but no longer every name with a dot. `git status` is asked for ignored files as well (`--ignored=matching`), which names a folder once and not what is in it. `Marks::ignores` passes that on. It also holds while the marks are switched off.
- **Names can be hidden in the tree:** `HiddenNames` in `onyx-geode`, with stars, in `geode.json`. Nothing is hidden at first, as the user wished. Two switches and a field change the same list, on the page "Folders".
- **Closed folders can be forgotten** (GEO-09), with a cross in the row or all at once. The second also works with keys.
- **Panes from edge to edge** (APP-22): `Panes` in `onyx-theme`, and its sizes in `PaneSizes`. See the [design system](../architecture/design-system.md).
- **Checked:** all tests and clippy, the pictures (light and dark), and the running app in `Xvfb`: dimming, a hidden name, a forgotten folder that stays on the disk, and the change of the layout.
- **Not checked yet:** Windows.

### 2027-01-01: A small browser

- **HTML files as pages and websites in tabs** (WEB-01 to WEB-08, [M13](../plans/m13-browser.md)). The user tried a prototype first and chose WebKit as the usual engine, with others in the settings ([0028](../decisions/0028-browser-engines.md)).
- **New:** `onyx-platform::browsing`, `slices/web`, `onyx_fs::own_folder` for folders that only Onyx uses, the tabs `Page` and `Website`, a page of the settings in a group of its own, and the tool `Browser`.
- **"View as a page" in the menus** of folders and of the tree in Geode, beside "Edit as text". Both are always there for an HTML file, whichever of them "Open" takes.
- **The usual bar of buttons had no room for one more,** so the shortcuts went to the menu in Onyx, and light and dark in Geode.
- **Checked:** `cargo xtask check`. Both engines with a program that uses a page as a person would, also the one that can be downloaded. Pictures of the settings. The running app on a virtual screen: a local page with style and script, writing in it, finding, menus, a link in a new tab, loading again after saving, a website, the change from WebKit to Chrome with a tab open, and an engine downloaded from the settings. Six seconds of a page that stands still took no measurable time of the processor.
- **Repaired:** with Chromium on a busy computer, a page could be refused that the user opened right after one that failed, a tab opened by a page could stay empty, and a picture could keep an old size. The test ran 24 times on a single core afterwards.
- **Not checked yet:** what is [still open](../plans/m13-browser.md#still-open).

### 2026-12-31: Buttons at the bottom of the sidebar are arranged by the user

- **Two lines instead of one:** what is going on is above, and the buttons are below. Settings is always the first. What has no room goes into the menu at the end.
- **`Toolbar`** in `onyx-settings` has three shelves, the bar, the menu and one for hidden tools, and each of the 19 tools is on exactly one. A tool of a later version is on its usual shelf. Geode has the same as Onyx, unless the user switches that off.
- **Hidden at first:** new folder, new file, git history and preview, which are about one folder.
- **The settings** show the shelves as boxes to drag between (`settings/shelves.rs`), also with clicks and keys.
- **A new tool** is named in `toolbar.rs` and in `tools.rs` of the app, and gets its `standing` in `foot/buttons.rs`.
- **"Join a presentation"** left the menu of folders. The three old switches for buttons are gone, and what was chosen there is not taken over.
- **Checked:** `cargo xtask check`, pictures of the sidebar, the menu and the settings, and the running app: a tool from the menu, a click and a drag in the settings, and the order after a restart.
- **Not checked yet:** Windows, and dragging with a real mouse.

### 2026-12-31: Archives in the tests on Windows

- **Four tests failed in CI on Windows,** the first time that archives ran there. Three expected what only Unix has: names such as `...`, modes in a zip that is made there, and a backslash in a name.
- **In the fourth,** a folder chosen in an archive did not arrive. The log does not say why. It fits that Windows refuses to move a folder while a scanner has a new file in it open, so `onyx_fs::rename` now tries again for up to a second there. The test names the trouble if it comes back.
- **Checked:** the next run of CI passed on Windows, with a new test that holds a file open while its folder is moved.
- **Not certain:** that a scanner was the reason. The fourth test passed once since, and it had failed only once.

### 2026-12-31: M8 is built

- **All ten tasks of [M8](../plans/m8-archives.md) are done.** The guide, the README and the page about security tell about archives.
- **Checked:** `cargo xtask check` and Clippy for Windows with everything in, both tours with archives, and the random bug hunt for four minutes without a finding. It knows the keys and names of archives now, since its rounds before had not touched any.
- **Not checked yet:** what is [still open](../plans/m8-archives.md#still-open), above all Windows.

### 2026-12-31: RAR is read

- **RARs open, extract and ask for passwords** (ARC-05) like the other archives, all versions of the format. They cannot be made. `rars` reads them in the locked helper.
- **Old RARs separate folders with a backslash,** and the library leaves that to us. Only archives of the real program showed it, since those that the library makes for our tests have slashes.
- **Parts of a split archive** still open with the usual app.
- **Checked:** the archives that libarchive tests with. The 32 whole ones give the same files, links and names as `bsdtar`, the locked ones open, and those made to break readers are refused without breaking the helper. 230 MB took 0.2 s.
- **Not checked yet:** running on Windows, the license check of CI, and archives of several GB.

### 2026-12-31: Programs show their own icon

- **APKs, AppImages and Windows programs** (PRV-16) show their icon in the list, the grid and the sidebar, and so do bundles such as `.xapk`. The helper for pictures reads them, and the store of the desktop keeps the larger ones.
- **For APKs there is a small reader of our own** for the manifest and the table of resources. Icons that are only layers become one SVG. Every path in it is checked letter by letter, so nothing else gets into the drawing.
- **How large such a file is does not matter:** 157 MB take 15 ms, since only the parts with the icon are read.
- **The list of files had a rule of its own** for what may have a picture, and left out office documents. Now the names are judged in one place, so these show their first page there as well.
- **Checked:** tests with a file of each kind, also with each byte broken in turn. 10 APKs from F-Droid, 2 AppImages and 3 Windows programs, looked at in the running app.
- **Not checked yet:** a real `.xapk`, `.apks` or `.apkm`, and AppImages packed with xz.

### 2026-12-31: A look inside of archives

- **Enter on an archive opens a tab** (ARC-03): folders, path, sorting, finding, and the list grows while a large tar is still being read. "Look inside" in the menu does it for packages such as APKs, too.
- **The same list in the sidebar and on the card** (PRV-10). Only looking is possible there. What cannot be read shows its bytes and icon as before.
- **Taken out:** what is chosen, by button, menu, or copying and pasting into a folder. A file opens as a write-protected copy that is gone with the tab.
- **`Choice`** tells the helper what to send, so one file of a zip is there at once. In a tar all before it has to be read, and the tab says how far that is.
- **Links in a chosen folder** could have led to files of the user beside it. They are made only if their target was chosen as well.
- **Zips without dates** say 1 January 1980. That is shown as no date.
- **Checked:** `cargo xtask check`, Clippy for Windows, pictures in both themes, and the tour in the running app: look, find, open a file, copy and paste, undo.
- **Not checked yet:** running on Windows.

### 2026-12-31: Archives are made

- **"Compress…"** (ARC-02) is in the menu of all files, in Onyx and Geode. A card asks for name, format (zip, tar.zst, tar.gz, 7z), strength and password (ARC-04), and says what each choice means.
- **`onyx-archive::pack`** runs in the app without a helper, since it only reads files of the user. Files that change, vanish or cannot be read are named and do not cost the others.
- **7z packs up to 128 small files or 64 MB together.** That makes them much smaller, and one file can still be taken out quickly.
- **Checked:** `cargo xtask check`, Clippy for Windows, both themes, and the tour in the running app. The same tree comes out again in each format, with and without a password, with our reader and with `unzip`, `tar` and `7z`.
- **Not checked yet:** opening the archives on Windows and macOS, files above 4 GB in a zip.

### 2026-12-31: Archives are extracted

- **"Extract here" and "Extract to a new folder"** (ARC-01) are in the menu of archives, in Onyx and Geode, for several at once. Progress, stop, questions and undo are those of every other job.
- **Passwords** (ARC-04, reading) are asked for on a card until one fits. A suspiciously large archive is asked about there as well.
- **`onyx-archive::extract`** writes only through `onyx-fs`, with the new `NewFile`, `write_link`, `second_name` and `WebMark`. The [rules](../architecture/data-safety.md#what-comes-out-of-an-archive) have a test each.
- **`Site::workshop`** in `transfer` is a place for unfinished work, and `Make::by_size` measures progress by the size of what is read.
- **The card for questions** moved from the app to `onyx_ui::components::question`.
- **Checked:** `cargo xtask check`, Clippy for Windows, pictures of the cards in both themes, and a new tour of the bug hunt in the running app: extract, undo, a wrong and a right password, a damaged archive. 1808 files with 67 MB took 0.07 s from a `.tar.zst` and 0.08 s from a zip, as long as `tar` takes, and `diff -r` found no difference.
- **Not checked yet:** running on Windows, also its mark for files from the web, FAT, and a real bomb of more than 10 GB.

### 2026-12-31: A safe way for what archives give

- **`Request::Make`** in `transfer` has things made by somebody else, in a hidden folder beside the target, and then gives them their names. Taken names, progress, pause, stop, undo and redo are those of every other job. Nothing in the app uses it yet.
- **`Staging`** goes away even if folders in it lock out their owner, which archives can contain.
- **Reports name the place where something should have been,** not the hidden folder.
- **Checked:** the data safety list has a test for each line, also on a volume of 1 MB, and for one that is mounted within the target. `cargo xtask check` passes, and so does Clippy for Windows on `onyx-fs` and `onyx-transfer`.
- **Not checked yet:** FAT and network drives, and running on Windows.

### 2026-12-30: Archives can be read

- **New slice `archive`,** only its logic: `Reading` gives what is in a zip, 7z, tar or single packed file, piece by piece, and `Contents` keeps the list. Passwords work as well (the reading half of ARC-04). Nothing in the app uses it yet, and nothing is written to the disk.
- **`Stream`** in `onyx-platform::confined` is an answer of a helper in pieces, for each system the same way. The request goes through a pipe, so no other program sees a password.
- **Everything the helper says is checked:** names, the order of messages, and that no file is longer than it was said to be.
- **Checked:** the same tree in 7 formats gives the same list and content. Real archives of up to 953 MB have as many files, folders and links as `bsdtar` says. Zips and 7z of the program `7z` with passwords open with the right one only. Time with the lock and all checks: 1.4 s for the 953 MB, without writing.
- **Also checked:** `cargo xtask check`, and Clippy for Windows. `bzip2-1.0.6` is a new license in `deny.toml`; `cargo deny` is not installed here, so CI has to confirm it.
- **Not checked yet:** running on Windows, very old tars, and zips with names in old encodings from a real computer.

### 2026-12-30: Archives are planned

- **[M8](../plans/m8-archives.md) has a plan.** A locked helper unpacks into a pipe, the app checks names and writes, and `transfer` gives the final names, so questions and undo are the usual ones.
- **Looked up:** versions, licenses and security reports of the libraries. Most reports are about their own functions for extracting, which Onyx will not call.
- **Decided by the user:** a tab of its own, RAR for reading, and Enter looks inside. New wish: APKs, AppImages and the like show their own icon (PRV-16).
- **Tried with prototypes, which are deleted:** unpacking through a helper and a pipe is as fast as without, [0027](../decisions/0027-archives.md). The icon of an AppImage was read, and that of an APK found with `aapt2`.
- **Not checked yet:** the prototype had no lock and no checks of names. Nothing ran on Windows, no RAR was read, and no icon of an EXE. Nothing of the app is built.

### 2026-12-30: Git insight, and pictures of authors

- **Git insight** (GIT-15) is a tab about a repository: overview, contributors, languages and activity, for all time or the last year, 90 or 30 days. The menu of files and folders, `Ctrl+Alt+I`, and a button at the foot of the sidebar lead there, in Onyx and in Geode. It only reads. The CLI `git-stats` of the user was the inspiration.
- **Counts of lines** in it have the colours of diffs, by `numbers::colored`.
- **Pictures of authors** (GIT-16) come from GitHub or GitLab, [0026](../decisions/0026-profiles.md): in the insight, the history, its card, and above a commit. A letter stands in where there is none.
- **Curl is started in one place** now, `onyx-platform::web`, for pictures in texts, updates and this.
- **Left out:** who wrote which lines that are still there. It needs `git blame` for every file, which takes minutes in large repositories.
- **Checked:** `cargo xtask check`, Clippy for Windows, pictures light and dark, and the running app in Xvfb on a clone from GitHub (hexyl) and one from GitLab (psmisc): the pictures came, and the lines counted for psmisc are those of `git log --numstat`.
- **Not checked yet:** Windows itself, very large repositories, a repository of GitLab with groups, and what is shown once GitHub refuses to answer.

### 2026-12-30: The first update on Windows did not come back

- **Versions 0.1.0 and 0.1.1-test.1 are released.** The user updated from one to the other: on Linux it worked, on Windows Onyx ended and nothing followed.
- **Cause, very likely:** GPUI gives the last tasks 200 ms. Writing about 20 files and starting an installer that is first checked for viruses takes longer. Shown on Linux with slow writing: the new version never started.
- **Fixed:** the end waits until everything is written, up to 10 s, and starts the installer before the process goes (`end_after`). Open tabs could have been lost for the same reason at every end.
- **Not checked yet:** on Windows. Copies of 0.1.0 and 0.1.1-test.1 still have the fault, so there the next version has to be installed by hand.

### 2026-12-30: What the bug hunt on Windows found

- **The top of the window works** with the real mouse: "New tab", dragging, minimise, maximise. The next step, closing, failed because of the hunt: it had moved the window so far to the right that the button left the small screen.
- **Three freezes,** each after a right click, are probably menus of the system that wait for a choice. The hunt closes them now.
- **The results were lost again,** since random keys had moved the programs of the runner. They are protected now.
- **Not checked yet:** all three changes, since they only do something on Windows.

### 2026-12-30: Updates from inside the app

- **New slice `updates`,** [0025](../decisions/0025-updates.md). Onyx tells about a new version, downloads it after "Install", asks again, saves everything, replaces itself and starts again. Settings, General, "Updates" can switch it off, or ask for test versions.
- **Releases are signed,** and there are test releases, which are quicker. The installer can start Onyx when it is done.
- **Built-in addresses are in one file,** `foundation/core/src/links.rs`. `app/onyx/.env` and `build.rs` are gone.
- **Tests of the interface count on Windows,** since the run of CI for `4c75847` had none that failed.
- **Checked:** `cargo xtask check`, Clippy for Windows, a whole update of an AppImage in Xvfb from a server on this computer, wrong and missing keys, pictures of the card and the settings.
- **Not checked yet:** anything of it on Windows, the new parts of the installer, and the workflow for releases. The key was made by the user and `key.der` is committed.

### 2026-12-30: The top of the window on Windows

- **Fixed:** minimise, maximise, close and "New tab" did not work with the mouse on Windows. The title bar of the Kit told Windows that everything in it was a title. The tabs, the switch to Geode and the sidebar button worked all the same (said by the user), because they stop the press before Windows moves the window. `WindowBar` says so only for its empty parts (`grip`). The bar above slides had the same fault.
- **Fixed:** a black window would have flashed up for pictures from the web and when a document took too long.
- **Tests on Windows:** 19 failed. Those with the trash run on Linux only now (some had used the real one), and test folders have their real path, as git names them.
- **The bug hunt uses the real mouse on Windows** (`mouse.rs`), since neither tests nor the driver could see this fault.
- **Checked:** `cargo xtask check`, Clippy for Windows on everything (new, see memory), pictures on Linux, the ids of all buttons in the running app.
- **Not checked yet:** anything on Windows itself.

### 2026-12-30: A change that moving could delete

- **Fixed:** moving a file to another drive deleted the original although another program had written to it after the copy, if that had the same length and the same time. A file that was younger than ten seconds when its copy began is now compared with the copy before it goes, and stays if they differ. Older files are not read twice, because any later write gives them another time.
- **`Original`** in `onyx-fs` is the only way to remove what was moved. A finished copy gives it only if the source may go. Comparing can be paused and cancelled.
- **Checked:** `cargo xtask check`, a test with the time set by hand that fails without the comparison, moves between two real volumes in the tests, and Clippy for Windows on `onyx-fs`.
- **Not checked:** real FAT drives and network drives.

### 2026-12-30: A change that saving could overwrite

- **Fixed:** saving a text overwrote what another program had written, if that had the same length and the same time as what Onyx had read. The clock of files is coarse, so two quick writes can look like one. Now the content is always compared, also of the old file after both were exchanged. Found by a test on Windows that failed by chance, and shown on Linux with a time set by hand.
- **Left open:** moving a file to another drive, fixed in the entry above.

### 2026-12-30: Tests under load

- **CI failed on Linux once more,** in another test that depends on time. So every suite was run again and again with five to eight at once. With that one, ten such tests came up, in `onyx`, git, preview and terminal. All are repaired, see [testing](../guides/testing.md#tests-that-fail-now-and-then).
- **Fixed in Onyx:** the tab of a terminal did not notice a silent program that began more than a quarter of a second after the last output. It now looks again after 0.5, 1, 2, 4, 8 and 16 s, and then rests.
- **Updated:** `zbus` and `zvariant`, for RUSTSEC-2026-0740 and 0741, published that day.
- **Not repeated:** the last repair, in a test of guests. It was explained by reading and passed in normal runs, since the repeats had overloaded the computer of the user.
- **Windows** took 32 minutes with empty caches. `onyx-preview-ui` failed there only in the test that is now repaired; 19 tests in four crates are left.

### 2026-12-30: CI without chance, and faster on Windows

- **Tests that failed now and then:** four, one of which failed CI on Linux. All did the next step while Onyx was still finishing the one before: a button for the server is disabled until git has ended, and undoing must end before it can be done again. Now they wait for that. Onyx itself was right.
- **Windows** passed for the first time, after 56 minutes. It had no cache, since one is only saved after success, and it built most dependencies three times. Clippy, the build and the tests now run side by side, and all tests in one call of cargo. `cargo xtask test --excuse-interface` lets only crates with GPUI fail.
- **Checked:** `cargo xtask check`; the repaired tests 300 to 1000 times each, 16 at once; and the new command with a failure in a crate with GPUI, and one without.
- **Not checked:** how long Windows takes now.

### 2026-12-30: Linux and Windows only, with an AppImage and an installer

- **macOS is dropped**, as the user wished, from CI, the bug hunt and releases. Its code stays, unchecked, see [0024](../decisions/0024-linux-and-windows.md). In its last run, 54 of 522 interface tests failed there, and moving to the trash waited two minutes for Finder.
- **New files of a release:** an AppImage for both kinds of Linux, and an installer for Windows that needs no administrator and can run silently. Their names are [fixed](../guides/maintenance.md#what-an-updater-relies-on), since the user plans updates from inside the app.
- **Windows:** the last failing test of the logic expected a hidden file by its name.
- **Checked:** `cargo xtask check`, the archive installed in an empty folder and the AppImage started in a virtual screen, and two tours of the bug hunt through the AppImage.
- **Not checked:** the Windows installer and its trial, the packages for ARM, and the AppImage on another distribution. The first dry run of a release shows the first two.

### 2026-12-29: CI, a bug hunt and releases

- **CI** runs again after every push, now with all tests on Linux, Windows and macOS. Those of the interface are only shown on the last two. Which crates those are is found by `cargo xtask test`, no longer listed by name.
- **Bug hunt:** `cargo xtask hunt` uses the real app, first in four tours, then at random, and reports crashes, panics and freezes. On GitHub it is started by hand, on one system or all.
- **Releases** are started by hand and raise the version, write the notes from `CHANGELOG.md` and the commits, build and start four packages, and only then push the commit with its tag.
- **Fixed:** the known vulnerability in `zbus`, by an update of both versions, and three tests that expected a file system of Linux.
- **Repaired:** Clippy for Windows and macOS, which code since 2026-12-24 no longer passed. Checked for 22 logic crates; those with GPUI and for guests cannot be checked on Linux.
- **Checked** here: `cargo xtask check` (1584 tests; `changes_go_to_the_trash_and_come_back` failed once before, while the computer was busy), the tours and about 14 random rounds without a finding, that the hunt finds a panic, a crash, a freeze and an early end of a made-up app, and the steps of a release in a clone with a remote of its own, with the package of Linux installed from it.
- **First run on GitHub:** Linux passed. On Windows and macOS, Clippy failed in tests that need Unix or Linux. They are repaired, and checked on Linux with those parts switched off. Each step of CI now goes on after a failure, so that one run tells of all.
- **Second run:** 25 tests of the logic failed on Windows. Repaired in the code: a folder in the way now leads to the question instead of "permission was denied", deleting a folder can be stopped and links to folders can be deleted, and a missing file no longer counts as being on the same drive. The other tests expected Unix, or a trash that can be read. Checked with Clippy for Windows only, so CI has to prove it.
- **On macOS** 13 failed: eight put files into the real trash, through Finder, which did not answer. Tests of the logic now use the trash on Linux only. The others expected Linux, or that a watch says nothing of what was before it.
- **`changes_go_to_the_trash_and_come_back`** failed on GitHub too. The list moved up just before the click, so it hit something else: a fault of the test, not of Onyx. It now waits for the list.
- **Not checked:** anything on ARM. The user allowed `dwrote` under MPL-2.0, so all of `cargo deny` passes.

### 2026-12-29: Hostile guests and a full room

[Task 9 of M11](../plans/m11-guests.md#9-together), all but the real talk with people in two places.

- **New:** `ink/near.rs` in `onyx-preview`, `sharing/strain.rs` in the app, limits in `wire/direct.rs`, `wire/dial.rs` and `presenting/touch.rs`, checks in the page, and tests named `hostile`.
- **Checked:** `cargo xtask check`, `npm test`, and the real app with a local meeting point. 20 guests were in after 5.4 s, number 21 heard that it is full, and slides reached all of them as fast as one. Nonsense was sent away after 20 ms, a flood after 1.3 s. 19 guests who pressed everything without control changed nothing. With the network cut, slides took the same 200 ms, and the guest was back 0.6 s after it returned.
- **Found with that:** a guest with control could draw so much with a program that each slide took 2 to 5 s. Now it stays at 0.3 s while they try.
- **Not checked:** two places, mobile data with drawing, Safari, Firefox, the network of a college or company. The list is [in the plan](../plans/m11-guests.md#the-real-talk).

### 2026-12-29: Guests point and draw

[Task 8 of M11](../plans/m11-guests.md#8-laser-and-drawing-by-the-guest), TLK-09. The guest with control has the laser, pen, eraser, text and shapes, in Onyx and in the browser. Everybody sees what anybody draws, also the speaker's own lines and laser.

- **The host draws, never the guest.** A guest sends what the hand does. The host does it on the slide, and tells everybody what has changed since.
- **New:** `drawing.rs` and `touch.rs` in `onyx-talk`, `board.rs` and `drawing.rs` of both sides in `onyx-guests`, `touch.rs`, `tools.rs` and `drawn.rs` in `presenting` of `onyx-preview-ui`, `talk_ink.rs` in the app, and `board.js`, `ink.js`, `icons.js` and `tools.js` in the page.
- **Checked:** `cargo xtask check`, `npm test`, and two real apps with Chromium and a local meeting point. Lines, shapes, words, laser, undo and redo of the browser and of Onyx were on all three. A line ended where control was taken away, a guest who came late saw everything, and drawings stayed with their slide. A made-up bad network loses, doubles and delays messages, and all boards are the same at the end. Looked at in pictures, dark and light, wide and narrow, and the page also as on a phone.
- **Found with that:** a guest in Onyx who had control before the first drawing came got no tools, and a browser that had to join anew ignored drawings.
- **How late a guest sees it:** about 140 ms in a virtual screen, of which 1 to 4 ms are the network. The rest is that screen, which copies each picture from the graphics card. On a real screen it should be much less.
- **Not checked:** a real screen, two computers, a finger on a real phone, the deployed page, Safari and Firefox.

### 2026-12-29: Signals from guests

[Task 7 of M11](../plans/m11-guests.md#7-signals), TLK-08. Any guest can press "5 minutes left", "Louder, please", "Question" or what the speaker has made in the settings. The speaker and all guests see it large for six seconds, and the audience does not.

- **New:** `signal.rs` in `onyx-talk`, `host/signals.rs` and `own_signals.rs` in `onyx-guests`, `signals.rs` in `onyx-guests-ui`, in the settings of the app, and in the page. `TalkHandle::set_banner` puts something over the slide in the speaker view.
- **Checked:** `cargo xtask check`, `npm test`, and two real apps with Chromium and a local meeting point. A signal from Onyx was on all three after about 140 ms, and one from the browser after 13 to 90 ms. It was gone again by itself, a second press at once did nothing, and buttons that were changed during the talk were on both guests. A test looks at the window of the audience. Looked at in pictures, dark and light, wide and narrow, and the page also as on a phone, upright and on its side.
- **Found with that:** on a phone on its side the picture of the slide covered the buttons below it.
- **Not checked:** the deployed page, two computers, Safari and Firefox.

### 2026-12-29: Guests in Onyx

[Task 6 of M11](../plans/m11-guests.md#6-guests-in-onyx), TLK-07. "Join a presentation" in the menu of a folder, or Ctrl+Alt+J, opens a tab that asks for the code or link and a name. Then it is the speaker view of a guest.

- **New:** `call.rs` in `onyx-guests` (the network of a guest), `visit.rs` in `onyx-guests-ui`, the role of a guest in `presenting` of `onyx-preview-ui`, and `visiting.rs` in the app, which connects them.
- **Checked:** `cargo xtask check` (1517 tests), and the real app three times and a guest in Chromium, on screens of their own with a local meeting point. Both guests saw each slide. Control went from Onyx to the browser and back to the host, and whoever had none could change nothing. "Next" in Onyx took 140 to 270 ms until the guest had the slide, without a graphics card. Closing the tab, closing Onyx, and the end of the host were known to the others at once. Tests cover the pages before the slides, the panel, slides in any order, the status bar and the next start. Looked at in pictures, dark and light, wide and narrow.
- **A fault that was found with that:** closing the tab asked whether something may be lost.
- **Not checked:** two computers, other networks, Windows and macOS.

### 2026-12-29: The status bar tells about the connection

[Task 5 of M11](../plans/m11-guests.md#5-the-status-bar), TLK-06.

- **Now** the bar of the pane says "3 guests, Mira has control" and "Mira: good connection, 42 ms, direct". A click shows latency, jitter, how long a slide change takes, lost answers and speed for each guest. The page has the same at its foot, with the slides that are loaded.
- **Checked:** the real app and two guests in Chrome, in a network that was made slow on purpose. With 40 ms each way, `ping` said 80 ms, the host 80 and the page 81. "Slide change" was 168 ms on the page and 165 on the host, and 170 by the clock. With 25% of packets lost each way, 6 and 4 of 21 answers were missing, where 6 are expected. Tests cover the same numbers, the bar, the button and both sides of the page. Looked at in pictures, dark and light, wide and narrow.
- **Old and new fit together:** tried with the page of before and with an Onyx of before. An older page has no channel for measuring, and answers on the other, so nothing seems to be lost there.
- **Not checked:** real networks, Firefox and Safari.

### 2026-12-29: Guests do not wait for a hidden window

Found by the user: with another program in front of Onyx, "Next" took one to two seconds for guests. They are told of a slide when its window has drawn it, which takes two frames, and niri gives a window out of sight one frame in a second.

- **Now** a window without a frame for 100 ms counts as out of sight, and guests go on. Slides whose picture is still being made are waited for as before, up to 2 seconds.
- **Checked:** the real app in a nested niri with a guest in Chromium: 1850 ms before and 104 ms now on another workspace, and about 25 ms in sight. On X11 with hidden windows 2000 ms before, and 104 ms now.
- **Not checked:** other compositors, Windows and macOS.

### 2026-12-29: Guests as cards, with the host among them

Wishes of the user after trying task 4 on `onyx.nexul.in`, which worked.

- **Cards** instead of lines: the one with control stands out, and a click on a card gives control or takes it back. They come before the code as soon as somebody is in.
- **Two tabs, "Notes" and "Guests",** for the speaker and for guests. All cards above the notes took too much room, so only who has control stands there. Whoever wants to join shows in both tabs of the speaker.
- **The host is in the list,** called "Host" or what they type on their card or in the settings. No guest gets the same name. The state of a talk carries it. A page that was deployed before still works, but shows the old list.
- **Keys of a talk** do nothing while something is typed in a field of the speaker view.
- **Checked:** `cargo xtask check`, `npm test`, pictures, and the real app with two guests in Chromium.
- **Not checked:** a list with 20 guests on a real phone.

### 2026-12-29: Guests in the browser

Task 4 of [guests in a talk](../plans/m11-guests.md#4-guests-in-the-browser). "Remote control" in the speaker view gives a code, a link and a QR code. Guests follow in a browser, and one of them can have control. The encryption is [0023](../decisions/0023-encryption-of-a-browser.md).

- **New:** `web/meeting` (the Worker) and `web/page`, the network in `onyx-guests`, `onyx-guests-ui`, and `sharing.rs` in the app, which connects them with the presentation.
- **Checked:** `cargo xtask check` (1478 tests), and pictures of the speaker view and the page. The real app in a virtual screen, a local meeting point and two guests in Chromium: joining, control from one to the other, black screen, removing, and closing Onyx in the middle. "Next" took 100 to 190 ms until the audience had seen the slide and the guest had it, without a graphics card. Before, with a host without windows, also Firefox, a meeting point that disappears, and loading the page again.
- **A fault that was found by chance:** the direct way broke on a busy computer, since str0m keeps only 30 packets that nobody has worked on. A test has it now.
- **The meeting point is `onyx.nexul.in`,** built in from `app/onyx/.env`. A setting names another one.
- **Not checked:** the Worker at Cloudflare itself, other networks, Safari, two ends without IPv6, and a phone that reads the QR code.

### 2026-12-29: A plan for PDFs that many draw on

A [plan](../plans/m12-shared-pdf.md) for a wish of the user. It comes after M11. Its rules differ from those of a talk, but joining is the same, so that is a part of its own now: `room` and `visit` in `onyx-guests`. Nothing else has changed.

- **Checked:** the tests of before, unchanged but for imports, and seven rules taken out one by one, which tests noticed each time.

### 2026-12-29: The rules of a talk with guests

Task 3 of [guests in a talk](../plans/m11-guests.md#3-protocol-and-rules). Nothing of it can be seen in the app yet.

- **`onyx-talk`** has the messages between host and guests, read once and with limits. **`onyx-guests`** has the rules of both sides, without a network.
- **The host acts first:** an act of a guest is done if they have control and had seen what is on. Guests hear of it when the slide is drawn. A guest's side has no way to go to a slide by itself.
- **`Deck`** in `preview`: a talk shows a document, or pictures that arrive. Those stay packed, a helper opens them, and the slide before stays on until the next one is there.
- **Checked:** `cargo xtask check` (1436 tests), and pictures of the speaker view, which has not changed. A made-up network delays, loses, doubles and mixes up messages in 200 random talks for each run, and breaks connections. Eight rules were taken out one by one, and tests failed each time.
- **Not checked:** a real network, and a build for WebAssembly.

### 2026-12-28: A prototype of the connection for guests

Task 2 of [guests in a talk](../plans/m11-guests.md#2-prototype-of-the-connection-thrown-away-afterwards), outside of this repository. What was found is in the plan.

- **Checked:** a host with str0m, with guests in Firefox, Chromium and str0m, directly and through a local meeting point, and str0m also on a line that was made slow and lossy.
- **On 2026-12-29** the user tried it with a phone, through the real meeting point: direct on the same Wi-Fi and on mobile data.
- **Not checked:** the network of a college or company, Safari, and two ends without IPv6. They are part of task 4. The decision is [0022](../decisions/0022-webrtc-for-guests.md).

### 2026-12-28: The speaker view is the tab

Task 1 of [guests in a talk](../plans/m11-guests.md), useful without any guest. Why it is built so is in [0021](../decisions/0021-speaker-view-in-the-tab.md).

- **A talk starts only from tabs** (TLK-01). The slides open in their window, on the other screen if there is one, and the tab becomes the speaker view: time and "End" above, the slide with its tools, the next slide, the notes. Small panes leave out what matters least.
- **Keys:** `P` goes between slides and tab, `X` moves the slides to another screen, `F` takes them out of full screen. Escape in the tab only puts a tool away.
- **The app knows of the talk:** a sign on the tab, "Presenting 2 / 9" in the foot of the sidebar with the way back, and a question before the tab or the window closes.
- **`TalkCommand`** is the only way to change a show, ready for guests.
- **Checked:** `cargo xtask check` (1398 tests), pictures in light and dark and in small panes, and the running app on virtual X11 screens, one and two: starting, `X` there and back, the question before closing, Escape in both places, "End".
- **Not checked:** Wayland, real screens, `F` with a window manager, Windows and macOS.
- **Left open:** after `X` the new window is white for a moment, until its slide is drawn.

### 2026-12-28: A plan for guests in a talk

Only a [plan](../plans/m11-guests.md). The speaker view moves into the tab, and guests control a talk from Onyx or a browser. The user has decided its open questions.

### 2026-12-28: Tabs, themes with two sides, and the terminal setting

Nine wishes of the user after trying the settings.

- **Tabs:** the button closes a tab without showing it first, and the only tab has it too. "+" and `Ctrl+T` open at the end. Tabs are at least 140 px wide; then the strip scrolls with the wheel, goes to the tab that is chosen, and is pulled along by a tab held at its end.
- **A theme is light and dark in one** (APP-20): "Light or dark" chooses the side, and the card shows both. Strata Light, GitHub Dark and Light and Marble are sides now, and old settings files are still read. Installed themes are paired by name and colour, such as `adw-gtk3` with `adw-gtk3-dark`. "A theme each for light and dark" is gone.
- **"Open a terminal here"** (APP-07) follows its setting. It was named after the menu entry, but only `Shift+F4` obeyed it. `F4` and the menu open a tab or the terminal app; `Shift+F4` always the app. "Terminal app" can name it.
- **Looks:** the foot of the sidebar and the status bars are 36 px high, the switch stands where the logo was, with the name in the usual font, and the button to reset a setting stays beside its control.
- **Checked:** `cargo xtask check`, pictures, and the running app: scrolling tabs, theme cards with the themes of this computer, and a named program started with `F4`.
- **Not checked:** dragging a tab along a scrolled strip with a real mouse, Windows and macOS. A real terminal app was not started from the test window.

### 2026-12-28: Settings for nearly everything, no waiting, and a lively foot of the sidebar

- **The settings are a large dialog** (APP-02): 14 pages in four groups, a search over every line, "Reset page", and export and import in one file. Changes hold at once and in every window. How it is built is in [0020](../decisions/0020-shared-settings.md). What was usual before is still what Onyx starts with.
- **Keys can be changed** (APP-04). One that another command has in the same place is only taken after a yes. Tooltips show the keys in use.
- **New because they can be set:** each folder keeps its own view if wanted, texts save by themselves, repositories ask their servers now and then, a theme each for light and dark, an accent colour, fonts (APP-20), dates and sizes in other forms, a notice when a long job ends.
- **Not to be set on purpose:** the question before deleting for good, and replacing files without asking.
- **What is chosen shows at once.** The sidebar beside the files and the quick preview let go of the old file, show the name and a loader, and fill in when it was read. They waited 100 to 550 ms before, with the old file on screen.
- **The foot of the sidebar** (APP-19) shows running jobs, or what plays with a button to stop it, or the free space of the current drive, and has buttons for light and dark and for the keys.
- **Found by looking and trying, and fixed:** the preview of bytes never came, two lines called "Rename" opened together, and `F5` could be taken from "Refresh" without a question.
- **Checked:** `cargo xtask check`, pictures of every page, and the running app on a virtual screen with a home of its own: settings that hold after a new start, a changed key with its question, the preview of bytes, and the foot while 30,000 files were copied.
- **Not checked:** the choices in the running app one by one, a server that is asked by itself, notices of a real desktop, Windows and macOS.
- **Left open:** nobody measured whether opening a large file in a tab, starting a shell or unfolding a large folder in Geode holds up a frame.

### 2026-12-28: Pictures for dark and light themes in Markdown

- **A `<picture>` follows the theme of Onyx** (PRV-05), as on GitHub. The Kit draws only its `img`, so the logo in our own README was black on black. The page now asks for the address of the `source` that suits the theme, also after the theme changes.
- **Only `prefers-color-scheme` counts.** With other conditions the `img` stays. Pictures from the web wait for "Load images" as before.
- **Checked:** `cargo xtask check`, and our README in the running app on dark and light.
- **Left open:** notes such as `[!WARNING]` are shown as plain quotes, see [upcoming](upcoming.md#bugs).

### 2026-12-28: Documents for people

- **`README.md`, `CONTRIBUTING.md` and `docs/`** are new. `docs/guide` explains the app to those who use it, without code; `docs/project` is for those who read or judge the code. They are a dated snapshot; the facts keep their home in `.agents`.
- **Checked** for them, on `094296b`: `cargo xtask check` (1304 tests), the tests on a volume of 1 MB, all pictures of the app, the logic compiled for Windows and macOS, and the release build started in `Xvfb`.
- **Found:** a vulnerability in `zbus`, slower worst frames than on 2026-12-25, and a list in the CI file that is out of date. All are in [upcoming](upcoming.md#bugs).
- **Measured** in a release build: 100,000 files show first rows after 58 to 64 ms and are complete after 0.35 to 0.38 s. A warm start takes 0.3 s until the window is there. The rest is in [performance](../../docs/project/05-performance.md).
- **Tried for the guide** in the release build on a virtual screen with made-up files: tables, a Word text, a PDF, a talk, films, Geode, a diff and a terminal. The rest of the guide follows the code, the texts of the interface and this log.
- **Not checked:** a cold start, and why the worst frames are slower.

### 2026-12-28: Word and Writer texts without LibreOffice (M7, 9b)

- **`.docx` and `.odt` open at once as one long page** (PRV-12), in the sidebar, the quick preview and tabs: headings, lists, tables, links, notes and pictures. `Ctrl+F` finds words. Read by Onyx itself in the confined helper, see [0019](../decisions/0019-texts.md).
- **"Show as pages"** still shows the sheets of LibreOffice, where it is installed, and there is a way back.
- A damaged file falls back to LibreOffice, or says why it cannot be shown. One with a password says that it is locked.
- The page for long texts moved from the editor to `onyx-ui`, since Markdown and these texts share it.
- **Checked:** `cargo xtask check`, and the running app in dark and light with files made for it and with templates of LibreOffice, also one of 13,000 paragraphs.
- **Not checked:** files written by Microsoft Word itself, Windows and macOS.
- **Left open:** colours and sizes of letters, columns, charts, and drawings in EMF or WMF are not shown, formulas only as letters. `.doc` and `.rtf` need LibreOffice.

### 2026-12-28: Hard cases (M7, part 7 of the player)

- **A film that breaks off says so,** keeps its place, and can be tried again there. Before, it counted as seen to its end, and the next file began.
- **Downloads and recordings play while they are written.** At the end of what is there they wait 2 s and go on.
- **Ejecting a drive** first closes the films on it, also paused ones in other tabs. The sidebar asks a busy drive again for a moment.
- **A loudspeaker that is lost** comes back within a second, also if the sound server of the system was started anew. The film goes on meanwhile.
- **New:** `cargo run -p onyx-player --example play -- <files>` plays files without a window and says how they went.
- **Checked:** `cargo xtask check`; 28 damaged and odd files (noise, holes, cut, late and uneven pictures, leaps in time); three files that grew slower than they played; a PipeWire of its own that was killed and started again; and the running app in dark and light.
- **Not checked:** a real USB stick with a film, real headphones, Windows and macOS.
- **Left open:** in an MP4 that arrives slower than it plays, some pictures are missing where it had to wait. A song of a format without a written length that breaks off just ends.

### 2026-12-28: Stats, and films that were begun (M7, part 6 of the player)

- **Films that were begun have a bar on their icon** (PLY-08), in the list and the grid. It shows how much was seen, follows while the film plays, and goes when the film is finished. Songs have none.
- **"Stats for nerds" in the menu** (PLY-10): format, size, size as drawn, pictures in a second, those left out, those decoded ahead, how far the picture is behind the sound, and how often it had to wait. Not in the small player, which has no room.
- **Checked:** `cargo xtask check`, and the running app in dark and light with films made for it.
- **Not checked:** real films, Windows and macOS.
- **Left open:** the tree of Geode shows no bar. A film whose length is not known has none either.

### 2026-12-28: Even volume and HDR (M7, part 6 of the player)

- **"Even volume" in the menu** (PLY-09) makes quiet parts louder and loud ones quieter, without a break in the film. It holds for the next film, until Onyx is closed.
- **HDR films have their right colours on ordinary screens** (PLY-09), also in small pictures and with subtitles made of pictures. They were pale before. Onyx converts them itself, so it does not matter which filters the installed `ffmpeg` has.
- `onyx-player` is optimised in development builds too, or HDR would stutter there.
- **Checked:** `cargo xtask check`, the colours against the published formulas, the loudness of a made-up song before and after, and the running app in dark and light with films made for it.
- **Not checked:** real HDR films, 4K on a real screen, sound by ear, Windows and macOS.
- **Left open:** screens that can show HDR get the converted picture too. Dolby Vision without HDR10 inside has wrong colours. If a film has very few key pictures, subtitles made of pictures take seconds to come or go while it plays.

### 2026-12-28: The desktop knows what plays, and the next file (M7, part 6 of the player)

- **The desktop shows what plays** (PLY-11): title, artist, album, cover or a picture of the film, length and place. Its media controls, media keys, headphones and `playerctl` play, pause, jump, go to the next file and the one before, and change volume, speed and repeat. A click on them brings the film to the front. They go when the film is closed. Linux only so far, through MPRIS.
- **`Shift+N` and `Shift+P`, or two buttons, go to the next file and the one before** (PLY-07), in the order of the names, songs to songs and films to films. The buttons are in the small player too. In the quick preview the keys choose the next file of the folder.
- **The menu has "Repeat" and "Go on with the next file".** Without them a film stops at its end, as before.
- **Checked:** `cargo xtask check`; tests that talk to it over D-Bus as a desktop does; and the running app with `playerctl` on a bus of its own, in dark and light, with files made for it: every command, the cover, repeat, going on in a tab and in the small player, and that nothing is left after closing.
- **Not checked:** the panels of real desktops, real media keys and headphones, films and songs of the user. Windows and macOS have no such controls yet, planned for M10.
- **Left open:** a compositor without a panel needs `playerctl` bound to its media keys, as for every player.

### 2026-12-28: The small player (M7, part 5 of the player)

- **`I` or a button lets a film go on in a corner** (PLY-06) while folders are opened. The card is pulled anywhere in the window by its title, where it stays until Onyx is closed. It has the usual controls, and songs show their cover. Its frame is coloured while it has the keys, and Escape gives them back to the files.
- **Each film has a tab.** The one it came from says where it is now; from the sidebar or the quick preview it gets one behind. The card, `I`, that tab, and opening the file again all bring it back. Closing the card or the tab ends it.
- `T` and `F` work from there as well, and go back to the corner. Another film that is made small takes its place, and the first waits in its tab.
- **The sidebar no longer has a second player** for a film that is in a tab. It says so, as for texts. A film that plays in the sidebar goes on where it is when it is opened.
- **Checked:** `cargo xtask check`, and the running app in dark and light with files made for it: from a tab, from the quick preview, a song with a cover, pulled over the sidebar, and a film that goes on after a new start.
- **Not checked:** real films, a real screen, Windows and macOS.
- **Left open:** cards of running jobs lie above it in the lower right corner. Its size is fixed.
- **Films and songs go on where they were left** (first half of PLY-08), also after the next start, in a tab, on the card and in the sidebar. `films.json` in the settings folder has the last 500. The first 3 s and the end do not count, and a film of another length with the same name begins at its beginning. Renamed files keep their place.
- **The toolbox of a talk follows the hand** while it is dragged, and glides to the nearest of its six places when it is let go.

### 2026-12-27: Covers, small pictures and subtitles (M7, parts 3 and 4 of the player)

- **Songs show their cover** (PRV-07): the one in the file, or the picture of the album beside it.
- **The bar shows a small picture** of the place under the pointer (PLY-03), above the chapter and the time. Not in players that are too low for it.
- **Subtitles** (PLY-05) from the film and from files beside it. `C` or a button turns them on and off, and the menu lists them with their language. `+` and `-` change the size, `O` and `W` how strong the letters and their ground are. They move up while the controls are there, and signs stay at the top. The choice holds for the next film, until Onyx is closed.
- `chardetng` is new, to read old subtitles that are not UTF-8.
- **Checked:** tests, also with the real `ffmpeg`, and the running app in dark and light with files made for it: both kinds of covers, subtitles as text, as pictures and in a file, small pictures in a tab and in the sidebar, the menu.
- **Not checked:** real films and songs, subtitles of DVDs and of the television.
- **Left open:** colours of subtitles are not shown, and elaborate ASS styles are simplified. Subtitles made of pictures begin with the next words after a jump. In very large films the words of the end are there only after all of the file was read.

### 2026-12-27: The player (M7, first two parts)

- **Films and music play in Onyx** (PRV-08, PLY-01 to PLY-04, PLY-06): in tabs, on the card of the quick preview, and in the sidebar. Whatever the installed FFmpeg can read. Without it, the usual app opens them.
- **When it begins:** at once in a tab and on the card. The sidebar, and tabs from the last time, show the first picture and wait. Only one film is heard at a time.
- **Keys as on YouTube:** `K` and Space, `J` and `L`, arrows, `M`, `0` to `9`, `,` and `.` for single pictures, `<` and `>` for the speed, `T` and `F`. Space or the mouse, held, plays twice as fast. A click pauses, two clicks fill the screen, and the wheel on the loudspeaker turns the volume. All are in the list of shortcuts.
- **The bar** is cut into chapters, and says the time and chapter under the pointer. The film follows while it is dragged. The menu has the speeds and the sound tracks.
- **Theatre and full screen** show the same film without a break. Escape goes back. A command for something else brings the window back too.
- The buttons and the pointer leave after 3 s, except for music. The screen stays on while a film plays.
- **Safety:** `ffmpeg` gets only the open file, and on Linux with `bwrap` neither the network nor other files.
- `cpal` is new, for the sound ([0015](../decisions/0015-ffmpeg.md)). It needs `libasound2-dev` to build on Linux.
- **Found on the way:** GPUI drew a window without the focus only 30 times in a second. That is turned off, since films stuttered.
- **Measured** (virtual screen, drawn by the processor): 1080x1920 at 60 in a small window, 824 pictures shown and 1 dropped. The loudspeaker of the system was used, with a very quiet film.
- **Checked:** `cargo xtask check`, and the running app in dark and light: tab, card, sidebar, music, a high film, a broken one, the menu, chapters, theatre, and full screen under niri, also when niri ends it. The logic compiles for Windows and macOS.
- **Not checked:** the real screen and graphics card, sound by ear, real films, an hour in one piece, 4K, and running on Windows and macOS.
- **Left open:** covers, small pictures on the bar, subtitles, the small player, the next file by itself, going on where a film was left, even volume, HDR. A film whose name says nothing is not recognised. FFmpeg from Flatpak is not looked for.

### 2026-12-27: Tables, and LibreOffice from Flatpak (M7)

- **One table for spreadsheets and texts with values** (PRV-11, PRV-12): `.xlsx`, `.xls`, `.xlsb`, `.ods`, `.csv`, `.tsv`, `.tab` and `.psv`, in the sidebar, on the card and in tabs. Spreadsheets no longer need LibreOffice.
- **The view** has letters above the columns and the numbers of the rows at the side. A first row with titles stays at the top. A click on a letter sorts, up, down, and back. Columns can be made wider, and two clicks on their edge fit them. Below, the chosen cell is shown in full, with a button to copy it. Ctrl+F finds, `N` goes on. Sheets are chosen below, or with Alt+Page Up and Alt+Page Down.
- **Texts:** the sign between the values and the encoding are found out. "Edit as text" opens the editor in a tab, and the table follows what is saved there.
- **Spreadsheets:** numbers of `.xlsx` look as in Excel (currency, percent, thousands, digits), dates are written as 2026-12-27. "Show as pages" lets LibreOffice draw it, with a way back. If a file cannot be read, this is what is shown.
- **Safety:** spreadsheets are read only by the helper, and the app checks what comes back. At most 12 million cells and 64 MB of text are taken; the view says when there is more.
- **LibreOffice from Flatpak** is used if there is no other, with `--sandbox` and nothing but its one folder.
- `calamine` and `csv` are new, see [0018](../decisions/0018-tables.md).
- **Measured** (debug build): a CSV with a million rows (47 MB) is there within 5 s, a workbook with 500,000 rows of 8 columns (34 MB) in 3 to 4 s. After 0.6 s it says that the table is being read.
- **Checked:** unit and view tests, and the running app in dark and light: sidebar, card and tabs, sorting, finding, sheets, both ways back, locked `.xlsx`, `.xls` and `.ods`. LibreOffice from Flatpak turned slides into pages, in a trial installation.
- **Not checked:** files written by Excel itself, Windows and macOS.
- **Left open:** in `.xls`, `.xlsb` and `.ods` numbers are plain, without currency or percent. Colours, merged cells, charts and formulas are not shown. Only one cell can be copied at a time.

### 2026-12-27: Slides and office documents (M7)

- **Slides, texts and tables of office programs open in Onyx** (PRV-12, PRV-15): `.pptx`, `.ppt`, `.odp`, `.docx`, `.doc`, `.odt`, `.rtf`, `.xlsx`, `.xls`, `.ods`, and their templates. The installed LibreOffice makes a PDF of them, so everything that PDFs can do works, also finding and presenting. They are only looked at.
- **In a tab and on the card** the pages are made at once. It says so, and "Stop" ends it. The sidebar shows the picture in the document and "Show its pages". What was made is there at once the next time, also in the sidebar.
- **Tables** have one page for each sheet, or sheets of paper if they are very long.
- **Notes** of `.pptx` and `.odp` stand in the speaker view, below the next slide. Hidden slides are left out.
- **Small pictures** come from the document, or show its first page once that was made.
- **Without LibreOffice** Enter opens the usual app, and the preview says what is missing.
- **Safety:** LibreOffice gets a copy, a new profile without macros, and on Linux with `bwrap` neither the network nor other files. See [0017](../decisions/0017-libreoffice.md). `zip` and `roxmltree` are new, and are used only in the helper.
- **Measured:** 0.8 s for a few slides, 10 s for a table with 20,000 rows, and twice that until it stands on paper.
- **Checked:** `cargo xtask check`, and the running app on dark and light: slides, tables of 60 to 20,000 rows, a document with a password, stopping, no LibreOffice, one without `bwrap`, and a talk with notes. Nothing was left running or in `/tmp`.
- **Not checked:** notes written by PowerPoint itself, large real documents, and running on Windows and macOS.
- **Left open:** a broken `.doc` may show up as strange letters, since LibreOffice takes it for a text. The LibreOffice from Flatpak is not found. A small picture in a folder follows a document that was just made only later.

### 2026-12-27: Presenting (M7)

- **PDFs are presented** (PRV-14): F5 or a button begins with the page in sight, in full screen. It works from a tab, the sidebar and the card, and ends where the reader then goes on.
- **Keys:** arrows, Space, Page Up and Page Down, Home and End, a number with Enter. `B` and `W` empty the screen, `L` is a laser, `G` shows all slides, `F` turns full screen on and off, Escape ends. A click goes on, the right button back, the wheel both ways. Links work.
- **A toolbox** floats over the slides at the bottom left while the pointer is near. Its handle is dragged to another corner, or clicked to go to the next one (`M`). In the speaker view the same tools are always at the bottom.
- **Drawing:** pen (`D`), eraser (`E`), text (`T`), and line, arrow, rectangle and ellipse (`R`), in six colours and three widths. Shift makes shapes even. Ctrl+Z and Ctrl+Y, `C` clears the slide and Shift+C all. Drawings stay on their slide as long as the document is open, also for the next talk, and are never saved. While drawing, a click does not go on.
- **The laser** is half as large and has a tail that fades. It hides the pointer. Escape first puts a tool away.
- **Slides beside** (`S`): on the left, below, or hidden. With a speaker view they are only there. They and the grid show the drawings as well.
- The place of the toolbox, the colour and the rest are remembered until Onyx is closed.
- **Speaker view** (`P`, and by itself with two screens): the slide, the next one, the time since the start, which can be stopped and set back, and the clock. The grid and a typed number are then seen only there. `X` swaps the two windows.
- The slides beside the current one are drawn in advance, and the old one stays until the new one is there. The pointer hides after 2 s. The screen stays on. A file that changes is followed.
- **Checked:** `cargo xtask check`, and the running app: one and two virtual screens on X11, and full screen, the pointer and real keys in a niri of its own on Wayland. niri was seen to be asked to keep the screen on.
- **Not checked:** how fast slides with hundreds of drawings are, two real screens, a remote control, GNOME and KDE, Windows and macOS.
- **Left open:** on Wayland an app cannot choose the screen for a window, so one of the two may have to be moved by hand. On X11, GPUI takes several monitors for one screen, so the speaker view opens only with `P`. Notes come with the slides of task 9. The screen is kept on only on Linux; elsewhere just the computer.

### 2026-12-27: PDFs (M7)

- **PDFs open in Onyx** (PRV-06): in tabs, in the sidebar and on the card. All pages lie one below the other (`A`), or there is one (`S`), or two side by side (`D`). One and two are turned with the arrow keys, and by the wheel at their end. They are zoomed to the pointer with Ctrl and the wheel, a pinch, `+` and `-`. At first they take a bit less than the width; `0` goes on to the full width and to a whole page, `1` is the real size.
- **The view** goes up to the edges of the tab or the sidebar, with its buttons at the top.
- **A panel** (`P`) has small pages, or the outline if there is one. Each small page is as high as its page needs. The panel takes only a part of the width, and less in the sidebar. Ctrl+G goes to a page.
- **Text** is chosen with the hand, two clicks take a word and three a line, also over many pages, and Ctrl+C copies it. Ctrl+F finds words in all pages; `N` and Enter go on. Links show where they lead and open on a click.
- **A password** is asked for where the document would be. It is not kept.
- **Small pictures** of PDFs show their first page (part of PRV-09).
- A file that changes is read again, at the same place.
- Only pages in sight and those beside them are held. With 1000 pages the app took 280 MB while paging, and 268 MB with 10. Very close, only the part in sight is drawn sharply.
- A document has a helper of its own, which keeps it open between questions and rests after 20 seconds.
- Not done: turning pages, forms, notes. Outside Linux each question starts a new helper, so finding through many pages is slow there.
- **Checked:** `cargo xtask check`, compiling the logic for Windows and macOS, pictures on dark and light, and the running app with documents from LibreOffice (one with a password) and one of 1000 pages, and one with pages of very different sizes.
- **Not checked:** large scans, documents in Chinese or Japanese, a touchpad, and running on Windows and macOS.

### 2026-12-27: Texts, Markdown and bytes in the preview (M7)

- **Texts are changed where they are shown** (PRV-04): in the sidebar and on the card of the quick preview, with buttons for undo, save, find and a tab. Escape gives the keys back to the files, or to the card.
- **Nothing typed gets lost:** when another file is chosen, or the sidebar, card or folder is closed, a text with changes moves into a tab behind, with everything that can be undone. Opening the file in a tab takes the text over from the sidebar. A file that is open in a tab is only looked at in the sidebar, with a button to that tab.
- **Markdown is a page** (PRV-05, GFM) in the sidebar, on the card and in tabs. A button or Ctrl+Shift+V turns it to its source and back. Tasks can be ticked. "Edit as text" goes right to the source.
- **A page is quiet to read:** its text is dim, and headings, bold, italics, code and links stand out. Links tell their address under the pointer. The whole area scrolls, with the scrollbar at its side, fades at its edges, and half a screen of space at the end, as in the editor.
- **Images on this computer are shown at once.** Those from the web wait until "Load images" is pressed, for each file, until Onyx ends. They come through the installed `curl` ([0016](../decisions/0016-curl.md)).
- **Links** open web pages in the browser, folders and files that Onyx can show in tabs, and of anything else only its folder. They never start a program.
- **Bytes** (part of PRV-10) are shown of files that nothing else can show, and of others on a click.
- **Left open:** no outline of a page. Two sidebars, or the sidebar and Geode, can have an editor for the same file; then the notice about changes from outside protects it. Of bytes only the first 16 MB are shown.
- **Checked:** `cargo xtask check`, compiling the logic for Windows and macOS, pictures on dark and light, and the running app: a page with an image beside it and one from the web, changing its source in the sidebar and choosing another file, the card, and the bytes of a program.
- **Not checked:** very large texts and pages, a slow server, and running on Windows and macOS.

### 2026-12-27: Quick preview, and pictures in tabs (M7)

- **Space shows what is chosen** on a card over the window (PRV-02): pictures, the beginning of texts, and what is in a folder. The arrows go on to other files, and the choice in the folder goes along. Space or Escape puts the card away, Enter opens the file. While a name is being typed to find it, Space still belongs to the name.
- **Pictures open in tabs** (PRV-13, so far for pictures; texts did so before). The arrows go through the pictures of the folder, by name, and the tab says which one of how many it is. `+`, `-`, `0`, `1` and `R` zoom and turn the view; the file is never changed. Ctrl+Enter opens files behind, as it does with folders. A file has one tab in a pane. Tabs follow files that are renamed, and return at the next start.
- **Onyx is one of the apps** in "Open with" and the properties, and the usual one for pictures and texts. Making another app the usual one sends files of that type there. What was chosen is kept in Onyx's own settings.
- **Geode** shows pictures in its passing tab too.
- **Left open:** full screen, which comes with presenting. GIFs stand still, and there is no slideshow and no copying of a picture yet. The arrows in a tab go by name, also if the folder is sorted otherwise.
- **Checked:** `cargo xtask check`, compiling the logic for Windows and macOS, pictures on dark and light, and the running app: the card with a photo of 12 megapixels, turned and zoomed, a text, a PDF and a folder, pictures in a tab also in a small window, and the list of apps.
- **Not checked:** a pinch and two fingers on a real touchpad, photos from a real camera, a network drive, and running on Windows and macOS.

### 2026-12-27: A sidebar beside the files, with preview and properties (M7)

- **A sidebar in the folder tab** (PRV-01) comes with the first choice. The button at the right of the path bar and Alt+P switch it for all folders, and so does the setting under Files. Its edge can be dragged, two clicks on it give the usual width, and dragging it far in closes it.
- **Tabs, as the user wished** after seeing a first version: Preview, then the pages of the properties dialog: General, Permissions, Checksums and Details. They are the same pages, so permissions are changed there too, with Apply and Reset while something is set up. The tab stays from file to file. Folders have no preview: what is in them is on top of General. In a wide sidebar the tabs have words.
- **Pictures** can be looked at closely (part of PRV-03). They start as a whole. The wheel, a pinch, Ctrl with two fingers, two clicks or the buttons come nearer, and the hand or two fingers move them. Sharper pixels are read when they are needed.
- **No click goes astray:** it slides in only when no second click can follow, and two clicks open a file only if both hit the same one. It stays away where the files need the room.
- **The details of files** (PRP-10) are now read by a helper process too, since one click is enough to read them ([0013](../decisions/0013-decoding-process.md)).
- **Beside the files, folders are added up only on "Calculate"**, and of more than 200 chosen files only the number and size are said. Otherwise each click could keep a drive busy.
- **Left open:** other types than pictures and texts have no preview until their tasks come. Pictures are read with up to 4096 pixels along a side, so larger ones are not quite sharp at 100 %. Permissions that were set up and not applied are forgotten when another file is chosen. Dragging the edge in until it closes leaves it at its least width when it is opened again.
- **Checked:** `cargo xtask check`, compiling the logic for Windows and macOS, pictures on dark and light, and the running app: a photo of 12 megapixels at every step, a drawing, a text, a PDF, a folder, all files at once, and each tab. An earlier version showed a file from before when it was opened again, which is fixed and has a test.
- **Measured** with `draw` in a release build, with 100 000 files: holding an arrow key takes 0.8 to 2.1 ms a frame, and 5 ms at worst. A frame at 144 Hz has 6.9 ms. The sidebar itself was not part of it; it reads only when the key rests.
- **Not checked:** a pinch and two fingers on a real touchpad, photos and films from a real camera, a network drive, and running on Windows and macOS.

### 2026-12-27: Pictures show themselves in place of an icon (M7)

- **Tiles and rows** show small pictures of images (PRV-09), except in the lowest rows. Only what is in sight is read, and given up when it scrolls away.
- **The store is that of the desktop,** `~/.cache/thumbnails`: Onyx uses what other programs made, and they use its pictures. Nothing is kept there about files on drives that can go or are encrypted, or in memory such as `/tmp`.
- **Setting** under Files: only on this computer (the usual), everywhere, or never.
- **Left open:** PDFs, films, HEIC and AVIF. The tree of Geode keeps its icons. While tiles change their size, the icons show for a moment.
- **Checked:** `cargo xtask check`, the code of GNOME, which found all 22 pictures that Onyx had stored, and the running app: a mixed folder as list and tiles, and 1000 photos with 12 megapixels. Their first screen was full about 2 s after the start, and the app went from 255 to 264 MB while scrolling through 25 pages.
- **Measured** with `draw` in a release build: rows take as long as before (0.7 ms). Tiles take 1.6 instead of 1.2 ms, and 2.9 instead of 1.8 ms when a page of new pictures comes. A frame at 144 Hz has 6.9 ms.
- **Not checked:** a network drive, an encrypted drive and a USB stick, Dolphin, and running on Windows and macOS.

### 2026-12-27: Unknown files are read safely (M7)

- **A helper process** reads pictures for the app: PNG, JPEG, GIF, WebP, BMP, TIFF, ICO and SVG. It has a limit of memory and time, and on Linux no files, network or programs ([0013](../decisions/0013-decoding-process.md)). Nothing in the app shows its pictures yet.
- **`Previews`** is the queue: files that were opened first, then what can be seen, then the rest. One helper is kept free for opened files. Dropping an answer cancels it. A file that failed is not tried again until it changes or is opened. Helpers without work end after 10 seconds.
- **Pictures** are turned as the camera says. Drawings load nothing from outside, and their text is drawn with the installed fonts.
- **Left open:** AVIF, colour profiles, and pictures with more than 512 MB of pixels. The details in the properties (PRP-10) still read in the app (moved later the same day).
- **Checked:** `cargo xtask check`, 18 280 pictures and drawings of this computer without a failure, a few of them by eye, and 13 files made to do harm.
- **Not checked:** photos from a real camera, photos for printing (CMYK), and running on Windows and macOS, for which it only compiles.

### 2026-12-27: Prototypes for the preview (M7)

- **Planned** with the user: [M7](../plans/m7-preview.md) and its [player](../plans/m7-player.md).
- **Decided** after trials: a process of its own for decoding ([0013](../decisions/0013-decoding-process.md)), `hayro` for PDFs ([0014](../decisions/0014-hayro.md)), the installed `ffmpeg` for films ([0015](../decisions/0015-ffmpeg.md)). Nothing of it is in the app yet.
- **Checked:** 1441 pages against Poppler, hostile files in the helper, slides through LibreOffice, and the cost of uploading pictures on both graphics cards.
- **Tried by the user** on a real screen: a film plays as in VLC, with a rare hitch. It comes from the uneven clock of the sound card, which the player has to smooth.
- **Not checked:** the smoothed clock in a real window. It was only calculated.

### 2026-12-27: Tabs on top of the properties, and a page with details

- **The dialog has a new form**, after a picture of the user: tabs across the top, then icon and name, then the lines with their labels at the right. The tabs look like the choice in the sidebar of Geode, with a mark that slides, and have words beside the icons. Cancel and OK are at the bottom of every page and replace Reset, Apply and the cross. OK applies a change of permissions and closes, and waits while a number is only half typed.
- **Details** (PRP-10) is a new page: size and camera data of pictures, tags and length of music, size and length of films, pages and author of PDFs, lines and words of texts. Below that are the MIME type, the inode and the hard links.
- **Left open:** the name cannot be changed in the dialog. A film that was filmed upright is shown with the size as it is stored. Office documents say nothing yet.
- **Checked:** `cargo xtask check`, files made byte by byte, also cut off in many places, pictures on dark and light, real JPEG, MP3 and PDF files, and the running app: every tab, and a change of permissions with OK and its undo.
- **Not checked:** photos and films from a real camera, and running on Windows and macOS.

### 2026-12-26: Properties, permissions and drives (M6)

- **Properties** open with Alt+Enter or from any menu, for one item or many. What differs is called different. Folders are added up while the dialog is open.
- **Permissions** are changed with switches or a number, also of everything in a folder, with separate rules for files and folders. A line in a switch means: leave as it is. It is a job like copying, so it can be stopped and undone, and what failed is listed by name.
- **Checksums** (SHA-256, BLAKE3, MD5) are compared with one that is pasted.
- **The usual app** for a type is chosen from the properties. Only the lines about that type change in `mimeapps.list`.
- **Drives** that are not mounted are in the sidebar. A click mounts and opens them, or asks for the passphrase. A button and Ctrl+E eject the whole device. Nothing is forced. Tabs go home when their drive goes, also when it was unplugged.
- **Decided:** UDisks2 over D-Bus ([0012](../decisions/0012-udisks2.md)).
- **Checked:** `cargo xtask check`, pictures on dark and light, and the running app: every page of the dialog, a change in a folder and its undo, the usual app in a `mimeapps.list` of its own, and drives with a pretended UDisks2: mounting, a wrong and the right passphrase, a drive in use, ejecting.
- **Not checked:** real USB sticks and encrypted drives, and running on Windows and macOS.

### 2026-12-26: The history of a file or folder, and the last gap in merging

- **"Show history"** in the menu of files and folders, in the tree of Geode and by Ctrl+Shift+H, opens the commits that changed it, with the chosen commit beside them. A file is followed through its older names, and each commit begins at that file. The tab returns at the next start. This completes GIT-02.
- **Fixed, could lose files:** a merge or a stash could still replace an ignored file, where git moves new files into a folder that was renamed, or writes to a name such as `a~HEAD`. Git is now asked beforehand where it would write.
- **Fixed:** aborting a merge left changes of the other side in a file that was renamed here.
- **Checked:** `cargo xtask check`, the hostile repository, 72 more random walks with folders that move, nothing lost, pictures on dark and light, and the running app in both modes.
- **Not checked:** running on Windows and macOS, and an older git, which cannot tell where it would write.

### 2026-12-26: A fast swipe on a touchpad scrolls further, and runs out

- **Acceleration:** slow fingers move the content exactly as far as they go, and faster ones up to three times as far. The numbers are in `wheel/touchpad.rs`.
- **Running out:** after a fast swipe the content goes on and slows down for about a second. Slow fingers stop it right where they are. Another swipe, a click or a key ends it.
- **Only on Linux,** since macOS and Windows do both themselves, and not for fingers on a touchscreen.
- **Left open:** fingers that only rest on the touchpad do not stop it, because GPUI does not tell about them. On X11 a touchpad looks like a wheel to GPUI, and is then smoothed instead.
- **Checked:** `cargo xtask check`, tests with pretended swipes, and a film of the running app in a niri of its own with a pretended touchpad, once fast and once slow.
- **Not checked:** how it feels on a real touchpad.

### 2026-12-26: The wheel scrolls smoothly

- **Each notch of a mouse wheel** is spread over about a fifth of a second, in everything that scrolls: lists, pages, diffs, the editor, menus and dialogs. More notches add up without a jerk, and turning back acts at once. It happens in one place, `smooth_wheel` in `onyx-ui`. Touchpads were smooth already and are left alone, and so is everything for people who asked for less motion.
- **Left open:** the terminal moves by whole lines, one after the other instead of three at once. Keys that lead to a place outside of the view, such as Page Down, still jump there.
- **Checked:** `cargo xtask check`, tests of the movement, and a film of a real wheel over the file list and an open text in the running app.
- **Not checked:** how it feels on a real screen at 144 Hz, and running on Windows and macOS.

### 2026-12-26: Colours that tell local and server commits apart

- **Lines in the history** have the colour of what they belong to: what is checked out, another branch here, `origin`, or another server. Before, a colour only told neighbours apart. Names, also in the card, have the colour of their line instead of grey, and tags are amber.
- **Open:** the colour of a line comes from the names on it, so the short piece from a merge down to the first named commit still has the colour of a line without a name.
- **Checked:** `cargo xtask check`, pictures on dark and light, wide and narrow, and the running app on dark.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Fetch, pull and push above the changes

- **Buttons with icons** to fetch, pull and push are beside the branch, in the sidebar of Geode and in the tab of a repository in Onyx. The tooltip says how many commits it is about. While one runs, it is the button that stops it. They are the same as in the status bar.
- **A long branch name** is cut there, so that the buttons always have room.
- **Checked:** `cargo xtask check`, a test against a server in a temporary folder, and the running app in both places on dark.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: A merge test that failed now and then

- **`a_merge_is_offered_finished_and_aborted`** read a file while git replaced it, when there is none for a moment. It takes that for an empty file now, and waits for the right one.
- **Checked:** the tests of the app.

### 2026-12-26: A card about each commit

- **Resting on a commit** in the history opens a card on the right of the list, in Geode and in the tab. It has the format of VS Code, as the user asked: author with address, the time below, the message, all names, how much it changes, its number to copy, and its page on GitHub or GitLab if a server has it. Lines that were wrapped by hand are joined. It stays while the pointer is on it, and goes with a click, a key or scrolling.
- **From one commit to the next** the card slides, changes its height, and fades from the old words to the new ones.
- **The number of commits** above the list is gone. Only a failure to read the history is still told there.
- **Checked:** `cargo xtask check`, tests with the pointer, and the running app in both places on dark.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Icons for the parts of the sidebar in Geode

- **Files, Changes and History** are icons with tooltips over the whole width of the sidebar. A mark on the line below them slides to the one in front.
- **Two lines:** below these icons, and above Settings, there also in the explorer. The lower one is level with the line of the status bars.
- **Checked:** `cargo xtask check`, pictures on dark and light, and the menu with its tooltips in the running app.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Names of changed files have the whole row

- **No empty room** is kept any more for the buttons that stage and discard a file. They stand over the end of its name, and only while the pointer is on the row. The name does not move when they come.
- **Checked:** `cargo xtask check`, and pictures of the row below the pointer on dark and light.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: A switch between Onyx and Geode

- **A switch with both logos** is in the head of the sidebar, with the button that hides the sidebar on its right. While the sidebar is hidden, both are before the first tab. The cross that led back to the explorer is gone.
- **The name** beside the switch has its logo again, and the letters of the brand instead of the interface font. A sidebar that is too narrow for it shows the logo alone.
- **The folders in Geode** are in a menu at the top of its sidebar, and no longer in the explorer. It also offers folders that were closed, any other, and closing. Closing with the middle button is gone with the list.
- **Switching** slides the sidebars, and the one that leaves shrinks and fades. GPUI cannot scale, so only its box and words get smaller, not its icons and rows. Meanwhile the panes fade out and in. From folder to folder in Geode, both fade. Keys and clicks act at once, and switching back halfway turns the movement round.
- **Checked:** `cargo xtask check`, pictures on dark and light, and a film of the running app in a display of its own.
- **Not checked:** how smooth it is on a real screen at 144 Hz, and running on Windows and macOS.

### 2026-12-26: Git, everything together

- **Fixed, could lose files:** git replaces ignored files without a word when switching, merging, aborting a merge, or getting a stash back. Putting changes aside could even delete a whole repository that stood where a known file was. All of these now stop and name what is in the way.
- **Fixed in staging:** known files in ignored folders can be staged, and "Stage all" leaves other repositories alone.
- **Fixed in what is said:** a stash that is all back is not called incomplete, and there are plain sentences for a stash without any commit, a repository that cannot be read or is gone, and a file that may not be read. Paths cannot mislead with hidden characters. Long sentences wrap.
- **Fixed in the list:** Ctrl+Z works when no change is left, and the buttons for all files are off without any.
- **Checked:** all [exit criteria](../plans/m4-git.md#exit-criteria) of M4. 64 odd repositories, about 72 random walks of 40 actions with nothing lost, and about 40 of the repositories in the running app. Parts of a file committed there with hooks and with SSH and GPG signatures that git accepts. In a hostile repository nothing ran, where an ordinary git runs 14 programs. The [measurements](../plans/m4-git.md#measured) are in the plan.
- **Not checked:** a day of real work, a real hosting service, and running on Windows and macOS.
- **Left open:** the list is in the [plan](../plans/m4-git.md#still-open). One case there can still replace an ignored file: a merge that adds to a folder which was renamed.

### 2026-12-26: The graph as in VS Code

- **Narrow:** lines are closer together and thinner, with round curves where branches leave and come back. The user asked for it.
- **No empty columns.** When a line ends, those to its right move over. Before, each stayed in its column. A line to something that was merged is always a new one, in the colour of any that leads there already.
- **No lines between commits** any more.
- **Checked:** `cargo xtask check`, cases drawn by hand, random histories, and the running app on dark and light, in the page and in Geode.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Pull, push and merge with servers

- **Pulling only moves forward.** If both sides have commits, it says how many and offers a merge.
- **A merge that stopped** has a line above the changes. It counts the conflicts, opens a terminal, commits the merge once they are solved, or aborts it after a question. Solving conflicts is left to an editor or a terminal.
- **Aborting keeps what is not of the merge,** also what was staged meanwhile. Git alone would throw that away.
- **A new branch** is pushed after a look at the server and its address. A push that is refused offers to fetch. Nothing is ever forced.
- **A login that git cannot ask for,** or a server that SSH does not know, is said in plain words and leads to a terminal in the repository. If a server has another key than before, the warning of SSH is shown as it is.
- **Stopping** also ends the programs that git has started for the server. One that waited for a silent server went on before.
- **Checked:** `cargo xtask check`, and an SSH and an HTTPS server on this computer with keys and settings of their own: publish, fetch, pull, a refused push, a merge with and without conflicts, abort, push, stop, a locked key with and without a window that asks, no key, a wrong password, an unknown and a changed server, no server, no repository. In the running app on dark and light: the questions, the terminal in which SSH asks, and stopping.
- **Not checked:** a real hosting service, and running on Windows and macOS. Work with a server cannot be stopped on Windows; it goes on to its end.
- **Left open:** if git speaks another language, a wrong password over HTTPS is shown in its own words, without the offer of a terminal.

### 2026-12-26: New files that are there when a stash comes back

- **One sentence** says how many new files were left alone because something is there already, and that everything else is back. Their names are below it. Before, git said the same line for each.
- **A conflict at the same time** is named too. Git does not mention it then.
- **Any other failure** beside it still shows the words of git as they are.
- **Checked:** `cargo xtask check`, 200 such files together with a conflict against real git, and the running app.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Long notices

- **What a notice says** below its title lies in a darker or lighter box of its own, which scrolls after about ten lines. Several notices share half of the height of the window, so their buttons stay in reach. The list of the bell does the same.
- **Checked:** `cargo xtask check`, pictures, and the running app on dark and light with forty lines from git.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Branches and stash

- **The branch** stands above the changes and the history. It opens a list of branches, those on servers, and tags, with a search that also names a new branch. Branches can be renamed and deleted there.
- **Switching is never forced.** Git refuses if a changed file is in the way, and the message names it. Commits that are in no branch are not left behind.
- **Deleting a branch** with commits that nothing else has asks first, and lists them.
- **Putting changes aside** has a list of its own beside the branch, with the diff of each. Getting them back keeps them in the list, and dropping them asks first.
- **Unsaved text** in an editor asks before git changes files: save first, go on without, or do nothing. That holds for pulling too.
- **Checked:** `cargo xtask check`, and the running app on dark and light, in the page and in Geode: both lists, the diff of a stash, the questions before dropping and before deleting a branch, a new branch and the way back, and unsaved text that was saved and put aside.
- **Not checked:** running on Windows and macOS.
- **Left open:** changes are not put aside if a submodule brings programs of its own, because git would run them. The message names the submodule.

### 2026-12-26: Amending and discarding

- **Amending** is a checkbox below the message. It shows the message of the last commit, and keeps the one for the next commit apart. It is refused if another commit is the last one by now, and asks first if the commit is on a server.
- **Discarding** has a button on each changed file and one for all, and the delete key. Changes go to the trash, git writes what is staged in their place, and one undo takes back both, also with Ctrl+Z in the list. Without a trash it asks before anything is lost.
- **Hooks:** what they say is shown also when the commit passes.
- **Fixed:** unstaging the last line of a file without a last line break could take the break off the line above, with `diff.context` at 0. It touched only what is staged.
- **Found by the data safety list:** git leaves half a file on a full drive. Originals are now finished out of sight, see [data safety](../architecture/data-safety.md#discarding-changes).
- **Checked:** `cargo xtask check`, pictures on dark and light, and the running app: amending, the question about a commit on a server, a hook that lets a commit pass, discarding by mouse and key, and undo.
- **Not checked:** running on Windows and macOS. The full drive was tried by hand with git alone; the test limits the size of files instead.
- **Left open:** discarding single hunks is not planned for M4.

### 2026-12-26: Buttons with room around them

- **Every button** has a larger box around the same icon or words: 24 px in rows and bars instead of 19, 28 in toolbars and cards instead of 22, 32 in dialogs. That includes the hunk buttons, the window buttons and the choices between a few options.
- **The status bar** is 28 px high instead of 24, to have room for them.
- **The hand** shows over whatever acts at one click, and the arrow over what is switched off.
- **One place** makes them, `icon_button` and `word_button`, and `cargo xtask rules` refuses others.
- **Checked:** `cargo xtask check`, pictures on dark and light, and the running app: the pointer over buttons that are on and off, and a hunk staged by a click near the lower edge of its button.
- **Not checked:** running on Windows and macOS.

### 2026-12-26: Staging hunks and lines

- **Each hunk** of the current changes has a button that stages it or takes it back. It appears with the pointer or when the keys get there. Files without lines have one for all of the file.
- **Chosen lines** can be staged as well. Ctrl and a click adds lines or takes them away, also on the other side of two columns. Shift with the arrows chooses without a mouse.
- **S stages, U takes back,** then the keys are at the next hunk. The view keeps its place, and the staged part of a file is known apart from the other one.
- **Exact:** a line that was changed is replaced in its place, even if the one above it stays. What nobody has seen is refused, and no file is ever touched.
- **Checked:** `cargo xtask check`, random files with random choices of lines against real git (staged, taken back, and staged to the end, also with Windows line breaks and no last one), a repository full of traps, pictures on dark and light, and the running app with keys and mouse in one column and two.
- **Not checked:** running on Windows and macOS.
- **Left open:** a file whose lines a filter of the repository changes can only be staged as a whole.

### 2026-12-26: Bars in the panes, single new files, and a smaller look

- **Each pane has its own status bar,** and a narrow one leaves out what matters least. The bell is in the pane at the bottom right. This replaces the bar of the window from earlier today.
- **Changes** list every new file instead of its folder. In lists and trees, a wholly new folder now has the dot of other changed folders instead of a U, and ignored files in it have no mark.
- **History** has a slight line between commits.
- **Everything is a little smaller:** letters 15 px instead of 16, rows 28 instead of 32, bars, tabs and menus in proportion. The git lists in the sidebar of Geode are as they were.
- **"Open Git view"** is beside the path and in the menus, where there is a repository. In panes below 240 px the buttons beside the path are left out.
- **Checked:** `cargo xtask check`, pictures on dark and light, three panes beside each other, and the running app: the button, the menu, both parts of the page, the bell, and Geode.
- **Not checked:** running on Windows and macOS, and how long git takes to list a very large new folder that nobody ignored.

### 2026-12-26: Committing, a page for a repository, and a status bar

- **Closing a tab** goes back to the one that was in front before.
- **One status bar** replaces the lines of folders, texts and the tree. It has the branch, changes and distance to the server, fetch, pull and push, items or what is chosen, permissions, place and form of a text, and a bell. See [design system](../architecture/design-system.md).
- **The bell** lists the last thirty notices, until Onyx ends.
- **The page of a repository** is laid out like GitHub Desktop: Changes and History at the left, what is chosen beside them.
- **Geode** has Changes and History as parts of the sidebar, in small rows. One click shows a commit or a file in a passing tab, two keep it. The diff of one file has no list beside it.
- **Staging** whole files, **committing** with hooks and signing, **fetching, pulling and pushing** with progress and stop. A pull only moves forward, a push is never forced. The message is kept for each repository, also after a failed commit and until the next start.
- **Programs of a repository** run only after a clear yes to a list of them. It comes before the first action, also before staging, because filters run there. A new program leads to a new question.
- **Checked:** `cargo xtask check`, pictures of all views, and the running app with a hook and a folder as server: stage, allow, commit, publish, a push that fails, the bell, and passing tabs in Geode.
- **Not checked:** servers over SSH and HTTPS, running on Windows and macOS (the logic compiles for both).
- **Left open:** staging hunks and lines, amending, discarding, branches and stash.

### 2026-12-26: Git in tabs and in the sidebar

- **In the explorer,** Ctrl+Alt+G or a click on the branch opens the repository in a tab: what is not committed above, the history with its graph below. A commit, or the current changes, open in a tab with all files below each other.
- **In Geode** the sidebar has two parts, Files and Git. What is opened from Git has a list of files beside the diff, and choosing another file replaces it. Each folder keeps which part was in front.
- **One tab for each thing.** A commit that is open already is shown, not opened twice. All these tabs return at the next start, and a commit that is gone by then says so.
- **Changes** put staged and other files into one page, with new files that git does not show in its own diffs. The page follows what is done in a terminal.
- **Keys** for files, changes, folding, copying lines and opening the file in the editor. All are in the settings. One column or two is remembered.
- **Safe while hidden:** when Git covers the tree, commands for files leave alone what was chosen in it.
- **Found on the way:** the views painted their own background, over the round corners of the pane. They are now told what they lie on.
- **Checked:** `cargo xtask check`, `cargo check` of the logic for Windows and macOS, pictures of both layouts on dark and light, and both layouts in the running app with keys and mouse, also after a restart.
- **Not checked:** running on Windows and macOS.
- **Left open:** staging and committing are tasks 7 and 8. The history of one folder or file cannot be opened from the app yet. Only whole lines can be copied. Opened from a file in a folder below, a repository that has a tab already gets a second one, since nobody knows its top folder at that moment. Where a long diff scrolls past the bottom corners of a pane, a few pixels lie outside of the curve.

### 2026-12-26: Graph and history

- **The history** of all branches, the current one, a folder or a file is read once, as a stream. A file is followed through its older names. Stashes and notes are left out.
- **The graph** is worked out from commit to commit, with merges of any number of parents and histories that have nothing in common. A branch stays in its column, and lines meet at the commit they lead to.
- **`HistoryView`** is one list for a sidebar and a tab: graph, branches and tags, subject, author, date and id. A narrow one leaves out columns. Search by subject, author, branch, tag or start of an id.
- **Reading again** keeps the place and the chosen commit.
- **Checked:** `cargo xtask check`, `cargo check` of the logic for Windows and macOS, cases drawn by hand and random histories, pictures on dark and light in both widths, and an example window with 100,000 commits, used with mouse and keys. The new tests ran 72 times, six programs at once. Before that, one of them had failed once in 24 runs, because it did not wait for the second commit; the test was wrong.
- **Measured** in a release build with 100,000 commits: git hands over the first ones after 0.49 s, all after 0.77 s. The view shows the first rows after 0.56 to 0.73 s. Half of the frames and the slowest: scrolling slowly 0.8 and 1.5 ms, by whole pages 1.7 and 2.4 ms. A search takes 13 ms, off the UI thread.
- **Not checked:** running on Windows and macOS.
- **Left open:** no tab shows it before task 6, and its keys are not in the settings until then. The search does not look at the rest of a message. A graph with more lines than fit draws the last ones on top of each other.

### 2026-12-26: Diffs

- **A diff is read into files, hunks and lines,** with renames, permissions, links, submodules, binary files and conflicts. The bytes of each line are kept, for staging parts later.
- **`DiffView`** shows all files below each other, in one column or side by side. The words that differ are marked, code has the colours of its language, and the heading of a file stays in view while its lines scroll. A file of more than 3,000 lines is folded and says why.
- **Nothing in a line is invisible.** Control characters, signs that reorder text, and a line break that only some lines have are written out.
- **Names of changed files** in lists, grids and the tree now have the colour of their mark.
- **Checked:** `cargo xtask check`, pictures on dark and light, and an example window used with the mouse. The counted lines agree with git for all 308 commits of this repository.
- **Measured** in a release build with 50,000 lines, for half of the frames and the slowest: scrolling slowly takes 0.6 and 1.0 ms in one column, 1.1 and 1.9 ms side by side. By whole pages it is 1.7 and 2.6 ms, and 3.0 and 4.2 ms. Colours take about 120 µs for a line, off the UI thread and only for files in sight.
- **Not checked:** running on Windows and macOS.
- **Left open:** no tab shows it before task 6, which also brings the keys. Files that git does not know yet are in no diff of git. Text cannot be chosen and copied. A comment that began above a hunk is not known, so its lines may have the colours of code.

### 2026-12-26: Marks on changed files

- **Lists, grids and the tree of Geode** mark what changed since the last commit: `M` changed, `A` added, `R` renamed, `U` not under version control, `!` in conflict, and a dot on a folder with changes in it. The letters have colours, and screen readers get words.
- **The branch** is at the end of the line below the files, and below the tree in Geode, with the commits to push and pull and a merge or rebase that was stopped: `main ↑2 ↓1 · merging`.
- **One repository is read once,** however many tabs show it. In the running app three tabs and Geode had one thread for it.
- **Nothing waits for git.** Where no `.git` is on the way up, git is not even started. A test lists folders while git takes ten seconds.
- **Folders reached through a link** have the same marks, although git knows them by another path.
- **Checked:** `cargo xtask check`, pictures on dark and light, and the running app while files were changed, committed and a branch was made in a terminal. The new tests ran 12 times, three programs at once.
- **Measured** in a release build with 100,000 files, for half of the frames and 99 of 100: scrolling slowly in a list takes 0.7 and 1.0 ms, and with a mark on every file 0.8 and 1.3 ms. In the grid it is 1.4 and 2.3 ms, and with marks 2.1 and 3.1 ms.
- **Not checked:** running on Windows and macOS.
- **Left open:** a file that git ignores in a folder that is wholly new gets a `U` as well, since git names only the folder. Nothing happens yet when the branch is pressed; that comes with the git tab in task 6. A new repository is noticed when its tab or the window comes to the front, or with F5.

### 2026-12-26: The state of a repository, kept current

- **The status** is understood: branch, distance to the upstream, stashes, what happened to each file, conflicts, and a merge or rebase that was stopped.
- **A feed** follows a repository on a thread of its own, and notices what is done in a terminal. After changes without an end it rests, so that reading takes a fifth of the time at most.
- **On Linux** only folders that count are watched. In Onyx itself that took 186 watches, although there are more than 34,000 folders.
- **Found on the way:** if `.git` of a repository inside another one was deleted, git answered for the outer one. It is now told not to look there.
- **Checked:** `cargo xtask check`, `cargo check` of the logic for Windows and macOS, and the tests 50 times, five runs at once. Both ways of watching are tested on Linux. In real repositories with an optimised build: Onyx itself is read after 36 ms, 30,000 files after 200 ms. No git runs while nothing happens, nor when files are written into `target`.
- **Left open:** the app does not use it yet. What happens inside a submodule, or a change of `.git/info/exclude`, is noticed only with the next other change or a refresh. Sharing one feed between tabs comes with task 3, where the tabs are.

### 2026-12-26: Running git safely

- **`onyx-git`** is new: it finds the installed git and the repository around a folder, and asks it a closed list of questions. The answers are raw so far, and the app does not use the crate yet.
- **A repository cannot run programs while it is read.** A test sets a trap in each of twelve places, checks that an ordinary git springs them all, and that Onyx springs none. Missing objects are not fetched either.
- **Found on the way:** `-c` misses filters with `=` in their name, and `core.worktree=/` lets a repository claim the whole disk. Both are in [0011](../decisions/0011-installed-git.md).
- **Checked:** `cargo xtask check`, and `cargo check` of the crate for Windows and macOS. Each protection against a trap was taken out once, and the tests noticed. The two that stop fetching stand in for each other.
- **Not checked:** versions of git other than 2.56.1, and running on Windows or macOS. On a Mac without the developer tools, `/usr/bin/git` is a stand-in that offers to install them, which must not happen while walking through folders.

### 2026-12-26: Plan for git

- **[M4](../plans/m4-git.md)** has a detailed plan, with a graph, branches and stash, and a layout of its own in Onyx and in Geode, as the user asked. Conflicts and rebasing stay out.
- **[0011](../decisions/0011-installed-git.md)** decides to run the installed git, and to keep a repository from running programs while Onyx only looks at it.
- **Checked:** which programs a hostile repository can start, and how long status and history take in a made-up large one. Both are in the documents. No code was written.
- **Not checked:** older versions of git, Windows and macOS.

### 2026-12-25: Numbers of entries, clearer drives

- **The size column** says how many entries a folder has. Hidden ones count while they are shown. Sorting by size sorts folders by that number. A thread of its own counts, so a slow drive cannot hold up the list, and folders on network drives or waiting to be mounted are not looked into.
- **On Linux** the numbers follow what happens inside the folders, for the first 1000 of them. Elsewhere they are made again when the folder is listed again or the system reports it.
- **Drives** have their icon in a field of their colour, the free space beside the name, and a tooltip with the rest. Amber is the last colour, since it looked like a warning.
- **Checked:** `cargo xtask check`, `cargo check` of the logic for Windows and macOS, the tests of the feed 40 times. In the running app: numbers that changed with files made by another program, hidden files, real drives. Pictures on dark and light.
- **Not checked:** a folder with a real network drive in it.

### 2026-12-25: Strata in bluish zinc

- **Strata** changed from the black and ivory of the logo to zinc with a blue cast, near GitHub, as the user asked. The jade of the logo stays as its accent and gives it a tone of its own. Folders are steel blue, documents grey. Strata Light follows.
- **The logo files** keep their ivory. In the app the logo takes the text colour of the theme, so it is cool there.
- **Checked:** `cargo xtask check`, and pictures of the explorer, Geode and the settings.

### 2026-12-25: The list of geodes folds

- **Open folders of Geode** are in a frame of their own, the same in the explorer and in Geode, from the first folder on. Its heading has the logo, how many there are, and the plus. Pressing it folds the list, which is remembered for the next start. The lines have no logo any more.
- **Its background** lies between that of the sidebar and that of the editor.
- **More room:** the frame has space above it and inside, and its lines are 30 px high. The sidebar is as far from the panes as from the edge of the window.
- **Tabs:** the light below the pointer has the full height of the tab, so it is as far below the words as above them.
- **Fixed on the way:** the last words of a shell could still be missing, when it ended while the screen was drawn. A test now provokes that.
- **Checked:** `cargo xtask check`, pictures on dark and light, and folding with a second start in the running app.

### 2026-12-25: Strata in the colours of the logo, GitHub themes

- **Strata** has the black, ivory and jade of the logo. It is always dark now. Strata Light is a theme of its own, and "Strata Auto" is gone; "System" still follows the desktop.
- **GitHub Dark and GitHub Light** are new, with colours from Primer.
- **VSCode Icons** were left out on the word of the user, after a question about their license, see [decisions](../decisions/README.md#settled-by-the-user).
- **Checked:** `cargo xtask check`, pictures of both looks in the explorer and Geode, and choosing the themes in the running app.

### 2026-12-25: Logos for Onyx and Geode

- **The logo** is a stone with one cut through it, which forms an O. Geode is the same stone opened, with a jade crystal between its halves. The user chose it from three flat designs, after two drawn as shaded gems were turned down. All files are in [assets/brand](../../assets/brand/README.md): mark, name, both together, one colour, symbolic, and app icons for Linux, Windows and macOS. A script writes them from one set of shapes.
- **Checked:** looked at all kinds on dark and light, and the icons down to 16 px. The sizes inside the `.ico` and `.icns` files were read back.
- **In the app** they take the place of the gem: Onyx or Geode at the top of the sidebar, Geode on its start page, its tabs, its list, the toolbar and menus. Standing alone, the crystal has the accent colour. Among icons a logo has one colour.
- **On Linux** `packaging/linux/install.sh` installs the program with its icon and its entry in the menu, which also offers Onyx for opening folders.
- **Checked:** `cargo xtask check`, pictures of the app and the gallery in both themes, a short start of the app, and the installer into a temporary folder.
- **Left open:** the installer was not run for real, so nobody has seen the icon in a dock yet. The programs for Windows and macOS do not carry their icons, since there are no packages for them.

### 2026-12-25: A list of folders in Geode, fades everywhere

- **Open folders of Geode** are a list at the top of the sidebar, since tabs had no room there. Each line has a place for its cross, lights up below the pointer, and names the folder around it when two are called the same. After five and a half lines it scrolls. In Geode it appears with the second folder. The explorer always shows it, as the way back.
- **Hovering** can be seen in the whole sidebar in the light theme: places, tree and settings too.
- **The editor and the terminal fade out** at their edges like everything else that scrolls. This corrects the entry below: the Kit does tell the position, to whoever draws the scrollbar.
- **Checked:** `cargo xtask check`, pictures in both themes, and the fades in the running app, with long lines and in a terminal that looks back.

### 2026-12-25: Menus, fades and the switcher of Geode

- **Menus** have larger icons with more room beside them, an icon in every row, and red for deleting for good. One place in `onyx-ui` draws the rows of all menus.
- **What scrolls fades out** at an edge as long as there is more behind it, like in the cogen app of the user: files, trash, apps, places, tree and settings. The scrollbar no longer draws a column of its own.
- **The switcher of Geode** is one track with the explorer as its first choice, then the open folders. The cross of a folder comes with the pointer.
- **Toolbar of the editor:** 32 px high instead of 40, without a line below it.
- **Fixed:** the light behind a tab below the pointer ran under the edges of the tab on screen beside it.
- **Checked:** `cargo xtask check`, pictures in both themes, and lists, tree, switcher and menus in the running app.
- **Left open:** the text in the editor does not fade, because the Kit does not tell where it is scrolled to.

### 2026-12-25: Several folders in Geode, passing tabs, a smaller toolbar

- **Several folders** are open in Geode together, as tabs below the name in the sidebar. They are there in the explorer too. The plus offers folders that were closed, or any other. Ctrl+Alt+Page Down and Page Up go through them. Everything in them stays alive, so the close button beside "Geode" only leads back to the explorer, and no longer asks. The cross on a tab closes a folder, and asks first if something would be lost.
- **One click** in the tree, or Space, shows a text in a passing tab with a pale, slanted title, and the next one takes its place. Two clicks, Enter, two clicks on the tab, or writing in it keep it. One click on other files does nothing.
- **The toolbar of the editor** has the way to the file on the left, where each folder can be pressed, and on the right saving, searching and a menu for the rest.
- **Fixed on the way:** a test of the tree's feed failed about one time in three, because it took old news for new.
- **Checked:** `cargo xtask check`. In the running app, with a home folder of its own: two folders, a command that ran on in a terminal while the other one was on screen, passing and kept tabs, both menus, and a second start. Looked at pictures in both themes.
- **Not checked:** choosing a folder in the dialog of the system, Windows and macOS.

### 2026-12-25: Geode, and text files that open here

- The user asked for a folder as a workspace, like in an IDE, with a way back to the explorer. It is called **Geode** ([0010](../decisions/0010-geode.md)). The gem in the toolbar, the menu of a folder or Ctrl+Shift+G opens it. The close button beside its name, or the same key, leads back.
- The sidebar shows the folder as a tree with live updates, where files are made, renamed, moved and deleted. Files and terminals open in tabs. Tabs, panes and unfolded folders return with the folder. New crates: `onyx-geode` and `onyx-geode-ui`.
- **Text files** open in the editor with Enter or a double click, all others still with their usual app. The content decides, but pictures, sound, video, archives and PDF never open here, whatever they hold. The editor has a **toolbar**, and follows a file that Onyx renames or moves, with its unsaved text.
- **Fixed on the way:** the last words of a shell could be missing when it ended by itself.
- **Checked:** `cargo xtask check`. In the running app, with a home folder of its own: opening Geode with its button, a file from the tree, renaming it while its text was unsaved and saving it after, a terminal, and a second start that brought all of it back. The close button led to the explorer. Looked at pictures in both themes.
- **Not checked:** folders with very many files in the tree, dragging files in the tree by hand, Windows and macOS (the crates below the interface compile for both).
- **Left open:** one file at a time can be chosen in the tree, and typing does not find a line. Git marks belong to M4.

### 2026-12-25: M3, text files and terminals in tabs

- **Tabs** hold a folder, a text file or a terminal. All of them are dragged, split, reopened and restored alike. Closing one, or the window, asks first if text is not saved or a program still runs.
- **Editor:** Ctrl+E or "Edit as text" opens the chosen file; Enter still opens the usual app. Save, find, replace, go to line, wrapping, and colours from the theme. Encoding, line endings, permissions and links stay as they were. If another program changed the file, the user decides whose text is kept. New crates: `onyx-editor` and `onyx-editor-ui`.
- **Limits:** no colours above 1 MB. Files above 16 MB, and files that are not text, are not opened.
- **Terminal:** F4 opens a shell in the folder, Shift+F4 the terminal of the system, which was F4 before. The shell gets nearly every key, see `keys.rs` in the app. New crates: `onyx-terminal` and `onyx-terminal-ui`, on `alacritty_terminal` ([0009](../decisions/0009-terminal-engine.md)).
- **Checked:** `cargo xtask check`. In the running app, with a home folder of its own: zsh, vim with a split, htop, the question while `sleep` runs, 3,000,000 lines of `seq` in 2.7 s, editing and saving, a file that the shell changed while it had unsaved text, and an editor beside a terminal that both returned at the next start. Looked at pictures in both themes.
- **Measured** in a debug build: a key in a file of 4.5 MB costs about 1 ms, without drawing.
- **Not checked:** frames on a real screen under heavy output, input methods, dropping files on a terminal by hand, X11, Windows and macOS (the crates below the interface compile for both).
- **Left open:** see [the plan](../plans/m3-workspace-tools.md#still-open).

### 2026-12-25: New features in the plan

- The user asked for text editing, git, a terminal in a tab, and SFTP, S3 and FTP. They are in the [roadmap](../plans/roadmap.md) and the [feature list](../product/features.md). Nothing of it is built.
- **Milestones moved.** M3 is workspace tools, M4 git and M5 remote. The former M3 to M7 are now M6 to M10, and the editor left the archive milestone. Older entries below and decision records keep the old numbers.

### 2026-12-25: The rest of M1

- **Columns** change their width by dragging a border, or with Shift and the arrows in the header. A double click takes the usual width. Kept in `browse.json`.
- **Paths** are completed while they are typed: Tab takes a folder, the arrows mark one.
- **Open with:** Shift+Enter or the menu shows the installed apps, the usual one on top, then those that fit the type. An app that is installed under two names is listed once. New slice: `onyx-apps` and `onyx-apps-ui`. Linux only.
- **Icons per type** from the pack of the user, through the shared MIME database. Our own icons still show the category.
- **Faster:** the index of an icon pack is read in one pass, so listing all packs takes 47 ms instead of 575 ms (debug build). Changing the selection no longer passes by every file of the folder.
- **Measured** in a release build with 100,000 files, a pane of 600 × 1000, AMD Ryzen 5 5500H. Time to prepare a frame, without the GPU. At 120 Hz there are 8.3 ms:

  | | Rows, usual | Rows, slowest | Tiles, usual | Tiles, slowest |
  | --- | --- | --- | --- | --- |
  | Nothing changes | 0.6 ms | 1.2 ms | 1.2 ms | 2.8 ms |
  | A border is dragged | 0.6 ms | 1.3 ms | 0.9 ms | 2.0 ms |
  | Scrolling slowly | 0.7 ms | 1.6 ms | 1.2 ms | 2.4 ms |
  | Scrolling by pages | 1.5 ms | 2.5 ms | 1.6 ms | 3.2 ms |
  | Drawing a selection box | 0.7 ms | 1.9 ms (was 7 ms) | 1.2 ms | 2.4 ms (was 7 ms) |
  | Carrying a file | 0.7 ms | 1.3 ms | 1.2 ms | 2.4 ms |

- A tile costs about 25 µs and a row 20 µs. Drawing tiles by hand, as rows are, was tried and brought nothing, so they stay as they were.
- **Checked:** `cargo xtask check`. In the running app, with a home folder of its own: completing a path, icons of Papirus in rows and tiles, and opening a file with a made-up app, which got the right path. Looked at pictures of the columns and of the choice of an app in both themes.
- **Not checked:** frames on a real screen, starting real apps from the dialog, apps that need a terminal (only how they are called), Windows and macOS (the crates below the interface compile for both).
- **Left open:** the app that usually opens a type cannot be changed here.

### 2026-12-25: The rest of M2

- **Trash:** a line in the sidebar opens it as a card, like the settings. It lists the trash of every local drive. Files go back to where they were, or are deleted for good after a question. New slice: `onyx-trash` and `onyx-trash-ui`.
- **Pinned folders:** Ctrl+Shift+B or the menu pins one. They are put in order by dragging or with Alt and the arrows. Kept in `places.json`.
- **Session:** panes, tabs and the size of the window return, from `session.json`. A folder named on the command line gets a window of its own and leaves the session alone.
- **Terminal:** F4 or the menu. `TERMINAL` comes first, then the terminals that are known.
- **Links:** Ctrl+Shift+L makes them beside the files, Ctrl+Shift+V pastes them. **Cut files** are drawn fainter until they are pasted.
- **Checked:** `cargo xtask check`, and the tests on a volume of 1 MB. In the running app, with a home folder of its own: pinning, links, cut files, two starts in a row, the trash as a list, and that the terminal starts in the right folder, with a script in place of a terminal. Looked at pictures of the trash, the menus and cut files.
- **Not checked:** real terminals, restoring and erasing in the running app (only in tests), restoring a maximized window, Windows and macOS (the crates below the interface compile for both).
- **Left open:** Windows and macOS show no trash. Files in the trash without a note of where they were are not listed. Something in the trash whose old name is taken stays there, and the report says so.

### 2026-12-25: Dragging files

- The user decided: dragging a chosen entry carries all that are chosen, and dragging any other draws the selection box.
- Files can be dropped on the list, on folders in it, on steps of the path, on places in the sidebar and on tabs. A tab opens when files rest on it. The list scrolls at its ends. Escape lets go.
- They also go to other apps and come from them. What decides between moving and copying is in [data safety](../architecture/data-safety.md#dropped-files).
- **Checked** with a real pointer in a nested session on niri: to and from a small GTK app, out of the window and back, several files into a folder, a copy with Ctrl, Escape, and undo. Looked at pictures in both themes. Places, path, tabs and scrolling are checked by tests only.
- **Not checked:** other file managers, GNOME and KDE, X11 (where GPUI cannot drag out), Windows and macOS, very many files at once.
- **Left open:** outside of the window nothing follows the pointer, because GPUI gives the system no picture. Folders in the list do not open when files rest on them.

### 2026-12-25: M2, changing files

- Copy, cut, paste, duplicate, rename in place, new folder and file, trash, permanent deletion, undo and redo. By key and from a menu, in the list and the grid.
- Work runs as jobs. After a moment a card shows progress, speed and time left, with pause and stop. A taken name becomes a question: keep both, replace, merge or skip, for one or for all. Closing the window asks when jobs still run.
- New crates: `onyx-jobs`, `onyx-transfer` and `onyx-transfer-ui`. `onyx-fs` can now change files, and never replaces one. The clipboard for files is our own ([0004](../decisions/0004-file-clipboard.md)).
- **Decided on the way:** undo leaves files alone that changed since, says which, and takes back the rest. Replacing needs a trash; without one nothing is replaced.
- **Checked** in the running app, in a session with its own clipboard and trash: copying seen by `wl-paste`, the question about a taken name, trash and undo, a full drive, and stopping a copy of 3 GB by closing the window. No partial file was left. The tests for a small second volume passed on a tmpfs of 1 MB. Looked at pictures of cards, questions, menus and renaming in both themes.
- **Not checked:** pasting to and from another file manager, the clipboards of GNOME, KDE and wlroots, X11, FAT and network drives, a real USB stick, a screen reader, Windows and macOS.
- **Left open then:** drag and drop, the trash view, pinned folders, restoring tabs, a terminal here, symbolic links. See [the plan](../plans/m2-transfer.md#still-open).

### 2026-12-25: The settings dialog

- The user asked for better preferences, like the dialog of their app cogen, with the keyboard shortcuts in it. Ctrl+comma opens it, F1 opens the shortcuts.
- Pages for themes, icons, files and shortcuts, with a search that also finds single shortcuts. It opens where it was left. In a narrow window the pages are at the top.
- New settings: the height of rows. Layout, tile size, sorting and hidden files act on every open folder from here, while the keys and buttons in a folder still act on that one.
- The list of shortcuts asks the bindings in use, so it cannot become wrong. A test finds commands that nobody described.
- **Checked** in the running app with the driver: opening, moving through the pages with keys, changing the layout and the height of rows, Escape, F1, and that both files hold the choices. Looked at pictures of every page, and of a window of 480 pixels.
- **Not checked:** a real screen reader, Windows and macOS.
- **Left open:** keys cannot be changed (APP-04). The arrow keys do not move between theme cards.

### 2026-12-25: Keyboard, rubber band, and a memory

- **Keyboard:** Shift+F9 goes to the sidebar, where arrows, Enter, Ctrl+Enter and Escape work. Tab reaches the column headers, and Enter sorts. When something focused disappears, the files get the keys.
- **Rubber band** (BRW-06) in the list and the grid. Shift adds, Ctrl inverts, and the page scrolls while the pointer rests at an end. It may start on an entry, because rows leave no empty space. That has to be decided again when files can be dragged.
- **Remembered between starts:** rows or tiles, tile size, sorting, hidden files, and the sidebar, in `browse.json` and `workbench.json` beside `appearance.json`. New tabs look like the one in front. The careful reading and writing is shared in `onyx-fs` (`settings_file.rs`).
- **Checked** in the running app with the driver: all of the above, two starts in a row, and a change made just before closing. Looked at pictures of the focus and of the box.
- **Not checked:** a real screen reader, selecting in a folder of 100,000 files with a box, Windows and macOS.
- **Left open:** open tabs and panes are not remembered (WRK-02). A sidebar closed by dragging opens again at its smallest width.

### 2026-12-25: Cheaper rows

- A row was nine nested boxes, and laying them out took most of a frame while the sidebar moved. It now places its icon and texts itself, in one element (`entry_row/cells.rs`). Pictures of the gallery are identical to the pixel.
- **Measured** in release builds on the 144 Hz screen, two panes of 200 files, 27 movements each: 1.0 missed refreshes for a movement before, 0.1 after. Four panes: 0.3. The build from `cargo run` varies more, usually 0 to 1, but one of its three runs missed up to 12.
- Repeat the drawing part with `cargo run -p onyx-browse-ui --example draw`: 1.5 ms before and 0.9 ms after, for one folder that changes its width.
- **Left open:** the tiles of the grid still use nested boxes. The toolbar and the header are now about half of the time.

### 2026-12-25: Smooth motion

- The user found the animations janky. Measured on the 144 Hz screen: the build from `cargo run` drew 7 frames for a movement, 30 to 75 ms apart, and panes jumped by up to 120 px. A release build missed every other refresh for part of the way.
- Dependencies are now optimised in the dev profile, and the release profile uses thin link-time optimisation. New panes slide in at their final size, movements gather speed instead of starting at full speed, the places in the sidebar are drawn again only when they change, and a new width alone does not draw a folder twice.
- **Measured** in a release build with two panes of 200 files, four runs each, missed refreshes for a split: 17 before, 1 after. For opening and closing the sidebar: 30 before, 15 after.
- **Left open:** the sidebar still misses one or two refreshes, because every row is laid out again in each frame. Larger windows and more panes will miss more.

### 2026-12-25: A workspace of panes

- The user asked for split views, draggable tabs, smooth motion, a sidebar that can be resized and closed, and the layout of another project of theirs ([0008](../decisions/0008-panes-as-cards.md), WRK-03 and WRK-05).
- The title and status bars are gone. Panes are cards with their own tabs and status line, and the settings are a dialog.
- **Checked** in the running app with the driver: splitting by key and by dragging a tab to an edge, resizing panes and the sidebar, closing the sidebar by dragging and by key, closing the last tab of a pane, the settings dialog. An idle window uses no CPU time. Looked at pictures in both themes.
- **Not checked:** how the motion feels to a person, the frame rate of a release build while dragging, X11 with the new window buttons, Windows and macOS.
- **Left open:** panes and sidebar are not remembered between starts (WRK-02).

### 2026-12-24: M1, browsing with live updates

- New slices `browse`, `workbench` (tabs) and `places` (sidebar), reading and watching in `onyx-fs`, volumes in `onyx-platform`, and `onyx-testkit`.
- The user asked for watchers. Each open folder has a thread that watches, lists and sorts ([0007](../decisions/0007-one-thread-per-open-folder.md)).
- **Checked** in the running app: files created, renamed and deleted from outside; 10,000 files created in a loop and removed; the open folder deleted and created again; a drive mounted and unmounted, seen within a second; 100,000 files opened, jumped through and shown as a grid.
- **Measured** in a release build, ext4, 100,000 files: first rows after 60 ms, complete after 0.31 s, sorting again 16 to 26 ms, a change visible after about 50 ms. `/usr/lib` with 5,600 entries: 22 ms. These are times of the logic, without drawing. Repeat with `cargo run --release -p onyx-browse --example measure`.
- **Not checked:** the frame rate while scrolling, real network drives, a real USB stick, dragging tabs by hand, Windows and macOS.
- **Left open:** see [the plan](../plans/m1-browse.md#still-open).

### 2026-12-24: System themes and icon packs

- The user asked for system themes and icon packs beside built-in ones ([0006](../decisions/0006-system-themes.md), APP-12 to APP-14).
- New crates: `onyx-theme`, `onyx-platform`, `onyx-fs`, and the first slice, `appearance`.
- Reads GTK 3 and 4 themes, KDE and qt5ct/qt6ct colour schemes, and freedesktop icon packs. Six built-in themes. The default is Strata with the Onyx icons, as the user decided.
- **Checked** on the development machine with its real themes: colours written by matugen, a hidden icon pack, Papirus and Breeze, about 60 themes. Driven in the running app: clicking, Tab and Enter, Escape, a missing theme, a damaged settings file.
- **Measured** in a debug build: the current look loads in about 90 ms before the window opens, and the full list in about 2.3 s in the background.
- **Not checked:** Plasma and GNOME sessions (only with made-up files in tests), Windows and macOS.
- **Left open:** native colours on Windows and macOS (APP-15), the system font (APP-17), icons per file type (APP-16).

### 2026-12-24: M0 foundation built

- Workspace with `onyx`, `onyx-core`, `onyx-ui` and `xtask`; pinned toolchain, lints and formatting.
- Domain types: `AbsPath`, `EntryName`, `NewName`, `ByteSize`, `Capacity`, `Category`, `NonEmpty`, with property tests.
- Strata tokens for light and dark, whose contrast is tested, and four components with a gallery.
- The app shell opens on Wayland and X11. The driver found its areas on both.
- `cargo xtask check` enforces headers, file length, crate layers, document links and the git hook. Each rule was seen to fail on purpose.
- **Changed from the plan:** `onyx-testkit` waits for M1, its first real use. The screenshot helper is in `onyx-ui`, because logic crates must not build GPUI for their tests.
- **Not checked:** the CI workflow, `deny.toml` with the real `cargo deny` (licenses were compared by script instead), Windows and macOS.

### 2026-12-24: Project planned

- Created the git repository, `AGENTS.md` with the `CLAUDE.md` symlink, and this knowledge base.
- Compared the ways to use GPUI and chose `gpui-kit` 1.1.0 ([0001](../decisions/0001-gpui-kit.md)).
- Proved it with a throwaway app, which is not in the repository. It built, opened a window under Wayland, obeyed the driver, and rendered off-screen to an image.
- Read the GPUI Linux sources for file manager needs and recorded [the gaps](../architecture/platform.md#known-limits-of-gpui): no file clipboard, no drag-out on X11, no video surface.
- Added the user's strict git rules, enforced by a `commit-msg` hook that was tested with good and bad messages.
- The user chose MIT and GitHub, and accepted the Strata direction for now ([answers](../decisions/README.md#settled-by-the-user)).
- **Not checked:** anything on Windows or macOS.
