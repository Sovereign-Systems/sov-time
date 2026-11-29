// sovereign-rust/v1 {"id":"domain.simulation.termination","purpose":"Represent explicit finite simulation termination states and exact coverage payloads."}

//! Explicit finite simulation termination values.

use crate::{Instant, TaskId};

/// Explicit finite reason a bounded simulation stopped.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum SimulationTermination {
    /// Every required transition and deadline obligation through the horizon completed.
    CompletedHorizon {
        /// Exact committed coverage endpoint.
        covered_until: Instant,
    },
    /// The first due incomplete job terminated the simulation.
    DeadlineMiss {
        /// Stable identity of the missed task.
        task_id: TaskId,
        /// Exact missed absolute deadline.
        deadline: Instant,
    },
    /// No next semantic timestamp transition could acquire a step budget unit.
    StepBudgetExhausted {
        /// Exact committed coverage endpoint.
        covered_until: Instant,
        /// Number of semantic timestamp transitions already committed.
        steps_completed: u32,
    },
    /// The next required execution interval could not be represented in the timeline.
    TimelineCapacityExhausted {
        /// Exact committed coverage endpoint.
        covered_until: Instant,
        /// Number of logical timeline segments already committed.
        segments_written: u32,
    },
}

impl SimulationTermination {
    fn completed_horizon(covered_until: Instant) -> Self {
        Self::CompletedHorizon { covered_until }
    }

    fn deadline_miss(task_id: TaskId, deadline: Instant) -> Self {
        Self::DeadlineMiss { task_id, deadline }
    }

    fn step_budget_exhausted(covered_until: Instant, steps_completed: u32) -> Self {
        Self::StepBudgetExhausted {
            covered_until,
            steps_completed,
        }
    }

    fn timeline_capacity_exhausted(covered_until: Instant, segments_written: u32) -> Self {
        Self::TimelineCapacityExhausted {
            covered_until,
            segments_written,
        }
    }
}

const _: fn(Instant) -> SimulationTermination = SimulationTermination::completed_horizon;
const _: fn(TaskId, Instant) -> SimulationTermination = SimulationTermination::deadline_miss;
const _: fn(Instant, u32) -> SimulationTermination = SimulationTermination::step_budget_exhausted;
const _: fn(Instant, u32) -> SimulationTermination =
    SimulationTermination::timeline_capacity_exhausted;

#[cfg(test)]
mod tests {
    use super::SimulationTermination;
    use crate::{Instant, TaskId};

    #[test]
    fn t_d15_term_001_variants_preserve_exact_typed_payloads() {
        let completed = SimulationTermination::CompletedHorizon {
            covered_until: Instant::from_ticks(12),
        };
        let miss = SimulationTermination::DeadlineMiss {
            task_id: TaskId::from_raw(7),
            deadline: Instant::from_ticks(9),
        };
        let step = SimulationTermination::StepBudgetExhausted {
            covered_until: Instant::from_ticks(5),
            steps_completed: 11,
        };
        let timeline = SimulationTermination::TimelineCapacityExhausted {
            covered_until: Instant::from_ticks(4),
            segments_written: 3,
        };

        assert_eq!(
            completed,
            SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(12)
            }
        );
        assert_eq!(
            miss,
            SimulationTermination::DeadlineMiss {
                task_id: TaskId::from_raw(7),
                deadline: Instant::from_ticks(9)
            }
        );
        assert_eq!(
            step,
            SimulationTermination::StepBudgetExhausted {
                covered_until: Instant::from_ticks(5),
                steps_completed: 11
            }
        );
        assert_eq!(
            timeline,
            SimulationTermination::TimelineCapacityExhausted {
                covered_until: Instant::from_ticks(4),
                segments_written: 3
            }
        );
    }

    #[test]
    fn t_d15_term_002_deadline_miss_is_distinct_from_resource_termination() {
        let miss = SimulationTermination::DeadlineMiss {
            task_id: TaskId::from_raw(1),
            deadline: Instant::from_ticks(8),
        };
        let step = SimulationTermination::StepBudgetExhausted {
            covered_until: Instant::from_ticks(8),
            steps_completed: 2,
        };
        let timeline = SimulationTermination::TimelineCapacityExhausted {
            covered_until: Instant::from_ticks(8),
            segments_written: 2,
        };

        assert_ne!(miss, step);
        assert_ne!(miss, timeline);
        assert_ne!(step, timeline);
    }
}
