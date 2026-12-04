// sovereign-rust/v1 {"id":"web_ui.playback","purpose":"Play back exact committed simulation intervals through the optional spatial explorer."}

use std::{cell::RefCell, rc::Rc};

use dioxus::prelude::*;
use sov_time_application::{ProcessorState, SimulationTermination, TimelineSegment};
use sov_time_browser_interop::{PlaybackClock, fullscreen_available, toggle_fullscreen};
use sov_time_contracts::Policy;

use crate::editor::policy_name;
use crate::results::{Results, covered};
use crate::scene::{Block, Scene};
use crate::timeline::{PAGE, segment_color, segment_name};

const SEEK_UNITS: u128 = 1_000;
const EXPLORER_ID: &str = "trace-explorer";

#[derive(PartialEq)]
struct Trace {
    segments: Vec<TimelineSegment>,
    colors: Vec<(u32, usize)>,
    end: u64,
    missed: Option<(u32, u64)>,
}

#[derive(PartialEq)]
struct TraceWindow {
    segments: Vec<TimelineSegment>,
    blocks: Rc<[Block]>,
    start: u64,
    end: u64,
    previous: Option<u64>,
    next: Option<u64>,
}

impl TraceWindow {
    fn segment_start(&self, block: usize) -> Option<u64> {
        self.segments
            .get(block.checked_sub(1)?)
            .map(|segment| segment.start().ticks())
    }
}

fn limit(end: u64) -> u128 {
    phase_for_tick(end)
}

fn phase_for_tick(tick: u64) -> u128 {
    u128::from(tick).saturating_mul(SEEK_UNITS)
}

fn tick_at(phase: u128) -> u64 {
    phase
        .checked_div(SEEK_UNITS)
        .and_then(|value| u64::try_from(value).ok())
        .unwrap_or(u64::MAX)
}

fn advance(phase: u128, end: u64, speed: u8) -> u128 {
    phase
        .saturating_add(u128::from(end).saturating_mul(u128::from(speed)))
        .min(limit(end))
}

fn step_tick(tick: u64, end: u64, forward: bool) -> u64 {
    if forward {
        tick.saturating_add(1).min(end)
    } else {
        tick.saturating_sub(1)
    }
}

fn seek_phase(selection: u16, end: u64) -> u128 {
    u128::from(selection)
        .min(SEEK_UNITS)
        .saturating_mul(u128::from(end))
}

fn active_index(segments: &[TimelineSegment], tick: u64) -> usize {
    segments.partition_point(|segment| segment.end().ticks() <= tick)
}

fn coordinate(tick: u64, start: u64, end: u64) -> f64 {
    let offset = tick.clamp(start, end).saturating_sub(start);
    let scaled = u128::from(offset)
        .saturating_mul(12_000)
        .checked_div(u128::from(end.saturating_sub(start)))
        .and_then(|value| u16::try_from(value).ok())
        .unwrap_or_default();
    visual_offset(scaled)
}

// Bounded visual coordinates only. Exact ticks never use floating point.
#[allow(clippy::arithmetic_side_effects)]
fn visual_offset(scaled: u16) -> f64 {
    f64::from(scaled) / 1000.0 - 6.0
}

// Bounded visual coordinates only. Exact interval labels come from the trace.
#[allow(clippy::arithmetic_side_effects)]
fn trace_blocks(
    segments: &[TimelineSegment],
    colors: &[(u32, usize)],
    miss: Option<u64>,
    start: u64,
    end: u64,
) -> Rc<[Block]> {
    let mut blocks = vec![Block::new(
        [0.0, 0.0, -0.48],
        [12.4, 3.5, 0.32],
        "#284960",
        "One processor",
        format!("Visible recorded window [{start}, {end})"),
    )];
    for segment in segments.iter().take(PAGE) {
        let first = segment.start().ticks();
        let last = segment.end().ticks();
        let left = coordinate(first, start, end);
        let right = coordinate(last, start, end);
        let state = segment.state();
        let height = if state == ProcessorState::Idle {
            0.17
        } else {
            0.9
        };
        blocks.push(Block::new(
            [(left + right) / 2.0, 0.0, height / 2.0 - 0.32],
            [(right - left).max(0.014), 2.35, height],
            segment_color(state, colors),
            segment_name(state),
            format!("[{first}, {last})"),
        ));
    }
    if let Some(at) = miss.filter(|at| (start..=end).contains(at)) {
        blocks.push(Block::new(
            [coordinate(at, start, end), 1.5, 0.38],
            [0.12, 0.2, 1.4],
            "#ff687d",
            "Deadline miss",
            format!("Recorded at tick {at}"),
        ));
    }
    blocks.into()
}

