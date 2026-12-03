// sovereign-rust/v1 {"id":"web_ui.timeline","purpose":"Render bounded time-scaled SVG segments and accessible exact timeline data."}

use dioxus::prelude::*;
use sov_time_application::{ProcessorState, SimulationTermination, TimelineSegment};
use sov_time_contracts::Policy;

use crate::editor::COLORS;
use crate::results::{Results, covered};

pub(crate) const PAGE: usize = 50;
const PLOT_WIDTH: u128 = 960;

fn plot_x(tick: u64, start: u64, end: u64) -> u128 {
    let span = end.saturating_sub(start);
    u128::from(tick.clamp(start, end).saturating_sub(start))
        .checked_mul(PLOT_WIDTH)
        .and_then(|scaled| scaled.checked_div(u128::from(span)))
        .unwrap_or_default()
}

fn axis_ticks(start: u64, end: u64) -> impl Iterator<Item = u64> {
    let span = u128::from(end.saturating_sub(start));
    let divisions = if span.checked_rem(4) == Some(0) {
        4
    } else if span.checked_rem(2) == Some(0) {
        2
    } else {
        1
    };
    (0..=divisions).filter_map(move |division| {
        let offset = span.checked_mul(division)?.checked_div(divisions)?;
        start.checked_add(u64::try_from(offset).ok()?)
    })
}

pub(crate) fn segment_name(state: ProcessorState) -> String {
    match state {
        ProcessorState::Idle => "Idle".into(),
        ProcessorState::Running(id) => format!("Task {}", id.get()),
    }
}

fn duration(segment: TimelineSegment) -> u64 {
    segment
        .end()
        .ticks()
        .saturating_sub(segment.start().ticks())
}

pub(crate) fn segment_color(state: ProcessorState, colors: &[(u32, usize)]) -> &'static str {
    match state {
        ProcessorState::Idle => "#64748b",
        ProcessorState::Running(id) => colors
            .iter()
            .find(|(key, _)| *key == id.get())
            .and_then(|(_, index)| COLORS.get(*index))
            .map_or("#38bdf8", |(_, hex)| *hex),
    }
}

