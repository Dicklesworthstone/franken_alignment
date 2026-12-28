//! Shared real capture, original incident and authenticated Tower reset fixtures.
use super::*;
use crate::workflow::actor_service::learned::anchors as archive;
use crate::workflow::actor_service::operator::Settings;
use fa_reference::action::consequence::delivery::persistent::observed::narrowing::FileAuthorityNarrowRequest;
use fa_reference::action::consequence::{
    activation::tensor::kv::decoder::{DecoderBudget, MAX_DECODER_PRODUCTS},
    delivery::persistent::requests::actor::{
        FileStreamResetBasis, FileStreamResetRequest, FileStreamResetSelection,
        MAX_STREAM_RESET_REPLAY_EVENTS,
    },
    gate::{
        ReviewBinding,
        containment::{ActorState, RestartGrade},
    },
};
use fa_reference::action::{ResolvedTarget, Scope};
use fa_reference::address_resolver::{Address, Noun};
use fa_reference::knowledge_surface::KNOWLEDGE_JSON_LIMITS;
use fa_reference::strict_json::{self, Json};
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, encode_request};
use std::io::Read;

pub(super) const CHECKPOINT: u64 = 300;
pub(super) const OPERATION: u64 = 1701;
const REGISTRATION: u64 = 41;

pub(super) fn configured_reset(root: &Root) -> Config {
    let mut config = fixture::configured(root);
    config.profile.delivery.total = 4096;
    let original = &config.profile.delivery.actor;
    let mut profile = original.profile();
    profile.grade = RestartGrade::FunctionalRestart;
    config.profile.delivery.actor = ActorState::new(
        profile,
        original.tokens().to_vec(),
        original.cache().to_vec(),
        original.sampler().to_vec(),
        original.next_position(),
    )
    .unwrap();
    let epoch = if config.store.exists() {
        FileOversight::read_publication(&config.store, &config.profile)
            .unwrap()
            .control
            .ledger
            .epoch
            + 1
    } else {
        0
    };
    config.programs = fixture::native_programs_at_epoch(root, epoch);
    config
}

