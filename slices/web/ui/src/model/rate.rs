//! Finds out how often the screen shows something new, which no system tells in the same way.

use std::time::Instant;

use gpui_kit::{Context, WeakEntity, Window};

use super::WebModel;

/// So many pictures tell enough.
const ENOUGH: usize = 24;

impl WebModel {
    /// Counts pictures for a moment, once.
    pub(crate) fn measure(&mut self, window: &mut Window, cx: &Context<Self>) {
        if !std::mem::replace(&mut self.is_measured, true) {
            count(cx.weak_entity(), Vec::new(), window);
        }
    }
}

fn count(model: WeakEntity<WebModel>, mut seen: Vec<Instant>, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        seen.push(Instant::now());
        if seen.len() < ENOUGH {
            return count(model, seen, window);
        }
        if let Some(rate) = rate_of(&seen) {
            // Fails only while Onyx ends.
            let _ = model.update(cx, |model, cx| {
                model.rate = rate;
                cx.notify();
            });
        }
    });
    window.refresh();
}

/// From the usual distance, since some pictures are late.
fn rate_of(seen: &[Instant]) -> Option<f64> {
    let mut gaps: Vec<_> = seen.windows(2).map(|two| two[1] - two[0]).collect();
    gaps.sort_unstable();
    let gap = gaps.get(gaps.len() / 2)?.as_secs_f64();
    (gap > 0.0).then(|| (1.0 / gap).round().clamp(30.0, 360.0))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn late_pictures_do_not_matter() {
        let mut at = Instant::now();
        let gaps = [7, 7, 7, 30, 7, 7, 14, 7];
        let seen: Vec<_> = gaps
            .iter()
            .map(|gap| {
                at += Duration::from_millis(*gap);
                at
            })
            .collect();
        assert_eq!(rate_of(&seen), Some(143.0));
        assert_eq!(rate_of(&seen[..1]), None);
    }
}
