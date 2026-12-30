
### Which file?

| System | File |
| --- | --- |
| Windows 10 and 11 | `onyx-@VERSION@-windows-x86_64-setup.exe` |
| Windows, without installing | `onyx-@VERSION@-windows-x86_64.zip` |
| Linux, Intel or AMD | `onyx-@VERSION@-linux-x86_64.AppImage` |
| Linux, ARM | `onyx-@VERSION@-linux-aarch64.AppImage` |
| Linux, to install | `onyx-@VERSION@-linux-x86_64.tar.gz` or `-aarch64.tar.gz` |

- **Linux:** needs glibc 2.39 or later, as in Ubuntu 24.04.
  - The AppImage runs without installing: make it executable (`chmod +x`) and start it.
  - Of the archive, unpack it and run `packaging/linux/install.sh`, which installs Onyx below `~/.local`.
- **Windows** warns before the first start, because the files are not signed with a paid certificate: choose "More info", then "Run anyway". The installer needs no administrator.
- **Later versions** come from inside the app, for the installer and the AppImage: Onyx tells you about them, and asks before it installs one.
- `SHA256SUMS` has the checksums of all files, and `SHA256SUMS.sig` our signature of that list.
