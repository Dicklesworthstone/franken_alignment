use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::{
    FileSituationAttempt, FileSituationBasis, FileSituationForecast, FileSituationOrigin,
    FileSituationPage, FileSituationSummary,
};
use fa_reference::action::{MAX_ATTEMPTS, Purpose, ResolvedTarget, Scope};

#[test]
fn every_replay_checkpoint_can_expire_without_publishing_partial_knowledge() {
    let mut fixture = Fixture::new();
    fixture.clock();
    fixture.propose(1, true);
    fixture.propose(2, false);
    let files = fixture.files();
    for stop in 1..=fixture.host.revision() as usize + 2 {
        let replay = FileOversight::begin_read_situation(
            &fixture.config.store,
            &fixture.config.profile,
            None,
        )
        .unwrap();
        let mut checks = 0;
        let error = finish_replay(replay, &mut || {
            checks += 1;
            check_elapsed(
                if checks == stop {
                    Duration::from_secs(1)
                } else {
                    Duration::ZERO
                },
                Duration::from_secs(1),
            )
        })
        .unwrap_err();
        assert!(error.contains("elapsed allowance"));
        assert_eq!(checks, stop);
        assert_eq!(fixture.files(), files);
    }
    let replay =
        FileOversight::begin_read_situation(&fixture.config.store, &fixture.config.profile, None)
            .unwrap();
    assert!(finish_replay(replay, &mut || Ok(())).is_ok());
}

struct Partial {
    bytes: Vec<u8>,
    writes: usize,
}
impl Write for Partial {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.writes > 1 {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "fixture"));
        }
        let count = 3.min(bytes.len());
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        panic!("partial failed write cannot flush")
    }
}
#[test]
fn partial_stdout_failure_never_reopens_recovers_or_retries() {
    let mut fixture = Fixture::new();
    fixture.clock();
    fixture.propose(1, true);
    let files = fixture.files();
    let state = fixture.host.inspect();
    let mut out = Partial {
        bytes: vec![],
        writes: 0,
    };
    assert!(
        command(&fixture.args(1), &mut out)
            .unwrap_err()
            .contains("output failed")
    );
    assert_eq!(out.writes, 2);
    assert_eq!(out.bytes.len(), 3);
    assert_eq!(fixture.files(), files);
    assert_eq!(fixture.host.inspect(), state);
}

#[test]
fn cumulative_output_bounds_and_post_write_deadlines_preserve_partial_enumeration() {
    let mut fixture = Fixture::new();
    fixture.clock();
    fixture.propose(1, true);
    fixture.propose(2, true);
    let report = fixture.host.situation().unwrap();
    let files = fixture.files();
    let mut full = Vec::new();
    emit(&report, 64, &mut full, MAX_OUTPUT_BYTES, &mut || Ok(())).unwrap();
    let mut exact = Vec::new();
    emit(&report, 64, &mut exact, full.len(), &mut || Ok(())).unwrap();
    assert_eq!(exact, full);
    let mut out = Vec::new();
    assert!(emit(&report, 64, &mut out, full.len() - 1, &mut || Ok(())).is_err());
    assert!(out.is_empty());
    let Knowledge::Known {
        value: first,
        basis,
    } = report.page(None, 1).unwrap()
    else {
        panic!("known")
    };
    let first = render::page(&first, basis).unwrap();
    assert!(emit(&report, 1, &mut out, first.len(), &mut || Ok(())).is_err());
    assert_eq!(out, first);
    assert!(!complete(&lines(&out)[0]));
    let mut late = Vec::new();
    let mut checks = 0;
    assert!(
        emit(&report, 64, &mut late, MAX_OUTPUT_BYTES, &mut || {
            checks += 1;
            check_elapsed(
                if checks == 3 {
                    Duration::from_secs(1)
                } else {
                    Duration::ZERO
                },
                Duration::from_secs(1),
            )
        })
        .is_err()
    );
    assert_eq!(late, full);
    assert_eq!(checks, 3);
    assert_eq!(fixture.files(), files);
}

struct AdvanceOwner<'a> {
    host: &'a mut FileOversight,
    action: Option<ActionSpec>,
    bytes: Vec<u8>,
}
impl Write for AdvanceOwner<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if let Some(action) = self.action.take() {
            self.host
                .propose(self.host.revision(), 3, action, snapshot(true))
                .unwrap();
        }
        Ok(())
    }
}
#[test]
fn pages_do_not_reopen_a_new_journal_when_the_real_writer_advances_during_output() {
    let mut fixture = Fixture::new();
    fixture.clock();
    fixture.propose(1, true);
    fixture.propose(2, true);
    let action = fixture.proposal();
    let revision = fixture.host.revision();
    let args = fixture.args(1);
    let mut out = AdvanceOwner {
        host: &mut fixture.host,
        action: Some(action),
        bytes: vec![],
    };
    command(&args, &mut out).unwrap();
    let pages = lines(&out.bytes);
    drop(out);
    assert_eq!(pages.len(), 2);
    for page in &pages {
        assert_eq!(text(summary(page), "attempts"), "2");
        assert_eq!(
            text(knowledge(page).get("basis").unwrap(), "journal_revision"),
            revision.to_string()
        );
    }
    assert_eq!(fixture.host.revision(), revision + 1);
    assert_eq!(fixture.host.inspect().control.ledger.stages.len(), 3);
    assert!(complete(pages.last().unwrap()));
}

