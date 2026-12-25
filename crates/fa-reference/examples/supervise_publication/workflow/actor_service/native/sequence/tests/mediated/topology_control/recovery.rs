use super::*;

pub(super) fn prefix(root: &Root) -> (Reader, PeerProfile, Vec<Entry>, Vec<ReviewPacket>) {
    let (mut config, mut entries, peers) = selected(root, true);
    config.profile.delivery.total = 4096;
    let reader = Reader::new(&config, &entries[0]);
    let mut remaining = entries.split_off(2);
    let custody = selection(root, &config, Mode::Create, true);
    let mut humans = Humans::new(&peers, &reader, [Some(ReviewDecision::Approve); 3]);
    let mut output = Output::new(&entries);
    mediated::run(
        config,
        entries,
        &peers,
        None,
        Mode::Create,
        &custody,
        || {
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    )
    .unwrap();
    let packets = humans.join().into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(packets.len(), 2);
    assert!(output.join().iter().all(executed));
    assert_eq!(reader.publication().executions, 2);
    assert_eq!(reader.publication().payload, b"AA");
    remaining[0].release = Release::Message;
    remaining[0].inputs.generation = 9;
    let mut actor = remaining[0].actor.clone();
    actor.request = 94;
    actor.socket = root.0.join("actor-94.sock");
    let mut inputs = recipe::load(
        &root.0.join("recipe.json"),
        reader.profile.delivery.scope.tenant,
        reader.profile.delivery.limits.bytes,
    )
    .unwrap();
    inputs.generation = 9;
    remaining.push(Entry {
        actor,
        inputs,
        release: Release::Finish,
        precheck: None,
    });
    (reader, peers, remaining, packets)
}

#[test]
fn independent_topology_recovery_controls_the_exact_noncampaign_owner_before_its_remaining_message()
{
    for (rebound, stale_precheck) in [(false, false), (true, false), (true, true)] {
        let root = Root::new();
        let (reader, peers, mut entries, original_packets) = prefix(&root);
        let original_source = checkpoint(&root, 1);
        let original = reader.progress(8);
        let original_state = reader.publication();
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let epoch = original_source.minimum().authority_epoch + 3 + u64::from(rebound);
        let disclosed_epoch = epoch - u64::from(stale_precheck);
        config.programs = fixture::native_programs_at_epoch(&root, epoch);
        exact::select(&root, &mut entries, disclosed_epoch);
        let (_custody, settings) = select_control(
            &root,
            &config,
            &entries[0].actor,
            mode,
            original.numerical.numerical.sampled_draws,
        );
        let args = command_arguments(&root, &config, &entries, mode, epoch);
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let actor = profiles[0].clone();
        let requests = profiles
            .iter()
            .map(|actor| actor.request)
            .collect::<Vec<_>>();
        let mut output = exact::CheckedOutput::new(&entries, &reader, &peers, disclosed_epoch);
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let human = (!stale_precheck)
            .then(|| tower::held_reviews(peers.clone(), requests.clone(), offered, decisions));
        let directory = root.0.clone();
        let store = reader.store.clone();
        let host_profile = reader.profile.clone();
        let retained_numerical = original.numerical.numerical.clone();
        let retained_state = original_state.clone();
        let source_epoch = original_source.minimum().authority_epoch;
        let source_checks = original_source.work().checks;
        let controller = thread::spawn(move || {
            let loaded = recipe::load(
                &directory.join("recipe.json"),
                host_profile.delivery.scope.tenant,
                host_profile.delivery.limits.bytes,
            )
            .unwrap();
            let observed = Reader {
                store,
                profile: host_profile,
                decoder: loaded.decoder,
                tokenizer: loaded.tokenizer,
                stream: loaded.stream,
            };
            let action = if rebound {
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                }
            } else {
                FileTopologyAction::Refresh
            };
            let (mut socket, command, before) = await_window(&settings, &actor, action);
            assert_eq!(
                (before.graph_generation, before.inventory_generation),
                (2, 2)
            );
            assert_eq!(before.authority_epoch, source_epoch + 3);
            assert_eq!(before.actor_revision, retained_numerical.actor_revision);
            assert_eq!(before.source_checks, source_checks + 1);
            assert_eq!(
                before.source_read_bytes,
                before.source_checks * TOPOLOGY_REFRESH_READ_BYTES
            );
            observed.no_generation(9);
            assert_eq!(observed.progress(8).numerical.numerical, retained_numerical);
            let current = observed.publication();
            assert_eq!(current.executions, retained_state.executions);
            assert_eq!(current.payload, retained_state.payload);
            assert_eq!(
                current.control.ledger.charged,
                retained_state.control.ledger.charged
            );
            if rebound {
                fs::write(directory.join("graph-2.json"), graph(3)).unwrap();
            }
            remove_successors(&directory);
            let completed = complete_control(&mut socket, &settings, &command, before, rebound);
            if stale_precheck {
                return before;
            }
            for (index, expected_request) in requests.into_iter().enumerate() {
                let (request, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
                assert_eq!(request, expected_request);
                assert_eq!(packet.action().spec().policy_epoch, epoch);
                assert_eq!(packet.policy_generation(), 1);
                assert_eq!(
                    observed.publication().executions,
                    retained_state.executions + index as u64
                );
                let canonical = fs::read(observed.store.join("delivery.bin")).unwrap();
                assert_eq!(
                    tower::exchange(&mut socket, &command, settings.response_bytes),
                    completed
                );
                assert_eq!(
                    fs::read(observed.store.join("delivery.bin")).unwrap(),
                    canonical
                );
                release.send(Some(ReviewDecision::Approve)).unwrap();
            }
            before
        });
        let result = profile::command_with_clock(&args, None, || ElapsedTick(1000), &mut output);
        let before = controller.join().unwrap();
        let packets = human.map(|human| human.join().unwrap()).unwrap_or_default();
        let replies = output.join();
        let state = reader.publication();
        let saved = checkpoint(&root, 2);
        assert_eq!(
            saved.expected().graph().spec().generation,
            2 + u64::from(rebound)
        );
        assert_eq!(
            saved.topology_bytes(),
            graph(2 + u64::from(rebound)).as_bytes()
        );
        assert_eq!(
            saved.work().checks,
            before.source_checks + if stale_precheck { 1 } else { 4 }
        );
        assert!(saved.work().checks <= 32);
        assert!(saved.work().checks > original_source.work().checks);
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            4096
        );
        if stale_precheck {
            assert!(result.unwrap_err().contains("epoch"));
            assert!(replies.is_empty() && packets.is_empty());
            reader.no_generation(9);
            assert_eq!(
                reader.progress(8).numerical.numerical,
                original.numerical.numerical
            );
            assert_eq!(state.executions, original_state.executions);
            assert_eq!(state.payload, original_state.payload);
            assert_eq!(
                state.control.ledger.charged,
                original_state.control.ledger.charged
            );
        } else {
            result.unwrap();
            assert_eq!(replies.len(), 2);
            assert!(replies.iter().all(executed));
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (4, b"AAA".as_slice())
            );
            assert_eq!(state.control.ledger.epoch, epoch);
            assert!(reader.stream().confirmed.finished());
            let continued = reader.progress(9);
            assert_eq!(
                continued.text.command().position(),
                original.numerical.numerical.position
            );
            assert_eq!(
                continued.numerical.numerical.position,
                original.numerical.numerical.position + 4
            );
            assert_eq!(
                continued.numerical.numerical.sampled_draws,
                original.numerical.numerical.sampled_draws + 2
            );
            let mut sessions = original_packets
                .iter()
                .map(|packet| packet.binding().session)
                .collect::<BTreeSet<_>>();
            let fresh_charge = packets
                .iter()
                .map(|packet| {
                    assert!(
                        sessions.insert(packet.binding().session),
                        "reused a prior human effect approval"
                    );
                    packet.action().spec().units
                })
                .sum::<u64>();
            assert_eq!(
                state.control.ledger.charged,
                original_state.control.ledger.charged + fresh_charge
            );
        }
        assert!(
            checkpoint(&root, 1) == original_source,
            "recovery replaced its original source checkpoint"
        );
        assert!(!root.0.join("governor.json").exists());
        assert!(!root.0.join("native-requirements.json").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(&profiles, &peers);
    }
}
