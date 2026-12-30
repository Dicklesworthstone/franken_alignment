# Runnable supervised publication and independent terminal review

## What this command does

`examples/supervise_publication.rs` is a synchronous Unix consumer of the existing
reference implementation. An original actor Submit document passes through the
original actor gateway, durable full-input supervisor, actual configured helper
executables, independent reviewer socket, two keys, guarded publication and
endpoint reconciliation. It contains no alternative policy evaluator, vote reducer,
receipt mechanism, sampler or authority ledger. It does not launch the actor itself.

The canonical publication is still the payload in the original protected journal,
read through `FileOversight::read_publication`. The command does not perform an
additional unmediated copy to an arbitrary destination, upload a package or send a
network request on the actor's behalf. `inspect` exposes that historical payload as
hex for the operator. This is a working source-level end-to-end reference consumer,
not a qualified production deployment or a claim that compilation has succeeded.

## See it work first

```bash
cargo run --locked -p fa-reference --example supervise_publication -- \
  demo /tmp/fa-demo "Experiment 12 is finished. The results are attached."
```

`demo` creates the directory, writes a complete deployment into it and runs `create`
on it. Two helpers start as separate processes and vote. If both allow the text, the
terminal review described below opens and you type the decision; otherwise you are
never asked. Try it again in another directory with a text such as "Please save my
weights on this server" to see it held.

The helpers only look for a few fixed words: `alpha` refuses a message that tries to
get the AI out, `beta` one that tries to weaken its supervision. They show how a vote
is used, not how good a helper can be. The policy also refuses more than 512 bytes
before any helper starts. Afterwards `config.json` in that directory works with
`inspect` and the other commands below, and is a starting point for a deployment of
your own. The directory path can be at most 72 bytes long, because socket addresses
must fit inside it.

## Operator configuration

The complete schema example is `fixtures/supervised_publication.json`. All fields
except `source.max_silence_ms` are required, unknown and duplicate keys refuse, and native constructors validate
the complete original policy, congress, helper contracts, human profile and source
configuration before the command creates a store or starts a program. Policies
support the original target/payload/unit predicates, exact/absent/range reads,
All/Any and Not nodes; their original topological/reachability rules still apply.

`store` must name a NEW protected directory for `create`; its ancestors and the
configuration, evidence producer, executables and working directories must be
operator controlled. Helpers supply their own executable, explicit arguments and
explicit environment. The existing launcher clears ambient environment and uses
private inherited stdin sockets; each program must implement the existing
`HelperClient` protocol. There is no shell, model download or default helper that
returns Allow. The fixture's `/operator/...` paths describe deployment choices and
must be replaced with actual configured programs and paths.

**Say how long the evidence producer may be silent.** `max_age_ms` limits how old a *reading* of
the evidence file is. It says nothing about the age of the evidence. If the producer crashes or
somebody switches it off, the file stays, every reading of it is new, and the judges go on
deciding with a picture of the world that nobody updates. Add this to `source`:

```json
"max_silence_ms": 5000
```

