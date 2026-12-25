//! [`Records`]: commits out of chunks that end anywhere.

use super::Commit;
use super::commit::FIELDS;
use crate::GitError;

/// What has arrived and is not a whole commit yet. Each field ends with NUL.
#[derive(Debug, Default)]
pub(super) struct Records(Vec<u8>);

impl Records {
    /// Takes a chunk, and hands over every commit that it completes.
    pub(super) fn push(
        &mut self,
        chunk: &[u8],
        mut take: impl FnMut(Commit),
    ) -> Result<(), GitError> {
        self.0.extend_from_slice(chunk);
        let mut rest = &self.0[..];
        while let Some((fields, after)) = split(rest) {
            take(Commit::parse(fields).ok_or(GitError::Misunderstood)?);
            rest = after;
        }
        let read = self.0.len() - rest.len();
        self.0.drain(..read);
        Ok(())
    }

    /// Fails if git stopped within a commit.
    pub(super) fn finish(&self) -> Result<(), GitError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(GitError::Misunderstood)
        }
    }
}

fn split(bytes: &[u8]) -> Option<([&[u8]; FIELDS], &[u8])> {
    let mut fields: [&[u8]; FIELDS] = [&[]; FIELDS];
    let mut rest = bytes;
    for field in &mut fields {
        let end = rest.iter().position(|byte| *byte == 0)?;
        (*field, rest) = (&rest[..end], &rest[end + 1..]);
    }
    Some((fields, rest))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn answer(count: usize) -> Vec<u8> {
        let commit = |number: usize| {
            format!(
                "{number:040x}\0{:040x}\0Ada\x007\0Subject {number}\0\0",
                number + 1
            )
        };
        (0..count)
            .flat_map(|number| commit(number).into_bytes())
            .collect()
    }

    proptest! {
        #[test]
        fn chunks_may_end_anywhere(size in 1_usize..200) {
            let mut records = Records::default();
            let mut subjects = Vec::new();
            for chunk in answer(5).chunks(size) {
                let read = records.push(chunk, |commit| subjects.push(commit.subject.to_string()));
                prop_assert!(read.is_ok());
            }
            prop_assert!(records.finish().is_ok());
            let wanted: Vec<_> = (0..5).map(|number| format!("Subject {number}")).collect();
            prop_assert_eq!(subjects, wanted);
        }
    }

    #[test]
    fn half_a_commit_is_noticed() {
        let mut records = Records::default();
        let answer = answer(1);
        records
            .push(&answer[..answer.len() - 1], |_| panic!("too early"))
            .unwrap();
        assert!(records.finish().is_err());
        let broken = b"not an id\0\0\x00\0\0\0";
        assert!(Records::default().push(broken, |_| {}).is_err());
    }
}
