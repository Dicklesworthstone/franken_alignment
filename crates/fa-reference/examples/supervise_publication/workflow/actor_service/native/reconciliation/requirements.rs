//! Independently select a directly replaced policy or its original campaign guard.
use super::super::{
    Config,
    recovery_requirements::{Selection, governed_campaigns},
};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::FileCampaignRequirement;
use fa_reference::strict_json::Json;
use std::path::Path;

pub(super) fn read(path: &Path, config: &Config) -> Result<Selection, String> {
    Selection::read_with(path, config, campaigns)
}

fn campaigns(schema: &str, value: Json) -> Result<Option<FileCampaignRequirement>, String> {
    if schema == "fa.native-receipt-requirements/1" {
        return match value {
            Json::Null => Ok(None),
            _ => Err("direct native receipt recovery requires explicitly absent campaigns".into()),
        };
    }
    governed_campaigns(schema, value)
}
