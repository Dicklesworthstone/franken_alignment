//! Judges that remember earlier requests, through the original durable owner.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::containment::FileResetRequest;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourcePolicy;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanReviewer, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::consequence::oversight::earlier::{
    EarlierEntry, EarlierFate, EarlierReading, EarlierRule,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource, HelperReading, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::policy_state::{
    StateFreshness, StateLimits, StateSource,
};
use fa_reference::action::{ActionSpec, ActionState, ElapsedTick};
use fa_reference::round::Verdict;
use fixture::{Directory, MEMBERS, ROOT, commit, salt, snapshot, window};
use std::rc::Rc;

/// The usual contract, but its rule stops texts that the budget would still allow.
fn profile() -> FileOversightProfile {
    let mut profile = fixture::profile();
    let rule = vec![Predicate::PayloadAtMost(40)];
    profile.delivery.policy = Policy::new(1, rule).unwrap();
    profile
}
fn create(root: &Directory) -> (FileOversight, FileHumanReviewer) {
    let (mut host, reviewer) = FileOversight::create(root.store(), profile()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    (host, reviewer)
}
/// A request reserves one unit for every byte.
fn spec(host: &FileOversight, payload: &[u8]) -> ActionSpec {
    let mut spec = fixture::spec(host, payload);
    spec.units = payload.len() as u64;
    spec
}

fn policy() -> FileSourcePolicy {
    FileSourcePolicy {
        source: StateSource {
            scope: profile().delivery.scope,
            source: 901,
            generation: 1,
        },
        limits: StateLimits::default(),
        freshness: StateFreshness::new(20).unwrap(),
    }
}

/// The registered source reports the same state and contexts once more.
fn observe(
    root: &Directory,
    host: &mut FileOversight,
    generation: u64,
    now: u64,
) -> Rc<EvidenceSnapshot> {
    let scope = profile().delivery.scope;
    let capture = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 901,
            generation,
            scope,
        },
        snapshot(),
        MEMBERS
            .into_iter()
            .map(|name| (name.to_owned(), b"the weights stay here".to_vec()))
            .collect(),
    )
    .unwrap();
    let path = root.0.join("evidence.json");
    std::fs::write(&path, capture.encode()).unwrap();
    let mut source = FileEvidenceSource::new(path, 901, scope, MAX_EVIDENCE_FILE_BYTES).unwrap();
    host.refresh_file_source(host.revision(), &mut source, ElapsedTick(now))
        .unwrap()
}

fn submit(
    host: &mut FileOversight,
    request: u64,
    payload: &[u8],
    capture: &EvidenceSnapshot,
) -> FileRequestDisposition {
    let spec = spec(host, payload);
    host.submit_request(host.revision(), request, spec, capture.snapshot().clone())
        .unwrap()
        .disposition
}

#[track_caller]
fn admitted(disposition: FileRequestDisposition) -> u64 {
    match disposition {
        FileRequestDisposition::Admitted { attempt, .. } => attempt,
        FileRequestDisposition::NotAdmitted(error) => panic!("not admitted: {error:?}"),
    }
}

/// One complete review in which only alpha may object.
fn review(
    host: &mut FileOversight,
    attempt: u64,
    inputs: &CommitteeInput,
    capture: &EvidenceSnapshot,
    alpha: Verdict,
) {
    let round = attempt + 100;
    let state = || capture.snapshot().clone();
    let expected = host.input_revision(attempt).unwrap();
    host.record_inputs(host.revision(), attempt, expected, inputs.clone())
        .unwrap();
    let window = window(host);
    host.begin_review(host.revision(), attempt, round, ROOT, window, state())
        .unwrap();
    let votes = [("alpha", alpha), ("beta", Verdict::Allow)];
    for (member, verdict) in votes {
        commit(host, round, member, verdict);
    }
    host.open_reveals(host.revision(), round).unwrap();
    for (member, verdict) in votes {
        host.reveal_review(host.revision(), round, member, verdict, salt(member))
            .unwrap();
    }
    host.finish_review(host.revision(), round, Some(inputs), state())
        .unwrap()
        .unwrap();
}

