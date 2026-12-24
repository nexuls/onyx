# 0005: Blocking I/O on our own threads, no Tokio

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

GPUI has its own foreground and background executors. File system calls block, and on a dead network mount they can block for minutes.

## Decision

`onyx-jobs` owns a small I/O thread pool with a limit per volume, plus one thread for each long job. Results reach the UI over bounded channels that GPUI tasks await. We add no Tokio runtime.

## Consequences

- A stuck mount cannot starve sorting, highlighting or drawing.
- Logic code is ordinary blocking Rust, which is simple to write and test.
- Crates that require Tokio are out, or need isolating. Remote sources may need this decision revisited.

## Alternatives

- **GPUI's background executor for everything:** simplest, but stuck calls occupy its threads.
- **Tokio:** its file API uses a blocking thread pool underneath, so it adds a second runtime without solving the problem.

## Update, 2026-12-25

Long jobs have their threads in `onyx-jobs`. The pool for short work is not built, because nothing needed it yet: folders have their own threads ([0007](0007-one-thread-per-open-folder.md)).
