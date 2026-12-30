# 0025: Updates from inside the app

- **Status:** Accepted
- **Date:** 2026-12-30

## Context

The user wants to test new versions quickly: make a release, and update inside the installed app. An updater replaces a program with something from the network, so it must not trust whoever can change a release.

## Decision

- **Asked twice,** as the user wished. Onyx tells that there is a new version. After "Install" it downloads in the background, then asks again before it closes, replaces itself and starts the new version. Nothing is installed without that.
- **A test channel,** as the user wished. Test versions are called `X.Y.Z-test.N`, are older than `X.Y.Z`, and are offered only to copies that ask for them in the settings.
- **A signature decides what is trusted.** `SHA256SUMS` is signed with Ed25519. The public half of the key is built into Onyx (`slices/updates/logic/key.der`), the private half is a secret of the repository on GitHub. Without a valid signature nothing is used.
- **The way in is the way out.** An AppImage replaces its own file, and on Windows the next installer runs silently. Copies from an archive, a package manager or a build only get a link to the page of the release.
- **The installed `curl` loads the files,** as for pictures ([0016](0016-curl.md)), with `https` only.
- **It looks 10 seconds after the start and then once a day.** This can be switched off. Builds for development never look by themselves.

## Consequences

- Onyx now goes to the network by itself, to GitHub, which sees the IP address. The documents for users say so.
- **The key can never be changed for copies that are already installed.** If it is lost, they need a download by hand. If it is stolen, or GitHub is taken over, its owner can give every user a program.
- A signature does not say which version is the newest. Whoever controls the releases can hide a new one, but cannot make Onyx go back to an older one.
- Names of files and options of the installer are a promise, see [maintenance](../guides/maintenance.md#what-an-updater-relies-on).

## Alternatives

- **Only checksums:** they lie beside the files, so whoever changes one changes both.
- **A certificate for Windows:** costs money every year, and does not help on Linux.
- **An update framework:** more code than ours, and `aws-lc-rs` was there already.
- **Installing silently:** the user wants to be asked, and terminals and unsaved texts are open.
