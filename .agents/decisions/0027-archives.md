# 0027: A locked helper unpacks archives, and the app writes the files

- **Status:** Accepted
- **Date:** 2026-12-30

## Context

Archives come from anywhere. They can name files outside of their folder, and broken ones can use up the memory or the stack, which would end the app with unsaved texts in it. The published reports about `zip`, `tar` and `sevenz-rust2` are mostly about their own functions for extracting.

## Decision

- **The helper of [0013](0013-decoding-process.md) decodes,** and sends entries and their bytes through a pipe. It cannot write files.
- **The app checks every name and writes** through `onyx-fs`, into a hidden folder beside the target. The `transfer` slice gives the final names. Functions of libraries that extract by themselves are never called.
- **Archives open in a tab of their own,** not as places in the folder view.
- **RAR is only read,** with `rars` (Apache).

## Measured

Prototype in release mode, on Linux, with files written to memory (`/tmp`). It had the process and the pipe, but not yet the lock (Landlock, seccomp) nor the checks of names.

| Archive | In one process | Helper and pipe |
| --- | --- | --- |
| tar.zst, 953 MB, 3385 files (three runs) | 1.51 to 1.53 s | 1.36 to 1.40 s |
| zip, 80 MB, 20 000 small files (three runs) | 0.51 to 0.53 s | 0.38 to 0.39 s |
| 7z, 122 MB, 2212 files (two runs) | 1.09 to 1.12 s | 1.10 to 1.12 s |
| tar.xz, 415 MB, only read (one run) | 5.16 s | 5.26 s |
| tar.zst, 953 MB, only read (two runs) | 1.03 to 1.04 s | 1.28 to 1.30 s |

The pipe costs time, but decoding and writing then happen at once, which makes up for it. For comparison, `bsdtar` took 1.49 s for the tar.zst, and `7z` 0.86 s for the 7z. With the lock and all checks of names, only reading the tar.zst took 1.39 and 1.43 s later that day. The helper used 6 MB for zst, 68 MB for xz, and 230 MB for a 7z with a dictionary of 64 MB.

## Consequences

- `onyx-platform::confined` needs a second way to answer, which streams.
- Archives with very large dictionaries are refused with a reason, because the memory of the helper is limited.
- The format of the pipe is ours, and the app parses it like any file from outside.

## Alternatives

- **Unpacking on a thread of the app:** simpler and not faster. A lack of memory would end the app.
- **Installed programs (`bsdtar`, `7z`):** not on every computer, and they write by themselves.
- **Archives as places in the folder view:** changes nearly every slice. It can come with M5.
