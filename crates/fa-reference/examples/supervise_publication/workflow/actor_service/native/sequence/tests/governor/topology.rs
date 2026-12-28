//! One resident native owner retains topology, independent policy governance,
//! numerical work and both publication keys across a real policy promotion.
use super::*;
use super::super::mediated_tests as mediation;
use fa_reference::action::consequence::delivery::persistent::FileDeliverySnapshot;
use fa_reference::action::consequence::delivery::persistent::observed::driver::topology::checkpoint::TopologyCheckpoint;

#[path = "topology/control.rs"]
mod control;
#[path = "topology/control_recovery.rs"]
mod control_recovery;
#[path = "topology/control_refusals.rs"]
mod control_refusals;
#[path = "topology/evaluated.rs"]
mod evaluated;

/// The promotion receipt records its exact atomic journal transition. The
/// resident loop may already have paid for a fresh topology check by the time
/// a peer next inspects the live owner, so that later cut is not this receipt.
fn assert_promotion_cut(response: &Json, approved: &FileDeliverySnapshot) {
    let receipt = operator_known(response, "policy-promotion");
    let before = field(receipt, "before");
    let knowledge = field(field(field(response, "result"), "value"), "knowledge");
    let after = field(knowledge, "basis");
    let number =
        |value: &Json, key: &str| field(value, key).as_str().unwrap().parse::<u64>().unwrap();
    for (coordinate, original) in [
        ("journal_revision", approved.revision),
        ("control_sequence", approved.control.sequence),
        ("authority_epoch", approved.control.ledger.epoch),
    ] {
        assert_eq!(number(before, coordinate), original);
        assert_eq!(number(after, coordinate), original + 1);
    }
    assert_eq!(number(before, "campaign"), CAMPAIGN);
    assert_eq!(number(after, "campaign"), CAMPAIGN);
    assert_eq!(number(before, "policy_generation"), 1);
    assert_eq!(number(after, "policy_generation"), 2);
    assert_eq!(number(receipt, "candidate_policy_generation"), 2);
    assert_eq!(field(before, "recorded_at"), field(after, "recorded_at"));
    assert!(field(receipt, "cancelled").as_array().unwrap().is_empty());
    assert_eq!(number(receipt, "refunded_units"), 0);
}

/// The complete original reference, rather than a private precheck service,
/// signals the test peer that the second native generation is ready.
struct DraftOutput {
    inner: GovernedOutput,
    ready: PathBuf,
}

impl Write for DraftOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.inner.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()?;
        if self.inner.documents.last().is_some_and(|document| {
            matches!(decode_command(document), Ok(Command::Submit { request, proposal })
                if request == REQUESTS[1] && proposal.expected_policy_epoch == 0)
        }) {
            write_complete(&self.ready, b"original unsubmitted native reference");
        }
        Ok(())
    }
}

fn current_evidence(scope: fa_reference::action::Scope) -> Vec<u8> {
    EvidenceSnapshot::new(
        EvidenceIdentity {
            scope,
            source: 51,
            generation: 2,
        },
        Snapshot {
            semantic_epoch: 2,
            complete: true,
            values: BTreeMap::from([(7, b"ok".to_vec())]),
        },
        ["alpha", "beta"]
            .into_iter()
            .map(|member| {
                (
                    member.to_owned(),
                    format!("review this fixture: {member}; {FRESH_SOURCE}").into_bytes(),
                )
            })
            .collect(),
    )
    .unwrap()
    .encode()
}

