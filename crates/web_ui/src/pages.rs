// sovereign-rust/v1 {"id":"web_ui.pages","purpose":"Explain the product, algorithms, architecture, documentation, and public project identity."}

use crate::editor::Draft;
use crate::results::{ResultsPanel, execute};
use crate::showcase::{ArchitectureExplorer, ProcessorShowcase};
use dioxus::prelude::*;

const REPO: &str = "https://github.com/Sovereign-Systems/sov-time";
const SOURCE: &str = "https://github.com/Sovereign-Systems/sov-time/blob/main";

#[component]
fn SchedulingDemo() -> Element {
    let mut snapshot = use_signal(|| None);
    let mut selected = use_signal(|| 0_usize);
    let workload = crate::examples::load("compare");
    rsx! {
        section { class: "panel product-demo", aria_label: "Live scheduling demonstration",
            id: "live-comparison",
            div { class: "demo-header",
                div {
                    h2 { "Run one workload under three policies." }
                    p { "Two jobs are released at tick zero. Task 1 has the shorter period, and Task 2 has the earlier deadline. Compare which job runs first." }
                }
                button { r#type: "button", id: "run-demo", onclick: move |_| {
                    selected.set(0);
                    snapshot.set(Some(execute(&Draft::preset("compare"), true)));
                }, "Run live comparison" }
            }
            div { class: "table-scroll demo-tasks", role: "region", tabindex: "0", aria_label: "Demo workload",
                table {
                    caption { "Periodic workload · C, T and D in ticks" }
                    thead { tr { th { scope: "col", "Task" } th { scope: "col", "Execution" } th { scope: "col", "Period" } th { scope: "col", "Deadline" } } }
                    tbody {
                        if let Some(workload) = &workload {
                            for task in &workload.tasks {
                                tr { key: "{task.id}", th { scope: "row", "{task.id}" } td { "{task.execution}" } td { "{task.period}" } td { "{task.deadline}" } }
                            }
                        }
                    }
                }
            }
            if snapshot.read().is_some() {
                div { class: "demo-results", ResultsPanel { snapshot, selected } }
            }
            a { class: "button secondary", href: "/workbench?example=compare", "Open this workload in the Workbench" }
        }
    }
}

