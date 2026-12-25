//! Honest prepared history followed by actual recovered command invocations.
//! The first two manual helper ballots are controlled protocol fixtures. Every
//! later review executes the original imported native helper models.
use super::*;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::oversight::{
    ReviewWindow, learned_host::sidecar::LearnedSidecarRequest,
};
use fa_reference::round::{Verdict, commitment};

pub(super) struct Prepared {
    pub config: Config,
    pub paths: Vec<PathBuf>,
    pub entries: Vec<resident::Entry>,
    pub promotion_args: Vec<String>,
    pub successor_args: Vec<String>,
    pub initial: FileDeliverySnapshot,
}

fn command(
    root: &Root,
    config: &Config,
    paths: &[PathBuf],
    entries: &[resident::Entry],
    name: &str,
    predecessor: u64,
    input: &str,
) -> Vec<String> {
    let mut args = super::super::super::anchored_recovery::inputs(root, config, paths, entries);
    let sequence = root.0.join(format!("{name}-sequence.json"));
    fs::rename(&args[2], &sequence).unwrap();
    args[2] = sequence.display().to_string();
    let output = args
        .iter()
        .position(|arg| arg == "--retain-history-anchor")
        .unwrap()
        + 1;
    args[output] = root.0.join(format!("{name}.anchor")).display().to_string();
    args.extend([
        "--after-message".into(),
        predecessor.to_string(),
        "--history-anchor".into(),
        root.0.join(input).display().to_string(),
        "--andon".into(),
        root.0.join("andon.json").display().to_string(),
        "--evaluator-profile".into(),
        root.0.join("evaluator.json").display().to_string(),
    ]);
    args
}

