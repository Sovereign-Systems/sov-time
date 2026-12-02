// sovereign-rust/v1 {"id":"domain.analysis.proof","purpose":"Evaluate exact bounded RM, DM, and EDF schedulability proofs."}

use core::{cmp::Ordering, convert::Infallible, iter};

use super::outcome::AnalysisOutcome;
use super::utilization::ExactUtilization;
use crate::scheduler::{SchedulingPolicy, compare_deadline_monotonic, compare_rate_monotonic};
use crate::{Budget, TaskId, TaskParameters, TaskSet};

/// Exact evidence that a supported task set is unschedulable.
#[derive(Debug, Eq, PartialEq)]
pub enum Witness {
    /// A fixed-priority response iterate exceeds the relative deadline.
    Response {
        /// Identity of the task whose response violates its deadline.
        task: TaskId,
        /// First response iterate exceeding the deadline, in ticks.
        response: u64,
        /// Relative deadline in ticks.
        deadline: u64,
    },
    /// Exact processor utilization exceeds one.
    Utilization {
        /// Reduced utilization numerator.
        numerator: u128,
        /// Reduced positive utilization denominator.
        denominator: u128,
    },
    /// Processor demand exceeds the capacity of a deadline interval.
    Demand {
        /// Interval length and available capacity, in ticks.
        interval: u64,
        /// Exact demand of all jobs due in the interval, in ticks.
        demand: u64,
    },
}

/// Reason the analysis did not reach a verdict.
#[derive(Debug, Eq, PartialEq)]
pub enum Inconclusive {
    /// The proof exhausted its work budget.
    BudgetExhausted,
}

/// An analysis could not run to a typed verdict.
#[derive(Debug, Eq, PartialEq)]
pub enum Error {
    /// Exact checked arithmetic or representation failed.
    Arithmetic,
    /// The supplied budget exceeds 1,048,576 remaining units.
    BudgetLimitExceeded,
}

/// Verdict for a task set validated against the supported constrained-deadline model.
pub type Outcome = AnalysisOutcome<Witness, Infallible, Inconclusive>;
/// Verdict or execution failure.
pub type Result = core::result::Result<Outcome, Error>;

#[derive(Debug)]
enum ProofFailure {
    Arithmetic,
    BudgetExhausted,
}

type Step<T> = core::result::Result<T, ProofFailure>;
type Comparator = fn(&TaskParameters, &TaskParameters) -> Ordering;

const MAX_ANALYSIS_WORK_UNITS: u32 = 1_048_576;

/// Analyzes a validated task set under the selected policy.
///
/// Proof attempts may consume the supplied budget. Exhaustion returns an
/// inconclusive verdict. The implicit-deadline EDF utilization check requires
/// no recurrence work units.
///
/// # Errors
///
/// Returns an error for unrepresentable arithmetic or when the remaining
/// work budget exceeds 1,048,576 units. An oversized budget is left intact.
pub fn analyze(tasks: &TaskSet<'_>, policy: SchedulingPolicy, budget: &mut Budget) -> Result {
    if budget.remaining() > MAX_ANALYSIS_WORK_UNITS {
        return Err(Error::BudgetLimitExceeded);
    }
    let result = match policy {
        SchedulingPolicy::RateMonotonic => fixed_priority(tasks.tasks(), budget, |left, right| {
            compare_rate_monotonic(left.period(), left.id(), right.period(), right.id())
        }),
        SchedulingPolicy::DeadlineMonotonic => {
            fixed_priority(tasks.tasks(), budget, |left, right| {
                compare_deadline_monotonic(left.deadline(), left.id(), right.deadline(), right.id())
            })
        }
        SchedulingPolicy::EarliestDeadlineFirst => edf(tasks, budget),
    };
    match result {
        Ok(Some(witness)) => Ok(Outcome::Unschedulable(witness)),
        Ok(None) => Ok(Outcome::Schedulable),
        Err(ProofFailure::BudgetExhausted) => {
            Ok(Outcome::Inconclusive(Inconclusive::BudgetExhausted))
        }
        Err(ProofFailure::Arithmetic) => Err(Error::Arithmetic),
    }
}

fn charge(budget: &mut Budget) -> Step<()> {
    budget
        .try_consume_one()
        .map_err(|_| ProofFailure::BudgetExhausted)
}

fn add(left: u64, right: u64) -> Step<u64> {
    left.checked_add(right).ok_or(ProofFailure::Arithmetic)
}

fn multiply(left: u64, right: u64) -> Step<u64> {
    left.checked_mul(right).ok_or(ProofFailure::Arithmetic)
}

