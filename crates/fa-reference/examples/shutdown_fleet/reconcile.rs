//! Passive reconciliation of retained visits. No live clock or new recovery work.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::shutdown::coordinator::FileShutdownClockBinding;

pub(super) fn command(
    args: &[String],
    elapsed: &mut impl FnMut() -> Duration,
    loader: Option<&mut LearnedLoader<'_>>,
    out: &mut impl Write,
) -> Result<(), String> {
    if !(2..=6).contains(&args.len()) {
        return Err(USAGE.into());
    }
    // Use the existing coordinator-open and independent custody contract.
    // Only its option pairs are accepted. No phase or new-work selector exists.
    let mut open_args = args.to_vec();
    open_args[0] = "resume".into();
    let (_, prepared, custody) = prepare_command_with_learned(&open_args, elapsed, loader)?;
    let Prepared {
        spec,
        plan,
        learned,
        ..
    } = prepared;
    let bindings: Vec<_> = plan
        .domains()
        .iter()
        .map(|domain| FileShutdownClockBinding {
            domain: domain.id(),
            clock_domain: domain.clock_domain(),
        })
        .collect();
    checkpoint(spec.wall, elapsed)?;
    let mut owner = acquire_coordinator(&spec, &plan, &custody, Mode::Resume)?;
    let before = owner.report();
    let mut timed_out = false;
    let pass = owner
        .reconcile_registered_visits(
            owner.revision(),
            &bindings,
            &learned,
            spec.replay_events,
            |_| {
                timed_out = elapsed() >= spec.wall;
                !timed_out
            },
        )
        .map_err(|error| format!("fleet reconciliation admission refused: {error}"))?;
    report_pass(
        &owner,
        &custody,
        &spec,
        (
            timed_out,
            pass.final_revision(),
            pass.all_observed_drained(),
        ),
        || render::encode_reconciliation(timed_out, &before.visits, &pass),
        elapsed,
        out,
    )
}
