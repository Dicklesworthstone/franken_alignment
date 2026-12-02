# Original live journal metadata through the Tower

The registered `tail` read now reaches the original acknowledged
`FileOversight` owner through a separately granted operator capability. It
captures one ordered suffix of that owner's journal and returns bounded pages
of redacted metadata. It works with ordinary and learned native Tower mounts;
it does not reconstruct a second owner or run numerical replay.

This is scoped progress on FA-135/FA-134 and the Tower dispatcher. It does not
complete the planned cross-layer event schema, source-frontier accounting,
decision replay, or qualification. The existing snapshot `tail` retains its
separate `since_seq` contract.

## Provision the original capability

The original supervisor calls `journal_tail_port(queries, events_per_page)`
and retains the returned `FileSupervisorJournalTailGrant`. The port is installed
with `PublicationTower::set_journal_tail(Some(port))`. Only the supervisor can
issue this disclosure; actor requests, situation grants, precheck grants and
explanation grants cannot create it. Installation requires the same original
actor gateway. The native port additionally binds the original host incarnation,
so replacing its mutable host slot with an equal-scope owner cannot adopt a grant.

Queries must be in `1..=1024`; page size must be in `1..=64`. Capture is bounded
by the original journal ceiling of 4096 records, checked before allocation. The
host fixes these bounds once. Clones share the same remaining allowance, and
each grant retains at most one capture. Dropping or revoking the noncloneable
grant withdraws disclosure and all of its continuations. Ports and cursors
retain neither the supervisor nor the grant.

## Select an explicit original revision

At the run mount, use the normal six-field `fa.tower_request/1` document:

```json
{
  "schema_version": "fa.tower_request/1",
  "operation_id": "journal-1",
  "address": "fa://7/run/8@3",
  "verb": "tail",
  "arguments": {"after_revision": "0"},
  "idempotency_key": null
}
```

Every integer is a canonical unsigned decimal string. `after_revision` is an
original journal ordinal, not a native control sequence, registration generation
or timestamp. A continuation has exactly `{"cursor":"17"}` as its arguments;
the cursor must be the next handle returned by this facade's original grant.
The caller cannot choose a page size, offset, capture boundary or disclosure.
Native `tail` rejects `null` and the snapshot's `since_seq` arguments. The
snapshot dispatcher refuses native journal arguments without consuming its
read allowance. Both typed and JSON entry points enforce these distinctions.

The first request captures exactly `(after_revision, basis.journal_revision]`.
Later pages use that same immutable cut even if the live owner appends events.
Starting at the acknowledged end returns a complete empty suffix. Starting
beyond it spends one accepted query and returns Unknown, never an asserted
absence of future history. A new capture retires the old continuation.

## Read a sealed historical result

The sixteen-field Tower envelope contains a `journal-tail` result with schema
`fa.publication-journal-tail/1`. Its closed wrapper binds the original run
registration and exact query address, marks the result `historical: true`,
states `current_eligibility: "not_observed"`, and names the disclosure
`redacted_journal_events`. The original operation ID and optional idempotency label are also sealed.
Public envelope edits cannot relabel the native result, including an Unknown
or error. An idempotency label correlates a read; it does not refund or replay
spent native query work.

A Known result carries the original scope, journal revision, control sequence
and recorded elapsed observation in `FileSituationBasis`. Its origin is
`acknowledged_owner`, with no synthetic checkpoint anchor. Global Tower control
sequences, source frontiers and costs retain their existing Unknown semantics.
Recorded time is an original observation; tail never samples a clock.

The value contains `after_revision`, `offset`, `through_revision`,
`enumeration_complete`, `continuation` and `events`. The lower bound stays fixed;
offset counts rows already returned, and through-revision ends this page.
Each row contains exactly `revision`, `kind`, `attempt`, `request` and `round`.
Optional IDs are present only when directly recorded by that event. Human
approval identifiers are not relabeled as actor request IDs. All 68 event-kind
labels are closed and cover the acknowledged native event variants, including
learned generation and helper-sidecar operations.

Labels describe recorded operations. A `publish` row is not an execution
receipt, and a `reconcile` row does not prove settlement. The existing original
outcome and explanation capabilities own those observations. Payloads, source
bytes, model state, policy literals, human keys, helper identities, votes and
salts are absent from both typed metadata and JSON. The redacted stream cannot
replay the authority machine.

`enumeration_complete` is true only when every row through the captured cut has
been returned. Exhausting a grant mid-capture returns no further cursor and
leaves completion false. Missing continuation alone never means complete.

## Fail without renewing work or authority

Operator role, tenant, mount and registration checks precede native work.
Foreign, forged, replaced and consumed cursors cannot skip rows or renew quota.
Every accepted capture or continuation spends one query before fallible work;
output failure does not refund it. A failed encoding never emits a partial
Known result or preserves a facade cursor that could retry consumed work.

