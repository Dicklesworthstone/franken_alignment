//! Actual reviewed Unknown attempts retain the complete publication contract.
//! Fixtures use the original numerical owner and producer; no outcome is forged.
use super::*;
use crate::{config::CLOCK_DOMAIN, workflow::actor_service::andon_settings};
use fa_reference::action::consequence::{
    delivery::persistent::{
        governance::PolicyUpdate,
        observed::{
            guarded::FileCampaignRequirement,
            publication::capture::heartbeat::feed::PublicationFeedFile,
        },
    },
    policy_campaign::ReplayLimits,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Kind {
    Feed,
    Waiting,
    Snapshot,
    Joint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum PolicyKind {
    Original,
    Campaign,
    Replaced,
}

#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Case {
    pub kind: Kind,
    pub accounted: bool,
    pub topology: bool,
    pub policy: PolicyKind,
}

pub(in super::super) fn document(root: &Root, config: &Config, kind: Kind) -> String {
    match kind {
        Kind::Waiting => format!(
            r#"{{"schema":"fa.supervised-witnesses/4","max_retries":4,"source":91,"original":"{0}/original.bin","current":"{0}/current.bin","feed":{{"source":41,"path":"{0}/feed.bin","after":0,"clock":"unix_milliseconds","max_age_ms":5000,"lookup":{{"steps":10000,"bytes":1048576}}}},"limits":{{"bindings":8,"steps":10000,"value_bytes":1048576}},"requests":[{{"kind":"exact_value","key":0,"role":"subject"}},{{"kind":"absent_key","key":1}}]}}"#,
            root.0.display()
        ),
        Kind::Joint => joint(&checked_tests::profile_json(root, config, false)),
        Kind::Feed | Kind::Snapshot => {
            checked_tests::profile_json(root, config, kind == Kind::Snapshot)
        }
    }
}

fn joint(publication: &str) -> String {
    format!(
        r#"{{"schema":"fa.supervised-joint-publication/1","joint":{{"id":9,"generation":1,"minimum_safe_roots":2,"minimum_violation_roots":2,"maximum_escape_ppm":0,"maximum_false_stop_ppm":0,"max_cases":8,"max_member_outcomes":32}},"publication":{publication}}}"#
    )
}

pub(in super::super) fn retained_unknown(root: &Root, case: Case) -> (Config, Inputs, String) {
    assert!(!case.accounted || case.kind != Kind::Joint);
    let mut config = configured_at(root, 0);
    let native = inputs(root, &config);
    let (_, producer) = checked_tests::publication_at(root, &config, false, ElapsedTick(1000));
    assert_eq!(producer.image().profile().clock_domain, CLOCK_DOMAIN);
    let document = document(root, &config, case.kind);
    fs::write(root.0.join("publication.json"), &document).unwrap();
    let publication = PublicationProfile::decode(document.as_bytes()).unwrap();
    let selected = bootstrap::selection(&config, &native, Some(&publication)).unwrap();
    let campaigns = (case.policy == PolicyKind::Campaign).then_some(FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    });
    let retained = history(&config, root, None, 1);
    let topology = case.topology.then(|| {
        mediated::Selection::read(
            &config,
            &creation(root),
            false,
            Some(&retained),
            Some(&publication),
        )
        .unwrap()
    });
    let mut custody = topology
        .as_ref()
        .map(|topology| mediated::Custody::admit(&config, topology, Some(&retained)).unwrap());
    let mut control = Control::new(&config, 91, None).unwrap();
    let deadline = Deadline {
        logical: ElapsedTick(10_000),
        started: Instant::now(),
        wall: Duration::from_secs(10),
    };
    let evaluation = case.accounted.then(|| {
        let (actor, _) = profiles(root, &config);
        evaluation_tests::selected(root, &config, &actor, std::process::id() + 100_000).0
    });
    let (mut host, human) = if let Some(custody) = &mut custody {
        let (host, human, governor, evaluator) = custody
            .start_governed(
                &config,
                &native,
                selected,
                evaluation.as_ref(),
                campaigns,
                None,
                &mut control,
                &deadline,
                &mut || ElapsedTick(1000),
            )
            .unwrap();
        assert_eq!(governor.is_some(), campaigns.is_some());
        assert_eq!(evaluator.is_some(), case.accounted);
        drop((governor, evaluator));
        (host, human)
    } else if case.accounted {
        let settings = andon_settings::Settings::read(&root.0.join("andon.json")).unwrap();
        let (host, human, governor, evaluator) =
            bootstrap::prepare_andon_selected(&config, &native, selected, &settings, campaigns)
                .unwrap();
        assert_eq!(governor.is_some(), campaigns.is_some());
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
    if case.policy == PolicyKind::Replaced {
        let current = host.inspect().control;
        let policy = crate::config::policy_from_json(
            strict_json::parse(POLICY.as_bytes(), Limits::default()).unwrap(),
        )
        .unwrap();
        let update =
            PolicyUpdate::new(701, current.sequence, current.ledger.epoch, policy).unwrap();
        host.replace_policy(host.revision(), &update).unwrap();
    }
    let (_, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    if let Some(custody) = &mut custody {
        custody.attach(&mut driver).unwrap();
        assert!(
            mediated::certify(&mut driver, &mut control, &human, &deadline, &mut || {
                ElapsedTick(1000)
            })
            .unwrap()
        );
    }
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(1000)).unwrap();
        reviewed_message_with_publication(
            &mut host,
            &human,
            &mut config,
            &native,
            false,
            |host, attempt| {
                let current = if case.kind == Kind::Waiting {
                    let action = host.request_action(91).unwrap();
                    let original = producer.image().capture(attempt, action).unwrap();
                    for name in ["original.bin", "current.bin"] {
                        fs::write(root.0.join(name), original.to_bytes().unwrap()).unwrap();
                    }
                    fs::write(
                        root.0.join("feed.bin"),
                        producer.image().batch().to_bytes().unwrap(),
                    )
                    .unwrap();
                    let feed = PublicationFeedFile::new(root.0.join("feed.bin"), 41).unwrap();
                    assert!(
                        host.refresh_publication_feed(host.revision(), &feed, || ElapsedTick(1000))
                            .unwrap()
                            .unwrap()
                            .freshness
                            .eligibility
                            .is_ok()
                    );
                    publication
                        .prepare_with_clock(host, attempt, || ElapsedTick(1000))
                        .unwrap();
                    PublicationInputFile::new(root.0.join("current.bin"), 91).unwrap()
                } else {
                    publication
                        .prepare_with_clock(host, attempt, || ElapsedTick(1000))
                        .unwrap();
                    host.publication_producer_reader(
                        attempt,
                        root.0.join("producer/delivery.bin"),
                        producer.image().profile(),
                    )
                    .unwrap()
                };
                host.refresh_publication_from_file(host.revision(), attempt, &current)
                    .unwrap()
                    .unwrap();
                Some(current)
            },
        );
        let state = host.inspect();
        assert_eq!(state.executions, 0);
        assert_eq!(
            state
                .control
                .ledger
                .stages
                .values()
                .copied()
                .collect::<Vec<_>>(),
            [ActionState::Unknown]
        );
        assert!(state.control.ledger.charged > 0);
        assert!(host.decoder_inspection().unwrap().numerical.sampled_draws > 0);
        if !case.topology {
            archive::export_acknowledged(
                &host.history_anchor().unwrap(),
                &root.0.join("history-1.bin"),
            )
            .unwrap();
        }
    }
    if let Some(custody) = &mut custody {
        custody.retain_driver(&driver, Ok(())).unwrap();
    }
    drop((driver, human, producer));
    (config, native, document)
}

