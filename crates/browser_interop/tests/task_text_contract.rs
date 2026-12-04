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

#[test]
fn deterministic_codec_campaign_covers_round_trips_and_single_edits() -> Result<(), String> {
    use std::collections::BTreeSet;

    let policies = [
        Policy::EarliestDeadlineFirst,
        Policy::RateMonotonic,
        Policy::DeadlineMonotonic,
    ];
    let periods = [
        4,
        7,
        9_007_199_254_740_991,
        9_007_199_254_740_992,
        9_007_199_254_740_993,
        u64::MAX,
    ];
    let counts = core::iter::repeat_n(2, 500).chain([0, 1, 2, 32].into_iter().cycle());
    let mut encodings = BTreeSet::new();
    let mut edited_inputs = BTreeSet::new();
    let mut accepted_edits = 0_usize;
    let mut rejected_edits = 0_usize;
    for ((case, policy), count) in (0_u32..1_000).zip(policies.into_iter().cycle()).zip(counts) {
        let ids = [case, u32::MAX].into_iter().chain(1_000..1_030);
        let tasks: Vec<_> = ids
            .zip(periods.into_iter().cycle())
            .take(count)
            .map(|(id, period)| TaskInput {
                id,
                execution: 1,
                period,
                deadline: if period < 10 {
                    period.saturating_sub(1)
                } else {
                    period
                },
            })
            .collect();
        let options = ScenarioOptions {
            policy,
            horizon: if case == 999 {
                u64::MAX
            } else {
                u64::from(case)
            },
            analysis_budget: 1_048_576,
            step_budget: 65_536,
            timeline_capacity: 16_384,
        };
        let admitted = Scenario::new(SCHEMA_VERSION, &tasks, options).map_err(debug_error)?;
        let encoded = encode_scenario_file(&admitted);
        let decoded = decode_scenario_file(encoded.as_bytes()).map_err(debug_error)?;
        assert_eq!(decoded.tasks, tasks);
        assert_eq!(decoded.options, options);
        let round_trip =
            Scenario::new(SCHEMA_VERSION, &decoded.tasks, decoded.options).map_err(debug_error)?;
        assert_eq!(round_trip.version(), SCHEMA_VERSION);
        assert_eq!(encode_scenario_file(&round_trip), encoded);
        assert!(
            encodings.insert(encoded.clone()),
            "duplicate canonical fixture {case}"
        );
        if case >= 500 {
            continue;
        }

        let mut lines = encoded.lines();
        let header = lines.next().ok_or("expected header")?;
        let settings = lines.next().ok_or("expected settings")?;
        let first_row = lines.next().ok_or("expected first task")?;
        let tail_row = lines.next().ok_or("expected second task")?;
        let (policy_name, setting_values) = settings
            .split_once(',')
            .ok_or("expected policy separator")?;
        let (through_steps, _) = settings
            .rsplit_once(',')
            .ok_or("expected capacity separator")?;
        let (_, bounds) = setting_values
            .split_once(',')
            .ok_or("expected horizon separator")?;
        let (through_period, _) = first_row
            .rsplit_once(',')
            .ok_or("expected deadline separator")?;
        let (_, first_fields) = first_row
            .split_once(',')
            .ok_or("expected first ID separator")?;
        let (_, last_fields) = tail_row
            .split_once(',')
            .ok_or("expected second ID separator")?;
        let rows = format!("{first_row}\n{tail_row}\n");
        let wrong_row = || ScenarioFileError::InvalidTasks(TaskTextError::InvalidRow(1));
        let edits = [
            (
                "header-byte",
                format!("OV-TIME,1\n{settings}\n{rows}"),
                Some(ScenarioFileError::InvalidHeader),
            ),
            (
                "version",
                format!("SOV-TIME,2\n{settings}\n{rows}"),
                Some(ScenarioFileError::Contract(
                    ContractError::UnsupportedVersion(2),
                )),
            ),
            (
                "header-separator",
                format!("{header}{settings}\n{rows}"),
                Some(ScenarioFileError::InvalidHeader),
            ),
            (
                "settings-separator",
                format!("{header}\n{settings}{rows}"),
                Some(ScenarioFileError::InvalidOptions),
            ),
            (
                "policy",
                format!("{header}\nunknown,{setting_values}\n{rows}"),
                Some(ScenarioFileError::InvalidOptions),
            ),
            (
                "missing-setting",
                format!("{header}\n{through_steps}\n{rows}"),
                Some(ScenarioFileError::InvalidOptions),
            ),
            (
                "extra-setting",
                format!("{header}\n{settings},1\n{rows}"),
                Some(ScenarioFileError::InvalidOptions),
            ),
            (
                "nonnumeric-setting",
                format!("{header}\n{policy_name},tick,{bounds}\n{rows}"),
                Some(ScenarioFileError::InvalidOptions),
            ),
            (
                "out-of-range-setting",
                format!("{header}\n{through_steps},16385\n{rows}"),
                Some(ScenarioFileError::Contract(ContractError::TimelineCapacity)),
            ),
            ("crlf", encoded.replace('\n', "\r\n"), None),
            (
                "leading-plus",
                format!("{header}\n{settings}\n+{rows}"),
                None,
            ),
            (
                "leading-zero",
                format!("{header}\n{settings}\n0{rows}"),
                None,
            ),
            (
                "field-space",
                format!("{header}\n{settings}\n {case} ,{first_fields}\n{tail_row}\n"),
                None,
            ),
            ("blank-row", format!("{header}\n{settings}\n\n{rows}"), None),
            (
                "missing-task-field",
                format!("{header}\n{settings}\n{through_period}\n{tail_row}\n"),
                Some(wrong_row()),
            ),
            (
                "extra-task-field",
                format!("{header}\n{settings}\n{first_row},1\n{tail_row}\n"),
                Some(wrong_row()),
            ),
            (
                "out-of-range-id",
                format!("{header}\n{settings}\n4294967296,{first_fields}\n{tail_row}\n"),
                Some(wrong_row()),
            ),
            (
                "out-of-range-tick",
                format!(
                    "{header}\n{settings}\n{through_period},18446744073709551616\n{tail_row}\n"
                ),
                Some(wrong_row()),
            ),
            (
                "duplicate-id",
                format!("{header}\n{settings}\n{first_row}\n{case},{last_fields}\n"),
                Some(ScenarioFileError::Contract(ContractError::DuplicateTaskId(
                    case,
                ))),
            ),
            (
                "reverse-order",
                format!("{header}\n{settings}\n{tail_row}\n{first_row}\n"),
                None,
            ),
        ];
        for (mutation, input, rejection) in edits {
            assert!(input.len() <= 65_537);
            assert!(!encodings.contains(&input) || mutation == "reverse-order");
            match rejection {
                Some(expected) => {
                    assert_eq!(
                        decode_scenario_file(input.as_bytes()),
                        Err(expected),
                        "{case}/{mutation}"
                    );
                    rejected_edits = rejected_edits.saturating_add(1);
                }
                None => {
                    let decoded = decode_scenario_file(input.as_bytes())
                        .map_err(|error| format!("{case}/{mutation}: {error:?}"))?;
                    let mut expected = tasks.clone();
                    if mutation == "reverse-order" {
                        expected.reverse();
                    }
                    assert_eq!(decoded.tasks, expected, "{case}/{mutation}");
                    assert_eq!(decoded.options, options, "{case}/{mutation}");
                    let re_admitted =
                        Scenario::new(SCHEMA_VERSION, &decoded.tasks, decoded.options)
                            .map_err(debug_error)?;
                    let expected_scenario =
                        Scenario::new(SCHEMA_VERSION, &expected, options).map_err(debug_error)?;
                    assert_eq!(
                        encode_scenario_file(&re_admitted),
                        encode_scenario_file(&expected_scenario),
                        "{case}/{mutation}"
                    );
                    accepted_edits = accepted_edits.saturating_add(1);
                }
            }
            assert!(
                edited_inputs.insert(input),
                "duplicate edit {case}/{mutation}"
            );
        }
    }
    assert_eq!(encodings.len(), 1_000);
    assert_eq!(edited_inputs.len(), 10_000);
    assert_eq!((accepted_edits, rejected_edits), (3_000, 7_000));
    println!(
        "deterministic codec campaign seed=0 valid=1000 edits=10000 accepted={accepted_edits} rejected={rejected_edits}"
    );
    Ok(())
}

