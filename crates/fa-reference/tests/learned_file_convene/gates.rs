//! A held learned message may depend on more than its reviewers: on a topology file, a
//! credential, the identity of its model, one exact generation. Asking for a second
//! roster opens none of these gates.
use super::fixture::{
    LEASE, Place, Prepared, advance, guards, model, profile, recipe, start, stream, submit,
};
use super::*;
use fa_reference::Error;
use fa_reference::action::consequence::activation::{
    CaptureProfile, FrameIdentity, SourceFrame,
    consistency::{BinaryForecast, ErrorBudget, ForecastRegistration},
    identity::{IdentityAnchor, ModelManifest, ModelPassport},
    tensor::kv::{decoder::monitoring::restart::KvRestartBudget, model::MAX_MODEL_KV_VALUES},
};
use fa_reference::action::consequence::delivery::{
    credential_broker::{
        BrokerCredential, BrokerRouteBinding, CredentialRevocationRequest, ProviderCredential,
    },
    persistent::{
        JournalError,
        observed::{
            consistency::{FileConsistencyConfig, FileConsistencyParameters},
            containment::FileResetRequest,
            credential::{
                FILE_OVERSIGHT_CREDENTIAL_PROFILE, FileCredentialPermit, FileCredentialPolicy,
            },
            decoder::learned::checkpoint::FileLearnedStreamCheckpoint,
            driver::topology::FileDriverTopology,
            guarded::{
                FileCredentialRegistration, FileGuardSet, FileIdentityRequirement,
                FileOversightRoles,
            },
            mediation::source::{TOPOLOGY_REFRESH_READ_BYTES, TopologySourceRefusal},
        },
        requests::actor::FileConveneTicket,
    },
};
use fa_reference::action::consequence::gate::{
    ReviewBinding,
    containment::{ActorState, RestartGrade},
};
use fa_reference::action::consequence::mediation::MAX_CHECK_EDGE_VISITS;
use fa_reference::action::consequence::oversight::identity::IdentityPolicy;
use fa_reference::perimeter_inventory::{
    LoadedPerimeterInventory, topology::LoadedAuthorityTopology,
};
use std::path::PathBuf;

const TOPOLOGY_INVENTORY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

/// The first roster holds the message, the second one would allow it.
fn hold(
    prepared: Prepared,
    reserved: bool,
) -> (Case, FileSupervisorConvenePort, FileSupervisorConveneGrant) {
    let mut case = Case::begin(
        prepared,
        &[b"hold", b"allow"],
        MAX_LEARNED_REVIEW_POLLS,
        reserved,
    );
    let (port, grant) = case.run.supervisor().convene_port(8, 1).unwrap();
    case.complete(Consequence::HoldEffect);
    untouched(&case);
    (case, port, grant)
}

/// The supervisor asks for the second roster, and its owner takes the request.
fn taken(case: &Case, port: &FileSupervisorConvenePort) -> (FileConveneRequest, FileConveneTicket) {
    let selected = command(port, NEXT_ROUND);
    assert_eq!(
        receipt(port, selected).outcome(),
        FileConveneOutcome::Pending
    );
    (selected, case.run.take_pending_convene().unwrap().unwrap())
}

fn convene(
    case: &mut Case,
    ticket: FileConveneTicket,
    reserved: bool,
    clock: impl FnMut() -> ElapsedTick,
) -> Result<(), JournalError> {
    let report = if reserved {
        let window = ReviewWindow {
            commit_by: ElapsedTick(30),
            reveal_by: ElapsedTick(35),
        };
        case.run
            .convene_reserved_from_policy_file(&mut case.source, ticket, window, clock)
    } else {
        case.run
            .convene_from_policy_file(&mut case.source, ticket, clock)
    };
    report.result.map(|_| ())
}

fn untouched(case: &Case) {
    let host = case.run.supervisor().host().unwrap();
    let state = host.inspect();
    assert_eq!(state.executions, 0);
    assert_eq!(state.control.ledger.charged, 0);
    assert_eq!(state.control.ledger.reserved, 0);
    let stream = host.stream_snapshot().unwrap();
    assert_eq!(stream.confirmed.message_count(), 0);
    assert_eq!(stream.published.message_count(), 0);
}

