//! Closed, bounded independent intake for a resident learned sequence.
//! At most 16 recipes each retain the original 64 MiB asset ceiling: aggregate
//! recipe asset intake is at most 1 GiB, plus the separately bounded profile
//! documents. These admission reads never replenish live numerical, source,
//! predictor, topology or publication allowances.
use super::super::super::Profile;
use super::super::{fields::Fields, recipe};
use super::{Config, Entry, LearnedTextRelease, MAX_ENTRIES, Recovery};
use crate::config::read_regular;
use fa_reference::strict_json::Json;
use std::path::{Path, PathBuf};

const MAX_PROFILE_BYTES: usize = 64 * 1024;
struct Input {
    recipe: PathBuf,
    actor: PathBuf,
    release: LearnedTextRelease,
    precheck: Option<PathBuf>,
}

#[cfg(test)]
fn decode(bytes: &[u8]) -> Result<Vec<Input>, String> {
    decode_selected(bytes, None, false)
}

/// The original closed schemas permit a smaller remaining suffix only after
/// explicit anchored recovery selection. Creation keeps its original minimum,
/// and Finish still needs its independently named receipt predecessor.
fn decode_selected(
    bytes: &[u8],
    recovery: Option<Recovery>,
    checkpoint_before_generation: bool,
) -> Result<Vec<Input>, String> {
    if matches!(recovery, Some(Recovery::AfterMessage(0))) {
        return Err(
            "anchored learned recovery requires a nonzero original message predecessor".into(),
        );
    }
    let mut fields = Fields::parse(bytes, MAX_PROFILE_BYTES)?;
    let with_prechecks = match fields.text("schema")?.as_str() {
        "fa.learned-publication-sequence/1" => false,
        "fa.learned-publication-sequence/2" => true,
        _ => return Err("unsupported learned publication sequence schema".into()),
    };
    let values = fields.array("entries", MAX_ENTRIES)?;
    fields.end()?;
    if values.is_empty() || (recovery.is_none() && values.len() < 2) {
        return Err(if recovery.is_some() {
            "anchored learned recovery requires 1..=16 remaining entries".into()
        } else {
            "a learned sequence requires 2..=16 entries".into()
        });
    }
    let count = values.len();
    let mut entries = Vec::with_capacity(count);
    for (index, value) in values.into_iter().enumerate() {
        let mut fields = Fields::new(value)?;
        let recipe = fields.path("recipe")?;
        let actor = fields.path("actor_profile")?;
        let release = match fields.text("release")?.as_str() {
            "message" => LearnedTextRelease::Message,
            "finish"
                if index + 1 == count
                    && (index != 0 || matches!(recovery, Some(Recovery::AfterMessage(_)))) =>
            {
                LearnedTextRelease::Finish
            }
            _ => {
                return Err(
                    "sequence entries must be Messages followed by an optional final Finish".into(),
                );
            }
        };
        if index == 0 && release == LearnedTextRelease::Finish && checkpoint_before_generation {
            return Err("a remaining Finish cannot select a checkpoint before generation".into());
        }
        // Version one stays closed and byte-compatible. Version two requires
        // an explicit per-entry choice; absence cannot silently erase intent.
        let precheck = if with_prechecks {
            match fields.take("precheck_profile")? {
                Json::Null => None,
                Json::String(path) => Some(super::super::fields::path(&path)?),
                _ => {
                    return Err("sequence precheck_profile must be an absolute path or null".into());
                }
            }
        } else {
            None
        };
        fields.end()?;
        entries.push(Input {
            recipe,
            actor,
            release,
            precheck,
        });
    }
    Ok(entries)
}

