# Progress

**Now:** planning is complete. There is no application code yet.
**Milestone:** M0 has not started. See [the plan](../plans/m0-foundation.md).
**Next step:** task 1 in [upcoming](upcoming.md).

Newest entry first. Each entry says what changed, how it was checked, and what was left open.

## Log

### 2026-12-24: Project planned

- Created the git repository, `AGENTS.md` with the `CLAUDE.md` symlink, and this knowledge base.
- Compared the ways to use GPUI and chose `gpui-kit` 1.1.0 ([0001](../decisions/0001-gpui-kit.md)).
- Proved it with a throwaway app, which is not in the repository. It built, opened a window under Wayland, obeyed the driver, and rendered off-screen to an image.
- Read the GPUI Linux sources for file manager needs and recorded [the gaps](../architecture/platform.md#known-limits-of-gpui): no file clipboard, no drag-out on X11, no video surface.
- Added the user's strict git rules, enforced by a `commit-msg` hook that was tested with good and bad messages.
- The user chose MIT and GitHub, and accepted the Strata direction for now ([answers](../decisions/README.md#settled-by-the-user)).
- **Not checked:** anything on Windows or macOS.