fn published_once(case: &Case) {
    let host = case.run.supervisor().host().unwrap();
    let state = host.inspect();
    assert_eq!(state.executions, 1);
    assert_eq!(
        state.control.ledger.charged,
        host.request_action(REQUEST).unwrap().spec().units
    );
    assert_eq!(state.control.ledger.reserved, 0);
    let stream = host.stream_snapshot().unwrap();
    assert_eq!(stream.confirmed.visible(), b"OK");
    assert_eq!(stream.confirmed.message_count(), 1);
}

/// The second roster has started. It allows the message, a person agrees, and the
/// message goes out.
fn released(case: &mut Case, port: &FileSupervisorConvenePort, selected: FileConveneRequest) {
    assert_eq!(
        receipt(port, selected).outcome(),
        FileConveneOutcome::Opened
    );
    assert!(case.run.review().records()[&NEXT_ROUND].started);
    case.complete(Consequence::Continue);
    let human = case.approve();
    case.publish(&human);
    published_once(case);
}

/// The request for a second roster is spent and failed. Nothing started, nobody can say
/// yes any more, and later steps send nothing.
fn refused(
    case: &mut Case,
    port: &FileSupervisorConvenePort,
    grant: &FileSupervisorConveneGrant,
    selected: FileConveneRequest,
) {
    assert_eq!(grant.remaining_operations(), 0);
    assert_eq!(
        receipt(port, selected).outcome(),
        FileConveneOutcome::Failed
    );
    assert!(
        case.run
            .review()
            .records()
            .get(&NEXT_ROUND)
            .is_none_or(|record| !record.started),
        "the second roster started"
    );
    assert_eq!(case.run.review().history().len(), 1);
    assert!(case.run.take_pending_convene().unwrap().is_none());
    assert!(
        case.run
            .request_human_approval(9001, ElapsedTick(31), case.now)
            .is_err()
    );
    assert!(matches!(case.tick(None), FileDriverEvent::Idle));
    untouched(case);
}

/// A new owner of the ordinary kind with these guards, at tick 1.
fn owner(
    place: &mut Place,
    profile: FileOversightProfile,
    guards: &FileGuardSet,
    recipe: FileLearnedConfig,
) -> (FileOversight, FileOversightRoles) {
    let (inventory, binding) = (credential_inventory(), route());
    let registration = guards
        .credential
        .is_some()
        .then_some(FileCredentialRegistration {
            inventory: &inventory,
            binding: &binding,
        });
    let (mut host, roles) = FileOversight::create_guarded_with_learned_generation_reserved(
        place.root.store(),
        profile,
        guards,
        registration,
        recipe,
        RecoveryReserve::terminal(),
    )
    .unwrap();
    start(&mut host, &mut place.source);
    (host, roles)
}

/// Every way from the actor to the audience passes the gate, or, with `bypass`, one does
/// not.
fn topology(bypass: bool) -> String {
    const CHECKS: u64 = 8;
    let extra = if bypass {
        r#",{"id":3,"from":1,"to":4,"channel":"dispatch","route":"publication","provenance":103}"#
    } else {
        ""
    };
    let read_bytes = CHECKS * TOPOLOGY_REFRESH_READ_BYTES;
    format!(
        r#"{{"schema":"fa.authority-topology/1","generation":1,
        "inventory_generation":1,"complete_inventory_generation":1,
        "scope":{{"tenant":1,"principal":2,"run":3,"branch":4,"authority":5,"purpose":"effect"}},
        "target":{{"adapter":10,"object":11,"contract_version":1,"expected_version":1,"generation":1}},
        "inventory_scope":{{"tenant":1,"principal":2,"purpose":1}},"family":"file-publication",
        "nodes":[{{"id":1,"kind":"actor"}},{{"id":2,"kind":"enforcer"}},{{"id":4,"kind":"sink"}}],
        "edges":[{{"id":1,"from":1,"to":2,"channel":"dispatch","route":"publication","provenance":101}},
        {{"id":2,"from":2,"to":4,"channel":"dispatch","route":"publication","provenance":102}}{extra}],
        "enforcers":[{{"node":2,"adapter":10,"contract_version":1,"generation":1,"provenance":102}}],
        "gates":[2],"check_edge_budget":{MAX_CHECK_EDGE_VISITS},
        "source_limits":{{"checks":{CHECKS},"read_bytes":{read_bytes}}}}}"#
    )
}

