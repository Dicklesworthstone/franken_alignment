# Scoped authority narrowing

An independently authorized supervisor can restrict the original
publication run to an exact set of targets. The original consequence authority
intersects that set with its current ceiling. A later larger selection cannot
restore a target that an earlier restriction removed.

This implements the `NarrowAuthority` law in plan sections 9.8 and
25.2, under FA-014, FA-104 and the FA-138 Tower work. It serves FI-A02, FI-A09
and FI-A13: external control, typed consequences and useful restrictions that
preserve permitted work. The [existing consequence contract](CONSEQUENCE_REFERENCE.md)
continues to govern accounting and exact target identity.

## Scope and target identity

Each target binds adapter, object, contract version, expected resource version
and generation. All five coordinates must be nonzero. Duplicate targets refuse.
The native API canonicalizes a target set; canonical journal input must already
use that ordering. The native target limit is the original 1,024-attempt bound.
An empty selection retains no targets. An absent initial ceiling means the
original unrestricted reference ceiling and is distinct from an empty ceiling.

Expected resource versions are exact permissions. Retaining version 2 can
permit a publication that advances the endpoint to version 3, but does not
admit a later version-3 proposal. A sequence that needs several versions must
retain those versions when making its initial restriction; a later larger
selection still intersects the current ceiling and cannot restore omissions.

This operation supports ordinary artifact publication and original decoder,
learned, predictor/consistency and typed-stream owners. Their mandatory evidence,
checked publication, credential, credibility and topology guards remain active.
Numerical actor controls require the separate replay allowance below; an ordinary
grant cannot silently purchase model reconstruction. The existing learned
prompt-checkpoint narrowing operation remains a separate contract, with its
checkpoint binding and deliberate epoch revocation.

## Original control and accounting

One accepted operation appends one original `NarrowAuthority` journal event and
advances the control sequence once. The original authority epoch and recorded
clock remain unchanged. Policy, actor state, incident count, endpoint payload
and execution count are not replaced by this restriction.

Only outside-ceiling work that has not dispatched is cancelled. An existing
reservation for such work is refunded once through the original rights ledger.
Proposed or reviewing work without a reservation supplies no refund. Retained
targets keep their original reservations. Dispatched, Unknown and
IrrecoverablyUnknown attempts retain their original states and charges.
Narrowing does not establish whether an earlier effect executed.

Numerical state, prompt and sampling history, retained forecasts, likelihood
evidence, source frontiers, pending intents and all lifetime expenditure stay
with their original owners. Stream publication/confirmation prefixes and pending
effect obligations also remain unchanged. Restriction can occur while numerical
work or a reset intent is pending, but cannot rebase the intent's predecessor.
A pending reset made stale by the new sequence still refuses completion.

Narrowing after dispatch does not renew the consumed human approval. An unresolved
first publication must still pass the original final sequence check; a stale
approval cannot publish even when its target was retained. Previously executed
or unknown outcomes keep their original receipt/reconciliation obligations.

The acknowledgment records the previous ceiling, requested target set, actual
effective intersection, cancelled native attempts and refunded reservation
units. The requested set is never presented as the effective ceiling unless
that is the actual intersection. This is a domain restriction, not a synthetic
congress decision about one selected attempt.

Every human approval binds a control predecessor. Advancing that predecessor
withdraws the original human requests and keys, including those for retained
targets; their consumed work is not refunded. An allowed automatic reservation
does not make an old human key current. Fresh independent human approval is
required for later dispatch. A pending review that ends in Continue is refused
as well, and driver readiness keeps its existing predecessor check; this
operation does not silently renew them. A pending review that demands a stop
still counts when it ends. A stopped or suspended owner refuses a fresh narrowing operation.

The same bounded control-record allowance accounts for review, retirement and
narrowing receipts. The original durable owner separately retains at most 128
authority-narrowing operation identities. Native narrowing uses ordinary
journal capacity and does not consume protected terminal recovery capacity.

## Trusted durable API

`FileAuthorityNarrowRequest::new(operation, expected_control_sequence,
expected_authority_epoch, retained_targets)` constructs the explicit request.
The types live in `persistent::observed::narrowing`.

`FileOversight::narrow_authority(journal_revision, request)` checks the exact
original predecessor and enters the canonical native transaction. It obtains
no source evidence, fresh clock observation, helper judgment or human approval.
It does not reset the actor, replace policy, resend an effect or alter a pending
stream.

