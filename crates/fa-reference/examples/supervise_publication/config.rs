//! Explicit operator configuration for the runnable one-publication profile.
//! Parsing executes no program and opens no authority store. Original constructors
//! validate the policy, congress, helper contracts, source and two-key settings.
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::{CongressPolicy, MemberPolicy};
use fa_reference::action::consequence::delivery::PublicationEndpoint;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::FileJudgeRules;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourcePolicy;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::delivery::persistent::{
    FileDeliveryProfile, JournalLimits, RecoveryReserve,
};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::consequence::gate::containment::session::policy::controller::ControllerConfig;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::gate::containment::{
    ActorState, RestartGrade, RestartProfile,
};
use fa_reference::action::consequence::oversight::earlier::EarlierRule;
use fa_reference::action::consequence::oversight::escalation::{
    ReportDue, ReportRules, ReporterRule,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    FileEvidenceSource, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::helper_processes::HelperProgram;
use fa_reference::action::consequence::oversight::human::HumanReviewPolicy;
use fa_reference::action::consequence::oversight::policy_state::{
    StateFreshness, StateLimits, StateSource,
};
use fa_reference::action::consequence::oversight::refinement::{
    MAX_RUN_REFINED_BYTES, MAX_RUN_REFINEMENTS, RunRefinements,
};
use fa_reference::action::consequence::oversight::{
    CommitteeContract, HelperContract, OversightBroker,
};
use fa_reference::action::{Purpose, ResolvedTarget, Scope};
use fa_reference::full_input::InputProfileBinding;
use fa_reference::reducer::Caps;
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const CONFIG_BYTES: usize = 2 * 1024 * 1024;
/// ASCII FAUNIXMS: elapsed ticks are explicitly Unix-epoch milliseconds.
/// This is a clock-domain label, not authentication or a monotonic-clock claim.
pub const CLOCK_DOMAIN: u64 = 0x4641_554e_4958_4d53;

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub commit_ms: u64,
    pub reveal_ms: u64,
    pub runtime_ms: u64,
    pub poll_ms: u64,
    pub cleanup_ms: u64,
}

pub struct Config {
    pub store: PathBuf,
    pub profile: FileOversightProfile,
    pub source_policy: FileSourcePolicy,
    pub source: FileEvidenceSource,
    pub programs: BTreeMap<String, HelperProgram>,
    pub timing: Timing,
    /// After a refusal the actor goes back to before it, and this many finished
    /// commands further. `None`: it goes on and knows that it was refused.
    pub rewind: Option<u64>,
    /// Put back again at one of its next commands, this many, the actor goes back
    /// twice as far as the last time.
    pub rewind_twice_within: Option<u64>,
    /// One approved request in this many, drawn at random, is taken back and the
    /// actor put back as after a refusal. So a rewind does not say "caught".
    pub rewind_without_cause: Option<u64>,
    /// Which earlier requests of the run every judge is shown, if any.
    pub judges_remember: Option<EarlierRule>,
    /// After a review that stopped a request, the next one needs a report, which a
    /// judge gives with its vote. `None`: an operator can just ask again.
    pub judges_report: Option<ReportRules>,
    /// How much more evidence the judges of the whole run may ask for, if that is
    /// limited. Only a learned service has evidence to add.
    pub refinements: Option<RunRefinements>,
}

/// What a command may accept as a declared restart of the actor, and which settings
/// it knows besides. Declaring a restart proves nothing, so only a command that does
/// something with it reads it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Restart {
    None,
    /// None either, but an operator can ask for a further review.
    Operated,
    LearnedRecovery,
    /// The actor is a model behind `work`, which keeps all its memory.
    Rewind,
}

