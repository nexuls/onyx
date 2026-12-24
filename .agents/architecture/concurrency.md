# Concurrency

The UI thread draws and reacts. Everything that can wait on a disk, network or lock runs elsewhere.

## Three kinds of work

| Work | Runs on | Examples |
| --- | --- | --- |
| Short, CPU only | GPUI background executor | sorting, filtering, highlighting |
| Blocking I/O, short | shared I/O pool in `onyx-jobs` | list a folder, read metadata, load a preview |
| Blocking I/O, long | a job, with its own thread | copy, delete, checksum, extract, search |

Blocking calls stay off GPUI's background executor. A few calls stuck on a dead network mount would otherwise starve every other task. For the same reason the I/O pool limits concurrent work per volume, so one bad mount cannot use every thread.

There is no Tokio runtime. File I/O is blocking underneath anyway, and one executor is easier to reason about. See [0005](../decisions/0005-blocking-io-threads.md).

## From worker to screen

1. Logic returns a stream of typed messages over a channel.
2. The UI entity spawns a foreground task that receives them, updates its state and calls `cx.notify()`.
3. Workers batch: send every 16 ms or 500 entries, whichever comes first. Never send one message per file.
4. Channels are bounded, so a fast worker waits instead of filling memory.

## Cancelling

- Every long function takes a `CancelToken` and checks it between items and between copy chunks.
- Leaving a folder cancels its listing. Selecting another file cancels the previous preview.
- In GPUI, dropping a `Task` cancels it. Store the task in the entity that needs the result, and use `detach` only for work that should outlive its view.
- A blocked system call cannot be interrupted. After cancelling, the UI moves on and ignores the late result.

## Stale results

Each request has a generation number. A result is applied only when its generation matches the current one. This stops a slow folder from replacing the one the user has since opened.

## Watching for changes

- `notify` events are merged over a short window (about 100 ms), then the affected entries are read again.
- An event is a hint that something changed, not a description of the truth.
- When the watcher overflows or fails, list the folder again. Network mounts may never send events, so refresh when the window regains focus.

## Locks

Prefer messages to shared state. If a lock is needed, keep it inside one module, never hold it across an `await` or an I/O call, and never take it in `render`.
