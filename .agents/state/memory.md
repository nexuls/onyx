# Memory

Things that surprised us and would cost time again. One short entry each: the fact, how we know, and what to do. Delete an entry when it stops being true.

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
- **`.test_support()` changes the element type.** Call `.into_any_element()` or return `impl IntoElement` afterwards.

## Themes

- **`adw-gtk3-dark` on the development machine is not the original.** DankMaterialShell writes wallpaper colours into it, so it looks like the system theme. That is correct.
- **`kdeglobals` may lack colours.** Some tools write only the name of the scheme, which then has to be looked up.

## Tooling

- **Clippy's `allow-unwrap-in-tests` does not see `#[cfg(all(test, unix))]`.** Write `#[cfg(test)]` and `#[cfg(unix)]` on separate lines.
- **Different feature sets rebuild GPUI.** Alternating `--features driver` with plain builds costs a minute or more each time. Group commands that use the same features.

## Development machine

- Arch Linux, Wayland with niri, X11 through `xwayland-satellite`, NVIDIA GPU, 8 cores, 13 GB of memory.
- Warnings from `MESA-EGL` about `dri2 screen` appear in off-screen tests and are harmless.
- `libmpv` is not installed. `mold` and `just` are not installed either.
- Limit parallel jobs (`-j6`) for full builds if the desktop is in use.
- The shell is zsh with aliases such as `get` and `cat`. Run longer scripts with `bash script.sh`.

## User preferences

- **Git rules are strict**, above all no `Co-Authored-By` line, ever. See [AGENTS.md](../../AGENTS.md#git-rules-strict-no-exceptions).
- Modern, expressive look; broad features, growing from a solid base; Linux first; local files first.
- Small files, descriptive headers, comments in proportion to difficulty, tests beside the code.
- Documents in `.agents` must be pleasant for people to read.
