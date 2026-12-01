//! Changes between two verified cuts, exported only after the full replay.
use super::{MAX_OUTPUT_BYTES, debug, render};
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::{
    FileSituationAttempt, FileSituationReplay, FileSituationReplayStatus,
};
use std::io::Write;

pub(super) fn command(
    replay: FileSituationReplay,
    page_size: usize,
    out: &mut impl Write,
    checkpoint: &mut impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    let mut replay = replay.changes_since_anchor().map_err(debug)?;
    checkpoint()?;
    while replay.progress().status == FileSituationReplayStatus::Reading {
        replay.advance(1).map_err(debug)?;
        checkpoint()?;
    }
    let report = replay.finish().map_err(debug)?;
    checkpoint()?;
    let before = render::basis(report.before_basis);
    let after = render::basis(report.after_basis);
    let before_summary = render::summary(report.before_summary);
    let after_summary = render::summary(report.after_summary);
    let endpoint = |row: Option<&FileSituationAttempt>| {
        row.map_or_else(|| "null".to_owned(), |row| render::attempt(row, true))
    };
    let mut output = Vec::new();
    let mut offset = 0;
    let total = report.attempts.len();
    loop {
        checkpoint()?;
        let end = (offset + page_size).min(total);
        let rows: Vec<_> = report.attempts[offset..end].iter().map(|row| {
            format!("{{\"before\":{},\"after\":{}}}", endpoint(row.before.as_ref()), endpoint(row.after.as_ref()))
        }).collect();
        let line = format!(concat!(
            "{{\"schema\":\"fa.publication-situation-changes/1\",\"operation\":\"situation\",",
            "\"historical\":true,\"current_eligibility\":\"not_observed\",",
            "\"knowledge\":{{\"state\":\"known\",\"basis\":{{\"before\":{},\"after\":{}}},",
            "\"value\":{{\"before_summary\":{},\"after_summary\":{},\"changed_attempts\":\"{}\",",
            "\"offset\":\"{}\",\"enumeration_complete\":{},\"changes\":[{}]}}}}}}\n"),
            before, after, before_summary, after_summary, total, offset, end == total, rows.join(","));
        if line.len() > 2 * render::MAX_PAGE_BYTES + 1024 || line.len() > MAX_OUTPUT_BYTES - output.len() {
            return Err("situation changes exceed the output allowance".into());
        }
        output.extend_from_slice(line.as_bytes());
        if end == total { break; }
        offset = end;
    }
    checkpoint()?;
    out.write_all(&output).and_then(|()| out.flush()).map_err(debug)?;
    checkpoint()
}
