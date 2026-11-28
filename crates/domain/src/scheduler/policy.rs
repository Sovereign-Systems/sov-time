// sovereign-rust/v1 {"id":"domain.scheduler.policy","purpose":"Define scheduling-policy identity and deterministic lexicographic ordering keys."}

//! Deterministic scheduling-policy identity and lexicographic ordering.
//!
//! Lower primary keys have higher scheduling priority. [`TaskId`] is used only
//! as the final deterministic tie-break and does not encode stored priority.

use core::cmp::Ordering;

use crate::{Duration, Instant, RelativeDeadline, TaskId};

/// The exact scheduling-policy identities admitted for the SOV-TIME v0.1 domain.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum SchedulingPolicy {
    /// Dynamic priority by earliest absolute deadline.
    EarliestDeadlineFirst,
    /// Fixed priority by shortest period.
    RateMonotonic,
    /// Fixed priority by shortest relative deadline.
    DeadlineMonotonic,
}

/// Compares EDF keys as `(absolute_deadline, TaskId)`.
///
/// [`Ordering::Less`] means the left task has higher scheduling priority.
pub(crate) fn compare_edf(
    left_deadline: Instant,
    left_id: TaskId,
    right_deadline: Instant,
    right_id: TaskId,
) -> Ordering {
    compare_primary_then_task_id(left_deadline, left_id, right_deadline, right_id)
}

/// Compares rate-monotonic keys as `(period, TaskId)`.
///
/// [`Ordering::Less`] means the left task has higher scheduling priority.
pub(crate) fn compare_rate_monotonic(
    left_period: Duration,
    left_id: TaskId,
    right_period: Duration,
    right_id: TaskId,
) -> Ordering {
    compare_primary_then_task_id(left_period, left_id, right_period, right_id)
}

/// Compares deadline-monotonic keys as `(relative_deadline, TaskId)`.
///
/// [`Ordering::Less`] means the left task has higher scheduling priority.
pub(crate) fn compare_deadline_monotonic(
    left_deadline: RelativeDeadline,
    left_id: TaskId,
    right_deadline: RelativeDeadline,
    right_id: TaskId,
) -> Ordering {
    compare_primary_then_task_id(left_deadline, left_id, right_deadline, right_id)
}

fn compare_primary_then_task_id<K: Ord>(
    left_primary: K,
    left_id: TaskId,
    right_primary: K,
    right_id: TaskId,
) -> Ordering {
    match left_primary.cmp(&right_primary) {
        Ordering::Equal => left_id.get().cmp(&right_id.get()),
        ordering => ordering,
    }
}

// Compile-time contract bindings keep the D07 internal vocabulary type-checked
// without exposing a public scheduling API or creating runtime state.
const _: SchedulingPolicy = SchedulingPolicy::EarliestDeadlineFirst;
const _: SchedulingPolicy = SchedulingPolicy::RateMonotonic;
const _: SchedulingPolicy = SchedulingPolicy::DeadlineMonotonic;
const _: fn(Instant, TaskId, Instant, TaskId) -> Ordering = compare_edf;
const _: fn(Duration, TaskId, Duration, TaskId) -> Ordering = compare_rate_monotonic;
const _: fn(RelativeDeadline, TaskId, RelativeDeadline, TaskId) -> Ordering =
    compare_deadline_monotonic;

#[cfg(test)]
mod tests {
    use core::cmp::Ordering;

    use super::{
        SchedulingPolicy, compare_deadline_monotonic, compare_edf, compare_rate_monotonic,
    };
    use crate::{DeadlineError, Duration, Instant, RelativeDeadline, TaskId};

    fn select_three<K: Copy>(
        first: (K, TaskId),
        second: (K, TaskId),
        third: (K, TaskId),
        compare: fn(K, TaskId, K, TaskId) -> Ordering,
    ) -> TaskId {
        let first_best = if compare(first.0, first.1, second.0, second.1).is_gt() {
            second
        } else {
            first
        };

        let best = if compare(first_best.0, first_best.1, third.0, third.1).is_gt() {
            third
        } else {
            first_best
        };

        best.1
    }

