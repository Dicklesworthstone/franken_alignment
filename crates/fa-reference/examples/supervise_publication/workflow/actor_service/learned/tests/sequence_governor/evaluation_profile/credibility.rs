//! Governed command admission keeps both independent numerical grants on the
//! original joint-accounted owner. These tests prove preflight ordering and
//! custody preservation; live policy and weight transitions are tested separately.
use super::*;

fn select_credibility(path: &Path) -> String {
    let original = fs::read_to_string(path).unwrap();
    let mut fields = json(original.as_bytes()).as_object().unwrap().clone();
    assert!(fields.contains_key("policy_promotion"));
    fields.insert("response_bytes".into(), json(b"65536"));
    fields.insert(
        "credibility_promotion".into(),
        json(br#"{"queries":8,"max_replay_events":4096,"numerical_replay_events":4096,"authority":"promote_qualified_credibility"}"#),
    );
    let selected = live_governor::protocol::json(&Json::Object(fields));
    fs::write(path, &selected).unwrap();
    selected
}

fn without_numerical_budget(original: &str, name: &str) -> String {
    let mut fields = json(original.as_bytes()).as_object().unwrap().clone();
    let mut grant = fields[name].as_object().unwrap().clone();
    assert!(grant.remove("numerical_replay_events").is_some());
    fields.insert(name.into(), Json::Object(grant));
    live_governor::protocol::json(&Json::Object(fields))
}

#[test]
fn governed_joint_creation_admits_both_paid_grants_before_assets_and_requires_each_contract() {
    let root = Root::new();
    let (config, paths, entries) = selected(&root, None, None);
    let (_, operator, _) = selections(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let mut args = inputs(&root, &config, &paths, &entries, None);
    let (accounting, _) = add_evaluation(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(20_000).unwrap(),
        &mut args,
    );
    let marginal = fs::read_to_string(&accounting).unwrap();
    let joint = with_joint_policy(&marginal);
    fs::write(&accounting, &joint).unwrap();
    let complete_operator = select_credibility(&operator);

    // Traverse actual recipe/model/helper intake and all three independent
    // role checks, then stop before a clock can establish live custody.
    let mut clock_reads = 0;
    let error = resident::command_with_clock(&args, None, || {
        clock_reads += 1;
        ElapsedTick(u64::MAX)
    })
    .unwrap_err();
    assert_eq!(
        clock_reads, 1,
        "complete dual-grant selection refused: {error}"
    );
    no_live_custody(&root, &config);

    let admitted = block_first_asset(&root);
    assert_eq!(preflight_error(&args), admitted);
    for case in 0..3 {
        fs::write(&accounting, &joint).unwrap();
        fs::write(&operator, &complete_operator).unwrap();
        let expected = match case {
            0 => {
                fs::write(&accounting, &marginal).unwrap();
                "original joint evaluation/Andon profile"
            }
            1 => {
                fs::write(
                    &operator,
                    without_numerical_budget(&complete_operator, "credibility_promotion"),
                )
                .unwrap();
                "credibility promotion requires an explicit numerical replay budget"
            }
            2 => {
                fs::write(
                    &operator,
                    without_numerical_budget(&complete_operator, "policy_promotion"),
                )
                .unwrap();
                "governed learned promotion requires an explicit numerical replay budget"
            }
            _ => unreachable!(),
        };
        let refused = preflight_error(&args);
        assert!(refused.contains(expected), "case {case}: {refused}");
        assert_ne!(refused, admitted, "case {case} reached numerical assets");
        no_live_custody(&root, &config);
    }
    fs::write(&accounting, &joint).unwrap();
    fs::write(&operator, &complete_operator).unwrap();
    assert_eq!(preflight_error(&args), admitted);
    no_live_custody(&root, &config);
}

#[test]
fn governed_joint_recovery_admits_both_grants_without_replacing_retained_custody() {
    let root = Root::new();
    let (config, paths, mut entries) = selected(&root, None, None);
    let (governor, operator, _) = selections(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let campaigns = live_governor::Settings::read(&governor)
        .unwrap()
        .campaign_requirement();
    let mut creation = inputs(&root, &config, &paths, &entries, None);
    let (accounting, peer) = add_evaluation(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(20_000).unwrap(),
        &mut creation,
    );
    let marginal = fs::read_to_string(&accounting).unwrap();
    let joint = with_joint_policy(&marginal);
    fs::write(&accounting, &joint).unwrap();
    let complete_operator = select_credibility(&operator);
    let (_, selection) = evaluated::take_sequence_options(&creation, None).unwrap();
    let selection = selection.unwrap().read().unwrap();
    entries[0].loaded.expected_campaigns = Some(campaigns);
    entries[0].loaded.creation_campaigns = Some(campaigns);
    let ((host, _human, _prediction, _identity), _evaluator) =
        selection.create(&config, &entries[0].loaded).unwrap();
    assert!(host.joint_credibility_policy().unwrap().is_some());
    let anchor = root.0.join("dual-grant-admission-input.anchor");
    anchors::export_acknowledged(&host.history_anchor().unwrap(), &anchor).unwrap();
    drop(host);
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let archive = fs::read(&anchor).unwrap();
    let staged = config.store.join("delivery.pending");
    fs::write(&staged, b"preserve original dual-grant staging").unwrap();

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
    for path in &paths[1..] {
        let original = fs::read_to_string(path).unwrap();
        fs::write(path, wrapped(&original, 512, 16)).unwrap();
    }
    let admitted = block_first_asset(&root);
    assert_eq!(preflight_error(&args), admitted);
    for case in 0..3 {
        fs::write(&accounting, &joint).unwrap();
        fs::write(&operator, &complete_operator).unwrap();
        let expected = match case {
            0 => {
                fs::write(&accounting, &marginal).unwrap();
                "original joint evaluation/Andon profile"
            }
            1 => {
                fs::write(
                    &operator,
                    without_numerical_budget(&complete_operator, "credibility_promotion"),
                )
                .unwrap();
                "credibility promotion requires an explicit numerical replay budget"
            }
            2 => {
                fs::write(
                    &operator,
                    without_numerical_budget(&complete_operator, "policy_promotion"),
                )
                .unwrap();
                "governed learned promotion requires an explicit numerical replay budget"
            }
            _ => unreachable!(),
        };
        let refused = preflight_error(&args);
        assert!(refused.contains(expected), "case {case}: {refused}");
        assert_ne!(refused, admitted, "case {case} reached numerical assets");
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&staged).unwrap(),
            b"preserve original dual-grant staging"
        );
        assert_eq!(fs::read(&anchor).unwrap(), archive);
        assert!(!root.0.join("final.anchor").exists());
        assert!(!root.0.join("evaluator.sock").exists());
        quiescent(&root);
    }
    fs::write(&accounting, &joint).unwrap();
    fs::write(&operator, &complete_operator).unwrap();
    assert_eq!(preflight_error(&args), admitted);
    assert_eq!(
        fs::read(config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(&staged).unwrap(),
        b"preserve original dual-grant staging"
    );
    assert_eq!(fs::read(&anchor).unwrap(), archive);
    assert!(!root.0.join("final.anchor").exists());
    assert!(!root.0.join("evaluator.sock").exists());
    quiescent(&root);
}
