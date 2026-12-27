# 0019: Reading Word and Writer texts ourselves

- **Status:** Accepted
- **Date:** 2026-12-28

## Context

`.docx` and `.odt` were shown as pages that LibreOffice makes ([0017](0017-libreoffice.md)). Without it, there was only an icon. The user wished for office documents that work without it. Laying out pages exactly as Word does is the work of years, and needs the fonts of the author.

## Decision

- **One long page, not sheets.** Headings, lists, tables, links, notes and pictures are shown in the look of our Markdown page.
- **The helper turns the document into Markdown** in the confined process ([0013](0013-decoding-process.md)), with `zip` and `roxmltree`, which were there already. Every sign from the document is written so that it cannot become Markdown or HTML by itself.
- **Pictures are asked for when they come into sight,** by number. Those that are only linked from the web are not loaded.
- **This is what opens first, also with LibreOffice installed,** because it is there at once. "Show as pages" is one click away.
- **Where our reading fails,** LibreOffice makes pages, if it is there. `.doc` and `.rtf` still need it.
- **Limit:** 8 MB of text for a file. What is beyond is left out, and the view says so.

## Consequences

- These texts open on every system, with nothing to install, and can be searched and copied.
- Colours and sizes of letters, columns, headers, charts, and drawings in EMF or WMF are only seen as pages. Formulas show their letters only.
- The Kit needs 3 to 4 seconds for a text of 1,000 pages. A note says so meanwhile.

## Alternatives

- **Only LibreOffice:** exact pages, but nothing at all without it.
- **HTML instead of Markdown:** the HTML mode of the Kit drops empty cells of tables and cannot search.
- **A view of our own:** choosing, searching and scrolling would all have to be built again.
