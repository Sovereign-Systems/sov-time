// sovereign-rust/v1 {"id":"domain.simulation.state","purpose":"Own bounded active-job membership and one-live-job-per-task transitions."}

use super::job::Job;
use crate::TaskId;

const MAX_ACTIVE_JOBS: usize = 32;

/// Failure returned when active-job admission would violate bounded state.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ActiveStateError {
    /// A live job for the same task already exists.
    DuplicateTaskId(TaskId),
    /// The exact owner-bound active-job capacity is already occupied.
    CapacityExceeded,
}

/// Allocation-free active-job membership owned by simulation state.
pub(crate) struct ActiveState {
    slots: [Option<Job>; MAX_ACTIVE_JOBS],
}

impl ActiveState {
    /// Constructs an empty bounded active-job state.
    pub(crate) fn new() -> Self {
        Self {
            slots: [const { None }; MAX_ACTIVE_JOBS],
        }
    }

    /// Returns the number of currently active jobs.
    pub(crate) fn len(&self) -> usize {
        self.iter().count()
    }

    /// Returns whether no active job is admitted.
    pub(crate) fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// Returns the active job for the supplied task identity, if present.
    pub(crate) fn get(&self, task_id: TaskId) -> Option<&Job> {
        self.iter().find(|job| job.task_id() == task_id)
    }

    /// Iterates active jobs without transferring membership ownership.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Job> {
        self.slots.iter().filter_map(Option::as_ref)
    }

    /// Admits one job atomically when identity and capacity constraints permit it.
    pub(crate) fn admit(&mut self, job: Job) -> Result<(), ActiveStateError> {
        let task_id = job.task_id();
        if self.get(task_id).is_some() {
            return Err(ActiveStateError::DuplicateTaskId(task_id));
        }

        let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) else {
            return Err(ActiveStateError::CapacityExceeded);
        };

        *slot = Some(job);
        Ok(())
    }

    /// Removes and returns the active job for the supplied task identity, if present.
    pub(crate) fn remove(&mut self, task_id: TaskId) -> Option<Job> {
        for slot in &mut self.slots {
            let matches = match slot.as_ref() {
                Some(job) => job.task_id() == task_id,
                None => false,
            };
            if matches {
                return slot.take();
            }
        }
        None
    }
}

const _: fn() -> ActiveState = ActiveState::new;
const _: fn(&ActiveState) -> usize = ActiveState::len;
const _: fn(&ActiveState) -> bool = ActiveState::is_empty;
const _: fn(&ActiveState, TaskId) -> Option<&Job> = ActiveState::get;
const _: fn(&mut ActiveState, Job) -> Result<(), ActiveStateError> = ActiveState::admit;
const _: fn(&mut ActiveState, TaskId) -> Option<Job> = ActiveState::remove;

#[cfg(test)]
mod tests {
    use super::{ActiveState, ActiveStateError};
    use crate::simulation::job::Job;
    use crate::{Duration, Instant, RelativeDeadline, TaskId, TaskParameters};

    #[derive(Debug)]
    enum FixtureError {
        Deadline,
        Task,
        Time,
    }

    fn fixture_job(id: u32, release: u64) -> Result<Job, FixtureError> {
        let relative_deadline =
            RelativeDeadline::new(Duration::from_ticks(4)).map_err(|_| FixtureError::Deadline)?;
        let task = TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(1),
            Duration::from_ticks(4),
            relative_deadline,
        )
        .map_err(|_| FixtureError::Task)?;
        Job::from_task_release(&task, Instant::from_ticks(release)).map_err(|_| FixtureError::Time)
    }

    #[test]
    fn t_d14_state_001_duplicate_task_is_rejected_without_mutation() -> Result<(), FixtureError> {
        let mut state = ActiveState::new();
        let first = fixture_job(7, 0)?;
        let duplicate = fixture_job(7, 4)?;

        assert_eq!(state.admit(first), Ok(()));
        assert_eq!(state.len(), 1);
        assert_eq!(
            state.admit(duplicate),
            Err(ActiveStateError::DuplicateTaskId(TaskId::from_raw(7)))
        );
        assert_eq!(state.len(), 1);
        assert!(state.get(TaskId::from_raw(7)).is_some());
        Ok(())
    }

    #[test]
    fn t_d14_state_002_capacity_is_exactly_thirty_two() -> Result<(), FixtureError> {
        let mut state = ActiveState::new();

        for raw in 0_u32..32_u32 {
            let job = fixture_job(raw, 0)?;
            assert_eq!(state.admit(job), Ok(()));
        }

        assert_eq!(state.len(), 32);
        assert_eq!(state.iter().count(), 32);

        let thirty_third = fixture_job(32, 0)?;
        assert_eq!(
            state.admit(thirty_third),
            Err(ActiveStateError::CapacityExceeded)
        );
        assert_eq!(state.len(), 32);
        assert_eq!(state.iter().count(), 32);
        Ok(())
    }

    #[test]
    fn t_d14_state_003_remove_then_successor_admission_preserves_one_live_job_rule()
    -> Result<(), FixtureError> {
        let mut state = ActiveState::new();
        let first = fixture_job(3, 0)?;
        let successor = fixture_job(3, 4)?;

        assert_eq!(state.admit(first), Ok(()));
        assert!(state.remove(TaskId::from_raw(3)).is_some());
        assert!(state.is_empty());

        assert_eq!(state.admit(successor), Ok(()));
        assert_eq!(state.len(), 1);
        assert_eq!(state.iter().count(), 1);
        assert_eq!(
            state.get(TaskId::from_raw(3)).map(Job::release),
            Some(Instant::from_ticks(4))
        );
        Ok(())
    }
}
