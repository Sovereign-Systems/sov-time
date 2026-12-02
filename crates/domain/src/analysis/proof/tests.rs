// sovereign-rust/v1 {"id":"domain.analysis.proof.tests","purpose":"Verify exact scheduling proof decisions, witnesses, and work bounds."}

extern crate std;

use super::{Error, Inconclusive, Outcome, Witness, analyze};
use crate::scheduler::SchedulingPolicy::{
    self, DeadlineMonotonic, EarliestDeadlineFirst, RateMonotonic,
};
use crate::{Budget, Duration, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};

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
