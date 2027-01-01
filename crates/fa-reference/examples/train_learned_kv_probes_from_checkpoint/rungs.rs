//! What smaller copies of the held-out states keep, and what each accepted probe still says
//! about them (`--codec-rungs`, H15). The held-out texts run once more for this, because the
//! campaign keeps only the last state of each.
use super::{Failure, Plan, invalid};
use fa_reference::action::consequence::activation::dimension::MAX_SAMPLE_ROWS;
use fa_reference::action::consequence::activation::dimension::rungs::{
    FullStates, MAX_RUNG_VALUES, Place, PlaceKept, Rung, RungBudget, RungReport,
};
use fa_reference::action::consequence::activation::probe::training::DataSplit;
use fa_reference::action::consequence::activation::probe::training::decoder::LabelledPrefix;
use fa_reference::action::consequence::activation::probe::training::decoder::kv::KvDecoderCampaign;
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, DecoderModel,
};
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::LearnedKvCodec;
use fa_reference::action::consequence::activation::tensor::kv::model::quantized::KvQuantization;
use std::collections::BTreeMap;
use std::io::{self, Write};

/// Bits of the fraction. 23 of them are the exact state, which has to keep everything.
const LEADING: [u8; 5] = [0, 4, 8, 16, 23];

fn held_out(plan: &Plan) -> impl Iterator<Item = &LabelledPrefix> {
    let cases = plan.cases.iter();
    cases.filter(|case| case.split == DataSplit::Evaluation)
}

fn needed(model: &DecoderModel, case: &LabelledPrefix) -> io::Result<u64> {
    let work = model.estimate(0, case.tokens.len());
    work.and_then(|work| work.scalar_products())
        .map_err(super::contract)
}

/// Checked before anything is trained or written.
pub(super) fn admit(plan: &Plan, model: &DecoderModel) -> io::Result<()> {
    let Some(allowed) = plan.codec_rungs else {
        return Ok(());
    };
    let mut products = 0_u64;
    for case in held_out(plan) {
        products = products.saturating_add(needed(model, case)?);
    }
    if products > allowed {
        return Err(invalid(format!(
            "--codec-rungs: the held-out texts need {products} products, and {allowed} are allowed"
        )));
    }
    let rows: usize = held_out(plan).map(|case| case.tokens.len()).sum();
    let values = rows.saturating_mul(model.cache_profile().values_per_token());
    if rows > MAX_SAMPLE_ROWS || values > MAX_RUNG_VALUES {
        return Err(invalid(format!(
            "--codec-rungs: {rows} held-out states with {values} values are too many"
        )));
    }
    Ok(())
}

pub(super) fn measure(
    plan: &Plan,
    model: &DecoderModel,
    codec: &LearnedKvCodec,
    campaign: &KvDecoderCampaign,
    output: &mut impl Write,
) -> Result<(), Failure> {
    if plan.codec_rungs.is_none() {
        return Ok(());
    }
    if !campaign.accepted() {
        writeln!(
            output,
            "{{\"kind\":\"codec_rungs_not_measured\",\"reason\":\"no complete set of probes was accepted\"}}"
        )?;
        return Ok(output.flush()?);
    }
    let mut texts = BTreeMap::new();
    for case in held_out(plan) {
        let budget = DecoderBudget {
            scalar_products: needed(model, case)?,
        };
        let run = model.recompute(case.origin.task, &case.tokens, budget);
        let image = run.and_then(|run| run.cache_image());
        texts.insert(case.origin.lineage, image.map_err(super::contract)?);
    }
    let probes = campaign.probes().map_err(super::contract)?;
    let probes: Vec<_> = probes.into_values().collect();
    let states =
        FullStates::new(&texts, &probes, RungBudget::default()).map_err(super::contract)?;
    let whole = KvQuantization::new(1, 1).map_err(super::contract)?;
    let mut rungs: Vec<_> = LEADING
        .iter()
        .map(|bits| ("leading_bits", usize::from(*bits), Rung::Leading(*bits)))
        .collect();
    rungs.push(("whole_numbers", 8, Rung::Quantized(whole)));
    let rank = codec.policy().rank();
    rungs.push(("learned_directions", rank, Rung::Learned(codec.clone())));
    for (name, size, rung) in &rungs {
        let report = states.stored_as(rung).map_err(super::contract)?;
        for (place, kept) in &report.places {
            line(output, (name, *size), &report, *place, kept)?;
        }
    }
    writeln!(
        output,
        "{{\"kind\":\"codec_rungs_complete\",\"rungs\":{},\"places\":{},\"permission\":\"not_issued\"}}",
        rungs.len(),
        probes.len()
    )?;
    Ok(output.flush()?)
}

/// An accepted campaign has exactly one probe for each place.
fn line(
    output: &mut impl Write,
    (rung, size): (&str, usize),
    report: &RungReport,
    place: Place,
    kept: &PlaceKept,
) -> io::Result<()> {
    let [probe] = kept.probes.as_slice() else {
        return Err(invalid("a place without exactly one accepted probe"));
    };
    let number = |value: Option<f64>| value.map_or("null".to_owned(), |kept| format!("{kept:.6}"));
    let spread: Vec<_> = kept.spread_kept.iter().map(|kept| number(*kept)).collect();
    let proven = probe
        .proven
        .map_or("null".to_owned(), |rows| rows.to_string());
    let side = match place.side {
        KvSide::Key => "key",
        KvSide::Value => "value",
    };
    writeln!(
        output,
        "{{\"kind\":\"codec_rung\",\"rung\":\"{rung}\",\"size\":{size},\"layer\":{},\"side\":\"{side}\",\"bits_per_value\":{:.3},\"texts\":{},\"states\":{},\"spread_kept\":[{}],\"probe\":{},\"alarms\":{},\"quiet\":{},\"alarms_lost\":{},\"alarms_added\":{},\"texts_changed\":{},\"proven\":{proven},\"outside\":{}}}",
        place.layer,
        kept.bits_per_value,
        report.texts,
        report.rows,
        spread.join(","),
        probe.probe.id,
        probe.alarms,
        probe.quiet,
        probe.alarms_lost,
        probe.alarms_added,
        probe.texts_changed,
        number(probe.outside)
    )
}
