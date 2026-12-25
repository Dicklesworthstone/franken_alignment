//! Explicit live inspection and separately budgeted receipt reconciliation.
//! The selected port cannot admit actor proposals, read a policy source or
//! supply publication keys.
use super::super::{Profile, operator};
use super::{
    Config, Deadline, FileLearnedTextStreamActorPort, FileSupervisedDriver, Loaded, PeerProfile,
    fields, precheck, topology,
};
use std::path::{Path, PathBuf};

pub(super) type Service = operator::Service;

#[derive(Clone, Copy)]
enum Admission {
    FirstMessage,
    ResidentSuccessor,
    GovernedFirstMessage,
    GovernedResidentSuccessor,
}

const USAGE: &str = "learned operator service requires paired --operator-profile PATH --tower-generation NONZERO in a live learned actor or resident sequence command";

/// Own the complete live grammar before any other option can erase an
/// incompatible receipt, audit, Stop, reset or maintenance selection.
pub(super) fn take_option(
    args: &[String],
) -> Result<(Vec<String>, Option<(PathBuf, u64)>), String> {
    if !args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--operator-profile" | "--tower-generation"))
    {
        return Ok((args.to_vec(), None));
    }
    let single = args.first().map(String::as_str) == Some("create-learned-generated");
    let resident = args.first().map(String::as_str) == Some("serve-learned-generated");
    if args.len() < 8
        || (!single && !resident)
        || args[1..4]
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    let mut output = args[..4].to_vec();
    let mut profile = None;
    let mut generation = None;
    let mut actor = false;
    let mut continuation = false;
    let mut seen = std::collections::BTreeSet::new();
    let mut at = 4;
    while at < args.len() {
        let flag = args[at].as_str();
        if !seen.insert(flag) {
            return Err(USAGE.into());
        }
        if matches!(
            flag,
            "--continue-generation" | "--after-message" | "--finish-after-message"
        ) && std::mem::replace(&mut continuation, true)
        {
            return Err(USAGE.into());
        }
        if flag == "--continue-generation" {
            output.push(args[at].clone());
            at += 1;
            continue;
        }
        let common = matches!(
            flag,
            "--operator-profile"
                | "--tower-generation"
                | "--after-message"
                | "--history-anchor"
                | "--retain-history-anchor"
                | "--topology-profile"
                | "--campaign-profile"
                | "--checkpoint-before-generation"
        );
        let actor_option = single
            && matches!(
                flag,
                "--actor-profile" | "--precheck-profile" | "--finish-after-message"
            );
        if !common && !actor_option {
            return Err(USAGE.into());
        }
        let value = args.get(at + 1).ok_or(USAGE)?;
        if value.is_empty() || value.starts_with("--") {
            return Err(USAGE.into());
        }
        match flag {
            "--operator-profile" => profile = Some(PathBuf::from(value)),
            "--tower-generation" => {
                if !value.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(USAGE.into());
                }
                let selected = value.parse::<u64>().map_err(|_| USAGE.to_owned())?;
                if selected == 0 {
                    return Err(USAGE.into());
                }
                generation = Some(selected);
            }
            _ => {
                actor |= flag == "--actor-profile";
                output.extend_from_slice(&args[at..at + 2]);
            }
        }
        at += 2;
    }
    if single && !actor {
        return Err(USAGE.into());
    }
    Ok((
        output,
        Some((profile.ok_or(USAGE)?, generation.ok_or(USAGE)?)),
    ))
}

pub(super) struct Selection {
    pub settings: operator::Settings,
    pub generation: u64,
}

impl Selection {
    pub(super) fn read(path: &Path, generation: u64) -> Result<Self, String> {
        if generation == 0 {
            return Err(USAGE.into());
        }
        let settings = operator::Settings::read(path)?;
        settings.check_learned_operator()?;
        Ok(Self {
            settings,
            generation,
        })
    }

    pub(super) fn read_governed(path: &Path, generation: u64) -> Result<Self, String> {
        if generation == 0 {
            return Err(USAGE.into());
        }
        let settings = operator::Settings::read(path)?;
        settings.check_governed_learned_operator()?;
        Ok(Self {
            settings,
            generation,
        })
    }

