# Maintaining the project

## A working session

1. **Orient.** Read `state/progress.md`, `state/upcoming.md` and `state/memory.md`. Check `git status` and recent commits.
2. **Choose.** Take the top item in `upcoming.md` unless the user asks for something else.
3. **Work** in small steps that each compile and pass tests.
4. **Verify** with `cargo xtask check`, and in the running app for UI changes.
5. **Record.** Update `.agents/state/` in the same change as the code.

If you must stop partway, write what is unfinished and the next concrete step in `progress.md`.

## Git

The binding rules are in [AGENTS.md](../../AGENTS.md#git-rules-strict-no-exceptions). In practice:

- `main` always builds and passes checks. Work on short-lived branches: `feat/…`, `fix/…`, `docs/…`, `chore/…`.
- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style`, `revert`. The scope is the slice or crate. Mention the feature ID when there is one.
- Before each commit, read `git diff --staged` and ask whether it is one change. Tests and `.agents` updates belong with the change they describe; unrelated cleanup does not.
- Each commit builds on its own, so `git bisect` stays useful.
- `.githooks/commit-msg` rejects co-author lines, badly formed subjects and missing bodies. It cannot judge whether a commit is atomic.
- `.claude/settings.json` turns off Claude Code's automatic commit attribution.

## Milestones

A milestone closes when its exit criteria are met, not when its task list is empty.

1. Check each exit criterion in the running app.
2. Set feature statuses in `features.md`.
3. Reduce the `progress.md` log to one summary.
4. Write the detailed plan for the next milestone from [the template](../templates/plan.md).
5. Review the architecture documents for anything that turned out differently.
6. Look for code that has reached its third copy, and files near the size limit.

## Dependencies

- Commit `Cargo.lock`.
- Monthly: run `cargo update`, `cargo deny check` and the tests. Apply security fixes at once.
- **GPUI Kit** gets its own branch. Read its changelog and GPUI's, update, run all UI tests, compare gallery screenshots, then recheck the limits listed in [platform](../architecture/platform.md#known-limits-of-gpui).
- **Rust** is pinned in `rust-toolchain.toml`. GPUI follows the latest stable release, so raise the pin soon after each one, and fix new clippy warnings in that same change.

## Continuous integration

| Job | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Format, clippy, repo rules, `cargo deny` | ✓ | clippy | clippy |
| Tests without UI | ✓ | ✓ | ✓ |
| UI tests | ✓ | from M10 | from M10 |
| Build the app | ✓ | ✓ | ✓ |

## Releases

Versions follow semantic versioning and stay at `0.x` until M10 is complete. One version covers the whole workspace. A release means: checks pass, ignored tests run by hand, the changelog is written for users, packages are built and opened once on each platform, and the commit is tagged `vX.Y.Z`.

Settings, session and undo journal files carry a format version. A new release must read the previous format, and must never delete a file it cannot parse; keep it under another name and start fresh.

## Bugs

| Level | Meaning | Response |
| --- | --- | --- |
| Critical | can lose or corrupt user data | stop other work, fix, add tests, record in `memory.md` |
| High | crash, freeze, or a core action fails | before new features |
| Normal | wrong but avoidable | queue in `upcoming.md` |
| Low | cosmetic | fix when nearby |
