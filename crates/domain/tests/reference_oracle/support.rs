// sovereign-rust/v1 {"id":"domain.tests.reference_oracle.support","purpose":"Independently enumerate periodic jobs and ticks to qualify the public domain APIs."}

//! Qualification-only reference model, shared by native tests and a WASM driver.
//!
//! This file never imports production selectors, proof helpers, or engine state.
//! All reference scheduling advances one integer tick. EDF demand is counted by
//! explicitly enumerating releases. Production calls occur only in adapters and
//! assertions. Fixed-priority recurrence reconstruction checks negative witness
//! payloads; it is not the oracle for positive verdicts. Heap use belongs to this
//! test context and makes no production allocation claim.

use sov_time_domain::{
    AnalysisError, AnalysisInconclusive, AnalysisOutcome, AnalysisWitness, Budget, Duration,
    Instant, Limit, ProcessorState, RelativeDeadline, SchedulingPolicy, SimulationError,
    SimulationTermination, TaskId, TaskParameterError, TaskParameters, TaskSet, TaskSetError,
    TimelineSegment, analyze, simulate,
};

type Check<T = ()> = Result<T, String>;

const POLICIES: [SchedulingPolicy; 3] = [
    SchedulingPolicy::EarliestDeadlineFirst,
    SchedulingPolicy::RateMonotonic,
    SchedulingPolicy::DeadlineMonotonic,
];
const ORACLE_MAX_HORIZON: u64 = 512;
const PROOF_UNITS: u32 = 65_536;
const SIMULATION_UNITS: u32 = 4_096;
const TRACE_SLOTS: usize = 512;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Task {
    id: u32,
    execution: u64,
    period: u64,
    deadline: u64,
}

impl Task {
    const fn new(id: u32, execution: u64, period: u64, deadline: u64) -> Self {
        Self {
            id,
            execution,
            period,
            deadline,
        }
    }
}

#[derive(Debug)]
struct Job {
    task: Task,
    due: u64,
    remaining: u64,
}

#[derive(Debug, Eq, PartialEq)]
enum End {
    Completed(u64),
    Miss { task: u32, at: u64 },
}

#[derive(Debug, Eq, PartialEq)]
struct Trace {
    end: End,
    ticks: Vec<Option<u32>>,
}

/// Counts distinguish finite model cases from Rust test-function counts.
#[derive(Debug, Eq, PartialEq)]
pub struct Counts {
    pub cases: u32,
    pub edf_schedulable: u32,
    pub rm_schedulable: u32,
    pub dm_schedulable: u32,
}