#[test]
fn closed_stage_rendering_and_full_width_bounds_do_not_truncate_metadata() {
    // Synthetic serialization vectors, NOT accepted native control histories.
    let stages = [
        ActionState::Proposed,
        ActionState::Prepared,
        ActionState::Reviewing,
        ActionState::Authorized,
        ActionState::Dispatching,
        ActionState::Confirmed,
        ActionState::Denied,
        ActionState::Cancelled,
        ActionState::Unknown,
        ActionState::ConfirmedNotExecuted,
        ActionState::IrrecoverablyUnknown,
    ];
    let names = [
        "proposed",
        "prepared",
        "reviewing",
        "authorized",
        "dispatching",
        "confirmed",
        "denied",
        "cancelled",
        "unknown",
        "confirmed_not_executed",
        "irrecoverably_unknown",
    ];
    let basis = FileSituationBasis {
        scope: Scope {
            tenant: u64::MAX,
            principal: u64::MAX,
            run: u64::MAX,
            branch: u64::MAX,
            authority: u64::MAX,
            purpose: Purpose::Effect,
        },
        journal_revision: u64::MAX,
        control_sequence: u64::MAX,
        recorded_at: Some(ElapsedTick(u64::MAX)),
        origin: FileSituationOrigin::CanonicalImage,
        anchored_through: Some(u64::MAX),
    };
    let row = FileSituationAttempt {
        address: fa_reference::address::Address::new(
            u64::MAX,
            fa_reference::address::AddressKind::Attempt,
            u64::MAX,
            None,
        )
        .unwrap(),
        attempt: u64::MAX,
        external_request: None,
        stage: ActionState::IrrecoverablyUnknown,
        target: ResolvedTarget {
            adapter: u64::MAX,
            object: u64::MAX,
            contract_version: u64::MAX,
            expected_version: u64::MAX,
            generation: u64::MAX,
        },
        units: u64::MAX,
        payload_bytes: usize::MAX,
        proposal_policy_epoch: u64::MAX,
        deadline: ElapsedTick(u64::MAX),
    };
    let mut page = FileSituationPage {
        summary: FileSituationSummary {
            total_units: u64::MAX,
            available_units: u64::MAX,
            reserved_units: 0,
            charged_units: 0,
            policy_epoch: u64::MAX,
            dispatcher_epoch: u64::MAX,
            suspended: true,
            stop_recorded: true,
            executions: u64::MAX,
            attempts: usize::MAX,
            retained_requests: usize::MAX,
            pending_attempts: usize::MAX,
            unresolved_attempts: usize::MAX,
            irrecoverably_unknown_attempts: usize::MAX,
            terminal_attempts: usize::MAX,
        },
        forecast: None,
        attempts: vec![row; MAX_SITUATION_PAGE_ATTEMPTS],
        offset: usize::MAX,
        next: None,
    };
    let bytes = render::page(&page, basis).unwrap();
    assert!(bytes.len() <= render::MAX_PAGE_BYTES);
    let decoded = lines(&bytes);
    assert_eq!(rows(&decoded[0]).len(), MAX_SITUATION_PAGE_ATTEMPTS);
    assert_eq!(
        text(&rows(&decoded[0])[0], "deadline"),
        u64::MAX.to_string()
    );
    page.attempts.push(row);
    assert!(render::page(&page, basis).is_err());
    page.attempts = vec![row];
    assert!(render::page(&page, basis).unwrap().len() * MAX_ATTEMPTS < MAX_OUTPUT_BYTES);
    for (stage, name) in stages.into_iter().zip(names) {
        page.attempts[0].stage = stage;
        assert_eq!(
            text(
                &rows(&lines(&render::page(&page, basis).unwrap())[0])[0],
                "stage"
            ),
            name
        );
    }
    // The /1 representation remains closed and unchanged. A separately versioned
    // forecast page carries both full native integers, including high-order limbs.
    let ordinary = lines(&render::page(&page, basis).unwrap());
    assert_eq!(text(&ordinary[0], "schema"), "fa.publication-situation/1");
    assert!(value(&ordinary[0]).get("forecast").is_none());
    page.forecast = Some(maximum_width_forecast());
    page.attempts = vec![row; MAX_SITUATION_PAGE_ATTEMPTS];
    let bytes = render::page(&page, basis).unwrap();
    assert!(bytes.len() <= render::MAX_PAGE_BYTES);
    let decoded = lines(&bytes);
    assert_eq!(text(&decoded[0], "schema"), "fa.publication-situation/3");
    let forecast = value(&decoded[0]).get("forecast").unwrap();
    assert_eq!(text(forecast, "journal_revision"), u64::MAX.to_string());
    let evidence = forecast.get("evidence").unwrap();
    assert_eq!(text(evidence, "samples"), "512");
    assert_eq!(text(evidence, "calibration"), "not_established");
    let ratio = evidence.get("likelihood_ratio").unwrap();
    for (name, expected) in [
        (
            "numerator",
            page.forecast
                .as_ref()
                .unwrap()
                .consistency
                .evidence
                .numerator_words(),
        ),
        (
            "denominator",
            page.forecast
                .as_ref()
                .unwrap()
                .consistency
                .evidence
                .denominator_words(),
        ),
    ] {
        let actual = ratio.get(name).unwrap().as_array().unwrap();
        assert_eq!(
            actual.len(),
            fa_reference::action::consequence::activation::consistency::LIKELIHOOD_WORDS
        );
        for (word, expected) in actual.iter().zip(expected) {
            assert_eq!(word.as_str().unwrap(), expected.to_string());
        }
        assert_ne!(actual[127].as_str().unwrap(), "0");
    }
    page.attempts.push(row);
    assert!(render::page(&page, basis).is_err());
    page.attempts = vec![row];
    // Replicated lifetime evidence can exhaust the unchanged invocation budget.
    // The consumer keeps the existing fail-before-next-page contract rather than
    // trimming integers or pretending a partial attempt enumeration is complete.
    assert!(render::page(&page, basis).unwrap().len() * MAX_ATTEMPTS > MAX_OUTPUT_BYTES);
}