#[component]
pub(crate) fn Timeline(
    snapshot: Signal<Option<Result<Results, String>>>,
    policy: Policy,
) -> Element {
    let mut offset = use_signal(|| 0_usize);
    let mut zoom = use_signal(|| 1_u8);
    let mut detail = use_signal(|| 0_usize);
    let mut spatial = use_signal(|| false);
    let state = snapshot.read();
    let Some(Ok(results)) = state.as_ref() else {
        return rsx! {};
    };
    let Some((report, colors)) = results.timeline(policy) else {
        return rsx! {};
    };
    let actual = covered(report);
    let count = report.segments().count();
    let page: Vec<_> = report.segments().skip(offset()).take(PAGE).collect();
    let Some(first) = page.first() else {
        return rsx! { p { class: "note", "Covered through tick {actual}. No committed processor segments." } };
    };
    let start = first.start().ticks();
    let end = page.last().map_or(start, |segment| segment.end().ticks());
    let previous = offset().checked_sub(PAGE);
    let next = offset().checked_add(PAGE).filter(|&next| next < count);
    let selected = page.get(detail()).unwrap_or(first);
    let selected_name = segment_name(selected.state());
    let selected_start = selected.start().ticks();
    let selected_end = selected.end().ticks();
    let selected_duration = duration(*selected);
    let duration_unit = if selected_duration == 1 {
        "tick"
    } else {
        "ticks"
    };
    let miss = match report.termination() {
        SimulationTermination::DeadlineMiss { deadline, .. }
            if (start..=end).contains(&deadline.ticks()) =>
        {
            Some(plot_x(deadline.ticks(), start, end))
        }
        _ => None,
    };
    let can_zoom_in = zoom() < 4;
    let can_zoom_out = zoom() > 1;
    rsx! {
        div { class: "timeline",
            button { r#type: "button", class: "secondary", id: "spatial-toggle",
                aria_expanded: "{spatial}", onclick: move |_| spatial.toggle(),
                if spatial() { "Close 3D playback" } else { "Open 3D playback" }
            }
            if spatial() {
                crate::playback::Playback { snapshot, policy }
            }
            h3 { "Processor timeline" }
            p { class: "note", "Covered through tick {actual}. {count} committed segments. Intervals use [start, end)." }
            p { class: "mono note", "Visible interval [{start}, {end})" }
            div { class: "timeline-controls",
                button { r#type: "button", class: "secondary", disabled: !can_zoom_out, aria_label: "Zoom out", onclick: move |_| { if let Some(value) = zoom().checked_div(2).filter(|&value| value >= 1) { zoom.set(value); } }, "−" }
                span { class: "mono", aria_live: "polite", "{zoom}×" }
                button { r#type: "button", class: "secondary", disabled: !can_zoom_in, aria_label: "Zoom in", onclick: move |_| { if let Some(value) = zoom().checked_mul(2).filter(|&value| value <= 4) { zoom.set(value); } }, "+" }
                if count > PAGE {
                    button { r#type: "button", class: "secondary", disabled: previous.is_none(), onclick: move |_| { if let Some(value) = previous { offset.set(value); detail.set(0); } }, "Previous segments" }
                    button { r#type: "button", class: "secondary", disabled: next.is_none(), onclick: move |_| { if let Some(value) = next { offset.set(value); detail.set(0); } }, "Next segments" }
                }
            }
            div { class: "plot-scroll", role: "region", tabindex: "0", aria_label: "Scrollable processor timeline in ticks",
                div { class: "plot-width plot-zoom-{zoom}",
                    svg { view_box: "0 0 960 58", preserve_aspect_ratio: "none", role: "group", "aria-label": "Processor occupancy on one processor",
                        for position in [0, 240, 480, 720, 960] {
                            line { x1: "{position}", x2: "{position}", y1: "0", y2: "58", class: "plot-grid" }
                        }
                        for (index, segment) in page.iter().copied().enumerate() {
                            {
                                let x = plot_x(segment.start().ticks(), start, end);
                                let right = plot_x(segment.end().ticks(), start, end);
                                let width = right.saturating_sub(x).max(1);
                                let color = segment_color(segment.state(), colors);
                                let name = segment_name(segment.state());
                                let label = format!("{name}, ticks {} to {}, duration {}", segment.start().ticks(), segment.end().ticks(), duration(segment));
                                rsx! {
                                    rect {
                                        key: "{index}",
                                        class: if index == detail() { "plot-segment selected" } else { "plot-segment" },
                                        x: "{x}", y: "13", width: "{width}", height: "32", rx: "2",
                                        fill: color, tabindex: "0", role: "button", "aria-label": "{label}",
                                        "aria-pressed": if index == detail() { "true" } else { "false" },
                                        onfocus: move |_| detail.set(index),
                                        onclick: move |_| detail.set(index),
                                        onkeydown: move |event| {
                                            if event.key() == Key::Enter || event.key() == Key::Character(" ".into()) {
                                                event.prevent_default();
                                                detail.set(index);
                                            }
                                        },
                                        title { "{label}" }
                                    }
                                }
                            }
                        }
                        if let Some(x) = miss {
                            line { x1: "{x}", x2: "{x}", y1: "2", y2: "56", class: "plot-miss", "aria-label": "Deadline miss" }
                        }
                    }
                    div { class: "plot-axis", role: "group", aria_label: "Tick axis",
                        for tick in axis_ticks(start, end) { span { "{tick}" } }
                    }
                }
            }
            ul { class: "timeline-legend", aria_label: "Task colors",
                li { svg { width: "12", height: "12", "aria-hidden": "true", circle { cx: "6", cy: "6", r: "5", fill: "#64748b" } } "Idle" }
                for (task, color) in colors.iter() {
                    li { key: "{task}",
                        svg { width: "12", height: "12", "aria-hidden": "true",
                            circle { cx: "6", cy: "6", r: "5", fill: COLORS.get(*color).map_or("#38bdf8", |(_, hex)| *hex) }
                        }
                        "Task {task}"
                    }
                }
                if miss.is_some() { li { class: "error", "Dashed line · Deadline miss" } }
            }
            p { class: "selection-details", aria_live: "polite", "{selected_name} · [{selected_start}, {selected_end}) · {selected_duration} {duration_unit}" }
            details { open: true,
                summary { "Segment details" }
                div { class: "table-scroll", role: "region", tabindex: "0", aria_label: "Exact processor segment table",
                    table {
                        caption { "Processor occupancy (ticks)" }
                        thead { tr { th { scope: "col", "Start" } th { scope: "col", "End" } th { scope: "col", "Duration" } th { scope: "col", "Processor" } } }
                        tbody {
                            for segment in page {
                                tr { key: "{segment.start().ticks()}",
                                    td { "{segment.start().ticks()}" }
                                    td { "{segment.end().ticks()}" }
                                    td { "{duration(segment)}" }
                                    td { "{segment_name(segment.state())}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PLOT_WIDTH, axis_ticks, plot_x};

    #[test]
    fn plot_scales_small_ranges_near_the_integer_limit() {
        let start = 18_446_744_073_709_551_611;
        let middle = 18_446_744_073_709_551_613;
        assert_eq!(plot_x(start, start, u64::MAX), 0);
        assert_eq!(plot_x(middle, start, u64::MAX), 480);
        assert_eq!(plot_x(u64::MAX, start, u64::MAX), PLOT_WIDTH);
        assert_eq!(axis_ticks(start, u64::MAX).last(), Some(u64::MAX));
        assert_eq!(axis_ticks(0, 3).collect::<Vec<_>>(), [0, 3]);
    }
}
