//! [`Activity`]: all running jobs in one line, for places with little room.

use super::TransferModel;

/// What is running.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    /// What is done, or how many things are.
    pub words: String,
    /// The finished part, from 0 to 1. `None` while nobody can know.
    pub part: Option<f32>,
}

impl TransferModel {
    /// The jobs that take long enough to be worth showing. `None` without any.
    #[must_use]
    pub fn activity(&self) -> Option<Activity> {
        let jobs: Vec<_> = self.jobs.iter().filter(|job| job.visible).collect();
        let words = match jobs.as_slice() {
            [] => return None,
            [job] => job.title.doing.clone(),
            jobs => format!("{} jobs", jobs.len()),
        };
        let parts = jobs.iter().map(|job| job.progress.as_ref()?.part());
        Some(Activity {
            words,
            part: together(parts),
        })
    }
}

/// The part of all jobs, each of which counts the same. Unknown if one of them is.
fn together(parts: impl Iterator<Item = Option<f32>>) -> Option<f32> {
    let parts: Vec<f32> = parts.collect::<Option<_>>()?;
    #[expect(clippy::cast_precision_loss, reason = "nobody runs millions of jobs")]
    let count = parts.len() as f32;
    (count > 0.0).then(|| parts.iter().sum::<f32>() / count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_count_the_same_and_one_unknown_hides_the_rest() {
        assert_eq!(together([Some(0.5), Some(1.0)].into_iter()), Some(0.75));
        assert_eq!(together([Some(0.5), None].into_iter()), None);
        assert_eq!(together(std::iter::empty()), None);
    }
}