fn require(condition: bool, message: impl Into<String>) -> Check {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn add(left: u64, right: u64) -> Check<u64> {
    left.checked_add(right)
        .ok_or_else(|| "reference addition overflow".into())
}

fn gcd(mut left: u64, mut right: u64) -> Check<u64> {
    while right != 0 {
        let next = left.checked_rem(right).ok_or("reference gcd divisor")?;
        left = right;
        right = next;
    }
    Ok(left)
}

fn hyperperiod(tasks: &[Task]) -> Check<u64> {
    tasks.iter().try_fold(1_u64, |value, task| {
        value
            .checked_div(gcd(value, task.period)?)
            .and_then(|reduced| reduced.checked_mul(task.period))
            .ok_or_else(|| "reference hyperperiod overflow or invalid period".into())
    })
}

fn due_at(tick: u64, period: u64) -> bool {
    tick.checked_rem(period) == Some(0)
}

fn priority(policy: SchedulingPolicy, task: Task, absolute_deadline: u64) -> (u64, u32) {
    let first = match policy {
        SchedulingPolicy::EarliestDeadlineFirst => absolute_deadline,
        SchedulingPolicy::RateMonotonic => task.period,
        SchedulingPolicy::DeadlineMonotonic => task.deadline,
    };
    (first, task.id)
}

fn reference_trace(tasks: &[Task], policy: SchedulingPolicy, horizon: u64) -> Check<Trace> {
    require(
        horizon <= ORACLE_MAX_HORIZON,
        "reference horizon exceeds finite perimeter",
    )?;
    let mut jobs: Vec<Job> = Vec::new();
    let mut ticks = Vec::new();
    for tick in 0..=horizon {
        jobs.retain(|job| job.remaining != 0);
        if let Some(missed) = jobs
            .iter()
            .filter(|job| job.due <= tick)
            .min_by_key(|job| job.task.id)
        {
            return Ok(Trace {
                end: End::Miss {
                    task: missed.task.id,
                    at: tick,
                },
                ticks,
            });
        }
        if tick == horizon {
            return Ok(Trace {
                end: End::Completed(horizon),
                ticks,
            });
        }
        for &task in tasks {
            if due_at(tick, task.period) {
                jobs.push(Job {
                    task,
                    due: add(tick, task.deadline)?,
                    remaining: task.execution,
                });
            }
        }
        let selected = jobs
            .iter_mut()
            .min_by_key(|job| priority(policy, job.task, job.due));
        let owner = if let Some(job) = selected {
            job.remaining = job
                .remaining
                .checked_sub(1)
                .ok_or("reference execution underflow")?;
            Some(job.task.id)
        } else {
            None
        };
        ticks.push(owner);
    }
    Err("reference horizon loop did not terminate".into())
}

fn direct_demand(tasks: &[Task], endpoint: u64) -> Check<u64> {
    require(
        endpoint <= ORACLE_MAX_HORIZON,
        "reference demand endpoint exceeds perimeter",
    )?;
    let mut demand = 0;
    for task in tasks {
        for release in 0..endpoint {
            if due_at(release, task.period) && add(release, task.deadline)? <= endpoint {
                demand = add(demand, task.execution)?;
            }
        }
    }
    Ok(demand)
}

fn first_demand_miss(tasks: &[Task], horizon: u64) -> Check<Option<(u64, u64)>> {
    for endpoint in 1..=horizon {
        let demand = direct_demand(tasks, endpoint)?;
        if demand > endpoint {
            return Ok(Some((endpoint, demand)));
        }
    }
    Ok(None)
}

fn utilization_by_releases(tasks: &[Task]) -> Check<(u128, u128)> {
    let period = hyperperiod(tasks)?;
    require(
        period <= ORACLE_MAX_HORIZON,
        "reference utilization exceeds perimeter",
    )?;
    let mut workload = 0;
    for tick in 0..period {
        for task in tasks {
            if due_at(tick, task.period) {
                workload = add(workload, task.execution)?;
            }
        }
    }
    let divisor = gcd(workload, period)?;
    let numerator = workload
        .checked_div(divisor)
        .ok_or("reference utilization divisor")?;
    let denominator = period
        .checked_div(divisor)
        .ok_or("reference utilization denominator")?;
    Ok((u128::from(numerator), u128::from(denominator)))
}

fn negative_response_witness(tasks: &[Task], policy: SchedulingPolicy) -> Check<AnalysisWitness> {
    let mut ordered = tasks.to_vec();
    ordered.sort_by_key(|task| priority(policy, *task, 0));
    for (rank, task) in ordered.iter().enumerate() {
        let mut response = task.execution;
        for _ in 0..=task.deadline {
            let mut next = task.execution;
            for tick in 0..response {
                for higher in ordered.iter().take(rank) {
                    if due_at(tick, higher.period) {
                        next = add(next, higher.execution)?;
                    }
                }
            }
            if next > task.deadline {
                return Ok(AnalysisWitness::Response {
                    task: TaskId::from_raw(task.id),
                    response: next,
                    deadline: task.deadline,
                });
            }
            if next == response {
                break;
            }
            require(next > response, "reference response did not progress")?;
            response = next;
        }
    }
    Err("tick oracle found a miss but no fixed-priority witness was reconstructed".into())
}

fn production_tasks(tasks: &[Task]) -> Check<Vec<TaskParameters>> {
    tasks
        .iter()
        .map(|task| {
            let deadline = RelativeDeadline::new(Duration::from_ticks(task.deadline))
                .map_err(|cause| format!("domain deadline adapter: {cause:?}"))?;
            TaskParameters::new(
                TaskId::from_raw(task.id),
                Duration::from_ticks(task.execution),
                Duration::from_ticks(task.period),
                deadline,
            )
            .map_err(|cause| format!("domain task adapter: {cause:?}"))
        })
        .collect()
}

fn budget(units: u32) -> Check<Budget> {
    Ok(Budget::new(
        Limit::new(units).map_err(|cause| format!("budget adapter: {cause:?}"))?,
    ))
}

fn task_set(tasks: &[TaskParameters]) -> Check<TaskSet<'_>> {
    TaskSet::new(
        tasks,
        Limit::new(32).map_err(|cause| format!("task limit: {cause:?}"))?,
    )
    .map_err(|cause| format!("task-set adapter: {cause:?}"))
}

