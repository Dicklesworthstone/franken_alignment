//! Compose the original native stream model with the original socket driver rig.
//! Every publication uses the actual commit/reveal and separate human key path.
use super::*;

pub(super) fn profile() -> FileOversightProfile {
    let mut profile = socket_fixture::profile();
    profile.delivery.initial_payload.clear();
    profile.delivery.total = 4096;
    profile.delivery.policy = Policy::new(1, vec![Predicate::PayloadAtMost(4096)]).unwrap();
    profile
}

pub(super) fn stream() -> StreamProfile {
    StreamProfile::new(9, 1, 4, 64, 256).unwrap()
}

pub(super) fn budget() -> DecoderBudget {
    DecoderBudget {
        scalar_products: MAX_DECODER_PRODUCTS,
    }
}

pub(super) fn owner() -> Rig {
    owner_with_config(model::stopped())
}

pub(super) fn owner_with_config(config: FileDecoderConfig) -> Rig {
    let root = socket_fixture::Directory::new();
    let (mut host, reviewer) = FileOversight::create_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        config,
        model::tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let (port, driver) = host.into_supervised_driver();
    Rig {
        root,
        port,
        driver,
        reviewer,
        clients: socket_fixture::Clients::new(),
        inputs: None,
    }
}

pub(super) fn journal(rig: &Rig) -> Vec<u8> {
    std::fs::read(rig.root.store().join("delivery.bin")).unwrap()
}

pub(super) fn generate(rig: &mut Rig, generation: u64) {
    let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
    let command = model::command(&host, generation, model::request(b"ab", 2));
    let revision = host.revision();
    host.generate_decoder_text(revision, command).unwrap();
    assert_eq!(
        host.decoder_text_progress(generation)
            .unwrap()
            .bytes()
            .unwrap(),
        b"A"
    );
}

pub(super) fn complete(rig: &mut Rig, generation: u64) {
    let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
    for generation_revision in 0..4 {
        let revision = host.revision();
        host.advance_decoder_text(revision, generation, generation_revision)
            .unwrap();
    }
    assert_eq!(
        host.decoder_text_progress(generation)
            .unwrap()
            .bytes()
            .unwrap(),
        b"A"
    );
}

pub(super) fn submit(rig: &mut Rig, request: u64, generation: u64) -> u64 {
    let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
    let source = FileTextMessageRequest {
        request,
        generation,
        generation_revision: host
            .decoder_generation_progress(generation)
            .unwrap()
            .generation_revision(),
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(100),
    };
    let revision = host.revision();
    let status = host
        .submit_decoder_text_message(revision, source, snapshot())
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, .. } = status.disposition else {
        panic!("computed native Message was not admitted");
    };
    attempt
}

pub(super) fn step(
    rig: &mut Rig,
    human: Option<&FileHumanPermit>,
) -> Result<FileDriverEvent, JournalError> {
    let inputs = rig.inputs.clone();
    let now = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .inspect()
        .control
        .ledger
        .elapsed
        .unwrap();
    rig.driver.step_with_evidence(
        || now,
        |_, _| {
            Ok(DriverEvidence {
                snapshot: snapshot(),
                inputs: inputs.clone(),
            })
        },
        human,
    )
}

pub(super) fn publish(rig: &mut Rig, human: &FileHumanPermit) {
    assert!(matches!(
        step(rig, Some(human)).unwrap(),
        FileDriverEvent::Dispatched { .. }
    ));
    assert!(
        matches!(step(rig, None).unwrap(), FileDriverEvent::PublicationChecked {
        publication, ..
    } if matches!(publication.outcome, EndpointOutcome::Executed { .. }))
    );
    assert!(matches!(
        step(rig, None).unwrap(),
        FileDriverEvent::Reconciled {
            outcome: Reconciliation::Resolved(EndpointOutcome::Executed { .. }),
            ..
        }
    ));
    assert_eq!(rig.driver.phase(), FileDriverPhase::Idle);
}

pub(super) fn first() -> (Rig, FileHumanPermit) {
    let mut rig = owner();
    generate(&mut rig, 7);
    submit(&mut rig, 91, 7);
    rig.reviewed(91);
    let human = rig.human(1001, 30);
    publish(&mut rig, &human);
    (rig, human)
}

pub(super) fn capture(rig: &mut Rig, id: u64, after_request: u64) -> FileDecoderStreamCheckpoint {
    let (actor_revision, epoch) = {
        let host = rig.driver.supervisor().host().unwrap();
        (
            host.decoder_inspection().unwrap().numerical.actor_revision,
            host.inspect().control.ledger.epoch,
        )
    };
    rig.driver
        .capture_decoder_stream_checkpoint(id, actor_revision, epoch, after_request)
        .unwrap()
}

fn retained_targets(host: &FileOversight) -> Vec<ResolvedTarget> {
    let current = host.inspect().target;
    (0..3)
        .map(|offset| ResolvedTarget {
            expected_version: current.expected_version + offset,
            ..current
        })
        .collect()
}

pub(super) fn frontier(rig: &mut Rig) -> u64 {
    let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
    let control = host.inspect().control;
    let request = FileAuthorityNarrowRequest::new(
        800,
        control.sequence,
        control.ledger.epoch,
        retained_targets(&host),
    )
    .unwrap();
    let revision = host.revision();
    host.narrow_authority(revision, request).unwrap();
    host.inspect().control.sequence
}

pub(super) fn instruction(driver: &FileSupervisedDriver, operation: u64) -> FileResetRequest {
    let host = driver.supervisor().host().unwrap();
    let control = host.inspect().control;
    FileResetRequest {
        operation,
        expected_control_sequence: control.sequence,
        expected_actor_revision: driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .numerical
            .actor_revision,
        expected_authority_epoch: control.ledger.epoch,
        binding: ReviewBinding {
            round: operation + 5000,
            evidence_root: [17; 32],
            reducer_generation: 1,
        },
        retained_targets: retained_targets(&host),
    }
}

pub(super) fn stopped(rig: &mut Rig, request: u64) {
    assert!(matches!(rig.driver.step_with_evidence(
        || panic!("cancelled native review acquired time"),
        |_, _| panic!("cancelled native review acquired evidence"), None,
    ).unwrap(), FileDriverEvent::Stopped {
        request: actual, stage: ActionState::Cancelled,
    } if actual == request));
    assert_eq!(rig.driver.phase(), FileDriverPhase::Idle);
}