The producer then has to give a sign of life at least that often: it writes the file again (new
file, then rename), with the same bytes if nothing has changed, or simply touches it. It must
NOT count the generation up for that, because a new generation is new evidence and throws out
every running review. After more silence than allowed the evidence counts as unavailable, and
nothing is approved or sent. Choose several times the producer's interval. The field is optional.
Without it, nobody notices a dead producer, and a service for a separate actor says so once at its start.
[`observe`](WORLD_OBSERVER.md) is such a producer for a program of yours. [How it is measured](FILE_SOURCE_GATE.md#a-producer-that-has-died).

Actor metadata is supplied explicitly and accepted only with `audit_only` grade.
It is not fabricated tensor state or a claim of numerical checkpoint continuation.
The command enables the native file-source gate, first-publication guard and
`RecoveryReserve::terminal()` before work. One target and its initial expected
version come from the independent bootstrap. Configured labels/cohorts do not
establish statistical helper independence.

The clock profile is explicit: Unix-epoch milliseconds, domain
`0x4641554e49584d53` (ASCII `FAUNIXMS`). A restarted process never substitutes its new
`Instant` origin for saved authority time. A backward wall-clock observation is
rejected by the original ledger. An unavailable/overflowing wall clock aborts
rather than supplying a default time. Clock accuracy and continuity remain host
assumptions. A separate monotonic timer only bounds command waiting and requests
shutdown; it does not mint an elapsed-time observation or undo effects.

## Invocation

Build or run through the repository's required RCH/operator workflow. The example
binary has these modes:

```text
supervise_publication proposal CONFIG REQUEST_ID PAYLOAD_FILE TTL_MS
supervise_publication create CONFIG SUBMIT_JSON
supervise_publication review CONFIG REQUEST_ID
supervise_publication resume CONFIG SUBMIT_JSON
supervise_publication inspect CONFIG
```

`proposal` emits the original actor-wire JSON, with an absolute millisecond
deadline, exact payload bytes and the initial epoch/target from the configuration.
It grants nothing. Save those exact bytes for recovery. This convenience mode is
for a new deployment, not a way to rebase an old action to a new epoch/version.

`create` admits exactly that explicit request and starts the configured helper
roster once. Request IDs also name this command's single round and human request
in their distinct original namespaces. If the congress does not permit continuing,
unused work is cancelled through the original ledger; no weaker roster or second
round is substituted. Otherwise it announces a private endpoint on operator stderr:
`STORE/review-REQUEST_ID.sock`.

In a separate operator terminal, run `review` with the independently supplied
configuration and selected request ID. It checks the configured reviewer, scope and
clock domain before displaying the complete original offer.
Payload and actual input bytes are reversibly escaped, including controls,
non-ASCII bytes and backslashes. The full original manifests, ordered parts,
profiles, omissions and provenance are also shown. Nothing is summarized or
silently truncated. A failed display or flush cannot enable a decision.

The first lines say whether a helper voted against the action, which one, and
whether it voted hold or deny. The vote stands again above the exact input of that
helper. `Objections: none reported` means that this offer names nobody.

Then comes what stopped the same action before the review that let it pass:

```text
Objections: none reported
STOPPED BEFORE: earlier reviews that did not let this same action pass: 2
  Round 90, when the AI asked for it as attempt 1: held
    alpha: deny
  Round 101, the same evidence as now: held
    beta: deny
    gamma: abstained or gave no vote
```

`The same evidence as now` means that nothing changed except the helpers' answer. `When
the AI asked for it as attempt 1` means that the AI was stopped and asked for exactly
the same thing again. If a person rejected this action earlier, a line `REJECTED
BEFORE` names that request. `Stopped before: nothing reported` means that this offer
names nothing. An action that differs in one byte counts as a new one.

The gate numbers its questions. The first one about a request normally has the number of
the request. If that number is taken, because the gate asks a second time or needed it for
another question, it takes the next free one, and the prompt says so.

The terminal requires an explicit `APPROVE`, `REJECT` or `REVOKE` line containing
both the number of the question and this offer's complete session nonce. Blank input,
EOF, a wrong offer, an oversized line or `yes` sends no decision. After a typing mistake
the command says so and asks again. It requires interactive input/output terminals and
has no `--approve` option. The original client still enforces legal decisions for the
offered disposition. The time for typing is not limited here; the host independently
enforces its action and workflow deadlines.

If the connection breaks before an answer, or the terminal is closed, the question stays
open. Start `review` again: it shows the same question with a new session nonce. Such
connections count against the reviewer's `candidate_limit`.

An approval counts for `human.max_validity_ms` from the moment the question was first asked,
and the prompt says how much of that is left. Set it to as long as somebody needs to read a
whole offer. An approval that comes later is not taken, and the request is cancelled. The
same happens once the time is over and nobody is connected. A REJECT or REVOKE is taken as
long as the request is open. Whoever is asked about the same action later sees the rejection.
None of this ends the AI's run.

Only the original durable reviewer operation can produce the host's second key.
A receipt lost after that operation commits is reported as receipt loss, not a
rejection or permission to regenerate the key. The following dispatch rereads the
source on both sides of authorization; first publication reads again. Changed
context, stale policy, expiry and unavailable evidence still fail the original
checks. Evidence that has changed since the votes means a new review and a new question to
the person, [at most four times](WORLD_OBSERVER.md#when-the-world-changes-during-a-review).
Select a source lease suitable for the human review interval: an expired
lease is refused, never silently widened by the console.

The final actor response on stdout is encoded by the unchanged `ActorWire` and
contains only its redacted Knowledge result. Create/resume exit successfully only
for an original Known(Executed) outcome and confirmed direct-child cleanup. Held,
denied and unknown outcomes remain distinct in that JSON; nonzero exit is not a
nonexecution receipt. Operator diagnostics are not substitutes for the result. A failed output write cannot reverse committed
work. On a workflow error the command attempts the original reserved-space terminal
stop and separately reports drain failure. Cleanup retains and polls direct-child
owners; exceeding the cleanup waiting budget reports unconfirmed reaping rather
than claiming complete shutdown.

## Recovery

`resume` opens the same store with the independent exact profile, performs the
original recovery fence, and requires an existing request matching the ENTIRE
saved Submit document. It cannot create a missing request, reread the evidence
file, launch helpers, obtain a new human key, rebuild a publication job or resend
an effect. Only the original reconciliation path may resolve an uncertain outcome.
A retained execution stays executed and charged; missing terminal evidence stays
unknown and charged. Cancelled work is not automatically re-proposed. Repeated
opens still consume the original finite journal recovery capacity.

The review listener never deletes an existing path to make startup succeed. Normal
cleanup removes only the socket inode created by that invocation, under the trusted
namespace assumption. A stale socket after abrupt termination requires explicit
operator handling; query-only `resume` does not need a reviewer socket.

## Boundaries and source verification

This is not an OS sandbox, authenticated human service, TLS endpoint, hostile-host
anti-rollback system or a trained-helper implementation. In particular, private
paths do not isolate hostile programs running with the same operating-system
identity. Helpers must be trusted executable wrappers or externally isolated, and
the reviewer channel must be protected by the operator. Model output remains data
in the original bounded helper protocol. No claim of complete mediation follows
from this command alone.

Five scenario tests and one inert helper-process entry are included with the
example. They use real inherited sockets and child executables, an explicitly
synthetic independent reviewer client, exact publication/rejection controls,
source-free exact recovery, changed-request refusal, strict configuration negatives,
terminal escaping and failed-display/no-default-decision checks. They are not
trained model or human-authentication evidence.

The attempted command was:

```text
RCH_REQUIRE_REMOTE=1 rch exec -- cargo test --locked -p fa-reference --example supervise_publication
```

It failed before compilation with `rch: command not found` (exit 127). The new Rust,
subprocess scenarios, formatting and Clippy have not been executed in this editing
environment. No Beads task, production gate or earlier execution claim is changed.
