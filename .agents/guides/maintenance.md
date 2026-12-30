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

[ci.yml](../../.github/workflows/ci.yml) runs after every push to `main`, for every pull request, and before a release.

| Job | Linux | Windows |
| --- | --- | --- |
| Format, repo rules, commit messages, licenses and sources | ✓ | |
| Known vulnerabilities | shown only | |
| Clippy | ✓ | ✓ |
| Build the app, without optimisation | ✓ | ✓ |
| All tests, `cargo xtask test` | ✓ | ✓ |

"Shown only" means that a failure is in the log and does not fail the run. Look at it now and then.

Clippy, the build and the tests run side by side, each with a cache of its own. Keep all tests in one call of cargo: every other choice of crates asks for other features, and most dependencies are built again. A cache is saved only after a job that passed, and used until `Cargo.lock` changes. So the first run after that is slow, above all on Windows.

[hunt.yml](../../.github/workflows/hunt.yml) looks for crashes in the running app. It is started by hand, see [testing](testing.md#bug-hunt).

Check changes of workflows with [actionlint](https://github.com/rhysd/actionlint). Scripts with more than a few lines belong into `xtask` or `packaging/`, where they can be tried without a push.

## Releases

Versions follow semantic versioning and stay at `0.x` until M10 is complete. One version covers the whole workspace.

1. Write what users should know under "Unreleased" in [CHANGELOG.md](../../CHANGELOG.md). New features, fixes and speed are added from the commits since the last release, so their subjects are read by users.
2. Run the ignored tests by hand, see [testing](testing.md), and a bug hunt.
3. On GitHub: Actions, Release, Run workflow, on `main`, with the kind "release". Choose which part of the version to raise, or write the version. For the first time, try it with "dry run".
4. Download the packages and open each of them once on a real computer.

[release.yml](../../.github/workflows/release.yml) runs all checks, raises the version, builds the packages for each system, installs them and starts them once. Only then it pushes the commit with the new version together with the tag `vX.Y.Z`, and publishes the release with notes and checksums. If anything fails before, nothing was changed. If `main` moved on in the meantime, start it again.

### Test versions

To try something in the installed app, choose the kind "test". It makes `X.Y.Z-test.N` from `main`, without the checks and without ARM, and pushes only a tag. Copies with "Also offer test versions" in Settings, General, find it at their next look, or at once with "Check for updates" there. It is a pre-release on GitHub, so nobody else gets it.

### The key for updates

Releases are signed, [0025](../decisions/0025-updates.md). `packaging/make-key.sh` makes the key, once and for ever: the private half goes to `~/onyx-update-key.pem` and to the secret `UPDATE_KEY` on GitHub, the public half into `slices/updates/logic/key.der`, which is committed. Without a key, a release stops at its first step, and Onyx only links to the page of a new version. **Keep the private half in a second place, never in the repository.** Copies that are installed trust only this one.

### In general

The first half of a release can be tried locally: `cargo xtask release prepare minor` only changes files.

Settings, session and undo journal files carry a format version. A new release must read the previous format, and must never delete a file it cannot parse; keep it under another name and start fresh.

| File | Made by |
| --- | --- |
| `onyx-X.Y.Z-linux-x86_64.AppImage`, `-aarch64.AppImage` | `packaging/linux/appimage.sh` |
| `onyx-X.Y.Z-linux-x86_64.tar.gz`, `-aarch64.tar.gz` | `packaging/linux/package.sh` |
| `onyx-X.Y.Z-windows-x86_64-setup.exe` | `packaging/windows/onyx.iss`, through `package.sh` |
| `onyx-X.Y.Z-windows-x86_64.zip` | `packaging/windows/package.sh` |
| `SHA256SUMS`, `SHA256SUMS.sig` | `packaging/sign.sh` |

`try.sh` beside them installs and starts what was made. Run only one `xvfb-run` at a time: started together, they can share one screen, and the first to end closes it for all.

### What an updater relies on

Copies that are installed look for these, so do not change them:

- **The names** in the table above, and the tags `vX.Y.Z` and `vX.Y.Z-test.N`. Onyx reads `https://api.github.com/repos/nexuls/onyx/releases`. The addresses are in `foundation/core/src/links.rs`.
- **Windows:** the installer runs silently with `/VERYSILENT`, closes Onyx, and replaces it in the same folder without an administrator. `/STARTONYX=yes` starts Onyx afterwards. Its `AppId` must never change.
- **AppImage:** while it runs, `$APPIMAGE` is the path of the file to replace.
- **The signature:** `SHA256SUMS.sig` holds the 64 bytes of an Ed25519 signature of `SHA256SUMS`.

To try an update without a release, start a debug build with `ONYX_UPDATES_FROM=http://127.0.0.1:8765` and `ONYX_UPDATES_KEY=<public key, DER>`. The server needs `releases.json`, as GitHub answers it, and `download/vX.Y.Z/` with the package and what `sign.sh` made. `APPDIR` with the folder of the program and `APPIMAGE` with some file make it believe that it is an AppImage. That file is replaced.

### The Windows app, built on Linux

Tried on 2026-12-29 with Rust 1.100.1 and GPUI 0.3.0. Nothing has to be installed; everything can be unpacked in a folder.

1. `rustup target add x86_64-pc-windows-gnullvm`, and unpack [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases) (the `ucrt` one) for the compiler and linker.
2. Make the shaders of GPUI with `vkd3d-compiler`, since Microsoft's `fxc.exe` runs only on Windows. The eight names stand in `build.rs` of `gpui_renderer_d3d11`. For each, `vertex` with `vs` and `fragment` with `ps`: `vkd3d-compiler -x hlsl -b dxbc-tpf -p vs_4_1 -e quad_vertex -o quad_vs.cso shaders.hlsl`.
3. Set `GPUI_SHADERS_DIR` to their folder, `CC_`, `CXX_` and `AR_x86_64_pc_windows_gnullvm` and `CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER` to the tools of llvm-mingw, and the `RUSTFLAGS` of the target to `-C target-feature=+crt-static`.
4. `cargo build --release -p onyx --target x86_64-pc-windows-gnullvm`

Wine 11 loads the shaders, but its DirectWrite lacks what GPUI needs, so the app ends before its window opens. It has to be tried on a real Windows.

## Bugs

| Level | Meaning | Response |
| --- | --- | --- |
| Critical | can lose or corrupt user data | stop other work, fix, add tests, record in `memory.md` |
| High | crash, freeze, or a core action fails | before new features |
| Normal | wrong but avoidable | queue in `upcoming.md` |
| Low | cosmetic | fix when nearby |
