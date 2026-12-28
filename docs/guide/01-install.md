# Install

Onyx has no packages yet. You build it from source, on Linux.

## What you need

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
| `curl` | Pictures from the web in Markdown, only after you press a button |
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

To update, run `git pull` in the folder `onyx`, then `packaging/linux/install.sh` again. Onyx does not look for updates by itself.

[How to remove it](17-help.md#questions) is in the help.

Next: [a tour of the window](02-tour.md).
