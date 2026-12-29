//! One original accounted learned owner retains both independent live roles.
//! Campaign selection and evaluator custody are admitted before any assets;
//! the shared native constructor/recovery remains the only role issuer.
use super::super::{credential, sequence::Entry, topology};
use super::{
    Config, Control, Deadline, ElapsedTick, FileIndependentEvaluator, FileOversight, Loaded,
    PeerProfile, Profile, RecoveryReserve, Selection, debug, learned_recovery, mediated, operator,
};
use crate::workflow::actor_service::governor::Settings as GovernorSettings;
use fa_reference::action::consequence::delivery::persistent::observed::governance::campaigns::FilePolicyGovernor;
use std::path::{Path, PathBuf};

const INVALID: &str = "governed learned evaluation requires original marginal or joint Andon accounting, an independent evaluator and governor, and a numerical policy-promotion operator; required prediction needs a predeclared policy domain and held-out publication guards require separate qualification";

impl Selection {
    /// Check every independent peer before numerical or helper assets. Distinct
    /// endpoint names do not make overlapping credential sets independent.
    pub(in super::super) fn check_governed_sequence_actors(
        &self,
        config: &Config,
        actors: &[&Profile],
        reviewer: &PeerProfile,
        selected_operator: &operator::Selection,
        governor: &GovernorSettings,
    ) -> Result<(), String> {
        if config.profile.delivery.clock_domain != crate::config::CLOCK_DOMAIN
            || selected_operator.settings.policy_promotion.is_none()
        {
            return Err(INVALID.into());
        }
        // Both grants stay with the original numerical owner. A separately
        // funded helper-weight grant requires the immutable joint evaluation
        // policy at bootstrap/recovery, not qualification supplied by the
        // governor. Its native Next/Promote paths recheck the current policy's
        // independent evidence after every policy or congress transition.
        self.check_operator_joint(Some(selected_operator))?;
        selected_operator
            .settings
            .check_governed_learned_operator()?;
        if self.history_input.is_none() {
            self.settings.creation()?;
        }
        let evaluator = self.peer.evaluator.policy()?;
        let peer = governor.governor;
        if evaluator.uid() == peer.uid()
            && evaluator.gid() == peer.gid()
            && !matches!((evaluator.pid(), peer.pid()), (Some(a), Some(b)) if a != b)
        {
            return Err(
                "learned evaluator and policy governor require disjoint credential sets".into(),
            );
        }
        self.peer
            .check_custody_paths(&[governor.socket.as_path()])?;
        governor.check_custody_paths(&[self.peer.socket_path()])?;
        self.check_sequence_endpoint_inputs(std::slice::from_ref(&governor.socket), &[])?;
        let requests = actors.iter().map(|actor| actor.request).collect::<Vec<_>>();
        for actor in actors {
            self.peer.check_host(
                config,
                actor,
                reviewer,
                Some(&selected_operator.settings),
                &requests,
                self.settings.config.identity(),
            )?;
            if self.history_input.is_some() {
                governor.check_learned_recovery_host(
                    config,
                    actor,
                    reviewer,
                    &selected_operator.settings,
                    &requests,
                )?;
            } else {
                governor.check_learned_host(
                    config,
                    actor,
                    reviewer,
                    &selected_operator.settings,
                    &requests,
                )?;
            }
        }
        Ok(())
    }

    /// Recheck the loaded schedule without changing its original campaign
    /// inventory. Only the first created image may install the selected guard.
    pub(in super::super) fn check_governed_sequence(
        &self,
        config: &Config,
        entries: &[Entry],
        reviewer: &PeerProfile,
        selected_operator: &operator::Selection,
        governor: &GovernorSettings,
    ) -> Result<(), String> {
        let first = entries.first().ok_or(INVALID)?;
        let history = first.loaded.anchor_output.as_deref().ok_or(INVALID)?;
        let continuing = self.history_input.is_some();
        if continuing != first.loaded.recovery_anchor.is_some() {
            return Err(INVALID.into());
        }
        self.check_sequence_inputs(history, &[config.source.path()])?;
        if let Some(path) = self.history_input.as_deref() {
            self.check_sequence_inputs(history, &[path])?;
            self.recovery_requirements(config, &first.loaded)?;
            learned_recovery::check_governed_recovery(&first.loaded)?;
        } else {
            learned_recovery::check_governed_creation(config, &first.loaded)?;
        }
        mediated::check_selection(&first.loaded, continuing)?;
        let actors = entries.iter().map(|entry| &entry.actor).collect::<Vec<_>>();
        self.check_governed_sequence_actors(
            config,
            &actors,
            reviewer,
            selected_operator,
            governor,
        )?;
        let campaigns = Some(governor.campaign_requirement());
        if !continuing && first.loaded.creation_campaigns != campaigns {
            return Err("evaluated learned creation requires its original campaign guard".into());
        }
        let mut endpoints = vec![
            self.peer.socket_path().to_path_buf(),
            governor.socket.clone(),
            selected_operator.settings.socket.clone(),
        ];
        let mut inputs = vec![config.source.path().to_path_buf()];
        inputs.extend(self.history_input.iter().cloned());
        for (index, entry) in entries.iter().enumerate() {
            let loaded = &entry.loaded;
            if (index != 0
                && (loaded.recovery_anchor.is_some()
                    || loaded.topology.is_some()
                    || loaded.checkpoint_on_generation.is_some()
                    || loaded.creation_campaigns.is_some()))
                || (continuing && loaded.creation_campaigns.is_some())
                || loaded.expected_campaigns != campaigns
                || loaded.generation.required_held_out_joint().is_some()
            {
                return Err(INVALID.into());
            }
            learned_recovery::check_governed_prediction(loaded, Some(config))?;
            if continuing {
                if loaded.expected_policy != first.loaded.expected_policy {
                    return Err(
                        "every evaluated learned recovery recipe must retain the same independently selected effective policy".into(),
                    );
                }
                credential::check_selection(loaded)?;
            } else {
                // Successors retain the first owner's campaign expectation,
                // not another creation grant. Do not apply first-image guard
                // equality to a later Message or create another native owner.
                if loaded.expected_policy != config.profile.delivery.policy {
                    return Err(
                        "new evaluated learned history requires the configured bootstrap policy"
                            .into(),
                    );
                }
                credential::check_creation(loaded)?;
            }
            if let Some(publication) = &loaded.publication {
                publication.learned_profile(&config.profile)?;
                self.check_sequence_inputs(
                    history,
                    &publication
                        .input_paths()
                        .iter()
                        .map(PathBuf::as_path)
                        .collect::<Vec<_>>(),
                )?;
                inputs.extend(publication.input_paths().iter().cloned());
            }
            if let Some(identity) = &loaded.identity {
                self.check_sequence_inputs(history, &[&identity.observed_manifest])?;
                inputs.push(identity.observed_manifest.clone());
            }
            if let Some(credential) = &loaded.credential {
                self.check_sequence_inputs(history, &credential.input_paths())?;
                inputs.extend(credential.input_paths().into_iter().map(Path::to_path_buf));
            }
            endpoints.extend([
                entry.actor.socket.clone(),
                reviewer.socket(loaded.request),
                crate::workflow::control::socket_path(reviewer, loaded.request),
            ]);
            if let Some(precheck) = &entry.precheck {
                endpoints.push(precheck.socket_path().to_path_buf());
                self.peer.check_custody_paths(&[precheck.socket_path()])?;
                governor.check_custody_paths(&[precheck.socket_path()])?;
            }
        }
        self.check_resident_paths(
            config,
            first.loaded.topology.as_ref(),
            history,
            &inputs,
            &endpoints,
        )
    }

