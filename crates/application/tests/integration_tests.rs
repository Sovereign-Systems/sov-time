// sovereign-rust/v1 {"id":"application.integration","purpose":"Exercise typed scenario admission and domain execution through the application facade."}

use sov_time_application::{ApplicationError, analyze_scenario, simulate_scenario};
use sov_time_contracts::{
    ContractError, Policy, SCHEMA_VERSION, Scenario, ScenarioOptions, TaskInput,
};

fn options() -> ScenarioOptions {
    ScenarioOptions {
        policy: Policy::EarliestDeadlineFirst,
        horizon: 5,
        analysis_budget: 32,
        step_budget: 16,
        timeline_capacity: 4,
    }
}

#[test]
fn scenario_admission_and_execution() -> Result<(), &'static str> {
    let task = TaskInput {
        id: 7,
        execution: 2,
        period: 5,
        deadline: 4,
    };
    assert_eq!(
        Scenario::new(9, &[task], options()).err(),
        Some(ContractError::UnsupportedVersion(9))
    );
    assert_eq!(
        Scenario::new(SCHEMA_VERSION, &[task; 33], options()).err(),
        Some(ContractError::TooManyTasks)
    );
    let invalid_budget = ScenarioOptions {
        analysis_budget: 0,
        ..options()
    };
    assert_eq!(
        Scenario::new(SCHEMA_VERSION, &[task], invalid_budget).err(),
        Some(ContractError::AnalysisBudget)
    );
    let tasks = [task];
    let scenario = Scenario::new(SCHEMA_VERSION, &tasks, options()).map_err(|_| "scenario")?;
    assert!(
        analyze_scenario(&scenario)
            .map_err(|_| "analysis")?
            .is_schedulable()
    );
    assert_eq!(
        simulate_scenario(&scenario)
            .map_err(|_| "simulation")?
            .segments()
            .count(),
        2
    );
    let invalid_tasks = [TaskInput {
        execution: 0,
        ..task
    }];
    let invalid = Scenario::new(SCHEMA_VERSION, &invalid_tasks, options()).map_err(|_| "shape")?;
    assert!(matches!(
        analyze_scenario(&invalid),
        Err(ApplicationError::Task { id: 7, .. })
    ));
    Ok(())
}
