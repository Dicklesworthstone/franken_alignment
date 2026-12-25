//! A real original reset starts a resident suffix, without replacing the owner,
//! the confirmed prefix, independently held history or the human effect keys.
use super::super::super as native;
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::anchored::{
    FileHistoryAnchor, MAX_HISTORY_ANCHOR_BYTES,
};
use std::{fs, io::Cursor, path::Path};

#[path = "stream_reset/fixture.rs"]
mod reset_fixture;
use reset_fixture::*;
#[path = "stream_reset/evaluated.rs"]
mod evaluated;
#[path = "stream_reset/precheck.rs"]
mod precheck;

fn suffix(root: &Root, config: &Config) -> (Vec<Entry>, PeerProfile) {
    let (actor, reviewer) = profiles(root, config);
    let mut message = inputs(root, config);
    message.generation = 9;
    let mut finish = recipe::load(
        &root.0.join("recipe.json"),
        config.profile.delivery.scope.tenant,
        config.profile.delivery.limits.bytes,
    )
    .unwrap();
    finish.generation = 9;
    let entries = [
        (92, message, Release::Message),
        (93, finish, Release::Finish),
    ]
    .into_iter()
    .map(|(request, inputs, release)| {
        let mut actor = actor.clone();
        actor.request = request;
        actor.socket = root.0.join(format!("reset-suffix-{request}.sock"));
        Entry {
            actor,
            inputs,
            release,
            precheck: None,
        }
    })
    .collect();
    (entries, reviewer)
}

fn history(
    config: &Config,
    entries: &[Entry],
    reviewer: &PeerProfile,
    operator: &operator::Selection,
    input: &Path,
    output: &Path,
) -> anchors::Selection {
    let args = [
        "serve-native-generated".to_owned(),
        "config".into(),
        "sequence".into(),
        "reviewer".into(),
        "--history-anchor".into(),
        input.display().to_string(),
        "--retain-history-anchor".into(),
        output.display().to_string(),
    ];
    anchors::take_options(&args)
        .unwrap()
        .1
        .admit_mode(
            config,
            &entries
                .iter()
                .map(|entry| (&entry.actor, entry.precheck.as_ref()))
                .collect::<Vec<_>>(),
            reviewer,
            Some(operator),
            Mode::AfterStreamReset(CHECKPOINT),
            None,
        )
        .unwrap()
}

fn archive(path: &Path) -> FileHistoryAnchor {
    FileHistoryAnchor::read_trusted(
        &mut Cursor::new(fs::read(path).unwrap()),
        MAX_HISTORY_ANCHOR_BYTES,
    )
    .unwrap()
}