#[component]
pub(crate) fn Playback(
    snapshot: Signal<Option<Result<Results, String>>>,
    policy: Policy,
) -> Element {
    let trace = use_memo(move || {
        let state = snapshot.read();
        let (report, colors) = state.as_ref()?.as_ref().ok()?.timeline(policy)?;
        let missed = match report.termination() {
            SimulationTermination::DeadlineMiss { task_id, deadline } => {
                Some((task_id.get(), deadline.ticks()))
            }
            _ => None,
        };
        Some(Trace {
            segments: report.segments().collect(),
            colors: colors.to_vec(),
            end: covered(report),
            missed,
        })
    });
    let mut phase = use_signal(|| 0_u128);
    let mut running = use_signal(|| false);
    let mut rate = use_signal(|| 5_u8);
    let mut seek = use_signal(String::new);
    let mut seek_error = use_signal(|| false);
    let mut clock_error = use_signal(|| false);
    let mut fullscreen_error = use_signal(|| false);
    let mut fullscreen_pending = use_signal(|| false);
    let mut expanded = use_signal(|| false);
    let active = use_memo(move || {
        trace
            .read()
            .as_ref()
            .map_or(0, |value| active_index(&value.segments, tick_at(phase())))
    });
    let page = use_memo(move || {
        let count = trace
            .read()
            .as_ref()
            .map_or(0, |value| value.segments.len());
        active()
            .min(count.saturating_sub(1))
            .checked_div(PAGE)
            .unwrap_or_default()
            .saturating_mul(PAGE)
    });
    let window = use_memo(move || {
        let trace = trace.read();
        let data = trace.as_ref()?;
        let offset = page();
        let segments: Vec<_> = data
            .segments
            .iter()
            .skip(offset)
            .take(PAGE)
            .copied()
            .collect();
        let start = segments
            .first()
            .map_or(0, |segment| segment.start().ticks());
        let end = segments
            .last()
            .map_or(start, |segment| segment.end().ticks());
        let previous = offset
            .checked_sub(PAGE)
            .and_then(|index| data.segments.get(index));
        let next = offset
            .checked_add(PAGE)
            .and_then(|index| data.segments.get(index));
        let blocks = trace_blocks(
            &segments,
            &data.colors,
            data.missed.map(|(_, at)| at),
            start,
            end,
        );
        Some(TraceWindow {
            segments,
            blocks,
            start,
            end,
            previous: previous.map(|segment| segment.start().ticks()),
            next: next.map(|segment| segment.start().ticks()),
        })
    });
    let clock = use_hook(|| Rc::new(RefCell::new(None::<PlaybackClock>)));
    let on_unmount = Rc::clone(&clock);
    use_drop(move || {
        let _ = on_unmount.borrow_mut().take();
    });
    use_effect(move || {
        let _ = clock.borrow_mut().take();
        if running() {
            let handle = PlaybackClock::start(
                move || {
                    let end = trace.peek().as_ref().map_or(0, |trace| trace.end);
                    let next = advance(*phase.peek(), end, *rate.peek());
                    phase.set(next);
                    if next == limit(end) {
                        running.set(false);
                    }
                },
                move || running.set(false),
            );
            if handle.is_none() {
                clock_error.set(true);
                running.set(false);
            }
            *clock.borrow_mut() = handle;
        }
    });

    let data = trace.read();
    let Some(trace) = data.as_ref() else {
        return rsx! {};
    };
    let window_data = window.read();
    let Some(view) = window_data.as_ref() else {
        return rsx! {};
    };
    let end = trace.end;
    let tick = tick_at(phase());
    let active = active();
    let page_start = page();
    let selected = if active >= trace.segments.len() {
        0
    } else {
        active.saturating_sub(page_start).saturating_add(1)
    };
    let progress = phase()
        .checked_div(u128::from(end))
        .unwrap_or_default()
        .min(SEEK_UNITS);
    let active_segment = trace.segments.get(active);
    let active_name = active_segment.map_or_else(
        || "End of committed trace".into(),
        |segment| segment_name(segment.state()),
    );
    let at_end = tick == end;
    let playback_state = if running() {
        "Playing"
    } else if at_end {
        "Trace complete"
    } else {
        "Paused"
    };
    let native_fullscreen = fullscreen_available();
    let policy_label = policy_name(policy);
    let active_task = active_segment.and_then(|segment| match segment.state() {
        ProcessorState::Idle => None,
        ProcessorState::Running(id) => snapshot.read().as_ref()?.as_ref().ok()?.task(id.get()),
    });

    rsx! {
        section { id: EXPLORER_ID, class: "trace-explorer", aria_label: "Spatial trace playback", "data-expanded": "{expanded}",
            div { class: "trace-heading",
                h3 { "3D scheduling explorer" }
                span { class: "trace-state", aria_live: "polite", "{playback_state}" }
            }
            p { class: "note", "{policy_label} · One processor · Committed coverage through tick {end}" }
            div { class: "trace-controls trace-transport", role: "group", aria_label: "Playback controls",
                button { r#type: "button", id: "trace-play", disabled: end == 0,
                    onclick: move |_| {
                        clock_error.set(false);
                        if !running() && *phase.peek() == limit(end) { phase.set(0); }
                        running.toggle();
                    },
                    if running() { "Pause" } else { "Play" }
                }
                button { r#type: "button", class: "secondary", onclick: move |_| { running.set(false); phase.set(0); }, "Restart" }
                button { r#type: "button", id: "trace-back", class: "secondary", disabled: tick == 0, onclick: move |_| {
                    let next = step_tick(tick_at(*phase.peek()), end, false);
                    running.set(false); phase.set(phase_for_tick(next));
                }, "Back one tick" }
                button { r#type: "button", id: "trace-next", class: "secondary", disabled: at_end, onclick: move |_| {
                    let next = step_tick(tick_at(*phase.peek()), end, true);
                    running.set(false); phase.set(phase_for_tick(next));
                }, "Forward one tick" }
                label { "Speed"
                    select { aria_label: "Playback speed", value: "{rate}", onchange: move |event| {
                        if let Ok(value @ (2 | 5 | 10 | 20)) = event.value().parse::<u8>() { rate.set(value); }
                    },
                        option { value: "2", "0.4×" }
                        option { value: "5", "1×" }
                        option { value: "10", "2×" }
                        option { value: "20", "4×" }
                    }
                }
                button { r#type: "button", id: "trace-fullscreen", class: "secondary", aria_disabled: "{fullscreen_pending}", onclick: move |_| async move {
                    if fullscreen_pending() { return; }
                    fullscreen_error.set(false);
                    if expanded() {
                        expanded.set(false);
                    } else if native_fullscreen {
                        fullscreen_pending.set(true);
                        if !toggle_fullscreen(EXPLORER_ID).await {
                            fullscreen_error.set(true);
                            expanded.set(true);
                        }
                        fullscreen_pending.set(false);
                    } else {
                        expanded.set(true);
                    }
                },
                    if expanded() { "Restore explorer size" }
                    else if native_fullscreen {
                        span { class: "enter-fullscreen", "Fullscreen" }
                        span { class: "exit-fullscreen", "Exit fullscreen" }
                    } else { "Expand explorer" }
                }
            }
            if clock_error() { p { role: "status", "Playback clock is unavailable. The seek and segment controls remain active." } }
            if fullscreen_error() { p { role: "status", "Browser fullscreen is unavailable. The explorer is expanded in the page." } }
            label { class: "trace-seek", "Seek through trace"
                input { id: "trace-range", r#type: "range", min: "0", max: "1000", step: "1", value: "{progress}", aria_valuetext: "Tick {tick} of {end}",
                    oninput: move |event| {
                        if let Ok(value) = event.value().parse::<u16>() {
                            running.set(false);
                            phase.set(seek_phase(value, end));
                            seek_error.set(false);
                        }
                    },
                }
            }
            div { class: "trace-controls",
                label { "Exact tick" input { id: "trace-exact", inputmode: "numeric", maxlength: 20, value: "{seek}", oninput: move |event| seek.set(event.value()) } }
                button { r#type: "button", class: "secondary", onclick: move |_| {
                    if let Some(value) = seek.read().parse::<u64>().ok().filter(|&tick| tick <= end) {
                        running.set(false); phase.set(phase_for_tick(value)); seek_error.set(false);
                    } else { seek_error.set(true); }
                }, "Go to tick" }
            }
            if seek_error() { p { class: "error", role: "status", "Enter an integer tick from 0 through {end}." } }
            p { class: "trace-readout mono", "Current tick " strong { id: "trace-current", "{tick}" } " · {active_name}" }
            if let Some(task) = active_task {
                p { class: "note", "Task timing in ticks · Execution {task.execution} · Period {task.period} · Relative deadline {task.deadline}" }
            }
            if let Some((id, deadline)) = trace.missed {
                p { class: "error", "Task {id} missed its deadline at tick {deadline}."
                    if at_end { " End of committed trace." }
                }
            }
            Scene {
                name: "3D committed processor timeline",
                blocks: Rc::clone(&view.blocks),
                selected,
                on_select: move |index: usize| {
                    let data = window.peek().as_ref().and_then(|view| view.segment_start(index));
                    if let Some(tick) = data { running.set(false); phase.set(phase_for_tick(tick)); }
                },
            }
            div { class: "trace-axis mono", span { "Tick {view.start}" } span { "Time →" } span { "Tick {view.end}" } }
            div { class: "trace-controls",
                label { "Select a segment"
                    select { id: "trace-segment", value: "{selected}", onchange: move |event| {
                        if let Ok(index) = event.value().parse::<usize>()
                            && let Some(tick) = window.peek().as_ref().and_then(|view| view.segment_start(index)) {
                            running.set(false); phase.set(phase_for_tick(tick));
                        }
                    },
                        option { value: "0", selected: selected == 0, "Choose an interval" }
                        for (index, segment) in view.segments.iter().enumerate() {
                            {
                                let option = index.saturating_add(1);
                                rsx! { option { key: "{option}", value: "{option}", selected: option == selected, "{segment_name(segment.state())} [{segment.start().ticks()}, {segment.end().ticks()})" } }
                            }
                        }
                    }
                }
                if let Some(tick) = view.previous {
                    button { r#type: "button", class: "secondary", onclick: move |_| { running.set(false); phase.set(phase_for_tick(tick)); }, "Previous 3D window" }
                }
                if let Some(tick) = view.next {
                    button { r#type: "button", class: "secondary", onclick: move |_| { running.set(false); phase.set(phase_for_tick(tick)); }, "Next 3D window" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{advance, coordinate, limit, phase_for_tick, seek_phase, step_tick, tick_at};

    #[test]
    fn playback_preserves_exact_seek_and_bounds() {
        assert_eq!(
            tick_at(phase_for_tick(9_007_199_254_740_993)),
            9_007_199_254_740_993
        );
        assert_eq!(tick_at(seek_phase(1000, u64::MAX)), u64::MAX);
        assert_eq!(advance(limit(42), 42, 20), limit(42));
        assert!(advance(0, 42, 20) > advance(0, 42, 5));
        assert_eq!(step_tick(0, u64::MAX, false), 0);
        assert_eq!(
            step_tick(9_007_199_254_740_993, u64::MAX, true),
            9_007_199_254_740_994
        );
        assert_eq!(step_tick(u64::MAX, u64::MAX, true), u64::MAX);
        assert_eq!(
            coordinate(u64::MAX, u64::MAX.saturating_sub(1), u64::MAX),
            6.0
        );
    }
}
