# Durable monitored-decoder checkpoint resets

`FileOversight::capture_decoder_checkpoint` pairs the current quiet, nonempty numerical prefix with the ORIGINAL authority checkpoint, and commits the capture in the existing journal. It does not accept checkpoint bytes, model parameters, a sampler seed, a monitor result or a saved permit. A handle is immutable identity, not authority. Exact capture retries retain the original prefix rather than capturing the current continuation.

`reset_decoder_checkpoint` consumes a supervisor `FileResetRequest` plus a numerical replay budget. The existing `OversightBroker::reset_hosted_decoder` recomputes and re-reviews every saved token, compares exact cache/logit/sampler state, advances stream provenance, narrows authority, increments the original incident count and cancels only undispatched work. Lifetime computation and monitoring costs do not rewind. The durable wrapper retains native successful AND refused reset results by exact operation identity. An exact retry returns that historical result, not another replay or incident; changed checkpoint, budget or control fields conflict. Both capture metadata and reset-result retention are bounded by the existing `MAX_CHECKPOINTS` cap in addition to the journal's byte/event limits.

A reset that was admitted for replay retires old automatic and human effect keys and live review sessions in the same canonical replacement. The original broker alone decides refunds. Previously sent envelopes, unknown charges and endpoint outcomes remain for guarded sealing and original reconciliation. Reset does not prove nonexecution or erase a published message. Source interruption does not prevent this restrictive supervisor operation, but reset cannot clear the source interruption latch.

## Cooperative native checkpoint reconstruction

The original native checkpoint transaction also exposes a cooperative path for
fresh operations. It verifies the same canonical history in explicit event
quanta, then yields with a sealed `Ready` preparation before capture or reset
can occur. This lets a trusted supervisor check Stop, deadlines and its original
owner between reconstruction turns. The synchronous APIs and their historical
exact-retry behavior remain available.

| Fresh operation | Preparation method | Acknowledged final result |
| --- | --- | --- |
| Ordinary capture | `prepare_decoder_checkpoint` | `FileDecoderCheckpoint` |
| Confirmed-stream capture | `prepare_decoder_stream_checkpoint` | `FileDecoderStreamCheckpoint` |
| Ordinary reset | `prepare_decoder_reset` | Original `HostedResetReceipt` or acknowledged native refusal |
| Confirmed-stream reset | `prepare_decoder_stream_reset` | Original `HostedResetReceipt` or acknowledged native refusal |

Each method fixes the original journal revision, immutable request and an
explicit nonzero maximum history length before constructing its private replay
machine. Each typed preparation exposes `progress()`,
`advance(host, expected_events, max_events)` and `finish(host)`. Ordinary and
stream preparations remain distinct types. A caller cannot supply a replay
machine, change the operation, import a checkpoint image or obtain a publication
key from a preparation.

Every advance verifies the owner, exact unchanged journal cut, cursor and
nonzero bounded quantum, then applies at most that many original journal
events, including their witness comparisons. Reducer failure is sticky; a
reducer that unwinds leaves the task interrupted. No host borrow survives a
turn. Dropping an unfinished or Ready preparation changes no live checkpoint,
numerical state, authority, incident count, reservation or journal bytes.
Private replay does not retain the original store lock.

Ready means only that the selected history was reconstructed. Finalization
rechecks the original operation and source/capacity boundaries against the
unchanged owner, then enters the same capture/reset and canonical persistence
implementation used by synchronous calls. No second whole-history replay is
performed. The original reset poison marker precedes numerical entry; failure
after entry cannot resurrect the old eligible state. Successful and refused
reset results retain the original operation identity and accounting.

These are fresh-operation tasks. Use the existing capture/reset APIs to retrieve
an exact historical acknowledgment. A task never silently adopts an appended
tail, including a benign clock observation; a new cut requires a new explicitly
bounded preparation. Reopening the store creates a new owner brand, so a task
from before recovery cannot finalize against it. Sent, Unknown, unconfirmed,
changed-audience, unfinished-generation and revocation boundaries remain the
original native checks.

The limits count historical reducer applications, not elapsed time, CPU work,
bytes or numerical products. One historical event, the actual checkpoint
recomputation/reset, witness encoding and filesystem replacement remain
synchronous. This API provides scheduling opportunities during history
reconstruction, not a hard cancellation-latency guarantee or a native socket
reset protocol. The new regression definitions require the normal remote RCH
compilation and runtime gate before qualification.

