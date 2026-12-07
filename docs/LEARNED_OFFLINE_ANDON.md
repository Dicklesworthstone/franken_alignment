# Maintain learned Andon accounting while inference stays paused

## Capability

A recovered, numerically quiescent learned owner can register an original Andon
occurrence window and apply an independently qualified joint helper-weight
promotion without resuming actor inference. This includes the original recipe's
settled raw-residual or owned learned-KV predictor. This completes a useful recovery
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
- Prediction is either absent from both the original recipe and owner, or is
  the exact raw-residual or owned learned-KV pre-output predictor required by
  that recipe. A standalone lane or replacement predictor cannot satisfy this
  match.
- The owner is neither stopped nor suspended.
- Promotion additionally has the original immutable joint credibility policy.

For a predictive owner, its original request and forecast must both be settled,
with no lost coverage or crossed sequential-evidence boundary. The original
numerical source must remain `Ready` without a host failure. Window registration
can retain a settled predictor whose finite job allowance is exhausted.
Promotion additionally checks the original current-policy binding and remaining
prediction and owned-lane work allowances. Neither operation renews those
allowances, resets the evidence sequence or changes the predictor.

A plain source-native decoder cannot use this learned exception. A pending step
or reset remains governed by its original admission rules. The existing rules
for ordinary active owners and exact already-acknowledged retries remain in
force. This boundary does not make every credibility event admissible while
paused.

## Original operations and recovery

Recover with the complete independently retained learned/evaluation/Andon
contract and exact history anchor through the existing
[`FileAndonLearnedRecovery`](LEARNED_ANDON_RECOVERY.md) or its separately selected
mediated composition. A recipe-required predictor selects the existing sealed
`FilePredictiveAndonLearnedRecovery` or
`FilePredictiveMediatedAndonLearnedRecovery` instead. These cursors verify the
original predictor, complete accounting/guard contract and exact numerical
history before exposing a recovered owner. A successful recovery still performs its original Fence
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

The separately funded live predictive credibility-promotion port retains its
existing active-owner checks. The paused predictive exception applies to the
original full-owner accounting operations used by offline maintenance; it does
not issue that live port or relax its admission.

## Run an explicit offline maintenance command

The Linux `supervise_publication` executable provides a distinct offline command:

```sh
supervise_publication maintain-learned-andon CONFIG LEARNED_RECIPE ANDON_PROFILE \
  register-window WINDOW_JSON \
  --history-anchor /custody/before.bin \
  --retain-history-anchor /custody/after-window.bin
```

The complete grammar is:

```text
maintain-learned-andon CONFIG LEARNED_RECIPE ANDON_PROFILE
  register-window|promote REQUEST_JSON
  --history-anchor INPUT --retain-history-anchor NEW_OUTPUT
  [--topology-profile PROFILE]
```

It reopens an existing owner through the original historical recipe loader. The
exact model/codec/recipe assets, original configuration, accounting contract,
complete current window inventory and independent history remain required.
Predictive recipes additionally retain their exact original forecast assets.
Recipes requiring a held-out joint publication guard remain outside this
offline command's supported accounted recovery composition.
Current policy, credential epoch, campaign and publication requirements are
preserved. The command creates no actor, helper, human-review or evaluator
listener, opens no live evidence, observed identity, live credential material or
next-topology source, and never resumes generation.

Window registration accepts the original marginal `/1` or joint `/2` Andon
profile. The request uses the existing `fa.native-andon-window/1` schema:

```json
{
  "schema_version": "fa.native-andon-window/1",
  "window": 2,
  "start": 100,
  "end": 200,
  "false_stops_allowed": 2,
  "cost_per_stop": 9
}
```

These numbers illustrate the shape. Supply the actual independently selected
immutable budget in the original elapsed-clock domain. The command requires the
configured Unix-millisecond clock domain; registration itself samples no clock
and appends no Time. Existing overlaps and changed retries retain their original
refusal behavior.

After registration, add that exact budget to independently retained
`current_windows` without changing `initial_windows`. Use the new history and
selected source checkpoint for subsequent recovery. The existing
[historical learned evaluator](LIVE_ANDON_EVALUATION.md) can then retry the
original delayed label. Maintenance does not manufacture that label.

When the original marginal and joint evidence qualifies, select the original
joint `/2` profile and explicit promotion request:

```sh
supervise_publication maintain-learned-andon CONFIG LEARNED_RECIPE JOINT_ANDON_PROFILE \
  promote PROMOTION_JSON \
  --history-anchor /custody/after-labels.bin \
  --retain-history-anchor /custody/after-promotion.bin
```

