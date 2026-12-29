
### Which file?

| System | File |
| --- | --- |
| Linux, Intel or AMD | `onyx-@VERSION@-linux-x86_64.tar.gz` |
| Linux, ARM | `onyx-@VERSION@-linux-aarch64.tar.gz` |
| Windows 10 and 11 | `onyx-@VERSION@-windows-x86_64.zip` |

- **Linux:** needs glibc 2.39 or later, as in Ubuntu 24.04. Unpack it and run `packaging/linux/install.sh`, which installs it below `~/.local`.
- **Windows** warns before the first start, because the files are not signed with a paid certificate.
- `SHA256SUMS` has the checksums of all files.