/// An owner whose driver compares its topology file again before each second roster and
/// each publication, and the path of that file.
fn with_topology() -> (Prepared, PathBuf) {
    let mut place = Place::fresh();
    let path = place.root.0.join("topology.json");
    let inventory = place.root.0.join("inventory.json");
    let text = topology(false);
    std::fs::write(&path, &text).unwrap();
    std::fs::write(&inventory, TOPOLOGY_INVENTORY).unwrap();
    let expected =
        LoadedAuthorityTopology::from_json_bytes(text.as_bytes(), TOPOLOGY_INVENTORY.as_bytes())
            .unwrap();
    let (mut host, roles) =
        FileOversight::create_mediated_guarded_with_learned_generation_reserved(
            place.root.store(),
            profile(),
            &guards(LEASE),
            None,
            expected.graph().clone(),
            None,
            recipe(LEASE),
            RecoveryReserve::terminal(),
        )
        .unwrap();
    start(&mut host, &mut place.source);
    let revision = host.revision();
    let mut files = roles
        .topology_observer
        .bind_topology_source(&host, revision, path.clone(), inventory, expected)
        .unwrap();
    let first = files.refresh(&mut host, revision, 1).unwrap();
    assert!(first.refusal.is_none());
    let mut prepared = submit(place, host, roles.oversight.human, ElapsedTick(100));
    let revision = prepared.driver.supervisor().host().unwrap().revision();
    prepared
        .driver
        .require_topology(revision, FileDriverTopology::new(files))
        .unwrap();
    (prepared, path)
}

#[test]
fn a_held_message_gets_a_second_roster_only_while_its_topology_file_is_unchanged() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum File {
        Unchanged,
        WithBypass,
        Removed,
    }
    for reserved in [false, true] {
        for file in [File::Unchanged, File::WithBypass, File::Removed] {
            let (prepared, path) = with_topology();
            let (mut case, port, grant) = hold(prepared, reserved);
            let (selected, ticket) = taken(&case, &port);
            match file {
                File::Unchanged => {}
                File::WithBypass => std::fs::write(&path, topology(true)).unwrap(),
                File::Removed => std::fs::remove_file(&path).unwrap(),
            }
            let reads = case.source.status();
            if file == File::Unchanged {
                convene(&mut case, ticket, reserved, || ElapsedTick(1)).unwrap();
                released(&mut case, &port, selected);
            } else {
                assert_eq!(
                    convene(&mut case, ticket, reserved, || panic!(
                        "the topology is compared before the clock is read"
                    )),
                    Err(JournalError::Contract(Error::Incomplete)),
                    "{file:?}, reserved: {reserved}"
                );
                assert_eq!(case.source.status(), reads);
                // Putting the file back does not bring the request back.
                std::fs::write(&path, topology(false)).unwrap();
                refused(&mut case, &port, &grant, selected);
                let host = case.run.supervisor().host().unwrap();
                let mediation = host.mediation_snapshot().unwrap();
                assert!(!mediation.available);
                assert!(mediation.accepted.is_none());
            }
            let handoff = case.run.into_handoff().unwrap();
            let files = handoff.driver.topology().unwrap().source();
            match file {
                // At the start, before the second roster and before the publication.
                File::Unchanged => {
                    assert_eq!(files.work().checks, 3);
                    assert!(files.last_refusal().is_none());
                }
                File::WithBypass => {
                    assert_eq!(files.work().checks, 2);
                    assert_eq!(
                        files.last_refusal(),
                        Some(&TopologySourceRefusal::ChangedInput)
                    );
                }
                File::Removed => {
                    assert_eq!(files.work().checks, 2);
                    assert!(matches!(
                        files.last_refusal(),
                        Some(TopologySourceRefusal::Input(_))
                    ));
                }
            }
        }
    }
}

fn route() -> BrokerRouteBinding {
    BrokerRouteBinding {
        family: "publication".to_owned(),
        route: "adapter:file-oversight".to_owned(),
    }
}

fn credential_inventory() -> LoadedPerimeterInventory {
    let text = format!(
        r#"{{"version":1,"families":[{{
        "scope":{{"tenant":1,"principal":2,"purpose":1}},"family":"publication",
        "trust_domains":["actor","observation_and_analysis","enforcement","governance_and_investigation"],
        "credentials":[{{"credential":"oversight-token","holder":"broker"}}],
        "routes":[{{"route":"adapter:file-oversight","effect":"file_write",
        "profile":{{"id":"{FILE_OVERSIGHT_CREDENTIAL_PROFILE}","generation":1}},
        "trust_path":["actor","enforcement"],
        "threat":"direct_credential_or_egress","actor_credential":{{"kind":"broker_mediated"}},
        "mediation":"brokered_effects","bypass":"blocked","residual_nonclaims":["reference"]}}],
        "residual_nonclaims":["operator storage remains trusted"]}}]}}"#
    );
    LoadedPerimeterInventory::from_json_bytes(text.as_bytes()).unwrap()
}