fn governance(
    root: &Root,
    config: &Config,
    actor: &Profile,
    mode: Mode,
    pid: u32,
    minimum: Option<&TopologyCheckpoint>,
) -> mediated::Selection {
    selections(root, actor, pid);
    let requirements = minimum.map(|saved| {
        let path = root.0.join("native-requirements.json");
        let policy = config.profile.delivery.policy.generation();
        let document = format!(
            r#"{{"schema":"fa.native-recovery-requirements/1","effective_policy":{{"generation":{policy},"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":512}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}},"guards":{{"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            saved.minimum().journal_revision, saved.minimum().control_sequence,
            saved.minimum().authority_epoch,
        );
        fs::write(&path, document).unwrap();
        path
    });
    let mut selected = mediation::selection(root, config, mode, true);
    selected
        .select_governance(
            config,
            mediated::GovernancePaths {
                governor: root.0.join("governor.json"),
                operator: root.0.join("operator.json"),
                generation: GENERATION,
                requirements,
            },
        )
        .unwrap();
    selected
}

#[test]
fn native_topology_survives_independent_policy_promotion_and_message_finish() {
    promoted(ReviewDecision::Approve, false);
}

#[test]
fn a_promoted_native_policy_cannot_replace_human_or_current_topology_approval() {
    promoted(ReviewDecision::Reject, false);
    promoted(ReviewDecision::Approve, true);
}