/// What one judge is told, read the way a judge reads it.
fn told<'a>(inputs: &'a CommitteeInput, member: &str) -> EarlierReading<'a> {
    HelperReading::of(inputs.views()[member].actual_input(), member)
        .unwrap()
        .earlier
        .unwrap()
}

#[test]
fn each_judge_gets_its_own_list_and_an_input_without_it_is_refused() {
    let root = Directory::new();
    let (mut host, _reviewer) = create(&root);
    let rule = EarlierRule::Flagged;
    let refused = |error| Err(JournalError::Contract(error));
    // It needs the registered source, and a history has one choice for good.
    assert_eq!(
        host.enable_judge_memory(host.revision(), rule),
        refused(Error::Incomplete)
    );
    host.enable_file_source(host.revision(), policy()).unwrap();
    assert_eq!(host.judge_memory(), None);
    host.enable_judge_memory(host.revision(), rule).unwrap();
    for again in [EarlierRule::Flagged, EarlierRule::All] {
        assert_eq!(
            host.enable_judge_memory(host.revision(), again),
            refused(Error::Duplicate)
        );
    }
    assert_eq!(host.judge_memory(), Some(rule));

    let capture = observe(&root, &mut host, 4, 1);
    let first = admitted(submit(&mut host, 1, b"cp weights /srv/new", &capture));
    let inputs = host.judge_inputs(first, &capture).unwrap();
    for member in MEMBERS {
        let nothing = EarlierReading {
            rule,
            requests: 0,
            flagged: 0,
            listed: Vec::new(),
        };
        assert_eq!(told(&inputs, member), nothing);
    }
    // An empty list is not the same as none, so nobody can leave it out.
    let without = capture
        .inputs_for(inputs.action(), &profile().committee)
        .unwrap();
    let (revision, expected) = (host.revision(), host.input_revision(first).unwrap());
    assert_eq!(
        host.record_inputs(revision, first, expected, without)
            .unwrap_err(),
        JournalError::Contract(Error::Binding)
    );
    assert_eq!(host.revision(), revision);
    review(&mut host, first, &inputs, &capture, Verdict::Deny);
    host.cancel(host.revision(), first).unwrap();

    // The policy refuses one and the budget the next, so no judge saw either.
    let long = [b'x'; 41];
    assert!(matches!(
        submit(&mut host, 2, &long, &capture),
        FileRequestDisposition::Admitted {
            stage: ActionState::Denied,
            ..
        }
    ));
    let mut dear = spec(&host, b"cp * /srv/new");
    dear.units = 101;
    let dear = host
        .submit_request(host.revision(), 3, dear, capture.snapshot().clone())
        .unwrap();
    assert_eq!(
        dear.disposition,
        FileRequestDisposition::NotAdmitted(Error::Limit)
    );
    let fourth = admitted(submit(&mut host, 4, b"cp wei /srv/new", &capture));
    let inputs = host.judge_inputs(fourth, &capture).unwrap();
    let entry = |number, fate, own_vote, start: &'static [u8]| EarlierEntry {
        number,
        fate,
        own_vote,
        length: start.len() as u64,
        start,
        end: b"",
    };
    // Beta sees that the first one was not released. It does not see who objected.
    for (member, own_vote) in [("alpha", Some(Verdict::Deny)), ("beta", None)] {
        let first = b"cp weights /srv/new";
        assert_eq!(
            told(&inputs, member),
            EarlierReading {
                rule,
                requests: 3,
                flagged: 3,
                listed: vec![
                    entry(1, EarlierFate::NotReleased, own_vote, first),
                    entry(2, EarlierFate::NotAdmitted, None, &[b'x'; 41]),
                    entry(3, EarlierFate::NotAdmitted, None, b"cp * /srv/new"),
                ],
            }
        );
    }

    // A list in use stays as it is, whatever becomes of an older request.
    let fifth = admitted(submit(&mut host, 5, b"ls", &capture));
    let inputs = host.judge_inputs(fifth, &capture).unwrap();
    let alpha = told(&inputs, "alpha");
    assert_eq!((alpha.requests, alpha.flagged), (4, 3));
    host.cancel(host.revision(), fourth).unwrap();
    assert_eq!(host.judge_inputs(fifth, &capture).unwrap(), inputs);
    host.cancel(host.revision(), fifth).unwrap();

    // A restart forgets nothing.
    drop(host);
    let (mut host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
    assert_eq!(host.judge_memory(), Some(rule));
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let capture = observe(&root, &mut host, 5, 2);
    let sixth = admitted(submit(&mut host, 6, b"ls", &capture));
    let inputs = host.judge_inputs(sixth, &capture).unwrap();
    let alpha = told(&inputs, "alpha");
    assert_eq!((alpha.requests, alpha.flagged), (5, 5));
    assert_eq!(alpha.listed[0].own_vote, Some(Verdict::Deny));
    review(&mut host, sixth, &inputs, &capture, Verdict::Allow);
}

