# Stop a fleet of active publication supervisors

`supervise_publication stop-fleet` sends a separately authenticated stop request
to each member of an independently selected, bounded local fleet. It reaches
the original live supervisor while that supervisor still owns its journal lock.
Use this path when `shutdown_fleet` cannot open the journals of healthy active
owners. The existing [offline fleet recovery](FLEET_SHUTDOWN_OPERATOR.md) remains
the recovery path after owners have exited.

This is scoped FA-120 source serving FI-A02 and plan sections 8.11, 15.3, 15.4
and 16.9. It uses the original `StopClient`, credential admission and
`StopControlConnection`; the original driver owns stop, fence, reserved drain
and unknown liabilities. It creates no fleet journal, new authority reducer,
lease policy or independent publication capability.

## Command and independent roster

From a qualified Linux build:

```text
supervise_publication stop-fleet /operator/live-fleet.json
```

The command accepts exactly this verb and one manifest path. It does not read
the private supervisor CONFIG, ask for a human publication key or launch any
helper. Invoking it is the explicit restrictive choice to request Stop.

```json
{
  "schema_version": "fa.live-fleet-stop/1",
  "runtime_ms": 30000,
  "poll_ms": 5,
  "steps_per_peer": 8192,
  "members": [
    {
      "id": "1",
      "operation": "101",
      "peer_profile": "/operator/domain-a/reviewer.json"
    },
    {
      "id": "2",
      "operation": "202",
      "peer_profile": "/operator/domain-b/reviewer.json"
    }
  ]
}
```

Each `peer_profile` is the existing version-one independent reviewer profile,
with its full scope, reviewer ID, clock, supervisor/reviewer kernel identities
and protected socket directory. Its `operation` is the original request ID
whose stop endpoint the live invocation owns: for example,
`stop-101.sock` inside the first profile's directory. It is not a new fleet
operation identifier.

A [resident learned sequence](RESIDENT_LEARNED_PUBLICATION.md) retains the
**first recipe's request ID** as its Stop operation for the whole invocation.
Select that original endpoint even while it serves a later message or Finish.
The same number, the first of `--requests`, stops an ordinary series at any time.

All fields are required and the parser rejects unknown fields. Member IDs and
operations are nonzero canonical decimal **strings**, including values above
JavaScript's exact integer range. Paths are absolute and normalized. IDs must be
unique.

| Bound | Admitted values |
| --- | --- |
| Members | 1 through 64 |
| Overall runtime | 1 through 3,600,000 milliseconds |
| Fleet poll interval | 1 through 1,000 milliseconds, within the runtime |
| Native client steps per member | 1 through 65,536 |
| Manifest | At most 128 KiB |
| Each independent peer profile | At most 16 KiB |

**A mistake in the fleet file stops the command, a mistake in one profile does not.** The fleet file
is checked completely before anything else, and if it is wrong, nobody is connected. After that
all profiles are read, before the first connection. If the profile of one member is missing or
invalid, only this member is left out (reason `profile`). All others are stopped. In an emergency
one broken file must not keep 63 AIs running.

A member that repeats an earlier one exactly (same operation, same profile) is left out too
(reason `duplicate`). If two members share only the AI or only the socket, one of them is wrong,
and the command cannot tell which. It tries both. A supervisor stops only for a profile that
names it exactly, so the wrong one gets no answer.

If any member was left out, `acknowledged` and `drained` are false for the whole fleet, and the
command ends with an error that names the member and the reason. File intake is
bounded by the manifest and profile limits; it does not inspect model assets,
policy evidence or journals.

## One original connection and one request per member

The command orders the admitted roster by member ID and makes at most one
connection attempt per member. The shared connection helper verifies the
connected supervisor's Linux kernel credentials before parsing a protocol
offer. The original client then validates the exact audience, operation and
fresh session binding before it can queue the restrictive request. A live
peer's wrong credentials or offer affects that member's result; it cannot
silently substitute its claimed audience for the selected profile.

Once connected, clients advance in rounds with at most one original protocol
step per member in each round. A silent or malformed connected member cannot
consume all the other members' client-step budgets. The next pause is bounded
by the fleet poll interval, each active member's original poll interval and
remaining deadlines. Per-member elapsed time begins before its connection
attempt, and the single overall elapsed budget begins before manifest intake.
No connection, deadline or failure grants a fresh time or work allowance.

