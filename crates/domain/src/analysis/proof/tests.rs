// sovereign-rust/v1 {"id":"domain.analysis.proof.tests","purpose":"Verify exact scheduling proof decisions, witnesses, and work bounds."}

extern crate std;

use super::{Error, Inconclusive, Outcome, Witness, analyze};
use crate::scheduler::SchedulingPolicy::{
    self, DeadlineMonotonic, EarliestDeadlineFirst, RateMonotonic,
};
use crate::simulation::{SimulationTermination, run_simulation};
use crate::{Budget, Duration, Instant, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};

fn run(
    policy: SchedulingPolicy,
    input: &[(u32, u64, u64, u64)],
    units: u32,
) -> core::result::Result<super::Result, &'static str> {
    let tasks: std::vec::Vec<_> = input
        .iter()
        .map(|&(id, execution, period, deadline)| {
            TaskParameters::new(
                TaskId::from_raw(id),
                Duration::from_ticks(execution),
                Duration::from_ticks(period),
                RelativeDeadline::new(Duration::from_ticks(deadline)).map_err(|_| "deadline")?,
            )
            .map_err(|_| "task")
        })
        .collect::<core::result::Result<_, _>>()?;
    let tasks =
        TaskSet::new(&tasks, Limit::new(32).map_err(|_| "task limit")?).map_err(|_| "task set")?;
    let mut budget = Budget::new(Limit::new(units).map_err(|_| "budget limit")?);
    Ok(analyze(&tasks, policy, &mut budget))
}

#[test]
fn fixed_priority_reference_vectors() -> core::result::Result<(), &'static str> {
    assert_eq!(
        run(RateMonotonic, &[(1, 1, 4, 4), (2, 1, 5, 5)], 32)?,
        Ok(Outcome::Schedulable)
    );
    assert_eq!(
        run(DeadlineMonotonic, &[(1, 1, 4, 2), (2, 2, 5, 5)], 32)?,
        Ok(Outcome::Schedulable)
    );
    for (policy, tasks, response, deadline) in [
        (RateMonotonic, [(1, 2, 3, 3), (2, 2, 5, 5)], 6, 5),
        (DeadlineMonotonic, [(1, 2, 5, 3), (2, 4, 8, 6)], 8, 6),
    ] {
        let [first, second] = tasks;
        for order in [tasks, [second, first]] {
            assert_eq!(
                run(policy, &order, 32)?,
                Ok(Outcome::Unschedulable(Witness::Response {
                    task: TaskId::from_raw(2),
                    response,
                    deadline,
                }))
            );
        }
    }
    Ok(())
}

#[test]
fn edf_reference_vectors() -> core::result::Result<(), &'static str> {
    let edf = EarliestDeadlineFirst;
    assert_eq!(
        run(edf, &[(1, 2, 5, 2), (2, 2, 7, 3)], 32)?,
        Ok(Outcome::Unschedulable(Witness::Demand {
            interval: 3,
            demand: 4
        }))
    );
    assert_eq!(
        run(edf, &[(2, 1, 5, 5), (1, 1, 4, 2)], 32)?,
        Ok(Outcome::Schedulable)
    );
    assert_eq!(
        run(edf, &[(1, 1, 2, 2), (2, 1, 2, 2)], 2)?,
        Ok(Outcome::Schedulable)
    );
    assert_eq!(
        run(edf, &[(1, 2, 3, 3), (2, 1, 2, 2)], 2)?,
        Ok(Outcome::Unschedulable(Witness::Utilization {
            numerator: 7,
            denominator: 6
        }))
    );
    Ok(())
}

#[test]
fn proof_budget_and_overflow_remain_distinct() -> core::result::Result<(), &'static str> {
    assert_eq!(
        run(RateMonotonic, &[(1, 1, 4, 4), (2, 1, 5, 5)], 4)?,
        Ok(Outcome::Inconclusive(Inconclusive::BudgetExhausted))
    );
    assert_eq!(
        run(EarliestDeadlineFirst, &[(1, 1, 4, 2), (2, 1, 5, 5)], 4)?,
        Ok(Outcome::Inconclusive(Inconclusive::BudgetExhausted))
    );
    assert_eq!(
        run(
            RateMonotonic,
            &[
                (1, u64::MAX, u64::MAX, u64::MAX),
                (2, 1, u64::MAX, u64::MAX)
            ],
            32
        )?,
        Err(Error::Arithmetic)
    );
    Ok(())
}

