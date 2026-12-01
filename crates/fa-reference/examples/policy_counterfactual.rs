//! Offline reference-only payload and congress threshold experiments. No
//! controller construction, network, output-file mutation or effect dispatch.
#![forbid(unsafe_code)]

#[path = "supervise_publication/config/encoding.rs"]
mod encoding;
use encoding::{debug, hex};
#[path = "native_andon/assessment/wire.rs"]
mod wire;
use wire::{AssessmentRequest, MAX_ASSESSMENT_BYTES};
#[path = "supervise_publication/workflow/actor_service/evaluator/protocol/ack.rs"]
mod ack;
#[path = "policy_counterfactual/outcomes.rs"]
mod outcomes;

#[path = "policy_counterfactual/calibration.rs"]
mod calibration;
#[path = "policy_counterfactual/congress.rs"]
mod congress;
#[path = "policy_counterfactual/inputs.rs"]
mod inputs;

use fa_reference::action::MAX_PAYLOAD_BYTES;
use fa_reference::action::consequence::experiment::{
    Intervention, InterventionScope, PolicyExperiment,
};
use fa_reference::action::consequence::gate::containment::session::policy::controller::replay::{
    DecisionArchive, MAX_ARCHIVE_BYTES, ReviewAnchor,
};
use std::env;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

fn read_limit(reader: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let cap = u64::try_from(limit)
        .ok()
        .and_then(|value| value.checked_add(1))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid byte limit"))?;
    let mut bytes = Vec::new();
    reader.take(cap).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "input exceeds byte limit",
        ));
    }
    Ok(bytes)
}

fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|error| format!("open {path:?}: {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("metadata {path:?}: {error}"))?;
    if !metadata.is_file() {
        return Err(format!("not a regular file: {path:?}"));
    }
    read_limit(file, limit).map_err(|error| format!("read {path:?}: {error}"))
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os()
        .skip(1)
        .take(5 + 3 * congress::MAX_CASES)
        .collect();
    let mode = args.first().and_then(|arg| arg.to_str());
    if mode == Some("--calibrate-congress-thresholds") {
        let report = calibration::compare(&args[1..])?;
        return io::stdout()
            .lock()
            .write_all(report.as_bytes())
            .map_err(|error| error.to_string());
    }
    if mode == Some("--score-congress-thresholds")
        || (mode == Some("--congress-thresholds") && args.len() != 3)
    {
        let scored = mode == Some("--score-congress-thresholds");
        let report = congress::compare(&args[1..], scored)?;
        return io::stdout()
            .lock()
            .write_all(report.as_bytes())
            .map_err(|error| error.to_string());
    }
    if args.len() != 3 {
        return Err(
            concat!("usage: policy_counterfactual ANCHOR.bin ARCHIVE.bin REPLACEMENT_PAYLOAD",
                    " | --congress-thresholds CONFIG.json ANCHOR.bin ARCHIVE.bin [ANCHOR.bin ARCHIVE.bin ...]",
                    " | --score-congress-thresholds CONFIG.json DEPLOYMENT EVALUATOR ANCHOR.bin ARCHIVE.bin RECEIPT_OR_DASH [...]",
                    " | --calibrate-congress-thresholds PLAN.json").to_owned(),
        );
    }
    let report = compare_payload(&args)?;
    io::stdout()
        .lock()
        .write_all(report.as_bytes())
        .map_err(|error| error.to_string())
}

fn compare_payload(args: &[OsString]) -> Result<String, String> {
    if args.len() != 3 {
        return Err("expected ANCHOR.bin ARCHIVE.bin REPLACEMENT_PAYLOAD".into());
    }
    let mut remaining = congress::MAX_CORPUS_BYTES;
    let review =
        inputs::ReviewInput::read(Path::new(&args[0]), Path::new(&args[1]), &mut remaining)?;
    let payload = read_file(Path::new(&args[2]), MAX_PAYLOAD_BYTES)?;
    let anchor = review.anchor();
    let scope = InterventionScope::new(1, true, false, false, &[])
        .map_err(|error| format!("experiment scope: {error:?}"))?;
    let experiment = PolicyExperiment::from_archive(review.policy_archive(), anchor, scope)
        .map_err(|error| format!("verify independent anchor: {error:?}"))?;
    let report = experiment
        .run(&[Intervention::Payload(payload)])
        .map_err(|error| format!("counterfactual: {error:?}"))?;
    let mut output = String::new();
    writeln!(
        output,
        "profile=reference-policy-counterfactual/v1 permission=not_issued evidence_basis={} helper_judgments=retained_not_rerun",
        review.evidence_basis()
    )
    .expect("writing into String");
    writeln!(
        output,
        "attempt={} round={} policy_generation={} semantic_epoch={}",
        report.attempt(),
        report.round(),
        anchor.policy.generation(),
        anchor.snapshot_semantic_epoch
    )
    .expect("writing into String");
    writeln!(
        output,
        "baseline={:?} counterfactual={:?} empirical={:?} next={:?}",
        report.baseline(),
        report.counterfactual(),
        report.empirical_status(),
        report.next_requirement()
    )
    .expect("writing into String");
    for change in report.changes() {
        writeln!(
            output,
            "node={} baseline={:?} counterfactual={:?}",
            change.node, change.baseline, change.counterfactual
        )
        .expect("writing into String");
    }
    Ok(output)
}

fn main() -> ExitCode {
    match run() {
        // Success means the requested comparison completed, NOT approval.
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("policy_counterfactual: {error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn bounded_reader_accepts_exact_limit_and_refuses_one_more_byte() {
        assert_eq!(
            read_limit(Cursor::new([1, 2, 3]), 3).unwrap(),
            vec![1, 2, 3]
        );
        assert_eq!(
            read_limit(Cursor::new([1, 2, 3, 4]), 3).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(read_limit(Cursor::new([]), 0).unwrap(), Vec::<u8>::new());
        assert!(read_limit(Cursor::new([1]), 0).is_err());
    }

    #[test]
    fn read_failure_is_not_returned_as_a_complete_short_file() {
        struct Fails;
        impl Read for Fails {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "injected read refusal",
                ))
            }
        }
        assert_eq!(
            read_limit(Fails, 20).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }
}