    /// Return the evaluator and governor from one original accounted role
    /// bundle, after the same creation or fully guarded recovery as evaluation.
    /// No request transition or policy promotion reacquires either role.
    pub(in super::super) fn start_governed<F>(
        &self,
        config: &Config,
        loaded: &Loaded,
        continuing: bool,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<
        (
            topology::Started,
            FilePolicyGovernor,
            FileIndependentEvaluator,
        ),
        String,
    >
    where
        F: FnMut() -> ElapsedTick,
    {
        if loaded.generation.required_held_out_joint().is_some() {
            return Err(INVALID.into());
        }
        learned_recovery::check_governed_prediction(loaded, Some(config))?;
        if continuing {
            learned_recovery::check_governed_recovery(loaded)?;
        } else {
            learned_recovery::check_governed_creation(config, loaded)?;
        }
        mediated::check_selection(loaded, continuing)?;
        let (started, governor, evaluator) = match loaded.topology.as_ref() {
            None => {
                let (custody, governor, evaluator) = if continuing {
                    self.open_governed(config, loaded, control, deadline, time)?
                } else {
                    self.create_governed_owner(config, loaded)?
                };
                return Ok((
                    topology::Started {
                        custody,
                        source: None,
                        output: None,
                    },
                    governor,
                    evaluator,
                ));
            }
            Some(topology::Selection::Create(selection)) => {
                self.create_mediated(config, loaded, selection, control, deadline, time)?
            }
            Some(topology::Selection::Recover { selection, history }) => {
                self.open_mediated(config, loaded, selection, history, control, deadline, time)?
            }
        };
        let governor = governor
            .ok_or("original evaluated topology startup did not provision the selected governor")?;
        Ok((started, governor, evaluator))
    }

    fn create_governed_owner(
        &self,
        config: &Config,
        loaded: &Loaded,
    ) -> Result<
        (
            learned_recovery::Custody,
            FilePolicyGovernor,
            FileIndependentEvaluator,
        ),
        String,
    > {
        if super::predictive::required(loaded) {
            let (custody, governor, evaluator) = self.create_predictive_roles(config, loaded)?;
            let governor =
                governor.ok_or("original predictive accounted owner is missing its governor")?;
            return Ok((custody, governor, evaluator));
        }
        self.settings.creation()?;
        let mut guards = learned_recovery::requirements(config, loaded).guards;
        guards.judges.watch = self.settings.watch;
        let registration = credential::registration(loaded)?;
        // The original joint policy, accounting and campaign guard belong to
        // the SAME first image. Selecting /2 cannot degrade to marginal
        // evaluation, retrofit a joint guard or issue a second governor.
        let (host, roles) = match self.settings.joint {
            Some(joint) => {
                FileOversight::create_joint_andon_guarded_with_learned_generation_reserved(
                    &config.store,
                    config.profile.clone(),
                    &guards,
                    registration,
                    self.settings.protocol.clone(),
                    joint,
                    &self.settings.config,
                    loaded.generation.clone(),
                    RecoveryReserve::terminal(),
                )
            }
            None => FileOversight::create_andon_guarded_with_learned_generation_reserved(
                &config.store,
                config.profile.clone(),
                &guards,
                registration,
                self.settings.protocol.clone(),
                &self.settings.config,
                loaded.generation.clone(),
                RecoveryReserve::terminal(),
            ),
        }
        .map_err(debug)?;
        let governor = roles
            .oversight
            .policy_governor
            .ok_or("original accounted learned startup did not provision the selected governor")?;
        Ok((
            (
                host,
                roles.oversight.human,
                None,
                roles.oversight.identity_observer,
            ),
            governor,
            roles.evaluator,
        ))
    }
}
