//! Measures every stored head of given texts next to a shuffled copy of its own states, and
//! prints one line for each. Two commands share this: one runs a model itself, and one reads
//! the states that another program wrote.
use fa_reference::Error;
use fa_reference::action::consequence::activation::dimension::{
    DimensionBudget, DimensionEstimate, NEIGHBOUR_ASSUMPTIONS, SPREAD_ASSUMPTIONS, StateSample,
};
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::ModelKvImage;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::GroupKey;
use std::collections::BTreeMap;
use std::io::{self, Write};

const SEED: u64 = 1;

fn refused(error: Error) -> io::Error {
    let message = format!("numerical refusal: {error:?}");
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn number(estimate: DimensionEstimate) -> String {
    let interval = estimate.interval.map_or("null".to_owned(), |[low, high]| {
        format!("[{low:.3},{high:.3}]")
    });
    format!(
        "{{\"value\":{:.3},\"interval\":{interval}}}",
        estimate.value
    )
}

/// If every state has an exact copy in another text, no neighbour says anything.
/// That is an answer about this head, and the others are still measured.
fn said(sample: &StateSample) -> Result<String, Error> {
    match sample.measure(DimensionBudget::default()) {
        Ok(report) => Ok(format!(
            "{{\"spread\":{},\"neighbours\":{},\"repeated_rows\":{}}}",
            number(report.spread),
            number(report.neighbours),
            report.repeated_rows
        )),
        Err(Error::Incomplete) => Ok("\"too few different states\"".to_owned()),
        Err(error) => Err(error),
    }
}

pub fn measure(states: &BTreeMap<u64, ModelKvImage>, output: &mut impl Write) -> io::Result<()> {
    let first = states.values().next().ok_or(Error::InvalidInput);
    let profile = first.map_err(refused)?.profile();
    let rows: usize = states.values().map(ModelKvImage::len).sum();
    writeln!(
        output,
        "{{\"kind\":\"start\",\"schema\":\"fa.state-dimensions/1\",\"texts\":{},\"rows\":{},\"shuffle_seed\":{SEED},\"spread_assumes\":\"{SPREAD_ASSUMPTIONS}\",\"neighbours_assume\":\"{NEIGHBOUR_ASSUMPTIONS}\"}}",
        states.len(),
        rows
    )?;
    let mut heads = 0;
    for (layer, contract) in profile.layers() {
        for (side, name, tensor) in [
            (KvSide::Key, "key", contract.keys()),
            (KvSide::Value, "value", contract.values()),
        ] {
            for head in 0..tensor.heads() {
                let group = GroupKey {
                    layer: *layer,
                    side,
                    head,
                };
                let sample = StateSample::from_cache(states, group, DimensionBudget::default())
                    .map_err(refused)?;
                let shuffled = sample.shuffled(SEED).map_err(refused)?;
                writeln!(
                    output,
                    "{{\"kind\":\"head\",\"layer\":{layer},\"side\":\"{name}\",\"head\":{head},\"width\":{},\"measured\":{},\"shuffled\":{}}}",
                    tensor.channels(),
                    said(&sample).map_err(refused)?,
                    said(&shuffled).map_err(refused)?
                )?;
                output.flush()?;
                heads += 1;
            }
        }
    }
    writeln!(
        output,
        "{{\"kind\":\"complete\",\"heads\":{heads},\"permission\":\"not_issued\"}}"
    )?;
    output.flush()
}
