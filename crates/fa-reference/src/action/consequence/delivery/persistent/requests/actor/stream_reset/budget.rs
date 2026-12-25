//! Backend-specific work cannot be exchanged or converted by an operator.
use crate::Error;
use crate::action::consequence::activation::tensor::kv::{
    decoder::{DecoderBudget, MAX_DECODER_PRODUCTS, monitoring::restart::KvRestartBudget},
    model::MAX_MODEL_KV_VALUES,
};

/// The original numerical budget for the selected reset implementation. A
/// native token replay and a learned cache/audit reset fund different work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStreamResetBudget {
    Learned(KvRestartBudget),
    Native(DecoderBudget),
}

impl From<KvRestartBudget> for FileStreamResetBudget {
    fn from(value: KvRestartBudget) -> Self {
        Self::Learned(value)
    }
}

impl From<DecoderBudget> for FileStreamResetBudget {
    fn from(value: DecoderBudget) -> Self {
        Self::Native(value)
    }
}

impl FileStreamResetBudget {
    pub(super) fn validate(self) -> Result<(), Error> {
        match self {
            Self::Learned(value) if value.cache_values > MAX_MODEL_KV_VALUES => Err(Error::Limit),
            Self::Native(value) if value.scalar_products > MAX_DECODER_PRODUCTS => {
                Err(Error::Limit)
            }
            _ => Ok(()),
        }
    }

    pub(super) fn replay_prefixes(self) -> usize {
        match self {
            Self::Learned(_) => 2,
            Self::Native(_) => 1,
        }
    }

    pub(super) fn same_backend(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Learned(_), Self::Learned(_)) | (Self::Native(_), Self::Native(_))
        )
    }

    pub(super) fn aggregate_fits(self, operations: usize) -> Result<(), Error> {
        let operations = u64::try_from(operations).map_err(|_| Error::Overflow)?;
        let fits = match self {
            Self::Learned(value) => learned_values(value)
                .ok_or(Error::Limit)?
                .into_iter()
                .all(|value| value.checked_mul(operations).is_some()),
            Self::Native(value) => value.scalar_products.checked_mul(operations).is_some(),
        };
        if fits { Ok(()) } else { Err(Error::Overflow) }
    }

    pub(super) fn within(self, ceiling: Self) -> bool {
        match (self, ceiling) {
            (Self::Learned(value), Self::Learned(ceiling)) => {
                match (learned_values(value), learned_values(ceiling)) {
                    (Some(value), Some(ceiling)) => value
                        .into_iter()
                        .zip(ceiling)
                        .all(|(value, limit)| value <= limit),
                    _ => false,
                }
            }
            (Self::Native(value), Self::Native(ceiling)) => {
                value.scalar_products <= ceiling.scalar_products
            }
            _ => false,
        }
    }
}

fn learned_values(value: KvRestartBudget) -> Option<[u64; 12]> {
    let p = value.audit.preparation;
    let m = value.audit.monitoring;
    Some([
        u64::try_from(value.cache_values).ok()?,
        u64::try_from(p.compression.source_values).ok()?,
        u64::try_from(p.compression.encoded_bytes).ok()?,
        p.compression.work_units,
        u64::try_from(p.source_check.source_values).ok()?,
        u64::try_from(p.source_check.encoded_bytes).ok()?,
        p.source_check.reconstruction_products,
        u64::try_from(m.encoded_bytes).ok()?,
        u64::try_from(m.probe_coordinates).ok()?,
        m.reconstruction_products,
        u64::try_from(m.materialized_values).ok()?,
        u64::try_from(m.refinements).ok()?,
    ])
}
