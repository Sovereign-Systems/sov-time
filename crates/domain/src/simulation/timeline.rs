// sovereign-rust/v1 {"id":"domain.simulation.timeline","purpose":"Own bounded caller-provided processor-occupancy timeline writing semantics."}

//! Bounded simulation timeline values and writer.

use core::convert::TryFrom;

use crate::{Instant, TaskId};

const MAX_TIMELINE_SEGMENTS: u32 = 16_384;

/// Processor occupancy represented by one timeline segment.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum ProcessorState {
    /// No task executes during the interval.
    Idle,
    /// The identified task executes during the interval.
    Running(TaskId),
}

/// One nonempty half-open processor-occupancy interval.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) struct TimelineSegment {
    start: Instant,
    end: Instant,
    state: ProcessorState,
}

impl TimelineSegment {
    /// Returns the inclusive segment start instant.
    pub(crate) const fn start(self) -> Instant {
        self.start
    }

    /// Returns the exclusive segment end instant.
    pub(crate) const fn end(self) -> Instant {
        self.end
    }

    /// Returns the exact processor state represented by this segment.
    pub(crate) const fn state(self) -> ProcessorState {
        self.state
    }
}

/// Failure returned by bounded timeline construction or append transitions.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum TimelineError {
    /// Caller-provided timeline capacity is outside the owner-bound range.
    CapacityOutOfRange,
    /// A new segment is required but no free logical slot remains.
    CapacityExhausted,
    /// A requested segment is empty or reversed.
    InvalidInterval {
        /// Requested start.
        start: Instant,
        /// Requested end.
        end: Instant,
    },
    /// A requested segment does not begin at current committed coverage.
    NonContiguous {
        /// Exact next start required by committed coverage.
        expected_start: Instant,
        /// Requested start.
        actual_start: Instant,
    },
    /// Fixed-width logical indexing could not be converted to the target index type.
    IndexConversionFailure,
    /// Internal logical length and caller storage disagree.
    StorageInvariant,
}

/// Prepared append/merge mutation whose commit path is assignment-only.
pub(in crate::simulation) enum PreparedTimelineAppend<'a> {
    /// Extend the final equal-state segment.
    Merge {
        slot: &'a mut Option<TimelineSegment>,
        merged: TimelineSegment,
        covered_until: &'a mut Instant,
    },
    /// Write one new logical segment.
    Push {
        slot: &'a mut Option<TimelineSegment>,
        segment: TimelineSegment,
        len: &'a mut u32,
        next_len: u32,
        covered_until: &'a mut Instant,
    },
}

impl PreparedTimelineAppend<'_> {
    /// Commits one fully prevalidated timeline mutation without fallible work.
    pub(in crate::simulation) fn commit(self) {
        match self {
            Self::Merge {
                slot,
                merged,
                covered_until,
            } => {
                *slot = Some(merged);
                *covered_until = merged.end;
            }
            Self::Push {
                slot,
                segment,
                len,
                next_len,
                covered_until,
            } => {
                *slot = Some(segment);
                *len = next_len;
                *covered_until = segment.end;
            }
        }
    }
}

/// Bounded caller-storage timeline writer with atomic append semantics.
pub(crate) struct TimelineWriter<'a> {
    slots: &'a mut [Option<TimelineSegment>],
    len: u32,
    covered_until: Instant,
}

impl<'a> TimelineWriter<'a> {
    /// Creates an empty logical timeline over validated caller storage.
    pub(crate) fn new(slots: &'a mut [Option<TimelineSegment>]) -> Result<Self, TimelineError> {
        let capacity = u32::try_from(slots.len()).map_err(|_| TimelineError::CapacityOutOfRange)?;
        if capacity == 0 || capacity > MAX_TIMELINE_SEGMENTS {
            return Err(TimelineError::CapacityOutOfRange);
        }

        Ok(Self {
            slots,
            len: 0,
            covered_until: Instant::ZERO,
        })
    }

    /// Returns the exact logical number of committed segments.
    pub(crate) const fn len(&self) -> u32 {
        self.len
    }

    /// Returns the exact instant through which timeline coverage is committed.
    pub(crate) const fn covered_until(&self) -> Instant {
        self.covered_until
    }

    /// Returns one committed logical segment by fixed-width index.
    pub(crate) fn segment(&self, index: u32) -> Option<&TimelineSegment> {
        if index >= self.len {
            return None;
        }

        let Ok(index) = usize::try_from(index) else {
            return None;
        };
        self.slots.get(index).and_then(Option::as_ref)
    }