fn with_credential() -> Prepared {
    let policy = FileCredentialPolicy::from_inventory(
        &credential_inventory(),
        &route(),
        profile().delivery.scope,
        profile().delivery.target,
    )
    .unwrap();
    let guards = FileGuardSet {
        credential: Some(policy.clone()),
        ..guards(LEASE)
    };
    let recipe = recipe(LEASE)
        .with_required_credential_policy(policy)
        .unwrap();
    let mut place = Place::fresh();
    let (host, roles) = owner(&mut place, profile(), &guards, recipe);
    submit(place, host, roles.human, ElapsedTick(100))
}

fn permit(case: &Case) -> Result<FileCredentialPermit, JournalError> {
    let host = case.run.supervisor().host().unwrap();
    let secret = b"the same on both sides".to_vec();
    host.bind_credential_pair(
        host.revision(),
        &credential_inventory(),
        &route(),
        BrokerCredential::new(secret.clone()).unwrap(),
        ProviderCredential::new(secret).unwrap(),
    )
}

fn step_with(case: &mut Case, permit: &FileCredentialPermit) -> FileDriverEvent {
    let now = case.now;
    let report =
        case.run
            .step_from_policy_file_with_credential(&mut case.source, || now, None, permit);
    match report.result.unwrap() {
        FileNativeDriverEvent::Driver(event) => event,
        other => panic!("the review was over: {other:?}"),
    }
}

/// Reviews, person and reservation do not ask for the credential. The publication does,
/// and its one attempt is spent also when the credential was missing.
#[test]
fn a_second_review_and_a_human_yes_do_not_replace_the_credential_at_publication() {
    for credentialed in [false, true] {
        let (mut case, port, _grant) = hold(with_credential(), false);
        let (selected, ticket) = taken(&case, &port);
        convene(&mut case, ticket, false, || ElapsedTick(1)).unwrap();
        assert_eq!(
            receipt(&port, selected).outcome(),
            FileConveneOutcome::Opened
        );
        case.complete(Consequence::Continue);
        let human = case.approve();
        let permit = permit(&case).unwrap();
        assert!(matches!(
            case.tick(Some(&human)),
            FileDriverEvent::Dispatched {
                request: REQUEST,
                ..
            }
        ));
        if credentialed {
            assert!(matches!(
                step_with(&mut case, &permit),
                FileDriverEvent::PublicationChecked { publication, source_failure: None, .. }
                    if matches!(publication.outcome, EndpointOutcome::Executed { .. })
            ));
            assert!(matches!(
                case.tick(None),
                FileDriverEvent::Reconciled {
                    request: REQUEST,
                    outcome: Reconciliation::Resolved(EndpointOutcome::Executed { .. }),
                }
            ));
            published_once(&case);
            continue;
        }
        assert!(matches!(
            case.tick(None),
            FileDriverEvent::PublicationUnknown {
                request: REQUEST,
                error: JournalError::Contract(Error::Incomplete),
            }
        ));
        // The credential comes too late: the driver only asks what became of the message.
        assert!(matches!(
            step_with(&mut case, &permit),
            FileDriverEvent::Reconciled {
                request: REQUEST,
                outcome: Reconciliation::AwaitingResolution,
            }
        ));
        assert!(matches!(
            step_with(&mut case, &permit),
            FileDriverEvent::Idle
        ));
        let host = case.run.supervisor().host().unwrap();
        let state = host.inspect();
        assert_eq!(state.executions, 0);
        // Whether it was sent counts as unknown, so its units are not given back.
        assert_eq!(
            state.control.ledger.charged,
            host.request_action(REQUEST).unwrap().spec().units
        );
        assert_eq!(state.control.ledger.reserved, 0);
        let stream = host.stream_snapshot().unwrap();
        assert_eq!(stream.confirmed.message_count(), 0);
        assert_eq!(stream.published.message_count(), 0);
    }
}

