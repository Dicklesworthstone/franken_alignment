//! Exact original numerical cost through a separately granted Tower read.
//! Accounting remains observation: no generation, effect or physical-cost claim.
#![cfg(unix)]
#![forbid(unsafe_code)]

#[path = "support/restart_model.rs"]
mod learned;
#[path = "support/file_decoder.rs"]
mod native;
#[path = "support/file_oversight_actor.rs"]
mod support;

use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::MonitoredSampledStep;
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    monitoring::restart::KvRestartBudget,
    sampling::{
        SamplingPolicy, SamplingStart,
        monitored::{GenerationBudget, GenerationSpec, GenerationTelemetryBudget},
    },
};
use fa_reference::action::consequence::activation::tensor::kv::model::MAX_MODEL_KV_VALUES;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, FileOversightProfile, containment::FileResetRequest,
    decoder::learned::FileLearnedConfig,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileCostSnapshot, FileNumericalCost, FileSupervisorCostGrant,
};
use fa_reference::action::consequence::gate::{ReviewBinding, containment::ActorState};
use fa_reference::action::consequence::oversight::{
    actor::{ActorError, Knowledge as NativeKnowledge, UnknownReason as NativeUnknownReason},
    decoder_monitoring::LearnedDecoderBindingLimits,
    learned_source::LearnedSourceConfig,
};
use fa_reference::address_resolver::{Address, CallerScope, Noun};
use fa_reference::knowledge_surface::KNOWLEDGE_JSON_LIMITS;
use fa_reference::observation_algebra::{Knowledge, UnknownReason};
use fa_reference::strict_json::{self, Json};
use fa_reference::tower::publication::{
    OperatorCapabilityKind, PublicationLimits, PublicationResponse, PublicationResult,
    PublicationTower,
};
use fa_reference::tower::{
    ReadArguments, ReasonCode, ResponseStatus, TowerAccess, TowerEncodingError, TowerInstallError,
    TowerRequest, Verb,
};
use std::collections::BTreeSet;
use support::{Port, Supervisor};

fn mount() -> Address {
    Address::new("1", Noun::Run, "3", Some(41)).unwrap()
}

fn access(operator: bool) -> TowerAccess {
    TowerAccess::new(
        CallerScope::full_tenant_access("1"),
        operator,
        Vec::new(),
        0,
    )
}

fn query() -> TowerRequest {
    TowerRequest::new("original-cost", mount(), Verb::Cost)
}

fn install(
    actor: Port,
    host: &Supervisor,
    queries: usize,
) -> (PublicationTower, FileSupervisorCostGrant) {
    let (port, grant) = host.cost_port(queries).unwrap();
    let mut tower =
        PublicationTower::new_control_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    tower.set_cost(Some(port)).unwrap();
    (tower, grant)
}

fn known(response: &PublicationResponse) -> &FileCostSnapshot {
    let PublicationResult::Cost(linked) = &response.result else {
        panic!("expected native cost: {response:?}");
    };
    let Ok(NativeKnowledge::Known { value, basis }) = linked.native() else {
        panic!("expected acknowledged cost: {response:?}");
    };
    assert_eq!(value.basis(), *basis);
    assert_eq!(linked.registration(), &mount());
    assert_eq!(response.envelope.reason_code, None);
    value
}

fn field<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, key| value.get(key).unwrap())
}

fn json(response: &PublicationResponse) -> Json {
    strict_json::parse(
        response.to_json().unwrap().as_bytes(),
        KNOWLEDGE_JSON_LIMITS,
    )
    .unwrap()
}

