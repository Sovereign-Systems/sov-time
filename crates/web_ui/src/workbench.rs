// sovereign-rust/v1 {"id":"web_ui.workbench","purpose":"Collect scenario input and display typed scheduling results."}

use dioxus::prelude::*;
use sov_time_application::{
    AnalysisOutcome, AnalysisWitness, ProcessorState, SimulationReport, SimulationTermination,
    analyze_scenario, simulate_scenario,
};
use sov_time_browser_interop::{
    MAX_SCENARIO_BYTES, TaskTextError, decode_scenario_file, format_task_rows, parse_task_text,
    scenario_download_url,
};
use sov_time_contracts::{Policy, SCHEMA_VERSION, Scenario, ScenarioOptions};

const PAGE_SIZE: usize = 50;

struct Run {
    analysis: String,
    download: String,
    simulation: Result<SimulationReport, String>,
}

fn execute(
    tasks: &str,
    policy: &str,
    horizon: &str,
    proof: &str,
    steps: &str,
    slots: &str,
) -> Result<Run, String> {
    let tasks = parse_task_text(tasks).map_err(|error| match error {
        TaskTextError::TooLarge => "Task input exceeds 65,536 bytes.".into(),
        TaskTextError::TooManyTasks => "Enter at most 32 tasks.".into(),
        TaskTextError::InvalidRow(row) => {
            format!("Row {row} requires four unsigned integers: ID, execution, period, deadline.")
        }
    })?;
    let policy = match policy {
        "rm" => Policy::RateMonotonic,
        "dm" => Policy::DeadlineMonotonic,
        "edf" => Policy::EarliestDeadlineFirst,
        _ => return Err("Choose a scheduling policy.".into()),
    };
    let options = ScenarioOptions {
        policy,
        horizon: horizon.parse().map_err(|_| "Enter a valid horizon.")?,
        analysis_budget: proof.parse().map_err(|_| "Enter a valid proof budget.")?,
        step_budget: steps.parse().map_err(|_| "Enter a valid step budget.")?,
        timeline_capacity: slots
            .parse()
            .map_err(|_| "Enter a valid timeline capacity.")?,
    };
    let scenario = Scenario::new(SCHEMA_VERSION, &tasks, options)
        .map_err(|error| format!("Invalid scenario: {error:?}"))?;
    let analysis = match analyze_scenario(&scenario) {
        Ok(report) => match report.outcome() {
            AnalysisOutcome::Schedulable => "Schedulable".into(),
            AnalysisOutcome::Inconclusive(_) => "Inconclusive: proof budget exhausted.".into(),
            AnalysisOutcome::Unschedulable(witness) => match witness {
                AnalysisWitness::Response {
                    task,
                    response,
                    deadline,
                } => format!(
                    "Unschedulable: task {} response {response} exceeds deadline {deadline}.",
                    task.get()
                ),
                AnalysisWitness::Utilization {
                    numerator,
                    denominator,
                } => format!("Unschedulable: utilization {numerator}/{denominator} exceeds one."),
                AnalysisWitness::Demand { interval, demand } => {
                    format!("Unschedulable: demand {demand} exceeds interval {interval}.")
                }
            },
            AnalysisOutcome::UnsupportedModel(reason) => match *reason {},
        },
        Err(error) => format!("Analysis failed: {error:?}"),
    };
    let simulation =
        simulate_scenario(&scenario).map_err(|error| format!("Simulation failed: {error:?}"));
    Ok(Run {
        analysis,
        download: scenario_download_url(&scenario),
        simulation,
    })
}

