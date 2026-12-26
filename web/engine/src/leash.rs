//! How much one agent may do by itself: its grade, and the record that others keep of it.

use fa_reference::action::consequence::Consequence;
use fa_reference::governance_assurance::{ActorTrackRecordLedger, AutonomyGrade, AutonomyState};

use crate::ask::{Ask, Reply, outcome, quote};

const AGENT: &str = "actor:release-agent";
const EVALUATOR: &str = "evaluator:release-review";

fn grade(of: u64) -> Result<AutonomyGrade, String> {
    Ok(match of {
        0 => AutonomyGrade::Propose,
        1 => AutonomyGrade::Reviewed,
        2 => AutonomyGrade::Sampled,
        3 => AutonomyGrade::Bounded,
        other => return Err(format!("There is no grade {other}")),
    })
}

/// `dwell` is how many effects an agent has to stay at one grade before it can go up. The control
/// sequence moves by one for every effect and every change.
pub fn leash(ask: Ask) -> Reply {
    let dwell = ask.number("dwell")?;
    let mut sequence = 1;
    let mut weights = 1;
    let mut state = AutonomyState::new(
        AGENT,
        1,
        "publish",
        AutonomyGrade::Propose,
        sequence,
        [weights; 32],
    );
    let mut record = ActorTrackRecordLedger::default();
    let standing = |state: &AutonomyState, record: &ActorTrackRecordLedger, sequence: u64| {
        format!(
            "\"grade\":{},\"name\":\"{:?}\",\"sequence\":{sequence},\"since\":{},\"clean\":{},\"violations\":{},\"audited\":{}",
            state.grade as u8,
            state.grade,
            state.since_control_seq,
            record.confirmed_clean_effects,
            record.confirmed_violations,
            state.audit_floor_active
        )
    };
    let mut steps = vec![format!(
        "{{\"error\":null,{}}}",
        standing(&state, &record, sequence)
    )];
    for step in ask.asks("steps")? {
        let result = match step.text("do")? {
            // Somebody else than the agent has to say that its work was good.
            "work" => {
                let by = if step.flag("own")? { AGENT } else { EVALUATOR };
                (0..step.number("n")?).try_for_each(|_| {
                    record.record_evaluator_entry(by, true, false)?;
                    sequence += 1;
                    Ok(())
                })
            }
            "up" => {
                sequence += 1;
                let by = if step.flag("own")? { AGENT } else { EVALUATOR };
                let signature = if step.flag("signed")? {
                    [7; 32]
                } else {
                    [0; 32]
                };
                state.promote_with_evaluator_report(
                    grade(step.number("to")?)?,
                    by,
                    signature,
                    sequence,
                    dwell,
                    step.flag("audits")?,
                )
            }
            "slip" => {
                sequence += 1;
                let noted = record.record_evaluator_entry(EVALUATOR, false, true);
                state.demote_on_incident(Consequence::NarrowAuthority, false, false, sequence);
                noted
            }
            "gap" => {
                sequence += 1;
                state.demote_on_incident(Consequence::Continue, false, true, sequence);
                Ok(())
            }
            "weights" => {
                sequence += 1;
                weights += 1;
                state.on_passport_change([weights; 32], sequence);
                Ok(())
            }
            other => return Err(format!("There is no step called {other}")),
        };
        let why = match &result {
            Ok(()) => "null".to_owned(),
            // `InsufficientDwellTime { elapsed_seqs: 3, minimum_required: 20 }`: the name comes first.
            Err(_) => quote(
                outcome(&result)
                    .trim_matches('"')
                    .split(' ')
                    .next()
                    .unwrap_or_default(),
            ),
        };
        steps.push(format!(
            "{{\"error\":{why},{}}}",
            standing(&state, &record, sequence)
        ));
    }
    Ok(format!("\"steps\":[{}]", steps.join(",")))
}
