// sovereign-rust/v1 {"id":"web_ui.examples","purpose":"Present verified scheduling examples and provide their canonical scenario inputs."}

use dioxus::prelude::*;
use sov_time_browser_interop::{ScenarioFile, decode_scenario_file};

pub(crate) struct Example {
    pub id: &'static str,
    pub title: &'static str,
    pub purpose: &'static str,
    pub expected: &'static str,
    pub file: &'static str,
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        id: "basic",
        title: "A schedulable baseline",
        purpose: "Run a small constrained-deadline workload under EDF.",
        expected: "Schedulable, with idle intervals. Independent reference vector EDF-DBF-V002.",
        file: "SOV-TIME,1\nedf,20,4096,4096,1024\n1,1,4,2\n2,1,5,5\n",
    },
    Example {
        id: "overload",
        title: "Processor overload",
        purpose: "See an exact utilization witness under implicit deadlines.",
        expected: "Unschedulable with utilization 7/6. EDF-U-V002; 1/2 + 2/3 = 7/6.",
        file: "SOV-TIME,1\nedf,20,64,64,64\n1,1,2,2\n2,2,3,3\n",
    },
    Example {
        id: "constrained",
        title: "Demand exceeds the window",
        purpose: "Show why utilization below one cannot prove constrained-deadline schedulability.",
        expected: "Four ticks are due by tick 3. EDF-DBF-V001 demand witness.",
        file: "SOV-TIME,1\nedf,12,128,64,64\n1,2,5,2\n2,2,7,3\n",
    },
    Example {
        id: "tie",
        title: "Equal-priority tie",
        purpose: "Observe deterministic dispatch when absolute deadlines are equal.",
        expected: "Task 2 executes before task 7 at tick 0 because lower ID breaks the tie.",
        file: "SOV-TIME,1\nedf,4,64,64,64\n7,1,4,4\n2,1,4,4\n",
    },
    Example {
        id: "miss",
        title: "First deadline miss",
        purpose: "Inspect a fixed-priority response witness and the finite simulation's stop.",
        expected: "RM response iterate 6 exceeds task 2's deadline 5. Simulation stops at tick 5 (RTA-V002).",
        file: "SOV-TIME,1\nrm,20,64,64,64\n1,2,3,3\n2,2,5,5\n",
    },
    Example {
        id: "exact",
        title: "Completion at the deadline",
        purpose: "Observe the inclusive completion check at the end of a half-open segment.",
        expected: "The job runs on [0, 2) and completes at deadline 2. The horizon completes.",
        file: "SOV-TIME,1\nedf,2,64,64,64\n1,2,4,2\n",
    },
    Example {
        id: "idle",
        title: "Idle processor intervals",
        purpose: "Read idle occupancy directly from the timeline.",
        expected: "One tick of work followed by [1, 4) idle. The period is four ticks.",
        file: "SOV-TIME,1\nedf,4,64,64,64\n1,1,4,4\n",
    },
    Example {
        id: "compare",
        title: "Same workload, different priorities",
        purpose: "Compare fixed priority by period with priority by relative deadline.",
        expected: "RM misses task 2 at tick 1. EDF and DM meet this model's deadlines. Task 2 must receive the first tick.",
        file: "SOV-TIME,1\nrm,20,128,128,128\n1,2,4,4\n2,1,5,1\n",
    },
    Example {
        id: "budget",
        title: "Budget-limited evidence",
        purpose: "Separate incomplete analysis from a mathematical verdict.",
        expected: "The proof is inconclusive after one unit and simulation stops at its step limit.",
        file: "SOV-TIME,1\nrm,20,1,1,8\n1,2,3,3\n2,2,5,5\n",
    },
    Example {
        id: "proof-budget",
        title: "Proof budget without a trace failure",
        purpose: "Give RM one proof unit and enough simulation resources for the requested window.",
        expected: "The proof is inconclusive. The finite trace covers tick 20.",
        file: "SOV-TIME,1\nrm,20,1,128,64\n1,1,4,4\n2,1,5,5\n",
    },
    Example {
        id: "trace-capacity",
        title: "Timeline storage fills",
        purpose: "Request a feasible workload and allow storage for only the first segment.",
        expected: "Analysis is schedulable. [0, 1) is committed and the timeline fills before the idle segment.",
        file: "SOV-TIME,1\nedf,4,64,64,1\n1,1,4,4\n",
    },
    Example {
        id: "maximum",
        title: "Thirty-two simultaneous releases",
        purpose: "Run the maximum supported task count and inspect how EDF breaks a 32-way tie.",
        expected: "U = 32/64 = 1/2. Tasks 1 to 32 execute in ID order on [0, 32), then the processor is idle through tick 64.",
        file: include_str!("fixtures/maximum.sov-time"),
    },
    Example {
        id: "invalid",
        title: "Invalid execution demand",
        purpose: "Check that task invariants reject execution greater than the deadline.",
        expected: "Task 1 is rejected because C = 3 exceeds D = 2.",
        file: "SOV-TIME,1\nedf,8,32,32,8\n1,3,4,2\n",
    },
];

pub(crate) fn load(id: &str) -> Option<ScenarioFile> {
    let example = EXAMPLES.iter().find(|example| example.id == id)?;
    decode_scenario_file(example.file.as_bytes()).ok()
}

