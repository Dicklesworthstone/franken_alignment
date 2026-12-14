# Live learned-stream reset capability

The same original grant and Tower abstraction also supports the
[native decoder backend](LIVE_NATIVE_STREAM_RESET.md), with a distinct budget
and one frozen-history completion transaction. The learned wire forms and
two-stage protocol documented here retain their existing meanings.

This scoped FA-108/FA-138 implementation connects the existing paired
learned-stream reset to an independently granted Tower operator. The socket
route queues an immutable instruction. The trusted original supervisor
separately advances historical replay and acknowledges each native reset stage.

## Original custody and finite work

`FileActorSupervisor::learned_stream_reset_port` selects one original live
grant with explicit query count, operation count, per-stage history ceiling,
cumulative numerical replay allowance and a componentwise restart-audit/cache
ceiling. The same gateway cannot replace a spent, revoked or dropped grant.
Port clones hold weak custody; they cannot retain the owner or its store lock.

Each entered operation reserves twice the maximum history length before
retaining its key: one complete prefix for intent preparation and one for
completion. Adopted tails must remain within those fixed ceilings. The
reservation is never refunded on early refusal, partial work, revocation or
storage failure. Verified-event progress reports actual successfully reduced
records separately from that conservative reservation. Each operation's audit
budget must fit every independently granted component.

The grant exposes no actor bytes, numerical tensors, model parameters, mutable
owner, publication permit or replacement checkpoint. Capability discovery
reports its four finite limits without spending a query or checking current
reset eligibility.

## Scheduling and acknowledgment

Only the trusted supervisor can open a reset opportunity through
`set_stream_reset_opportunity`. A Next query cannot pause generation or open a
window. Hosts must arrange a quiet boundary, retain the full native cut while
the operator selects work, and continue checking independent Stop and finite
deadlines.

`advance_stream_reset` performs at most one selected replay quantum or one
separate original finalizer. Both Ready phases return to the host before the
subsequent finalizer, allowing another Stop check before Begin or the restart
audit. The full caller predecessor is exact at enqueue. Subsequent trusted
advances may explicitly adopt an appended source/time tail only while the
original control, actor, authority, numerical position and native admission
remain valid, and within the prepaid bound. The live service normally keeps
that cut frozen.

| Phase | Meaning |
| --- | --- |
| `pending` | Immutable request queued; no native Begin or reset acknowledged. |
| `preparing_intent` | Bounded replay of the original intent predecessor. |
| `intent_ready` | Verified intent candidate; finalizer has not run. |
| `begun` | Original Begin acknowledged; unresolved reset remains durable. |
| `preparing_completion` | Bounded replay including the original Begin. |
| `completion_ready` | Verified completion candidate; audit has not run. |
| `completed` | Native completion acknowledged, containing restoration, suspension, or an acknowledged refusal. |
| `failed` | No completion acknowledgment; entered work remains spent. |

Only `completed` carries a post-write basis and completion. A successful
completion still needs `control.restored == true` before generation can
resume. The final actor revision includes the original numerical
synchronization after the containment receipt; it is one greater than that
receipt's actor revision when restoration succeeds.

A dropped custodian, unwind, Stop, stale predecessor or poisoned store cannot
restart a discarded private task. An acknowledged Begin remains pending after
loss and requires the original guarded recovery workflow. A faulted or lost
owner returns Unknown even when a local historical cache exists. Exact
same-key retries observe progress or the historical outcome while the same
healthy original owner and grant survive; changed instructions conflict.

Historical events and the final budgeted audit/encoding/storage operations
remain synchronous. Event quanta provide scheduling opportunities, not a hard
wall-clock interruption guarantee.

## Closed Tower contract

Only an explicit control-operator mount with Permit purpose can install and
use this capability. Original actor, observer and receipt-only reconciliation
mounts do not gain Reset authority. A foreign-owner installation is rejected
and withdraws the prior installation.

