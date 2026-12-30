//! [`Person`]: who wrote commits. Most people use several addresses over the years, so
//! those that share an address or a name become one.

use std::collections::HashMap;
use std::sync::Arc;

use crate::CommitId;

/// Somebody who wrote commits, or a program that did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The name that is on most commits.
    pub name: Arc<str>,
    /// Every address, the one on most commits first.
    pub emails: Vec<Arc<str>>,
    /// Whether it is a program.
    pub is_bot: bool,
    /// Their newest commit, by which a site can tell who they are.
    pub example: CommitId,
}

impl Person {
    /// The address on most commits.
    #[must_use]
    pub fn email(&self) -> &str {
        self.emails.first().map_or("", |email| email)
    }
}

/// What stood on commits: a name with an address.
#[derive(Clone, Debug)]
pub(super) struct Signature {
    pub(super) name: Arc<str>,
    pub(super) email: Arc<str>,
    pub(super) commits: usize,
    /// The newest one.
    pub(super) example: CommitId,
}

/// Names that say nothing about who it is.
const NOBODY: [&str; 13] = [
    "admin",
    "administrator",
    "dev",
    "developer",
    "git",
    "github",
    "root",
    "test",
    "tester",
    "ubuntu",
    "unknown",
    "user",
    "your name",
];

/// Everybody, and for each signature the place of its person. The newest signature has to
/// be the first.
pub(super) fn unite(signatures: &[Signature]) -> (Vec<Person>, Vec<usize>) {
    // Each points at an earlier one of the same person, and the first at itself.
    let mut leads: Vec<usize> = (0..signatures.len()).collect();
    let mut seen: HashMap<(bool, String), usize> = HashMap::new();
    for (place, signature) in signatures.iter().enumerate() {
        let name = signature.name.trim().to_lowercase();
        let email = signature.email.trim().to_lowercase();
        let tells = name.chars().count() > 2 && !NOBODY.contains(&name.as_str());
        let keys = [
            (!email.is_empty()).then_some((true, email)),
            tells.then_some((false, name)),
        ];
        for key in keys.into_iter().flatten() {
            let other = *seen.entry(key).or_insert(place);
            let (one, other) = (first(&leads, place), first(&leads, other));
            leads[one.max(other)] = one.min(other);
        }
    }
    let mut members: Vec<Vec<&Signature>> = Vec::new();
    let mut persons: HashMap<usize, usize> = HashMap::new();
    let mut places = Vec::with_capacity(signatures.len());
    for (place, signature) in signatures.iter().enumerate() {
        let person = *persons.entry(first(&leads, place)).or_insert_with(|| {
            members.push(Vec::new());
            members.len() - 1
        });
        members[person].push(signature);
        places.push(person);
    }
    (
        members.iter().filter_map(|all| person(all)).collect(),
        places,
    )
}

fn first(leads: &[usize], mut place: usize) -> usize {
    while leads[place] != place {
        place = leads[place];
    }
    place
}

/// `None` for nobody, which does not happen.
fn person(signatures: &[&Signature]) -> Option<Person> {
    let ranked = |of: fn(&Signature) -> &Arc<str>| {
        let mut counts: Vec<(Arc<str>, usize)> = Vec::new();
        for signature in signatures {
            let text = of(signature);
            match counts.iter_mut().find(|(known, _)| known == text) {
                Some((_, count)) => *count += signature.commits,
                None => counts.push((Arc::clone(text), signature.commits)),
            }
        }
        counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        counts.into_iter().map(|(text, _)| text)
    };
    Some(Person {
        name: ranked(|signature| &signature.name).next()?,
        emails: ranked(|signature| &signature.email).collect(),
        is_bot: signatures.iter().any(|signature| is_bot(signature)),
        example: signatures.first()?.example.clone(),
    })
}

fn is_bot(signature: &Signature) -> bool {
    let name = signature.name.to_lowercase();
    let email = signature.email.to_lowercase();
    name.contains("[bot]")
        || name.ends_with("-bot")
        || name == "dependabot"
        || email.contains("[bot]")
        || email.starts_with("bot@")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signature(name: &str, email: &str, commits: usize) -> Signature {
        Signature {
            name: name.into(),
            email: email.into(),
            commits,
            example: CommitId::parse(format!("{commits:040x}")).unwrap(),
        }
    }

    #[test]
    fn who_shares_a_name_or_an_address_is_one_person() {
        let (people, places) = unite(&[
            signature("Ada", "ada@new", 1),
            signature("root", "root@a", 1),
            signature("Grace", "grace@a", 2),
            signature("Ada L.", "ada@old", 5),
            // Joins both of Ada, although it comes late.
            signature("ada", "ADA@old", 2),
            signature("root", "root@b", 1),
            signature("dependabot[bot]", "x@y", 1),
        ]);
        assert_eq!(places, [0, 1, 2, 0, 0, 3, 4]);
        assert_eq!(&*people[0].name, "Ada L.");
        assert_eq!(people[0].email(), "ada@old");
        assert_eq!(people[0].example, signature("", "", 1).example);
        let bots: Vec<_> = people.iter().map(|person| person.is_bot).collect();
        assert_eq!(bots, [false, false, false, false, true]);
    }
}
