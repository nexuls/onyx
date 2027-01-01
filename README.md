<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/onyx/logo.svg">
    <img src="assets/brand/onyx/logo-on-light.svg" alt="Onyx" width="320">
  </picture>
</p>

<p align="center">
  A fast, careful file manager for Linux, written in Rust.<br>
  Files, previews, a terminal, an editor and git in one window.
</p>

![Onyx with three panes, one as a list and two as tiles](docs/images/panes-dark.png)

> [!WARNING]
> **Onyx is early, version 0.2.** It has been used on one computer, is hardly tried on Windows, and nobody outside has reviewed it. Keep backups. The [limitations](docs/guide/16-limitations.md) and [loopholes](docs/project/03-security.md#loopholes) are written down.

## What it does

- **Browse:** tabs and split panes, list and tiles, live updates, type to find, drives in the sidebar.
- **Change files without fear:** a question before anything is replaced, the trash by default, and undo.
- **Look before you open:** pictures, PDFs, Markdown, code, tables, Word and Writer texts, films and music.
- **Open and make archives:** look inside zip, 7z, tar and RAR as if they were folders, with passwords, and pack all but RAR.
- **Give talks:** present PDFs and slides, with a laser, drawing and a speaker view.
- **Give them together:** guests join with a link in any browser, or a code in Onyx. They follow the slides, and the one you give control changes them and draws. No account needed.
- **Use git:** changed files marked in folders, history with a graph, insight into who did what, staging down to single lines, branches, stash, push and pull.
- **Find what fills the drive:** the largest folders and files of a drive as a list, rings or a treemap.
- **Work in place:** a text editor and terminals in tabs, and *Geode*, which turns a folder into a workspace.
- **Be the default on Linux:** other programs open folders in Onyx, and choose files with it, with previews.
- **Fit in:** your GTK, KDE or Qt colours and icons, or one of the built-in themes.

| | |
| --- | --- |
| ![The history of a repository with its graph](docs/images/git-history-dark.png) | ![A Markdown page beside the files](docs/images/aside-page-dark.png) |
| ![The speaker view with the guests of a talk](docs/images/talk-guests.png) | ![The same talk in the browser of a guest](docs/images/talk-page.png) |
| ![A film goes on in the corner beside a folder](docs/images/small-player.png) | ![The question about a name that is taken](docs/images/conflict-file.png) |

[More screenshots](docs/guide/19-screenshots.md)

## Try it

You need [Rust](https://rustup.rs) and a few [libraries](docs/guide/01-install.md#what-you-need).

```sh
git clone https://github.com/nexuls/onyx.git
cd onyx
cargo run -p onyx
```

To install it for your user, run `packaging/linux/install.sh`. [Install](docs/guide/01-install.md) lists optional programs, for example for films and slides. Then take the [tour](docs/guide/02-tour.md).

| System | State |
| --- | --- |
| Linux (Wayland, X11) | works, developed here |
| Windows | not usable yet. It builds and was tried once, with many faults |
| macOS | not planned |

## In numbers

Measured on 2026-12-28, and the tests on 2026-12-29, on a laptop with an AMD Ryzen 5 5500H:

| | |
| --- | --- |
| First rows of a folder with 100,000 files | about 60 ms |
| The same folder complete and sorted | about 0.35 s |
| Window on screen, warm start | about 0.3 s |
| Tests | 1565 passed, 0 failed, 63 need special conditions |
| `unsafe` in our code | none |

How this was measured is in [performance](docs/project/05-performance.md) and [tests](docs/project/04-testing.md).

## How it is built

**AI coding agents write Onyx, directed by a person** who decides what is built, sets the rules and tries the result. The agents work from shared notes in [`.agents/`](.agents/README.md), and strict automatic checks limit what can go wrong. We think you should know this before you trust it with your files: [how it works, and what to be careful about](docs/project/07-ai-development.md).

## Documentation

**For using Onyx:** [the guide](docs/guide/README.md) · [tour](docs/guide/02-tour.md) · [what you can do with it](docs/guide/18-use-cases.md) · [shortcuts](docs/guide/14-shortcuts.md) · [safety and privacy](docs/guide/15-safety-and-privacy.md) · [help](docs/guide/17-help.md)

**For the code:** [overview](docs/project/README.md) · [architecture](docs/project/01-architecture.md) · [security](docs/project/03-security.md) · [tests](docs/project/04-testing.md) · [quality](docs/project/02-quality.md)

**What comes next:** [roadmap](.agents/plans/roadmap.md) and [features](.agents/product/features.md)

## Contributing

Reviews, bug reports and trials on other computers help most right now. Start with [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
