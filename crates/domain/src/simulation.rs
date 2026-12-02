// sovereign-rust/v1 {"id":"domain.simulation","purpose":"Compose deterministic bounded simulation modules."}

//! Internal deterministic simulation foundations.
//!
//! D14 owns released-job execution state, event ordering, and bounded active-job
//! membership. D15 adds explicit finite termination values and caller-owned
//! bounded timeline writing. D16 adds the transactional finite orchestration
//! engine while preserving those existing semantic owners.

mod engine;
mod event;
mod job;
mod state;
mod termination;
mod timeline;

#[cfg(test)]
pub(crate) use engine::run_simulation;
pub(crate) use job::Job;
pub(crate) use state::ActiveState;

use crate::{Budget, Instant, SchedulingPolicy, TaskSet};

/// A failed simulation operation with its original engine diagnostic.
#[derive(Debug, Eq, PartialEq)]
pub struct SimulationError(Failure);

#[derive(Debug, Eq, PartialEq)]
enum Failure {
    TimelineNotEmpty,
    Engine(engine::SimulationError),
}

impl SimulationError {
    /// Reports whether the request supplied a nonempty timeline slot.
    pub fn timeline_not_empty(&self) -> bool {
        matches!(self.0, Failure::TimelineNotEmpty)
    }

    /// Returns the supplied units if the step budget exceeded 65,536.
    pub fn rejected_step_budget(&self) -> Option<u32> {
        match self.0 {
            Failure::Engine(engine::SimulationError::StepBudgetOutOfRange { remaining }) => {
                Some(remaining)
            }
            _ => None,
        }
    }
}

/// Simulates a validated task set with EDF, RM, or DM through an inclusive
/// deadline horizon. Releases at the horizon are excluded.
///
/// Provide 1 to 16,384 empty timeline slots. Committed segments form a prefix
/// of that slice and any unused slots stay empty. An execution error may
/// leave a committed prefix from earlier simulation steps.
///
/// # Errors
///
/// Rejects an invalid or nonempty timeline buffer, a step budget above 65,536,
/// or an engine arithmetic or invariant failure.
pub fn simulate(
    tasks: &TaskSet<'_>,
    policy: SchedulingPolicy,
    horizon: Instant,
    step_budget: Budget,
    timeline: &mut [Option<TimelineSegment>],
) -> Result<SimulationTermination, SimulationError> {
    timeline::TimelineWriter::new(timeline).map_err(|error| {
        SimulationError(Failure::Engine(engine::SimulationError::Timeline(error)))
    })?;
    if timeline.iter().any(Option::is_some) {
        return Err(SimulationError(Failure::TimelineNotEmpty));
    }
    let mut active = [const { None }; engine::MAX_ACTIVE_JOBS];
    engine::run_simulation(tasks, policy, horizon, step_budget, &mut active, timeline)
        .map_err(|error| SimulationError(Failure::Engine(error)))
}

pub use termination::SimulationTermination;
pub use timeline::{ProcessorState, TimelineSegment};

fn bind_active_state_contract<'scratch, 'tasks>(
    scratch: &'scratch mut [Option<Job>],
    tasks: &crate::TaskSet<'tasks>,
    task_id: crate::TaskId,
    release: crate::Instant,
    requested: crate::Duration,
) -> Result<usize, state::ActiveStateError> {
    let mut active = ActiveState::new(scratch, tasks)?;
    let _ = active.is_empty();
    let _ = active.get(task_id);
    active.admit_release(task_id, release)?;
    active.execute(task_id, requested)?;
    let _ = active.remove(task_id);
    Ok(active.len())
}

const _: () = {
    let _ = bind_active_state_contract;
};
const _: fn(&Job) -> crate::TaskId = Job::task_id;
