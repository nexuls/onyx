# M0: Foundation

**Goal:** a themed Onyx window opens, and the project's rules are enforced by tools instead of memory.
**Features:** none complete; this prepares APP-01

## Exit criteria

- [ ] `cargo run -p onyx` opens a window with the Onyx theme on Linux
- [ ] `cargo xtask check` passes, and fails when a rule below is broken on purpose
- [ ] The gallery shows tokens and first components in light and dark
- [ ] A test saves an off-screen screenshot, and a driver script controls the running app
- [ ] The user has seen the gallery and agreed on the visual direction

## Tasks

### 1. Workspace

- Root `Cargo.toml` with `[workspace.package]`, `[workspace.dependencies]`, `[workspace.lints]`, resolver 3 and edition 2024.
- Crates: `app/onyx`, `foundation/core`, `foundation/ui`, `foundation/testkit`, `xtask`. Add the others when their first real code arrives, not as empty shells.
- `rust-toolchain.toml` pinned to the current stable release, with `rustfmt` and `clippy`.
- Development profile: line-table debug info only, with dependencies optimised if scrolling feels slow in debug builds.
- **Done when:** `cargo build` succeeds from a clean clone.

### 2. Lints

Starting point for `[workspace.lints]`:

```toml
[workspace.lints.rust]
unsafe_code = "deny"              # onyx-fs and onyx-platform opt in per module
missing_docs = "warn"
unreachable_pub = "warn"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
unwrap_used = "warn"
panic = "warn"
todo = "warn"
dbg_macro = "warn"
wildcard_enum_match_arm = "warn"
module_name_repetitions = "allow"
```

- CI runs clippy with `-D warnings`. Warnings stay warnings locally, so work in progress still compiles.
- `clippy.toml`: allow unwrap in tests, and add `disallowed-methods` for `std::fs` write functions outside `onyx-fs`.
- `rustfmt.toml`: stable options only.
- **Done when:** a deliberate `unwrap` and a deliberate `std::fs::remove_file` both fail the check.

### 3. `cargo xtask check`

- Runs formatting, clippy, tests and the repo rules. Independent steps run together where they do not fight over the build lock.
- Repo rules, each with a clear message naming the file: `//!` header present, 300-line limit, layer rules from `cargo metadata`, and working links in `.agents`.
- Also check that `core.hooksPath` is set to `.githooks`, and cover the `commit-msg` hook with tests.
- `--fast` skips UI crates.
- **Done when:** each rule has a test with one passing and one failing example.

### 4. First domain types

- In `onyx-core`: `AbsPath`, `EntryName`, `NewName`, `ByteSize`, `NonEmpty`.
- Unit and property tests, including names that are not UTF-8.
- **Done when:** the [type checklist](../architecture/domain-types.md#checklist-for-a-new-type) holds for each.

### 5. Theme and gallery

- In `onyx-ui`: layers, vein colours, kind colours, spacing, radius, density and motion, in light and dark, mapped onto the GPUI Kit theme.
- First components: file icon, vein, capacity bar, entry row.
- A gallery example, and a contrast test over the tokens.
- In `onyx-testkit`: one call that renders a view off-screen and saves the image, see [testing](../guides/testing.md#seeing-the-ui).
- **Done when:** screenshots in both themes have been shown to the user.

### 6. App shell

- A window with title bar, empty sidebar and content area, opened through `gpui_kit::open_window`.
- A `driver` feature that passes through to GPUI Kit. The build fails if it is enabled without debug assertions.
- Logging to stderr, with the level set by an environment variable.
- **Done when:** a driver script finds the sidebar and quits cleanly, on Wayland and on X11.

### 7. Continuous integration

- Workflows matching the table in [maintenance](../guides/maintenance.md#continuous-integration), with build caching.
- `deny.toml` with the allowed licenses.
- Run the `commit-msg` hook over every new commit, since a local hook can be missing.
- **Done when:** green on all three platforms. If there is no remote yet, the files exist and this stays open in `upcoming.md`.

## Risks

| Risk | Plan |
| --- | --- |
| UI crates are slow to compile | Logic crates stay free of GPUI; try the `mold` linker; keep features minimal |
| Hosted CI has no GPU for off-screen rendering | Try a software Vulkan driver; otherwise run screenshot tests locally only |
| GPUI Kit's look is hard to change | Task 5 finds out early, before views depend on it |

## Not included

- Reading any folder: that is M1.
