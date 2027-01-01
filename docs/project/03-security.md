# Security and data safety

Onyx touches files you cannot replace, and opens files you did not make. This page says what protects you, how that was shown, and **where the protection ends**. State of the code: `094296b`, 2026-12-28.

> Onyx is young, has not been audited, and is not ready for hostile environments. Keep backups.

## Keeping your files

| Promise | How |
| --- | --- |
| Nothing is replaced silently | New names are taken with exclusive system calls (`RENAME_NOREPLACE`), not with "look first, then write" |
| Deleting means the trash | Deleting for good is a separate command that needs a `ConfirmedDelete`, which only the dialog makes |
| No half files | A copy is written under a hidden name and gets its real one when it is complete |
| "Replace" can be taken back | The old file goes to the trash first. Without a trash, nothing is replaced |
| Moving to another drive loses nothing | The copy is synced to the disk, and the source goes only if it did not change meanwhile |
| Saving does not overwrite others | If the file changed on disk since you opened it, nothing is written and you decide |
| Links are not followed | Deleting and changing permissions act on the link, never on what it leads to |
| Undo is careful | A file that changed since is left alone and named |

<p>
  <img src="../images/conflict-file.png" width="49%" alt="The question when a name is taken: stop, skip, keep both or replace">
  <img src="../images/delete.png" width="49%" alt="The question before deleting for good, which names the files">
</p>

