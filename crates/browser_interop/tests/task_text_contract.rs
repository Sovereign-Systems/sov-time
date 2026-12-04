// sovereign-rust/v1 {"id":"browser_interop.tests.task_text_contract","purpose":"Preserve public task parsing, typed error precedence, exact integers, and codec compatibility during ownership migration."}

//! Public-facade regressions for a behavior-preserving ownership correction.
//! These tests intentionally import no private parser module.

use sov_time_browser_interop::{
    ScenarioFileError, TaskTextError, decode_scenario_file, encode_scenario_file, format_task_rows,
    parse_task_text,
};
use sov_time_contracts::{
    ContractError, Policy, SCHEMA_VERSION, Scenario, ScenarioOptions, TaskInput,
};

#[test]
fn public_facade_preserves_exact_integer_and_whitespace_contract() -> Result<(), TaskTextError> {
    let rows = parse_task_text("\n  +7 , 01 ,18446744073709551615,9007199254740993\r\n\t\r\n")?;
    assert_eq!(
        rows,
        vec![TaskInput {
            id: 7,
            execution: 1,
            period: u64::MAX,
            deadline: 9_007_199_254_740_993,
        }]
    );
    assert!(parse_task_text("")?.is_empty());
    assert!(parse_task_text(" \t\r\n\n")?.is_empty());
    Ok(())
}

#[test]
fn physical_line_numbers_and_rejection_precedence_are_preserved() {
    assert_eq!(
        parse_task_text("\n \r\n1,1,4,4\n\n2,1,4\n"),
        Err(TaskTextError::InvalidRow(5))
    );
    let mut full = "1,1,4,4\n".repeat(32);
    full.push_str("malformed\n");
    assert_eq!(parse_task_text(&full), Err(TaskTextError::TooManyTasks));
    let mut oversized = " ".repeat(65_536);
    oversized.push('x');
    assert_eq!(parse_task_text(&oversized), Err(TaskTextError::TooLarge));
    // A valid prefix is never returned when an admitted later line is invalid.
    assert_eq!(
        parse_task_text("1,1,4,4\n2,1,4\n"),
        Err(TaskTextError::InvalidRow(2))
    );
}

#[test]
fn invalid_schema_and_numeric_forms_retain_the_exact_error_variant() {
    for input in [
        "1,2,3",
        "1,2,3,4,5",
        "1,1,1,",
        "4294967296,1,2,2",
        "1,18446744073709551616,2,2",
        "-1,1,2,2",
        "1,1.0,2,2",
        "1,1e0,2,2",
        "0x1,1,2,2",
        "\0,1,2,2",
    ] {
        assert_eq!(
            parse_task_text(input),
            Err(TaskTextError::InvalidRow(1)),
            "{input:?}"
        );
    }
}

#[test]
fn byte_and_task_limits_remain_inclusive() -> Result<(), TaskTextError> {
    for bytes in [65_535, 65_536] {
        assert!(parse_task_text(&" ".repeat(bytes))?.is_empty());
    }
    // UTF-8 byte count, not Unicode scalar count: NBSP is trimmed whitespace.
    assert!(parse_task_text(&"\u{00a0}".repeat(32_768))?.is_empty());
    assert_eq!(
        parse_task_text(&"\u{00a0}".repeat(32_769)),
        Err(TaskTextError::TooLarge)
    );
    for count in [31, 32] {
        assert_eq!(parse_task_text(&"1,1,4,4\n".repeat(count))?.len(), count);
    }
    assert_eq!(
        parse_task_text(&"1,1,4,4\n".repeat(33)),
        Err(TaskTextError::TooManyTasks)
    );
    Ok(())
}

#[test]
fn parser_syntax_stays_separate_from_contract_and_domain_admission() -> Result<(), TaskTextError> {
    // This migration must not silently move downstream semantics into parsing.
    let rows = parse_task_text("0,0,0,0\n0,3,4,2\n")?;
    assert_eq!(
        rows,
        vec![
            TaskInput {
                id: 0,
                execution: 0,
                period: 0,
                deadline: 0
            },
            TaskInput {
                id: 0,
                execution: 3,
                period: 4,
                deadline: 2
            },
        ]
    );
    assert_eq!(
        decode_scenario_file(b"SOV-TIME,1\nedf,4,8,8,8\n1,1,4,4\n1,1,4,4\n"),
        Err(ScenarioFileError::Contract(ContractError::DuplicateTaskId(
            1
        )))
    );
    assert_eq!(
        decode_scenario_file(b"SOV-TIME,1\nedf,4,8,8,8\n\n1,1,4\n"),
        Err(ScenarioFileError::InvalidTasks(TaskTextError::InvalidRow(
            2
        )))
    );
    Ok(())
}

#[test]
fn existing_codecs_round_trip_exact_values_through_the_preserved_facade() -> Result<(), String> {
    let tasks = [
        TaskInput {
            id: 0,
            execution: 1,
            period: 4,
            deadline: 2,
        },
        TaskInput {
            id: u32::MAX,
            execution: 1,
            period: u64::MAX,
            deadline: 9_007_199_254_740_993,
        },
    ];
    assert_eq!(
        parse_task_text(&format_task_rows(&tasks)).map_err(|cause| format!("{cause:?}"))?,
        tasks
    );
    for policy in [
        Policy::EarliestDeadlineFirst,
        Policy::RateMonotonic,
        Policy::DeadlineMonotonic,
    ] {
        let options = ScenarioOptions {
            policy,
            horizon: u64::MAX,
            analysis_budget: 1_048_576,
            step_budget: 65_536,
            timeline_capacity: 16_384,
        };
        let scenario =
            Scenario::new(SCHEMA_VERSION, &tasks, options).map_err(|cause| format!("{cause:?}"))?;
        let encoded = encode_scenario_file(&scenario);
        let decoded =
            decode_scenario_file(encoded.as_bytes()).map_err(|cause| format!("{cause:?}"))?;
        assert_eq!(decoded.tasks, tasks);
        assert_eq!(decoded.options, options);
    }
    Ok(())
}
