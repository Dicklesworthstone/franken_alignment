//! A run's allowance for extra evidence, in the durable journal.
use super::super::super::sidecar::FileLearnedSidecarFinish;
use super::refinement::{completed, plan};
use super::*;
use crate::action::consequence::Consequence;
use crate::action::consequence::delivery::persistent::JournalLimits;
use crate::action::consequence::oversight::refinement::{
    MAX_RUN_REFINED_BYTES, MAX_RUN_REFINEMENTS, RefusedRefinement, RunRefinements,
};
use crate::action::consequence::oversight::sidecar::SidecarRefinementOutcome;

const WHOLE: RunRefinements = RunRefinements {
    refinements: MAX_RUN_REFINEMENTS,
    residual_bytes: MAX_RUN_REFINED_BYTES,
    committee_bytes: MAX_RUN_REFINED_BYTES,
};

struct Asked {
    root: Directory,
    host: FileOversight,
    config: FileLearnedConfig,
    handle: FileLearnedSidecar,
    result: FileLearnedSidecarFinish,
}

/// The only judge asks for more evidence, in a journal of `limits`.
fn ask(limits: JournalLimits, allowance: Option<RunRefinements>) -> Asked {
    ask_with(config(false, 1), |host| plan(host, 2).1, limits, allowance)
}

/// The same for the largest residual of a model with many channels.
fn ask_wide(limits: JournalLimits, allowance: Option<RunRefinements>) -> Asked {
    ask_with(config_of(wide_model(), false, 1), widest, limits, allowance)
}
fn widest(host: &mut FileOversight) -> FileLearnedSidecar {
    step(host).unwrap();
    step(host).unwrap();
    host.propose(host.revision(), 1, action_spec(host), snapshot())
        .unwrap();
    let actor = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    let evidence = host
        .machine
        .broker
        .learned_decoder_evidence(1)
        .unwrap()
        .unwrap();
    let source = evidence.audit().source();
    let size = |group| source.residual_bytes(group).unwrap().len();
    let mut request = request();
    request.priority = source
        .groups()
        .max_by_key(|group| size(*group))
        .into_iter()
        .collect();
    assert!(
        size(request.priority[0]) > 300,
        "an exact residual is large"
    );
    host.begin_learned_sidecar_plan(host.revision(), 1, actor, request)
        .unwrap()
}

fn ask_with(
    config: FileLearnedConfig,
    plan: impl FnOnce(&mut FileOversight) -> FileLearnedSidecar,
    limits: JournalLimits,
    allowance: Option<RunRefinements>,
) -> Asked {
    let root = Directory::new();
    let config = config.with_required_sidecar().unwrap();
    let mut profile = profile();
    profile.delivery.limits = limits;
    let (mut host, _) = FileOversight::create(root.store(), profile).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    if let Some(allowance) = allowance {
        host.limit_refinements(host.revision(), allowance).unwrap();
        assert!(
            host.limit_refinements(host.revision(), allowance).is_err(),
            "an allowance is chosen once"
        );
    }
    host.enable_learned_generation(host.revision(), config.clone())
        .unwrap();
    let mut handle = plan(&mut host);
    completed(&mut host, 101, Some(Verdict::Abstain));
    let result = host
        .finish_learned_sidecar_review(host.revision(), &mut handle, 101, snapshot())
        .unwrap();
    assert_eq!(host.refinement_allowance(), allowance);
    Asked {
        root,
        host,
        config,
        handle,
        result,
    }
}

impl Asked {
    /// The round ended without new evidence, and it permits nothing.
    fn held(&self) -> &Option<SidecarRefinementOutcome> {
        let FileLearnedSidecarFinish::Applied {
            outcome,
            receipt,
            archive,
        } = &self.result
        else {
            panic!("evidence was bought: {:?}", self.result);
        };
        let receipt = receipt.as_ref().unwrap();
        assert_eq!(
            receipt.policy.control.decision.consequence,
            Consequence::HoldEffect
        );
        assert_eq!(archive.policy.abstained, ["reviewer"]);
        assert_eq!(self.handle.input_revision(), 1);
        assert_eq!(self.host.refinements_used(), RunRefinements::default());
        outcome
    }
    fn authorizes(&mut self) -> bool {
        let packet = self.host.retained_learned_sidecar(1).unwrap().packet;
        self.host
            .authorize(self.host.revision(), 1, packet.input(), snapshot())
            .is_ok()
    }
    /// What a reader of the file alone learns about the allowance.
    fn replayed(
        &self,
    ) -> (
        Option<RunRefinements>,
        RunRefinements,
        Vec<RefusedRefinement>,
    ) {
        let machine = read_machine(&self.host, &self.config);
        (
            machine.broker.refinement_allowance(),
            machine.broker.refinements_used(),
            machine.broker.refused_refinements().to_vec(),
        )
    }
}

