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

const _: fn() -> ActiveState = ActiveState::new;
const _: fn(&Job) -> crate::TaskId = Job::task_id;
