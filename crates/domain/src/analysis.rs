// sovereign-rust/v1 {"id":"domain.analysis","purpose":"Compose exact bounded schedulability-analysis values and algorithms."}

//! Internal exact schedulability-analysis composition.

mod outcome;
mod proof;
mod utilization;

pub use proof::{
    Error as AnalysisError, Inconclusive as AnalysisInconclusive, Outcome as AnalysisOutcome,
    Result as AnalysisResult, Witness as AnalysisWitness, analyze,
};
