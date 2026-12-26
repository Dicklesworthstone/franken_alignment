//! Separately authenticated inspection and explicitly selected native control.
//! A restricted operator mount keeps receipt reconciliation, undispatched-request
//! cancellation, unknown abandonment, target narrowing, held-review convening and admission stop
//! independent from actor intake.
#[path = "operator/profile.rs"]
mod profile;
#[path = "operator/stream_reset.rs"]
mod stream_reset;
#[path = "operator/topology_control.rs"]
mod topology_control;
pub(crate) use profile::Settings;

use super::{
    BoundSocket, Deadline, Duration, FileSupervisedDriver, Instant, Port, Profile, debug, io,
};
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::governance::campaigns::FilePolicyPromotionPermit;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileActorSupervisor, FileGeneratedTextActorPort, FileLearnedTextStreamActorPort,
    FileRequestHistoryDisclosure, FileStreamResetBudget, FileSupervisorAbandonmentGrant,
    FileSupervisorAndonWindowGrant, FileSupervisorCancellationGrant, FileSupervisorConveneGrant,
    FileSupervisorCostGrant, FileSupervisorCredibilityPromotionGrant,
    FileSupervisorExplanationGrant, FileSupervisorFenceGrant, FileSupervisorGovernanceLedgerGrant,
    FileSupervisorHoldDiagnosisGrant, FileSupervisorInspectionGrant,
    FileSupervisorJournalTailGrant, FileSupervisorMediationVerificationGrant,
    FileSupervisorNarrowGrant, FileSupervisorPolicyPromotionGrant, FileSupervisorPolicyReplayGrant,
    FileSupervisorRequestHistoryGrant, FileSupervisorResolutionGrant,
    FileSupervisorReviewExplanationGrant, FileSupervisorStreamResetGrant,
    FileSupervisorTopologyGrant,
};
use fa_reference::action::consequence::oversight::actor_peer::PeerRefusal;
use fa_reference::action::consequence::oversight::actor_transport::DriveBudget;
use fa_reference::action::consequence::oversight::actor_wire::{
    ChannelLimits, ChannelState, CloseReason,
};
use fa_reference::address_resolver::{Address, CallerScope, Noun, ResolverPlane};
use fa_reference::observation_algebra::AuthorityKind;
use fa_reference::tower::publication::peer::PublicationPeerSession;
use fa_reference::tower::publication::{PublicationLimits, PublicationTower};
use fa_reference::tower::{MAX_REQUEST_BYTES, TowerAccess, TowerInstallError};
use fa_reference::typestate_cx::PurposeTag;
use std::collections::BTreeSet;

/// The remaining arguments, then the operator profile and its Tower generation.
pub(super) type OperatorOption = (Vec<String>, Option<(std::path::PathBuf, u64)>);

struct Active {
    socket: BoundSocket,
    session: PublicationPeerSession,
    inspection: Option<FileSupervisorInspectionGrant>,
    journal_tail: Option<FileSupervisorJournalTailGrant>,
    governance_ledger: Option<FileSupervisorGovernanceLedgerGrant>,
    cost: Option<FileSupervisorCostGrant>,
    mediation_verification: Option<FileSupervisorMediationVerificationGrant>,
    request_history: Option<FileSupervisorRequestHistoryGrant>,
    explanation: Option<FileSupervisorExplanationGrant>,
    hold_diagnosis: Option<FileSupervisorHoldDiagnosisGrant>,
    resolution: Option<FileSupervisorResolutionGrant>,
    cancellation: Option<FileSupervisorCancellationGrant>,
    abandonment: Option<FileSupervisorAbandonmentGrant>,
    narrowing: Option<FileSupervisorNarrowGrant>,
    stream_reset: Option<FileSupervisorStreamResetGrant>,
    topology_control: Option<FileSupervisorTopologyGrant>,
    convening: Option<FileSupervisorConveneGrant>,
    fence: Option<FileSupervisorFenceGrant>,
    review_explanation: Option<FileSupervisorReviewExplanationGrant>,
    policy_replay: Option<FileSupervisorPolicyReplayGrant>,
    policy_promotion: Option<FileSupervisorPolicyPromotionGrant>,
    credibility_promotion: Option<FileSupervisorCredibilityPromotionGrant>,
    andon_window: Option<FileSupervisorAndonWindowGrant>,
    promotion_settings: Option<profile::PolicyPromotionSettings>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Retirement {
    SupervisorEnded,
    Expired,
    CandidateLimit,
    ConnectionLimit,
    ExchangeLimit,
    TransportFailure,
}

pub(super) struct Service {
    active: Option<Active>,
    started: Instant,
    wall: Duration,
    candidates: u64,
    candidate_limit: u64,
    frames: usize,
    retirement: Option<Retirement>,
    governor: Option<super::governor::Service>,
    stream_reset: Option<stream_reset::Window>,
    topology_control: Option<topology_control::Window>,
}

impl Service {
    /// Issue only the host-selected original grants. Setup reads no source or
    /// clock and performs no journal mutation; native controls are separately opted in.
    pub(super) fn start(
        settings: &Settings,
        actor: &Profile,
        port: Port,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_ordinary_operator()?;
        Self::start_with(
            settings,
            actor,
            driver,
            generation,
            deadline,
            |mount, limits| {
                if settings.fence.is_some()
                    || settings.cancellation.is_some()
                    || settings.abandonment.is_some()
                    || settings.narrowing.is_some()
                    || settings.convening.is_some()
                    || settings.policy_promotion.is_some()
                    || settings.credibility_promotion.is_some()
                    || settings.andon_window.is_some()
                    || settings.stream_reset.is_some()
                    || settings.topology_control.is_some()
                {
                    PublicationTower::new_control_operator(mount, port, limits)
                } else if settings.resolution.is_some() {
                    PublicationTower::new_reconciliation_operator(mount, port, limits)
                } else {
                    PublicationTower::new(mount, port, limits)
                }
            },
        )
    }

