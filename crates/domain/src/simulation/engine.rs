// sovereign-rust/v1 {"id":"domain.simulation.engine","purpose":"Own the finite deterministic simulation orchestration transition loop."}

//! Transactional deterministic simulation engine.
//!
//! Every semantic timestamp is prepared completely before caller-observable
//! state or timeline mutation. After timeline commit begins, the remaining
//! state commit and dispatch path is structurally infallible.

use super::job::{Job, JobExecutionError, PreparedJob};
use super::state::{ActiveState, ActiveStateError, PreparedActiveState};
use super::termination::SimulationTermination;
use super::timeline::{ProcessorState, TimelineError, TimelineSegment, TimelineWriter};
use crate::scheduler::{
    SchedulingPolicy, select_deadline_monotonic, select_earliest_deadline, select_rate_monotonic,
};
use crate::{Budget, Duration, Instant, TaskId, TaskParameters, TaskSet, TimeArithmeticError};

pub(super) const MAX_ACTIVE_JOBS: usize = 32;
const MAX_SIMULATION_SEMANTIC_STEPS: u32 = 65_536;

/// Typed execution failure that is not a semantic simulation termination.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum SimulationError {
    /// Active-state preflight failed before transaction commit.
    ActiveState(ActiveStateError),
    /// A due release cannot represent its required absolute deadline.
    ReleaseTimeArithmetic {
        /// Stable task identity whose release could not be represented.
        task_id: TaskId,
        /// Exact checked time-arithmetic cause.
        cause: TimeArithmeticError,
    },
    /// Running-job execution preflight failed.
    Execution {
        /// Stable task identity whose execution could not be prepared.
        task_id: TaskId,
        /// Exact job execution cause.
        cause: JobExecutionError,
    },
    /// Timeline construction or invariant preflight failed.
    Timeline(TimelineError),
    /// Internal abstract-time derivation failed before mutation.
    TimeArithmetic(TimeArithmeticError),
    /// A validated task unexpectedly exposed a zero period.
    TaskPeriodInvariant(TaskId),
    /// Fixed D16 prepared-release scratch could not represent the due set.
    PreparedReleaseCapacity,
    /// Supplied semantic-step budget exceeds the owner-bound D16 maximum.
    StepBudgetOutOfRange {
        /// Exact remaining units supplied to this run.
        remaining: u32,
    },
    /// Committed-step accounting exceeded its fixed-width representation.
    StepCounterOverflow,
}

/// One due release fully prepared before the governed timestamp commit.
struct PreparedRelease {
    task_id: TaskId,
    job: PreparedJob,
}

