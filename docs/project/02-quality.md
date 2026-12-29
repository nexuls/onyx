# Quality

What keeps the code in order, and how it is enforced. A rule that a machine checks is marked **automatic**. The others depend on whoever makes the change.

## Checks

`cargo xtask check` runs all of these, and has to pass before work is finished:

| Step | Checks |
| --- | --- |
| Rules | the project's own rules, below |
| Format | `cargo fmt --check` |
| Clippy | `all` and `pedantic`, warnings are errors, in every crate and test |
| Tests | the whole workspace |

It passed on 2026-12-29 at commit `a065017`. The output is in [testing](04-testing.md#the-full-check).

## Rules

| Rule | Enforced |
| --- | --- |
| Slices never depend on slices; logic never on GPUI | automatic, `xtask` |
| A source file has at most 300 lines | automatic, `xtask` |
| Every source file opens with a comment on what it owns and why | automatic, `xtask` |
| Links in `AGENTS.md` and `.agents/` lead somewhere | automatic, `xtask`. **Not yet** for `README.md`, `CONTRIBUTING.md` and `docs/` |
| Buttons come from one shared component | automatic, `xtask` |
| Files are only written through `onyx-fs` | automatic, Clippy `disallowed-methods` |
| No `unsafe` | automatic, denied by the compiler. There is none in our code |
| No `unwrap`, `panic!`, `todo!` or `dbg!` outside of tests | automatic, Clippy |
| Our own enums are matched in full, without `_` | automatic, Clippy |
| Commit messages have the right form and a body | automatic, git hook |
| One logical change in each commit | by hand |
| Every bug fix starts with a failing test | by hand |
| `render` does no I/O | by hand |
| Interface changes are looked at in pictures and in the running app | by hand |

An exception to a lint needs a written reason, and Clippy checks that too.

## What this looks like in numbers

- The longest source file has exactly 300 lines, the average 136.
- 78 % of the files keep the stricter aim of 200 lines.
- No `TODO` or `FIXME` is in the code. Open work is in [`upcoming.md`](../../.agents/state/upcoming.md).

More is in [stats](06-stats.md).

## Weak points

- **CI is paused.** Since 2026-12-25 it runs only when started by hand, so all of this depends on running the check locally. Nothing on the server stops a bad push.
- **The last CI run that got through did not pass everywhere.** One test failed on Windows, one on macOS, and one license was rejected.
- **`cargo deny` is not part of `cargo xtask check`.** It runs only in CI, so it is not running at all now. Run by hand on 2026-12-28, it [found a vulnerability](03-security.md#dependencies) that nobody had noticed.
- **The CI file is out of date.** On Windows and macOS it leaves out five interface crates by name. There are 15 slices with an interface today, so the others would be tested there by accident.
- **No coverage is measured.** We know how many tests there are, not how much of the code they reach.
- **Few people have looked at it.** See [how it is built](07-ai-development.md).
