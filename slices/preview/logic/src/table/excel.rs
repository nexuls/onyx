//! Reads files of Excel and `OpenDocument`. Only for the helper, as they may be broken or
//! hostile.

use std::fs::File;
use std::io::{BufReader, Read as _, Seek as _};

use calamine::{
    Data, DataRef, ExcelDateTime, Ods, OdsError, Reader, SheetType, SheetVisible, Xls, XlsError,
    Xlsb, XlsbError, Xlsx, XlsxError,
};
use zip::ZipArchive;

use super::format::Format;
use super::sheet::{Filling, Refused, Room, Sheet};
use super::written::Written;
use crate::office::PACKAGE;
use crate::picture::Unreadable;

type Source = BufReader<File>;

/// All sheets that the user can see. An empty answer never comes.
pub(crate) fn read(mut file: File) -> Result<Vec<Written>, Unreadable> {
    let broken = |_| Unreadable::Broken;
    let mut start = Vec::new();
    (&file).take(4).read_to_end(&mut start).map_err(broken)?;
    file.rewind().map_err(broken)?;
    let sheets = if start == PACKAGE {
        let copy = file.try_clone().map_err(broken)?;
        let archive = ZipArchive::new(BufReader::new(copy));
        let archive = archive.map_err(|_| Unreadable::Broken)?;
        let has = |name| archive.index_for_name(name).is_some();
        file.rewind().map_err(broken)?;
        // Newer programs lock all of it at once, so nothing else can be seen.
        if has("encrypted-package") {
            return Err(Unreadable::Locked);
        }
        if has("content.xml") {
            open_document(file)
        } else if has("xl/workbook.bin") {
            binary(file)
        } else {
            excel(file)
        }
    } else {
        old_excel(file)
    }?;
    Ok(sheets.into_iter().map(Written::from).collect())
}

const fn reason(is_locked: bool) -> Unreadable {
    if is_locked {
        Unreadable::Locked
    } else {
        Unreadable::Broken
    }
}

fn excel(file: File) -> Result<Vec<Sheet>, Unreadable> {
    let mut book: Xlsx<_> = Xlsx::new(BufReader::new(file))
        .map_err(|error| reason(matches!(error, XlsxError::Password)))?;
    each(&names(&book), |name, filling| {
        let mut cells = book.worksheet_cells_reader(name)?;
        let formats: Vec<_> = cells
            .styles()
            .iter()
            .map(|style| {
                let format = style.number_format.as_ref();
                format.and_then(|format| Format::parse(&format.format_code))
            })
            .collect();
        while let Some((cell, style)) = cells.next_cell_with_style_id()? {
            let format = formats.get(style).and_then(Option::as_ref);
            let value = match (cell.get_value(), format) {
                (DataRef::Float(number), Some(format)) => format.write(*number),
                #[allow(clippy::cast_precision_loss, reason = "Excel has no other numbers")]
                (DataRef::Int(number), Some(format)) => format.write(*number as f64),
                (value, _) => words(&Data::from(value.clone())),
            };
            if filling.stops(cell.get_position(), &value)? {
                break;
            }
        }
        Ok::<_, ReadError<XlsxError>>(())
    })
}

fn binary(file: File) -> Result<Vec<Sheet>, Unreadable> {
    let mut book: Xlsb<_> = Xlsb::new(BufReader::new(file))
        .map_err(|error| reason(matches!(error, XlsbError::Password)))?;
    each(&names(&book), |name, filling| {
        let mut cells = book.worksheet_cells_reader(name)?;
        while let Some(cell) = cells.next_cell()? {
            let value = words(&Data::from(cell.get_value().clone()));
            if filling.stops(cell.get_position(), &value)? {
                break;
            }
        }
        Ok::<_, ReadError<XlsbError>>(())
    })
}

fn old_excel(file: File) -> Result<Vec<Sheet>, Unreadable> {
    let copy = file.try_clone().map_err(|_| Unreadable::Broken)?;
    match Xls::new(BufReader::new(file)) {
        Ok(book) => dense(book),
        Err(XlsError::Password) => Err(Unreadable::Locked),
        // A new file with a password is packed like an old one.
        Err(_) => match Xlsx::new(BufReader::new(copy)) {
            Err(XlsxError::Password) => Err(Unreadable::Locked),
            _ => Err(Unreadable::Broken),
        },
    }
}

fn open_document(file: File) -> Result<Vec<Sheet>, Unreadable> {
    let book: Ods<_> = Ods::new(BufReader::new(file))
        .map_err(|error| reason(matches!(error, OdsError::Password)))?;
    dense(book)
}

/// For formats that are read as a whole.
fn dense<B>(mut book: B) -> Result<Vec<Sheet>, Unreadable>
where
    B: Reader<Source>,
    B::Error: std::fmt::Display,
{
    each(&names(&book), |name, filling| {
        let range = book.worksheet_range(name)?;
        let (top, left) = range.start().unwrap_or_default();
        for (row, column, value) in range.used_cells() {
            let place = (top as usize + row, left as usize + column);
            let place = (narrow(place.0), narrow(place.1));
            if filling.stops(place, &words(value))? {
                break;
            }
        }
        Ok::<_, ReadError<B::Error>>(())
    })
}

