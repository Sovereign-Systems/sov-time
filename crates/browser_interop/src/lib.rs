// sovereign-rust/v1 {"id":"browser_interop.root","purpose":"Bound and translate browser task text into typed scenario rows."}

//! Browser input adapters.

use sov_time_contracts::TaskInput;

const MAX_TEXT_BYTES: usize = 65_536;
const MAX_TASKS: usize = 32;

/// A failure to interpret user-entered task rows.
#[derive(Debug, Eq, PartialEq)]
pub enum TaskTextError {
    TooLarge,
    TooManyTasks,
    InvalidRow(usize),
}

/// Parses up to 32 lines of comma-separated task ID, execution, period, and deadline.
///
/// Blank lines are ignored. The byte limit is checked before parsing.
pub fn parse_task_text(text: &str) -> Result<Vec<TaskInput>, TaskTextError> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(TaskTextError::TooLarge);
    }
    let mut tasks = Vec::with_capacity(MAX_TASKS);
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if tasks.len() == MAX_TASKS {
            return Err(TaskTextError::TooManyTasks);
        }
        let row = index.checked_add(1).ok_or(TaskTextError::TooLarge)?;
        let mut fields = line.split(',').map(str::trim);
        let task = TaskInput {
            id: fields
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or(TaskTextError::InvalidRow(row))?,
            execution: fields
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or(TaskTextError::InvalidRow(row))?,
            period: fields
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or(TaskTextError::InvalidRow(row))?,
            deadline: fields
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or(TaskTextError::InvalidRow(row))?,
        };
        if fields.next().is_some() {
            return Err(TaskTextError::InvalidRow(row));
        }
        tasks.push(task);
    }
    Ok(tasks)
}

#[cfg(test)]
mod tests {
    use super::{TaskTextError, parse_task_text};

    #[test]
    fn enforces_bounds_and_preserves_exact_ticks() -> Result<(), TaskTextError> {
        let values = parse_task_text("7,1,18446744073709551615,9007199254740993")?;
        assert_eq!(
            values.first().map(|row| row.deadline),
            Some(9_007_199_254_740_993)
        );
        assert_eq!(parse_task_text("1,2,3"), Err(TaskTextError::InvalidRow(1)));
        assert_eq!(
            parse_task_text(&"1,1,1,1\n".repeat(33)),
            Err(TaskTextError::TooManyTasks)
        );
        assert_eq!(
            parse_task_text(&" ".repeat(65_537)),
            Err(TaskTextError::TooLarge)
        );
        Ok(())
    }
}

mod scenario_file;

pub use scenario_file::{
    MAX_SCENARIO_BYTES, ScenarioFile, ScenarioFileError, clear_file_selection,
    decode_scenario_file, encode_scenario_file, format_task_rows, scenario_download_url,
};

mod navigation;
pub use navigation::{
    focus_element, fullscreen_available, location, save_theme, scroll_to_initial_fragment,
    set_description, set_title, theme_preference, toggle_fullscreen,
};

mod clock;
pub use clock::PlaybackClock;