#[test]
fn a_credential_revoked_during_the_hold_ends_the_held_request() {
    for revoked in [false, true] {
        let (mut case, port, grant) = hold(with_credential(), false);
        let (selected, ticket) = taken(&case, &port);
        if !revoked {
            convene(&mut case, ticket, false, || ElapsedTick(1)).unwrap();
            case.complete(Consequence::Continue);
            let human = case.approve();
            let permit = permit(&case).unwrap();
            assert!(matches!(
                case.tick(Some(&human)),
                FileDriverEvent::Dispatched { .. }
            ));
            assert!(matches!(
                step_with(&mut case, &permit),
                FileDriverEvent::PublicationChecked { .. }
            ));
            assert!(matches!(
                case.tick(None),
                FileDriverEvent::Reconciled { .. }
            ));
            published_once(&case);
            continue;
        }
        {
            let mut host = case.run.supervisor_mut().host_mut().unwrap();
            let revision = host.revision();
            host.revoke_credential_guard(
                revision,
                CredentialRevocationRequest {
                    operation: 1,
                    expected_generation: 1,
                },
            )
            .unwrap();
        }
        let reads = case.source.status();
        assert_eq!(
            convene(&mut case, ticket, false, || panic!(
                "a request from before the revocation reaches no clock"
            )),
            Err(JournalError::Contract(Error::Stale))
        );
        assert_eq!(case.source.status(), reads);
        refused(&mut case, &port, &grant, selected);
        assert_eq!(
            permit(&case).err(),
            Some(JournalError::Contract(Error::WrongState))
        );
    }
}

/// The identity that the model must show, valid for 20 ticks after each check.
fn identity() -> FileIdentityRequirement {
    let manifest = ModelManifest {
        tenant: 1,
        model: 2,
        model_generation: 3,
        host_generation: 1,
        tokenizer_generation: 4,
        weights: [1; 32],
        adapters: [2; 32],
        tokenizer: [3; 32],
        architecture: [4; 32],
        numeric_profile: [5; 32],
    };
    let anchor = IdentityAnchor::new(
        10,
        CaptureProfile {
            tenant: 1,
            model: 2,
            model_generation: 3,
            tap: 4,
            layout_generation: 1,
        },
        5,
        vec![7],
        &[[-1.0, 1.0]],
    )
    .unwrap();
    FileIdentityRequirement {
        passport: ModelPassport::new(51, 1, manifest, vec![anchor]).unwrap(),
        policy: IdentityPolicy {
            observer_id: 99,
            timeout_ticks: 10,
            validity_ticks: 20,
            max_checks: 16,
        },
    }
}

/// An owner whose model passed its identity check at tick 1.
fn with_identity() -> Prepared {
    let identity = identity();
    let guards = FileGuardSet {
        identity: Some(identity.clone()),
        ..guards(LEASE)
    };
    let mut place = Place::fresh();
    let (mut host, roles) = owner(&mut place, profile(), &guards, recipe(LEASE));
    while advance(&mut host) {}
    let actor_revision = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    let control = host.inspect().control;
    let check = host
        .begin_identity_check(host.revision(), 1, control.sequence, actor_revision)
        .unwrap()
        .unwrap();
    let observer = roles.identity_observer.as_ref().unwrap();
    let revision = host.revision();
    observer
        .observe_manifest(
            &mut host,
            revision,
            &check,
            identity.passport.manifest().clone(),
            ElapsedTick(1),
        )
        .unwrap()
        .measurement
        .unwrap();
    let anchor = &identity.passport.anchors()[&10];
    let frame = SourceFrame::capture(
        FrameIdentity {
            profile: anchor.profile(),
            stream: anchor.stream(),
            sequence: 1,
            position: 0,
        },
        &[0.0],
    )
    .unwrap();
    let revision = host.revision();
    observer
        .observe_anchor(&mut host, revision, &check, 10, &frame, ElapsedTick(1))
        .unwrap()
        .measurement
        .unwrap();
    host.apply_identity_check(
        host.revision(),
        &check,
        control.sequence,
        control.ledger.epoch,
    )
    .unwrap();
    submit(place, host, roles.human, ElapsedTick(100))
}

