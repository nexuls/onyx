//! [`State`]: how far an update is, and what is said about it.

use std::sync::Arc;

use gpui_kit::SharedString;
use onyx_updates::{Download, Offer, Version};

/// How far it is.
pub(crate) enum State {
    /// Nobody has looked yet, or nothing came of it.
    Quiet,
    Looking,
    /// There is nothing newer.
    Newest,
    Found(Offer),
    /// With the part that is there, from 0 to 1.
    Loading(Offer, f32),
    Ready(Offer, Arc<Download>),
    Installing(Offer),
    Failed(SharedString, Again),
}

/// What failed, and is done again if the user wishes.
#[derive(Clone)]
pub(crate) enum Again {
    Look,
    Load(Offer),
    Install(Offer, Arc<Download>),
}

impl State {
    /// Which version it is about.
    pub(crate) const fn offer(&self) -> Option<&Offer> {
        match self {
            Self::Quiet | Self::Looking | Self::Newest | Self::Failed(_, Again::Look) => None,
            Self::Found(offer)
            | Self::Loading(offer, _)
            | Self::Ready(offer, _)
            | Self::Installing(offer)
            | Self::Failed(_, Again::Load(offer) | Again::Install(offer, _)) => Some(offer),
        }
    }

    /// Whether the user has begun with it, so that looking for another one would disturb.
    pub(crate) const fn is_under_way(&self) -> bool {
        match self {
            Self::Quiet | Self::Newest | Self::Found(_) | Self::Failed(_, Again::Look) => false,
            Self::Looking
            | Self::Loading(..)
            | Self::Ready(..)
            | Self::Installing(_)
            | Self::Failed(..) => true,
        }
    }

    /// In a few words.
    pub(crate) fn title(&self, own: Version) -> SharedString {
        let title = match self {
            Self::Quiet => format!("Onyx {own}"),
            Self::Looking => "Looking for updates…".into(),
            Self::Newest => format!("Onyx {own} is the newest version"),
            Self::Found(offer) => format!("Onyx {} is available", offer.version),
            Self::Loading(offer, _) => format!("Downloading Onyx {}", offer.version),
            Self::Ready(offer, _) => format!("Onyx {} is ready", offer.version),
            Self::Installing(offer) => format!("Installing Onyx {}…", offer.version),
            Self::Failed(_, Again::Look) => "There was no answer about updates".into(),
            Self::Failed(_, Again::Load(offer) | Again::Install(offer, _)) => {
                format!("Onyx {} was not installed", offer.version)
            }
        };
        title.into()
    }

    /// What else there is to know.
    pub(crate) fn about(&self, own: Version) -> Option<SharedString> {
        match self {
            Self::Quiet | Self::Looking | Self::Newest | Self::Installing(_) => None,
            Self::Found(offer) => Some(match &offer.package {
                Some(package) => format!("You have {own}. The download has {}.", package.size),
                None => format!(
                    "You have {own}. Onyx cannot replace this copy by itself, so please \
                     download the new one."
                ),
            }),
            #[allow(clippy::cast_possible_truncation, reason = "at most 100")]
            Self::Loading(_, part) => Some(format!("{} %", (part * 100.0) as i32)),
            Self::Ready(..) => Some(
                "Install it now? Onyx closes and opens again. Programs in terminals end.".into(),
            ),
            Self::Failed(words, _) => Some(words.to_string()),
        }
        .map(SharedString::from)
    }

    /// The words on the button that goes on. Nothing while Onyx works on it.
    pub(crate) const fn next(&self) -> Option<&'static str> {
        match self {
            Self::Quiet | Self::Newest => Some("Check for updates"),
            Self::Found(offer) if offer.package.is_none() => Some("Open the download page"),
            Self::Found(_) => Some("Install"),
            Self::Ready(..) => Some("Install and restart"),
            Self::Failed(..) => Some("Try again"),
            Self::Looking | Self::Loading(..) | Self::Installing(_) => None,
        }
    }
}
