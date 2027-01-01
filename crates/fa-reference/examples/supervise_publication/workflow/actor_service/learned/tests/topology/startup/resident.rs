//! The resident service must retain the same pair before its first request and
//! then reuse the corrected original owner for both Message and Finish.
use super::*;
use crate::workflow::actor_service::learned::sequence as service;
use fa_reference::action::consequence::delivery::stream::ReleaseFrame;

fn entries(
    root: &Root,
    config: &Config,
    input: &Archives,
    output: &Archives,
    generation: u64,
) -> (Vec<service::Entry>, [Profile; 2], PathBuf) {
    let (_, message) = load_recovery(root, config, 2, input, output, generation);
    let (last, finish) = native::next(root, config, 3);
    let mut actors = [
        peers::actor_profile(root, config, 2),
        peers::actor_profile(root, config, 3),
    ];
    for actor in &mut actors {
        actor.socket = root
            .0
            .join(format!("peers/resident-startup-{}.sock", actor.request));
    }
    let entries = vec![
        service::Entry {
            loaded: message,
            actor: actors[0].clone(),
            release: LearnedTextRelease::Message,
            precheck: None,
        },
        service::Entry {
            loaded: finish,
            actor: actors[1].clone(),
            release: LearnedTextRelease::Finish,
            precheck: None,
        },
    ];
    (entries, actors, last)
}

#[test]
fn resident_startup_retains_rebound_custody_for_corrected_message_and_finish_in_one_owner() {
    corrected_resident(true);
}

#[test]
fn resident_startup_without_a_next_topology_rebinds_nothing_and_its_retained_pair_starts_again() {
    corrected_resident(false);
}

/// With `rebound` the new topology is bound and the predecessor is wrong. Without
/// it the new topology is missing, so the start ends before anything is bound.
fn corrected_resident(rebound: bool) {
    for mode in [None, Some(false), Some(true)] {
        let root = Root::new();
        let (input, before) = first(&root, mode);
        let original = input.read();
        let original_history = fs::read(&input.history).unwrap();
        let original_source = fs::read(&input.source).unwrap();
        let output = Archives::named(&root, "resident-refused");
        if rebound {
            write_next(&root, 2);
        }
        let config = configured(&root);
        let (selected, _, last) = entries(&root, &config, &input, &output, 2);
        let reader = recipe::load(&last, &config, false).unwrap();
        let reviewers = fixture::peers(&root, &config);
        let parked = park_live_inputs(&root);
        let predecessor = if rebound { 999 } else { 1 };
        let result = service::run(
            config,
            selected,
            &reviewers,
            true,
            Some(predecessor),
            None,
            || ElapsedTick(1000),
        );
        let error = result
            .err()
            .expect("a wrong predecessor or a missing next topology must refuse the start");
        let cause = if rebound { "Missing" } else { "NotFound" };
        assert!(error.contains(cause), "{error}");
        assert!(!error.contains("retention failed"), "{error}");
        let after = observed(&configured(&root), &reader);
        assert_unchanged_effects(
            &before,
            &after,
            if rebound { 2 } else { 1 },
            if rebound { 3 } else { 2 },
        );
        assert_retained_cut(&output, &original, &after, rebound);
        assert_eq!(input.read(), original);
        assert_eq!(fs::read(&input.history).unwrap(), original_history);
        assert_eq!(fs::read(&input.source).unwrap(), original_source);
        for (path, _) in &parked {
            assert!(!path.exists());
        }
        assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);
        restore_live_inputs(parked);

        // A rebound startup already bound generation 2, so corrected recovery
        // selects generation 3. Otherwise generation 2 is still the next one.
        // Both preserve the spent source work and keep ONE owner through the two
        // remaining releases instead of replaying again.
        let next = if rebound { 3 } else { 2 };
        write_next(&root, next);

        // The Fence is newer than the first pair, and a rebound topology is newer, too.
        // The same start with that pair is refused before it changes anything.
        let canonical = root.0.join("store/delivery.bin");
        let recorded = fs::read(&canonical).unwrap();
        let stale_output = Archives::named(&root, "resident-stale");
        let config = configured(&root);
        let (selected, _, _) = entries(&root, &config, &input, &stale_output, next);
        let result = service::run(config, selected, &reviewers, true, Some(1), None, || {
            ElapsedTick(1000)
        });
        let error = result
            .err()
            .expect("the first pair must not hide the later Fence");
        let reason = if rebound {
            "give the history and the source checkpoint that it saved"
        } else {
            "journal advanced beyond the source checkpoint"
        };
        assert!(error.contains(reason), "{error}");
        assert_eq!(fs::read(&canonical).unwrap(), recorded);
        assert!(!stale_output.history.exists() && !stale_output.source.exists());
        assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);

        let final_pair = Archives::named(&root, "resident-completed");
        let config = configured(&root);
        let (selected, profiles, last) = entries(&root, &config, &output, &final_pair, next);
        let mut actors = [None, None];
        let mut humans = [None, None];
        let result = service::run(config, selected, &reviewers, true, Some(1), None, || {
            for index in 0..profiles.len() {
                let release = if index == 0 {
                    LearnedTextRelease::Message
                } else {
                    LearnedTextRelease::Finish
                };
                if profiles[index].socket.exists() && actors[index].is_none() {
                    actors[index] = Some(peers::actor(
                        profiles[index].clone(),
                        release,
                        ElapsedTick(50_000),
                        peers::Behavior::Observe,
                    ));
                }
                if reviewers.socket(profiles[index].request).exists() && humans[index].is_none() {
                    humans[index] = Some(peers::human(
                        reviewers.clone(),
                        profiles[index].request,
                        ReviewDecision::Approve,
                    ));
                }
            }
            ElapsedTick(1000)
        })
        .unwrap();
        assert!(result.failure.is_none(), "{:?}", result.failure);
        assert_eq!(result.cleanup_pending, 0);
        assert_eq!(result.responses.len(), 2);
        for (index, actor) in actors.into_iter().enumerate() {
            let response = actor
                .expect("every remaining release needs its original authenticated actor")
                .join()
                .unwrap();
            assert_eq!(response.result, result.responses[index].result);
            assert!(matches!(
                &response.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ));
        }
        let mut sessions = std::collections::BTreeSet::new();
        for (index, human) in humans.into_iter().enumerate() {
            let packet = human
                .expect("every remaining release requires fresh independent human review")
                .join()
                .unwrap();
            assert!(sessions.insert(packet.binding().session));
            assert_eq!(packet.views().len(), 2);
            let frame = ReleaseFrame::decode(&packet.action().spec().payload).unwrap();
            assert_eq!(frame.prior_messages(), vec!["A"; index + 1].as_slice());
            assert_eq!(frame.message(), if index == 0 { Some("A") } else { None });
        }
        let saved = final_pair.read();
        assert!(saved.work().checks >= original.work().checks + 4);
        assert_eq!(saved.expected().graph().spec().generation, next);
        let state = observed(&configured(&root), &reader);
        assert_eq!(
            state.control.ledger.epoch,
            after.control.ledger.epoch + if rebound { 3 } else { 2 },
            "the Fence withdraws a bound topology and revokes recovery, then rebind revokes once; the resident handoff cannot reopen"
        );
        assert_finished(&root, &last, &final_pair);
        assert_eq!(input.read(), original);
        assert_eq!(fs::read(&input.history).unwrap(), original_history);
        assert_eq!(fs::read(&input.source).unwrap(), original_source);
    }
}