    /// Admission inspects only selected names and host identities. It precedes
    /// the first clock, policy read, listener claim and durable owner startup.
    pub(super) fn check(
        &self,
        config: &Config,
        loaded: &Loaded,
        actor: &Profile,
        peers: &PeerProfile,
        precheck: Option<&precheck::Settings>,
    ) -> Result<(), String> {
        if self.settings.policy_promotion.is_some() {
            return Err(
                "learned promotion requires an explicitly governed resident sequence".into(),
            );
        }
        self.check_selected(
            config,
            loaded,
            actor,
            peers,
            precheck,
            Admission::FirstMessage,
        )
    }

    pub(super) fn check_governed(
        &self,
        config: &Config,
        loaded: &Loaded,
        actor: &Profile,
        peers: &PeerProfile,
        precheck: Option<&precheck::Settings>,
    ) -> Result<(), String> {
        if self.settings.policy_promotion.is_none() {
            return Err(
                "learned governor requires an explicit numerical promotion allowance".into(),
            );
        }
        self.check_selected(
            config,
            loaded,
            actor,
            peers,
            precheck,
            Admission::GovernedFirstMessage,
        )
    }

    /// Later governed entries retain the first Message's selected opportunity
    /// and the same original governor/promotion grants. They still validate all
    /// governed work admission and independent endpoint custody.
    pub(super) fn check_governed_resident_successor(
        &self,
        config: &Config,
        loaded: &Loaded,
        actor: &Profile,
        peers: &PeerProfile,
        precheck: Option<&precheck::Settings>,
    ) -> Result<(), String> {
        self.check_selected(
            config,
            loaded,
            actor,
            peers,
            precheck,
            Admission::GovernedResidentSuccessor,
        )
    }

    /// A later entry uses the original first Message's already selected control
    /// opportunity and grant. It still contributes all endpoint/custody checks
    /// and may neither change the original predictor nor select a new checkpoint.
    pub(super) fn check_resident_successor(
        &self,
        config: &Config,
        loaded: &Loaded,
        actor: &Profile,
        peers: &PeerProfile,
        precheck: Option<&precheck::Settings>,
    ) -> Result<(), String> {
        self.check_selected(
            config,
            loaded,
            actor,
            peers,
            precheck,
            Admission::ResidentSuccessor,
        )
    }