    /// Select the original learned observer, or an explicitly budgeted
    /// control operator. Neither facade exposes ordinary actor intake.
    pub(super) fn start_learned(
        settings: &Settings,
        actor: &Profile,
        port: FileLearnedTextStreamActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_learned_operator()?;
        Self::start_learned_with(settings, actor, port, driver, generation, deadline)
    }

    /// A new campaign-enabled learned sequence explicitly selects the governor
    /// and both independent numerical work allowances before owner creation.
    pub(super) fn start_learned_governed(
        settings: &Settings,
        actor: &Profile,
        port: FileLearnedTextStreamActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_governed_learned_operator()?;
        Self::start_learned_with(settings, actor, port, driver, generation, deadline)
    }

    fn start_learned_with(
        settings: &Settings,
        actor: &Profile,
        port: FileLearnedTextStreamActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        Self::start_with(
            settings,
            actor,
            driver,
            generation,
            deadline,
            |mount, limits| {
                if settings.fence.is_some()
                    || settings.cancellation.is_some()
                    || settings.abandonment.is_some()
                    || settings.narrowing.is_some()
                    || settings.convening.is_some()
                    || settings.policy_promotion.is_some()
                    || settings.credibility_promotion.is_some()
                    || settings.andon_window.is_some()
                    || settings.stream_reset.is_some()
                    || settings.topology_control.is_some()
                {
                    PublicationTower::new_learned_control_operator(mount, port, limits)
                } else if settings.resolution.is_some() {
                    PublicationTower::new_learned_reconciliation_operator(mount, port, limits)
                } else {
                    PublicationTower::new_learned_observer(mount, port, limits)
                }
            },
        )
    }

    /// Reserve at most the original custodian's remaining successor allowance.
    /// Reconnects and later releases observe this same spent grant; they cannot
    /// provision a new operation budget by starting another numerical review.
    pub(super) fn remaining_convene_operations(&self) -> usize {
        self.active
            .as_ref()
            .and_then(|active| active.convening.as_ref())
            .map_or(0, FileSupervisorConveneGrant::remaining_operations)
    }

    /// The original native-text owner uses the same finite operator grants.
    /// Its branded actor port cannot become arbitrary-payload Tower intake.
    pub(super) fn start_generated(
        settings: &Settings,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_generated_operator()?;
        Self::start_generated_with(settings, actor, port, driver, generation, deadline)
    }

    /// A fresh native reset is a separately selected lifecycle, never a side
    /// effect of enabling ordinary generation or an observation-only service.
    pub(super) fn start_generated_stream_reset(
        settings: &Settings,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_generated_stream_reset_operator()?;
        Self::start_generated_with(settings, actor, port, driver, generation, deadline)
    }

    pub(super) fn start_generated_governed(
        settings: &Settings,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_governed_generated_operator()?;
        Self::start_generated_with(settings, actor, port, driver, generation, deadline)
    }

