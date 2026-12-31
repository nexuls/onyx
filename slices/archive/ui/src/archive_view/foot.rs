//! The line below the list: how much there is, how far reading is, and what went wrong.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Role, SharedString, div, px};
use onyx_archive::{End, LeftOut};
use onyx_core::ByteSize;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{ArchiveView, State};

impl ArchiveView {
    pub(super) fn foot(&self, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let words = self.status();
        let is_trouble = self.note.as_ref().is_some_and(|note| note.is_trouble);
        let color = if is_trouble {
            palette.danger
        } else {
            palette.muted
        };
        let status = div()
            .id("archive-status")
            .role(if is_trouble {
                Role::Alert
            } else {
                Role::Status
            })
            .aria_label(words.clone())
            .test_support()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(color.hsla())
            .child(words);
        let lock = self.is_locked().then(|| {
            div()
                .id("archive-has-password")
                .role(Role::Label)
                .aria_label("With a password")
                .test_support()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(Icon::new(IconName::Lock).with_size(px(12.0)))
                .child("Password")
        });
        let warning = self.warning().map(|words| {
            div()
                .id("archive-warning")
                .role(Role::Alert)
                .aria_label(words.clone())
                .test_support()
                .flex_none()
                .max_w_full()
                .truncate()
                .text_color(palette.danger.hsla())
                .child(words)
        });
        Self::row(cx)
            .border_t_1()
            .child(status)
            .children(warning)
            .children(lock)
    }

    fn is_locked(&self) -> bool {
        matches!(self.state, State::Locked) || self.tree.has_locked()
    }

    /// What matters most now.
    fn status(&self) -> SharedString {
        let size = self.about.map_or(0, |about| about.size.bytes());
        if let Some(taking) = &self.taking {
            let part = percent(taking.read, size);
            return format!("Opening “{}”… {part} %", taking.name).into();
        }
        if let Some(note) = &self.note {
            return note.words.clone();
        }
        let all = self.tree.all();
        let chosen = self.chosen.in_order(&self.rows);
        if !chosen.is_empty() {
            // Of a folder that is what lies in it, as far as the archive says.
            let sizes = chosen.iter().filter_map(|id| self.tree.get(*id).size());
            let sum = sizes.map(ByteSize::bytes).fold(0, u64::saturating_add);
            let count = counted(chosen.len() as u64, "item");
            return format!("{count} selected, {}", ByteSize::new(sum)).into();
        }
        let files = counted(all.files, "file");
        match &self.state {
            State::Reading { .. } if self.about.is_none() => "Reading…".into(),
            State::Reading { .. } => {
                let part = percent(self.read.bytes(), size);
                format!("Reading… {part} %, {files} so far").into()
            }
            State::Ready(_) => format!(
                "{files}, {} unpacked, {} packed",
                all.size,
                ByteSize::new(size)
            )
            .into(),
            State::Locked | State::Failed(_) => "".into(),
        }
    }

    /// What the user should know before relying on the list.
    fn warning(&self) -> Option<SharedString> {
        if matches!(self.state, State::Ready(End::Early)) {
            return Some("The archive is damaged, so more may be missing".into());
        }
        match &self.left_out[..] {
            [] => None,
            [LeftOut { name, why }] => Some(format!("“{name}” is left out: {why}").into()),
            many => Some(format!("{} entries with unsafe names are left out", many.len()).into()),
        }
    }
}

/// Never all of it, as then there would be nothing to wait for.
fn percent(part: u64, all: u64) -> u64 {
    (u128::from(part) * 100 / u128::from(all.max(1))).min(99) as u64
}

/// As in `12,345 files`.
fn counted(count: u64, what: &str) -> String {
    let digits = count.to_string();
    let mut written = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            written.push(',');
        }
        written.push(digit);
    }
    let end = if count == 1 { "" } else { "s" };
    format!("{written} {what}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_can_be_read() {
        assert_eq!(counted(1, "file"), "1 file");
        assert_eq!(counted(1_234_567, "file"), "1,234,567 files");
        assert_eq!((percent(1, 2), percent(5, 0), percent(9, 9)), (50, 99, 99));
    }
}
