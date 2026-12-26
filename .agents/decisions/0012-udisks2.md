# 0012: Drives through UDisks2, over D-Bus

- **Status:** Accepted
- **Date:** 2026-12-26

## Context

Mounting, unlocking and ejecting (PLC-04, PLC-05) need rights that Onyx does not have. The list of mounts that the kernel keeps says nothing about a drive that is plugged in but not mounted.

## Decision

- **UDisks2 does it.** GNOME, KDE and most other desktops use it, so a drive ends up in the same place whoever mounts it, and polkit decides who may. Polkit asks for passwords in a window of its own, never Onyx.
- We speak to it over D-Bus with **`zbus`**, which GPUI brings along anyway. It is MIT and written in Rust.
- It adds to the list of mounts and does not replace it. Without UDisks2 the sidebar shows what it showed before.
- A drive is known by the name that UDisks2 gives it, which stays inside of `onyx-platform` and comes back unchanged.
- Nothing is ever forced. A drive that is in use stays mounted, and the user is told.
- The passphrase of an encrypted drive goes to UDisks2 and is not kept, neither in a file nor in a keyring.

## Consequences

- Listing drives now asks another program, on the thread of the sidebar, with a limit of a few seconds.
- Ejecting is about the whole device: every volume on it is unmounted and locked, and then it is switched off.
- Windows and macOS have a service that says it is not available, until M10.

## Alternatives

- **Running `udisksctl`:** its output is made for people and changes, and a passphrase would need a terminal.
- **GVfs:** would also bring network places, but pulls in GLib and its main loop.
- **`mount` with elevated rights:** works for administrators only, and we would have to handle passwords.
