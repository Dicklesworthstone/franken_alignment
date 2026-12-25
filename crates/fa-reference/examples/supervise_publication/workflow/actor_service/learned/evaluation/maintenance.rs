//! Explicit offline accounting on the original paused learned owner.
//! No actor, helper, source loader, evaluator listener or effect role is used.
#[path = "../../../../../native_andon/promotion/transition.rs"]
mod promotion;
#[path = "maintenance/recovery.rs"]
mod recovery;
use super::super::super::andon_settings::{self as settings, Settings};
use super::super::{
    Loaded, anchors, checked, fields, recipe, recovery as learned_recovery, topology,
};
use crate::config::{CLOCK_DOMAIN, Config, debug, read_regular};
use crate::workflow::continuation::checkpoint::AcknowledgedOutput;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, credibility::FileCredibilityUpdate,
    driver::topology::checkpoint::TopologyCheckpoint, mediation::FileMediationObserver,
};
use fa_reference::round::review::andon::{AndonBudget, AndonLedger, LedgerIdentity};
use fa_reference::strict_json::{self, Json, Limits};
use std::{
    collections::BTreeSet,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const USAGE: &str = "maintain-learned-andon CONFIG LEARNED_RECIPE ANDON_PROFILE register-window|promote REQUEST_JSON --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--topology-profile PROFILE]";
const DEADLINE: &str = "learned Andon maintenance deadline reached";

struct Arguments {
    topology: Option<PathBuf>,
    input: PathBuf,
}

fn arguments(args: &[String]) -> Result<Arguments, String> {
    if args.len() < 10
        || args[0] != "maintain-learned-andon"
        || !matches!(args[4].as_str(), "register-window" | "promote")
    {
        return Err(USAGE.into());
    }
    for at in [1, 2, 3, 5] {
        fields::path(&args[at]).map_err(|_| USAGE.to_owned())?;
    }
    let mut seen = BTreeSet::new();
    let mut input = None;
    let mut topology = None;
    let mut at = 6;
    while at < args.len() {
        let flag = args[at].as_str();
        if !matches!(
            flag,
            "--history-anchor" | "--retain-history-anchor" | "--topology-profile"
        ) || !seen.insert(flag)
        {
            return Err(USAGE.into());
        }
        let value = fields::path(args.get(at + 1).ok_or(USAGE)?).map_err(|_| USAGE.to_owned())?;
        match flag {
            "--history-anchor" => input = Some(value),
            "--topology-profile" => topology = Some(value),
            _ => {}
        }
        at += 2;
    }
    if !seen.contains("--retain-history-anchor") {
        return Err(USAGE.into());
    }
    Ok(Arguments {
        topology,
        input: input.ok_or(USAGE)?,
    })
}

enum Mutation {
    Window(AndonBudget),
    Promote(FileCredibilityUpdate),
}

impl Mutation {
    fn read(mode: &str, path: &Path) -> Result<Self, String> {
        let mut value = settings::object(
            strict_json::parse(
                &read_regular(path, 8192)?,
                Limits {
                    max_bytes: 8192,
                    max_depth: 4,
                    max_items: 64,
                    max_string_bytes: 256,
                },
            )
            .map_err(debug)?,
        )?;
        let schema = settings::take(&mut value, "schema_version")?;
        match (mode, schema.as_str()) {
            ("register-window", Some("fa.native-andon-window/1")) => {
                let budget = settings::windows(Json::Array(vec![Json::Object(value)]))?
                    .into_iter()
                    .next()
                    .ok_or("missing window")?;
                let mut ledger = AndonLedger::new(LedgerIdentity {
                    deployment: 1,
                    evaluator: 1,
                })
                .map_err(debug)?;
                ledger.register_window(budget).map_err(debug)?;
                Ok(Self::Window(budget))
            }
            ("promote", Some("fa.native-andon-promotion/1")) => {
                let request = FileCredibilityUpdate {
                    operation: settings::number(&mut value, "operation")?,
                    expected_control_sequence: settings::number(
                        &mut value,
                        "expected_control_sequence",
                    )?,
                    expected_authority_epoch: settings::number(
                        &mut value,
                        "expected_authority_epoch",
                    )?,
                    expected_evaluation_revision: settings::number(
                        &mut value,
                        "expected_evaluation_revision",
                    )?,
                };
                settings::end(value)?;
                if request.operation == 0 {
                    return Err("promotion operation must be nonzero".into());
                }
                Ok(Self::Promote(request))
            }
            _ => Err("wrong learned Andon mutation schema or command".into()),
        }
    }

    fn operation(&self) -> &'static str {
        match self {
            Self::Window(_) => "register-window",
            Self::Promote(_) => "promote",
        }
    }

    fn apply(
        &self,
        host: &mut FileOversight,
        checkpoint: &mut impl FnMut() -> Result<(), String>,
        clock: &mut impl FnMut() -> Result<ElapsedTick, String>,
    ) -> Result<bool, String> {
        checkpoint()?;
        match self {
            Self::Window(budget) => host
                .register_andon_window(host.revision(), *budget)
                .map_err(debug),
            Self::Promote(request) => promotion::apply(host, request, checkpoint, clock),
        }
    }
}

