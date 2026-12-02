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
#[cfg(test)]
pub(crate) use termination::SimulationTermination;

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
