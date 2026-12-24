# Domain types

Two rules shape every type in Onyx.

- **Parse, don't validate.** A check that returns `bool` throws away what it learned. A parser returns a type that carries the proof.
- **Make illegal states unrepresentable.** If two fields can contradict each other, the type is wrong.

The sketches below guide the design. The code is the authority once it exists.

## Boundaries

Raw values enter in only a few places, and each has one parser:

| Raw input | Parser result |
| --- | --- |
| Text typed in the path bar | `AbsPath`, or `PathInputError` |
| A name typed when renaming | `NewName`, for a given file system's rules |
| Directory entries from the OS | `Entry` |
| Octal permission text | `UnixMode` |
| Clipboard and drag payloads | `FileClip` |
| Config file | `Settings` |
| A paste or drop | `TransferPlan` |

After the boundary, functions accept only parsed types. A function taking `&str` or `&Path` in a logic crate needs a reason in its doc comment.

## Paths and names

```rust
/// Absolute, with no `.` or `..` components. The path may not exist:
/// existence can change at any moment, so no type can promise it.
pub struct AbsPath(PathBuf);

/// One path component, exactly as the OS gave it. May not be UTF-8.
pub struct EntryName(OsString);

/// A name the user wants to create, already accepted by the target's rules
/// (separators, NUL, length, and Windows reserved names where they apply).
pub struct NewName(OsString);
```

- `EntryName` and `NewName` differ on purpose. We must be able to show, rename and delete a badly named file that already exists, but never create one.
- `..` is resolved from the text, as shells do for `cd`. The path bar shows the result before anything acts on it.
- Display goes through `EntryName::display()`, which marks undecodable bytes. It returns a display type, not a `String`, so nobody can turn it back into a path by accident.

## Where the user is

```rust
pub enum Location {
    Folder(AbsPath),
    Trash,
    Archive { file: AbsPath, inner: ArchivePath },
    Search(SearchId),
}
```

New sources add a variant, and the compiler lists every place that must handle it. Avoid `_ =>` arms on our own enums, because they hide that list.

## Entries

```rust
pub enum EntryKind {
    File { size: ByteSize },
    Folder,
    Symlink { target: LinkTarget },
    Special(SpecialKind),          // socket, pipe, device
}

pub enum LinkTarget {
    File { size: ByteSize },
    Folder,
    Broken,
    Unreadable,
}
```

Only files have a size here. A folder's total is a separate, requested calculation with its own state.

## State machines

```rust
pub enum Listing {
    Loading { so_far: Entries },
    Ready(Entries),
    Failed(ListError),
}

pub enum JobState {
    Queued,
    Running(Progress),
    Paused(Progress),
    Waiting(Question),             // needs an answer from the user
    Finished(Summary),
    Cancelled(Summary),            // keeps what was already done
    Failed { error: JobError, done: Summary },
}
```

Compare `is_loading: bool, error: Option<_>, entries: Option<_>`: eight combinations, of which three make sense.

## Selection

Selection holds stable entry identities, not row numbers, so sorting or a live update cannot shift it onto other files. Commands that need at least one item take `NonEmpty<EntryId>`, and the caller handles "nothing selected" once.

## Permission to do something dangerous

```rust
/// Proof that the user confirmed deleting exactly these items.
/// The only constructor consumes the answer from the confirmation dialog.
pub struct ConfirmedDelete { items: NonEmpty<AbsPath> }

pub fn delete_permanently(request: ConfirmedDelete, ctx: &JobContext) -> Result<…>;
```

Code that skips confirmation does not compile.

## What types cannot prove

The disk changes under us. A `TransferPlan` proves that the request made sense when it was parsed: the target is not inside the source, and names are legal. It does not prove that the files still exist. Execution must handle every error from the OS, and must use calls that fail safely, such as "create only if absent", instead of checking first and acting later.

## Errors

- One error enum per operation, with variants the UI can act on (`Denied`, `NoSpace { needed, free }`), each carrying the path involved.
- No `String` errors and no `Other(String)`. Unknown OS errors keep their `io::Error` as the source.
- Errors describe facts. Wording for the user belongs in the UI crate.

## Checklist for a new type

1. Can I build a value that makes no sense? Change the shape.
2. Are fields private, with one parser as the way in?
3. Is it `Clone`, `Debug`, `Eq` where useful, and not `Default` when no sensible default exists?
4. Do tests cover each rejected input, and a property test cover the round trip?
