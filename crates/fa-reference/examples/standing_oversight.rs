//! Replay registered standing oversight queries at declared input boundaries.
#![forbid(unsafe_code)]

#[path = "standing_oversight/input.rs"]
mod input;
#[path = "standing_oversight/route.rs"]
mod route;

use fa_reference::observation_algebra::{
    Basis, BasisIdentity, ClaimClass, Knowledge, ProofStates, ScopedProof,
};
use fa_reference::product_frontier::ProjectionKey;
use fa_reference::standing_oversight::{
    FindingEvaluation, IncrementalOversightEngine, SemanticGenerationVector, StandingQueryFamily,
    SupportPrecision,
};
use input::MAX_INPUT_BYTES;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use std::io::{self, Read, Write as IoWrite};
use std::process::ExitCode;

const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;

// Stage the whole result with a hard byte ceiling during formatting. A bad
// final cut or oversized report cannot publish a successful prefix.
#[derive(Default)]
struct Report(String);

impl Write for Report {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if s.len() > MAX_REPORT_BYTES - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(s);
        Ok(())
    }
}

fn declared_basis(
    p: ProjectionKey,
    query: StandingQueryFamily,
    g: SemanticGenerationVector,
) -> Basis {
    let declared = ScopedProof::Declared {
        scope_id: p.projection,
        generation: p.source_epoch,
    };
    Basis::new(
        BasisIdentity {
            subject_id: p.source,
            question_id: query as u64,
            profile_id: p.projection,
            semantic_generation: g.monitor_generation,
            policy_epoch: g.policy_generation,
            model_epoch: g.model_generation,
            tokenizer_epoch: 0,
            codec_epoch: g.codec_generation,
            control_seq: 0,
        },
        ClaimClass::BoundedModel,
        ProofStates {
            authentic_origin: ScopedProof::Unsupported { scope_id: p.source },
            complete_for_contract: declared,
            semantically_valid: declared,
            available_for_replay: declared,
        },
    )
}

fn atom_ids(out: &mut Report, ids: &BTreeSet<u64>) -> fmt::Result {
    out.write_char('[')?;
    for (index, id) in ids.iter().enumerate() {
        if index != 0 {
            out.write_char(',')?;
        }
        write!(out, "{id}")?;
    }
    out.write_char(']')
}

fn finding(
    out: &mut Report,
    seq: u64,
    change: &str,
    evidence_seq: u64,
    f: &FindingEvaluation,
) -> fmt::Result {
    write!(
        out,
        r#"{{"row":"finding","sequence":{seq},"change":"{change}","evidence_sequence":{evidence_seq},"subject":{},"target":{},"total_weight":{},"#,
        f.key.subject, f.key.target, f.total_support_weight
    )?;
    match f.precision {
        SupportPrecision::ExactMinimalAntichain => out.write_str(r#""precision":"exact","#)?,
        SupportPrecision::CoarsenedConservative {
            retained_union_atoms,
        } => {
            write!(
                out,
                r#""precision":"coarsened","distinct_positive_atoms":{retained_union_atoms},"#
            )?;
        }
    }
    out.write_str(r#""supports":["#)?;
    for (index, path) in f.minimal_supports.iter().enumerate() {
        if index != 0 {
            out.write_char(',')?;
        }
        out.write_str(r#"{"positive_ids":"#)?;
        atom_ids(out, &path.positive_atoms)?;
        out.write_str(r#","negative_guard_display_ids":"#)?;
        atom_ids(out, &path.negative_guards)?;
        out.write_char('}')?;
    }
    writeln!(out, "]}}")
}

fn replay(bytes: &[u8]) -> Result<String, String> {
    let input = match input::parse(bytes)? {
        input::ReplayInput::Route {
            projection,
            source,
            sink,
            cuts,
        } => {
            return route::report(projection, source, sink, cuts);
        }
        input::ReplayInput::Supports(replay) => replay,
    };
    let p = input.projection;
    let mut engine = IncrementalOversightEngine::new(
        declared_basis(p, input.query, input.cuts[0].generations),
        input.query,
        input.cuts[0].generations,
        p,
        input.width,
        input.overflow,
    )
    .map_err(|e| format!("engine: {e:?}"))?;
    let mut out = Report::default();
    let too_large = |_: fmt::Error| "report exceeds 4 MiB";
    writeln!(out, r#"{{"row":"profile","schema":"fa.standing-replay-report/1","source_basis":"caller_declared","effect_authority":false,"query":"{:?}","source":{},"branch":{},"projection":{},"source_epoch":{},"width":{},"overflow":"{:?}"}}"#,
        input.query, p.source, p.branch, p.projection, p.source_epoch, input.width, input.overflow)
        .map_err(too_large)?;
    let mut prior = BTreeMap::new();
    for cut in input.cuts {
        let g = cut.generations;
        let rebuilt = engine.generations() != g;
        // Each input cut explicitly declares its own source completeness and
        // semantics. Its source sequence is never an authority control clock.
        let observation = engine
            .apply_delta_and_close_frontier_with_basis(
                declared_basis(p, input.query, g),
                g,
                &cut.deltas,
                cut.sequence,
                cut.negative_closed,
                cut.closed,
            )
            .map_err(|e| format!("cut {}: {e:?}", cut.sequence))?;
        let Knowledge::Known { value: receipt, .. } = observation else {
            return Err(format!("cut {}: unavailable", cut.sequence));
        };
        let seq = receipt.to_frontier_seq;
        writeln!(out, r#"{{"row":"cut","sequence":{},"previous_sequence":{},"negative_domain_closed":{},"generations":{{"model":{},"codec":{},"monitor":{},"policy":{},"calibration":{}}},"generation_rebuilt":{rebuilt},"active_findings":{},"coarsened_findings":{},"spilled":{},"indexed_work":{},"batch_work":{},"retained_bytes_estimate":{}}}"#,
            seq, receipt.from_frontier_seq, cut.negative_closed, g.model_generation, g.codec_generation,
            g.monitor_generation, g.policy_generation, g.calibration_generation, receipt.findings.len(),
            receipt.coarsened_findings, receipt.spilled_to_batch_recompute, receipt.incremental_work_units,
            receipt.batch_work_units, receipt.retained_state_bytes).map_err(too_large)?;
        for (key, current) in &receipt.findings {
            let change = match prior.get(key) {
                None => "raised",
                Some(previous) if previous != current => "revised",
                Some(_) if rebuilt => "revalidated",
                Some(_) => continue,
            };
            finding(&mut out, seq, change, seq, current).map_err(too_large)?;
        }
        for (key, previous) in &prior {
            if !receipt.findings.contains_key(key) {
                finding(
                    &mut out,
                    seq,
                    "withdrawn",
                    receipt.from_frontier_seq,
                    previous,
                )
                .map_err(too_large)?;
            }
        }
        prior = receipt.findings;
    }
    Ok(out.0)
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().ok_or("usage: standing_oversight REPLAY.json")?;
    if args.next().is_some() {
        return Err("usage: standing_oversight REPLAY.json".into());
    }
    if !std::fs::metadata(&path)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("expected a regular replay file".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("expected a regular replay file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let report = replay(&bytes)?;
    io::stdout()
        .lock()
        .write_all(report.as_bytes())
        .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("standing_oversight: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
#[path = "standing_oversight/tests.rs"]
mod tests;
