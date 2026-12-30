# Independent reviewer channel for durable two-key publication

## Reference implementation

The previous file-backed host exposed human approval only through an in-process
FileHumanReviewer call. `observed::reviewer::ReviewerConnection` now connects a
separately provisioned reviewer stream to those ORIGINAL durable operations.
This is the bounded second steering wheel in plan section 9.11, not another
congress, automatic evaluator, effect executor, human-identity system or policy.

The host must authenticate and isolate the human connection before attachment.
Actor and helper streams MUST NOT be routed to this interface. Every call also
requires the separately held FileHumanReviewer and the original FileOversight.
Their process-local owner brands are checked before I/O or mutation. An old
channel cannot adopt the newly branded host returned after recovery.

## Exact presentation

Each connection retains ONE original FileHumanRequest. The transmitted packet
contains its complete frozen action (scope, resolved target, payload, units,
policy epoch and deadline), all original per-helper submitted bytes, profiles,
ordered parts, omissions, authorization projections and provenance metadata, and
the native request's reviewer/attempt IDs, control sequence, input revision,
policy generation, creation/expiry ticks and clock-domain identity. It also gives
the recorded Pending/Approved disposition and the offering journal revision.
There is no generated summary, replacement favorable context or new actor prose.

The original journal view codec is reused unchanged. Six private primitive
forwarders expose the existing u32/scope/target encoding within the persistent
family. The journal format and its original reducers are unchanged. Unsupported
private required-witness fields are REFUSED, never silently omitted; the existing
file profile already excludes them. The packet is read-only data, not a decoded
HumanRequest, approval key or authority-bearing context.

A native human request exists only after the original Continue judgment. The rule
that counts the votes can reach that judgment although a helper voted against the
action. HumanRequest therefore keeps the name and vote (hold or deny) of every
helper that did, and the packet carries them. It holds no other part of the round:
no tally, salt or time. A helper that abstains or gives no vote always holds the
action, so no request exists then. Subsequent fresh evidence and policy checks
remain mandatory at dispatch.

The objections are for the reviewer alone. They go over the same private channel
as the evidence and never to the actor. A restart does not lose them: they follow
from the recorded votes. Two requests are offered for one common decision only if
the same helpers objected to both in the same way.

An action that a review held can have another review, also on exactly the same
evidence, and the AI itself can ask for the same thing again as its next attempt.
The objections of the last review alone would then show an action that is reviewed
again until it passes as one that nobody opposed. So the request also carries every
earlier review of the same action that did not let it pass: the attempt, the round,
the version of the evidence it judged, whether it held the action, held it and
narrowed the reach of the AI, or denied it by a fixed rule, who voted against and
how, and who abstained or gave no vote. A round that asked for more evidence is one
of them. The latest 16 are named, and all are counted. The request also lists the
earlier requests about this action that the person rejected. A request that was only
withdrawn is not on that list. Putting the AI back to an earlier state removes
nothing.

The same action means the same bytes for the same object. The attempt number, the
expected version of the object, the deadline, the price and the epoch may differ.
This has limits. If the AI changes one byte, the request says nothing of the earlier
ones, and only judges that [remember](COMMAND_RUNNER.md) can notice it. An action
that a fixed rule refuses at the proposal has no review and is not listed.

The host supplies a fresh nonzero 32-byte session nonce and must not reuse it
for another offer. The nonce is placed AFTER the full evidence packet and binds
the response to the original request/reviewer/attempt/offer revision. This is an
exact correlation check, not encryption, authentication, entropy generation or a
cryptographic commitment. UI consumers must escape untrusted payload/evidence;
receiving a packet proves neither human attention nor informed consent.

### The form with objections

An offer without an objection keeps its exact bytes (`FAHRVW\0\x01`, or `\x02` with
[read witnesses](REVIEWER_WITNESSES.md)). With at least one objection it is
`FAHRVW\0\x03`. That form always contains the list of read witnesses, even an empty
one. After the helper views and before the session nonce follow a big-endian u32
count and, for each objection, the u32 length of the helper's name, the name, and
one byte: 1 for hold, 2 for deny.

The names are in ascending order. A name twice, a helper without a view, any other
vote byte and an empty list are refused. An older client refuses the new form at
its header instead of showing the request without the objection. The opposite case
cannot be seen from the bytes: an older host does not report an objection it knows
of. A client can therefore say "none reported", and not "none".

