# Memory

Things that surprised us and would cost time again. One short entry each: the fact, how we know, and what to do. Delete an entry when it stops being true.

## The checks

- **`cargo xtask` can look at another copy of Onyx.** It has the path of the folder that it was built in, and copies that share a `target/` share the program. Then it checks the wrong files, and complains that the hooks are off although they are on. `cargo clean -p xtask` helps. (Seen 2027-01-01)

## GPUI and GPUI Kit

- **`use gpui_kit::*` hides Rust's `#[test]`.** The glob brings in GPUI's own `test` macro, and plain tests fail with "recursion limit reached while expanding `#[test]`". In test modules, import names explicitly. This includes `use super::*` when the parent module has the glob. (Seen 2026-12-24, 1.1.0)
- **Driver screenshots do not work on Linux**, although the driver's documentation says they do. The error is "render_to_image not implemented for this platform". Use [off-screen rendering](../guides/testing.md#seeing-the-ui). (Seen 2026-12-24, GPUI 0.3.0)
- **Official GPUI is behind features named `gpui-pre`.** In `gpui-kit` 1.1.0 the default feature `gpui-pre` selects `gpui` 0.3.0. The name is left over from earlier releases. `gpui-fast` is a different engine; do not enable it by accident.
- **Older examples online do not match.** GPUI became a separate project with 0.3.0, and code for 0.2 or for Zed's repository often fails to compile. Read the sources in `~/.cargo/registry/src/` or on docs.rs for the exact version.
- **Missing icons are blank, without an error.** `gpui_kit::assets::Assets` holds only the icons the Kit uses. Pass `onyx_ui::Assets`, which has all of them. (Seen 2026-12-24)
- **`json!` fails on large objects** with "recursion limit reached". Build a table of pairs instead, as in `kit_theme.rs`.
- **Two font warnings at startup are harmless:** `gpui-kit-font-that-is-not-installed` and `.SystemUIFont`. The Kit is probing for a system font.
- **Set colours at the root of a view.** GPUI draws text in black on a transparent background by default, which looks like an empty dark screenshot.
- **Rounded parents do not clip children.** `overflow_hidden` cuts at the rectangle, so round the outer children as well.
- **`Pixels` holds an `f32`,** which is exact for whole pixels up to 16 million. Give rows of a long page a whole height, or lines far down no longer meet. (Seen 2026-12-26)
- **The colours of code in the Kit are private** (`highlight_code` is `pub(crate)`). Diffs use `syntect` and `two-face` directly, with the same descriptions of languages. It takes about 120 µs for a line, so never do it on the UI thread. (Seen 2026-12-26)
- **`.test_support()` changes the element type.** Call `.into_any_element()` or return `impl IntoElement` afterwards.

- **Tests of views that use a real thread** need `cx.executor().allow_parking()`, else they fail with "Your test is not deterministic". Then wait for a state with a deadline, as `Screen::wait` in the tests of `onyx-browse-ui` does.
- **Never bind Shift with a digit or symbol.** On Linux, Shift+2 arrives as `@` without Shift. Tests and the driver simulate the wrong key and pass anyway. (Seen 2026-12-24)
- **`secondary-` works only in `KeyBinding::load`,** and `KeyBinding::new` panics on it. Use `onyx_ui::main_key!`.
- **`text_ellipsis_middle` allows only one line.** With `line_clamp`, use `text_ellipsis`.
- **`jiff` 1.x calls its main type `ZonedDateTime`,** not `Zoned` as in 0.2 and most examples.

- **Corners are never rounder than half the box.** GPUI limits the radius without a word. The curves beside the current tab are therefore a larger piece, clipped to the part that is needed. (Seen 2026-12-25)
- **`TitleBar` of the Kit draws square window buttons** to the edge of the window, which cut the corner of a card. Use `onyx_ui::components::WindowControls`. On Windows our window buttons inside it are dead, and so is any other button that does not stop the press ("New tab" did not; the tabs, the switch and the sidebar button did). No test on Linux and no command of the driver can show that. Use `WindowBar`. (Found 2026-12-30 by the user)
- **Update dragged state before asking where it lands.** The handler for a strip once used the previous position of the pointer, which only a test with a single long move showed.
- **Pictures show the first frame of a transition** unless motion is reduced. `save_screenshot_*` in `onyx_ui::testing` does that.
- **The driver's window may be smaller than `GPUI_KIT_DRIVER_SIZE`,** because niri decides the size. Ask for positions with `find` first.