A Next request selects `action: "learned_stream_reset"`, a nonzero operation
and a complete selection containing checkpoint ID, first incident control
sequence, review binding, canonical retained targets and every restart-budget
component. The strict decoder accepts canonical decimal strings, a lowercase
64-character evidence-root digest, exact fields and bounded target lists.
There are no implicit budget defaults.

A known eligible `fa.stream-reset-next/1` result includes a complete Reset
action. It fixes the full native scope, journal revision, control sequence,
actor revision, authority epoch and recorded time, as well as the exact mount
generation. The action's idempotency key is the decimal reset operation. A
plan is historical observation and reserves no predecessor or mutation.

Reset uses `kind: "learned_stream"` and requires the complete exact action.
`fa.stream-reset/1` retains that selection and expected basis, reports the
phase and verified-event count, and distinguishes acknowledged native refusal
from failure without acknowledgment. It never claims a publication attempt or
current eligibility. Only explicit same-key requests observe later progress;
the response does not authorize automatic transport retry.

The first incident sequence remains a supervisor declaration, with the
original strict relation
`checkpoint.control_sequence < first_incident_sequence <= current.control_sequence`.
Numerical steps alone need not advance the control clock. An operator must
supply an actual independently authorized incident/control transition; the
reset adapter manufactures no incident history.

Reset preserves spent rights, dispatched/published liabilities, revocation,
incident escalation and cumulative numerical/audit work. Restored live evidence
starts empty. The next effect still requires current source evidence, fresh
congress review and the separate human publication key.

## Select the live publication service

An ordinary learned publication service can opt in through its
existing independently authenticated operator profile. Select
`functional_restart` in the original bootstrap configuration, an explicit
healthy generation checkpoint, and exactly one reset opportunity. The
checkpoint ID must match in both profiles. The pause draw count must be at or
after capture; it is a cumulative original sampled-draw count.

```text
supervise_publication create-learned-generated CONFIG LEARNED_RECIPE REVIEWER_PROFILE \
  --actor-profile ACTOR_PROFILE \
  --operator-profile OPERATOR_PROFILE --tower-generation 41 \
  --checkpoint-before-generation CHECKPOINT_PROFILE
```

For the two-token `xy` fixture prompt before its first sample, the checkpoint file
is:

```json
{
  "schema": "fa.learned-generation-checkpoint/1",
  "checkpoint": "1",
  "expected_position": "2",
  "expected_sampled_draws": "0"
}
```

Those coordinates describe that fixture, not an arbitrary model or history.
Select the actual original quiet boundary for the chosen recipe. Existing
source, actor, reviewer, optional topology and independent archive requirements
still apply. Required owned prediction is supported only by the explicit fresh
prompt-audit mode described below. Newly created governed resident sequences can
retain their governor with either no predictor or an explicitly selected owned
prompt-audit predictor whose immutable policy domain covers the bootstrap and
effective policies. Nonpredictive sequences also support independently anchored
recovery as described below. Required raw prediction, legacy or disabled owned
reset, and receipt-only historical service remain unsupported. Loaded-dependent
admission rejects incompatible selections before clock, source, listener or
store startup. Recipe and asset loading may precede those checks.

Add the following `stream_reset` member to the existing operator profile.
The enclosing profile still requires its original scope, peer identities,
socket, transport limits and finite service lifetime. Profile counters are
JSON numbers; Tower request coordinates and budgets are decimal strings.

```json
{
  "stream_reset": {
    "checkpoint": 1,
    "pause_after_sampled_draws": 1,
    "queries": 128,
    "operations": 1,
    "max_replay_events": 4096,
    "numerical_replay_events": 8192,
    "authority": "reset_original_learned_stream",
    "max_reset_budget": {
      "cache_values": 1024,
      "audit": {
        "preparation": {
          "compression": {
            "source_values": 1000,
            "encoded_bytes": 65536,
            "work_units": 1000000
          },
          "source_check": {
            "source_values": 1000,
            "encoded_bytes": 65536,
            "reconstruction_products": 1000000
          }
        },
        "monitoring": {
          "encoded_bytes": 65536,
          "probe_coordinates": 10000,
          "reconstruction_products": 1000000,
          "materialized_values": 256,
          "refinements": 64
        }
      }
    }
  }
}
```

