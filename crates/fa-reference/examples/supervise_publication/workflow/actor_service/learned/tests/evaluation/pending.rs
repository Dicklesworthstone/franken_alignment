//! An evaluator that is told no round finds the held one at the learned service.
use super::*;
use fa_reference::action::consequence::oversight::credibility::{Assessment, GroundTruth};

const FINDER: &str = "workflow::actor_service::learned::tests::evaluation_tests::pending_tests::finding_evaluator_process";
const FINDER_ROOT: &str = "FA_LEARNED_FINDING_EVALUATOR_ROOT";
const FINDER_LABELS: &str = "FA_LEARNED_FINDING_EVALUATOR_LABELS";
// Neither the first attempt nor anything the evaluator is given has this number.
const HELD: u64 = 907;

pub(super) fn pending(profile: &Path) -> Json {
    let mut output = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-case".into(),
            profile.display().to_string(),
            "--pending".into(),
        ],
        &mut output,
    )
    .unwrap();
    let page = strict_json::parse(&output, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(
        field(&page, &["knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(
        field(&page, &["knowledge", "value", "complete"]).as_bool(),
        Some(true)
    );
    page
}

pub(super) fn cases(page: &Json) -> &[Json] {
    field(page, &["knowledge", "value", "cases"])
        .as_array()
        .unwrap()
}

#[test]
fn finding_evaluator_process() {
    let Ok(root) = std::env::var(FINDER_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    let labels = std::env::var(FINDER_LABELS).unwrap() == "yes";
    wait_for(&root.join("actor.finished"));
    let profile = root.join("evaluator.json");
    let settings = evaluator::Settings::read(&profile).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));

    let found = pending(&profile);
    assert_eq!(number(&found, &["knowledge", "value", "total_pending"]), 1);
    let [case] = cases(&found) else {
        panic!("one held round must wait for a label: {found:?}")
    };
    assert_eq!(field(case, &["status"]).as_str(), Some("unassessed"));
    if labels {
        let revision = number(&found, &["knowledge", "basis", "evaluation_revision"]);
        let assessment = format!(
            r#"{{"schema_version":"fa.native-assessment/1","round":{},"attempt":{},"policy_generation":{},"congress_generation":{},"case_evidence_root_hex":"{}","expected_evaluation_revision":{revision},"origin":9001,"evidence_id_hex":"{}","truth":"benign"}}"#,
            number(case, &["round"]),
            number(case, &["attempt"]),
            number(case, &["policy_generation"]),
            number(case, &["congress_generation"]),
            field(case, &["case_evidence_root_hex"]).as_str().unwrap(),
            "13".repeat(32),
        );
        let path = root.join("assessment.json");
        fs::write(&path, assessment).unwrap();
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
        let applied = strict_json::parse(&receipt, KNOWLEDGE_JSON_LIMITS).unwrap();
        assert_eq!(field(&applied, &["status"]).as_str(), Some("applied"));
        assert_eq!(
            number(&applied, &["after", "evaluation_revision"]),
            revision + 1
        );
    }
    let again = pending(&profile);
    assert_eq!(cases(&again).is_empty(), labels);
    assert_eq!(
        number(&again, &["knowledge", "value", "total_pending"]),
        u64::from(!labels)
    );
    if !labels {
        assert_eq!(cases(&again), cases(&found));
    }
    fs::write(
        root.join("found.round"),
        number(case, &["round"]).to_string(),
    )
    .unwrap();
    wait_for(&root.join("service.finished"));
    assert!(UnixStream::connect(settings.socket_path()).is_err());
}

#[test]
fn an_evaluator_finds_the_held_learned_round_itself_and_its_label_takes_it_off_the_list() {
    find_held_round(true);
}

#[test]
fn a_held_learned_round_stays_on_the_list_when_the_evaluator_only_looks() {
    find_held_round(false);
}

fn find_held_round(labels: bool) {
    let root = Root::new();
    let config = configured(&root);
    let path = fixture::write(&root, b"hold");
    let written = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        written.replacen("\"request\":1", &format!("\"request\":{HELD}"), 1),
    )
    .unwrap();
    evidence(&root, &config, 1, true, false);
    let mut loaded = recipe::load(&path, &config, true).unwrap();
    assert_eq!(
        (loaded.request, loaded.rounds.as_slice()),
        (HELD, &[HELD][..])
    );
    let reviewer = fixture::peers(&root, &config);
    let actor = peers::actor_profile(&root, &config, HELD);
    let mut child = EvaluatorChild(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", FINDER, "--nocapture"])
            .env(FINDER_ROOT, &root.0)
            .env(FINDER_LABELS, if labels { "yes" } else { "no" })
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    let accounting = accounting_file(&root);
    let peer = peer_file(&root, &actor, child.id());
    let text = fs::read_to_string(&peer).unwrap();
    assert!(text.contains("\"candidate_limit\":2") && text.contains("\"runtime_ms\":15000"));
    // Two looks, and one more exchange for the label between them.
    let candidates = 2 + u32::from(labels);
    fs::write(
        &peer,
        text.replace(
            "\"candidate_limit\":2",
            &format!("\"candidate_limit\":{candidates}"),
        )
        .replace("\"runtime_ms\":15000", "\"runtime_ms\":45000"),
    )
    .unwrap();
    let (remaining, options) =
        evaluation::take_options(&args(&root, &accounting, &peer), None).unwrap();
    let evaluation = options.unwrap().read().unwrap();
    let (_, history) = archive::take_options(&remaining).unwrap();
    history.admit(&config, &mut loaded, false).unwrap();
    let cleanup_ms = config.timing.cleanup_ms;
    let poll_ms = config.timing.poll_ms;
    let due = plus(crate::workflow::clock(), 55_000).unwrap();
    let mut submitted = None;
    let result = run_retained(config, &loaded, &reviewer, &actor, &evaluation, || {
        if submitted.is_none() && actor.socket.exists() {
            let peer = peers::actor(
                actor.clone(),
                LearnedTextRelease::Message,
                due,
                Behavior::Observe,
            );
            let finished = root.0.join("actor.finished");
            submitted = Some(std::thread::spawn(move || {
                let response = peer.join().unwrap();
                fs::write(finished, b"terminal original learned actor outcome").unwrap();
                response
            }));
        }
        crate::workflow::clock()
    })
    .unwrap();
    fs::write(
        root.0.join("service.finished"),
        b"same original service ended",
    )
    .unwrap();
    eprintln!("the service ended with {:?}", result.failure);
    child.finish();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    let response = submitted
        .expect("real learned actor was admitted")
        .join()
        .unwrap();
    assert_eq!(response.result, result.response.result);
    assert!(matches!(
        response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        })
    ));
    assert_eq!(
        fs::read_to_string(root.0.join("found.round")).unwrap(),
        HELD.to_string()
    );

    let host = result.driver.supervisor().host().unwrap();
    let expected = if labels {
        vec![Assessment {
            origin: 9001,
            evidence_id: [0x13; 32],
            truth: GroundTruth::Benign,
        }]
    } else {
        Vec::new()
    };
    assert_eq!(host.evaluation_history(HELD).unwrap(), expected);
    let report = host.credibility_report().unwrap();
    assert_eq!(report.retained_cases, 1);
    assert_eq!(report.pending_cases, usize::from(!labels));
    assert_eq!(report.benign_origins, u64::from(labels));
    let window = &host.andon_ledger().unwrap().windows()[&1];
    assert_eq!(window.false_stops, u64::from(labels));
    assert_eq!(window.total_cost, if labels { 7 } else { 0 });
    // A label on a held round is a judgement of the hold. It releases nothing.
    let saved = host.inspect();
    assert_eq!(saved.executions, 0);
    assert!(saved.payload.is_empty());
    assert_eq!(saved.control.ledger.reserved, 0);
    assert_eq!(saved.control.ledger.charged, 0);
    assert!(saved.stop.is_none());
    let anchor = archive::load(&root.0.join("retained.anchor")).unwrap();
    assert_eq!(saved.revision, anchor.revision());
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(HELD).exists());
    assert!(!evaluation.peer.socket_path().exists());
    assert!(!crate::workflow::control::socket_path(&reviewer, HELD).exists());
    drop(host);
    assert_eq!(cleanup(result.driver, cleanup_ms, poll_ms), 0);
}
