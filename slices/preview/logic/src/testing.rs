//! For tests of views: documents to show, and a way to read them without a helper, which only
//! the app itself can start.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use onyx_core::AbsPath;

static READS_HERE: AtomicBool = AtomicBool::new(false);

/// From now on this process reads documents itself. Only for files that the test has written.
pub fn read_here() {
    READS_HERE.store(true, Ordering::Relaxed);
}

pub(crate) fn is_read_here() -> bool {
    READS_HERE.load(Ordering::Relaxed)
}

/// For the documents in these folders, as tests run at the same time.
static OFFICES: Mutex<Vec<(PathBuf, FakeOffice)>> = Mutex::new(Vec::new());

/// Stands for `LibreOffice`.
#[derive(Clone, Debug)]
pub enum FakeOffice {
    /// It is not installed.
    Missing,
    /// It makes this PDF of every document.
    Makes(String),
}

/// From now on, for documents in this folder, neither the installed `LibreOffice` nor the
/// cache of the user is touched.
pub fn set_office(folder: &Path, office: FakeOffice) {
    let mut offices = OFFICES.lock().unwrap_or_else(PoisonError::into_inner);
    offices.retain(|(it, _)| it != folder);
    offices.push((folder.to_owned(), office));
}

pub(crate) fn office(document: &AbsPath) -> Option<FakeOffice> {
    let offices = OFFICES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut offices = offices.iter();
    let office = offices.find(|(folder, _)| document.as_path().starts_with(folder));
    office.map(|(_, office)| office.clone())
}

/// A `.odp` with these notes, one for each slide. It has nothing else in it.
#[must_use]
pub fn slides(notes: &[&str]) -> Vec<u8> {
    const NAMES: &str = "urn:oasis:names:tc:opendocument:xmlns";
    let pages = notes.iter().map(|note| {
        format!("<d:page><p:notes><d:frame><t:p>{note}</t:p></d:frame></p:notes></d:page>")
    });
    let content = format!(
        "<o:document xmlns:o='{NAMES}:office:1.0' xmlns:d='{NAMES}:drawing:1.0'
           xmlns:p='{NAMES}:presentation:1.0' xmlns:t='{NAMES}:text:1.0'>{}</o:document>",
        pages.collect::<String>(),
    );
    package(&[("content.xml", &content)])
}

/// A `.xlsx` with one sheet, which has these words in its first row.
#[must_use]
pub fn book(words: &[&str]) -> Vec<u8> {
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    let relation = |kind: &str, target: &str| {
        format!(
            "<Relationships xmlns='{PACKAGE}'>
               <Relationship Id='r1' Type='{OFFICE}/{kind}' Target='{target}'/></Relationships>"
        )
    };
    let book = format!(
        "<workbook xmlns='{MAIN}' xmlns:r='{OFFICE}'>
           <sheets><sheet name='One' sheetId='1' r:id='r1'/></sheets></workbook>"
    );
    let cells = words
        .iter()
        .map(|word| format!("<c t='inlineStr'><is><t>{word}</t></is></c>"));
    let cells: String = cells.collect();
    let sheet = format!(
        "<worksheet xmlns='{MAIN}'><sheetData><row r='1'>{cells}</row></sheetData></worksheet>"
    );
    package(&[
        (
            "_rels/.rels",
            &relation("officeDocument", "xl/workbook.xml"),
        ),
        ("xl/workbook.xml", &book),
        (
            "xl/_rels/workbook.xml.rels",
            &relation("worksheet", "worksheets/sheet1.xml"),
        ),
        ("xl/worksheets/sheet1.xml", &sheet),
    ])
}

/// A `.docx` with these paragraphs, as they are written in the file. The picture `picture` is damaged.
#[must_use]
pub fn letter(paragraphs: &str) -> Vec<u8> {
    const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let main = format!("<document><body>{paragraphs}</body></document>");
    let links = format!(
        "<Relationships>
           <Relationship Id='picture' Type='{OFFICE}/image' Target='a.gif'/></Relationships>"
    );
    package(&[
        ("word/document.xml", &main),
        ("word/_rels/document.xml.rels", &links),
        ("word/a.gif", "GIF89a and no more"),
    ])
}

fn package(files: &[(&str, &str)]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    for (name, content) in files {
        // Writing into the memory cannot fail.
        let _ = archive.start_file(*name, zip::write::SimpleFileOptions::default());
        let _ = archive.write_all(content.as_bytes());
    }
    archive.finish().map_or_default(io::Cursor::into_inner)
}

pub(crate) fn file_with(content: &str) -> io::Result<File> {
    let mut file = tempfile::tempfile()?;
    file.write_all(content.as_bytes())?;
    file.rewind()?;
    Ok(file)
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

/// A picture of a slide, as it comes from another computer. Each number has its colour.
///
/// # Panics
///
/// Never, since there is room in the memory.
#[must_use]
pub fn slide_picture(number: u8) -> Vec<u8> {
    let tint = [
        number.wrapping_mul(70),
        110,
        200_u8.wrapping_sub(number.wrapping_mul(40)),
    ];
    let picture = image::RgbImage::from_fn(960, 540, |x, y| {
        let is_title = (80..620).contains(&x) && (90..150).contains(&y);
        let is_line = (80..860).contains(&x) && y > 210 && y < 470 && (y - 210) % 60 < 18;
        image::Rgb(if is_title {
            tint
        } else if is_line {
            [190, 195, 205]
        } else {
            [250, 250, 252]
        })
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    let written = picture.write_to(&mut bytes, image::ImageFormat::Png);
    written.expect("room in the memory");
    bytes.into_inner()
}

/// The picture of a file, read in this process: width, height, and the pixels in the order of
/// red, green, blue and opacity.
///
/// # Errors
///
/// Says why there is none.
pub fn picture(file: &Path, side: u16) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(file).map_err(|error| error.to_string())?;
    let read = crate::decode::decode(file, crate::Side::new(side));
    let picture = read.map_err(|reason| reason.to_string())?.picture;
    let crate::Size { width, height } = picture.size();
    let mut pixels = picture.into_pixels();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok((width, height, pixels))
}
