// sovereign-rust/v1 {"id":"contracts.root","purpose":"Compose versioned bounded scenario contracts."}

//! Versioned semantic inputs for scheduling scenarios.

mod error;
mod scenario;
mod version;

pub use error::ContractError;
pub use scenario::{Policy, Scenario, ScenarioOptions, TaskInput};
pub use version::SCHEMA_VERSION;
