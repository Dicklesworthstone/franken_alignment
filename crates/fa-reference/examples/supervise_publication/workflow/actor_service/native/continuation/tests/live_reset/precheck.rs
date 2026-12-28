//! A reset selects the next exact disclosure; the disclosure grants no effect.
use super::*;
use crate::workflow::actor_service::precheck::Settings as PrecheckSettings;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FilePrecheckOutcome,
    precheck_wire::{
        PrecheckRequest, PrecheckWireError, PrecheckWireResponse, client::PrecheckPeerClient,
    },
};
use fa_reference::action::consequence::oversight::actor_transport::DriveBudget;
use std::{fs, path::Path};

fn disclosure(root: &Root, epoch: u64) -> exact_precheck::Selection {
    exact_precheck::Selection::new(PrecheckSettings::decode(format!(
        r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":"{}/reset-precheck.sock","expected_policy_epoch":{epoch},"disclosure_id":281,"query_limit":1,"exchange_limit":4,"candidate_limit":4,"connection_limit":4,"runtime_ms":15000}}"#,
        root.0.display(),
    ).as_bytes()).unwrap()).unwrap()
}

fn query(
    actor: &Profile,
    socket: &Path,
    proposal: ActorProposal,
    label: u64,
) -> PrecheckWireResponse {
    let epoch = proposal.expected_policy_epoch;
    let mut client = PrecheckPeerClient::connect(
        crate::test_directory::connect(socket),
        actor.supervisor,
        PrecheckRequest {
            query: label,
            proposal,
        },
        epoch,
    )
    .unwrap();
    let started = Instant::now();
    loop {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "post-reset native precheck timed out"
        );
        let progress = client.drive(DriveBudget::default()).unwrap();
        assert!(progress.status.failure.is_none(), "{:?}", progress.status);
        if let Some(response) = client.take_response() {
            return response;
        }
        assert!(
            !progress.status.closed(),
            "precheck closed without its original response"
        );
        pause(1);
    }
}