pub(crate) fn library() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "Scenario library" }
            h1 { "Learn from a workload you can run." }
            p { class: "lede", "Every example uses synchronous periodic tasks, one preemptive processor, and integer ticks. Invalid input is included as a separate boundary case." }
            div { class: "example-grid",
                for example in EXAMPLES {
                    article { class: "panel example", key: "{example.id}",
                        h2 { "{example.title}" }
                        p { "{example.purpose}" }
                        pre { "{example.file}" }
                        p { strong { "Expected evidence. " } "{example.expected}" }
                        a { class: "button secondary", href: "/workbench?example={example.id}", "Load in Workbench" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::load;
    use sov_time_application::{
        AnalysisOutcome, AnalysisWitness, ProcessorState, SimulationTermination, analyze_scenario,
        simulate_scenario,
    };
    use sov_time_contracts::{Policy, SCHEMA_VERSION, Scenario};

    #[test]
    fn examples_match_their_documented_evidence() -> Result<(), &'static str> {
        for example in super::EXAMPLES {
            let file = load(example.id).ok_or("example decode")?;
            let scenario = Scenario::new(SCHEMA_VERSION, &file.tasks, file.options)
                .map_err(|_| "example validation")?;
            let analysis = analyze_scenario(&scenario);
            let simulation = simulate_scenario(&scenario);
            if example.id == "invalid" {
                assert!(analysis.is_err() && simulation.is_err());
                continue;
            }
            let report = analysis.map_err(|_| "analysis failed")?;
            let trace = simulation.map_err(|_| "simulation failed")?;
            match example.id {
                "basic" => assert!(
                    report.is_schedulable()
                        && trace
                            .segments()
                            .any(|segment| segment.state() == ProcessorState::Idle)
                ),
                "overload" => assert!(matches!(
                    report.outcome(),
                    AnalysisOutcome::Unschedulable(AnalysisWitness::Utilization {
                        numerator: 7,
                        denominator: 6
                    })
                )),
                "constrained" => assert!(matches!(
                    report.outcome(),
                    AnalysisOutcome::Unschedulable(AnalysisWitness::Demand {
                        demand: 4,
                        interval: 3
                    })
                )),
                "tie" => assert!(
                    matches!(trace.segments().next().map(|segment| segment.state()), Some(ProcessorState::Running(id)) if id.get() == 2)
                ),
                "miss" => assert!(
                    matches!(trace.termination(), SimulationTermination::DeadlineMiss { task_id, deadline } if task_id.get() == 2 && deadline.ticks() == 5)
                ),
                "exact" => assert!(
                    matches!(trace.termination(), SimulationTermination::CompletedHorizon { covered_until } if covered_until.ticks() == 2)
                ),
                "idle" => assert!(trace.segments().any(|s| s.start().ticks() == 1
                    && s.end().ticks() == 4
                    && s.state() == ProcessorState::Idle)),
                "compare" => {
                    assert!(
                        matches!(trace.termination(), SimulationTermination::DeadlineMiss { task_id, deadline } if task_id.get() == 2 && deadline.ticks() == 1)
                    );
                    for policy in [Policy::EarliestDeadlineFirst, Policy::DeadlineMonotonic] {
                        let alternative = Scenario::new(
                            SCHEMA_VERSION,
                            &file.tasks,
                            sov_time_contracts::ScenarioOptions {
                                policy,
                                ..file.options
                            },
                        )
                        .map_err(|_| "comparison scenario")?;
                        assert!(
                            analyze_scenario(&alternative)
                                .map_err(|_| "comparison proof")?
                                .is_schedulable()
                        );
                    }
                }
                "budget" => assert!(
                    matches!(report.outcome(), AnalysisOutcome::Inconclusive(_))
                        && matches!(
                            trace.termination(),
                            SimulationTermination::StepBudgetExhausted { .. }
                        )
                ),
                "proof-budget" => assert!(
                    matches!(report.outcome(), AnalysisOutcome::Inconclusive(_))
                        && matches!(trace.termination(), SimulationTermination::CompletedHorizon { covered_until } if covered_until.ticks() == 20)
                ),
                "trace-capacity" => assert!(
                    report.is_schedulable()
                        && matches!(trace.termination(), SimulationTermination::TimelineCapacityExhausted { covered_until, segments_written: 1 } if covered_until.ticks() == 1)
                ),
                "maximum" => {
                    assert!(report.is_schedulable() && file.tasks.len() == 32);
                    let mut segments = trace.segments();
                    for tick in 0_u32..32 {
                        let segment = segments.next().ok_or("task interval")?;
                        assert_eq!(segment.start().ticks(), u64::from(tick));
                        assert_eq!(segment.end().ticks(), u64::from(tick).saturating_add(1));
                        assert!(
                            matches!(segment.state(), ProcessorState::Running(id) if id.get() == tick.saturating_add(1))
                        );
                    }
                    let idle = segments.next().ok_or("idle interval")?;
                    assert_eq!(idle.state(), ProcessorState::Idle);
                    assert_eq!((idle.start().ticks(), idle.end().ticks()), (32, 64));
                    assert!(segments.next().is_none());
                }
                _ => return Err("unexpected fixture"),
            }
        }
        Ok(())
    }
}