/// Runs one finite deterministic bounded simulation.
///
/// The active-job and timeline buffers are caller-owned. The step budget is
/// moved into the engine so a failed acquisition cannot expose partial caller
/// state. Releases at the horizon are excluded; deadline/completion obligations
/// at the horizon are processed.
pub(crate) fn run_simulation(
    tasks: &TaskSet<'_>,
    policy: SchedulingPolicy,
    horizon: Instant,
    mut step_budget: Budget,
    active_scratch: &mut [Option<Job>],
    timeline_scratch: &mut [Option<TimelineSegment>],
) -> Result<SimulationTermination, SimulationError> {
    if step_budget.remaining() > MAX_SIMULATION_SEMANTIC_STEPS {
        return Err(SimulationError::StepBudgetOutOfRange {
            remaining: step_budget.remaining(),
        });
    }

    let mut timeline = TimelineWriter::new(timeline_scratch).map_err(SimulationError::Timeline)?;
    let mut active =
        ActiveState::new(active_scratch, tasks).map_err(SimulationError::ActiveState)?;

    if horizon == Instant::ZERO {
        return Ok(SimulationTermination::CompletedHorizon {
            covered_until: Instant::ZERO,
        });
    }

    let mut prepared_scratch: [Option<PreparedJob>; MAX_ACTIVE_JOBS] =
        [const { None }; MAX_ACTIVE_JOBS];
    let mut release_scratch: [Option<PreparedRelease>; MAX_ACTIVE_JOBS] =
        [const { None }; MAX_ACTIVE_JOBS];

    let mut steps_completed = 0_u32;
    if !tasks.tasks().is_empty() {
        let mut initial = active
            .prepare_snapshot(&mut prepared_scratch)
            .map_err(SimulationError::ActiveState)?;
        prepare_releases_at(tasks, Instant::ZERO, &mut release_scratch)?;
        apply_prepared_releases(tasks, &mut initial, &mut release_scratch)?;

        let first_steps = next_step_count(steps_completed)?;
        if step_budget.try_consume_one().is_err() {
            return Ok(SimulationTermination::StepBudgetExhausted {
                covered_until: Instant::ZERO,
                steps_completed,
            });
        }
        active.commit_prepared(initial);
        steps_completed = first_steps;
    }

    let mut current = Instant::ZERO;
    let mut running = select_running(policy, &active);

    loop {
        let next = next_timestamp(tasks, &active, running, current, horizon)?;
        let elapsed = next
            .checked_duration_since(current)
            .map_err(SimulationError::TimeArithmetic)?;

        let mut prepared = active
            .prepare_snapshot(&mut prepared_scratch)
            .map_err(SimulationError::ActiveState)?;

        if let Some(task_id) = running {
            let Some(job) = active.get(task_id) else {
                return Err(SimulationError::ActiveState(ActiveStateError::NoActiveJob(
                    task_id,
                )));
            };
            let executed = job
                .prepare_execution(elapsed)
                .map_err(|cause| SimulationError::Execution { task_id, cause })?;
            if executed.is_complete() {
                let _ = prepared.remove(tasks.tasks(), task_id);
            } else {
                prepared
                    .replace_existing(tasks.tasks(), executed)
                    .map_err(SimulationError::ActiveState)?;
            }
        }

        let miss = first_due_incomplete(&prepared, next);

        if miss.is_none() && next < horizon {
            prepare_releases_at(tasks, next, &mut release_scratch)?;
            apply_prepared_releases(tasks, &mut prepared, &mut release_scratch)?;
        }

        let processor_state = match running {
            Some(task_id) => ProcessorState::Running(task_id),
            None => ProcessorState::Idle,
        };
        let committed_coverage = timeline.covered_until();
        let committed_segments = timeline.len();
        let timeline_commit = match timeline.prepare_append(current, next, processor_state) {
            Ok(prepared_append) => prepared_append,
            Err(TimelineError::CapacityExhausted) => {
                return Ok(SimulationTermination::TimelineCapacityExhausted {
                    covered_until: committed_coverage,
                    segments_written: committed_segments,
                });
            }
            Err(error) => return Err(SimulationError::Timeline(error)),
        };

        let committed_steps = next_step_count(steps_completed)?;
        if step_budget.try_consume_one().is_err() {
            return Ok(SimulationTermination::StepBudgetExhausted {
                covered_until: committed_coverage,
                steps_completed,
            });
        }

        timeline_commit.commit();
        active.commit_prepared(prepared);
        steps_completed = committed_steps;
        current = next;

        if let Some((task_id, deadline)) = miss {
            return Ok(SimulationTermination::DeadlineMiss { task_id, deadline });
        }

        if current == horizon {
            return Ok(SimulationTermination::CompletedHorizon {
                covered_until: current,
            });
        }

        running = select_running(policy, &active);
    }
}

fn next_step_count(current: u32) -> Result<u32, SimulationError> {
    current
        .checked_add(1)
        .ok_or(SimulationError::StepCounterOverflow)
}

fn select_running(policy: SchedulingPolicy, state: &ActiveState<'_, '_>) -> Option<TaskId> {
    match policy {
        SchedulingPolicy::EarliestDeadlineFirst => select_earliest_deadline(state),
        SchedulingPolicy::RateMonotonic => select_rate_monotonic(state),
        SchedulingPolicy::DeadlineMonotonic => select_deadline_monotonic(state),
    }
    .map(Job::task_id)
}

fn next_timestamp(
    tasks: &TaskSet<'_>,
    active: &ActiveState<'_, '_>,
    running: Option<TaskId>,
    current: Instant,
    horizon: Instant,
) -> Result<Instant, SimulationError> {
    let mut next = horizon;

    for task in tasks.tasks() {
        if let Some(release) = next_release_after(task, current, horizon)?
            && release < next
        {
            next = release;
        }
    }

    for job in active.iter() {
        let deadline = job.absolute_deadline();
        if deadline > current && deadline <= horizon && deadline < next {
            next = deadline;
        }
    }

    if let Some(task_id) = running {
        let Some(job) = active.get(task_id) else {
            return Err(SimulationError::ActiveState(ActiveStateError::NoActiveJob(
                task_id,
            )));
        };
        let remaining_to_horizon = horizon
            .checked_duration_since(current)
            .map_err(SimulationError::TimeArithmetic)?;
        if job.remaining_execution().ticks() <= remaining_to_horizon.ticks() {
            let completion = current
                .checked_add(job.remaining_execution())
                .map_err(SimulationError::TimeArithmetic)?;
            if completion > current && completion < next {
                next = completion;
            }
        }
    }

    Ok(next)
}

fn next_release_after(
    task: &TaskParameters,
    current: Instant,
    horizon: Instant,
) -> Result<Option<Instant>, SimulationError> {
    let period = task.period().ticks();
    let Some(remainder) = current.ticks().checked_rem(period) else {
        return Err(SimulationError::TaskPeriodInvariant(task.id()));
    };
    let delta_ticks = if remainder == 0 {
        period
    } else {
        let Some(delta) = period.checked_sub(remainder) else {
            return Err(SimulationError::TaskPeriodInvariant(task.id()));
        };
        delta
    };

    let remaining = horizon
        .checked_duration_since(current)
        .map_err(SimulationError::TimeArithmetic)?;
    if delta_ticks >= remaining.ticks() {
        return Ok(None);
    }

    current
        .checked_add(Duration::from_ticks(delta_ticks))
        .map(Some)
        .map_err(SimulationError::TimeArithmetic)
}

