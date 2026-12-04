// sovereign-rust/v1 {"id":"web_ui.workbench","purpose":"Compose structured scenario editing, file transfer, and scheduling results."}

use dioxus::prelude::*;
use sov_time_browser_interop::{
    MAX_SCENARIO_BYTES, ScenarioFile, clear_file_selection, decode_scenario_file, format_task_rows,
    parse_task_text,
};
use sov_time_contracts::Policy;

use crate::editor::{
    COLORS, Draft, FIELDS, TASK_LIMIT, policy_code, policy_name, select_policy, text_error, to_rows,
};
use crate::examples::EXAMPLES;
use crate::results::{ResultsPanel, execute, export};

#[component]
pub(crate) fn Workbench(example: String) -> Element {
    let mut draft = use_signal(|| Draft::preset(&example));
    let mut snapshot = use_signal(|| None);
    let mut selected = use_signal(|| 0_usize);
    let mut raw = use_signal(String::new);
    let mut message = use_signal(String::new);
    let mut file_status = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let mut pending = use_signal(|| None::<ScenarioFile>);
    let mut clear_pending = use_signal(|| false);

    let state = draft.read();
    let policy = state.policy;
    let policy_id = policy_code(policy);
    let [horizon, proof, steps, slots] = &state.bounds;
    let task_count = state.rows.len();
    let at_capacity = task_count == TASK_LIMIT;
    let export_data = use_memo(move || export(&draft.read()));
    let download = export_data.read();
    let upload = pending.read();

    rsx! {
        div { class: "page workbench-page",
            header { class: "workbench-heading",
                div {
                    p { class: "eyebrow", "Scenario editor · Proof · Trace" }
                    h1 { "Scheduling workbench" }
                    p { class: "lede", "Configure a workload, inspect the mathematical result, and explore the processor timeline." }
                }
                a { class: "button secondary", href: "/examples", "Browse examples" }
            }
            div { class: "workbench",
                form { class: "scenario-controls",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let result = execute(&draft.read(), false);
                        selected.set(0);
                        snapshot.set(Some(result));
                    },
                    h2 { "Scenario configuration" }
                    div { class: "scenario-actions",
                        label { "Load example"
                            select { id: "example-picker", value: "", disabled: loading(), onchange: move |event| {
                                if let Some(file) = crate::examples::load(&event.value()) {
                                    pending.set(None);
                                    clear_pending.set(false);
                                    file_status.set(String::new());
                                    draft.set(Draft::from_file(file));
                                    raw.set(String::new());
                                    message.set("Example loaded.".into());
                                    snapshot.set(None);
                                }
                            },
                                option { value: "", "Choose example" }
                                for example in EXAMPLES { option { key: "{example.id}", value: example.id, "{example.title}" } }
                            }
                        }
                        label { r#for: "scenario-file", "Import scenario"
                            input {
                                id: "scenario-file",
                                r#type: "file",
                                accept: ".sov-time,text/plain",
                                disabled: loading(),
                                onchange: move |event: FormEvent| async move {
                                    let files = event.files();
                                    let Some(file) = files.first() else { return; };
                                    if loading() { return; }
                                    clear_file_selection("scenario-file");
                                    pending.set(None);
                                    if usize::try_from(file.size()).map_or(true, |size| size > MAX_SCENARIO_BYTES) {
                                        file_status.set("Scenario file exceeds 65,536 bytes.".into());
                                        return;
                                    }
                                    loading.set(true);
                                    file_status.set("Reading scenario…".into());
                                    let decoded = file.read_bytes().await
                                        .map_err(|_| "Could not read the scenario file.".to_string())
                                        .and_then(|bytes| decode_scenario_file(&bytes)
                                            .map_err(|error| format!("Invalid scenario file: {error:?}")));
                                    loading.set(false);
                                    match decoded {
                                        Ok(file) => {
                                            pending.set(Some(file));
                                            file_status.set("Review the imported scenario before loading it.".into());
                                        }
                                        Err(error) => file_status.set(error),
                                    }
                                },
                            }
                        }
                    }
                    p { aria_live: "polite", "{file_status}" }
                    if let Some(file) = upload.as_ref() {
                        div { class: "import-preview",
                            h3 { "Import preview" }
                            p { "{policy_name(file.options.policy)} · Horizon {file.options.horizon} · {file.tasks.len()} tasks" }
                            pre { "{format_task_rows(&file.tasks)}" }
                            div { class: "actions",
                                button { r#type: "button", id: "apply-import", onclick: move |_| {
                                    let file = pending.write().take();
                                    if let Some(file) = file {
                                        draft.set(Draft::from_file(file));
                                        clear_pending.set(false);
                                        raw.set(String::new());
                                        snapshot.set(None);
                                        file_status.set("Scenario imported.".into());
                                    }
                                }, "Load scenario" }
                                button { r#type: "button", class: "secondary", onclick: move |_| { pending.set(None); file_status.set("Import canceled.".into()); }, "Cancel" }
                            }
                        }
                    }
                    h3 { "Execution settings" }
                    div { class: "bounds",
                        label { r#for: "policy", "Scheduling policy"
                            select { id: "policy", value: policy_id, onchange: move |event| {
                                if let Some(policy) = select_policy(&event.value()) { draft.write().policy = policy; snapshot.set(None); }
                            },
                                option { value: "edf", "Earliest Deadline First (EDF)" }
                                option { value: "rm", "Rate Monotonic (RM)" }
                                option { value: "dm", "Deadline Monotonic (DM)" }
                            }
                        }
                        label { r#for: "horizon", "Horizon (ticks)"
                            input { id: "horizon", inputmode: "numeric", required: true, maxlength: 20, value: "{horizon}", oninput: move |event| { if let Some(bound) = draft.write().bounds.first_mut() { *bound = event.value(); } snapshot.set(None); } }
                        }
                    }
                    p { class: "note", {match policy {
                        Policy::EarliestDeadlineFirst => "EDF dispatches the ready job with the earliest absolute deadline.",
                        Policy::RateMonotonic => "RM gives fixed priority to shorter periods.",
                        Policy::DeadlineMonotonic => "DM gives fixed priority to shorter relative deadlines.",
                    }} " Equal priorities are resolved by task ID." }
                    details { id: "execution-bounds",
                        summary { "Advanced resource bounds" }
                        div { class: "bounds",
                            for (index, label, value, maximum) in [(1, "Analysis budget", proof, 7), (2, "Step budget", steps, 5), (3, "Timeline capacity", slots, 5)] {
                                label { key: "{index}", "{label}"
                                    input { id: "bound-{index}", inputmode: "numeric", maxlength: maximum, value: "{value}", oninput: move |event| {
                                        if let Some(bound) = draft.write().bounds.get_mut(index) { *bound = event.value(); }
                                        snapshot.set(None);
                                    } }
                                }
                            }
                        }
                        p { class: "note", "Maximums: 1,048,576 proof units · 65,536 simulation steps · 16,384 segments." }
                    }
                    div { class: "actions run-actions", role: "group", aria_label: "Run scenario",
                        button { r#type: "submit", disabled: loading(), "Analyze and simulate" }
                        button { r#type: "button", id: "compare", class: "secondary", disabled: loading(), onclick: move |_| {
                            let result = execute(&draft.read(), true);
                            selected.set(0);
                            snapshot.set(Some(result));
                        }, "Compare EDF / RM / DM" }
                        if snapshot.read().is_some() { a { class: "download", href: "#scenario-results", "View results" } }
                        if let Ok((url, name)) = &*download {
                            a { class: "download", href: "{url}", download: "{name}", "Download scenario" }
                        }
                    }
                    div { class: "editor-heading",
                        h3 { "Task editor" }
                        span { class: "mono note", "{task_count} / {TASK_LIMIT}" }
                    }
                    p { id: "task-help", class: "note", "Use distinct IDs and exact integer ticks. Execution (C) is work per job. Period (T) is the time between releases. Deadline (D) is the time allowed after release. Each task must satisfy 0 < C ≤ D ≤ T." }
                    for (index, row) in state.rows.iter().enumerate() {
                        {
                            let number = index.checked_add(1).unwrap_or_default();
                            let errors = state.errors(index, row);
                            rsx! {
                                fieldset { class: "task-row", key: "{index}",
                                    legend { "Task row {number}" }
                                    div { class: "task-fields",
                                        for ((column, value), (name, problem)) in row.fields.iter().enumerate().zip(FIELDS.into_iter().zip(errors)) {
                                            {
                                                let element_id = format!("task-{index}-{column}");
                                                let error_id = format!("{element_id}-error");
                                                let maxlength = if column == 0 { 10 } else { 20 };
                                                rsx! {
                                                    label { key: "{column}", r#for: "{element_id}",
                                                        "{name}"
                                                        input {
                                                            id: "{element_id}", inputmode: "numeric",
                                                            maxlength, value: "{value}",
                                                            aria_label: "{name}, row {number}",
                                                            aria_invalid: if problem.is_some() { "true" } else { "false" },
                                                            aria_describedby: if problem.is_some() { Some(error_id.as_str()) } else { None },
                                                            oninput: move |event| {
                                                                if let Some(field) = draft.write().rows.get_mut(index).and_then(|row| row.fields.get_mut(column)) {
                                                                    *field = event.value();
                                                                }
                                                                snapshot.set(None);
                                                            },
                                                        }
                                                        if let Some(problem) = problem { small { class: "error", id: "{error_id}", aria_live: "polite", "{problem}" } }
                                                    }
                                                }
                                            }
                                        }
                                        label { "Task color"
                                            select {
                                                aria_label: "Task color, row {number}", value: "{row.color}",
                                                onchange: move |event| {
                                                    if let Some(color) = event.value().parse::<usize>().ok().filter(|&color| color < COLORS.len()) {
                                                        if let Some(row) = draft.write().rows.get_mut(index) { row.color = color; }
                                                        snapshot.set(None);
                                                    }
                                                },
                                                for (color, (name, _)) in COLORS.iter().enumerate() {
                                                    option { key: "{color}", value: "{color}", selected: color == row.color, "{name}" }
                                                }
                                            }
                                        }
                                    }
                                    div { class: "row-actions",
                                        button { r#type: "button", class: "ghost", disabled: at_capacity,
                                            aria_label: "Duplicate task row {number}", onclick: move |_| { draft.write().add(Some(index)); snapshot.set(None); }, "Duplicate" }
                                        button { r#type: "button", class: "ghost", aria_label: "Remove task row {number}", onclick: move |_| {
                                            let mut data = draft.write();
                                            if index < data.rows.len() { let _ = data.rows.remove(index); }
                                            snapshot.set(None);
                                        }, "Remove" }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "actions editor-actions",
                        button { r#type: "button", id: "add-task", class: "secondary", disabled: at_capacity, onclick: move |_| { draft.write().add(None); snapshot.set(None); }, "Add task" }
                        button { r#type: "button", class: "ghost", disabled: loading(), onclick: move |_| {
                            pending.set(None); clear_pending.set(false); file_status.set(String::new());
                            draft.set(Draft::preset("basic")); raw.set(String::new()); snapshot.set(None); message.set("Scenario reset.".into());
                        }, "Reset" }
                        button { r#type: "button", class: "ghost", disabled: task_count == 0, onclick: move |_| clear_pending.set(true), "Clear tasks" }
                    }
                    if clear_pending() {
                        div { class: "notice", role: "group", aria_label: "Confirm clearing tasks",
                            p { "Remove all task rows from the current scenario?" }
                            div { class: "actions",
                                button { r#type: "button", onclick: move |_| { draft.write().rows.clear(); clear_pending.set(false); raw.set(String::new()); snapshot.set(None); message.set("Task rows cleared.".into()); }, "Clear all tasks" }
                                button { r#type: "button", class: "secondary", onclick: move |_| clear_pending.set(false), "Keep tasks" }
                            }
                        }
                    }
                    details { id: "raw-editor",
                        summary { "Advanced text editing" }
                        label { r#for: "tasks", "Task rows (ID, C, T, D)" }
                        textarea { id: "tasks", rows: 5, maxlength: 65536, value: "{raw}", oninput: move |event| raw.set(event.value()) }
                        div { class: "actions",
                            button { r#type: "button", class: "secondary", onclick: move |_| {
                                let parsed = draft.read().rows.iter().map(|row| row.task()).collect::<Option<Vec<_>>>();
                                if let Some(tasks) = parsed { raw.set(format_task_rows(&tasks)); }
                                else { message.set("Correct malformed table values before copying.".into()); }
                            }, "Copy table rows" }
                            button { r#type: "button", id: "apply-raw", class: "secondary", onclick: move |_| {
                                let parsed = parse_task_text(&raw.read());
                                match parsed {
                                    Ok(tasks) => {
                                        draft.write().rows = to_rows(tasks);
                                        snapshot.set(None);
                                        message.set("Text rows applied.".into());
                                    }
                                    Err(error) => message.set(text_error(error)),
                                }
                            }, "Apply text rows" }
                        }
                    }
                    p { id: "editor-message", aria_live: "polite", "{message}" }

                }
                section { id: "scenario-results", class: "results-panel", aria_label: "Results", tabindex: "-1",
                    h2 { "Results" }
                    ResultsPanel { snapshot, selected }
                }
            }
        }
    }
}
