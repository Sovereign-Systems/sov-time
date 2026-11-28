// sovereign-rust/v1 {"id":"domain.analysis.utilization","purpose":"Own canonical exact rational utilization values and bounded task-set accumulation."}

//! Exact bounded rational utilization.
//!
//! D11 accumulates the whole validated task set through a fixed 2112-bit
//! private integer so success or failure cannot depend on task storage order.
//! Only the fully reduced canonical result is converted to the declared
//! u128/u128 value representation.

use crate::TaskSet;

const WIDE_LIMBS: usize = 33;

/// Failure returned when the final exact utilization cannot be represented.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum UtilizationError {
    /// Checked fixed-width arithmetic or final canonical representation failed.
    ArithmeticOverflow,
}

/// A canonical exact nonnegative rational utilization value.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct ExactUtilization {
    numerator: u128,
    denominator: u128,
}

impl ExactUtilization {
    /// Computes exact utilization for a validated bounded task set.
    pub(crate) fn from_task_set(tasks: &TaskSet<'_>) -> Result<Self, UtilizationError> {
        let denominator = common_denominator(tasks)?;
        let mut numerator = exact_numerator(tasks, &denominator)?;
        let mut denominator = denominator;
        reduce_canonical(tasks, &mut numerator, &mut denominator)?;

        let numerator = numerator.try_to_u128()?;
        let denominator = denominator.try_to_u128()?;
        if denominator == 0 {
            return Err(UtilizationError::ArithmeticOverflow);
        }

        Ok(Self {
            numerator,
            denominator,
        })
    }

    /// Returns the canonical exact numerator.
    pub(crate) const fn numerator(&self) -> u128 {
        self.numerator
    }

    /// Returns the canonical positive denominator.
    pub(crate) const fn denominator(&self) -> u128 {
        self.denominator
    }

    /// Compares this exact utilization with one unit of processor capacity.
    pub(crate) const fn cmp_one(&self) -> core::cmp::Ordering {
        if self.numerator < self.denominator {
            core::cmp::Ordering::Less
        } else if self.numerator == self.denominator {
            core::cmp::Ordering::Equal
        } else {
            core::cmp::Ordering::Greater
        }
    }
}

/// Private fixed-width arithmetic state for exact whole-set accumulation.
struct Wide2112 {
    limbs: [u64; WIDE_LIMBS],
}

impl Wide2112 {
    fn zero() -> Self {
        Self {
            limbs: [0; WIDE_LIMBS],
        }
    }

    fn from_u64(value: u64) -> Self {
        let mut result = Self::zero();
        if let Some(first) = result.limbs.first_mut() {
            *first = value;
        }
        result
    }

    fn mod_u64(&self, divisor: u64) -> Result<u64, UtilizationError> {
        if divisor == 0 {
            return Err(UtilizationError::ArithmeticOverflow);
        }

        let divisor_wide = u128::from(divisor);
        let mut remainder = 0_u64;
        for limb in self.limbs.iter().rev() {
            let shifted = u128::from(remainder)
                .checked_shl(64)
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let combined = shifted
                .checked_add(u128::from(*limb))
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let next = combined
                .checked_rem(divisor_wide)
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            remainder = u64::try_from(next).map_err(|_| UtilizationError::ArithmeticOverflow)?;
        }
        Ok(remainder)
    }

    fn mul_u64_in_place(&mut self, factor: u64) -> Result<(), UtilizationError> {
        let mut carry = 0_u128;
        for limb in &mut self.limbs {
            let product = u128::from(*limb)
                .checked_mul(u128::from(factor))
                .and_then(|value| value.checked_add(carry))
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let low = product & u128::from(u64::MAX);
            *limb = u64::try_from(low).map_err(|_| UtilizationError::ArithmeticOverflow)?;
            carry = product
                .checked_shr(64)
                .ok_or(UtilizationError::ArithmeticOverflow)?;
        }

        if carry == 0 {
            Ok(())
        } else {
            Err(UtilizationError::ArithmeticOverflow)
        }
    }

