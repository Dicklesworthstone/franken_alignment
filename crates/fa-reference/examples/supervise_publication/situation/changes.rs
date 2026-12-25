//! Changes between two verified cuts, exported only after the full replay.
use super::{MAX_OUTPUT_BYTES, debug, render};
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::{
    FileSituationAttempt, FileSituationReplay, FileSituationReplayStatus,
    changes::{FileSituationChangesBasis, FileSituationChangesPage},
};
use fa_reference::action::consequence::oversight::actor::Knowledge;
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
    let mut output = Vec::new();
    let mut offset = 0;
    loop {
        checkpoint()?;
        let Knowledge::Known { value, basis } = report.page(offset, page_size).map_err(debug)?
        else {
            return Err("inconsistent native situation changes".into());
        };
        let bytes = render_page(&value, basis)?;
        if bytes.len() > MAX_OUTPUT_BYTES - output.len() {
            return Err("situation changes exceed the output allowance".into());
        }
        output.extend_from_slice(&bytes);
        if value.enumeration_complete {
            break;
        }
        offset += value.changes.len();
    }
    checkpoint()?;
    out.write_all(&output)
        .and_then(|()| out.flush())
        .map_err(debug)?;
    checkpoint()
}

pub(super) const MAX_PAGE_BYTES: usize = 2 * render::MAX_PAGE_BYTES + 1024;

// Shared by single-journal and fleet comparisons. Both endpoints retain their
// original basis, accounting and forecast evidence even with no changed attempt.
pub(super) fn render_page(
    page: &FileSituationChangesPage,
    basis: FileSituationChangesBasis,
) -> Result<Vec<u8>, String> {
    let before = render::basis(basis.before);
    let after = render::basis(basis.after);
    let before_summary = render::summary(page.before_summary);
    let after_summary = render::summary(page.after_summary);
    let (schema, forecasts) = if page.before_forecast.is_some() || page.after_forecast.is_some() {
        (
            "fa.publication-situation-changes/2",
            format!(
                ",\"forecasts\":{{\"before\":{},\"after\":{}}}",
                render::forecast_at_cut(page.before_forecast.as_ref()),
                render::forecast_at_cut(page.after_forecast.as_ref())
            ),
        )
    } else {
        ("fa.publication-situation-changes/1", String::new())
    };
    let endpoint = |row: Option<&FileSituationAttempt>| {
        row.map_or_else(|| "null".to_owned(), |row| render::attempt(row, true))
    };
    let rows: Vec<_> = page
        .changes
        .iter()
        .map(|row| {
            format!(
                "{{\"before\":{},\"after\":{}}}",
                endpoint(row.before.as_ref()),
                endpoint(row.after.as_ref())
            )
        })
        .collect();
    let line = format!(
        concat!(
            "{{\"schema\":\"{}\",\"operation\":\"situation\",",
            "\"historical\":true,\"current_eligibility\":\"not_observed\",",
            "\"knowledge\":{{\"state\":\"known\",\"basis\":{{\"before\":{},\"after\":{}}},",
            "\"value\":{{\"before_summary\":{},\"after_summary\":{}{},\"changed_attempts\":\"{}\",",
            "\"offset\":\"{}\",\"enumeration_complete\":{},\"changes\":[{}]}}}}}}\n"
        ),
        schema,
        before,
        after,
        before_summary,
        after_summary,
        forecasts,
        page.changed_attempts,
        page.offset,
        page.enumeration_complete,
        rows.join(",")
    );
    if line.len() > MAX_PAGE_BYTES {
        return Err("situation changes page exceeds the output allowance".into());
    }
    Ok(line.into_bytes())
}