pub(crate) fn home() -> Element {
    rsx! {
        div { class: "home",
            section { class: "hero",
                div { class: "hero-inner",
                    div { class: "hero-copy",
                        p { class: "eyebrow", "Real-time systems · Browser workbench" }
                        h1 { "Deterministic " span { class: "nowrap", "real-time" } " scheduling," span { class: "hero-accent", " engineered in Rust." } }
                        p { class: "lede", "Analyze, simulate, and understand periodic real-time workloads with a bounded scheduling engine running directly in your browser." }
                        div { class: "actions",
                            a { class: "button", href: "/workbench", "Launch Workbench" }
                            a { class: "button secondary", href: "#live-comparison", "Try the live comparison" }
                        }
                        ul { class: "hero-facts", li { "EDF / RM / DM" } li { "Single processor" } li { "Exact integer ticks" } }
                    }
                    ProcessorShowcase {}
                }
            }
            section { class: "page home-section",
                SchedulingDemo {}
            }
            section { class: "page home-section",
                p { class: "eyebrow", "One scenario, two kinds of evidence" }
                h2 { "Prove what you can. Inspect what ran." }
                div { class: "feature-grid",
                    article { class: "panel", span { class: "mono accent", "ANALYSIS" }
                        h3 { "Mathematical decisions" }
                        p { "Run exact EDF demand analysis or fixed-priority response-time analysis. Read the witness for a failed condition, with explicit handling for exhausted proof budgets." }
                    }
                    article { class: "panel", span { class: "mono accent", "SIMULATION" }
                        h3 { "Deterministic traces" }
                        p { "Inspect task occupancy, idle intervals, and the first deadline miss over a finite horizon. The same validated scenario and policy produce the same trace." }
                    }
                    article { class: "panel", span { class: "mono accent", "WORKFLOW" }
                        h3 { "Portable scenarios" }
                        p { "Edit bounded task sets and share versioned scenario files. Execution remains in the browser, using WebAssembly and exact decimal input." }
                    }
                }
            }
            section { class: "page home-section",
                h2 { "Where to use SOV-TIME" }
                div { class: "feature-grid",
                    article { class: "panel",
                        h3 { "Embedded and industrial control" }
                        p { "Model periodic sampling and control loops on one preemptive processor. Compare priority assignments under the same timing assumptions." }
                    }
                    article { class: "panel",
                        h3 { "Robotics and real-time software" }
                        p { "Explore which periodic job runs first and where deadlines become tight. Model execution and release timing as explicit inputs." }
                    }
                    article { class: "panel",
                        h3 { "Research and operating systems education" }
                        p { "Share exact scenarios and reproduce proof witnesses, deadline misses and idle intervals in a classroom or a scheduling study." }
                    }
                }
                p { class: "note", "The model covers independent synchronous periodic tasks with constrained deadlines. Hardware timing, device interactions and safety certification require additional evidence." }
            }
            section { class: "showcase-band", div { class: "page split-page",
                div {
                    p { class: "eyebrow", "Engineering evidence" }
                    h2 { "Inspect the code behind the result." }
                    p { class: "lede", "Built for embedded engineers, researchers, and students working with periodic workloads. The source and verification pipeline are open for inspection." }
                    a { class: "button secondary", href: "/architecture", "Explore architecture" }
                }
                ul { class: "evidence-list",
                    li { strong { "Rust domain" } span { "Checked arithmetic, explicit resource bounds, typed outcomes." } }
                    li { strong { "Dioxus + WebAssembly" } span { "Static browser delivery, with the domain independent of the UI." } }
                    li { strong { "Reproducible delivery" } span { "Locked dependencies, build scripts, container and Kubernetes checks." } }
                    li { a { href: "{REPO}/actions/workflows/verify.yml", "Inspect CI runs ↗" } span { "Software tests and delivery checks. Hardware timing and certification are outside their scope." } }
                }
            } }
            section { class: "page home-section contribution-panel",
                div {
                    h2 { "Contribute a scenario or an engineering improvement." }
                    p { "The project keeps deterministic Rust, exact scheduling evidence, browser delivery and defensive verification open for review." }
                }
                div { class: "actions",
                    a { class: "button secondary", href: "{SOURCE}/CONTRIBUTING.md", "Contribution guide" }
                    a { class: "button secondary", href: "/about#collaboration", "Professional collaboration" }
                }
            }
        }
    }
}

