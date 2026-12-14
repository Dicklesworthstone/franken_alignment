//! One source lineage, three frozen comparisons and no pooled outcome claim.
use super::*;
use fa_reference::action::consequence::activation::tensor::kv::decoder::experiment::prompt::campaign::controlled::{
    ControlledPromptBudget, ControlledPromptCampaign, PromptControlRole,
};

pub(super) fn encode(
    plan: &Plan,
    loaded: &Loaded,
    campaign: &ControlledPromptCampaign,
    limits: ControlledPromptBudget,
    output: Output,
) -> Result<Vec<u8>, String> {
    let progress = campaign.progress();
    let treatment = campaign.role(PromptControlRole::Treatment);
    let experiment = treatment.plan();
    let original = &experiment.config().original;
    let sampling = original.sampling();
    let identity = plan.identity;
    let tokenization = loaded.tokenization;
    let rows: Vec<_> = PromptControlRole::ALL
        .into_iter()
        .map(|role| role_row(role, campaign.role(role)))
        .collect();
    let active_role = progress.active_role.map_or_else(
        || "null".to_owned(),
        |role| format!("\"{}\"", role_name(role)),
    );
    let error = output
        .error
        .map_or_else(|| "null".to_owned(), |error| failure("native_error", error));
    let cancelled_at = output.cancelled_at.map_or_else(
        || "null".to_owned(),
        |elapsed| format!("\"{}\"", elapsed.as_millis()),
    );
    // Common source, schedule and asset intake are reported ONCE. Each role
    // retains its own repeated-baseline computation and original trial records.
    let bytes = format!(
        concat!(
            "{{\"schema\":\"fa.learned-prompt-counterfactual-result/2\",\"purpose\":\"experiment\",",
            "\"effect_authority\":\"none\",\"knowledge\":{{\"state\":\"known\",\"basis\":{{",
            "\"claim_class\":\"bounded_numerical_experiment\",\"authenticated_model\":false,",
            "\"population\":\"one_declared_source_lineage\",\"schedule_complete\":{},",
            "\"roles_are_independent_samples\":false,\"irrelevant_control_relevance\":\"operator_assumption\",",
            "\"sham_prompt_identity_checked\":true}},\"value\":{{",
            "\"campaign\":\"{}\",\"revision\":\"{}\",\"status\":{},\"active_role\":{},",
            "\"role_order\":[\"treatment\",\"sham\",\"irrelevant\"],\"completed_roles\":\"{}\",",
            "\"deadline_reached\":{},\"elapsed_ms\":\"{}\",\"runtime_ms\":\"{}\",\"cancelled_at_ms\":{},\"operation_error\":{},",
            "\"model\":{{\"tenant\":\"{}\",\"model\":\"{}\",\"model_generation\":\"{}\",",
            "\"tokenizer_generation\":\"{}\",\"profile_generation\":\"{}\",\"context\":\"{}\",",
            "\"stream\":\"{}\",\"evaluation_origin\":\"{}\"}},",
            "\"sampling\":{{\"policy\":\"{}\",\"generation\":\"{}\",\"vocabulary\":\"{}\",",
            "\"temperature_bits\":\"{}\",\"top_k\":\"{}\",\"top_p_bits\":\"{}\",",
            "\"stream\":\"{}\",\"template_seed\":\"{}\"}},",
            "\"original_prompt_tokens\":[{}],\"max_new_tokens\":\"{}\",\"stop_tokens\":[{}],",
            "\"seeds\":[{}],\"outcome_tokens\":[{}],\"reservation\":{},",
            "\"limits\":{{\"generation\":{},\"telemetry\":{},\"campaign\":{}}},",
            "\"input\":{{\"asset_bytes\":\"{}\",\"asset_limit\":\"{}\",\"shared_by_all_roles\":true,\"tokenization\":{{",
            "\"input_bytes\":\"{}\",\"pair_lookups\":\"{}\",\"heap_pops\":\"{}\",\"merges\":\"{}\"}}}},",
            "\"denominator\":{{\"declared_trials_per_role\":\"{}\",\"declared_pair_trials\":\"{}\",",
            "\"started_pair_trials\":\"{}\",\"recorded_pair_trials\":\"{}\",",
            "\"unrecorded_started_pair_trials\":\"{}\",\"unstarted_pair_trials\":\"{}\"}},",
            "\"roles\":[{}]}}}}}}\n"
        ),
        progress.status == PromptCampaignStatus::Finished,
        progress.campaign,
        progress.revision,
        campaign_status(progress.status),
        active_role,
        progress.completed_roles,
        output.deadline_reached,
        output.elapsed.as_millis(),
        plan.runtime_ms,
        cancelled_at,
        error,
        identity.tenant,
        identity.model,
        identity.model_generation,
        identity.tokenizer_generation,
        identity.profile_generation,
        plan.context,
        plan.stream,
        plan.evaluation_origin,
        sampling.policy.id(),
        sampling.policy.generation(),
        sampling.policy.vocabulary(),
        sampling.policy.temperature().to_bits(),
        sampling.policy.top_k(),
        sampling.policy.top_p().to_bits(),
        sampling.stream,
        sampling.seed,
        ids(original.prompt()),
        original.max_new_tokens(),
        ids(&original.stop_tokens().iter().copied().collect::<Vec<_>>()),
        numbers(treatment.seeds()),
        ids(treatment.question()),
        controlled_budget(campaign.reservation()),
        generation_budget(experiment.config().generation),
        telemetry_budget(experiment.config().telemetry),
        controlled_budget(limits),
        loaded.input_bytes,
        plan.asset_bytes,
        tokenization.input_bytes,
        tokenization.pair_lookups,
        tokenization.heap_pops,
        tokenization.merges,
        progress.declared_trials_per_role,
        progress.declared_pair_trials,
        progress.started_pair_trials,
        progress.recorded_pair_trials,
        progress.unrecorded_started_pair_trials,
        progress.unstarted_pair_trials,
        rows.join(","),
    )
    .into_bytes();
    if bytes.len() > MAX_REPORT_BYTES {
        return Err("bounded prompt experiment report exceeds byte limit".into());
    }
    Ok(bytes)
}

