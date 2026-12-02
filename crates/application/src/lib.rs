// sovereign-rust/v1 {"id":"application.root","purpose":"Compose domain-backed scheduling use cases."}

//! Bounded scheduling use cases for validated scenarios.

mod error;
mod execution;
mod result;

pub use error::ApplicationError;
pub use execution::{analyze_scenario, simulate_scenario};
pub use result::{
    AnalysisInconclusive, AnalysisOutcome, AnalysisReport, AnalysisWitness, ProcessorState,
    SimulationReport, SimulationTermination, TimelineSegment,
};
