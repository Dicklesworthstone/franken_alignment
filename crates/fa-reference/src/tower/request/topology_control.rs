//! Closed selections over an independently provisioned original topology grant.
use super::{
    DecodeResult, Object, TowerDecodingError, decimal, fields, object, object_json, quote,
    stream_reset, text,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileStreamResetBasis, FileTopologyAction, FileTopologyBasis, FileTopologyRequest,
};
use crate::strict_json::Json;

pub(super) fn decode_action(args: &Object, key: &str) -> DecodeResult<FileTopologyAction> {
    match text(args, key)? {
        "topology_refresh" => Ok(FileTopologyAction::Refresh),
        "topology_rebind" => {
            let selection = decimal(args, "selection")?;
            if selection == 0 {
                return Err(TowerDecodingError::MalformedRequest);
            }
            Ok(FileTopologyAction::Rebind { selection })
        }
        _ => Err(TowerDecodingError::MalformedRequest),
    }
}
pub(super) fn decode_basis(value: &Json) -> DecodeResult<FileTopologyBasis> {
    let value = object(value)?;
    fields(
        value,
        &[
            "scope",
            "journal_revision",
            "control_sequence",
            "actor_revision",
            "authority_epoch",
            "recorded_at",
            "graph_generation",
            "inventory_generation",
            "source_checks",
            "source_read_bytes",
        ],
    )?;
    let mut original = value.clone();
    for key in [
        "graph_generation",
        "inventory_generation",
        "source_checks",
        "source_read_bytes",
    ] {
        original.remove(key);
    }
    let base = stream_reset::decode_basis(&Json::Object(original))?;
    let basis = FileTopologyBasis {
        scope: base.scope,
        journal_revision: base.journal_revision,
        control_sequence: base.control_sequence,
        actor_revision: base.actor_revision,
        authority_epoch: base.authority_epoch,
        recorded_at: base.recorded_at,
        graph_generation: decimal(value, "graph_generation")?,
        inventory_generation: decimal(value, "inventory_generation")?,
        source_checks: decimal(value, "source_checks")?,
        source_read_bytes: decimal(value, "source_read_bytes")?,
    };
    validate_basis(basis)?;
    Ok(basis)
}
pub(crate) fn validate_basis(basis: FileTopologyBasis) -> DecodeResult<()> {
    stream_reset::validate_basis(FileStreamResetBasis {
        scope: basis.scope,
        journal_revision: basis.journal_revision,
        control_sequence: basis.control_sequence,
        actor_revision: basis.actor_revision,
        authority_epoch: basis.authority_epoch,
        recorded_at: basis.recorded_at,
    })?;
    if basis.graph_generation == 0 || basis.inventory_generation == 0 {
        return Err(TowerDecodingError::MalformedRequest);
    }
    Ok(())
}
pub(crate) fn validate_request(request: &FileTopologyRequest) -> DecodeResult<()> {
    validate_basis(request.expected())?;
    FileTopologyRequest::new(request.operation(), request.expected(), request.action())
        .map_err(|_| TowerDecodingError::MalformedRequest)?;
    Ok(())
}
pub(crate) fn name(action: FileTopologyAction) -> &'static str {
    match action {
        FileTopologyAction::Refresh => "topology_refresh",
        FileTopologyAction::Rebind { .. } => "topology_rebind",
    }
}
pub(crate) fn encode_arguments(
    operation: u64,
    action: FileTopologyAction,
    expected: Option<FileTopologyBasis>,
) -> String {
    let key = if expected.is_some() { "kind" } else { "action" };
    let mut values = vec![(key, quote(name(action))), ("operation", number(operation))];
    if let FileTopologyAction::Rebind { selection } = action {
        values.push(("selection", number(selection)));
    }
    if let Some(expected) = expected {
        values.push(("expected", encode_basis(expected)));
    }
    object_json(&values)
}
pub(crate) fn encode_basis(basis: FileTopologyBasis) -> String {
    let scope = basis.scope;
    object_json(&[
        (
            "scope",
            object_json(&[
                ("tenant", number(scope.tenant)),
                ("principal", number(scope.principal)),
                ("run", number(scope.run)),
                ("branch", number(scope.branch)),
                ("authority", number(scope.authority)),
                ("purpose", quote("effect")),
            ]),
        ),
        ("journal_revision", number(basis.journal_revision)),
        ("control_sequence", number(basis.control_sequence)),
        ("actor_revision", number(basis.actor_revision)),
        ("authority_epoch", number(basis.authority_epoch)),
        (
            "recorded_at",
            basis
                .recorded_at
                .map_or_else(|| "null".to_owned(), |v| number(v.0)),
        ),
        ("graph_generation", number(basis.graph_generation)),
        ("inventory_generation", number(basis.inventory_generation)),
        ("source_checks", number(basis.source_checks)),
        ("source_read_bytes", number(basis.source_read_bytes)),
    ])
}
fn number(value: u64) -> String {
    quote(&value.to_string())
}
