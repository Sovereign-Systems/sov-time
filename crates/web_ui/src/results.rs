// sovereign-rust/v1 {"id":"web_ui.results","purpose":"Present separate analysis decisions and finite simulation observations for one or several policies."}

use dioxus::prelude::*;
use sov_time_application::{
    AnalysisOutcome, AnalysisReport, AnalysisWitness, ApplicationError, SimulationReport,
    SimulationTermination, analyze_scenario, simulate_scenario,
};
use sov_time_browser_interop::scenario_download_url;
use sov_time_contracts::{ContractError, Policy, SCHEMA_VERSION, Scenario, ScenarioOptions};

use crate::editor::{Draft, policy_code, policy_name};
use crate::timeline::Timeline;

struct PolicyRun {
    policy: Policy,
    analysis: Result<AnalysisReport, ApplicationError>,
    simulation: Result<SimulationReport, ApplicationError>,
}

pub(crate) struct Results {
    runs: Vec<PolicyRun>,
    colors: Vec<(u32, usize)>,
}

fn input_error(error: ContractError) -> String {
    match error {
        ContractError::TooManyTasks => "Enter at most 32 tasks.".into(),
        ContractError::DuplicateTaskId(id) => format!("Task ID {id} occurs more than once."),
        ContractError::AnalysisBudget => "The analysis budget must be 1–1,048,576.".into(),
        ContractError::StepBudget => "The simulation step budget must be 1–65,536.".into(),
        ContractError::TimelineCapacity => "Timeline capacity must be 1–16,384.".into(),
        ContractError::UnsupportedVersion(version) => {
            format!("Scenario version {version} is unsupported.")
        }
    }
}

pub(crate) fn export(draft: &Draft) -> Result<(String, String), String> {
    let (tasks, options) = draft.tasks_and_options()?;
    let scenario = Scenario::new(SCHEMA_VERSION, &tasks, options).map_err(input_error)?;
    let name = format!(
        "sov-time-{}-{}ticks.sov-time",
        policy_code(options.policy),
        options.horizon
    );
    Ok((scenario_download_url(&scenario), name))
}

pub(crate) fn execute(draft: &Draft, compare: bool) -> Result<Results, String> {
    let (tasks, options) = draft.tasks_and_options()?;
    let policies = if compare {
        vec![
            Policy::EarliestDeadlineFirst,
            Policy::RateMonotonic,
            Policy::DeadlineMonotonic,
        ]
    } else {
        vec![options.policy]
    };
    let colors = tasks
        .iter()
        .zip(&draft.rows)
        .map(|(task, row)| (task.id, row.color))
        .collect();
    let mut runs = Vec::with_capacity(policies.len());
    for policy in policies {
        let scenario = Scenario::new(
            SCHEMA_VERSION,
            &tasks,
            ScenarioOptions { policy, ..options },
        )
        .map_err(input_error)?;
        runs.push(PolicyRun {
            policy,
            analysis: analyze_scenario(&scenario),
            simulation: simulate_scenario(&scenario),
        });
    }
    Ok(Results { runs, colors })
}

fn decision(outcome: &AnalysisOutcome) -> &'static str {
    match outcome {
        AnalysisOutcome::Schedulable => "Schedulable",
        AnalysisOutcome::Unschedulable(_) => "Unschedulable",
        AnalysisOutcome::Inconclusive(_) => "Inconclusive",
        AnalysisOutcome::UnsupportedModel(reason) => match *reason {},
    }
}

fn decision_class(outcome: &AnalysisOutcome) -> &'static str {
    match outcome {
        AnalysisOutcome::Schedulable => "good",
        AnalysisOutcome::Unschedulable(_) => "bad",
        AnalysisOutcome::Inconclusive(_) => "caution",
        AnalysisOutcome::UnsupportedModel(reason) => match *reason {},
    }
}

fn evidence(outcome: &AnalysisOutcome) -> String {
    match outcome {
        AnalysisOutcome::Schedulable => {
            "The applicable mathematical condition is satisfied within the model.".into()
        }
        AnalysisOutcome::Inconclusive(_) => {
            "The proof exhausted its analysis budget before reaching a verdict.".into()
        }
        AnalysisOutcome::Unschedulable(witness) => match witness {
            AnalysisWitness::Response {
                task,
                response,
                deadline,
            } => format!(
                "Task {} response {response} exceeds relative deadline {deadline}.",
                task.get()
            ),
            AnalysisWitness::Utilization {
                numerator,
                denominator,
            } => format!("Exact processor utilization {numerator}/{denominator} exceeds one."),
            AnalysisWitness::Demand { interval, demand } => {
                format!("Processor demand {demand} ticks exceeds the {interval}-tick window.")
            }
        },
        AnalysisOutcome::UnsupportedModel(reason) => match *reason {},
    }
}

