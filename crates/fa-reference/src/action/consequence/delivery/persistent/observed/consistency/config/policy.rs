//! Canonical outer declaration of the original predictor's exact policy domain.
//! No caller policy, model or probability table enters a live Promote request.

use super::{
    Error, FileConsistencyConfig, MAX_CONFIG_BYTES, MAX_LEGACY_CONFIG_BYTES, Reader, Writer,
};
use crate::action::consequence::delivery::persistent::governance::codec;
use crate::action::consequence::oversight::consistency::{
    ConsistencyPolicyDomain, MAX_CONSISTENCY_POLICIES,
};

pub(super) const DOMAIN: &[u8; 8] = b"FACPRED\x07";
const MAX_DOMAIN_BYTES: usize = 128 * 1024;

impl FileConsistencyConfig {
    /// Freeze a bounded exact calibration domain before the original predictor
    /// is installed. This is independently selected input, not evidence that the
    /// predictor is calibrated. Old encodings remain strictly single-policy.
    /// The wrapper retains every original source/timing/precision/Stop setting.
    pub fn with_policy_domain(self, domain: ConsistencyPolicyDomain) -> Result<Self, Error> {
        if self.policy_domain().is_some() {
            return Err(Error::Duplicate);
        }
        if domain.policies()[0].generation() != self.build()?.model.policy_generation() {
            return Err(Error::Binding);
        }
        let mut policies = Writer::new(MAX_DOMAIN_BYTES);
        policies.count(domain.policies().len())?;
        for policy in domain.policies() {
            policies.blob(&codec::encode_policy(policy)?)?;
        }
        let mut writer = Writer::new(MAX_CONFIG_BYTES);
        writer.raw(DOMAIN)?;
        writer.blob(&self.bytes)?;
        writer.blob(&policies.finish())?;
        Self::from_bytes(&writer.finish())
    }

    pub fn policy_domain(&self) -> Option<ConsistencyPolicyDomain> {
        self.bytes.starts_with(DOMAIN).then(|| {
            parts(&self.bytes)
                .expect("validated forecast policy domain")
                .1
        })
    }

    pub(super) fn without_policy_domain(&self) -> &[u8] {
        if self.bytes.starts_with(DOMAIN) {
            inner(&self.bytes).expect("validated forecast policy domain")
        } else {
            &self.bytes
        }
    }

    pub(super) fn policy_wrapped_inner(
        &self,
    ) -> Result<Option<(Self, ConsistencyPolicyDomain)>, Error> {
        if !self.bytes.starts_with(DOMAIN) {
            return Ok(None);
        }
        let (bytes, domain) = parts(&self.bytes)?;
        Ok(Some((Self::from_bytes(bytes)?, domain)))
    }
}

fn inner(bytes: &[u8]) -> Result<&[u8], Error> {
    let mut reader = Reader::new(bytes);
    if reader.take(8)? != DOMAIN {
        return Err(Error::Binding);
    }
    reader.blob(MAX_LEGACY_CONFIG_BYTES)
}

pub(super) fn parts(bytes: &[u8]) -> Result<(&[u8], ConsistencyPolicyDomain), Error> {
    let mut reader = Reader::new(bytes);
    if reader.take(8)? != DOMAIN {
        return Err(Error::Binding);
    }
    let inner = reader.blob(MAX_LEGACY_CONFIG_BYTES)?;
    // This domain is outermost. No recursion or alternative wrapper order can
    // launder a second declaration into an existing historical predictor.
    if !inner.starts_with(super::DOMAIN)
        && !inner.starts_with(super::HOSTED_DOMAIN)
        && !inner.starts_with(super::MESSAGE_DOMAIN)
        && !inner.starts_with(super::temporal::DOMAIN)
        && !inner.starts_with(super::progressive::DOMAIN)
        && !inner.starts_with(super::stopping::DOMAIN)
    {
        return Err(Error::Binding);
    }
    let mut policies = Reader::new(reader.blob(MAX_DOMAIN_BYTES)?);
    reader.end()?;
    let count = policies.count(MAX_CONSISTENCY_POLICIES)?;
    if count < 2 {
        return Err(Error::InvalidInput);
    }
    let mut values = Vec::new();
    values.try_reserve_exact(count).map_err(|_| Error::Limit)?;
    for _ in 0..count {
        values.push(codec::decode_policy(
            policies.blob(codec::MAX_UPDATE_BYTES)?,
        )?);
    }
    policies.end()?;
    Ok((inner, ConsistencyPolicyDomain::new(values)?))
}

#[cfg(test)]
mod tests;
