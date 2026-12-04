// sovereign-rust/v1 {"id":"verification.core_oracle.root","purpose":"Compose the qualification-only browser bridge to the independent public-domain API oracle."}

//! Qualification driver, excluded from the production six-crate workspace.
//! The exact same reference source runs in native integration tests and here.

mod driver;
#[path = "../../../crates/domain/tests/reference_oracle/support.rs"]
mod reference;

pub use driver::verify_core_oracles;