#[test]
fn analysis_budget_rejects_zero_and_enforces_exact_ceiling()
-> core::result::Result<(), &'static str> {
    assert_eq!(Limit::new(0).err(), Some(crate::LimitError::Zero));
    let tasks =
        TaskSet::new(&[], Limit::new(1).map_err(|_| "task limit")?).map_err(|_| "task set")?;
    for policy in [RateMonotonic, DeadlineMonotonic, EarliestDeadlineFirst] {
        let mut maximum = Budget::new(Limit::new(1_048_576).map_err(|_| "budget limit")?);
        assert_eq!(
            analyze(&tasks, policy, &mut maximum),
            Ok(Outcome::Schedulable)
        );
        let mut over = Budget::new(Limit::new(1_048_577).map_err(|_| "budget limit")?);
        assert_eq!(
            analyze(&tasks, policy, &mut over),
            Err(Error::BudgetLimitExceeded)
        );
        assert_eq!(over.remaining(), 1_048_577);
    }
    Ok(())
}

#[test]
fn cross_001_analysis_agrees_with_finite_simulation() -> core::result::Result<(), &'static str> {
    use SimulationTermination::{CompletedHorizon, DeadlineMiss};

    let horizon = Instant::from_ticks(40);
    let task_two = TaskId::from_raw(2);
    let cases = [
        (
            RateMonotonic,
            [(1, 1, 4, 4), (2, 1, 5, 5)],
            None,
            CompletedHorizon {
                covered_until: horizon,
            },
        ),
        (
            RateMonotonic,
            [(1, 2, 3, 3), (2, 2, 5, 5)],
            Some(Witness::Response {
                task: task_two,
                response: 6,
                deadline: 5,
            }),
            DeadlineMiss {
                task_id: task_two,
                deadline: Instant::from_ticks(5),
            },
        ),
        (
            DeadlineMonotonic,
            [(1, 1, 4, 2), (2, 2, 5, 5)],
            None,
            CompletedHorizon {
                covered_until: horizon,
            },
        ),
        (
            DeadlineMonotonic,
            [(1, 2, 5, 3), (2, 4, 8, 6)],
            Some(Witness::Response {
                task: task_two,
                response: 8,
                deadline: 6,
            }),
            DeadlineMiss {
                task_id: task_two,
                deadline: Instant::from_ticks(6),
            },
        ),
        (
            EarliestDeadlineFirst,
            [(1, 1, 4, 2), (2, 1, 5, 5)],
            None,
            CompletedHorizon {
                covered_until: horizon,
            },
        ),
        (
            EarliestDeadlineFirst,
            [(1, 2, 5, 2), (2, 2, 7, 3)],
            Some(Witness::Demand {
                interval: 3,
                demand: 4,
            }),
            DeadlineMiss {
                task_id: task_two,
                deadline: Instant::from_ticks(3),
            },
        ),
        (
            EarliestDeadlineFirst,
            [(1, 1, 2, 2), (2, 1, 2, 2)],
            None,
            CompletedHorizon {
                covered_until: horizon,
            },
        ),
        (
            EarliestDeadlineFirst,
            [(1, 2, 3, 3), (2, 1, 2, 2)],
            Some(Witness::Utilization {
                numerator: 7,
                denominator: 6,
            }),
            DeadlineMiss {
                task_id: task_two,
                deadline: Instant::from_ticks(6),
            },
        ),
    ];
    for (policy, input, witness, expected) in cases {
        let [first, second] = input;
        let expected_proof = match witness {
            Some(witness) => Outcome::Unschedulable(witness),
            None => Outcome::Schedulable,
        };
        for order in [input, [second, first]] {
            let tasks: std::vec::Vec<_> = order
                .into_iter()
                .map(|(id, execution, period, deadline)| {
                    let deadline = RelativeDeadline::new(Duration::from_ticks(deadline))
                        .map_err(|_| "deadline")?;
                    TaskParameters::new(
                        TaskId::from_raw(id),
                        Duration::from_ticks(execution),
                        Duration::from_ticks(period),
                        deadline,
                    )
                    .map_err(|_| "task")
                })
                .collect::<core::result::Result<_, _>>()?;
            let tasks = TaskSet::new(&tasks, Limit::new(2).map_err(|_| "tasks")?)
                .map_err(|_| "task set")?;
            let limit = Limit::new(256).map_err(|_| "budget")?;
            assert_eq!(
                analyze(&tasks, policy, &mut Budget::new(limit)).as_ref(),
                Ok(&expected_proof)
            );
            let limit = Limit::new(256).map_err(|_| "budget")?;
            let mut active = [const { None }; 2];
            let mut timeline = [None; 80];
            let result = run_simulation(
                &tasks,
                policy,
                horizon,
                Budget::new(limit),
                &mut active,
                &mut timeline,
            )
            .map_err(|_| "simulation")?;
            assert_eq!(result, expected);
        }
    }
    Ok(())
}