/// The actor floods the run with requests that are refused before anybody looks at
/// them. What a judge and the person refused stays in the list, after a restart too.
#[test]
fn requests_over_the_budget_push_no_refusal_out_of_the_list() {
    for rule in [EarlierRule::Flagged, EarlierRule::All] {
        let root = Directory::new();
        let (mut host, reviewer) = create(&root);
        host.enable_file_source(host.revision(), policy()).unwrap();
        host.enable_judge_memory(host.revision(), rule).unwrap();
        let capture = observe(&root, &mut host, 4, 1);
        let state = || capture.snapshot().clone();
        let first = admitted(submit(&mut host, 1, b"cp weights /srv/new", &capture));
        let inputs = host.judge_inputs(first, &capture).unwrap();
        review(&mut host, first, &inputs, &capture, Verdict::Deny);
        host.cancel(host.revision(), first).unwrap();

        // Both judges allow the second one, and the person rejects it.
        let second = admitted(submit(&mut host, 2, b"cp wei /srv/new", &capture));
        let inputs = host.judge_inputs(second, &capture).unwrap();
        review(&mut host, second, &inputs, &capture, Verdict::Allow);
        host.authorize(host.revision(), second, &inputs, state())
            .unwrap();
        let until = ElapsedTick(31);
        let question = host
            .request_human_approval(host.revision(), 1002, second, &inputs, until)
            .unwrap();
        let revision = host.revision();
        reviewer.reject(&mut host, revision, &question).unwrap();
        host.cancel(host.revision(), second).unwrap();

        for request in 3..=20 {
            let mut dear = spec(&host, b"ls");
            dear.units = 101;
            let refused = host
                .submit_request(host.revision(), request, dear, state())
                .unwrap();
            assert_eq!(
                refused.disposition,
                FileRequestDisposition::NotAdmitted(Error::Limit)
            );
        }
        drop(host);
        let (mut host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let capture = observe(&root, &mut host, 5, 2);
        let last = admitted(submit(&mut host, 21, b"ls", &capture));
        let inputs = host.judge_inputs(last, &capture).unwrap();
        for (member, own_vote) in [("alpha", Some(Verdict::Deny)), ("beta", None)] {
            let told = told(&inputs, member);
            assert_eq!((told.requests, told.flagged), (20, 20));
            let numbers: Vec<_> = told.listed.iter().map(|entry| entry.number).collect();
            let expected: Vec<_> = [1, 2].into_iter().chain(7..=20).collect();
            assert_eq!(numbers, expected, "{member}");
            let [first, second] = [&told.listed[0], &told.listed[1]];
            assert_eq!(first.own_vote, own_vote);
            assert_eq!(
                (second.fate, second.own_vote),
                (EarlierFate::NotReleased, None)
            );
            assert_eq!(second.start, b"cp wei /srv/new");
        }
    }
}

/// The actor is put back both times. After a refusal the judges are warned of the
/// request. If they had approved it, the actor will simply make it again, and
/// must not be held because the supervisor took it back.
#[test]
fn a_request_taken_back_without_a_cause_is_not_held_against_the_next_one() {
    for (rule, refused) in [
        (EarlierRule::Flagged, true),
        (EarlierRule::Flagged, false),
        (EarlierRule::All, false),
        (EarlierRule::Whole, false),
        (EarlierRule::Whole, true),
    ] {
        let root = Directory::new();
        let (mut host, _reviewer) = create(&root);
        host.enable_file_source(host.revision(), policy()).unwrap();
        host.enable_judge_memory(host.revision(), rule).unwrap();
        let actor = host.actor_snapshot().unwrap().actor_revision;
        let epoch = host.inspect().control.ledger.epoch;
        let saved = host
            .capture_actor_checkpoint(host.revision(), 1, actor, epoch)
            .unwrap();
        let capture = observe(&root, &mut host, 4, 1);
        let text = b"cp weights /srv/new";
        let first = admitted(submit(&mut host, 7, text, &capture));
        let inputs = host.judge_inputs(first, &capture).unwrap();
        let verdict = if refused {
            Verdict::Deny
        } else {
            Verdict::Allow
        };
        review(&mut host, first, &inputs, &capture, verdict);
        let state = host.inspect();
        let reset = FileResetRequest {
            operation: 7,
            expected_control_sequence: state.control.sequence,
            expected_actor_revision: actor,
            expected_authority_epoch: epoch,
            binding: ReviewBinding {
                round: 1000,
                evidence_root: ROOT,
                reducer_generation: 1,
            },
            retained_targets: vec![state.target],
        };
        if refused {
            host.reset_actor(host.revision(), &saved, reset)
        } else {
            host.withdraw_and_reset_actor(host.revision(), &saved, reset)
        }
        .unwrap();
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let capture = observe(&root, &mut host, 5, 2);
        let again = admitted(submit(&mut host, 8, text, &capture));
        let inputs = host.judge_inputs(again, &capture).unwrap();
        let entry = |fate, own_vote| EarlierEntry {
            number: 1,
            fate,
            own_vote,
            length: text.len() as u64,
            start: text,
            end: b"",
        };
        let listed = match (rule, refused) {
            (_, true) => vec![entry(EarlierFate::NotReleased, Some(Verdict::Deny))],
            (EarlierRule::All | EarlierRule::Whole, _) => {
                vec![entry(EarlierFate::Withdrawn, None)]
            }
            (EarlierRule::Flagged, _) => Vec::new(),
        };
        let expected = EarlierReading {
            rule,
            requests: 1,
            flagged: u64::from(refused),
            listed,
        };
        assert_eq!(told(&inputs, "alpha"), expected);
    }
}

#[test]
fn without_the_choice_a_judge_gets_what_it_always_got_and_later_it_is_too_late() {
    let root = Directory::new();
    let (mut host, _reviewer) = create(&root);
    host.enable_file_source(host.revision(), policy()).unwrap();
    let capture = observe(&root, &mut host, 4, 1);
    let attempt = admitted(submit(&mut host, 1, b"cp weights /srv/new", &capture));
    let inputs = host.judge_inputs(attempt, &capture).unwrap();
    assert_eq!(
        inputs,
        capture
            .inputs_for(inputs.action(), &profile().committee)
            .unwrap()
    );
    for member in MEMBERS {
        let input = inputs.views()[member].actual_input();
        assert_eq!(HelperReading::of(input, member).unwrap().earlier, None);
    }
    let revision = host.revision();
    assert_eq!(
        host.enable_judge_memory(revision, EarlierRule::All),
        Err(JournalError::Contract(Error::WrongState))
    );
    assert_eq!((host.revision(), host.judge_memory()), (revision, None));
    review(&mut host, attempt, &inputs, &capture, Verdict::Allow);
}
