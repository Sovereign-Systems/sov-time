// sovereign-rust/v1 {"id":"application.error","purpose":"Preserve boundary and domain failures during orchestration."}

use sov_time_domain::{
    AnalysisError, DeadlineError, LimitError, SimulationError, TaskParameterError, TaskSetError,
};

/// Failure to translate or evaluate an admitted scenario.
#[derive(Debug)]
pub enum ApplicationError {
    /// Task deadline rejected by the domain.
    Deadline { id: u32, cause: DeadlineError },
    /// Other task parameters rejected by the domain.
    Task { id: u32, cause: TaskParameterError },
    /// Domain task-set validation failed.
    TaskSet(TaskSetError),
    /// A resource limit could not be represented.
    Limit(LimitError),
    /// A bounded result buffer could not be reserved.
    Capacity,
    /// Analysis execution failed.
    Analysis(AnalysisError),
    /// Simulation execution failed.
    Simulation(SimulationError),
}