fn production_analysis(
    tasks: &[Task],
    policy: SchedulingPolicy,
    units: u32,
) -> Check<Result<AnalysisOutcome, AnalysisError>> {
    let listed = production_tasks(tasks)?;
    let set = task_set(&listed)?;
    Ok(analyze(&set, policy, &mut budget(units)?))
}

struct Run {
    result: Result<SimulationTermination, SimulationError>,
    slots: Vec<Option<TimelineSegment>>,
}

fn production_simulation(
    tasks: &[Task],
    policy: SchedulingPolicy,
    horizon: u64,
    units: u32,
    capacity: usize,
) -> Check<Run> {
    let listed = production_tasks(tasks)?;
    let set = task_set(&listed)?;
    let mut slots = vec![None; capacity];
    let result = simulate(
        &set,
        policy,
        Instant::from_ticks(horizon),
        budget(units)?,
        &mut slots,
    );
    Ok(Run { result, slots })
}

fn observed_ticks(slots: &[Option<TimelineSegment>]) -> Check<Vec<Option<u32>>> {
    let mut ticks = Vec::new();
    let mut cursor = 0;
    let mut previous = None;
    let mut empty_seen = false;
    for slot in slots {
        let Some(segment) = slot else {
            empty_seen = true;
            continue;
        };
        require(!empty_seen, "nonempty timeline slot follows empty slot")?;
        let start = segment.start().ticks();
        let end = segment.end().ticks();
        require(
            start == cursor && start < end,
            "timeline is not a contiguous nonempty prefix",
        )?;
        require(
            end <= ORACLE_MAX_HORIZON,
            "observed tick expansion exceeds perimeter",
        )?;
        let owner = match segment.state() {
            ProcessorState::Idle => None,
            ProcessorState::Running(id) => Some(id.get()),
        };
        require(
            previous != Some(owner),
            "adjacent equivalent segments were not coalesced",
        )?;
        for _ in start..end {
            ticks.push(owner);
        }
        cursor = end;
        previous = Some(owner);
    }
    Ok(ticks)
}

fn expected_termination(end: &End) -> SimulationTermination {
    match *end {
        End::Completed(tick) => SimulationTermination::CompletedHorizon {
            covered_until: Instant::from_ticks(tick),
        },
        End::Miss { task, at } => SimulationTermination::DeadlineMiss {
            task_id: TaskId::from_raw(task),
            deadline: Instant::from_ticks(at),
        },
    }
}

fn verify_trace_at(tasks: &[Task], policy: SchedulingPolicy, horizon: u64) -> Check<Trace> {
    let expected = reference_trace(tasks, policy, horizon)?;
    let actual = production_simulation(tasks, policy, horizon, SIMULATION_UNITS, TRACE_SLOTS)?;
    require(
        actual.result == Ok(expected_termination(&expected.end)),
        format!(
            "termination mismatch: {policy:?} {tasks:?} horizon={horizon}; actual={:?}; expected={:?}",
            actual.result, expected.end
        ),
    )?;
    let actual_ticks = observed_ticks(&actual.slots)?;
    require(
        actual_ticks == expected.ticks,
        format!(
            "occupancy mismatch: {policy:?} {tasks:?} horizon={horizon}; actual={actual_ticks:?}; expected={:?}",
            expected.ticks
        ),
    )?;
    Ok(expected)
}

