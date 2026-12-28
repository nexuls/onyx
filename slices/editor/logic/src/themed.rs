//! Pictures of a Markdown text that differ between light and dark themes, as GitHub shows
//! them (PRV-05):
//!
//! ```html
//! <picture>
//!   <source media="(prefers-color-scheme: dark)" srcset="logo-on-dark.svg">
//!   <img src="logo.svg">
//! </picture>
//! ```
//!
//! The Kit draws only the `img`, which may be black on black. So this finds what else is
//! offered, and the page asks for that instead. The text itself is never rewritten, since
//! ticking a task needs the places in it to stay.
//!
//! Other conditions, such as the width of a window or the type of a file, are left out. The
//! `img` is made for those who do not understand them.

use std::collections::HashMap;

/// What lies behind a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Light pictures can be seen on it.
    Dark,
    /// Dark pictures can be seen on it.
    Light,
}

/// The addresses to use instead of those of some images.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemedPictures(HashMap<String, Offer>);

/// The addresses for each ground, where the text has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Offer {
    dark: Option<String>,
    light: Option<String>,
}

impl ThemedPictures {
    /// Reads all of a text. An image that stands in it twice, with different offers, takes
    /// the first.
    #[must_use]
    pub fn find(text: &str) -> Self {
        let mut found = HashMap::new();
        let starts = text.match_indices('<').map(|(start, _)| start);
        let mut starts = starts
            .filter(|start| starts_with(&text[*start..], "<picture").is_some())
            .peekable();
        while let Some(start) = starts.next() {
            // None reaches into the next one. Otherwise a text with many that never end would
            // be read as many times, and the window waits for this.
            let end = starts.peek().copied().unwrap_or(text.len());
            if let Some((address, offer)) = read(&text[start + 1..end]) {
                found.entry(address).or_insert(offer);
            }
        }
        Self(found)
    }

    /// The address for an image on this ground. `None` if its own is the right one.
    #[must_use]
    pub fn instead_of(&self, address: &str, ground: Ground) -> Option<&str> {
        let offer = self.0.get(address)?;
        match ground {
            Ground::Dark => offer.dark.as_deref(),
            Ground::Light => offer.light.as_deref(),
        }
    }
}

/// The address of the image in a `picture`, and what is offered beside it.
fn read(mut rest: &str) -> Option<(String, Offer)> {
    let mut offer = Offer::default();
    loop {
        rest = &rest[rest.find('<')?..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->")?.1;
        } else if starts_with(rest, "</picture").is_some() {
            return None;
        } else if let Some(source) = starts_with(rest, "<source") {
            let (media, address, after) = attributes(source, "media", "srcset")?;
            rest = after;
            let place = match media.as_deref().and_then(ground) {
                Some(Ground::Dark) => &mut offer.dark,
                Some(Ground::Light) => &mut offer.light,
                None => continue,
            };
            // As in a browser, the first that fits is taken.
            if place.is_none() {
                *place = address.as_deref().and_then(first_of_set);
            }
        } else if let Some(image) = starts_with(rest, "<img") {
            let (address, _, _) = attributes(image, "src", "")?;
            return Some((address?, offer));
        } else {
            rest = &rest[1..];
        }
    }
}

/// The text after a tag begins, if it is this one.
fn starts_with<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let (start, rest) = text.split_at_checked(tag.len())?;
    let ends = rest.starts_with(|next: char| next.is_ascii_whitespace() || "/>".contains(next));
    (ends && start.eq_ignore_ascii_case(tag)).then_some(rest)
}

/// Two attributes of a tag, and what comes after it. `None` if the tag has no end.
fn attributes<'a>(
    mut rest: &'a str,
    first: &str,
    second: &str,
) -> Option<(Option<String>, Option<String>, &'a str)> {
    let (mut one, mut two) = (None, None);
    loop {
        rest = rest.trim_start_matches(|next: char| next.is_ascii_whitespace() || next == '/');
        if let Some(after) = rest.strip_prefix('>') {
            return Some((one, two, after));
        }
        // An equals sign without a name would never be passed otherwise.
        let from = usize::from(rest.starts_with('='));
        let ends = |next: char| next.is_ascii_whitespace() || "=/>".contains(next);
        let (name, after) = rest.split_at(from + rest[from..].find(ends)?);
        rest = after.trim_ascii_start();
        let Some(value) = rest.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_ascii_start();
        let quote = value.chars().next().filter(|it| matches!(it, '"' | '\''));
        let (value, after) = match quote {
            Some(quote) => value[1..].split_once(quote)?,
            None => {
                value.split_at(value.find(|next: char| next.is_ascii_whitespace() || next == '>')?)
            }
        };
        rest = after;
        for (wanted, place) in [(first, &mut one), (second, &mut two)] {
            if name.eq_ignore_ascii_case(wanted) && place.is_none() {
                *place = Some(value.replace("&amp;", "&"));
            }
        }
    }
}

/// The ground that a source is for, if that is all it asks.
fn ground(media: &str) -> Option<Ground> {
    let media: String = media.split_ascii_whitespace().collect();
    match media.to_ascii_lowercase().as_str() {
        "(prefers-color-scheme:dark)" => Some(Ground::Dark),
        "(prefers-color-scheme:light)" => Some(Ground::Light),
        _ => None,
    }
}

/// The first address of a set such as `a.png, b.png 2x`.
fn first_of_set(set: &str) -> Option<String> {
    let first = set.split_ascii_whitespace().next()?;
    let first = first.trim_end_matches(',');
    (!first.is_empty()).then(|| first.to_owned())
}

#[cfg(test)]
mod tests;
