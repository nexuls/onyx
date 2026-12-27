//! For tests of views: documents to show, and a way to read them without a helper, which only
//! the app itself can start.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

static READS_HERE: AtomicBool = AtomicBool::new(false);

/// From now on this process reads documents itself. Only for files that the test has written.
pub fn read_here() {
    READS_HERE.store(true, Ordering::Relaxed);
}

pub(crate) fn is_read_here() -> bool {
    READS_HERE.load(Ordering::Relaxed)
}

/// A PDF with so many pages. Each says its number, has a link to the web and one to the first
/// page, and is in the outline.
#[must_use]
pub fn pdf(pages: usize) -> String {
    // The objects of page `n`: itself, what is on it, and its line in the outline.
    let object = |page: usize, part: usize| 10 + page * 3 + part;
    let kids: Vec<_> = (0..pages)
        .map(|n| format!("{} 0 R", object(n, 0)))
        .collect();
    let kids = kids.join(" ");
    let mut pdf = format!(
        "%PDF-1.4
1 0 obj <</Type/Catalog /Pages 2 0 R /Outlines 3 0 R>> endobj
2 0 obj <</Type/Pages /Kids [{kids}] /Count {pages} /MediaBox [0 0 595 842]
  /Resources <</Font <</F <</Type/Font /Subtype/Type1 /BaseFont/Helvetica>>
  /B <</Type/Font /Subtype/Type1 /BaseFont/Helvetica-Bold>> >> >> >> endobj
3 0 obj <</First {} 0 R>> endobj
4 0 obj <</Subtype/Link /Rect [70 640 300 660] /A <</S/URI /URI(https://example.org/onyx)>> >> endobj
5 0 obj <</Subtype/Link /Rect [70 610 300 630] /Dest [{} 0 R /Fit]>> endobj
",
        object(0, 2),
        object(0, 0),
    );
    for page in 0..pages {
        let number = page + 1;
        let text = format!(
            "BT /B 28 Tf 72 750 Td (Chapter {number}) Tj /F 12 Tf 0 -50 Td 16 TL \
             (Onyx is a black stone with even bands. It is cut, carved and polished.) Tj T* \
             (This is page {number}, and the words on it can be chosen and found.) Tj \
             0 0.3 0.8 rg 0 -40 Td (More about it on the web) Tj 0 -30 Td (To the start) Tj ET"
        );
        let next = (number < pages).then(|| format!("/Next {} 0 R", object(number, 2)));
        // Writing into a text cannot fail.
        let _ = write!(
            pdf,
            "{} 0 obj <</Type/Page /Parent 2 0 R /Contents {} 0 R /Annots [4 0 R 5 0 R]>> endobj
{} 0 obj <</Length {}>> stream
{text}
endstream endobj
{} 0 obj <</Title (Chapter {number}) /Dest [{} 0 R /Fit] {}>> endobj
",
            object(page, 0),
            object(page, 1),
            object(page, 1),
            text.len(),
            object(page, 2),
            object(page, 0),
            next.unwrap_or_default(),
        );
    }
    pdf.push_str("trailer <</Root 1 0 R>>\n%%EOF\n");
    pdf
}
