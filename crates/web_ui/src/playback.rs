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
) -> Vec<Block> {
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
    blocks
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
    let clock = use_hook(|| Rc::new(RefCell::new(None::<PlaybackClock>)));
    let on_unmount = Rc::clone(&clock);
    use_drop(move || {
        let _ = on_unmount.borrow_mut().take();
    });
    use_effect(move || {
        let _ = clock.borrow_mut().take();
        if running() {
            let handle = PlaybackClock::start(move || {
                let end = trace.peek().as_ref().map_or(0, |trace| trace.end);
                let next = advance(*phase.peek(), end, *rate.peek());
                phase.set(next);
                if next == limit(end) {
                    running.set(false);
                }
            });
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
    let end = trace.end;
    let tick = tick_at(phase());
    let active = active_index(&trace.segments, tick);
    let last_index = trace.segments.len().saturating_sub(1);
    let page_start = active
        .min(last_index)
        .checked_div(PAGE)
        .unwrap_or_default()
        .saturating_mul(PAGE);
    let segments: Vec<_> = trace
        .segments
        .iter()
        .skip(page_start)
        .take(PAGE)
        .copied()
        .collect();
    let start = segments
        .first()
        .map_or(0, |segment| segment.start().ticks());
    let page_end = segments
        .last()
        .map_or(start, |segment| segment.end().ticks());
    let selected = if active >= trace.segments.len() {
        0
    } else {
        active.saturating_sub(page_start).saturating_add(1)
    };
    let progress = phase()
        .checked_div(u128::from(end))
        .unwrap_or_default()
        .min(SEEK_UNITS);
    let previous = page_start
        .checked_sub(PAGE)
        .and_then(|index| trace.segments.get(index))
        .map(|segment| segment.start().ticks());
    let next = page_start
        .checked_add(PAGE)
        .and_then(|index| trace.segments.get(index))
        .map(|segment| segment.start().ticks());
    let blocks = trace_blocks(
        &segments,
        &trace.colors,
        trace.missed.map(|(_, at)| at),
        start,
        page_end,
    );
    let active_segment = trace.segments.get(active);
    let active_name = active_segment.map_or_else(
        || "End of committed trace".into(),
        |segment| segment_name(segment.state()),
    );
    let at_end = tick == end;
    let policy_label = policy_name(policy);
    let active_task = active_segment.and_then(|segment| match segment.state() {
        ProcessorState::Idle => None,
        ProcessorState::Running(id) => snapshot.read().as_ref()?.as_ref().ok()?.task(id.get()),
    });

    rsx! {
        section { id: EXPLORER_ID, class: "trace-explorer", aria_label: "Spatial trace playback",
            h3 { "3D scheduling explorer" }
            p { class: "note", "{policy_label} · One processor · Committed coverage through tick {end}" }
            div { class: "trace-controls",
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
                    running.set(false); phase.set(phase_for_tick(step_tick(tick, end, false)));
                }, "Back one tick" }
                button { r#type: "button", id: "trace-next", class: "secondary", disabled: at_end, onclick: move |_| {
                    running.set(false); phase.set(phase_for_tick(step_tick(tick, end, true)));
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
                if fullscreen_available() {
                    button { r#type: "button", id: "trace-fullscreen", class: "secondary", aria_disabled: "{fullscreen_pending}", onclick: move |_| async move {
                        if fullscreen_pending() { return; }
                        fullscreen_pending.set(true);
                        fullscreen_error.set(false);
                        fullscreen_error.set(!toggle_fullscreen(EXPLORER_ID).await);
                        fullscreen_pending.set(false);
                    }, span { class: "enter-fullscreen", "Fullscreen" } span { class: "exit-fullscreen", "Exit fullscreen" } }
                }
            }
            if clock_error() { p { role: "status", "Playback clock is unavailable. The seek and segment controls remain active." } }
            if fullscreen_error() { p { role: "status", "The browser could not switch fullscreen mode." } }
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
                blocks,
                selected,
                on_select: move |index: usize| {
                    let data = trace_signal_read(snapshot, policy, page_start, index);
                    if let Some(tick) = data { running.set(false); phase.set(phase_for_tick(tick)); }
                },
            }
            div { class: "trace-axis mono", span { "Tick {start}" } span { "Time →" } span { "Tick {page_end}" } }
            div { class: "trace-controls",
                label { "Select a segment"
                    select { id: "trace-segment", value: "{selected}", onchange: move |event| {
                        if let Ok(index) = event.value().parse::<usize>()
                            && let Some(tick) = trace_signal_read(snapshot, policy, page_start, index) {
                            running.set(false); phase.set(phase_for_tick(tick));
                        }
                    },
                        option { value: "0", selected: selected == 0, "Choose an interval" }
                        for (index, segment) in segments.iter().enumerate() {
                            {
                                let option = index.saturating_add(1);
                                rsx! { option { key: "{option}", value: "{option}", selected: option == selected, "{segment_name(segment.state())} [{segment.start().ticks()}, {segment.end().ticks()})" } }
                            }
                        }
                    }
                }
                if let Some(tick) = previous {
                    button { r#type: "button", class: "secondary", onclick: move |_| { running.set(false); phase.set(phase_for_tick(tick)); }, "Previous 3D window" }
                }
                if let Some(tick) = next {
                    button { r#type: "button", class: "secondary", onclick: move |_| { running.set(false); phase.set(phase_for_tick(tick)); }, "Next 3D window" }
                }
            }
        }
    }
}

fn trace_signal_read(
    snapshot: Signal<Option<Result<Results, String>>>,
    policy: Policy,
    page: usize,
    item: usize,
) -> Option<u64> {
    let offset = item.checked_sub(1).filter(|&offset| offset < PAGE)?;
    let state = snapshot.read();
    let (report, _) = state.as_ref()?.as_ref().ok()?.timeline(policy)?;
    report
        .segments()
        .nth(page.checked_add(offset)?)
        .map(|segment| segment.start().ticks())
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
