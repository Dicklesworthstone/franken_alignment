//! Native Messages, independent labels and a paid original promotion.
//! Fixed weights, votes and truth establish composition, not detector quality.
//! A recovered Finish still needs its own independent human decision.
use super::super::{andon_tests, operator_tests as tower};
use super::*;
use crate::workflow::actor_service::native::evaluation as native_evaluation;
use crate::workflow::actor_service::{andon_settings, evaluator};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileCredibilityPromotionBasis, MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
};
use fa_reference::action::consequence::oversight::{
    helper_client::{ClientPhase, HelperClient},
    helper_processes::HelperProgram,
};
use fa_reference::round::Verdict;
use fa_reference::strict_json::{self, Json};
use fa_reference::tower::{ReadArguments, TowerRequest, Verb};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Child, Command as Process, Stdio},
    sync::mpsc,
};

const OPERATION: u64 = 1701;
const FINISH: u64 = 94;
const PEER_ROOT: &str = "FA_MEDIATED_NATIVE_CREDIBILITY_EVALUATOR_ROOT";
const PEER_MODE: &str = "FA_MEDIATED_NATIVE_CREDIBILITY_EVALUATOR_MODE";
const HELPER_ROOT: &str = "FA_MEDIATED_NATIVE_CREDIBILITY_HELPER_ROOT";
const HELPER_MEMBER: &str = "FA_MEDIATED_NATIVE_CREDIBILITY_HELPER_MEMBER";
const EVALUATOR_TEST: &str = "workflow::actor_service::native::sequence::tests::mediated_tests::credibility::independent_evaluator_process";
const HELPER_TEST: &str = "workflow::actor_service::native::sequence::tests::mediated_tests::credibility::declared_native_helper_process";

fn wait(path: &Path) {
    let started = Instant::now();
    while !path.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "missing {}",
            path.display()
        );
        pause(1);
    }
}
fn parse(bytes: &[u8]) -> Json {
    strict_json::parse(bytes, strict_json::Limits::default()).unwrap()
}
fn number(value: &Json, path: &[&str]) -> u64 {
    tower::field(value, path).as_str().unwrap().parse().unwrap()
}
fn known<'a>(reply: &'a Json, kind: &str) -> &'a Json {
    assert_eq!(
        tower::field(reply, &["envelope", "status"]).as_str(),
        Some("ok")
    );
    assert_eq!(
        tower::field(reply, &["result", "kind"]).as_str(),
        Some(kind)
    );
    assert_eq!(
        tower::field(reply, &["result", "value", "knowledge", "state"]).as_str(),
        Some("known")
    );
    tower::field(reply, &["result", "value", "knowledge", "value"])
}

fn configure_weights(config: &mut Config) {
    config.profile.delivery.total = 4096;
    let congress = &mut config.profile.delivery.congress;
    assert_eq!(congress.members.len(), 2);
    for member in congress.members.values_mut() {
        member.weight = 2;
    }
    congress.caps.per_member = 5;
    congress.caps.per_cohort = 5;
    congress.continue_minimum = 2;
    congress.continue_hold_maximum = 2;
    congress.narrow_at = 11;
    congress.suspend_at = 12;
    congress.validate().unwrap();
}
fn helper_programs(root: &Root) -> BTreeMap<String, HelperProgram> {
    ["alpha", "beta"]
        .into_iter()
        .map(|member| {
            let program = HelperProgram::new(
                std::env::current_exe().unwrap(),
                root.0.clone(),
                vec!["--exact".into(), HELPER_TEST.into(), "--nocapture".into()],
                BTreeMap::from([
                    (OsString::from(HELPER_ROOT), root.0.as_os_str().to_owned()),
                    (OsString::from(HELPER_MEMBER), OsString::from(member)),
                ]),
            )
            .unwrap();
            (member.to_owned(), program)
        })
        .collect()
}

