# 0024: Linux and Windows, without macOS

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

CI ran on Linux, Windows and macOS. Two runs of CI on 2026-12-29 found no free Mac and had to wait, and the app was never used on one by hand. A release for macOS would also need a paid certificate.

## Decision

- **macOS is dropped** from CI, the bug hunt and releases, as the user wished: it costs too much time and money.
- **Linux and Windows are the supported systems.** A release has an AppImage and an archive for Linux, and an installer and an archive for Windows.
- **The code for macOS stays** where it exists. It is no longer checked, and may stop compiling. New features need nothing for it.

## Consequences

- One run of CI has two systems instead of three, and nobody waits for a Mac.
- What was planned for macOS in M10 falls away.
- Coming back means a row in the workflows, a package, and repairing what broke. The state of the last run is in the log of [progress](../state/progress.md).

## Alternatives

- **Blacksmith or other paid runners:** not for repositories of a person, or they cost money for each minute.
- **Only compiling for macOS:** needs the same runner, because of the interface.
- **Removing its code:** saves little, and makes coming back harder.