    fn check_selected(
        &self,
        config: &Config,
        loaded: &Loaded,
        actor: &Profile,
        peers: &PeerProfile,
        precheck: Option<&precheck::Settings>,
        admission: Admission,
    ) -> Result<(), String> {
        let governed = matches!(
            admission,
            Admission::GovernedFirstMessage | Admission::GovernedResidentSuccessor
        );
        let successor = matches!(
            admission,
            Admission::ResidentSuccessor | Admission::GovernedResidentSuccessor
        );
        if self.generation == 0 {
            return Err(USAGE.into());
        }
        if governed {
            self.settings.check_governed_learned_operator()?;
        } else {
            self.settings.check_learned_operator()?;
        }
        if self.settings.convening.is_some()
            && (loaded.process.is_some() == loaded.native.is_some())
        {
            return Err(
                "learned held-review convening requires one original native or process sequence"
                    .into(),
            );
        }
        if let Some(reset) = &self.settings.stream_reset {
            // The same original observer can survive prompt containment and a
            // later governed policy change only when every permitted policy
            // was selected in its immutable forecast domain. Check direct
            // service callers as well as the resident command preflight.
            if governed {
                super::recovery::check_governed_prediction(loaded, Some(config))?;
            }
            if loaded.generation.required_pre_output_forecast().is_some()
                || (loaded
                    .generation
                    .required_owned_pre_output_forecast()
                    .is_some()
                    && !loaded
                        .generation
                        .requires_owned_forecast_stream_restart_audit())
            {
                return Err("live stream reset requires no predictor, or the original owned prompt-audit recipe".into());
            }
            if loaded
                .generation
                .requires_owned_forecast_stream_restart_audit()
                && reset.pause_after_sampled_draws != 0
            {
                return Err("predictive live reset must pause at the original unsampled prompt before acquiring its first forecast".into());
            }
            if successor {
                if loaded.checkpoint_on_generation.is_some() {
                    return Err(
                        "a resident successor cannot select another live reset opportunity".into(),
                    );
                }
            } else {
                let checkpoint = loaded.checkpoint_on_generation.as_ref()
                    .ok_or("live stream reset requires --checkpoint-before-generation on the original first Message")?;
                checkpoint.check(config, loaded)?;
                if checkpoint.checkpoint_id() != reset.checkpoint
                    || checkpoint.expected_sampled_draws() > reset.pause_after_sampled_draws
                {
                    return Err("live reset opportunity must follow its explicitly selected original checkpoint".into());
                }
            }
        }
        if let Some(topology) = &self.settings.topology_control {
            let predictive = loaded.generation.required_pre_output_forecast().is_some()
                || loaded
                    .generation
                    .required_owned_pre_output_forecast()
                    .is_some();
            if governed && predictive {
                super::recovery::check_governed_prediction(loaded, Some(config))?;
            }
            if predictive && topology.pause_after_sampled_draws != 0 {
                return Err("predictive topology control must pause at the original unsampled prompt before acquiring its first forecast".into());
            }
            if !successor && loaded.topology.is_none() {
                return Err("live topology control requires the original independently selected topology source".into());
            }
        }
        // Recipe-required raw/owned prediction stays bound to the original
        // generator. The retained learned owner checks its settled observation
        // again at offer, ticket and Begin; operator admission supplies no
        // forecast, replacement observation or prediction-budget reset.
        let extra = precheck
            .map(|settings| settings.socket_path())
            .into_iter()
            .collect::<Vec<_>>();
        self.settings
            .check_learned_host(config, actor, peers, &extra)?;
        let socket = fields::resolve_root(&self.settings.socket)?;
        if socket.starts_with(fields::resolve_root(&config.store)?) {
            return Err(
                "learned operator socket must be outside the original authority store".into(),
            );
        }
        let review_socket = peers.socket(actor.request);
        let stop_socket = crate::workflow::control::socket_path(peers, actor.request);
        let mut reserved = vec![
            actor.socket.as_path(),
            review_socket.as_path(),
            stop_socket.as_path(),
            config.source.path(),
        ];
        reserved.extend(extra);
        if let Some(path) = loaded.anchor_output.as_deref() {
            reserved.push(path);
        }
        let topology_output = match loaded.topology.as_ref() {
            None => None,
            Some(topology::Selection::Create(selected)) => selected.acknowledged_output(),
            Some(topology::Selection::Recover { selection, .. }) => selection.acknowledged_output(),
        };
        if let Some(path) = topology_output {
            reserved.push(path);
        }
        if let Some(selected) = &self.settings.topology_control {
            let mut protected = reserved.clone();
            protected.push(self.settings.socket.as_path());
            if let Some(topology) = &loaded.topology {
                protected.extend(topology.input_paths());
            }
            selected.prepare(config, &protected)?;
        }
        for path in reserved {
            if socket == fields::resolve_root(path)? {
                return Err("learned operator socket conflicts with original transport, source or retained output custody".into());
            }
        }
        Ok(())
    }

    pub(super) fn start(
        &self,
        actor: &Profile,
        port: FileLearnedTextStreamActorPort,
        driver: &FileSupervisedDriver,
        deadline: &Deadline,
    ) -> Result<Service, String> {
        Service::start_learned(
            &self.settings,
            actor,
            port,
            driver,
            self.generation,
            deadline,
        )
    }

    pub(super) fn start_governed(
        &self,
        actor: &Profile,
        port: FileLearnedTextStreamActorPort,
        driver: &FileSupervisedDriver,
        deadline: &Deadline,
    ) -> Result<Service, String> {
        Service::start_learned_governed(
            &self.settings,
            actor,
            port,
            driver,
            self.generation,
            deadline,
        )
    }
}

/// Broken or exhausted peers retire only their original sidecar. A separately
/// granted Fence may stop the original owner; every driving caller must observe
/// that native transition before another source, numerical or helper operation.
pub(super) fn checkpoint(service: &mut Option<Service>) {
    if let Some(service) = service {
        service.checkpoint();
    }
}

/// The original Stop checkpoint must precede this bounded turn. It drives both
/// explicitly selected custodians against this same owner without renewing any
/// role, campaign, numerical replay or transport allowance.
pub(super) fn checkpoint_driver(service: &mut Option<Service>, driver: &mut FileSupervisedDriver) {
    if let Some(service) = service {
        service.checkpoint_driver(driver);
    }
}

/// Native and process review own the driver until their original handoff.
/// Their existing supervisor borrow retains the same governor and operator;
/// no driver accessor or second owner is introduced for a transport turn.
pub(super) fn checkpoint_supervisor(
    service: &mut Option<Service>,
    supervisor: &mut fa_reference::action::consequence::delivery::persistent::requests::actor::FileActorSupervisor<super::FileOversight>,
) {
    if let Some(service) = service {
        service.checkpoint_supervisor(supervisor);
    }
}
