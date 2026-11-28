// sovereign-rust/v1 {"id":"domain.analysis.outcome","purpose":"Represent typed schedulability outcomes without collapsing witness or reason semantics."}

//! Typed schedulability outcomes.

/// The semantically distinct result of an applicable bounded analysis attempt.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum AnalysisOutcome<W, U, I> {
    /// The complete applicable proof established schedulability.
    Schedulable,
    /// A concrete violated condition established unschedulability.
    Unschedulable(W),
    /// Valid input lies outside the selected theorem's supported model.
    UnsupportedModel(U),
    /// The model is supported but a finite proof/resource bound was exhausted.
    Inconclusive(I),
}

const _: [AnalysisOutcome<(), (), ()>; 4] = [
    AnalysisOutcome::Schedulable,
    AnalysisOutcome::Unschedulable(()),
    AnalysisOutcome::UnsupportedModel(()),
    AnalysisOutcome::Inconclusive(()),
];

#[cfg(test)]
mod tests {
    use super::AnalysisOutcome;

    #[derive(Debug, Eq, PartialEq)]
    struct Witness(u32);

    #[derive(Debug, Eq, PartialEq)]
    enum UnsupportedReason {
        OutsideModel,
    }

    #[derive(Debug, Eq, PartialEq)]
    enum InconclusiveReason {
        BudgetExhausted,
    }

    #[test]
    fn t_d11_outcome_001_variants_preserve_typed_payload_semantics() {
        let schedulable: AnalysisOutcome<Witness, UnsupportedReason, InconclusiveReason> =
            AnalysisOutcome::Schedulable;
        let unschedulable: AnalysisOutcome<Witness, UnsupportedReason, InconclusiveReason> =
            AnalysisOutcome::Unschedulable(Witness(7));
        let unsupported: AnalysisOutcome<Witness, UnsupportedReason, InconclusiveReason> =
            AnalysisOutcome::UnsupportedModel(UnsupportedReason::OutsideModel);
        let inconclusive: AnalysisOutcome<Witness, UnsupportedReason, InconclusiveReason> =
            AnalysisOutcome::Inconclusive(InconclusiveReason::BudgetExhausted);

        assert!(matches!(schedulable, AnalysisOutcome::Schedulable));
        assert_eq!(unschedulable, AnalysisOutcome::Unschedulable(Witness(7)));
        assert_eq!(
            unsupported,
            AnalysisOutcome::UnsupportedModel(UnsupportedReason::OutsideModel)
        );
        assert_eq!(
            inconclusive,
            AnalysisOutcome::Inconclusive(InconclusiveReason::BudgetExhausted)
        );
    }
}
