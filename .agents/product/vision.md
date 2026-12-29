# Vision

Onyx is a file manager people enjoy opening: fast enough to trust, expressive enough to like, and careful with their files.

## Who it is for

- **Everyday Linux users** who want one good file manager on any desktop, not one tied to GNOME or KDE.
- **Keyboard-driven power users** who want tabs, panes, a command palette and no waiting.
- **People who move between systems** and want the same tool on Linux and Windows.

## Principles, in priority order

1. **Safe.** Losing a file is the worst bug we can ship. Safety wins over speed and looks.
2. **Fast.** The window never freezes, even on a dead network mount or a folder with 100,000 entries.
3. **Clear.** The app always shows where you are, what is selected and what is running.
4. **Expressive.** Colour, depth and motion carry meaning. See [design system](../architecture/design-system.md).
5. **Extensible.** New features arrive as new slices, without rewriting old ones.

## Scope

Local files are the priority. The types leave room for other sources, such as archives and remote servers. Remote servers (SFTP, S3, FTP) follow once local work has proved solid in daily use.

**Not planned:** a desktop shell or icon manager, a cloud sync client, a full IDE, or a non-linear media editor. Editing text, a terminal and everyday git are in scope; replacing a code editor is not. Remote servers are browsed and copied to, not kept in sync.

## Performance targets

These are goals, not measurements. M1 adds benchmarks, and results go in `state/progress.md`.

| Situation | Target |
| --- | --- |
| Cold start to a usable window | under 400 ms |
| First rows of a 100,000-entry folder (warm cache) | under 100 ms |
| Same folder fully listed and sorted | under 1 s |
| Scrolling | no dropped frames at 120 Hz |
| Response to any key or click | within one frame, even while jobs run |
| Idle CPU | about 0% |

## Success

The project has met its first goal when the author uses Onyx as their only file manager on Linux for two weeks without reaching for another. We expect that after M4, at the [checkpoint](../plans/roadmap.md#checkpoint-daily-use).
