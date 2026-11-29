// sovereign-rust/v1 {"id":"domain.simulation.state","purpose":"Own caller-borrowed bounded active-job membership and one-live-job-per-task transitions."}

use super::job::{Job, JobExecutionError, PreparedJob};
use crate::{Duration, Instant, TaskId, TaskParameters, TaskSet, TimeArithmeticError};

/// Failure returned when active-job state cannot preserve its bounded mapping.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ActiveStateError {
    /// Caller-provided scratch cannot represent every admitted task.
    ScratchCapacityInsufficient,
    /// A released job does not belong to the validated task set bound to this state.
    UnknownTaskId(TaskId),
    /// A live job for the same task already occupies its task-owned slot.
    DuplicateTaskId(TaskId),
    /// Released-job deadline construction failed before state admission.
    ReleaseTimeArithmetic {
        /// Stable identity of the task whose release failed.
        task_id: TaskId,
        /// Exact checked time-arithmetic cause.
        cause: TimeArithmeticError,
    },
    /// The task belongs to this state but currently has no active job.
    NoActiveJob(TaskId),
    /// Execution of the canonical active job failed without mutating it.
    Execution {
        /// Stable identity of the task whose execution failed.
        task_id: TaskId,
        /// Exact released-job execution cause.
        cause: JobExecutionError,
    },
}

/// Nonauthoritative prepared active-job state for one simulation transaction.
///
/// Its slice is exact-length and task-position aligned with the owning
/// ActiveState. Mutations here are preflight only; commit is assignment-only.
pub(in crate::simulation) struct PreparedActiveState<'a> {
    slots: &'a mut [Option<PreparedJob>],
}

