// sovereign-rust/v1 {"id":"domain.scheduler.edf","purpose":"Own bounded deterministic earliest-deadline-first selection over simulation-owned active jobs."}

//! Bounded earliest-deadline-first selection.
//!
//! D08 selects from D14-owned active-job state only. It does not own readiness
//! membership, allocate a queue, or use storage position as scheduling priority.

use super::policy::compare_edf;
use crate::simulation::{ActiveState, Job};

/// Selects the highest-priority runnable job under earliest-deadline-first ordering.
///
/// Completed jobs remain owned by simulation state until removed, but they are
/// not runnable and therefore do not participate in EDF selection.
pub(crate) fn select_earliest_deadline<'state>(
    state: &'state ActiveState<'_, '_>,
) -> Option<&'state Job> {
    state
        .iter()
        .filter(|job| !job.is_complete())
        .min_by(|left, right| {
            compare_edf(
                left.absolute_deadline(),
                left.task_id(),
                right.absolute_deadline(),
                right.task_id(),
            )
        })
}

const _: for<'state, 'scratch, 'tasks> fn(
    &'state ActiveState<'scratch, 'tasks>,
) -> Option<&'state Job> = select_earliest_deadline;

#[cfg(test)]
mod tests {
    use super::select_earliest_deadline;
    use crate::simulation::{ActiveState, Job};
    use crate::{Duration, Instant, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};

    #[derive(Debug)]
    enum FixtureError {
        Deadline,
        Limit,
        State,
        Task,
        TaskSet,
        Time,
    }

    fn task(id: u32, relative_deadline: u64) -> Result<TaskParameters, FixtureError> {
        let deadline = RelativeDeadline::new(Duration::from_ticks(relative_deadline))
            .map_err(|_| FixtureError::Deadline)?;
        TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(1),
            Duration::from_ticks(16),
            deadline,
        )
        .map_err(|_| FixtureError::Task)
    }

    fn task_set(tasks: &[TaskParameters]) -> Result<TaskSet<'_>, FixtureError> {
        let limit = Limit::new(32).map_err(|_| FixtureError::Limit)?;
        TaskSet::new(tasks, limit).map_err(|_| FixtureError::TaskSet)
    }

    fn fixture_job(id: u32, release: u64, relative_deadline: u64) -> Result<Job, FixtureError> {
        let parameters = task(id, relative_deadline)?;
        Job::from_task_release(&parameters, Instant::from_ticks(release))
            .map_err(|_| FixtureError::Time)
    }

    fn admit(state: &mut ActiveState<'_, '_>, job: Job) -> Result<(), FixtureError> {
        state.admit(job).map_err(|_| FixtureError::State)
    }

    fn selected_id_for_three(
        first: (u32, u64, u64),
        second: (u32, u64, u64),
        third: (u32, u64, u64),
    ) -> Result<Option<TaskId>, FixtureError> {
        let listed = [
            task(first.0, first.2)?,
            task(second.0, second.2)?,
            task(third.0, third.2)?,
        ];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 3];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        admit(&mut state, fixture_job(first.0, first.1, first.2)?)?;
        admit(&mut state, fixture_job(second.0, second.1, second.2)?)?;
        admit(&mut state, fixture_job(third.0, third.1, third.2)?)?;
        Ok(select_earliest_deadline(&state).map(Job::task_id))
    }

    #[test]
    fn t_d08_edf_001_empty_active_state_returns_none() -> Result<(), FixtureError> {
        let listed: [TaskParameters; 0] = [];
        let set = task_set(&listed)?;
        let mut scratch: [Option<Job>; 0] = [];
        let state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        assert!(select_earliest_deadline(&state).is_none());
        Ok(())
    }

    #[test]
    fn t_d08_edf_002_earlier_absolute_deadline_dominates_task_id_and_release()
    -> Result<(), FixtureError> {
        let listed = [task(9, 3)?, task(1, 8)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 2];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        admit(&mut state, fixture_job(9, 4, 3)?)?;
        admit(&mut state, fixture_job(1, 0, 8)?)?;

        let selected = select_earliest_deadline(&state);
        assert_eq!(selected.map(Job::task_id), Some(TaskId::from_raw(9)));
        assert_eq!(
            selected.map(Job::absolute_deadline),
            Some(Instant::from_ticks(7))
        );
        Ok(())
    }

    #[test]
    fn t_d08_edf_003_equal_absolute_deadline_uses_lower_task_id_not_release()
    -> Result<(), FixtureError> {
        let listed = [task(7, 3)?, task(2, 5)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 2];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        admit(&mut state, fixture_job(7, 2, 3)?)?;
        admit(&mut state, fixture_job(2, 0, 5)?)?;

        let selected = select_earliest_deadline(&state);
        assert_eq!(selected.map(Job::task_id), Some(TaskId::from_raw(2)));
        assert_eq!(
            selected.map(Job::absolute_deadline),
            Some(Instant::from_ticks(5))
        );
        Ok(())
    }

    #[test]
    fn t_d08_edf_004_completed_earliest_deadline_is_ignored() -> Result<(), FixtureError> {
        let listed = [task(1, 3)?, task(9, 7)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 2];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        let mut completed = fixture_job(1, 0, 3)?;
        assert_eq!(completed.execute(Duration::from_ticks(1)), Ok(()));
        assert!(completed.is_complete());
        admit(&mut state, completed)?;
        admit(&mut state, fixture_job(9, 0, 7)?)?;

        let selected = select_earliest_deadline(&state);
        assert_eq!(selected.map(Job::task_id), Some(TaskId::from_raw(9)));
        assert_eq!(
            selected.map(Job::absolute_deadline),
            Some(Instant::from_ticks(7))
        );
        Ok(())
    }

    #[test]
    fn t_d08_edf_005_admission_permutation_invariance() -> Result<(), FixtureError> {
        let a = (3_u32, 0_u64, 4_u64);
        let b = (9_u32, 0_u64, 2_u64);
        let c = (1_u32, 0_u64, 2_u64);
        let expected = Some(TaskId::from_raw(1));

        assert_eq!(selected_id_for_three(a, b, c)?, expected);
        assert_eq!(selected_id_for_three(a, c, b)?, expected);
        assert_eq!(selected_id_for_three(b, a, c)?, expected);
        assert_eq!(selected_id_for_three(b, c, a)?, expected);
        assert_eq!(selected_id_for_three(c, a, b)?, expected);
        assert_eq!(selected_id_for_three(c, b, a)?, expected);
        Ok(())
    }

    #[test]
    fn t_d08_edf_006_repeatability() -> Result<(), FixtureError> {
        let listed = [task(3, 4)?, task(9, 2)?, task(1, 2)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 3];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        admit(&mut state, fixture_job(3, 0, 4)?)?;
        admit(&mut state, fixture_job(9, 0, 2)?)?;
        admit(&mut state, fixture_job(1, 0, 2)?)?;

        let first = select_earliest_deadline(&state).map(Job::task_id);
        let second = select_earliest_deadline(&state).map(Job::task_id);
        let third = select_earliest_deadline(&state).map(Job::task_id);
        assert_eq!(first, Some(TaskId::from_raw(1)));
        assert_eq!(second, first);
        assert_eq!(third, first);
        Ok(())
    }
}
