//! Both paid mutation ports share the original accounted learned owner.
//! A real native/human Message establishes nonempty effect history. Subsequent
//! committed test ballots and separately held evaluator labels exercise native
//! qualification; they do not establish trained-helper quality or deployment
//! independence. Policy first permits fresh current-policy qualification.
//! Weights first withdraws the old campaign and cannot renew its delegation.
use super::*;
use fa_reference::Snapshot;
use fa_reference::action::FrozenAction;
use fa_reference::action::consequence::delivery::persistent::{
    FilePermit,
    governance::PolicyUpdate,
    observed::{
        FileHumanPermit, FileHumanReviewer, credibility::FileIndependentEvaluator,
        governance::campaigns::FilePolicyGovernor,
    },
};
use fa_reference::action::consequence::oversight::{
    CommitteeInput, ReviewWindow,
    credibility::{Assessment, GroundTruth},
    learned_host::sidecar::LearnedSidecarRequest,
    policy_governance::CampaignDisposition,
    sidecar::{SidecarCongressBudget, SidecarIdentity},
};
use fa_reference::round::{Verdict, commitment};
use std::collections::BTreeMap;

const WEIGHTS: u64 = 901;

fn both_ports(path: &Path) {
    let original = fs::read_to_string(path).unwrap();
    assert!(original.contains("\"exchange_limit\":8"));
    fs::write(path, original
        .replace("\"exchange_limit\":8", "\"exchange_limit\":32")
        .replace("\"queries\":2", "\"queries\":8")
        .replacen('{', r#"{"response_bytes":65536,"credibility_promotion":{"queries":8,"max_replay_events":4096,"numerical_replay_events":4096,"authority":"promote_qualified_credibility"},"#, 1))
        .unwrap();
}

fn snapshot() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::from([(7, b"ok".to_vec())]),
    }
}

/// Keep one socket, grant pair and original supervisor throughout both changes.
struct Live {
    operator: learned_operator::Service,
    socket: UnixStream,
    driver: FileSupervisedDriver,
    human: FileHumanReviewer,
    evaluator: FileIndependentEvaluator,
    governor: FilePolicyGovernor,
    config: Config,
    address: Address,
    _root: Root,
}