fn assert_unknown(value: &Json, reason: &str) {
    assert_eq!(field(value, &["state"]).as_str(), Some("unknown"));
    assert_eq!(field(value, &["reason"]).as_str(), Some(reason));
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
fn held_decoder_work_is_exact_and_reading_it_cannot_change_the_owner_or_publish() {
    let root = native::Directory::new();
    let (mut host, _, _) = native::create_decoder(&root, 1.5);
    native::forced(&mut host, 0);
    assert!(matches!(
        native::sampled(&mut host),
        MonitoredSampledStep::Held(_)
    ));
    let expected = host.decoder_inspection().unwrap().numerical;
    assert_eq!(expected.numerical.tokens, 2);
    let (actor, supervisor) = host.into_actor_gateway();
    let (mut tower, grant) = install(actor, &supervisor, 1);
    let before = supervisor.host().unwrap().inspect();
    let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
    let response = tower.dispatch(&access(true), query());
    let snapshot = known(&response);
    let Some(FileNumericalCost::Decoder(value)) = snapshot.numerical() else {
        panic!("original decoder");
    };
    assert_eq!(snapshot.basis().journal_revision, before.revision);
    assert_eq!(snapshot.basis().control_sequence, before.control.sequence);
    assert_eq!(
        snapshot.basis().authority_epoch,
        before.control.ledger.epoch
    );
    assert_eq!(snapshot.basis().recorded_at, before.control.ledger.elapsed);
    assert_eq!(value.actor_revision(), expected.actor_revision);
    assert_eq!(value.position(), expected.position);
    assert_eq!(value.sampled_draws(), expected.sampled_draws);
    assert_eq!(value.numerical(), expected.numerical);
    assert_eq!(value.monitoring(), expected.monitoring);
    assert_eq!(value.cache_bytes(), expected.cache_bytes);
    assert_eq!(value.sampler_bytes(), expected.sampler_bytes);

    let document = json(&response);
    assert_eq!(field(&document, &["result", "kind"]).as_str(), Some("cost"));
    let body = field(&document, &["result", "value"]);
    assert_eq!(field(body, &["schema"]).as_str(), Some("fa.cost/1"));
    assert_eq!(field(body, &["operation"]).as_str(), Some("cost"));
    assert_eq!(
        field(body, &["disclosure"]).as_str(),
        Some("recorded_logical_cost")
    );
    assert_eq!(field(body, &["effect_authority"]).as_bool(), Some(false));
    let knowledge = field(body, &["knowledge"]);
    let costs = field(knowledge, &["value"]);
    let numerical = field(costs, &["numerical"]);
    assert_eq!(field(numerical, &["basis"]), field(knowledge, &["basis"]));
    let measured = field(numerical, &["value"]);
    assert_eq!(field(measured, &["profile"]).as_str(), Some("decoder"));
    assert_eq!(
        field(measured, &["numerical", "tokens"]).as_str(),
        Some("2")
    );
    assert_eq!(field(measured, &["sampled_draws"]).as_str(), Some("1"));
    assert_eq!(
        field(measured, &["numerical_scope"]).as_str(),
        Some("cumulative_including_recovery")
    );
    assert_eq!(
        field(measured, &["monitoring_scope"]).as_str(),
        Some("cumulative_including_recovery")
    );
    for name in ["physical_latency", "currency", "control_overhead"] {
        assert_unknown(field(costs, &[name]), "not_observed");
    }
    for excluded in [
        "status", "logits", "tokens", "cache", "sampler", "verdict", "payload",
    ] {
        assert!(measured.get(excluded).is_none());
    }
    assert_eq!(supervisor.host().unwrap().inspect(), before);
    assert_eq!(
        supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .numerical,
        expected
    );
    assert_eq!(
        std::fs::read(root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    assert_eq!(before.executions, 0);
    assert_eq!(before.control.ledger.charged, 0);
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn learned_reset_serializes_active_and_cumulative_counters_as_distinct_original_scopes() {
    let root = native::Directory::new();
    let (mut host, _, budget) = create_learned(&root, 0);
    learned_step(&mut host);
    let prefix = host.learned_generation_inspection().unwrap().numerical;
    let saved = host
        .capture_learned_checkpoint(
            host.revision(),
            7,
            prefix.actor_revision,
            host.inspect().control.ledger.epoch,
        )
        .unwrap();
    learned_step(&mut host);
    let advanced = host.learned_generation_inspection().unwrap().numerical;
    let request = reset_request(&host, 1, advanced.actor_revision);
    let receipt = host
        .reset_learned_checkpoint(host.revision(), &saved, request, budget)
        .unwrap()
        .unwrap();
    assert!(receipt.control.restored);
    let expected = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!(expected.work, prefix.work);
    assert!(expected.work.admitted_tokens < expected.cumulative_work.admitted_tokens);
    assert!(
        expected.cumulative_telemetry.source_check_values
            > advanced.cumulative_telemetry.source_check_values
    );

    let (actor, supervisor) = host.into_actor_gateway();
    let (mut tower, grant) = install(actor, &supervisor, 1);
    let before = supervisor.host().unwrap().inspect();
    let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
    let response = tower.dispatch(&access(true), query());
    let Some(FileNumericalCost::Learned(value)) = known(&response).numerical() else {
        panic!("original learned decoder");
    };
    assert_eq!(value.work(), expected.work);
    assert_eq!(value.telemetry(), expected.telemetry);
    assert_eq!(value.cumulative_work(), expected.cumulative_work);
    assert_eq!(value.cumulative_telemetry(), expected.cumulative_telemetry);
    let document = json(&response);
    let knowledge = field(&document, &["result", "value", "knowledge"]);
    let numerical = field(knowledge, &["value", "numerical"]);
    assert_eq!(field(numerical, &["basis"]), field(knowledge, &["basis"]));
    let measured = field(numerical, &["value"]);
    assert_eq!(field(measured, &["profile"]).as_str(), Some("learned"));
    assert_eq!(
        field(measured, &["work_scope"]).as_str(),
        Some("active_timeline")
    );
    assert_eq!(
        field(measured, &["telemetry_scope"]).as_str(),
        Some("active_timeline")
    );
    assert_eq!(
        field(measured, &["cumulative_scope"]).as_str(),
        Some("including_abandoned_continuations")
    );
    assert_eq!(
        field(measured, &["work", "admitted_tokens"]).as_str(),
        Some(expected.work.admitted_tokens.to_string().as_str())
    );
    assert_eq!(
        field(measured, &["cumulative_work", "admitted_tokens"]).as_str(),
        Some(
            expected
                .cumulative_work
                .admitted_tokens
                .to_string()
                .as_str()
        )
    );
    assert_eq!(
        field(measured, &["cumulative_telemetry", "source_check_values"]).as_str(),
        Some(
            expected
                .cumulative_telemetry
                .source_check_values
                .to_string()
                .as_str()
        )
    );
    assert_eq!(supervisor.host().unwrap().inspect(), before);
    assert_eq!(
        supervisor
            .host()
            .unwrap()
            .learned_generation_inspection()
            .unwrap()
            .numerical,
        expected
    );
    assert_eq!(
        std::fs::read(root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    assert_eq!(before.executions, 0);
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn absent_numerical_source_stays_unknown_and_cost_discovery_never_spends_a_query() {
    let root = support::Directory::new();
    let (host, _) = support::oversight::create(&root);
    let (actor, supervisor) = host.into_actor_gateway();
    let (mut tower, grant) = install(actor, &supervisor, 1);
    let mut discover = TowerRequest::new("cost-discovery", mount(), Verb::Capabilities);
    discover.arguments = ReadArguments::OperatorCapabilities;
    let response = tower.dispatch(&access(true), discover);
    let PublicationResult::OperatorCapabilities(linked) = &response.result else {
        panic!("operator discovery");
    };
    let entry = linked
        .entries()
        .iter()
        .find(|entry| entry.kind() == OperatorCapabilityKind::Cost)
        .unwrap();
    assert!(entry.configured());
    assert!(entry.route_connected());
    assert!(entry.purpose_allowed());
    assert_eq!(entry.kind().verbs(), &[Verb::Cost]);
    assert_eq!(entry.kind().authority_required(), "supervisor_cost");
    response.to_json().unwrap();
    assert_eq!(grant.remaining_queries(), 1);

    let response = tower.dispatch(&access(true), query());
    assert!(known(&response).numerical().is_none());
    let document = json(&response);
    let costs = field(&document, &["result", "value", "knowledge", "value"]);
    assert_unknown(
        field(costs, &["numerical"]),
        "numerical_source_not_installed",
    );
    for name in ["physical_latency", "currency", "control_overhead"] {
        assert_unknown(field(costs, &[name]), "not_observed");
    }
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn unauthorized_or_misbound_reads_cannot_spend_the_original_cost_grant() {
    let root = support::Directory::new();
    let (host, _) = support::oversight::create(&root);
    let (actor, supervisor) = host.into_actor_gateway();
    let (mut tower, grant) = install(actor, &supervisor, 1);
    let actor = tower.dispatch(&access(false), query());
    assert!(matches!(
        actor.result,
        PublicationResult::Refused(Knowledge::Withheld { .. })
    ));
    let foreign = TowerAccess::new(CallerScope::full_tenant_access("2"), true, Vec::new(), 0);
    assert!(matches!(
        tower.dispatch(&foreign, query()).result,
        PublicationResult::Refused(Knowledge::Withheld { .. })
    ));
    for (address, reason) in [
        (
            Address::new("1", Noun::Run, "3", Some(40)).unwrap(),
            ReasonCode::StaleGeneration,
        ),
        (
            Address::new("1", Noun::Run, "9", Some(41)).unwrap(),
            ReasonCode::MissingRequiredObservation,
        ),
    ] {
        let mut request = query();
        request.address = address;
        assert_eq!(
            tower.dispatch(&access(true), request).envelope.reason_code,
            Some(reason)
        );
    }
    let mut malformed = query();
    malformed.arguments = ReadArguments::OperatorCapabilities;
    assert_eq!(
        tower
            .dispatch(&access(true), malformed)
            .envelope
            .reason_code,
        Some(ReasonCode::IntegrityFailure)
    );
    assert_eq!(grant.remaining_queries(), 1);

    // The explicit mount still supplies the basis of a legal generationless read.
    let mut request = query();
    request.address.generation = None;
    let response = tower.dispatch(&access(true), request);
    known(&response);
    response.to_json().unwrap();
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn repeated_queries_and_reinstalling_a_port_cannot_replenish_its_shared_budget() {
    let root = support::Directory::new();
    let (host, _) = support::oversight::create(&root);
    let (actor, supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(2).unwrap();
    let mut tower =
        PublicationTower::new_control_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    tower.set_cost(Some(port.clone())).unwrap();
    let mut request = query();
    request.idempotency_key = Some("same-read".into());
    known(&tower.dispatch(&access(true), request.clone()));
    tower.set_cost(None).unwrap();
    assert_eq!(
        tower
            .dispatch(&access(true), request.clone())
            .envelope
            .reason_code,
        Some(ReasonCode::CapabilityUnsupported)
    );
    tower.set_cost(Some(port)).unwrap();
    known(&tower.dispatch(&access(true), request.clone()));
    let exhausted = tower.dispatch(&access(true), request);
    let PublicationResult::Cost(linked) = &exhausted.result else {
        panic!("original native capacity");
    };
    assert_eq!(linked.native(), &Err(ActorError::Capacity));
    assert_eq!(
        exhausted.envelope.reason_code,
        Some(ReasonCode::BudgetExhausted)
    );
    exhausted.to_json().unwrap();
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn equal_scope_foreign_ports_withdraw_old_access_and_borrowed_or_lost_custody_is_unknown() {
    let root = support::Directory::new();
    let foreign_root = support::Directory::new();
    let (host, _) = support::oversight::create(&root);
    let (foreign, _) = support::oversight::create(&foreign_root);
    let (actor, mut supervisor) = host.into_actor_gateway();
    let (_, foreign_supervisor) = foreign.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(2).unwrap();
    let (foreign_port, foreign_grant) = foreign_supervisor.cost_port(1).unwrap();
    let mut tower =
        PublicationTower::new_control_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    tower.set_cost(Some(port.clone())).unwrap();
    assert_eq!(
        tower.set_cost(Some(foreign_port)),
        Err(TowerInstallError::SnapshotMismatch)
    );
    assert_eq!(
        tower.dispatch(&access(true), query()).envelope.reason_code,
        Some(ReasonCode::CapabilityUnsupported)
    );
    assert_eq!(grant.remaining_queries(), 2);
    assert_eq!(foreign_grant.remaining_queries(), 1);
    tower.set_cost(Some(port)).unwrap();
    {
        let _borrow = supervisor.host_mut().unwrap();
        let response = tower.dispatch(&access(true), query());
        let PublicationResult::Cost(linked) = &response.result else {
            panic!("original borrowed owner");
        };
        assert_eq!(
            linked.native(),
            &Ok(NativeKnowledge::Unknown {
                reason: NativeUnknownReason::ControllerUnavailable,
            })
        );
        assert_eq!(
            response.envelope.reason_code,
            Some(ReasonCode::LowerLayerUnverified)
        );
        response.to_json().unwrap();
    }
    assert_eq!(grant.remaining_queries(), 2);
    known(&tower.dispatch(&access(true), query()));
    drop(supervisor);
    let unavailable = tower.dispatch(&access(true), query());
    let PublicationResult::Cost(linked) = &unavailable.result else {
        panic!("original unavailable owner");
    };
    assert_eq!(
        linked.native(),
        &Ok(NativeKnowledge::Unknown {
            reason: NativeUnknownReason::ControllerUnavailable,
        })
    );
    assert_eq!(grant.remaining_queries(), 1);
    unavailable.to_json().unwrap();
    grant.revoke();
    let revoked = tower.dispatch(&access(true), query());
    assert_eq!(
        revoked.envelope.reason_code,
        Some(ReasonCode::DeniedByPolicy)
    );
    revoked.to_json().unwrap();
}

#[test]
fn sealed_cost_receipts_cannot_be_relabelled_or_promoted_to_global_cost_and_authority() {
    let root = support::Directory::new();
    let (host, _) = support::oversight::create(&root);
    let (actor, supervisor) = host.into_actor_gateway();
    let (mut tower, grant) = install(actor, &supervisor, 1);
    let response = tower.dispatch(&access(true), query());
    known(&response);
    for change in 0..6 {
        let mut forged = response.clone();
        match change {
            0 => forged.envelope.address.tenant = "2".into(),
            1 => forged.envelope.address.id = "9".into(),
            2 => forged.envelope.address.generation = Some(42),
            3 => forged.envelope.address.kind = Noun::Attempt,
            4 => forged.envelope.operation_id = "different-operation".into(),
            _ => forged.envelope.idempotency_key = Some("different-label".into()),
        }
        assert_eq!(forged.to_json(), Err(TowerEncodingError::InvalidKnowledge));
    }
    for change in 0..11 {
        let mut forged = response.clone();
        match change {
            0 => forged.envelope.generation = Knowledge::unknown(UnknownReason::Incomplete),
            1 => forged.envelope.control_seq = Knowledge::unknown(UnknownReason::Incomplete),
            2 => forged.envelope.source_frontiers = Knowledge::unknown(UnknownReason::Incomplete),
            3 => forged.envelope.budgets_remaining = Knowledge::unknown(UnknownReason::Incomplete),
            4 => forged.envelope.realized_cost = Knowledge::unknown(UnknownReason::Incomplete),
            5 => forged.envelope.affordances = Knowledge::unknown(UnknownReason::Incomplete),
            6 => forged.envelope.reason_code = Some(ReasonCode::BudgetExhausted),
            7 => forged.envelope.retry_safe = false,
            8 => forged.envelope.status = ResponseStatus::Error,
            9 => forged.envelope.missing = vec![mount()],
            _ => forged.envelope.would_change_this = vec![mount()],
        }
        assert_eq!(forged.to_json(), Err(TowerEncodingError::InvalidKnowledge));
    }
    let mut too_small = response;
    too_small.envelope.limits.max_response_bytes = 64;
    assert_eq!(too_small.to_json(), Err(TowerEncodingError::OutputLimit));
    assert_eq!(grant.remaining_queries(), 0);
}
