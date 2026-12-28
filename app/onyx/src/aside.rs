//! [`Aside`]: the preview and the properties of what is chosen, in tabs beside the files of
//! a folder tab (PRV-01).
//!
//! `browse` says what is chosen and gives up some room, `preview` and `properties` each
//! show their tabs, and none of them knows the others. Here is only when something is read
//! and when the sidebar is there. Whether it is wanted and how wide it is holds for all
//! folders, so that comes from the settings.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, Pixels, Subscription, Task, WeakEntity, Window,
    px,
};
use onyx_apps::AppService;
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_preview::{Panel, Settings};
use onyx_preview_ui::GlanceView;
use onyx_properties_ui::PropertiesEvent;
use onyx_ui::{ActiveSettings as _, Glide, change_settings, follow_settings_in};

use self::pages::Pages;
use self::subject::{Subject, Tab};
use crate::files::Files;
use crate::reader::{Around, Reader, ReaderEvent};

mod pages;
mod render;
mod subject;

/// While an arrow key is held, only the file where it stops is read. The first one is read
/// at once.
const REST: Duration = Duration::from_millis(100);

/// A folder in which a program writes changes all the time.
const BETWEEN_CHANGES: Duration = Duration::from_millis(500);

/// What the user wants to be done with files. The app does it.
pub(crate) struct AsideEvent(pub(crate) PropertiesEvent);

/// The sidebar of one folder tab.
pub(crate) struct Aside {
    files: WeakEntity<BrowseView>,
    apps: Arc<dyn AppService>,
    /// The file in the first tab, and what is in a folder.
    reader: Entity<Reader>,
    summary: Entity<GlanceView>,
    /// What the first tab shows, or will show soon.
    glanced: Option<Subject>,
    /// All other tabs.
    pages: Option<Pages>,
    /// The tab that the user chose last. Not everything has it.
    wanted: Tab,
    panel: Panel,
    /// Something was chosen here. Before that the files have all the room.
    begun: bool,
    /// Where it fits beside the files. The last one is kept to slide out with it.
    width: Pixels,
    fits: bool,
    /// How far it has slid in, from 0 to 1.
    way: Glide<f32>,
    /// What was read last.
    subject: Option<Subject>,
    reading: Option<Task<()>>,
    /// When something else was chosen last.
    chosen: Option<Instant>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<AsideEvent> for Aside {}

impl Aside {
    /// For these files. It lays itself beside them.
    pub(crate) fn new(
        files: &Entity<BrowseView>,
        tabs: WeakEntity<Files>,
        apps: Arc<dyn AppService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.entity();
        files.update(cx, |files, cx| files.set_beside(this.into(), cx));
        let reader = cx.new(|cx| Reader::new(Around::Files, tabs, window, cx));
        let panel = cx.settings::<Settings>().panel;
        Self {
            _subscriptions: [
                cx.subscribe_in(files, window, |aside, _, event, window, cx| {
                    aside.hear(event, window, cx);
                }),
                cx.subscribe_in(&reader, window, |aside, _, event, window, cx| match event {
                    ReaderEvent::KeysLeft | ReaderEvent::FilmGone => aside.leave(window, cx),
                    ReaderEvent::ShownInTab | ReaderEvent::FilmCame => {}
                }),
                follow_settings_in::<Settings, _>(window, cx, |aside, window, cx| {
                    let panel = cx.settings::<Settings>().panel;
                    if aside.panel != panel {
                        aside.panel = panel;
                        aside.fit(window, cx);
                    }
                }),
            ],
            files: files.downgrade(),
            apps,
            reader,
            summary: cx.new(|_| GlanceView::new(None)),
            glanced: None,
            pages: None,
            wanted: Tab::Preview,
            panel,
            begun: false,
            width: px(panel.width().into()),
            fits: false,
            way: Glide::from(0.0, window, cx),
            subject: None,
            reading: None,
            chosen: None,
        }
    }