These are illustrative finite bounds, not production defaults or a restart
qualification. Select sufficient original recipe limits independently.
The live service permits exactly one operation and requires
`numerical_replay_events == 2 * max_replay_events`. This pays both bounded
prefixes before queue acceptance. A request can select a lower audit/cache
budget but cannot exceed any granted component.

The scheduler opens the opportunity only after the selected checkpoint was
acknowledged and generation reaches the exact quiet draw boundary with no
pending step. It drops private transient preparation/carry, retains the
original native owner, and services operator frames and independent Stop
without normal source/time/generation appends. A clean client disconnect
allows an explicit authenticated reconnect under the same retained limits;
it does not renew or revoke the grant. Transport failure, truncated input,
expiry or exhausted service custody retires the grant and prevents further
reset work. The finite wall deadline still applies while awaiting selection. Retained
evaluator work is deferred during the quiet window and resumes afterward with
its original custody and allowances.

A resident sequence selects capture only on its first Message. Later entries
run the same audience, mode and service admission checks while retaining the
original consumed-or-armed window. They do not require a new checkpoint profile
or receive a new reset grant. Supported owned predictive successors retain the
same original consistency observer and its remaining forecast allowance.
Governed successors retain the same original governor and promotion allowance;
they cannot select another capture or reset grant.

### Keep the original governor through containment

A newly created resident sequence can combine this original first-Message
checkpoint and one reset opportunity with the existing `--campaign-profile`,
`--governor-profile`, and independently budgeted operator `policy_promotion`
selection. It may use no predictor, or the original owned K/V prompt-audit
predictor under a predeclared exact policy domain. All original campaign,
credential, endpoint and output custody checks still apply. Independently
anchored nonpredictive recovery selects a fresh capture as described below;
it never imports an old campaign approval into a reset window.

```text
supervise_publication serve-learned-generated CONFIG SEQUENCE_PROFILE REVIEWER_PROFILE \
  --campaign-profile CAMPAIGN_PROFILE --governor-profile GOVERNOR_PROFILE \
  --operator-profile OPERATOR_PROFILE --tower-generation 41 \
  --checkpoint-before-generation CHECKPOINT_PROFILE
```

The scheduler defers governor callbacks only while the original reset window is
open. It retains the same governor service, native role, prepared reports,
historical response cache and spent allowances. Wall time continues to elapse;
deferral supplies no extra campaign, query, numerical replay, connection or
service lifetime. Independent Stop and the original operator deadline remain
live between every bounded replay stage. The governor resumes through its
existing lifetime and quota checks after the window closes.

The actor checkpoint does not contain the effective policy or campaign history.
Reset keeps both outside the restored actor state, clears publication approval
and advances the original revocation frontier. A pre-reset campaign approval
can remain historically Approved, but its exact history stamp no longer matches
the restored owner and cannot authorize a new promotion. An already effective
policy is not rolled back. Historical cached responses neither reissue an
approval nor repeat its original mutation.

Fresh governance still requires the separately authenticated governor's complete
campaign review and explicit approval, followed by the independent operator's
paid Promote action at the exact current cut. That policy approval supplies no
human publication key. Later Messages and Finish keep the original governor,
campaign expenditure and consumed reset window, and every publication requires
fresh native review and its own independent human decision.

### Keep owned forecasting through governed prompt containment

For the predictive composition, every resident recipe selects
`fa.learned-forecast/5` with `source.kind: "owned_learned_kv"`,
`reset: "owned_prompt_audit"`, and the same complete, non-null `policy_domain`.
Its first policy must equal the configured bootstrap policy, and its members
must include the independently selected effective policy. Direct service
admission applies the same checks as command preflight; a missing domain or a
different policy at the same generation cannot borrow governance authority.

