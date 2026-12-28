//! Turns a choice into colours and icons that can be drawn.
//!
//! This never fails: something must be on screen. What could not be used is
//! replaced by the look of Onyx, and named so that the user can be told.

use std::sync::Arc;

use onyx_platform::themes::{ThemeError, ThemeService};
use onyx_theme::{Appearance, Look, PackIcons, Palette, ThemeId};

use crate::{IconChoice, Settings, ThemeChoice};

/// The look to draw, and what the user should know about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// The look to draw.
    pub look: Look,
    /// Sentences about choices that could not be met.
    pub problems: Vec<String>,
}

/// Finds the look for the settings. `system` is what the desktop prefers now. The settings
/// can say something else.
///
/// Reads files, so call it off the UI thread.
#[must_use]
pub fn resolve(settings: &Settings, system: Appearance, service: &dyn ThemeService) -> Resolved {
    let mut problems = Vec::new();
    let system = settings.brightness.given(system);
    let installed = |id: &ThemeId, problems: &mut Vec<String>| match service.theme(id) {
        Ok(colors) => Some(colors),
        Err(error) => {
            let what = format!("{} theme “{}”", id.kind().title(), id.name());
            problems.push(problem(&what, error, "Strata"));
            None
        }
    };
    let palette = match &settings.theme {
        // A desktop without a theme of its own is normal, so it is no problem.
        ThemeChoice::System => service.system_theme(system).ok(),
        ThemeChoice::BuiltIn(theme) => {
            let look = Look::from(theme.palette(system));
            return with_icons(look, settings, service, problems);
        }
        ThemeChoice::Installed(id) => installed(id, &mut problems),
        ThemeChoice::InstalledPair { light, dark } => {
            let id = match system {
                Appearance::Light => light,
                Appearance::Dark => dark,
            };
            installed(id, &mut problems)
        }
    };
    let look = palette.map_or_else(
        || Look::strata(system),
        |colors| Look::from(Palette::derive(&colors)),
    );
    with_icons(look, settings, service, problems)
}

fn with_icons(
    look: Look,
    settings: &Settings,
    service: &dyn ThemeService,
    mut problems: Vec<String>,
) -> Resolved {
    let icons = match &settings.icons {
        IconChoice::BuiltIn => PackIcons::default(),
        IconChoice::System => service.system_icons().unwrap_or_default(),
        IconChoice::Pack(name) => service.icons(name).unwrap_or_else(|error| {
            let what = format!("icon pack “{}”", name.as_str());
            problems.push(problem(&what, error, "the Onyx icons"));
            PackIcons::default()
        }),
    };
    let palette = match settings.accent {
        Some(accent) => Arc::new(Palette::clone(&look.palette).with_accent(accent)),
        None => look.palette,
    };
    Resolved {
        look: Look {
            palette,
            icons: Arc::new(icons),
        },
        problems,
    }
}

fn problem(what: &str, error: ThemeError, instead: &str) -> String {
    let why = match error {
        ThemeError::NotFound => "is not installed",
        ThemeError::Unusable => "has nothing that Onyx can use",
        ThemeError::NotOffered => "cannot be used on this system",
    };
    format!("The {what} {why}. Showing {instead} instead.")
}

#[cfg(test)]
mod tests;
