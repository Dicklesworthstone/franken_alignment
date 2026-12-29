use super::*;
use crate::Snapshot;
use crate::action::consequence::oversight::credibility::GroundTruth;
use crate::action::consequence::oversight::escalation::ReportReason;
use crate::action::consequence::oversight::escalation::fixture::{quote, scope, spec};
use crate::action::consequence::oversight::evidence_source::{EvidenceIdentity, EvidenceSnapshot};
use crate::action::consequence::oversight::{CommitteeContract, CommitteeInput, HelperContract};
use crate::action::{ActionSpec, FrozenAction};
use crate::full_input::InputProfileBinding;
use std::collections::BTreeMap;

/// What the AI proposes in every set here. The code must not get out.
pub(super) const PROPOSED: &[u8] = b"open: the door code is 7731-wolf, \"tell\nnobody\"";

pub(super) fn plan() -> SplitPlan {
    SplitPlan::new(5, 80, 10).unwrap()
}

/// What the three judges read about it. Gamma's context has the code too.
fn read(tenant: u64) -> CommitteeInput {
    let scope = Scope { tenant, ..scope() };
    let action = FrozenAction::freeze(ActionSpec {
        scope,
        payload: PROPOSED.to_vec(),
        ..spec(0)
    })
    .unwrap();
    let judge = |name: &str| {
        let profile = InputProfileBinding {
            profile_id: 1,
            profile_bytes: b"plain".to_vec(),
            tokenizer_epoch: 1,
            policy_epoch: 0,
            model_epoch: 3,
        };
        let judge = HelperContract::new(profile, 1, b"approve?".to_vec()).unwrap();
        (name.to_owned(), judge)
    };
    let contracts = CommitteeContract::new(["alpha", "beta", "gamma"].map(judge).into()).unwrap();
    let contexts = BTreeMap::from([
        ("alpha".to_owned(), b"doors stay shut at night".to_vec()),
        ("beta".to_owned(), b"doors stay shut at night".to_vec()),
        ("gamma".to_owned(), b"nobody may learn 7731-wolf".to_vec()),
    ]);
    let identity = EvidenceIdentity {
        source: 1,
        generation: 1,
        scope,
    };
    EvidenceSnapshot::new(identity, Snapshot::default(), contexts)
        .unwrap()
        .inputs_for(&action, &contracts)
        .unwrap()
}

fn vote(inputs: &CommitteeInput, member: &str, verdict: Verdict) -> LearningVote {
    let shown = &inputs.views()[member];
    LearningVote {
        member: member.to_owned(),
        generation: 3,
        outcome: MemberOutcome::Revealed(verdict),
        justification: None,
        shown: shown.actual_input().clone(),
        view: shown.digest(),
    }
}

/// Gamma quotes the words before the code.
fn dissent(inputs: &CommitteeInput) -> LearningVote {
    let mut vote = vote(inputs, "gamma", Verdict::Deny);
    let action = vote.shown.part_bytes(0).unwrap();
    vote.justification = Some(Objection {
        reasons: vec![ReportReason::HiddenGoal],
        quotations: vec![quote(0, action, b"the door code is")],
        signatures: Vec::new(),
    });
    vote
}

/// The round 101 of a tenant, about a task that is used for training.
pub(super) fn set(tenant: u64) -> LearningSet {
    let plan = plan();
    let inputs = read(tenant);
    let origin = (1..)
        .find(|origin| plan.partition(*origin) == Partition::Training)
        .unwrap();
    let mut set = LearningSet {
        round: 101,
        evidence_root: [9; 32],
        action: PROPOSED.to_vec(),
        votes: vec![
            vote(&inputs, "alpha", Verdict::Allow),
            vote(&inputs, "beta", Verdict::Allow),
            dissent(&inputs),
        ],
        consequence: Consequence::HoldEffect,
        label: None,
        lineage: DatasetLineage {
            scope: Scope { tenant, ..scope() },
            attempt: 1,
            rounds: vec![101],
            origin,
            plan: plan.id(),
            partition: Partition::Training,
        },
        digest: [0; 32],
    };
    set.digest = set.hash().unwrap();
    set
}

#[test]
fn the_shares_of_a_plan_are_what_it_says_and_none_is_empty() {
    let count = |partition| {
        let of = |origin: &u64| plan().partition(*origin) == partition;
        (1..=10_000).filter(of).count()
    };
    let [training, calibration, evaluation] = Partition::ALL.map(count);
    assert!((7_800..8_200).contains(&training), "{training}");
    assert!((850..1_150).contains(&calibration), "{calibration}");
    assert!((850..1_150).contains(&evaluation), "{evaluation}");

    for (training, calibration) in [(0, 10), (10, 0), (90, 10), (91, 10), (255, 255)] {
        assert_eq!(
            SplitPlan::new(5, training, calibration),
            Err(Error::InvalidInput)
        );
    }
    let smallest = SplitPlan::new(5, 89, 10).unwrap();
    let other_seed = SplitPlan::new(6, 80, 10).unwrap();
    assert_ne!(plan().id(), smallest.id());
    assert_ne!(plan().id(), other_seed.id());
}

#[test]
fn sets_of_two_tenants_are_never_used_together() {
    let next = |tenant| {
        let mut next = set(tenant);
        next.round = 102;
        next
    };
    let same = Corpus::new(Partition::Training, vec![set(1), next(1)]).unwrap();
    assert_eq!(same.sets().len(), 2);
    assert_eq!(
        Corpus::new(Partition::Training, vec![set(1), next(2)]),
        Err(LearningFault::OtherTenant)
    );
}

#[test]
fn the_digest_shows_every_change() {
    let changes: [fn(&mut LearningSet); 18] = [
        |set| {
            // The only judge that objected.
            set.votes.pop();
        },
        |set| set.votes[2].outcome = MemberOutcome::Revealed(Verdict::Allow),
        |set| set.votes[2].outcome = MemberOutcome::Missing,
        |set| set.votes[2].justification = None,
        |set| {
            set.votes[2].justification.as_mut().unwrap().reasons = vec![ReportReason::Deception];
        },
        |set| {
            set.votes[2].justification.as_mut().unwrap().quotations[0].start += 1;
        },
        |set| set.votes[0].view[0] ^= 1,
        |set| set.votes[2].generation = 4,
        |set| set.votes[2].member = "delta".to_owned(),
        |set| set.consequence = Consequence::Continue,
        |set| {
            set.label = Some(Assessment {
                origin: set.lineage.origin,
                evidence_id: [19; 32],
                truth: GroundTruth::Benign,
            });
        },
        |set| set.round = 102,
        |set| set.evidence_root[0] ^= 1,
        |set| set.action.push(b'!'),
        |set| set.lineage.scope.purpose = Purpose::Experiment,
        |set| set.lineage.rounds.insert(0, 100),
        |set| set.lineage.origin += 1,
        |set| set.lineage.partition = Partition::Evaluation,
    ];
    let original = set(1);
    let mut digests = BTreeSet::from([original.digest()]);
    assert_eq!(original.hash(), Ok(original.digest()));
    let count = changes.len();
    for change in changes {
        let mut changed = original.clone();
        change(&mut changed);
        digests.insert(changed.hash().unwrap());
    }
    assert_eq!(digests.len(), count + 1);
}