- **Judge motion only in an optimised build.** Without optimisation GPUI drew 7 frames for a movement that has room for 40. `Cargo.toml` therefore optimises dependencies in the dev profile too. The first build for each set of features takes several minutes. (Measured 2026-12-25)
- **A frame that is a little too slow halves the frame rate,** because it waits for the next refresh. At 144 Hz that happened as soon as render and layout took more than about 3.7 ms.
- **`perf` is not allowed for normal users** on the development machine. The crate `pprof`, added for a moment to a benchmark, samples without it.

- **A button acts when the key is let go.** `simulate_keystrokes` only presses, so Enter on a focused `on_click` element does nothing in a test. Send a `KeyUpEvent` too, as `Screen::press` in the tests of `onyx-browse-ui` does. (Seen 2026-12-25)
- **GPUI drops the click once a drag begins,** and a drag begins after 2 px. An element inside one with `on_drag` therefore loses clicks of an unsteady hand. `browse_view/band.rs` clicks by itself after a short drag.
- **Nothing has the focus when the focused element disappears,** and then no key binding works. `Shell` listens with `on_focus_lost` and gives the focus to the files.

- **`shape_line` panics on a line break in debug builds,** and file names may contain one. Replace it first, as `entry_row/cells.rs` does.

- **A text field lets Enter, Escape and Page Up through** to the key contexts around it. While a file is renamed, the commands of the list must do nothing, or Enter opens the file. (Seen 2026-12-25)
- **A field loses the focus only in an active window.** Tests about that call `window.activate_window()` first.
- **The builder of `.context_menu` runs after the mouse handlers,** so a right press can choose the file first. An empty menu is not shown. Shift+F10 opens the menu as well.

- **A drop target inside another one eats the files,** even if its `can_drop` says no. Make the outer one the only target and look up what is below the pointer, as `browse_view/dropping.rs` does.
- **A press reaches every element with `on_drag`,** and each waits for its turn. When the system takes over a drag, no release arrives, and the next movement would start the second one. Stop the press at the inner element.
- **On Wayland GPUI accepts dropped files only as copies.** Never move files that another app offers.
- **To test dragging between apps:** the nested session described under Tooling, a small GTK window beside Onyx, and `xdotool` on the display of Xvfb. Call `xdotool windowfocus` first, or no key arrives. The sidebar shows the real home folder, so drop nothing there.

- **`cx.notify` does nothing while the window is drawn.** Use `window.defer` to change something because of what drawing found out. (Seen 2026-12-25)
- **Events arrive only after the current update ends.** Two commands in one update therefore do not see each other's events: a tab closed right after typing did not know about the text. Ask for the state itself where data could be lost, as `EditorView::is_unsaved` does.
- **To give a key back to what has the focus, bind it to `NoAction`** in that key context, as `leave_keys_to_the_shell` does.
- **`ChildExit` of `alacritty_terminal` comes before the last output was read,** and `Exit` after it. Listen to `Exit`. It showed as a test that failed once in many runs. (Seen 2026-12-25)
- **`alacritty_terminal` forgets text it has read when reading fails while the screen is locked.** That happens as soon as nobody has the end of the shell open, so `hold_open` keeps it open. (Seen 2026-12-25)
- **A terminal that gets narrower moves lines into its history,** also when there is room below. That is how `alacritty_terminal` wraps text again, not a loss.

## Themes

- **`adw-gtk3-dark` on the development machine is not the original.** DankMaterialShell writes wallpaper colours into it, so it looks like the system theme. That is correct.
- **`kdeglobals` may lack colours.** Some tools write only the name of the scheme, which then has to be looked up.

## Git