fn workload(at: u64, task: &TaskParameters) -> Step<u64> {
    let period = task.period().ticks();
    let quotient = at.checked_div(period).ok_or(ProofFailure::Arithmetic)?;
    let remainder = at.checked_rem(period).ok_or(ProofFailure::Arithmetic)?;
    let releases = add(quotient, u64::from(remainder != 0))?;
    multiply(releases, task.execution().ticks())
}

// Each successor scan inspects at most the validated 32 tasks. No priority
// ranks or copies of task parameters are stored.
fn ordered(tasks: &[TaskParameters], compare: Comparator) -> impl Iterator<Item = &TaskParameters> {
    let mut previous = None;
    iter::from_fn(move || {
        let next = tasks
            .iter()
            .filter(|task| previous.is_none_or(|prior| compare(prior, task).is_lt()))
            .min_by(|left, right| compare(left, right))?;
        previous = Some(next);
        Some(next)
    })
}

fn fixed_priority(
    tasks: &[TaskParameters],
    budget: &mut Budget,
    compare: Comparator,
) -> Step<Option<Witness>> {
    for task in ordered(tasks, compare) {
        let execution = task.execution().ticks();
        let deadline = task.deadline().duration().ticks();
        let mut response = execution;
        loop {
            charge(budget)?;
            let mut next = execution;
            for higher in ordered(tasks, compare).take_while(|higher| compare(higher, task).is_lt())
            {
                charge(budget)?;
                next = add(next, workload(response, higher)?)?;
            }
            if next > deadline {
                return Ok(Some(Witness::Response {
                    task: task.id(),
                    response: next,
                    deadline,
                }));
            }
            if next == response {
                break;
            }
            response = next;
        }
    }
    Ok(None)
}

fn by_identity(left: &TaskParameters, right: &TaskParameters) -> Ordering {
    left.id().get().cmp(&right.id().get())
}

fn edf(tasks: &TaskSet<'_>, budget: &mut Budget) -> Step<Option<Witness>> {
    let utilization =
        ExactUtilization::from_task_set(tasks).map_err(|_| ProofFailure::Arithmetic)?;
    let tasks = tasks.tasks();
    if utilization.cmp_one().is_gt() {
        return Ok(Some(Witness::Utilization {
            numerator: utilization.numerator(),
            denominator: utilization.denominator(),
        }));
    }
    if tasks
        .iter()
        .all(|task| task.period() == task.deadline().duration())
    {
        return Ok(None);
    }

    let mut bound = 0;
    for task in ordered(tasks, by_identity) {
        charge(budget)?;
        bound = add(bound, task.execution().ticks())?;
    }
    loop {
        let mut next = 0;
        for task in ordered(tasks, by_identity) {
            charge(budget)?;
            next = add(next, workload(bound, task)?)?;
        }
        charge(budget)?;
        if next == bound {
            break;
        }
        bound = next;
    }

    let mut previous = 0;
    loop {
        let Some(interval) = next_deadline(tasks, previous, bound)? else {
            return Ok(None);
        };
        let mut demand = 0;
        for task in ordered(tasks, by_identity) {
            charge(budget)?;
            let deadline = task.deadline().duration().ticks();
            if let Some(elapsed) = interval.checked_sub(deadline) {
                let periods = elapsed
                    .checked_div(task.period().ticks())
                    .ok_or(ProofFailure::Arithmetic)?;
                demand = add(
                    demand,
                    multiply(add(periods, 1)?, task.execution().ticks())?,
                )?;
            }
        }
        charge(budget)?;
        if demand > interval {
            return Ok(Some(Witness::Demand { interval, demand }));
        }
        previous = interval;
    }
}

fn next_deadline(tasks: &[TaskParameters], previous: u64, bound: u64) -> Step<Option<u64>> {
    let mut next = None;
    for task in tasks {
        let first = task.deadline().duration().ticks();
        let period = task.period().ticks();
        let candidate = if let Some(elapsed) = previous.checked_sub(first) {
            let remainder = elapsed
                .checked_rem(period)
                .ok_or(ProofFailure::Arithmetic)?;
            let advance = period
                .checked_sub(remainder)
                .ok_or(ProofFailure::Arithmetic)?;
            // An unrepresentable future deadline is necessarily beyond bound.
            let Some(candidate) = previous.checked_add(advance) else {
                continue;
            };
            candidate
        } else {
            first
        };
        if candidate <= bound && next.is_none_or(|current| candidate < current) {
            next = Some(candidate);
        }
    }
    Ok(next)
}

#[cfg(test)]
mod tests;
