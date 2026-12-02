// sovereign-rust/v1 {"id":"domain.scheduler","purpose":"Compose deterministic scheduling-policy vocabulary and admitted bounded scheduling algorithms."}

//! Internal deterministic scheduling-domain composition.
//!
//! D07 owns scheduling-policy vocabulary. D08 adds bounded EDF selection,
//! D09 adds bounded rate-monotonic selection, and D10 adds bounded
//! deadline-monotonic selection over D14-owned canonical active task/job state
//! without introducing duplicate readiness or priority state.

mod deadline_monotonic;
mod edf;
mod policy;
mod rate_monotonic;

pub(crate) use deadline_monotonic::select_deadline_monotonic;
pub(crate) use edf::select_earliest_deadline;
pub(crate) use policy::SchedulingPolicy;
pub(crate) use policy::{compare_deadline_monotonic, compare_rate_monotonic};
pub(crate) use rate_monotonic::select_rate_monotonic;