#[test]
fn reset_starts_one_resident_message_and_finish_but_never_bypasses_human_rejection() {
    for approve in [false, true] {
        let root = Root::new();
        let first = first_message(&root);
        let input = root.0.join("incident.anchor");
        let incident = incident(&root, false, &input);
        let original_anchor = fs::read(&input).unwrap();
        let mut config = configured_reset(&root);
        let (entries, reviewer) = suffix(&root, &config);
        let reader = Reader::new(&config, &entries[0]);
        let before = reader.publication();
        // One original recovery Fence, then one original successful reset.
        // Later handoffs must not fence again or refresh the selected policy.
        let epoch = before.control.ledger.epoch + 2;
        config.programs = fixture::native_programs_at_epoch(&root, epoch);
        let selected = selection(&root, &entries[0].actor, incident.draws);
        let output_anchor = root.0.join("resident.anchor");
        let history = history(
            &config,
            &entries,
            &reviewer,
            &selected,
            &input,
            &output_anchor,
        );
        let reset = operator_thread(selected.settings.clone(), entries[0].actor.scope, &incident);
        let mut output = Output::new(&entries);
        let actor_profiles = output.profiles.clone();
        let mut humans = Humans::new(
            &reviewer,
            &reader,
            [
                None,
                Some(if approve {
                    ReviewDecision::Approve
                } else {
                    ReviewDecision::Reject
                }),
                approve.then_some(ReviewDecision::Approve),
            ],
        );
        let mut retained_stop = false;
        let result = run_with_stream_reset(
            config,
            entries,
            &reviewer,
            None,
            (CHECKPOINT, &selected),
            &history,
            || {
                humans.poll();
                if humans.seen[2] {
                    // The original controller and its finite budgets survive
                    // the actor/reviewer handoff; a fresh Stop cannot appear.
                    assert!(crate::workflow::control::socket_path(&reviewer, 92).exists());
                    assert!(!crate::workflow::control::socket_path(&reviewer, 93).exists());
                    retained_stop = true;
                }
                ElapsedTick(3000)
            },
            &mut output,
        );
        assert_eq!(result.is_ok(), approve, "{result:?}");
        let reset = reset.join().unwrap();
        assert_eq!(
            number(
                &reset,
                &[
                    "result",
                    "value",
                    "knowledge",
                    "value",
                    "completion",
                    "control",
                    "incident_count"
                ]
            ),
            1
        );
        assert_eq!(output.documents.len(), if approve { 2 } else { 1 });
        assert!(
            output
                .documents
                .iter()
                .all(|document| !String::from_utf8_lossy(document).contains("token_ids"))
        );
        let replies = output.join();
        assert_eq!(
            replies.iter().filter(|reply| executed(reply)).count(),
            if approve { 2 } else { 0 }
        );
        if !approve {
            assert!(matches!(
                &replies[0].result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::CancelledBeforeDispatch,
                    ..
                })
            ));
        }
        assert_eq!(humans.seen[2], approve);
        assert_eq!(retained_stop, approve);
        let [None, Some(message), finished] = humans.join() else {
            panic!("only the selected resident suffix can acquire fresh human decisions")
        };
        let frame = ReleaseFrame::decode(&message.action().spec().payload).unwrap();
        assert_eq!(frame.prior_messages(), &["A"]);
        assert_eq!(frame.message(), Some("A"));
        assert_eq!(message.action().spec().policy_epoch, epoch);
        let mut charged = first.action().spec().units;
        if approve {
            charged += message.action().spec().units;
            let finished = finished.unwrap();
            let frame = ReleaseFrame::decode(&finished.action().spec().payload).unwrap();
            assert_eq!(frame.prior_messages(), &["A", "A"]);
            assert!(frame.message().is_none());
            assert_eq!(finished.action().spec().policy_epoch, epoch);
            assert_ne!(
                finished.action().spec().target,
                message.action().spec().target
            );
            charged += finished.action().spec().units;
        } else {
            assert!(finished.is_none());
        }
        let state = reader.stream();
        assert_eq!(state.confirmed.finished(), approve);
        assert_eq!(state.confirmed, state.published);
        assert_eq!(
            state.publication.payload,
            if approve {
                b"AA".to_vec()
            } else {
                b"A".to_vec()
            }
        );
        assert_eq!(state.publication.executions, if approve { 3 } else { 1 });
        assert_eq!(state.publication.control.ledger.epoch, epoch);
        assert_eq!(state.publication.control.ledger.charged, charged);
        assert_eq!(state.publication.control.ledger.reserved, 0);
        assert!(state.publication.stop.is_none());
        let progress = reader.progress(9);
        assert_eq!(progress.text.command().position(), 4);
        assert_eq!(progress.numerical.numerical.position, 8);
        assert!(
            progress
                .numerical
                .numerical
                .numerical
                .scalar_products()
                .unwrap()
                > incident.products
        );
        assert!(reader.progress(8).text.is_complete());
        reader.no_generation(10);
        assert_eq!(fs::read(&input).unwrap(), original_anchor);
        assert_eq!(
            archive(&output_anchor).revision(),
            state.publication.revision
        );
        assert!(archive(&output_anchor).revision() > archive(&input).revision());
        assert!(!selected.settings.socket.exists());
        closed(&actor_profiles, &reviewer);
    }
}