fn release_due(task: &TaskParameters, instant: Instant) -> Result<bool, SimulationError> {
    if instant == Instant::ZERO {
        return Ok(true);
    }

    let Some(remainder) = instant.ticks().checked_rem(task.period().ticks()) else {
        return Err(SimulationError::TaskPeriodInvariant(task.id()));
    };
    Ok(remainder == 0)
}

fn prepare_releases_at(
    tasks: &TaskSet<'_>,
    instant: Instant,
    scratch: &mut [Option<PreparedRelease>; MAX_ACTIVE_JOBS],
) -> Result<(), SimulationError> {
    for slot in scratch.iter_mut() {
        *slot = None;
    }

    let mut last_id: Option<u32> = None;
    loop {
        let mut selected: Option<&TaskParameters> = None;
        for task in tasks.tasks() {
            if !release_due(task, instant)? {
                continue;
            }

            let raw = task.id().get();
            if last_id.is_some_and(|last| raw <= last) {
                continue;
            }

            selected = match selected {
                Some(current) if current.id().get() <= raw => Some(current),
                _ => Some(task),
            };
        }

        let Some(task) = selected else {
            break;
        };
        let task_id = task.id();
        let job = Job::prepare_release(task, instant)
            .map_err(|cause| SimulationError::ReleaseTimeArithmetic { task_id, cause })?;
        let Some(slot) = scratch.iter_mut().find(|slot| slot.is_none()) else {
            return Err(SimulationError::PreparedReleaseCapacity);
        };
        *slot = Some(PreparedRelease { task_id, job });
        last_id = Some(task_id.get());
    }

    Ok(())
}

fn apply_prepared_releases(
    tasks: &TaskSet<'_>,
    state: &mut PreparedActiveState<'_>,
    releases: &mut [Option<PreparedRelease>; MAX_ACTIVE_JOBS],
) -> Result<(), SimulationError> {
    for slot in releases.iter_mut() {
        let Some(release) = slot.take() else {
            continue;
        };
        if release.job.task_id() != release.task_id {
            return Err(SimulationError::ActiveState(
                ActiveStateError::UnknownTaskId(release.task_id),
            ));
        }
        state
            .admit(tasks.tasks(), release.job)
            .map_err(SimulationError::ActiveState)?;
    }
    Ok(())
}

fn first_due_incomplete(
    state: &PreparedActiveState<'_>,
    instant: Instant,
) -> Option<(TaskId, Instant)> {
    let mut selected: Option<(TaskId, Instant)> = None;
    for job in state.iter() {
        if job.absolute_deadline() != instant || job.is_complete() {
            continue;
        }
        let candidate = (job.task_id(), job.absolute_deadline());
        selected = match selected {
            Some(current) if current.0.get() <= candidate.0.get() => Some(current),
            _ => Some(candidate),
        };
    }
    selected
}

const _: () = {
    let _ = run_simulation;
};

#[cfg(test)]
mod tests {
    use super::super::job::Job;
    use super::super::termination::SimulationTermination;
    use super::super::timeline::{ProcessorState, TimelineSegment};
    use super::{
        MAX_ACTIVE_JOBS, PreparedRelease, SimulationError, prepare_releases_at, run_simulation,
    };
    use crate::scheduler::SchedulingPolicy;
    use crate::{
        Budget, Duration, Instant, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet,
        TimeArithmeticError,
    };

    #[derive(Debug)]
    enum FixtureError {
        Budget,
        Deadline,
        PropertyArithmetic,
        Simulation,
        Task,
        TaskSet,
        Timeline,
    }