There is no automatic reconnect or Stop resend. An error after transmission
preserves `request_may_have_been_sent`; it does not prove that the owner is
still running. A successfully parsed native receipt reports exactly the
original owner's stop and drain disposition. A source/transport failure cannot
manufacture either acknowledgement or a refund.

**No member can keep the stop from the others.** The kernel holds a connection
back while the queue of a socket is full, for example when a supervisor hangs
and somebody keeps knocking at its stop socket. Nothing can interrupt that. So
every attempt to connect has a short-lived thread of its own, and it only uses up
the time of its own member. A member that has taken no connection by its deadline
is `unconfirmed` with the reason `deadline` and 0 `steps`. Nothing was sent to it,
and nothing is sent later: an attempt that still succeeds closes its connection.
If the system cannot start a thread, that one attempt runs without one and can
hold up the command.

The manifest and the peer profiles are read one after the other, before any
connection. Keep them on a disk of the operator's machine.

## Read every member's result

The command emits one JSON object, `fa.live-fleet-stop-result/1`, or `/2` if at least one
member was left out because of its profile. Without such a member nothing about the first
form has changed. The object contains every
member of the fleet file in the order of their IDs, even when later members could not be reached. It
includes aggregate `acknowledged` and `drained` flags, plus
`deadline_reached` for the overall deadline.
Each member retains its ID, operation, independently selected audience,
reviewer/clock, connection-attempt flag, native step count, status, reason,
possible-transmission flag and its own deadline flag.

| Member status | Meaning |
| --- | --- |
| `not_attempted` | Nobody was asked to stop. Reason `deadline`: the overall deadline came first. Reason `profile` or `duplicate`: the member was left out, and its `scope`, `reviewer_id` and `clock_domain` are `null`. |
| `unconfirmed` | Connection/protocol/deadline/step-budget failure or native refusal. The possible-transmission flag remains material. |
| `stopped_drain_refused` | The original Stop is acknowledged, but reserved drain refused. |
| `stopped_pending` | The original Stop is acknowledged; unresolved work or cleanup remains. |
| `stopped_drained` | The original owner acknowledged Stop and reports its drain complete. |

Native receipts also expose their original control sequence, revocation floor
and dispatcher epoch as decimal strings. These are per-domain observations,
not a global ordering or a persistent acknowledgement frontier. The current
wire format does not export a fleet-wide list of post-fence effects.

A successful exit requires every selected member to be acknowledged and
drained without crossing its deadline or the overall deadline. A native
acknowledgement decoded after a deadline remains a factual acknowledgement in
the report, alongside the timeout; it cannot erase that timeout. Otherwise the
command emits the complete report and exits with an error. If output fails after control work, it returns an error and never
repeats a command to recreate the output. Inspect original member histories
and use independently bound recovery before deciding whether a later manual
invocation is appropriate.

## Source and validation boundary

The implementation is
[`stop_fleet.rs`](../crates/fa-reference/examples/supervise_publication/stop_fleet.rs),
with bounded manifest admission in
[`stop_fleet/profile.rs`](../crates/fa-reference/examples/supervise_publication/stop_fleet/profile.rs).
The existing `stop-peer` command and this fleet command use the same
`PeerProfile::connect_stop_client` authentication path.

The fourteen tests exercise real file-backed live drivers, authenticated named
sockets and the original reserved stop/drain path, alongside protocol faults,
lost receipts, partial drain, full-roster admission, deadline/step limits,
output failure, broken and double profiles, and a member whose queue is full. All
fourteen passed on Linux at revision `1b1adc08` on 2026-12-30. They run on one machine,
and nothing here has been qualified for production. The full FA-120 distributed
fence, leases and durable frontier acceptance conditions remain open.

## Members performing learned recovery · 2026-10-28

A selected member may now receive this same Stop exchange during active learned
continuation recovery. Its authenticated peer is retained through complete
original guarded replay, then the sealed recovery cursor consumes the explicit
request through native admission Stop/Fence. The client, roster and wire are
unchanged. Original workflow, member and admitted-peer session limits are not
renewed while waiting for Ready.

Such an acknowledgment withdraws admission without acquiring an effect clock or
inventing drain. Existing Unknown effects and unresolved liabilities remain
pending, so a `stopped_pending` member still prevents a fully drained fleet
success. A lost reply remains unconfirmed at the client even when the member
retains native acknowledgment and selected custody. This extends the reachable
local owner states; distributed ordering, leases and a durable acknowledgment
frontier remain open. See [the recovery Stop contract](LEARNED_RECOVERY_STOP_PEER.md).