fn failure(error: &ApplicationError) -> String {
    match error {
        ApplicationError::Deadline { id, .. } | ApplicationError::Task { id, .. } => format!("Check task {id} and the constraint 0 < C ≤ D ≤ T."),
        ApplicationError::TaskSet(_) => "The domain rejected the task set.".into(),
        ApplicationError::Limit(_) => "One of the execution limits is invalid.".into(),
        ApplicationError::Capacity => "The browser could not reserve result storage.".into(),
        ApplicationError::Analysis(_) => "The analysis could not represent an exact intermediate value or admit the proof budget.".into(),
        ApplicationError::Simulation(_) => "The simulation engine could not complete the operation. Review the horizon and task values.".into(),
    }
}

pub(crate) fn stop_message(reason: SimulationTermination) -> String {
    match reason {
        SimulationTermination::CompletedHorizon { covered_until } => {
            format!("Completed through tick {}.", covered_until.ticks())
        }
        SimulationTermination::DeadlineMiss { task_id, deadline } => format!(
            "Task {} missed its deadline at tick {}.",
            task_id.get(),
            deadline.ticks()
        ),
        SimulationTermination::StepBudgetExhausted {
            covered_until,
            steps_completed,
        } => format!(
            "Step budget exhausted after {steps_completed} steps at tick {}.",
            covered_until.ticks()
        ),
        SimulationTermination::TimelineCapacityExhausted {
            covered_until,
            segments_written,
        } => format!(
            "Timeline filled after {segments_written} segments at tick {}.",
            covered_until.ticks()
        ),
    }
}

pub(crate) fn covered(report: &SimulationReport) -> u64 {
    match report.termination() {
        SimulationTermination::CompletedHorizon { covered_until }
        | SimulationTermination::StepBudgetExhausted { covered_until, .. }
        | SimulationTermination::TimelineCapacityExhausted { covered_until, .. } => {
            covered_until.ticks()
        }
        SimulationTermination::DeadlineMiss { .. } => report
            .segments()
            .last()
            .map_or(0, |segment| segment.end().ticks()),
    }
}

#[component]
pub(crate) fn ResultsPanel(
    snapshot: Signal<Option<Result<Results, String>>>,
    selected: Signal<usize>,
) -> Element {
    let state = snapshot.read();
    let results = match state.as_ref() {
        None => {
            return rsx! { div { class: "empty-output", role: "status", p { "Run the scenario to inspect results." } } };
        }
        Some(Err(error)) => return rsx! { p { role: "status", class: "error", "{error}" } },
        Some(Ok(results)) => results,
    };
    let Some(run) = results.runs.get(selected()) else {
        return rsx! {};
    };
    let run_policy = policy_code(run.policy);
    rsx! {
        if results.runs.len() > 1 {
            div { class: "table-scroll", tabindex: "0", role: "region", aria_label: "Policy comparison",
                table {
                    caption { "Identical tasks, horizon and budgets" }
                    thead { tr { th { scope: "col", "Policy" } th { scope: "col", "Analysis" } th { scope: "col", "Simulation" } th { scope: "col", "Covered ticks" } } }
                    tbody {
                        for (index, candidate) in results.runs.iter().enumerate() {
                            tr { key: "{index}",
                                th { scope: "row",
                                    button { r#type: "button", class: "secondary", aria_pressed: if index == selected() { "true" } else { "false" }, onclick: move |_| selected.set(index), "{policy_name(candidate.policy)}" }
                                }
                                td { "{candidate.analysis.as_ref().map_or(\"Execution failure\", |value| decision(value.outcome()))}" }
                                td { "{candidate.simulation.as_ref().map_or_else(|_| \"Execution failure\".into(), |value| stop_message(value.termination()))}" }
                                td { "{candidate.simulation.as_ref().map_or_else(|_| \"—\".into(), |value| covered(value).to_string())}" }
                            }
                        }
                    }
                }
            }
        }
        div { role: "status", class: "run-summary",
            h3 { "{policy_name(run.policy)} analysis" }
            match &run.analysis {
                Ok(report) => {
                    let outcome = report.outcome();
                    rsx! {
                        p { class: "verdict {decision_class(outcome)}", "{decision(outcome)}" }
                        p { "{evidence(outcome)}" }
                        if !matches!(outcome, AnalysisOutcome::Unschedulable(AnalysisWitness::Utilization { .. })) {
                            p { class: "note", "The current result provides no exact utilization witness." }
                        }
                    }
                }
                Err(error) => rsx! { p { class: "error", "Analysis execution failure. {failure(error)}" } },
            }
            h3 { "Simulation" }
            match &run.simulation {
                Ok(report) => rsx! { p { "{stop_message(report.termination())}" } },
                Err(error) => rsx! { p { class: "error", "Simulation execution failure. {failure(error)}" } },
            }
        }
        if run.simulation.is_ok() {
            Timeline {
                key: "{run_policy}",
                snapshot,
                policy: run.policy,
            }
        }
    }
}

impl Results {
    pub(crate) fn timeline(&self, policy: Policy) -> Option<(&SimulationReport, &[(u32, usize)])> {
        let run = self.runs.iter().find(|run| run.policy == policy)?;
        Some((run.simulation.as_ref().ok()?, &self.colors))
    }
}