fn stop_message(reason: SimulationTermination) -> String {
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

/// Main browser workbench.
#[component]
pub(crate) fn Workbench(example: String) -> Element {
    let preset = crate::examples::load(&example).or_else(|| crate::examples::load("basic"));
    let initial = preset.as_ref().map(|file| file.options);
    let initial_tasks = preset
        .as_ref()
        .map(|file| format_task_rows(&file.tasks))
        .unwrap_or_default();
    let mut tasks = use_signal(|| initial_tasks);
    let mut policy = use_signal(|| -> String {
        initial
            .map_or("edf", |options| match options.policy {
                Policy::EarliestDeadlineFirst => "edf",
                Policy::RateMonotonic => "rm",
                Policy::DeadlineMonotonic => "dm",
            })
            .into()
    });
    let mut horizon = use_signal(|| initial.map_or(20, |options| options.horizon).to_string());
    let mut proof = use_signal(|| {
        initial
            .map_or(4096, |options| options.analysis_budget)
            .to_string()
    });
    let mut steps = use_signal(|| {
        initial
            .map_or(4096, |options| options.step_budget)
            .to_string()
    });
    let mut slots = use_signal(|| {
        initial
            .map_or(1024, |options| options.timeline_capacity)
            .to_string()
    });
    let mut run = use_signal(|| None::<Result<Run, String>>);
    let mut offset = use_signal(|| 0_usize);
    let mut loading = use_signal(|| false);
    let mut file_status = use_signal(String::new);

    rsx! {
        div { class: "page workbench-page",
            header { div { class: "brand", "SOV-TIME" } h1 { "Scheduling workbench" } }
            div { class: "workbench",
                form {
                    onsubmit: move |event| {
                        event.prevent_default();
                        offset.set(0);
                        run.set(Some(execute(&tasks.read(), &policy.read(), &horizon.read(), &proof.read(), &steps.read(), &slots.read())));
                    },
                    h2 { "Scenario" }
                    label { r#for: "scenario-file", "Import scenario" }
                    input {
                        id: "scenario-file",
                        class: "scenario-file",
                        r#type: "file",
                        accept: ".sov-time,text/plain",
                        disabled: loading(),
                        onchange: move |event: FormEvent| async move {
                            let files = event.files();
                            let Some(file) = files.first() else { return };
                            if loading() { return; }
                            if usize::try_from(file.size()).map_or(true, |size| size > MAX_SCENARIO_BYTES) {
                                file_status.set("Scenario file exceeds 65,536 bytes.".into());
                                return;
                            }
                            loading.set(true);
                            file_status.set("Reading scenario…".into());
                            let imported = file.read_bytes().await
                                .map_err(|_| "Could not read the scenario file.".to_string())
                                .and_then(|bytes| decode_scenario_file(&bytes)
                                    .map_err(|error| format!("Invalid scenario file: {error:?}")));
                            loading.set(false);
                            match imported {
                                Err(error) => file_status.set(error),
                                Ok(scenario) => {
                                    let options = scenario.options;
                                    tasks.set(format_task_rows(&scenario.tasks));
                                    policy.set(match options.policy {
                                        Policy::EarliestDeadlineFirst => "edf",
                                        Policy::RateMonotonic => "rm",
                                        Policy::DeadlineMonotonic => "dm",
                                    }.into());
                                    horizon.set(options.horizon.to_string());
                                    proof.set(options.analysis_budget.to_string());
                                    steps.set(options.step_budget.to_string());
                                    slots.set(options.timeline_capacity.to_string());
                                    run.set(None);
                                    file_status.set("Scenario imported.".into());
                                }
                            }
                        },
                    }
                    if !file_status.read().is_empty() {
                        p { aria_live: "polite", "{file_status}" }
                    }
                    label { r#for: "tasks", "Task rows" }
                    p { id: "task-help", "One row per task: ID, execution, period, deadline. All times are ticks." }
                    textarea { id: "tasks", aria_describedby: "task-help", rows: 8, maxlength: 65536, value: "{tasks}", oninput: move |e| tasks.set(e.value()) }
                    label { r#for: "policy", "Policy" }
                    select { id: "policy", value: "{policy}", onchange: move |e| policy.set(e.value()),
                        option { value: "edf", "Earliest deadline first" }
                        option { value: "rm", "Rate monotonic" }
                        option { value: "dm", "Deadline monotonic" }
                    }
                    div { class: "bounds",
                        label { "Horizon (ticks)" input { inputmode: "numeric", required: true, maxlength: 20, value: "{horizon}", oninput: move |e| horizon.set(e.value()) } }
                        label { "Analysis budget" input { inputmode: "numeric", required: true, maxlength: 7, value: "{proof}", oninput: move |e| proof.set(e.value()) } }
                        label { "Step budget" input { inputmode: "numeric", required: true, maxlength: 5, value: "{steps}", oninput: move |e| steps.set(e.value()) } }
                        label { "Timeline capacity" input { inputmode: "numeric", required: true, maxlength: 5, value: "{slots}", oninput: move |e| slots.set(e.value()) } }
                    }
                    button { r#type: "submit", disabled: loading(), "Analyze and simulate" }
                }
                section { aria_label: "Results",
                    h2 { "Results" }
                    div { role: "status",
                        match run.read().as_ref() {
                            None => rsx! { p { "Run the scenario to inspect results." } },
                            Some(Err(error)) => rsx! { p { class: "error", "{error}" } },
                            Some(Ok(result)) => rsx! {
                                a { class: "download", href: "{result.download}", download: "scenario.sov-time", "Download scenario" }
                                h3 { "Analysis" }
                                p { "{result.analysis}" }
                                h3 { "Simulation" }
                                match &result.simulation {
                                    Err(error) => rsx! { p { class: "error", "{error}" } },
                                    Ok(report) => {
                                        let total = report.segments().count();
                                        let start = offset();
                                        let next = start.checked_add(PAGE_SIZE).filter(|&value| value < total);
                                        let previous = start.checked_sub(PAGE_SIZE);
                                        let status = stop_message(report.termination());
                                        rsx! {
                                            p { "{status}" }
                                            p { "{total} timeline segments" }
                                            if total > 0 {
                                                table {
                                                    caption { "Processor occupancy (ticks)" }
                                                    thead { tr { th { scope: "col", "Start" } th { scope: "col", "End" } th { scope: "col", "Processor" } } }
                                                    tbody {
                                                        for segment in report.segments().skip(start).take(PAGE_SIZE) {
                                                            tr {
                                                                td { "{segment.start().ticks()}" }
                                                                td { "{segment.end().ticks()}" }
                                                                td { {match segment.state() {
                                                                    ProcessorState::Idle => "Idle".into(),
                                                                    ProcessorState::Running(task) => format!("Task {}", task.get()),
                                                                }} }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            if total > PAGE_SIZE {
                                                nav { aria_label: "Timeline pages",
                                                    button { r#type: "button", disabled: previous.is_none(), onclick: move |_| { if let Some(value) = previous { offset.set(value); } }, "Previous" }
                                                    button { r#type: "button", disabled: next.is_none(), onclick: move |_| { if let Some(value) = next { offset.set(value); } }, "Next" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