## Receipt-confirmed native stream checkpoints

`capture_decoder_stream_checkpoint(revision, checkpoint, actor_revision,
authority_epoch, after_request)` creates a distinct
`FileDecoderStreamCheckpoint` at the exact completed native generation behind
the latest confirmed Message. Its original TextMessage identity, accepted
Executed receipt, complete message boundaries, stream profile, current target
and capture control sequence are retained with the original numerical/authority
pair. Equal visible bytes cannot substitute another source or audience. The
current numerical revision and position must still match that completed result.

The stream handle is private and owner-branded. `decoder_stream_checkpoint`
reacquires only its historical identity; ordinary numerical checkpoint IDs and
stream checkpoint IDs cannot alias or be reclassified. Exact capture retries
return the original capture without taking a new snapshot. Capture metadata is
charged together with original numerical checkpoint bytes under
`MAX_RETAINED_STATE_BYTES`, and both kinds share the existing checkpoint-count
ceiling. The request-to-generation projection retains fixed-size identities
bounded by the original request book, rather than a second text history.

`reset_decoder_stream_checkpoint(revision, checkpoint, control, budget,
first_incident_sequence)` requires the same confirmed and published audience
cut before invoking original native replay and containment. The declared first
incident sequence must strictly follow capture and be no later than the current
control sequence. It is an explicit supervisor declaration, not authenticated
incident provenance or a numerical position cast into the control clock.

| Current state relative to the captured Message | Typed stream reset behavior |
| --- | --- |
| A later native generation completed but was never submitted | Replay the captured native prefix while retaining all completed generation IDs and lifetime work |
| A successor is authorized but has never been dispatched | Original reset cancels it, refunds its reserved units and retires its effect keys |
| A native generation is still pending | Refuse; its original completion or cancellation must happen first |
| A successor is sent, Unknown or published without accepted reconciliation | Refuse before replay; original effect resolution remains necessary |
| A later Message is confirmed, the audience target changes or Finish is published | Refuse the older stream checkpoint; published history is never erased |
| An action-consistency predictor is installed | Refuse; predictor rearming requires its own original recovery contract |

Successful reset preserves the complete captured Message history and charges for
effects already executed. It restores only through the existing registered
native decoder, spends the original replay budget, increments the original
incident count and advances the actor revision. Generation IDs, spent numerical
and monitoring work, revocation, source/topology custody and recovery pause
remain retained. An exact operation retry returns its stored success or refusal
without replaying, refunding work or granting current continuation authority.

### Continue from the authenticated reset result

`prepare_decoder_text_after_stream_reset(checkpoint, operation, generation,
request)` authenticates the original retained StreamReset request and result,
the branded stream checkpoint, the complete audience, and the exact restored
numerical/control cut. It accepts no caller-supplied reset receipt. A successful
ordinary reset, unrelated operation, reused generation ID, historical result
after later work, or pre-recovery acknowledgment cannot supply this predecessor.

`begin_decoder_text_after_stream_reset(revision, checkpoint, operation, command)`
rechecks that cut and commits the existing native text intent. The original
tokenizer, control-token validation, context/disclosure limits and work budgets
still apply. Each new Message requires original congress review, independent
human approval, full-frame charging and accepted endpoint reconciliation. Once
that Message is confirmed, ordinary native Finish preparation applies.

Recovery rebrands the stream handle, fences old approvals and keeps inference
paused. A pre-fence reset remains a historical receipt. A fresh reset under the
recovered control epoch is required before explicit new-intent preparation, and
original `resume_decoder` remains necessary before beginning. A prepared command
does not release text or bypass current source, time or qualification checks.
After intent commitment, retry or recover its original generation through the
existing native API; do not initiate another generation to replace it.

These typed stream operations are exposed on both `FileOversight` and
`FileSupervisedDriver`. The driver provides `capture_decoder_stream_checkpoint`,
`decoder_stream_checkpoint`, `reset_decoder_stream_checkpoint`,
`prepare_decoder_text_after_stream_reset` and
`begin_decoder_text_after_stream_reset`. Its capture, reset and begin methods
use the original supervisor's current journal revision. They share the existing
native transition boundary, including job ownership checks and helper/key
maintenance before returning or resuming a caught unwind. Preparation and
checkpoint lookup remain read-only observations of the same owner.

