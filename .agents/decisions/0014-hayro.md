# 0014: PDFs with hayro

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

PDFs (PRV-06) and slides (PRV-15) have to be drawn, and their text found and chosen.

## Decision

**`hayro`**, in Rust and under MIT or Apache. It runs in the helper of [0013](0013-decoding-process.md).

## Measured

40 PDFs that programs on the development machine brought along, and 5 slide decks made by LibreOffice. Poppler was the reference.

- All 1441 pages were drawn without a failure at a width of 1000 px: half of them in 3.4 ms, the slowest in 52 ms.
- One file could not be opened. It is cut off, and Poppler failed as well.
- The pictures matched. The one that differed did so because Poppler had been told nothing about the crop of the page.
- Of 48 871 letters, 43 were not found, and each comes with its place.
- A document of 477 pages opens in 3 ms, and memory stays level.

## Consequences

- Nothing has to be shipped beside the app.
- Not tried: files with passwords, forms, Chinese or Japanese without fonts inside, and scans of hundreds of megabytes.

## Alternatives

- **`pdfium-render`:** needs a library of Google beside the app. It was not compared, because the copy inside of LibreOffice lacks functions and the results above left no reason to fetch another. It stays the way out if real files look wrong.
- **MuPDF:** AGPL.
