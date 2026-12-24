# Coding standards

`rustfmt` decides formatting and `clippy` decides most style. This page covers what they cannot.

## Files

- One concept per file, named after it. Aim for 200 lines or fewer; 300 is the limit, tests included.
- `lib.rs` holds the crate's docs, module list and public exports, nothing else.
- When tests push a file over the limit, move them to `<module>/tests.rs`. They are still beside the code.
- Prefer `foo.rs` with a `foo/` folder over `foo/mod.rs`.

## Comments

**Every source file starts with a `//!` header.** Say what the file owns, why it exists, and anything a reader must know before changing it. Three to ten lines is typical.

```rust
//! Natural ordering for file names, so that `photo2` sorts before `photo10`.
//!
//! Sorting a large folder compares each name many times, so this module builds
//! a [`SortKey`] once per entry instead of parsing digits in every comparison.
//!
//! Names that are not valid UTF-8 are compared by their raw bytes and sort last.
//! That keeps the order total, which `sort_by` requires.
```

**Public items** have a `///` comment that states their guarantee, not a repeat of the name.

**Inside functions**, match the comments to the difficulty:

| Code | Comments |
| --- | --- |
| Plain and readable | none |
| A choice that looks odd or could be "simplified" wrongly | one line saying why |
| Algorithms, state machines, concurrency | a short outline before, then notes at the hard steps |
| Data safety, `unsafe`, OS quirks | thorough: what may go wrong and how this prevents it, with a link |

Do not write comments that restate the code, narrate its history or keep dead code. `TODO` needs a feature ID or a line in `upcoming.md`.

## Types and errors

See [domain types](../architecture/domain-types.md). In short: private fields, one parser, enums over flags, `NonEmpty` over "assume not empty".

- Library crates define errors with `thiserror`. Only `app` and `xtask` use `anyhow`.
- No `unwrap`, and no `panic!` in reachable code. `expect` is allowed when the message states the invariant that makes it impossible. Tests may unwrap.
- Avoid `bool` parameters. Two-variant enums read better at the call site.
- `match` our own enums fully, without `_`.

## Unsafe

Denied by default. Only `onyx-fs` and `onyx-platform` may opt in, per module, for OS calls that have no safe wrapper. Every block has a `// SAFETY:` comment.

## GPUI

- `render` builds elements from state that is already there. No I/O, no locks, no heavy work.
- Put state in the smallest entity that needs it, so `cx.notify()` redraws little.
- Hold `WeakEntity` in callbacks and tasks that might outlive a view, to avoid cycles.
- Give interactive elements stable IDs based on the entry, not the row number.
- Long lists are always virtual (`uniform_list` or the Kit's data table).
- User commands are GPUI actions, so the menu, key bindings and palette share one definition.
- Keep views short: build pieces with small functions that return `impl IntoElement`.

## Dependencies

Before adding one, check that it earns its place: could 50 lines replace it, is it maintained, does it build on all three platforms, is its license permissive?

- Versions go in `[workspace.dependencies]`; crates use `workspace = true`.
- Turn off default features we do not use.
- `cargo deny` blocks unlisted licenses and known vulnerabilities. Ask the user before adding any copyleft dependency.

## Naming

| Thing | Style | Example |
| --- | --- | --- |
| Crates | `onyx-<slice>`, `onyx-<slice>-ui` | `onyx-browse-ui` |
| Views | noun ending in `View`, `Bar`, `Panel` or `Dialog` | `PathBar` |
| Events | past tense, what happened | `BrowseEvent::Opened` |
| Actions | imperative, what to do | `NewTab` |
| Parsers | `parse`, returning `Result` | `AbsPath::parse` |