A newly entered reset retires obsolete local review custody according to the
original source and ledger. Failed preflight preserves a healthy cohort; an
exact historical reset retry cannot retire a newer valid review. None of these
methods constructs another owner, grants a publication key, renews numerical
work or treats a reset acknowledgment as permission to release text. Trusted
raw-host calls still require the existing maintenance pass or next driver step;
the host-level API alone does not promise immediate child retirement.

Seven public integration scenarios exercise complete native reset and fresh
two-key Message/Finish publication, exact capture/kind binding, sent/Unknown and
changed-audience refusal, pending generation and incident bounds, fixed budget
refusal, recovery branding/pause, and actual cancellation/refund of an authorized
undispatched successor. The codec tests cover all four request kinds, every
truncation and preservation of the ordinary tags; a compile-fail example prevents
stream-to-ordinary handle conversion. These definitions have source review only.
Required RCH compilation, formatting, Clippy and execution remain pending.

## Use the original durable driver

`FileSupervisedDriver::capture_decoder_checkpoint`, `decoder_checkpoint` and
`reset_decoder_checkpoint` expose that same paired operation through the retained
driver. Capture and reset use the current original journal revision; they do not
construct another supervisor, source, actor port or helper owner. The reset still
returns `Result<Result<HostedResetReceipt, Error>, JournalError>`: the outer error
is unacknowledged, while an inner refusal is an acknowledged original result and
can retain spent replay work and numerical failure.

Entered numerical replay can withdraw the source while leaving a request in
Reviewing or Authorized. That ledger stage alone is insufficient to keep its
local helper cohort or automatic permit eligible. The driver now checks the
original native source before fallible clock or evidence callbacks. A withdrawn
source retires the obsolete local key and helper I/O, requests termination of
owned direct children and retains them for nonblocking reaping. It keeps the
original request and reservation intact; an explicit original cancellation or
other original transition must settle that accounting. The retained job can
still report the original terminal disposition after that transition.

Driver capture/reset perform this maintenance before returning, including after
a caught unwind before resuming the panic. Maintenance at the next driver step
also covers a reset performed through the existing trusted `host_mut` escape
hatch. Ordinary, learned and predictive-only owners retain their existing
lifecycle; this eligibility check is conditional on the native decoder contract.

A foreign handle or a budget refusal before numerical entry preserves an
otherwise valid active review, helper cohort and reserved permit. An exact retry
of an old successful reset consults the current owner for cleanup: returning the
historical receipt cannot cancel or retire newer valid work. As with every
trusted `host_mut` operation, these methods invalidate any unused actor admission
snapshot. New submissions require an explicitly refreshed observation even when
the existing job remains valid.

Already dispatched publication and Unknown reconciliation retain their original
stages. Reset grants no resend, replacement receipt or refund. Guarded sealing
may establish original nonexecution; only its accepted reconciliation can settle
the charge. An unresolved effect remains charged and query-only. Successful
reset still requires fresh work, original source/topology checks and independent
human approval before a later effect; reacquiring a checkpoint does not resume a
recovered paused decoder or erase an unfinished generation.

Five additional scenarios in `tests/native_stream_driver_reset.rs` compose
typed stream custody with the original socket-driver fixture. They define
Message/reset/fresh Message/Finish publication with both keys, old-key refusal
and preservation of a newer review during historical retry, healthy preflight
controls, sent/Unknown/unconfirmed/newer-audience refusals, recovered pause, and
entered replay exhaustion without implicit refund. The same native coefficients
serve permitted and exhausted-budget cases. These definitions are source-reviewed;
Rust compilation and execution remain pending while RCH and the execution
environment are unavailable.

### Cooperative work through the retained driver

The driver also exposes `prepare_decoder_checkpoint`,
`prepare_decoder_stream_checkpoint`, `prepare_decoder_reset` and
`prepare_decoder_stream_reset`, selecting its current original journal revision
and retaining the caller's explicit maximum history length. Their corresponding
`advance_decoder_*_preparation` methods verify one admitted event quantum;
`finish_decoder_*_preparation` consumes the typed task at the original durable
transition boundary.