pub(super) fn first_message(root: &Root) -> ReviewPacket {
    let config = configured_reset(root);
    let native = inputs(root, &config);
    let (peer, reviewer) = profiles(root, &config);
    let entry = Entry {
        actor: peer,
        inputs: native,
        release: Release::Message,
        precheck: None,
    };
    let reader = Reader::new(&config, &entry);
    let mut output = Output::new(std::slice::from_ref(&entry));
    let actor_profiles = output.profiles.clone();
    let mut humans = Humans::new(
        &reviewer,
        &reader,
        [Some(ReviewDecision::Approve), None, None],
    );
    let capture = live_reset::Capture {
        checkpoint: CHECKPOINT,
        max_replay_events: MAX_STREAM_RESET_REPLAY_EVENTS,
    };
    let result = native::serve_lifecycle_with_checkpoint_capture(
        config,
        (&entry.actor, &reviewer),
        entry.inputs,
        (false, None, None, finish::Intent::Existing),
        native::Services {
            operator: None,
            precheck: None,
            history: None,
            evaluation: None,
        },
        None,
        Some(&capture),
        || {
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    );
    assert!(result.is_ok(), "actual captured Message failed: {result:?}");
    assert_eq!(output.documents.len(), 1);
    assert!(output.join().iter().all(executed));
    let [first, None, None] = humans.join() else {
        panic!("only the original Message was reviewed")
    };
    assert_eq!(reader.stream().publication.payload, b"A");
    assert_eq!(reader.publication().executions, 1);
    closed(&actor_profiles, &reviewer);
    first.unwrap()
}

pub(super) struct Incident {
    pub(super) first_sequence: u64,
    pub(super) target: ResolvedTarget,
    pub(super) draws: u64,
    pub(super) products: u64,
}

/// This separate owner constructs only the preexisting incident fixture. The
/// actual live reset and subsequent Message keep one original owner throughout.
pub(super) fn incident(root: &Root, pending: bool, anchor: &std::path::Path) -> Incident {
    let mut config = configured_reset(root);
    let mut native = inputs(root, &config);
    native.generation = 8;
    let selected = bootstrap::selection(&config, &native, None).unwrap();
    let (mut host, _) = bootstrap::prepare(&config, &native, selected, true).unwrap();
    record_incident(&mut config, &native, &mut host, pending, anchor)
}

pub(super) fn record_incident(
    config: &mut Config,
    native: &Inputs,
    host: &mut FileOversight,
    pending: bool,
    anchor: &std::path::Path,
) -> Incident {
    let saved = host.decoder_stream_checkpoint(CHECKPOINT).unwrap();
    let revision = host.revision();
    host.refresh_file_source(revision, &mut config.source, ElapsedTick(2000))
        .unwrap();
    if !host.clock_ready() || host.inspect().control.ledger.elapsed != Some(ElapsedTick(2000)) {
        host.observe_time(host.revision(), ElapsedTick(2000))
            .unwrap();
    }
    // Declare an actual original control incident after the saved cut. Numerical
    // progress and recovery fencing alone do not advance this control sequence.
    let target = host.stream_snapshot().unwrap().confirmed_target;
    let control = host.inspect().control;
    let restriction = FileAuthorityNarrowRequest::new(
        1601,
        control.sequence,
        control.ledger.epoch,
        vec![
            target,
            ResolvedTarget {
                expected_version: target.expected_version + 1,
                ..target
            },
        ],
    )
    .unwrap();
    host.narrow_authority(host.revision(), restriction).unwrap();
    let first_sequence = host.inspect().control.sequence;
    assert!(first_sequence > saved.info().control_sequence);
    let n = host.decoder_inspection().unwrap().numerical;
    host.resume_decoder(host.revision(), n.actor_revision, n.position)
        .unwrap();
    let command = host
        .prepare_decoder_text_continuation(91, 8, native.request.clone())
        .unwrap();
    host.begin_decoder_text_continuation(host.revision(), 91, command)
        .unwrap();
    loop {
        let progress = host.decoder_generation_progress(8).unwrap();
        if progress.is_complete() {
            assert_eq!(progress.finish(), Some(Ok(GenerationFinish::StopToken)));
            break;
        }
        host.advance_decoder_text(host.revision(), 8, progress.generation_revision())
            .unwrap();
        if pending {
            break;
        }
    }
    let state = host.stream_snapshot().unwrap();
    assert_eq!(state.confirmed.messages().collect::<Vec<_>>(), vec!["A"]);
    assert_eq!(state.confirmed, state.published);
    let numerical = host.decoder_inspection().unwrap().numerical;
    archive::export_acknowledged(&host.history_anchor().unwrap(), anchor).unwrap();
    Incident {
        first_sequence,
        target: state.confirmed_target,
        draws: numerical.sampled_draws,
        products: numerical.numerical.scalar_products().unwrap(),
    }
}

pub(super) fn settings_document(root: &Root, peer: &Profile, draws: u64) -> String {
    let scope = peer.scope;
    let identity = peer.supervisor;
    let products = MAX_DECODER_PRODUCTS;
    format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":4,"connection_limit":4,"exchange_limit":256,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":0,
        "explanation_queries":0,"explanation_replay_events":0,"explanation_disclosure":"none",
        "stream_reset":{{"checkpoint":{CHECKPOINT},"pause_after_sampled_draws":{draws},
            "queries":128,"operations":1,"max_replay_events":{MAX_STREAM_RESET_REPLAY_EVENTS},
            "numerical_replay_events":{MAX_STREAM_RESET_REPLAY_EVENTS},
            "max_reset_budget":{{"backend":"native_decoder","scalar_products":{products}}},
            "authority":"reset_original_native_stream"}}}}"#,
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
        root.0.display(),
        identity.uid(),
        identity.gid(),
        identity.pid().unwrap(),
        identity.uid(),
        identity.gid(),
        identity.pid().unwrap(),
    )
}

pub(super) fn selection(root: &Root, peer: &Profile, draws: u64) -> operator::Selection {
    let settings = Settings::decode(settings_document(root, peer, draws).as_bytes()).unwrap();
    operator::Selection::new_stream_reset(settings, REGISTRATION).unwrap()
}

pub(super) fn field<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, key| &value.as_object().unwrap()[*key])
}
pub(super) fn number(value: &Json, path: &[&str]) -> u64 {
    field(value, path).as_str().unwrap().parse().unwrap()
}

