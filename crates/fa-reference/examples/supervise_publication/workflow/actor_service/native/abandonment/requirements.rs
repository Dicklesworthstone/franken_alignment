//! Independent policy and guard selection for a historical Unknown disposition.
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
    if schema == "fa.native-abandonment-requirements/1" {
        return match value {
            Json::Null => Ok(None),
            _ => Err("direct native abandonment requires explicitly absent campaigns".into()),
        };
    }
    governed_campaigns(schema, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIRECT: &str = r#"{"schema":"fa.native-abandonment-requirements/1","effective_policy":{"generation":2,"nodes":[{"op":"payload_at_most","maximum":128}]},"guards":{"campaigns":null,"decoder_stop":null,"identity":null,"credential":null},"minimum":{"journal_revision":70,"control_sequence":9,"authority_epoch":1}}"#;

    #[test]
    fn only_abandonment_accepts_explicit_campaign_absence() {
        assert!(Selection::decode_with(DIRECT.as_bytes(), campaigns).is_ok());
        assert!(Selection::decode_with(DIRECT.as_bytes(), governed_campaigns).is_err());
        for wrong in [
            DIRECT.replace(
                "fa.native-abandonment-requirements/1",
                "fa.native-recovery-requirements/1",
            ),
            DIRECT.replace(r#""campaigns":null,"#, ""),
            DIRECT.replace(
                r#""campaigns":null"#,
                r#""campaigns":{"cases":16,"input_bytes":1048576,"max_campaigns":4}"#,
            ),
            DIRECT.replace(r#""identity":null"#, r#""identity":{}"#),
            DIRECT.replace(r#""authority_epoch":1"#, r#""authority_epoch":1,"extra":2"#),
            DIRECT.replace(r#""control_sequence":9,"#, ""),
            DIRECT.replace(r#""maximum":128"#, r#""maximum":128,"extra":0"#),
        ] {
            assert!(
                Selection::decode_with(wrong.as_bytes(), campaigns).is_err(),
                "{wrong}"
            );
        }
    }
}