Preparation and replay borrow the host read-only, preserving unused actor
admission observations. Every wrapper checks the current job's original owner.
Advance releases its host borrow before helper maintenance, including after a
caught unwind. Finalization uses the same mutable native transition wrapper as
synchronous reset: invalid helper/key custody is retired before return, while
healthy preflight refusal and historical retry cannot cancel valid newer work.
No preparation can be cloned into another writer or retain the authority store
lock after its owner is released.

A trusted scheduler must poll independent Stop and deadlines between quanta and
again before finalization. Any intervening journal change makes the task stale;
the driver does not silently rebase it. A Ready task may be dropped while the
original reviewed publication remains usable. Once reset is entered, original
source withdrawal, incident escalation, reservation accounting and recovery
pause remain authoritative.

The complete native stream driver regression now exercises both synchronous
and cooperative capture/reset with the same two-key Message/Finish assertions.
Additional definitions cover ordinary next-sample parity, unchanged live state
at each quantum, incomplete/stale finalization preserving the live helper cohort,
and entered numerical failure retaining reservations and charges. These source
definitions remain unexecuted while the required RCH environment is unavailable.

## Journal and recovery

The [live native reset route](LIVE_NATIVE_STREAM_RESET.md) exposes these same
sealed preparations through the original supervisor grant and Tower operator.
`FileSupervisedDriver::advance_stream_reset` retains original helper/key cleanup
when a trusted scheduler advances that grant. An operator query does not create
a reset opportunity, and a completed reset still needs typed fresh continuation.

Decoder journal subtag 4 stores capture/reset INPUTS and comparison-only post-operation witnesses. Prior tags and encodings are unchanged. Replay reconstructs each native pair from its original capture, reruns each numerical reset and compares exact numerical/actor state, recovery costs and original result fields; no witness is decoded into a running actor or approval. The original reset ceiling is a subset of the requested targets and its membership is compared as such. Original policy, source, identity, congress, human-key and first-publication requirements remain in force.

On recovery the original fence withdraws old keys, and the decoder stays paused. `decoder_checkpoint` reacquires a new owner-branded historical handle; old handles are rejected. A fresh clock is required for a new reset. Even a successful reset of a recovered held continuation leaves the recovered owner paused until explicit `resume_decoder`. Identity and source requirements must independently be satisfied. Reaching the original incident threshold suspends instead of restoring; neither a checkpoint nor a fresh request can undo that suspension.

Once a new numerical reset starts, failure to encode or persist its result, or a caught unwind, leaves this owner unavailable. It cannot continue using the old eligible state after silently discarding replay failure. Recovery consults only the actual canonical image and performs the existing fence; no unacknowledged receipt or token is returned. These are synchronous reference transactions and whole-history numerical replay, not latency, allocation or hardware power-loss guarantees.

Six public integration tests cover exact next-sample replay, held-state recovery, capture/reset idempotency, explicit recovery pause, old-key rejection, unknown-effect accounting, new two-key publication, native budget refusal and numerical witness tampering. Two unit tests cover the new input codec, all truncations and invalid bounds; one compile-fail doctest rejects checkpoint-to-permit conversion. These are source additions, not passing Rust execution evidence. The RCH verification attempt exited 127 before compilation because `rch` is absent; compilation, formatting, Clippy, tests and doctests remain pending.

Additional driver regression definitions in `tests/file_driver_decoder_reset.rs`
cover next-sample replay followed by fresh socket review and two-key publication,
old automatic/human key rejection, historical retry during a new review and
reserved job, foreign and insufficient-budget preflight, entered replay failure,
sent/Unknown accounting, paused recovery and unfinished generation. Three
real-child scenarios in `tests/file_driver_decoder_reset_processes.rs` cover
immediate retirement, retirement after a trusted raw-host reset, and the same
healthy child cohort surviving a preflight refusal. These definitions have not
been compiled or run; direct-child retirement is not descendant containment.

This advances plan sections 11.2 and 11.10 / FA-108 using the original registered CPU reference decoder and containment logic. It does not qualify a production restart profile, authenticate external model/clock/storage roots, change dependencies, close Beads or promote production gates. Tiny deterministic fixtures do not establish trained-model behavioral forgetting or incident-detection effectiveness.
