<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/onyx/logo.svg">
    <img src="assets/brand/onyx/logo-on-light.svg" alt="Onyx" width="320">
  </picture>
</p>

<p align="center">
  <b>A file manager you can stay in.</b><br>
  Browse, preview, edit, commit and present, all in one fast window.<br>
  Made for Linux with Rust and GPUI.
</p>

<p align="center">
  <a href="#try-it">Try it</a> ·
  <a href="docs/guide/02-tour.md">Tour</a> ·
  <a href="docs/guide/19-screenshots.md">Screenshots</a> ·
  <a href="docs/guide/README.md">Guide</a> ·
  <a href="docs/project/README.md">For developers</a>
</p>

![Onyx with a folder of pictures, a project and a terminal side by side](docs/images/overview-dark.png)

> [!WARNING]
> **Onyx is early, version 0.2.** It has been used on one computer, is hardly tried on Windows, and nobody outside has reviewed it. Keep backups. The [limitations](docs/guide/16-limitations.md) and [loopholes](docs/project/03-security.md#loopholes) are written down.

Most work with files is a detour: open an app to look, another to edit, a terminal for git, and back to the folder. Onyx keeps all of that where the files are. It stays a file manager first: two panes, a good preview and an undo that works. The rest is one key away when you need it, and out of the way when you do not.

## A look around

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/git-history-dark.png" alt="The graph of commits beside the changes of one commit">
      <p><b>Git, with its graph</b><br>See how branches split and met, and what each commit changed, in one column or side by side. Stage files, parts or single lines, then commit, stash, pull and push. A change you discard goes to the trash first, so you can have it back. <a href="docs/guide/12-git.md">More</a></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/git-insight-dark.png" alt="Commits of a year as bars, with the people and languages of a project">
      <p><b>Insight into a project</b><br>Who works on what, and when? Commits over time, people, languages, a calendar of the year and the files that change most. It only reads, and works for a whole repository or a single folder. <a href="docs/guide/12-git.md">More</a></p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/images/disk-usage-dark.png" alt="The largest folders as a list and as coloured rings">
      <p><b>What fills the drive</b><br>Choose your home folder or a drive, and the largest things come first, as a list beside rings or a treemap. Click a folder to go into it, and open it when you have found what to clear out. <a href="docs/guide/06-drives-and-properties.md">More</a></p>
    </td>
    <td valign="top">
      <img src="docs/images/speaker-view.png" alt="A slide about the Moon with the next slide, notes and the time">
      <p><b>Talks, from the file to the stage</b><br>Press <kbd>F5</kbd> in a PDF or your slides. You see the next slide, your notes and the time, with a laser and a pen. People far away follow in any browser, and can take over the slides if you let them. No account needed. <a href="docs/guide/08-presenting.md">More</a></p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/images/geode-dark.png" alt="A tree of files, a source file and a terminal">
      <p><b>Geode, a folder as a workspace</b><br>For when you stay in one project. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd> turns the window into a tree of files, an editor, terminals and git. Each project keeps its own tabs, and the same key leads back to your folders. <a href="docs/guide/11-geode.md">More</a></p>
    </td>
    <td valign="top">
      <img src="docs/images/quick-preview.png" alt="A picture of northern lights, large above the folder">
      <p><b>Look before you open</b><br><kbd>Space</kbd> shows a file large, and the arrows go on to the next. It works for pictures, PDFs, Markdown, code, spreadsheets, Word texts, films and music. Or keep a preview beside the files while you go through them. <a href="docs/guide/05-previews.md">More</a></p>
    </td>
  </tr>
</table>

## And the everyday things

- **Browse your way.** Tabs and split panes, each a list or a grid. Folders update by themselves, typing a name jumps to it, and `photo2` comes before `photo10`. Your tabs are back at the next start.
- **Archives like folders.** Look inside zip, 7z, tar and RAR without unpacking them, take out single files, and pack your own, with a password if you like (RAR can only be read).
- **Films and music.** They play in a tab, with subtitles and the keys you know from YouTube. Press `I`, and a film goes on in a small player in the corner while you work.
- **Write and run.** A text editor with colours for notes, settings and quick changes, and your own shell in a tab with `F4`.
- **Drives and details.** Mount, unlock and eject drives in the sidebar. Change permissions, and compare checksums to see whether a download is whole.
- **A page beside your files.** View the HTML file you are editing as a page, or open a website in a tab.
- **The default, if you like.** On Linux, other programs can open folders in Onyx and use it to choose files, with previews.
- **At home on your desktop.** It takes the colours and icons of your GTK, KDE or Qt theme, or one of its own, in light and dark. Nearly every key can be changed.

## Careful with your files

A file manager has to earn your trust, so these rules have no switch to turn them off:

- **Nothing is replaced without a question.** You can keep both, skip, or replace, and then the old file goes to the trash.
- **Deleting for good always asks.** `Delete` itself only moves files to the trash.
- **No half files.** If a copy is stopped or the drive is full, what was not finished is cleaned up.

`Ctrl+Z` takes back copying, moving, renaming and trashing until you close Onyx. Previews are read by a separate process that is locked away from your files and the network. For films and office documents that needs `bubblewrap`, so install it. There is no account and no telemetry; Onyx does ask GitHub for updates, which you can switch off. [Safety and privacy](docs/guide/15-safety-and-privacy.md) says what else goes to the network, and when.

**What you will miss:** searching in the folders below, renaming many files at once, and servers (SFTP). They are [planned](docs/guide/16-limitations.md#not-built-yet), without dates.

## Try it

**Download:** the [releases](https://github.com/nexuls/onyx/releases) have an AppImage for Linux. Make it executable and open it. Version 0.1.0 is older than this page, so some of what you see here, such as the disk usage, is not in it yet.

**Build it yourself** for everything shown here. You need [Rust](https://rustup.rs) and a few [libraries](docs/guide/01-install.md#what-you-need-to-build-it-on-linux):

```sh
git clone https://github.com/nexuls/onyx.git
cd onyx
cargo run -p onyx                # try it
packaging/linux/install.sh       # install it for your user, with a menu entry
```

The first build takes several minutes. Some features use programs that you may already have: `git`, `ffmpeg` for films and music, and LibreOffice for slides. Without one, only its feature is missing. [Install](docs/guide/01-install.md) has the full list.

**Then press these first:** `Space` to look at a file, `F3` to split the pane, `F4` for a terminal, `Ctrl+Z` to take something back, and `F1` for all other keys. The [tour](docs/guide/02-tour.md) shows the rest.

| System | State |
| --- | --- |
| Linux (Wayland, X11) | works, developed here |
| Windows | not usable yet. It builds and was tried once, with many faults |
| macOS | not planned |

## In numbers

Speed is a feature here: nothing that reads the disk may hold up the window. Measured on 2026-12-28, and the tests on 2026-12-29, on a laptop with an AMD Ryzen 5 5500H:

| | |
| --- | --- |
| First rows of a folder with 100,000 files | about 60 ms |
| The same folder complete and sorted | about 0.35 s |
| Window on screen, warm start | about 0.3 s |
| Tests | 1565 passed, 0 failed, 63 need special conditions |
| `unsafe` in our code | none |

How this was measured is in [performance](docs/project/05-performance.md) and [tests](docs/project/04-testing.md).

## How it is built

**AI coding agents write Onyx, directed by a person** who decides what is built, sets the rules and tries the result. The agents work from shared notes in [`.agents/`](.agents/README.md), and every change is written down with what was checked and what was not.

Agents are quick, and sometimes wrong with great confidence. So the project relies on what cannot be talked around: the compiler, tests, and a program that checks the rules. Still, no person has read every line closely. We think you should know this before you trust Onyx with your files: [how it works, and what to be careful about](docs/project/07-ai-development.md).

## Documentation

**For using Onyx:** [the guide](docs/guide/README.md) · [tour](docs/guide/02-tour.md) · [what you can do with it](docs/guide/18-use-cases.md) · [shortcuts](docs/guide/14-shortcuts.md) · [safety and privacy](docs/guide/15-safety-and-privacy.md) · [help](docs/guide/17-help.md)

**For the code:** [overview](docs/project/README.md) · [architecture](docs/project/01-architecture.md) · [security](docs/project/03-security.md) · [tests](docs/project/04-testing.md) · [quality](docs/project/02-quality.md)

**What comes next:** [roadmap](.agents/plans/roadmap.md) and [features](.agents/product/features.md)

## Contributing

Onyx has seen one computer and few eyes, so these help most right now: trying it on other hardware and desktops, telling us what broke, and reading the critical code with a fresh mind. You do not need to write Rust for the first two. Start with [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