Owner loss, conflicting owner borrow, storage failure and host replacement
invalidate retained progress. No disk fallback or newer capture substitutes for
the selected history. An absent capability, revoked grant, exhausted quota or
unavailable owner is explicit rather than a fabricated empty journal. Reads
preserve pending admission snapshots, canonical journal bytes, numerical state,
publication state, charged Unknown effects and every authority key.

## Authenticated operator service and finite command

On Linux, the existing ordinary, learned and resident operator services can
select this capability in their `fa.tower-operator-service/1` profile:

```json
"journal_tail": {
  "queries": 128,
  "events_per_page": 32,
  "disclosure": "redacted_journal_events"
}
```

This is an optional member of the existing profile, not a complete profile.
Its integers use the profile's JSON-number convention. Omission or null keeps
Tail disabled; unknown fields, noninteger or excessive bounds and other
disclosure markers refuse before setup. A Tail-only endpoint can set inspection
and explanation counts/replay to zero, keep explanation disclosure `"none"`,
and omit the other optional capabilities. It requires no numerical replay grant.

The service installs the capability from the existing original supervisor and
keeps the grant, cursor and remaining allowance across authenticated reconnects
and scheduled or resident handoffs. Retirement drops disclosure custody. Actor,
operator and independent human-review/Stop endpoints remain separately bound.

With a verified executable and configured operator endpoint, run:

```sh
supervise_publication tower-tail OPERATOR_PROFILE fa://1/run/3@41 --after-revision 0 --max-pages 128
```

The run address must carry the actual nonzero registration generation. The
command opens one authenticated connection and follows one native capture. It
caps requests by the smallest of caller max-pages, selected Tail queries and
the original transport exchange allowance. Existing cumulative byte, I/O and
elapsed bounds also apply. No reconnect, retry, fresh capture or hidden
follow-polling is performed by default. To observe later history, explicitly
start another capture after the previous captured end using remaining service
work, or select the finite follow option below.

Every response is checked before output and before any subsequent request:
closed schema and event labels, original registration/query, complete scope,
fixed native basis, initial revision, contiguous offsets/rows, completion and
nonrepeated cursors must agree. The command flushes each validated complete JSON
response as one output line. Success means explicit complete enumeration of the
captured suffix. A valid partial prefix remains output if a bound, missing
continuation, Unknown, Withheld or native refusal stops the command, which
returns a failure exit status. Check that status before treating the prefix as
complete. Output failure cannot spend another native query.

### Start with recent events or join at the current end

A late-joining operator can select `--last-events N` in place of
`--after-revision N`. The same selection is available in a Tail request as
`{"last_events":"N"}`. Use exactly one selector and a canonical decimal u64.

The original owner resolves this count under the same immutable borrow that
captures the journal. A shorter history starts at genesis. A zero count returns
an empty page at the acknowledged end. Both cases consume one original query.
The existing response reports the concrete lower bound in `after_revision`.
Both operator clients check that bound against the requested count and the
returned journal revision before emitting any rows.

For example, `--last-events 0 --max-pages 8 --follow-captures 4` begins with
an empty observation of the current end. Each subsequent capture begins at
the preceding completed revision, so arrivals during pagination stay in order.

### Follow a finite sequence of live captures

Select an explicit capture count to keep observing the same live owner:

```sh
supervise_publication tower-tail OPERATOR_PROFILE fa://1/run/3@41 --after-revision 0 --max-pages 128 --follow-captures 8
```

`--follow-captures` admits canonical decimal integers from 1 to 1,024 and counts
the initial capture. Omission remains exactly one capture. Each capture must
finish validation and flush its last JSON response before the client may start
the next one. Its next `after_revision` is the preceding capture's acknowledged
end, never the live owner's potentially newer revision. Events appended during
pagination therefore belong to the next capture without duplicating or skipping
rows. Empty captures count too; an empty historical suffix does not prove that
the live owner will remain idle.

Between completed captures, the client waits using the original profile's
`poll_ms` and checks the same elapsed deadline before and after that wait. It
uses one authenticated connection and the same original native grant. The
`--max-pages` limit covers **all** captures together, including empty pages;
profile queries, transport exchanges, bytes, I/O calls and elapsed time are also
cumulative. No completion renews an allowance, reconnects or retries a request.

Every new capture retains the complete original scope and registration. Its
revision, control sequence and recorded time cannot go backward; an unchanged
journal revision must retain the identical basis. Cursor identities remain
nonreusable across the whole session. These checks supplement the native
original-owner grant and the existing exact per-page validation.

Success means all explicitly requested captures completed. Exhaustion before
that count, an incomplete page, native Unknown/refusal, changed owner custody,
invalid reply, failed output or an expired deadline stops the command with a
nonzero result. Previously flushed valid JSON lines remain available. A valid
Unknown/refusal response is emitted before stopping; a malformed response is
not emitted. No failure starts a replacement capture. Even success describes
only the final observed cut, not future quiescence or an external effect's
outcome.

