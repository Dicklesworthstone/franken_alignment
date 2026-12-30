# Independent stop during supervised publication

The Linux `supervise_publication` commands using `--reviewer-profile` now bind a
separate `stop-REQUEST_ID.sock` in the independently provisioned reviewer socket
directory. The same configured kernel UID/GID/PID rule applies, but the protocol
is stop-only. It needs neither a pending human review nor an evidence read.

The service begins after native actor admission and before original witness
capture/helper launch. It is checked again before launch, during helper polling,
while waiting for a reviewer connection, while waiting for its decision, while
delivering its receipt, and before each publication-driver step. `create`,
`create-checked`, and new `submit`/`submit-checked` requests share this exact path.
Explicit resume and exact retained retries do not create any control endpoint.
Legacy commands without a peer profile do not gain an unchecked stop listener.

A service for several requests (`--requests 7,8,9`) has one stop transport for the
whole run. **Its first number stops it at any time**, whichever request has its
turn, also when the first request was recorded by an earlier service. Each later
number works too, from the turn of its request on. No socket is closed before the
service ends, so a stop that connects while the turn changes is still carried out.
Peer allowance, session and outcome are shared by all numbers. A schedule that
only repeats recorded requests has no stop socket.

## Authority and scheduling

The listener uses the existing protected-directory/inode-owned socket lifecycle,
independent peer admission quota, and native `StopControlConnection`. Admission
precedes protocol I/O. The native owner supplies its original reviewer role and a
new random nonce; no approval request, permit, replacement budget, or second
journal is created. The operation identifier is the original actor request ID.

Idle polling does not read the journal or advance its clock. Once a permitted
peer is admitted, forward workflow progress pauses for its bounded stop exchange.
The original logical/wall deadline and the peer profile's `runtime_ms` both apply.
The peer allowance begins at its original kernel admission, including time
retained during numerical review or cooperative recovery before the live driver
becomes available. Handoff and shared control handles do not restart it. The
service checks that retained allowance before constructing an offer and on both
sides of each workflow-clock observation before a protocol step. An already
expired peer receives no offer or native transition; its original timeout is
retained for exact retries. After native Stop acknowledgment, the separately
bounded historical reply cleanup still applies even if the peer session expires.
Silence, malformed bytes, and admission exhaustion fail through the original
workflow's stop/drain error path, never a weaker peer rule or reset quota. One
unauthorized candidate below that quota is closed without disclosing offer bytes.

The original reserved-capacity stop runs before its fallible settlement clock.
After application, only the historical network receipt is drained under the
configured cleanup limit. Losing that reply does not undo the stop or invoke the
native application again. A refused/unconfirmed stop or incomplete drain remains
an error with recovery still required; unknown effects are not locally refunded.
The actor receives only the original gateway's terminal result, not a synthetic
success constructed from a network message.

This is cooperative synchronous polling, NOT hard real-time preemption. An
individual filesystem operation, helper launch, or original driver call can block;
this service cannot interrupt the kernel or publish a bound on stop latency. A
request that has not reached a checked boundary may race publication. Authenticated
process identity is not proof of a human decision or protection from a compromised
host. Independent emergency mechanisms remain necessary for such profiles.

## API consumer and tests

An independent client authenticates the same connected socket through
`VerifiedReviewerSocket`, calls `into_stop_client(expected_audience, request_id)`,
and explicitly requests stop only after the nonce-bound offer passes validation.
Reading an offer or merely connecting does not send a stop request. The native
receipt separates unconfirmed stop, stopped with refused drain, pending drain,
and drained stop.

The example tests exercise stalled real helper children, waiting for any human
reviewer, permitted publication with an unused control listener, source-free exact
retry beside an occupied control path, wrong kernel identity without disclosure,
wrong session binding, and lost receipt without duplicate application. Helper
verdicts are explicitly synthetic and do not validate a detector.

Run the example tests and full `xtask check` through the repository's required
`RCH_REQUIRE_REMOTE=1 rch exec -- ...` path.

## Operator command