pub(crate) fn algorithms() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "Scheduling algorithms" }
            h1 { "Three policies. One explicit model." }
            p { class: "lede", "Tasks are independent and periodic, all first released at tick zero on one preemptive processor. Each task has execution C, period T, and relative deadline D, with 0 < C ≤ D ≤ T. Lower task ID resolves equal priority." }
            nav { class: "actions", aria_label: "Algorithm sections",
                a { class: "button secondary", href: "#edf", "Earliest Deadline First" }
                a { class: "button secondary", href: "#rm", "Rate Monotonic" }
                a { class: "button secondary", href: "#dm", "Deadline Monotonic" }
            }
            div { class: "feature-grid",
                article { class: "panel", id: "edf", h2 { "Earliest Deadline First (EDF)" }
                    p { "Run the ready job with the smallest release tick plus relative deadline. The priority can change as new jobs arrive." }
                    p { "With implicit deadlines, U = Σ Cᵢ/Tᵢ ≤ 1 is the exact utilization condition. With constrained deadlines, check processor demand at candidate deadlines." }
                    pre { "At t = 3: dbf₁(3) + dbf₂(3) = 2 + 2 = 4" }
                    p { "Four ticks of work are due by tick 3 in the worked example." }
                    a { class: "button secondary", href: "/workbench?example=constrained", "Run the demand witness" }
                }
                article { class: "panel", id: "rm", h2 { "Rate Monotonic (RM)" }
                    p { "Give tasks with shorter periods higher fixed priority. The optimal fixed-priority assignment claim applies to the implicit-deadline model." }
                    pre { "Task 2 response iterates: 2 → 4 → 6; D₂ = 5" }
                    p { "For the worked example, task 1 has period 3 and execution 2. Its interference drives task 2 beyond its deadline." }
                    a { class: "button secondary", href: "/workbench?example=miss", "Run the response witness" }
                }
                article { class: "panel", id: "dm", h2 { "Deadline Monotonic (DM)" }
                    p { "Give tasks with shorter relative deadlines higher fixed priority. This assignment applies to the admitted constrained-deadline model." }
                    pre { "D₂ = 1 < D₁ = 4; Task 2 runs on [0, 1)" }
                    p { "In the comparison workload, task 2 has the longer period and the tighter deadline, so it runs first under DM." }
                    a { class: "button secondary", href: "/workbench?example=compare", "Run the priority comparison" }
                }
            }
            section { class: "prose panel",
                h2 { "Analysis and simulation" }
                p { "For RM and DM, response-time analysis iterates a checked interference recurrence. A result at or below the deadline must also reach a fixed point." }
                pre { "Rᵢ⁽ᵏ⁺¹⁾ = Cᵢ + Σⱼ∈hp(i) ⌈Rᵢ⁽ᵏ⁾ / Tⱼ⌉ Cⱼ" }
                p { "EDF with constrained deadlines tests demand at supported absolute-deadline points within a bounded busy period." }
                pre { "dbfᵢ(t) = max(0, ⌊(t − Dᵢ) / Tᵢ⌋ + 1) Cᵢ" }
                p { "Simulation reports a finite trace, including its actual stop reason. Proof budgets can yield an inconclusive result. The supported model excludes jitter, blocking, task dependencies, and multiple processors." }
                a { href: "{SOURCE}/docs/MATHEMATICAL_MODEL.md", "Mathematical model, independent vectors, and references ↗" }
            }
            SchedulingDemo {}
        }
    }
}

pub(crate) fn architecture() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "Technical architecture" }
            h1 { "Small boundaries. Traceable decisions." }
            p { class: "lede", "The browser owns interaction. Domain proofs and simulation have no dependency on Dioxus, the DOM, storage, or networking." }
            ArchitectureExplorer {}
            section { class: "panel architecture-flow",
                h2 { "From a scenario file to a scheduling result" }
                ol { class: "flow-steps",
                    li { strong { "Browser input" } p { "The UI reads a bounded local file or exact decimal form fields. Browser interop handles file format and browser effects." } }
                    li { strong { "Validated scenario" } p { "Contracts check the schema, identities and resource settings. Application orchestration validates task parameters and owns bounded result storage." } }
                    li { strong { "Isolated mathematics" } p { "The Rust domain owns admission invariants, analysis and simulation. It consumes validated inputs and caller-provided resources." } }
                    li { strong { "Typed evidence" } p { "The browser presents proof decisions and committed intervals. Input failures, execution failures and budget exhaustion each retain their own meaning." } }
                }
            }
            div { class: "feature-grid",
                article { class: "panel", h2 { "Contracts + interop" } p { "Decimal-integer scenario input stays exact across the browser boundary. Raw input has byte and task limits. Import errors stay distinct from domain failures." } }
                article { class: "panel", h2 { "Why Rust" } p { "Checked numeric operations, immutable validated types, and explicit outcomes support this deterministic model. The domain remains no_std and uses caller-owned simulation storage." } }
                article { class: "panel", h2 { "Verification and delivery" } p { "Native tests, dependency audit, a WASM build, browser tests, a restricted static image, and a temporary Kubernetes rollout are part of CI." } }
            }
            p { class: "actions", a { class: "button secondary", href: "{SOURCE}/docs/ARCHITECTURE.md", "Detailed component boundaries ↗" } a { class: "button secondary", href: "{REPO}/actions/workflows/verify.yml", "Verification pipeline ↗" } }
        }
    }
}

