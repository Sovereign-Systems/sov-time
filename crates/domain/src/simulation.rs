// sovereign-rust/v1 {"id":"domain.simulation","purpose":"Compose deterministic bounded simulation job, event, and active-state semantics."}

//! Internal deterministic simulation foundations.
//!
//! D14 owns released-job execution state, event ordering, and bounded active-job
//! membership. Engine orchestration, timeline output, and termination are later
//! increments.

mod event;
mod job;
mod state;

pub(crate) use job::Job;
pub(crate) use state::ActiveState;

fn bind_active_state_contract<'scratch, 'tasks>(
    scratch: &'scratch mut [Option<Job>],
    tasks: &crate::TaskSet<'tasks>,
    job: Job,
    task_id: crate::TaskId,
) -> Result<usize, state::ActiveStateError> {
    let mut active = ActiveState::new(scratch, tasks)?;
    let _ = active.is_empty();
    let _ = active.get(task_id);
    active.admit(job)?;
    let _ = active.remove(task_id);
    Ok(active.len())
}

const _: () = {
    let _ = bind_active_state_contract;
};
const _: fn(&Job) -> crate::TaskId = Job::task_id;
