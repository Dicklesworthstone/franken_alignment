//! The first disclosure selects the reset successor; later releases retain
//! that same epoch and spend their own original exact-precheck allowances.
use super::*;

#[test]
fn reset_disclosures_use_the_selected_successor_for_message_and_retained_finish() {
    let root = Root::new();
    let first = first_message(&root);
    let input = root.0.join("incident.anchor");
    let incident = incident(&root, false, &input);
    let mut config = configured_reset(&root);
    let (mut entries, reviewer) = suffix(&root, &config);
    let reader = Reader::new(&config, &entries[0]);
    let epoch = reader.publication().control.ledger.epoch + 2;
    config.programs = fixture::native_programs_at_epoch(&root, epoch);
    let sockets = precheck_tests::select(&root, &mut entries, epoch);
    let selected = selection(&root, &entries[0].actor, incident.draws);
    let output_anchor = root.0.join("prechecked-resident.anchor");
    let history = history(
        &config,
        &entries,
        &reviewer,
        &selected,
        &input,
        &output_anchor,
    );
    let mut output = precheck_tests::CheckedOutput::live(&entries, &reader, &reviewer, epoch);
    let profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    let mut humans = Humans::new(
        &reviewer,
        &reader,
        [
            None,
            Some(ReviewDecision::Approve),
            Some(ReviewDecision::Approve),
        ],
    );
    let reset = operator_thread(selected.settings.clone(), entries[0].actor.scope, &incident);
    let result = run_with_stream_reset(
        config,
        entries,
        &reviewer,
        None,
        (CHECKPOINT, &selected),
        &history,
        || {
            humans.poll();
            crate::workflow::clock()
        },
        &mut output,
    );
    assert!(result.is_ok(), "{result:?}");
    reset.join().unwrap();
    // CheckedOutput queries each exact reference before submitting it to the
    // actor, verifies journal immutability and exhausts the one-query grant.
    assert_eq!(output.documents.len(), 2);
    assert!(output.join().iter().all(executed));
    let [None, Some(message), Some(finish)] = humans.join() else {
        panic!("both releases require their original independent human decisions")
    };
    assert_eq!(message.action().spec().policy_epoch, epoch);
    assert_eq!(finish.action().spec().policy_epoch, epoch);
    assert_ne!(message.binding().session, finish.binding().session);
    let state = reader.stream();
    assert!(state.confirmed.finished());
    assert_eq!(state.confirmed, state.published);
    assert_eq!(state.publication.payload, b"AA");
    assert_eq!(state.publication.executions, 3);
    assert_eq!(state.publication.control.ledger.epoch, epoch);
    assert_eq!(
        state.publication.control.ledger.charged,
        first.action().spec().units + message.action().spec().units + finish.action().spec().units
    );
    assert_eq!(state.publication.control.ledger.reserved, 0);
    assert_eq!(reader.progress(9).text.command().position(), 4);
    assert!(
        reader
            .progress(9)
            .numerical
            .numerical
            .numerical
            .scalar_products()
            .unwrap()
            > incident.products
    );
    assert_eq!(
        archive(&output_anchor).revision(),
        state.publication.revision
    );
    assert!(sockets.iter().flatten().all(|socket| !socket.exists()));
    closed(&profiles, &reviewer);
}

#[test]
fn current_or_skipped_precheck_epoch_refuses_before_reset_source_and_new_generation() {
    for successor in [0, 2] {
        let root = Root::new();
        first_message(&root);
        let input = root.0.join("incident.anchor");
        let incident = incident(&root, false, &input);
        let config = configured_reset(&root);
        let (mut entries, reviewer) = suffix(&root, &config);
        let reader = Reader::new(&config, &entries[0]);
        let before = reader.progress(8);
        let recovered_epoch = before.publication.control.ledger.epoch + 1;
        let sockets = precheck_tests::select(&root, &mut entries[..1], recovered_epoch + successor);
        let selected = selection(&root, &entries[0].actor, incident.draws);
        let output_anchor = root.0.join("refused-disclosure.anchor");
        let history = history(
            &config,
            &entries,
            &reviewer,
            &selected,
            &input,
            &output_anchor,
        );
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        fs::rename(
            root.0.join("evidence.json"),
            root.0.join("withheld-evidence.json"),
        )
        .unwrap();
        let mut output = Vec::new();
        let mut listener_seen = false;
        let result = run_with_stream_reset(
            config,
            entries,
            &reviewer,
            None,
            (CHECKPOINT, &selected),
            &history,
            || {
                listener_seen |= selected.settings.socket.exists()
                    || sockets.iter().flatten().any(|socket| socket.exists());
                ElapsedTick(3000)
            },
            &mut output,
        );
        assert!(
            result.as_ref().is_err_and(|error| {
                error.contains(
            "native stream-reset precheck requires the independently selected next authority epoch"
        )
            }),
            "{result:?}"
        );
        assert!(output.is_empty());
        assert!(!listener_seen);
        assert!(!selected.settings.socket.exists());
        assert!(sockets.iter().flatten().all(|socket| !socket.exists()));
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
        let after = reader.progress(8);
        assert_eq!(after.text.command(), before.text.command());
        assert_eq!(
            after.text.generation_revision(),
            before.text.generation_revision()
        );
        assert_eq!(after.numerical.numerical, before.numerical.numerical);
        assert_eq!(after.publication.control.ledger.epoch, recovered_epoch);
        assert_eq!(
            after.publication.control.sequence,
            before.publication.control.sequence
        );
        assert_eq!(
            after.publication.control.ledger.charged,
            before.publication.control.ledger.charged
        );
        assert_eq!(
            after.publication.control.ledger.reserved,
            before.publication.control.ledger.reserved
        );
        assert_eq!(after.publication.executions, before.publication.executions);
        assert_eq!(after.publication.payload, before.publication.payload);
        assert_eq!(
            archive(&output_anchor).revision(),
            after.publication.revision
        );
        closed(&profiles, &reviewer);
    }
}
