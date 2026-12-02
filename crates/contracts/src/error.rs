// sovereign-rust/v1 {"id":"contracts.error","purpose":"Represent scenario admission failures."}

/// Failure at the scenario contract boundary.
#[derive(Debug, Eq, PartialEq)]
pub enum ContractError {
    /// The schema version is unsupported.
    UnsupportedVersion(u16),
    /// The task list exceeds the supported cardinality.
    TooManyTasks,
    /// More than one row has the same task identifier.
    DuplicateTaskId(u32),
    /// Analysis work units are outside the supported range.
    AnalysisBudget,
    /// Simulation step units are outside the supported range.
    StepBudget,
    /// Timeline slots are outside the supported range.
    TimelineCapacity,
}