    /// The independently selected original-source grant uses the same native
    /// owner and scheduler opportunity without acquiring policy governance.
    pub(super) fn start_generated_topology(
        settings: &Settings,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_generated_topology_operator()?;
        if driver.topology().is_none() {
            return Err("native topology control requires its original installed source".into());
        }
        Self::start_generated_with(settings, actor, port, driver, generation, deadline)
    }

    /// The explicit native resident Message path retains the already installed
    /// source and its one-shot control grant. This does not open the opportunity;
    /// the original scheduler still checks its quiet frontier and independent Stop.
    pub(super) fn start_generated_governed_topology(
        settings: &Settings,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        settings.check_governed_generated_topology_operator()?;
        if driver.topology().is_none() {
            return Err("native topology control requires its original installed source".into());
        }
        Self::start_generated_with(settings, actor, port, driver, generation, deadline)
    }

    fn start_generated_with(
        settings: &Settings,
        actor: &Profile,
        port: FileGeneratedTextActorPort,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
    ) -> Result<Self, String> {
        Self::start_with(
            settings,
            actor,
            driver,
            generation,
            deadline,
            |mount, limits| {
                if settings.fence.is_some()
                    || settings.cancellation.is_some()
                    || settings.abandonment.is_some()
                    || settings.narrowing.is_some()
                    || settings.convening.is_some()
                    || settings.policy_promotion.is_some()
                    || settings.credibility_promotion.is_some()
                    || settings.andon_window.is_some()
                    || settings.stream_reset.is_some()
                    || settings.topology_control.is_some()
                {
                    PublicationTower::new_generated_control_operator(mount, port, limits)
                } else if settings.resolution.is_some() {
                    PublicationTower::new_generated_reconciliation_operator(mount, port, limits)
                } else {
                    PublicationTower::new_generated_observer(mount, port, limits)
                }
            },
        )
    }

