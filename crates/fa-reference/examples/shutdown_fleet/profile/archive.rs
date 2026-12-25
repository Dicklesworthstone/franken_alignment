//! Consume the ORIGINAL retained plan, with independently supplied member profiles.
//! This is alternate input custody, not another shutdown or replay implementation.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::shutdown::MAX_SHUTDOWN_PLAN_BYTES;

pub(super) fn load(
    spec: &Spec,
    archive: &Path,
    configurations: Vec<Config>,
    remaining: &mut usize,
    check: &mut impl FnMut() -> Result<(), String>,
) -> Result<FileShutdownPlan, String> {
    check()?;
    let bytes = charged(archive, MAX_SHUTDOWN_PLAN_BYTES, remaining)?;
    check()?;
    let members = spec
        .members
        .iter()
        .zip(configurations)
        .map(|(member, config)| FileShutdownMember {
            id: member.id,
            directory: config.store,
            profile: config.profile,
        })
        .collect();
    // The original decoder checks the exact full roster, profiles, paths and
    // embedded canonical prefixes. It never opens a domain, acquires a role or
    // turns a retained registration into a successful current observation.
    let plan = FileShutdownPlan::decode(&bytes, members).map_err(err)?;
    if plan.operation() != spec.operation
        || plan.max_attempts() != spec.visits
        || plan.max_head_bytes() != spec.head_bytes
    {
        return Err("retained plan differs from independently selected operation or limits".into());
    }
    check()?;
    Ok(plan)
}

/// Freeze the original registrations without acquiring the coordinator or a member.
pub(in super::super) fn export_plan(
    args: &[String],
    elapsed: &mut impl FnMut() -> Duration,
    loader: &mut LearnedLoader<'_>,
    out: &mut impl std::io::Write,
) -> Result<(), String> {
    let [_, manifest, output] = args else {
        return Err(super::super::USAGE.into());
    };
    let output = path(output.clone())?;
    let manifest = Path::new(manifest);
    let spec = Spec::read(manifest)?;
    if spec.plan_archive.is_some() {
        return Err("prepare-plan requires independent per-member history anchors".into());
    }
    let wall = spec.wall;
    let mut check = || {
        if elapsed() >= wall {
            Err("fleet plan preparation exceeded its deadline".to_owned())
        } else {
            Ok(())
        }
    };
    let prepared = spec.prepare_with_learned(manifest, &mut check, loader)?;
    let mut excluded = vec![prepared.spec.coordinator];
    excluded.extend(
        prepared
            .plan
            .domains()
            .iter()
            .map(|domain| domain.directory().to_owned()),
    );
    check()?;
    let bytes = prepared.plan.encode().map_err(err)?;
    check()?;
    custody::write_new(&output, &excluded, &bytes)?;
    writeln!(
        out,
        "{{\"schema_version\":\"fa.shutdown-fleet-plan-prepared/1\",\"operation\":\"{}\",\"members\":{},\"archive_bytes\":{}}}",
        prepared.plan.operation(),
        prepared.plan.domains().len(),
        bytes.len(),
    )
    .and_then(|()| out.flush())
    .map_err(|error| format!("fleet plan retained but report output failed: {error}"))
}

#[cfg(test)]
#[path = "archive/tests.rs"]
mod tests;