fn verify_case(tasks: &[Task], policy: SchedulingPolicy) -> Check<bool> {
    let horizon = hyperperiod(tasks)?
        .checked_mul(2)
        .ok_or("reference doubled horizon")?;
    let reference = verify_trace_at(tasks, policy, horizon)?;
    let schedulable = matches!(reference.end, End::Completed(_));
    let actual = production_analysis(tasks, policy, PROOF_UNITS)?
        .map_err(|cause| format!("unexpected production analysis error: {cause:?} {tasks:?}"))?;
    let expected = if schedulable {
        AnalysisOutcome::Schedulable
    } else if policy == SchedulingPolicy::EarliestDeadlineFirst {
        let (numerator, denominator) = utilization_by_releases(tasks)?;
        if numerator > denominator {
            AnalysisOutcome::Unschedulable(AnalysisWitness::Utilization {
                numerator,
                denominator,
            })
        } else {
            let (interval, demand) = first_demand_miss(tasks, horizon)?
                .ok_or("tick miss had no independently enumerated EDF demand violation")?;
            AnalysisOutcome::Unschedulable(AnalysisWitness::Demand { interval, demand })
        }
    } else {
        AnalysisOutcome::Unschedulable(negative_response_witness(tasks, policy)?)
    };
    require(
        actual == expected,
        format!(
            "analysis mismatch: {policy:?} {tasks:?}; actual={actual:?}; expected={expected:?}"
        ),
    )?;
    if policy == SchedulingPolicy::EarliestDeadlineFirst {
        require(
            first_demand_miss(tasks, horizon)?.is_none() == schedulable,
            format!("independent tick/demand disagreement: {tasks:?}"),
        )?;
    }
    Ok(schedulable)
}

fn model(max_period: u64, id: u32) -> Vec<Task> {
    let mut result = Vec::new();
    for period in 1..=max_period {
        for deadline in 1..=period {
            for execution in 1..=deadline {
                result.push(Task::new(id, execution, period, deadline));
            }
        }
    }
    result
}

fn record(counts: &mut Counts, policy: SchedulingPolicy, positive: bool) -> Check {
    counts.cases = counts.cases.checked_add(1).ok_or("case counter overflow")?;
    if positive {
        let value = match policy {
            SchedulingPolicy::EarliestDeadlineFirst => &mut counts.edf_schedulable,
            SchedulingPolicy::RateMonotonic => &mut counts.rm_schedulable,
            SchedulingPolicy::DeadlineMonotonic => &mut counts.dm_schedulable,
        };
        *value = value.checked_add(1).ok_or("positive counter overflow")?;
    }
    Ok(())
}

fn zero_counts() -> Counts {
    Counts {
        cases: 0,
        edf_schedulable: 0,
        rm_schedulable: 0,
        dm_schedulable: 0,
    }
}

/// Runs exactly 3,136 task sets / 9,408 policy cases, including every verdict.
pub fn verify_two_task_space() -> Check<Counts> {
    let mut counts = zero_counts();
    for a in model(6, 1) {
        for b in model(6, 2) {
            for policy in POLICIES {
                record(&mut counts, policy, verify_case(&[a, b], policy)?)?;
            }
        }
    }
    let expected = Counts {
        cases: 9_408,
        edf_schedulable: 1_428,
        rm_schedulable: 1_100,
        dm_schedulable: 1_394,
    };
    require(
        counts == expected,
        format!("two-task denominator/count mismatch: {counts:?}"),
    )?;
    Ok(counts)
}

