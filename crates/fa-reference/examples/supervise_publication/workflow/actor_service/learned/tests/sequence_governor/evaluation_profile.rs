//! Complete governed/evaluated intake over the real imported learned fixture.
//! The positive creation reaches the first invocation clock after every asset
//! and contract check, then deliberately overflows its deadline before creating
//! an owner. The recovery checks below stop at a named asset and make no claim
//! that a selected historical receipt or effective policy has been replayed.
#[path = "evaluation_profile/credibility.rs"]
mod credibility;

use super::super::super::super::{anchors, evaluation as evaluated};
use super::super::super::evaluation_tests::{accounting_file, peer_file, with_joint_policy};
use super::*;

fn remove_option(args: &mut Vec<String>, flag: &str) {
    let at = args.iter().position(|value| value == flag).unwrap();
    assert_eq!(
        args.iter().filter(|value| value.as_str() == flag).count(),
        1
    );
    drop(args.drain(at..at + 2));
}

fn select_option(args: &mut [String], flag: &str, value: &Path) {
    let at = args.iter().position(|selected| selected == flag).unwrap();
    args[at + 1] = value.display().to_string();
}

fn add_evaluation(
    root: &Root,
    actor: &Profile,
    evaluator_pid: u32,
    args: &mut Vec<String>,
) -> (PathBuf, PathBuf) {
    let accounting = accounting_file(root);
    let peer = peer_file(root, actor, evaluator_pid);
    args.extend([
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
    ]);
    (accounting, peer)
}

fn block_first_asset(root: &Root) -> String {
    let blocked = root.0.join("fit-binding.json");
    fs::remove_file(&blocked).unwrap();
    fs::create_dir(&blocked).unwrap();
    format!("not an admitted regular file: {blocked:?}")
}

fn preflight_error(args: &[String]) -> String {
    resident::command_with_clock(args, None, || {
        panic!("profile or asset admission must precede the invocation clock")
    })
    .unwrap_err()
}

fn no_live_custody(root: &Root, config: &Config) {
    assert!(!config.store.exists());
    assert!(!root.0.join("final.anchor").exists());
    assert!(!root.0.join("evaluator.sock").exists());
    quiescent(root);
}

fn incomplete_joint_profile(original: &str) -> String {
    let complete = with_joint_policy(original);
    let parsed = json(complete.as_bytes());
    let mut fields = parsed.as_object().unwrap().clone();
    assert!(fields.remove("joint").is_some());
    assert_eq!(
        fields["schema_version"].as_str(),
        Some("fa.native-andon-operator/2")
    );
    live_governor::protocol::json(&Json::Object(fields))
}

fn held_out_joint_recipe(original: &str) -> String {
    format!(
        r#"{{"schema":"fa.learned-joint-publication/1","joint":{{"id":1,"generation":1,"minimum_safe_roots":1,"minimum_violation_roots":1,"maximum_escape_ppm":1000000,"maximum_false_stop_ppm":1000000,"max_cases":4,"max_member_outcomes":16}},"recipe":{original}}}"#
    )
}

#[test]
fn evaluated_governor_freezes_every_required_forecast_domain_before_model_assets() {
    for owned in [false, true] {
        let root = Root::new();
        let (config, paths, entries) = selected(&root, None, None);
        let last_without_prediction = fs::read_to_string(&paths[2]).unwrap();
        let mut artifacts = Vec::new();
        for (index, recipe) in paths.iter().enumerate() {
            let shared = super::super::super::forecast::install(&root, recipe, owned, 60_000);
            let original = fs::read_to_string(&shared).unwrap();
            let artifact = root.0.join(format!("evaluated-forecast-{index}.json"));
            fs::write(&artifact, declared_forecast(&original, 256)).unwrap();
            let document = fs::read_to_string(recipe).unwrap();
            let changed = document.replace(shared.to_str().unwrap(), artifact.to_str().unwrap());
            assert_ne!(changed, document);
            fs::write(recipe, changed).unwrap();
            artifacts.push((artifact, original));
        }
        selections(
            &root,
            &entries[0].actor,
            std::process::id().checked_add(10_000).unwrap(),
        );
        let mut args = inputs(&root, &config, &paths, &entries, None);
        add_evaluation(
            &root,
            &entries[0].actor,
            std::process::id().checked_add(20_000).unwrap(),
            &mut args,
        );
        let blocked = block_first_asset(&root);
        assert_eq!(preflight_error(&args), blocked);
        let (last, original) = artifacts.last().unwrap();
        fs::write(last, original).unwrap();
        assert!(preflight_error(&args).contains("predeclared exact policy domain"));
        fs::write(last, declared_forecast(original, 255)).unwrap();
        assert!(preflight_error(&args).contains("same exact forecast policy domain"));
        fs::write(&paths[2], last_without_prediction).unwrap();
        assert!(preflight_error(&args).contains("same exact forecast policy domain"));
        no_live_custody(&root, &config);
    }
}