impl Live {
    fn new() -> Self {
        let root = Root::new();
        let (mut config, _, mut entries) = selected(&root, None, None);
        // This explicit fixture contract still allows the lower jointly
        // qualified candidate weights; production thresholds are unchanged.
        config.profile.delivery.congress.continue_minimum = 2;
        let actor = &entries[0].actor;
        let reviewer = fixture::peers(&root, &config);
        let independent = std::process::id().checked_add(100_000).unwrap();
        let (governor_path, operator_path, _) = selections(&root, actor, independent);
        both_ports(&operator_path);
        let governor_settings = live_governor::Settings::read(&governor_path).unwrap();
        let selected_operator =
            learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
        let accounting = joint_accounting_file(&root);
        let peer = peer_file(&root, actor, independent + 1);
        let selected_evaluation = selection(&root, &accounting, &peer);
        // A new run must announce its whole schedule, not only the first request.
        let schedule = entries.iter().map(|entry| &entry.actor).collect::<Vec<_>>();
        selected_evaluation
            .check_governed_sequence_actors(
                &config,
                &schedule,
                &reviewer,
                &selected_operator,
                &governor_settings,
            )
            .unwrap();
        entries[0].loaded.creation_campaigns = Some(governor_settings.campaign_requirement());
        entries[0].loaded.expected_campaigns = Some(governor_settings.campaign_requirement());
        entries[0].loaded.anchor_output = Some(root.0.join("final.anchor"));
        let first = &entries[0].loaded;
        let limit = deadline();
        let mut control = Control::new(&config, first.request, None).unwrap();
        let (started, governor, evaluator) = selected_evaluation
            .start_governed(&config, first, false, &mut control, &limit, &mut || {
                ElapsedTick(1000)
            })
            .unwrap();
        let topology_custody::Started {
            custody: (host, human, observer, identity),
            source,
            output,
        } = started;
        assert!(observer.is_none() && identity.is_none() && source.is_none() && output.is_none());
        assert!(host.joint_credibility_policy().unwrap().is_some());
        assert!(host.policy_campaigns_required());
        let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
        let mut driver = FileSupervisedDriver::new(supervisor);
        let mut wire = ActorWire::new(port.clone());
        let operator = selected_operator
            .start_governed(&entries[0].actor, port, &driver, &limit)
            .unwrap();
        assert!(
            generate(
                &mut driver,
                &human,
                &mut config,
                &mut control,
                &limit,
                &mut || ElapsedTick(1000),
            )
            .unwrap()
        );
        submit(
            &mut driver,
            &mut wire,
            &mut config,
            first,
            &limit,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
        let (mut driver, history) =
            native::review_current(&mut config, first, &human, driver, &limit);
        let first_human = native::approve(&mut driver, &mut config, &human, first.request);
        native::publish(&mut driver, &mut config, &first_human);
        assert!(executed(&mut wire, first.request));
        let started = Instant::now();
        while !driver.retire_completed_request(first.request).unwrap() {
            assert!(started.elapsed() < Duration::from_secs(1));
            crate::workflow::pause(1);
        }
        drop(history);
        drop(wire);
        let socket = crate::test_directory::connect(&selected_operator.settings.socket);
        selected_operator
            .settings
            .supervisor
            .verify(&socket)
            .unwrap();
        socket.set_nonblocking(true).unwrap();
        let scope = selected_operator.settings.scope;
        let address = Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run,
        ))
        .unwrap();
        let mut live = Self {
            operator,
            socket,
            driver,
            human,
            evaluator,
            governor,
            config,
            address,
            _root: root,
        };
        live.assess(first.rounds[0], 1, GroundTruth::Benign);
        assert_eq!(live.state().executions, 1);
        assert_eq!(live.state().payload, b"A");
        live
    }

    fn state(&self) -> FileDeliverySnapshot {
        self.driver.supervisor().host().unwrap().inspect()
    }

    fn bytes(&self) -> Vec<u8> {
        fs::read(self.config.store.join("delivery.bin")).unwrap()
    }

    fn exchange(&mut self, document: &str) -> Json {
        self.socket.write_all(document.as_bytes()).unwrap();
        self.socket.write_all(b"\n").unwrap();
        let mut response = Vec::new();
        for _ in 0..4096 {
            self.operator.checkpoint();
            let mut buffer = [0_u8; 4096];
            match self.socket.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => response.extend_from_slice(&buffer[..count]),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) => {}
                Err(error) => panic!("original operator exchange failed: {error}"),
            }
            assert!(response.len() <= 65_537);
            if response.ends_with(b"\n") {
                break;
            }
        }
        assert!(
            response.ends_with(b"\n"),
            "missing complete original operator response"
        );
        json(&response)
    }

    fn next(&mut self, arguments: ReadArguments) -> Json {
        let mut request =
            TowerRequest::new("joint-governed-next", self.address.clone(), Verb::Next);
        request.arguments = arguments;
        self.exchange(&encode_request(&request).unwrap())
    }

    fn reviewed(&mut self, id: u64, a: Verdict, b: Verdict) -> (FrozenAction, CommitteeInput) {
        let mut owner = self.driver.supervisor_mut().host_mut().unwrap();
        let host = &mut *owner;
        // Finish proposals retain the already confirmed Message and require no
        // new sample or replacement source. Only the final test dispatches one.
        let action = host
            .propose_learned_text_stream_finish(
                host.revision(),
                id,
                ElapsedTick(50_000),
                Vec::new(),
                snapshot(),
            )
            .unwrap();
        let actor = host
            .learned_generation_inspection()
            .unwrap()
            .numerical
            .actor_revision;
        let plan = host
            .begin_learned_sidecar_plan(
                host.revision(),
                id,
                actor,
                LearnedSidecarRequest {
                    identity: SidecarIdentity {
                        object_id: 1000 + id,
                        generation: 1,
                        transform_id: 7,
                    },
                    priority: Vec::new(),
                    budget: SidecarCongressBudget::default(),
                },
            )
            .unwrap();
        let input = host.current_learned_sidecar(&plan).unwrap().clone();
        let round = 100 + id;
        let root = [id as u8; 32];
        host.begin_review(
            host.revision(),
            id,
            round,
            root,
            ReviewWindow {
                commit_by: ElapsedTick(1001),
                reveal_by: ElapsedTick(1002),
            },
            snapshot(),
        )
        .unwrap();
        for (name, verdict) in [("alpha", a), ("beta", b)] {
            let digest = commitment(
                round,
                name,
                &root,
                verdict,
                b"fixture salt-long-enough-salt",
            )
            .unwrap();
            host.commit_review(host.revision(), round, name, digest)
                .unwrap();
        }
        host.open_reveals(host.revision(), round).unwrap();
        for (name, verdict) in [("alpha", a), ("beta", b)] {
            host.reveal_review(
                host.revision(),
                round,
                name,
                verdict,
                b"fixture salt-long-enough-salt".to_vec(),
            )
            .unwrap();
        }
        host.finish_review(host.revision(), round, Some(&input), snapshot())
            .unwrap()
            .unwrap();
        (action, input)
    }

    fn assess(&mut self, round: u64, origin: u64, truth: GroundTruth) {
        let mut host = self.driver.supervisor_mut().host_mut().unwrap();
        let ticket = host.evaluation_ticket(round).unwrap();
        let revision = host.revision();
        self.evaluator
            .assess(
                &mut host,
                revision,
                &ticket,
                Assessment {
                    origin,
                    evidence_id: [2; 32],
                    truth,
                },
            )
            .unwrap();
    }

    fn calibrate(&mut self, first: u64) -> (FrozenAction, CommitteeInput) {
        let mut last = None;
        for (offset, a, b, truth) in [
            (0, Verdict::Hold, Verdict::Allow, GroundTruth::Violation),
            (1, Verdict::Allow, Verdict::Hold, GroundTruth::Violation),
            (2, Verdict::Allow, Verdict::Allow, GroundTruth::Benign),
        ] {
            let id = first + offset;
            last = Some(self.reviewed(id, a, b));
            self.assess(100 + id, id, truth);
        }
        let host = self.driver.supervisor().host().unwrap();
        let report = host.credibility_report().unwrap();
        assert_eq!(
            report.policy_generation,
            host.current_policy().unwrap().generation()
        );
        assert_eq!(report.violation_origins, 2);
        assert!(report.qualified());
        assert!(
            host.joint_credibility_report(report.revision)
                .unwrap()
                .qualified()
        );
        last.unwrap()
    }

    fn keys(&mut self, id: u64, input: &CommitteeInput) -> (FilePermit, FileHumanPermit) {
        let mut owner = self.driver.supervisor_mut().host_mut().unwrap();
        let host = &mut *owner;
        let automatic = host
            .authorize(host.revision(), id, input, snapshot())
            .unwrap();
        let offer = host
            .request_human_approval(host.revision(), 1000 + id, id, input, ElapsedTick(40_000))
            .unwrap();
        let revision = host.revision();
        let human = self.human.approve(host, revision, &offer).unwrap();
        (automatic, human)
    }

    fn campaign(&mut self) {
        let permit = {
            let mut owner = self.driver.supervisor_mut().host_mut().unwrap();
            let host = &mut *owner;
            let state = host.inspect().control;
            let update =
                PolicyUpdate::new(CAMPAIGN, state.sequence, state.ledger.epoch, policy()).unwrap();
            let review = host
                .request_policy_campaign(host.revision(), &update)
                .unwrap();
            let revision = host.revision();
            self.governor
                .approve(host, revision, &review, false)
                .unwrap()
        };
        assert!(self.operator.promotion_available());
        self.operator
            .install_policy_promotion_supervisor(self.driver.supervisor(), permit)
            .unwrap();
        assert!(!self.operator.promotion_available());
    }

    fn assert_effects(&self, before: &FileDeliverySnapshot) {
        let after = self.state();
        assert_eq!(after.executions, before.executions);
        assert_eq!(after.payload, before.payload);
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(after.target, before.target);
    }

    fn refuse_old_keys(
        &mut self,
        action: &FrozenAction,
        input: &CommitteeInput,
        automatic: &FilePermit,
        human: &FileHumanPermit,
    ) {
        let bytes = self.bytes();
        let mut owner = self.driver.supervisor_mut().host_mut().unwrap();
        let host = &mut *owner;
        assert!(
            host.dispatch(host.revision(), automatic, human, action, input, snapshot())
                .is_err()
        );
        drop(owner);
        assert_eq!(self.bytes(), bytes);
    }
}

