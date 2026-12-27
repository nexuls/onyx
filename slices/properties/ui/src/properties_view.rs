//! [`PropertiesView`]: reads what is known of files, and holds what the user changes. It is
//! a dialog, or part of the sidebar beside the files.

use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::component::input::InputEvent;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle,
    SharedString, Subscription, Task, Window,
};
use onyx_core::{AbsPath, AccessEdit, ByteSize, EntryKind, LinkTarget, NonEmpty};
use onyx_properties::{AppService, Draft, Facts};

use self::checksums::Checksums;
use self::details::ContentDetails;
use self::fields::{Numbers, Target};
use self::folder_size::FolderSize;
use crate::reading;

mod beside;
mod buttons;
mod changing;
mod checksums;
mod details;
mod fields;
mod folder_size;
mod general;
mod grid;
mod line;
mod permissions;
mod render;
mod tabs;
#[cfg(test)]
mod tests;

pub(crate) use beside::Form;
pub(crate) use line::{line, value};

/// What the user wants. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertiesEvent {
    /// Change who may use these files. The dialog closes.
    AccessWanted {
        /// The files.
        items: NonEmpty<AbsPath>,
        /// The change.
        edit: AccessEdit,
    },
    /// Choose another usual app for files like these.
    AppWanted(NonEmpty<AbsPath>),
    /// The user is done.
    Closed,
}

/// The parts of the dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Kind, size, dates and place.
    #[default]
    General,
    /// Who may use the files.
    Permissions,
    /// Whether the content is what it should be.
    Checksums,
    /// What a file says about its content.
    Details,
}

/// What there is to show.
enum State {
    /// The drive has not answered yet.
    Asked,
    There(Box<Facts>),
    /// The reason in words.
    Unknown(SharedString),
}

/// The dialog, as long as it is open.
pub struct PropertiesView {
    form: Form,
    /// Something of the app, on top of the general page.
    above: Option<AnyView>,
    items: NonEmpty<AbsPath>,
    apps: Arc<dyn AppService>,
    state: State,
    page: Page,
    draft: Draft,
    /// What was set up is being applied, and will be read again after that.
    handed_over: bool,
    numbers: Numbers,
    size: Option<Entity<FolderSize>>,
    checksums: Option<Entity<Checksums>>,
    details: Option<Entity<ContentDetails>>,
    scroll: ScrollHandle,
    /// All of the dialog, which keeps the keys from what lies behind it.
    focus: FocusHandle,
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    reading: Task<()>,
    _typing: Vec<Subscription>,
}

impl EventEmitter<PropertiesEvent> for PropertiesView {}

impl Focusable for PropertiesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PropertiesView {
    /// Begins to read about these files.
    #[must_use]
    pub fn new(
        items: NonEmpty<AbsPath>,
        page: Page,
        apps: Arc<dyn AppService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let numbers = Numbers::new(window, cx);
        let typing = Target::ALL.map(|target| {
            let field = numbers.field(target);
            cx.subscribe(field, move |view, field, event, cx| match event {
                InputEvent::Change => view.type_number(target, &field, cx),
                InputEvent::PressEnter { .. } => view.finish(cx),
                InputEvent::Focus | InputEvent::Blur => {}
            })
        });
        Self {
            reading: Self::read(items.clone(), apps.clone(), window, cx),
            form: Form::Dialog,
            above: None,
            items,
            apps,
            state: State::Asked,
            page,
            draft: Draft::default(),
            handed_over: false,
            numbers,
            size: None,
            checksums: None,
            details: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _typing: typing.into(),
        }
    }

    fn read(
        items: NonEmpty<AbsPath>,
        apps: Arc<dyn AppService>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let answer = reading::read(items, apps);
        cx.spawn_in(window, async move |view, cx| {
            let state = match answer.recv().await {
                Ok(Ok(facts)) => State::There(facts),
                Ok(Err(reason)) => State::Unknown(reason.into()),
                Err(_) => State::Unknown("Nothing can be shown.".into()),
            };
            // Fails when the dialog was closed.
            let _ = view.update_in(cx, |view, window, cx| view.show(state, window, cx));
        })
    }

    fn show(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        // What was read of an older content.
        if Self::content_of(&self.state) != Self::content_of(&state) {
            (self.checksums, self.details) = (None, None);
        }
        self.state = state;
        self.handed_over = false;
        if let State::There(facts) = &self.state {
            self.draft = Draft::new(facts);
            let has_folders = facts.kinds().folders > 0;
            if self.form == Form::Dialog && has_folders && self.size.is_none() {
                self.measure(cx);
            }
        }
        self.numbers.show(&self.draft, window, cx);
        self.turn_to(self.page, window, cx);
    }

    /// Gives the keys to the dialog.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Reads everything again, because files were changed. What the user has set up and
    /// not applied stays, and then nothing is read.
    pub fn refresh(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.handed_over || self.draft.edit().is_none() {
            let (items, apps) = (self.items.clone(), self.apps.clone());
            self.reading = Self::read(items, apps, window, cx);
        }
    }

    /// What it is about.
    #[must_use]
    pub const fn items(&self) -> &NonEmpty<AbsPath> {
        &self.items
    }

    /// Whether the drive has answered, and the file as well if its page is open.
    #[must_use]
    pub fn is_ready(&self, cx: &App) -> bool {
        let details = self.details.as_ref();
        !matches!(self.state, State::Asked)
            && details.is_none_or(|details| details.read(cx).is_done())
    }

    fn facts(&self) -> Option<&Facts> {
        match &self.state {
            State::There(facts) => Some(facts),
            State::Asked | State::Unknown(_) => None,
        }
    }

    /// Tells one content of a single file from another.
    fn content_of(state: &State) -> Option<(ByteSize, Option<SystemTime>)> {
        match state {
            State::There(facts) => facts.size().zip(facts.single().map(|it| it.entry.modified)),
            State::Asked | State::Unknown(_) => None,
        }
    }

    /// The only file, if it has content that could be compared.
    fn file(&self) -> Option<&AbsPath> {
        let item = self.facts()?.single()?;
        let has_content = matches!(
            item.entry.kind,
            EntryKind::File { .. } | EntryKind::Link(LinkTarget::File { .. })
        );
        has_content.then_some(&item.path)
    }

    /// Brings a page to the front.
    pub fn turn_to(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        // Reading a large file takes long, so it waits until somebody wants to know.
        if page == Page::Checksums && self.checksums.is_none() {
            let file = self.file().cloned();
            self.checksums = file.map(|file| cx.new(|cx| Checksums::new(file, window, cx)));
        }
        if page == Page::Details && self.details.is_none() {
            let form = self.form;
            let content = self.facts().and_then(Facts::content);
            let file = self.file().cloned();
            self.details = file
                .zip(content)
                .map(|(file, content)| cx.new(|cx| ContentDetails::new(file, content, form, cx)));
        }
        cx.notify();
    }
}