pub(super) fn load(
    path: &Path,
    config: &Config,
    recovery: Option<Recovery>,
    checkpoint_before_generation: bool,
) -> Result<Vec<Entry>, String> {
    let plan = decode_selected(
        &read_regular(path, MAX_PROFILE_BYTES)?,
        recovery,
        checkpoint_before_generation,
    )?;
    let mut entries: Vec<Entry> = Vec::with_capacity(plan.len());
    for input in plan {
        // All generation and helper artifacts use their original strict
        // loaders, before a store is opened or an actor can submit a request.
        let mut loaded = recipe::load(&input.recipe, config, true)?;
        let actor = Profile::read(&input.actor)?;
        let precheck = input
            .precheck
            .as_deref()
            .map(super::super::precheck::Settings::read)
            .transpose()?;
        if let Some(original) = entries.first() {
            if loaded.generation != original.loaded.generation
                || loaded.stream != original.loaded.stream
            {
                return Err(
                    "sequence recipes disagree on the complete original generation or stream"
                        .into(),
                );
            }
            // The equal later configuration is compatibility evidence only.
            // Share the exact immutable recipe; create no second live engine.
            loaded.generation = original.loaded.generation.clone();
        }
        entries.push(Entry {
            loaded,
            actor,
            release: input.release,
            precheck,
        });
    }
    Ok(entries)
}

/// Freeze the complete selected schedule and reserve its original profile,
/// source, archive and endpoint roles before numerical or helper asset reads.
/// Later request files cannot disappear and let a listener take their names.
pub(super) fn load_evaluated(
    path: &Path,
    config: &Config,
    peers: &super::PeerProfile,
    selected_operator: Option<&super::super::operator::Selection>,
    evaluation: &super::super::evaluation::Selection,
    recovery: Option<Recovery>,
    history: &Path,
    selected_inputs: &[PathBuf],
    topology: Option<&super::topology::Selection>,
) -> Result<Vec<Entry>, String> {
    load_evaluated_selected(
        path,
        config,
        peers,
        selected_operator,
        evaluation,
        recovery,
        history,
        selected_inputs,
        topology,
        None,
    )
}

/// Admit the original marginal or joint evaluator beside the separate governor
/// and numerical operator before any recipe assets are read. This retains the
/// evaluated loader's complete fixed-schedule file and endpoint reservations;
/// the caller alone installs the selected campaign guard in the first image.
pub(super) fn load_evaluated_governed(
    path: &Path,
    config: &Config,
    peers: &super::PeerProfile,
    selected_operator: &super::super::operator::Selection,
    evaluation: &super::super::evaluation::Selection,
    recovery: Option<Recovery>,
    history: &Path,
    selected_inputs: &[PathBuf],
    topology: Option<&super::topology::Selection>,
    governor: &super::governor::Settings,
) -> Result<Vec<Entry>, String> {
    load_evaluated_selected(
        path,
        config,
        peers,
        Some(selected_operator),
        evaluation,
        recovery,
        history,
        selected_inputs,
        topology,
        Some(governor),
    )
}