    fn add_assign_wide(&mut self, other: &Self) -> Result<(), UtilizationError> {
        let mut carry = 0_u128;
        for (left, right) in self.limbs.iter_mut().zip(other.limbs.iter()) {
            let sum = u128::from(*left)
                .checked_add(u128::from(*right))
                .and_then(|value| value.checked_add(carry))
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let low = sum & u128::from(u64::MAX);
            *left = u64::try_from(low).map_err(|_| UtilizationError::ArithmeticOverflow)?;
            carry = sum
                .checked_shr(64)
                .ok_or(UtilizationError::ArithmeticOverflow)?;
        }

        if carry == 0 {
            Ok(())
        } else {
            Err(UtilizationError::ArithmeticOverflow)
        }
    }

    fn div_u64_exact_into(&self, divisor: u64, output: &mut Self) -> Result<(), UtilizationError> {
        if divisor == 0 {
            return Err(UtilizationError::ArithmeticOverflow);
        }

        let divisor_wide = u128::from(divisor);
        let mut remainder = 0_u64;
        for (source, destination) in self.limbs.iter().rev().zip(output.limbs.iter_mut().rev()) {
            let shifted = u128::from(remainder)
                .checked_shl(64)
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let combined = shifted
                .checked_add(u128::from(*source))
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let quotient = combined
                .checked_div(divisor_wide)
                .ok_or(UtilizationError::ArithmeticOverflow)?;
            let next_remainder = combined
                .checked_rem(divisor_wide)
                .ok_or(UtilizationError::ArithmeticOverflow)?;

            *destination =
                u64::try_from(quotient).map_err(|_| UtilizationError::ArithmeticOverflow)?;
            remainder =
                u64::try_from(next_remainder).map_err(|_| UtilizationError::ArithmeticOverflow)?;
        }

        if remainder == 0 {
            Ok(())
        } else {
            Err(UtilizationError::ArithmeticOverflow)
        }
    }

    fn div_u64_exact_in_place(&mut self, divisor: u64) -> Result<(), UtilizationError> {
        let mut quotient = Self::zero();
        self.div_u64_exact_into(divisor, &mut quotient)?;
        *self = quotient;
        Ok(())
    }

    fn try_to_u128(&self) -> Result<u128, UtilizationError> {
        let mut limbs = self.limbs.iter();
        let low = limbs
            .next()
            .copied()
            .ok_or(UtilizationError::ArithmeticOverflow)?;
        let high = limbs
            .next()
            .copied()
            .ok_or(UtilizationError::ArithmeticOverflow)?;
        if limbs.any(|limb| *limb != 0) {
            return Err(UtilizationError::ArithmeticOverflow);
        }

        let high = u128::from(high)
            .checked_shl(64)
            .ok_or(UtilizationError::ArithmeticOverflow)?;
        high.checked_add(u128::from(low))
            .ok_or(UtilizationError::ArithmeticOverflow)
    }
}

fn common_denominator(tasks: &TaskSet<'_>) -> Result<Wide2112, UtilizationError> {
    let mut denominator = Wide2112::from_u64(1);

    for task in tasks.tasks() {
        let period = task.period().ticks();
        let remainder = denominator.mod_u64(period)?;
        let divisor = gcd_u64(remainder, period)?;
        let factor = period
            .checked_div(divisor)
            .ok_or(UtilizationError::ArithmeticOverflow)?;
        denominator.mul_u64_in_place(factor)?;
    }

    Ok(denominator)
}

fn exact_numerator(
    tasks: &TaskSet<'_>,
    denominator: &Wide2112,
) -> Result<Wide2112, UtilizationError> {
    let mut numerator = Wide2112::zero();

    for task in tasks.tasks() {
        let mut term = Wide2112::zero();
        denominator.div_u64_exact_into(task.period().ticks(), &mut term)?;
        term.mul_u64_in_place(task.execution().ticks())?;
        numerator.add_assign_wide(&term)?;
    }

    Ok(numerator)
}

fn reduce_canonical(
    tasks: &TaskSet<'_>,
    numerator: &mut Wide2112,
    denominator: &mut Wide2112,
) -> Result<(), UtilizationError> {
    for task in tasks.tasks() {
        let period = task.period().ticks();
        let denominator_factor = gcd_u64(denominator.mod_u64(period)?, period)?;

        if denominator_factor > 1 {
            let common = gcd_u64(numerator.mod_u64(denominator_factor)?, denominator_factor)?;
            if common > 1 {
                numerator.div_u64_exact_in_place(common)?;
                denominator.div_u64_exact_in_place(common)?;
            }
        }
    }

    Ok(())
}

