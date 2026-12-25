//! [`Token`]: the few kinds of code that have a colour.

use std::str::FromStr as _;
use std::sync::LazyLock;

use syntect::parsing::Scope;

/// What a part of a line is. There are few, so that each colour means something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    /// For people.
    Comment,
    /// Belongs to the language, also a tag in a page.
    Keyword,
    /// Quoted text.
    Text,
    /// A number or another fixed value.
    Constant,
    /// A function, a heading or a link.
    Function,
    /// A type, or the name of a property.
    Type,
    /// Operators and brackets, which only hold the others together.
    Sign,
}

/// What the descriptions of languages call the parts of code, and what that is here.
/// The first that fits counts. `None` is for names without a colour of their own.
const NAMES: &[(&str, Option<Token>)] = &[
    ("comment", Some(Token::Comment)),
    ("constant.character.escape", Some(Token::Constant)),
    ("string.regexp", Some(Token::Constant)),
    ("string", Some(Token::Text)),
    ("markup.raw", Some(Token::Text)),
    ("constant", Some(Token::Constant)),
    ("support.constant", Some(Token::Constant)),
    ("entity.name.constant", Some(Token::Constant)),
    ("variable.language", Some(Token::Constant)),
    ("keyword.operator", Some(Token::Sign)),
    ("keyword", Some(Token::Keyword)),
    ("storage.modifier", Some(Token::Keyword)),
    ("storage.type.class", Some(Token::Keyword)),
    ("storage.type.enum", Some(Token::Keyword)),
    ("storage.type.function", Some(Token::Keyword)),
    ("storage.type.impl", Some(Token::Keyword)),
    ("storage.type.interface", Some(Token::Keyword)),
    ("storage.type.module", Some(Token::Keyword)),
    ("storage.type.namespace", Some(Token::Keyword)),
    ("storage.type.struct", Some(Token::Keyword)),
    ("storage.type.trait", Some(Token::Keyword)),
    ("storage.type.type", Some(Token::Keyword)),
    ("storage.type", Some(Token::Type)),
    ("entity.name.tag", Some(Token::Keyword)),
    ("entity.name.function", Some(Token::Function)),
    ("entity.name.label", Some(Token::Function)),
    ("entity.name.section", Some(Token::Function)),
    ("support.function", Some(Token::Function)),
    ("variable.function", Some(Token::Function)),
    ("markup.heading", Some(Token::Function)),
    ("markup.underline.link", Some(Token::Function)),
    ("entity.name", Some(Token::Type)),
    ("entity.other.inherited-class", Some(Token::Type)),
    ("entity.other.attribute-name", Some(Token::Type)),
    ("support.type", Some(Token::Type)),
    ("support.class", Some(Token::Type)),
    ("variable.other.member", Some(Token::Type)),
    ("variable.other.property", Some(Token::Type)),
    ("variable", None),
    ("punctuation", Some(Token::Sign)),
];

/// Quotes belong to what they enclose.
const PART_OF_OTHERS: [&str; 2] = [
    "punctuation.definition.string",
    "punctuation.definition.comment",
];

/// The names, ready to be compared.
struct Known {
    names: Vec<(Scope, Option<Token>)>,
    part_of_others: Vec<Scope>,
}

static KNOWN: LazyLock<Known> = LazyLock::new(|| {
    let scope = |name: &str| Scope::from_str(name).ok();
    Known {
        names: NAMES
            .iter()
            .filter_map(|(name, token)| Some((scope(name)?, *token)))
            .collect(),
        part_of_others: PART_OF_OTHERS
            .iter()
            .filter_map(|name| scope(name))
            .collect(),
    }
});

impl Token {
    /// What a part of a line is, from its names. The last one is the closest.
    pub(super) fn of(scopes: &[Scope]) -> Option<Self> {
        let own = scopes.iter().rev().filter(|scope| {
            let mut others = KNOWN.part_of_others.iter();
            !others.any(|other| other.is_prefix_of(**scope))
        });
        let mut found = own.filter_map(|scope| {
            let mut names = KNOWN.names.iter();
            names
                .find(|(name, _)| name.is_prefix_of(*scope))
                .map(|(_, token)| *token)
        });
        found.next()?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_understood() {
        assert_eq!(KNOWN.names.len(), NAMES.len());
        assert_eq!(KNOWN.part_of_others.len(), PART_OF_OTHERS.len());
    }

    #[test]
    fn the_closest_name_counts() {
        let of = |names: &[&str]| {
            let scopes = names.iter().map(|name| Scope::from_str(name).unwrap());
            Token::of(&scopes.collect::<Vec<_>>())
        };
        assert_eq!(of(&["source.rust", "string.quoted"]), Some(Token::Text));
        let quote = ["string.quoted", "punctuation.definition.string.begin"];
        assert_eq!(of(&quote), Some(Token::Text));
        assert_eq!(of(&["string.quoted", "variable.other"]), None);
        assert_eq!(of(&["storage.type.function.rust"]), Some(Token::Keyword));
        assert_eq!(of(&["storage.type.rust"]), Some(Token::Type));
        assert_eq!(of(&["source.rust", "meta.block"]), None);
    }
}
