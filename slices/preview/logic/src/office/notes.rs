//! [`notes`]: what the speaker wrote below each slide. Runs in the helper only.
//!
//! The PDF does not have them, so they are read from the document itself. Hidden slides are
//! left out, as they are in the PDF. The older `.ppt` keeps its notes to itself.

use std::collections::{HashMap, HashSet};
use std::fs::File;

use roxmltree::{Document, Node};

use super::package::Package;
use crate::picture::Unreadable;

#[cfg(test)]
mod tests;

/// What the names in the files belong to.
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const LINKS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
const SHOWN: &str = "urn:oasis:names:tc:opendocument:xmlns:presentation:1.0";
const STYLE: &str = "urn:oasis:names:tc:opendocument:xmlns:style:1.0";
const DRAWN: &str = "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0";

/// On the page of the notes, but not written for this slide.
const BESIDES: [&str; 10] = [
    "sldImg",
    "hdr",
    "ftr",
    "dt",
    "sldNum",
    "page",
    "header",
    "footer",
    "date-time",
    "page-number",
];

/// One text for each slide that is shown, empty where there are no notes.
pub(crate) fn notes(file: File) -> Result<Vec<String>, Unreadable> {
    let mut package = Package::open(file)?;
    if let Some(list) = package.text("ppt/presentation.xml") {
        of_powerpoint(&mut package, &list).ok_or(Unreadable::Broken)
    } else if let Some(content) = package.text("content.xml") {
        of_impress(&content).ok_or(Unreadable::Broken)
    } else {
        Err(Unreadable::Unknown)
    }
}

fn of_powerpoint(package: &mut Package, list: &str) -> Option<Vec<String>> {
    let list = Document::parse(list).ok()?;
    let files = links(package, "ppt/presentation.xml");
    let slides = list.descendants().filter(|it| it.has_tag_name("sldId"));
    let slides = slides.filter_map(|slide| slide.attribute((LINKS, "id")));
    let mut notes = Vec::new();
    for slide in slides {
        let (_, slide) = files.get(slide)?;
        let content = package.text(slide)?;
        let content = Document::parse(&content).ok()?;
        let shown = content.root_element().attribute("show");
        if shown.is_some_and(|it| matches!(it, "0" | "false")) {
            continue;
        }
        let links = links(package, slide);
        let page = links
            .values()
            .find(|(kind, _)| kind.ends_with("/notesSlide"));
        let page = page.and_then(|(_, page)| package.text(page));
        let page = page.as_deref().and_then(|page| Document::parse(page).ok());
        notes.push(page.map_or_else(String::new, |page| written(page.root())));
    }
    Some(notes)
}

/// The files that a part of the document names, with what they are to it.
fn links(package: &mut Package, part: &str) -> HashMap<String, (String, String)> {
    let (folder, name) = part.rsplit_once('/').unwrap_or(("", part));
    let list = package.text(&format!("{folder}/_rels/{name}.rels"));
    let list = list.as_deref().and_then(|list| Document::parse(list).ok());
    let links = list
        .iter()
        .flat_map(Document::descendants)
        .filter_map(|it| {
            let target = beside(folder, it.attribute("Target")?);
            let kind = it.attribute("Type")?.to_owned();
            Some((it.attribute("Id")?.to_owned(), (kind, target)))
        });
    links.collect()
}

/// `../notesSlides/a.xml`, seen from `ppt/slides`.
fn beside(folder: &str, target: &str) -> String {
    if let Some(target) = target.strip_prefix('/') {
        return target.to_owned();
    }
    let mut parts: Vec<_> = folder.split('/').collect();
    for part in target.split('/') {
        match part {
            ".." => drop(parts.pop()),
            "." => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

fn of_impress(content: &str) -> Option<Vec<String>> {
    let content = Document::parse(content).ok()?;
    let styles = content
        .descendants()
        .filter(|it| it.has_tag_name((STYLE, "style")));
    let hidden = styles.filter(|style| {
        let mut parts = style.children();
        parts.any(|it| it.attribute((SHOWN, "visibility")) == Some("hidden"))
    });
    let hidden: HashSet<_> = hidden
        .filter_map(|it| it.attribute((STYLE, "name")))
        .collect();
    let slides = content
        .descendants()
        .filter(|it| it.has_tag_name((DRAWN, "page")));
    let shown = slides.filter(|slide| {
        let style = slide.attribute((DRAWN, "style-name"));
        style.is_none_or(|style| !hidden.contains(style))
    });
    let notes = shown.map(|slide| {
        let mut parts = slide.children();
        let page = parts.find(|it| it.has_tag_name((SHOWN, "notes")));
        page.map_or_else(String::new, written)
    });
    Some(notes.collect())
}

/// All paragraphs on a page of notes, each on a line.
fn written(page: Node<'_, '_>) -> String {
    let mut lines = String::new();
    add_lines(page, &mut lines);
    lines.trim().to_owned()
}

fn add_lines(node: Node<'_, '_>, lines: &mut String) {
    if is_besides(node) {
        return;
    }
    let is_paragraph = node.has_tag_name((DRAWING, "p"))
        || node.has_tag_name((TEXT, "p"))
        || node.has_tag_name((TEXT, "h"));
    if is_paragraph {
        for part in node.descendants() {
            add_part(part, lines);
        }
        lines.push('\n');
        return;
    }
    for child in node.children() {
        add_lines(child, lines);
    }
}

fn is_besides(node: Node<'_, '_>) -> bool {
    let class = node.attribute((SHOWN, "class")).or_else(|| {
        // The shape says it some levels further in.
        let is_shape = node.has_tag_name("sp");
        let mut parts = node.descendants().take_while(|_| is_shape);
        parts.find(|it| it.has_tag_name("ph"))?.attribute("type")
    });
    class.is_some_and(|class| BESIDES.contains(&class))
}

fn add_part(part: Node<'_, '_>, lines: &mut String) {
    let parent = part.parent();
    let is_run = parent.is_some_and(|it| it.has_tag_name((DRAWING, "t")));
    let is_written = parent.is_some_and(|it| it.tag_name().namespace() == Some(TEXT));
    if part.is_text() && (is_run || is_written) {
        lines.push_str(part.text().unwrap_or_default());
    } else if part.has_tag_name((DRAWING, "br")) || part.has_tag_name((TEXT, "line-break")) {
        lines.push('\n');
    } else if part.has_tag_name((TEXT, "s")) || part.has_tag_name((TEXT, "tab")) {
        lines.push(' ');
    }
}
