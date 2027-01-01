//! What Onyx is for the rest of the desktop: its file manager, and the one that asks for
//! files.
//!
//! The desktop keeps this, not Onyx. So it is read each time the settings open, and read
//! again after a change, which shows what has really come of it.

use gpui_kit::{App, AppContext as _, Context};
use onyx_apps::{Desktop, Role, RoleError, has_role, leave_role, take_role};

use super::choices::switch;
use super::setting::{Section, Setting};
use super::{Said, SettingsView};

/// What the desktop says.
pub(super) struct Roles {
    desktop: Desktop,
    is_file_manager: bool,
    asks_for_files: bool,
}

impl Roles {
    /// Blocks.
    fn read(desktop: Desktop) -> Self {
        Self {
            is_file_manager: has_role(&desktop, Role::FileManager),
            asks_for_files: has_role(&desktop, Role::FileDialogs),
            desktop,
        }
    }
}

/// The lines about it. There are none until it is known, or where nothing can be changed.
pub(super) fn section(view: &SettingsView) -> Option<Section> {
    let roles = view.roles.as_ref()?;
    let line = |title: &'static str, role: Role, has: bool| {
        let view = view.this.clone();
        Setting::new(title, move || {
            let choose = move |wanted: bool, _: &mut gpui_kit::Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.change_role(role, wanted, cx));
            };
            switch(title, has, std::rc::Rc::new(choose))
        })
    };
    let rows = vec![
        line(
            "Open folders in Onyx",
            Role::FileManager,
            roles.is_file_manager,
        )
        .about("Also for “Show in folder” in other programs, and for onyx:// links.")
        .words("default file manager explorer standard usual xdg nautilus dolphin links"),
        line(
            "Choose files with Onyx",
            Role::FileDialogs,
            roles.asks_for_files,
        )
        .about("When another program opens or saves a file. Works after the next login.")
        .words("default file picker chooser dialog selector portal open save xdg"),
    ];
    Some(Section::new("Onyx on this desktop", rows))
}

impl SettingsView {
    pub(super) fn look_at_roles(&self, cx: &Context<Self>) {
        let apps = self.apps.clone();
        let read = cx.background_spawn(async move { apps.service().desktop().map(Roles::read) });
        cx.spawn(async move |view, cx| {
            let roles = read.await;
            let _ = view.update(cx, |view, cx| {
                view.roles = roles;
                cx.notify();
            });
        })
        .detach();
    }

    fn change_role(&mut self, role: Role, wanted: bool, cx: &mut Context<Self>) {
        let Some(roles) = &self.roles else {
            return;
        };
        let desktop = roles.desktop.clone();
        let changed = cx.background_spawn(async move {
            let change = if wanted { take_role } else { leave_role };
            let changed: Result<(), RoleError> = change(&desktop, role);
            (changed, Roles::read(desktop))
        });
        // Goes on without the dialog, so that nothing stays half done.
        cx.spawn(async move |view, cx| {
            let (changed, roles) = changed.await;
            let _ = view.update(cx, |view, cx| {
                view.roles = Some(roles);
                let said = changed.err().map(|error| {
                    log::warn!("the desktop was not changed: {error}");
                    Said::Problem(error.to_string().into())
                });
                view.said = said;
                cx.notify();
            });
        })
        .detach();
    }
}
