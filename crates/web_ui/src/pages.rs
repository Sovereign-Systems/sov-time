// sovereign-rust/v1 {"id":"web_ui.pages","purpose":"Explain the product, algorithms, architecture, documentation, and public project identity."}

use dioxus::prelude::*;

const REPO: &str = "https://github.com/Sovereign-Systems/sov-time";
const SOURCE: &str = "https://github.com/Sovereign-Systems/sov-time/blob/main";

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
                            a { class: "button secondary", href: REPO, "Explore source code" }
                        }
                        ul { class: "hero-facts", li { "EDF / RM / DM" } li { "Single processor" } li { "Exact integer ticks" } }
                    }
                    figure { class: "hero-preview",
                        div { class: "preview-head",
                            span { class: "preview-dot", aria_hidden: "true" }
                            strong { "Processor occupancy" }
                            span { class: "preview-policy", "EDF" }
                        }
                        img { src: "/brand/schedule.svg", alt: "Illustrative timeline. Task 1 runs from tick 0 to 2, task 2 from 2 to 3, idle from 3 to 5, task 1 from 5 to 7, and idle from 7 to 8.", width: "600", height: "236" }
                        figcaption { "Illustrative trace · Half-open intervals · Tick axis" }
                        a { class: "preview-link", href: "/workbench?example=basic", "Run a verified example →" }
                    }
                }
            }
            section { class: "page home-section",
                p { class: "eyebrow", "One scenario, two kinds of evidence" }
                h2 { "Prove what you can. Inspect what ran." }
                div { class: "feature-grid",
                    article { class: "panel", span { class: "mono accent", "01 / ANALYSIS" }
                        h3 { "Mathematical decisions" }
                        p { "Run exact EDF demand analysis or fixed-priority response-time analysis. Read the witness for a failed condition, with explicit handling for exhausted proof budgets." }
                    }
                    article { class: "panel", span { class: "mono accent", "02 / SIMULATION" }
                        h3 { "Deterministic traces" }
                        p { "Inspect task occupancy, idle intervals, and the first deadline miss over a finite horizon. The same validated scenario and policy produce the same trace." }
                    }
                    article { class: "panel", span { class: "mono accent", "03 / WORKFLOW" }
                        h3 { "Portable scenarios" }
                        p { "Edit bounded task sets and share versioned scenario files. Execution remains in the browser, using WebAssembly and exact decimal input." }
                    }
                }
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
        }
    }
}

pub(crate) fn algorithms() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "Scheduling algorithms" }
            h1 { "Three policies. One explicit model." }
            p { class: "lede", "Tasks are independent and periodic, all first released at tick zero on one preemptive processor. Each task has execution C, period T, and relative deadline D, with 0 < C ≤ D ≤ T. Lower task ID resolves equal priority." }
            div { class: "feature-grid",
                article { class: "panel", h2 { "EDF" } h3 { "Earliest Deadline First" } p { "Dynamic priority: run the ready job with the smallest absolute deadline. Use it to study deadline-oriented dispatch and processor demand." } p { "With implicit deadlines, utilization U = Σ Cᵢ/Tᵢ ≤ 1 is the exact condition. With constrained deadlines, the engine checks demand against finite candidate windows." } }
                article { class: "panel", h2 { "RM" } h3 { "Rate Monotonic" } p { "Fixed priority: shorter period first. It is useful when comparing period-driven execution, especially with implicit deadlines." } p { "RM's optimal fixed-priority assignment claim applies to the admitted implicit-deadline model." } }
                article { class: "panel", h2 { "DM" } h3 { "Deadline Monotonic" } p { "Fixed priority: shorter relative deadline first. It captures tighter relative deadlines even when those tasks have longer periods." } p { "DM's fixed-priority assignment claim applies to the admitted constrained-deadline model." } }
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
            a { class: "button", href: "/workbench?example=compare", "Try the policy comparison" }
        }
    }
}

pub(crate) fn architecture() -> Element {
    rsx! {
        article { class: "page",
            p { class: "eyebrow", "Technical architecture" }
            h1 { "Small boundaries. Traceable decisions." }
            p { class: "lede", "The browser owns interaction. Domain proofs and simulation have no dependency on Dioxus, the DOM, storage, or networking." }
            figure { class: "panel architecture",
                figcaption { "Scenario execution and dependency boundaries" }
                ol { class: "flow",
                    li { strong { "Web entry" } span { "Thin WASM launch" } }
                    li { strong { "Web UI" } span { "Dioxus input and reports" } }
                    li { strong { "Application" } span { "Validate and invoke" } }
                    li { strong { "Domain" } span { "Checked proofs and simulation" } }
                }
                p { "Browser interop reads the file and validates byte bounds. The contracts layer admits versioned tasks and resource limits. Application conversion invokes domain constructors before the engines run." }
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
                article { class: "panel", h2 { "Developer and collaboration" } p { "Explore the maintainer's public GitHub profile and implementation history for Rust, deterministic systems, WebAssembly, and defensive delivery. GitHub is the public route for project collaboration and engineering inquiries." } a { href: "https://github.com/Sovereign-Systems", "Sovereign-Systems on GitHub ↗" } }
            }
            div { class: "actions", a { class: "button", href: REPO, "View the repository" } a { class: "button secondary", href: "{SOURCE}/CONTRIBUTING.md", "Contribute" } }
        }
    }
}
