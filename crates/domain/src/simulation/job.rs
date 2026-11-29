// sovereign-rust/v1 {"id":"domain.simulation.job","purpose":"Own released-job execution and deadline transition semantics."}

use crate::{Duration, Instant, TaskId, TaskParameters, TimeArithmeticError};

/// Failure returned when an execution transition would violate remaining work.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum JobExecutionError {
    /// The requested execution exceeds the job's exact remaining execution.
    ExceedsRemaining {
        /// Requested abstract execution duration.
        requested: Duration,
        /// Remaining abstract execution duration before the rejected transition.
        remaining: Duration,
    },
}

/// Fully prevalidated job state used only inside one simulation transaction.
///
/// This value is nonauthoritative preparation state. Converting it into a
/// committed Job is assignment-only and cannot perform arithmetic.
pub(in crate::simulation) struct PreparedJob {
    task_id: TaskId,
    release: Instant,
    absolute_deadline: Instant,
    remaining_execution: Duration,
}

impl PreparedJob {
    /// Returns the stable task identity represented by this prepared job.
    pub(in crate::simulation) const fn task_id(&self) -> TaskId {
        self.task_id
    }

    /// Returns the prevalidated absolute deadline.
    pub(in crate::simulation) const fn absolute_deadline(&self) -> Instant {
        self.absolute_deadline
    }

    /// Returns whether the prepared job has completed all execution.
    pub(in crate::simulation) fn is_complete(&self) -> bool {
        self.remaining_execution == Duration::ZERO
    }
}

/// One released periodic-task job with exact bounded execution state.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Job {
    task_id: TaskId,
    release: Instant,
    absolute_deadline: Instant,
    remaining_execution: Duration,
}

impl Job {
    /// Prepares one released job from validated task parameters.
    ///
    /// Deadline arithmetic is completed here so later transaction commit is
    /// assignment-only.
    pub(in crate::simulation) fn prepare_release(
        task: &TaskParameters,
        release: Instant,
    ) -> Result<PreparedJob, TimeArithmeticError> {
        let absolute_deadline = release.checked_add(task.deadline().duration())?;
        Ok(PreparedJob {
            task_id: task.id(),
            release,
            absolute_deadline,
            remaining_execution: task.execution(),
        })
    }

    /// Creates one released job from validated task parameters and an explicit release instant.
    pub(in crate::simulation) fn from_task_release(
        task: &TaskParameters,
        release: Instant,
    ) -> Result<Self, TimeArithmeticError> {
        Self::prepare_release(task, release).map(Self::from_prepared)
    }

    /// Produces an unchanged prepared copy for transaction planning.
    pub(in crate::simulation) const fn prepare_unchanged(&self) -> PreparedJob {
        PreparedJob {
            task_id: self.task_id,
            release: self.release,
            absolute_deadline: self.absolute_deadline,
            remaining_execution: self.remaining_execution,
        }
    }

    /// Preflights an exact execution decrement without mutating this job.
    pub(in crate::simulation) fn prepare_execution(
        &self,
        requested: Duration,
    ) -> Result<PreparedJob, JobExecutionError> {
        let remaining = self.remaining_execution;
        if requested.ticks() > remaining.ticks() {
            return Err(JobExecutionError::ExceedsRemaining {
                requested,
                remaining,
            });
        }

        let remaining_execution = match remaining.checked_sub(requested) {
            Ok(updated) => updated,
            Err(_) => {
                return Err(JobExecutionError::ExceedsRemaining {
                    requested,
                    remaining,
                });
            }
        };

        Ok(PreparedJob {
            task_id: self.task_id,
            release: self.release,
            absolute_deadline: self.absolute_deadline,
            remaining_execution,
        })
    }

    /// Converts one fully prevalidated transaction value into committed job state.
    pub(in crate::simulation) const fn from_prepared(prepared: PreparedJob) -> Self {
        Self {
            task_id: prepared.task_id,
            release: prepared.release,
            absolute_deadline: prepared.absolute_deadline,
            remaining_execution: prepared.remaining_execution,
        }
    }

    /// Returns the stable task identity owning this job.
    pub(crate) fn task_id(&self) -> TaskId {
        self.task_id
    }

    /// Returns this job's exact release instant.
    pub(crate) fn release(&self) -> Instant {
        self.release
    }

    /// Returns this job's exact absolute deadline.
    pub(crate) fn absolute_deadline(&self) -> Instant {
        self.absolute_deadline
    }

    /// Returns the exact remaining execution demand.
    pub(crate) fn remaining_execution(&self) -> Duration {
        self.remaining_execution
    }