    #[test]
    fn policy_identity_has_exact_distinct_v01_choices() {
        assert_ne!(
            SchedulingPolicy::EarliestDeadlineFirst,
            SchedulingPolicy::RateMonotonic
        );
        assert_ne!(
            SchedulingPolicy::RateMonotonic,
            SchedulingPolicy::DeadlineMonotonic
        );
        assert_ne!(
            SchedulingPolicy::DeadlineMonotonic,
            SchedulingPolicy::EarliestDeadlineFirst
        );
    }

    #[test]
    fn t_policy_001_distinct_primary_key_dominates_task_id() -> Result<(), DeadlineError> {
        assert_eq!(
            compare_edf(
                Instant::from_ticks(3),
                TaskId::from_raw(9),
                Instant::from_ticks(7),
                TaskId::from_raw(1),
            ),
            Ordering::Less
        );
        assert_eq!(
            compare_rate_monotonic(
                Duration::from_ticks(4),
                TaskId::from_raw(9),
                Duration::from_ticks(8),
                TaskId::from_raw(1),
            ),
            Ordering::Less
        );
        assert_eq!(
            compare_deadline_monotonic(
                RelativeDeadline::new(Duration::from_ticks(2))?,
                TaskId::from_raw(9),
                RelativeDeadline::new(Duration::from_ticks(5))?,
                TaskId::from_raw(1),
            ),
            Ordering::Less
        );
        Ok(())
    }

    #[test]
    fn t_policy_002_equal_primary_key_uses_lower_task_id() -> Result<(), DeadlineError> {
        assert_eq!(
            compare_edf(
                Instant::from_ticks(5),
                TaskId::from_raw(7),
                Instant::from_ticks(5),
                TaskId::from_raw(2),
            ),
            Ordering::Greater
        );
        assert_eq!(
            compare_rate_monotonic(
                Duration::from_ticks(6),
                TaskId::from_raw(7),
                Duration::from_ticks(6),
                TaskId::from_raw(2),
            ),
            Ordering::Greater
        );
        assert_eq!(
            compare_deadline_monotonic(
                RelativeDeadline::new(Duration::from_ticks(4))?,
                TaskId::from_raw(7),
                RelativeDeadline::new(Duration::from_ticks(4))?,
                TaskId::from_raw(2),
            ),
            Ordering::Greater
        );
        Ok(())
    }

    #[test]
    fn t_policy_003_task_id_is_final_total_tie_break() -> Result<(), DeadlineError> {
        let zero = TaskId::from_raw(0);
        let maximum = TaskId::from_raw(u32::MAX);

        assert_eq!(
            compare_edf(
                Instant::from_ticks(5),
                zero,
                Instant::from_ticks(5),
                maximum,
            ),
            Ordering::Less
        );
        assert_eq!(
            compare_edf(Instant::from_ticks(5), zero, Instant::from_ticks(5), zero),
            Ordering::Equal
        );

        assert_eq!(
            compare_rate_monotonic(
                Duration::from_ticks(6),
                zero,
                Duration::from_ticks(6),
                maximum,
            ),
            Ordering::Less
        );
        assert_eq!(
            compare_rate_monotonic(Duration::from_ticks(6), zero, Duration::from_ticks(6), zero,),
            Ordering::Equal
        );

        let deadline = RelativeDeadline::new(Duration::from_ticks(4))?;
        assert_eq!(
            compare_deadline_monotonic(deadline, zero, deadline, maximum),
            Ordering::Less
        );
        assert_eq!(
            compare_deadline_monotonic(deadline, zero, deadline, zero),
            Ordering::Equal
        );
        Ok(())
    }

