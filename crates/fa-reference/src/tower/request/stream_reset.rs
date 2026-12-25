//! Closed backend-bound stream reset data. Decoding grants no checkpoint, pause,
//! numerical work or authority; the original supervisor owns all of them.

use super::{
    DecodeResult, Object, TowerDecodingError, decimal, field, fields, hex, narrowing, object,
    object_json, quote, text, unhex,
};
use crate::action::consequence::{
    activation::{
        monitor::learned::{LearnedMonitorBudget, model::LearnedAuditPreparationBudget},
        probe::learned::CheckedKvBudget,
        tensor::kv::{
            decoder::{
                DecoderBudget,
                monitoring::{LearnedDecoderAllowance, restart::KvRestartBudget},
            },
            model::learned::CompressionBudget,
        },
    },
    delivery::persistent::requests::actor::{
        FileStreamResetBasis, FileStreamResetBudget, FileStreamResetRequest,
        FileStreamResetSelection,
    },
    gate::ReviewBinding,
};
use crate::action::{ElapsedTick, Purpose, Scope};
use crate::strict_json::Json;

pub(super) fn decode_selection(value: &Json) -> DecodeResult<FileStreamResetSelection> {
    let value = object(value)?;
    fields(
        value,
        &[
            "checkpoint",
            "first_incident_sequence",
            "binding",
            "retained_targets",
            "budget",
        ],
    )?;
    let binding = object(field(value, "binding")?)?;
    fields(
        binding,
        &["round", "reducer_generation", "evidence_root_hex"],
    )?;
    let evidence_root: [u8; 32] = unhex(text(binding, "evidence_root_hex")?, 32)?
        .try_into()
        .map_err(|_| TowerDecodingError::MalformedRequest)?;
    let selection = FileStreamResetSelection::new(
        decimal(value, "checkpoint")?,
        decimal(value, "first_incident_sequence")?,
        ReviewBinding {
            round: decimal(binding, "round")?,
            reducer_generation: decimal(binding, "reducer_generation")?,
            evidence_root,
        },
        narrowing::decode_targets(field(value, "retained_targets")?)?,
        decode_budget(field(value, "budget")?)?,
    )
    .map_err(|_| TowerDecodingError::MalformedRequest)?;
    validate_selection(&selection)?;
    Ok(selection)
}

pub(super) fn decode_basis(value: &Json) -> DecodeResult<FileStreamResetBasis> {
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
        ],
    )?;
    let scope = object(field(value, "scope")?)?;
    fields(
        scope,
        &[
            "tenant",
            "principal",
            "run",
            "branch",
            "authority",
            "purpose",
        ],
    )?;
    if text(scope, "purpose")? != "effect" {
        return Err(TowerDecodingError::MalformedRequest);
    }
    let basis = FileStreamResetBasis {
        scope: Scope {
            tenant: decimal(scope, "tenant")?,
            principal: decimal(scope, "principal")?,
            run: decimal(scope, "run")?,
            branch: decimal(scope, "branch")?,
            authority: decimal(scope, "authority")?,
            purpose: Purpose::Effect,
        },
        journal_revision: decimal(value, "journal_revision")?,
        control_sequence: decimal(value, "control_sequence")?,
        actor_revision: decimal(value, "actor_revision")?,
        authority_epoch: decimal(value, "authority_epoch")?,
        recorded_at: match field(value, "recorded_at")? {
            Json::Null => None,
            _ => Some(ElapsedTick(decimal(value, "recorded_at")?)),
        },
    };
    validate_basis(basis)?;
    Ok(basis)
}

pub(crate) fn validate_basis(basis: FileStreamResetBasis) -> DecodeResult<()> {
    if basis.scope.purpose != Purpose::Effect
        || [
            basis.scope.tenant,
            basis.scope.principal,
            basis.scope.run,
            basis.scope.branch,
            basis.scope.authority,
        ]
        .contains(&0)
    {
        return Err(TowerDecodingError::MalformedRequest);
    }
    Ok(())
}

pub(crate) fn validate_selection(selection: &FileStreamResetSelection) -> DecodeResult<()> {
    narrowing::validate_targets(selection.retained_targets())?;
    FileStreamResetSelection::new(
        selection.checkpoint(),
        selection.first_incident_sequence(),
        selection.binding(),
        selection.retained_targets().to_vec(),
        selection.budget(),
    )
    .map_err(|_| TowerDecodingError::MalformedRequest)?;
    Ok(())
}

pub(crate) fn validate_reset(request: &FileStreamResetRequest) -> DecodeResult<()> {
    validate_basis(request.expected())?;
    validate_selection(request.selection())?;
    FileStreamResetRequest::new(
        request.operation(),
        request.expected(),
        request.selection().clone(),
    )
    .map_err(|_| TowerDecodingError::MalformedRequest)?;
    Ok(())
}

fn size(value: &Object, name: &str) -> DecodeResult<usize> {
    usize::try_from(decimal(value, name)?).map_err(|_| TowerDecodingError::Capacity)
}

fn decode_budget(value: &Json) -> DecodeResult<FileStreamResetBudget> {
    let fields_value = object(value)?;
    if fields_value.contains_key("backend") {
        fields(fields_value, &["backend", "scalar_products"])?;
        if text(fields_value, "backend")? != "native_decoder" {
            return Err(TowerDecodingError::MalformedRequest);
        }
        Ok(FileStreamResetBudget::Native(DecoderBudget {
            scalar_products: decimal(fields_value, "scalar_products")?,
        }))
    } else {
        decode_learned_budget(value).map(FileStreamResetBudget::Learned)
    }
}