fn exchange(socket: &mut UnixStream, request: &TowerRequest) -> Json {
    let mut bytes = encode_request(request).unwrap().into_bytes();
    bytes.push(b'\n');
    socket.write_all(&bytes).unwrap();
    let mut response = Vec::new();
    loop {
        let mut byte = [0; 1];
        socket.read_exact(&mut byte).unwrap();
        response.push(byte[0]);
        assert!(response.len() <= 256 * 1024);
        if byte[0] == b'\n' {
            break;
        }
    }
    strict_json::parse(&response, KNOWLEDGE_JSON_LIMITS).unwrap()
}

pub(super) fn operator_thread(
    settings: Settings,
    scope: Scope,
    incident: &Incident,
) -> std::thread::JoinHandle<Json> {
    let selection = FileStreamResetSelection::new(
        CHECKPOINT,
        incident.first_sequence,
        ReviewBinding {
            round: OPERATION,
            reducer_generation: 1,
            evidence_root: [7; 32],
        },
        vec![
            incident.target,
            ResolvedTarget {
                expected_version: incident.target.expected_version + 1,
                ..incident.target
            },
        ],
        DecoderBudget {
            scalar_products: MAX_DECODER_PRODUCTS,
        },
    )
    .unwrap();
    std::thread::spawn(move || {
        let started = Instant::now();
        while !settings.socket.exists() {
            assert!(started.elapsed() < Duration::from_secs(20));
            pause(1);
        }
        let mut socket = crate::test_directory::connect(&settings.socket);
        settings.supervisor.verify(&socket).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let address = Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(REGISTRATION),
        )
        .unwrap();
        let mut next = TowerRequest::new("native-reset-plan", address.clone(), Verb::Next);
        next.arguments = ReadArguments::StreamResetNext {
            operation: OPERATION,
            selection: selection.clone(),
        };
        let mut action = None;
        for _ in 0..64 {
            let plan = exchange(&mut socket, &next);
            let value = field(&plan, &["result", "value", "knowledge", "value"]);
            if field(value, &["can_reset"]).as_bool() == Some(true) {
                let basis = field(&plan, &["result", "value", "knowledge", "basis"]);
                let recorded_at = match field(basis, &["recorded_at"]) {
                    Json::Null => None,
                    at => Some(ElapsedTick(at.as_str().unwrap().parse().unwrap())),
                };
                let request = FileStreamResetRequest::new(
                    OPERATION,
                    FileStreamResetBasis {
                        scope,
                        journal_revision: number(basis, &["journal_revision"]),
                        control_sequence: number(basis, &["control_sequence"]),
                        actor_revision: number(basis, &["actor_revision"]),
                        authority_epoch: number(basis, &["authority_epoch"]),
                        recorded_at,
                    },
                    selection.clone(),
                )
                .unwrap();
                let mut reset =
                    TowerRequest::new("native-reset-original", address.clone(), Verb::Reset);
                reset.idempotency_key = Some(OPERATION.to_string());
                reset.arguments = ReadArguments::StreamReset { request };
                action = Some(reset);
                break;
            }
            assert_eq!(
                field(value, &["block_reason"]).as_str(),
                Some("outside_opportunity")
            );
            pause(1);
        }
        let action = action.expect("fresh quiet native opportunity became usable");
        // Every poll explicitly supplies the SAME immutable original request.
        // Reading a pending receipt does not allocate another reset or credit.
        for _ in 0..64 {
            let receipt = exchange(&mut socket, &action);
            let value = field(&receipt, &["result", "value", "knowledge", "value"]);
            let phase = field(value, &["phase"]).as_str().unwrap();
            assert!(!matches!(
                phase,
                "preparing_intent" | "intent_ready" | "begun" | "failed"
            ));
            if phase == "completed" {
                assert_eq!(
                    field(value, &["completion", "control", "restored"]).as_bool(),
                    Some(true)
                );
                assert_eq!(
                    number(value, &["completion", "control", "incident_count"]),
                    1
                );
                assert_eq!(
                    number(value, &["completion", "control", "refunded_units"]),
                    0
                );
                return receipt;
            }
            pause(1);
        }
        panic!("bounded explicit polls did not observe original native reset completion");
    })
}