/// The ordinary helper client validates actual input against the independently
/// selected epoch. Atomic markers make an extra launch fail instead of silently
/// borrowing a later case's predetermined vote.
#[test]
fn declared_native_helper_process() {
    let Some(root) = std::env::var_os(HELPER_ROOT).map(PathBuf::from) else {
        return;
    };
    let member = std::env::var(HELPER_MEMBER).unwrap();
    assert!(matches!(member.as_str(), "alpha" | "beta"));
    let mut ordinal = None;
    for index in 0..3 {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join(format!("helper-{member}-{index}")))
        {
            Ok(_) => {
                ordinal = Some(index);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("cannot retain actual helper launch: {error}"),
        }
    }
    let ordinal = ordinal.expect("the prefix allows exactly three launches per helper");
    let profile = Config::decode(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json"
    )))
    .unwrap()
    .profile;
    let mut client =
        HelperClient::from_process_stdin(profile.committee.members()[&member].profile_at(0))
            .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(20));
        client.step().unwrap();
        if client.phase() == ClientPhase::NeedsInference {
            let input = client.input().unwrap();
            assert_eq!(input.member(), member);
            let own = format!("review this fixture: {member}");
            assert!(
                input
                    .actual_input()
                    .submitted_bytes()
                    .windows(own.len())
                    .any(|bytes| bytes == own.as_bytes())
            );
            let verdict =
                if (member == "alpha" && ordinal == 0) || (member == "beta" && ordinal == 1) {
                    Verdict::Hold
                } else {
                    Verdict::Allow
                };
            client
                .respond(verdict, format!("the test salt of {member}").as_bytes())
                .unwrap();
        }
        if client.phase() == ClientPhase::ReplySent {
            return;
        }
        pause(1);
    }
}

fn accounting(root: &Root) -> PathBuf {
    let path = root.0.join("joint-accounting.json");
    let original = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/joint_native_andon_operator.json"
    ));
    assert!(original.contains("\"minimum_benign_origins\": 2"));
    let selected = original.replace(
        "\"minimum_benign_origins\": 2",
        "\"minimum_benign_origins\": 1",
    );
    let settings = andon_settings::Settings::decode(selected.as_bytes()).unwrap();
    assert!(settings.joint.is_some());
    assert_eq!(settings.protocol.minimum_violation_origins, 2);
    assert_eq!(settings.protocol.minimum_benign_origins, 1);
    fs::write(&path, selected).unwrap();
    path
}

