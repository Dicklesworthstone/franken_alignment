//! One exact source-to-sink observation for each complete cut.
use super::{Report, input::Cut};
use fa_reference::observation_algebra::Knowledge;
use fa_reference::product_frontier::ProjectionKey;
use fa_reference::standing_oversight::route::{RouteMonitor, RouteState};
use std::fmt::{self, Write};

pub(super) fn report(
    projection: ProjectionKey,
    source: u64,
    sink: u64,
    cuts: Vec<Cut>,
) -> Result<String, String> {
    let mut monitor = RouteMonitor::new(projection, source, sink, cuts[0].generations)
        .map_err(|e| format!("route: {e:?}"))?;
    let mut out = Report::default();
    let too_large = |_: fmt::Error| "report exceeds 4 MiB";
    writeln!(out, r#"{{"row":"profile","schema":"fa.standing-route-report/1","source_basis":"caller_declared","effect_authority":false,"source":{source},"sink":{sink},"projection":{{"source":{},"branch":{},"projection":{},"source_epoch":{}}}}}"#,
        projection.source, projection.branch, projection.projection, projection.source_epoch).map_err(too_large)?;
    for cut in cuts {
        let sequence = cut.sequence;
        let Knowledge::Known { value, .. } = monitor
            .observe_cut(
                sequence,
                cut.generations,
                &cut.deltas,
                cut.closed,
                cut.negative_closed,
            )
            .map_err(|e| format!("cut {sequence}: {e:?}"))?
        else {
            return Err(format!("cut {sequence}: unavailable"));
        };
        let (state, path) = match &value.state {
            RouteState::Ungated { witness } => ("ungated", witness.as_slice()),
            RouteState::Gated { baseline } => ("gated", baseline.as_slice()),
            RouteState::Disconnected => ("disconnected", &[][..]),
        };
        let g = value.generations;
        write!(out, r#"{{"row":"route","sequence":{sequence},"state":"{state}","generations":{{"model":{},"codec":{},"monitor":{},"policy":{},"calibration":{}}},"path":["#,
            g.model_generation, g.codec_generation, g.monitor_generation, g.policy_generation,
            g.calibration_generation).map_err(too_large)?;
        for (index, hop) in path.iter().enumerate() {
            if index != 0 {
                out.write_char(',').map_err(too_large)?;
            }
            write!(
                out,
                r#"{{"from":{},"to":{},"fact_id":{}}}"#,
                hop.from, hop.to, hop.fact_id
            )
            .map_err(too_large)?;
        }
        out.write_str("]}\n").map_err(too_large)?;
    }
    Ok(out.0)
}
