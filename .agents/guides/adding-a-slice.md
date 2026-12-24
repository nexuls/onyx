# Adding a slice or a feature

## A feature in an existing slice

1. Find its ID in [features](../product/features.md), or add one. Set it to `building`.
2. Write the types in the logic crate first. Go through the [type checklist](../architecture/domain-types.md#checklist-for-a-new-type).
3. Write the behaviour with its unit tests. No window needed yet.
4. Build the view, using tokens and components from `onyx-ui`. Cover every state in the [design system](../architecture/design-system.md#states-every-view-needs). Describe its keys in `shortcuts()`, and add that to `app/onyx/src/settings/actions.rs`.
5. Expose the command as an action with a key binding and a menu entry.
6. Emit events for anything outside the slice, and wire them in `app/onyx`.
7. Check it in the running app, then follow "Finishing a task" in [AGENTS.md](../../AGENTS.md).

## A new slice

First check that it is one. A slice is something a user would name as a feature, and it can be removed without breaking the others. If it only supports other slices, it belongs in `foundation/`.

1. Create `slices/<name>/logic` and, if it has views, `slices/<name>/ui`.
2. Name the crates `onyx-<name>` and `onyx-<name>-ui`. Inherit version, edition and lints from the workspace.

   ```toml
   [package]
   name = "onyx-search"
   version.workspace = true
   edition.workspace = true

   [lints]
   workspace = true

   [dependencies]
   onyx-core.workspace = true
   ```

3. Write the header in `lib.rs`: what the slice owns and what it does not.
4. Add both crates to `[workspace.dependencies]`, and wire the slice in `app/onyx`.
5. Update the slice list in [slices](../architecture/slices.md) and the [project map](../state/project-map.md).
6. Run `cargo xtask check`, which verifies the dependency rules.