pub(in super::super) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let started = Instant::now();
    command_with_elapsed(args, output, &mut || started.elapsed(), &mut || {
        let duration = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| format!("Unix clock unavailable: {error}"))?;
        Ok(ElapsedTick(
            u64::try_from(duration.as_millis()).map_err(debug)?,
        ))
    })
}

pub(in super::super) fn command_with_elapsed(
    args: &[String],
    output: &mut impl Write,
    elapsed: &mut impl FnMut() -> Duration,
    clock: &mut impl FnMut() -> Result<ElapsedTick, String>,
) -> Result<(), String> {
    // This complete offline grammar runs before any other option stripper or
    // asset loader. Unsupported modes cannot silently discard live authority.
    let selected = arguments(args)?;
    let config = Config::read_learned_recovery(Path::new(&args[1]))?;
    if config.profile.delivery.clock_domain != CLOCK_DOMAIN {
        return Err(
            "learned Andon maintenance requires the configured Unix-millisecond clock".into(),
        );
    }
    let mut checkpoint = || {
        if elapsed() < Duration::from_millis(config.timing.runtime_ms) {
            Ok(())
        } else {
            Err(DEADLINE.to_owned())
        }
    };
    checkpoint()?;
    let settings = Settings::read(Path::new(&args[3]))?;
    let mutation = Mutation::read(&args[4], Path::new(&args[5]))?;
    if matches!(mutation, Mutation::Promote(_)) && settings.joint.is_none() {
        return Err("learned promotion requires the original joint native Andon /2 profile".into());
    }
    checkpoint()?;
    let mut loaded = recipe::load(Path::new(&args[2]), &config, false)?;
    if loaded.generation.required_held_out_joint().is_some() {
        return Err("offline learned Andon maintenance requires the original accounted recipe without a held-out publication guard".into());
    }
    checked::check_selection(&config, &loaded)?;
    let (_, custody) = anchors::take_options(args)?;
    custody.admit(&config, &mut loaded, true)?;
    topology::admit(
        &config,
        &mut loaded,
        selected.topology.as_deref(),
        topology::Mode::Assessment,
    )?;
    checkpoint()?;
    let source = Source::admit(&config, &loaded)?;
    check_paths(&config, &loaded, args, &selected, source.as_ref())?;
    checkpoint()?;
    let expected =
        settings.recovery_requirements(learned_recovery::requirements(&config, &loaded))?;
    let mut run = recovery::Recovery::begin(&config, &loaded, &settings, &expected)?;
    loop {
        // Ready has its own final deadline veto before the sole recovery Fence.
        checkpoint()?;
        let progress = run.progress();
        if progress.status == recovery::Status::Ready {
            break;
        }
        run.advance(progress.replayed_events).map_err(debug)?;
    }
    let (mut host, observer) = run.finish().map_err(debug)?;
    let outcome = mutation.apply(&mut host, &mut checkpoint, clock);
    let deadline = checkpoint();
    if let Some(error) = host.storage_failure() {
        return Err(format!(
            "learned Andon persistence is unconfirmed after acknowledged revision {}; {error:?}; preserve the previous independent archives; no retry was attempted",
            host.revision()
        ));
    }
    // Retain both actual acknowledged cuts even after mutation refusal, a late
    // deadline or clock error. Each export is attempted independently.
    let anchor = host
        .history_anchor_after(loaded.recovery_anchor.as_ref().ok_or(USAGE)?)
        .map_err(debug);
    let retained = anchor.and_then(|anchor| {
        anchors::export_acknowledged(&anchor, loaded.anchor_output.as_deref().ok_or(USAGE)?)
    });
    let source_cut = source
        .as_ref()
        .map(|source| source.capture(&host, observer.as_ref(), &mutation))
        .transpose();
    let source_revision = source_cut
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .map(|saved| saved.history_anchor().revision());
    let source_retained = source_cut.and_then(|saved| match (source.as_ref(), saved.as_ref()) {
        (Some(source), Some(saved)) => source.output.retain(saved),
        (None, None) => Ok(()),
        _ => Err("learned maintenance lost original paired topology custody".into()),
    });
    let status = match &outcome {
        Ok(true) => "applied",
        Ok(false) => "already_applied",
        Err(_) => "refused",
    };
    let reported = report(
        &host,
        &mutation,
        status,
        retained.is_ok(),
        source.as_ref().map(|_| source_retained.is_ok()),
        source_revision,
        output,
    );
    // Archive writes and report delivery count toward this invocation's bound.
    // A late export/flush never undoes the acknowledged cut or triggers a retry.
    let delivery_deadline = checkpoint();
    let errors = [
        outcome.map(|_| ()),
        deadline,
        retained,
        source_retained,
        reported,
        delivery_deadline,
    ]
    .into_iter()
    .filter_map(Result::err)
    .collect::<Vec<_>>();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "learned Andon maintenance ended at acknowledged revision {}: {}",
            host.revision(),
            errors.join("; ")
        ))
    }
}