    fn start_with(
        settings: &Settings,
        actor: &Profile,
        driver: &FileSupervisedDriver,
        generation: u64,
        deadline: &Deadline,
        build: impl FnOnce(Address, PublicationLimits) -> Result<PublicationTower, TowerInstallError>,
    ) -> Result<Self, String> {
        settings.check_actor(actor)?;
        settings.check_unbound()?;
        if generation == 0 {
            return Err("operator Tower registration generation must be nonzero".into());
        }
        let started = Instant::now();
        let wall = Duration::from_millis(settings.runtime_ms.min(actor.runtime_ms))
            .min(deadline.wall.saturating_sub(deadline.started.elapsed()));
        if wall.is_zero() {
            return Err("operator listener exceeded the original service lifetime".into());
        }
        let mount = Address::new(
            settings.scope.tenant.to_string(),
            Noun::Run,
            settings.scope.run.to_string(),
            Some(generation),
        )
        .map_err(debug)?;
        let mut tower = build(
            mount,
            PublicationLimits {
                max_response_bytes: settings.response_bytes,
            },
        )
        .map_err(debug)?;
        let inspection = if settings.inspection_queries != 0 {
            let (port, custodian) = driver
                .supervisor()
                .inspection_port(settings.inspection_queries)
                .map_err(debug)?;
            tower.set_inspection(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let journal_tail = if let Some(selected) = &settings.journal_tail {
            let (port, custodian) = driver
                .supervisor()
                .journal_tail_port(selected.queries, selected.events_per_page)
                .map_err(debug)?;
            tower.set_journal_tail(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let request_history = if let Some(selected) = &settings.request_history {
            let (port, custodian) = driver
                .supervisor()
                .request_history_port(
                    selected.queries,
                    selected.max_history_events,
                    selected.max_reviews,
                    FileRequestHistoryDisclosure::RecordedRequestRelationships,
                )
                .map_err(debug)?;
            tower.set_request_history(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let cost = if let Some(selected) = &settings.cost {
            let (port, custodian) = driver
                .supervisor()
                .cost_port(selected.queries)
                .map_err(debug)?;
            tower.set_cost(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let mediation_verification = if let Some(selected) = &settings.mediation_verification {
            let (port, custodian) = driver
                .supervisor()
                .mediation_verification_port(selected.queries, selected.checker_edge_budget)
                .map_err(debug)?;
            tower
                .set_mediation_verification(Some(port))
                .map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let governance_ledger = if let Some(selected) = &settings.governance_ledger {
            let (port, custodian) = driver
                .supervisor()
                .governance_ledger_port(selected.queries)
                .map_err(debug)?;
            tower.set_governance_ledger(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let credibility_promotion = if let Some(selected) = &settings.credibility_promotion {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver
                    .supervisor()
                    .credibility_promotion_port_with_numerical_budget(
                        selected.queries,
                        selected.max_replay_events,
                        events,
                    ),
                None => driver
                    .supervisor()
                    .credibility_promotion_port(selected.queries, selected.max_replay_events),
            }
            .map_err(debug)?;
            tower.set_credibility_promotion(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let andon_window = if let Some(selected) = &settings.andon_window {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver.supervisor().andon_window_port_with_numerical_budget(
                    selected.budget,
                    selected.queries,
                    selected.max_replay_events,
                    events,
                ),
                None => driver.supervisor().andon_window_port(
                    selected.budget,
                    selected.queries,
                    selected.max_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_andon_window(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let explanation = if settings.explanation_queries != 0 {
            let (port, custodian) = match settings.explanation_numerical_replay_events {
                Some(events) => driver.supervisor().explanation_port_with_numerical_budget(
                    settings.explanation_queries,
                    settings.explanation_replay_events,
                    events,
                ),
                None => driver.supervisor().explanation_port_with_budget(
                    settings.explanation_queries,
                    settings.explanation_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_explanation(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let hold_diagnosis = if let Some(selected) = &settings.hold_diagnosis {
            let (port, custodian) = driver
                .supervisor()
                .hold_diagnosis_port(selected.queries)
                .map_err(debug)?;
            tower.set_hold_diagnosis(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let resolution = if let Some(selected) = &settings.resolution {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver.supervisor().resolution_port_with_numerical_budget(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                    events,
                ),
                None => driver.supervisor().resolution_port(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_resolution(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let cancellation = if let Some(selected) = &settings.cancellation {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver.supervisor().cancellation_port_with_numerical_budget(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                    events,
                ),
                None => driver.supervisor().cancellation_port(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_cancellation(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let abandonment = if let Some(selected) = &settings.abandonment {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver.supervisor().abandonment_port_with_numerical_budget(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                    events,
                ),
                None => driver.supervisor().abandonment_port(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_abandonment(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let narrowing = if let Some(selected) = &settings.narrowing {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver.supervisor().narrow_port_with_numerical_budget(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                    events,
                ),
                None => driver.supervisor().narrow_port(
                    selected.queries,
                    selected.operations,
                    selected.max_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_narrow(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let topology_control = if let Some(selected) = &settings.topology_control {
            let (port, custodian) = driver
                .topology_control_port(
                    selected.queries,
                    selected.operations,
                    selected.selections()?,
                )
                .map_err(debug)?;
            tower.set_topology_control(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let stream_reset = if let Some(selected) = &settings.stream_reset {
            let (port, custodian) = match selected.max_reset_budget {
                FileStreamResetBudget::Learned(budget) => {
                    driver.supervisor().learned_stream_reset_port(
                        selected.queries,
                        selected.operations,
                        selected.max_replay_events,
                        selected.numerical_replay_events,
                        budget,
                    )
                }
                FileStreamResetBudget::Native(budget) => {
                    driver.supervisor().decoder_stream_reset_port(
                        selected.queries,
                        selected.operations,
                        selected.max_replay_events,
                        selected.numerical_replay_events,
                        budget,
                    )
                }
            }
            .map_err(debug)?;
            tower.set_stream_reset(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let fence = if let Some(selected) = &settings.fence {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver
                    .supervisor()
                    .fence_port_with_numerical_budget(selected.max_replay_events, events),
                None => driver.supervisor().fence_port(selected.max_replay_events),
            }
            .map_err(debug)?;
            tower.set_fence(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let convening = if let Some(selected) = &settings.convening {
            let (port, custodian) = driver
                .supervisor()
                .convene_port(selected.queries, selected.operations)
                .map_err(debug)?;
            tower.set_convene(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let review_explanation = if let Some(selected) = &settings.review_explanation {
            let (port, custodian) = match selected.numerical_replay_events {
                Some(events) => driver
                    .supervisor()
                    .review_explanation_port_with_numerical_budget(
                        selected.queries,
                        selected.max_replay_events,
                        events,
                    ),
                None => driver.supervisor().review_explanation_port_with_budget(
                    selected.queries,
                    selected.max_replay_events,
                ),
            }
            .map_err(debug)?;
            tower.set_review_explanation(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        let policy_replay = if let Some(selected) = &settings.policy_replay {
            let (port, custodian) = if selected.page_queries == 0 {
                driver
                    .supervisor()
                    .policy_replay_port(selected.queries, selected.limits)
            } else {
                driver.supervisor().policy_replay_port_with_pages(
                    selected.queries,
                    selected.limits,
                    selected.page_queries,
                )
            }
            .map_err(debug)?;
            tower.set_policy_replay(Some(port)).map_err(debug)?;
            Some(custodian)
        } else {
            None
        };
        // The restricted control mount admits only separately selected native
        // Resolve, Narrow, Convene and Fence paths. Permit cannot enable actor Propose or Hold.
        // Experiment remains limited to the selected native policy comparison.
        let mut purposes = Vec::new();
        if policy_replay.is_some() {
            purposes.push(PurposeTag::Experiment);
        }
        if resolution.is_some()
            || cancellation.is_some()
            || abandonment.is_some()
            || narrowing.is_some()
            || convening.is_some()
            || fence.is_some()
            || settings.policy_promotion.is_some()
            || settings.credibility_promotion.is_some()
            || settings.andon_window.is_some()
            || stream_reset.is_some()
            || topology_control.is_some()
        {
            purposes.push(PurposeTag::Permit);
        }
        let access = TowerAccess::new(
            CallerScope {
                caller_tenant: settings.scope.tenant.to_string(),
                allowed_planes: BTreeSet::from([ResolverPlane::ControlLedger]),
                granted_authorities: BTreeSet::from([AuthorityKind::Verify]),
            },
            true,
            purposes,
            0,
        );
        let session = PublicationPeerSession::new(
            settings.operator,
            tower,
            access,
            ChannelLimits {
                frame_bytes: MAX_REQUEST_BYTES,
                exchanges: settings.exchange_limit,
            },
            settings.connection_limit,
        )
        .map_err(debug)?;
        if started.elapsed() >= wall {
            return Err("operator listener setup exceeded its original lifetime".into());
        }
        let socket = BoundSocket::bind(&settings.socket, None)?;
        settings.secure_socket()?;
        let mut service = Self {
            active: Some(Active {
                socket,
                session,
                inspection,
                journal_tail,
                governance_ledger,
                cost,
                mediation_verification,
                request_history,
                explanation,
                hold_diagnosis,
                resolution,
                cancellation,
                abandonment,
                narrowing,
                stream_reset,
                topology_control,
                convening,
                fence,
                review_explanation,
                policy_replay,
                policy_promotion: None,
                credibility_promotion,
                andon_window,
                promotion_settings: settings.policy_promotion.clone(),
            }),
            started,
            wall,
            candidates: 0,
            candidate_limit: settings.candidate_limit,
            frames: 0,
            retirement: None,
            governor: None,
            stream_reset: settings
                .stream_reset
                .as_ref()
                .map(stream_reset::Window::new),
            topology_control: settings
                .topology_control
                .as_ref()
                .map(topology_control::Window::new),
        };
        if service.started.elapsed() >= service.wall {
            service.retire_with(Retirement::Expired);
            return Err("operator listener setup exceeded its original lifetime".into());
        }
        eprintln!(
            "Tower operator endpoint ready: {:?}; registration={generation}",
            settings.socket
        );
        Ok(service)
    }

    /// The separate governor may delegate one original approval into this
    /// already selected operator. A connection never grants or replenishes it.
    pub(super) fn promotion_available(&self) -> bool {
        self.retirement.is_none()
            && self.started.elapsed() < self.wall
            && self.active.as_ref().is_some_and(|active| {
                let status = active.session.status();
                active.promotion_settings.is_some()
                    && active.policy_promotion.is_none()
                    && !status.revoked
                    && active.session.remaining_exchanges() != 0
                    // EOF may have disconnected the last admitted peer before
                    // the next operator checkpoint retires its spent ingress.
                    // The governor runs first and must not consume an approval
                    // for a session that cannot admit another operator.
                    && (status.active.is_some()
                        || (self.candidates < self.candidate_limit
                            && status.connections_admitted < status.connection_limit))
            })
    }

    pub(super) fn install_policy_promotion_supervisor(
        &mut self,
        supervisor: &FileActorSupervisor<FileOversight>,
        permit: FilePolicyPromotionPermit,
    ) -> Result<(), String> {
        if !self.promotion_available() {
            return Err("operator policy promotion is unavailable or already delegated".into());
        }
        let active = self.active.as_mut().expect("live operator checked above");
        let selected = active
            .promotion_settings
            .as_ref()
            .expect("explicit promotion selection");
        let (port, grant) = match selected.numerical_replay_events {
            Some(events) => supervisor.policy_promotion_port_with_numerical_budget(
                permit,
                selected.queries,
                selected.max_replay_events,
                events,
            ),
            None => supervisor.policy_promotion_port(
                permit,
                selected.queries,
                selected.max_replay_events,
            ),
        }
        .map_err(debug)?;
        // This mutates only the original Tower's selected weak capability.
        // Its peer identity, connection, queued output and quotas stay intact.
        active
            .session
            .set_policy_promotion(Some(port))
            .map_err(debug)?;
        active.policy_promotion = Some(grant);
        Ok(())
    }

    pub(super) fn attach_governor(
        &mut self,
        governor: super::governor::Service,
    ) -> Result<(), String> {
        if !self.promotion_available() || self.governor.is_some() {
            return Err(
                "governor requires one independently selected live promotion operator".into(),
            );
        }
        self.governor = Some(governor);
        Ok(())
    }

    /// Both independent sidecars run after the original Stop checkpoint. The
    /// governor receives the live owner only for its explicitly selected turn.
    pub(super) fn checkpoint_driver(&mut self, driver: &mut FileSupervisedDriver) {
        self.checkpoint_supervisor(driver.supervisor_mut());
    }

    /// Native and process helper wrappers retain this same original supervisor.
    /// Servicing its governor does not unwrap, replace or reconstruct a driver.
    pub(super) fn checkpoint_supervisor(
        &mut self,
        supervisor: &mut FileActorSupervisor<FileOversight>,
    ) {
        if self.retirement.is_some() || self.started.elapsed() >= self.wall {
            self.checkpoint();
            return;
        }
        // Each original quiet opportunity holds one exact native predecessor
        // across its separate turns: reset intent/replay/completion, or topology
        // withdrawal followed by fresh source certification. Keep the same
        // governor and its original wall/allowances, but defer its journal work
        // until that opportunity closes. Operator and independent Stop remain
        // live; no governor role, review, approval or budget is reconstructed.
        if !self.stream_reset_open() && !self.topology_control_open() {
            if let Some(mut governor) = self.governor.take() {
                governor.checkpoint_supervisor(supervisor, self);
                self.governor = Some(governor);
            }
        }
        self.checkpoint();
    }

    /// One bounded operator turn. Call only AFTER the original independent Stop
    /// checkpoint. A transport fault retires this sidecar, never publication.
    pub(super) fn checkpoint(&mut self) {
        if self.retirement.is_some() {
            return;
        }
        if self.started.elapsed() >= self.wall {
            self.retire_with(Retirement::Expired);
            return;
        }
        let active = self.active.as_mut().expect("active operator service");
        if active.session.status().active.is_none() {
            if self.candidates == self.candidate_limit {
                self.retire_with(Retirement::CandidateLimit);
                return;
            }
            let status = active.session.status();
            if status.connections_admitted == status.connection_limit {
                self.retire_with(Retirement::ConnectionLimit);
                return;
            }
            if active.session.remaining_exchanges() == 0 {
                self.retire_with(Retirement::ExchangeLimit);
                return;
            }
            let socket = match active.socket.listener.accept() {
                Ok((socket, _)) => socket,
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    return;
                }
                Err(_) => {
                    self.retire_with(Retirement::TransportFailure);
                    return;
                }
            };
            self.candidates += 1;
            match active.session.attach(socket) {
                Ok(_) => {}
                Err(PeerRefusal::CredentialsRejected) => {
                    if self.candidates == self.candidate_limit {
                        self.retire_with(Retirement::CandidateLimit);
                    }
                    return;
                }
                Err(_) => {
                    self.retire_with(Retirement::TransportFailure);
                    return;
                }
            }
        }
        let report = match active.session.drive(DriveBudget {
            frames: 1,
            ..DriveBudget::default()
        }) {
            Ok(report) => report,
            Err(_) => {
                self.retire_with(Retirement::TransportFailure);
                return;
            }
        };
        self.frames += report.progress.frames;
        if report.status.failure.is_some() {
            self.retire_with(Retirement::TransportFailure);
        } else if self.started.elapsed() >= self.wall {
            self.retire_with(Retirement::Expired);
        } else if let ChannelState::Closed(reason) = report.status.channel {
            match reason {
                CloseReason::PeerClosed => {
                    active.session.disconnect();
                }
                CloseReason::ExchangeLimit => self.retire_with(Retirement::ExchangeLimit),
                CloseReason::TruncatedFrame
                | CloseReason::FrameTooLarge
                | CloseReason::IoFailure => {
                    self.retire_with(Retirement::TransportFailure);
                }
            }
        }
    }

    pub(super) fn retire(&mut self) {
        self.retire_with(Retirement::SupervisorEnded);
    }

    fn retire_with(&mut self, reason: Retirement) {
        if let Some(mut governor) = self.governor.take() {
            governor.retire();
        }
        let Some(mut active) = self.active.take() else {
            return;
        };
        active.session.revoke();
        self.retirement = Some(reason);
        eprintln!(
            "Tower operator ingress retired: {reason:?}; candidates={}; frames={}; inspection_queries={:?}; journal_tail_queries={:?}; governance_ledger_queries={:?}; cost_queries={:?}; mediation_verification_queries={:?}; request_history_queries={:?}; explanation_queries={:?}; explanation_numerical_replay_events={:?}; hold_diagnosis_queries={:?}; resolution_work={:?}; cancellation_work={:?}; abandonment_work={:?}; narrowing_work={:?}; convening_work={:?}; fence_work={:?}; review_explanation_queries={:?}; numerical_replay_events={:?}; policy_replay_queries={:?}; credibility_promotion_work={:?}; andon_window_work={:?}; stream_reset_work={:?}",
            self.candidates,
            self.frames,
            active
                .inspection
                .as_ref()
                .map(FileSupervisorInspectionGrant::remaining_queries),
            active
                .journal_tail
                .as_ref()
                .map(FileSupervisorJournalTailGrant::remaining_queries),
            active
                .governance_ledger
                .as_ref()
                .map(FileSupervisorGovernanceLedgerGrant::remaining_queries),
            active
                .cost
                .as_ref()
                .map(FileSupervisorCostGrant::remaining_queries),
            active
                .mediation_verification
                .as_ref()
                .map(FileSupervisorMediationVerificationGrant::remaining_queries),
            active
                .request_history
                .as_ref()
                .map(FileSupervisorRequestHistoryGrant::remaining_queries),
            active
                .explanation
                .as_ref()
                .map(FileSupervisorExplanationGrant::remaining_queries),
            active
                .explanation
                .as_ref()
                .and_then(FileSupervisorExplanationGrant::remaining_numerical_replay_events),
            active
                .hold_diagnosis
                .as_ref()
                .map(FileSupervisorHoldDiagnosisGrant::remaining_queries),
            active.resolution.as_ref().map(|grant| (
                grant.remaining_queries(),
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            )),
            active.cancellation.as_ref().map(|grant| (
                grant.remaining_queries(),
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            )),
            active.abandonment.as_ref().map(|grant| (
                grant.remaining_queries(),
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            )),
            active
                .narrowing
                .as_ref()
                .map(|grant| (grant.remaining_queries(), grant.remaining_operations(),)),
            active
                .convening
                .as_ref()
                .map(|grant| (grant.remaining_queries(), grant.remaining_operations(),)),
            active.fence.as_ref().map(|grant| (
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            )),
            active
                .review_explanation
                .as_ref()
                .map(FileSupervisorReviewExplanationGrant::remaining_queries),
            active
                .review_explanation
                .as_ref()
                .and_then(FileSupervisorReviewExplanationGrant::remaining_numerical_replay_events),
            active
                .policy_replay
                .as_ref()
                .map(FileSupervisorPolicyReplayGrant::remaining_queries),
            active.credibility_promotion.as_ref().map(|grant| (
                grant.remaining_queries(),
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            )),
            active.andon_window.as_ref().map(|grant| (
                grant.remaining_queries(),
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            )),
            active.stream_reset.as_ref().map(|grant| (
                grant.remaining_queries(),
                grant.remaining_operations(),
                grant.remaining_numerical_replay_events(),
            ))
        );
        // Dropping the only custodians revokes all their weak ports/cursors.
        // BoundSocket removes only this invocation's original socket inode.
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.retire();
    }
}

#[cfg(test)]
#[path = "operator/tests.rs"]
mod tests;