- **`git status` can run programs named by the repository,** even with the file system monitor and optional locks off: content filters run when a file has a new time but its old size. A test whose change alters the size shows nothing and looks safe. A trap that is set wrongly looks safe as well, so `tests/hostile/` lets an ordinary git spring each one first. See [0011](../decisions/0011-installed-git.md). (Seen 2026-12-26, git 2.56.1)
- **`git add` starts git inside submodules, whatever the settings say.** It overrides `diff.ignoreSubmodules`, and the git in there runs the filters that the submodule names. `action/stage.rs` therefore leaves submodules out and notes their commits with `git update-index`, which does not look inside. (Seen 2026-12-26, git 2.56.1)
- **`git stash` enters submodules too,** and no setting stops it. It is refused if one of them brings programs (`submodules.rs`). `git switch` does not enter them. (Seen 2026-12-26, git 2.56.1)
- **`git stash apply --quiet` says nothing about conflicts.** The files have to be read from the status afterwards. (Seen 2026-12-26, git 2.56.1)
- **`git stash apply` goes on when new files are there already.** It ends with 128, but the rest is back, and conflicts are not mentioned. Which files were there has to be looked up before. (Seen 2026-12-26, git 2.56.1)
- **Git replaces ignored files silently** in `switch`, `merge`, `merge --abort` and `stash apply`. `--no-overwrite-ignore` exists only for `switch` and for merges that move forward. `git stash push -u` even deletes a whole repository that stands where a known file was. `action/in_the_way.rs` looks before. (Seen 2026-12-26, git 2.56.1)
- **Comparing both sides does not say what a merge writes.** Git moves new files into folders that were renamed, and writes to `a~HEAD` if a file meets a folder. `git merge-tree` tells all of it, and fails on conflicts although its answer is complete. `git write-tree`, which a stash needs for that, runs the hook `post-index-change`; the hostile repository found that. (Seen 2026-12-26, git 2.56.1)
- **With `--name-only -z` git writes a line break before the name** of the file, after the NUL of the last field, and nothing for a merge. It cannot be given together with `--no-patch`. (Seen 2026-12-26, git 2.56.1)
- **`git ls-files --others` says nothing about a repository in the place of a known file,** so the guard walks the folder itself. (Seen 2026-12-26, git 2.56.1)
- **`git add` refuses a known file if its folder is ignored.** `git add --update` takes it. (Seen 2026-12-26, git 2.56.1)
- **`git diff` in a folder that is no repository any more** explains how to use it, instead of saying so. Ask `git rev-parse --git-dir` when it fails. (Seen 2026-12-26, git 2.56.1)
- **A focus on something that is not drawn swallows every key.** A list without rows has none, so `RepositoryView` keeps a focus of its own.
- **`git merge --abort` throws away what was staged after the merge,** also new files, which are then gone. `action/merge.rs` takes out of the index first what the merge has no part in. (Seen 2026-12-26, git 2.56.1)
- **It also refuses at random** if a file of the merge was only saved again, because it compares times. A `git status` before it corrects them. A test failed in two of twelve runs until then. (Seen 2026-12-26, git 2.56.1)
- **A merge needs a name even to begin,** also if it stops at a conflict. Tests of the app have to set `user.name` in the repository. (Seen 2026-12-26)
- **Git does not stop its helpers.** After SIGTERM to `git fetch`, `git-remote-https` went on waiting for the server. Work with a server has a process group of its own, see `process/acting.rs`. A program in there cannot read from the terminal, so hooks of a commit stay outside of it. (Seen 2026-12-26)
- **ssh finds its settings through the user database, not through `HOME`.** A trial with another `HOME` still uses the real `~/.ssh`. Give `core.sshCommand` with `-F /dev/null`, `UserKnownHostsFile` and `IdentityAgent=none`. (Seen 2026-12-26)
- **`git log --all` also lists stashes and notes.** Use `--branches --remotes --tags HEAD`, with `--ignore-missing` for a repository without commits.
- **A stream that never pauses still has to be shown.** The history of a file brings a commit every few milliseconds, so waiting for a quiet moment waits until the end. Hand things over by the clock as well. (Seen 2026-12-26)
- **`git checkout-index` leaves half files on a full drive.** It exits with 1, but what it began stays under the final name. `action/restore.rs` lets it write elsewhere with `--prefix`. A test gets the same failure from `ulimit -f` with `XFSZ` ignored, without a small volume. (Seen 2026-12-26, git 2.56.1)
- **`git apply` searches for the place of a hunk** if it does not fit where it should be, and a hunk that ends with a change must be at the end of the file unless `--unidiff-zero` is given. People can set `diff.context` to 0, so we give it then, and check the place ourselves.
- **A last line without a line break** joins the next one if only that is staged. `part.rs` gives it the break.

## Tooling

