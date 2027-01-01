# Concurrency

The UI thread draws and reacts. Everything that can wait on a disk, network or lock runs elsewhere.

## Kinds of work

| Work | Runs on | Examples |
| --- | --- | --- |
| Short, CPU only | GPUI background executor | highlighting |
| An open folder | its own thread, a `Feed` ([0007](../decisions/0007-one-thread-per-open-folder.md)) | list, watch, sort and filter |
| What is in its folders | one more thread for each `Feed`, the `Counter` | count entries, which may wait for another drive |
| An open repository | its own thread, a `Feed` of `onyx-git` | run git to read the state, watch files and the data of git |
| Looking for the repository around a folder | its own short thread, a `Look` of `onyx-git` | look for `.git`, run git once |
| Insight into a repository | its own thread, a `Gathering` of `onyx-git`, that ends when the tab does | count all commits and lines |
| Pictures of authors | three threads of `Profiles` in `onyx-git` for each repository ([0026](../decisions/0026-profiles.md)) | ask GitHub or GitLab with curl |
| Pictures of files | three threads of `Previews` in `onyx-preview`, each with a helper process ([0013](../decisions/0013-decoding-process.md)); one serves only files that were opened | thumbnails, previews |
| Details of a file, the beginning of a text, what is in a folder | a thread of their own for as long as they are read; details come from a helper process | preview sidebar, properties |
| A film or song | one thread for each stream (pictures, sound, words of subtitles) that reads from an `ffmpeg`, and one for the loudspeaker while there is one to feed; the queues between them are short, so `ffmpeg` waits by itself | the player |
| What takes the room on a drive | a thread for each `Scan` of `onyx-usage`, with half of the processors as workers, at most four; they share a list of folders that wait, and end when the scan is dropped | the disk usage page |
| An archive | a helper process for each reading (`Stream`), and a short thread that takes its pieces from the pipe; at most four pieces wait | list, unpack |
| Blocking I/O, short | shared I/O pool (not built yet, planned with M3) | read properties |
| Blocking I/O, long | a job from `onyx-jobs`, with its own thread | copy, delete, checksum, extract, search |

Blocking calls stay off GPUI's background executor. A few calls stuck on a dead network mount would otherwise starve every other task. For the same reason the I/O pool limits concurrent work per volume, so one bad mount cannot use every thread.

There is no Tokio runtime. File I/O is blocking underneath anyway, and one executor is easier to reason about. See [0005](../decisions/0005-blocking-io-threads.md).

## From worker to screen

1. Logic returns a stream of typed messages over a channel.
2. The UI entity spawns a foreground task that receives them, updates its state and calls `cx.notify()`.
3. Never send one message for each file. A feed publishes whole snapshots, which share their rows and are cheap to clone.
4. Channels are bounded. Where only the latest state counts, as with snapshots, keep room for one and replace it (`force_send`), so a busy folder cannot pile up work.

## Cancelling

- Every long function takes a `CancelToken` and checks it between items and between copy chunks.
- Leaving a folder drops its feed, which ends the listing. Selecting another file cancels the previous preview: its answer is dropped, which `Previews` notices.
- In GPUI, dropping a `Task` cancels it. Store the task in the entity that needs the result, and use `detach` only for work that should outlive its view.
- A blocked system call cannot be interrupted. After cancelling, the UI moves on and ignores the late result.

## Stale results

Give each folder or request its own channel and drop it when moving on, as `BrowseView` does. Where several requests share a channel, each has a generation number. A result is applied only when its generation matches the current one. This stops a slow folder from replacing the one the user has since opened.

## Watching for changes

- Start watching before listing, or changes in between are lost.
- A feed merges `notify` events for a short moment, then reads the affected entries again.
- An event is a hint that something changed, not a description of the truth.
- On Linux each watched folder counts towards a limit of the user. For a repository, only folders with files that git knows, or that are new and not ignored, are watched, and never what is in `target` or `node_modules`.
- When the watcher overflows or fails, list the folder again. Network mounts may never send events. The snapshot then says `live: false`, the status bar says so, and the folder is read again when the window regains focus.

## Locks

Prefer messages to shared state. If a lock is needed, keep it inside one module, never hold it across an `await` or an I/O call, and never take it in `render`.
