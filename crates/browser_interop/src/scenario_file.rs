// sovereign-rust/v1 {"id":"browser_interop.scenario_file","purpose":"Translate a bounded versioned scenario file at the browser boundary."}

use sov_time_contracts::{ContractError, Policy, Scenario, ScenarioOptions, TaskInput};

use crate::{TaskTextError, parse_task_text};

/// Raw byte limit checked before reading or parsing a scenario file.
pub const MAX_SCENARIO_BYTES: usize = 65_536;

/// Rejection while reading the portable scenario representation.
#[derive(Debug, Eq, PartialEq)]
pub enum ScenarioFileError {
    TooLarge,
    InvalidEncoding,
    InvalidHeader,
    InvalidOptions,
    InvalidTasks(TaskTextError),
    Contract(ContractError),
}

/// Owned scenario rows and options decoded from a file.
#[derive(Debug, PartialEq, Eq)]
pub struct ScenarioFile {
    pub tasks: Vec<TaskInput>,
    pub options: ScenarioOptions,
}

/// Failure to acquire or decode the selected scenario.
#[derive(Debug, Eq, PartialEq)]
pub enum ScenarioImportError {
    ReadFailed,
    InvalidScenario(ScenarioFileError),
}

/// Browser-owned file captured before clearing its input.
pub struct SelectedScenario(#[cfg(target_arch = "wasm32")] web_sys::File);

impl SelectedScenario {
    /// Reads the selected file and returns a validated scenario for preview.
    ///
    /// # Errors
    /// Rejects oversized input before reading or copying it into Rust. A browser
    /// read rejection or an unexpected byte-buffer type returns `ReadFailed`.
    /// Malformed scenario data retains the decoder's error.
    pub async fn read(self) -> Result<ScenarioFile, ScenarioImportError> {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            use web_sys::js_sys::{ArrayBuffer, Uint8Array};

            let limit =
                u32::try_from(MAX_SCENARIO_BYTES).map_err(|_| ScenarioImportError::ReadFailed)?;
            let too_large = ScenarioImportError::InvalidScenario(ScenarioFileError::TooLarge);
            if !(0.0..=f64::from(limit)).contains(&self.0.size()) {
                return Err(too_large);
            }

            let buffer = self
                .0
                .array_buffer()
                .await
                .and_then(|value| value.dyn_into::<ArrayBuffer>())
                .map_err(|_| ScenarioImportError::ReadFailed)?;
            let bytes = Uint8Array::new(&buffer);
            if bytes.length() > limit {
                return Err(too_large);
            }
            decode_scenario_file(&bytes.to_vec()).map_err(ScenarioImportError::InvalidScenario)
        }
        #[cfg(not(target_arch = "wasm32"))]
        Err(ScenarioImportError::ReadFailed)
    }
}