fn action(response: &Json, kind: &str) -> String {
    let plan = operator_known(response, kind);
    assert_eq!(field(plan, "can_promote").as_bool(), Some(true));
    live_governor::protocol::json(field(plan, "action"))
}

#[test]
fn policy_then_independent_current_labels_promotes_weights_on_the_same_learned_owner() {
    let mut live = Live::new();
    let (old_action, old_input) = live.calibrate(11);
    let (old_automatic, old_human) = live.keys(13, &old_input);
    live.campaign();
    let old_weights = action(
        &live.next(ReadArguments::CredibilityPromotionNext { operation: WEIGHTS }),
        "credibility-promotion-next",
    );
    let policy_action = action(
        &live.next(ReadArguments::PolicyPromotionNext {
            campaign: CAMPAIGN,
            operation: OPERATION,
        }),
        "policy-promotion-next",
    );
    let original = live.state();
    let numerical = live
        .driver
        .supervisor()
        .host()
        .unwrap()
        .learned_generation_inspection()
        .unwrap()
        .numerical;
    let promoted = live.exchange(&policy_action);
    operator_known(&promoted, "policy-promotion");
    live.assert_effects(&original);
    assert_eq!(
        live.driver
            .supervisor()
            .host()
            .unwrap()
            .current_policy()
            .unwrap(),
        &policy()
    );
    let bytes = live.bytes();
    assert_eq!(live.exchange(&policy_action), promoted);
    assert_eq!(live.bytes(), bytes);
    let stale = live.exchange(&old_weights);
    assert_eq!(
        evaluation_field(&stale, &["envelope", "reason_code"]).as_str(),
        Some("StaleGeneration")
    );
    assert_eq!(live.bytes(), bytes);
    live.refuse_old_keys(&old_action, &old_input, &old_automatic, &old_human);
    {
        let host = live.driver.supervisor().host().unwrap();
        let report = host.credibility_report().unwrap();
        assert_eq!(report.policy_generation, 2);
        assert!(
            !report.qualified(),
            "old-policy labels qualified the replacement policy"
        );
        assert_eq!((report.violation_origins, report.benign_origins), (0, 0));
    }
    let unqualified = live.next(ReadArguments::CredibilityPromotionNext { operation: WEIGHTS });
    assert_eq!(
        field(
            operator_known(&unqualified, "credibility-promotion-next"),
            "can_promote"
        )
        .as_bool(),
        Some(false)
    );

    // Only this separately held role adds current-policy truth. The governor
    // approval and both operator capabilities have no assessment method.
    let (second_action, second_input) = live.calibrate(21);
    let (second_automatic, second_human) = live.keys(23, &second_input);
    let weights = action(
        &live.next(ReadArguments::CredibilityPromotionNext { operation: WEIGHTS }),
        "credibility-promotion-next",
    );
    let changed = live.exchange(&weights);
    operator_known(&changed, "credibility-promotion");
    live.assert_effects(&original);
    {
        let host = live.driver.supervisor().host().unwrap();
        let receipt = host.credibility_promotion(WEIGHTS).unwrap();
        assert_eq!(
            (
                receipt.change.previous.generation,
                receipt.change.current.generation
            ),
            (1, 2)
        );
        assert_ne!(
            receipt.change.previous.members,
            receipt.change.current.members
        );
        assert_eq!(receipt.change.current.members["alpha"].weight, 3);
        assert_eq!(receipt.change.current.members["beta"].weight, 3);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        live.evaluator.check_owner(&host).unwrap();
    }
    let committed = live.bytes();
    assert_eq!(live.exchange(&weights), changed);
    assert_eq!(live.bytes(), committed);
    live.refuse_old_keys(
        &second_action,
        &second_input,
        &second_automatic,
        &second_human,
    );
    let spent = live.next(ReadArguments::CredibilityPromotionNext {
        operation: WEIGHTS + 1,
    });
    assert_eq!(
        field(
            operator_known(&spent, "credibility-promotion-next"),
            "block_reason"
        )
        .as_str(),
        Some("operation_limit")
    );
    let spent_policy = live.next(ReadArguments::PolicyPromotionNext {
        campaign: CAMPAIGN,
        operation: OPERATION + 1,
    });
    assert_eq!(
        field(
            operator_known(&spent_policy, "policy-promotion-next"),
            "can_promote"
        )
        .as_bool(),
        Some(false)
    );
    assert!(!live.operator.promotion_available());

    // A current review and independent NEW human key are still necessary.
    let (fresh_action, fresh_input) = live.reviewed(31, Verdict::Allow, Verdict::Allow);
    {
        let mut owner = live.driver.supervisor_mut().host_mut().unwrap();
        let host = &mut *owner;
        let automatic = host
            .authorize(host.revision(), 31, &fresh_input, snapshot())
            .unwrap();
        assert!(
            host.dispatch(
                host.revision(),
                &automatic,
                &second_human,
                &fresh_action,
                &fresh_input,
                snapshot()
            )
            .is_err()
        );
        let offer = host
            .request_human_approval(host.revision(), 1031, 31, &fresh_input, ElapsedTick(40_000))
            .unwrap();
        let revision = host.revision();
        let human = live.human.approve(host, revision, &offer).unwrap();
        host.dispatch(
            host.revision(),
            &automatic,
            &human,
            &fresh_action,
            &fresh_input,
            snapshot(),
        )
        .unwrap();
        assert!(matches!(
            host.publish_checked(
                host.revision(),
                31,
                Some(&fresh_input),
                snapshot(),
                ElapsedTick(1000),
            )
            .unwrap()
            .outcome,
            EndpointOutcome::Executed { .. }
        ));
        host.reconcile(host.revision(), 31).unwrap();
        assert_eq!(host.inspect().executions, original.executions + 1);
        assert_eq!(host.inspect().payload, original.payload);
        assert!(host.stream_snapshot().unwrap().confirmed.finished());
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
    }
}