Both the captured checkpoint and the reset opportunity must have zero sampled
draws at the complete original prompt. The existing scheduler retains the
original forecast observer without acquiring a Message handle until reset
completes. It does not grant another prediction, replay allowance or sampling
attempt. A raw predictor, a legacy or disabled owned reset, a pause after
sampling, or a later entry selecting another checkpoint still refuses.

After restoration, the first required forecast uses the restored actor revision.
A subsequent paid policy promotion must select a policy from the original
domain. Later Messages use fresh forecasts under that effective policy while
earlier forecast receipts retain their original policy identity. Each release
still needs new helper review and its independent human key; a rejected later
Message cannot be converted into Finish or a retry by resetting the observer.
Stop remains live during the quiet reset window, including partial operator
frames.

The service regression definitions cover reset followed by a settled forecast,
independent policy promotion, a later forecast and separately approved Finish,
plus human rejection, Stop and exact-domain admission controls. They have not
been compiled or executed in this environment.

### Reset a governed recovered Message from a fresh capture

An explicitly anchored nonpredictive `serve-learned-generated` invocation can
retain the same live reset selection while recovering an original remaining
Message. It requires `--history-anchor`, complete current
`fa.learned-recovery-policy/2` policy/campaign expectations, the independent
governor and the separately funded operator. Creation's `--campaign-profile`
does not install or replace a recovery guard.

Select `--checkpoint-before-generation` with a new checkpoint ID and the exact
numerical position and cumulative sampled-draw count of the first remaining
Message's quiet capture. Use `--after-message` only for its original confirmed
predecessor, or `--continue-generation` for the retained unsubmitted generation.
A Finish-only suffix cannot capture a new Message checkpoint.

The existing native owner verifies the independent history before its sole
recovery Fence. The same original checkpoint admission rejects an existing ID
or crossed numerical cut before live generation. Capture is then acknowledged
by that recovered owner at the selected quiet boundary before the reset window
can open. No historical capture is silently adopted as a new checkpoint, and
an already pending reset remains subject to its separate guarded completion
workflow.

A refusal after the Fence preserves the actual acknowledged recovery history
through the existing selected retention path. Mediated recovery additionally
keeps its exact paired source checkpoint and independently admitted new source
and history outputs. The new service's explicit finite transport and replay
grants do not replenish lifetime numerical work, source spending, effect rights
or incident history. Reset keeps the current effective policy and old campaign
dispositions outside restored actor state; even discarded sampled work remains
charged.

The same invocation governor defers during the reset window and resumes under
its original deadline and remaining allowance. Independent Stop remains live
between reset stages. Every later Message and Finish requires fresh native
review and a separate human decision. Historical campaign approval supplies no
new promotion authority after recovery or restoration.

Recovered publication, independent-human rejection, Stop and fresh-checkpoint
refusal regression definitions accompany this source change. They remain
unexecuted: the required RCH runner is absent and execution-workspace access was
intermittently unavailable. Source/API review is separate from compilation,
qualified formatting, Clippy and runtime qualification. No bead or gate closes.

### Required owned forecasts at the original prompt

The existing `fa.learned-forecast/2` recipe must explicitly select
`reset: "owned_prompt_audit"` with `source.kind: "owned_learned_kv"`.
Both checkpoint `expected_sampled_draws` and operator
`pause_after_sampled_draws` must be zero. The checkpoint must describe the
complete original prompt. A legacy forecast, a disabled reset profile, a raw
residual predictor or a pause after sampling cannot enter this composition.

The scheduler captures the prompt, checks Stop, and opens the quiet opportunity
before acquiring a forecast Message handle. It verifies that the original
prediction session and observer are still present, no Message has started and
no lifetime sample attempt has occurred. It retains that same session across
the reset. Missing custody or an already acquired handle fails before the
opportunity opens; dropping or recreating a forecast cannot repair it.

Native completion reserves and performs the original fresh cache audits. Its
allowance must cover the full prompt and every selected K/V tap; the two-token
fixture with both key and value taps needs four audit rows. Acknowledged
restoration still advances the actor revision and preserves spent work. Only
after the next Stop/source turn can the retained observer acquire the required
forecast against that restored revision. A complete forecast, fresh helper
review and a separate human key remain necessary for the later effect. Reset
does not replenish prediction counts, audit work or numerical lifetime limits.