pub(super) fn prepare(root: &Root, owned: bool) -> Prepared {
    let original_config = configured(root);
    let first = native::write(root);
    // Zero attention-output and MLP weights make the imported actor alternate
    // A/stop at each original continuation. Declare the complete finite budget
    // before installing the immutable predictor and creating any journal.
    let original = fs::read_to_string(&first).unwrap();
    let extended = original
        .replace("\"max_messages\":2", "\"max_messages\":3")
        .replace("\"max_total_bytes\":128", "\"max_total_bytes\":192")
        .replace("\"max_new_tokens\":4", "\"max_new_tokens\":6")
        .replace("\"vocabulary_scores\":1028", "\"vocabulary_scores\":1542");
    assert_ne!(extended, original);
    fs::write(&first, extended).unwrap();
    super::super::super::super::forecast::install(root, &first, owned, 60_000);
    let forecast = root.0.join("forecast.json");
    let original = fs::read_to_string(&forecast).unwrap();
    fs::write(
        &forecast,
        original.replace("\"max_predictions\":8", "\"max_predictions\":4"),
    )
    .unwrap();
    let mut paths = vec![first];
    for request in 2..=4 {
        let (path, _) = native::next(root, &original_config, request);
        if request >= 3 {
            let original = fs::read_to_string(&path).unwrap();
            fs::write(&path, original.replace("\"position\":5", "\"position\":7")).unwrap();
        }
        paths.push(path);
    }
    let mut entries: Vec<_> = paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let loaded = recipe::load(path, &original_config, true).unwrap();
            let mut actor = peers::actor_profile(root, &original_config, loaded.request);
            actor.socket = root.0.join(format!("peers/actor-{}.sock", loaded.request));
            resident::Entry {
                loaded,
                actor,
                precheck: None,
                release: if index == 3 {
                    LearnedTextRelease::Finish
                } else {
                    LearnedTextRelease::Message
                },
            }
        })
        .collect();
    let promotion_args = command(
        root,
        &original_config,
        &paths[1..2],
        &entries[1..2],
        "promoted",
        1,
        "original.anchor",
    );
    let successor_args = command(
        root,
        &original_config,
        &paths[2..],
        &entries[2..],
        "successor",
        2,
        "promoted.anchor",
    );
    // Correct labels must cause a real bounded weight transition, not a no-op
    // at the fixture's original cap. The Hold remains effect-local at both cuts.
    let config_path = root.0.join("command-host.json");
    let original = fs::read_to_string(&config_path).unwrap();
    assert_eq!(original.matches("\"weight\": 5").count(), 2);
    fs::write(
        &config_path,
        original
            .replace("\"weight\": 5", "\"weight\": 4")
            .replace("\"narrow_at\": 8", "\"narrow_at\": 11")
            .replace("\"suspend_at\": 10", "\"suspend_at\": 12"),
    )
    .unwrap();
    let mut config = Config::read_learned_generation(&config_path).unwrap();
    evidence(root, &config, 1, true, false);
    let selection = select_evaluation_profile(
        root,
        &config,
        &mut entries,
        std::process::id().checked_add(100_000).unwrap(),
        8,
        true,
    );
    let ((host, reviewer, observer, _identity), evaluator) =
        selection.create(&config, &entries[0].loaded).unwrap();
    let mut predictor = prediction::Session::new(1, observer.unwrap());
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let limit = deadline();
    let mut control = Control::new(&config, 1, None).unwrap();
    assert!(
        generate_selected(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &limit,
            &mut || ElapsedTick(1000),
            Some(&mut predictor)
        )
        .unwrap()
    );
    submit(
        &mut driver,
        &mut wire,
        &mut config,
        &entries[0].loaded,
        &limit,
        &mut || ElapsedTick(1000),
    )
    .unwrap();
    let captured = refresh(&mut driver, &mut config, &limit, &mut || ElapsedTick(1000)).unwrap();
    let initial = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let FileRequestDisposition::Admitted { attempt, .. } =
            host.request_status(1).unwrap().disposition
        else {
            panic!("original request not admitted");
        };
        let action = host.request_action(1).unwrap().clone();
        let actor = host
            .learned_generation_inspection()
            .unwrap()
            .numerical
            .actor_revision;
        let loaded = &entries[0].loaded;
        let revision = host.revision();
        let sidecar = host
            .begin_learned_sidecar(
                revision,
                attempt,
                actor,
                LearnedSidecarRequest {
                    identity: loaded.sidecar,
                    priority: loaded.priority.clone(),
                    budget: loaded.disclosure,
                },
            )
            .unwrap();
        let input = sidecar.packet.input().clone();
        for (round, verdict, consequence) in [
            (501, Verdict::Hold, Consequence::HoldEffect),
            (502, Verdict::Allow, Consequence::Continue),
        ] {
            let revision = host.revision();
            host.begin_review(
                revision,
                attempt,
                round,
                captured.reference_root(),
                ReviewWindow {
                    commit_by: ElapsedTick(6000),
                    reveal_by: ElapsedTick(11000),
                },
                captured.snapshot().clone(),
            )
            .unwrap();
            for member in ["alpha", "beta"] {
                let digest = commitment(
                    round,
                    member,
                    &captured.reference_root(),
                    verdict,
                    b"original-fixture",
                )
                .unwrap();
                let revision = host.revision();
                host.commit_review(revision, round, member, digest).unwrap();
            }
            let revision = host.revision();
            host.open_reveals(revision, round).unwrap();
            for member in ["alpha", "beta"] {
                let revision = host.revision();
                host.reveal_review(
                    revision,
                    round,
                    member,
                    verdict,
                    b"original-fixture".to_vec(),
                )
                .unwrap();
            }
            let revision = host.revision();
            let receipt = host
                .finish_review(revision, round, Some(&input), captured.snapshot().clone())
                .unwrap()
                .unwrap();
            assert_eq!(receipt.policy.control.decision.consequence, consequence);
        }
        // Truth remains absent until the separately authenticated evaluator of
        // the recovered command labels these original acknowledged cases.
        assert_eq!(host.credibility_report().unwrap().pending_cases, 2);
        let revision = host.revision();
        let automatic = host
            .authorize(revision, attempt, &input, captured.snapshot().clone())
            .unwrap();
        let revision = host.revision();
        let offer = host
            .request_human_approval(revision, 701, attempt, &input, ElapsedTick(50_000))
            .unwrap();
        let revision = host.revision();
        let human = reviewer.approve(&mut host, revision, &offer).unwrap();
        let revision = host.revision();
        host.dispatch(
            revision,
            &automatic,
            &human,
            &action,
            &input,
            captured.snapshot().clone(),
        )
        .unwrap();
        let revision = host.revision();
        let published = host
            .publish_checked(
                revision,
                attempt,
                Some(&input),
                captured.snapshot().clone(),
                ElapsedTick(1000),
            )
            .unwrap();
        assert!(matches!(
            published.outcome,
            EndpointOutcome::Executed { .. }
        ));
        let revision = host.revision();
        host.reconcile(revision, attempt).unwrap();
        assert_eq!(host.inspect().executions, 1);
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            1
        );
        archive::export_acknowledged(
            &host.history_anchor().unwrap(),
            &root.0.join("original.anchor"),
        )
        .unwrap();
        host.inspect()
    };
    assert!(executed(&mut wire, 1));
    drop(evaluator);
    drop(predictor);
    drop(wire);
    drop(control);
    assert_eq!(cleanup(driver, 1000, 1), 0);
    Prepared {
        config,
        paths,
        entries,
        promotion_args,
        successor_args,
        initial,
    }
}