/// The visible sheets with cells. All of them, if every one is hidden.
fn names<B: Reader<Source>>(book: &B) -> Vec<String> {
    let sheets = book.sheets_metadata().iter();
    let with_cells = sheets.filter(|sheet| sheet.typ == SheetType::WorkSheet);
    let is_visible = |sheet: &&calamine::Sheet| sheet.visible == SheetVisible::Visible;
    let visible: Vec<_> = with_cells.clone().filter(is_visible).collect();
    let shown = if visible.is_empty() {
        with_cells.collect()
    } else {
        visible
    };
    shown.into_iter().map(|sheet| sheet.name.clone()).collect()
}

enum ReadError<E> {
    Format(E),
    Disorder,
}

impl<E> From<E> for ReadError<E> {
    fn from(error: E) -> Self {
        Self::Format(error)
    }
}

/// Reads one sheet after the other. One that is broken makes the whole file so: nobody would
/// see that something is missing.
fn each<E: std::fmt::Display>(
    names: &[String],
    mut read: impl FnMut(&str, &mut Filling<'_>) -> Result<(), ReadError<E>>,
) -> Result<Vec<Sheet>, Unreadable> {
    let mut room = Room::default();
    let sheets = names.iter().map(|name| {
        let mut filling = Filling::new(name, &mut room);
        match read(name, &mut filling) {
            Ok(()) => Ok(filling.done()),
            Err(ReadError::Format(error)) => {
                log::info!("a sheet cannot be read: {error}");
                Err(Unreadable::Broken)
            }
            Err(ReadError::Disorder) => Err(Unreadable::Broken),
        }
    });
    let sheets = sheets.collect::<Result<Vec<_>, _>>()?;
    if sheets.is_empty() {
        Err(Unreadable::Broken)
    } else {
        Ok(sheets)
    }
}

impl Filling<'_> {
    /// Takes a cell. Says whether there is no room for more.
    fn stops<E>(&mut self, place: (u32, u32), value: &str) -> Result<bool, ReadError<E>> {
        match self.put(place.0 as usize, place.1 as usize, value) {
            Ok(()) => Ok(false),
            Err(Refused::Full) => Ok(true),
            Err(Refused::Disorder) => Err(ReadError::Disorder),
        }
    }
}

fn words(value: &Data) -> String {
    match value {
        Data::Empty => String::new(),
        Data::String(text) => text.clone(),
        Data::Int(number) => number.to_string(),
        Data::Float(number) => plain(*number),
        Data::Bool(true) => "TRUE".into(),
        Data::Bool(false) => "FALSE".into(),
        Data::DateTime(time) => date(time),
        // As in `2026-12-27T10:30:00`.
        Data::DateTimeIso(time) => {
            let time = time.replacen('T', " ", 1);
            time.strip_suffix(" 00:00:00").unwrap_or(&time).to_owned()
        }
        Data::DurationIso(time) => duration(time).unwrap_or_else(|| time.clone()),
        Data::Error(error) => error.to_string(),
    }
}

/// With as many digits as Excel keeps. The computer has some more, which mean nothing.
fn plain(number: f64) -> String {
    let rounded = format!("{number:.14e}").parse().unwrap_or(number);
    let size = rounded.abs();
    if size != 0.0 && !(1e-9..1e21).contains(&size) {
        format!("{rounded:e}")
    } else {
        rounded.to_string()
    }
}

/// In the one form that everybody reads in the same way.
fn date(time: &ExcelDateTime) -> String {
    let days = time.as_f64();
    if time.is_duration() {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "too long ones stop at the end"
        )]
        let seconds = (days.abs() * 86_400.0).round() as i64;
        let sign = if days < 0.0 { "-" } else { "" };
        return format!("{sign}{}", clock(seconds));
    }
    let (year, month, day, hour, minute, second, _) = time.to_ymd_hms_milli();
    let clock = match second {
        0 => format!("{hour:02}:{minute:02}"),
        _ => format!("{hour:02}:{minute:02}:{second:02}"),
    };
    let day = format!("{year}-{month:02}-{day:02}");
    if (0.0..1.0).contains(&days) {
        clock
    } else if clock == "00:00" {
        day
    } else {
        format!("{day} {clock}")
    }
}

fn clock(seconds: i64) -> String {
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// Of `PT26H05M00S`.
fn duration(time: &str) -> Option<String> {
    let rest = time.strip_prefix("PT")?;
    let (hours, rest) = rest.split_once('H')?;
    let (minutes, rest) = rest.split_once('M')?;
    let seconds = rest.strip_suffix('S')?.split(['.', ',']).next()?;
    let [hours, minutes, seconds] = [hours, minutes, seconds].map(|it| it.parse::<u32>().ok());
    Some(clock(
        i64::from(hours?) * 3600 + i64::from(minutes?) * 60 + i64::from(seconds?),
    ))
}

/// Rows and columns are far below the limit.
fn narrow(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}