fn debug_error(error: impl core::fmt::Debug) -> String {
    format!("{error:?}")
}

#[test]
fn scenario_codec_checks_raw_byte_limits_and_error_precedence() -> Result<(), ScenarioFileError> {
    const HEADER: &[u8] = b"SOV-TIME,1\nedf,18446744073709551615,1048576,65536,16384\n";
    for size in [65_535, 65_536] {
        let mut input = HEADER.to_vec();
        input.resize(size, b' ');
        assert!(decode_scenario_file(&input)?.tasks.is_empty());
    }
    let mut oversized = vec![0xff; 65_537];
    assert_eq!(
        decode_scenario_file(&oversized),
        Err(ScenarioFileError::TooLarge)
    );
    oversized.truncate(65_536);
    assert_eq!(
        decode_scenario_file(&oversized),
        Err(ScenarioFileError::InvalidEncoding)
    );
    let mut multibyte = HEADER.to_vec();
    while multibyte.len() <= 65_534 {
        multibyte.extend_from_slice("\u{a0}".as_bytes());
    }
    assert!(decode_scenario_file(&multibyte)?.tasks.is_empty());
    multibyte.extend_from_slice("\u{a0}".as_bytes());
    assert_eq!(
        decode_scenario_file(&multibyte),
        Err(ScenarioFileError::TooLarge)
    );

    for count in [31, 32, 33] {
        let mut input = HEADER.to_vec();
        for id in 0..count {
            input.extend_from_slice(format!("\n{id},1,4,4\n").as_bytes());
        }
        if count < 33 {
            assert_eq!(decode_scenario_file(&input)?.tasks.len(), count);
        } else {
            assert_eq!(
                decode_scenario_file(&input),
                Err(ScenarioFileError::InvalidTasks(TaskTextError::TooManyTasks))
            );
        }
    }
    for (options, expected) in [
        ("edf,0,0,1,1", ContractError::AnalysisBudget),
        ("edf,0,1048577,1,1", ContractError::AnalysisBudget),
        ("edf,0,1,0,1", ContractError::StepBudget),
        ("edf,0,1,65537,1", ContractError::StepBudget),
        ("edf,0,1,1,0", ContractError::TimelineCapacity),
        ("edf,0,1,1,16385", ContractError::TimelineCapacity),
    ] {
        let input = format!("SOV-TIME,1\n{options}\n0,1,1,1\n");
        assert_eq!(
            decode_scenario_file(input.as_bytes()),
            Err(ScenarioFileError::Contract(expected))
        );
    }
    assert_eq!(
        decode_scenario_file(b"\xff"),
        Err(ScenarioFileError::InvalidEncoding)
    );
    assert_eq!(
        decode_scenario_file(b"SOV-TIME,1"),
        Err(ScenarioFileError::InvalidHeader)
    );
    assert_eq!(
        decode_scenario_file(b"SOV-TIME,1\nedf,0,1,1,1"),
        Err(ScenarioFileError::InvalidOptions)
    );
    let zeros = decode_scenario_file(b"SOV-TIME,1\nedf,0,1,1,1\n0,0,0,0\n")?;
    assert_eq!(zeros.options.horizon, 0);
    assert_eq!(
        zeros.tasks,
        [TaskInput {
            id: 0,
            execution: 0,
            period: 0,
            deadline: 0
        }]
    );
    assert_eq!(
        decode_scenario_file(b"SOV-TIME,1\nedf,18446744073709551616,1,1,1\n"),
        Err(ScenarioFileError::InvalidOptions)
    );
    Ok(())
}
