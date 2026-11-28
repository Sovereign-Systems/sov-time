// sovereign-rust/v1 {"id":"domain.scheduler.deadline_monotonic","purpose":"Own bounded deterministic deadline-monotonic selection over simulation-owned active jobs."}

//! Bounded deadline-monotonic selection.
//!
//! D10 selects from D14-owned canonical task/job state through the D09
//! read-only pair iterator. It does not own readiness membership, allocate a
//! queue, cache task metadata, or use period, release order, absolute deadline,
//! or storage position as fixed priority.

use super::policy::compare_deadline_monotonic;
use crate::simulation::{ActiveState, Job};

/// Selects the highest-priority runnable job under deadline-monotonic ordering.
pub(crate) fn select_deadline_monotonic<'state>(
    state: &'state ActiveState<'_, '_>,
) -> Option<&'state Job> {
    state
        .iter_with_tasks()
        .filter(|(_, job)| !job.is_complete())
        .min_by(|(left_task, left_job), (right_task, right_job)| {
            compare_deadline_monotonic(
                left_task.deadline(),
                left_job.task_id(),
                right_task.deadline(),
                right_job.task_id(),
            )
        })
        .map(|(_, job)| job)
}

const _: for<'state, 'scratch, 'tasks> fn(
    &'state ActiveState<'scratch, 'tasks>,
) -> Option<&'state Job> = select_deadline_monotonic;

#[cfg(test)]
mod tests {
    use super::select_deadline_monotonic;
    use crate::simulation::{ActiveState, Job};
    use crate::{Duration, Instant, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};

    #[derive(Debug)]
    enum FixtureError {
        Deadline,
        Limit,
        State,
        Task,
        TaskSet,
    }