```text
supervise_publication stop-peer REVIEWER_JSON REQUEST_ID
```

Run this from the independently allowed process while the supervisor is running
with the corresponding `--reviewer-profile`. The command reads only that public
role-specific profile. It does not load the supervisor Config, read its evidence,
open its journal, create a helper, or wait for a pending human-review offer. It
checks supervisor kernel credentials before reading the nonce-bound native offer.
Invoking `stop-peer` is the explicit restrictive decision; it does not read stdin
or ask the stopping operator to send an approval protocol message.

The command emits one bounded ASCII JSON result. `acknowledged` is separate from
`drained`; only `stopped_drained` yields success. `stopped_pending` and
`stopped_drain_refused` retain the acknowledged stop but require native recovery.
`unconfirmed` never means proof that the domain remains live or that an effect
was not performed. On receipt loss or timeout, the result records whether the
request may have been sent; neither case reconnects, resets identity rules, or
replays a request. Failure writing stdout also cannot undo native stop.

One original runtime budget begins before socket-directory checks, connection
and peer authentication. Reading the command's reviewer profile precedes this
budget. The client checks elapsed time after connection and before and after
each native protocol step; time spent connecting cannot grant a fresh exchange
budget. An exhausted budget prevents a new stop request, and polling waits are
clipped to the remaining allowance. If the service takes no connection in that
time, because it hangs and its queue is full, the command still ends at its
deadline, with an `unconfirmed` result. Nothing was sent then.

A valid native receipt that arrives after the budget remains factual evidence:
the command renders its original acknowledgment and liabilities, then returns a
deadline error. Even a late `stopped_drained` receipt therefore does not imply
timely command success. It never reconnects or repeats the stop to replace a late
or missing reply. A mismatched audience,
request ID, server process, or nonce fails instead of selecting another endpoint.
The live socket disappears when the workflow exits. Subsequent settlement belongs
to the original recovery/inspection paths, not a new control service or a claim
that disconnected transport proves success.

Additional tests exercise the actual operator client against a pending human
decision, queued stop after dispatch versus successful publication, and scripted
client outcomes for missing/foreign replies, deadlines, partial settlement, and
failed output. Scripted wire receipts are parser/output tests, not physical stop
evidence. That initial test wave was introduced without runtime execution.

The subsequent deadline regressions connect real authenticated sockets to the
original native stop owner. They pair timely durable success with connection
exhaustion before any request and a complete receipt crossing the exact cutoff.
Current execution results appear in `IMPLEMENTATION_STATUS.md`; they do not
establish OS-call preemption or a hard real-time stop guarantee.

## Learned recovery before live custody · 2026-10-28

The same `stop-peer` command now reaches active learned continuation, next-message
and Finish startup while it retains the guarded recovery lock. The supervisor
holds the checked peer through the same complete original one-event replay, then
uses `StopRecoveryConnection` before any ordinary recovery Fence or live-role
handoff. Only the exact explicit request applies native admission Stop/Fence.
The original session budget starts at kernel admission and does not renew at
Ready; silence, malformed input or exhausted admission remains terminal. A start
that runs out of its own time while a verified peer waits still finishes the replay
and takes the Stop. That holds for every recovery with a Stop socket, also between
the recovery Fence and the binding of a new topology source.

Admission Stop acquires no effect clock and performs no synthetic drain. Its
native receipt may acknowledge Stop while reporting pending liabilities. The
command's existing distinction between `acknowledged` and `drained` remains
material. Late deadlines, lost replies and independent output failures preserve
the native history; selected history/source archives are attempted independently.
See [authenticated recovery Stop](LEARNED_RECOVERY_STOP_PEER.md) for replay,
source custody, exact retry. Earlier CLI recipe and credential preparation still
precede socket creation.

A Stop that arrives after the recovery Fence, while a new topology file is still
being read, is recorded by the recovered owner before anything goes live. See
[the last section there](LEARNED_RECOVERY_STOP_PEER.md#after-the-fence-before-the-live-source--2026-12-30).