    /// Returns whether all modeled execution demand has completed.
    pub(crate) fn is_complete(&self) -> bool {
        self.remaining_execution == Duration::ZERO
    }

    /// Returns whether the supplied instant is exactly this job's due-deadline instant.
    pub(crate) fn is_due_at(&self, instant: Instant) -> bool {
        self.absolute_deadline == instant
    }

    /// Commits an exact execution decrement when it does not exceed remaining work.
    pub(in crate::simulation) fn execute(
        &mut self,
        requested: Duration,
    ) -> Result<(), JobExecutionError> {
        let prepared = self.prepare_execution(requested)?;
        *self = Self::from_prepared(prepared);
        Ok(())
    }
}

const _: fn(&TaskParameters, Instant) -> Result<Job, TimeArithmeticError> = Job::from_task_release;
const _: fn(&Job) -> TaskId = Job::task_id;
const _: fn(&Job) -> Instant = Job::release;
const _: fn(&Job) -> Instant = Job::absolute_deadline;
const _: fn(&Job) -> Duration = Job::remaining_execution;
const _: fn(&Job) -> bool = Job::is_complete;
const _: fn(&Job, Instant) -> bool = Job::is_due_at;
const _: fn(&mut Job, Duration) -> Result<(), JobExecutionError> = Job::execute;

#[cfg(test)]
mod tests {
    use super::{Job, JobExecutionError};
    use crate::{Duration, Instant, RelativeDeadline, TaskId, TaskParameters, TimeArithmeticError};

    #[derive(Debug)]
    enum FixtureError {
        Deadline,
        Task,
    }

    fn fixture_task(
        id: u32,
        execution: u64,
        period: u64,
        deadline: u64,
    ) -> Result<TaskParameters, FixtureError> {
        let relative_deadline = RelativeDeadline::new(Duration::from_ticks(deadline))
            .map_err(|_| FixtureError::Deadline)?;
        TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(execution),
            Duration::from_ticks(period),
            relative_deadline,
        )
        .map_err(|_| FixtureError::Task)
    }

    #[test]
    fn t_d14_job_001_release_preserves_identity_and_exact_absolute_deadline()
    -> Result<(), FixtureError> {
        let task = fixture_task(7, 3, 10, 6)?;
        let result = Job::from_task_release(&task, Instant::from_ticks(11));
        assert!(result.is_ok());
        if let Ok(job) = result {
            assert_eq!(job.task_id(), TaskId::from_raw(7));
            assert_eq!(job.release(), Instant::from_ticks(11));
            assert_eq!(job.absolute_deadline(), Instant::from_ticks(17));
            assert_eq!(job.remaining_execution(), Duration::from_ticks(3));
            assert!(!job.is_complete());
        }
        Ok(())
    }

    #[test]
    fn t_d14_job_002_execution_conserves_remaining_work() -> Result<(), FixtureError> {
        let task = fixture_task(3, 5, 12, 8)?;
        let result = Job::from_task_release(&task, Instant::from_ticks(2));
        assert!(result.is_ok());
        if let Ok(mut job) = result {
            assert_eq!(job.execute(Duration::from_ticks(2)), Ok(()));
            assert_eq!(job.remaining_execution(), Duration::from_ticks(3));
            assert!(!job.is_complete());
            assert_eq!(job.execute(Duration::from_ticks(3)), Ok(()));
            assert_eq!(job.remaining_execution(), Duration::ZERO);
            assert!(job.is_complete());
            assert!(job.is_due_at(Instant::from_ticks(10)));
        }
        Ok(())
    }

    #[test]
    fn t_d14_job_003_overexecution_is_typed_and_atomic() -> Result<(), FixtureError> {
        let task = fixture_task(5, 3, 9, 5)?;
        let result = Job::from_task_release(&task, Instant::ZERO);
        assert!(result.is_ok());
        if let Ok(mut job) = result {
            let before = job.remaining_execution();
            let execution = job.execute(Duration::from_ticks(4));
            assert_eq!(
                execution,
                Err(JobExecutionError::ExceedsRemaining {
                    requested: Duration::from_ticks(4),
                    remaining: Duration::from_ticks(3),
                })
            );
            assert_eq!(job.remaining_execution(), before);
        }
        Ok(())
    }

    #[test]
    fn t_d14_job_004_absolute_deadline_overflow_is_typed_failure() -> Result<(), FixtureError> {
        let task = fixture_task(1, 1, 2, 2)?;
        let result = Job::from_task_release(&task, Instant::from_ticks(u64::MAX));
        assert!(matches!(result, Err(TimeArithmeticError::AdditionOverflow)));
        Ok(())
    }
}