The regression definitions include post-reset human approve/reject twins and
resident Message/Message/Finish with one original observer. They are synthetic
functional controls, not calibration or restart-quality evidence. Compilation,
execution and the qualified RCH gate remain pending.

### Select and observe the operation

Prepare an explicit Next document using the closed contract above:
`action: "learned_stream_reset"`, a fresh nonzero operation and complete
`selection`. Use the actual captured checkpoint, independently selected
review binding and retained targets, all restart-budget fields, and a genuine
postcheckpoint incident/control frontier. The authenticated client sends only
documents explicitly supplied by the operator:

```text
supervise_publication tower-operator-exchange OPERATOR_PROFILE NEXT_REQUEST
supervise_publication tower-operator-exchange OPERATOR_PROFILE RESET_ACTION
supervise_publication tower-operator-exchange OPERATOR_PROFILE RESET_ACTION RESET_ACTION
```

Inspect the Next response. While the configured window has not opened,
`outside_opportunity` offers no action and performs no pause. Other blocked
plans remain explicit observations. When eligible, copy the complete returned
action into `RESET_ACTION`, preserving every coordinate and idempotency key.
Select that action explicitly; a Next plan never authorizes the client to send
it automatically. Later explicitly supplied same-key documents observe the
retained queued/progress/completed result without another operation.

If a separate target restriction is the real postcheckpoint intervention,
provision the existing independent `narrowing` grant and perform its own
Next/Narrow workflow first. Use the resulting native control sequence as the
declared first incident frontier. This is the actual transition exercised by
the fixture. A synthetic counter increment or an inference from sampled tokens
does not establish the required incident order.

The client validates all selected request audiences before connecting. For
each authenticated response it checks the exact envelope identity, original
registration, complete selection, predecessor, phase, bounded progress and
completion relationships before printing it or sending a later document.
Unknown global observations remain Unknown; a queued receipt cannot be
relabeled as restoration, current eligibility or effect authority. An invalid
reply emits nothing for that document and ends the sequence.

Every terminal reset outcome consumes the selected window. The service
resumes normal work only after acknowledged completion with
`control.restored: true`. Before reacquiring source/time or resuming
the original generation, the host performs a new independent Stop check.
It creates a fresh transient generation session at the restored native
revision. An acknowledged audit refusal, suspension or failed operation ends
this continuation; it does not create an automatic reset retry or publication.

The command regressions exercise the original numerical fixture through the
public CLI and real authenticated sockets: explicit Next/Narrow/Next/Reset,
bounded same-key progress requests, generated output after restore, and separate
human approve/reject outcomes. Additional cases cover Stop during a partial
operator frame and incompatible selections before live authority starts.
Client protocol cases reject premature completion, altered audiences,
misbound revisions, invented authority/eligibility/global observations and
malformed authenticated replies before any later request. All remain authored
source regressions pending the required remote execution gate.

## Regression and qualification boundary

Native original-owner tests cover grant lifetime, shared finite spending,
immutable retries, explicit readiness boundaries, Stop/fence before finalization,
revocation around Begin, owner/store-lock loss, stale cuts and storage failure.
Tower tests exercise real learned owners through request decoding, no-spend
capability discovery, closed opportunities, queued-to-completed progress,
strict wire identities, malformed data, authorization and foreign custody.
Existing reset/recovery and operator-capability tests remain intact.

Independent source review is complete. Compilation, qualified formatting,
runtime tests, compile-fail execution, Clippy and required RCH qualification
remain pending because the genuine remote runner is unavailable. Syntax-only
parsing with the cached older formatter does not qualify these new sources. No
production gate, behavioral claim or bead is closed.

See [cooperative native reset stages](COOPERATIVE_STREAM_RESET.md),
[stream containment](LEARNED_STREAM_CONTAINMENT.md), and
[pending reset recovery](PENDING_LEARNED_RESET_RECOVERY.md).