/// Takes ownership of the first selected file and clears the input for reselection.
pub fn take_scenario_selection(_element_id: &str) -> Option<SelectedScenario> {
    #[cfg(target_arch = "wasm32")]
    {
        let input = file_input(_element_id)?;
        let file = input.files()?.get(0)?;
        input.set_value("");
        Some(SelectedScenario(file))
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

#[cfg(target_arch = "wasm32")]
fn file_input(element_id: &str) -> Option<web_sys::HtmlInputElement> {
    use wasm_bindgen::JsCast;

    web_sys::window()?
        .document()?
        .get_element_by_id(element_id)?
        .dyn_into()
        .ok()
}

/// Parses the UTF-8 scenario format and validates its version and bounds.
pub fn decode_scenario_file(bytes: &[u8]) -> Result<ScenarioFile, ScenarioFileError> {
    if bytes.len() > MAX_SCENARIO_BYTES {
        return Err(ScenarioFileError::TooLarge);
    }
    let text = core::str::from_utf8(bytes).map_err(|_| ScenarioFileError::InvalidEncoding)?;
    let (header, rest) = text
        .split_once('\n')
        .ok_or(ScenarioFileError::InvalidHeader)?;
    let version = header
        .trim_end_matches('\r')
        .strip_prefix("SOV-TIME,")
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or(ScenarioFileError::InvalidHeader)?;
    let (settings, rows) = rest
        .split_once('\n')
        .ok_or(ScenarioFileError::InvalidOptions)?;
    let mut fields = settings.trim_end_matches('\r').split(',');
    let policy = match fields.next() {
        Some("edf") => Policy::EarliestDeadlineFirst,
        Some("rm") => Policy::RateMonotonic,
        Some("dm") => Policy::DeadlineMonotonic,
        _ => return Err(ScenarioFileError::InvalidOptions),
    };
    let options = ScenarioOptions {
        policy,
        horizon: next_value(&mut fields)?,
        analysis_budget: next_value(&mut fields)?,
        step_budget: next_value(&mut fields)?,
        timeline_capacity: next_value(&mut fields)?,
    };
    if fields.next().is_some() {
        return Err(ScenarioFileError::InvalidOptions);
    }
    let tasks = parse_task_text(rows).map_err(ScenarioFileError::InvalidTasks)?;
    Scenario::new(version, &tasks, options).map_err(ScenarioFileError::Contract)?;
    Ok(ScenarioFile { tasks, options })
}

fn next_value<T: core::str::FromStr>(
    fields: &mut core::str::Split<'_, char>,
) -> Result<T, ScenarioFileError> {
    fields
        .next()
        .and_then(|value| value.parse().ok())
        .ok_or(ScenarioFileError::InvalidOptions)
}

/// Formats task rows as exact decimal text for the scenario editor.
pub fn format_task_rows(tasks: &[TaskInput]) -> String {
    let mut text = String::new();
    for task in tasks {
        text.push_str(&format!(
            "{},{},{},{}\n",
            task.id, task.execution, task.period, task.deadline
        ));
    }
    text
}

/// Encodes an admitted scenario in the canonical UTF-8 file format.
pub fn encode_scenario_file(scenario: &Scenario<'_>) -> String {
    let version = scenario.version();
    let options = scenario.options();
    let policy = match options.policy {
        Policy::EarliestDeadlineFirst => "edf",
        Policy::RateMonotonic => "rm",
        Policy::DeadlineMonotonic => "dm",
    };
    let mut text = format!(
        "SOV-TIME,{version}\n{policy},{},{},{},{}\n",
        options.horizon, options.analysis_budget, options.step_budget, options.timeline_capacity
    );
    text.push_str(&format_task_rows(scenario.tasks()));
    text
}

/// Produces a browser download URL for the canonical bounded file.
pub fn scenario_download_url(scenario: &Scenario<'_>) -> String {
    let mut url = String::from("data:text/plain;charset=utf-8,");
    for byte in encode_scenario_file(scenario).bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// Clear a browser file input after taking ownership of the selected file.
pub fn clear_file_selection(_element_id: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(input) = file_input(_element_id) {
        input.set_value("");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_SCENARIO_BYTES, ScenarioFileError, decode_scenario_file, encode_scenario_file,
    };
    use sov_time_contracts::{
        ContractError, Policy, SCHEMA_VERSION, Scenario, ScenarioOptions, TaskInput,
    };

    #[test]
    fn preserves_exact_ticks_and_rejects_malformed_files() -> Result<(), ScenarioFileError> {
        let tasks = [TaskInput {
            id: u32::MAX,
            execution: 1,
            period: u64::MAX,
            deadline: 9_007_199_254_740_993,
        }];
        let options = ScenarioOptions {
            policy: Policy::DeadlineMonotonic,
            horizon: u64::MAX,
            analysis_budget: 128,
            step_budget: 128,
            timeline_capacity: 16,
        };
        let scenario =
            Scenario::new(SCHEMA_VERSION, &tasks, options).map_err(ScenarioFileError::Contract)?;
        let encoded = encode_scenario_file(&scenario);
        let decoded = decode_scenario_file(encoded.as_bytes())?;
        assert_eq!(decoded.tasks, tasks);
        assert_eq!(decoded.options, options);
        assert_eq!(
            decode_scenario_file(&[255]),
            Err(ScenarioFileError::InvalidEncoding)
        );
        assert_eq!(
            decode_scenario_file(" ".repeat(MAX_SCENARIO_BYTES.saturating_add(1)).as_bytes()),
            Err(ScenarioFileError::TooLarge)
        );
        assert_eq!(
            decode_scenario_file(b"SOV-TIME,9\nedf,1,1,1,1\n"),
            Err(ScenarioFileError::Contract(
                ContractError::UnsupportedVersion(9)
            ))
        );
        Ok(())
    }
}