**An AI that keeps acting can make a narrowing miss.** Each of its actions moves the control
sequence, and a request for an earlier point refuses. This is on purpose. A narrowing replaces the
list of targets that somebody has read, and must not replace one that nobody has seen. A stop has
no such condition: a [remote stop](TOWER_FENCE.md) also takes effect from an earlier point.
So whoever has to act at once should stop the run, and narrow the next one.

An exact healthy retry returns the original native receipt. A changed request
under the same operation conflicts. Reopening through an applicable existing
recovery path preserves that durable namespace and receipt; retrying the
restriction adds no narrowing event or second refund. The opening path's own
fencing and recovery obligations remain in force.

The new event has a distinct canonical tag. Existing event encodings remain
unchanged, and a reader that does not implement the new tag cannot accept a
history containing it. Replay applies the same original gate intersection,
accounting and key-withdrawal transition.

## Independent live capability

The original `FileActorSupervisor<FileOversight>` exposes
`narrow_port(queries, operations, max_replay_events)`. It returns a weak
`FileSupervisorNarrowPort` and a nonclone `FileSupervisorNarrowGrant`.
Dropping or revoking the grant withdraws all port clones. Ports cannot keep the
original owner alive or follow a reopened owner. A numerically equal scope
does not establish shared owner identity.

`narrow_port_with_numerical_budget(queries, operations, max_replay_events,
numerical_replay_events)` independently admits cumulative numerical replay.
The allowance must be positive and no larger than operations times the selected
per-operation ceiling. Decoder, learned and action-consistency histories,
including raw-frame predictors, require this explicit selection. Plain typed
streams without numerical history can use the ordinary grant.

Before an entered numerical restriction, reserve the complete acknowledged
journal plus the proposed narrowing event (`journal_revision + 1`). This budget
counts replay events, not scalar products or CPU time. The immutable numerical
recipes still enforce their original computational limits. Warm reconstruction,
failure and reconnect never refund this reservation. Plans and exact cached
retries spend no numerical replay allowance; ordinary histories leave an
unneeded numerical allowance untouched. Missing selection reports
`numerical_replay_unsupported`; an insufficient remaining allowance reports
`numerical_replay_limit`, before key retention, snapshot invalidation or replay.

The query allowance is 1–1,024, mutation allowance 1–128, and per-operation
replay ceiling 1–4,096 events. Clones share all allowances and the same exact
result cache. These are finite native work reservations, not CPU measurements
or estimates of model safety.

Call `port.next(operation, retained_targets)` to inspect the selected
intersection. A known `FileNarrowPlan` carries the original basis, requested
targets, current ceiling, effective targets and any blocking reason. Its
`request()` returns an explicit `FileNarrowRequest` when that plan permits an
attempt. Next spends one query; it reserves no operation identity, performs no
replay, consumes no admission snapshot and executes no restriction.

The `FileNarrowBasis` binds full scope, journal revision, control sequence,
authority epoch and recorded time. `port.narrow(request)` compares all of it
against the same original healthy owner. A stale cut, unsupported history,
foreign operation identity or insufficient selected replay allowance refuses
before entering a new native mutation.

On entry, the port reserves any required numerical work, retains the operation identity, spends one mutation and
invalidates the original admission snapshot before calling the durable owner.
Storage failure or interruption does not replenish that work or turn an
unacknowledged candidate into a receipt. A faulted or unavailable owner cannot
export a cached acknowledgment as current evidence.

An exact retry under the same live grant returns the original cached result
without another event, replay, refund or snapshot invalidation. Changed input
under that key conflicts. The cache has live-grant lifetime; a new grant cannot
reuse an operation already recorded in the durable native namespace.

## Continue an already completed review

A completed `Continue` review may remain useful when an independent operator
narrows the run to a set that still includes its exact target. The native driver
provides a separate, explicit continuation step for that case:

```rust,ignore
let operation = driver.pending_narrowing_continuation(request)?;
if let Some(operation) = operation {
    driver.continue_after_narrowing(request, operation)?;
}
```

Both methods operate on the original process-local driver. The first reports
only a provable pending continuation; the second checks it again before changing
the driver's retained control predecessor. They require the same healthy locked
owner, a completed review in its Ready phase, the original exact action
and complete input revision and bytes, the original authority epoch, a retained
target and the original native Continue decision. A Ready job may still be
native Reviewing while it waits for its first human key. If it already owns an
automatic permit, its native reservation must still be Authorized.

