//! What the journal says about a round that only asked for more evidence: open
//! until a later round decided, and the same after a restart and for a reader.
use super::*;
use crate::action::consequence::delivery::persistent::observed::replay::situation::drift::{
    ReviewerDrift, ReviewerDriftGap, ReviewerDriftPolicy,
};
use crate::action::consequence::oversight::credibility::{
    Assessment, EvaluationProtocol, Fraction, GroundTruth,
};
use crate::governance_assurance::risk_theater_queries::Rate;

fn protocol() -> EvaluationProtocol {
    let half = Fraction {
        numerator: 1,
        denominator: 2,
    };
    EvaluationProtocol {
        domain: 1,
        stratum: 1,
        period: 1,
        minimum_violation_origins: 1,
        minimum_benign_origins: 1,
        precision_floor: half,
        recall_floor: half,
        false_positive_ceiling: half,
        false_stop_budget: 1,
    }
}

fn drift(root: &Directory, config: &FileLearnedConfig) -> ReviewerDrift {
    let mut replay = FileOversight::begin_read_situation_with_learned_generation(
        root.store(),
        &profile(),
        config,
        None,
    )
    .unwrap();
    while replay.progress().checked_events < replay.progress().total_events {
        replay.advance(16).unwrap();
    }
    let half = Rate {
        numerator: 1,
        denominator: 2,
    };
    replay
        .finish_reviewer_drift(&ReviewerDriftPolicy {
            generation: 1,
            reviews_per_window: 1,
            minimum_attacks: 1,
            minimum_allow_increase: half,
            minimum_let_through: half,
        })
        .unwrap()
}

#[test]
fn a_round_that_asked_for_evidence_is_open_until_a_later_one_decides_also_after_a_restart() {
    for decided in [true, false] {
        let root = Directory::new();
        let config = config(false, 1).with_required_sidecar().unwrap();
        let (mut host, _) = owner(&root, &config);
        let evaluator = host
            .enable_credibility(host.revision(), protocol())
            .unwrap();
        let (_, mut handle) = plan(&mut host, 2);
        completed(&mut host, 101, Some(Verdict::Abstain));
        assert!(matches!(
            host.finish_learned_sidecar_review(host.revision(), &mut handle, 101, snapshot())
                .unwrap(),
            FileLearnedSidecarFinish::Refined { .. }
        ));
        let report = host.credibility_report().unwrap();
        assert_eq!((report.retained_cases, report.pending_cases), (1, 1));

        completed(&mut host, 102, Some(Verdict::Hold));
        if decided {
            assert!(matches!(
                host.finish_learned_sidecar_review(host.revision(), &mut handle, 102, snapshot())
                    .unwrap(),
                FileLearnedSidecarFinish::Applied { receipt: Ok(_), .. }
            ));
            let ticket = host.evaluation_ticket(102).unwrap();
            let revision = host.revision();
            let label = Assessment {
                origin: 1,
                evidence_id: [3; 32],
                truth: GroundTruth::Violation,
            };
            assert!(
                evaluator
                    .assess(&mut host, revision, &ticket, label)
                    .unwrap()
            );
        }
        let report = host.credibility_report().unwrap();
        assert_eq!(
            (report.retained_cases, report.pending_cases),
            if decided { (1, 0) } else { (2, 2) }
        );
        assert!(host.evaluation_ticket(101).is_err());
        // The transcript of the round that asked is still there to read.
        assert!(matches!(
            host.machine.learned_sidecar_outcome(101).unwrap().result,
            FileLearnedSidecarFinish::Refined { .. }
        ));

        drop(host);
        let (host, _) =
            FileOversight::open_with_learned_generation(root.store(), profile(), &config).unwrap();
        assert_eq!(host.credibility_report().unwrap(), report);
        drop(host);

        let answer = drift(&root, &config);
        assert_eq!(
            answer
                .missing
                .contains(&ReviewerDriftGap::UnfinishedReviews),
            !decided
        );
        assert_eq!(
            answer.unfinished_rounds,
            if decided { vec![] } else { vec![101, 102] }
        );
    }
}