    /// Preflights an exact contiguous append without mutating timeline state.
    pub(in crate::simulation) fn prepare_append(
        &mut self,
        start: Instant,
        end: Instant,
        state: ProcessorState,
    ) -> Result<PreparedTimelineAppend<'_>, TimelineError> {
        if start >= end {
            return Err(TimelineError::InvalidInterval { start, end });
        }
        if start != self.covered_until {
            return Err(TimelineError::NonContiguous {
                expected_start: self.covered_until,
                actual_start: start,
            });
        }

        let segment = TimelineSegment { start, end, state };

        if let Some(last_index) = self.len.checked_sub(1)
            && let Some(last) = self.segment(last_index).copied()
            && last.state == state
        {
            let index =
                usize::try_from(last_index).map_err(|_| TimelineError::IndexConversionFailure)?;
            let slot = self
                .slots
                .get_mut(index)
                .ok_or(TimelineError::StorageInvariant)?;
            let merged = TimelineSegment {
                start: last.start,
                end,
                state,
            };
            return Ok(PreparedTimelineAppend::Merge {
                slot,
                merged,
                covered_until: &mut self.covered_until,
            });
        }

        let capacity =
            u32::try_from(self.slots.len()).map_err(|_| TimelineError::IndexConversionFailure)?;
        if self.len >= capacity {
            return Err(TimelineError::CapacityExhausted);
        }

        let next_len = self
            .len
            .checked_add(1)
            .ok_or(TimelineError::StorageInvariant)?;
        let index = usize::try_from(self.len).map_err(|_| TimelineError::IndexConversionFailure)?;
        let slot = self
            .slots
            .get_mut(index)
            .ok_or(TimelineError::StorageInvariant)?;

        Ok(PreparedTimelineAppend::Push {
            slot,
            segment,
            len: &mut self.len,
            next_len,
            covered_until: &mut self.covered_until,
        })
    }

    /// Appends or merges one exact contiguous processor-occupancy interval.
    pub(crate) fn append(
        &mut self,
        start: Instant,
        end: Instant,
        state: ProcessorState,
    ) -> Result<(), TimelineError> {
        self.prepare_append(start, end, state)?.commit();
        Ok(())
    }
}

const _: ProcessorState = ProcessorState::Idle;
const _: fn(TaskId) -> ProcessorState = ProcessorState::Running;
const _: fn(TimelineSegment) -> Instant = TimelineSegment::start;
const _: fn(TimelineSegment) -> Instant = TimelineSegment::end;
const _: fn(TimelineSegment) -> ProcessorState = TimelineSegment::state;

fn bind_timeline_writer_contract(
    slots: &mut [Option<TimelineSegment>],
    state: ProcessorState,
) -> Result<(), TimelineError> {
    let mut writer = TimelineWriter::new(slots)?;
    let _ = writer.len();
    let _ = writer.covered_until();
    let _ = writer.segment(0);
    writer.append(Instant::ZERO, Instant::from_ticks(1), state)
}

const _: fn(&mut [Option<TimelineSegment>], ProcessorState) -> Result<(), TimelineError> =
    bind_timeline_writer_contract;

#[cfg(test)]
mod tests {
    use super::{ProcessorState, TimelineError, TimelineWriter};
    use crate::{Instant, TaskId};

    #[test]
    fn t_d15_tl_001_first_segment_preserves_exact_half_open_bounds() {
        let mut scratch = [None; 2];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(Instant::ZERO, Instant::from_ticks(3), ProcessorState::Idle,),
                Ok(())
            );
            assert_eq!(writer.len(), 1);
            assert_eq!(writer.covered_until(), Instant::from_ticks(3));

