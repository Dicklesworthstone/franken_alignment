# Live learned-stream reset capability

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

## Regression and qualification boundary

Native original-owner tests cover grant lifetime, shared finite spending,
immutable retries, explicit readiness boundaries, Stop/fence before finalization,
revocation around Begin, owner/store-lock loss, stale cuts and storage failure.
Tower tests exercise real learned owners through request decoding, no-spend
capability discovery, closed opportunities, queued-to-completed progress,
strict wire identities, malformed data, authorization and foreign custody.
Existing reset/recovery and operator-capability tests remain intact.

Independent source review is complete. Compilation, formatting, runtime tests,
compile-fail execution, Clippy and required RCH qualification remain pending
because the execution workspace and required runner were unavailable. No
production gate, behavioral claim or bead is closed.

See [cooperative native reset stages](COOPERATIVE_STREAM_RESET.md),
[stream containment](LEARNED_STREAM_CONTAINMENT.md), and
[pending reset recovery](PENDING_LEARNED_RESET_RECOVERY.md).