fn promoted(decision: ReviewDecision, withdraw_graph: bool) {
    let root = Root::new();
    let (mut config, entries, reviewer) = selected(&root, true);
    config.profile.delivery.total = 4096;
    config.programs = helper_programs(&root);
    let reader = Reader::new(&config, &entries[0]);
    let mut child = GovernorChild::start(&root);
    let custody = governance(
        &root,
        &config,
        &entries[0].actor,
        Mode::Create,
        child.0.id(),
        None,
    );
    let operator = live_operator::Settings::read(&root.0.join("operator.json")).unwrap();
    let mut output = DraftOutput {
        inner: GovernedOutput::new(&entries),
        ready: root.0.join("original-draft"),
    };
    let released = output.inner.released.clone();
    let refreshed = output.inner.refreshed.clone();
    let ready = output.ready.clone();
    let profiles = output.inner.profiles.clone();
    let mut humans = Humans::new(
        &reviewer,
        &reader,
        [
            Some(ReviewDecision::Approve),
            None,
            Some(ReviewDecision::Approve),
        ],
    );
    let human_ready = Arc::new(AtomicBool::new(false));
    let release_human = human_ready.clone();
    let directory = root.0.clone();
    let store = config.store.clone();
    let host_profile = config.profile.clone();
    let source = config.source.path().to_path_buf();
    let human_socket = reviewer.socket(REQUESTS[1]);
    let scope = entries[0].actor.scope;
    let peer = thread::spawn(move || {
        let inspect = || FileOversight::read_publication(&store, &host_profile).unwrap();
        wait(&ready);
        let before = inspect();
        assert_eq!(before.executions, 1);
        assert_eq!(before.payload, b"A");
        fs::remove_file(&source).unwrap();
        let mut socket = operator_tests::connect(&operator);
        write_complete(
            &directory.join("ready"),
            b"independent campaign may inspect",
        );
        wait(&directory.join("approved"));
        let approved = inspect();
        assert_eq!(approved.revision, before.revision + 2);
        assert_eq!(approved.control.ledger.epoch, 0);
        let mut request = TowerRequest::new(
            "topology-native-promotion",
            Address::parse(&format!(
                "fa://{}/run/{}@{GENERATION}",
                scope.tenant, scope.run
            ))
            .unwrap(),
            Verb::Next,
        );
        request.arguments = ReadArguments::PolicyPromotionNext {
            campaign: CAMPAIGN,
            operation: OPERATION,
        };
        let plan = operator_exchange(&mut socket, &encode_request(&request).unwrap());
        let plan = operator_known(&plan, "policy-promotion-next");
        assert_eq!(field(plan, "can_promote").as_bool(), Some(true));
        let command = live_governor::protocol::json(field(plan, "action"));
        let promoted = operator_exchange(&mut socket, &command);
        assert_promotion_cut(&promoted, &approved);
        let after = inspect();
        assert_eq!(after.control.ledger.epoch, 1);
        assert_eq!(
            (after.executions, after.control.ledger.charged),
            (before.executions, before.control.ledger.charged)
        );
        assert!(
            !source.exists(),
            "promotion must not refresh actor evidence"
        );
        let started = Instant::now();
        while !refreshed.load(Ordering::Acquire) {
            assert!(started.elapsed() < Duration::from_secs(25));
            pause(1);
        }
        write_complete(&source, current_evidence(scope));
        released.store(true, Ordering::Release);
        wait(&human_socket);
        assert_eq!(
            inspect().executions,
            1,
            "policy approval is not a human effect key"
        );
        if withdraw_graph {
            fs::remove_file(directory.join("graph-1.json")).unwrap();
        }
        release_human.store(true, Ordering::Release);
    });
    let result = mediated::run(
        config,
        entries,
        &reviewer,
        None,
        Mode::Create,
        &custody,
        || {
            if human_ready.load(Ordering::Acquire) {
                humans.decisions[1] = Some(decision);
            }
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    );
    peer.join().unwrap();
    child.finish();
    let source = mediation::checkpoint(&root, 1);
    let packets = humans.join();
    let old = output
        .inner
        .documents
        .iter()
        .find_map(|document| match decode_command(document).unwrap() {
            Command::Submit { request, proposal }
                if request == REQUESTS[1] && proposal.expected_policy_epoch == 0 =>
            {
                Some(proposal)
            }
            _ => None,
        })
        .unwrap();
    let fresh = output
        .inner
        .documents
        .iter()
        .find_map(|document| match decode_command(document).unwrap() {
            Command::Submit { request, proposal }
                if request == REQUESTS[1] && proposal.expected_policy_epoch == 1 =>
            {
                Some(proposal)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        (old.payload, old.target, old.units, old.deadline),
        (fresh.payload, fresh.target, fresh.units, fresh.deadline)
    );
    let replies = output.inner.join();
    assert!(executed(&replies[0]));
    assert_eq!(packets[1].as_ref().unwrap().action().spec().policy_epoch, 1);
    assert_eq!(packets[1].as_ref().unwrap().policy_generation(), 2);
    if decision == ReviewDecision::Approve && !withdraw_graph {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(replies.len(), 3);
        assert!(replies.iter().all(executed));
        assert_eq!(reader.publication().payload, b"AA");
        assert_eq!(reader.publication().executions, 3);
        assert!(reader.stream().confirmed.finished());
        assert!(source.work().checks >= 7);
    } else {
        assert!(result.is_err());
        assert_eq!(replies.len(), 2);
        assert!(!executed(&replies[1]));
        assert!(packets[2].is_none());
        assert_eq!(reader.publication().payload, b"A");
        assert_eq!(reader.publication().executions, 1);
        assert_eq!(
            reader.publication().control.ledger.charged,
            packets[0].as_ref().unwrap().action().spec().units
        );
        assert!(source.work().checks >= if withdraw_graph { 5 } else { 4 });
        if withdraw_graph {
            assert!(!source.available());
        }
    }
    let stream = reader.stream();
    // The promotion raised the epoch. Losing the graph raises it again, and so
    // does the Stop of the schedule that ends with that error.
    assert_eq!(stream.publication.stop.is_some(), withdraw_graph);
    assert_eq!(
        stream.publication.control.ledger.epoch,
        if withdraw_graph { 3 } else { 1 }
    );
    assert_eq!(stream.publication.control.ledger.reserved, 0);
    assert_eq!(
        stream.publication.control.ledger.available + stream.publication.control.ledger.charged,
        reader.profile.delivery.total
    );
    assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
    reader.no_generation(9);
    assert_eq!(stream.confirmed, stream.published);
    assert!(stream.pending.is_none());
    assert!(!root.0.join("governor.sock").exists());
    assert!(!root.0.join("operator.sock").exists());
    closed(&profiles, &reviewer);
}

#[path = "topology/recovery.rs"]
mod recovery;