pub(in super::super) fn remove_live_inputs(
    root: &Root,
    config: &Config,
    document: &str,
    topology: bool,
) {
    let publication = PublicationProfile::decode(document.as_bytes()).unwrap();
    for path in publication.input_paths() {
        fs::remove_file(path).unwrap();
    }
    fs::remove_file(config.source.path()).unwrap();
    if topology {
        for name in ["live-1.json", "inventory-1.json"] {
            fs::remove_file(root.0.join(name)).unwrap();
        }
    }
}

pub(in super::super) fn append_accounting(
    root: &Root,
    before: &FileDeliverySnapshot,
    args: &mut Vec<String>,
) {
    let floors = root.0.join("full-publication-floors.json");
    fs::write(&floors, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        before.revision, before.control.sequence, before.control.ledger.epoch)).unwrap();
    args.extend([
        "--andon".into(),
        root.0.join("andon.json").display().to_string(),
        "--evaluation-recovery".into(),
        floors.display().to_string(),
    ]);
}

fn selected_arguments(
    root: &Root,
    config: &Config,
    before: &FileDeliverySnapshot,
    case: Case,
    cut: u64,
) -> Vec<String> {
    let mut args = if case.topology {
        arguments(root, config, &checkpoint(root, 1), false, cut)
    } else {
        vec![
            "abandon-unknown".into(),
            write_supervisor(root, config).display().to_string(),
            root.0.join("abandon.json").display().to_string(),
            "--native-text".into(),
            root.0.join("recipe.json").display().to_string(),
            "--history-anchor".into(),
            root.0.join("history-1.bin").display().to_string(),
            "--retain-history-anchor".into(),
            root.0
                .join(format!("history-{cut}.bin"))
                .display()
                .to_string(),
        ]
    };
    if case.accounted {
        append_accounting(root, before, &mut args);
    }
    args.extend([
        "--publication-profile".into(),
        root.0.join("publication.json").display().to_string(),
    ]);
    args
}

