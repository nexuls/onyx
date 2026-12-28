//! [`Choices`]: makes lines out of settings, wherever those are kept.
//!
//! Each slice has settings of its own type, and a few have an owner that has to hear of
//! changes. The lines only need to know how to read one value and how to change it. From that
//! follows also whether it was changed and how to put it back.

use std::rc::Rc;

use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Entity, SharedString, Window};
use onyx_appearance::Settings as Looks;
use onyx_appearance_ui::AppearanceModel;
use onyx_browse::ViewSettings;
use onyx_ui::components::{Segments, Stepper};
use onyx_ui::{ActiveSettings as _, change_settings};

use super::setting::Setting;
use crate::files::Files;

/// Where settings are kept.
pub(super) trait Source<S>: Clone + 'static {
    fn now(&self, cx: &App) -> S;
    fn change(&self, cx: &mut App, change: impl Fn(&mut S));
}

/// Those that every view reads by itself.
#[derive(Clone, Copy)]
pub(super) struct Shared;

impl<S: Clone + Default + PartialEq + 'static> Source<S> for Shared {
    fn now(&self, cx: &App) -> S {
        cx.settings()
    }

    fn change(&self, cx: &mut App, change: impl Fn(&mut S)) {
        change_settings(cx, change);
    }
}

impl Source<Looks> for Entity<AppearanceModel> {
    fn now(&self, cx: &App) -> Looks {
        self.read(cx).settings().clone()
    }

    fn change(&self, cx: &mut App, change: impl Fn(&mut Looks)) {
        self.update(cx, |model, cx| model.change(cx, change));
    }
}

/// How folders are shown. A change acts on every open one.
impl Source<ViewSettings> for Entity<Files> {
    fn now(&self, cx: &App) -> ViewSettings {
        self.read(cx).settings(cx)
    }

    fn change(&self, cx: &mut App, change: impl Fn(&mut ViewSettings)) {
        self.update(cx, |files, cx| files.change_settings(cx, change));
    }
}

/// One value in settings.
pub(super) struct Field<S, T> {
    pub(super) get: fn(&S) -> T,
    pub(super) set: fn(&mut S, T),
}

impl<S, T> Clone for Field<S, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S, T> Copy for Field<S, T> {}

/// The value at this place.
macro_rules! at {
    ($($path:ident).+) => {
        $crate::settings::choices::Field {
            get: |it| it.$($path).+.clone(),
            set: |it, value| it.$($path).+ = value,
        }
    };
}

/// The number at this place, which has limits.
macro_rules! number_at {
    ($($path:ident).+) => {
        $crate::settings::choices::Field {
            get: |it| it.$($path).+.get(),
            set: |it, value| it.$($path).+ = onyx_core::Within::nearest(value),
        }
    };
}

pub(super) use {at, number_at};

/// Hands a new value to whoever keeps it.
pub(super) type Choose<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// Makes the lines for the settings in one place.
pub(super) struct Choices<S, P> {
    source: P,
    now: S,
    usual: S,
}

impl<S: Default + 'static, P: Source<S>> Choices<S, P> {
    pub(super) fn of(source: P, cx: &App) -> Self {
        Self {
            now: source.now(cx),
            usual: S::default(),
            source,
        }
    }

    /// A line with a control that is made here and there.
    pub(super) fn custom<T: Clone + PartialEq + 'static, E: IntoElement>(
        &self,
        title: &'static str,
        field: Field<S, T>,
        control: impl FnOnce(T, Choose<T>) -> E + 'static,
    ) -> Setting {
        let source = self.source.clone();
        let now = (field.get)(&self.now);
        let is_changed = now != (field.get)(&self.usual);
        let reset = is_changed.then(|| {
            let source = source.clone();
            let reset = move |_: &mut Window, cx: &mut App| {
                source.change(cx, |all| (field.set)(all, (field.get)(&S::default())));
            };
            Rc::new(reset) as super::setting::Reset
        });
        let choose = move |value: T, _: &mut Window, cx: &mut App| {
            // Runs once for each folder that is open, if it is about their view.
            source.change(cx, |all| (field.set)(all, value.clone()));
        };
        Setting::new(title, move || control(now, Rc::new(choose))).reset(reset)
    }

    /// On or off.
    pub(super) fn switch(&self, title: &'static str, field: Field<S, bool>) -> Setting {
        self.custom(title, field, move |on, choose| switch(title, on, choose))
    }

    /// One of a few.
    pub(super) fn one_of<T: Copy + PartialEq + 'static, const N: usize>(
        &self,
        title: &'static str,
        options: [(T, &'static str); N],
        field: Field<S, T>,
    ) -> Setting {
        self.custom(title, field, move |now, choose| {
            Segments::new(title, now, options, move |value, window, cx| {
                choose(value, window, cx);
            })
        })
    }

    /// One of many that have an order. A value between two of them stays until it is
    /// changed.
    pub(super) fn steps<T: Copy + PartialOrd + 'static>(
        &self,
        title: &'static str,
        steps: Vec<T>,
        say: fn(T) -> String,
        field: Field<S, T>,
    ) -> Setting {
        self.custom(title, field, move |now, choose| {
            stepper(title, now, &steps, say, &choose)
        })
    }
}

pub(super) fn switch(title: &'static str, on: bool, choose: Choose<bool>) -> AnyElement {
    let switch = Switch::new(title).checked(on).accessibility_label(title);
    let switch = switch.cursor_pointer();
    switch
        .on_change(move |on, window, cx| choose(*on, window, cx))
        .into_any_element()
}

fn stepper<T: Copy + PartialOrd + 'static>(
    title: &'static str,
    now: T,
    steps: &[T],
    say: fn(T) -> String,
    choose: &Choose<T>,
) -> Stepper {
    let less = steps.iter().copied().rfind(|step| *step < now);
    let more = steps.iter().copied().find(|step| *step > now);
    let mut stepper = Stepper::new(title, SharedString::from(say(now)));
    if let Some(less) = less {
        let choose = Rc::clone(choose);
        stepper = stepper.less(move |window, cx| choose(less, window, cx));
    }
    if let Some(more) = more {
        let choose = Rc::clone(choose);
        stepper = stepper.more(move |window, cx| choose(more, window, cx));
    }
    stepper
}
