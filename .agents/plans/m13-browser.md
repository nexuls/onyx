# M13: A small browser

**Goal:** HTML files are seen as pages right where they are edited, and websites open in tabs, without a browser inside of Onyx.
**Features:** WEB-01 to WEB-08, see the [catalogue](../product/features.md#browser-web).

**Status:** built on 2027-01-01, as the user wished. Decisions: [0028](../decisions/0028-browser-engines.md).

## How it is built

| Part | Where | Does |
| --- | --- | --- |
| Engines | `onyx-platform::browsing` | `webkit/` and `chromium/` take orders and tell news. `site.rs` decides which files a page gets |
| Rules | `slices/web/logic` | Addresses, which folder a page may use, choice of the engine, download, clearing |
| Views | `slices/web/ui` | `WebModel` has the one engine for all tabs, `WebView` is one tab |
| The app | `files/web.rs`, `web.rs`, `settings/pages/browser.rs` | Tabs, the command, the settings |

- The engine starts with the first page that is on screen, and ends 60 seconds after the last tab. Tabs behind others start none.
- Websites that stay logged in share one session. Files, and all others, have one that is gone with the tab.
- A page is loaded again when Onyx saves it, or a style, script or JSON file in its folder.

## Exit criteria

- [x] An HTML file with styles, scripts and data works, and cannot read a `.env` beside it
- [x] A button leads from the text to the page and back
- [x] Links, new tabs, questions, lists, downloads, finding and zooming work in both engines
- [x] The engine can be changed while tabs are open
- [ ] A week of daily use by the user

## Still open

- [ ] An input method in a page, in the real app
- [x] The download from inside the settings, in the running app: it loads, is chosen and draws a page
- [ ] Windows: only the default browser is there, and it was not tried. Chromium needs its pipe passed on in another way
- [ ] Extensions, passwords that are filled in, bookmarks and a history are not planned