#[test]
fn full_publication_unknown_abandonment_preserves_liability_work_and_exact_retained_retries() {
    for (kind, accounted, topology) in [
        (Kind::Feed, false, false),
        (Kind::Waiting, true, false),
        (Kind::Snapshot, true, false),
        (Kind::Joint, false, false),
        (Kind::Feed, true, true),
        (Kind::Waiting, false, true),
        (Kind::Waiting, true, true),
        (Kind::Snapshot, true, true),
        (Kind::Joint, false, true),
    ] {
        let case = Case {
            kind,
            accounted,
            topology,
            policy: PolicyKind::Original,
        };
        let root = Root::new();
        let (config, native, original_profile) = retained_unknown(&root, case);
        let read = || {
            FileOversight::read_decoder_text_progress(
                &config.store,
                &config.profile,
                &native.decoder,
                &native.tokenizer,
                native.generation,
            )
            .unwrap()
        };
        let before = read();
        let state = &before.publication;
        let attempt = *state.control.ledger.stages.keys().next().unwrap();
        instruction(&root, state, attempt, state.control.sequence);
        let anchor = fs::read(root.0.join("history-1.bin")).unwrap();
        let source = topology.then(|| checkpoint(&root, 1));
        remove_live_inputs(&root, &config, &original_profile, topology);
        let args = selected_arguments(&root, &config, state, case, 2);
        let canonical = config.store.join("delivery.bin");
        let bytes = fs::read(&canonical).unwrap();
        let staging = config.store.join("delivery.pending");
        fs::write(&staging, b"independent unconfirmed staging").unwrap();
        let refused = |args: &[String]| {
            let mut output = Vec::new();
            assert!(
                crate::command_with_output(args.to_vec(), &mut output).is_err(),
                "{case:?}"
            );
            assert!(output.is_empty());
            assert_eq!(fs::read(&canonical).unwrap(), bytes);
            assert_eq!(
                fs::read(&staging).unwrap(),
                b"independent unconfirmed staging"
            );
            assert!(!root.0.join("history-2.bin").exists());
            assert!(!root.0.join("source-2.bin").exists());
        };
        refused(&args[..args.len() - 2]);
        let changed_fallback = document(
            &root,
            &config,
            if kind == Kind::Snapshot {
                Kind::Feed
            } else {
                Kind::Snapshot
            },
        );
        let changed_joint = if kind == Kind::Joint {
            original_profile.replace("\"id\":9", "\"id\":10")
        } else {
            joint(&original_profile)
        };
        for changed in [
            original_profile.replace("\"source\":41", "\"source\":42"),
            original_profile.replace("\"max_age_ms\":5000", "\"max_age_ms\":4999"),
            original_profile.replace("\"steps\":10000", "\"steps\":9999"),
            changed_fallback,
            changed_joint,
        ] {
            assert_ne!(changed, original_profile);
            PublicationProfile::decode(changed.as_bytes()).unwrap();
            fs::write(root.0.join("publication.json"), changed).unwrap();
            refused(&args);
        }
        fs::write(root.0.join("publication.json"), &original_profile).unwrap();
        let mut output = Vec::new();
        crate::command_with_output(args, &mut output).unwrap();
        let after = read();
        assert_eq!(after.publication.revision, state.revision + 1);
        assert_eq!(
            after.publication.control.ledger.stages[&attempt],
            ActionState::IrrecoverablyUnknown
        );
        assert_eq!(
            after.publication.control.ledger.charged,
            state.control.ledger.charged
        );
        assert_eq!(
            after.publication.control.ledger.available,
            state.control.ledger.available
        );
        assert_eq!(
            after.publication.control.ledger.reserved,
            state.control.ledger.reserved
        );
        assert_eq!(
            (after.publication.executions, &after.publication.payload),
            (state.executions, &state.payload)
        );
        assert_eq!(after.numerical.numerical, before.numerical.numerical);
        assert_eq!(
            after.text.generation_revision(),
            before.text.generation_revision()
        );
        assert!(!staging.exists());
        let terminal_anchor = archive::load(&root.0.join("history-2.bin")).unwrap();
        assert_eq!(terminal_anchor.revision(), after.publication.revision);
        if let Some(source) = source {
            let terminal_source = checkpoint(&root, 2);
            assert_eq!(terminal_source.work(), source.work());
            assert_eq!(terminal_source.last_operation(), source.last_operation());
            assert_eq!(terminal_source.available(), source.available());
        }
        let terminal_bytes = fs::read(&canonical).unwrap();
        let mut retried = Vec::new();
        crate::command_with_output(
            selected_arguments(&root, &config, state, case, 3),
            &mut retried,
        )
        .unwrap();
        assert_eq!(retried, output);
        assert_eq!(fs::read(&canonical).unwrap(), terminal_bytes);
        assert_eq!(
            archive::load(&root.0.join("history-3.bin")).unwrap(),
            terminal_anchor
        );
        if topology {
            assert_eq!(checkpoint(&root, 3), checkpoint(&root, 2));
        }
        assert_eq!(fs::read(root.0.join("history-1.bin")).unwrap(), anchor);
        assert!(!config.source.path().exists());
        for path in PublicationProfile::decode(original_profile.as_bytes())
            .unwrap()
            .input_paths()
        {
            assert!(!path.exists());
        }
    }
}