    fn task(
        id: u32,
        execution: u64,
        period: u64,
        deadline: u64,
    ) -> Result<TaskParameters, FixtureError> {
        let relative_deadline = RelativeDeadline::new(Duration::from_ticks(deadline))
            .map_err(|_| FixtureError::Deadline)?;
        TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(execution),
            Duration::from_ticks(period),
            relative_deadline,
        )
        .map_err(|_| FixtureError::Task)
    }

    fn task_set(tasks: &[TaskParameters]) -> Result<TaskSet<'_>, FixtureError> {
        let limit = Limit::new(32).map_err(|_| FixtureError::Limit)?;
        TaskSet::new(tasks, limit).map_err(|_| FixtureError::TaskSet)
    }

    #[test]
    fn t_d10_dm_001_empty_state_returns_none() -> Result<(), FixtureError> {
        let listed: [TaskParameters; 0] = [];
        let set = task_set(&listed)?;
        let mut scratch: [Option<Job>; 0] = [];
        let state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert!(select_deadline_monotonic(&state).is_none());
        Ok(())
    }

    #[test]
    fn t_d10_dm_002_shorter_relative_deadline_dominates_taskid_release_absolute_deadline_and_period()
    -> Result<(), FixtureError> {
        let listed = [task(9, 1, 10, 4)?, task(1, 1, 6, 5)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 2];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        state
            .admit_release(TaskId::from_raw(9), Instant::from_ticks(5))
            .map_err(|_| FixtureError::State)?;
        state
            .admit_release(TaskId::from_raw(1), Instant::ZERO)
            .map_err(|_| FixtureError::State)?;

        let selected = select_deadline_monotonic(&state);
        assert_eq!(selected.map(Job::task_id), Some(TaskId::from_raw(9)));
        assert_eq!(
            selected.map(Job::absolute_deadline),
            Some(Instant::from_ticks(9))
        );
        Ok(())
    }

    #[test]
    fn t_d10_dm_003_equal_relative_deadline_lower_taskid_wins() -> Result<(), FixtureError> {
        let listed = [task(7, 1, 5, 4)?, task(2, 1, 9, 4)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 2];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        state
            .admit_release(TaskId::from_raw(7), Instant::ZERO)
            .map_err(|_| FixtureError::State)?;
        state
            .admit_release(TaskId::from_raw(2), Instant::from_ticks(5))
            .map_err(|_| FixtureError::State)?;

        let selected = select_deadline_monotonic(&state);
        assert_eq!(selected.map(Job::task_id), Some(TaskId::from_raw(2)));
        assert_eq!(
            selected.map(Job::absolute_deadline),
            Some(Instant::from_ticks(9))
        );
        Ok(())
    }

    #[test]
    fn t_d10_dm_004_completed_shortest_deadline_job_is_ignored() -> Result<(), FixtureError> {
        let listed = [task(1, 1, 3, 2)?, task(9, 1, 7, 6)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 2];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        state
            .admit_release(TaskId::from_raw(1), Instant::ZERO)
            .map_err(|_| FixtureError::State)?;
        state
            .admit_release(TaskId::from_raw(9), Instant::ZERO)
            .map_err(|_| FixtureError::State)?;
        state
            .execute(TaskId::from_raw(1), Duration::from_ticks(1))
            .map_err(|_| FixtureError::State)?;

        assert!(state.get(TaskId::from_raw(1)).is_some_and(Job::is_complete));
        assert_eq!(
            select_deadline_monotonic(&state).map(Job::task_id),
            Some(TaskId::from_raw(9))
        );
        Ok(())
    }

    #[test]
    fn t_d10_dm_005_admission_order_invariance() -> Result<(), FixtureError> {
        let listed = [task(3, 1, 7, 6)?, task(9, 1, 5, 3)?, task(1, 1, 8, 3)?];
        let set = task_set(&listed)?;
        let mut first_scratch = [const { None }; 3];
        let mut second_scratch = [const { None }; 3];
        let mut first =
            ActiveState::new(&mut first_scratch, &set).map_err(|_| FixtureError::State)?;
        let mut second =
            ActiveState::new(&mut second_scratch, &set).map_err(|_| FixtureError::State)?;

        first
            .admit_release(TaskId::from_raw(3), Instant::from_ticks(1))
            .map_err(|_| FixtureError::State)?;
        first
            .admit_release(TaskId::from_raw(9), Instant::from_ticks(2))
            .map_err(|_| FixtureError::State)?;
        first
            .admit_release(TaskId::from_raw(1), Instant::from_ticks(3))
            .map_err(|_| FixtureError::State)?;

        second
            .admit_release(TaskId::from_raw(1), Instant::from_ticks(3))
            .map_err(|_| FixtureError::State)?;
        second
            .admit_release(TaskId::from_raw(3), Instant::from_ticks(1))
            .map_err(|_| FixtureError::State)?;
        second
            .admit_release(TaskId::from_raw(9), Instant::from_ticks(2))
            .map_err(|_| FixtureError::State)?;

        assert_eq!(
            select_deadline_monotonic(&first).map(Job::task_id),
            select_deadline_monotonic(&second).map(Job::task_id)
        );
        assert_eq!(
            select_deadline_monotonic(&first).map(Job::task_id),
            Some(TaskId::from_raw(1))
        );
        Ok(())
    }

    #[test]
    fn t_d10_dm_006_taskset_storage_permutation_invariance() -> Result<(), FixtureError> {
        let first_tasks = [task(3, 1, 7, 6)?, task(9, 1, 5, 3)?, task(1, 1, 8, 3)?];
        let second_tasks = [task(1, 1, 8, 3)?, task(3, 1, 7, 6)?, task(9, 1, 5, 3)?];
        let first_set = task_set(&first_tasks)?;
        let second_set = task_set(&second_tasks)?;
        let mut first_scratch = [const { None }; 3];
        let mut second_scratch = [const { None }; 3];
        let mut first =
            ActiveState::new(&mut first_scratch, &first_set).map_err(|_| FixtureError::State)?;
        let mut second =
            ActiveState::new(&mut second_scratch, &second_set).map_err(|_| FixtureError::State)?;

        for id in [3_u32, 9_u32, 1_u32] {
            first
                .admit_release(TaskId::from_raw(id), Instant::ZERO)
                .map_err(|_| FixtureError::State)?;
        }
        for id in [1_u32, 3_u32, 9_u32] {
            second
                .admit_release(TaskId::from_raw(id), Instant::ZERO)
                .map_err(|_| FixtureError::State)?;
        }

        assert_eq!(
            select_deadline_monotonic(&first).map(Job::task_id),
            Some(TaskId::from_raw(1))
        );
        assert_eq!(
            select_deadline_monotonic(&second).map(Job::task_id),
            Some(TaskId::from_raw(1))
        );
        Ok(())
    }

    #[test]
    fn t_d10_dm_007_repeatability() -> Result<(), FixtureError> {
        let listed = [task(3, 1, 7, 6)?, task(9, 1, 5, 3)?, task(1, 1, 8, 3)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 3];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        for id in [3_u32, 9_u32, 1_u32] {
            state
                .admit_release(TaskId::from_raw(id), Instant::ZERO)
                .map_err(|_| FixtureError::State)?;
        }

        let first = select_deadline_monotonic(&state).map(Job::task_id);
        let second = select_deadline_monotonic(&state).map(Job::task_id);
        let third = select_deadline_monotonic(&state).map(Job::task_id);
        assert_eq!(first, Some(TaskId::from_raw(1)));
        assert_eq!(second, first);
        assert_eq!(third, first);
        Ok(())
    }

    const _: for<'state, 'scratch, 'tasks> fn(
        &'state ActiveState<'scratch, 'tasks>,
    ) -> Option<&'state Job> = select_deadline_monotonic;
}
