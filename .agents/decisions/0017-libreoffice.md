# 0017: Office documents through the installed LibreOffice

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Slides, texts and tables of office programs shall be looked at in Onyx (PRV-12, PRV-15), and slides presented (PRV-14). The user chose LibreOffice for it. Its files come from anywhere, can contain programs, and may link to other files and to the web. LibreOffice is large and was not made to read hostile files, and a preview is opened with less thought than a program.

## Decision

- **The installed LibreOffice makes a PDF**, and Onyx shows that like any other. It runs without a window. It is found in the `PATH`, or where it is installed on Windows and macOS. Without it, the usual app opens these files, and the preview says what is missing.
- **It gets a copy.** The file of the user is only read. The copy, the profile and the result are in a new folder that only the user can look into, and that is gone afterwards. If Onyx is ended meanwhile, the next conversion removes it.
- **A new profile each time**, in which macros, and content from elsewhere, are switched off. So no setting of the user can allow them, and nothing stays from one document to the next. A profile that is used again saves only 0.2 s.
- **On Linux it is locked in with `bwrap`**, if that is installed: it sees programs, fonts and its one folder, but no other file of the user and no network. Without `bwrap`, or where the system does not allow it, it runs with the rights of the user, as after a double click.
- **Limits:** 256 MB for the document and for the PDF, 120 seconds, and one conversion at a time. Closing the tab ends it, with everything that it has started.
- **The PDF is not trusted** either. Only a helper reads it ([0013](0013-decoding-process.md)). The same helper reads the notes and the small picture out of the document.
- **Results are kept** in the cache of Onyx (`~/.cache/onyx/documents`), for the user only: at most 512 MB, and nothing that was not opened for 30 days. The name depends on the path, the length and the time of the last change.
- **Tables become one page for each sheet,** since sheets of paper would cut wide tables into pieces. No page of a PDF is longer than 5 m, so LibreOffice makes long tables smaller. Where the letters get too small to be read, after some 4000 rows, the table is made once more on sheets of paper.
- **Nothing is converted while walking through a folder.** The sidebar shows the picture in the document and a button.

## Consequences

- Animations, and films in slides, are lost. Documents look as LibreOffice shows them, which differs from Microsoft Office when fonts are missing.
- Documents with a password cannot be shown. LibreOffice says only that it could not read them.
- A copy of what was in a document stays in the cache after the document was deleted, until room is needed or 30 days are over. Thumbnails do the same.
- LibreOffice as a snap cannot read the folder that it gets, and counts as not installed. The one from Flatpak is used if there is no other. By itself it may read everything, so it is started with `--sandbox`, which leaves it one folder and no network. `bwrap` is not needed then.

## Alternatives

- **Reading the formats ourselves:** years of work for a result that is worse.
- **LibreOfficeKit**, its library: faster for many documents, but it would run in a process of ours, and has to be linked to one version.
- **One LibreOffice that keeps running:** saves half a second for each document, takes 200 MB all the time, and carries one document's trouble into the next.
