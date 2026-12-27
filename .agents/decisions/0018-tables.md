# 0018: Reading spreadsheets ourselves

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Tables were shown as pages that LibreOffice makes ([0017](0017-libreoffice.md)). That takes seconds, needs LibreOffice, and a page is a poor way to look at 20,000 rows: nothing can be sorted, and the titles scroll away. The user wished for tables without LibreOffice, and the same view for CSV files.

## Decision

- **One view for all tables,** with the table of the GPUI Kit. It draws only the cells in sight.
- **`calamine` reads `.xlsx`, `.xls`, `.xlsb` and `.ods`** in the confined helper ([0013](0013-decoding-process.md)). The helper sends all sheets at once, and the app checks that their numbers fit together. A question for every screen would start a new process each time outside Linux.
- **`csv` reads texts** in the app, on a thread of its own. It handles only bytes, in safe Rust, and the result is letters. The sign between the values is the one that cuts most of the first 100 rows into equally many parts.
- **Limits:** 12 million cells, 64 MB of text and 16,384 columns for a file. What is beyond is left out, and the view says so.
- **Values look as in Excel** where the format is simple: digits, thousands, percent, currency. Everything else is the plain number. Dates are always written as 2026-12-27, since `03/04` means two different days in two countries.
- **LibreOffice stays** for "Show as pages", and for files that `calamine` cannot read.
- **Only for looking.** A CSV file is changed as a text, in the editor.

## Consequences

- Tables open at once, on every system, with nothing to install.
- Formulas show the result that was saved in the file. Colours, merged cells and charts are only seen as pages.
- Reading everything takes memory for the whole file, up to the limits.

## Alternatives

- **Only LibreOffice**, which can also write CSV: needs it installed, takes seconds, and gives one sheet at a time.
- **Reading the formats ourselves:** `.xlsx` alone would be possible, `.xls` and `.xlsb` not in reasonable time.
- **Asking the helper for the rows in sight:** less memory, but sorting and finding need all of them anyway.
