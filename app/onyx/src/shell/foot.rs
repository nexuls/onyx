//! [`Foot`]: the bottom of the sidebar. It says what is going on: a talk, files that are copied,
//! what is playing, or else how much room is left. Below that are buttons for the settings and
//! for what the user wants to have at hand.
//!
//! It is a view of its own, so that a job that moves on draws only this part again. The user
//! decides in the settings what is in it, and in Geode it can be something else.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, Pixels, SharedString, Subscription, WeakEntity, Window, div, px,
};
use onyx_appearance_ui::AppearanceModel;
use onyx_core::AbsPath;
use onyx_git_ui::{FolderModel, Repositories};
use onyx_places_ui::PlacesView;
use onyx_player_ui::PlayerView;
use onyx_settings::General;
use onyx_transfer_ui::{Activity, TransferModel, TransferView};
use onyx_ui::tokens::{PaneSizes as _, space};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _};

use super::Shell;
use super::status_bar::Bell;

mod buttons;
mod status;

/// The height of the line above the buttons.
const STATUS: Pixels = px(36.0);

/// What the line tells about, and who changes it.
pub(super) struct Sources {
    pub(super) appearance: Entity<AppearanceModel>,
    pub(super) places: Entity<PlacesView>,
    pub(super) transfers: Entity<TransferModel>,
    pub(super) questions: Entity<TransferView>,
    pub(super) bell: Entity<Bell>,
    pub(super) repositories: Entity<Repositories>,
}

pub(super) struct Foot {
    shell: WeakEntity<Shell>,
    sources: Sources,
    /// The one on screen, whose drive counts.
    folder: Option<AbsPath>,
    /// The repository around it.
    repository: Option<Entity<FolderModel>>,
    has_repository: bool,
    activity: Option<Activity>,
    film: Option<Playing>,
    _changes: [Subscription; 5],
}

/// A film or song that was started.
struct Playing {
    /// Its tab keeps it, and lets it go when it closes.
    view: WeakEntity<PlayerView>,
    /// `None` when it is over. It draws many times in a second, and what is said here
    /// changes only seldom.
    said: Option<Said>,
    _changes: Subscription,
}

#[derive(Clone, PartialEq)]
struct Said {
    title: SharedString,
    goes_on: bool,
    is_song: bool,
}

impl Said {
    fn about(film: &PlayerView) -> Option<Self> {
        let goes_on = film.is_playing();
        (goes_on || film.is_paused()).then(|| Self {
            title: film.title(),
            goes_on,
            is_song: film.is_song(),
        })
    }
}

impl Foot {
    /// The line for this window.
    pub(super) fn below(shell: WeakEntity<Shell>, sources: Sources, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(shell, sources, cx))
    }

    fn new(shell: WeakEntity<Shell>, sources: Sources, cx: &mut Context<Self>) -> Self {
        let changes = [
            cx.observe(&sources.transfers, |foot, transfers, cx| {
                let activity = transfers.read(cx).activity();
                if foot.activity != activity {
                    foot.activity = activity;
                    cx.notify();
                }
            }),
            cx.observe(&sources.places, |_, _, cx| cx.notify()),
            cx.observe(&sources.appearance, |_, _, cx| cx.notify()),
            onyx_player_ui::follow_playing(cx, Self::look_for_film),
            onyx_preview_ui::follow_talk(cx, |_, cx| cx.notify()),
        ];
        let mut foot = Self {
            shell,
            sources,
            folder: None,
            repository: None,
            has_repository: false,
            activity: None,
            film: None,
            _changes: changes,
        };
        foot.look_for_film(cx);
        foot
    }

    /// Another folder is on screen.
    pub(super) fn set_folder(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        if self.folder.as_ref() == Some(&folder) {
            return;
        }
        if let Some(repository) = &self.repository {
            repository.update(cx, |model, cx| model.go_to(folder.clone(), cx));
        } else {
            let all = self.sources.repositories.clone();
            let repository = cx.new(|cx| FolderModel::new(folder.clone(), all, cx));
            // It tells of each change in the repository, which is nothing here.
            cx.observe(&repository, |foot, repository, cx| {
                let is_there = repository.read(cx).root(cx).is_some();
                if std::mem::replace(&mut foot.has_repository, is_there) != is_there {
                    cx.notify();
                }
            })
            .detach();
            self.repository = Some(repository);
        }
        self.folder = Some(folder);
        cx.notify();
    }

    /// Another player may be the one that plays.
    fn look_for_film(&mut self, cx: &mut Context<Self>) {
        let playing = onyx_player_ui::playing(cx);
        let playing_now = playing.as_ref().map(Entity::entity_id);
        if self.film.as_ref().map(|film| film.view.entity_id()) == playing_now {
            return;
        }
        self.film = playing.map(|view| Playing {
            said: Said::about(view.read(cx)),
            _changes: cx.observe(&view, |foot, view, cx| {
                let said = Said::about(view.read(cx));
                if let Some(film) = foot.film.as_mut().filter(|film| film.said != said) {
                    film.said = said;
                    cx.notify();
                }
            }),
            view: view.downgrade(),
        });
        cx.notify();
    }
}

impl Render for Foot {
    /// What is going on stands above the buttons, which are in line with the status bars.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let general = cx.settings::<General>();
        let status = self.status(&general, cx);
        // The bell has its place in the status bars.
        let bell = (!general.status_bars).then(|| self.sources.bell.clone());
        let status = (status.is_some() || bell.is_some()).then(|| {
            div()
                .flex_none()
                .h(STATUS)
                .pt(space::TIGHT)
                .pl(space::MEDIUM)
                .pr(space::TIGHT)
                .flex()
                .items_center()
                .gap(space::SMALL)
                .child(div().flex_1().min_w_0().h_full().children(status))
                .children(bell)
        });
        let buttons = self.buttons(&general, window, cx);
        div()
            .id("foot")
            .test_support()
            .flex_none()
            .flex()
            .flex_col()
            .pr(cx.strata().panes.beside_sidebar())
            .border_t_1()
            .border_color(cx.strata().palette().hairline.hsla())
            .children(status)
            .child(buttons)
    }
}
