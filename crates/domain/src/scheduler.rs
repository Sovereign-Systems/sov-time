// sovereign-rust/v1 {"id":"domain.scheduler","purpose":"Compose deterministic scheduling-policy vocabulary and admitted bounded scheduling algorithms."}

//! Internal deterministic scheduling-domain composition.
//!
//! D07 owns scheduling-policy vocabulary. D08 adds bounded EDF selection over
//! D14-owned active-job state without introducing duplicate readiness state.

mod edf;
mod policy;
