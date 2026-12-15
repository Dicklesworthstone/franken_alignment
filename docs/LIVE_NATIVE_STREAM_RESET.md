# Live native stream reset

The existing supervisor grant and Tower Reset route support the original native
decoder alongside the learned K/V backend. Native reset uses its typed
receipt-confirmed checkpoint and original durable finalizer. It creates no
second ledger, publication authority or replacement actor owner.

## Original custody and finite work

`FileActorSupervisor::decoder_stream_reset_port` takes independent query and
operation limits, maximum history length, cumulative replay allowance and
`DecoderBudget`. It returns the existing weak operator port and nonclone grant
custodian. A selected grant cannot be replaced after exhaustion or revocation.

`FileStreamResetBudget::{Native, Learned}` keeps original native scalar-product
and learned cache/audit budgets distinct. Selection constructors accept either
original budget through `Into`; budget accessors return the tagged type. Backend
mismatch refuses. Native ceilings retain `MAX_DECODER_PRODUCTS`.

Each native operation prepays one complete maximum history prefix and one
operation slot before retaining its key. Learned reset still prepays two prefixes
for Begin and completion. Refusal, partial work, cancellation and lost custody
refund none of these allowances. Actual verified-event counts remain separate.

## Scheduling and acknowledgment

Only the trusted original supervisor opens an opportunity. Next cannot pause
generation. Native reset requires the same complete receipt-confirmed audience,
an unfinished stream, no pending generation and no sent, Unknown or unconfirmed
publication. Pending generation must first complete or be explicitly cancelled
through its original API. Required source, prediction and authority checks remain.

The declared first incident sequence must already exist strictly after capture.
The route manufactures no incident or causal provenance. Native phases are
`pending`, `preparing_completion`, `completion_ready`, then `completed` or
`failed`. There is no synthetic Begin. Ready returns before the separate original
finalizer, allowing independent Stop/deadline checks between all quanta.

Native preparation freezes the complete journal/control/actor/authority/time
predecessor. An intervening append refuses; no tail is adopted. Ready/Completed
report exactly that frozen event count. Completion appends one original reset
event and may acknowledge restoration, suspension or numerical refusal. Failure
without acknowledgment has neither completion nor a post-write basis.

`FileSupervisedDriver::advance_stream_reset` runs the same original grant and
maintains current helper/key custody before return or resumed unwind. Healthy
preflight refusal preserves valid work; entered failure retains original spent
rights, revocation, reservations and uncertain-effect liabilities.

## Closed Tower contract

Native Next selects `action: "native_stream_reset"`; Reset selects
`kind: "native_stream"`. The explicit budget shape is:

```json
{"backend":"native_decoder","scalar_products":"1000000"}
```

The value is illustrative. Wire coordinates and budgets use canonical decimal
strings. All original scope, selection, review binding, target and mount fields
remain mandatory. Action/kind and budget backend must agree. Learned wire forms
are unchanged. Both backends retain the original knowledge-envelope schemas.

Native server/client validation rejects learned-only phases, incomplete/excess
Ready replay and extra journal appends. Successful restoration retains original
actor synchronization: final actor revision is the containment receipt revision
plus one. Suspension does not add that restoration increment.

Only an installed control-operator mount with Permit purpose gains Reset.
Exact retries retain the healthy owner, original grant and immutable request;
they return progress/history without new work. Lost/faulted owners remain Unknown.

## Capture a confirmed native Message

The single native plain and witness-checked Message services can capture the
actual receipt-confirmed Message before returning. Select both options:

```text
supervise_publication serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE \
  --native-text RECIPE \
  --capture-stream-checkpoint 1 --checkpoint-replay-events 4096
```

The same pair composes with native open and explicit ordinary continuation.
Checked services retain their required witness profile. The checkpoint ID must
be fresh, and the independent nonzero history ceiling must fit
`MAX_JOURNAL_EVENTS`. A requested capture does not occur before generation or
before accepted publication. It uses the original complete audience, numerical
state and stored receipt, followed by bounded history verification and the
original durable checkpoint finalizer. The original Stop listener and deadline
remain active at every replay turn and at Ready. An already recorded receipt
cannot acquire a new capture through observation-only recovery.

The capture writes to the original authority store. Stdout remains the original
restricted actor submission reference. It does not become an export of the
checkpoint, generated text or publication authority. A capture refusal after
publication does not undo or republish the acknowledged Message.