#[test]
fn pending_generation_or_recorded_future_request_refuses_the_whole_reset_suffix() {
    for pending in [true, false] {
        let root = Root::new();
        first_message(&root);
        let input = root.0.join("incident.anchor");
        let incident = incident(&root, pending, &input);
        let original_anchor = fs::read(&input).unwrap();
        let config = configured_reset(&root);
        let (mut entries, reviewer) = suffix(&root, &config);
        if !pending {
            // The first request and generation are unused. The later selected
            // Finish collides with the actual original Message, so scanning
            // only the first entry would reset and publish before discovering it.
            entries[1].actor.request = 91;
        }
        let reader = Reader::new(&config, &entries[0]);
        let before = reader.progress(8);
        let selected = selection(&root, &entries[0].actor, incident.draws);
        let output_anchor = root.0.join("refused.anchor");
        let history = history(
            &config,
            &entries,
            &reviewer,
            &selected,
            &input,
            &output_anchor,
        );
        let actor_profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        // Any attempt to consume the live source would now fail differently.
        fs::rename(
            root.0.join("evidence.json"),
            root.0.join("withheld-evidence.json"),
        )
        .unwrap();
        let mut output = Vec::new();
        let result = run_with_stream_reset(
            config,
            entries,
            &reviewer,
            None,
            (CHECKPOINT, &selected),
            &history,
            || ElapsedTick(3000),
            &mut output,
        );
        let error = result.unwrap_err();
        assert!(
            error.contains(if pending {
                "completed or cancelled"
            } else {
                "already recorded"
            }),
            "{error}"
        );
        assert!(output.is_empty());
        assert!(!selected.settings.socket.exists());
        let after = reader.progress(8);
        assert_eq!(after.text.command(), before.text.command());
        assert_eq!(
            after.text.generation_revision(),
            before.text.generation_revision()
        );
        assert_eq!(after.text.finish(), before.text.finish());
        assert_eq!(after.text.bytes(), before.text.bytes());
        assert_eq!(after.numerical.numerical, before.numerical.numerical);
        assert_eq!(after.publication.executions, 1);
        assert_eq!(after.publication.payload, before.publication.payload);
        assert_eq!(
            after.publication.control.ledger.charged,
            before.publication.control.ledger.charged
        );
        assert_eq!(
            after.publication.control.ledger.reserved,
            before.publication.control.ledger.reserved
        );
        assert_eq!(
            after.publication.control.ledger.epoch,
            before.publication.control.ledger.epoch + 1
        );
        assert!(matches!(
            FileOversight::read_decoder_reset(
                &reader.store,
                &reader.profile,
                &reader.decoder,
                OPERATION,
            ),
            Err(JournalError::Contract(Error::Missing))
        ));
        reader.no_generation(9);
        assert_eq!(fs::read(&input).unwrap(), original_anchor);
        assert_eq!(
            archive(&output_anchor).revision(),
            after.publication.revision
        );
        closed(&actor_profiles, &reviewer);
    }
}

#[test]
fn mismatched_reset_grant_is_rejected_before_opening_the_original_owner() {
    let root = Root::new();
    first_message(&root);
    let input = root.0.join("incident.anchor");
    let incident = incident(&root, false, &input);
    let config = configured_reset(&root);
    let (entries, reviewer) = suffix(&root, &config);
    let reader = Reader::new(&config, &entries[0]);
    let selected = selection(&root, &entries[0].actor, incident.draws);
    let output_anchor = root.0.join("wrong-checkpoint.anchor");
    let history = history(
        &config,
        &entries,
        &reviewer,
        &selected,
        &input,
        &output_anchor,
    );
    let canonical = fs::read(reader.store.join("delivery.bin")).unwrap();
    let before = reader.publication();
    let actor_profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    let mut output = Vec::new();
    let result = run_with_stream_reset(
        config,
        entries,
        &reviewer,
        None,
        (CHECKPOINT + 1, &selected),
        &history,
        || panic!("mismatched grant must be refused before any live clock"),
        &mut output,
    );
    assert!(
        result.is_err(),
        "the operator's original checkpoint grant must match the selected start"
    );
    assert!(output.is_empty());
    assert_eq!(
        fs::read(reader.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(reader.publication(), before);
    assert!(!output_anchor.exists());
    assert!(!selected.settings.socket.exists());
    reader.no_generation(9);
    closed(&actor_profiles, &reviewer);
}
