// sovereign-rust/v1 {"id":"domain.analysis","purpose":"Compose exact bounded schedulability-analysis values and algorithms."}

//! Internal exact schedulability-analysis composition.

mod outcome;
mod proof;
mod utilization;

pub(crate) use crate::scheduler::SchedulingPolicy;

const _: fn(&crate::TaskSet<'_>, SchedulingPolicy, &mut crate::Budget) -> proof::Result =
    proof::analyze;