### The form with earlier stops

If something stopped the action before, the offer is `FAHRVW\0\x04`. It always
contains the list of read witnesses and the list of objections, even empty ones. After
the objections and before the session nonce follow:

- a big-endian u64 with the number of all earlier reviews that did not let it pass,
- a u32 with the number of those that are named, and each of them: u64 attempt, u64
  round, u64 version of the evidence, one byte (1 for held, 2 for held and narrowed, 3
  for denied by a fixed rule), its objections in the form above, and a u32 count of
  names that abstained or gave no vote, each as u32 length and name,
- a u32 count of rejected requests and the u64 number of each.

Names and requests are in ascending order, reviews in the order in which they ended.
Every attempt counts the versions of its evidence itself. An offer is refused if the
two counts of reviews do not fit together, if a round appears twice, if a review of
this attempt had evidence from after this request or denied it, if a name has no view
or stands on both lists, if this request itself is among the rejected ones, or if
there is nothing to report. A program that does not know this form refuses it at its
header.

## Authority and acknowledgment

No response bytes are read before the entire packet is written and flushed.
The reviewer can explicitly approve, reject or revoke that one request. No
request substitution, batch, source update, scope expansion, automatic permit,
model decision or dispatch command exists in the protocol.

Approval samples the trusted host clock AFTER the complete response arrives,
journals the changed observation and checks the original input/control/epoch cut
before invoking FileHumanReviewer::approve. The original gate enforces expiry,
pending state and one-use key semantics. Reject/revoke use the original withdrawal
operations without depending on fresh evidence or a current clock. Withdrawal
does not release automatic reservations or settle an unknown external effect.

`ReviewerProgress::Applied` is delivered exactly once to the HOST after the
original durable transition commits. It carries the opaque FileHumanPermit only
for an approval. The small socket receipt contains correlation, decision and
committed revision, NEVER that permit. The actor-side driver still separately
needs its automatic reservation and fresh dispatch observations.

Receipt transmission is a later operation. WouldBlock/Interrupted retain the
write offset; failure does not undo the approval, rerun it or regenerate a key.
`committed()` retains the historical operation even if the socket later fails.
A peer that loses its connection without a receipt has an UNKNOWN response
outcome, not an implicit denial or permission to reapprove. An approved status
is never a key-recovery API. A storage error returns no key or success receipt;
recovery uses the original fence/revocation/cancellation rules.

The connection processes only its first fixed-size decision frame. Additional
stream bytes do not select a second operation and are not read. Offline packet
decoding rejects trailing bytes. There is no promise to detect arbitrary bytes
queued behind a complete valid first frame.

## Bounds and source evidence

Offers are capped at 16 MiB before body allocation; responses are 73 bytes and
receipts are 81 bytes. A step performs at most one 4-KiB read or write and one
final flush. Partial/blocked/interrupted I/O never resets offsets. Original view
and action validation still apply. These are logical byte/work bounds, not total
RSS, wall-clock or filesystem-sync bounds. Caller scheduling must stop abandoned
channels; no hidden runtime, polling thread or deadline extension exists.

Ten new Unix-socket integration tests cover exact presentation and two-key
publication, malformed/wrong bindings, a final response byte arriving at expiry,
changed complete input, rejection/revocation despite unavailable evidence,
acknowledgment loss, incomplete-response EOF, actual staging failure followed by
recovery, foreign/reopened owners, and declared-length/truncation bounds. A
compile-fail example checks that the connection has no dispatch API.

Verification attempted during this edit:

```text
RCH_REQUIRE_REMOTE=1 rch exec -- cargo +nightly-2026-09-07 test --locked -p fa-reference --test file_reviewer_transport
bash: rch: command not found
exit: 127
```

The new Rust, socket tests, doctest, formatting and Clippy are UNEXECUTED. No local
compiler fallback was used. No Beads packet, foundational admission or production
gate is closed; this is an implementation-status increment, not execution
qualification. Existing human, journal, endpoint and actor/helper tests and
reducers are unchanged. Plaintext trusted storage, cooperative locking, host
clock correctness, lack of independent anti-rollback protection and operator
responsibility for actual human authentication remain unchanged.
