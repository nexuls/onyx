//! [`Capacity`]: how full a volume is.
//!
//! Operating systems report total and free space as separate numbers, and some
//! virtual file systems report zero or contradictory ones. Parsing them together
//! means a capacity bar can never divide by zero or draw past its end.

use std::num::NonZeroU64;

use crate::ByteSize;

/// The size of a volume and how much of it is used. Used never exceeds total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
    total: NonZeroU64,
    used: u64,
}

/// Why the reported numbers make no sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CapacityError {
    /// Usual for virtual file systems, which have no size to show.
    #[error("the volume reports no size")]
    NoSize,
    /// More free space than space.
    #[error("the volume reports more free space than its size")]
    FreeExceedsTotal,
}

impl Capacity {
    /// Parses the numbers an operating system reports.
    ///
    /// # Errors
    ///
    /// Fails when the total is zero, or smaller than the free space.
    pub fn parse(total: ByteSize, free: ByteSize) -> Result<Self, CapacityError> {
        let total = NonZeroU64::new(total.bytes()).ok_or(CapacityError::NoSize)?;
        let used = total
            .get()
            .checked_sub(free.bytes())
            .ok_or(CapacityError::FreeExceedsTotal)?;
        Ok(Self { total, used })
    }

    /// The size of the volume.
    #[must_use]
    pub fn total(self) -> ByteSize {
        ByteSize::new(self.total.get())
    }

    /// The space still free.
    #[must_use]
    pub fn free(self) -> ByteSize {
        ByteSize::new(self.total.get() - self.used)
    }

    /// The space that is taken.
    #[must_use]
    pub const fn used(self) -> ByteSize {
        ByteSize::new(self.used)
    }

    /// The used share in whole percent, rounded down so that only a volume with
    /// no space left reads 100.
    #[must_use]
    pub fn used_percent(self) -> u8 {
        let percent = u128::from(self.used) * 100 / u128::from(self.total.get());
        u8::try_from(percent).unwrap_or(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capacity(total: u64, free: u64) -> Result<Capacity, CapacityError> {
        Capacity::parse(ByteSize::new(total), ByteSize::new(free))
    }

    #[test]
    fn contradictory_reports_are_refused() {
        assert_eq!(capacity(0, 0), Err(CapacityError::NoSize));
        assert_eq!(capacity(10, 11), Err(CapacityError::FreeExceedsTotal));
    }

    #[test]
    fn only_a_full_volume_reads_one_hundred_percent() {
        assert_eq!(capacity(1000, 1).unwrap().used_percent(), 99);
        assert_eq!(capacity(1000, 0).unwrap().used_percent(), 100);
        assert_eq!(capacity(u64::MAX, 0).unwrap().used_percent(), 100);
    }

    #[test]
    fn free_space_is_what_was_reported() {
        assert_eq!(capacity(1000, 250).unwrap().free(), ByteSize::new(250));
    }
}