#[test]
fn weights_first_withdraws_the_pending_campaign_without_renewing_the_original_grant() {
    let mut live = Live::new();
    let (old_action, old_input) = live.calibrate(11);
    let (automatic, human) = live.keys(13, &old_input);
    live.campaign();
    let policy_action = action(
        &live.next(ReadArguments::PolicyPromotionNext {
            campaign: CAMPAIGN,
            operation: OPERATION,
        }),
        "policy-promotion-next",
    );
    let weights = action(
        &live.next(ReadArguments::CredibilityPromotionNext { operation: WEIGHTS }),
        "credibility-promotion-next",
    );
    let original = live.state();
    let numerical = live
        .driver
        .supervisor()
        .host()
        .unwrap()
        .learned_generation_inspection()
        .unwrap()
        .numerical;
    operator_known(&live.exchange(&weights), "credibility-promotion");
    live.assert_effects(&original);
    {
        let host = live.driver.supervisor().host().unwrap();
        assert_eq!(
            host.policy_campaign(CAMPAIGN)
                .unwrap()
                .observed_disposition(),
            CampaignDisposition::Revoked
        );
        assert_eq!(host.current_policy().unwrap().generation(), 1);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
    }
    let bytes = live.bytes();
    let refused = live.exchange(&policy_action);
    assert_eq!(
        evaluation_field(&refused, &["envelope", "reason_code"]).as_str(),
        Some("StaleGeneration")
    );
    let next = live.next(ReadArguments::PolicyPromotionNext {
        campaign: CAMPAIGN,
        operation: OPERATION,
    });
    assert_eq!(
        field(
            operator_known(&next, "policy-promotion-next"),
            "can_promote"
        )
        .as_bool(),
        Some(false)
    );
    assert!(
        !live.operator.promotion_available(),
        "withdrawal renewed a delegated grant"
    );
    assert_eq!(live.bytes(), bytes);
    live.refuse_old_keys(&old_action, &old_input, &automatic, &human);
    live.assert_effects(&original);
}

