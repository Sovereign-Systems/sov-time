// sovereign-rust/v1 {"id":"contracts.scenario","purpose":"Represent shape-validated scenario data with exact tick values."}

use crate::{ContractError, SCHEMA_VERSION};

/// Scheduling policy requested by a scenario.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Policy {
    EarliestDeadlineFirst,
    RateMonotonic,
    DeadlineMonotonic,
}

/// External task row using exact integer ticks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskInput {
    pub id: u32,
    pub execution: u64,
    pub period: u64,
    pub deadline: u64,
}

/// Requested planning and simulation bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScenarioOptions {
    pub policy: Policy,
    pub horizon: u64,
    pub analysis_budget: u32,
    pub step_budget: u32,
    pub timeline_capacity: u32,
}

/// Borrowed scenario after structural admission. Domain invariants are checked
/// separately when the application converts each task.
#[derive(Debug)]
pub struct Scenario<'a> {
    tasks: &'a [TaskInput],
    options: ScenarioOptions,
}

impl<'a> Scenario<'a> {
    /// Validates the version, task count, unique IDs, and resource bounds.
    pub fn new(
        version: u16,
        tasks: &'a [TaskInput],
        options: ScenarioOptions,
    ) -> Result<Self, ContractError> {
        if version != SCHEMA_VERSION {
            return Err(ContractError::UnsupportedVersion(version));
        }
        if tasks.len() > 32 {
            return Err(ContractError::TooManyTasks);
        }
        if !(1..=1_048_576).contains(&options.analysis_budget) {
            return Err(ContractError::AnalysisBudget);
        }
        if !(1..=65_536).contains(&options.step_budget) {
            return Err(ContractError::StepBudget);
        }
        if !(1..=16_384).contains(&options.timeline_capacity) {
            return Err(ContractError::TimelineCapacity);
        }
        for (index, task) in tasks.iter().enumerate() {
            if tasks
                .iter()
                .take(index)
                .any(|earlier| earlier.id == task.id)
            {
                return Err(ContractError::DuplicateTaskId(task.id));
            }
        }
        Ok(Self { tasks, options })
    }

    /// Returns the scenario's admitted schema version.
    pub fn version(&self) -> u16 {
        SCHEMA_VERSION
    }

    /// Returns the admitted task rows.
    pub fn tasks(&self) -> &'a [TaskInput] {
        self.tasks
    }

    /// Returns the admitted resource and policy options.
    pub fn options(&self) -> ScenarioOptions {
        self.options
    }
}
