# 0028: Pages are drawn by an engine that is not part of Onyx

- **Status:** Accepted
- **Date:** 2027-01-01

## Context

The user wants a basic browser in Onyx: for HTML files, and for websites. It shall be light and do most of what websites want, and no Chromium shall be built into Onyx.

## Decision

- **WPE WebKit of the system is the usual engine on Linux.** Onyx opens the library while it runs (`dlopen`), so it also starts where there is none, and nothing of it is in our packages.
- **The library runs in a helper,** which is Onyx itself with `--browser-engine`. Pages have processes of their own below that, locked in by WebKit. If one breaks, Onyx goes on.
- **A Chromium of the user can draw instead:** Chromium, Chrome, Brave, Edge or Vivaldi, without a window, through a pipe with the DevTools protocol. It gets a profile of its own and never sees that of the user.
- **Without such a browser one can be downloaded:** `chrome-headless-shell` from Chrome for Testing, 132 MB to load and 282 MB unpacked. Only when the user asks.
- **Or nothing is drawn in Onyx,** and pages open in the default browser. That is the usual choice on Windows, which has no WebKit as a library.
- **Both kinds look the same to the rest:** `Engine` takes an `Order` for a tab, and a channel tells `News` of it. A picture of the page comes as pixels.
- **A file has an address of its own, not `file://`.** Each request ends in `Site`, which gives what is in one folder, and neither hidden files nor what links lead out to. Websites get nothing from there.

## Measured

On a laptop with Linux, 1080p, in the prototype:

| | WebKit | Chrome |
| --- | --- | --- |
| Pictures in a second while scrolling | 144 | about 45 |
| Memory | 215 to 420 MB | about 610 MB |
| First picture | below 1 s | 4 to 5 s |

## Consequences

- The package `wpewebkit` is a wish, not a need. Without it the tab says how to get an engine.
- Films want `gst-libav` and `gst-plugins-bad`. WebKit for WPE has no WebGPU, no push messages, no passkeys and no protected films (EME).
- Our declarations of the library are written by hand (`webkit/helper/ffi`), and a new major version needs a look at them.
- The download comes from Google over HTTPS. The list of versions has no checksums, so nothing else is checked.

## Alternatives

- **Chromium built in (CEF):** over 200 MB in every package, and releases in step with its security fixes.
- **WebKitGTK:** wants a window of GTK, which cannot be inside one of GPUI on Wayland.
- **Servo:** too many websites do not work yet.
