//! Actual original numerical work through finite, separately granted disclosure.
//! Small model fixtures exercise accounting and custody, not detector quality.
#![cfg(unix)]
#![forbid(unsafe_code)]

#[path = "support/restart_model.rs"]
mod learned;
#[path = "support/file_decoder.rs"]
mod native;

use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::MonitoredSampledStep;
use fa_reference::action::consequence::activation::monitor::decoder::{
    MonitoredStep, MonitoringStatus,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    monitoring::restart::KvRestartBudget,
    sampling::{
        SamplingPolicy, SamplingStart,
        monitored::{
            GenerationBudget, GenerationSpec, GenerationStatus, GenerationTelemetryBudget,
        },
    },
};
use fa_reference::action::consequence::activation::tensor::kv::model::MAX_MODEL_KV_VALUES;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, FileOversightProfile, containment::FileResetRequest,
    decoder::learned::FileLearnedConfig,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileActorSupervisor, FileCostResult, FileCostSnapshot, FileDecoderCost, FileLearnedCost,
    FileNumericalCost, FileSupervisorCostPort, MAX_COST_QUERIES,
};
use fa_reference::action::consequence::gate::{ReviewBinding, containment::ActorState};
use fa_reference::action::consequence::oversight::{
    actor::{ActorError, Knowledge, UnknownReason},
    decoder_monitoring::LearnedDecoderBindingLimits,
    learned_source::LearnedSourceConfig,
};
use std::collections::BTreeSet;

fn known(result: FileCostResult) -> FileCostSnapshot {
    match result.unwrap() {
        Knowledge::Known { value, basis } => {
            assert_eq!(value.basis(), basis);
            value
        }
        other => panic!("expected original acknowledged cost: {other:?}"),
    }
}

fn unknown(result: FileCostResult) {
    assert_eq!(
        result,
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        })
    );
}

fn decoder(value: &FileCostSnapshot) -> &FileDecoderCost {
    let Some(FileNumericalCost::Decoder(value)) = value.numerical() else {
        panic!("expected original native decoder counters");
    };
    value
}

fn learned_cost(value: &FileCostSnapshot) -> &FileLearnedCost {
    let Some(FileNumericalCost::Learned(value)) = value.numerical() else {
        panic!("expected original learned decoder counters");
    };
    value
}

