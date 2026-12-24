# 0007: One thread for each open folder

- **Status:** Accepted
- **Date:** 2026-12-24
- **Adds to:** [0005](0005-blocking-io-threads.md)

## Context

The user wants changes on disk to appear at once. A listing alone is a short task that suits a pool, but a folder that stays open has to be watched, read again and sorted for as long as it is on screen. Splitting that between a pool, a watcher and the UI raises the question of who owns the rows, and in which order results apply.

## Decision

A `Feed` in `onyx-browse` owns one thread for each open folder. That thread watches the folder first, then lists it, and then applies changes as they come. It also sorts and filters, and publishes finished `Snapshot`s that the view only draws. Dropping the feed ends it.

The parent folder is watched as well, so a folder that is deleted and created again comes back.

## Consequences

- Nothing is missed between listing and watching, because watching starts first.
- One owner of the rows, so no locks and no stale results. A view that moves on drops its channel with the feed.
- A dead network mount blocks only the tab that shows it.
- One thread and a few watches for each open tab. That is cheap up to hundreds of tabs.
- `onyx-jobs` is not needed for listing. It arrives in M2 with copying.

## Alternatives

- **A shared I/O pool, as 0005 planned for listing:** needs a limit for each volume, generation numbers and an owner for the rows.
- **One watcher for the whole app:** fewer system resources, but every folder shares one queue, and a flood in one delays the others.