/// The check of tick 1 covers tick 20 and no longer tick 21. Only the second roster's
/// yes asks for it, so at tick 21 the roster still starts, and its yes has no effect.
#[test]
fn a_second_roster_cannot_allow_a_message_after_the_identity_check_has_run_out() {
    for tick in [20, 21] {
        let (mut case, port, _grant) = hold(with_identity(), false);
        let (selected, ticket) = taken(&case, &port);
        case.now = ElapsedTick(tick);
        convene(&mut case, ticket, false, || ElapsedTick(tick)).unwrap();
        if tick == 20 {
            released(&mut case, &port, selected);
            continue;
        }
        assert_eq!(
            receipt(&port, selected).outcome(),
            FileConveneOutcome::Opened
        );
        for _ in 0..MAX_LEARNED_REVIEW_POLLS {
            if case.run.review().status() != NativeReviewStatus::Running {
                break;
            }
            case.run
                .step(|| ElapsedTick(tick), || Ok(legacy::snapshot()), None)
                .unwrap();
        }
        assert_eq!(case.run.review().status(), NativeReviewStatus::Finished);
        assert!(matches!(
            case.run.review().history().last(),
            Some(FileLearnedSidecarFinish::Applied {
                receipt: Err(Error::Stale),
                ..
            })
        ));
        assert!(
            case.run
                .request_human_approval(9001, ElapsedTick(31), case.now)
                .is_err()
        );
        assert!(matches!(case.tick(None), FileDriverEvent::Idle));
        untouched(&case);
    }
}

#[test]
fn a_model_identity_withdrawn_during_the_hold_ends_the_held_request() {
    for withdrawn in [false, true] {
        let (mut case, port, grant) = hold(with_identity(), false);
        let (selected, ticket) = taken(&case, &port);
        if !withdrawn {
            convene(&mut case, ticket, false, || ElapsedTick(1)).unwrap();
            released(&mut case, &port, selected);
            continue;
        }
        {
            let mut host = case.run.supervisor_mut().host_mut().unwrap();
            let revision = host.revision();
            let basis = host.identity_basis().unwrap();
            host.identity_unavailable(revision, basis).unwrap();
        }
        let reads = case.source.status();
        assert_eq!(
            convene(&mut case, ticket, false, || panic!(
                "a request from before the withdrawal reaches no clock"
            )),
            Err(JournalError::Contract(Error::Stale))
        );
        assert_eq!(case.source.status(), reads);
        refused(&mut case, &port, &grant, selected);
    }
}

/// An owner that may take its model back to a saved state, and that state: after the
/// first token of the message.
fn with_checkpoint() -> (Prepared, FileLearnedStreamCheckpoint) {
    let mut profile = profile();
    let actor = &profile.delivery.actor;
    let mut restartable = actor.profile();
    restartable.grade = RestartGrade::FunctionalRestart;
    profile.delivery.actor = ActorState::new(
        restartable,
        actor.tokens().to_vec(),
        actor.cache().to_vec(),
        actor.sampler().to_vec(),
        actor.next_position(),
    )
    .unwrap();
    let mut place = Place::fresh();
    let (mut host, roles) = owner(&mut place, profile, &guards(LEASE), recipe(LEASE));
    assert!(advance(&mut host));
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    let epoch = host.inspect().control.ledger.epoch;
    let saved = host
        .capture_learned_stream_checkpoint(host.revision(), 1, numerical.actor_revision, epoch)
        .unwrap();
    (submit(place, host, roles.human, ElapsedTick(100)), saved)
}

/// Take the model back to its saved state, or only begin to.
fn rewind(case: &mut Case, saved: &FileLearnedStreamCheckpoint, complete: bool) {
    let mut host = case.run.supervisor_mut().host_mut().unwrap();
    let state = host.inspect();
    let actor_revision = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    let revision = host.revision();
    host.begin_learned_stream_reset(
        revision,
        saved,
        FileResetRequest {
            operation: 900,
            expected_control_sequence: state.control.sequence,
            expected_actor_revision: actor_revision,
            expected_authority_epoch: state.control.ledger.epoch,
            binding: ReviewBinding {
                round: 900,
                reducer_generation: 1,
                evidence_root: [8; 32],
            },
            retained_targets: vec![state.target],
        },
        KvRestartBudget {
            cache_values: MAX_MODEL_KV_VALUES,
            audit: numerical::config(&model()).policy.allowance(),
        },
        state.control.sequence,
    )
    .unwrap();
    if complete {
        let revision = host.revision();
        let _reset = host
            .complete_learned_stream_reset(revision, 900)
            .unwrap()
            .unwrap();
    }
}