fn load_evaluated_selected(
    path: &Path,
    config: &Config,
    peers: &super::PeerProfile,
    selected_operator: Option<&super::super::operator::Selection>,
    evaluation: &super::super::evaluation::Selection,
    recovery: Option<Recovery>,
    history: &Path,
    selected_inputs: &[PathBuf],
    topology: Option<&super::topology::Selection>,
    governor: Option<&super::governor::Settings>,
) -> Result<Vec<Entry>, String> {
    evaluation.check_sequence_inputs(history, &[path, config.source.path()])?;
    let plan = decode_selected(
        &read_regular(path, MAX_PROFILE_BYTES)?,
        recovery,
        evaluation.checkpoint_before_generation,
    )?;
    if governor.is_some()
        && recovery.is_none()
        && plan
            .iter()
            .filter(|input| input.release == LearnedTextRelease::Message)
            .count()
            < 2
    {
        return Err("live learned governor requires at least two selected Messages".into());
    }
    let mut inputs = selected_inputs.to_vec();
    inputs.extend([path.to_path_buf(), config.source.path().to_path_buf()]);
    for input in &plan {
        let mut paths = vec![input.recipe.as_path(), input.actor.as_path()];
        paths.extend(input.precheck.as_deref());
        evaluation.check_sequence_inputs(history, &paths)?;
        inputs.extend(paths.into_iter().map(Path::to_path_buf));
    }
    let prepared = plan
        .into_iter()
        .map(|input| {
            let actor = Profile::read(&input.actor)?;
            let precheck = input
                .precheck
                .as_deref()
                .map(super::super::precheck::Settings::read)
                .transpose()?;
            let recipe = match governor {
                Some(governor) => recipe::EvaluatedRecipe::read_governed(
                    &input.recipe,
                    config,
                    governor.campaign_requirement(),
                    recovery.is_some(),
                )?,
                None => recipe::EvaluatedRecipe::read(&input.recipe, config, recovery.is_some())?,
            };
            evaluation.check_sequence_inputs(history, &recipe.input_paths())?;
            Ok((input.release, recipe, actor, precheck))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if governor.is_some()
        && recovery.is_some()
        && prepared
            .windows(2)
            .any(|pair| pair[0].1.expected_policy() != pair[1].1.expected_policy())
    {
        return Err(
            "every governed recovery recipe must select the same complete effective policy".into(),
        );
    }
    // Protect the independently frozen successor inputs before any model or
    // helper asset load, including the separately retained governor endpoint.
    if let (Some(governor), Some(operator)) = (governor, selected_operator)
        && let Some(selected) = &operator.settings.topology_control
    {
        selected.prepare(config, &[governor.socket.as_path()])?;
    }
    let actors = prepared
        .iter()
        .map(|(_, _, actor, _)| actor)
        .collect::<Vec<_>>();
    match governor {
        Some(governor) => evaluation.check_governed_sequence_actors(
            config,
            &actors,
            peers,
            selected_operator
                .ok_or("learned evaluated governor requires its original numerical operator")?,
            governor,
        )?,
        None => evaluation.check_sequence_actors(config, &actors, peers, selected_operator)?,
    }
    super::super::precheck::Settings::check_schedule(
        prepared
            .iter()
            .filter_map(|(_, _, _, precheck)| precheck.as_ref()),
    )?;
    let mut endpoints = vec![evaluation.peer.socket_path().to_path_buf()];
    if let Some(selected) = selected_operator {
        endpoints.push(selected.settings.socket.clone());
    }
    for (_, _, actor, precheck) in &prepared {
        endpoints.extend([
            actor.socket.clone(),
            peers.socket(actor.request),
            crate::workflow::control::socket_path(peers, actor.request),
        ]);
        if let Some(precheck) = precheck {
            super::super::precheck::check(precheck, config, Some(actor), peers)?;
            evaluation
                .peer
                .check_custody_paths(&[precheck.socket_path()])?;
            endpoints.push(precheck.socket_path().to_path_buf());
        }
    }
    if let Some(governor) = governor {
        // A later precheck or actor endpoint cannot acquire the governor's
        // namespace even if neither path exists at preflight. The complete
        // input/output reservation below also includes this original socket.
        let governor_socket = super::super::fields::resolve_root(&governor.socket)?;
        for endpoint in &endpoints {
            let endpoint = super::super::fields::resolve_root(endpoint)?;
            if governor_socket.starts_with(&endpoint) || endpoint.starts_with(&governor_socket) {
                return Err(
                    "learned governor endpoint conflicts with another scheduled service endpoint"
                        .into(),
                );
            }
        }
        endpoints.push(governor.socket.clone());
    }
    for (_, recipe, _, _) in &prepared {
        inputs.extend(recipe.input_paths().into_iter().map(Path::to_path_buf));
    }
    evaluation.check_resident_paths(config, topology, history, &inputs, &endpoints)?;
    let mut protected = endpoints;
    protected.push(history.to_path_buf());
    if let Some(output) = topology.and_then(super::topology::Selection::output_path) {
        protected.push(output.to_path_buf());
    }
    protected.extend(evaluation.history_input.iter().cloned());
    protected.push(config.store.clone());
    let prepared = prepared
        .into_iter()
        .map(|(release, recipe, actor, precheck)| {
            let frozen = recipe.freeze(&protected, governor.is_some())?;
            if governor.is_some() {
                frozen.check_bootstrap(config)?;
            }
            Ok((release, frozen, actor, precheck))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if governor.is_some() {
        let domain = prepared[0].1.forecast_domain();
        if prepared
            .iter()
            .skip(1)
            .any(|(_, recipe, _, _)| recipe.forecast_domain() != domain)
        {
            return Err("every governed recipe must select the same exact forecast policy domain or all omit prediction".into());
        }
    }
    let mut entries: Vec<Entry> = Vec::with_capacity(prepared.len());
    for (release, recipe, actor, precheck) in prepared {
        let mut loaded = recipe.load(config)?;
        if let Some(original) = entries.first() {
            if loaded.generation != original.loaded.generation
                || loaded.stream != original.loaded.stream
            {
                return Err(
                    "sequence recipes disagree on the complete original generation or stream"
                        .into(),
                );
            }
            loaded.generation = original.loaded.generation.clone();
        }
        entries.push(Entry {
            loaded,
            actor,
            release,
            precheck,
        });
    }
    Ok(entries)
}

/// Admit every original recipe's supported mode before the first model/helper
/// asset is read. The same frozen documents then enter the ordinary loaders.
pub(super) fn load_governed(
    path: &Path,
    config: &Config,
    governor: &super::governor::Settings,
    operator: &super::super::operator::Selection,
    peers: &super::PeerProfile,
    recovery: Option<Recovery>,
    checkpoint_before_generation: bool,
) -> Result<Vec<Entry>, String> {
    let plan = decode_selected(
        &read_regular(path, MAX_PROFILE_BYTES)?,
        recovery,
        checkpoint_before_generation,
    )?;
    if recovery.is_none()
        && plan
            .iter()
            .filter(|input| input.release == LearnedTextRelease::Message)
            .count()
            < 2
    {
        return Err("live learned governor requires at least two selected Messages".into());
    }
    let prepared = plan
        .into_iter()
        .map(|input| {
            let recipe = if recovery.is_some() {
                recipe::FrozenRecipe::read_recovery(&input.recipe, governor.campaign_requirement())?
            } else {
                recipe::FrozenRecipe::read(&input.recipe, config, governor.campaign_requirement())?
            };
            recipe.check_bootstrap(config)?;
            let actor = Profile::read(&input.actor)?;
            let precheck = input
                .precheck
                .as_deref()
                .map(super::super::precheck::Settings::read)
                .transpose()?;
            Ok((input.release, recipe, actor, precheck))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if recovery.is_some()
        && prepared
            .windows(2)
            .any(|pair| pair[0].1.expected_policy() != pair[1].1.expected_policy())
    {
        return Err(
            "every governed recovery recipe must select the same complete effective policy".into(),
        );
    }
    let domain = prepared[0].1.forecast_domain();
    if prepared
        .iter()
        .skip(1)
        .any(|(_, recipe, _, _)| recipe.forecast_domain() != domain)
    {
        return Err("every governed recipe must select the same exact forecast policy domain or all omit prediction".into());
    }
    if prepared
        .windows(2)
        .any(|pair| pair[0].1.joint_policy() != pair[1].1.joint_policy())
    {
        return Err("sequence recipes disagree on the complete original generation or stream: joint credibility policy differs".into());
    }
    if let Some(selected) = &operator.settings.topology_control {
        // No numerical/helper asset may be opened before the governor's
        // independent endpoint is excluded from the source declarations.
        selected.prepare(config, &[governor.socket.as_path()])?;
    }
    let requests = prepared
        .iter()
        .map(|(_, _, actor, _)| actor.request)
        .collect::<Vec<_>>();
    for (_, _, actor, _) in &prepared {
        if recovery.is_some() {
            governor.check_learned_recovery_host(
                config,
                actor,
                peers,
                &operator.settings,
                &requests,
            )?;
        } else {
            governor.check_learned_host(config, actor, peers, &operator.settings, &requests)?;
        }
    }
    let mut entries: Vec<Entry> = Vec::with_capacity(prepared.len());
    for (release, recipe, actor, precheck) in prepared {
        let mut loaded = recipe.load(config)?;
        if let Some(original) = entries.first() {
            if loaded.generation != original.loaded.generation
                || loaded.stream != original.loaded.stream
            {
                return Err(
                    "sequence recipes disagree on the complete original generation or stream"
                        .into(),
                );
            }
            loaded.generation = original.loaded.generation.clone();
        }
        entries.push(Entry {
            loaded,
            actor,
            release,
            precheck,
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, release: &str) -> String {
        format!(
            r#"{{"recipe":"/operator/recipe-{id}.json","actor_profile":"/operator/actor-{id}.json","release":"{release}"}}"#
        )
    }

    fn document(entries: &[String]) -> String {
        format!(
            r#"{{"schema":"fa.learned-publication-sequence/1","entries":[{}]}}"#,
            entries.join(",")
        )
    }

    #[test]
    fn sequence_manifest_selects_bounded_messages_and_explicit_last_finish() {
        for count in [2, MAX_ENTRIES] {
            let messages: Vec<_> = (0..count)
                .map(|id| entry(id as u64 + 1, "message"))
                .collect();
            let parsed = decode(document(&messages).as_bytes()).unwrap();
            assert_eq!(parsed.len(), count);
            assert!(
                parsed
                    .iter()
                    .all(|entry| matches!(entry.release, LearnedTextRelease::Message))
            );
            let mut finished = messages;
            finished[count - 1] = entry(count as u64, "finish");
            let parsed = decode(document(&finished).as_bytes()).unwrap();
            assert!(matches!(
                parsed[count - 1].release,
                LearnedTextRelease::Finish
            ));
            assert_eq!(parsed[0].recipe, Path::new("/operator/recipe-1.json"));
        }
    }

    #[test]
    fn sequence_manifest_refuses_missing_actor_selection_extra_grants_and_unbounded_or_early_finish()
     {
        for entries in [
            vec![],
            vec![entry(1, "message")],
            (0..=MAX_ENTRIES)
                .map(|id| entry(id as u64 + 1, "message"))
                .collect(),
            vec![entry(1, "finish"), entry(2, "message")],
            vec![entry(1, "message"), entry(2, "finish"), entry(3, "message")],
            vec![entry(1, "message"), entry(2, "continue")],
        ] {
            assert!(decode(document(&entries).as_bytes()).is_err());
        }
        let valid = document(&[entry(1, "message"), entry(2, "finish")]);
        for invalid in [
            valid.replace("/operator/actor-1.json", "../actor.json"),
            valid.replacen(r#""actor_profile":"/operator/actor-1.json","#, "", 1),
            valid.replacen(
                r#""release":"message""#,
                r#""release":"message","automatic_human_approval":true"#,
                1,
            ),
            valid.replacen(r#""entries":["#, r#""requests":1000,"entries":["#, 1),
            valid.replace(
                "fa.learned-publication-sequence/1",
                "fa.learned-publication-sequence/2",
            ),
        ] {
            assert!(decode(invalid.as_bytes()).is_err());
        }
    }

    fn selected(id: u64, release: &str, precheck: &str) -> String {
        let original = entry(id, release);
        format!(
            r#"{},"precheck_profile":{precheck}}}"#,
            original.trim_end_matches('}')
        )
    }

    #[test]
    fn resident_precheck_manifest_keeps_each_explicit_choice_and_the_original_bounds() {
        let entries = [
            selected(1, "message", r#""/operator/precheck-1.json""#),
            selected(2, "message", "null"),
            selected(3, "finish", r#""/operator/precheck-3.json""#),
        ];
        let selected = document(&entries).replace("sequence/1", "sequence/2");
        let parsed = decode(selected.as_bytes()).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(
            parsed[0].precheck.as_deref(),
            Some(Path::new("/operator/precheck-1.json"))
        );
        assert_eq!(parsed[1].precheck, None);
        assert_eq!(
            parsed[2].precheck.as_deref(),
            Some(Path::new("/operator/precheck-3.json"))
        );
        assert!(matches!(parsed[2].release, LearnedTextRelease::Finish));
        assert!(
            decode(selected.replace("sequence/2", "sequence/1").as_bytes()).is_err(),
            "the original closed grammar cannot silently acquire a disclosure"
        );
        let original =
            decode(document(&[entry(1, "message"), entry(2, "finish")]).as_bytes()).unwrap();
        assert!(original.iter().all(|entry| entry.precheck.is_none()));
    }

    #[test]
    fn resident_precheck_manifest_refuses_implicit_ambiguous_or_unbounded_selection() {
        let valid = document(&[
            selected(1, "message", r#""/operator/precheck.json""#),
            selected(2, "finish", "null"),
        ])
        .replace("sequence/1", "sequence/2");
        for invalid in [
            valid.replace(r#","precheck_profile":null"#, ""),
            valid.replace(r#""precheck_profile":null"#, r#""precheck_profile":true"#),
            valid.replace(r#""precheck_profile":null"#, r#""precheck_profile":{}"#),
            valid.replace("/operator/precheck.json", "../precheck.json"),
            valid.replace("/operator/precheck.json", "/operator/../precheck.json"),
            valid.replace(
                r#""precheck_profile":null"#,
                r#""precheck_profile":null,"precheck_profile":null"#,
            ),
            valid.replace(
                r#""precheck_profile":null"#,
                r#""precheck_profile":null,"reuse_previous_disclosure":true"#,
            ),
            valid.replace("sequence/2", "sequence/3"),
        ] {
            assert!(decode(invalid.as_bytes()).is_err(), "accepted {invalid}");
        }
        let too_many = (0..=MAX_ENTRIES)
            .map(|id| selected(id as u64 + 1, "message", "null"))
            .collect::<Vec<_>>();
        assert!(
            decode(
                document(&too_many)
                    .replace("sequence/1", "sequence/2")
                    .as_bytes()
            )
            .is_err()
        );
        let early_finish = [
            selected(1, "finish", "null"),
            selected(2, "message", "null"),
        ];
        assert!(
            decode(
                document(&early_finish)
                    .replace("sequence/1", "sequence/2")
                    .as_bytes()
            )
            .is_err()
        );
    }

    #[test]
    fn anchored_remaining_manifest_keeps_creation_and_receipt_requirements() {
        for (version, message, finish) in [
            (1, entry(2, "message"), entry(3, "finish")),
            (
                2,
                selected(2, "message", "null"),
                selected(3, "finish", "null"),
            ),
        ] {
            let document = |entries: &[String]| {
                document(entries).replace("sequence/1", &format!("sequence/{version}"))
            };
            let message = document(&[message]);
            let finish = document(&[finish]);
            assert!(decode(message.as_bytes()).is_err());
            assert!(decode(finish.as_bytes()).is_err());
            for recovery in [Recovery::Generation, Recovery::AfterMessage(1)] {
                let parsed = decode_selected(message.as_bytes(), Some(recovery), false).unwrap();
                assert_eq!(parsed.len(), 1);
                assert_eq!(parsed[0].release, LearnedTextRelease::Message);
            }
            let parsed =
                decode_selected(finish.as_bytes(), Some(Recovery::AfterMessage(2)), false).unwrap();
            assert_eq!(parsed.len(), 1);
            assert_eq!(parsed[0].release, LearnedTextRelease::Finish);
            assert!(
                decode_selected(finish.as_bytes(), Some(Recovery::Generation), false,).is_err()
            );
            assert!(
                decode_selected(finish.as_bytes(), Some(Recovery::AfterMessage(0)), false,)
                    .is_err()
            );
            assert!(
                decode_selected(finish.as_bytes(), Some(Recovery::AfterMessage(2)), true,).is_err()
            );
            let invalid = message.replace("\"entries\":[", "\"entries\":[],\"entries\":[");
            assert!(
                decode_selected(invalid.as_bytes(), Some(Recovery::AfterMessage(1)), false,)
                    .is_err()
            );
        }
    }
}
