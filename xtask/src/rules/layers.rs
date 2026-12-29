//! Rule: dependencies between crates point down.
//!
//! A crate's folder decides its [`Layer`], and the layer decides what it may
//! depend on. This keeps GPUI out of logic, and slices out of each other. The
//! reasons are in `.agents/architecture/overview.md`; if this file and that
//! table disagree, one of them is a bug.

use std::path::{Component, Path};

use cargo_metadata::{Metadata, Package};

use super::Violation;

/// The role of a crate. Slices carry their name, because a slice's interface may
/// use its own logic and no other's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layer<'a> {
    App,
    SliceUi(&'a str),
    SliceLogic(&'a str),
    Ui,
    Service,
    Theme,
    Core,
    Talk,
    Testkit,
    Xtask,
}

impl<'a> Layer<'a> {
    /// Reads the layer from a crate's folder, relative to the repository root.
    fn parse(folder: &'a Path) -> Option<Self> {
        let parts: Vec<&str> = folder
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => name.to_str(),
                Component::Prefix(_)
                | Component::RootDir
                | Component::CurDir
                | Component::ParentDir => None,
            })
            .collect();
        Some(match parts[..] {
            ["app", _] => Self::App,
            ["slices", slice, "ui"] => Self::SliceUi(slice),
            ["slices", slice, "logic"] => Self::SliceLogic(slice),
            ["foundation", "ui"] => Self::Ui,
            ["foundation", "core"] => Self::Core,
            ["foundation", "talk"] => Self::Talk,
            ["foundation", "theme"] => Self::Theme,
            ["foundation", "testkit"] => Self::Testkit,
            ["foundation", "fs" | "jobs" | "platform"] => Self::Service,
            ["xtask"] => Self::Xtask,
            _ => return None,
        })
    }

    pub(super) fn may_use_gpui(self) -> bool {
        matches!(self, Self::App | Self::SliceUi(_) | Self::Ui)
    }

    fn may_depend_on(self, other: Self) -> bool {
        match self {
            Self::App => !matches!(other, Self::App | Self::Xtask | Self::Testkit),
            Self::SliceUi(slice) => {
                matches!(other, Self::Core | Self::Talk | Self::Theme | Self::Ui)
                    || other == Self::SliceLogic(slice)
            }
            Self::SliceLogic(_) => {
                matches!(other, Self::Core | Self::Talk | Self::Theme | Self::Service)
            }
            Self::Testkit => matches!(other, Self::Core | Self::Theme | Self::Service),
            Self::Ui | Self::Service => matches!(other, Self::Core | Self::Theme),
            Self::Theme => other == Self::Core,
            // The page for the browser is built from it, so it brings nothing along.
            Self::Core | Self::Talk | Self::Xtask => false,
        }
    }
}

/// What the rule needs to know about one workspace crate.
pub(super) struct Member<'a> {
    pub(super) name: String,
    pub(super) layer: Option<Layer<'a>>,
    dependencies: Vec<Dependency>,
}

struct Dependency {
    name: String,
    for_tests: bool,
}

/// Describes every crate in the workspace.
pub(super) fn members<'a>(metadata: &'a Metadata, root: &Path) -> Vec<Member<'a>> {
    metadata
        .workspace_packages()
        .into_iter()
        .map(|package| member(package, root))
        .collect()
}

fn member<'a>(package: &'a Package, root: &Path) -> Member<'a> {
    let folder = package
        .manifest_path
        .parent()
        .map(cargo_metadata::camino::Utf8Path::as_std_path);
    Member {
        name: package.name.to_string(),
        layer: folder
            .and_then(|folder| folder.strip_prefix(root).ok())
            .and_then(Layer::parse),
        dependencies: package
            .dependencies
            .iter()
            .map(|dependency| Dependency {
                name: dependency.name.clone(),
                for_tests: dependency.kind == cargo_metadata::DependencyKind::Development,
            })
            .collect(),
    }
}

pub(super) fn check(members: &[Member<'_>]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for member in members {
        let Some(layer) = member.layer else {
            violations.push(Violation::new(
                &member.name,
                "is not in a known folder; see layers.rs",
            ));
            continue;
        };
        for dependency in &member.dependencies {
            let target = members.iter().find(|other| other.name == dependency.name);
            let allowed = match target.map(|other| other.layer) {
                // Tests anywhere may use the test helpers.
                Some(Some(Layer::Testkit)) if dependency.for_tests => true,
                Some(Some(other)) => layer.may_depend_on(other),
                // Reported above, on the crate itself.
                Some(None) => true,
                None => !dependency.name.starts_with("gpui") || layer.may_use_gpui(),
            };
            if !allowed {
                violations.push(Violation::new(
                    &member.name,
                    format!("must not depend on {}", dependency.name),
                ));
            }
        }
    }
    violations
}

#[cfg(test)]
mod tests;