/// Runs exactly 8,000 task sets / 24,000 policy cases without production oracles.
pub fn verify_three_task_space() -> Check<Counts> {
    let mut counts = zero_counts();
    for a in model(4, 1) {
        for b in model(4, 2) {
            for c in model(4, 3) {
                for policy in POLICIES {
                    record(&mut counts, policy, verify_case(&[a, b, c], policy)?)?;
                }
            }
        }
    }
    let expected = Counts {
        cases: 24_000,
        edf_schedulable: 369,
        rm_schedulable: 164,
        dm_schedulable: 354,
    };
    require(
        counts == expected,
        format!("three-task denominator/count mismatch: {counts:?}"),
    )?;
    Ok(counts)
}

/// Mixed periods/deadlines, all storage permutations, exact endpoints, and IDs.
pub fn verify_named_traces() -> Check {
    let mut order_policy_checks = 0_u32;
    let mut endpoint_checks = 0_u32;
    let groups = [
        vec![Task::new(1, 2, 4, 4), Task::new(2, 1, 5, 1)],
        vec![
            Task::new(9, 2, 7, 4),
            Task::new(1, 1, 3, 2),
            Task::new(5, 1, 5, 5),
        ],
        vec![
            Task::new(0, 1, 4, 2),
            Task::new(u32::MAX, 2, 6, 4),
            Task::new(7, 1, 8, 5),
        ],
        vec![Task::new(1, 2, 5, 3), Task::new(2, 4, 8, 6)],
        vec![Task::new(7, 1, 4, 4), Task::new(2, 1, 4, 4)],
        vec![Task::new(1, 2, 4, 2)],
    ];
    for listed in groups {
        let mut orders = Vec::new();
        match listed.as_slice() {
            [a] => orders.push(vec![*a]),
            [a, b] => {
                orders.push(vec![*a, *b]);
                orders.push(vec![*b, *a]);
            }
            [a, b, c] => {
                for order in [
                    [*a, *b, *c],
                    [*a, *c, *b],
                    [*b, *a, *c],
                    [*b, *c, *a],
                    [*c, *a, *b],
                    [*c, *b, *a],
                ] {
                    orders.push(order.to_vec());
                }
            }
            _ => return Err("unbound named-case cardinality".into()),
        }
        for policy in POLICIES {
            let horizon = hyperperiod(&listed)?
                .checked_mul(2)
                .ok_or("named horizon")?;
            let baseline = reference_trace(&listed, policy, horizon)?;
            for order in orders.iter() {
                let _ = verify_case(order, policy)?;
                order_policy_checks = order_policy_checks
                    .checked_add(1)
                    .ok_or("named case counter")?;
                require(
                    reference_trace(order, policy, horizon)? == baseline,
                    "reference order dependence",
                )?;
                for endpoint in [0, 1, 2, 3, 4, 5, 6, horizon] {
                    let _ = verify_trace_at(order, policy, endpoint)?;
                    endpoint_checks = endpoint_checks
                        .checked_add(1)
                        .ok_or("named endpoint counter")?;
                }
            }
        }
    }
    require(
        order_policy_checks == 57 && endpoint_checks == 456,
        format!(
            "named coverage mismatch: orders/policies={order_policy_checks}, endpoints={endpoint_checks}"
        ),
    )?;
    for policy in POLICIES {
        for horizon in [0, 1, 4] {
            let _ = verify_trace_at(&[], policy, horizon)?;
        }
        let mut maximum = Vec::new();
        for id in 1..=32 {
            maximum.push(Task::new(id, 1, 64, 64));
        }
        maximum.reverse();
        let _ = verify_case(&maximum, policy)?;
    }
    Ok(())
}

