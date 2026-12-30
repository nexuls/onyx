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
- Only temporary folders. `onyx-testkit` provides a fixture that builds a tree from a short description, another that makes git repositories, and fakes for platform services.
- No sleeping. Wait on a channel or use GPUI's test clock.
- Tests run in parallel and in any order: no changing the working directory or environment variables.
- Tests that need something special (a second volume, D-Bus) are `#[ignore]` with a reason, and run by hand before a release.
- Any new write path covers the list in [data safety](../architecture/data-safety.md#tests-required-for-any-new-write-path).

## Seeing the UI

There are two tools, and on Linux they do different jobs.

**1. Off-screen screenshots, for how it looks.** GPUI renders a view to an image without opening a window. Checked on Linux on 2026-12-24.

```rust
use onyx_ui::testing::save_screenshot;

save_screenshot(file, size(px(1000.0), px(640.0)), Look::strata(Appearance::Dark), |window, cx| MyView::new(window, cx))?;
```

It needs the `test-support` feature of `onyx-ui` and a graphics driver. Shared components are drawn by the gallery; a view gets an `#[ignore]` test that saves its pictures, as in `app/onyx/src/shell/tests.rs`. The commands are in [AGENTS.md](../../AGENTS.md#commands).

**2. The driver, for how it behaves.** Commands go to the real, running app, which answers in JSON, one line each. It finds only elements that call `.test_support()` (from `gpui_kit::base::TestSupportExt`) after their role and label. It works only in debug builds with the `driver` feature, and windows must be opened through `gpui_kit::open_window`.

```sh
printf 'wait 500\nclick label:Downloads\nquit\n' \
  | GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=1200x800 \
    cargo run -p onyx --features driver -- /tmp/some-test-folder
```

Useful commands: `find`, `click`, `key`, `scroll`, `drag`, `resize`, `appearance light|dark`. Its `screenshot` command **fails on Linux** with GPUI 0.3.0, so use the first tool for images. The driver opens a real window on the user's desktop.

Set `XDG_CONFIG_HOME` to a throwaway folder, or the run changes the real settings. Link `gtk-4.0` and `dconf` into it to keep the system theme.

Always point the app at a throwaway folder when a script performs file operations. Look at each screenshot yourself: light and dark, and with an empty, a full and a failing folder. Do not capture the user's whole desktop.

## Tests that fail now and then

Threads, git and helpers take longer on a busy computer, so a test can pass here and fail on GitHub. Prevent that while writing:

- **Wait for the state that the next step needs,** not for a sign that comes before it: files on the disk, the name of a slide and a button are often there while the job behind them still runs. `is_busy`, `is_settled` and labels tell.
- **A click goes to a place.** If a list is still filling, the place belongs to something else a moment later.
- **Never wait for a time.** Loops may look every few milliseconds, but what ends them is something that Onyx knows, not a number of seconds.
- Look for the cause also when it is rare. It may be a fault of Onyx, and "the test is flaky" is a guess until it is explained.
- To find one, repeat the program of the tests, which `cargo test -p <crate> --no-run` names. Use `nice -n 19` and at most half of the processors: the user works on this computer.

## Bug hunt

`cargo xtask hunt` starts the real app again and again, each time in a home folder of its own with files that are hard to handle, and reports every crash, panic and freeze.

- **Tours** do what users do, and look at the disk afterwards. They are text files in `xtask/src/hunt/tours/`, with one command of the driver in a line. Add one when a feature is worth it.
- **The mouse,** on Windows only (`mouse.rs`): the buttons and tabs at the top of the window, with the real mouse. Clicks of the driver do not go through the system, so it cannot see that Windows keeps them for itself.
- **Random use** presses keys, clicks, drags and types without a plan. The same seed does the same, as far as the timing allows.

It presses *any* key, so it can delete files and run commands. On GitHub that is harmless: Actions, Bug hunt, Run workflow. The report is on the page of the run, and what led to a finding is among its artifacts. Locally it refuses to start without `ONYX_HUNT_MAY_HARM=yes`. Set that only where nothing can be reached, as here with `bwrap`:

```sh
ONYX_MEETING_POINT= cargo build -p onyx --features driver -p xtask
mkdir -p .screenshots/hunt
bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp --tmpfs /run --tmpfs /home \
  --ro-bind "$PWD" "$PWD" --bind "$PWD/.screenshots/hunt" "$PWD/.screenshots/hunt" \
  --unshare-net --unshare-pid --die-with-parent --unsetenv WAYLAND_DISPLAY \
  --unsetenv DBUS_SESSION_BUS_ADDRESS --setenv ONYX_HUNT_MAY_HARM yes \
  xvfb-run -a -s "-screen 0 1600x1000x24" \
  target/debug/xtask hunt target/debug/onyx .screenshots/hunt --minutes 1
```

With `--tour <name>` it does one tour, and `--tour none` leaves them out. To repeat a finding, give its commands to the driver: `GPUI_KIT_DRIVER=stdin target/debug/onyx <folder> < seed-7.commands.txt`, locked in the same way.

## Performance

Benchmarks use `criterion` in the crate they measure. Two that need more than one function are examples: `measure` in `onyx-browse` for reading a folder, and `draw` in `onyx-browse-ui` for drawing one. Record results that inform a decision in `state/progress.md`, with the machine and date. Do not fail CI on timing.