#[test]
fn governed_evaluated_creation_loads_original_assets_and_reserves_all_independent_roles() {
    for joint in [false, true] {
        creation_profile(joint);
    }
}

fn creation_profile(joint: bool) {
    let root = Root::new();
    let (config, paths, entries) = selected(&root, None, None);
    let governor_pid = std::process::id().checked_add(10_000).unwrap();
    let evaluator_pid = std::process::id().checked_add(20_000).unwrap();
    let (governor_path, _, _) = selections(&root, &entries[0].actor, governor_pid);
    let governor = live_governor::Settings::read(&governor_path).unwrap();
    let mut args = inputs(&root, &config, &paths, &entries, None);
    let (accounting, peer) = add_evaluation(&root, &entries[0].actor, evaluator_pid, &mut args);
    if joint {
        let original = fs::read_to_string(&accounting).unwrap();
        fs::write(&accounting, with_joint_policy(&original)).unwrap();
    }

    // This is the same public command as the executable workflow. A valid
    // composed selection traverses every real recipe/model/helper intake and
    // original role check before asking for its one invocation clock.
    let mut clock_reads = 0;
    let error = resident::command_with_clock(&args, None, || {
        clock_reads += 1;
        ElapsedTick(u64::MAX)
    })
    .unwrap_err();
    assert_eq!(
        clock_reads, 1,
        "complete governed evaluation was refused: {error}"
    );
    no_live_custody(&root, &config);

    let admitted = block_first_asset(&root);
    assert_eq!(preflight_error(&args), admitted);
    let original_peer = fs::read_to_string(&peer).unwrap();
    let original_accounting = fs::read_to_string(&accounting).unwrap();
    let original_last = fs::read_to_string(&paths[2]).unwrap();
    let original_plan = fs::read(&args[2]).unwrap();

    for case in 0..6 {
        fs::write(&peer, &original_peer).unwrap();
        fs::write(&accounting, &original_accounting).unwrap();
        fs::write(&paths[2], &original_last).unwrap();
        fs::write(&args[2], &original_plan).unwrap();
        let mut chosen = args.clone();
        match case {
            0 => {
                // Separate socket names never make the same process an
                // independent policy governor and independent truth source.
                let from = format!("\"pid\":{evaluator_pid}");
                assert!(original_peer.contains(&from));
                fs::write(
                    &peer,
                    original_peer.replace(&from, &format!("\"pid\":{governor_pid}")),
                )
                .unwrap();
            }
            1 => {
                // A future recipe still owns its declared input name even
                // when that input does not exist. The first recipe's asset
                // failure must not hide a later governor/input collision.
                let prompt = root.0.join("prompt.txt");
                let prompt = prompt.to_str().unwrap();
                assert!(original_last.contains(prompt));
                fs::write(
                    &paths[2],
                    original_last.replace(prompt, governor.socket.to_str().unwrap()),
                )
                .unwrap();
            }
            2 => {
                select_option(&mut chosen, "--retain-history-anchor", &governor.socket);
            }
            3 => {
                // /2 is supported only with its complete independent joint
                // contract. Its schema alone cannot silently select /1.
                fs::write(&accounting, incomplete_joint_profile(&original_accounting)).unwrap();
            }
            4 => {
                // Creation still requires two selected Messages; a final
                // Finish cannot substitute for the second live message.
                let reduced = inputs(&root, &config, &paths[1..], &entries[1..], None);
                assert_eq!(reduced[2], args[2]);
            }
            5 => {
                // Joint evaluation is separate from the recipe's held-out
                // committee guard. A later recipe cannot retrofit that guard
                // or claim it through the jointly evaluated owner.
                fs::write(&paths[2], held_out_joint_recipe(&original_last)).unwrap();
            }
            _ => unreachable!(),
        }
        let refused = preflight_error(&chosen);
        assert_ne!(
            refused, admitted,
            "case {case} reached the blocked model asset"
        );
        no_live_custody(&root, &config);
    }
    fs::write(&peer, &original_peer).unwrap();
    fs::write(&accounting, &original_accounting).unwrap();
    fs::write(&paths[2], &original_last).unwrap();
    fs::write(&args[2], &original_plan).unwrap();
    assert_eq!(
        preflight_error(&args),
        admitted,
        "restoring the exact original independent selection must restore admission"
    );
    no_live_custody(&root, &config);
}

fn policy_json(maximum: usize) -> String {
    format!(
        r#"{{"generation":1,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":{maximum}}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}}"#
    )
}

fn wrapped(original: &str, maximum: usize, cases: usize) -> String {
    format!(
        r#"{{"schema":"fa.learned-recovery-policy/2","effective_policy":{},"campaigns":{{"cases":{cases},"input_bytes":1048576,"max_campaigns":4}},"recipe":{original}}}"#,
        policy_json(maximum)
    )
}

