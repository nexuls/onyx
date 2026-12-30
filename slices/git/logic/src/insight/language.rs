//! Which language a file is written in, by its name. The names are those that GitHub uses.

/// What a language is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Code.
    Program,
    /// How something looks, or what is on a page.
    Markup,
    /// Settings and data.
    Data,
    /// Texts for people.
    Prose,
}

/// A language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Language {
    /// How people call it.
    pub name: &'static str,
    /// What it is for.
    pub kind: Kind,
}

use Kind::{Data, Markup, Program, Prose};

/// Each with the endings of its files.
const LANGUAGES: &[(&str, Kind, &[&str])] = &[
    ("TypeScript", Program, &["ts", "tsx", "mts", "cts"]),
    ("JavaScript", Program, &["js", "jsx", "mjs", "cjs"]),
    ("Python", Program, &["py", "pyi", "pyx"]),
    ("Go", Program, &["go"]),
    ("Rust", Program, &["rs"]),
    ("Java", Program, &["java"]),
    ("Kotlin", Program, &["kt", "kts"]),
    ("Swift", Program, &["swift"]),
    ("C", Program, &["c", "h"]),
    (
        "C++",
        Program,
        &["cc", "cpp", "cxx", "hpp", "hh", "hxx", "ino"],
    ),
    ("C#", Program, &["cs"]),
    ("Ruby", Program, &["rb", "rake", "gemspec"]),
    ("PHP", Program, &["php"]),
    ("Shell", Program, &["sh", "bash", "zsh", "fish", "ksh"]),
    ("Lua", Program, &["lua"]),
    ("Zig", Program, &["zig"]),
    ("Dart", Program, &["dart"]),
    ("Scala", Program, &["scala", "sc"]),
    ("Haskell", Program, &["hs", "lhs"]),
    ("Elixir", Program, &["ex", "exs", "heex"]),
    ("Erlang", Program, &["erl", "hrl"]),
    ("Clojure", Program, &["clj", "cljs", "cljc", "edn"]),
    ("OCaml", Program, &["ml", "mli"]),
    ("R", Program, &["r"]),
    ("Julia", Program, &["jl"]),
    ("Perl", Program, &["pl", "pm"]),
    ("Nim", Program, &["nim"]),
    ("Vue", Markup, &["vue"]),
    ("Svelte", Markup, &["svelte"]),
    ("Astro", Markup, &["astro"]),
    ("HTML", Markup, &["html", "htm", "xhtml"]),
    ("CSS", Markup, &["css"]),
    ("SCSS", Markup, &["scss", "sass"]),
    ("Less", Markup, &["less"]),
    ("Markdown", Prose, &["md", "markdown"]),
    ("Text", Prose, &["txt", "adoc"]),
    ("reStructuredText", Prose, &["rst"]),
    ("JSON", Data, &["json", "jsonc", "json5"]),
    ("YAML", Data, &["yml", "yaml"]),
    ("TOML", Data, &["toml"]),
    ("XML", Data, &["xml", "plist", "xsd"]),
    ("SVG", Data, &["svg"]),
    ("CSV", Data, &["csv", "tsv"]),
    ("SQL", Program, &["sql"]),
    ("Dockerfile", Program, &[]),
    ("Makefile", Program, &["mk"]),
    ("CMake", Program, &["cmake"]),
    ("Nix", Program, &["nix"]),
    ("HCL", Program, &["tf", "hcl"]),
    ("PowerShell", Program, &["ps1", "psm1"]),
    ("Batchfile", Program, &["bat", "cmd"]),
    ("Vim Script", Program, &["vim"]),
    ("Elm", Program, &["elm"]),
    ("F#", Program, &["fs", "fsx"]),
    ("GraphQL", Data, &["graphql", "gql"]),
    ("Protocol Buffer", Data, &["proto"]),
    ("Solidity", Program, &["sol"]),
    ("Objective-C", Program, &["m", "mm"]),
    ("Groovy", Program, &["groovy", "gradle"]),
    ("TeX", Markup, &["tex", "sty"]),
    ("Assembly", Program, &["asm", "s"]),
    ("WGSL", Program, &["wgsl"]),
    ("GLSL", Program, &["glsl", "vert", "frag"]),
    ("MDX", Prose, &["mdx"]),
    ("Org", Prose, &["org"]),
    ("INI", Data, &["ini", "cfg", "conf", "env"]),
];

/// Files that are known by their whole name.
const NAMES: &[(&str, &str)] = &[
    ("cmakelists.txt", "CMake"),
    ("containerfile", "Dockerfile"),
    ("dockerfile", "Dockerfile"),
    ("gemfile", "Ruby"),
    ("gnumakefile", "Makefile"),
    ("justfile", "Makefile"),
    ("makefile", "Makefile"),
    ("pkgbuild", "Shell"),
    ("rakefile", "Ruby"),
    (".bashrc", "Shell"),
    (".profile", "Shell"),
    (".zshrc", "Shell"),
];

impl Language {
    /// Everything that is not in the list.
    pub(super) const OTHER: Self = Self {
        name: "Other",
        kind: Data,
    };

    /// Whether people think of it when they are asked what something is written in.
    #[must_use]
    pub const fn is_code(self) -> bool {
        matches!(self.kind, Program | Markup)
    }

    /// The one of a file.
    pub(super) fn of(path: &str) -> Self {
        let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
        let whole = NAMES.iter().find(|(known, _)| *known == name);
        let ending = name.rsplit_once('.').filter(|(start, _)| !start.is_empty());
        let found = LANGUAGES.iter().find(|(language, _, endings)| match whole {
            Some((_, wanted)) => wanted == language,
            None => ending.is_some_and(|(_, ending)| endings.contains(&ending)),
        });
        found.map_or(Self::OTHER, |(name, kind, _)| Self { name, kind: *kind })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_the_language() {
        for (path, name) in [
            ("src/main.rs", "Rust"),
            ("a.b/Makefile", "Makefile"),
            ("CMakeLists.txt", "CMake"),
            ("notes.TXT", "Text"),
            (".gitignore", "Other"),
            ("LICENSE", "Other"),
        ] {
            assert_eq!(Language::of(path).name, name, "{path}");
        }
        for (_, wanted) in NAMES {
            assert!(
                LANGUAGES.iter().any(|(name, ..)| name == wanted),
                "{wanted}"
            );
        }
        assert!(Language::of("a.css").is_code() && !Language::of("a.md").is_code());
    }
}