/// Exact work/capacity boundaries and finite failures, separate from tick time.
pub fn verify_resource_and_arithmetic_boundaries() -> Check {
    let rm = SchedulingPolicy::RateMonotonic;
    let edf = SchedulingPolicy::EarliestDeadlineFirst;
    for (policy, tasks, before, complete) in [
        (rm, [Task::new(1, 1, 4, 4), Task::new(2, 1, 5, 5)], 4, 5),
        (edf, [Task::new(1, 1, 4, 2), Task::new(2, 1, 5, 5)], 7, 8),
    ] {
        require(
            production_analysis(&tasks, policy, before)?
                == Ok(AnalysisOutcome::Inconclusive(
                    AnalysisInconclusive::BudgetExhausted,
                )),
            "proof boundary must be inconclusive before final work unit",
        )?;
        require(
            production_analysis(&tasks, policy, complete)? == Ok(AnalysisOutcome::Schedulable),
            "proof boundary must complete with exact sufficient units",
        )?;
    }
    let listed = production_tasks(&[Task::new(1, 1, 4, 4)])?;
    let set = task_set(&listed)?;
    let mut exhausted = budget(1)?;
    exhausted
        .try_consume_one()
        .map_err(|cause| format!("budget fixture: {cause:?}"))?;
    require(
        analyze(&set, edf, &mut exhausted) == Ok(AnalysisOutcome::Schedulable),
        "implicit EDF must need no recurrence unit",
    )?;
    require(
        exhausted.remaining() == 0,
        "implicit EDF changed exhausted budget",
    )?;
    let mut over = budget(1_048_577)?;
    require(
        analyze(&set, rm, &mut over) == Err(AnalysisError::BudgetLimitExceeded)
            && over.remaining() == 1_048_577,
        "oversized analysis budget was not preserved",
    )?;

    let task = [Task::new(1, 1, 3, 3)];
    for (units, covered, steps, owners) in [
        (1, 0, 1, vec![]),
        (2, 1, 2, vec![Some(1)]),
        (3, 3, 3, vec![Some(1), None, None]),
    ] {
        let run = production_simulation(&task, edf, 4, units, 4)?;
        require(
            run.result
                == Ok(SimulationTermination::StepBudgetExhausted {
                    covered_until: Instant::from_ticks(covered),
                    steps_completed: steps,
                }),
            "exact step-budget termination mismatch",
        )?;
        require(
            observed_ticks(&run.slots)? == owners,
            "step budget changed committed prefix",
        )?;
    }
    let run = production_simulation(&task, edf, 4, 4, 4)?;
    require(
        run.result
            == Ok(SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(4),
            }),
        "four semantic steps must complete fixture",
    )?;

    let run = production_simulation(&[Task::new(1, 1, 4, 4)], edf, 4, 16, 1)?;
    require(
        run.result
            == Ok(SimulationTermination::TimelineCapacityExhausted {
                covered_until: Instant::from_ticks(1),
                segments_written: 1,
            }),
        "timeline exhaustion classification mismatch",
    )?;
    require(
        observed_ticks(&run.slots)? == vec![Some(1)],
        "timeline exhaustion changed prefix",
    )?;
    let run = production_simulation(&[Task::new(1, 1, 1, 1)], edf, 4, 16, 1)?;
    require(
        run.result
            == Ok(SimulationTermination::CompletedHorizon {
                covered_until: Instant::from_ticks(4),
            }),
        "full timeline must still merge consecutive same-owner intervals",
    )?;
    require(
        observed_ticks(&run.slots)? == vec![Some(1); 4],
        "merge fixture trace mismatch",
    )?;
    for capacity in [0, 16_385] {
        let run = production_simulation(&task, edf, 4, 16, capacity)?;
        require(
            run.result.is_err() && run.slots.iter().all(Option::is_none),
            "invalid capacity changed output",
        )?;
    }
    let run = production_simulation(&task, edf, 4, 65_537, 4)?;
    let error = run
        .result
        .err()
        .ok_or("oversized simulation budget accepted")?;
    require(
        error.rejected_step_budget() == Some(65_537) && run.slots.iter().all(Option::is_none),
        "oversized simulation budget cause/output mismatch",
    )?;

    let overflow = [
        Task::new(1, u64::MAX, u64::MAX, u64::MAX),
        Task::new(2, 1, u64::MAX, u64::MAX),
    ];
    require(
        production_analysis(&overflow, rm, 32)? == Err(AnalysisError::Arithmetic),
        "unrepresentable response must be typed arithmetic error",
    )?;
    let period = u64::MAX.checked_sub(1).ok_or("near-limit period")?;
    let run = production_simulation(&[Task::new(1, 1, period, 2)], edf, u64::MAX, 8, 4)?;
    let error = run
        .result
        .err()
        .ok_or("release/deadline overflow accepted")?;
    require(
        !error.timeline_not_empty() && error.rejected_step_budget().is_none(),
        "wrong public rejection class",
    )?;
    require(
        observed_ticks(&run.slots)? == vec![Some(1)],
        "overflow failed to preserve only prior committed prefix",
    )?;
    // Detailed arithmetic cause is private. Existing engine tests must additionally
    // assert ReleaseTimeArithmetic { AdditionOverflow }; do not parse Debug strings.

    let mut reused = production_simulation(&task, edf, 1, 8, 4)?.slots;
    let saved = reused.clone();
    let listed = production_tasks(&task)?;
    let set = task_set(&listed)?;
    let error = simulate(&set, edf, Instant::from_ticks(4), budget(8)?, &mut reused)
        .err()
        .ok_or("nonempty timeline accepted")?;
    require(
        error.timeline_not_empty() && reused == saved,
        "nonempty rejection changed existing timeline",
    )?;
    Ok(())
}