pub(crate) fn docs() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "Documentation" }
            h1 { "Run it. Understand it. Reproduce it." }
            p { class: "lede", "Use the browser workbench directly or build the same client from the repository." }
            div { class: "feature-grid",
                article { class: "panel", h2 { "Use the workbench" } p { "Load an example or enter tasks, then choose the policy and horizon. Analyze and simulate to see the proof outcome and finite trace. You can export the current validated scenario settings." } a { href: "/workbench", "Open Workbench →" } }
                article { class: "panel", h2 { "Interpret the result" } p { "A failed condition includes its witness. An inconclusive proof ran out of work budget. Execution failures indicate input or arithmetic issues. A complete timeline covers only its stated horizon. Inputs outside the constrained-deadline model are rejected before the current analysis runs." } a { href: "/algorithms", "Read the model →" } }
                article { class: "panel", h2 { "Build and verify" } p { "Use the pinned Rust and wasm-bindgen versions from the deployment guide. CI exercises the same static assets inside a container and a temporary cluster." } a { href: "{SOURCE}/docs/DEPLOYMENT.md", "Quick start and delivery ↗" } }
            }
            section { class: "prose panel",
                h2 { "Reproducible scenario files" }
                p { "The UTF-8 file contains a version header, scheduling policy and resource settings, followed by exact task rows in ID, C, T, D order." }
                pre { "SOV-TIME,1\nedf,20,4096,4096,1024\n1,1,4,2\n2,1,5,5" }
                ul {
                    li { a { href: "{SOURCE}/docs/API_GUIDE.md", "Rust API guide ↗" } }
                    li { a { href: "{SOURCE}/docs/TESTING.md", "Tests and browser verification ↗" } }
                    li { a { href: "{SOURCE}/CONTRIBUTING.md", "Contribution instructions ↗" } }
                    li { a { href: "{SOURCE}/SECURITY.md", "Security reporting ↗" } }
                }
            }
        }
    }
}

pub(crate) fn about() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "About SOV-TIME" }
            h1 { "An open engineering workbench." }
            p { class: "lede", "SOV-TIME makes the assumptions, evidence, and limits of real-time scheduling visible in a reproducible browser application." }
            div { class: "feature-grid",
                article { class: "panel", h2 { "Engineering philosophy" } p { "Use explicit models, stable ordering, checked arithmetic, and bounded work. Keep mathematical proofs, observed traces, and operational errors distinct." } }
                article { class: "panel", h2 { "Project direction" } p { "The focus is deeper evidence and better tooling for the present single-processor model, with examples and source that engineers and students can reproduce." } }
                article { class: "panel", h2 { "Engineering demonstrated here" } p { "The repository shows deterministic systems programming, versioned scenario contracts, Rust-to-WASM browser integration, bounded visualization and tests against a restricted container and Kubernetes." } a { href: "/architecture", "Inspect the architecture" } }
            }
            section { class: "panel contribution-panel", id: "collaboration",
                div {
                    h2 { "Let's build reliable engineering software." }
                    p { "Areas for collaboration include Rust systems software, embedded tooling, WebAssembly applications, architecture, performance engineering, defensive software security and engineering verification." }
                    p { "Sovereign-Systems is the public organization behind SOV-TIME. Its repository history, tests and issue tracker show how the project is built and reviewed." }
                }
                div { class: "actions",
                    a { class: "button secondary", href: "https://github.com/Sovereign-Systems", "Sovereign-Systems on GitHub" }
                    a { class: "button secondary", href: "{REPO}/issues", "Discuss the project on GitHub" }
                }
            }
            div { class: "actions", a { class: "button", href: REPO, "View the repository" } a { class: "button secondary", href: "{SOURCE}/CONTRIBUTING.md", "Contribute" } }
        }
    }
}