`PROMOTION_JSON` retains the `fa.native-andon-promotion/1` fields: `operation`,
`expected_control_sequence`, `expected_authority_epoch` and
`expected_evaluation_revision`. A new request names the actual predecessor after
this invocation's original recovery Fence. Topology withdrawal can also advance
authority; do not assume a uniform epoch delta. An exact acknowledged retry
supplies its unchanged original request. The command does not rewrite expected
counters or choose caller weights.

Both operations use one-event original replay quanta and a deadline veto at
Ready before the sole Fence. Promotion reuses the standalone native operator's
transition: exact receipts require no new clock, while a new promotion performs
original time and qualification checks. A final deadline check follows both
retention attempts and output delivery. Late output cannot turn an expired
invocation into success.

### Retain topology and history together

Append `--topology-profile PROFILE` for an already mediated owner. The profile
must be the existing `fa.mediated-submit/2`, with a retained `source_checkpoint`
matching `--history-anchor` and a distinct new `retain_checkpoint` output.
Initial topology/inventory declarations remain required. Next-source paths are
checked for custody conflicts but are neither opened nor certified.

The pair must describe the complete canonical image. A genuine later journal
event makes an older pair insufficient; the command refuses before numerical
replay or Fence. The recovered observer remains unbound. Existing exact
checkpoint methods carry only the allowed Fence/window or Fence/Time/promotion
interval, with unchanged source documents, cumulative work and operation floor.
Accounting maintenance cannot infer renewed source allowance or certification.
The predictive mediated cursor preserves the same complete-pair check. It keeps
the original topology observer unbound for this exact export and discards the
recovered prediction, human, evaluator and governance roles without using them.

### Interpret the acknowledged result

The bounded result uses `fa.learned-andon-maintenance/1`:

| Result fields | Meaning |
| --- | --- |
| `operation`, `outcome` | The selected operation and actual `applied`, `already_applied` or `refused` result. |
| `journal_revision`, `control_sequence`, `authority_epoch`, `evaluation_revision` | Original acknowledged counters as decimal strings. |
| `history_anchor_retained` | Whether the independent successor history export succeeded. |
| `topology_checkpoint_retained`, `source_checkpoint_revision` | Separate source-export result and captured cut; `null` when topology is unselected. |
| `paused`, `pending_numerical_step`, `sampled_draws`, `admitted_tokens` | Original numerical observations, including cumulative admitted work. These values grant no resume authority. |
| `charged`, `reserved`, `executions` | Original effect accounting as decimal strings. |
| `promotion` | Metadata from the original receipt, present only for applied or exact-retried promotion. |

A healthy refusal after Fence still retains its acknowledged successor. An
operation can apply while one export or final output fails; preserve the exit
status, result, original store and every successful archive. A missing member
of a selected pair remains incomplete custody. Both outputs are attempted and
the mutation is never retried automatically. Poisoned persistence reports an
unconfirmed outcome and exports no stale in-memory successor.

## Verification status

The existing authored regressions exercise the original numerical owner and
accounting machinery. Positive cases preserve the complete numerical snapshot,
paused state and a real charged Unknown through registration, joint promotion,
exact retries and another anchored recovery. Other cases check window-port
preflight/mutation agreement, pending numerical and reset states, Stop, current
time and exact predecessor requirements, marginal-only accounting, both raw and
owned predictors, and a quiescent source-native decoder.

The existing operator regression definitions use original learned historical and mediated fixtures for
maintenance, delayed independent labels, qualified promotion, complete-cut
refusal and output/deadline failures. Authored tests and source inspection remain
distinct from runtime qualification.

The predictive extension adds five regression definitions: two native and three
operator tests. Raw and owned native cases retain an exhausted predictor and
prior false-stop cost across window registration/replay, and preserve original
samples, charged effects and paused numerics across a genuinely qualified joint
weight change. A qualified but exhausted predictor still refuses promotion
without writes while permitting window registration. The existing unanswered
forecast refusal now explicitly acquires that forecast before Fence and checks
its retained coverage-loss state. Command fixtures cover marginal and joint
delayed-label repair, changed forecast-allowance refusal before Fence, and exact
paired history/source retention without live source files.

Independent source review and qualified `nightly-2026-09-08` Rust 2024 syntax
parsing passed for all twelve changed Rust files; the three added regression
modules were formatted with the same dated formatter. These checks do not
establish runtime execution. Required RCH compilation, tests, full-workspace
formatting, Clippy and the complete gate remain pending because the launcher is
unavailable. No production
qualification or Beads gate is closed.