/// Constructor rejection boundaries remain distinct from scheduling verdicts.
pub fn verify_model_admission_boundaries() -> Check {
    let deadline =
        RelativeDeadline::new(Duration::from_ticks(2)).map_err(|_| "deadline fixture")?;
    for (execution, period, expected) in [
        (0, 4, TaskParameterError::ZeroExecution),
        (1, 0, TaskParameterError::ZeroPeriod),
        (3, 4, TaskParameterError::ExecutionExceedsDeadline),
        (1, 1, TaskParameterError::DeadlineExceedsPeriod),
    ] {
        require(
            TaskParameters::new(
                TaskId::from_raw(1),
                Duration::from_ticks(execution),
                Duration::from_ticks(period),
                deadline,
            )
            .err()
                == Some(expected),
            "task error precedence mismatch",
        )?;
    }
    require(
        RelativeDeadline::new(Duration::ZERO).is_err(),
        "zero deadline accepted",
    )?;
    let duplicate = production_tasks(&[Task::new(1, 1, 4, 4), Task::new(1, 1, 5, 5)])?;
    require(
        TaskSet::new(&duplicate, Limit::new(32).map_err(|_| "limit")?).err()
            == Some(TaskSetError::DuplicateTaskId(TaskId::from_raw(1))),
        "duplicate identity accepted",
    )?;
    let mut over = Vec::new();
    for id in 1..=33 {
        over.push(Task::new(id, 1, 64, 64));
    }
    let listed = production_tasks(&over)?;
    require(
        TaskSet::new(&listed, Limit::new(33).map_err(|_| "limit")?).err()
            == Some(TaskSetError::TaskCapacityExceeded),
        "33 tasks bypassed domain hard cap",
    )?;
    Ok(())
}

/// Runs all qualification groups; the WASM bridge returns this stable receipt.
pub fn run_all() -> Check<String> {
    let two = verify_two_task_space()?;
    let three = verify_three_task_space()?;
    verify_named_traces()?;
    verify_resource_and_arithmetic_boundaries()?;
    verify_model_admission_boundaries()?;
    let cases = two
        .cases
        .checked_add(three.cases)
        .ok_or("combined case counter")?;
    Ok(format!(
        "{{\"schema\":\"sov-time-core-oracle/1\",\"base_policy_cases\":{cases},\"two_task_cases\":{},\"three_task_cases\":{},\"named_traces\":true,\"resource_boundaries\":true,\"admission_boundaries\":true}}",
        two.cases, three.cases
    ))
}
