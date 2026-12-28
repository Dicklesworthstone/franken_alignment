//! A real source-backed joint prefix, explicit held-out recovery and fresh
//! human publication. Synthetic labels exercise the native contract only;
//! they do not authenticate an evaluator or establish detector quality.
use super::super::governor_tests::{
    GENERATION, GovernorChild, field, json, selections, wait, write_complete,
};
use super::super::{checked, qualification_tests::evidence};
use super::*;
use crate::workflow::actor_service::governor as live_governor;
use crate::workflow::actor_service::native::evaluation as native_evaluation;
use fa_reference::action::consequence::delivery::persistent::{
    credibility::CredibilityActivation,
    observed::{
        credibility::held_out_joint::HeldOutJointPolicy,
        stream::generated::checked::source::GeneratedSourcePublication,
    },
};
use std::process::Command as ProcessCommand;

struct Prefix {
    config: Config,
    finish: Vec<Entry>,
    reviewer: PeerProfile,
    reader: Reader,
    publication: PublicationProfile,
    joint: HeldOutJointPolicy,
    before: FileTextProgressSnapshot,
    source: TopologyCheckpoint,
}

fn prefix(root: &Root) -> Prefix {
    prefix_selected(root, None)
}

fn prefix_selected(root: &Root, governor: Option<u32>) -> Prefix {
    let (mut config, mut entries, reviewer) = selected(root, true);
    config.profile.delivery.total = 4096;
    let reader = Reader::new(&config, &entries[0]);
    let (publication, _producer) = checked::joint_publication(root, &reader);
    let GeneratedSourcePublication::Joint { policy: joint, .. } =
        bootstrap::selection(&config, &entries[0].inputs, Some(&publication))
            .unwrap()
            .publication
    else {
        panic!("the full native selection dropped its joint guard");
    };
    let finish = entries.split_off(2);
    let mut custody =
        selection_with_publication(root, &config, Mode::Create, true, Some(&publication));
    if let Some(pid) = governor {
        selections(root, &entries[0].actor, pid);
        custody
            .select_governance(&config, governance_paths(root, None))
            .unwrap();
    }
    let mut output = Output::new(&entries);
    let profiles = output.profiles.clone();
    let mut humans = Humans::new(&reviewer, &reader, [Some(ReviewDecision::Approve); 3]);
    let result = mediated::run(
        config,
        entries,
        &reviewer,
        Some(&publication),
        Mode::Create,
        &custody,
        || {
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    );
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(output.documents.len(), 2);
    assert!(output.join().iter().all(executed));
    let packets = humans.join();
    assert!(packets[0].is_some() && packets[1].is_some() && packets[2].is_none());
    assert_ne!(
        packets[0].as_ref().unwrap().binding().session,
        packets[1].as_ref().unwrap().binding().session
    );
    closed(&profiles, &reviewer);
    let before = reader.progress(8);
    assert_eq!(before.publication.executions, 2);
    assert_eq!(before.publication.payload, b"AA");
    assert_eq!(before.numerical.numerical.sampled_draws, 4);
    let source = checkpoint(root, 1);
    assert_eq!(source.work().checks, 4);
    let baseline =
        FileOversight::read_held_out_joint(&reader.store, &reader.profile, joint).unwrap();
    assert!(
        baseline.promotions.is_empty(),
        "baseline creation must not fabricate qualification"
    );
    let mut config = fixture::configured(root);
    config.profile.delivery.total = 4096;
    // Original recovery Fence + withdrawal + next graph, then one activation.
    config.programs = fixture::native_programs_at_epoch(root, source.minimum().authority_epoch + 4);
    Prefix {
        config,
        finish,
        reviewer,
        reader,
        publication,
        joint,
        before,
        source,
    }
}

fn capsule(prefix: &Prefix, pairs: u64) -> CredibilityActivation {
    evidence::activation(
        &prefix.config,
        prefix.before.publication.control.sequence,
        prefix.source.minimum().authority_epoch + 3,
        21,
        2,
        pairs,
    )
}

fn unchanged_numerical(prefix: &Prefix) {
    let after = prefix.reader.progress(8);
    assert_eq!(after.numerical.numerical, prefix.before.numerical.numerical);
    assert_eq!(
        after.text.generation_revision(),
        prefix.before.text.generation_revision()
    );
    assert_eq!(after.publication.payload, prefix.before.publication.payload);
    assert_eq!(after.publication.control.ledger.reserved, 0);
    prefix.reader.no_generation(9);
}

fn governance_paths(root: &Root, requirements: Option<PathBuf>) -> mediated::GovernancePaths {
    mediated::GovernancePaths {
        governor: root.0.join("governor.json"),
        operator: root.0.join("operator.json"),
        generation: GENERATION,
        requirements,
    }
}

fn governance_requirements(prefix: &Prefix) -> String {
    let cut = &prefix.before.publication;
    format!(
        r#"{{"schema":"fa.native-recovery-requirements/1","effective_policy":{{"generation":1,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":512}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}},"guards":{{"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        cut.revision, cut.control.sequence, cut.control.ledger.epoch
    )
}

const GOVERNOR_ROOT: &str = "FA_NATIVE_JOINT_TOPOLOGY_GOVERNOR_ROOT";
const GOVERNOR_TEST: &str = "workflow::actor_service::native::sequence::tests::mediated_tests::qualification::independent_joint_topology_governor_process";

/// Read the original live owner from a separately authenticated process. This
/// is an inspection, never a substitute policy approval or human effect key.
#[test]
fn independent_joint_topology_governor_process() {
    let Some(root) = std::env::var_os(GOVERNOR_ROOT).map(PathBuf::from) else {
        return;
    };
    wait(&root.join("joint-governed.ready"));
    let settings = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let request = root.join("joint-governed-inspect.json");
    write_complete(
        &request,
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{},"verb":"get","query":"91"}}"#,
            live_governor::protocol::scope_json(settings.scope)
        ),
    );
    let mut response = Vec::new();
    crate::command_with_output(
        vec![
            "policy-governor-exchange".into(),
            root.join("governor.json").display().to_string(),
            request.display().to_string(),
        ],
        &mut response,
    )
    .unwrap();
    let parsed = json(&response);
    assert_eq!(field(&parsed, "phase").as_str(), Some("inspect"));
    let knowledge = field(&parsed, "knowledge");
    assert_eq!(field(knowledge, "state").as_str(), Some("known"));
    let value = field(knowledge, "value");
    assert_eq!(field(value, "policy_generation").as_str(), Some("1"));
    let campaigns = field(value, "campaigns");
    assert_eq!(field(campaigns, "cases").as_str(), Some("16"));
    assert_eq!(field(campaigns, "input_bytes").as_str(), Some("1048576"));
    assert_eq!(field(campaigns, "max_campaigns").as_str(), Some("4"));
    assert_eq!(field(value, "stopped").as_bool(), Some(false));
    write_complete(&root.join("joint-governed.inspected"), response);
}

