# Safety and privacy

> Onyx is young. It was tested a lot, but by few people and on one computer. **Keep backups**, as you should with any file manager.

## Your files

**What you can rely on**

- Nothing is replaced without a question.
- `Delete` means the trash. Deleting for good asks first.
- `Ctrl+Z` takes back almost everything, until you close Onyx.
- If a copy is stopped or the drive is full, no half file is left.
- Closing never loses unsaved text without asking.

**What to keep in mind**

- **Eject drives before you unplug them,** and do not switch off right after a large copy. Until the system has written everything, a copy can be incomplete.
- **After closing Onyx,** undo is gone. The trash is still there.
- **For irreplaceable files,** compare [checksums](06-drives-and-properties.md#checksums) after copying them to another drive.

## Files from strangers

Previews are read by a separate process that is locked away from your files and the network. If a broken file crashes it, Onyx goes on. Archives are unpacked the same way, and nothing in them can land outside of the folder you chose.

For films and office documents Onyx uses `ffmpeg` and LibreOffice. **Install `bubblewrap`** so that these are locked in as well. Without it they run like any other program you start.

Macros in office documents never run.

**Links** that begin with `onyx://` only show a folder or file in Onyx. They never open, run or change anything.

## Privacy

- **No account, no telemetry.**
- **Updates:** Onyx asks GitHub for new versions after the start and once a day. GitHub sees your IP address, as with any page you open there, and nothing about your files. You can switch it off in [Settings](13-settings.md), General. An update is installed only with your yes, and only if it carries our signature.
- **Pictures of authors:** if a repository is on github.com or gitlab.com, Onyx asks that site who its authors are when it shows them. The site gets the addresses that are written in the commits, and sees your IP address. GitLab may send Onyx on to Gravatar for the picture. No login of yours is used. You can switch it off in [Settings](13-settings.md), Git, "Show pictures of authors".
- Otherwise Onyx goes to the network only when you open a website or an HTML file that loads something, download a browser engine, use git with a server, press **Load images** in a Markdown page, press **Remote control** in a talk, or join the talk of somebody else. Two [settings](13-settings.md), both off at first, let it do so by itself: asking git servers for news, and always loading such pictures.
- Passwords are not stored.
- **Remote control:** slides and notes are encrypted between you and each guest. The meeting point cannot read them, but sees IP addresses and when a talk goes on. Guests that you admit learn your IP address, unless you switch off **Connect directly to guests**. The same holds the other way round when you are the guest, and pictures that a speaker sends you are opened by a helper without rights, as those on your disk are. To find a direct way, Onyx and the browser ask a public server of Cloudflare or Google which address they have.

**What stays on your computer:**

| What | Where |
| --- | --- |
| Settings, open tabs, where you stopped in films | `~/.config/onyx` |
| Pages of documents converted by LibreOffice, up to 30 days | `~/.cache/onyx/documents` |
| Pictures of authors, asked for again after a week | `~/.cache/onyx/profiles` |
| Small pictures, shared with other apps | `~/.cache/thumbnails` |

**These can still show a file that you deleted.** To remove the traces, delete the cache folders. They are made again when needed.

The full technical account, with every known gap, is in [security](../project/03-security.md).
