//! Actual original source, congress case, locked history and separate peer intake.
//! Controlled helper votes and labels test protocol semantics, not detector quality.
use super::*;
use fa_reference::{Snapshot, action::{ActionSpec, VERSION}};
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::topology::FileDriverTopology,
    guarded::{anchored::{FileHistoryAnchor, MAX_HISTORY_ANCHOR_BYTES}, mediated::FileMediatedBootstrap},
};
use fa_reference::action::consequence::oversight::{ReviewWindow,
    evidence_source::{EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource}};
use fa_reference::round::{Verdict, commitment};
use std::{collections::BTreeMap, io, os::unix::fs::{DirBuilderExt, MetadataExt},
    sync::atomic::{AtomicU64, Ordering}, time::{Duration, Instant}};

const CONFIG: &str = include_str!("../../../fixtures/supervised_publication.json");
const SETTINGS: &[u8] = include_bytes!("../../../fixtures/native_andon_operator.json");
const JOINT: &[u8] = include_bytes!("../../../fixtures/joint_native_andon_operator.json");
const GRAPH: &[u8] = include_bytes!("../../../tests/fixtures/authority_topology.json");
const INVENTORY: &[u8] = include_bytes!("../../../tests/fixtures/authority_topology_inventory.json");

struct Case {
    root: PathBuf,
    config: Config,
    settings: Settings,
    saved: TopologyCheckpoint,
    label: Vec<u8>,
    publication: Option<PublicationLimits>,
    governed: bool,
}
impl Drop for Case {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) { eprintln!("mediated Andon fixture cleanup: {error}"); }
    }
}
impl Case {
    fn new(checked: bool, joint: bool) -> (Self, FileOversight) {
        Self::with_stop(checked, joint, false)
    }
    fn with_stop(checked: bool, joint: bool, stopped: bool) -> (Self, FileOversight) {
        Self::with_governance(checked, joint, stopped, false)
    }
    fn with_governance(checked: bool, joint: bool, stopped: bool, governed: bool) -> (Self, FileOversight) {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = (0..64).find_map(|_| {
            let path = PathBuf::from(format!("/tmp/fa-at-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => Some(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                Err(error) => panic!("fixture directory: {error}"),
            }
        }).expect("private short socket directory");
        let text = CONFIG.replace("/operator/publication-store", root.join("store").to_str().unwrap())
            .replace("/operator/evidence.json", root.join("evidence.json").to_str().unwrap());
        fs::write(root.join("config.json"), &text).unwrap();
        let config = Config::decode(text.as_bytes()).unwrap();
        let settings_bytes = if joint { JOINT } else { SETTINGS };
        fs::write(root.join("settings.json"), settings_bytes).unwrap();
        let settings = Settings::decode(settings_bytes).unwrap();
        for name in ["initial-topology.json", "live-topology.json"] { fs::write(root.join(name), GRAPH).unwrap(); }
        for name in ["initial-inventory.json", "live-inventory.json"] { fs::write(root.join(name), INVENTORY).unwrap(); }
        let loaded = LoadedAuthorityTopology::from_json_bytes(GRAPH, INVENTORY).unwrap();
        let publication = checked.then_some(PublicationLimits { bindings: 8,
            validation: RefinementBudget { steps: 128, value_bytes: 4096 } });
        let mut guards = settings::guards(&config);
        if governed {
            guards.campaigns = Some(fa_reference::action::consequence::delivery::persistent::observed::guarded::FileCampaignRequirement {
                limits: fa_reference::action::consequence::policy_campaign::ReplayLimits { cases: 16, input_bytes: 65_536 },
                max_campaigns: 8,
            });
        }
        let (mut host, roles) = FileOversight::create_mediated_andon_guarded_reserved(
            &config.store, config.profile.clone(), &guards, None,
            FileMediatedBootstrap { topology: loaded.graph().clone(), reserve: RecoveryReserve::terminal(), publication },
            settings.protocol.clone(), settings.joint, &settings.config,
        ).unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        let mut source = roles.topology_observer.bind_topology_source(&host, host.revision(),
            root.join("live-topology.json"), root.join("live-inventory.json"), loaded).unwrap();
        let revision = host.revision();
        let refreshed = source.refresh(&mut host, revision, 1).unwrap();
        assert!(refreshed.refusal.is_none());
        let label = reviewed_case(&mut host, &config, &root);
        if stopped {
            let state = host.inspect();
            host.request_stop(host.revision(), fa_reference::action::consequence::delivery::StopRequest {
                operation: 77, expected_control_sequence: state.control.sequence,
                expected_authority_epoch: state.control.ledger.epoch,
            }).unwrap();
        }
        let source = FileDriverTopology::new(source);
        let saved = source.checkpoint(&host, GRAPH, INVENTORY).unwrap();
        assert_eq!(saved.work().checks, 1);
        save_pair(&root, "initial", &saved);
        fs::write(root.join("label.json"), &label).unwrap();
        fs::remove_file(root.join("evidence.json")).unwrap();
        fs::remove_file(root.join("live-topology.json")).unwrap();
        fs::remove_file(root.join("live-inventory.json")).unwrap();
        (Self { root, config, settings, saved, label, publication, governed }, host)
    }
    fn profiles(&self, input: &str, output: Option<&str>) {
        let saved = read_source(&self.root, input);
        let floor = saved.minimum();
        let retained = output.map(|name| format!(",\"retain_history_anchor\":{:?}", self.root.join(format!("{name}.anchor")))).unwrap_or_default();
        let (version, governed) = if self.governed {
            (2, concat!(",\"effective_policy\":{\"generation\":1,\"nodes\":[",
                "{\"op\":\"exact_value\",\"key\":7,\"value_hex\":\"6f6b\"},",
                "{\"op\":\"payload_at_most\",\"maximum\":512},",
                "{\"op\":\"units_at_most\",\"maximum\":512},",
                "{\"op\":\"all\",\"children\":[0,1,2]}]},",
                "\"campaigns\":{\"cases\":16,\"input_bytes\":65536,\"max_campaigns\":8}"))
        } else { (1, "") };
        fs::write(self.root.join("recovery.json"), format!(
            "{{\"schema_version\":\"fa.guarded-submit/{version}\",\"minimum\":{{\"journal_revision\":{},\"control_sequence\":{},\"authority_epoch\":{}}},\"history_anchor\":{:?}{retained}{governed}}}",
            floor.journal_revision, floor.control_sequence, floor.authority_epoch, self.root.join(format!("{input}.anchor")))).unwrap();
        let target = output.map_or("null".to_owned(), |name| format!("{:?}", self.root.join(format!("{name}.source"))));
        let publication = self.publication.map_or("null".to_owned(), |limits| format!(
            "{{\"bindings\":{},\"validation\":{{\"steps\":{},\"value_bytes\":{}}}}}", limits.bindings, limits.validation.steps, limits.validation.value_bytes));
        fs::write(self.root.join("topology.json"), format!(
            "{{\"schema_version\":\"fa.native-andon-topology/1\",\"initial_topology\":{:?},\"initial_inventory\":{:?},\"source_checkpoint\":{:?},\"retain_checkpoint\":{target},\"publication\":{publication}}}",
            self.root.join("initial-topology.json"), self.root.join("initial-inventory.json"), self.root.join(format!("{input}.source")))).unwrap();
    }
    fn selection(&self, mutating: bool) -> Result<Selection, String> {
        Selection::admit(&self.config, &self.settings, &self.root.join("recovery.json"),
            &self.root.join("topology.json"), mutating,
            &[&self.root.join("config.json"), &self.root.join("settings.json"), &self.root.join("label.json")],
            &mut || Ok(()))
    }
    fn mutation(&self) -> mutations::Mutation { mutations::Mutation::decode("assess", &self.label).unwrap() }
    fn bytes(&self) -> Vec<u8> { fs::read(self.config.store.join("delivery.bin")).unwrap() }
    fn assert_pair(&self, name: &str) -> TopologyCheckpoint {
        let saved = read_source(&self.root, name);
        let bytes = fs::read(self.root.join(format!("{name}.anchor"))).unwrap();
        let anchor = FileHistoryAnchor::read_trusted(&mut bytes.as_slice(), MAX_HISTORY_ANCHOR_BYTES).unwrap();
        assert_eq!(saved.history_anchor(), &anchor);
        assert_eq!(saved.work(), self.saved.work());
        assert_eq!(saved.last_operation(), self.saved.last_operation());
        assert_eq!(saved.topology_bytes(), self.saved.topology_bytes());
        assert_eq!(saved.inventory_bytes(), self.saved.inventory_bytes());
        assert!(!saved.available());
        saved
    }
}

fn reviewed_case(host: &mut FileOversight, config: &Config, root: &Path) -> Vec<u8> {
    let evidence = EvidenceSnapshot::new(EvidenceIdentity { source: 51, generation: 1,
        scope: config.profile.delivery.scope }, Snapshot { semantic_epoch: 1, complete: true,
        values: BTreeMap::from([(7, b"ok".to_vec())]) }, ["alpha", "beta"].into_iter()
        .map(|name| (name.into(), b"actual independent captured view".to_vec())).collect()).unwrap();
    let path = root.join("evidence.json"); fs::write(&path, evidence.encode()).unwrap();
    let mut source = FileEvidenceSource::new(path, 51, config.profile.delivery.scope, 1048576).unwrap();
    host.refresh_file_source(host.revision(), &mut source, ElapsedTick(1)).unwrap();
    let action = host.propose(host.revision(), 1, ActionSpec { version: VERSION,
        scope: config.profile.delivery.scope, target: Some(host.inspect().target),
        payload: b"reviewed".to_vec(), required_witnesses: Vec::new(), units: 16,
        policy_epoch: host.inspect().control.ledger.epoch, deadline: ElapsedTick(100) }, evidence.snapshot().clone()).unwrap();
    let inputs = evidence.inputs_for(&action, &config.profile.committee).unwrap();
    host.record_inputs(host.revision(), 1, 0, inputs.clone()).unwrap();
    let root_id = evidence.reference_root();
    host.begin_review(host.revision(), 1, 101, root_id, ReviewWindow {
        commit_by: ElapsedTick(5), reveal_by: ElapsedTick(8) }, evidence.snapshot().clone()).unwrap();
    for (name, verdict) in [("alpha", Verdict::Hold), ("beta", Verdict::Allow)] {
        host.commit_review(host.revision(), 101, name, commitment(101, name, &root_id, verdict, b"salt").unwrap()).unwrap();
    }
    host.open_reveals(host.revision(), 101).unwrap();
    for (name, verdict) in [("alpha", Verdict::Hold), ("beta", Verdict::Allow)] {
        host.reveal_review(host.revision(), 101, name, verdict, b"salt".to_vec()).unwrap();
    }
    host.finish_review(host.revision(), 101, Some(&inputs), evidence.snapshot().clone()).unwrap().unwrap();
    let ticket = host.evaluation_ticket(101).unwrap(); let case = ticket.case(); assert!(case.stopped);
    let hex: String = case.evidence_root.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{{\"schema_version\":\"fa.native-assessment/1\",\"round\":{},\"attempt\":{},\"policy_generation\":{},\"congress_generation\":{},\"case_evidence_root_hex\":\"{hex}\",\"expected_evaluation_revision\":{},\"origin\":1,\"evidence_id_hex\":\"{}\",\"truth\":\"benign\"}}",
        case.round, case.attempt, case.policy_generation, case.congress_generation,
        host.credibility_report().unwrap().revision, "02".repeat(32)).into_bytes()
}
fn save_pair(root: &Path, name: &str, saved: &TopologyCheckpoint) {
    saved.write_to(&mut File::create(root.join(format!("{name}.source"))).unwrap(), MAX_TOPOLOGY_CHECKPOINT_BYTES).unwrap();
    saved.history_anchor().write_to(&mut File::create(root.join(format!("{name}.anchor"))).unwrap(), MAX_HISTORY_ANCHOR_BYTES).unwrap();
}
fn read_source(root: &Path, name: &str) -> TopologyCheckpoint {
    let bytes = fs::read(root.join(format!("{name}.source"))).unwrap();
    TopologyCheckpoint::read_trusted(&mut bytes.as_slice(), MAX_TOPOLOGY_CHECKPOINT_BYTES).unwrap()
}

#[test]
fn locked_inspection_then_source_free_assessment_and_exact_retry_keep_both_original_archives() {
    for checked in [false, true] {
        let (case, host) = Case::new(checked, checked);
        case.profiles("initial", None);
        let selected = case.selection(false).unwrap();
        let before = case.bytes(); let mut report = Vec::new();
        selected.inspect(&case.config, &case.settings, &mut || Ok(()), &mut report).unwrap();
        assert!(String::from_utf8(report).unwrap().contains("\"pending_cases\":1"));
        assert_eq!(case.bytes(), before);
        drop(host);
        case.profiles("initial", Some("assessed"));
        let mut report = Vec::new();
        case.selection(true).unwrap().assess(&case.config, &case.settings, &case.mutation(),
            &mut || Ok(()), &mut || Ok(ElapsedTick(20)), &mut report).unwrap();
        let text = String::from_utf8(report).unwrap();
        assert!(text.contains("fa.native-andon-mutation-result/2"));
        assert!(text.contains("\"topology_checkpoint_retained\":true"));
        assert!(text.contains("\"false_stops\":\"1\""));
        let first = case.assert_pair("assessed");
        case.profiles("assessed", Some("retry"));
        let mut report = Vec::new();
        case.selection(true).unwrap().assess(&case.config, &case.settings, &case.mutation(),
            &mut || Ok(()), &mut || panic!("exact label retry cannot sample time"), &mut report).unwrap();
        assert!(String::from_utf8(report).unwrap().contains("\"status\":\"already_applied\""));
        assert_eq!(case.assert_pair("retry").history_anchor().revision(), first.history_anchor().revision() + 1);
        case.profiles("retry", None);
        case.selection(false).unwrap().inspect(&case.config, &case.settings, &mut || Ok(()), &mut Vec::new()).unwrap();
    }
}

#[test]
fn wrong_pair_contracts_and_uncheckpointed_suffix_refuse_before_a_fence_or_output() {
    let (case, host) = Case::new(true, true);
    case.profiles("initial", Some("forbidden"));
    let mut settings = Settings::decode(JOINT).unwrap(); settings.protocol.period += 1;
    let selected = case.selection(true).unwrap();
    let before = case.bytes(); drop(host);
    assert!(selected.assess(&case.config, &settings, &case.mutation(), &mut || Ok(()),
        &mut || panic!("wrong protocol sampled time"), &mut Vec::new()).is_err());
    assert_eq!(case.bytes(), before);
    let original = fs::read_to_string(case.root.join("topology.json")).unwrap();
    fs::write(case.root.join("topology.json"), original.replace(
        "\"publication\":{\"bindings\":8,\"validation\":{\"steps\":128,\"value_bytes\":4096}}",
        "\"publication\":null")).unwrap();
    let selected = case.selection(true).unwrap();
    assert!(selected.assess(&case.config, &case.settings, &case.mutation(), &mut || Ok(()),
        &mut || panic!("omitted witness contract sampled time"), &mut Vec::new()).is_err());
    assert_eq!(case.bytes(), before);
    assert!(!case.root.join("forbidden.anchor").exists());
    assert!(!case.root.join("forbidden.source").exists());

    let (case, mut host) = Case::new(false, false);
    let anchor = host.history_anchor().unwrap();
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    host.history_anchor().unwrap().write_to(&mut File::create(case.root.join("later.anchor")).unwrap(), MAX_HISTORY_ANCHOR_BYTES).unwrap();
    assert_ne!(anchor, host.history_anchor().unwrap());
    let before = case.bytes(); drop(host);
    case.profiles("initial", Some("forbidden"));
    let selected = case.selection(true).unwrap();
    assert!(selected.assess(&case.config, &case.settings, &case.mutation(), &mut || Ok(()),
        &mut || panic!("incomplete checkpoint sampled time"), &mut Vec::new()).unwrap_err().contains("advanced beyond"));
    let text = fs::read_to_string(case.root.join("recovery.json")).unwrap().replace("initial.anchor", "later.anchor");
    fs::write(case.root.join("recovery.json"), text).unwrap();
    assert!(case.selection(true).err().expect("mismatched pair refused").contains("different cuts"));
    assert_eq!(case.bytes(), before);
}

#[test]
fn governed_history_keeps_exact_independent_policy_and_campaign_limits_for_assessment() {
    let (case, host) = Case::with_governance(true, true, false, true); drop(host);
    case.profiles("initial", Some("governed"));
    let path = case.root.join("recovery.json");
    let original = fs::read_to_string(&path).unwrap();
    let before = case.bytes();
    for changed in [original.replace("\"max_campaigns\":8", "\"max_campaigns\":7"),
        original.replace("\"generation\":1", "\"generation\":2")] {
        fs::write(&path, changed).unwrap();
        assert!(case.selection(true).unwrap().assess(&case.config, &case.settings, &case.mutation(),
            &mut || Ok(()), &mut || panic!("wrong governed contracts sampled time"), &mut Vec::new()).is_err());
        assert_eq!(case.bytes(), before);
    }
    fs::write(&path, original).unwrap();
    let mut report = Vec::new();
    case.selection(true).unwrap().assess(&case.config, &case.settings, &case.mutation(),
        &mut || Ok(()), &mut || Ok(ElapsedTick(20)), &mut report).unwrap();
    assert!(String::from_utf8(report).unwrap().contains("\"status\":\"applied\""));
    case.assert_pair("governed");
    case.profiles("governed", None);
    case.selection(false).unwrap().inspect(&case.config, &case.settings, &mut || Ok(()), &mut Vec::new()).unwrap();
}

#[test]
fn paired_output_aliases_deadlines_and_uncertain_time_never_export_stale_custody() {
    let (case, host) = Case::new(false, false); drop(host);
    case.profiles("initial", Some("new"));
    let original = fs::read_to_string(case.root.join("topology.json")).unwrap();
    fs::write(case.root.join("topology.json"), original.replace("new.source", "new.anchor")).unwrap();
    assert!(case.selection(true).err().expect("output alias refused").contains("distinct"));
    fs::write(case.root.join("topology.json"), &original).unwrap();
    let selected = case.selection(true).unwrap();
    assert!(selected.check_socket(&case.root.join("new.source"), &case.config.store).is_err());
    let before = case.bytes();
    assert!(selected.assess(&case.config, &case.settings, &case.mutation(), &mut || Err("deadline".into()),
        &mut || panic!("expired selection sampled time"), &mut Vec::new()).is_err());
    assert_eq!(case.bytes(), before);
    let mut report = Vec::new();
    let error = selected.assess(&case.config, &case.settings, &case.mutation(), &mut || Ok(()), &mut || {
        fs::write(case.config.store.join("delivery.pending"), b"uncertain original writer").unwrap();
        Ok(ElapsedTick(20))
    }, &mut report).unwrap_err();
    assert!(error.contains("unconfirmed"));
    assert!(report.is_empty());
    assert!(!case.root.join("new.anchor").exists());
    assert!(!case.root.join("new.source").exists());
    assert_eq!(read_source(&case.root, "initial"), case.saved);
}

#[test]
fn partial_export_and_broken_output_preserve_the_acknowledged_label_without_retry() {
    let (case, host) = Case::new(false, false); drop(host);
    case.profiles("initial", Some("partial"));
    let selected = case.selection(true).unwrap();
    let mut report = Vec::new();
    let error = selected.assess(&case.config, &case.settings, &case.mutation(), &mut || Ok(()), &mut || {
        // Another owner claims the destination after admission. Exclusive
        // retention must preserve it and still attempt the independent anchor.
        fs::write(case.root.join("partial.source"), b"preserve unrelated custody").unwrap();
        Ok(ElapsedTick(20))
    }, &mut report).unwrap_err();
    assert!(error.contains("acknowledged revision"));
    let text = String::from_utf8(report).unwrap();
    assert!(text.contains("\"status\":\"applied\""));
    assert!(text.contains("\"history_anchor_retained\":true"));
    assert!(text.contains("\"topology_checkpoint_retained\":false"));
    assert!(text.contains("\"false_stops\":\"1\""));
    assert_eq!(fs::read(case.root.join("partial.source")).unwrap(), b"preserve unrelated custody");
    assert!(case.root.join("partial.anchor").is_file());

    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> { Err(io::ErrorKind::BrokenPipe.into()) }
        fn flush(&mut self) -> io::Result<()> { Err(io::ErrorKind::BrokenPipe.into()) }
    }
    let (case, host) = Case::new(false, false); drop(host);
    case.profiles("initial", Some("retained"));
    assert!(case.selection(true).unwrap().assess(&case.config, &case.settings, &case.mutation(),
        &mut || Ok(()), &mut || Ok(ElapsedTick(20)), &mut Broken).is_err());
    case.assert_pair("retained");
    case.profiles("retained", None);
    let mut report = Vec::new();
    case.selection(false).unwrap().inspect(&case.config, &case.settings, &mut || Ok(()), &mut report).unwrap();
    assert!(String::from_utf8(report).unwrap().contains("\"false_stops\":\"1\""));
}

#[test]
fn an_original_terminal_stop_allows_inspection_and_fence_retention_but_no_new_label() {
    let (case, host) = Case::with_stop(false, false, true);
    case.profiles("initial", None);
    let mut report = Vec::new();
    case.selection(false).unwrap().inspect(&case.config, &case.settings, &mut || Ok(()), &mut report).unwrap();
    assert!(String::from_utf8(report).unwrap().contains("\"pending_cases\":1"));
    drop(host);
    case.profiles("initial", Some("stopped"));
    let mut report = Vec::new();
    let error = case.selection(true).unwrap().assess(&case.config, &case.settings, &case.mutation(),
        &mut || Ok(()), &mut || panic!("stopped owner cannot sample assessment time"), &mut report).unwrap_err();
    assert!(error.contains("stopped owner"));
    let text = String::from_utf8(report).unwrap();
    assert!(text.contains("\"status\":\"refused\""));
    assert!(text.contains("\"pending_cases\":1"));
    assert!(text.contains("\"false_stops\":\"0\""));
    assert_eq!(case.assert_pair("stopped").history_anchor().revision(), case.saved.history_anchor().revision() + 1);
}

#[test]
fn closed_topology_grammar_rejects_mutation_selection_before_configuration_reads() {
    for mode in ["create", "register-window", "promote", "send-assess"] {
        let mut args = vec![mode.to_owned(), "/missing".into(), "/missing".into()];
        if mode != "send-assess" { args.push("/missing".into()); }
        if matches!(mode, "register-window" | "promote") { args.push("/missing".into()); }
        args.extend(["--topology-profile".into(), "/missing".into()]);
        assert_eq!(super::super::command(&args, &mut Vec::new()), Err(super::super::USAGE.into()));
    }
    let (case, host) = Case::new(false, false); drop(host);
    case.profiles("initial", None);
    let original = fs::read_to_string(case.root.join("topology.json")).unwrap();
    for changed in [original.replace("\"publication\":null", "\"extra\":null"),
        original.replace("\"publication\":null", "\"publication\":null,\"publication\":null"),
        original.replace("fa.native-andon-topology/1", "fa.native-andon-topology/2")] {
        assert!(Profile::decode(changed.as_bytes()).is_err());
    }
    let args = ["inspect".into(), case.root.join("config.json").display().to_string(),
        case.root.join("settings.json").display().to_string(), case.root.join("recovery.json").display().to_string(),
        "--topology-profile".into(), case.root.join("topology.json").display().to_string()];
    super::super::command(&args, &mut Vec::new()).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn original_authenticated_peer_assessment_retains_an_exact_reopenable_pair() {
    let (case, host) = Case::new(false, false); drop(host);
    case.profiles("initial", Some("peer"));
    let meta = fs::metadata(&case.root).unwrap(); let pid = std::process::id();
    fs::write(case.root.join("peer.json"), format!(
        "{{\"schema_version\":\"fa.native-evaluator-peer/1\",\"socket\":{:?},\"scope\":{{\"tenant\":1,\"principal\":2,\"run\":3,\"branch\":4,\"authority\":5}},\"deployment\":101,\"evaluator\":202,\"supervisor\":{{\"uid\":{},\"gid\":{},\"pid\":{pid}}},\"peer\":{{\"uid\":{},\"gid\":{},\"pid\":{pid}}},\"candidate_limit\":3,\"runtime_ms\":15000,\"poll_ms\":1}}",
        case.root.join("eval.sock"), meta.uid(), meta.gid(), meta.uid(), meta.gid())).unwrap();
    let root = case.root.clone();
    let worker = std::thread::spawn(move || super::super::command(&[
        "serve-assess".into(), root.join("config.json").display().to_string(), root.join("settings.json").display().to_string(),
        root.join("recovery.json").display().to_string(), root.join("peer.json").display().to_string(),
        "--topology-profile".into(), root.join("topology.json").display().to_string(),
    ], &mut Vec::new()));
    let start = Instant::now();
    while !case.root.join("eval.sock").exists() {
        assert!(!worker.is_finished(), "mediated evaluator exited before listener readiness");
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut reply = Vec::new();
    super::super::command(&["send-assess".into(), case.root.join("peer.json").display().to_string(),
        case.root.join("label.json").display().to_string()], &mut reply).unwrap();
    worker.join().unwrap().unwrap();
    let text = String::from_utf8(reply).unwrap();
    assert!(text.contains("\"native_completed\":true"));
    assert!(text.contains("\"topology_checkpoint_retained\":true"));
    case.assert_pair("peer");
    case.profiles("peer", None);
    let mut output = Vec::new();
    case.selection(false).unwrap().inspect(&case.config, &case.settings, &mut || Ok(()), &mut output).unwrap();
    assert!(String::from_utf8(output).unwrap().contains("\"false_stops\":\"1\""));
}