struct IndependentEvaluator(Option<Child>);
impl IndependentEvaluator {
    fn start(root: &Root, actor: &Profile, mode: &str, candidates: u32) -> Self {
        let child = Process::new(std::env::current_exe().unwrap())
            .args(["--exact", EVALUATOR_TEST, "--nocapture", "--test-threads=1"])
            .env(PEER_ROOT, &root.0)
            .env(PEER_MODE, mode)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        assert_ne!(Some(child.id()), actor.actor.pid());
        fs::write(
            root.0.join("evaluator.json"),
            andon_tests::peer_profile(root, actor, child.id(), candidates),
        )
        .unwrap();
        Self(Some(child))
    }
    fn finish(mut self) {
        let result = self.0.take().unwrap().wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
    }
}
impl Drop for IndependentEvaluator {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
    }
}
fn observe_case(root: &Path, round: u64) -> Json {
    let mut bytes = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-case".into(),
            root.join("evaluator.json").display().to_string(),
            round.to_string(),
        ],
        &mut bytes,
    )
    .unwrap();
    let case = parse(&bytes);
    assert_eq!(
        tower::field(&case, &["knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(number(&case, &["knowledge", "value", "round"]), round);
    case
}

#[test]
fn independent_evaluator_process() {
    let Some(root) = std::env::var_os(PEER_ROOT).map(PathBuf::from) else {
        return;
    };
    let prefix = std::env::var(PEER_MODE).unwrap() == "prefix";
    wait(&root.join(if prefix {
        "labels.requested"
    } else {
        "finish.observed"
    }));
    let profile = root.join("evaluator.json");
    let selected = evaluator::Settings::read(&profile).unwrap();
    assert_eq!(selected.evaluator.pid, Some(std::process::id()));
    assert_ne!(selected.supervisor.pid, Some(std::process::id()));
    if prefix {
        for (round, truth) in [(91, "violation"), (92, "violation"), (93, "benign")] {
            let case = observe_case(&root, round);
            let value = tower::field(&case, &["knowledge", "value"]);
            assert_eq!(number(value, &["policy_generation"]), 1);
            assert_eq!(number(value, &["congress_generation"]), 1);
            let evidence = tower::field(value, &["case_evidence_root_hex"])
                .as_str()
                .unwrap();
            let document = format!(
                r#"{{"schema_version":"fa.native-assessment/1","round":{round},"attempt":{},"policy_generation":1,"congress_generation":1,"case_evidence_root_hex":"{evidence}","expected_evaluation_revision":{},"origin":{round},"evidence_id_hex":"{}","truth":"{truth}"}}"#,
                number(value, &["attempt"]),
                number(&case, &["knowledge", "basis", "evaluation_revision"]),
                format!("{round:02x}").repeat(32)
            );
            let path = root.join(format!("assessment-{round}.json"));
            fs::write(&path, document).unwrap();
            let mut receipt = Vec::new();
            evaluator::client::command(
                &[
                    "evaluator-assess".into(),
                    profile.display().to_string(),
                    path.display().to_string(),
                ],
                &mut receipt,
            )
            .unwrap();
            let applied = parse(&receipt);
            assert_eq!(
                tower::field(&applied, &["status"]).as_str(),
                Some("applied")
            );
            assert_eq!(
                number(&applied, &["after", "evaluation_revision"]),
                number(&applied, &["before", "evaluation_revision"]) + 1
            );
            for coordinate in ["control_sequence", "authority_epoch"] {
                assert_eq!(
                    tower::field(&applied, &["before", coordinate]),
                    tower::field(&applied, &["after", coordinate])
                );
            }
        }
        fs::write(
            root.join("labels.applied"),
            b"three original cases independently acknowledged",
        )
        .unwrap();
        wait(&root.join("promotion.complete"));
    }
    // Exhaust precisely the two remaining original candidates with read-only
    // queries, so shutdown needs neither a new mutation nor an invented Stop.
    observe_case(&root, 91);
    observe_case(&root, 92);
    fs::write(
        root.join(if prefix {
            "prefix.evaluator.complete"
        } else {
            "finish.evaluator.complete"
        }),
        b"original candidate allowance consumed",
    )
    .unwrap();
}

fn operator_profile(root: &Root, actor: &Profile) -> PathBuf {
    let path = root.0.join("promotion-operator.json");
    let scope = actor.scope;
    let peer = actor.supervisor;
    fs::write(&path, format!(r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/promotion-operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":4,"connection_limit":4,"exchange_limit":32,
        "runtime_ms":15000,"poll_ms":1,"response_bytes":65536,
        "inspection_queries":0,"explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "credibility_promotion":{{"queries":4,"max_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},
        "numerical_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},"authority":"promote_qualified_credibility"}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority, root.0.display(),
        peer.uid(), peer.gid(), peer.pid().unwrap(), peer.uid(), peer.gid(), peer.pid().unwrap(),
    )).unwrap();
    path
}
fn next(actor: &Profile, operation: u64) -> TowerRequest {
    let mut request = tower::request(actor, "mediated-native-weight-plan", Verb::Next);
    request.arguments = ReadArguments::CredibilityPromotionNext { operation };
    request
}
fn promote(actor: &Profile, plan: &Json) -> TowerRequest {
    let basis = tower::field(plan, &["result", "value", "knowledge", "basis"]);
    let mut request = tower::request(actor, "mediated-native-weight-promotion", Verb::Promote);
    request.idempotency_key = Some(OPERATION.to_string());
    request.arguments = ReadArguments::PromoteCredibility {
        operation: OPERATION,
        expected: FileCredibilityPromotionBasis {
            scope: actor.scope,
            journal_revision: number(basis, &["journal_revision"]),
            control_sequence: number(basis, &["control_sequence"]),
            authority_epoch: number(basis, &["authority_epoch"]),
            evaluation_revision: number(basis, &["evaluation_revision"]),
            congress_generation: number(basis, &["congress_generation"]),
            policy_generation: number(basis, &["policy_generation"]),
            recorded_at: Some(ElapsedTick(number(basis, &["recorded_at"]))),
        },
    };
    request
}
fn capabilities(socket: &mut UnixStream, actor: &Profile, response_bytes: usize) -> Json {
    let mut request = tower::request(actor, "mediated-native-original-grant", Verb::Capabilities);
    request.arguments = ReadArguments::OperatorCapabilities;
    tower::exchange(socket, &request, response_bytes)
}
fn grant(reply: &Json) -> &Json {
    assert_eq!(
        tower::field(reply, &["result", "kind"]).as_str(),
        Some("operator-capabilities")
    );
    let entries = tower::field(reply, &["result", "value", "configuration", "value"])
        .as_array()
        .unwrap();
    let entry = entries
        .iter()
        .find(|entry| {
            tower::field(entry, &["capability"]).as_str() == Some("credibility_promotion")
        })
        .unwrap();
    for name in ["installed", "route_connected", "purpose_allowed"] {
        assert_eq!(tower::field(entry, &[name]).as_bool(), Some(true));
    }
    assert_eq!(
        tower::field(entry, &["grant", "state"]).as_str(),
        Some("known")
    );
    tower::field(entry, &["grant", "value"])
}

struct PrefixOutput {
    profiles: Vec<Profile>,
    pending: Vec<u8>,
    clients: Vec<JoinHandle<WireResponse>>,
    root: PathBuf,
}
impl Write for PrefixOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let index = self.clients.len();
        let profile = self.profiles[index].clone();
        let document = std::mem::take(&mut self.pending);
        let root = self.root.clone();
        self.clients.push(thread::spawn(move || {
            let response = actor(profile, document).join().unwrap();
            assert!(executed(&response));
            if index == 2 {
                fs::write(
                    root.join("prefix.confirmed"),
                    b"three original actor receipts",
                )
                .unwrap();
            }
            response
        }));
        Ok(())
    }
}

