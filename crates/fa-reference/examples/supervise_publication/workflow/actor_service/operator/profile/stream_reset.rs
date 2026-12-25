//! One host-selected quiet generation opportunity and independently finite reset work.
//! Reading Next cannot select or renew this opportunity.
use super::{Fields, Json, debug};
use fa_reference::action::consequence::{
    activation::{
        monitor::learned::{LearnedMonitorBudget, model::LearnedAuditPreparationBudget},
        probe::learned::CheckedKvBudget,
        tensor::kv::{
            decoder::{
                DecoderBudget, MAX_DECODER_PRODUCTS,
                monitoring::{LearnedDecoderAllowance, restart::KvRestartBudget},
                sampling::monitored::MAX_GENERATION_TOKENS,
            },
            model::{MAX_MODEL_KV_VALUES, learned::CompressionBudget},
        },
    },
    delivery::persistent::requests::actor::{
        FileStreamResetBudget, MAX_STREAM_RESET_QUERIES, MAX_STREAM_RESET_REPLAY_EVENTS,
    },
};

#[derive(Clone, Debug)]
pub(crate) struct StreamResetSettings {
    pub(crate) checkpoint: u64,
    pub(crate) pause_after_sampled_draws: u64,
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) max_replay_events: usize,
    pub(crate) numerical_replay_events: usize,
    pub(crate) max_reset_budget: FileStreamResetBudget,
    authority: String,
}

impl StreamResetSettings {
    pub(super) fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            checkpoint: fields.number("checkpoint")?,
            pause_after_sampled_draws: fields.number("pause_after_sampled_draws")?,
            queries: size(&mut fields, "queries")?,
            operations: size(&mut fields, "operations")?,
            max_replay_events: size(&mut fields, "max_replay_events")?,
            numerical_replay_events: size(&mut fields, "numerical_replay_events")?,
            max_reset_budget: budget(fields.take("max_reset_budget")?)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let (prefixes, authority, valid_budget) = match self.max_reset_budget {
            FileStreamResetBudget::Learned(budget) => (
                2,
                "reset_original_learned_stream",
                budget.cache_values > 0 && budget.cache_values <= MAX_MODEL_KV_VALUES,
            ),
            FileStreamResetBudget::Native(budget) => (
                1,
                "reset_original_native_stream",
                budget.scalar_products > 0 && budget.scalar_products <= MAX_DECODER_PRODUCTS,
            ),
        };
        if self.checkpoint == 0
            || self.pause_after_sampled_draws > MAX_GENERATION_TOKENS as u64
            || self.queries == 0
            || self.queries > MAX_STREAM_RESET_QUERIES
            || self.operations != 1
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_STREAM_RESET_REPLAY_EVENTS
            || self.numerical_replay_events == 0
            || self
                .max_replay_events
                .checked_mul(prefixes)
                .is_none_or(|maximum| self.numerical_replay_events != maximum)
            || !valid_budget
            || self.authority != authority
        {
            return Err("stream_reset requires one explicit original checkpoint opportunity, one operation, its backend authority and finite independent replay and restart allowances".into());
        }
        Ok(())
    }

    pub(crate) fn is_native(&self) -> bool {
        matches!(self.max_reset_budget, FileStreamResetBudget::Native(_))
    }
}

fn size(fields: &mut Fields, name: &str) -> Result<usize, String> {
    usize::try_from(fields.number(name)?).map_err(debug)
}

fn budget(value: Json) -> Result<FileStreamResetBudget, String> {
    let mut budget = Fields::new(value)?;
    if let Some(backend) = budget.optional("backend") {
        if backend.as_str() != Some("native_decoder") {
            return Err("native stream reset requires backend native_decoder".into());
        }
        let scalar_products = budget.number("scalar_products")?;
        budget.end()?;
        return Ok(FileStreamResetBudget::Native(DecoderBudget {
            scalar_products,
        }));
    }
    let cache_values = size(&mut budget, "cache_values")?;
    let mut audit = Fields::new(budget.take("audit")?)?;
    let mut preparation = Fields::new(audit.take("preparation")?)?;
    let mut compression = Fields::new(preparation.take("compression")?)?;
    let compression_budget = CompressionBudget {
        source_values: size(&mut compression, "source_values")?,
        encoded_bytes: size(&mut compression, "encoded_bytes")?,
        work_units: compression.number("work_units")?,
    };
    compression.end()?;
    let mut source_check = Fields::new(preparation.take("source_check")?)?;
    let source_budget = CheckedKvBudget {
        source_values: size(&mut source_check, "source_values")?,
        encoded_bytes: size(&mut source_check, "encoded_bytes")?,
        reconstruction_products: source_check.number("reconstruction_products")?,
    };
    source_check.end()?;
    preparation.end()?;
    let mut monitoring = Fields::new(audit.take("monitoring")?)?;
    let monitoring_budget = LearnedMonitorBudget {
        encoded_bytes: size(&mut monitoring, "encoded_bytes")?,
        probe_coordinates: size(&mut monitoring, "probe_coordinates")?,
        reconstruction_products: monitoring.number("reconstruction_products")?,
        materialized_values: size(&mut monitoring, "materialized_values")?,
        refinements: size(&mut monitoring, "refinements")?,
    };
    monitoring.end()?;
    audit.end()?;
    budget.end()?;
    Ok(FileStreamResetBudget::Learned(KvRestartBudget {
        cache_values,
        audit: LearnedDecoderAllowance {
            preparation: LearnedAuditPreparationBudget {
                compression: compression_budget,
                source_check: source_budget,
            },
            monitoring: monitoring_budget,
        },
    }))
}
