// sovereign-rust/v1 {"id":"browser_interop.task_text","purpose":"Parse bounded exact-integer task rows while preserving typed rejection and public adapter behavior."}

//! Owned task-text parsing at the hosted browser boundary.
//!
//! Input is borrowed only for the call; success owns at most 32 rows. Task IDs
//! and ticks are parsed as exact unsigned integers without JavaScript numbers.
//! Schema syntax belongs here; identity uniqueness, option bounds, and final
//! mathematical task invariants remain with contracts/application/domain.

use sov_time_contracts::TaskInput;

const MAX_TEXT_BYTES: usize = 65_536;
const MAX_TASKS: usize = 32;

/// Failure to interpret an immutable user-entered task-row buffer.
///
/// No partial row collection is returned on error. The caller's text is unchanged.
#[derive(Debug, Eq, PartialEq)]
pub enum TaskTextError {
    /// UTF-8 input exceeds 65,536 bytes, checked before inspecting rows.
    TooLarge,
    /// A 33rd nonblank row was encountered, checked before parsing that row.
    TooManyTasks,
    /// A nonblank row has an invalid field or does not contain exactly four fields.
    ///
    /// The payload is the one-based physical line number in this task-text input;
    /// ignored blank lines still contribute to that number.
    InvalidRow(usize),
}

/// Parses ID, execution, period, and relative-deadline fields from task text.
///
/// Each nonblank physical line must contain exactly four comma-separated values.
/// Whitespace surrounding each field is trimmed. Rust's unsigned decimal parser
/// is used: leading zeroes and a leading `+` are accepted; signs below zero,
/// fractional/exponent/hex syntax, empty fields, and out-of-range values fail.
/// Blank lines are ignored. LF and CRLF input retain physical-line error numbers.
/// IDs are `u32`; execution, period, and deadline are `u64`. Zero values and
/// duplicate IDs remain syntactically valid here and are validated by later
/// contract/domain consumers. This function does not prove schedulability.
///
/// # Resources and ownership
///
/// At most 65,536 UTF-8 bytes and 32 nonblank rows are admitted. The function
/// returns an owned `Vec` and retains no borrow, browser object, or global state.
/// Ordinary hosted allocation is used; allocator failure is not represented by
/// `TaskTextError`. No global no-heap or panic-freedom claim is made.
///
/// # Errors
///
/// Returns [`TaskTextError::TooLarge`] before parsing oversized text,
/// [`TaskTextError::TooManyTasks`] before interpreting a 33rd nonblank row, or
/// [`TaskTextError::InvalidRow`] for the first malformed admitted row. No partial
/// successful prefix is returned. Existing public reexports retain their paths.
///
/// ```
/// use sov_time_browser_interop::parse_task_text;
/// # fn main() -> Result<(), sov_time_browser_interop::TaskTextError> {
/// let rows = parse_task_text("7,1,18446744073709551615,9007199254740993")?;
/// assert_eq!(rows.first().map(|row| row.deadline), Some(9_007_199_254_740_993));
/// # Ok(())
/// # }
/// ```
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