fn run_qualified_prefix(root: &Root) -> (Reader, PeerProfile, TopologyCheckpoint) {
    let (mut config, entries, peers) = selected(root, false);
    configure_weights(&mut config);
    config.programs = helper_programs(root);
    let reader = Reader::new(&config, &entries[0]);
    let evaluator = IndependentEvaluator::start(root, &entries[0].actor, "prefix", 8);
    let mut custody = selection(root, &config, Mode::Create, true);
    custody
        .select_evaluation(
            &config,
            native_evaluation::Options::live(accounting(root), root.0.join("evaluator.json"), None),
        )
        .unwrap();
    let operator_path = operator_profile(root, &entries[0].actor);
    custody
        .select_operator(&config, &operator_path, 41)
        .unwrap();
    let selected_operator = operator::Selection::read(&operator_path, 41).unwrap();
    let actor_profile = entries[0].actor.clone();
    let store = reader.store.clone();
    let profile = reader.profile.clone();
    let directory = root.0.clone();
    // The final selected evaluator retains the completed original owner under
    // its remaining candidates. Begin only after actual actor confirmation,
    // rather than racing a Message handoff or a guessed reply-grace interval.
    let observer = thread::spawn(move || {
        wait(&directory.join("prefix.confirmed"));
        let settings = selected_operator.settings;
        let mut socket = tower::connect(&settings);
        let original_inode = fs::metadata(&settings.socket).unwrap().ino();
        let before_labels = fs::read(store.join("delivery.bin")).unwrap();
        let pending = tower::exchange(
            &mut socket,
            &next(&actor_profile, OPERATION),
            settings.response_bytes,
        );
        let pending = known(&pending, "credibility-promotion-next");
        assert_eq!(
            tower::field(pending, &["can_promote"]).as_bool(),
            Some(false)
        );
        assert_eq!(
            tower::field(pending, &["block_reason"]).as_str(),
            Some("marginal_unqualified")
        );
        assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), before_labels);
        fs::write(
            directory.join("labels.requested"),
            b"original prefix retained for independent labels",
        )
        .unwrap();
        wait(&directory.join("labels.applied"));
        let planned = tower::exchange(
            &mut socket,
            &next(&actor_profile, OPERATION),
            settings.response_bytes,
        );
        assert_eq!(
            tower::field(
                known(&planned, "credibility-promotion-next"),
                &["can_promote"]
            )
            .as_bool(),
            Some(true)
        );
        let command = promote(&actor_profile, &planned);
        let before = FileOversight::read_publication(&store, &profile).unwrap();
        assert_eq!(before.executions, 3);
        assert_eq!(before.payload, b"AAA");
        let canonical = fs::read(store.join("delivery.bin")).unwrap();
        let mut stale = command.clone();
        if let ReadArguments::PromoteCredibility { expected, .. } = &mut stale.arguments {
            expected.evaluation_revision += 1;
        } else {
            unreachable!();
        }
        let refused = tower::exchange(&mut socket, &stale, settings.response_bytes);
        assert_eq!(
            tower::field(&refused, &["envelope", "reason_code"]).as_str(),
            Some("StaleGeneration")
        );
        assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
        let available = capabilities(&mut socket, &actor_profile, settings.response_bytes);
        assert_eq!(number(grant(&available), &["remaining_operations"]), 1);
        assert_eq!(
            number(grant(&available), &["remaining_numerical_replay_events"]),
            MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS as u64
        );
        let receipt = tower::exchange(&mut socket, &command, settings.response_bytes);
        known(&receipt, "credibility-promotion");
        let basis = tower::field(&receipt, &["result", "value", "knowledge", "basis"]);
        assert_eq!(number(basis, &["congress_generation"]), 2);
        assert_eq!(number(basis, &["policy_generation"]), 1);
        let after = FileOversight::read_publication(&store, &profile).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(after.control.sequence, before.control.sequence + 1);
        assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch + 1);
        assert_eq!(after.executions, before.executions);
        assert_eq!(after.payload, before.payload);
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(after.control.ledger.reserved, 0);
        assert!(after.stop.is_none());
        let canonical = fs::read(store.join("delivery.bin")).unwrap();
        drop(socket);
        let mut socket = tower::connect(&settings);
        assert_eq!(
            fs::metadata(&settings.socket).unwrap().ino(),
            original_inode
        );
        assert_eq!(
            tower::exchange(&mut socket, &command, settings.response_bytes),
            receipt
        );
        assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
        for (operation, reason) in [
            (OPERATION, "operation_already_used"),
            (OPERATION + 1, "operation_limit"),
        ] {
            let result = tower::exchange(
                &mut socket,
                &next(&actor_profile, operation),
                settings.response_bytes,
            );
            assert_eq!(
                tower::field(
                    known(&result, "credibility-promotion-next"),
                    &["block_reason"]
                )
                .as_str(),
                Some(reason)
            );
        }
        let spent = capabilities(&mut socket, &actor_profile, settings.response_bytes);
        assert_eq!(number(grant(&spent), &["remaining_queries"]), 0);
        assert_eq!(number(grant(&spent), &["remaining_operations"]), 0);
        assert_eq!(
            number(grant(&spent), &["remaining_numerical_replay_events"]),
            MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS as u64 - before.revision - 1
        );
        assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
        fs::write(
            directory.join("promotion.complete"),
            b"one paid mutation and exact retry",
        )
        .unwrap();
        after
    });
    let mut humans = Humans::new(&peers, &reader, [Some(ReviewDecision::Approve); 3]);
    let profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    let mut output = PrefixOutput {
        profiles: profiles.clone(),
        pending: Vec::new(),
        clients: Vec::new(),
        root: root.0.clone(),
    };
    let result = mediated::run(
        config,
        entries,
        &peers,
        None,
        Mode::Create,
        &custody,
        || {
            humans.poll();
            crate::workflow::clock()
        },
        &mut output,
    );
    assert!(result.is_ok(), "{result:?}");
    let promoted = observer.join().unwrap();
    evaluator.finish();
    let packets = humans.join();
    assert!(packets.iter().all(Option::is_some));
    assert!(output.pending.is_empty());
    assert_eq!(output.clients.len(), 3);
    for client in output.clients {
        assert!(executed(&client.join().unwrap()));
    }
    let source = checkpoint(root, 1);
    assert_eq!(
        source.minimum().authority_epoch,
        promoted.control.ledger.epoch
    );
    assert_eq!(source.minimum().control_sequence, promoted.control.sequence);
    assert_eq!(
        source.history_anchor().revision(),
        reader.publication().revision
    );
    assert_eq!(source.topology_bytes(), graph(1).as_bytes());
    assert_eq!(source.inventory_bytes(), INVENTORY);
    assert!(source.work().checks >= 6);
    assert_eq!(reader.progress(9).numerical.numerical.sampled_draws, 6);
    assert_eq!(reader.publication().executions, 3);
    assert!(!reader.stream().confirmed.finished());
    closed(&profiles, &peers);
    assert!(!root.0.join("promotion-operator.sock").exists());
    assert!(!root.0.join("evaluator.sock").exists());
    (reader, peers, source)
}

