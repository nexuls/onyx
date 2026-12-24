# 0002: Each slice is a logic crate and a UI crate

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

The user asked for vertical slices with logic and UI separate, in a Cargo workspace. The separation can be a convention (modules in one crate) or a fact (two crates).

## Decision

Two crates per slice: `slices/<name>/logic` and `slices/<name>/ui`. A slice with no UI, or no logic, has only the one it needs.

## Consequences

- Using GPUI from logic does not compile. No review is needed to keep the rule.
- Logic tests build without GPUI, so the usual edit and test loop stays short.
- There are more `Cargo.toml` files. Workspace inheritance keeps each to a few lines.
- Slices cannot call each other, so the app crate has wiring code. This is the price of keeping them independent.

## Alternatives

- **One crate per slice with `logic` and `ui` modules:** fewer crates, but the rule depends on discipline, and every logic test compiles GPUI.
- **Layered crates (`domain`, `services`, `ui`):** each feature is spread over the whole tree. Not what was asked for.
