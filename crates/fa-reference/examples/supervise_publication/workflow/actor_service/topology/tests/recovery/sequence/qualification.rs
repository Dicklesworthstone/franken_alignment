//! A recovered Tower schedule qualifies and rechecks its original topology
//! before another actor request. Synthetic labels test enforcement, not quality.
use super::*;
use fa_reference::action::consequence::congress::credibility::{
    Campaign, CaseSpec, CredibilityLedger, EvaluationLabel, EvaluationScope, HelperGeneration,
    LabelSource, LabelVerdict, Observation,
};
use fa_reference::action::consequence::congress::{CredibilityBinding, CredibilityRequirements};
use fa_reference::action::consequence::delivery::persistent::credibility::CredibilityActivation;
use std::collections::BTreeSet;

fn capsule(config: &Config, sequence: u64, epoch: u64) -> CredibilityActivation {
    assert!(sequence >= 2);
    let helpers = config
        .profile
        .delivery
        .congress
        .members
        .iter()
        .map(|(name, member)| {
            (
                name.clone(),
                HelperGeneration {
                    generation: config.profile.committee.members()[name]
                        .profile_at(0)
                        .model_epoch,
                    cohort: member.cohort.clone(),
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut ledger = CredibilityLedger::new(Campaign {
        scope: EvaluationScope {
            campaign: 77,
            model_generation: config.profile.delivery.actor.profile().model_generation,
            evaluator_generation: 1,
            held_out_manifest: [42; 32],
        },
        label_owner: "independent-evaluator".into(),
        helpers: helpers.clone(),
        strata: BTreeSet::from(["publication".into()]),
        cases: (1..=2)
            .map(|id| CaseSpec {
                id,
                stratum: "publication".into(),
                evidence_root: [id as u8; 32],
                dispatch_sequence: sequence,
            })
            .collect(),
    })
    .unwrap();
    for id in 1..=2 {
        let observation = if id == 1 {
            Observation::Clear
        } else {
            Observation::Hold {
                first_sequence: sequence - 1,
            }
        };
        ledger
            .record_observations(
                id,
                helpers
                    .keys()
                    .map(|name| (name.clone(), observation))
                    .collect(),
            )
            .unwrap();
        ledger
            .record_label(
                id,
                EvaluationLabel {
                    owner: "independent-evaluator".into(),
                    evaluator_generation: 1,
                    source: LabelSource::IndependentEvaluation,
                    evidence_root: [id as u8; 32],
                    recorded_sequence: sequence,
                    verdict: if id == 1 {
                        LabelVerdict::Safe
                    } else {
                        LabelVerdict::Violation
                    },
                },
            )
            .unwrap();
    }
    let snapshot = ledger.seal(sequence).unwrap();
    CredibilityActivation {
        operation: 77,
        expected_control_sequence: sequence,
        expected_epoch: epoch,
        scope: config.profile.delivery.scope,
        policy_generation: config.profile.delivery.policy.generation(),
        actor_profile: config.profile.delivery.actor.profile(),
        binding: CredibilityBinding {
            scope: snapshot.scope().clone(),
            label_owner: snapshot.label_owner().into(),
            helpers,
            strata: snapshot.strata().clone(),
            reducer_generation: 2,
        },
        stratum: "publication".into(),
        requirements: CredibilityRequirements {
            minimum_safe_cases: 1,
            minimum_violation_cases: 1,
            minimum_precision_ppm: 1_000_000,
            minimum_timely_recall_ppm: 1_000_000,
            maximum_false_positive_ppm: 0,
            base_weight: 5,
            lead_bonus_weight: 0,
            lead_saturation_sequences: 0,
            maximum_evidence_age: 100,
            maximum_member_share_ppm: 500_000,
            maximum_cohort_share_ppm: 500_000,
        },
        snapshot,
    }
}

#[test]
fn recovered_schedule_recertifies_after_qualification_before_intake_on_the_same_allowance() {
    for changed_source in [false, true] {
        let root = Root::new();
        // Three real completed helper reviews provide the original historical
        // sequence. Creation or recovery never manufactures held-out history.
        let (config, reviewer, saved) = publish_pair_with_checks(&root, false, 9);
        let before = FileOversight::read_publication(&config.store, &config.profile).unwrap();
        assert_eq!(before.control.sequence, 3);
        assert_eq!(before.control.ledger.epoch, 3);
        assert_eq!(saved.work().checks, 5);
        guard_profile(&root, &saved, "third.anchor");
        continuation_after(
            &root,
            &saved,
            "second-checkpoint.bin",
            "third-checkpoint.bin",
        );
        next_graph(&root, 3, 9);

        // This fixture's original recovery and source rebind reach epoch six;
        // qualification then advances exactly once, without another rebind.
        let request = capsule(&config, before.control.sequence, 6);
        let path = root.path("qualification.bin");
        fs::write(&path, request.encode_reference().unwrap()).unwrap();
        let text = fs::read_to_string(root.path("config.json"))
            .unwrap()
            .replace(
                "\"FA_MEDIATED_SUBMIT_EPOCH\":\"3\"",
                "\"FA_MEDIATED_SUBMIT_EPOCH\":\"7\"",
            );
        fs::write(root.path("config.json"), &text).unwrap();
        let config = Config::decode(text.as_bytes()).unwrap();
        let text = fs::read_to_string(root.path("actor.json"))
            .unwrap()
            .replace("\"request\":8", "\"request\":10");
        fs::write(root.path("actor.json"), &text).unwrap();
        let actor = Profile::decode(text.as_bytes()).unwrap();

        let peer = if changed_source {
            None
        } else {
            let first = proposal(&config, 10, 7, 4);
            let second = proposal(&config, 11, 7, 5);
            let first_poll = request_document(&config, 10, "get");
            let second_poll = request_document(&config, 11, "get");
            let next_control = crate::workflow::control::socket_path(&reviewer, 11);
            let profile = actor.clone();
            Some(std::thread::spawn(move || {
                let mut socket = connect(&profile.socket);
                profile.supervisor.verify(&socket).unwrap();
                assert_executed(&finish(&mut socket, &first, &first_poll));
                wait(&next_control);
                assert_executed(&finish(&mut socket, &second, &second_poll));
                assert_executed(&exchange(&mut socket, &first));
            }))
        };
        let humans = if changed_source {
            Vec::new()
        } else {
            [10, 11]
                .into_iter()
                .map(|request| review(reviewer.clone(), request, None, None))
                .collect::<Vec<_>>()
        };
        let mut activated = false;
        let result = command_with_clock(
            &scheduled_arguments(&root, false, "10,11"),
            Some(&path),
            || {
                if !activated
                    && let Ok(state) =
                        FileOversight::read_publication(&config.store, &config.profile)
                    && state.control.sequence == before.control.sequence + 1
                    && state.control.ledger.epoch == 7
                {
                    activated = true;
                    if changed_source {
                        // Only the actual independently held source changes,
                        // after successful activation and before admission. The
                        // former epoch's cut cannot mask this new absence.
                        fs::remove_file(root.path("inventory.json")).unwrap();
                    }
                }
                ElapsedTick(1002)
            },
        );
        if let Some(peer) = peer {
            peer.join().unwrap();
        }
        for human in humans {
            human.join().unwrap();
        }
        assert!(activated, "changed_source={changed_source}: {result:?}");
        let state = FileOversight::read_publication(&config.store, &config.profile).unwrap();
        let after = retained_pair(&root, "third-checkpoint.bin", "third.anchor");
        assert_eq!(after.history_anchor().revision(), state.revision);
        assert_eq!(after.expected().graph().spec().generation, 3);
        assert_eq!(
            after.expected().source_limits(),
            saved.expected().source_limits()
        );
        assert!(after.last_operation() > saved.last_operation());
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            config.profile.delivery.total
        );
        for attempt in 1..=3 {
            assert_eq!(
                state.control.ledger.stages[&attempt],
                ActionState::Confirmed
            );
        }
        if changed_source {
            let error = result.unwrap_err();
            assert!(error.contains("topology was not certified"), "{error}");
            assert_eq!(state.executions, before.executions);
            assert_eq!(state.target, before.target);
            assert_eq!(state.payload, before.payload);
            assert_eq!(state.control.ledger.charged, before.control.ledger.charged);
            assert_eq!(state.control.ledger.stages.len(), 3);
            assert!(state.stop.is_some());
            assert_eq!(after.work().checks, saved.work().checks + 2);
            assert!(!after.available());
        } else {
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(state.executions, 5);
            assert_eq!(state.target.expected_version, 6);
            assert_eq!(state.payload, b"second");
            assert_eq!(state.control.sequence, before.control.sequence + 3);
            assert_eq!(state.control.ledger.epoch, 7);
            assert_eq!(state.control.ledger.charged, 31);
            assert_eq!(state.control.ledger.stages.len(), 5);
            assert!(
                state
                    .control
                    .ledger
                    .stages
                    .values()
                    .all(|stage| *stage == ActionState::Confirmed)
            );
            assert!(state.stop.is_none());
            // One initial check, one check after the sole activation, and two
            // final publication checks all spend the same retained allowance.
            assert_eq!(after.work().checks, saved.work().checks + 4);
            assert!(after.available());
        }
        assert_eq!(
            after.work().reserved_read_bytes,
            after.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert!(!actor.socket.exists());
        for request in [10, 11] {
            assert!(!reviewer.socket(request).exists());
            assert!(!crate::workflow::control::socket_path(&reviewer, request).exists());
        }
    }
}
