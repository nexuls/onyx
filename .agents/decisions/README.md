# Decision log

One file per decision that would be costly to reverse. Copy [the template](../templates/decision.md) and take the next number.

Do not rewrite an accepted decision. Write a new one, and mark the old one `Superseded by NNNN`.

| No. | Decision | Status | Made by |
| --- | --- | --- | --- |
| [0001](0001-gpui-kit.md) | Use GPUI through `gpui-kit` | Accepted | GPUI: user; `gpui-kit`: agent |
| [0002](0002-slices-as-crate-pairs.md) | Each slice is a logic crate and a UI crate | Accepted | Slices and separation: user; crate split: agent |
| [0003](0003-parsed-domain-types.md) | Parsed domain types at every boundary | Accepted | user |
| [0004](0004-file-clipboard.md) | Our own file clipboard on Linux | Accepted | agent |
| [0005](0005-blocking-io-threads.md) | Blocking I/O on our own threads, no Tokio | Accepted | agent |
| [0006](0006-system-themes.md) | Take colours and icons from system themes, not widgets | Accepted | System themes: user; how: agent |
| [0007](0007-one-thread-per-open-folder.md) | One thread for each open folder, which lists, watches and sorts | Accepted | Live updates: user; how: agent |
| [0008](0008-panes-as-cards.md) | Panes as cards in a binary tree, without a title bar | Accepted | Layout and panes: user; how: agent |
| [0009](0009-terminal-engine.md) | `alacritty_terminal` behind the terminal tab | Accepted | A terminal tab: user; engine: agent |
| [0010](0010-geode.md) | Geode: a folder as a workspace with tabs of its own | Accepted | The mode, tree and close button: user; name and own tabs: agent |
| [0011](0011-installed-git.md) | Run the installed `git`, and never let a repository run programs unasked | Accepted | Approach: agent; accepted by the user, with the question before the first action |
| [0012](0012-udisks2.md) | Drives through UDisks2, over D-Bus | Accepted | agent |
| [0013](0013-decoding-process.md) | Files from anywhere are decoded in a process of its own | Accepted | agent |
| [0014](0014-hayro.md) | PDFs with `hayro` | Accepted | agent |
| [0015](0015-ffmpeg.md) | Films and music through the installed `ffmpeg` | Accepted | `ffmpeg`: user; how: agent |
| [0016](0016-curl.md) | Pictures from the web through the installed `curl` | Accepted | Only after a click for each file: user; how: agent |
| [0017](0017-libreoffice.md) | Office documents through the installed LibreOffice, locked in with `bwrap` | Accepted | LibreOffice: user; how: agent |
| [0018](0018-tables.md) | Spreadsheets and CSV files read by Onyx itself, shown in one table | Accepted | Wish: user; how: agent |
| [0019](0019-texts.md) | Word and Writer texts read by Onyx itself, shown as one long page | Accepted | Wish: user; how: agent |
| [0020](0020-shared-settings.md) | Each slice defines its settings, and the app shares and keeps them | Accepted | What can be set: user; how: agent |
| [0021](0021-speaker-view-in-the-tab.md) | The speaker view is the tab, and only the slides have a window | Accepted | user; how: agent |
| [0022](0022-webrtc-for-guests.md) | Guests connect with WebRTC, and meet at a free Worker | Accepted | user: WebRTC, no paid server; how: agent |
| [0023](0023-encryption-of-a-browser.md) | Guests need nothing but what browsers have built in | Accepted | agent |
| [0024](0024-linux-and-windows.md) | Linux and Windows, without macOS | Accepted | user; that its code stays: agent |
| [0025](0025-updates.md) | Updates from inside the app, signed, with a test channel | Accepted | Asking twice and the test channel: user; how: agent |
| [0026](0026-profiles.md) | Pictures of authors from the site of the repository | Accepted | Pictures everywhere: user; how, and on at first: agent |
| [0027](0027-archives.md) | A locked helper unpacks archives, and the app writes the files | Accepted | A tab of its own, and RAR: user; how: agent |
| [0028](0028-browser-engines.md) | Pages are drawn by an engine that is not part of Onyx | Accepted | No built-in Chromium, and WebKit first: user; how: agent |
| [0029](0029-default-file-manager.md) | Onyx serves the desktop over D-Bus, and a small window of its own asks for files | Accepted | Default, links and a simpler dialog: user; how: agent |

"Agent" marks a default the user has not reviewed in detail. Raise it again if it causes friction.

## Settled by the user

| Question | Answer | Date |
| --- | --- | --- |
| License | MIT. Dependencies must be permissive, or the user is asked first | 2026-12-24 |
| Hosting and CI | GitHub, with GitHub Actions | 2026-12-24 |
| Visual direction | Strata is dark, modern and clean: bluish zinc, similar to GitHub but with a tone of its own (2026-12-25). It may change at any time once work starts. Keep every visual choice in the `onyx-theme` and `onyx-ui` tokens so that a change stays cheap | 2026-12-24 |
| Layout | A workspace of panes with draggable tabs, content on cards, and a sidebar that can be resized and closed | 2026-12-24 |
| Next features | Text editing, git, a terminal as a tab, and S3, FTP and SFTP. Their order and limits are proposed in the [roadmap](../plans/roadmap.md) | 2026-12-25 |
| VSCode Icons pack | Asked for, then left out when told that the pictures of vscode-icons are under CC BY-SA 4.0. Material Icon Theme (MIT) was offered instead and not taken up | 2026-12-25 |
| Git | As good as a git client, with a graph. Onyx: all files of a diff in one tab, as on GitHub. Geode: git in the sidebar, and a commit in a tab with its files beside the diff, similar to VSCode. No solving of conflicts and no rebasing. See the [plan](../plans/m4-git.md) | 2026-12-26 |

## Open questions for the user

None.
