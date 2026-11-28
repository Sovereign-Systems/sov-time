// sovereign-rust/v1 {"id":"domain.simulation.state","purpose":"Own caller-borrowed bounded active-job membership and one-live-job-per-task transitions."}

use super::job::Job;
use crate::{TaskId, TaskParameters, TaskSet};

/// Failure returned when active-job state cannot preserve its bounded mapping.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ActiveStateError {
    /// Caller-provided scratch cannot represent every admitted task.
    ScratchCapacityInsufficient,
    /// A released job does not belong to the validated task set bound to this state.
    UnknownTaskId(TaskId),
    /// A live job for the same task already occupies its task-owned slot.
    DuplicateTaskId(TaskId),
}

/// Allocation-free active-job membership over caller-provided bounded scratch.
///
/// The admitted region contains exactly one slot per validated task. Physical
/// slot position is storage mapping only and never scheduling priority.
pub(crate) struct ActiveState<'scratch, 'tasks> {
    slots: &'scratch mut [Option<Job>],
    tasks: &'tasks [TaskParameters],
}

impl<'scratch, 'tasks> ActiveState<'scratch, 'tasks> {
    /// Binds active-job state to caller scratch and a validated task set.
    ///
    /// Capacity is checked before any scratch mutation. Only the admitted
    /// one-slot-per-task region is initialized; excess caller scratch remains
    /// outside this state and is left unchanged.
    pub(crate) fn new(
        scratch: &'scratch mut [Option<Job>],
        tasks: &TaskSet<'tasks>,
    ) -> Result<Self, ActiveStateError> {
        let task_slice = tasks.tasks();
        let required = task_slice.len();
        let Some(admitted_slots) = scratch.get_mut(..required) else {
            return Err(ActiveStateError::ScratchCapacityInsufficient);
        };

        for slot in admitted_slots.iter_mut() {
            *slot = None;
        }

        Ok(Self {
            slots: admitted_slots,
            tasks: task_slice,
        })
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
        self.tasks
            .iter()
            .zip(self.slots.iter())
            .find_map(|(task, slot)| {
                if task.id() == task_id {
                    slot.as_ref()
                } else {
                    None
                }
            })
    }