    #[test]
    fn t_policy_004_selection_is_invariant_across_all_three_item_permutations()
    -> Result<(), DeadlineError> {
        let expected = TaskId::from_raw(1);

        let edf_a = (Instant::from_ticks(4), TaskId::from_raw(3));
        let edf_b = (Instant::from_ticks(2), TaskId::from_raw(9));
        let edf_c = (Instant::from_ticks(2), TaskId::from_raw(1));
        assert_eq!(select_three(edf_a, edf_b, edf_c, compare_edf), expected);
        assert_eq!(select_three(edf_a, edf_c, edf_b, compare_edf), expected);
        assert_eq!(select_three(edf_b, edf_a, edf_c, compare_edf), expected);
        assert_eq!(select_three(edf_b, edf_c, edf_a, compare_edf), expected);
        assert_eq!(select_three(edf_c, edf_a, edf_b, compare_edf), expected);
        assert_eq!(select_three(edf_c, edf_b, edf_a, compare_edf), expected);

        let rm_a = (Duration::from_ticks(6), TaskId::from_raw(3));
        let rm_b = (Duration::from_ticks(4), TaskId::from_raw(9));
        let rm_c = (Duration::from_ticks(4), TaskId::from_raw(1));
        assert_eq!(
            select_three(rm_a, rm_b, rm_c, compare_rate_monotonic),
            expected
        );
        assert_eq!(
            select_three(rm_a, rm_c, rm_b, compare_rate_monotonic),
            expected
        );
        assert_eq!(
            select_three(rm_b, rm_a, rm_c, compare_rate_monotonic),
            expected
        );
        assert_eq!(
            select_three(rm_b, rm_c, rm_a, compare_rate_monotonic),
            expected
        );
        assert_eq!(
            select_three(rm_c, rm_a, rm_b, compare_rate_monotonic),
            expected
        );
        assert_eq!(
            select_three(rm_c, rm_b, rm_a, compare_rate_monotonic),
            expected
        );

        let dm_a = (
            RelativeDeadline::new(Duration::from_ticks(6))?,
            TaskId::from_raw(3),
        );
        let dm_b = (
            RelativeDeadline::new(Duration::from_ticks(3))?,
            TaskId::from_raw(9),
        );
        let dm_c = (
            RelativeDeadline::new(Duration::from_ticks(3))?,
            TaskId::from_raw(1),
        );
        assert_eq!(
            select_three(dm_a, dm_b, dm_c, compare_deadline_monotonic),
            expected
        );
        assert_eq!(
            select_three(dm_a, dm_c, dm_b, compare_deadline_monotonic),
            expected
        );
        assert_eq!(
            select_three(dm_b, dm_a, dm_c, compare_deadline_monotonic),
            expected
        );
        assert_eq!(
            select_three(dm_b, dm_c, dm_a, compare_deadline_monotonic),
            expected
        );
        assert_eq!(
            select_three(dm_c, dm_a, dm_b, compare_deadline_monotonic),
            expected
        );
        assert_eq!(
            select_three(dm_c, dm_b, dm_a, compare_deadline_monotonic),
            expected
        );

        Ok(())
    }

    #[test]
    fn t_policy_005_repeated_identical_inputs_produce_identical_ordering_trace()
    -> Result<(), DeadlineError> {
        let dm_left = RelativeDeadline::new(Duration::from_ticks(3))?;
        let dm_right = RelativeDeadline::new(Duration::from_ticks(7))?;

        let first = (
            compare_edf(
                Instant::from_ticks(3),
                TaskId::from_raw(9),
                Instant::from_ticks(7),
                TaskId::from_raw(1),
            ),
            compare_rate_monotonic(
                Duration::from_ticks(6),
                TaskId::from_raw(7),
                Duration::from_ticks(6),
                TaskId::from_raw(2),
            ),
            compare_deadline_monotonic(dm_left, TaskId::from_raw(9), dm_right, TaskId::from_raw(1)),
        );

        let second = (
            compare_edf(
                Instant::from_ticks(3),
                TaskId::from_raw(9),
                Instant::from_ticks(7),
                TaskId::from_raw(1),
            ),
            compare_rate_monotonic(
                Duration::from_ticks(6),
                TaskId::from_raw(7),
                Duration::from_ticks(6),
                TaskId::from_raw(2),
            ),
            compare_deadline_monotonic(dm_left, TaskId::from_raw(9), dm_right, TaskId::from_raw(1)),
        );

        assert_eq!(first, second);
        Ok(())
    }
}