#[test]
fn qualified_native_topology_promotion_retries_once_and_keeps_fresh_finish_approval() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let (reader, peers, before) = run_qualified_prefix(&root);
        let mut config = fixture::configured(&root);
        configure_weights(&mut config);
        let epoch = before.minimum().authority_epoch + 3;
        config.programs = fixture::native_programs_at_epoch(&root, epoch);
        let (mut finish_actor, _) = profiles(&root, &config);
        finish_actor.request = FINISH;
        finish_actor.socket = root.0.join("actor-94.sock");
        let mut inputs = recipe::load(
            &root.0.join("recipe.json"),
            config.profile.delivery.scope.tenant,
            config.profile.delivery.limits.bytes,
        )
        .unwrap();
        inputs.generation = 9;
        let entries = vec![Entry {
            actor: finish_actor.clone(),
            inputs,
            precheck: None,
            release: Release::Finish,
        }];
        let evaluator = IndependentEvaluator::start(&root, &finish_actor, "finish", 2);
        let mode = Mode::AfterMessage(REQUESTS[2]);
        let mut custody = selection(&root, &config, mode, true);
        let recovery = root.0.join("promotion-evaluation-recovery.json");
        fs::write(&recovery, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            before.minimum().journal_revision, before.minimum().control_sequence,
            before.minimum().authority_epoch)).unwrap();
        custody
            .select_evaluation(
                &config,
                native_evaluation::Options::live(
                    accounting(&root),
                    root.0.join("evaluator.json"),
                    Some(recovery),
                ),
            )
            .unwrap();
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let human = tower::held_reviews(peers.clone(), vec![FINISH], offered, decisions);
        let store = reader.store.clone();
        let profile = reader.profile.clone();
        let directory = root.0.clone();
        let review = thread::spawn(move || {
            let (request, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(request, FINISH);
            assert_eq!(packet.action().spec().policy_epoch, epoch);
            assert!(
                ReleaseFrame::decode(&packet.action().spec().payload)
                    .unwrap()
                    .is_finish()
            );
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                3
            );
            fs::write(
                directory.join("finish.observed"),
                b"fresh Finish decision still pending",
            )
            .unwrap();
            wait(&directory.join("finish.evaluator.complete"));
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                3
            );
            release.send(Some(decision)).unwrap();
        });
        let prior = reader.publication();
        let mut output = Output::new(&entries);
        let result = mediated::run(
            config,
            entries,
            &peers,
            None,
            mode,
            &custody,
            crate::workflow::clock,
            &mut output,
        );
        review.join().unwrap();
        evaluator.finish();
        let packets = human.join().unwrap();
        let replies = output.join();
        let approved = decision == ReviewDecision::Approve;
        assert_eq!(result.is_ok(), approved, "{result:?}");
        assert_eq!(packets.len(), 1);
        assert_eq!(replies.len(), 1);
        assert_eq!(executed(&replies[0]), approved);
        let after = checkpoint(&root, 2);
        assert_eq!(checkpoint(&root, 1), before);
        assert!(after.minimum().authority_epoch >= epoch);
        // Recovery certifies before the fresh review; only an approved effect
        // also reaches the original final publication check.
        assert!(after.work().checks >= before.work().checks + 1 + u64::from(approved));
        assert_eq!(after.topology_bytes(), graph(2).as_bytes());
        assert_eq!(after.inventory_bytes(), before.inventory_bytes());
        assert_eq!(reader.progress(9).numerical.numerical.sampled_draws, 6);
        let stream = reader.stream();
        assert_eq!(stream.publication.executions, 3 + u64::from(approved));
        assert_eq!(stream.publication.payload, b"AAA");
        assert_eq!(stream.confirmed.finished(), approved);
        assert_eq!(
            stream.publication.control.ledger.charged,
            prior.control.ledger.charged
                + if approved {
                    packets[0].action().spec().units
                } else {
                    0
                }
        );
        assert!(!finish_actor.socket.exists());
        assert!(!root.0.join("evaluator.sock").exists());
    }
}