fn maximum_width_forecast() -> FileSituationForecast {
    use fa_reference::action::consequence::activation::consistency::{
        BinaryForecast, ErrorBudget, LikelihoodEvidence, MAX_SAMPLES,
    };
    use fa_reference::action::consequence::delivery::persistent::observed::consistency::FileConsistencySnapshot;
    use fa_reference::action::consequence::delivery::{
        StopRequest,
        stream::{MAX_MESSAGE_BYTES, MAX_STREAM_BYTES, MAX_STREAM_MESSAGES, StreamProfile},
    };
    use fa_reference::action::consequence::oversight::consistency::{
        ConsistencyEventDomain, ConsistencyStopCause, ConsistencyStopIncident,
        ConsistencyStopPolicy,
    };
    let mut evidence = LikelihoodEvidence::new(ErrorBudget::new(u64::MAX - 1, u64::MAX).unwrap());
    for _ in 0..MAX_SAMPLES {
        evidence
            .observe(BinaryForecast::new(65_534, 65_535).unwrap(), true)
            .unwrap();
    }
    let event_domain = ConsistencyEventDomain::StreamMessagePrefix(
        StreamProfile::new(
            u64::MAX,
            u64::MAX,
            MAX_STREAM_MESSAGES,
            MAX_MESSAGE_BYTES,
            MAX_STREAM_BYTES,
        )
        .unwrap(),
    );
    let policy = ConsistencyStopPolicy::new(u64::MAX, u64::MAX, u64::MAX).unwrap();
    let mut fixture = Fixture::new();
    let control = fixture.host.inspect().control;
    let receipt = fixture
        .host
        .request_stop(
            fixture.host.revision(),
            StopRequest {
                operation: u64::MAX,
                expected_control_sequence: control.sequence,
                expected_authority_epoch: control.ledger.epoch,
            },
        )
        .unwrap();
    FileSituationForecast {
        consistency: FileConsistencySnapshot {
            journal_revision: u64::MAX,
            evidence,
            pending_attempt: Some(u64::MAX),
            coverage_lost: true,
        },
        event_domain,
        prediction_jobs: usize::MAX,
        max_predictions: usize::MAX,
        pending_request: Some(u64::MAX),
        terminal_stop_policy: Some(policy),
        terminal_stop_incident: Some(ConsistencyStopIncident {
            policy,
            cause: ConsistencyStopCause::ThresholdCrossed {
                first_sample: usize::MAX,
            },
            event_domain,
            actor_revision: u64::MAX,
            observed_samples: usize::MAX,
            prediction_jobs: usize::MAX,
            pending_attempt: Some(u64::MAX),
            coverage_lost: true,
            receipt: Some(receipt),
            last_stop_error: Some(fa_reference::Error::WrongState),
        }),
    }
}