            let first = writer.segment(0);
            assert_eq!(first.map(|segment| segment.start()), Some(Instant::ZERO));
            assert_eq!(
                first.map(|segment| segment.end()),
                Some(Instant::from_ticks(3))
            );
            assert_eq!(
                first.map(|segment| segment.state()),
                Some(ProcessorState::Idle)
            );
        }
    }

    #[test]
    fn t_d15_tl_002_adjacent_same_state_merges_without_new_slot() {
        let mut scratch = [None; 1];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(Instant::ZERO, Instant::from_ticks(2), ProcessorState::Idle,),
                Ok(())
            );
            assert_eq!(
                writer.append(
                    Instant::from_ticks(2),
                    Instant::from_ticks(5),
                    ProcessorState::Idle,
                ),
                Ok(())
            );
            assert_eq!(writer.len(), 1);
            assert_eq!(writer.covered_until(), Instant::from_ticks(5));
            assert_eq!(
                writer.segment(0).map(|segment| segment.end()),
                Some(Instant::from_ticks(5))
            );
        }
    }

    #[test]
    fn t_d15_tl_003_state_change_creates_new_segment() {
        let mut scratch = [None; 2];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(Instant::ZERO, Instant::from_ticks(2), ProcessorState::Idle,),
                Ok(())
            );
            assert_eq!(
                writer.append(
                    Instant::from_ticks(2),
                    Instant::from_ticks(4),
                    ProcessorState::Running(TaskId::from_raw(7)),
                ),
                Ok(())
            );
            assert_eq!(writer.len(), 2);
            assert_eq!(
                writer.segment(1).map(|segment| segment.state()),
                Some(ProcessorState::Running(TaskId::from_raw(7)))
            );
        }
    }

    #[test]
    fn t_d15_tl_004_full_buffer_merge_succeeds_but_new_segment_fails_atomically() {
        let mut scratch = [None; 1];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(Instant::ZERO, Instant::from_ticks(2), ProcessorState::Idle,),
                Ok(())
            );
            assert_eq!(
                writer.append(
                    Instant::from_ticks(2),
                    Instant::from_ticks(3),
                    ProcessorState::Idle,
                ),
                Ok(())
            );

            let before_len = writer.len();
            let before_covered = writer.covered_until();
            let before_segment = writer.segment(0).copied();

            assert_eq!(
                writer.append(
                    Instant::from_ticks(3),
                    Instant::from_ticks(4),
                    ProcessorState::Running(TaskId::from_raw(1)),
                ),
                Err(TimelineError::CapacityExhausted)
            );
            assert_eq!(writer.len(), before_len);
            assert_eq!(writer.covered_until(), before_covered);
            assert_eq!(writer.segment(0).copied(), before_segment);
        }
    }

    #[test]
    fn t_d15_tl_005_zero_length_interval_is_rejected_atomically() {
        let mut scratch = [None; 1];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(Instant::ZERO, Instant::ZERO, ProcessorState::Idle),
                Err(TimelineError::InvalidInterval {
                    start: Instant::ZERO,
                    end: Instant::ZERO,
                })
            );
            assert_eq!(writer.len(), 0);
            assert_eq!(writer.covered_until(), Instant::ZERO);
        }
    }

    #[test]
    fn t_d15_tl_006_gap_is_rejected_atomically() {
        let mut scratch = [None; 1];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(
                    Instant::from_ticks(1),
                    Instant::from_ticks(2),
                    ProcessorState::Idle,
                ),
                Err(TimelineError::NonContiguous {
                    expected_start: Instant::ZERO,
                    actual_start: Instant::from_ticks(1),
                })
            );
            assert_eq!(writer.len(), 0);
            assert_eq!(writer.covered_until(), Instant::ZERO);
        }
    }

    #[test]
    fn t_d15_tl_007_overlap_or_out_of_order_is_rejected_atomically() {
        let mut scratch = [None; 2];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert_eq!(
                writer.append(Instant::ZERO, Instant::from_ticks(3), ProcessorState::Idle,),
                Ok(())
            );
            let before = writer.segment(0).copied();

            assert_eq!(
                writer.append(
                    Instant::from_ticks(2),
                    Instant::from_ticks(4),
                    ProcessorState::Running(TaskId::from_raw(9)),
                ),
                Err(TimelineError::NonContiguous {
                    expected_start: Instant::from_ticks(3),
                    actual_start: Instant::from_ticks(2),
                })
            );
            assert_eq!(writer.len(), 1);
            assert_eq!(writer.covered_until(), Instant::from_ticks(3));
            assert_eq!(writer.segment(0).copied(), before);
        }
    }

    #[test]
    fn t_d15_tl_008_out_of_range_capacities_are_rejected() {
        let mut empty: [Option<super::TimelineSegment>; 0] = [];
        assert!(matches!(
            TimelineWriter::new(&mut empty),
            Err(TimelineError::CapacityOutOfRange)
        ));

        let mut too_large = [None; 16_385];
        assert!(matches!(
            TimelineWriter::new(&mut too_large),
            Err(TimelineError::CapacityOutOfRange)
        ));
    }

    #[test]
    fn t_d15_tl_009_minimum_and_maximum_capacities_are_accepted() {
        let mut minimum = [None; 1];
        assert!(TimelineWriter::new(&mut minimum).is_ok());

        let mut maximum = [None; 16_384];
        assert!(TimelineWriter::new(&mut maximum).is_ok());
    }

    #[test]
    fn t_d15_tl_010_segment_access_exposes_only_logical_committed_range() {
        let mut scratch = [None; 3];
        let result = TimelineWriter::new(&mut scratch);
        assert!(result.is_ok());

        if let Ok(mut writer) = result {
            assert!(writer.segment(0).is_none());
            assert_eq!(
                writer.append(Instant::ZERO, Instant::from_ticks(2), ProcessorState::Idle,),
                Ok(())
            );
            assert!(writer.segment(0).is_some());
            assert!(writer.segment(1).is_none());
            assert!(writer.segment(u32::MAX).is_none());
        }
    }
}