fn gcd_u64(mut left: u64, mut right: u64) -> Result<u64, UtilizationError> {
    while right != 0 {
        let remainder = left
            .checked_rem(right)
            .ok_or(UtilizationError::ArithmeticOverflow)?;
        left = right;
        right = remainder;
    }

    if left == 0 {
        Err(UtilizationError::ArithmeticOverflow)
    } else {
        Ok(left)
    }
}

const _: for<'a, 'b> fn(&'a TaskSet<'b>) -> Result<ExactUtilization, UtilizationError> =
    ExactUtilization::from_task_set;
const _: fn(&ExactUtilization) -> u128 = ExactUtilization::numerator;
const _: fn(&ExactUtilization) -> u128 = ExactUtilization::denominator;
const _: fn(&ExactUtilization) -> core::cmp::Ordering = ExactUtilization::cmp_one;

#[cfg(test)]
mod tests {
    use super::{ExactUtilization, UtilizationError, Wide2112};
    use crate::{Duration, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};

    #[derive(Debug)]
    enum FixtureError {
        Deadline,
        Limit,
        Task,
        TaskSet,
        Utilization,
    }

    fn task(id: u32, execution: u64, period: u64) -> Result<TaskParameters, FixtureError> {
        let deadline = RelativeDeadline::new(Duration::from_ticks(period))
            .map_err(|_| FixtureError::Deadline)?;
        TaskParameters::new(
            TaskId::from_raw(id),
            Duration::from_ticks(execution),
            Duration::from_ticks(period),
            deadline,
        )
        .map_err(|_| FixtureError::Task)
    }