- **Clippy's `allow-unwrap-in-tests` does not see `#[cfg(all(test, unix))]`.** Write `#[cfg(test)]` and `#[cfg(unix)]` on separate lines.
- **Code for Windows and macOS is compiled here only for crates without GPUI:** `cargo check --target x86_64-pc-windows-gnu -p onyx-fs -p onyx-platform`, and the same with `aarch64-apple-darwin`. It does not run. `volumes/other.rs` does not depend on the system, so a throwaway crate that includes it with `#[path]` can check it on Linux. That found two errors.
- **All of Onyx can be checked for Windows here**, tests included, but not run: `cargo clippy --target x86_64-pc-windows-gnu --target-dir target/cross-win --workspace --all-targets -- -D warnings`. It needs four programs in the `PATH`: `x86_64-w64-mingw32-windres` as a link to `llvm-windres`, and `-gcc`, `-g++` and `-ar` as scripts that only create the file after `-o` (for `ar` the second argument), since nothing is linked. For the C code of zstd, `AR_x86_64_pc_windows_gnu` has to name that `ar`, or the one of this system is taken. (Seen 2026-12-30)
- **`cargo xtask` may look for files in a folder that is gone,** after another checkout used the same target folder. Run `touch xtask/src/main.rs`. The pictures of the interface then fail with "No such file" as well. Touch every `main.rs` and `lib.rs`.
- **niri inside Xvfb crashes now** (segmentation fault after "dmabuf import failed to mmap", seen 2026-12-26). Xvfb alone is enough for most things: start Onyx with `DISPLAY` set and `WAYLAND_DISPLAY` unset, press keys with `xdotool`, and take pictures with `ffmpeg -f x11grab`. The path in `XDG_RUNTIME_DIR` must be short, or sockets cannot be made.
- **Try the app without touching the desktop:** niri inside Xvfb, with its own `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` and `XDG_DATA_HOME`, then `grim` for pictures. It has its own clipboard and trash. Put a fake `xdg-open` in `PATH` and disable D-Bus, or opening a file starts real programs.
- **`xdotool key F9` never arrives in Onyx,** because it adds a modifier to function keys. Send the number of the key: `xdotool key 75` is F9, and with Shift `xdotool keydown 50 key 75 keyup 50`. Letters, arrows and Enter are fine by name. (Seen 2026-12-26)
- **UDisks2 can be pretended.** Start `dbus-daemon` with a configuration of its own, set `DBUS_SYSTEM_BUS_ADDRESS` for Onyx, and answer `GetManagedObjects`, `Mount` and so on with a small Python program (`dbus` and `gi` are installed). In `unshare -Urm` it can mount for real with `mount --bind /boot <folder>`. A real drive made of a file needs the password of an administrator here. (Seen 2026-12-26)
- **`/tmp` is in memory** (6.8 GB). Put large test files into `target/` and remove them afterwards.
- **Test mounting without root:** `unshare -Urm`, then `mount --bind /boot <folder>` inside, with the app running there.
- **Different feature sets rebuild GPUI.** Alternating `--features driver` with plain builds costs a minute or more each time. Group commands that use the same features.
- **Keep Tab inside a dialog with the Kit's `.focus_trap(id, &focus)`.** The id replaces the one of the element.
- **Heavier text may look the same.** The interface font has no bold weight here, so set headings apart by size or colour.
- **Give the app a `HOME` of its own** when trying it. Without a folder on the command line it opens the home folder. The trash view still lists the real trash of other drives: look, but do not restore or erase there.
- **Children are not clipped to round corners.** Whatever touches a corner of a card needs its own radius. Panes cover their lower corners with a frame (`round_corners`), because the editor of the Kit always paints a background.
- **Buttons act when the key is let go.** `simulate_keystrokes` only presses it, so tests of buttons use `press_button`.
- **A commit needs a name.** Tests of the app run without the settings of the user, so a repository that commits there needs `user.name` and `user.email` of its own.
- **Cargo looks at the time of a file, not at its content.** Files put back with `tar` or `cp -p` keep their old time and are not built again: use `tar xm` or `touch` them.
- **Without any screen, Onyx keeps running on Linux** and shows nothing. That it runs is no proof of a window; the driver is. (Seen 2026-12-29)
- **Tests for one system break Clippy on the others.** An import or helper that only a `#[cfg(unix)]` test uses is unused on Windows, and `Repo::script`, `Tree::chmod` and `Tree::link` do not exist there. To find this on Linux, replace `cfg(unix)` by `cfg(any())` in a copy of the tests and run Clippy. (Seen 2026-12-29)
- **Windows says "access denied" where others say more:** when a folder has the name of a new file, when a file that somebody has open is replaced, and when a folder is renamed while something in it is watched. Its trash and that of macOS cannot be read, so undo cannot bring anything back from there. (Seen 2026-12-29)
- **The time of a file does not tell that it is unchanged:** two writes within one tick (about 16 ms on Windows, 2 s on FAT) share it. Where a mistake loses data, compare the content (found 2026-12-30 in `Seen::is_current`).
- **zsh asks questions in a home without `.zshrc`,** so commands typed in a terminal are lost. Give a throwaway home an empty one. (Seen 2026-12-29)

