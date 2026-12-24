# Testing

| Level | Where | Covers |
| --- | --- | --- |
| Unit | `#[cfg(test)] mod tests` in the same file | rules, parsers, state changes |
| Property | same place, with `proptest` | parsers, sorting, selection, permission round trips |
| File system | `onyx-fs` and slice logic, in `TempDir` | real reads, writes, links, errors |
| UI | `onyx-*-ui`, with `#[gpui_kit::test]` | clicks, keys, focus, emitted events |
| Look | off-screen screenshots | layout, colour, every state in both themes |
| Whole app | the driver | that the wired app really works |

Most tests belong at the top of this table. Test behaviour through the public API; do not make things public just to test them.

## Rules

- Name tests as statements: `moving_a_folder_into_itself_is_refused`.
- Every bug fix starts with a test that fails.
- Only temporary folders. `onyx-testkit` provides a fixture that builds a tree from a short description, and fakes for platform services.
- No sleeping. Wait on a channel or use GPUI's test clock.
- Tests run in parallel and in any order: no changing the working directory or environment variables.
- Tests that need something special (a second volume, D-Bus) are `#[ignore]` with a reason, and run by hand before a release.
- Any new write path covers the list in [data safety](../architecture/data-safety.md#tests-required-for-any-new-write-path).

## Seeing the UI

There are two tools, and on Linux they do different jobs.

**1. Off-screen screenshots, for how it looks.** GPUI renders a view to an image without opening a window. Checked on Linux on 2026-12-24.

```rust
use gpui_kit::{AppContext as _, HeadlessAppContext, px, size}; // no glob, see memory.md

let mut cx = HeadlessAppContext::with_platform(
    gpui_kit::platform::current_platform(true).text_system(),
    Arc::new(gpui_kit::assets::Assets),
    gpui_kit::platform::current_headless_renderer,
);
cx.update(gpui_kit::init);
let window = cx.open_window(size(px(1200.), px(800.)), |_, cx| cx.new(|_| view))?;
cx.run_until_parked();
cx.capture_screenshot(window.into())?.save(".screenshots/view.png")?;
```

It needs the `test-support` feature and a working GPU driver. `onyx-testkit` wraps this in one call (M0).

**2. The driver, for how it behaves.** Commands go to the real, running app, which answers in JSON, one line each. It works only in debug builds with the `driver` feature, and windows must be opened through `gpui_kit::open_window`.

```sh
printf 'wait 500\nclick label:Downloads\nquit\n' \
  | GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=1200x800 \
    cargo run -p onyx --features driver -- /tmp/some-test-folder
```

Useful commands: `find`, `click`, `key`, `scroll`, `drag`, `resize`, `appearance light|dark`. Its `screenshot` command **fails on Linux** with GPUI 0.3.0, so use the first tool for images. The driver opens a real window on the user's desktop.

Always point the app at a throwaway folder when a script performs file operations. Look at each screenshot yourself: light and dark, and with an empty, a full and a failing folder. Do not capture the user's whole desktop.

## Performance

Benchmarks use `criterion` in the crate they measure. Record results that inform a decision in `state/progress.md`, with the machine and date. Do not fail CI on timing.
