// sovereign-rust/v1 {"id":"application.result","purpose":"Present bounded outcomes and occupancy segments to application callers."}

pub use sov_time_domain::{
    AnalysisInconclusive, AnalysisOutcome, AnalysisWitness, ProcessorState, SimulationTermination,
    TimelineSegment,
};

/// Analysis result for an admitted scenario.
#[derive(Debug)]
pub struct AnalysisReport(pub(crate) AnalysisOutcome);

impl AnalysisReport {
    /// Returns the typed analysis verdict and any witness.
    pub fn outcome(&self) -> &AnalysisOutcome {
        &self.0
    }

    /// Reports whether the analysis proved schedulability.
    pub fn is_schedulable(&self) -> bool {
        matches!(self.0, AnalysisOutcome::Schedulable)
    }
}

/// Finite simulation result and its committed timeline.
#[derive(Debug)]
pub struct SimulationReport {
    pub(crate) termination: SimulationTermination,
    pub(crate) timeline: Vec<Option<TimelineSegment>>,
}

impl SimulationReport {
    /// Returns the reason the simulation ended.
    pub fn termination(&self) -> SimulationTermination {
        self.termination
    }

    /// Iterates over the committed occupancy segments.
    pub fn segments(&self) -> impl Iterator<Item = TimelineSegment> + '_ {
        self.timeline.iter().map_while(|segment| *segment)
    }
}