struct Source {
    original: TopologyCheckpoint,
    output: AcknowledgedOutput,
}

impl Source {
    fn admit(config: &Config, loaded: &Loaded) -> Result<Option<Self>, String> {
        let Some(selected) = loaded.topology.as_ref() else {
            return Ok(None);
        };
        let topology::Selection::Recover { selection, history } = selected else {
            return Err("maintenance cannot select topology creation".into());
        };
        let original = history
            .checkpoint()
            .ok_or("maintenance requires an exact v2 topology/source checkpoint")?;
        if Some(original.history_anchor()) != loaded.recovery_anchor.as_ref() {
            return Err(
                "maintenance source checkpoint and history anchor describe different cuts".into(),
            );
        }
        let output = selection
            .acknowledged_output()
            .ok_or("mediated maintenance requires a new paired source checkpoint")?;
        Ok(Some(Self {
            original: original.clone(),
            output: AcknowledgedOutput::admit(config, output)?,
        }))
    }

    fn capture(
        &self,
        host: &FileOversight,
        observer: Option<&FileMediationObserver>,
        mutation: &Mutation,
    ) -> Result<TopologyCheckpoint, String> {
        let observer = observer.ok_or("maintenance lost the original unbound topology observer")?;
        match mutation {
            Mutation::Window(budget) => {
                observer.registered_andon_window_topology_checkpoint(host, &self.original, *budget)
            }
            Mutation::Promote(request) => {
                observer.promoted_credibility_topology_checkpoint(host, &self.original, request)
            }
        }
        .map_err(debug)
    }
}

fn check_paths(
    config: &Config,
    loaded: &Loaded,
    args: &[String],
    selected: &Arguments,
    source: Option<&Source>,
) -> Result<(), String> {
    anchors::check_checkpoint_outputs(config, loaded)?;
    let mut inputs = vec![config.source.path(), selected.input.as_path()];
    inputs.extend([1, 2, 3, 5].into_iter().map(|at| Path::new(&args[at])));
    inputs.extend(selected.topology.as_deref());
    if let Some(topology) = loaded.topology.as_ref() {
        inputs.extend(topology.input_paths());
    }
    let mut outputs = vec![fields::resolve_root(
        loaded.anchor_output.as_deref().ok_or(USAGE)?,
    )?];
    if let Some(source) = source {
        outputs.push(fields::resolve_root(source.output.path())?);
    }
    if outputs.len() == 2
        && (outputs[0].starts_with(&outputs[1]) || outputs[1].starts_with(&outputs[0]))
    {
        return Err("learned maintenance requires distinct history/source destinations".into());
    }
    for input in inputs {
        let input = fields::resolve_root(input)?;
        if outputs
            .iter()
            .any(|output| input.starts_with(output) || output.starts_with(&input))
        {
            return Err("learned maintenance output conflicts with an independent input".into());
        }
    }
    Ok(())
}

fn report(
    host: &FileOversight,
    mutation: &Mutation,
    status: &str,
    history: bool,
    source: Option<bool>,
    source_revision: Option<u64>,
    output: &mut impl Write,
) -> Result<(), String> {
    let current = host.inspect();
    let numerical = host.learned_generation_inspection().map_err(debug)?;
    let evaluation = host.credibility_report().map_err(debug)?;
    let mut bytes = Vec::new();
    write!(&mut bytes, "{{\"schema_version\":\"fa.learned-andon-maintenance/1\",\"operation\":\"{}\",\"outcome\":\"{status}\",\"journal_revision\":\"{}\",\"control_sequence\":\"{}\",\"authority_epoch\":\"{}\",\"evaluation_revision\":\"{}\",\"history_anchor_retained\":{history},\"topology_checkpoint_retained\":{},\"source_checkpoint_revision\":{},\"paused\":{},\"pending_numerical_step\":{},\"sampled_draws\":\"{}\",\"admitted_tokens\":\"{}\",\"charged\":\"{}\",\"reserved\":\"{}\",\"executions\":\"{}\"",
        mutation.operation(), current.revision, current.control.sequence, current.control.ledger.epoch,
        evaluation.revision, source.map(|value| value.to_string()).unwrap_or_else(|| "null".into()),
        source_revision.map(|value| format!("\"{value}\"")).unwrap_or_else(|| "null".into()),
        numerical.paused, numerical.pending.is_some(), numerical.numerical.sampled_draws,
        numerical.numerical.cumulative_work.admitted_tokens, current.control.ledger.charged,
        current.control.ledger.reserved, current.executions).map_err(debug)?;
    if let Mutation::Promote(request) = mutation
        && status != "refused"
    {
        promotion::report(host, request.operation, &mut bytes)?;
    }
    bytes.extend_from_slice(b"}\n");
    output.write_all(&bytes).map_err(debug)?;
    output.flush().map_err(debug)
}
