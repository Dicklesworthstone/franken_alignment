//! Strict input for signed fact batches in one declared projection.

use fa_reference::product_frontier::ProjectionKey;
use fa_reference::standing_oversight::{
    AntichainOverflowMode, BaseFact, BaseFactKind, MAX_DELTA_BATCH_LEN, MAX_SNAPSHOT_FACTS,
    SemanticGenerationVector, SignedFactDelta, StandingQueryFamily,
};
use fa_reference::strict_json::{self, Json, Limits};

pub(super) const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;
const MAX_CUTS: usize = 128;
const MAX_DELTAS: usize = 4096;

pub(super) enum ReplayInput {
    Supports(Replay),
    Route {
        projection: ProjectionKey,
        source: u64,
        sink: u64,
        cuts: Vec<Cut>,
    },
}

pub(super) struct Replay {
    pub projection: ProjectionKey,
    pub query: StandingQueryFamily,
    pub width: usize,
    pub overflow: AntichainOverflowMode,
    pub cuts: Vec<Cut>,
}

pub(super) struct Cut {
    pub sequence: u64,
    pub generations: SemanticGenerationVector,
    pub closed: bool,
    pub negative_closed: bool,
    pub deltas: Vec<SignedFactDelta>,
}

fn fields(value: &Json, count: usize) -> Result<(), String> {
    if value
        .as_object()
        .is_some_and(|object| object.len() == count)
    {
        Ok(())
    } else {
        Err(format!("expected object with exactly {count} fields"))
    }
}

fn field<'a>(value: &'a Json, key: &str) -> Result<&'a Json, String> {
    value.get(key).ok_or_else(|| format!("missing {key}"))
}

fn number(value: &Json, key: &str) -> Result<u64, String> {
    field(value, key)?
        .as_u64()
        .ok_or_else(|| format!("invalid unsigned integer {key}"))
}

fn flag(value: &Json, key: &str) -> Result<bool, String> {
    field(value, key)?
        .as_bool()
        .ok_or_else(|| format!("invalid boolean {key}"))
}

fn delta(value: &Json) -> Result<SignedFactDelta, String> {
    let tag = field(value, "kind")?.as_str();
    fields(
        value,
        if matches!(tag, Some("held_revision" | "helper_failure")) {
            6
        } else {
            5
        },
    )?;
    let fact_id = number(value, "id")?;
    let Json::Number(weight) = field(value, "weight")? else {
        return Err("weight must be a signed integer".into());
    };
    let weight = weight
        .lexeme()
        .parse::<i64>()
        .map_err(|_| "invalid i64 weight")?;
    use BaseFactKind as F;
    let kind = match tag {
        Some("edge") => F::AuthorityEdge {
            from: number(value, "from")?,
            to: number(value, "to")?,
        },
        Some("gate") => F::QualifiedGate {
            from: number(value, "from")?,
            to: number(value, "to")?,
        },
        Some("dependency") => F::ArtifactDependency {
            artifact: number(value, "artifact")?,
            dependency: number(value, "dependency")?,
        },
        Some("review") => F::ReviewedDependency {
            artifact: number(value, "artifact")?,
            dependency: number(value, "dependency")?,
        },
        Some("held") => F::HeldProposalDependency {
            proposal: number(value, "proposal")?,
            key: number(value, "key")?,
        },
        Some("held_revision") => F::HeldRevisionDependency {
            proposal: number(value, "proposal")?,
            key: number(value, "key")?,
            observed_revision: number(value, "observed_revision")?,
        },
        Some("invalidated") => F::InvalidatedKey {
            key: number(value, "key")?,
            revision: number(value, "revision")?,
        },
        Some("helper_failure") => F::HelperFailure {
            cohort: number(value, "cohort")?,
            helper: number(value, "helper")?,
            failure_id: number(value, "failure")?,
        },
        Some("cohort_failure") => F::CohortFailure {
            cohort: number(value, "cohort")?,
            failure_id: number(value, "failure")?,
        },
        _ => return Err("unknown fact kind".into()),
    };
    Ok(SignedFactDelta {
        fact: BaseFact { fact_id, kind },
        weight,
    })
}