## Speed

- **Measure before drawing by hand.** Placing the parts of a row by hand halved its cost. The same for tiles gained nothing, and scrolling by pages took twice as long, because every new name was shaped up to three times. GPUI's own text shapes it once.
- **GPUI drops the end of a swipe on Wayland.** `axis_stop` is ignored, and every step says `TouchPhase::Moved`. Only silence tells that the fingers are gone, see `foundation/ui/src/wheel/coast.rs`.
- **A touchpad can be pretended** without touching the real session: `niri` inside `Xvfb`, with Mesa in software for both (`LIBGL_ALWAYS_SOFTWARE=1`, `__EGL_VENDOR_LIBRARY_FILENAMES` with the file of Mesa, and `VK_DRIVER_FILES=none` for the app, else niri crashes with NVIDIA), and a client of `zwlr_virtual_pointer_v1` that sends `axis` before `axis_source`.
- **Anything that passes by every row runs on each key press** if the selection or the line below the list needs it. `cargo run --release -p onyx-browse-ui --example draw` shows it as slow frames while a band is drawn.
- **`index.theme` of hicolor lists a thousand folders.** Read it in one pass (`Sections`), not once for each.

## Helper processes

- **A `Command` keeps the socket it gives to its child.** While it lives, the end of the child is not noticed, and the app waits for the whole time limit. Drop it right after `spawn`. (Seen 2026-12-27)
- **Tests use themselves as the helper:** `Program::this` with `--exact`, the name of an ignored test, `--ignored` and `--test-threads=1`, as in `confined/tests.rs`. The last one matters, since the lock holds only for the thread that sets it.

## Pictures and films

- **What is only read while a view is shown gets old while it is hidden.** The sidebar came back with the file from before. Forget what was read when something changes out of sight. (Seen 2026-12-27)

- **`img` of GPUI grows out of its box** when the picture is higher than wide, even with a size and `ObjectFit::Contain`. Give it the fitted size, as `fitted` in `file_icon.rs` does. (Seen 2026-12-27)
- **`uniform_list` asks for its first line in every frame** to measure it, also when that is far away. Whoever counts what is in sight sees one line too many.

- **Xvfb says nothing about smooth films.** It shows about 10 to 21 pictures a second at any size, also of a still picture. Measure uploads with `HeadlessAppContext` and `capture_screenshot`, once with the same and once with a new picture. (Seen 2026-12-27)
- **GPUI takes the NVIDIA card when there are two.** `GPUI_DEVICE_ID` did not change that. `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json` does. (Seen 2026-12-27)
- **`pdftoppm` draws the whole sheet** unless `-cropbox` is given, and then looks different from every viewer.
- **zsh here has `g` as an alias,** so a function of that name is an error and stops the script, and `$1:r` cuts off an ending. Use `bash script.sh`.

## Development machine

- Arch Linux, Wayland with niri, X11 through `xwayland-satellite`, NVIDIA GPU, 8 cores, 13 GB of memory.
- Warnings from `MESA-EGL` about `dri2 screen` appear in off-screen tests and are harmless.
- `libmpv` is not installed. `mold` and `just` are not installed either.
- Limit parallel jobs (`-j6`) for full builds if the desktop is in use.
- `check | tail; git commit` commits although the check failed, and `set -e` did not stop it either. Write `check && git commit`.
- The shell is zsh with aliases such as `get` and `cat`. Run longer scripts with `bash script.sh`.

