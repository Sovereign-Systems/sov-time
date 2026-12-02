// sovereign-rust/v1 {"id":"domain.root","purpose":"Compose the domain crate policy, owned modules, and deliberate minimal public facade."}

#![no_std]

//! Deterministic bounded scheduling-domain foundations for SOV-TIME.
//!
//! This crate owns pure explicit-input domain semantics. It does not own
//! browser, filesystem, network, environment, wall-clock, randomness,
//! telemetry, persistence, or UI-framework effects.
//!
//! The current public surface is limited to validated finite limits, abstract
//! checked time primitives, bounded resource-accounting state, stable task
//! identity, validated periodic task parameters, a bounded borrowed task-set
//! view, a validated relative-deadline scalar, and bounded schedulability analysis.
//! The finite simulation API returns a caller-owned occupancy timeline. No no-heap, timing, WCET, or release
//! claim is established by source syntax alone.
//!
//! # Construct a validated periodic task set
//!
//! ```
//! use sov_time_domain::{Duration, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};
//!
//! # fn main() -> Result<(), &'static str> {
//! let deadline = RelativeDeadline::new(Duration::from_ticks(4))
//!     .map_err(|_| "invalid deadline")?;
//! let task = TaskParameters::new(
//!     TaskId::from_raw(7),
//!     Duration::from_ticks(2),
//!     Duration::from_ticks(5),
//!     deadline,
//! )
//! .map_err(|_| "invalid task")?;
//! let tasks = [task];
//! let limit = Limit::new(1).map_err(|_| "invalid task limit")?;
//! let set = TaskSet::new(&tasks, limit).map_err(|_| "invalid task set")?;
//! assert_eq!(set.tasks(), &tasks);
//! # Ok(())
//! # }
//! ```
//!
//! Construct limits through their checked constructor.
//!
//! ```compile_fail,E0423
//! use sov_time_domain::Limit;
//!
//! let _invalid = Limit(0);
//! ```
//!
//! Task invariants also prevent direct initialization of task parameters.
//!
//! ```compile_fail,E0451
//! use sov_time_domain::{Duration, RelativeDeadline, TaskId, TaskParameters};
//!
//! fn bypass_validation(deadline: RelativeDeadline) -> TaskParameters {
//!     TaskParameters {
//!         id: TaskId::from_raw(7),
//!         execution: Duration::from_ticks(0),
//!         period: Duration::from_ticks(5),
//!         deadline,
//!     }
//! }
//! ```
//!
//! The crate root exposes supported operations. Their implementation modules are private.
//!
//! ```compile_fail,E0603
//! use sov_time_domain::analysis;
//! ```
//!
//! ```compile_fail,E0603
//! use sov_time_domain::simulation;
//! ```

mod analysis;
mod error;
mod limits;
mod resource;
mod scheduler;
mod simulation;
mod task;
mod time;

pub use analysis::{
    AnalysisError, AnalysisInconclusive, AnalysisOutcome, AnalysisResult, AnalysisWitness, analyze,
};
pub use error::LimitError;
pub use limits::Limit;
pub use resource::{Budget, BudgetError, CapacityError, CapacityState};
pub use scheduler::SchedulingPolicy;
pub use simulation::{
    ProcessorState, SimulationError, SimulationTermination, TimelineSegment, simulate,
};
pub use task::{
    DeadlineError, RelativeDeadline, TaskId, TaskParameterError, TaskParameters, TaskSet,
    TaskSetError,
};
pub use time::{Duration, Instant, TimeArithmeticError};
