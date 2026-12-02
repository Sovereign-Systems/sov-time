// sovereign-rust/v1 {"id":"application.execution","purpose":"Convert admitted inputs and execute bounded domain use cases."}

use sov_time_contracts::{Policy, Scenario};
use sov_time_domain::{
    Budget, Duration, Instant, Limit, RelativeDeadline, SchedulingPolicy, TaskId, TaskParameters,
    TaskSet, analyze, simulate,
};

use crate::{AnalysisReport, ApplicationError, SimulationReport};

/// Analyzes a scenario after converting it into validated domain parameters.
pub fn analyze_scenario(scenario: &Scenario<'_>) -> Result<AnalysisReport, ApplicationError> {
    let tasks = convert_tasks(scenario)?;
    let tasks = TaskSet::new(&tasks, limit(32)?).map_err(ApplicationError::TaskSet)?;
    let options = scenario.options();
    let mut budget = Budget::new(limit(options.analysis_budget)?);
    analyze(&tasks, policy(options.policy), &mut budget)
        .map(AnalysisReport)
        .map_err(ApplicationError::Analysis)
}

/// Runs a scenario with its configured horizon, step budget, and timeline capacity.
pub fn simulate_scenario(scenario: &Scenario<'_>) -> Result<SimulationReport, ApplicationError> {
    let tasks = convert_tasks(scenario)?;
    let tasks = TaskSet::new(&tasks, limit(32)?).map_err(ApplicationError::TaskSet)?;
    let options = scenario.options();
    let capacity =
        usize::try_from(options.timeline_capacity).map_err(|_| ApplicationError::Capacity)?;
    let mut timeline = Vec::new();
    timeline
        .try_reserve_exact(capacity)
        .map_err(|_| ApplicationError::Capacity)?;
    timeline.resize(capacity, None);
    let termination = simulate(
        &tasks,
        policy(options.policy),
        Instant::from_ticks(options.horizon),
        Budget::new(limit(options.step_budget)?),
        &mut timeline,
    )
    .map_err(ApplicationError::Simulation)?;
    Ok(SimulationReport {
        termination,
        timeline,
    })
}

fn limit(value: u32) -> Result<Limit, ApplicationError> {
    Limit::new(value).map_err(ApplicationError::Limit)
}

fn policy(value: Policy) -> SchedulingPolicy {
    match value {
        Policy::EarliestDeadlineFirst => SchedulingPolicy::EarliestDeadlineFirst,
        Policy::RateMonotonic => SchedulingPolicy::RateMonotonic,
        Policy::DeadlineMonotonic => SchedulingPolicy::DeadlineMonotonic,
    }
}

fn convert_tasks(scenario: &Scenario<'_>) -> Result<Vec<TaskParameters>, ApplicationError> {
    let mut tasks = Vec::new();
    tasks
        .try_reserve_exact(scenario.tasks().len())
        .map_err(|_| ApplicationError::Capacity)?;
    for row in scenario.tasks() {
        let id = row.id;
        let deadline = RelativeDeadline::new(Duration::from_ticks(row.deadline))
            .map_err(|cause| ApplicationError::Deadline { id, cause })?;
        let task = TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(row.execution),
            Duration::from_ticks(row.period),
            deadline,
        )
        .map_err(|cause| ApplicationError::Task { id, cause })?;
        tasks.push(task);
    }
    Ok(tasks)
}