    /// Iterates active jobs without transferring membership ownership.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Job> {
        self.slots.iter().filter_map(Option::as_ref)
    }

    /// Admits one job atomically when it belongs to the bound task set and its
    /// task-owned slot is empty.
    pub(crate) fn admit(&mut self, job: Job) -> Result<(), ActiveStateError> {
        let task_id = job.task_id();
        let Some(slot) = self
            .tasks
            .iter()
            .zip(self.slots.iter_mut())
            .find_map(|(task, slot)| {
                if task.id() == task_id {
                    Some(slot)
                } else {
                    None
                }
            })
        else {
            return Err(ActiveStateError::UnknownTaskId(task_id));
        };

        if slot.is_some() {
            return Err(ActiveStateError::DuplicateTaskId(task_id));
        }

        *slot = Some(job);
        Ok(())
    }

    /// Removes and returns the active job for the supplied task identity, if present.
    pub(crate) fn remove(&mut self, task_id: TaskId) -> Option<Job> {
        self.tasks
            .iter()
            .zip(self.slots.iter_mut())
            .find_map(|(task, slot)| {
                if task.id() == task_id {
                    slot.take()
                } else {
                    None
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{ActiveState, ActiveStateError};
    use crate::simulation::job::Job;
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

    fn fixture_task(id: u32) -> Result<TaskParameters, FixtureError> {
        let relative_deadline =
            RelativeDeadline::new(Duration::from_ticks(4)).map_err(|_| FixtureError::Deadline)?;
        TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(1),
            Duration::from_ticks(4),
            relative_deadline,
        )
        .map_err(|_| FixtureError::Task)
    }

    fn task_set(tasks: &[TaskParameters]) -> Result<TaskSet<'_>, FixtureError> {
        let limit = Limit::new(32).map_err(|_| FixtureError::Limit)?;
        TaskSet::new(tasks, limit).map_err(|_| FixtureError::TaskSet)
    }

    fn fixture_job(id: u32, release: u64) -> Result<Job, FixtureError> {
        let task = fixture_task(id)?;
        Job::from_task_release(&task, Instant::from_ticks(release)).map_err(|_| FixtureError::Time)
    }

    #[test]
    fn t_d14_state_001_duplicate_task_is_rejected_without_mutation() -> Result<(), FixtureError> {
        let listed = [fixture_task(7)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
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
    fn t_d14_state_002_owner_maximum_of_thirty_two_maps_to_thirty_two_caller_slots()
    -> Result<(), FixtureError> {
        let listed = [
            fixture_task(0)?,
            fixture_task(1)?,
            fixture_task(2)?,
            fixture_task(3)?,
            fixture_task(4)?,
            fixture_task(5)?,
            fixture_task(6)?,
            fixture_task(7)?,
            fixture_task(8)?,
            fixture_task(9)?,
            fixture_task(10)?,
            fixture_task(11)?,
            fixture_task(12)?,
            fixture_task(13)?,
            fixture_task(14)?,
            fixture_task(15)?,
            fixture_task(16)?,
            fixture_task(17)?,
            fixture_task(18)?,
            fixture_task(19)?,
            fixture_task(20)?,
            fixture_task(21)?,
            fixture_task(22)?,
            fixture_task(23)?,
            fixture_task(24)?,
            fixture_task(25)?,
            fixture_task(26)?,
            fixture_task(27)?,
            fixture_task(28)?,
            fixture_task(29)?,
            fixture_task(30)?,
            fixture_task(31)?,
        ];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 32];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        for raw in 0_u32..32_u32 {
            assert_eq!(state.admit(fixture_job(raw, 0)?), Ok(()));
        }

        assert_eq!(state.len(), 32);
        assert_eq!(state.iter().count(), 32);
        assert_eq!(
            state.admit(fixture_job(32, 0)?),
            Err(ActiveStateError::UnknownTaskId(TaskId::from_raw(32)))
        );
        assert_eq!(state.len(), 32);
        Ok(())
    }

    #[test]
    fn t_d14_state_003_remove_then_successor_admission_preserves_one_live_job_rule()
    -> Result<(), FixtureError> {
        let listed = [fixture_task(3)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
        let first = fixture_job(3, 0)?;
        let successor = fixture_job(3, 4)?;

        assert_eq!(state.admit(first), Ok(()));
        assert!(state.remove(TaskId::from_raw(3)).is_some());
        assert!(state.is_empty());

        assert_eq!(state.admit(successor), Ok(()));
        assert_eq!(state.len(), 1);
        assert_eq!(
            state.get(TaskId::from_raw(3)).map(Job::release),
            Some(Instant::from_ticks(4))
        );
        Ok(())
    }

    #[test]
    fn t_d14_memory_001_insufficient_scratch_is_rejected_without_mutation()
    -> Result<(), FixtureError> {
        let listed = [fixture_task(1)?, fixture_task(2)?];
        let set = task_set(&listed)?;
        let mut scratch = [Some(fixture_job(1, 0)?)];

        let result = ActiveState::new(&mut scratch, &set);
        assert!(matches!(
            result,
            Err(ActiveStateError::ScratchCapacityInsufficient)
        ));
        assert_eq!(
            scratch[0].as_ref().map(Job::task_id),
            Some(TaskId::from_raw(1))
        );
        Ok(())
    }

    #[test]
    fn t_d14_memory_002_constructor_clears_only_admitted_region() -> Result<(), FixtureError> {
        let listed = [fixture_task(1)?, fixture_task(2)?];
        let set = task_set(&listed)?;
        let mut scratch = [
            Some(fixture_job(7, 0)?),
            Some(fixture_job(8, 0)?),
            Some(fixture_job(9, 0)?),
        ];

        {
            let state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;
            assert!(state.is_empty());
            assert_eq!(state.len(), 0);
        }

        assert!(scratch[0].is_none());
        assert!(scratch[1].is_none());
        assert_eq!(
            scratch[2].as_ref().map(Job::task_id),
            Some(TaskId::from_raw(9))
        );
        Ok(())
    }

    #[test]
    fn t_d14_memory_003_taskset_mapping_bounds_membership_and_preserves_state_on_unknown_task()
    -> Result<(), FixtureError> {
        let listed = [fixture_task(1)?, fixture_task(2)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 4];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(state.admit(fixture_job(1, 0)?), Ok(()));
        assert_eq!(state.len(), 1);

        assert_eq!(
            state.admit(fixture_job(3, 0)?),
            Err(ActiveStateError::UnknownTaskId(TaskId::from_raw(3)))
        );
        assert_eq!(state.len(), 1);
        assert!(state.get(TaskId::from_raw(1)).is_some());
        assert!(state.get(TaskId::from_raw(3)).is_none());

        assert_eq!(state.admit(fixture_job(2, 0)?), Ok(()));
        assert_eq!(state.len(), 2);
        Ok(())
    }
}