    fn task(
        id: u32,
        execution: u64,
        period: u64,
        deadline: u64,
    ) -> Result<TaskParameters, FixtureError> {
        let deadline = RelativeDeadline::new(Duration::from_ticks(deadline))
            .map_err(|_| FixtureError::Deadline)?;
        TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(execution),
            Duration::from_ticks(period),
            deadline,
        )
        .map_err(|_| FixtureError::Task)
    }

    fn task_set(tasks: &[TaskParameters]) -> Result<TaskSet<'_>, FixtureError> {
        let limit = Limit::new(32).map_err(|_| FixtureError::TaskSet)?;
        TaskSet::new(tasks, limit).map_err(|_| FixtureError::TaskSet)
    }

    fn budget(units: u32) -> Result<Budget, FixtureError> {
        let limit = Limit::new(units).map_err(|_| FixtureError::Budget)?;
        Ok(Budget::new(limit))
    }

    fn assert_segment(
        slot: &Option<TimelineSegment>,
        start: u64,
        end: u64,
        state: ProcessorState,
    ) -> Result<(), FixtureError> {
        let Some(segment) = slot.as_ref() else {
            return Err(FixtureError::Timeline);
        };
        assert_eq!(segment.start(), Instant::from_ticks(start));
        assert_eq!(segment.end(), Instant::from_ticks(end));
        assert_eq!(segment.state(), state);
        Ok(())
    }

    #[test]
    fn t_d16_sim_000_empty_taskset_uses_horizon_as_only_semantic_timestamp()
    -> Result<(), FixtureError> {
        let listed: [TaskParameters; 0] = [];
        let set = task_set(&listed)?;
        let mut active: [Option<Job>; 0] = [];
        let mut timeline = [const { None }; 1];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(5),
            budget(1)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(5)
            }
        );
        assert_segment(&timeline[0], 0, 5, ProcessorState::Idle)?;
        Ok(())
    }

    #[test]
    fn t_d16_order_001_completion_exactly_at_deadline_is_not_a_miss() -> Result<(), FixtureError> {
        let listed = [task(1, 2, 3, 2)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 1];
        let mut timeline = [const { None }; 2];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(2),
            budget(4)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(2)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            2,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(active[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_001_zero_horizon_commits_no_timestamp_or_timeline() -> Result<(), FixtureError> {
        let listed: [TaskParameters; 0] = [];
        let set = task_set(&listed)?;
        let mut active: [Option<Job>; 0] = [];
        let mut timeline = [const { None }; 1];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::ZERO,
            budget(1)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::ZERO
            }
        );
        assert!(timeline[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_002_edf_one_periodic_task_matches_exact_oracle() -> Result<(), FixtureError> {
        let listed = [task(1, 1, 3, 3)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 1];
        let mut timeline = [const { None }; 8];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(7),
            budget(16)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(7)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(&timeline[1], 1, 3, ProcessorState::Idle)?;
        assert_segment(
            &timeline[2],
            3,
            4,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(&timeline[3], 4, 6, ProcessorState::Idle)?;
        assert_segment(
            &timeline[4],
            6,
            7,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(timeline[5].is_none());
        assert!(active[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_003_horizon_endpoint_excludes_release_at_h() -> Result<(), FixtureError> {
        let listed = [task(1, 1, 2, 2)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 1];
        let mut timeline = [const { None }; 4];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(2),
            budget(8)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(2)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(&timeline[1], 1, 2, ProcessorState::Idle)?;
        assert!(timeline[2].is_none());
        assert!(active[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_003_rm_normal_trace_is_exact_and_storage_order_invariant()
    -> Result<(), FixtureError> {
        let first_tasks = [task(1, 1, 4, 4)?, task(2, 1, 6, 6)?];
        let second_tasks = [task(2, 1, 6, 6)?, task(1, 1, 4, 4)?];
        let first_set = task_set(&first_tasks)?;
        let second_set = task_set(&second_tasks)?;
        let mut first_active = [const { None }; 2];
        let mut second_active = [const { None }; 2];
        let mut first_timeline = [const { None }; 8];
        let mut second_timeline = [const { None }; 8];

        let first = run_simulation(
            &first_set,
            SchedulingPolicy::RateMonotonic,
            Instant::from_ticks(7),
            budget(16)?,
            &mut first_active,
            &mut first_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;
        let second = run_simulation(
            &second_set,
            SchedulingPolicy::RateMonotonic,
            Instant::from_ticks(7),
            budget(16)?,
            &mut second_active,
            &mut second_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(first, second);
        assert_eq!(
            first,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(7)
            }
        );
        assert_eq!(first_timeline, second_timeline);
        assert_segment(
            &first_timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &first_timeline[1],
            1,
            2,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert_segment(&first_timeline[2], 2, 4, ProcessorState::Idle)?;
        assert_segment(
            &first_timeline[3],
            4,
            5,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(&first_timeline[4], 5, 6, ProcessorState::Idle)?;
        assert_segment(
            &first_timeline[5],
            6,
            7,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert!(first_timeline[6].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_004_dm_normal_constrained_deadline_trace_is_exact() -> Result<(), FixtureError> {
        let listed = [task(1, 1, 6, 3)?, task(2, 1, 5, 4)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 2];
        let mut timeline = [const { None }; 6];

        let result = run_simulation(
            &set,
            SchedulingPolicy::DeadlineMonotonic,
            Instant::from_ticks(6),
            budget(16)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(6)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &timeline[1],
            1,
            2,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert_segment(&timeline[2], 2, 5, ProcessorState::Idle)?;
        assert_segment(
            &timeline[3],
            5,
            6,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert!(timeline[4].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_004_step_budget_exhaustion_is_atomic() -> Result<(), FixtureError> {
        let listed = [task(1, 1, 3, 3)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 1];
        let mut timeline = [const { None }; 4];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(4),
            budget(2)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::StepBudgetExhausted {
                covered_until: Instant::from_ticks(1),
                steps_completed: 2
            }
        );
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(timeline[1].is_none());
        assert!(active[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_release_order_000_prepared_release_scratch_is_ascending_task_id()
    -> Result<(), FixtureError> {
        let listed = [
            task(9, 1, 10, 10)?,
            task(1, 1, 10, 10)?,
            task(5, 1, 10, 10)?,
        ];
        let set = task_set(&listed)?;
        let mut releases: [Option<PreparedRelease>; MAX_ACTIVE_JOBS] =
            [const { None }; MAX_ACTIVE_JOBS];

        prepare_releases_at(&set, Instant::ZERO, &mut releases)
            .map_err(|_| FixtureError::Simulation)?;

        let mut iter = releases.iter().filter_map(Option::as_ref);
        assert_eq!(
            iter.next().map(|release| release.task_id),
            Some(TaskId::from_raw(1))
        );
        assert_eq!(
            iter.next().map(|release| release.task_id),
            Some(TaskId::from_raw(5))
        );
        assert_eq!(
            iter.next().map(|release| release.task_id),
            Some(TaskId::from_raw(9))
        );
        assert!(iter.next().is_none());
        Ok(())
    }

    #[test]
    fn t_d16_release_arithmetic_atomic_001_one_overflow_rejects_entire_due_set()
    -> Result<(), FixtureError> {
        let period = u64::MAX - 1;
        let listed = [task(1, 1, period, 1)?, task(2, 1, period, 2)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 2];
        let mut timeline = [const { None }; 4];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(u64::MAX),
            budget(8)?,
            &mut active,
            &mut timeline,
        );

        assert!(matches!(
            result,
            Err(SimulationError::ReleaseTimeArithmetic {
                task_id,
                cause: TimeArithmeticError::AdditionOverflow,
            }) if task_id == TaskId::from_raw(2)
        ));
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &timeline[1],
            1,
            2,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert!(timeline[2].is_none());
        assert!(active.iter().all(Option::is_none));
        Ok(())
    }

    #[test]
    fn t_d16_sim_005_release_deadline_overflow_precedes_long_idle_commit()
    -> Result<(), FixtureError> {
        let period = u64::MAX - 1;
        let listed = [task(1, 1, period, 2)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 1];
        let mut timeline = [const { None }; 4];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(u64::MAX),
            budget(8)?,
            &mut active,
            &mut timeline,
        );

        assert!(matches!(
            result,
            Err(SimulationError::ReleaseTimeArithmetic {
                task_id,
                cause: TimeArithmeticError::AdditionOverflow,
            }) if task_id == TaskId::from_raw(1)
        ));
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(timeline[1].is_none());
        assert!(active[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_006_taskset_permutation_preserves_exact_trace() -> Result<(), FixtureError> {
        let first_tasks = [task(1, 1, 4, 4)?, task(2, 1, 5, 5)?];
        let second_tasks = [task(2, 1, 5, 5)?, task(1, 1, 4, 4)?];
        let first_set = task_set(&first_tasks)?;
        let second_set = task_set(&second_tasks)?;
        let mut first_active = [const { None }; 2];
        let mut second_active = [const { None }; 2];
        let mut first_timeline = [const { None }; 8];
        let mut second_timeline = [const { None }; 8];

        let first = run_simulation(
            &first_set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(6),
            budget(16)?,
            &mut first_active,
            &mut first_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;
        let second = run_simulation(
            &second_set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(6),
            budget(16)?,
            &mut second_active,
            &mut second_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(first, second);
        assert_eq!(
            first,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(6)
            }
        );
        assert_eq!(first_timeline, second_timeline);
        assert_segment(
            &first_timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &first_timeline[1],
            1,
            2,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert_segment(&first_timeline[2], 2, 4, ProcessorState::Idle)?;
        assert_segment(
            &first_timeline[3],
            4,
            5,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &first_timeline[4],
            5,
            6,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert!(first_timeline[5].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_b_miss_001_dm_returns_exact_first_miss() -> Result<(), FixtureError> {
        let listed = [task(1, 2, 5, 3)?, task(2, 4, 8, 6)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 2];
        let mut timeline = [const { None }; 8];

        let result = run_simulation(
            &set,
            SchedulingPolicy::DeadlineMonotonic,
            Instant::from_ticks(6),
            budget(16)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::DeadlineMiss {
                task_id: TaskId::from_raw(2),
                deadline: Instant::from_ticks(6)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            2,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &timeline[1],
            2,
            5,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert_segment(
            &timeline[2],
            5,
            6,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(timeline[3].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_sim_b_miss_002_rm_suppresses_same_timestamp_successor_after_miss()
    -> Result<(), FixtureError> {
        let listed = [task(1, 2, 3, 3)?, task(2, 2, 5, 5)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 2];
        let mut timeline = [const { None }; 8];

        let result = run_simulation(
            &set,
            SchedulingPolicy::RateMonotonic,
            Instant::from_ticks(5),
            budget(16)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::DeadlineMiss {
                task_id: TaskId::from_raw(2),
                deadline: Instant::from_ticks(5)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            2,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &timeline[1],
            2,
            3,
            ProcessorState::Running(TaskId::from_raw(2)),
        )?;
        assert_segment(
            &timeline[2],
            3,
            5,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(timeline[3].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_release_order_001_equal_policy_keys_use_task_id_under_input_permutation()
    -> Result<(), FixtureError> {
        let first_tasks = [task(9, 1, 4, 4)?, task(1, 1, 4, 4)?];
        let second_tasks = [task(1, 1, 4, 4)?, task(9, 1, 4, 4)?];
        let first_set = task_set(&first_tasks)?;
        let second_set = task_set(&second_tasks)?;
        let mut first_active = [const { None }; 2];
        let mut second_active = [const { None }; 2];
        let mut first_timeline = [const { None }; 4];
        let mut second_timeline = [const { None }; 4];

        let first = run_simulation(
            &first_set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(1),
            budget(4)?,
            &mut first_active,
            &mut first_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;
        let second = run_simulation(
            &second_set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(1),
            budget(4)?,
            &mut second_active,
            &mut second_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(first, second);
        assert_segment(
            &first_timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert_segment(
            &second_timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        Ok(())
    }

    #[test]
    fn t_d16_prepared_bound_001_thirty_two_synchronous_releases_fit_fixed_bound()
    -> Result<(), FixtureError> {
        let listed = [
            task(0, 1, 100, 100)?,
            task(1, 1, 100, 100)?,
            task(2, 1, 100, 100)?,
            task(3, 1, 100, 100)?,
            task(4, 1, 100, 100)?,
            task(5, 1, 100, 100)?,
            task(6, 1, 100, 100)?,
            task(7, 1, 100, 100)?,
            task(8, 1, 100, 100)?,
            task(9, 1, 100, 100)?,
            task(10, 1, 100, 100)?,
            task(11, 1, 100, 100)?,
            task(12, 1, 100, 100)?,
            task(13, 1, 100, 100)?,
            task(14, 1, 100, 100)?,
            task(15, 1, 100, 100)?,
            task(16, 1, 100, 100)?,
            task(17, 1, 100, 100)?,
            task(18, 1, 100, 100)?,
            task(19, 1, 100, 100)?,
            task(20, 1, 100, 100)?,
            task(21, 1, 100, 100)?,
            task(22, 1, 100, 100)?,
            task(23, 1, 100, 100)?,
            task(24, 1, 100, 100)?,
            task(25, 1, 100, 100)?,
            task(26, 1, 100, 100)?,
            task(27, 1, 100, 100)?,
            task(28, 1, 100, 100)?,
            task(29, 1, 100, 100)?,
            task(30, 1, 100, 100)?,
            task(31, 1, 100, 100)?,
        ];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 32];
        let mut timeline = [const { None }; 2];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(1),
            budget(4)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(1)
            }
        );
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(0)),
        )?;
        assert_eq!(active.iter().filter(|slot| slot.is_some()).count(), 31);
        Ok(())
    }

    #[test]
    fn t_d16_timeline_capacity_atomic_001_rejects_unrepresentable_next_interval()
    -> Result<(), FixtureError> {
        let listed = [task(1, 1, 3, 3)?];
        let set = task_set(&listed)?;
        let mut active = [const { None }; 1];
        let mut timeline = [const { None }; 1];

        let result = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(4),
            budget(8)?,
            &mut active,
            &mut timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(
            result,
            SimulationTermination::TimelineCapacityExhausted {
                covered_until: Instant::from_ticks(1),
                segments_written: 1
            }
        );
        assert_segment(
            &timeline[0],
            0,
            1,
            ProcessorState::Running(TaskId::from_raw(1)),
        )?;
        assert!(active[0].is_none());
        Ok(())
    }

    #[test]
    fn t_d16_repeatability_001_identical_inputs_produce_identical_result_and_trace()
    -> Result<(), FixtureError> {
        let listed = [task(1, 1, 3, 3)?];
        let set = task_set(&listed)?;
        let mut first_active = [const { None }; 1];
        let mut second_active = [const { None }; 1];
        let mut first_timeline = [const { None }; 8];
        let mut second_timeline = [const { None }; 8];

        let first = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(7),
            budget(16)?,
            &mut first_active,
            &mut first_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;
        let second = run_simulation(
            &set,
            SchedulingPolicy::EarliestDeadlineFirst,
            Instant::from_ticks(7),
            budget(16)?,
            &mut second_active,
            &mut second_timeline,
        )
        .map_err(|_| FixtureError::Simulation)?;

        assert_eq!(first, second);
        assert_eq!(first_timeline, second_timeline);
        Ok(())
    }

    #[derive(Clone, Copy, Debug)]
    struct D17Case {
        period: u64,
        horizon: u64,
        releases_per_task: u64,
        step_limit: u32,
        segment_limit: usize,
        termination: SimulationTermination,
    }

    impl D17Case {
        fn completed(period: u64, horizon: u64, releases_per_task: u64) -> Self {
            Self {
                period,
                horizon,
                releases_per_task,
                step_limit: 16,
                segment_limit: 12,
                termination: SimulationTermination::CompletedHorizon {
                    covered_until: Instant::from_ticks(horizon),
                },
            }
        }
    }

    struct D17Run {
        termination: SimulationTermination,
        active: [Option<Job>; 3],
        timeline: [Option<TimelineSegment>; 12],
    }

    fn run_d17_case(
        quantum: u64,
        case: D17Case,
        policy: SchedulingPolicy,
        [a, b, c]: [u32; 3],
    ) -> Result<D17Run, FixtureError> {
        let listed = [
            task(a, quantum, case.period, case.period)?,
            task(b, quantum, case.period, case.period)?,
            task(c, quantum, case.period, case.period)?,
        ];
        let mut active = [const { None }; 3];
        let mut timeline = [None; 12];
        let slots = timeline
            .get_mut(..case.segment_limit)
            .ok_or(FixtureError::Timeline)?;
        let termination = run_simulation(
            &task_set(&listed)?,
            policy,
            Instant::from_ticks(case.horizon),
            budget(case.step_limit)?,
            &mut active,
            slots,
        )
        .map_err(|_| FixtureError::Simulation)?;
        Ok(D17Run {
            termination,
            active,
            timeline,
        })
    }

    fn assert_d17_partition(
        quantum: u64,
        covered: Instant,
        case: D17Case,
        timeline: &[Option<TimelineSegment>],
    ) -> Result<(), FixtureError> {
        let mut cursor = Instant::ZERO;
        let mut previous = None;
        let mut seen_empty = false;
        for slot in timeline {
            let Some(segment) = slot else {
                seen_empty = true;
                continue;
            };
            assert!(!seen_empty, "{case:?}");
            assert_eq!(segment.start(), cursor, "{case:?}");
            assert!(segment.start() < segment.end(), "{case:?}");
            assert!(segment.end() <= covered, "{case:?}");
            assert_ne!(Some(segment.state()), previous, "{case:?}");
            // Equal-key jobs run in TaskId order for one quantum each until
            // the deadline stops the run or all work finishes.
            for tick in segment.start().ticks()..segment.end().ticks() {
                let rank = tick
                    .checked_rem(case.period)
                    .and_then(|offset| offset.checked_div(quantum))
                    .ok_or(FixtureError::PropertyArithmetic)?;
                let expected = match rank {
                    0 => ProcessorState::Running(TaskId::from_raw(1)),
                    1 => ProcessorState::Running(TaskId::from_raw(5)),
                    2 => ProcessorState::Running(TaskId::from_raw(9)),
                    _ => ProcessorState::Idle,
                };
                assert_eq!(segment.state(), expected, "{case:?}, tick {tick}");
            }
            cursor = segment.end();
            previous = Some(segment.state());
        }
        assert_eq!(cursor, covered, "{case:?}");
        Ok(())
    }

    fn assert_d17_conservation(
        quantum: u64,
        case: D17Case,
        run: &D17Run,
    ) -> Result<(), FixtureError> {
        let released_work = quantum
            .checked_mul(case.releases_per_task)
            .ok_or(FixtureError::PropertyArithmetic)?;
        assert!(
            run.active
                .iter()
                .flatten()
                .all(|job| matches!(job.task_id().get(), 1 | 5 | 9)),
            "{case:?}"
        );
        for id in [1, 5, 9].map(TaskId::from_raw) {
            let executed = run
                .timeline
                .iter()
                .flatten()
                .filter(|segment| segment.state() == ProcessorState::Running(id))
                .try_fold(0_u64, |total, segment| {
                    total.checked_add(segment.end().ticks().checked_sub(segment.start().ticks())?)
                })
                .ok_or(FixtureError::PropertyArithmetic)?;
            let remaining = released_work
                .checked_sub(executed)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let mut jobs = run
                .active
                .iter()
                .flatten()
                .filter(|job| job.task_id() == id);
            let job = jobs.next();
            assert!(jobs.next().is_none(), "{case:?}, {id:?}");
            assert_eq!(job.is_some(), remaining != 0, "{case:?}, {id:?}");
            if let Some(job) = job {
                let release = if case.releases_per_task == 2 {
                    case.period
                } else {
                    0
                };
                let deadline = release
                    .checked_add(case.period)
                    .ok_or(FixtureError::PropertyArithmetic)?;
                assert_eq!(job.release().ticks(), release, "{case:?}, {id:?}");
                assert_eq!(
                    job.absolute_deadline().ticks(),
                    deadline,
                    "{case:?}, {id:?}"
                );
                assert_eq!(
                    job.remaining_execution().ticks(),
                    remaining,
                    "{case:?}, {id:?}"
                );
            }
        }
        Ok(())
    }

    fn check_d17_case(quantum: u64, case: D17Case) -> Result<(), FixtureError> {
        let covered = match case.termination {
            SimulationTermination::CompletedHorizon { covered_until }
            | SimulationTermination::StepBudgetExhausted { covered_until, .. }
            | SimulationTermination::TimelineCapacityExhausted { covered_until, .. } => {
                covered_until
            }
            SimulationTermination::DeadlineMiss { deadline, .. } => deadline,
        };
        for policy in [
            SchedulingPolicy::EarliestDeadlineFirst,
            SchedulingPolicy::RateMonotonic,
            SchedulingPolicy::DeadlineMonotonic,
        ] {
            let reference = run_d17_case(quantum, case, policy, [1, 5, 9])?;
            assert_eq!(
                reference.termination, case.termination,
                "{policy:?}, {case:?}"
            );
            assert_d17_partition(quantum, covered, case, &reference.timeline)?;
            assert_d17_conservation(quantum, case, &reference)?;

            for order in [
                [1, 5, 9],
                [1, 9, 5],
                [5, 1, 9],
                [5, 9, 1],
                [9, 1, 5],
                [9, 5, 1],
            ] {
                let run = run_d17_case(quantum, case, policy, order)?;
                let context = (policy, quantum, case, order);
                assert_eq!(run.termination, reference.termination, "{context:?}");
                assert_eq!(run.timeline, reference.timeline, "{context:?}");
                assert_eq!(
                    run.active.iter().flatten().count(),
                    reference.active.iter().flatten().count(),
                    "{context:?}"
                );
                for job in reference.active.iter().flatten() {
                    let same_task = run
                        .active
                        .iter()
                        .flatten()
                        .find(|candidate| candidate.task_id() == job.task_id());
                    assert_eq!(same_task, Some(job), "{context:?}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn t_d17_generated_horizon_partition_and_conservation() -> Result<(), FixtureError> {
        for quantum in 2_u64..=4 {
            let saturated_period = quantum
                .checked_mul(3)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let slack_period = quantum
                .checked_mul(4)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let before = saturated_period
                .checked_sub(1)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let after = saturated_period
                .checked_add(1)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let two_periods = slack_period
                .checked_mul(2)
                .ok_or(FixtureError::PropertyArithmetic)?;

            for case in [
                D17Case::completed(saturated_period, 0, 0),
                D17Case::completed(saturated_period, before, 1),
                D17Case::completed(saturated_period, saturated_period, 1),
                D17Case::completed(saturated_period, after, 2),
                D17Case::completed(slack_period, two_periods, 2),
            ] {
                check_d17_case(quantum, case)?;
            }
        }
        Ok(())
    }

    #[test]
    fn t_d17_generated_deadline_and_resource_termination() -> Result<(), FixtureError> {
        for quantum in 2_u64..=4 {
            let period = quantum
                .checked_mul(2)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let before = period
                .checked_sub(1)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let after = period
                .checked_add(1)
                .ok_or(FixtureError::PropertyArithmetic)?;
            let miss = SimulationTermination::DeadlineMiss {
                task_id: TaskId::from_raw(9),
                deadline: Instant::from_ticks(period),
            };
            let at_deadline = D17Case::completed(period, period, 1);
            let beyond = D17Case::completed(period, after, 1);

            for case in [
                D17Case::completed(period, before, 1),
                D17Case {
                    termination: miss,
                    ..at_deadline
                },
                D17Case {
                    termination: miss,
                    ..beyond
                },
                D17Case {
                    step_limit: 1,
                    termination: SimulationTermination::StepBudgetExhausted {
                        covered_until: Instant::ZERO,
                        steps_completed: 1,
                    },
                    ..beyond
                },
                D17Case {
                    step_limit: 2,
                    termination: SimulationTermination::StepBudgetExhausted {
                        covered_until: Instant::from_ticks(quantum),
                        steps_completed: 2,
                    },
                    ..beyond
                },
                D17Case {
                    segment_limit: 1,
                    termination: SimulationTermination::TimelineCapacityExhausted {
                        covered_until: Instant::from_ticks(quantum),
                        segments_written: 1,
                    },
                    ..beyond
                },
            ] {
                check_d17_case(quantum, case)?;
            }
        }
        Ok(())
    }
}