`tower-operator-exchange OPERATOR_PROFILE REQUEST_JSON` also validates native
Tail responses for explicit request documents. It remains an explicit document
exchange; only `tower-tail` performs bounded continuation over a captured suffix.

Both clients enforce each native event label’s permitted directly recorded IDs.
For explicit exchanges, every Known page must match the full profile scope. A
selected `journal_tail.events_per_page` also fixes the exact row count and
aligned offset, including continuations first seen after reconnect. Within one
explicit exchange, previously observed cursor IDs retain their original
registration, basis, starting revision and next offset; consumed or reissued
IDs refuse before output or the next request. An unqualified request address
cannot move an observed cursor to another registration. Unseen earlier pages
remain unknown to the client; the original native owner enforces cursor custody.

## Discover an original completed review

Start with a linked situation for the same original run: select
`{"request_links":true}` and retain the attempt's `attempt`,
`external_request` and `request_address`. Then read enough of the original
journal to include its `begin_review` record. That row directly records the
attempt and round together. A later `finish_review` row with the same round
locates the recorded completion; the completion row itself does not repeat the
attempt or external request. A `learned_sidecar_finish` row directly records
both attempt and round and can also locate a learned completion.

For example, after observing that external request `701` belongs to attempt
`1` at `fa://1/attempt/request-3-2-4-5-701@41`, a `begin_review` row with
`attempt: "1"` and `round: "801"`, followed by `finish_review` with
`round: "801"`, identifies the existing completed-review selector:

```json
{
  "schema_version": "fa.tower_request/1",
  "operation_id": "explain-observed-round",
  "address": "fa://1/attempt/request-3-2-4-5-701@41",
  "verb": "explain",
  "arguments": {"round": "801"},
  "idempotency_key": null
}
```

Use the actual observed identities; these example numbers are not a selection
rule. Tail rows carry no `request_address`, and `submit_request` or `text_message`
records disclose an external request without inventing its admitted attempt.
Never equate request keys, attempt IDs, human-approval IDs or journal positions.
A direct native attempt can have no external request. If a selected suffix
omits the needed `begin_review`, that suffix does not establish the ordinary
attempt-to-round link. An explicitly requested earlier capture can supply the
missing metadata within the same remaining grant; no client silently recaptures.

The situation and tail have independently observed bases. Retain both cuts and
do not describe them as one atomic observation. Explain has its own
`review_explanation` grant and, for numerical histories, its own numerical
allowance. A finish label discloses neither the verdict nor whether the result
was applied or refined. The [completed-review contract](TOWER_REVIEW_EXPLANATION.md)
owns that historical explanation and its separate current-eligibility limits.

## Verification scope

Native and public Tower regressions exercise real publication and learned
decoding, coherent pagination during owner advancement, custody and quota
failures, malformed requests, sealed response tampering, output refusal,
redaction and retained Unknown liability. See
`crates/fa-reference/src/action/consequence/delivery/persistent/requests/actor/journal_tail/tests.rs`
and `crates/fa-reference/tests/tower_journal_tail.rs`.

Sixteen additional service/client tests exercise strict profile selection,
original grant custody across reconnects, real authenticated pagination,
altered or substituted captures, finite caller/profile/transport/native bounds,
wrong peers, owner/output loss, and learned publication before and after its
independent human approval. They are under the example's operator and client
`journal_tail` test modules. Their source also passes the installed formatter's
syntax check; execution remains pending for the same environment limitation.

This session has no configured RCH executable or worker and lacks the qualified
`nightly-2026-09-08` toolchain. Source review and permitted syntax-only checks do
not establish compilation or runtime success. The implementation remains open
for required RCH verification; no bead or full roadmap packet is closed.

Additional composition regressions exercise Tail-discovered request/round
metadata through the independent completed-review Explain grant; separate
Tail/Fence custody with a retained charged Unknown and a refunded undispatched
reservation; and an original capture retained across a real learned resident
handoff and reconnect. The Fence fixture preserves the deployed clock domain
when selecting its native review profile so the positive test reaches the
original authenticated service. These tests remain authored source pending RCH
execution; see the [composition tests](../crates/fa-reference/examples/supervise_publication/workflow/actor_service/operator/tests/tail_composition.rs).

Nine additional finite-follow regression functions use the original native
owner and socket transport. They cover events arriving during pagination,
empty observations followed by new work, cumulative caller/profile/native
limits, altered later bases, owner/grant loss, write/flush failure, deadline
expiry and strict option admission. The changed client and test sources pass
scoped rustfmt and whitespace checks. They remain authored regressions pending
compilation and execution through the unavailable required RCH runner.
