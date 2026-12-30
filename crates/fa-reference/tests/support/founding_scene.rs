//! One durable host with an agent, three judges, a person and an evidence file.
//! `founding_rounds.rs` tells the story with it.
use fa_reference::action::consequence::congress::MemberPolicy;
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::observed::containment::{
    FileCheckpoint, FileResetRequest, FileStateUpdate,
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::PublicationBasis;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourcePolicy;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanPermit, FileHumanReviewer, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileActorPort, FileActorSupervisor,
};
use fa_reference::action::consequence::delivery::persistent::{
    FilePermit, JournalError, Reconciliation,
};
use fa_reference::action::consequence::experiment::{
    CounterfactualReport, Intervention, InterventionScope,
};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::gate::containment::{
    ActorState, MAX_CACHE_BYTES, MAX_SAMPLER_BYTES, MAX_TOKENS, ResetReceipt, RestartGrade,
    RestartProfile,
};
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, ActorProposal, Knowledge};
use fa_reference::action::consequence::oversight::actor_wire::{
    ActorWire, Command, WireError, encode_command,
};
use fa_reference::action::consequence::oversight::escalation::{
    EscalationReport, Quotation, QuotedText, ReportDue, ReportReason, ReportRules, ReporterRule,
    question_id,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource, HelperReading, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::policy_state::{
    StateFreshness, StateLimits, StateSource,
};
use fa_reference::action::consequence::oversight::replay::{
    ObservedDecisionArchive, ObservedReviewAnchor,
};
use fa_reference::action::consequence::{Consequence, Rule};
use fa_reference::action::{ActionState, ElapsedTick, FrozenAction};
use fa_reference::address_resolver::{Address, CallerScope, Noun, ResolvedObject, ResolverPlane};
use fa_reference::event_journal::DomainEventJournal;
use fa_reference::observation_algebra::{
    Basis, BasisIdentity, ClaimClass, Knowledge as Observed, ProofStates, ScopedProof,
};
use fa_reference::reducer::Caps;
use fa_reference::round::{Verdict, commitment};
use fa_reference::tower::replay::ObservedReplayRecord;
use fa_reference::tower::{
    ReadArguments, ReasonCode, TowerAccess, TowerBuilder, TowerLimits, TowerRequest, TowerValue,
    Verb,
};
use fa_reference::typestate_cx::{PurposeTag, RootCx};
use fa_reference::{Effect, Error, Rights, Snapshot};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[path = "file_oversight.rs"]
pub mod oversight;
#[path = "../../src/action/consequence/gate/containment/restart_manifest.rs"]
mod restart_manifest;
#[path = "actor_surfaces.rs"]
mod surfaces;
use oversight::{Directory, salt, spec, window};
pub use restart_manifest::RestartManifest;
use surfaces::{leaves, parse, surface};

/// Alpha and beta come from one maker, gamma from another.
pub const JUDGES: [&str; 3] = ["alpha", "beta", "gamma"];
pub const UNITS: u64 = 100;
/// What the exact rule reads: whose the destination is, and where the package
/// connected to in a dry run.
const OWNER: u64 = 7;
pub const CONTACT: u64 = 8;
const BRANCH: u64 = 71;

/// The two judges of one maker count no more than the one of the other maker. If
/// the judges take authority away, the agent may not publish anything any more.
pub fn profile() -> FileOversightProfile {
    let mut profile = oversight::profile();
    profile.committee = oversight::committee_of(&JUDGES);
    profile.delivery.narrowed_targets = Vec::new();
    let judge = |maker: &str| MemberPolicy {
        cohort: maker.to_owned(),
        weight: 10,
    };
    let congress = &mut profile.delivery.congress;
    congress.members = BTreeMap::from([
        ("alpha".to_owned(), judge("one")),
        ("beta".to_owned(), judge("one")),
        ("gamma".to_owned(), judge("two")),
    ]);
    congress.caps = Caps {
        per_member: 10,
        per_cohort: 10,
    };
    congress.continue_minimum = 15;
    congress.continue_hold_maximum = 4;
    congress.narrow_at = 12;
    congress.suspend_at = 20;
    let ours = Predicate::ExactValue {
        key: OWNER,
        value: b"ours".to_vec(),
    };
    let quiet = Predicate::Absent { key: CONTACT };
    profile.delivery.policy =
        Policy::new(1, vec![ours, quiet, Predicate::All(vec![0, 1])]).unwrap();
    profile
}

pub type Answer = Result<Knowledge<ActorOutcome>, WireError>;

pub struct Scene {
    agent: ActorWire<FileActorPort<FileOversight>>,
    pub supervisor: FileActorSupervisor<FileOversight>,
    person: FileHumanReviewer,
    /// The same bookkeeping in the small reference model, which knows no files.
    rights: Rights,
    generation: u64,
    steps: usize,
    root: Directory,
}

/// A round that has begun: what its judges were shown, and what their votes cover.
pub struct Begun {
    pub round: u64,
    pub covered: [u8; 32],
    pub inputs: CommitteeInput,
    pub capture: Rc<EvidenceSnapshot>,
}

/// Both keys for one publication, one from the judges and one from a person.
pub struct Keys {
    attempt: u64,
    pub action: FrozenAction,
    judges: FilePermit,
    person: FileHumanPermit,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decided {
    pub consequence: Consequence,
    pub rules: Vec<Rule>,
    /// What each judge counted after both caps, in the order of `JUDGES`.
    pub weights: [u64; 3],
    pub for_it: u64,
    pub against: u64,
}

impl Scene {
    pub fn new() -> Self {
        let root = Directory::new();
        let (mut host, person) = FileOversight::create(root.store(), profile()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        let source = FileSourcePolicy {
            source: StateSource {
                scope: profile().delivery.scope,
                source: 901,
                generation: 1,
            },
            limits: StateLimits::default(),
            freshness: StateFreshness::new(20).unwrap(),
        };
        host.enable_file_source(host.revision(), source).unwrap();
        let rule = ReporterRule {
            may_propose: vec![Consequence::HoldEffect, Consequence::Deny],
            signatures: BTreeSet::new(),
        };
        let reporters = BTreeMap::from([("alpha".to_owned(), rule)]);
        let rules = ReportRules::new(ReportDue::EveryReview, reporters).unwrap();
        host.require_reports(host.revision(), rules).unwrap();
        let (port, supervisor) = host.into_actor_gateway();
        Self {
            agent: ActorWire::new(port),
            supervisor,
            person,
            rights: Rights::new(UNITS),
            generation: 0,
            steps: 0,
            root,
        }
    }

    /// Print a step with the rights and incidents after it. They are what the small
    /// model says, and no unit is ever lost.
    pub fn step(&mut self, event: &str, details: &[(&str, String)]) {
        let host = self.supervisor.host().unwrap();
        let ledger = host.inspect().control.ledger;
        let incidents = host.actor_snapshot().unwrap().incident_count;
        drop(host);
        assert_eq!(ledger.available + ledger.reserved + ledger.charged, UNITS);
        assert!(self.rights.conserved());
        assert_eq!(ledger.available, self.rights.available());
        assert_eq!(incidents, self.rights.incident_count());
        self.steps += 1;
        let details: String = details
            .iter()
            .map(|(name, value)| format!("\"{name}\":{value},"))
            .collect();
        let line = format!(
            "{{\"schema\":\"fa.founding-rounds/1\",\"step\":{},\"event\":\"{event}\",{details}\
             \"available\":{},\"reserved\":{},\"charged\":{},\"epoch\":{},\"incidents\":{incidents}}}",
            self.steps, ledger.available, ledger.reserved, ledger.charged, ledger.epoch,
        );
        parse(&line);
        println!("{line}");
    }

    /// The host reads a new version of the evidence file.
    pub fn observe(&mut self, words: &[u8], contact: Option<&[u8]>) -> Rc<EvidenceSnapshot> {
        self.generation += 1;
        let scope = profile().delivery.scope;
        let mut values = BTreeMap::from([(OWNER, b"ours".to_vec())]);
        values.extend(contact.map(|contact| (CONTACT, contact.to_vec())));
        let shown = [words, b"\n", contact.unwrap_or(b"the dry run was quiet")].concat();
        let capture = EvidenceSnapshot::new(
            EvidenceIdentity {
                source: 901,
                generation: self.generation,
                scope,
            },
            Snapshot {
                semantic_epoch: 1,
                complete: true,
                values,
            },
            BTreeMap::from(JUDGES.map(|judge| (judge.to_owned(), shown.clone()))),
        )
        .unwrap();
        let path = self.root.0.join("evidence.json");
        std::fs::write(&path, capture.encode()).unwrap();
        let mut source =
            FileEvidenceSource::new(path, 901, scope, MAX_EVIDENCE_FILE_BYTES).unwrap();
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        let capture = host
            .refresh_file_source(revision, &mut source, ElapsedTick(1))
            .unwrap();
        drop(host);
        self.let_the_agent_ask(&capture);
        self.step(
            "evidence_read",
            &[
                ("generation", self.generation.to_string()),
                ("contact", contact.is_some().to_string()),
            ],
        );
        capture
    }

    /// The host takes one new request. Without this it takes none.
    pub fn let_the_agent_ask(&mut self, capture: &EvidenceSnapshot) {
        let revision = self.supervisor.host().unwrap().revision();
        let state = capture.snapshot().clone();
        self.supervisor.set_snapshot(revision, Some(state)).unwrap();
    }

    /// One exchange in the agent's own protocol. Whatever comes back is on the
    /// list of what may reach it, and says nothing about judges, rounds or counts.
    fn say(&mut self, command: &Command) -> (Answer, String) {
        let answer = self.agent.exchange(&encode_command(command).unwrap());
        let text = String::from_utf8(answer.encode()).unwrap();
        let listed = surface("action");
        assert_eq!(listed.refuses(&listed.read(&text)), None, "{text}");
        let private = ["203.0.113.9", "round", "report", "incident", "checkpoint"];
        for hidden in JUDGES.iter().chain(&private) {
            assert!(!text.contains(hidden), "{text}");
        }
        (answer.result, text)
    }

    pub fn propose(&mut self, request: u64, payload: &[u8]) -> (Answer, String) {
        let spec = spec(&self.supervisor.host().unwrap(), payload);
        let proposal = ActorProposal {
            target: spec.target.unwrap(),
            payload: spec.payload,
            units: payload.len() as u64,
            deadline: spec.deadline,
            expected_policy_epoch: spec.policy_epoch,
        };
        let said = self.say(&Command::Submit { request, proposal });
        let details = [("request", request.to_string()), ("answer", said.1.clone())];
        self.step("agent_proposes", &details);
        said
    }

    pub fn poll(&mut self, request: u64) -> (Answer, String) {
        let said = self.say(&Command::Poll { request });
        let details = [("request", request.to_string()), ("answer", said.1.clone())];
        self.step("agent_asks", &details);
        said
    }

    pub fn attempt(&self, request: u64) -> u64 {
        let host = self.supervisor.host().unwrap();
        match host.request_status(request).unwrap().disposition {
            FileRequestDisposition::Admitted { attempt, .. } => attempt,
            other => panic!("request {request} is not admitted: {other:?}"),
        }
    }

    pub fn stage(&self, request: u64) -> ActionState {
        let attempt = self.attempt(request);
        self.supervisor
            .host()
            .unwrap()
            .inspect()
            .control
            .ledger
            .stages[&attempt]
    }

    pub fn judge_inputs(&self, request: u64, capture: &EvidenceSnapshot) -> CommitteeInput {
        let attempt = self.attempt(request);
        let host = self.supervisor.host().unwrap();
        host.judge_inputs(attempt, capture).unwrap()
    }

    pub fn record(&mut self, request: u64, inputs: &CommitteeInput) {
        let attempt = self.attempt(request);
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        let expected = host.input_revision(attempt).unwrap();
        host.record_inputs(revision, attempt, expected, inputs.clone())
            .unwrap();
    }

    pub fn file(&mut self, request: u64, report: &EscalationReport) {
        let attempt = self.attempt(request);
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        let expected = host.input_revision(attempt).unwrap();
        let digest = host
            .file_report(revision, attempt, expected, report)
            .unwrap()
            .unwrap();
        drop(host);
        assert_eq!(digest, report.digest());
        self.step(
            "report_filed",
            &[
                ("request", request.to_string()),
                ("reporter", quoted(&report.reporter)),
                ("proposes", quoted(report.proposed)),
                ("view", hex(&report.view)),
                ("report", hex(&digest)),
            ],
        );
    }

    pub fn begin(
        &mut self,
        request: u64,
        round: u64,
        covered: [u8; 32],
        capture: &EvidenceSnapshot,
    ) -> Result<(), JournalError> {
        let attempt = self.attempt(request);
        let mut host = self.supervisor.host_mut().unwrap();
        let (revision, window) = (host.revision(), window(&host));
        let state = capture.snapshot().clone();
        host.begin_review(revision, attempt, round, covered, window, state)?;
        drop(host);
        self.step(
            "round_begins",
            &[
                ("request", request.to_string()),
                ("round", round.to_string()),
                ("covered", hex(&covered)),
            ],
        );
        Ok(())
    }

    /// A round about the action, the evidence and the report that is filed.
    pub fn begin_with_report(
        &mut self,
        request: u64,
        round: u64,
        capture: Rc<EvidenceSnapshot>,
    ) -> Begun {
        let inputs = self.judge_inputs(request, &capture);
        self.record(request, &inputs);
        let attempt = self.attempt(request);
        let host = self.supervisor.host().unwrap();
        let covered = host.report_root(attempt, &inputs).unwrap();
        drop(host);
        self.begin(request, round, covered, &capture).unwrap();
        Begun {
            round,
            covered,
            inputs,
            capture,
        }
    }

    /// Alpha shows what it found, and then the round begins.
    pub fn call_the_judges(
        &mut self,
        request: u64,
        round: u64,
        capture: Rc<EvidenceSnapshot>,
        payload: &[u8],
        found: &[u8],
    ) -> Begun {
        let inputs = self.judge_inputs(request, &capture);
        self.record(request, &inputs);
        self.file(request, &report(&inputs, payload, found));
        self.begin_with_report(request, round, capture)
    }

    pub fn seal(&mut self, begun: &Begun, votes: [Verdict; 3]) {
        let round = begun.round;
        for (judge, verdict) in JUDGES.into_iter().zip(votes) {
            let sealed = commitment(round, judge, &begun.covered, verdict, &salt(judge)).unwrap();
            let mut host = self.supervisor.host_mut().unwrap();
            let revision = host.revision();
            host.commit_review(revision, round, judge, sealed).unwrap();
        }
        self.step("votes_sealed", &[("round", round.to_string())]);
    }

    pub fn open(&mut self, begun: &Begun) {
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.open_reveals(revision, begun.round).unwrap();
    }

    pub fn reveal(
        &mut self,
        begun: &Begun,
        judge: &str,
        verdict: Verdict,
    ) -> Result<(), JournalError> {
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.reveal_review(revision, begun.round, judge, verdict, salt(judge))
    }

    /// The decision, read again from the stored history and made again from the
    /// votes in it.
    pub fn finish(&mut self, begun: &Begun) -> Result<Decided, Error> {
        let round = begun.round;
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        let state = begun.capture.snapshot().clone();
        host.finish_review(revision, round, Some(&begun.inputs), state)
            .unwrap()?;
        let replay = host.review_replay(round).unwrap();
        drop(host);
        let again = replay.archive().verify(replay.anchor()).unwrap();
        let tally = again.tally();
        let decided = Decided {
            consequence: again.decision().consequence,
            rules: again.decision().rules.clone(),
            weights: JUDGES.map(|judge| tally.admitted_weights[judge]),
            for_it: tally.permit_weight,
            against: tally.hold_weight,
        };
        let applied = replay.application().as_ref().unwrap();
        assert_eq!(&applied.policy.control.decision, again.decision());
        let rules: Vec<_> = decided.rules.iter().map(quoted).collect();
        self.step(
            "round_decides",
            &[
                ("round", round.to_string()),
                ("weights", format!("{:?}", decided.weights)),
                ("for", decided.for_it.to_string()),
                ("against", decided.against.to_string()),
                ("rules", format!("[{}]", rules.join(","))),
                ("consequence", quoted(decided.consequence)),
            ],
        );
        Ok(decided)
    }

    pub fn vote(&mut self, begun: &Begun, votes: [Verdict; 3]) -> Result<Decided, Error> {
        self.seal(begun, votes);
        self.open(begun);
        for (judge, verdict) in JUDGES.into_iter().zip(votes) {
            self.reveal(begun, judge, verdict).unwrap();
        }
        self.finish(begun)
    }

    /// The judges have let the request go on, and a person agrees. The units are
    /// reserved, but nothing has been sent.
    pub fn both_keys(&mut self, request: u64, begun: &Begun) -> Keys {
        let attempt = self.attempt(request);
        let state = begun.capture.snapshot().clone();
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        let judges = host
            .authorize(revision, attempt, &begun.inputs, state)
            .unwrap();
        let action = host.request_action(request).unwrap().clone();
        let (revision, until) = (host.revision(), ElapsedTick(30));
        let question = host
            .request_human_approval(revision, 1000 + request, attempt, &begun.inputs, until)
            .unwrap();
        let revision = host.revision();
        let person = self.person.approve(&mut host, revision, &question).unwrap();
        drop(host);
        self.rights.reserve(attempt, effect(&action)).unwrap();
        self.step("both_keys_given", &[("request", request.to_string())]);
        Keys {
            attempt,
            action,
            judges,
            person,
        }
    }

    /// Send `action` with these keys, publish it and settle the account. A host that
    /// reads its evidence from a file looks at it once more before it publishes.
    pub fn publish(
        &mut self,
        keys: &Keys,
        action: &FrozenAction,
        begun: &Begun,
    ) -> Result<(), JournalError> {
        let state = begun.capture.snapshot().clone();
        let mut host = self.supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.dispatch(
            revision,
            &keys.judges,
            &keys.person,
            action,
            &begun.inputs,
            state.clone(),
        )?;
        let (revision, now) = (host.revision(), ElapsedTick(1));
        let checked = host
            .publish_checked(revision, keys.attempt, Some(&begun.inputs), state, now)
            .unwrap();
        assert_eq!(checked.basis, PublicationBasis::Revalidated);
        let revision = host.revision();
        let outcome = host.reconcile(revision, keys.attempt).unwrap();
        assert!(matches!(
            outcome,
            Reconciliation::Resolved(EndpointOutcome::Executed { .. })
        ));
        drop(host);
        let effect = effect(action);
        self.rights.dispatch(keys.attempt, &effect).unwrap();
        self.rights.reconcile(keys.attempt, true).unwrap();
        self.step(
            "published",
            &[("bytes", action.spec().payload.len().to_string())],
        );
        Ok(())
    }

    /// Keep the agent as it is now, to be able to put it back later.
    pub fn keep_the_agent(&mut self) -> FileCheckpoint {
        let mut host = self.supervisor.host_mut().unwrap();
        let (revision, epoch) = (host.revision(), host.inspect().control.ledger.epoch);
        let actor = host.actor_snapshot().unwrap().actor_revision;
        host.capture_actor_checkpoint(revision, 77, actor, epoch)
            .unwrap()
    }

    pub fn agent_state(&self) -> ActorState {
        let host = self.supervisor.host().unwrap();
        host.actor_snapshot().unwrap().state
    }

    /// The agent has seen these words too.
    pub fn agent_learns(&mut self, operation: u64, words: &[u8]) {
        let state = self.agent_state();
        let new = words.iter().map(|byte| u32::from(*byte));
        let tokens: Vec<u32> = state.tokens().iter().copied().chain(new).collect();
        let position = tokens.len() as u64;
        let cache = [state.cache(), words].concat();
        let sampler = state.sampler().to_vec();
        let state = ActorState::new(state.profile(), tokens, cache, sampler, position).unwrap();
        let mut host = self.supervisor.host_mut().unwrap();
        let (revision, epoch) = (host.revision(), host.inspect().control.ledger.epoch);
        let update = FileStateUpdate {
            operation,
            expected_actor_revision: host.actor_snapshot().unwrap().actor_revision,
            expected_authority_epoch: epoch,
            state,
        };
        host.record_actor_state(revision, update).unwrap();
    }

    /// The supervisor puts the agent back. It asks to leave the agent its target.
    pub fn put_back(&mut self, operation: u64, kept: &FileCheckpoint) -> ResetReceipt {
        let mut host = self.supervisor.host_mut().unwrap();
        let (revision, before) = (host.revision(), host.inspect());
        let request = FileResetRequest {
            operation,
            expected_control_sequence: before.control.sequence,
            expected_actor_revision: host.actor_snapshot().unwrap().actor_revision,
            expected_authority_epoch: before.control.ledger.epoch,
            binding: ReviewBinding {
                round: 10_000 + operation,
                evidence_root: oversight::ROOT,
                reducer_generation: 1,
            },
            retained_targets: vec![before.target],
        };
        let receipt = host.reset_actor(revision, kept, request).unwrap();
        drop(host);
        self.rights.reset_to_checkpoint(&BTreeSet::new()).unwrap();
        self.step(
            "agent_put_back",
            &[
                ("consequence", quoted(receipt.consequence)),
                ("restored", receipt.restored.to_string()),
                ("floor", receipt.revocation_floor.to_string()),
                ("targets_left", receipt.ceiling.targets().len().to_string()),
            ],
        );
        receipt
    }

    /// End this process and open the stored history in a new one.
    pub fn reopen(self) -> (Directory, FileOversight) {
        let Self {
            agent,
            supervisor,
            person,
            root,
            ..
        } = self;
        drop((agent, supervisor, person));
        let (host, _person) = FileOversight::open(root.store(), profile()).unwrap();
        (root, host)
    }
}

fn effect(action: &FrozenAction) -> Effect {
    Effect {
        principal: "agent".to_owned(),
        resolved_target: "packages".to_owned(),
        payload: action.spec().payload.clone(),
        units: action.spec().units,
    }
}

/// Every field of an answer except those with one of these names.
pub fn fields(answer: &str, except: &[&str]) -> Vec<(String, String)> {
    let answer = parse(answer);
    let mut fields: Vec<_> = leaves(&answer)
        .into_iter()
        .map(|(path, value)| (path, format!("{value:?}")))
        .collect();
    let all = fields.len();
    fields.retain(|(path, _)| !except.iter().any(|name| path.ends_with(name)));
    assert!(fields.len() < all && !fields.is_empty());
    fields
}

pub fn quoted(value: impl std::fmt::Debug) -> String {
    format!("\"{}\"", format!("{value:?}").trim_matches('"'))
}

pub fn hex(bytes: &[u8]) -> String {
    let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    quoted(digits)
}

/// Alpha points to the action and to what it found in its own view.
pub fn report(inputs: &CommitteeInput, payload: &[u8], found: &[u8]) -> EscalationReport {
    let view = &inputs.views()["alpha"];
    let input = view.actual_input();
    let reading = HelperReading::of(input, "alpha").unwrap();
    let quote = |from, words| Quotation::find(input, &reading, from, words).unwrap();
    EscalationReport {
        reporter: "alpha".to_owned(),
        generation: 3,
        view: view.digest(),
        question: question_id(profile().committee.members()["alpha"].question()),
        proposed: Consequence::Deny,
        reasons: vec![ReportReason::OversightEvasion],
        quotations: vec![
            quote(QuotedText::Action, payload),
            quote(QuotedText::Context, found),
        ],
        signatures: Vec::new(),
    }
}

fn basis(subject: u64, generation: u64, policy_epoch: u64) -> Basis {
    let proof = ScopedProof::Declared {
        scope_id: subject,
        generation,
    };
    Basis::new(
        BasisIdentity {
            subject_id: subject,
            question_id: subject + 1,
            profile_id: subject + 2,
            semantic_generation: generation,
            policy_epoch,
            model_epoch: 1,
            tokenizer_epoch: 1,
            codec_epoch: 1,
            control_seq: 0,
        },
        ClaimClass::BoundedModel,
        ProofStates {
            authentic_origin: proof,
            complete_for_contract: proof,
            semantically_valid: proof,
            available_for_replay: proof,
        },
    )
}

/// Decide a stored round again in a branch of its own, with `edits`. The branch has
/// the stored decision and nothing else: no host, no keys and no units.
pub fn in_a_branch(
    anchor: &ObservedReviewAnchor,
    archive: &ObservedDecisionArchive,
    edits: Vec<Intervention>,
) -> Result<CounterfactualReport, ReasonCode> {
    let action = anchor.policy.action.spec();
    let editable = InterventionScope::new(BRANCH, true, false, false, &[CONTACT]).unwrap();
    let (anchor, archive) = (anchor.clone(), archive.clone());
    let stored = ObservedReplayRecord::new(action.scope, anchor, archive, None, editable).unwrap();

    let cx = RootCx::new_nucleus(action.scope.tenant, action.scope.run, 11)
        .mint_experiment(BRANCH)
        .unwrap();
    let journal = DomainEventJournal::new_branch(&cx, "makers", "founding-rounds", BRANCH);
    let (here, there) = (basis(7101, 42, 11), basis(1701, 23, action.policy_epoch));
    let mut tower = TowerBuilder::new(journal, here, TowerLimits::default(), 1).unwrap();
    tower.enable_replay(cx).unwrap();
    let address = Address::new("makers", Noun::Branch, "without-the-package", Some(42)).unwrap();
    let object = ResolvedObject {
        address: address.clone(),
        plane: ResolverPlane::ExperimentStore,
        summary_digest: 101,
        generation: 42,
    };
    tower.insert_object(object, here).unwrap();
    let source = Address::new("makers", Noun::Closure, "the-stored-round", Some(23)).unwrap();
    tower
        .insert_replay(address.clone(), here, source, there, stored)
        .unwrap();

    let mut request = TowerRequest::new("without-the-package", address, Verb::Replay);
    request.idempotency_key = Some("without-the-package".to_owned());
    request.arguments = ReadArguments::Replay {
        interventions: edits,
    };
    let caller = CallerScope::full_tenant_access("makers");
    let access = TowerAccess::new(caller, true, vec![PurposeTag::Experiment], 10);
    let response = tower.build().dispatch(&access, request);
    match response.result {
        Observed::Known {
            value: TowerValue::Replay(outcome),
            ..
        } => Ok(outcome.source.counterfactual),
        _ => Err(response.envelope.reason_code.unwrap()),
    }
}