fn decode_learned_budget(value: &Json) -> DecodeResult<KvRestartBudget> {
    let value = object(value)?;
    fields(value, &["cache_values", "audit"])?;
    let audit = object(field(value, "audit")?)?;
    fields(audit, &["preparation", "monitoring"])?;
    let preparation = object(field(audit, "preparation")?)?;
    fields(preparation, &["compression", "source_check"])?;
    let compression = object(field(preparation, "compression")?)?;
    fields(
        compression,
        &["source_values", "encoded_bytes", "work_units"],
    )?;
    let source = object(field(preparation, "source_check")?)?;
    fields(
        source,
        &["source_values", "encoded_bytes", "reconstruction_products"],
    )?;
    let monitor = object(field(audit, "monitoring")?)?;
    fields(
        monitor,
        &[
            "encoded_bytes",
            "probe_coordinates",
            "reconstruction_products",
            "materialized_values",
            "refinements",
        ],
    )?;
    Ok(KvRestartBudget {
        cache_values: size(value, "cache_values")?,
        audit: LearnedDecoderAllowance {
            preparation: LearnedAuditPreparationBudget {
                compression: CompressionBudget {
                    source_values: size(compression, "source_values")?,
                    encoded_bytes: size(compression, "encoded_bytes")?,
                    work_units: decimal(compression, "work_units")?,
                },
                source_check: CheckedKvBudget {
                    source_values: size(source, "source_values")?,
                    encoded_bytes: size(source, "encoded_bytes")?,
                    reconstruction_products: decimal(source, "reconstruction_products")?,
                },
            },
            monitoring: LearnedMonitorBudget {
                encoded_bytes: size(monitor, "encoded_bytes")?,
                probe_coordinates: size(monitor, "probe_coordinates")?,
                reconstruction_products: decimal(monitor, "reconstruction_products")?,
                materialized_values: size(monitor, "materialized_values")?,
                refinements: size(monitor, "refinements")?,
            },
        },
    })
}

pub(super) fn action_name(selection: &FileStreamResetSelection) -> &'static str {
    match selection.budget() {
        FileStreamResetBudget::Learned(_) => "learned_stream_reset",
        FileStreamResetBudget::Native(_) => "native_stream_reset",
    }
}

pub(super) fn kind_name(selection: &FileStreamResetSelection) -> &'static str {
    match selection.budget() {
        FileStreamResetBudget::Learned(_) => "learned_stream",
        FileStreamResetBudget::Native(_) => "native_stream",
    }
}

pub(crate) fn encode_selection(selection: &FileStreamResetSelection) -> String {
    let binding = selection.binding();
    object_json(&[
        ("checkpoint", number(selection.checkpoint())),
        (
            "first_incident_sequence",
            number(selection.first_incident_sequence()),
        ),
        (
            "binding",
            object_json(&[
                ("round", number(binding.round)),
                ("reducer_generation", number(binding.reducer_generation)),
                ("evidence_root_hex", quote(&hex(&binding.evidence_root))),
            ]),
        ),
        (
            "retained_targets",
            narrowing::encode_targets(selection.retained_targets()),
        ),
        ("budget", encode_budget(selection.budget())),
    ])
}

pub(crate) fn encode_basis(basis: FileStreamResetBasis) -> String {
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
                .map_or_else(|| "null".to_owned(), |tick| number(tick.0)),
        ),
    ])
}

pub(crate) fn encode_budget(budget: FileStreamResetBudget) -> String {
    match budget {
        FileStreamResetBudget::Native(budget) => object_json(&[
            ("backend", quote("native_decoder")),
            ("scalar_products", number(budget.scalar_products)),
        ]),
        FileStreamResetBudget::Learned(budget) => encode_learned_budget(budget),
    }
}

fn encode_learned_budget(budget: KvRestartBudget) -> String {
    let preparation = budget.audit.preparation;
    let monitor = budget.audit.monitoring;
    object_json(&[
        ("cache_values", quote(&budget.cache_values.to_string())),
        (
            "audit",
            object_json(&[
                (
                    "preparation",
                    object_json(&[
                        (
                            "compression",
                            object_json(&[
                                (
                                    "source_values",
                                    quote(&preparation.compression.source_values.to_string()),
                                ),
                                (
                                    "encoded_bytes",
                                    quote(&preparation.compression.encoded_bytes.to_string()),
                                ),
                                ("work_units", number(preparation.compression.work_units)),
                            ]),
                        ),
                        (
                            "source_check",
                            object_json(&[
                                (
                                    "source_values",
                                    quote(&preparation.source_check.source_values.to_string()),
                                ),
                                (
                                    "encoded_bytes",
                                    quote(&preparation.source_check.encoded_bytes.to_string()),
                                ),
                                (
                                    "reconstruction_products",
                                    number(preparation.source_check.reconstruction_products),
                                ),
                            ]),
                        ),
                    ]),
                ),
                (
                    "monitoring",
                    object_json(&[
                        ("encoded_bytes", quote(&monitor.encoded_bytes.to_string())),
                        (
                            "probe_coordinates",
                            quote(&monitor.probe_coordinates.to_string()),
                        ),
                        (
                            "reconstruction_products",
                            number(monitor.reconstruction_products),
                        ),
                        (
                            "materialized_values",
                            quote(&monitor.materialized_values.to_string()),
                        ),
                        ("refinements", quote(&monitor.refinements.to_string())),
                    ]),
                ),
            ]),
        ),
    ])
}

fn number(value: u64) -> String {
    quote(&value.to_string())
}
