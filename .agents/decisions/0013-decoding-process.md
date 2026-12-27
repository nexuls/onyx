# 0013: Files from anywhere are decoded in a process of its own

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Previews and thumbnails (PRV-01, PRV-09) read files that nobody has checked, often without being asked to. A thread survives a panic, but not a stack overflow or a lack of memory. Those end the whole app, with unsaved texts in it.

## Decision

- **Onyx starts itself again as a helper** that only decodes. The app opens the file and hands it over through a socket. Pixels come back in shared memory (`memfd`).
- The helper limits its own memory, and gives up files and the network with Landlock before it reads the first byte. The crate `landlock` is MIT or Apache and needs no `unsafe` from us.
- A filter of system calls (seccomp, through the crate `seccompiler`, Apache or BSD) refuses sockets and starting programs. Older versions of Landlock leave local sockets open, and through those a program can ask the desktop to start another. Fonts may be read, since drawings need them.
- An answer has a time limit. A helper that dies or is late is replaced, and the file is not tried again.
- It must not leave core dumps, which would hold pieces of the files and make its end slow (0.6 s in the trial).

## Measured

In the trial:

A helper starts in under 1 ms, not counting libraries that GPUI brings. A small picture of a photo with 12 megapixels takes 55 ms, through the helper or not. One of 4000 × 3000 takes 376 instead of 328 ms. Opening `/etc/hostname` and a connection were both refused. After endless recursion, 3 GB of memory and an endless loop, the next picture came as usual.

In the app, with the program as it is: a helper starts in 4 ms and uses 15 MB. 18 280 pictures and drawings of this computer were all read, half of the drawings in under 1.6 ms. Files made to do harm took between nothing and 3 s, and the app used 0.6 MB more afterwards.

## Consequences

- Making JPEGs smaller while decoding matters more than the process: `jpeg-decoder` needs 55 ms for 256 px and about 330 ms for the full size.
- Whoever waits no longer lets go of the answer. Work of less than 0.1 s is finished anyway, and longer work ends with its helper.
- Windows and macOS get the process with its time limit first, one for each file, and their own ways to lock it in M10.

## Alternatives

- **Threads:** the details in the properties (PRP-10) did that at first. They are read by a helper of their own now.
- **`glycin` of GNOME:** does the same for pictures, but needs its loaders installed and is under MPL or LGPL.
- **`bwrap`:** is not installed everywhere, and slower to start.
