// sovereign-rust/v1 {"id":"web_ui.showcase","purpose":"Present the illustrative processor and inspect the actual component graph."}

use std::rc::Rc;

use crate::scene::{Block, Scene};
use dioxus::prelude::*;

#[component]
pub(crate) fn ProcessorShowcase() -> Element {
    let mut three_d = use_signal(|| true);
    let mut selected = use_signal(|| 2_usize);
    let blocks = use_hook(|| {
        let mut scene = vec![
            Block::new(
                [0.0, 0.0, -0.7],
                [13.0, 6.1, 0.38],
                "#19334a",
                "Substrate",
                "Illustrative processor package.",
            ),
            Block::new(
                [0.0, 0.0, -0.25],
                [5.1, 3.5, 0.52],
                "#2d607b",
                "Processor register",
                "Illustrative dispatch destination for a single processor.",
            ),
            Block::new(
                [0.0, 0.0, 0.3],
                [3.3, 2.45, 0.58],
                "#43cee7",
                "Execution",
                "The selected job occupies the single processor.",
            ),
            Block::new(
                [-4.55, -0.8, -0.02],
                [1.4, 1.1, 0.8],
                "#a78bfa",
                "Ready block",
                "Illustrative ready-job data before dispatch.",
            ),
            Block::new(
                [-4.55, 0.88, 0.08],
                [1.4, 1.1, 1.0],
                "#54dfa8",
                "Ready block",
                "Illustrative data belonging to another queued job.",
            ),
            Block::new(
                [-3.0, -0.65, -0.43],
                [1.6, 0.16, 0.12],
                "#63d6f7",
                "Dispatch link",
                "Illustrative data flow into execution.",
            ),
            Block::new(
                [-3.0, 0.66, -0.43],
                [1.6, 0.16, 0.12],
                "#54dfa8",
                "Dispatch link",
                "Illustrative ready data on the same path.",
            ),
            Block::new(
                [3.2, 0.0, -0.43],
                [1.65, 0.19, 0.12],
                "#63d6f7",
                "Trace link",
                "Illustrative output of committed occupancy.",
            ),
            Block::new(
                [4.95, 0.0, -0.07],
                [1.5, 2.06, 0.62],
                "#59dea8",
                "Trace output",
                "Execution and idle intervals form a recorded trace.",
            ),
            Block::new(
                [0.0, -2.6, -0.42],
                [10.2, 0.11, 0.12],
                "#497fa2",
                "Package rail",
                "Illustrative engineering detail.",
            ),
            Block::new(
                [-4.5, -2.05, -0.47],
                [3.6, 0.1, 0.08],
                "#377d91",
                "PCB trace",
                "A substrate path under the ready queue.",
            ),
            Block::new(
                [4.5, 2.05, -0.47],
                [3.6, 0.1, 0.08],
                "#377d91",
                "PCB trace",
                "A substrate path under the trace output.",
            ),
            Block::new(
                [-4.75, 1.92, -0.47],
                [2.9, 0.1, 0.08],
                "#377d91",
                "PCB trace",
                "A substrate path alongside the contacts.",
            ),
            Block::new(
                [0.0, 2.6, -0.42],
                [10.2, 0.11, 0.12],
                "#497fa2",
                "Package rail",
                "Illustrative engineering detail.",
            ),
        ];
        for x in [-1.8, -1.2, -0.6, 0.0, 0.6, 1.2, 1.8] {
            for y in [-1.9, 1.9] {
                scene.push(Block::new(
                    [x, y, -0.22],
                    [0.2, 0.62, 0.13],
                    "#c2ad7c",
                    "Package contact",
                    "Illustrative contact connecting the package to its substrate.",
                ));
            }
        }
        Rc::<[Block]>::from(scene)
    });
    rsx! {
        figure { class: "hero-preview processor-showcase",
            div { class: "preview-head", strong { "Processor showcase" }
                button { class: "secondary", r#type: "button", aria_pressed: "{three_d}", onclick: move |_| three_d.toggle(), if three_d() { "Show 2D illustration" } else { "Open 3D illustration" } }
            }
            if three_d() {
                Scene { name: "Illustrative 3D processor", blocks, selected: selected(), show_marker: matches!(selected(), 2 | 3 | 8), on_select: move |index| selected.set(index) }
                div { class: "scene-parts", role: "group", aria_label: "Illustrative processor objects",
                    for (index, label) in [(3, "Ready queue"), (2, "Execution"), (8, "Trace output")] {
                        button { key: "{index}", r#type: "button", class: "ghost", aria_pressed: if selected() == index { "true" } else { "false" }, onclick: move |_| selected.set(index), "{label}" }
                    }
                    button { class: "secondary", r#type: "button", onclick: move |_| {
                        selected.set(match selected() { 3 => 2, 2 => 8, _ => 3 });
                    }, "Advance illustration" }
                }
            } else {
                img { src: "/brand/schedule.svg", alt: "Illustrative single-processor timeline with two tasks and idle intervals.", width: "600", height: "236" }
            }
            figcaption { "Illustration · Ready jobs → one processor → committed trace" }
            a { class: "preview-link", href: "/workbench?example=basic", "Run a verified example →" }
        }
    }
}

const COMPONENTS: [(&str, &str, &str); 7] = [
    (
        "Browser delivery",
        "NGINX serves the static HTML, JavaScript and WASM assets.",
        "Loads → WASM entry",
    ),
    (
        "WASM entry",
        "The thin browser entry launches the Dioxus product.",
        "Launches → Web UI",
    ),
    (
        "Web UI",
        "Owns editor state, evidence presentation, projection and playback.",
        "Uses → Application, Contracts, Browser interop",
    ),
    (
        "Application",
        "Converts admitted scenarios and calls the analysis and simulation APIs.",
        "Uses → Domain, Contracts",
    ),
    (
        "Browser interop",
        "Adapts browser effects and versioned scenario file I/O.",
        "Uses → Contracts",
    ),
    (
        "Contracts",
        "Validates scenario version, structure, and size bounds.",
        "Project dependencies: none",
    ),
    (
        "Domain",
        "Owns scheduling invariants, exact proofs and deterministic simulation.",
        "Project dependencies: none",
    ),
];

const CONNECTIONS: [&[usize]; 7] = [&[1], &[2], &[3, 4, 5], &[5, 6], &[5], &[], &[]];

#[component]
pub(crate) fn ArchitectureExplorer() -> Element {
    let mut selected = use_signal(|| 2_usize);
    let connections = CONNECTIONS.get(selected()).copied().unwrap_or_default();
    let referenced_by = CONNECTIONS
        .iter()
        .enumerate()
        .filter(|(_, targets)| targets.contains(&selected()))
        .filter_map(|(index, _)| COMPONENTS.get(index).map(|(name, _, _)| *name))
        .collect::<Vec<_>>()
        .join(", ");
    rsx! {
        section { class: "panel architecture",
            h2 { "Architecture explorer" }
            p { "Select a component to inspect its responsibility and dependencies." }
            ol { class: "component-map", aria_label: "Component relationships",
                for (index, (name, _, links)) in COMPONENTS.into_iter().enumerate() {
                    li { key: "{name}",
                        button { r#type: "button", class: "secondary", aria_pressed: if selected() == index { "true" } else { "false" }, "data-connected": if connections.contains(&index) { "true" } else { "false" }, onclick: move |_| selected.set(index),
                            strong { "{name}" }
                            span { "{links}" }
                        }
                    }
                }
            }
            if let Some((name, detail, links)) = COMPONENTS.get(selected()) {
                div { class: "component-detail", aria_live: "polite",
                    h3 { "{name}" }
                    p { "{detail}" }
                    p { class: "mono", "{links}" }
                    if !referenced_by.is_empty() {
                        p { class: "note", "Referenced by {referenced_by}." }
                    }
                }
            }
        }
    }
}
