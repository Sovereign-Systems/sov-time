// sovereign-rust/v1 {"id":"domain.simulation.event","purpose":"Represent deterministic simulation deadline and release ordering values."}

use core::cmp::Ordering;

use crate::{Instant, TaskId};

/// Same-timestamp simulation event class.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum SimulationEventKind {
    /// A due-deadline obligation.
    Deadline,
    /// A periodic job release.
    Release,
}

/// One deterministic simulation event key.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) struct SimulationEvent {
    instant: Instant,
    kind: SimulationEventKind,
    task_id: TaskId,
}

impl SimulationEvent {
    /// Constructs one explicit simulation event key.
    pub(crate) fn new(instant: Instant, kind: SimulationEventKind, task_id: TaskId) -> Self {
        Self {
            instant,
            kind,
            task_id,
        }
    }
}

/// Compares simulation events by instant, deadline-before-release class, then TaskId.
pub(crate) fn compare_simulation_events(
    left: &SimulationEvent,
    right: &SimulationEvent,
) -> Ordering {
    match left.instant.cmp(&right.instant) {
        Ordering::Equal => match event_kind_rank(left.kind).cmp(&event_kind_rank(right.kind)) {
            Ordering::Equal => left.task_id.get().cmp(&right.task_id.get()),
            ordering => ordering,
        },
        ordering => ordering,
    }
}

const fn event_kind_rank(kind: SimulationEventKind) -> u8 {
    match kind {
        SimulationEventKind::Deadline => 0,
        SimulationEventKind::Release => 1,
    }
}

const _: SimulationEventKind = SimulationEventKind::Deadline;
const _: SimulationEventKind = SimulationEventKind::Release;
const _: fn(Instant, SimulationEventKind, TaskId) -> SimulationEvent = SimulationEvent::new;
const _: fn(&SimulationEvent, &SimulationEvent) -> Ordering = compare_simulation_events;

#[cfg(test)]
mod tests {
    use core::cmp::Ordering;

    use super::{SimulationEvent, SimulationEventKind, compare_simulation_events};
    use crate::{Instant, TaskId};

    #[test]
    fn t_d14_event_001_orders_by_time_then_deadline_before_release_then_task_id() {
        let earlier_release = SimulationEvent::new(
            Instant::from_ticks(4),
            SimulationEventKind::Release,
            TaskId::from_raw(9),
        );
        let later_deadline = SimulationEvent::new(
            Instant::from_ticks(5),
            SimulationEventKind::Deadline,
            TaskId::from_raw(1),
        );
        assert_eq!(
            compare_simulation_events(&earlier_release, &later_deadline),
            Ordering::Less
        );

        let same_time_deadline = SimulationEvent::new(
            Instant::from_ticks(5),
            SimulationEventKind::Deadline,
            TaskId::from_raw(9),
        );
        let same_time_release = SimulationEvent::new(
            Instant::from_ticks(5),
            SimulationEventKind::Release,
            TaskId::from_raw(1),
        );
        assert_eq!(
            compare_simulation_events(&same_time_deadline, &same_time_release),
            Ordering::Less
        );

        let lower_id_release = SimulationEvent::new(
            Instant::from_ticks(5),
            SimulationEventKind::Release,
            TaskId::from_raw(2),
        );
        let higher_id_release = SimulationEvent::new(
            Instant::from_ticks(5),
            SimulationEventKind::Release,
            TaskId::from_raw(7),
        );
        assert_eq!(
            compare_simulation_events(&lower_id_release, &higher_id_release),
            Ordering::Less
        );
    }
}