- `Input::h` of the Kit is only for fields of many lines and does nothing otherwise. Use `min_h`.
- What a file is depends on its first bytes, not on its name. A test that wants a picture writes `GIF89a`; "holiday.jpg = small" is a text.
- Pictures from tests have no root of the Kit, which sets the size of letters in a real window. `testing.rs` does it for them.
- `replace` and `set_value` of the Kit's editor send no `Change` event. Whoever calls them has to note the change itself.
- The driver only answers in a build with `--features driver`. Without it the app runs and says nothing about the commands. Labels with spaces need quotes around all of it: `click "label:Load images"`.
- Off-screen pictures have no bold or italic letters. The running app does.
- An entity that notifies while a window is drawn is not heard by its observers. The Kit reads Markdown there, so the page looks for the result itself and uses `cx.defer`.
- The Kit has no colour for italics and no space at the end of a page. A plugin of ours sees every block and does both, see `editor_view/page/marks.rs`.
- The driver's `appearance light` changes only the Kit's half of the colours. Look at light themes in the pictures from tests.
- A key bound without a context wins over one with a context, also a deeper one. `F3` and `F4` are such keys, so no view can have them.
- The Kit's field sends `Change` once more when Enter is pressed, with the same text. Compare before starting anything.
- A listener made with `cx.listener` holds its view. Commands to the same view must be sent from a plain closure, or the view is updated twice at once.
- Tests of views cannot start a helper. For documents, `onyx_preview::testing::read_here` reads them in the test itself, and `testing::pdf` writes some.
- What a view in the sidebar does may be called from `Files`, so it must not update `Files` directly. `Reader::tell_files` does it a moment later.

- **After a key, nothing is hovered** for GPUI until the mouse moves. The key that hides the pointer therefore ends `on_hover`, so a talk asks where the pointer is instead.
- **An absolute element needs `top_0().left_0()`.** Without them it begins where it would stand in the flow, which may be below the window.
- **A second window under niri** stays behind one in full screen, unless it asks to come to the front after a real key. The driver's keys do not count for that. `xdotool` into a niri inside `Xvfb` does, with `LIBGL_ALWAYS_SOFTWARE=1` and no Vulkan for Onyx. (Seen 2026-12-27)
- **Two screens** can be tried with `Xvfb -screen 0 … -screen 1 …`, and `target <id>` of the driver chooses the window.