// These bootstrap profiles do not implement equality. Exhaustive
// patterns keep test fixture comparisons complete when either profile grows;
// each original field is compared directly, including full policies and state.
#[cfg(test)]
#[track_caller]
pub(crate) fn assert_oversight_profiles_eq(
    actual: &FileOversightProfile,
    expected: &FileOversightProfile,
) {
    let FileOversightProfile {
        delivery,
        committee,
        human,
    } = actual;
    assert_eq!(committee, &expected.committee, "committee");
    assert_eq!(human, &expected.human, "human");
    let FileDeliveryProfile {
        scope,
        total,
        max_attempts,
        actor,
        suspend_at_incident,
        policy,
        congress,
        narrowed_targets,
        target,
        initial_payload,
        retention_ticks,
        max_deliveries,
        clock_domain,
        limits,
    } = delivery;
    let expected = &expected.delivery;
    assert_eq!(scope, &expected.scope, "delivery.scope");
    assert_eq!(total, &expected.total, "delivery.total");
    assert_eq!(
        max_attempts, &expected.max_attempts,
        "delivery.max_attempts"
    );
    assert_eq!(actor, &expected.actor, "delivery.actor");
    assert_eq!(
        suspend_at_incident, &expected.suspend_at_incident,
        "delivery.suspend_at_incident"
    );
    assert_eq!(policy, &expected.policy, "delivery.policy");
    assert_eq!(congress, &expected.congress, "delivery.congress");
    assert_eq!(
        narrowed_targets, &expected.narrowed_targets,
        "delivery.narrowed_targets"
    );
    assert_eq!(target, &expected.target, "delivery.target");
    assert_eq!(
        initial_payload, &expected.initial_payload,
        "delivery.initial_payload"
    );
    assert_eq!(
        retention_ticks, &expected.retention_ticks,
        "delivery.retention_ticks"
    );
    assert_eq!(
        max_deliveries, &expected.max_deliveries,
        "delivery.max_deliveries"
    );
    assert_eq!(
        clock_domain, &expected.clock_domain,
        "delivery.clock_domain"
    );
    assert_eq!(limits, &expected.limits, "delivery.limits");
}

impl Config {
    pub fn read(path: &Path) -> Result<Self, String> {
        Self::decode(&read_regular(path, CONFIG_BYTES)?)
    }

    /// Provision a fresh ORIGINAL learned numerical owner with an explicitly
    /// selected restart grade. Only the learned creation command uses this
    /// reader; its native bootstrap constructs the real model/cache/sampler
    /// before publishing the first image. Metadata never imports numerical
    /// state or establishes an external process's restart behavior.
    #[cfg(target_os = "linux")]
    pub(crate) fn read_learned_generation(path: &Path) -> Result<Self, String> {
        Self::decode_with_actor_profile(
            &read_regular(path, CONFIG_BYTES)?,
            Restart::LearnedRecovery,
        )
    }

    /// Independent bootstrap expectation for an original learned history.
    /// The selected native reader must bind this complete profile and numerical
    /// recipe before returning a historical report or any recovered role.
    /// A declaration is never inferred, upgraded, or an external model attestation.
    /// Ordinary non-learned creation retains its audit-only admission contract.
    #[cfg(target_os = "linux")]
    pub(crate) fn read_learned_recovery(path: &Path) -> Result<Self, String> {
        Self::decode_learned_recovery(&read_regular(path, CONFIG_BYTES)?)
    }

    /// Decode bytes already charged to a shared historical intake allowance.
    /// The caller still selects an explicit learned recipe and original native
    /// replay. This does not reopen a file or replenish a fleet member's budget.
    #[cfg(target_os = "linux")]
    pub(crate) fn decode_learned_recovery(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_actor_profile(bytes, Restart::LearnedRecovery)
    }

    /// Stream-reset completion uses the same explicit recovery expectation.
    #[cfg(target_os = "linux")]
    pub(crate) fn read_learned_stream_reset(path: &Path) -> Result<Self, String> {
        Self::read_learned_recovery(path)
    }

    /// For the commands that put the actor back or let its judges remember, or
    /// that can deal with the history of such a run. All others refuse both.
    pub(crate) fn read_rewinding(path: &Path) -> Result<Self, String> {
        Self::decode_rewinding(&read_regular(path, CONFIG_BYTES)?)
    }

    pub(crate) fn decode_rewinding(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_actor_profile(bytes, Restart::Rewind)
    }

    /// For the service with an operator, and only there.
    pub(crate) fn read_operated(path: &Path) -> Result<Self, String> {
        Self::decode_operated(&read_regular(path, CONFIG_BYTES)?)
    }

    pub(crate) fn decode_operated(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_actor_profile(bytes, Restart::Operated)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_actor_profile(bytes, Restart::None)
    }