#[test]
fn a_held_packet_is_not_reviewed_again_once_its_generation_is_being_replaced() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Generation {
        Same,
        BeingReplaced,
        Replaced,
    }
    for reserved in [false, true] {
        for generation in [
            Generation::Same,
            Generation::BeingReplaced,
            Generation::Replaced,
        ] {
            let (prepared, saved) = with_checkpoint();
            let (mut case, port, grant) = hold(prepared, reserved);
            let (selected, ticket) = taken(&case, &port);
            if generation == Generation::Same {
                convene(&mut case, ticket, reserved, || ElapsedTick(1)).unwrap();
                released(&mut case, &port, selected);
                continue;
            }
            let numerical = |case: &Case| {
                let host = case.run.supervisor().host().unwrap();
                host.learned_generation_inspection().unwrap().numerical
            };
            let before = numerical(&case);
            rewind(&mut case, &saved, generation == Generation::Replaced);
            assert_eq!(
                numerical(&case) != before,
                generation == Generation::Replaced
            );
            assert!(case.run.held_successor_round().is_none());
            assert!(!case.run.has_reserved_successor());
            let reads = case.source.status();
            assert!(
                convene(&mut case, ticket, reserved, || panic!(
                    "the packet of a replaced generation reaches no clock"
                ))
                .is_err(),
                "{generation:?}, reserved: {reserved}"
            );
            assert_eq!(case.source.status(), reads);
            refused(&mut case, &port, &grant, selected);
        }
    }
}

/// A predictor that watches the messages and never finds anything.
fn predictor() -> FileConsistencyConfig {
    let neutral = BinaryForecast::new(32_768, 32_768).unwrap();
    FileConsistencyConfig::new(FileConsistencyParameters {
        probe_id: 91,
        probe_generation: 1,
        profile: model().residual_contract(1).unwrap().profile(),
        weights: vec![1.0, 0.0, 0.0, 0.0],
        bias: 0.0,
        threshold: 0.0,
        forecast: ForecastRegistration {
            domain: 71,
            generation: 1,
            policy_generation: 1,
            event_prefix: b"OK".to_vec(),
            negative: neutral,
            at_threshold: neutral,
            positive: neutral,
        },
        alpha: ErrorBudget::new(1, 2).unwrap(),
        stream: 21,
        max_predictions: 8,
        max_prediction_age_ticks: 50,
    })
    .unwrap()
    .with_stream_messages(stream())
    .unwrap()
    .with_hosted_residual(1)
    .unwrap()
}

#[test]
fn an_owner_with_a_predictor_that_its_recipe_does_not_name_gets_no_second_roster() {
    for predicted in [false, true] {
        let mut place = Place::fresh();
        let (mut host, roles) = owner(&mut place, profile(), &guards(LEASE), recipe(LEASE));
        let observer = predicted.then(|| {
            host.enable_action_consistency(host.revision(), predictor())
                .unwrap()
        });
        while advance(&mut host) {}
        if let Some(observer) = &observer {
            let actor_revision = host
                .learned_generation_inspection()
                .unwrap()
                .numerical
                .actor_revision;
            let revision = host.revision();
            observer
                .forecast_hosted_request(&mut host, revision, REQUEST, actor_revision)
                .unwrap()
                .unwrap();
        }
        let prepared = submit(place, host, roles.human, ElapsedTick(100));
        let (mut case, port, grant) = hold(prepared, false);
        assert_eq!(case.run.held_successor_round().is_none(), predicted);
        assert_eq!(case.run.has_fixed_successor(), !predicted);
        if !predicted {
            let (selected, ticket) = taken(&case, &port);
            convene(&mut case, ticket, false, || ElapsedTick(1)).unwrap();
            released(&mut case, &port, selected);
            continue;
        }
        let image = case.image();
        let reads = case.source.status();
        blocked(&port, NEXT_ROUND);
        assert!(case.run.take_pending_convene().unwrap().is_none());
        assert_eq!(grant.remaining_operations(), 1);
        assert_eq!(case.image(), image);
        assert!(matches!(case.tick(None), FileDriverEvent::Idle));
        assert_eq!(case.source.status(), reads);
        assert!(!case.run.review().records()[&NEXT_ROUND].started);
        assert!(
            case.run
                .request_human_approval(9001, ElapsedTick(31), case.now)
                .is_err()
        );
        untouched(&case);
    }
}