- **An image that is made narrower by `max_w`** keeps the height of its pixels. Give its box the `aspect_ratio`, and the image `size_full`.
- **LibreOffice** takes what it does not know for a text and says that all went well, so Onyx looks at the first bytes before. In a PDF it makes long tables smaller by 2, 3, 4 and so on, and says nothing.
- **LibreOffice from Flatpak** ends at once with `--sandbox` and says nothing, unless `LIBO_FLATPAK` is unset: it wants a name on the desktop's bus. (Seen 2026-12-27)
- **An input reports a change on Enter** as well, with the same words. Whoever searches has to compare them.
- **Tests of views with office documents** call `testing::set_office` for their folder, or the installed LibreOffice and the real cache are used.
- **GPUI draws a window without the focus only 30 times in a second.** `inactive_frame_interval: None` in the options of the window turns that off. In `Xvfb` no window has the focus, so everything measured there was throttled too.
- **How smooth a film is** cannot be measured in `Xvfb`: a window of 640x480 shows 60 pictures in a second, one of 1200x800 only 20, since the processor draws. The numbers are in the log with `ONYX_LOG=debug` when a film is closed.
- **`ffmpeg -ss` leaves out subtitles that began before the place.** Those made of pictures are missing until the next ones. Text is therefore read as a whole, once.
- **`ObjectFit::Contain` does not hold an image** that is higher than its room, because the box gets the proportions of the image. The player calculates the place itself.
- **The last frame holds what it drew.** Listeners in it keep their entities alive until the next frame is done, so a `WeakEntity` whose owner has just gone can still be upgraded while that frame is drawn. The small player therefore looks whether the film still has a tab. (Seen 2026-12-28)
- **`zbus::block_on` also serves the connection.** Whoever blocks inside of it, for example with `recv` of a channel of the standard library, stops all answers. Channels there have to be asynchronous. (Seen 2026-12-28)
- **`testing::make_up` holds for the whole process.** Tests of `onyx-player` itself also use the real `ffmpeg`, so they must not call it.
- **To try the loss of sound,** run `pipewire`, `wireplumber` and `pipewire-pulse` in `bwrap` with `--dev /dev`, which has no sound card, a runtime folder of their own and a null sink. ALSA's `default` may go through the Pulse layer. (Seen 2026-12-28)
- **Test films made with `ffmpeg` can mislead.** One with a single key picture at the start makes every takeover slow, since the second decoder begins there (use `keyint=30`). HLG written by `zscale` comes out paler than the formulas say; test the numbers instead. (Seen 2026-12-28)
- **Trying the app with D-Bus:** `dbus-run-session` with the usual configuration starts portals and `gvfs`, which reach for the mounts of the real session. Use a configuration without service folders.
- **The Kit's HTML mode** drops empty cells of tables and has no search. Its Markdown mode has both.
- **LibreOffice writes raised and lowered letters** in `.docx` as `w:position`, not as `w:vertAlign`.
- **Files unpacked with `tar`** have old times, so cargo keeps the stale build. `touch` them.
- **Times of pictures are rounded** in Matroska. `-ss` to exactly the time of a picture gives the next one.
- **`observe_global` does not tell of a change made in the same update** in which somebody began to follow. Tests put the change into an update of its own. (Seen 2026-12-28)
- **Settings hold for the whole app,** so a second window in a test sees what the first has changed.
- **Who waits for a view inside of another** hears nothing when only the inner one changes. The outer one has to observe it and call `notify`; the preview of bytes never came without that. (Seen 2026-12-28)
- **A key goes to the innermost place that knows it,** and GPUI does not know which places can lie in others. `keys/nesting.rs` has the list; add new `key_context` names there.
- **Testing a few crates by name rebuilds GPUI,** since the features differ. Build the tests of the workspace once, and start their programs from `target/debug/deps`. (Seen 2026-12-28)
- **`xdotool key F5` in `Xvfb` arrives as `alt-f5`.** Use `key f5` of the driver. Labels with spaces need quotes there, and it ends with 1 if any command failed.
- **A view can outlive its tab** until the window draws again. What has to end with a tab belongs into `on_release` of the view that the tab itself holds; the talk hung on `DocumentView` and went on. (Seen 2026-12-28)
- **`XDG_CONFIG_HOME` must be an absolute path.** A relative one is ignored, and the app then uses the real settings. (Seen 2026-12-28)
- **Off-screen pictures bind no keys** unless the test calls `keys::init`. Keys sent there do nothing, and nothing says so.
- **Checkouts that share `target`** can leave a test program that looks for files in the other checkout. `touch` the source. (Seen 2026-12-28)

- **str0m fails when more than 30 packets wait** for `poll_output`. Call it after each packet, not after all that have arrived. (Seen 2026-12-29)
- **Chrome slows down timers in tabs behind others** to one second. Bring the page to the front before measuring. (Seen 2026-12-29)
- **Windows out of sight get few frames or none.** niri draws them once in a second, X11 never. Nothing that others wait for may depend on a frame alone. To try it, run `niri -c FILE` in Xvfb and change the workspace with `niri msg action`. (Seen 2026-12-29)
- **A line can be made slow without root.** `unshare -rn --pid --fork --mount-proc --kill-child` gives a network of its own, where `tc qdisc add dev lo root netem delay 40ms loss 25%` works, also for Xvfb, Chrome (`--no-sandbox`) and `wrangler dev`. A dummy device with an address is needed for a direct way. (Seen 2026-12-29)
- **On a reliable channel no answer is ever lost,** only late. Loss is measured on one with `maxRetransmits: 0`. (Seen 2026-12-29)
- **`gpui` tests deliver no frames,** so `on_next_frame` never runs. Call `window.simulate_next_frame`, or `advance_clock` where a timer stands in for it.

- **An observer can hear of a change before events of the same update.** The first `notify` stands in the queue, and later ones are not added. So an observer may see a state whose events are still to come. (Seen 2026-12-29)

- **Frames in `Xvfb` are slow even with a graphics card,** about 50 ms for each window, since the kernel copies them back. Look at user and system time of the main thread in `/proc` before looking for a fault in our code. (Seen 2026-12-29)

