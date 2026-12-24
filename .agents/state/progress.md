# Progress

**Now:** M0 is built, except that CI has never run. The app opens an empty window, and its theme and icons can be chosen.
**Milestone:** [M0](../plans/m0-foundation.md), waiting for a GitHub remote.
**Next step:** [M1](../plans/m1-browse.md), task 1, once the user agrees.

Newest entry first. Each entry says what changed, how it was checked, and what was left open.

## Log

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