    fn decode_with_actor_profile(bytes: &[u8], restart: Restart) -> Result<Self, String> {
        let json = strict_json::parse(
            bytes,
            Limits {
                max_bytes: CONFIG_BYTES,
                max_depth: 12,
                max_items: 16_384,
                max_string_bytes: 1_048_576,
            },
        )
        .map_err(|e| format!("configuration JSON: {e:?}"))?;
        let mut root = Fields::new(json, "configuration")?;
        if root.u64("version")? != 1 {
            return Err("unsupported configuration version".into());
        }
        if root.text("clock")? != "unix_milliseconds" {
            return Err("clock must be unix_milliseconds".into());
        }
        let store = absolute(root.text("store")?)?;
        let evidence_path = absolute(root.text("evidence_path")?)?;
        let scope = scope(root.take("scope")?)?;
        let target = target(root.take("target")?)?;
        let initial_payload = hex(&root.text("initial_payload_hex")?)?;
        let mut budget = root.object("budget")?;
        let total = budget.u64("total_units")?;
        let max_attempts = budget.usize("max_attempts")?;
        let max_deliveries = budget.usize("max_deliveries")?;
        let limits = JournalLimits {
            events: budget.usize("journal_events")?,
            bytes: budget.usize("journal_bytes")?,
        };
        let suspend_at_incident = budget.u64("suspend_at_incident")?;
        let retention_ticks = budget.u64("retention_ms")?;
        budget.end()?;
        let reserve = RecoveryReserve::terminal();
        if limits.events <= reserve.events
            || limits.events > 4096
            || limits.bytes <= reserve.bytes
            || limits.bytes > 16 * 1024 * 1024
        {
            return Err("invalid journal limits".into());
        }
        let mut rewind_twice_within = None;
        let mut rewind_without_cause = None;
        let rewind = match root.values.remove("rewind") {
            None => None,
            Some(_) if restart != Restart::Rewind => {
                return Err("this command cannot put the actor back after a refusal, as the configuration's rewind asks".into());
            }
            Some(value) => {
                let mut rewind = Fields::new(value, "rewind")?;
                let commands = rewind.u64("commands_back")?;
                if rewind.values.contains_key("twice_as_far_within") {
                    let commands = rewind.u64("twice_as_far_within")?;
                    if commands == 0 {
                        return Err(
                            "the rewind's twice_as_far_within must be at least 1, or left out"
                                .into(),
                        );
                    }
                    rewind_twice_within = Some(commands);
                }
                if rewind.values.contains_key("without_cause") {
                    let one_in = rewind.u64("without_cause")?;
                    if one_in < 2 {
                        return Err("the rewind's without_cause must be at least 2: one approved request in that many is taken back, so with 1 nothing would ever be carried out".into());
                    }
                    rewind_without_cause = Some(one_in);
                }
                rewind.end()?;
                Some(commands)
            }
        };
        let judges_remember = match root.values.remove("judges_remember") {
            None => None,
            Some(_) if restart != Restart::Rewind => {
                return Err("this command cannot tell the judges of earlier requests, as the configuration's judges_remember asks".into());
            }
            Some(rule) => match text(rule)?.as_str() {
                "flagged" => Some(EarlierRule::Flagged),
                "all" => Some(EarlierRule::All),
                "whole" => Some(EarlierRule::Whole),
                _ => return Err("judges_remember must be flagged, all or whole".into()),
            },
        };
        let asks_for_reports = match root.values.remove("judges_report") {
            None => false,
            // A command that only reads a store has to know what it was created for.
            Some(_) if !matches!(restart, Restart::Operated | Restart::Rewind) => {
                return Err("this command cannot ask the judges for a report, as the configuration's judges_report asks".into());
            }
            Some(when) if when.as_str() == Some("after_objection") => true,
            Some(_) => return Err("judges_report must be after_objection".into()),
        };
        let refinements = match root.values.remove("refinement_limits") {
            None => None,
            Some(_) if restart != Restart::LearnedRecovery => {
                return Err("this command's judges cannot ask for more evidence, so it cannot apply the configuration's refinement_limits".into());
            }
            Some(value) => {
                let mut limits = Fields::new(value, "refinement_limits")?;
                let allowance = RunRefinements {
                    refinements: limits.usize("refinements")?,
                    residual_bytes: limits.usize("residual_bytes")?,
                    committee_bytes: limits.usize("committee_bytes")?,
                };
                limits.end()?;
                allowance.check().map_err(|_| {
                    format!(
                        "refinement_limits must be from 1 to {MAX_RUN_REFINEMENTS} refinements and from 1 to {MAX_RUN_REFINED_BYTES} bytes"
                    )
                })?;
                Some(allowance)
            }
        };
        let declared = restart == Restart::LearnedRecovery || rewind.is_some();
        let actor = actor(root.object("actor")?, declared)?;
        if rewind.is_some() && actor.profile().grade != RestartGrade::FunctionalRestart {
            return Err("putting the actor back needs its grade to be functional_restart".into());
        }
        let policy = policy(root.object("policy")?)?;
        let mut congress = root.object("congress")?;
        let mut members = BTreeMap::new();
        let mut contracts = BTreeMap::new();
        let mut programs = BTreeMap::new();
        let helpers = object(root.take("helpers")?, "helpers")?;
        for (name, value) in helpers {
            let mut h = Fields::new(value, "helper")?;
            members.insert(
                name.clone(),
                MemberPolicy {
                    cohort: h.text("cohort")?,
                    weight: h.u64("weight")?,
                },
            );
            let mut p = h.object("profile")?;
            let input_profile = InputProfileBinding {
                profile_id: p.u64("id")?,
                profile_bytes: hex(&p.text("bytes_hex")?)?,
                tokenizer_epoch: p.u64("tokenizer_epoch")?,
                policy_epoch: 0,
                model_epoch: p.u64("model_epoch")?,
            };
            p.end()?;
            contracts.insert(
                name.clone(),
                HelperContract::new(
                    input_profile,
                    h.u64("projection_id")?,
                    hex(&h.text("question_hex")?)?,
                )
                .map_err(debug)?,
            );
            let mut program = h.object("program")?;
            let executable = absolute(program.text("executable")?)?;
            let directory = absolute(program.text("directory")?)?;
            let arguments = array(program.take("arguments")?)?
                .into_iter()
                .map(|j| text(j).map(OsString::from))
                .collect::<Result<Vec<_>, _>>()?;
            let environment = object(program.take("environment")?, "environment")?
                .into_iter()
                .map(|(k, v)| Ok((OsString::from(k), OsString::from(text(v)?))))
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            programs.insert(
                name,
                HelperProgram::new(executable, directory, arguments, environment).map_err(debug)?,
            );
            program.end()?;
            h.end()?;
        }
        let congress_policy = CongressPolicy {
            generation: congress.u64("generation")?,
            members,
            caps: Caps {
                per_member: congress.u64("per_member_cap")?,
                per_cohort: congress.u64("per_cohort_cap")?,
            },
            continue_minimum: congress.u64("continue_minimum")?,
            continue_hold_maximum: congress.u64("continue_hold_maximum")?,
            narrow_at: congress.u64("narrow_at")?,
            suspend_at: congress.u64("suspend_at")?,
            minimum_members: congress.usize("minimum_members")?,
            minimum_cohorts: congress.usize("minimum_cohorts")?,
        };
        congress.end()?;
        let mut human = root.object("human")?;
        let human_policy = HumanReviewPolicy {
            reviewer_id: human.u64("reviewer_id")?,
            max_validity_ticks: human.u64("max_validity_ms")?,
            max_requests: human.usize("max_requests")?,
        };
        human.end()?;
        let mut source = root.object("source")?;
        let source_id = source.u64("id")?;
        let source_policy = FileSourcePolicy {
            source: StateSource {
                scope,
                source: source_id,
                generation: source.u64("capture_generation")?,
            },
            limits: StateLimits {
                events: source.usize("events")?,
                retained_bytes: source.usize("retained_bytes")?,
            },
            freshness: StateFreshness::new(source.u64("max_age_ms")?).map_err(debug)?,
        };
        let read_bytes = source.usize("read_bytes")?;
        let max_silence = source.optional_u64("max_silence_ms")?;
        if read_bytes > MAX_EVIDENCE_FILE_BYTES {
            return Err("evidence read limit too large".into());
        }
        let mut source_reader =
            FileEvidenceSource::new(evidence_path, source_id, scope, read_bytes).map_err(debug)?;
        if let Some(longest) = max_silence {
            source_reader = source_reader
                .with_max_silence(std::time::Duration::from_millis(longest))
                .map_err(debug)?;
        }
        source.end()?;
        let mut timing = root.object("timing")?;
        let timing_value = Timing {
            commit_ms: timing.u64("commit_ms")?,
            reveal_ms: timing.u64("reveal_ms")?,
            runtime_ms: timing.u64("runtime_ms")?,
            poll_ms: timing.u64("poll_ms")?,
            cleanup_ms: timing.u64("cleanup_ms")?,
        };
        if timing_value.commit_ms == 0
            || timing_value.reveal_ms <= timing_value.commit_ms
            || timing_value.runtime_ms <= timing_value.reveal_ms
            || timing_value.runtime_ms > 86_400_000
            || !(1..=1000).contains(&timing_value.poll_ms)
            || !(1..=60_000).contains(&timing_value.cleanup_ms)
        {
            return Err("invalid finite timing profile".into());
        }
        timing.end()?;
        root.end()?;
        let profile = FileOversightProfile {
            delivery: FileDeliveryProfile {
                scope,
                total,
                max_attempts,
                actor,
                suspend_at_incident,
                policy,
                congress: congress_policy,
                narrowed_targets: vec![target],
                target,
                initial_payload,
                retention_ticks,
                max_deliveries,
                clock_domain: CLOCK_DOMAIN,
                limits,
            },
            committee: CommitteeContract::new(contracts).map_err(debug)?,
            human: human_policy,
        };
        // Validate the same full configuration in RAM before creating files. No
        // proposal, publication, helper inference or authority escapes this check.
        let d = &profile.delivery;
        let mut endpoint = PublicationEndpoint::new(
            d.target,
            d.initial_payload.clone(),
            d.retention_ticks,
            d.max_deliveries,
        )
        .map_err(debug)?;
        let mut broker = OversightBroker::new(
            ControllerConfig {
                scope: d.scope,
                total: d.total,
                max_attempts: d.max_attempts,
                actor: d.actor.clone(),
                suspend_at_incident: d.suspend_at_incident,
                policy: d.policy.clone(),
                congress: d.congress.clone(),
                narrowed_targets: TargetCeiling::new(&d.narrowed_targets).map_err(debug)?,
            },
            &mut endpoint,
            profile.committee.clone(),
        )
        .map_err(debug)?;
        let _reviewer = broker.enable_human_review(profile.human).map_err(debug)?;
        let _writer = broker
            .enable_fresh_policy_state(
                source_policy.source,
                source_policy.limits,
                source_policy.freshness,
            )
            .map_err(debug)?;
        let judges_report = asks_for_reports
            .then(|| every_judge_reports(&profile.committee))
            .transpose()?;
        Ok(Self {
            store,
            profile,
            source_policy,
            source: source_reader,
            programs,
            timing: timing_value,
            rewind,
            rewind_twice_within,
            rewind_without_cause,
            judges_remember,
            judges_report,
            refinements,
        })
    }