- **Painting a line costs by its length,** not only by its points: GPUI cuts paths into tiles. Weigh drawings with `Mark::weight`. (Seen 2026-12-29)
- **An AppImage passes its variables on** (`APPDIR`, `APPIMAGE`, `ARGV0`, `OWD`). A program started from one believes it is the same image, so take them away, and check that our own program lies within `APPDIR`. (Seen 2026-12-30)
- **Menus of text fields are those of the system on Windows** (`TrackPopupMenuEx` in GPUI Kit). While one is open, tasks of the main thread wait, also the driver. (Read, 2026-12-30)
- **Names that begin with a dot are not hidden on Windows,** so a test that puts one into the open folder has another first file there. (Seen 2026-12-30)
- **GPUI waits only 200 ms for `on_app_quit`,** then the process ends, whatever is still going on. What must be done has to block there, as `updates::end_after` does. (Seen 2026-12-30: the first update on Windows never started its installer)
- **A test that plays a server needs `set_nodelay`,** or each answer waits 40 ms. (Seen 2026-12-29)
- **Archives that a library makes for its own reader prove little.** `rars` hands out the backslashes of old RARs as they are, and only archives of the real program showed it. libarchive has many among its tests, broken ones too. (Seen 2026-12-31)
- **Tests of archives have to say on which system a zip was made** (`options.system(System::Unix)`), as the library takes the one it runs on, and then there are no modes on Windows. (Seen 2026-12-31)
- **A view that reads its model must not be called from inside an update of that model.** `WebModel` first sorts who hears what, and tells the views after the update. (Seen 2027-01-01)
- **The screen of `Xvfb -fbdir` is a file in the format of `xwd`,** so pictures of the running app are possible without the `screenshot` of the driver. Clicks of `xdotool` work there, also with the right button. (Seen 2027-01-01)
- **The error page of Chromium comes after the answer that loading failed,** and by then the user may have asked for another page. `taskset -c 2` on the test `browsing` shows such races at once, without work for the other cores. (Seen 2027-01-01)
- **Ubuntu forbids the sandbox of Chromium** to programs without an AppArmor profile, since 23.10. The browser then ends at once with "No usable sandbox!", which only its stderr tells. Run with `ONYX_LOG=debug` to see it. (Seen 2027-01-01 in CI)
- **The usual sidebar has room for five tools** and the menu. A sixth pushes the last one into the menu. (Seen 2027-01-01)

## The desktop

- **A name on the bus can be taken away.** zbus allows that unless told otherwise, and then two starts both believe to be the first. Use `allow_name_replacements(false)` and `replace_existing_names(false)`. (Seen 2027-01-01)
- **Errors with a standard name arrive as `zbus::Error::FDO`,** not as `MethodError`. `drives/udisks.rs` looks only for the second in one place, which was not examined. (Seen 2027-01-01)
- **A bus for tests needs a file of settings without services.** With `--session` it starts the real ones of the computer. And start `Xvfb` *before* the bus, or what the bus starts appears on the real screen. (Both seen 2027-01-01)
- **niri runs inside `Xvfb`,** which is enough to try the focus on Wayland. Its `XDG_RUNTIME_DIR` must be short, as the path of its socket is limited to 108 bytes. `niri msg action spawn` gives a token as a click would. (Seen 2027-01-01)
- **`xdg-open` and `xdg-mime` cannot read quotes in `Exec`** and then use the next app without a word. `gio mime` reads them, so ask both. (Seen 2027-01-01)
- **Only one `portals.conf` counts,** the first that is found. A file of the user has to repeat what the system says. (Seen 2027-01-01)
- **In tests, Enter goes on as a line break** after a field has told of it, and replaces what is selected. Real keys on Linux do not. `PickerBar` ends it with an `on_action`. (Seen 2027-01-01)
- **Clippy allows `unwrap` only below `#[cfg(test)]`,** not below `#[cfg(all(test, unix))]`. Write two lines. (Seen 2027-01-01)

## User preferences

- **Git rules are strict**, above all no `Co-Authored-By` line, ever. See [AGENTS.md](../../AGENTS.md#git-rules-strict-no-exceptions).
- Modern, expressive look; broad features, growing from a solid base; Linux first; local files first.
- Small files, descriptive headers, comments in proportion to difficulty, tests beside the code.
- Documents in `.agents` must be pleasant for people to read.