    fn task_set(tasks: &[TaskParameters]) -> Result<TaskSet<'_>, FixtureError> {
        let limit = Limit::new(32).map_err(|_| FixtureError::Limit)?;
        TaskSet::new(tasks, limit).map_err(|_| FixtureError::TaskSet)
    }

    fn utilization(tasks: &[TaskParameters]) -> Result<ExactUtilization, FixtureError> {
        let set = task_set(tasks)?;
        ExactUtilization::from_task_set(&set).map_err(|_| FixtureError::Utilization)
    }

    fn wide_counterexample_task(which: u8) -> Result<TaskParameters, FixtureError> {
        match which {
            1 => task(1, 1, 9_223_372_036_854_775_783),
            2 => task(2, 1, 9_223_372_036_854_775_643),
            3 => task(3, 4_611_686_018_427_387_774, 9_223_372_036_854_775_549),
            4 => task(4, 4_611_686_018_427_387_775, 9_223_372_036_854_775_549),
            _ => Err(FixtureError::Task),
        }
    }

    fn wide_counterexample_order(
        first: u8,
        second: u8,
        third: u8,
        fourth: u8,
    ) -> Result<ExactUtilization, FixtureError> {
        let tasks = [
            wide_counterexample_task(first)?,
            wide_counterexample_task(second)?,
            wide_counterexample_task(third)?,
            wide_counterexample_task(fourth)?,
        ];
        utilization(&tasks)
    }

    fn assert_wide_counterexample(
        first: u8,
        second: u8,
        third: u8,
        fourth: u8,
    ) -> Result<(), FixtureError> {
        let result = wide_counterexample_order(first, second, third, fourth)?;
        assert_eq!(
            result.numerator(),
            85_070_591_730_234_614_131_849_708_929_244_204_895
        );
        assert_eq!(
            result.denominator(),
            85_070_591_730_234_614_113_402_964_855_534_653_469
        );
        Ok(())
    }

    fn paired_task(id: u32, period: u64, complement: bool) -> Result<TaskParameters, FixtureError> {
        let execution = if complement {
            period.checked_sub(1).ok_or(FixtureError::Task)?
        } else {
            1
        };
        task(id, execution, period)
    }

    #[test]
    fn t_d11_u_001_empty_task_set_is_zero_over_one() -> Result<(), FixtureError> {
        let tasks: [TaskParameters; 0] = [];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 0);
        assert_eq!(result.denominator(), 1);
        Ok(())
    }

    #[test]
    fn t_d11_u_002_single_task_reduces_to_canonical_ratio() -> Result<(), FixtureError> {
        let tasks = [task(1, 2, 4)?];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 1);
        assert_eq!(result.denominator(), 2);
        Ok(())
    }

    #[test]
    fn t_d11_u_003_two_task_sum_reduces_canonically() -> Result<(), FixtureError> {
        let tasks = [task(1, 1, 6)?, task(2, 1, 3)?];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 1);
        assert_eq!(result.denominator(), 2);
        Ok(())
    }

    #[test]
    fn t_d11_u_004_equality_boundary_half_plus_half_is_one_over_one() -> Result<(), FixtureError> {
        let tasks = [task(1, 1, 2)?, task(2, 1, 2)?];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 1);
        assert_eq!(result.denominator(), 1);
        Ok(())
    }

    #[test]
    fn t_d11_u_005_implicit_overload_vector_is_seven_over_six() -> Result<(), FixtureError> {
        let tasks = [task(1, 1, 2)?, task(2, 2, 3)?];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 7);
        assert_eq!(result.denominator(), 6);
        Ok(())
    }

    #[test]
    fn t_d11_u_006_constrained_reference_is_twenty_four_over_thirty_five()
    -> Result<(), FixtureError> {
        let tasks = [task(1, 2, 5)?, task(2, 2, 7)?];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 24);
        assert_eq!(result.denominator(), 35);
        Ok(())
    }

    #[test]
    fn t_d11_u_007_small_reference_is_nine_over_twenty() -> Result<(), FixtureError> {
        let tasks = [task(1, 1, 4)?, task(2, 1, 5)?];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 9);
        assert_eq!(result.denominator(), 20);
        Ok(())
    }

    #[test]
    fn t_d11_u_008_taskset_permutation_invariance() -> Result<(), FixtureError> {
        let first = [task(1, 1, 4)?, task(2, 1, 5)?, task(3, 1, 2)?];
        let second = [task(3, 1, 2)?, task(1, 1, 4)?, task(2, 1, 5)?];
        let a = utilization(&first)?;
        let b = utilization(&second)?;
        assert_eq!(a, b);
        assert_eq!(a.numerator(), 19);
        assert_eq!(a.denominator(), 20);
        Ok(())
    }

    #[test]
    fn t_d11_u_009_repeatability() -> Result<(), FixtureError> {
        let tasks = [task(1, 2, 5)?, task(2, 2, 7)?];
        let first = utilization(&tasks)?;
        let second = utilization(&tasks)?;
        let third = utilization(&tasks)?;
        assert_eq!(first, second);
        assert_eq!(second, third);
        Ok(())
    }

    #[test]
    fn t_d11_u_010_final_representation_overflow_is_typed() -> Result<(), FixtureError> {
        let tasks = [
            task(1, 1, 18_446_744_073_709_551_615)?,
            task(2, 1, 18_446_744_073_709_551_613)?,
            task(3, 1, 18_446_744_073_709_551_611)?,
        ];
        let set = task_set(&tasks)?;
        assert_eq!(
            ExactUtilization::from_task_set(&set),
            Err(UtilizationError::ArithmeticOverflow)
        );
        Ok(())
    }

    #[test]
    fn t_d11_u_011_cmp_one_preserves_less_equal_greater() -> Result<(), FixtureError> {
        use core::cmp::Ordering;

        let below = [task(1, 1, 4)?, task(2, 1, 5)?];
        let equal = [task(1, 1, 2)?, task(2, 1, 2)?];
        let above = [task(1, 1, 2)?, task(2, 2, 3)?];

        assert_eq!(utilization(&below)?.cmp_one(), Ordering::Less);
        assert_eq!(utilization(&equal)?.cmp_one(), Ordering::Equal);
        assert_eq!(utilization(&above)?.cmp_one(), Ordering::Greater);
        Ok(())
    }

    #[test]
    fn t_d11_u_012_cmp_one_is_permutation_and_repeatability_invariant() -> Result<(), FixtureError>
    {
        use core::cmp::Ordering;

        let first = [task(1, 1, 4)?, task(2, 1, 5)?, task(3, 1, 2)?];
        let reordered = [task(3, 1, 2)?, task(1, 1, 4)?, task(2, 1, 5)?];

        let a = utilization(&first)?;
        let b = utilization(&reordered)?;
        assert_eq!(a.cmp_one(), Ordering::Less);
        assert_eq!(b.cmp_one(), a.cmp_one());
        assert_eq!(a.cmp_one(), a.cmp_one());
        Ok(())
    }

    #[test]
    fn t_d11_u_013_reducible_intermediate_overflow_preserves_final_exact_value()
    -> Result<(), FixtureError> {
        let tasks = [
            task(1, 1, 18_446_744_073_709_551_615)?,
            task(2, 1, 18_446_744_073_709_551_613)?,
            task(3, 5, 6)?,
        ];
        let result = utilization(&tasks)?;
        assert_eq!(
            result.numerator(),
            189_045_759_400_521_368_574_366_564_952_129_404_927
        );
        assert_eq!(
            result.denominator(),
            226_854_911_280_625_642_259_725_087_424_620_003_330
        );
        Ok(())
    }

    #[test]
    fn t_d11_u_014_wide_intermediate_result_is_permutation_invariant() -> Result<(), FixtureError> {
        let a = wide_counterexample_order(1, 2, 3, 4)?;
        let b = wide_counterexample_order(3, 4, 1, 2)?;
        assert_eq!(a, b);
        assert_eq!(
            a.numerator(),
            85_070_591_730_234_614_131_849_708_929_244_204_895
        );
        assert_eq!(
            a.denominator(),
            85_070_591_730_234_614_113_402_964_855_534_653_469
        );
        Ok(())
    }

    #[test]
    fn t_d11_u_015_all_four_task_permutations_preserve_exact_result() -> Result<(), FixtureError> {
        assert_wide_counterexample(1, 2, 3, 4)?;
        assert_wide_counterexample(1, 2, 4, 3)?;
        assert_wide_counterexample(1, 3, 2, 4)?;
        assert_wide_counterexample(1, 3, 4, 2)?;
        assert_wide_counterexample(1, 4, 2, 3)?;
        assert_wide_counterexample(1, 4, 3, 2)?;
        assert_wide_counterexample(2, 1, 3, 4)?;
        assert_wide_counterexample(2, 1, 4, 3)?;
        assert_wide_counterexample(2, 3, 1, 4)?;
        assert_wide_counterexample(2, 3, 4, 1)?;
        assert_wide_counterexample(2, 4, 1, 3)?;
        assert_wide_counterexample(2, 4, 3, 1)?;
        assert_wide_counterexample(3, 1, 2, 4)?;
        assert_wide_counterexample(3, 1, 4, 2)?;
        assert_wide_counterexample(3, 2, 1, 4)?;
        assert_wide_counterexample(3, 2, 4, 1)?;
        assert_wide_counterexample(3, 4, 1, 2)?;
        assert_wide_counterexample(3, 4, 2, 1)?;
        assert_wide_counterexample(4, 1, 2, 3)?;
        assert_wide_counterexample(4, 1, 3, 2)?;
        assert_wide_counterexample(4, 2, 1, 3)?;
        assert_wide_counterexample(4, 2, 3, 1)?;
        assert_wide_counterexample(4, 3, 1, 2)?;
        assert_wide_counterexample(4, 3, 2, 1)?;
        Ok(())
    }

    #[test]
    fn t_d11_u_016_out_of_u128_final_value_is_permutation_invariant_typed_failure()
    -> Result<(), FixtureError> {
        let first = [
            task(1, 1, 18_446_744_073_709_551_615)?,
            task(2, 1, 18_446_744_073_709_551_613)?,
            task(3, 1, 18_446_744_073_709_551_611)?,
        ];
        let second = [
            task(3, 1, 18_446_744_073_709_551_611)?,
            task(1, 1, 18_446_744_073_709_551_615)?,
            task(2, 1, 18_446_744_073_709_551_613)?,
        ];
        let first_set = task_set(&first)?;
        let second_set = task_set(&second)?;
        assert_eq!(
            ExactUtilization::from_task_set(&first_set),
            Err(UtilizationError::ArithmeticOverflow)
        );
        assert_eq!(
            ExactUtilization::from_task_set(&second_set),
            Err(UtilizationError::ArithmeticOverflow)
        );
        Ok(())
    }

    #[test]
    fn t_d11_u_017_thirty_two_task_wide_common_denominator_reduces_to_sixteen()
    -> Result<(), FixtureError> {
        let p1 = 18_446_744_073_709_551_615;
        let p2 = 18_446_744_073_709_551_613;
        let p3 = 18_446_744_073_709_551_611;
        let p4 = 18_446_744_073_709_551_607;
        let p5 = 18_446_744_073_709_551_603;
        let p6 = 18_446_744_073_709_551_599;
        let p7 = 18_446_744_073_709_551_597;
        let p8 = 18_446_744_073_709_551_593;
        let p9 = 18_446_744_073_709_551_591;
        let p10 = 18_446_744_073_709_551_587;
        let p11 = 18_446_744_073_709_551_583;
        let p12 = 18_446_744_073_709_551_579;
        let p13 = 18_446_744_073_709_551_577;
        let p14 = 18_446_744_073_709_551_571;
        let p15 = 18_446_744_073_709_551_569;
        let p16 = 18_446_744_073_709_551_563;
        let tasks = [
            paired_task(1, p1, false)?,
            paired_task(2, p1, true)?,
            paired_task(3, p2, false)?,
            paired_task(4, p2, true)?,
            paired_task(5, p3, false)?,
            paired_task(6, p3, true)?,
            paired_task(7, p4, false)?,
            paired_task(8, p4, true)?,
            paired_task(9, p5, false)?,
            paired_task(10, p5, true)?,
            paired_task(11, p6, false)?,
            paired_task(12, p6, true)?,
            paired_task(13, p7, false)?,
            paired_task(14, p7, true)?,
            paired_task(15, p8, false)?,
            paired_task(16, p8, true)?,
            paired_task(17, p9, false)?,
            paired_task(18, p9, true)?,
            paired_task(19, p10, false)?,
            paired_task(20, p10, true)?,
            paired_task(21, p11, false)?,
            paired_task(22, p11, true)?,
            paired_task(23, p12, false)?,
            paired_task(24, p12, true)?,
            paired_task(25, p13, false)?,
            paired_task(26, p13, true)?,
            paired_task(27, p14, false)?,
            paired_task(28, p14, true)?,
            paired_task(29, p15, false)?,
            paired_task(30, p15, true)?,
            paired_task(31, p16, false)?,
            paired_task(32, p16, true)?,
        ];
        let result = utilization(&tasks)?;
        assert_eq!(result.numerator(), 16);
        assert_eq!(result.denominator(), 1);
        Ok(())
    }

    #[test]
    fn t_d11_u_018_equal_periods_reduce_and_remain_order_invariant() -> Result<(), FixtureError> {
        let first = [task(1, 1, 6)?, task(2, 2, 6)?, task(3, 3, 6)?];
        let second = [task(3, 3, 6)?, task(1, 1, 6)?, task(2, 2, 6)?];
        let a = utilization(&first)?;
        let b = utilization(&second)?;
        assert_eq!(a, b);
        assert_eq!(a.numerator(), 1);
        assert_eq!(a.denominator(), 1);
        Ok(())
    }

    #[test]
    fn t_d11_wide_001_max_u64_multiply_and_exact_divide_round_trip() -> Result<(), FixtureError> {
        let mut value = Wide2112::from_u64(u64::MAX);
        assert_eq!(value.mul_u64_in_place(u64::MAX), Ok(()));
        assert_eq!(
            value.try_to_u128(),
            Ok(340_282_366_920_938_463_426_481_119_284_349_108_225)
        );
        assert_eq!(value.div_u64_exact_in_place(u64::MAX), Ok(()));
        assert_eq!(value.try_to_u128(), Ok(u128::from(u64::MAX)));
        Ok(())
    }

    #[test]
    fn t_d11_wide_002_addition_carries_across_base_2_64_limb() -> Result<(), FixtureError> {
        let mut value = Wide2112::from_u64(u64::MAX);
        let one = Wide2112::from_u64(1);
        assert_eq!(value.add_assign_wide(&one), Ok(()));
        assert_eq!(value.try_to_u128(), Ok(18_446_744_073_709_551_616));
        Ok(())
    }

    #[test]
    fn t_d11_wide_003_non_exact_division_is_typed_failure() -> Result<(), FixtureError> {
        let mut value = Wide2112::from_u64(5);
        assert_eq!(
            value.div_u64_exact_in_place(2),
            Err(UtilizationError::ArithmeticOverflow)
        );
        Ok(())
    }

    const _: for<'a, 'b> fn(&'a TaskSet<'b>) -> Result<ExactUtilization, UtilizationError> =
        ExactUtilization::from_task_set;
}