#[test]
fn native_reset_discloses_the_selected_successor_epoch_and_still_requires_fresh_human_approval() {
    for approve in [false, true] {
        let root = Root::new();
        let (first, response, first_packet) = first_message(&root, MAX_STREAM_RESET_REPLAY_EVENTS);
        assert!(first.is_ok(), "{first:?}");
        assert!(executed(&response));
        let incident = incident(&root, false);
        let mut config = configured_reset(&root);
        // The disclosure is independently selected BEFORE recovery. The opener
        // fences once and the acknowledged original reset advances once more.
        let expected_epoch = FileOversight::read_publication(&config.store, &config.profile)
            .unwrap()
            .control
            .ledger
            .epoch
            + 2;
        config.programs = fixture::native_programs_at_epoch(&root, expected_epoch);
        let mut native = inputs(&root, &config);
        native.generation = 9;
        let (mut peer, reviewer) = profiles(&root, &config);
        peer.request = 92;
        let reset = selection(&root, &peer, incident.draws);
        let selected = disclosure(&root, expected_epoch);
        let socket = selected.settings.socket_path().to_owned();
        let store = config.store.clone();
        let bootstrap = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let stream = native.stream;
        let reset_client = operator_thread(reset.settings.clone(), peer.scope, &incident);
        let (source_sender, source_receiver) = mpsc::channel::<Vec<u8>>();
        let (actor_sender, actor_receiver) = mpsc::channel();
        let actor_client = actor(peer.clone(), actor_receiver);
        let review = human(
            reviewer.clone(),
            peer.request,
            &config,
            if approve {
                ReviewDecision::Approve
            } else {
                ReviewDecision::Reject
            },
        );
        let observed_actor = peer.clone();
        let observed_socket = socket.clone();
        let journal = store.join("delivery.bin");
        let review_socket = reviewer.socket(peer.request);
        let observer = std::thread::spawn(move || {
            let document = source_receiver
                .recv_timeout(Duration::from_secs(20))
                .unwrap();
            let Command::Submit { proposal, .. } = decode_command(&document).unwrap() else {
                panic!("native reset output must be its source-only Submit reference");
            };
            assert_eq!(proposal.expected_policy_epoch, expected_epoch);
            assert_eq!(
                proposal.payload.len(),
                FileGeneratedTextActorPort::INTENT_BYTES
            );
            assert!(
                !review_socket.exists(),
                "disclosure must precede independent review"
            );
            let before = fs::read(&journal).unwrap();
            let response = query(&observed_actor, &observed_socket, proposal.clone(), 1);
            assert_eq!(response.query, Some(1));
            let Ok(Knowledge::Known { value, basis }) = response.result else {
                panic!("expected the selected original post-reset disclosure: {response:?}");
            };
            assert_eq!(value, FilePrecheckOutcome::PrecheckPassed);
            assert_eq!(
                (basis.query, basis.disclosure, basis.policy_epoch),
                (1, 281, expected_epoch)
            );
            assert_eq!(
                query(&observed_actor, &observed_socket, proposal, 2).result,
                Err(PrecheckWireError::Capacity),
                "a reconnect cannot refill the one selected disclosure query"
            );
            assert_eq!(
                fs::read(&journal).unwrap(),
                before,
                "precheck must not alter the reset, generation, source or authority"
            );
            assert!(
                !review_socket.exists(),
                "precheck cannot launch original human review"
            );
            actor_sender.send(document).unwrap();
        });
        let mut output = Output {
            bytes: Vec::new(),
            sender: Some(source_sender),
        };
        let outcome = serve_lifecycle_with_precheck(
            config,
            &peer,
            &reviewer,
            native,
            (
                true,
                None,
                None,
                finish::Intent::AfterStreamReset(CHECKPOINT),
            ),
            Some(&reset),
            Some(&selected),
            || ElapsedTick(3000),
            &mut output,
        );
        let receipt = reset_client.join().unwrap();
        observer.join().unwrap();
        let packet = review.join().unwrap();
        let response = actor_client.join().unwrap();
        assert!(outcome.is_ok(), "{outcome:?}");
        assert_eq!(executed(&response), approve);
        assert_eq!(
            number(
                &receipt,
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
        assert_eq!(packet.action().spec().policy_epoch, expected_epoch);
        let frame = ReleaseFrame::decode(&packet.action().spec().payload).unwrap();
        assert_eq!(frame.prior_messages(), &["A"]);
        assert_eq!(frame.message(), Some("A"));

        let image =
            FileOversight::read_decoder_text_progress(&store, &bootstrap, &decoder, &tokenizer, 9)
                .unwrap();
        assert_eq!(image.text.command().position(), 4);
        assert_eq!(image.numerical.numerical.position, 8);
        assert!(
            image
                .numerical
                .numerical
                .numerical
                .scalar_products()
                .unwrap()
                > incident.products
        );
        assert_eq!(image.publication.control.ledger.epoch, expected_epoch);
        assert_eq!(
            image.publication.control.ledger.charged,
            first_packet.action().spec().units
                + if approve {
                    packet.action().spec().units
                } else {
                    0
                }
        );
        assert_eq!(image.publication.control.ledger.reserved, 0);
        let reset_image =
            FileOversight::read_decoder_reset(&store, &bootstrap, &decoder, OPERATION).unwrap();
        let acknowledged = reset_image.result.unwrap();
        assert!(acknowledged.control.restored);
        assert_eq!(acknowledged.control.refunded_units, 0);
        let audience = FileOversight::read_stream_publication(&store, &bootstrap, stream).unwrap();
        assert_eq!(audience.confirmed, audience.published);
        assert_eq!(
            audience.confirmed.messages().collect::<Vec<_>>(),
            if approve { vec!["A", "A"] } else { vec!["A"] }
        );
        assert!(!socket.exists());
        assert!(!peer.socket.exists());
        assert!(!reviewer.socket(peer.request).exists());
        assert!(
            !String::from_utf8(output.bytes)
                .unwrap()
                .contains("token_ids")
        );
    }
}

#[test]
fn native_reset_rejects_stale_or_different_precheck_epoch_before_reset_or_new_inference() {
    // Relative to the recovered owner, zero is stale and two skips the single
    // selected reset. Neither profile can acquire a corrected disclosure.
    for successor in [0, 2] {
        let root = Root::new();
        let (first, response, _) = first_message(&root, MAX_STREAM_RESET_REPLAY_EVENTS);
        assert!(first.is_ok(), "{first:?}");
        assert!(executed(&response));
        let incident = incident(&root, false);
        let config = configured_reset(&root);
        let mut native = inputs(&root, &config);
        native.generation = 9;
        let (mut peer, reviewer) = profiles(&root, &config);
        peer.request = 92;
        let store = config.store.clone();
        let bootstrap = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let before =
            FileOversight::read_decoder_text_progress(&store, &bootstrap, &decoder, &tokenizer, 8)
                .unwrap();
        let recovered_epoch = before.publication.control.ledger.epoch + 1;
        let selected = disclosure(&root, recovered_epoch + successor);
        let reset = selection(&root, &peer, incident.draws);
        let socket = selected.settings.socket_path().to_owned();
        let mut output = Vec::new();
        let mut listener_seen = false;
        let outcome = serve_lifecycle_with_precheck(
            config,
            &peer,
            &reviewer,
            native,
            (
                true,
                None,
                None,
                finish::Intent::AfterStreamReset(CHECKPOINT),
            ),
            Some(&reset),
            Some(&selected),
            || {
                listener_seen |= socket.exists() || reset.settings.socket.exists();
                ElapsedTick(3000)
            },
            &mut output,
        );
        assert!(
            outcome.as_ref().is_err_and(|error| {
                error.contains(
            "native stream-reset precheck requires the independently selected next authority epoch"
        )
            }),
            "{outcome:?}"
        );
        assert!(output.is_empty());
        assert!(
            !listener_seen,
            "epoch refusal must precede reset/precheck listener startup"
        );
        assert!(!socket.exists());
        assert!(!reset.settings.socket.exists());
        assert!(!peer.socket.exists());
        assert!(!reviewer.socket(peer.request).exists());
        assert_eq!(
            FileOversight::read_decoder_reset(&store, &bootstrap, &decoder, OPERATION),
            Err(JournalError::Contract(Error::Missing)),
        );
        assert!(matches!(
            FileOversight::read_decoder_text_progress(&store, &bootstrap, &decoder, &tokenizer, 9),
            Err(JournalError::Contract(Error::Missing)),
        ));
        let after =
            FileOversight::read_decoder_text_progress(&store, &bootstrap, &decoder, &tokenizer, 8)
                .unwrap();
        assert_eq!(
            after.text.generation_revision(),
            before.text.generation_revision()
        );
        assert_eq!(
            after.numerical.numerical.position,
            before.numerical.numerical.position
        );
        assert_eq!(
            after.numerical.numerical.sampled_draws,
            before.numerical.numerical.sampled_draws
        );
        assert_eq!(
            after.numerical.numerical.numerical,
            before.numerical.numerical.numerical
        );
        assert!(after.numerical.paused);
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
    }
}