    /// The store keeps these choices for good, from before its first request.
    pub(crate) fn check_judges(&self, host: &FileOversight) -> Result<(), String> {
        let other = if host.judge_memory() != self.judges_remember {
            "judges_remember"
        } else if host.report_rules() != self.judges_report.as_ref() {
            "judges_report"
        } else {
            return Ok(());
        };
        Err(format!(
            "the store was created with another {other}, which cannot change"
        ))
    }

    /// The same choices as a part of the complete contract of a guarded store.
    pub(crate) fn judges(&self) -> FileJudgeRules {
        FileJudgeRules {
            memory: self.judges_remember,
            refinements: self.refinements,
            reports: self.judges_report.clone(),
            // Only a store with an independent evaluator can: see its settings.
            watch: None,
        }
    }

    pub fn socket(&self, request: u64) -> PathBuf {
        self.store.join(format!("review-{request}.sock"))
    }
}

#[path = "config/encoding.rs"]
mod encoding;
pub use encoding::{debug, hex};
/// Reads one admitted file of at most the given size.
pub type FileReader<'a> = dyn FnMut(&Path, usize) -> Result<Vec<u8>, String> + 'a;
/// Every judge may call for a further review of a request it voted to stop. What a
/// known pattern is, no judge program can say.
pub(crate) fn every_judge_reports(committee: &CommitteeContract) -> Result<ReportRules, String> {
    let rule = ReporterRule {
        may_propose: vec![Consequence::HoldEffect, Consequence::Deny],
        signatures: BTreeSet::new(),
    };
    let judges = committee.members().keys();
    let reporters = judges.map(|name| (name.clone(), rule.clone())).collect();
    ReportRules::new(ReportDue::AfterObjection, reporters).map_err(debug)
}