#[test]
fn governed_joint_topology_requalification_retains_original_roles_and_a_fresh_human_finish() {
    for approve in [false, true] {
        let root = Root::new();
        let mut child = GovernorChild(
            ProcessCommand::new(std::env::current_exe().unwrap())
                .args(["--exact", GOVERNOR_TEST, "--nocapture"])
                .env(GOVERNOR_ROOT, &root.0)
                .spawn()
                .unwrap(),
        );
        let mut prefix = prefix_selected(&root, Some(child.0.id()));
        let activation = capsule(&prefix, 2);
        let epoch = activation.expected_epoch + 1;
        let path = root.0.join("governed-held-out.bin");
        fs::write(&path, activation.encode_reference().unwrap()).unwrap();
        let requirements = root.0.join("governed-recovery.json");
        fs::write(&requirements, governance_requirements(&prefix)).unwrap();
        selections(&root, &prefix.finish[0].actor, child.0.id());
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let mut custody = selection_with_publication(
            &root,
            &prefix.config,
            mode,
            true,
            Some(&prefix.publication),
        );
        if approve {
            custody
                .select_qualification(&prefix.config, mode, &path)
                .unwrap();
        }
        custody
            .select_governance(&prefix.config, governance_paths(&root, Some(requirements)))
            .unwrap();
        if !approve {
            custody
                .select_qualification(&prefix.config, mode, &path)
                .unwrap();
        }
        let mut humans = Humans::new(
            &prefix.reviewer,
            &prefix.reader,
            [
                None,
                None,
                Some(if approve {
                    ReviewDecision::Approve
                } else {
                    ReviewDecision::Reject
                }),
            ],
        );
        let mut output = Output::new(&prefix.finish);
        let profiles = output.profiles.clone();
        let ready = root.0.join("joint-governed.ready");
        let inspected = root.0.join("joint-governed.inspected");
        let entries = std::mem::take(&mut prefix.finish);
        let config = std::mem::replace(&mut prefix.config, fixture::configured(&root));
        let result = mediated::run(
            config,
            entries,
            &prefix.reviewer,
            Some(&prefix.publication),
            mode,
            &custody,
            || {
                if prefix.reviewer.socket(REQUESTS[2]).exists() && !ready.exists() {
                    assert!(root.0.join("governor.sock").exists());
                    assert!(root.0.join("operator.sock").exists());
                    assert_eq!(prefix.reader.publication().executions, 2);
                    assert_eq!(prefix.reader.publication().control.ledger.epoch, epoch);
                    write_complete(
                        &ready,
                        b"independent governor may inspect; human still withheld",
                    );
                }
                if inspected.exists() {
                    humans.poll();
                }
                ElapsedTick(1001)
            },
            &mut output,
        );
        child.finish();
        assert_eq!(result.is_ok(), approve, "{result:?}");
        let inspected = json(&fs::read(inspected).unwrap());
        assert_eq!(
            field(
                field(field(&inspected, "knowledge"), "value"),
                "authority_epoch"
            )
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap(),
            epoch
        );
        let packets = humans.join();
        let packet = packets[2]
            .as_ref()
            .expect("governor inspection does not grant the human key");
        assert_eq!(packet.policy_generation(), 1);
        assert_eq!(packet.action().spec().policy_epoch, epoch);
        let replies = output.join();
        assert_eq!(replies.len(), 1);
        assert_eq!(executed(&replies[0]), approve);
        assert_eq!(prefix.reader.stream().confirmed.finished(), approve);
        assert_eq!(
            prefix.reader.publication().executions,
            if approve { 3 } else { 2 }
        );
        unchanged_numerical(&prefix);
        assert_eq!(
            checkpoint(&root, 2).work().checks,
            prefix.source.work().checks + if approve { 3 } else { 2 }
        );
        assert_eq!(
            FileOversight::read_held_out_joint(
                &prefix.reader.store,
                &prefix.reader.profile,
                prefix.joint
            )
            .unwrap()
            .promotions
            .len(),
            1
        );
        closed(&profiles, &prefix.reviewer);
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Approved,
    HumanRejected,
    SourceAfterActivation,
    SourceAtReview,
}

#[test]
fn joint_topology_requalification_pays_for_a_new_cut_and_keeps_the_independent_human_key() {
    for outcome in [
        Outcome::Approved,
        Outcome::HumanRejected,
        Outcome::SourceAfterActivation,
        Outcome::SourceAtReview,
    ] {
        let root = Root::new();
        let mut prefix = prefix(&root);
        let activation = capsule(&prefix, 2);
        let epoch = activation.expected_epoch + 1;
        let path = root.0.join("held-out.bin");
        fs::write(&path, activation.encode_reference().unwrap()).unwrap();
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let mut custody = selection_with_publication(
            &root,
            &prefix.config,
            mode,
            true,
            Some(&prefix.publication),
        );
        custody
            .select_qualification(&prefix.config, mode, &path)
            .unwrap();
        let decision = if outcome == Outcome::HumanRejected {
            ReviewDecision::Reject
        } else {
            ReviewDecision::Approve
        };
        let mut humans = Humans::new(
            &prefix.reviewer,
            &prefix.reader,
            [None, None, Some(decision)],
        );
        let mut output = Output::new(&prefix.finish);
        let profiles = output.profiles.clone();
        let mut withdrawn = false;
        let mut consumed = false;
        let entries = std::mem::take(&mut prefix.finish);
        let config = std::mem::replace(&mut prefix.config, fixture::configured(&root));
        let result = mediated::run(
            config,
            entries,
            &prefix.reviewer,
            Some(&prefix.publication),
            mode,
            &custody,
            || {
                humans.poll();
                let at_review = prefix.reviewer.socket(REQUESTS[2]).exists();
                let activated = prefix.reader.publication().control.ledger.epoch == epoch;
                if activated && !consumed {
                    fs::remove_file(&path).unwrap();
                    consumed = true;
                }
                if !withdrawn
                    && ((outcome == Outcome::SourceAfterActivation && activated)
                        || (outcome == Outcome::SourceAtReview && at_review))
                {
                    fs::remove_file(root.0.join("graph-2.json")).unwrap();
                    withdrawn = true;
                }
                ElapsedTick(1001)
            },
            &mut output,
        );
        assert_eq!(
            result.is_ok(),
            outcome == Outcome::Approved,
            "{outcome:?}: {result:?}"
        );
        assert!(consumed && !path.exists());
        let packets = humans.join();
        let replies = output.join();
        closed(&profiles, &prefix.reviewer);
        unchanged_numerical(&prefix);
        let after = checkpoint(&root, 2);
        assert!(after.history_anchor().revision() > prefix.source.history_anchor().revision());
        let promoted = FileOversight::read_held_out_joint(
            &prefix.reader.store,
            &prefix.reader.profile,
            prefix.joint,
        )
        .unwrap();
        assert_eq!(promoted.promotions.len(), 1);
        assert_eq!(promoted.promotions[0].0, activation.operation);
        if outcome == Outcome::SourceAfterActivation {
            assert!(withdrawn);
            assert!(
                replies.is_empty(),
                "fresh certification precedes even the actor reference"
            );
            assert!(packets[2].is_none());
            assert_eq!(after.work().checks, prefix.source.work().checks + 2);
        } else {
            assert_eq!(replies.len(), 1);
            assert_eq!(executed(&replies[0]), outcome == Outcome::Approved);
            let packet = packets[2]
                .as_ref()
                .expect("the new Finish requires its own human key");
            assert_eq!(packet.action().spec().policy_epoch, epoch);
            assert!(
                ReleaseFrame::decode(&packet.action().spec().payload)
                    .unwrap()
                    .is_finish()
            );
            let checks = if outcome == Outcome::HumanRejected {
                2
            } else {
                3
            };
            assert_eq!(after.work().checks, prefix.source.work().checks + checks);
        }
        let published = prefix.reader.stream();
        assert_eq!(published.confirmed.finished(), outcome == Outcome::Approved);
        assert_eq!(
            published.publication.executions,
            if outcome == Outcome::Approved { 3 } else { 2 }
        );
        assert_eq!(after.available(), !withdrawn);
    }
}

#[test]
fn joint_topology_recovery_refuses_stale_or_insufficient_capsules_before_reference_or_finish() {
    for stale in [false, true] {
        let root = Root::new();
        let mut prefix = prefix(&root);
        let mut activation = capsule(&prefix, if stale { 2 } else { 1 });
        if stale {
            activation.expected_epoch -= 1;
        }
        let path = root.0.join("refused-held-out.bin");
        fs::write(&path, activation.encode_reference().unwrap()).unwrap();
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let mut custody = selection_with_publication(
            &root,
            &prefix.config,
            mode,
            true,
            Some(&prefix.publication),
        );
        custody
            .select_qualification(&prefix.config, mode, &path)
            .unwrap();
        let mut output = Vec::new();
        let entries = std::mem::take(&mut prefix.finish);
        let config = std::mem::replace(&mut prefix.config, fixture::configured(&root));
        let result = mediated::run(
            config,
            entries,
            &prefix.reviewer,
            Some(&prefix.publication),
            mode,
            &custody,
            || ElapsedTick(1001),
            &mut output,
        );
        assert!(result.is_err());
        assert!(output.is_empty());
        unchanged_numerical(&prefix);
        assert_eq!(prefix.reader.publication().executions, 2);
        assert_eq!(
            prefix.reader.publication().control.ledger.charged,
            prefix.before.publication.control.ledger.charged
        );
        let after = checkpoint(&root, 2);
        assert_eq!(after.work().checks, prefix.source.work().checks + 1);
        // Fence, withdrawal and next graph, then the refused service's Stop.
        assert!(prefix.reader.publication().stop.is_some());
        assert_eq!(
            after.minimum().authority_epoch,
            prefix.source.minimum().authority_epoch + 4
        );
        assert!(
            FileOversight::read_held_out_joint(
                &prefix.reader.store,
                &prefix.reader.profile,
                prefix.joint
            )
            .unwrap()
            .promotions
            .is_empty()
        );
    }
}

fn full_document(root: &Root, reader: &Reader, fallback: bool) -> String {
    let witness = checked::witness_document(
        &root.0.join("producer/delivery.bin"),
        reader,
        fallback,
        5000,
    );
    format!(
        r#"{{"schema":"fa.supervised-joint-publication/1","joint":{{"id":9,"generation":1,"minimum_safe_roots":2,"minimum_violation_roots":2,"maximum_escape_ppm":0,"maximum_false_stop_ppm":0,"max_cases":8,"max_member_outcomes":32}},"publication":{witness}}}"#
    )
}

#[test]
fn joint_topology_recovery_pins_the_complete_publication_before_fence_or_staging_cleanup() {
    let root = Root::new();
    let prefix = prefix(&root);
    let canonical = fs::read(prefix.reader.store.join("delivery.bin")).unwrap();
    let pending = prefix.reader.store.join("delivery.pending");
    fs::write(&pending, b"independently retained unacknowledged staging").unwrap();
    let original = full_document(&root, &prefix.reader, false);
    let changes = [
        original.replace(r#""maximum_escape_ppm":0"#, r#""maximum_escape_ppm":1"#),
        original.replace(r#""max_member_outcomes":32"#, r#""max_member_outcomes":31"#),
        original.replace(r#""after":0"#, r#""after":1"#),
        original.replace(r#""max_age_ms":5000"#, r#""max_age_ms":5001"#),
        full_document(&root, &prefix.reader, true),
    ];
    for changed in changes {
        assert_ne!(changed, original);
        let publication = PublicationProfile::decode(changed.as_bytes()).unwrap();
        let (mut config, mut entries, _) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let custody = selection_with_publication(&root, &config, mode, true, Some(&publication));
        let mut output = Vec::new();
        let result = mediated::run(
            config,
            entries.split_off(2),
            &prefix.reviewer,
            Some(&publication),
            mode,
            &custody,
            || ElapsedTick(1001),
            &mut output,
        );
        assert!(
            result.is_err(),
            "changed publication contract acquired the original owner"
        );
        assert!(output.is_empty());
        assert_eq!(
            fs::read(prefix.reader.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&pending).unwrap(),
            b"independently retained unacknowledged staging"
        );
        assert!(!root.0.join("source-2").exists());
        assert!(!root.0.join("history-2").exists());
        unchanged_numerical(&prefix);
    }
}

#[test]
fn topology_capsule_custody_and_mode_remain_independent_after_selection() {
    let root = Root::new();
    let prefix = prefix(&root);
    let mode = Mode::AfterMessage(REQUESTS[1]);
    for forbidden in [
        "graph-1.json",
        "graph-2.json",
        "inventory-2.json",
        "source-1",
        "source-2",
        "history-1",
        "history-2",
        "topology-2.json",
        "store",
        "evidence.json",
    ] {
        let mut custody = selection_with_publication(
            &root,
            &prefix.config,
            mode,
            true,
            Some(&prefix.publication),
        );
        assert!(
            custody
                .select_qualification(&prefix.config, mode, &root.0.join(forbidden))
                .is_err(),
            "capsule must not share {forbidden}"
        );
    }
    let path = root.0.join("independent-held-out.bin");
    let mut custody =
        selection_with_publication(&root, &prefix.config, mode, true, Some(&prefix.publication));
    custody
        .select_qualification(&prefix.config, mode, &path)
        .unwrap();
    assert!(
        custody
            .select_evaluation(
                &prefix.config,
                native_evaluation::Options::live(
                    root.0.join("missing-accounting"),
                    root.0.join("missing-evaluator"),
                    Some(root.0.join("missing-floors")),
                )
            )
            .unwrap_err()
            .contains("does not compose live evaluation")
    );
    assert!(custody.check_files(&[&path]).is_err());
    let canonical = fs::read(prefix.reader.store.join("delivery.bin")).unwrap();
    for incompatible in [Mode::Create, Mode::ContinueGeneration] {
        let (mut config, mut entries, _) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let result = mediated::run(
            config,
            entries.split_off(2),
            &prefix.reviewer,
            Some(&prefix.publication),
            incompatible,
            &custody,
            || panic!("a changed qualification mode sampled time"),
            &mut Vec::new(),
        );
        assert!(result.is_err());
        assert_eq!(
            fs::read(prefix.reader.store.join("delivery.bin")).unwrap(),
            canonical
        );
    }
}