fn read_unchanged(
    supervisor: &FileActorSupervisor<FileOversight>,
    root: &native::Directory,
    port: &FileSupervisorCostPort,
) -> FileCostSnapshot {
    let before = supervisor.host().unwrap().inspect();
    let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
    let value = known(port.cost());
    assert_eq!(supervisor.host().unwrap().inspect(), before);
    assert_eq!(
        std::fs::read(root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    assert_eq!(value.basis().journal_revision, before.revision);
    assert_eq!(value.basis().control_sequence, before.control.sequence);
    assert_eq!(value.basis().authority_epoch, before.control.ledger.epoch);
    assert_eq!(value.basis().recorded_at, before.control.ledger.elapsed);
    assert_eq!(value.basis().scope, native::profile().delivery.scope);
    value
}

fn reset_request(host: &FileOversight, operation: u64, actor_revision: u64) -> FileResetRequest {
    let original = host.inspect();
    FileResetRequest {
        operation,
        expected_control_sequence: original.control.sequence,
        expected_actor_revision: actor_revision,
        expected_authority_epoch: original.control.ledger.epoch,
        binding: ReviewBinding {
            round: 5000 + operation,
            evidence_root: [17; 32],
            reducer_generation: 1,
        },
        retained_targets: vec![original.target],
    }
}

fn learned_profile() -> FileOversightProfile {
    let mut profile = native::profile();
    let mut restart = profile.delivery.actor.profile();
    restart.model_generation = 3;
    restart.tokenizer_generation = 4;
    profile.delivery.actor = ActorState::new(restart, Vec::new(), vec![0], vec![0], 0).unwrap();
    profile
}

fn learned_recipe(mode: u8) -> (FileLearnedConfig, KvRestartBudget) {
    let model = learned::model();
    let policy = learned::policy(&model, mode, 1);
    let restart = KvRestartBudget {
        cache_values: MAX_MODEL_KV_VALUES,
        audit: policy.allowance(),
    };
    let source = LearnedSourceConfig {
        stream: 21,
        evaluation_origin: 201,
        monitor_generation: 31,
        spec: GenerationSpec::new(
            vec![0],
            3,
            BTreeSet::new(),
            SamplingStart {
                policy: SamplingPolicy::new(1, 1, 3, 0.8, 1, 1.0).unwrap(),
                stream: 71,
                seed: 173,
            },
        )
        .unwrap(),
        policy,
        budget: GenerationBudget::default(),
        telemetry: GenerationTelemetryBudget::default(),
    };
    (
        FileLearnedConfig::new(model, source, LearnedDecoderBindingLimits::default()).unwrap(),
        restart,
    )
}

fn create_learned(
    root: &native::Directory,
    mode: u8,
) -> (FileOversight, FileLearnedConfig, KvRestartBudget) {
    let (recipe, budget) = learned_recipe(mode);
    let (mut host, _) = FileOversight::create(root.store(), learned_profile()).unwrap();
    host.enable_learned_generation(host.revision(), recipe.clone())
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    (host, recipe, budget)
}

fn learned_step(host: &mut FileOversight) {
    let original = host.learned_generation_inspection().unwrap().numerical;
    host.advance_learned_generation(host.revision(), original.actor_revision, original.position)
        .unwrap()
        .unwrap();
}

#[test]
fn missing_numerical_source_is_distinct_from_a_real_zero_work_source() {
    let root = native::Directory::new();
    let (host, _) = FileOversight::create(root.store(), native::profile()).unwrap();
    let (_, mut supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(2).unwrap();
    let missing = read_unchanged(&supervisor, &root, &port);
    assert!(missing.numerical().is_none());
    {
        let mut host = supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.enable_decoder(revision, native::configuration(3.0))
            .unwrap();
    }
    let installed = read_unchanged(&supervisor, &root, &port);
    let measured = decoder(&installed);
    assert_eq!(measured.numerical().tokens, 0);
    assert_eq!(measured.monitoring().frame_reviews, 0);
    assert!(measured.cache_bytes() > 0);
    assert!(measured.sampler_bytes() > 0);
    assert!(missing.numerical().is_none());
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn actual_native_generation_and_a_hold_preserve_original_logical_work_without_new_effects() {
    for threshold in [3.0, 1.5] {
        let root = native::Directory::new();
        let (mut host, _, _) = native::create_decoder(&root, threshold);
        assert!(matches!(
            native::forced(&mut host, 0),
            MonitoredStep::Released(_)
        ));
        let (_, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor.cost_port(2).unwrap();
        let first = read_unchanged(&supervisor, &root, &port);
        assert_eq!(decoder(&first).numerical().tokens, 1);
        let result = native::sampled(&mut supervisor.host_mut().unwrap());
        assert_eq!(
            matches!(result, MonitoredSampledStep::Held(_)),
            threshold < 2.0
        );
        let second = read_unchanged(&supervisor, &root, &port);
        let measured = decoder(&second);
        let original = supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .numerical;
        assert_eq!(measured.actor_revision(), original.actor_revision);
        assert_eq!(measured.position(), original.position);
        assert_eq!(measured.sampled_draws(), 1);
        assert_eq!(measured.numerical(), original.numerical);
        assert_eq!(measured.monitoring(), original.monitoring);
        assert_eq!(measured.cache_bytes(), original.cache_bytes);
        assert_eq!(measured.sampler_bytes(), original.sampler_bytes);
        assert!(measured.numerical().matrix_products > decoder(&first).numerical().matrix_products);
        assert_eq!(measured.numerical().tokens, 2);
        assert_eq!(supervisor.host().unwrap().inspect().executions, 0);
        assert_eq!(
            supervisor.host().unwrap().inspect().control.ledger.charged,
            0
        );
        assert_eq!(grant.remaining_queries(), 0);
    }
}

#[test]
fn native_checkpoint_reset_rewinds_positions_but_never_erases_spent_work() {
    let root = native::Directory::new();
    let (mut host, _, _) = native::create_decoder(&root, 1.5);
    assert!(matches!(
        native::forced(&mut host, 0),
        MonitoredStep::Released(_)
    ));
    let original = host.decoder_inspection().unwrap().numerical;
    let saved = host
        .capture_decoder_checkpoint(
            host.revision(),
            7,
            original.actor_revision,
            host.inspect().control.ledger.epoch,
        )
        .unwrap();
    let (_, mut supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(3).unwrap();
    assert!(matches!(
        native::sampled(&mut supervisor.host_mut().unwrap()),
        MonitoredSampledStep::Held(_)
    ));
    let held = read_unchanged(&supervisor, &root, &port);
    let receipt = {
        let mut host = supervisor.host_mut().unwrap();
        let state = host.decoder_inspection().unwrap().numerical;
        let request = reset_request(&host, 1, state.actor_revision);
        let revision = host.revision();
        host.reset_decoder_checkpoint(revision, &saved, request, native::budget())
            .unwrap()
            .unwrap()
    };
    assert!(receipt.control.restored);
    let reset = read_unchanged(&supervisor, &root, &port);
    assert_eq!(decoder(&reset).position(), original.position);
    assert_eq!(decoder(&reset).sampled_draws(), original.sampled_draws);
    assert_eq!(
        decoder(&reset).numerical().tokens,
        decoder(&held).numerical().tokens + receipt.replay_numerical.tokens
    );
    assert_eq!(decoder(&reset).monitoring(), receipt.monitoring);
    assert!(decoder(&reset).monitoring().frame_reviews > decoder(&held).monitoring().frame_reviews);
    assert_eq!(
        supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .numerical
            .status,
        MonitoringStatus::Ready
    );
    assert!(matches!(
        native::sampled(&mut supervisor.host_mut().unwrap()),
        MonitoredSampledStep::Held(_)
    ));
    let held_again = read_unchanged(&supervisor, &root, &port);
    assert!(decoder(&held_again).numerical().tokens > decoder(&reset).numerical().tokens);
    assert_eq!(decoder(&held).sampled_draws(), 1);
    assert_eq!(grant.remaining_queries(), 0);
    assert_eq!(supervisor.host().unwrap().inspect().executions, 0);
}

#[test]
fn actual_learned_generation_and_held_work_are_read_without_sampling_or_exposing_state() {
    for mode in [0, 2] {
        let root = native::Directory::new();
        let (host, _, _) = create_learned(&root, mode);
        let (_, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor.cost_port(2).unwrap();
        let initial = read_unchanged(&supervisor, &root, &port);
        assert_eq!(learned_cost(&initial).cumulative_work().admitted_tokens, 0);
        for _ in 0..8 {
            if !supervisor
                .host()
                .unwrap()
                .learned_generation_inspection()
                .unwrap()
                .numerical
                .status
                .is_active()
            {
                break;
            }
            learned_step(&mut supervisor.host_mut().unwrap());
        }
        let before = supervisor
            .host()
            .unwrap()
            .learned_generation_inspection()
            .unwrap();
        assert!(!before.numerical.status.is_active());
        assert_eq!(
            matches!(before.numerical.status, GenerationStatus::Held(_)),
            mode == 2
        );
        let captured = read_unchanged(&supervisor, &root, &port);
        let measured = learned_cost(&captured);
        assert_eq!(
            supervisor
                .host()
                .unwrap()
                .learned_generation_inspection()
                .unwrap(),
            before
        );
        assert_eq!(measured.actor_revision(), before.numerical.actor_revision);
        assert_eq!(measured.position(), before.numerical.position);
        assert_eq!(measured.sampled_draws(), before.numerical.sampled_draws);
        assert_eq!(measured.work(), before.numerical.work);
        assert_eq!(measured.telemetry(), before.numerical.telemetry);
        assert_eq!(measured.cumulative_work(), before.numerical.cumulative_work);
        assert_eq!(
            measured.cumulative_telemetry(),
            before.numerical.cumulative_telemetry
        );
        assert_eq!(measured.cache_bytes(), before.numerical.cache_bytes);
        assert_eq!(measured.sampler_bytes(), before.numerical.sampler_bytes);
        assert!(measured.cumulative_work().admitted_tokens > 0);
        assert!(measured.cumulative_work().reserved_decoder_products > 0);
        assert!(measured.cumulative_telemetry().compression_source_values > 0);
        assert_eq!(supervisor.host().unwrap().inspect().executions, 0);
        assert_eq!(grant.remaining_queries(), 0);
    }
}

#[test]
fn learned_checkpoint_reset_keeps_cumulative_work_separate_from_the_restored_timeline() {
    let root = native::Directory::new();
    let (mut host, _, budget) = create_learned(&root, 0);
    learned_step(&mut host);
    let original = host.learned_generation_inspection().unwrap().numerical;
    let saved = host
        .capture_learned_checkpoint(
            host.revision(),
            7,
            original.actor_revision,
            host.inspect().control.ledger.epoch,
        )
        .unwrap();
    learned_step(&mut host);
    let (_, mut supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(3).unwrap();
    let advanced = read_unchanged(&supervisor, &root, &port);
    {
        let mut host = supervisor.host_mut().unwrap();
        let current = host.learned_generation_inspection().unwrap().numerical;
        let request = reset_request(&host, 1, current.actor_revision);
        let revision = host.revision();
        let reset = host
            .reset_learned_checkpoint(revision, &saved, request, budget)
            .unwrap()
            .unwrap();
        assert!(reset.control.restored);
    }
    let restored = read_unchanged(&supervisor, &root, &port);
    let measured = learned_cost(&restored);
    assert_eq!(measured.position(), original.position);
    assert_eq!(measured.sampled_draws(), original.sampled_draws);
    assert_eq!(measured.work(), original.work);
    assert_eq!(
        measured.cumulative_work(),
        learned_cost(&advanced).cumulative_work()
    );
    assert!(
        measured.cumulative_telemetry().source_check_values
            > learned_cost(&advanced)
                .cumulative_telemetry()
                .source_check_values
    );
    assert!(measured.work().admitted_tokens < measured.cumulative_work().admitted_tokens);
    learned_step(&mut supervisor.host_mut().unwrap());
    let continued = read_unchanged(&supervisor, &root, &port);
    assert!(
        learned_cost(&continued).cumulative_work().admitted_tokens
            > learned_cost(&advanced).cumulative_work().admitted_tokens
    );
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn shared_queries_revocation_and_limits_cannot_be_bypassed_by_cloning() {
    let root = native::Directory::new();
    let (host, _, _) = native::create_decoder(&root, 3.0);
    let (_, supervisor) = host.into_actor_gateway();
    assert!(matches!(
        supervisor.cost_port(0),
        Err(JournalError::Contract(Error::InvalidInput))
    ));
    assert!(matches!(
        supervisor.cost_port(MAX_COST_QUERIES + 1),
        Err(JournalError::Contract(Error::Limit))
    ));
    let (_, maximum) = supervisor.cost_port(MAX_COST_QUERIES).unwrap();
    assert_eq!(maximum.remaining_queries(), MAX_COST_QUERIES);
    let (port, grant) = supervisor.cost_port(2).unwrap();
    let clone = port.clone();
    known(port.cost());
    known(clone.cost());
    assert_eq!(grant.remaining_queries(), 0);
    assert_eq!(port.cost(), Err(ActorError::Capacity));
    assert_eq!(clone.clone().cost(), Err(ActorError::Capacity));
    let (port, grant) = supervisor.cost_port(2).unwrap();
    known(port.cost());
    grant.revoke();
    assert_eq!(
        port.cost(),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_cost"
        })
    );
    assert_eq!(
        port.clone().cost(),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_cost"
        })
    );
    let (port, grant) = supervisor.cost_port(1).unwrap();
    drop(grant);
    assert_eq!(
        port.cost(),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_cost"
        })
    );
}

#[test]
fn lost_borrowed_faulted_or_recovered_owners_never_fall_back_to_cached_costs() {
    for faulted in [false, true] {
        let root = native::Directory::new();
        let (host, _, config) = native::create_decoder(&root, 3.0);
        let (_, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor.cost_port(3).unwrap();
        known(port.cost());
        {
            let mut host = supervisor.host_mut().unwrap();
            unknown(port.cost());
            assert_eq!(grant.remaining_queries(), 2);
            if faulted {
                std::fs::write(root.store().join("delivery.pending"), b"occupied stage").unwrap();
            }
            let revision = host.revision();
            assert_eq!(
                host.observe_time(revision, ElapsedTick(2)).is_err(),
                faulted
            );
        }
        if faulted {
            unknown(port.cost());
            assert_eq!(grant.remaining_queries(), 2);
            assert!(matches!(
                supervisor.cost_port(1),
                Err(JournalError::Unavailable)
            ));
        } else {
            assert_eq!(known(port.cost()).basis().recorded_at, Some(ElapsedTick(2)));
        }
        let remaining = grant.remaining_queries();
        let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
        drop(supervisor);
        unknown(port.cost());
        assert_eq!(
            std::fs::read(root.store().join("delivery.bin")).unwrap(),
            bytes
        );
        // Weak disclosure custody cannot keep the original writer lock alive.
        let (host, _) =
            FileOversight::open_with_decoder(root.store(), native::profile(), &config).unwrap();
        let (_, reopened) = host.into_actor_gateway();
        unknown(port.cost());
        let (fresh, _custody) = reopened.cost_port(1).unwrap();
        assert!(known(fresh.cost()).numerical().is_some());
        assert_eq!(grant.remaining_queries(), remaining);
    }
}

#[test]
fn replacing_the_host_even_with_equal_scope_cannot_impersonate_original_costs() {
    let root = native::Directory::new();
    let foreign_root = native::Directory::new();
    let (mut host, _, _) = native::create_decoder(&root, 3.0);
    native::forced(&mut host, 0);
    let (_, mut supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(2).unwrap();
    let before = known(port.cost());
    let (foreign, _, _) = native::create_decoder(&foreign_root, 3.0);
    let original = {
        let mut slot = supervisor.host_mut().unwrap();
        std::mem::replace(&mut *slot, foreign)
    };
    assert_eq!(
        original
            .decoder_inspection()
            .unwrap()
            .numerical
            .numerical
            .tokens,
        1
    );
    unknown(port.cost());
    assert_eq!(grant.remaining_queries(), 1);
    let foreign = {
        let mut slot = supervisor.host_mut().unwrap();
        std::mem::replace(&mut *slot, original)
    };
    assert_eq!(known(port.cost()), before);
    assert_eq!(grant.remaining_queries(), 0);
    drop(foreign);
}