impl PreparedActiveState<'_> {
    /// Iterates every prepared live job.
    pub(in crate::simulation) fn iter(&self) -> impl Iterator<Item = &PreparedJob> {
        self.slots.iter().filter_map(Option::as_ref)
    }

    /// Replaces one preexisting prepared live job after exact execution preflight.
    pub(in crate::simulation) fn replace_existing(
        &mut self,
        tasks: &[TaskParameters],
        prepared: PreparedJob,
    ) -> Result<(), ActiveStateError> {
        let task_id = prepared.task_id();
        let Some(slot) = tasks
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
        if slot.is_none() {
            return Err(ActiveStateError::NoActiveJob(task_id));
        }
        *slot = Some(prepared);
        Ok(())
    }

    /// Removes one prepared live job from the prospective state.
    pub(in crate::simulation) fn remove(
        &mut self,
        tasks: &[TaskParameters],
        task_id: TaskId,
    ) -> Option<PreparedJob> {
        tasks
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

    /// Admits one fully prepared release into the prospective state.
    pub(in crate::simulation) fn admit(
        &mut self,
        tasks: &[TaskParameters],
        prepared: PreparedJob,
    ) -> Result<(), ActiveStateError> {
        let task_id = prepared.task_id();
        let Some(slot) = tasks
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
        *slot = Some(prepared);
        Ok(())
    }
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

    /// Iterates each active job with the canonical task parameters bound to its slot.
    pub(crate) fn iter_with_tasks(&self) -> impl Iterator<Item = (&TaskParameters, &Job)> {
        self.tasks
            .iter()
            .zip(self.slots.iter())
            .filter_map(|(task, slot)| slot.as_ref().map(|job| (task, job)))
    }

    /// Copies current logical state into exact-length nonauthoritative preparation scratch.
    pub(in crate::simulation) fn prepare_snapshot<'prepared>(
        &self,
        scratch: &'prepared mut [Option<PreparedJob>],
    ) -> Result<PreparedActiveState<'prepared>, ActiveStateError> {
        let required = self.slots.len();
        let Some(prepared_slots) = scratch.get_mut(..required) else {
            return Err(ActiveStateError::ScratchCapacityInsufficient);
        };

        for (source, target) in self.slots.iter().zip(prepared_slots.iter_mut()) {
            *target = source.as_ref().map(Job::prepare_unchanged);
        }

        Ok(PreparedActiveState {
            slots: prepared_slots,
        })
    }

    /// Replaces committed active state from one exact-length prepared transaction.
    ///
    /// The prepared slice was capacity-validated by prepare_snapshot, so this
    /// commit contains no fallible arithmetic, lookup, or indexing operation.
    pub(in crate::simulation) fn commit_prepared(&mut self, prepared: PreparedActiveState<'_>) {
        for (target, source) in self.slots.iter_mut().zip(prepared.slots.iter_mut()) {
            *target = source.take().map(Job::from_prepared);
        }
    }

    /// Admits one release using only the canonical task parameters bound to this state.
    pub(crate) fn admit_release(
        &mut self,
        task_id: TaskId,
        release: Instant,
    ) -> Result<(), ActiveStateError> {
        let Some((task, slot)) = self
            .tasks
            .iter()
            .zip(self.slots.iter_mut())
            .find(|(task, _)| task.id() == task_id)
        else {
            return Err(ActiveStateError::UnknownTaskId(task_id));
        };

        if slot.is_some() {
            return Err(ActiveStateError::DuplicateTaskId(task_id));
        }

        let job = Job::from_task_release(task, release)
            .map_err(|cause| ActiveStateError::ReleaseTimeArithmetic { task_id, cause })?;
        *slot = Some(job);
        Ok(())
    }

    /// Executes the canonical active job for one bound task identity.
    pub(crate) fn execute(
        &mut self,
        task_id: TaskId,
        requested: Duration,
    ) -> Result<(), ActiveStateError> {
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

        let Some(job) = slot.as_mut() else {
            return Err(ActiveStateError::NoActiveJob(task_id));
        };

        job.execute(requested)
            .map_err(|cause| ActiveStateError::Execution { task_id, cause })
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
    use crate::simulation::job::{Job, JobExecutionError};
    use crate::{
        Duration, Instant, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet,
        TimeArithmeticError,
    };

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
        assert_eq!(
            state.admit_release(TaskId::from_raw(7), Instant::ZERO),
            Ok(())
        );
        assert_eq!(state.len(), 1);
        assert_eq!(
            state.admit_release(TaskId::from_raw(7), Instant::from_ticks(4)),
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
            assert_eq!(
                state.admit_release(TaskId::from_raw(raw), Instant::ZERO),
                Ok(())
            );
        }

        assert_eq!(state.len(), 32);
        assert_eq!(state.iter().count(), 32);
        assert_eq!(
            state.admit_release(TaskId::from_raw(32), Instant::ZERO),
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
        assert_eq!(
            state.admit_release(TaskId::from_raw(3), Instant::ZERO),
            Ok(())
        );
        assert!(state.remove(TaskId::from_raw(3)).is_some());
        assert!(state.is_empty());

        assert_eq!(
            state.admit_release(TaskId::from_raw(3), Instant::from_ticks(4)),
            Ok(())
        );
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

        assert_eq!(
            state.admit_release(TaskId::from_raw(1), Instant::ZERO),
            Ok(())
        );
        assert_eq!(state.len(), 1);

        assert_eq!(
            state.admit_release(TaskId::from_raw(3), Instant::ZERO),
            Err(ActiveStateError::UnknownTaskId(TaskId::from_raw(3)))
        );
        assert_eq!(state.len(), 1);
        assert!(state.get(TaskId::from_raw(1)).is_some());
        assert!(state.get(TaskId::from_raw(3)).is_none());

        assert_eq!(
            state.admit_release(TaskId::from_raw(2), Instant::ZERO),
            Ok(())
        );
        assert_eq!(state.len(), 2);
        Ok(())
    }

    #[test]
    fn t_d14_coherence_001_state_owned_release_uses_bound_task_parameters()
    -> Result<(), FixtureError> {
        let listed = [fixture_task(7)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.admit_release(TaskId::from_raw(7), Instant::from_ticks(11)),
            Ok(())
        );

        let admitted = state.get(TaskId::from_raw(7));
        assert_eq!(admitted.map(Job::release), Some(Instant::from_ticks(11)));
        assert_eq!(
            admitted.map(Job::absolute_deadline),
            Some(Instant::from_ticks(15))
        );
        assert_eq!(
            admitted.map(Job::remaining_execution),
            Some(Duration::from_ticks(1))
        );
        Ok(())
    }

    #[test]
    fn t_d14_coherence_002_release_deadline_overflow_is_typed_and_atomic()
    -> Result<(), FixtureError> {
        let listed = [fixture_task(1)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.admit_release(TaskId::from_raw(1), Instant::from_ticks(u64::MAX)),
            Err(ActiveStateError::ReleaseTimeArithmetic {
                task_id: TaskId::from_raw(1),
                cause: TimeArithmeticError::AdditionOverflow,
            })
        );
        assert!(state.is_empty());
        assert!(state.get(TaskId::from_raw(1)).is_none());
        Ok(())
    }

    #[test]
    fn t_d14_coherence_003_execution_error_preserves_remaining_work() -> Result<(), FixtureError> {
        let listed = [fixture_task(3)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.admit_release(TaskId::from_raw(3), Instant::ZERO),
            Ok(())
        );
        assert_eq!(
            state.execute(TaskId::from_raw(3), Duration::from_ticks(2)),
            Err(ActiveStateError::Execution {
                task_id: TaskId::from_raw(3),
                cause: JobExecutionError::ExceedsRemaining {
                    requested: Duration::from_ticks(2),
                    remaining: Duration::from_ticks(1),
                },
            })
        );
        assert_eq!(
            state.get(TaskId::from_raw(3)).map(Job::remaining_execution),
            Some(Duration::from_ticks(1))
        );

        assert_eq!(
            state.execute(TaskId::from_raw(3), Duration::from_ticks(1)),
            Ok(())
        );
        assert!(state.get(TaskId::from_raw(3)).is_some_and(Job::is_complete));
        Ok(())
    }

    #[test]
    fn t_d14_coherence_004_duplicate_release_preserves_original_job() -> Result<(), FixtureError> {
        let listed = [fixture_task(5)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.admit_release(TaskId::from_raw(5), Instant::ZERO),
            Ok(())
        );
        let before_release = state.get(TaskId::from_raw(5)).map(Job::release);
        let before_deadline = state.get(TaskId::from_raw(5)).map(Job::absolute_deadline);

        assert_eq!(
            state.admit_release(TaskId::from_raw(5), Instant::from_ticks(4)),
            Err(ActiveStateError::DuplicateTaskId(TaskId::from_raw(5)))
        );
        assert_eq!(
            state.get(TaskId::from_raw(5)).map(Job::release),
            before_release
        );
        assert_eq!(
            state.get(TaskId::from_raw(5)).map(Job::absolute_deadline),
            before_deadline
        );
        Ok(())
    }

    #[test]
    fn t_d14_coherence_005_unknown_release_is_rejected_without_mutation() -> Result<(), FixtureError>
    {
        let listed = [fixture_task(1)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.admit_release(TaskId::from_raw(2), Instant::ZERO),
            Err(ActiveStateError::UnknownTaskId(TaskId::from_raw(2)))
        );
        assert!(state.is_empty());
        Ok(())
    }

    #[test]
    fn t_d14_coherence_006_execute_known_inactive_task_is_typed_and_atomic()
    -> Result<(), FixtureError> {
        let listed = [fixture_task(4)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.execute(TaskId::from_raw(4), Duration::from_ticks(1)),
            Err(ActiveStateError::NoActiveJob(TaskId::from_raw(4)))
        );
        assert!(state.is_empty());
        assert!(state.get(TaskId::from_raw(4)).is_none());
        Ok(())
    }

    #[test]
    fn t_d14_coherence_007_execute_unknown_task_is_typed_and_atomic() -> Result<(), FixtureError> {
        let listed = [fixture_task(1)?];
        let set = task_set(&listed)?;
        let mut scratch = [const { None }; 1];
        let mut state = ActiveState::new(&mut scratch, &set).map_err(|_| FixtureError::State)?;

        assert_eq!(
            state.execute(TaskId::from_raw(2), Duration::from_ticks(1)),
            Err(ActiveStateError::UnknownTaskId(TaskId::from_raw(2)))
        );
        assert!(state.is_empty());
        assert!(state.get(TaskId::from_raw(1)).is_none());
        Ok(())
    }
}
