// sovereign-rust/v1 {"id":"domain.scheduler","purpose":"Compose deterministic scheduling-policy vocabulary and admitted bounded scheduling algorithms."}

//! Internal deterministic scheduling-domain composition.
//!
//! D07 owns scheduling-policy vocabulary. D08 adds bounded EDF selection and
//! D09 adds bounded rate-monotonic selection over D14-owned canonical active
//! task/job state without introducing duplicate readiness or priority state.

mod edf;
mod policy;
mod rate_monotonic;
