//! [`ActiveSettings`]: the settings that views follow, one value of each type for all.
//!
//! A slice defines its settings without knowing who changes or keeps them. Its views read
//! them here when they draw, and the app writes every change to disk. So a volume that is
//! turned in the player and a switch in the settings dialog take the same way.

use gpui_kit::{App, Context, Global, Subscription, Window};

struct InUse<S>(S);

impl<S: 'static> Global for InUse<S> {}

/// Reads settings from any GPUI context.
pub trait ActiveSettings {
    /// Those in use, or the usual ones as long as nobody has set any.
    fn settings<S: Clone + Default + 'static>(&self) -> S;
}

impl ActiveSettings for App {
    fn settings<S: Clone + Default + 'static>(&self) -> S {
        let known = self.try_global::<InUse<S>>();
        known.map_or_else(S::default, |known| known.0.clone())
    }
}

/// Changes settings for everyone. Who follows them is told, and every window is drawn again,
/// unless nothing became different.
pub fn change_settings<S>(cx: &mut App, change: impl FnOnce(&mut S))
where
    S: Clone + Default + PartialEq + 'static,
{
    let before = cx.settings::<S>();
    let mut after = before.clone();
    change(&mut after);
    if after != before || !cx.has_global::<InUse<S>>() {
        cx.set_global(InUse(after));
        cx.refresh_windows();
    }
}

/// Runs after each change of these settings, as long as the subscription is kept.
pub fn follow_settings<S: 'static, T: 'static>(
    cx: &mut Context<T>,
    follow: impl Fn(&mut T, &mut Context<T>) + 'static,
) -> Subscription {
    cx.observe_global::<InUse<S>>(follow)
}

/// The same, for what belongs to no view.
pub fn follow_settings_everywhere<S>(
    cx: &mut App,
    mut follow: impl FnMut(S, &mut App) + 'static,
) -> Subscription
where
    S: Clone + Default + 'static,
{
    cx.observe_global::<InUse<S>>(move |cx| follow(cx.settings(), cx))
}

/// The same, for what a window is needed for.
pub fn follow_settings_in<S: 'static, T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    follow: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Subscription {
    cx.observe_global_in::<InUse<S>>(window, follow)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext};

    use super::*;

    #[gpui_kit::test]
    fn only_real_changes_are_told(cx: &mut TestAppContext) {
        struct Follower(
            usize,
            #[expect(dead_code, reason = "kept alive")] Subscription,
        );
        let follower = cx.new(|cx| {
            let follow = follow_settings::<u8, _>(cx, |it: &mut Follower, _| it.0 += 1);
            Follower(0, follow)
        });
        cx.update(|cx| change_settings::<u8>(cx, |number| *number = 3));
        cx.update(|cx| change_settings::<u8>(cx, |number| *number = 3));
        assert_eq!(cx.update(|cx| cx.settings::<u8>()), 3);
        assert_eq!(follower.read_with(cx, |it, _| it.0), 1);
    }
}