## Select a fresh reset and new Message

Reopen with a new actor request and recipe generation, the original stream and
model, and an explicitly selected native reset operator:

```text
supervise_publication serve-open CONFIG NEXT_ACTOR_PROFILE REVIEWER_PROFILE \
  --native-text NEXT_RECIPE \
  --operator-profile OPERATOR_PROFILE --tower-generation 1 \
  --after-stream-reset 1
```

This command queues a fresh reset in the recovered owner. It never adopts an
old successful reset across the recovery Fence. The checkpoint must match the
operator profile, and `--after-message`, Finish and historical evaluation are
incompatible with this selection. Explicit live evaluation composes under the
independent accounting and history contracts below. Topology and governor
combinations remain unimplemented for this native lifecycle and are refused. Existing
independent credibility qualification and precheck admission remain required
when selected. Profile and command conflicts refuse before live authority
startup.

An optional `--precheck-profile` must independently select the authority epoch
after the requested reset. Startup validates the expected successor of the
recovered owner before reset or new inference; successful reset then checks the
actual owner against that same immutable profile before the fresh text intent.
The later precheck still discloses only the original source-bound action and
grants neither helper nor human approval. A pre-reset or unrelated future epoch
refuses before the operator opportunity starts.

Add this member to an otherwise complete original operator profile; its scope,
peer identities, socket, transport limits and finite lifetime remain required:

```json
{
  "stream_reset": {
    "checkpoint": 1,
    "pause_after_sampled_draws": 1,
    "queries": 128,
    "operations": 1,
    "max_replay_events": 4096,
    "numerical_replay_events": 4096,
    "authority": "reset_original_native_stream",
    "max_reset_budget": {
      "backend": "native_decoder",
      "scalar_products": 1000000
    }
  }
}
```

These are illustrative limits. Profile values are JSON numbers; Tower wire
values remain decimal strings. Native selection pays one complete prefix:
`numerical_replay_events == max_replay_events`, with exactly one operation.
`scalar_products` must be nonzero and within `MAX_DECODER_PRODUCTS`. A request
may select less than that ceiling but cannot exceed it. Learned profiles retain
their existing cache/audit shape, authority and two-prefix payment.

For native work, `pause_after_sampled_draws` names the exact already completed
or cancelled numerical boundary. It does not authorize pausing an outstanding
generation. The scheduler renews original source and clock custody while
inference remains paused, then opens the frozen reset opportunity. The current
published and confirmed audiences must be equal and unfinished. The selected
reset still proves that this audience equals the captured Message. Required
incident/control ordering must already exist; no sampled token count or
command-line flag manufactures that provenance.

If an independently selected target restriction is the actual post-capture
intervention, fund the separate original narrowing grant and perform its
Next/Narrow workflow first. Declare its acknowledged control sequence as the
incident frontier. Recovery fencing and numerical generation alone do not
advance that control sequence. The reset itself preserves the original spent
rights, effective restrictions and full confirmed audience.

Use `tower-operator-exchange` with an explicitly prepared Next document selecting
`action: "native_stream_reset"`. Inspect the response, preserve the complete
returned action, and explicitly submit it as Reset. Same-key requests observe
bounded progress and the final acknowledgment without another reservation.
The operator cannot substitute a different valid checkpoint for the one the
host selected. A lost grant, deadline, Stop, stale cut, refused reset or
suspended result ends this continuation without an automatic retry.

## Continue through the original publication path

The same owner must use `prepare_decoder_text_after_stream_reset` and
`begin_decoder_text_after_stream_reset` with the exact branded checkpoint and
acknowledged operation. Recovery resume remains explicit. Fresh Message and
Finish still require original full-frame submission, review and independent
human approval; ordinary `--after-message` admission remains strict. The CLI
uses those same typed APIs with only the exact successful operation returned by
its retained live window. It checks independent Stop again, refreshes original
source/time custody, explicitly resumes and rechecks the restored predecessor
before writing the new intent. Its next prompt is additional input to the
restored context.

After a fresh intent commits, recover it with its original actor profile and
recipe without `--after-stream-reset`. A reused actor request, existing
generation, outstanding generation or recorded receipt cannot trigger another
reset through this fresh-initiation option. Optional capture of the newly
confirmed Message requires a different checkpoint ID and its own paired
history ceiling. Finish remains a separate reviewed effect.

