// sovereign-rust/v1 {"id":"domain.tests.reference_oracle","purpose":"Run bounded independent scheduling and failure oracles against the public domain API."}

//! Native execution root for qualification of the existing supported model.
//! The shared support module also has a qualification-only browser WASM driver.

#[path = "reference_oracle/support.rs"]
mod support;

#[test]
fn independent_public_api_oracles_cover_every_declared_case() -> Result<(), String> {
    let receipt = support::run_all()?;
    println!("{receipt}");
    Ok(())
}