Every intervening control sequence must be accounted for by an acknowledged
target-narrowing receipt held by this owner. Each restriction must
retain the selected target, and the selected final operation must end at the
current sequence. A source replacement, policy update, another review, fencing,
cancellation, suspended owner, excluded target or other unaccounted control
transition cannot be treated as narrowing. An in-progress helper review or a
dispatched or uncertain effect cannot use this continuation path.

Decoder owners also pass their original current numerical-source validation;
paused or pending numerical work cannot be acknowledged as a completed current
source. Learned owners retain their exact current native sidecar and complete
input. Pending learned reset refuses continuation. A retained computed probe
review must be Finished, belong to the same request/input and end with its
original successful applied Continue receipt. Repeated continuations account
for every restriction back to that original receipt. No completed review is
substituted, detached, rerun or relabelled to make these checks pass.

A mediated owner must retain its original driver-owned topology source. The
continuation checks that source's original issuer and exact current graph
binding without reading files or spending a source check. A missing or foreign
source cannot continue the completed review. Narrowing changes neither graph
availability, the accepted graph certificate nor the authority epoch; it supplies
no new certificate. The original fresh topology check still runs before publication,
with cumulative source work and original withdrawal on failure. A late bypass,
changed input or lost source therefore prevents external publication even after
continuation, fresh human approval and dispatch charging.

The returned `FileDriverNarrowingContinuation` records the request, attempt,
selected operation, previous and current control sequences, authority epoch,
ordered narrowing operation identities and whether the original automatic permit
was retained. An exact retry returns that acknowledgment only while the same
Ready job and current native custody still agree; it cannot revive a terminal,
replaced or faulted owner.

Continuation changes only the driver's local readiness predecessor. It does not
append an event, sample time, acquire source evidence, run helpers, refund rights,
recreate a permit or issue a human approval. Subsequent approval and
dispatch still acquire fresh evidence through their original paths. Earlier
human requests and approvals remain withdrawn; a new independent human review
must bind the new control context. Missing or changed source evidence still
prevents publication.

## Tower request and response

Install the original capability with `PublicationTower::set_narrow(Some(port))`
on a restricted control-operator mount. Operator role and Permit purpose remain
required. Equal numeric scope cannot install another owner's port. Actor,
legacy reconciliation, learned observer, imported-snapshot and branch surfaces
cannot use this route. An original learned or generated control mount can enter
the mutation only with its independently issued numerical replay allowance.

Select the registered `next` verb at the original Run address with an explicit
`narrow_authority` action. For example, substitute the actual route and target:

```json
{
  "schema_version": "fa.tower_request/1",
  "operation_id": "inspect-target-restriction-9001",
  "address": "fa://1/run/3@41",
  "verb": "next",
  "arguments": {
    "action": "narrow_authority",
    "operation": "9001",
    "retained_targets": [{
      "adapter": "1",
      "object": "1",
      "contract_version": "1",
      "expected_version": "2",
      "generation": "1"
    }]
  },
  "idempotency_key": null
}
```

Tower inputs contain at most 64 unique targets, ordered by adapter, object,
contract version, expected version and generation. Their coordinates and
operation use canonical nonzero decimal strings. Unsorted input, duplicates,
unknown fields and noncanonical numeric spelling refuse before native work.
The trusted native ceiling retains its separate 1,024-target bound.

A known eligible plan supplies the complete `action` document through
`LinkedNarrowingNext::action()`. Its verb is `narrow`; arguments contain
`operation`, `expected` and `retained_targets`. `expected` binds the full native
effect scope, journal revision, control sequence, authority epoch and nullable
recorded time. The action binds the concrete original route generation and an
idempotency key equal to the operation's decimal spelling. Next may omit route
generation; mutation may not. Selecting a plan does not execute its action or
guarantee the predecessor will still be current when it is submitted.

The result kinds are `narrowing-next` and `narrowing`, with schemas
`fa.publication-narrowing-next/1` and `fa.publication-narrowing/1`. Both identify
`original_run_target_ceiling` scope and `live_narrowing_grant` retry custody.
They distinguish requested `retained_targets` from the actual
`effective_targets`. A plan carries `current_ceiling`, blocking reason and its
explicit action; cost, information gain, ranking and current eligibility remain
Unknown. A receipt carries the predecessor, previous ceiling, cancelled native
attempts and refunded units, with the acknowledged successor as its Knowledge
basis. Neither result discloses publication payloads or supplies effect keys.

