# 0008: Panes as cards, without a title bar

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

The user asked for a workspace: tabs that can be dragged and shown next to each other, as in their project Lexia, and the layout of another project of theirs, with a sidebar on the base layer and content in rounded containers. Split view was planned for M6 with exactly two panes.

## Decision

- A window holds a **binary tree of panes**. A split is horizontal or vertical and has a share. A leaf is a pane with its own tabs. `Workspace` in `onyx-workbench` owns the tree and knows nothing about drawing.
- A pane always has a tab, and a window always has a pane. Closing the last tab of a pane closes the pane.
- Each pane is a **card with its own strip of tabs**. The strips replace the title bar: they drag the window and hold its buttons.
- `WorkspaceView` in `onyx-workbench-ui` calculates every area in pixels itself, rather than leaving it to flexible boxes.

## Consequences

- Any arrangement is possible, and a drop needs only a pane and a side.
- Exact areas make it possible to animate them, and to know what lies under the pointer.
- The same folder can be open in several panes. Each has its own feed and thread ([0007](0007-one-thread-per-open-folder.md)).
- Narrow panes are common, so views must adapt to the width of their pane and not to the window. The list drops its columns, for example.
- Copying between two panes, usual in other file managers, has a place to go in M2.

- Since 2027-01-01 the user can also have the same panes from edge to edge, without gaps and corners. Only the sizes differ, see the [design system](../architecture/design-system.md).

## Alternatives

- **Two fixed panes, as in Dolphin:** simpler, but not what the user asked for.
- **The dock of GPUI Kit:** has panels and splits, but its look and its dropping differ from what the user showed, and it would own state that belongs in a logic crate.
- **One strip of tabs for the whole window:** cannot say which tab belongs to which pane.
