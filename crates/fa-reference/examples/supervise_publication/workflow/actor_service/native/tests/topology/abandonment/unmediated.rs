//! Plain, accounted and campaign histories without a topology checkpoint.
use super::*;
use crate::workflow::actor_service::{andon_settings, governor::protocol};
use fa_reference::action::consequence::{
    delivery::persistent::observed::guarded::FileCampaignRequirement, policy_campaign::ReplayLimits,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum OriginalPolicy {
    Bootstrap,
    Campaign,
    Direct,
}

#[test]
fn unmediated_native_cli_abandons_only_the_original_unknown_with_its_exact_guard_inventory() {
    for accounted in [false, true] {
        exercise(accounted, OriginalPolicy::Bootstrap);
        exercise(accounted, OriginalPolicy::Campaign);
    }
}

#[test]
fn plain_and_accounted_abandonment_require_the_complete_directly_replaced_policy() {
    for accounted in [false, true] {
        exercise(accounted, OriginalPolicy::Direct);
    }
}

const DIRECT: &str = r#"{"generation":2,"nodes":[{"op":"payload_at_most","maximum":256}]}"#;

fn exercise(accounted: bool, policy: OriginalPolicy) {
    let governed = policy == OriginalPolicy::Campaign;
    let root = Root::new();
    let mut config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let selected = bootstrap::selection(&config, &native, None).unwrap();
    let campaigns = governed.then_some(FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    });
    let (mut host, human) = if accounted {
        let (actor, _) = profiles(&root, &config);
        let (_, _, path) =
            evaluation_tests::selected(&root, &config, &actor, std::process::id() + 100_000);
        let settings = andon_settings::Settings::read(&path).unwrap();
        let (host, human, governor, evaluator) =
            bootstrap::prepare_andon_selected(&config, &native, selected, &settings, campaigns)
                .unwrap();
        assert_eq!(governor.is_some(), governed);
        drop((governor, evaluator));
        (host, human)
    } else if let Some(campaigns) = campaigns {
        let (host, human, governor) =
            bootstrap::prepare_governed(&config, &native, selected, campaigns).unwrap();
        drop(governor);
        (host, human)
    } else {
        bootstrap::prepare(&config, &native, selected, false).unwrap()
    };

    let stale = root.0.join("before-message.anchor");
    archive::export_acknowledged(&host.history_anchor().unwrap(), &stale).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1000))
        .unwrap();
    reviewed_message(&mut host, &human, &mut config, &native, false);
    if policy == OriginalPolicy::Direct {
        use fa_reference::action::consequence::delivery::persistent::governance::PolicyUpdate;
        let current = host.inspect().control;
        let replacement = crate::config::policy_from_json(
            strict_json::parse(DIRECT.as_bytes(), Limits::default()).unwrap(),
        )
        .unwrap();
        let change =
            PolicyUpdate::new(701, current.sequence, current.ledger.epoch, replacement).unwrap();
        host.replace_policy(host.revision(), &change).unwrap();
    }
    let before = host.inspect();
    let attempt = *before.control.ledger.stages.keys().next().unwrap();
    assert_eq!(before.control.ledger.stages[&attempt], ActionState::Unknown);
    let numerical = host.decoder_inspection().unwrap().numerical;
    let retained = root.0.join("unknown.anchor");
    archive::export_acknowledged(&host.history_anchor().unwrap(), &retained).unwrap();
    let old_archive = fs::read(&retained).unwrap();
    drop((host, human));
    fs::remove_file(config.source.path()).unwrap();

    let supervisor = write_supervisor(&root, &config);
    let output = root.0.join("disposition.anchor");
    let mut args = vec![
        "abandon-unknown".into(),
        supervisor.display().to_string(),
        root.0.join("abandon.json").display().to_string(),
        "--native-text".into(),
        root.0.join("recipe.json").display().to_string(),
        "--history-anchor".into(),
        retained.display().to_string(),
        "--retain-history-anchor".into(),
        output.display().to_string(),
    ];
    let minimum = format!(
        r#"{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}"#,
        before.revision, before.control.sequence, before.control.ledger.epoch
    );
    if accounted {
        let floors = root.0.join("evaluation-floors.json");
        fs::write(
            &floors,
            format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{minimum}}}"#),
        )
        .unwrap();
        args.extend([
            "--andon".into(),
            root.0.join("andon.json").display().to_string(),
            "--evaluation-recovery".into(),
            floors.display().to_string(),
        ]);
    }
    let requirements = root.0.join("policy-recovery.json");
    let supervisor_json =
        strict_json::parse(&fs::read(&supervisor).unwrap(), Limits::default()).unwrap();
    let original_policy = protocol::json(supervisor_json.get("policy").unwrap());
    let direct_document = |effective: &str| {
        format!(
            r#"{{"schema":"fa.native-abandonment-requirements/1","effective_policy":{effective},"guards":{{"campaigns":null,"decoder_stop":null,"identity":null,"credential":null}},"minimum":{minimum}}}"#
        )
    };
    match policy {
        OriginalPolicy::Bootstrap => {}
        OriginalPolicy::Campaign => {
            fs::write(&requirements, format!(r#"{{"schema":"fa.native-recovery-requirements/1","effective_policy":{original_policy},"guards":{{"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"decoder_stop":null,"identity":null,"credential":null}},"minimum":{minimum}}}"#)).unwrap();
        }
        OriginalPolicy::Direct => fs::write(&requirements, direct_document(DIRECT)).unwrap(),
    }
    if policy != OriginalPolicy::Bootstrap {
        args.extend([
            "--recovery-requirements".into(),
            requirements.display().to_string(),
        ]);
    }
    instruction(&root, &before, attempt, before.control.sequence);
    let canonical = config.store.join("delivery.bin");
    let bytes = fs::read(&canonical).unwrap();
    let staging = config.store.join("delivery.pending");
    fs::write(&staging, b"unconfirmed independent staging").unwrap();
    let refused = |args: &[String]| {
        let mut report = Vec::new();
        assert!(crate::command_with_output(args.to_vec(), &mut report).is_err());
        assert!(report.is_empty() && !output.exists());
        assert_eq!(fs::read(&canonical).unwrap(), bytes);
        assert_eq!(
            fs::read(&staging).unwrap(),
            b"unconfirmed independent staging"
        );
    };
    let mut prior = args.clone();
    prior[6] = stale.display().to_string();
    refused(&prior);
    if policy != OriginalPolicy::Bootstrap {
        refused(&args[..args.len() - 2]);
    }
    if policy == OriginalPolicy::Direct {
        for mismatch in [
            direct_document(&original_policy),
            direct_document(&DIRECT.replace("256", "255")),
            direct_document(DIRECT).replace(
                &minimum,
                &format!(
                    r#"{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}"#,
                    before.revision + 1,
                    before.control.sequence,
                    before.control.ledger.epoch
                ),
            ),
        ] {
            fs::write(&requirements, mismatch).unwrap();
            refused(&args);
        }
        fs::write(&requirements, direct_document(DIRECT)).unwrap();
    }
    if accounted {
        let mut no_accounting = args.clone();
        no_accounting.drain(9..13);
        refused(&no_accounting);
    }
    let mut first = Vec::new();
    crate::command_with_output(args.clone(), &mut first).unwrap();
    let report = strict_json::parse(&first, Limits::default()).unwrap();
    let value = report.get("knowledge").unwrap().get("value").unwrap();
    assert_eq!(
        value.get("topology_checkpoint_retained").unwrap(),
        &strict_json::Json::Null
    );
    assert_eq!(
        value.get("history_anchor_retained").unwrap().as_bool(),
        Some(true)
    );
    assert_eq!(
        value
            .get("effect_outcome")
            .unwrap()
            .get("reason")
            .unwrap()
            .as_str(),
        Some("OutcomeUnknown")
    );
    let after = FileOversight::read_decoder_text_progress(
        &config.store,
        &config.profile,
        &native.decoder,
        &native.tokenizer,
        native.generation,
    )
    .unwrap();
    assert_eq!(after.numerical.numerical, numerical);
    assert_eq!(after.publication.revision, before.revision + 1);
    assert_eq!(
        after.publication.control.ledger.stages[&attempt],
        ActionState::IrrecoverablyUnknown
    );
    assert_eq!(
        after.publication.control.ledger.charged,
        before.control.ledger.charged
    );
    assert_eq!(
        after.publication.control.ledger.available,
        before.control.ledger.available
    );
    assert_eq!(
        after.publication.control.ledger.reserved,
        before.control.ledger.reserved
    );
    assert_eq!(
        (after.publication.executions, &after.publication.payload),
        (0, &before.payload)
    );
    assert_eq!(
        archive::load(&output).unwrap().revision(),
        after.publication.revision
    );
    let committed = fs::read(&canonical).unwrap();
    let recovered = root.0.join("retry.anchor");
    args[8] = recovered.display().to_string();
    let mut retry = Vec::new();
    crate::command_with_output(args, &mut retry).unwrap();
    assert_eq!(retry, first);
    assert_eq!(fs::read(&canonical).unwrap(), committed);
    assert_eq!(fs::read(recovered).unwrap(), fs::read(output).unwrap());
    assert_eq!(fs::read(retained).unwrap(), old_archive);
    assert!(!config.source.path().exists());
}