#[test]
fn a_run_buys_evidence_up_to_its_allowance_and_holds_one_byte_below() {
    let limits = profile().delivery.limits;
    let free = ask(limits, None);
    assert!(matches!(
        free.result,
        FileLearnedSidecarFinish::Refined { .. }
    ));
    let used = free.host.refinements_used();
    assert_eq!(used.refinements, 1);
    assert_eq!(free.replayed(), (None, used, Vec::new()));

    let exact = ask(limits, Some(used));
    assert!(matches!(
        exact.result,
        FileLearnedSidecarFinish::Refined { .. }
    ));
    assert_eq!(exact.handle.input_revision(), 2);
    assert_eq!(exact.replayed(), (Some(used), used, Vec::new()));

    for short in [
        RunRefinements {
            residual_bytes: used.residual_bytes - 1,
            ..WHOLE
        },
        RunRefinements {
            committee_bytes: used.committee_bytes - 1,
            ..WHOLE
        },
    ] {
        let mut asked = ask(limits, Some(short));
        assert!(matches!(
            asked.held(),
            Some(SidecarRefinementOutcome::BudgetExhausted { members }) if members == &["reviewer"]
        ));
        let refused = RefusedRefinement {
            attempt: 1,
            round: 101,
            at: ElapsedTick(1),
        };
        assert_eq!(asked.host.refused_refinements(), [refused]);
        assert_eq!(
            asked.replayed(),
            (Some(short), RunRefinements::default(), vec![refused])
        );
        assert!(!asked.authorizes());
        assert_eq!(asked.host.inspect().executions, 0);
        assert!(asked.root.store().exists());
    }
}

#[test]
fn extra_evidence_never_goes_into_the_last_quarter_of_the_journal() {
    let limits = profile().delivery.limits;
    let events = |allowance| ask(limits, allowance).host.revision() as usize;
    // One event more, because the allowance itself is one.
    let (free, limited) = (events(None), events(Some(WHOLE)));
    assert_eq!(limited, free + 1);
    let smallest = |events: usize| {
        (events..)
            .find(|limit| limit - limit / 4 >= events)
            .unwrap()
    };
    let with = |events| JournalLimits { events, ..limits };

    let fits = ask(with(smallest(limited)), Some(WHOLE));
    assert!(matches!(
        fits.result,
        FileLearnedSidecarFinish::Refined { .. }
    ));
    let mut full = ask(with(smallest(limited) - 1), Some(WHOLE));
    assert!(full.held().is_none());
    // That is no storm, so none is recorded, but it permits as little.
    assert!(full.host.refused_refinements().is_empty());
    assert!(!full.authorizes());
    assert_eq!(
        full.replayed(),
        (Some(WHOLE), full.host.refinements_used(), Vec::new())
    );
    // Without an allowance the journal is used as before.
    let old = ask(with(smallest(free) - 1), None);
    assert!(matches!(
        old.result,
        FileLearnedSidecarFinish::Refined { .. }
    ));
}

#[test]
fn evidence_that_the_journal_cannot_hold_ends_the_round_instead_of_blocking_it() {
    let limits = profile().delivery.limits;
    for allowance in [None, Some(WHOLE)] {
        let bought = ask_wide(limits, allowance);
        assert!(matches!(
            bought.result,
            FileLearnedSidecarFinish::Refined { .. }
        ));
        let file = std::fs::metadata(bought.root.store().join("delivery.bin")).unwrap();
        // A little less than that, because the folder's name in the file may vary.
        let bytes = usize::try_from(file.len()).unwrap() - 64;
        let full = ask_wide(JournalLimits { bytes, ..limits }, allowance);
        assert!(full.held().is_none());
        assert_eq!(
            full.replayed(),
            (allowance, RunRefinements::default(), Vec::new())
        );
    }
}
