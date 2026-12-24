# 0001: Use GPUI through `gpui-kit`

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

The project requires GPUI. As of today there are several ways to get it on crates.io:

| Option | Version | Notes |
| --- | --- | --- |
| `gpui` + `gpui_platform` | 0.3.0 | Official, from Zed. Pre-1.0: releases may break the API. Low-level elements only |
| `gpui-kit` | 1.1.0 | Pins `gpui` 0.3.0 and adds styled components, a code editor, virtual tables, headless UI tests and a driver |
| `gpui-ce` | 0.3.x | Community fork |

A file manager needs text input, menus, dialogs, virtual tables, a code editor and resizable panels. Building these on bare GPUI would take months and delay the parts that make Onyx special.

## Decision

Depend on `gpui-kit` with the official GPUI backend, and reach GPUI through its re-export. Do not add `gpui` directly, so there is only ever one version in the tree.

`onyx-ui` holds our look: tokens, and the components where Onyx should not resemble a stock app.

## Evidence

A small app with a 100,000-row list was built and run on Linux with Wayland (niri) on 2026-12-24. It worked with the stable toolchain and no extra system packages. A first debug build took 220 s with 6 jobs and used 3.4 GB; rebuilding after an edit to the app took 5 s. The lock file holds 852 packages.

## Consequences

- We start with a tested editor, table, input and accessibility support.
- `gpui_kit::test` runs UI tests without a window. The `driver` feature can click and type in the real app, and GPUI can render a view off-screen to an image. Together they let agents check their UI work.
- We rely on Longbridge to follow GPUI releases. If that stops, the way out is `gpui` plus a fork of the components we use. All licenses involved are Apache-2.0.
- Only UI crates see GPUI, so an API break cannot reach the logic.
- The `driver` feature allows full control of the app, so it must never be enabled in a release build.
