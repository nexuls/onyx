# Install

The [releases](https://github.com/nexuls/onyx/releases) have files to download. Or build it yourself, which also gives you what is newer than the last release.

| System | File | Updates itself |
| --- | --- | --- |
| Linux | `.AppImage`. Make it executable, then open it | after asking you |
| Windows, only to try | `-setup.exe` | after asking you |
| Both | `.tar.gz` or `.zip`, to unpack where you like | no, it tells you |

## What you need to build it, on Linux

| | Needed for |
| --- | --- |
| Rust 1.100.1 | Building. `rustup` installs it by itself, from `rust-toolchain.toml` |
| Development libraries | Building, see below |
| A working graphics driver | GPUI draws with the GPU |

On Ubuntu or Debian (the list our CI uses):

```sh
sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libxcb1-dev libfontconfig-dev libvulkan-dev libasound2-dev
```

Some features use a program you may already have. Without it, only that feature is missing.

| Program | Gives you |
| --- | --- |
| `git` | Marks on changed files, diffs, history, commits, push and pull |
| `ffmpeg` and `ffprobe` | Films and music |
| LibreOffice | Slides, office documents as pages, `.doc` and `.rtf` |
| `bwrap` (bubblewrap) | Locks `ffmpeg` and LibreOffice in. **Recommended**, see [safety](15-safety-and-privacy.md#files-from-strangers) |
| `curl` | Updates, pictures of git authors, and pictures from the web in Markdown (these only after you press a button) |
| UDisks2 | Mounting, unlocking and ejecting drives |

## Build and run

```sh
git clone https://github.com/nexuls/onyx.git
cd onyx
cargo run -p onyx               # development build
cargo run -p onyx -- ~/Pictures # open a folder
```

To install it for your user, with its icon and menu entry:

```sh
packaging/linux/install.sh      # builds a release, installs below ~/.local
```

A release build took 8.5 minutes from nothing on an 8-thread laptop, with 6 jobs. The program is 85 MB.

## Update and remove

Onyx looks for a new version after the start and once a day, and tells you in the lower left corner.

1. **Install** downloads it while you go on working.
2. When it is ready, Onyx asks again. **Install and restart** closes Onyx and opens the new version. Unsaved texts are asked about first, and programs in terminals end.

You can switch this off, look at once, or ask for test versions in [Settings](13-settings.md), General, Updates.

If you built Onyx yourself, run `git pull` in the folder `onyx`, then `packaging/linux/install.sh` again.

[How to remove it](17-help.md#questions) is in the help.

Next: [a tour of the window](02-tour.md).
