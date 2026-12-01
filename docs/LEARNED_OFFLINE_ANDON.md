# Maintain learned Andon accounting while inference stays paused

## Capability

A recovered, numerically quiescent learned owner can register an original Andon
occurrence window and apply an independently qualified joint helper-weight
promotion without resuming actor inference. This completes a useful recovery
boundary: delayed accounting maintenance no longer requires making the numerical
owner eligible for new generation first.

The implementation extends the original decoder admission predicate for only
`Credibility::AndonWindow` and `Credibility::Promote`. Live window preflight and
semantic journal replay use that same predicate. Original ledger, evaluation,
promotion, persistence and recovery reducers remain authoritative. This serves
plan sections 9.9, 11.2, 16.4 and 16.9 and the existing FI-A08/A13/A18 accounting
and independent-evaluation contracts. The registered operations remain
`register-andon-window` and `promote`; no new effect or numerical verb is added.

## Exact admission boundary

The paused-owner exception requires all of the following:

- The original owner is learned and has an installed Andon contract.
- Numerical inference is paused, with no pending native generation, learned step
  or learned reset.
- No raw, owned or other action-prediction contract is installed or required by
  the original recipe.
- The owner is neither stopped nor suspended.
- Promotion additionally has the original immutable joint credibility policy.

A plain source-native decoder cannot use this learned exception. A pending step
or reset remains governed by its original admission rules. The existing rules
for ordinary active owners and exact already-acknowledged retries remain in
force. This boundary does not make every credibility event admissible while
paused.

## Original operations and recovery

Recover with the complete independently retained learned/evaluation/Andon
contract and exact history anchor through the existing
[`FileAndonLearnedRecovery`](LEARNED_ANDON_RECOVERY.md) or its separately selected
mediated composition. A successful recovery still performs its original Fence
and leaves numerical inference paused. Window registration does not obtain a
fresh source observation, resume inference or supply a case label.

Call `FileOversight::register_andon_window` with the exact independently selected
`AndonBudget`. The original immutable, nonoverlapping window law decides
admission. Existing windows cannot be enlarged or replaced. A successful new
registration returns `true`; an exact already-registered window retains its
native no-write `false` result. After a new registration, independently retain
the complete current window inventory and successor history before later
recovery. A newly registered occurrence window may then allow the original
independent evaluator to retry its previously blocked benign assessment.

Call `FileOversight::promote_credibility` with the original
`FileCredibilityUpdate`. Promotion still needs a current clock, exact
control-sequence/authority-epoch/evaluation predecessor, qualified original
marginal evidence and qualified original joint replay. Caller-supplied weights
or truth cannot replace that evidence. A new promotion withdraws original
human/effect keys, identity and policy-campaign approval through their existing
reducers. Its deterministic receipt and exact native retry behavior remain
unchanged.

The numerical actor/cache/sampler snapshot, generation counters, RNG work and
paused state remain intact across both operations and subsequent original
replay. Charged Unknown effects remain charged; they are separate external
liabilities, not unfinished numerical steps. Accounting maintenance performs no
settlement, source refresh, payload publication or numerical reset. Later
effects still require their original fresh source, helper review and human
approval.

The existing finite numerical window port uses the same original preflight and
mutation boundary. A plan spends no mutation and cannot reserve its predecessor;
entered original replay consumes the separately provisioned allowance. This
change grants no new port or authority to an actor.

## Verification status

Eight authored regression definitions exercise the original numerical owner and
accounting machinery. Positive cases preserve the complete numerical snapshot,
paused state and a real charged Unknown through registration, joint promotion,
exact retries and another anchored recovery. Other cases check window-port
preflight/mutation agreement, pending numerical and reset states, Stop, current
time and exact predecessor requirements, marginal-only accounting, both raw and
owned predictors, and a quiescent source-native decoder.

Independent source review and Rust grammar/whitespace checks do not establish
runtime execution. Required RCH compilation, tests, formatting, Clippy and the
complete gate remain pending because the launcher is unavailable. No production
qualification or Beads gate is closed.