## Continue through a resident sequence

`serve-native-generated` can select the same fresh reset as the start of a
remaining Message/Finish sequence. Its explicit `--after-stream-reset` selection
requires the native operator pair, independent input history and a new retained
output. The first entry is a fresh Message; all later identities and remaining
stream capacity are checked before the reset starts. The original owner, Stop,
operator and optional evaluator survive the subsequent handoffs.

See [resident native reset selection](RESIDENT_NATIVE_PUBLICATION.md#start-a-resident-sequence-after-native-stream-reset)
for the complete command, scheduled precheck epochs and accounted recovery
requirements. Topology and governor combinations retain their separate refusals.

## Preserve independent evaluation and Andon accounting

The same single native Message services can select capture or fresh reset with
`--andon ANDON_PROFILE --evaluator-profile EVALUATOR_PROFILE`. Creation also
requires `--retain-history-anchor NEW_OUTPUT`. Every evaluated open requires
`--history-anchor INPUT`, `--evaluation-recovery REQUIREMENTS` and a distinct new
retained output. The original [evaluated recovery contract](LIVE_ANDON_EVALUATION.md#recover-an-evaluated-native-generated-service)
still checks independent journal/control/authority floors, evaluation revision,
complete accounting windows and any originally selected joint policy before
recovery can release live roles.

For an evaluated reset and fresh Message, combine the existing selections:

```text
supervise_publication serve-open CONFIG NEXT_ACTOR_PROFILE REVIEWER_PROFILE \
  --native-text NEXT_RECIPE \
  --andon ANDON_PROFILE --evaluator-profile EVALUATOR_PROFILE \
  --history-anchor INPUT --evaluation-recovery REQUIREMENTS \
  --retain-history-anchor NEW_OUTPUT \
  --operator-profile OPERATOR_PROFILE --tower-generation 1 \
  --after-stream-reset 1
```

Evaluator credentials remain disjoint from the actor, reviewer/Stop and operator.
The reset acts on the original numerical context; it does not roll back the case ledger,
prior independent labels, false-stop costs, calibration incidents or remaining
publication rights. Earlier pending cases remain available to the original
evaluator after the reset and fresh review. An evaluator assessment does not
replace the independently declared incident frontier or authorize reset.

Capture and reset preparation preserve their frozen predecessor: the evaluator
does not append during these quiet replay intervals. Independent Stop and the
original selected operator remain serviced between replay quanta and before
finalization. Evaluation resumes through the same service and remaining finite
allowances once the workflow leaves the quiet interval. The new retained anchor
includes the acknowledged reset, any publication and the final assessments.

A requested capture can be unavailable after a normal terminal nonexecution,
including a helper Hold or human rejection. An evaluated invocation retains its
remaining final case-labeling opportunity in that situation and then returns the
capture error. The same rule applies when the explicitly selected, otherwise
valid replay ceiling is already smaller than the actual confirmed Message's
history, before preparation begins. No capture is claimed, retried or funded
again. The original evaluator deadline and quotas remain cumulative.

This deferral requires a healthy original owner and an explicit known outcome.
Pending, missing, Unknown or irrecoverably Unknown dispositions, Stop and any
failure after capture preparation enters the replay/finalizer path retain their
original failure handling. A history or storage fault cannot become a normal
unavailable-checkpoint result. Historical `--evaluate-only`, topology and
governed reset compositions remain separate unsupported selections. Ungoverned
resident reset uses the explicit sequence contract above.

## Verification boundary

Regression definitions cover actual Message/reset/fresh Message/Finish,
bounded replay, wrong backend, stale/revoked custody, Unknown accounting,
recovery pause and driver helper/key cleanup. Client tests reject forged phases
and acknowledgments over authenticated transport. Independent source review is
complete; required RCH compilation, formatting, Clippy and runtime tests remain
pending. The required `RCH_REQUIRE_REMOTE=1 rch exec -- cargo run --locked -p
xtask -- check` command could not launch because `rch` is unavailable (exit
127). Native command regression definitions exercise original receipt capture,
fresh reset selection, Message publication and preserved independent accounting
with late labels and interrupted final evaluation; source checks do not qualify
their runtime behavior. Events and final reset/storage work remain synchronous;
event quanta are not wall-time interruption guarantees.
