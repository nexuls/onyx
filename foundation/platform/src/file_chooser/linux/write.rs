//! Writes the answer in the form of the portal.

use onyx_core::file_uri;
use zbus::{OwnedVariant, Variant, fdo};

use super::super::{Chosen, Question, Wanted};
use super::Results;
use super::read::written;

pub(super) fn results(question: &Question, chosen: &Chosen) -> fdo::Result<Results> {
    let uris: Vec<String> = chosen.paths.iter().map(file_uri).collect();
    let mut results = vec![("uris", Variant::new(uris))];
    let filter = chosen.filter.and_then(|at| question.filters.get(at));
    if let Some(filter) = filter {
        results.push(("current_filter", written(filter)));
    }
    if !question.choices.is_empty() {
        let choices = question.choices.iter().zip(&chosen.choices);
        let choices = choices.map(|(choice, now)| (choice.id.clone(), now.clone()));
        results.push(("choices", Variant::new(choices.collect::<Vec<_>>())));
    }
    if matches!(question.wanted, Wanted::Files(_) | Wanted::Folders(_)) {
        // Otherwise a program in a sandbox could only read them.
        results.push(("writable", Variant::new(true)));
    }
    let results = results.into_iter().map(|(name, value)| {
        let value = OwnedVariant::try_from(value)?;
        Ok((name.to_owned(), value))
    });
    results.collect()
}