#[test]
fn governed_evaluated_recovery_requires_exact_independent_policy_and_campaign_expectations_before_assets()
 {
    for joint in [false, true] {
        recovery_profile(joint);
    }
}

fn recovery_profile(joint: bool) {
    let root = Root::new();
    let (config, paths, mut entries) = selected(&root, None, None);
    let (governor_path, _, _) = selections(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let campaigns = live_governor::Settings::read(&governor_path)
        .unwrap()
        .campaign_requirement();
    let mut creation = inputs(&root, &config, &paths, &entries, None);
    let (accounting, peer) = add_evaluation(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(20_000).unwrap(),
        &mut creation,
    );
    if joint {
        let original = fs::read_to_string(&accounting).unwrap();
        fs::write(&accounting, with_joint_policy(&original)).unwrap();
    }
    let original_accounting = fs::read_to_string(&accounting).unwrap();
    let (_, selected) = evaluated::take_sequence_options(&creation, None).unwrap();
    let selected = selected.unwrap().read().unwrap();
    entries[0].loaded.expected_campaigns = Some(campaigns);
    entries[0].loaded.creation_campaigns = Some(campaigns);

    // The retained input is an actual first acknowledged learned/Andon/
    // campaign image. We deliberately do not claim that it contains the
    // requested predecessor Message: later replay owns that separate check.
    let ((host, _human, _prediction, _identity), _evaluator) =
        selected.create(&config, &entries[0].loaded).unwrap();
    assert_eq!(host.joint_credibility_policy().unwrap().is_some(), joint);
    let anchor = root.0.join("evaluated-admission-input.anchor");
    anchors::export_acknowledged(&host.history_anchor().unwrap(), &anchor).unwrap();
    drop(host);
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let archive = fs::read(&anchor).unwrap();
    let staged = config.store.join("delivery.pending");
    fs::write(&staged, b"preserve original pre-admission staging").unwrap();

    let mut args = inputs(&root, &config, &paths[1..], &entries[1..], None);
    remove_option(&mut args, "--campaign-profile");
    args.extend([
        "--after-message".into(),
        "1".into(),
        "--history-anchor".into(),
        anchor.display().to_string(),
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
    ]);
    let originals = paths[1..]
        .iter()
        .map(|path| fs::read_to_string(path).unwrap())
        .collect::<Vec<_>>();
    let documents = originals
        .iter()
        .map(|original| wrapped(original, 512, 16))
        .collect::<Vec<_>>();
    for (path, document) in paths[1..].iter().zip(&documents) {
        fs::write(path, document).unwrap();
    }
    let admitted = block_first_asset(&root);
    assert_eq!(preflight_error(&args), admitted);

    for case in 0..7 {
        let mut chosen = args.clone();
        fs::write(&accounting, &original_accounting).unwrap();
        for (path, document) in paths[1..].iter().zip(&documents) {
            fs::write(path, document).unwrap();
        }
        match case {
            0 => fs::write(&paths[1], &originals[0]).unwrap(),
            1 => fs::write(&paths[1], format!(
                r#"{{"schema":"fa.learned-recovery-policy/1","effective_policy":{},"recipe":{}}}"#,
                policy_json(512), originals[0],
            )).unwrap(),
            2 => fs::write(&paths[2], wrapped(&originals[1], 513, 16)).unwrap(),
            3 => fs::write(&paths[2], wrapped(&originals[1], 512, 17)).unwrap(),
            4 => remove_option(&mut chosen, "--history-anchor"),
            5 => fs::write(&accounting, incomplete_joint_profile(&original_accounting)).unwrap(),
            6 => fs::write(&paths[2], wrapped(&held_out_joint_recipe(&originals[1]), 512, 16)).unwrap(),
            _ => unreachable!(),
        }
        let refused = preflight_error(&chosen);
        assert_ne!(refused, admitted, "case {case} reached model intake");
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&staged).unwrap(),
            b"preserve original pre-admission staging"
        );
        assert_eq!(fs::read(&anchor).unwrap(), archive);
        assert!(!root.0.join("final.anchor").exists());
        assert!(!root.0.join("evaluator.sock").exists());
        quiescent(&root);
    }
    for (path, document) in paths[1..].iter().zip(&documents) {
        fs::write(path, document).unwrap();
    }
    fs::write(&accounting, &original_accounting).unwrap();
    assert_eq!(preflight_error(&args), admitted);
    assert_eq!(
        fs::read(config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(&staged).unwrap(),
        b"preserve original pre-admission staging"
    );
    assert_eq!(fs::read(&anchor).unwrap(), archive);
    assert!(!root.0.join("final.anchor").exists());
    assert!(!root.0.join("evaluator.sock").exists());
    quiescent(&root);
}
