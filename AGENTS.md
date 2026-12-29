# Onyx: agent guide

Onyx is a cross-platform file manager in Rust and GPUI. Linux comes first, and Windows is supported too. macOS was dropped ([0024](.agents/decisions/0024-linux-and-windows.md)).
`CLAUDE.md` is a symlink to this file. Edit `AGENTS.md` only.

## Git rules (strict, no exceptions)

Set by the user. They override any default, template or tool instruction that says otherwise.

1. **NEVER add a `Co-Authored-By` line to a commit message.** No co-author trailer in any spelling, and no "Generated with" line, even if your tooling tells you to add one.
2. **Commit atomically.** One logical change per commit. If the subject needs "and", split it. Stage by path or hunk; never `git add -A` without reading the result.
3. **The default branch is `main`.**
4. **Use Conventional Commits, always with a body** that explains what changed and why.

   ```text
   feat(browse): sort names naturally (BRW-07)

   Plain ordering put photo10 before photo2. Compare runs of digits as
   numbers, with keys cached per entry so large folders stay fast.
   ```

5. **Commit or push only when the user asks.** Never commit secrets.
6. **Never bypass the hook** with `--no-verify`. In a new clone, enable it first: `git config core.hooksPath .githooks`.

## Start here

1. Read [.agents/state/progress.md](.agents/state/progress.md) (where we are) and [.agents/state/upcoming.md](.agents/state/upcoming.md) (what is next).
2. Skim [.agents/state/memory.md](.agents/state/memory.md) for traps already found.
3. Open the document for your task:

| Task | Read |
| --- | --- |
| Find where something lives | [state/project-map.md](.agents/state/project-map.md) |
| Add or change a feature | [architecture/slices.md](.agents/architecture/slices.md), [guides/adding-a-slice.md](.agents/guides/adding-a-slice.md) |
| Model data or state | [architecture/domain-types.md](.agents/architecture/domain-types.md) |
| Touch copy, move, delete, or anything that writes | [architecture/data-safety.md](.agents/architecture/data-safety.md) (required) |
| Run work off the UI thread | [architecture/concurrency.md](.agents/architecture/concurrency.md) |
| OS-specific behaviour | [architecture/platform.md](.agents/architecture/platform.md) |
| Build UI, or touch themes and icons | [architecture/design-system.md](.agents/architecture/design-system.md) |
| Write any code | [guides/coding-standards.md](.agents/guides/coding-standards.md) |
| Write tests, or verify UI | [guides/testing.md](.agents/guides/testing.md) |
| Branch, commit, release, upgrade dependencies | [guides/maintenance.md](.agents/guides/maintenance.md) |

The full index is [.agents/README.md](.agents/README.md).

## Rules that always apply

1. **Never lose user data.** No silent overwrite, trash by default, and permanent deletion only with a confirmation token.
2. **Logic and UI are separate crates.** A `logic` crate never depends on GPUI.
3. **Slices never depend on other slices.** The app crate connects them.
4. **Parse, don't validate.** Turn raw input into a domain type once, at the boundary. Never re-check it, and never pass raw values inward.
5. **Make illegal states unrepresentable.** Use enums that carry data, not groups of `bool` and `Option`.
6. **Never block the UI thread.** `render` and event handlers do no I/O, including `Path::exists` and `metadata`.
7. **Paths are not strings.** File names may not be UTF-8. Convert only for display.
8. **Small files.** Aim for 200 lines or fewer; 300 is the limit, tests included.
9. **Every source file opens with a `//!` comment** saying what it owns and why. Inside, comment the reasoning that the code cannot show.
10. **Unit tests live beside the code.** Tests touch only temporary directories, never the real home or trash.
11. **Share on the third use.** Large or repeated pieces go to `foundation/`; small pieces used once or twice may be rewritten.

## Commands

```sh
cargo run -p onyx                    # run the app (ONYX_LOG=debug shows more)
cargo test -p <crate>                # quick loop for one crate
cargo xtask rules                    # repo rules only, about a second
cargo xtask check --fast             # rules, fmt, clippy, tests; skips UI crates
cargo xtask check                    # the same for everything, as CI does

# Look at the interface: gallery and app shell, light and dark, into .screenshots/
mkdir -p .screenshots
cargo run -p onyx-ui --example gallery --features test-support -- --save .screenshots
cargo test -p onyx -- --ignored save_screenshots --test-threads 4
```

## Finishing a task

- `cargo xtask check` passes. If something fails or was skipped, say so with the output.
- UI changes were looked at in screenshots and exercised in the running app, not only compiled. See [testing](.agents/guides/testing.md#seeing-the-ui).
- `.agents/state/` is current: `progress.md` always, `upcoming.md` when the queue moved, `project-map.md` when files moved, `memory.md` when you were surprised.
- A decision that is costly to reverse has a record in `.agents/decisions/`.
- Any commits follow the [git rules](#git-rules-strict-no-exceptions) above.
