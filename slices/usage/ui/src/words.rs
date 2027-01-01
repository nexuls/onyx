//! Numbers and notes of this page in words.

use gpui_kit::SharedString;
use onyx_usage::{Node, NodeKind, UsageTree};

/// `1 item` or `1,204 items`.
pub(crate) fn items(count: u64) -> String {
    counted(count, "item")
}

fn counted(count: u64, what: &str) -> String {
    let ending = if count == 1 { "" } else { "s" };
    format!("{} {what}{ending}", grouped(count))
}

/// `1,204`.
pub(crate) fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// A share as `12%`. Nothing that is there is said to be nothing.
pub(crate) fn percent(share: f64) -> String {
    let percent = share * 100.0;
    if percent > 0.0 && percent < 0.5 {
        "<1%".into()
    } else {
        format!("{percent:.0}%")
    }
}

/// What a part of the tree is called.
pub(crate) fn name(node: &Node) -> SharedString {
    match (node.kind, &node.name) {
        (_, Some(name)) => name.display().to_string().into(),
        (NodeKind::Rest { files }, None) => format!("{} smaller files", grouped(files)).into(),
        (NodeKind::File | NodeKind::Folder(_), None) => "Everything".into(),
    }
}

/// Why the sums can be smaller than what the drive says.
pub(crate) fn left_out(tree: &UsageTree) -> Option<String> {
    let mut notes = Vec::new();
    if tree.missed() > 0 {
        let places = counted(tree.missed(), "place");
        notes.push(format!(
            "{places} could not be read, so more may be in use."
        ));
    }
    if tree.elsewhere() > 0 {
        let folders = counted(tree.elsewhere(), "folder");
        notes.push(format!("{folders} on other drives left out."));
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!(items(1), "1 item");
        assert_eq!(items(1_234_567), "1,234,567 items");
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.002), "<1%");
        assert_eq!(percent(0.346), "35%");
    }
}