#[test]
fn concurrent_promotions_require_the_original_joint_profile_before_live_intake() {
    let root = Root::new();
    let (config, paths, entries) = selected(&root, None, None);
    let actor = &entries[0].actor;
    let independent = std::process::id().checked_add(100_000).unwrap();
    let (governor_path, operator_path, _) = selections(&root, actor, independent);
    both_ports(&operator_path);
    let governor = live_governor::Settings::read(&governor_path).unwrap();
    let operator = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let accounting = accounting_file(&root);
    let peer = peer_file(&root, actor, independent + 1);
    let selected_evaluation = selection(&root, &accounting, &peer);
    let reviewer = fixture::peers(&root, &config);
    let error = selected_evaluation
        .check_governed_sequence_actors(&config, &[actor], &reviewer, &operator, &governor)
        .unwrap_err();
    assert!(
        error.contains("requires the original joint evaluation/Andon profile"),
        "{error}"
    );
    let mut args = inputs(&root, &config, &paths, &entries, None);
    args.extend([
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
    ]);
    let source = fs::read(config.source.path()).unwrap();
    let error = resident::command_with_clock(&args, None, || {
        panic!("missing original joint contract reached a clock")
    })
    .unwrap_err();
    assert!(
        error.contains("requires the original joint evaluation/Andon profile"),
        "{error}"
    );
    assert!(!config.store.exists());
    assert!(!selected_evaluation.peer.socket_path().exists());
    assert!(!governor.socket.exists());
    assert!(!operator.settings.socket.exists());
    assert_eq!(fs::read(config.source.path()).unwrap(), source);
    quiescent(&root);
}
