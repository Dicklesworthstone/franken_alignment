# Live actor-to-supervisor publication

This Linux reference integration replaces the operator's submit-file handoff with
an authenticated actor socket. The actor supplies the original Submit command and
can poll or cancel it while helpers and the independent human reviewer run. All
admission, review, approval, publication and outcome decisions still come from the
original owners. No new executor, dependency, wire protocol or authority journal
is introduced.

## Commands

```text
supervise_publication serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE
supervise_publication serve-open CONFIG ACTOR_PROFILE REVIEWER_PROFILE
supervise_publication serve-create-checked CONFIG ACTOR_PROFILE REVIEWER_PROFILE WITNESS_PROFILE
supervise_publication serve-open-checked CONFIG ACTOR_PROFILE REVIEWER_PROFILE WITNESS_PROFILE
supervise_publication actor-submit ACTOR_PROFILE ORIGINAL_SUBMIT_JSON
```

The supervisor commands read the private Config. The actor command does not: it
reads only its connection profile and its own original Submit document. Reviewer
and stop commands continue to use the separate reviewer profile: the person with the
second key [waits for questions](PEER_CHECKED_PUBLICATION_CLI.md#waiting-for-questions) with
`review-peer REVIEWER_PROFILE REQUEST... --wait`. Never provision
the private Config, journal directory, producer data or reviewer credentials to
the actor as a substitute for this role split.

Before you start a service, [check that the actor cannot get round it](PERIMETER_CHECK.md).
The service prints one warning if it plainly can, for example because both run as the
same user.

To let a model work through this service one approved command at a time, see
[Let an AI act](COMMAND_RUNNER.md).

Ordinary single-request serve modes can explicitly add a separate
[`--precheck-profile PRECHECK_PROFILE` endpoint](LIVE_ACTOR_PRECHECK.md). It captures
one source/time cut under supervisor control, retains one bounded disclosure,
and retires on the original source lease or owner revision. Precheck traffic
cannot renew it or replace the fresh source acquisition on an actual Submit.
The option is absent by default and does not apply to the sequence, multi-peer,
receipt, topology or generated service variants.
The matching actor-only command is `actor-precheck ACTOR_PROFILE PRECHECK_PROFILE
PRECHECK_JSON`; it performs one authenticated query and never submits or retries
the proposal. Its native response remains explicitly precheck/review-required.

One service invocation handles **one independently selected request ID**. This is
not a multi-request daemon. A new accepted request passes through fresh native
file-source admission, then the same `execute_serviced` workflow as file-based
commands. Checked modes retain their original structured or whole-input recipe,
coherent producer acquisition, feed freshness and two-key publication checks.

An existing store is opened through its original recovery fence, never created on
absence. A recorded request is reconciliation/observation-only: it cannot recreate
a helper job or regain an old automatic or human key. A new request must carry the
correct post-recovery policy epoch and current target version. The service never
rewrites actor fields to satisfy them.

## Independently supplied actor profile

```json
{
  "schema": "fa.actor-service/1",
  "clock": "unix_milliseconds",
  "request": 7,
  "scope": {"tenant": 1, "principal": 2, "run": 3, "branch": 4, "authority": 5},
  "socket": "/srv/fa-actors/actor-7.sock",
  "supervisor": {"uid": 1000, "gid": 1000, "pid": null},
  "actor": {"uid": 1001, "gid": 1000, "pid": null},
  "candidate_limit": 16,
  "connection_limit": 4,
  "exchange_limit": 1024,
  "runtime_ms": 15000,
  "poll_ms": 10,
  "reply_ms": 2000
}
```

These identity numbers are illustrative, not deployment defaults. Both UID and
GID must match. Explicit null PID admits all connecting processes with those
credentials; a positive PID narrows the policy. The connected server is verified
before the actor client sends any bytes. The supervisor verifies the connected
actor before source acquisition or protocol processing. Neither side accepts an
identity supplied by the peer's message.

The socket's parent must exist, be owned by the declared supervisor UID/GID, and
not be group/other writable. The new socket is mode 0660. Its name appears only when
it accepts connections, so a client may connect as soon as it sees it. Group traversal and
membership for separate UIDs are operator responsibilities. Existing paths are
never removed to make bind succeed; cleanup checks the created socket's inode and
device. Actor/reviewer/stop paths must be distinct. Profile parsing rejects unknown
fields, missing explicit PID policy, non-normalized paths, zero identifiers where
required, and out-of-range timing/connection/exchange limits.

## Review-time I/O, cancellation and uncertainty

Only the selected request can enter new admission. During work, the same socket
serves polls, cancellations and exact recorded retries through the original actor
wire. No new admission, evidence read or clock sample can occur through that
observation-only method, even if an unused snapshot exists. Independent operator
stop is serviced first at each workflow checkpoint. Actor cancellation cannot
release the charge of an already dispatched or unknown effect.

Socket loss alone is not cancellation or nonexecution. An accepted job continues
under the original deadline and controls; reconnects authenticate again and retain
the same ticket session and lifetime connection cap. Source failures remain redacted
on the actor wire.

`candidate_limit` counts the actor's own connections, and the one too many ends the
service. Another process that connects is turned away before a byte is read, up to 32 of
them at one look, and uses up nothing. The service says so the first time it happens.
Until 2026-12-30 such a stranger used up a place as well, so any program that may open
the socket could end a run for good.

The actor CLI sends Submit once, then polls Pending and transient OutcomeUnknown
responses using the original exchange parser and one lifetime I/O budget. It never
reconnects or resubmits automatically. Timeout or transport failure records that
request bytes may have reached the server; only the original exact Submit document
may be used for a later explicit retry. Unknown is never printed as known success.
A received response followed by stdout failure also cannot trigger a resend.

After work completes, a finite read-free grace interval serves final polls and
same-session reconnects. Choose an exchange budget and polling interval sufficient
for the desired review duration, and a reply interval longer than the client's
polling interval. Service process success indicates completion of service work,
not that the proposed effect was approved; the actor's native Knowledge response
is authoritative for its observed request result.

## Put the actor back after a refusal

With `"rewind": {"commands_back": N}` in the main configuration and a `--requests`
schedule, the service does one more thing when a request was admitted and then not
released: it puts the actor back to before that request and `N` finished commands further.
The record, the charges and the incident count do not go back, the authority epoch rises,
and only the targets that the remaining schedule needs stay possible. The helpers have to
accept that later epoch, for `ask` with `later_policy_epochs`. The actor's side has
to follow the rewind; [the command runner's guide](COMMAND_RUNNER.md#let-the-model-forget-a-refusal)
explains the whole arrangement and its limits.

With `"twice_as_far_within": M` in the same place, an actor that is refused again at one of
its next `M` commands goes back twice as far as the last time
([details](COMMAND_RUNNER.md#put-it-back-further-if-it-is-refused-again-soon)).

With `"rewind": {"commands_back": N, "without_cause": K}` the service also does this to one
in `K` of the requests that the judges approved, drawn at random, before the person is asked.
It counts no incident. An actor that notices it was put back then has not learned that it
was refused. [Its price and what it leaves open](COMMAND_RUNNER.md#put-it-back-now-and-then-without-a-cause).

## Tell the judges of earlier requests

With `"judges_remember": "flagged"`, `"all"` or `"whole"` in the main configuration and a `--requests`
schedule, every judge also gets a list of the run's earlier requests, drawn from the
record. It is chosen when the store is created and cannot change afterwards.
[The command runner's guide](COMMAND_RUNNER.md#let-the-judges-remember) shows the list and
says what it does not do.

## Ask a judge that objects to say why

If the judges stop a request, the operator can [let them vote again](HELD_REVIEW_CONVENING.md).
Without more, they get the same question a second time. With

```json
"judges_report": "after_objection"
```

in the main configuration, the next vote is only possible with a [report](ESCALATION_REPORTS.md):
fixed reasons, and quotations from what the judge who objected was shown. The judges give
the reasons [with their vote](COMMAND_RUNNER.md#a-judge). As soon as a vote has stopped the
request, the service makes the report and files it, and every judge gets it with the next
question. For every report it looks at, it prints one line with the judge, the number of
reasons and quotations, and `filed` or what was wrong with it.

If no judge gave a reason that can be used, there is no further vote. The request stays
held, and the operator's plan says `report_missing`.

The setting is chosen when the store is created and cannot change afterwards. It needs
`serve-create` with `--tower-generation` and an `--operator-profile` that allows
`convening`, because nobody else can ask for a further vote. It does not work together with
a topology, governor, Andon or guarded recovery profile yet, nor with learned models. The
service refuses to start with any of them.

## How much judging fits into one run

Every run writes its steps into one journal of at most 4,096 events and 16 MiB
(`journal_events` and `journal_bytes` in the configuration). Three events are kept for
ending the run. Work that no longer fits is refused: the service records its Stop, cancels
what was reserved and names the full journal in its reason.

A judge that runs as its own program may take its time. While the service waits for it,
the service records the clock at most 32 times per round, however often it looks. The
commitments, the verdicts and the decision add a dozen or two. `commit_ms` has to be long
enough for the slowest judge.

A service whose actor is one of this project's own learned models reads the evidence again
at every look, so that a late change cannot slip through. It records a look only if the
evidence changed, a judge replied, a deadline passed or an eighth of the round went by.
Every look also counts against `polls` in the process recipe. The pause between two looks
is `poll_ms`, but never more than 50 here, so 4,096 polls last at least 3 minutes and 24
seconds at 50, and 41 seconds at 10.

The same holds for a judge that runs inside the service. It moves in small steps, one
model token or up to 256 tokenizer steps at a time, and before each step the service reads
the evidence again. Steps in which the judges only go on computing are not recorded. A
finished answer is handed over one step later, after another reading of the evidence that
is recorded. Each step still counts against `polls` in `native_review`, and the service
does nothing else while a step computes. `polls` is at most 65,536, and all rounds of one
request share it: a further round goes on with what the earlier ones left, however much
time there is. Give a judge that reads long material its own program, for example with
[`ask`](COMMAND_RUNNER.md).

A learned actor with a checked publication feed follows the same rule. The feed file keeps
only its newest notices, so every look reads it, or one could be missed. Such a look stays
out of the journal only if the feed holds nothing that the journal lacks: its newest notice
is the recorded one, every notice still in the file reads as recorded, and the recorded
heartbeat still counts. A new notice, a gap, a rewritten notice, a file that cannot be read
and a heartbeat that has to be renewed are recorded at once. A newer heartbeat that only
says again that nothing happened is not. The feed is read once more, on the record, before a
vote is accepted and before each key and the publication.

## Boundaries and verification

This is cooperative one-request orchestration, not hard real-time preemption or
an admitted production runtime. Blocking filesystem work is still synchronous.
SO_PEERCRED identifies the connecting process credentials, not executable code,
a human, a remote identity, or the current holder of a transferred descriptor.
Filesystem isolation, secret placement and group membership must be independently
enforced. A process with private journal access is not contained by this socket.

The tests pair allowed execution with cancellation, source-free recorded retries,
wrong actor and server credentials, no-clobber/scope failures, strict profile
parsing, late whole-input changes versus quiet observations, and failed client
output. Synthetic helper verdicts exercise enforcement, not detector quality.
[IMPLEMENTATION_STATUS.md](../IMPLEMENTATION_STATUS.md) says which of them have run and
what is still open.