The rules are in [data safety](../../.agents/architecture/data-safety.md), and the tests for them in [testing](04-testing.md#data-safety).

## Opening unknown files

Pictures, PDFs, tables, Word texts and file details are read by **another process** that gets one opened file and gives back pixels or text. On Linux it gives up its rights before it sees the first byte:

| Wall | Effect |
| --- | --- |
| Landlock | no files except fonts, no network |
| seccomp | no sockets, no starting of programs, and 17 other risky system calls refused |
| Limits | 1.5 GB of memory, a limit on the answer, a time limit, no core dumps |
| Its end | A helper that dies is replaced, and the file is not tried again |

A test makes such a helper overflow its stack, ask for 3 GB, panic, and never answer. The next file is read as usual each time.

**Archives** have a helper of their own, behind the same walls, but with 2 GB of memory and without any file but the archive. It only unpacks into a pipe. Onyx itself checks each name, link and size, and writes the files, so an archive cannot reach outside of its folder. The [rules](../../.agents/architecture/data-safety.md#what-comes-out-of-an-archive) have a test each.

Films go to `ffmpeg` and office documents to LibreOffice. Both run in `bwrap` where it is installed: no network, no files of yours, and LibreOffice sees only a copy, with macros switched off.

## Git repositories you did not make

A repository can name programs, and an ordinary `git status` runs them. Onyx looks at repositories just because you walk past them, so this matters more than in other git clients.

- **Reading never runs a program of the repository.** Its filters, hooks, monitors and diff tools are switched off for reading.
- **Before the first action** Onyx shows what the repository would run, and asks once.
- **Nothing goes through a shell,** and paths cannot be taken for options.

This is [tested against a hostile repository](04-testing.md#the-hostile-repository).

## Guests of a talk

- **The code only opens the door.** It has 60 random bits and ends with the talk. The speaker still admits each guest, and gives control to one or nobody.
- **What a guest can do is a short list:** next, back, go to a slide, black or white screen, ask for control, leave, and press one of the buttons that the speaker has made. Such a signal shows the words of the speaker, so without control a guest cannot write anything on their screen but a name. **The guest with control** can also point, draw and write on the slides, which the audience sees. What they drew stays when control is taken back, and `Shift+C` clears it. Nothing in it names a file or a program. It is read once, with limits on size, number and how often.
- **Encrypted between you and each guest,** with keys of its own for each connection ([0023](../../.agents/decisions/0023-encryption-of-a-browser.md)). The meeting point only passes it on.
- **Guests get pictures and notes, never the file.**
- **A guest cannot slow down your talk.** Whoever sends nonsense, or more than a hand can do, is sent away. A guest who takes no data is let go after 16 MB, and one with control can fill a slide only so far. The meeting point can be lost at any time, and the slides go on.

[Tests](04-testing.md) send random and broken messages of many guests, and check that nobody does more than they may.

## Links and other programs

Added on 2027-01-01, for Linux.

- **An `onyx://` link only shows a place.** Any website can offer one, so it never opens a file, runs or changes anything, and one that names another computer is refused.
- **The window that chooses files** gives the program that asks the paths you chose. That program reads and writes them, not Onyx. All that Onyx makes there is a new folder, when you ask for it. If you pick a name that is taken, it asks first.
- **Nothing is the default before you switch it on.** Switching it off brings back what was there.

## Privacy

- **No telemetry, no account.** Only [guests of a talk](#guests-of-a-talk) use a network library of ours.
- **Pictures of authors:** only github.com and gitlab.com (with Gravatar) are asked, through `curl` without any login, and only the helper process opens the pictures. The sites hear the addresses in the commits, see [0026](../../.agents/decisions/0026-profiles.md).
- **Updates:** Onyx asks GitHub for its releases 10 seconds after the start and once a day, through `curl` with `https` only. This can be switched off. A package is used only if its checksum is in a list signed with our key (Ed25519), whose public half is built in. Whoever has the private half, or takes over our repository and its secrets, can give you a wrong one.
- **Otherwise the network is used in three cases:** a talk with guests, after "Remote control" was pressed, git, when you fetch, pull or push, and pictures from the web in Markdown after you press "Load images" for that file. Two settings, both off at first, do this without asking each time: fetching every few minutes, only for open repositories, and always loading pictures.
- **Passwords are not stored.** The passphrase of a drive goes to UDisks2. For git, your own login helpers are used.
- **What stays on your disk:** thumbnails in `~/.cache/thumbnails`, and converted documents in `~/.cache/onyx/documents`, for up to 30 days and 512 MB. **They stay there after you delete the original.** Drives that can be unplugged or are encrypted leave no thumbnails.

## Dependencies

`cargo deny` 0.22.3, run on 2026-12-29:

| Check | Result |
| --- | --- |
| Advisories | passed. [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724) in `zbus` was fixed that day with versions 5.19.1 and 6.9.0 |
| Licenses | passed. Three crates that come with GPUI are allowed under MPL-2.0 by name |
| Bans | passed |
| Sources | passed, everything comes from crates.io |

## Loopholes

What we know is open, most serious first.

### Your files

| Gap | Effect |
| --- | --- |
| **A copy is not synced to the disk** (a move to another drive is) | After a power cut right after copying, the copy may be missing or incomplete. The original is untouched |
| **"Verified" means length and time, not content** | When moving to another drive, a drive that silently writes wrong data is not noticed. For important data, compare checksums in the properties |
| **Undo is only in memory** | It is gone when Onyx closes. Files in the trash can still be put back |
| **Drives without exclusive rename** (exFAT, some network drives) use a fallback | Files are still protected. For folders there is a tiny gap between looking and renaming, in which at most an empty folder could be replaced |
| **Git older than 2.38**, and stashes with some later ones | Onyx cannot foresee every file that git writes, so an ignored file in a renamed folder can be replaced |

### Unknown files

| Gap | Effect |
| --- | --- |
| **On Windows and macOS, helpers are not locked in** | Only the time limit works there. A decoder that is taken over has your rights |
| **On an old Linux kernel, Landlock is missing in part or entirely** | The helper works anyway, and only the debug log tells |
| **Without `bwrap`,** or with an `ffmpeg` or LibreOffice outside of the system folders | They read files with all your rights. Again only the log tells |
| **`ffmpeg` has no limit on memory or processor time** | A hostile film can slow down the computer |
| **seccomp refuses a list of calls** instead of allowing a list | A dangerous call that nobody thought of stays open, though Landlock still holds |
| **`bwrap` shows `/etc`** to `ffmpeg` and LibreOffice, read-only | They can read the settings of the system, but have no network to send them |

### Other

| Gap | Effect |
| --- | --- |
| **Whoever runs the meeting point serves the page as well** | They could serve one that sends slides elsewhere or does what the guest did not want. The usual one is run by the author of Onyx, and you can run your own |
| **Guests can keep what they see** | As with every screen that is shared |
| **The network code for guests runs in the app itself,** not in a helper | An error in `str0m`, `rustls` or our code could be used by a guest, in part before they are admitted |
| **"Load images" also asks addresses in your own network** | A text could make you send a request there. The answer is shown to nobody else |
| **After you trust a repository,** its programs run with your rights | As in every git client. You are asked again when the list changes |
| **No one outside has reviewed any of this** | See [how it is built](07-ai-development.md) |

## Reporting a problem

Please do not open a public issue for something that can harm users. Use **Report a vulnerability** in the Security tab on GitHub. If that is not offered, open an issue that only asks for a private contact, without details.