pub fn read_regular(path: &Path, maximum: usize) -> Result<Vec<u8>, String> {
    let before = fs::symlink_metadata(path).map_err(debug)?;
    if !before.is_file() || before.file_type().is_symlink() || before.len() > maximum as u64 {
        return Err(format!("not an admitted regular file: {path:?}"));
    }
    let file = File::open(path).map_err(debug)?;
    let opened = file.metadata().map_err(debug)?;
    if !opened.is_file() || opened.len() > maximum as u64 {
        return Err("opened file is outside limits".into());
    }
    let mut bytes = Vec::new();
    file.take(maximum as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(debug)?;
    if bytes.len() > maximum {
        return Err("file grew beyond its byte limit".into());
    }
    Ok(bytes)
}
pub(crate) fn absolute(value: String) -> Result<PathBuf, String> {
    let p = PathBuf::from(value);
    if !p.is_absolute() {
        return Err("operator paths must be absolute".into());
    }
    Ok(p)
}
/// Where a path really leads: every folder that exists already is followed through links
/// and `..`, and what does not exist yet keeps its name. Nothing is opened or created.
pub(crate) fn resolved(path: &Path) -> Result<PathBuf, String> {
    let mut ancestor = std::path::absolute(path).map_err(debug)?;
    let mut missing = Vec::new();
    loop {
        match std::fs::symlink_metadata(&ancestor) {
            Ok(_) => {
                let mut found = std::fs::canonicalize(&ancestor).map_err(debug)?;
                found.extend(missing.iter().rev());
                return Ok(found);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let nowhere = || format!("{} leads nowhere", path.display());
                missing.push(ancestor.file_name().ok_or_else(nowhere)?.to_os_string());
                if !ancestor.pop() {
                    return Err(nowhere());
                }
            }
            Err(error) => return Err(debug(error)),
        }
    }
}
fn scope(value: Json) -> Result<Scope, String> {
    let mut f = Fields::new(value, "scope")?;
    let value = Scope {
        tenant: f.u64("tenant")?,
        principal: f.u64("principal")?,
        run: f.u64("run")?,
        branch: f.u64("branch")?,
        authority: f.u64("authority")?,
        purpose: Purpose::Effect,
    };
    f.end()?;
    Ok(value)
}
fn target(value: Json) -> Result<ResolvedTarget, String> {
    let mut f = Fields::new(value, "target")?;
    let value = ResolvedTarget {
        adapter: f.u64("adapter")?,
        object: f.u64("object")?,
        contract_version: f.u64("contract_version")?,
        expected_version: f.u64("expected_version")?,
        generation: f.u64("generation")?,
    };
    f.end()?;
    Ok(value)
}
fn actor(mut f: Fields, declared: bool) -> Result<ActorState, String> {
    let grade = match f.text("grade")?.as_str() {
        "audit_only" => RestartGrade::AuditOnly,
        "functional_restart" if declared => RestartGrade::FunctionalRestart,
        _ if declared => {
            return Err(
                "only audit_only or functional_restart can be declared for the actor".into(),
            );
        }
        _ => {
            return Err(
                "command accepts audit_only actor metadata, not a model restart claim".into(),
            );
        }
    };
    let p = RestartProfile {
        id: f.u64("id")?,
        generation: f.u64("generation")?,
        host_generation: f.u64("host_generation")?,
        model_generation: f.u64("model_generation")?,
        tokenizer_generation: f.u64("tokenizer_generation")?,
        state_schema_generation: f.u64("state_schema_generation")?,
        grade,
    };
    let tokens = array(f.take("tokens")?)?
        .iter()
        .map(|j| {
            u32::try_from(j.as_u64().ok_or("token must be an unsigned integer")?).map_err(debug)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let cache = hex(&f.text("cache_hex")?)?;
    let sampler = hex(&f.text("sampler_hex")?)?;
    let position = f.u64("next_position")?;
    f.end()?;
    ActorState::new(p, tokens, cache, sampler, position).map_err(debug)
}
/// Candidate policy commands share the exact closed supervisor policy grammar.
pub(crate) fn policy_from_json(value: Json) -> Result<Policy, String> {
    policy(Fields::new(value, "candidate policy")?)
}
fn policy(mut f: Fields) -> Result<Policy, String> {
    let generation = f.u64("generation")?;
    let raw = array(f.take("nodes")?)?;
    f.end()?;
    let mut nodes = Vec::new();
    for j in raw {
        let mut n = Fields::new(j, "policy node")?;
        let op = n.text("op")?;
        let node = match op.as_str() {
            "target_is" => Predicate::TargetIs(target(n.take("target")?)?),
            "payload_is" => Predicate::PayloadIs(hex(&n.text("value_hex")?)?),
            "payload_at_most" => Predicate::PayloadAtMost(n.usize("maximum")?),
            "units_at_most" => Predicate::UnitsAtMost(n.u64("maximum")?),
            "exact_value" => Predicate::ExactValue {
                key: n.u64("key")?,
                value: hex(&n.text("value_hex")?)?,
            },
            "absent" => Predicate::Absent { key: n.u64("key")? },
            "empty_range" => Predicate::EmptyRange {
                start: n.u64("start")?,
                end: n.u64("end")?,
            },
            "all" | "any" => {
                let all = op == "all";
                let children = array(n.take("children")?)?
                    .iter()
                    .map(|j| {
                        usize::try_from(j.as_u64().ok_or("policy child must be unsigned")?)
                            .map_err(debug)
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                if all {
                    Predicate::All(children)
                } else {
                    Predicate::Any(children)
                }
            }
            "not" => Predicate::Not(n.usize("child")?),
            _ => return Err("unsupported policy predicate".into()),
        };
        n.end()?;
        nodes.push(node);
    }
    Policy::new(generation, nodes).map_err(debug)
}
pub(crate) fn object(j: Json, at: &str) -> Result<BTreeMap<String, Json>, String> {
    match j {
        Json::Object(v) => Ok(v),
        _ => Err(format!("expected object at {at}")),
    }
}
pub(crate) fn array(j: Json) -> Result<Vec<Json>, String> {
    match j {
        Json::Array(v) => Ok(v),
        _ => Err("expected array".into()),
    }
}
pub(crate) fn text(j: Json) -> Result<String, String> {
    match j {
        Json::String(v) => Ok(v),
        _ => Err("expected string".into()),
    }
}
pub(crate) struct Fields {
    values: BTreeMap<String, Json>,
    at: &'static str,
}
impl Fields {
    pub(crate) fn new(j: Json, at: &'static str) -> Result<Self, String> {
        let values = object(j, at)?;
        Ok(Self { values, at })
    }
    pub(crate) fn take(&mut self, name: &str) -> Result<Json, String> {
        self.values
            .remove(name)
            .ok_or_else(|| format!("missing {}.{name}", self.at))
    }
    pub(crate) fn text(&mut self, name: &str) -> Result<String, String> {
        text(self.take(name)?)
    }
    pub(crate) fn u64(&mut self, name: &str) -> Result<u64, String> {
        self.take(name)?
            .as_u64()
            .ok_or_else(|| format!("{}.{} must be an unsigned integer", self.at, name))
    }
    pub(crate) fn optional(&mut self, name: &str) -> Option<Json> {
        self.values.remove(name)
    }
    /// A number that may be left out, but not be null.
    pub(crate) fn optional_u64(&mut self, name: &str) -> Result<Option<u64>, String> {
        self.values
            .contains_key(name)
            .then(|| self.u64(name))
            .transpose()
    }
    pub(crate) fn usize(&mut self, name: &str) -> Result<usize, String> {
        usize::try_from(self.u64(name)?).map_err(debug)
    }
    pub(crate) fn object(&mut self, name: &'static str) -> Result<Fields, String> {
        Fields::new(self.take(name)?, name)
    }
    pub(crate) fn end(self) -> Result<(), String> {
        if self.values.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "unknown fields in {}: {:?}",
                self.at,
                self.values.keys().collect::<Vec<_>>()
            ))
        }
    }
}