fn role_name(role: PromptControlRole) -> &'static str {
    match role {
        PromptControlRole::Treatment => "treatment",
        PromptControlRole::Sham => "sham",
        PromptControlRole::Irrelevant => "irrelevant",
    }
}

fn campaign_status(status: PromptCampaignStatus) -> String {
    match status {
        PromptCampaignStatus::Active => "{\"kind\":\"active\"}".to_owned(),
        PromptCampaignStatus::Finished => "{\"kind\":\"finished\"}".to_owned(),
        PromptCampaignStatus::Cancelled => "{\"kind\":\"cancelled\"}".to_owned(),
        PromptCampaignStatus::Failed(error) => failure("failed", error),
    }
}

fn controlled_budget(value: ControlledPromptBudget) -> String {
    format!(
        concat!(
            "{{\"trials_per_role\":\"{}\",\"positions\":\"{}\",\"decoder_products\":\"{}\",",
            "\"vocabulary_scores\":\"{}\",\"outcome_comparisons\":\"{}\"}}"
        ),
        value.trials_per_role,
        value.positions,
        value.decoder_products,
        value.vocabulary_scores,
        value.outcome_comparisons,
    )
}

fn role_row(role: PromptControlRole, campaign: &PromptCampaign) -> String {
    let progress = campaign.progress();
    let difference = campaign.presence_difference();
    let experiment = campaign.plan();
    format!(
        concat!(
            "{{\"role\":\"{}\",\"intervention\":\"{}\",\"revision\":\"{}\",\"status\":{},",
            "\"treated_prompt_tokens\":[{}],\"edit\":{{\"start\":\"{}\",\"expected\":[{}],\"replacement\":[{}]}},",
            "\"reservation\":{},\"denominator\":{{\"declared_trials\":\"{}\",\"started_trials\":\"{}\",",
            "\"recorded_trials\":\"{}\",\"unrecorded_started_trials\":\"{}\",\"unstarted_trials\":\"{}\",",
            "\"admission_failures\":\"{}\",\"interrupted_trials\":\"{}\",\"observed_pairs\":\"{}\"}},",
            "\"pattern_presence_difference\":{{\"direction\":\"treated_minus_baseline\",",
            "\"lower_count\":\"{}\",\"upper_count\":\"{}\",\"declared_trials\":\"{}\"}},",
            "\"outcome_comparisons\":\"{}\",\"outcome_table\":[{}],\"trials\":[{}],\"active_report\":{}}}"
        ),
        role_name(role),
        experiment.id(),
        progress.revision,
        campaign_status(progress.status),
        ids(experiment.treated_spec().prompt()),
        experiment.edit().start,
        ids(&experiment.edit().expected),
        ids(&experiment.edit().replacement),
        budget(campaign.reservation()),
        progress.declared_trials,
        progress.started_trials,
        progress.recorded_trials,
        progress.unrecorded_started_trials,
        progress.unstarted_trials,
        progress.admission_failures,
        progress.interrupted_trials,
        progress.outcomes.observed_pairs(),
        difference.lower_count,
        difference.upper_count,
        difference.declared_trials,
        progress.outcome_comparisons,
        outcome_rows(progress.outcomes).join(","),
        trial_rows(campaign).join(","),
        optional_comparison(campaign.active_report()),
    )
}