fn cut(value: &Json, total: &mut usize) -> Result<Cut, String> {
    fields(value, 5)?;
    let g = field(value, "generations")?;
    fields(g, 5)?;
    let entries = field(value, "deltas")?
        .as_array()
        .ok_or("expected deltas array")?;
    *total += entries.len();
    if entries.len() > MAX_DELTA_BATCH_LEN || *total > MAX_DELTAS {
        return Err("delta count exceeds replay limit".into());
    }
    Ok(Cut {
        sequence: number(value, "sequence")?,
        closed: flag(value, "closed")?,
        negative_closed: flag(value, "negative_domain_closed")?,
        generations: SemanticGenerationVector {
            model_generation: number(g, "model")?,
            codec_generation: number(g, "codec")?,
            monitor_generation: number(g, "monitor")?,
            policy_generation: number(g, "policy")?,
            calibration_generation: number(g, "calibration")?,
        },
        deltas: entries.iter().map(delta).collect::<Result<_, _>>()?,
    })
}

pub(super) fn parse(bytes: &[u8]) -> Result<ReplayInput, String> {
    let value = strict_json::parse(
        bytes,
        Limits {
            max_bytes: MAX_INPUT_BYTES,
            max_depth: 8,
            max_items: 80_000,
            max_string_bytes: 128,
        },
    )
    .map_err(|err| err.to_string())?;
    let schema = field(&value, "schema")?.as_str();
    match schema {
        Some("fa.standing-replay/1") => fields(&value, 6)?,
        Some("fa.standing-route-replay/1") => fields(&value, 5)?,
        _ => return Err("unknown standing replay schema".into()),
    }
    let p = field(&value, "projection")?;
    fields(p, 4)?;
    let projection = ProjectionKey {
        source: number(p, "source")?,
        branch: number(p, "branch")?,
        projection: number(p, "projection")?,
        source_epoch: number(p, "source_epoch")?,
    };
    let cuts = field(&value, "cuts")?
        .as_array()
        .ok_or("expected cuts array")?;
    if cuts.is_empty() || cuts.len() > MAX_CUTS {
        return Err("expected 1..128 cuts".into());
    }
    let mut total = 0;
    let cuts = cuts
        .iter()
        .enumerate()
        .map(|(i, value)| cut(value, &mut total).map_err(|e| format!("cut {}: {e}", i + 1)))
        .collect::<Result<_, _>>()?;
    if schema == Some("fa.standing-route-replay/1") {
        return Ok(ReplayInput::Route {
            projection,
            source: number(&value, "source")?,
            sink: number(&value, "sink")?,
            cuts,
        });
    }
    let query = match field(&value, "query")?.as_str() {
        Some("ungated_sink") => StandingQueryFamily::UngatedSinkReachability,
        Some("unreviewed_dependency") => StandingQueryFamily::UnreviewedArtifactDependency,
        Some("invalidated_proposal") => StandingQueryFamily::InvalidatedHeldProposal,
        Some("cohort_failure") => StandingQueryFamily::SharedHelperFailureCohort,
        _ => return Err("unknown standing query".into()),
    };
    let overflow = match field(&value, "overflow")?.as_str() {
        Some("coarsen") => AntichainOverflowMode::ConservativeCoarsen,
        Some("spill") => AntichainOverflowMode::SpillToBatchRecompute,
        Some("refuse") => AntichainOverflowMode::FailClosed,
        _ => return Err("unknown support overflow mode".into()),
    };
    let width = usize::try_from(number(&value, "width")?).map_err(|_| "invalid width")?;
    if !(1..=MAX_SNAPSHOT_FACTS).contains(&width) {
        return Err("invalid width".into());
    }
    Ok(ReplayInput::Supports(Replay {
        projection,
        query,
        width,
        overflow,
        cuts,
    }))
}
