// sovereign-rust/v1 {"id":"verification.core_oracle.driver","purpose":"Expose one bounded qualification call and a machine-readable receipt to the browser harness."}

//! WASM boundary for the shared independent oracle, with no browser side effects.

use wasm_bindgen::prelude::*;

/// Executes every declared core oracle group and returns its JSON receipt.
///
/// # Errors
/// Returns the first bounded diagnostic if a reference or target comparison fails.
/// The caller must treat an exception, missing receipt, or timeout as failure.
/// This synchronous test runs only in an isolated qualification page.
#[wasm_bindgen]
pub fn verify_core_oracles() -> Result<String, JsValue> {
    crate::reference::run_all().map_err(|message| JsValue::from_str(&message))
}
