//! What the tests of the pages share: a window with a view of a real repository.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Modifiers, Render, TestAppContext,
    VisualTestContext, Window, WindowOptions,
};
use onyx_git::{Git, Known};
use onyx_testkit::Repo;

use crate::{Next, Repositories, RepositoriesEvent};

/// A window that shows a view of a repository.
pub(crate) struct Shown<V> {
    pub(crate) repo: Repo,
    pub(crate) repositories: Entity<Repositories>,
    pub(crate) window: AnyWindowHandle,
    pub(crate) view: Entity<V>,
}

impl<V: Render> Shown<V> {
    pub(crate) async fn new(
        repo: Repo,
        cx: &mut TestAppContext,
        make: impl FnOnce(&Entity<Repositories>, &mut Window, &mut Context<V>) -> V + 'static,
    ) -> Self {
        // The threads of the repositories may wake us at any time.
        cx.executor().allow_parking();
        let settings = repo.settings();
        let find_git = move || Some(Git::find()?.with_users_settings(settings.clone()));
        let (repositories, opening) = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init(cx);
            let repositories = cx.new(|_| Repositories::new(Arc::new(find_git), Known::default()));
            let go_on = |all: Entity<Repositories>, event: &_, cx: &mut App| {
                // As the app does when nothing is being edited.
                if let RepositoriesEvent::FilesWillChange { root, action } = event {
                    all.update(cx, |all, cx| all.change_files(root, action.clone(), cx));
                }
                // As a user does who wants everything.
                if let RepositoriesEvent::Asked { root, question } = event
                    && let Next::Act(action) = question.clone().agreed()
                {
                    all.update(cx, |all, cx| all.go_on(root, action, cx));
                }
            };
            cx.subscribe(&repositories, go_on).detach();
            let used = repositories.clone();
            let opening = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| make(&used, window, cx))
            });
            (repositories, opening)
        });
        let (window, view) = opening.await.unwrap();
        Self {
            repo,
            repositories,
            window,
            view,
        }
    }

    pub(crate) fn draw(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        let draw = |_, window: &mut Window, cx: &mut App| window.draw(cx).clear(cx);
        cx.update_window(self.window, draw).unwrap();
        cx.run_until_parked();
    }

    /// Draws until something is as wanted.
    #[track_caller]
    pub(crate) fn wait(
        &self,
        what: &str,
        cx: &mut TestAppContext,
        done: impl Fn(&mut Window, &mut App) -> bool,
    ) {
        let start = Instant::now();
        loop {
            self.draw(cx);
            if cx
                .update_window(self.window, |_, window, cx| done(window, cx))
                .unwrap()
            {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "never: {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Waits until there is something with this label.
    #[track_caller]
    pub(crate) fn wait_for(&self, label: &str, cx: &mut TestAppContext) {
        self.wait(label, cx, |window, _| {
            window.try_find_by_label(label).is_some()
        });
    }

    /// Clicks on what has this label.
    pub(crate) fn click(&self, label: &str, times: usize, cx: &mut TestAppContext) {
        self.wait_for(label, cx);
        let mut mouse = VisualTestContext::from_window(self.window, cx);
        let place = mouse.update(|window, _| {
            let found = window.find_by_label(label);
            found.bounds().center()
        });
        for count in 1..=times {
            let (button, modifiers) = (gpui_kit::MouseButton::Left, Modifiers::default());
            mouse.simulate_event(gpui_kit::MouseDownEvent {
                position: place,
                modifiers,
                button,
                click_count: count,
                first_mouse: false,
            });
            mouse.simulate_event(gpui_kit::MouseUpEvent {
                position: place,
                modifiers,
                button,
                click_count: count,
            });
        }
        mouse.run_until_parked();
    }

    /// Clicks on a button for the server. What git did last can be seen a moment before its
    /// program has ended, and until then one button stops it and the others do nothing.
    #[track_caller]
    pub(crate) fn click_for_server(&self, label: &str, cx: &mut TestAppContext) {
        self.wait("the end of the work before", cx, |window, _| {
            window.try_find_by_label("Stop").is_none()
        });
        self.click(label, 1, cx);
    }

    pub(crate) fn press(&self, keys: &str, cx: &mut TestAppContext) {
        cx.simulate_keystrokes(self.window, keys);
        self.draw(cx);
    }
}