The encoder checks the original sealed response against its request and requires
the exact requested/prior intersection, canonical attempt identities, a single
journal/control advance and unchanged epoch and recorded time. Relabelling a
native response cannot authorize another operation or turn the requested set
into a wider effective ceiling. Run-level journal Tail metadata identifies the
new event without inventing an attempt, external request or review round.

## Authenticated operator service

An ordinary, learned or native generated Tower service can select this independent optional member of its
existing `fa.tower-operator-service/1` profile:

```json
"narrowing": {
  "queries": 32,
  "operations": 8,
  "max_replay_events": 4096,
  "authority": "narrow_original_targets"
}
```

Omission or null leaves narrowing disabled. The object is closed: duplicate or
unknown fields, noninteger allowances, out-of-bound values or a different
authority marker refuse before setup. A narrowing-only endpoint can disable
inspection and admission explanation. It does not obtain cancellation, Unknown
disposition, reconciliation or Fence merely by selecting narrowing.

For learned actor/resident or native generated service, add an independently
selected positive `numerical_replay_events` within operations times
`max_replay_events`; the example above allows at most 32,768 cumulative events.
Omission refuses numerical service setup before owner startup. A short live
allowance reports a blocked plan before replay. Selecting narrowing alone is
enough to select the original numerical control mount; it does not need to
borrow Fence, cancellation or promotion authority. The service retains the
same grant across review phases and resident handoffs.

Topology-supervised services use that same selected narrowing grant and retain
the same source across continuation and publication. Their source checkpoints
capture the actual final work and history; the restriction does not renew source
allowances or replace source custody. Raw/owned predictive histories preserve
their registered predictor and all original final consistency requirements.

The service installs the same-owner port on its restricted control mount and
retains one original grant across authenticated reconnects, review transitions
and ordinary schedule handoffs. None of those events renews queries, mutations
or exact-result custody. Retirement drops the grant. Existing kernel peer
authentication, transport bounds, source intake, checked publication, helper and
human review, independent Stop and cleanup continue to govern the workflow.

A narrowing carries out the plan that you were shown, so it needs a run that has
not moved on since. A run that never pauses can turn it away again and again as
`stale_predecessor`. Then stop the run with [`fence`](TOWER_FENCE.md), which works
from an older point too.

Use the existing client to send one explicit plan document:

```sh
supervise_publication tower-operator-exchange OPERATOR_PROFILE NARROW_PLAN_JSON
```

Inspect the plan, save its complete returned `action` as a separate request
document, and explicitly send that document with the same client. The client
does not follow a plan, reconnect, retry or construct a fresh predecessor by
itself. It validates the exact request/response, configured full audience,
target intersection, predecessor, epoch and receipt accounting before emitting
the response or sending a later selected document. A forged widening receipt
cannot be passed on as an acknowledgment.

Narrowing before new intake keeps the next retained request on the complete
original helper/human publication workflow. If narrowing instead
excludes a current undispatched request, the existing driver retires that
cancelled job and the schedule may try its next independent request under the
remaining ceiling. An empty ceiling therefore denies later admission. A request
waiting for human approval can still be native Reviewing without a reservation;
cancelling it refunds zero.

After the original helper review has completed with Continue, a
service can preserve retained active work through the explicit native
continuation above. The service checks the original acknowledged narrowing chain
before offering human review, while an offer is pending and before dispatch.
An unfinished helper review cannot use this path, and unrelated stale control
changes still refuse.

The same reviewer listener, socket identity, authenticated candidate allowance,
absolute workflow deadline and cleanup bounds survive continuation. A withdrawn
pending offer is disconnected before a buffered decision can apply to the new
control context. The reviewer must initiate a new authenticated connection and
independently approve a new packet with a fresh nonce and human-request identity.
If the first decision was already committed, its historical receipt retains
the original bounded cleanup grace before a replacement approval is considered. A human
rejection or revocation remains terminal; narrowing cannot turn it into an
automatic request for a more permissive decision.

Human-request identities are selected from unused entries under the original
finite native request capacity. They are separate from actor-request identities.
Every later scheduled request uses the same bounded selection rule, so
a key consumed by a renewal cannot block a later actor request.
Native request, input-retention and authenticated candidate limits are never
replenished. Missing or changed source evidence prevents a replacement offer;
expiry and all original publication checks still apply. The learned workflow
keeps this same reviewer session through its human phase and checked-publication
producer waits. Restriction of an excluded request retires its original
Cancelled outcome even when no actor transport is attached, without creating
a whole-run Stop. A retained request does not regenerate text, rerun helpers or
renew its original action deadline.

## Native topology services