    fn hear(&mut self, event: &BrowseEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            BrowseEvent::Chosen(_) => self.follow(window, cx),
            BrowseEvent::FilesChanged => {
                // One that is on its way sees the change as well.
                if self.reading.is_none() {
                    self.read_after(BETWEEN_CHANGES, window, cx);
                }
            }
            BrowseEvent::FolderChanged => self.read_after(REST, window, cx),
            BrowseEvent::Resized => self.fit(window, cx),
            BrowseEvent::Refreshed
            | BrowseEvent::FileOpened(_)
            | BrowseEvent::NewTabWanted(_)
            | BrowseEvent::FileOpenedBehind(_)
            | BrowseEvent::LookWanted
            | BrowseEvent::SettingsChanged
            | BrowseEvent::FilesDropped { .. }
            | BrowseEvent::RenameWanted { .. } => {}
        }
    }

    /// Other files may be chosen. That shows at once, also while they are still read. The
    /// files make room at the first choice, and see to it that a second click still opens
    /// the file of the first one.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let comes = cx.settings::<Settings>().comes_by_itself;
        if comes && self.panel.is_open() && !self.begun {
            let files = self.files.upgrade();
            if files.is_some_and(|files| files.read(cx).chosen_rows().is_some()) {
                self.begun = true;
                self.fit(window, cx);
            }
        }
        let now = cx.background_executor().now();
        let before = self.chosen.replace(now);
        let is_hurried = before.is_some_and(|before| now.duration_since(before) < REST);
        if !is_hurried {
            self.reading = None;
            if self.is_shown() {
                return self.read(window, cx);
            }
        }
        self.expect(window, cx);
        self.read_after(REST, window, cx);
    }

    /// Lets go of what was shown, since it is about something else.
    fn expect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.upgrade().filter(|_| self.is_shown()) else {
            return;
        };
        let subject = Subject::of(files.read(cx));
        let before = self.subject.as_ref();
        if before.is_none_or(|before| !before.is_about_the_same(&subject)) {
            (self.pages, self.glanced) = (None, None);
            if let Subject::File { path, category, .. } = &subject {
                self.reader.update(cx, |reader, cx| {
                    reader.expect(path, *category, window, cx);
                });
            }
            self.subject = Some(subject);
            cx.notify();
        }
    }

    /// Whether it is there, or on its way in.
    pub(crate) const fn is_shown(&self) -> bool {
        self.panel.is_open() && self.begun && self.fits
    }

    /// Switches it on or off, for every folder.
    pub(crate) fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_shown() {
            self.change(window, cx, Panel::close);
        } else {
            self.begun = true;
            self.change(window, cx, Panel::open);
        }
    }

    /// Changes how it looks, here and in every other folder.
    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Panel),
    ) {
        change(&mut self.panel);
        let panel = self.panel;
        change_settings(cx, |settings: &mut Settings| settings.panel = panel);
        self.fit(window, cx);
    }

    /// Takes the room that it needs, or none.
    fn fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.upgrade() else {
            return;
        };
        let width = self.panel.fitting(files.read(cx).whole_width().into());
        self.fits = width.is_some();
        if let Some(width) = width {
            self.width = px(width.into());
        }
        let room = if self.is_shown() { self.width } else { px(0.0) };
        files.update(cx, |files, cx| files.set_room(room, cx));
        if !self.is_shown() {
            self.reader
                .update(cx, |reader, cx| reader.put_away(window, cx));
        }
        if self.is_shown() && self.subject.is_none() && self.reading.is_none() {
            self.read(window, cx);
        }
        cx.notify();
    }

    /// Reads once nothing else was chosen for this long.
    fn read_after(&mut self, time: Duration, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_shown() {
            // What is shown when it comes back must not be what was chosen now.
            self.subject = None;
            self.reading = None;
            return;
        }
        self.reading = Some(cx.spawn_in(window, async move |aside, cx| {
            cx.background_executor().timer(time).await;
            let _ = aside.update_in(cx, |aside, window, cx| {
                aside.reading = None;
                aside.read(window, cx);
            });
        }));
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.upgrade() else {
            return;
        };
        let subject = Subject::of(files.read(cx));
        let before = self.subject.replace(subject.clone());
        if before.is_some_and(|before| before.is_about_the_same(&subject)) {
            // Who may use a file, or what is in a folder, changes without a trace here.
            self.refresh(window, cx);
        }
        self.fill(window, cx);
        cx.notify();
    }
}