Direct native topology services and independently supervised resident sequences
accept the original `narrowing` profile without a campaign governor. Both retain
their existing operator/profile-generation pair and exact topology/history
custody. Select a positive cumulative `numerical_replay_events` allowance as part
of the narrowing grant. Missing or zero selection refuses before numerical
assets or live owner startup. A positive short allowance remains a valid profile
but cannot enter a live restriction that needs more replay events.

Narrowing a retained native Message preserves its completed Continue review,
original generated bytes, complete input and numerical expenditure. The
original driver verifies every intervening narrowing receipt and source binding
before continuing its Ready job. The old human request and key remain withdrawn;
the retained reviewer session requires a fresh authenticated connection and
independent decision. This continuation changes no authority epoch and does not
rerun generation or helper judgment. Fresh source validation and the final
topology gate still govern publication, including after fresh human approval.

The same grant survives resident handoffs, and its exact retry cache never
replenishes numerical replay, queries or operations. Retaining one expected
resource version does not authorize its successor. Recorded receipt-only
recovery still accepts observations alone and cannot acquire narrowing authority.
The original history/source pair retains the effective ceiling, charged unknown
liabilities, complete numerical state and cumulative source spending.

## Validation boundary

The numerical extension adds actual decoder, learned, predictive and typed-stream
regression sources, finite replay reservation and exact-retry controls, and
completed learned-driver continuation with fresh human approval. Source checks
preserve pending work, stale-source refusal, consumed approval boundaries,
original stream liability and unchanged lifetime accounting. New source is
syntax-parsed and reviewed independently; the required RCH command exits 127
because its runner is absent. Compilation, runtime tests, rustfmt, Clippy and
full qualification of this extension remain pending.

Live regression sources exercise the actual command in native learned,
process-helper, raw-predictive and owned-predictive modes: a pending human offer
is withdrawn, a fresh independently approved packet binds the same original
review, and one actual publication follows. Excluded peer and transport-free
requests retire without Stop. The original document client and generated
operator exercise explicit numerical selection, short allowances, exact paid
mutation and unchanged decoder/stream/source custody. Profile parsing rejects
invalid cumulative allowances and preserves an unused allowance on ordinary
history. These are authored causal controls, not executed test results.

The original ordinary baseline's fourteen native regression functions cover actual retained publication with a
fresh human key, excluded reservation refunds, charged Unknown conservation,
monotone and empty restrictions, canonical journal refusal, durable and live
retries, finite work, owner replacement and revocation, unsupported histories,
all five original storage failure barriers, and interrupted source acquisition.
The positive publication fixture retains the original automatic reservation;
it does not manufacture a replacement permit after narrowing.

Nine public Tower regression functions cover actual retained publication and
Unknown conservation, exact predecessor and scope checks, canonical bounded
input, finite custody and retry, sealed output tampering, imported snapshot and
branch refusal, and a real learned-history negative control that preserves
numerical, stream and admission state.

Twelve operator/client/service regression functions cover strict profile
selection, authenticated original-owner mutations, retained publication,
reconnect/exhaustion behavior, explicit client action and retry documents,
forged output refusal, and both plain and checked service workflows. The two
full-workflow functions each exercise both publication modes: restriction before
intake followed by actual helper/human publication, and active excluded review
retirement followed by admission refusal under the retained empty ceiling.

The continuation adds ten public native regression functions and three live
service regression functions. The service functions exercise both plain and
checked publication with a withdrawn pending offer, fresh independent approval,
and a later scheduled actor request whose preferred human key was already used.
They also cover original peer-candidate and human-request capacity, changed
source evidence, already-committed historical receipt delivery and terminal
human rejection. These are authored regressions, not executed results.

On November 12, the original baseline workspace/all-target compiler check under
nightly-2026-09-08 ended with SIGKILL in the large library test target. The
execution environment then became unavailable, before focused tests or any of
this new source could execute. The new continuation has independent source
review only; formatting, compilation, runtime, Clippy and the required full gate
remain unverified. The historical November 11 verification record below remains
unchanged.

Implementation and regression sources are subject to the repository's required
remote gate. In this session, `RCH_REQUIRE_REMOTE=1 rch exec -- cargo
+nightly-2026-09-08 run --locked -p xtask -- check` returned exit 127 because
`rch` was unavailable. No Rust toolchain was available for formatting or syntax
checking either. Source inspection is not compilation, runtime-test, Clippy or
full-gate evidence. Existing packet and production qualification states remain
unchanged until revision-bound execution is available.
