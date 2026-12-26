# Replay-verified publication situations

The executable registers `situation` before shared live-service options.
Ordinary, independently bound learned, and fleet views therefore reach the same
historical parser with the complete argument list. Incompatible flags remain
visible and cannot select a live owner or be silently discarded.

This scoped FA-136 increment serves plan §17.8 and FI-A02/FI-A18: an operator can
identify pending work and unresolved publication liabilities from one original
journal cut, without opening a recovered owner or performing any effect. It is
not the full fleet situation/planner/address-resolver implementation.

## Native capture and read-only replay

`FileOversight::situation()` extracts a healthy live owner's acknowledged state.
`FileOversight::begin_read_situation(directory, profile, optional_anchor)` reads
one bounded canonical image and returns `FileSituationReplay`. Advance it by
1–64 original events per call, then consume it with `finish`; `read_situation`
is the synchronous convenience operation. Zero event budget yields without work.
The cursor exposes progress but never a partial situation. Every event, including
an unrelated suffix after the interesting effect, must pass the original machine.
Failure or unwind permanently disqualifies that reconstruction.

Reads can run beside a live writer or after a crash. They neither acquire its
writer lock nor fence, clean staging, observe time, read evidence, call helpers,
reconcile outcomes, refund rights or supply recovered roles. Replaying an event
uses the original in-memory publication machine, not an external send. The
profile is independently supplied; a file cannot choose its own bootstrap.
Unsupported histories needing separately bound numerical recipes fail closed,
with no plain-history fallback.

Optional `FileHistoryAnchor` custody checks the exact original prefix against
the same image before replay. A valid append-only successor is accepted; an older
cut or equal-counter fork is not. The report names the checked prefix separately
from its end revision. An unanchored suffix is not authenticated by a prefix,
and replacing both the journal and independently retained anchor defeats this
protection. No signature, source-authenticity or power-loss qualification is
claimed.

## One historical basis, bounded immutable pages

A finished `FileSituation` yields `Knowledge<FileSituationPage, FileSituationBasis>`.
The basis binds the complete authority scope, original journal revision, original
control sequence, recorded clock observation and capture origin. Journal revision
and control sequence are not interchangeable. A recorded tick is historical,
not current time or a fresh source lease.

The origin distinguishes `AcknowledgedOwner` from `CanonicalImage`. An ambiguous
replacement can be visible on disk without being acknowledged to the writer:
a poisoned owner refuses live capture, while an independent canonical read may
report the visible image with its weaker origin explicitly retained.

Each page has 1–64 entries (or one complete empty page for an empty history).
Continuation tokens are process-local, non-authorizing data branded to the exact
immutable report. They cannot cross captures, even equal-revision captures or
forks. Repeating a token on the same report is read-only and deterministic. A
writer may advance after capture without changing any of its remaining pages.
The immutable report retains bounded attempt metadata, not the full journal,
source snapshots or helper sessions after replay finishes.

## Canonical attempt addresses

Every exported attempt now carries the registered canonical identity
`fa://<tenant>/attempt/<id>`. The tenant comes from the independently supplied
publication scope; the attempt ID is the exact journal key. The address is a
typed value in the reference library, not a formatted convenience string and not
a capability. Parsing accepts only the exact registered noun set from
`registry/vocabulary.json`, rejects unknown kinds, zero IDs, leading-zero aliases,
extra path/query/fragment syntax and malformed generations, and round-trips one
canonical spelling. This is the first executable FA-134 foundation needed by the
full FA-136 address-pagination contract; general resolution, authorization
filtering and `fa get` / `fa related` remain separate open work.

## What is reported

### Forecast evidence and incidents before a review exists

`FileSituationPage::forecast` carries the original configured consistency lane
from the same immutable machine and journal revision as the publication summary.
It is absent for owners without a predictor; a configured predictor with zero
jobs and zero samples is a distinct observation. This projection works before
the first attempt or congress round and for independently bound raw-residual
and owned learned K/V histories.

On live Tower reads, the client checks the exact lifetime threshold against
the reported integer likelihood products before emitting a forecast page.
A new observer must start at one over one. A crossing on the final sample
must reach the threshold on that sample, while an earlier crossing remains
latched if the ratio later falls. The client also checks that incident loss
remains visible and that each reported Stop attempt has a receipt or an error.
A receipt must advance its original control sequence, fence its expected
authority epoch and fit the recorded Stop, control sequence, authority epoch
and dispatcher epoch at the enclosing cut. Later recovery can advance those
counters while preserving the original receipt and its operation.
These checks detect contradictory reports without replaying the original factors.

The projection retains the exact lifetime alpha, likelihood numerator and
denominator, sample count and first crossing; original prediction jobs and
maximum; registered event domain; pending native attempt and separate external
request; and recorded coverage loss. Failed or pending forecast work does not
become a likelihood sample. The terminal policy and first native incident are
reported separately. The incident keeps its original cause, actor revision,
sample/job counts, pending attempt, local Stop receipt and last Stop error.
A later coverage loss does not replace an earlier threshold incident.

The command automatically emits `fa.publication-situation/3` for a forecast-bearing
page and requires its `knowledge.value.forecast` object. Owners without a
predictor retain the exact `/1` shape. `/2` is reserved for the existing linked
live inspection projection. Exact ratios use all 129 little-endian u64 words,
each encoded as a decimal string; neither floating-point approximations nor
posterior probabilities are introduced. `calibration: "not_established"` records
the limit of this historical observation. A quiet process grants no permission.

Use the existing independently supplied recipe path:

```text
supervise_publication situation CONFIG --learned-recipe RECIPE --history-anchor INPUT
```

The original complete numerical recipe and any selected terminal policy or
progressive precision contract must match. Corrupt suffixes, wrong recipes or
failed external anchor custody produce no fabricated forecast report. Inspection
does not need the live evidence files or helper executable to be available and
does not open a recovered owner, forecast, sample, fence or refund anything.
The historical basis distinguishes an acknowledged live capture from a canonical
image visible after an ambiguous write, and names the checked anchor prefix.

Each page repeats the same captured forecast. Cancellation is represented by
the original Stop receipt's count and refunded units, keeping the report bounded;
it supplies no endpoint settlement. An earlier independently requested Stop
retains its own operation ID even when a later forecast incident references it.
Unresolved or already executed effects retain the original summary's charges.
The existing 65,536-byte page and 4,194,304-byte invocation limits still apply.
Repeated large exact ratios can exhaust the total output allowance; that refusal
retains the original nonzero-exit and partial-output contract.

Native and loaded-service regression definitions cover configured absence,
pending work before an attempt, threshold versus coverage incidents, exact
raw/owned replay, unchanged files, first-incident retention, write ambiguity,
corrupt suffixes and output bounds. Required RCH compilation and execution remain
pending in the editing environment. This is a scoped FA-111/FA-136 observation
increment under plan §§12.7, 13.2 and 17.8, not a calibration or qualification result.

### Publication accounting

The same captured forecast is available through separately granted live
inspection; see [the live owner contract](TOWER_PUBLICATION.md#inspect-the-original-live-owners-situation).
Live unlinked and request-linked forecast pages use `/3` and `/4` respectively.
The existing `tower-situation` client checks their complete bounded shape and
requires the exact same forecast, basis and summary throughout pagination.

Whole-cut accounting is repeated on every page: available, reserved and charged
units, policy/dispatcher epochs, suspension and recorded stop status, execution
count, total attempts, retained actor-request count, and pending/unresolved/
terminal attempt counts. Page boundaries do not shrink these totals.

Each attempt includes its canonical address, original stage, exact target identity, requested units,
payload byte count, proposal epoch and deadline. Payload bytes, witnesses,
policy literals, helper inputs, votes, credentials and permits are not exported.
This remains a privileged supervisor surface, not a redacted actor protocol.
Retained requests refused before any attempt are counted but are not invented as
attempt records.

Unresolved outcomes come first, followed by pending attempts, then confirmed,
denied or cancelled attempts. IDs break ties. This is deterministic lifecycle
triage, not planner-estimated information gain or an instruction to perform a
remedy. Dispatching, Unknown and IrrecoverablyUnknown all count as unresolved.
Abandoned uncertainty remains charged; it never becomes a confirmed failure or
success. Only the original ledger and endpoint receipts establish their outcomes.

## Verification status

Ten native regression functions and two compile-fail examples accompany this
increment. They exercise real two-key publication, unknown abandonment without a
refund, whole-cut pagination, no prefix escape, immutable captures, equal-counter
fork/rollback refusal, bad suffixes, a visible unacknowledged replacement,
empty history and malformed input. Positive cases use the original owner and
canonical journal, not fabricated success states.

Compilation, runtime execution, formatting and Clippy are pending. The required
remote RCH runner and Cargo are absent in this editing environment. Source and
whitespace review do not establish passing tests. No bead, production gate or
full FA-136 acceptance is closed. Source authenticity, deployment authorization,
numerical recipe selection, general address resolution and planner ranking remain separate obligations.

## Operator command

```text
supervise_publication situation CONFIG [--history-anchor INPUT] [--page-size 1..64]
```

This is the registered `situation` read vocabulary, scoped to one supervisor
publication domain. It is privileged inspection, not the actor precheck endpoint.
The command owns its full grammar before shared mutation/credential options can
be stripped. Unknown, repeated or malformed options refuse before opening files.
The default page size is 32; both optional arguments may appear in either order.
CONFIG supplies the independent original bootstrap and finite runtime bound.
Supply the optional anchor from independent trusted custody outside the authority
store. The command checks the selected and resolved paths before reading the
anchor, including parent-directory symlinks. The same check applies to ordinary
and learned situation reads. Regular-file and size limits still apply. The path
check alone cannot establish provenance, exclusive file ownership or freshness.
The operator supplies those guarantees.

The command reads one original canonical image and verifies its entire history
in one-event cooperative replay steps. It prints nothing until native finish
succeeds. Every subsequent page comes from that same immutable report; a writer
advancing during stdout does not change the remaining pages. No private input
source or helper executable is opened, no writer lock is acquired, and no
recovery fence, staging cleanup, outcome reconciliation or effect is performed.
Unsupported learned histories are not downgraded to a plain publication report.

Stdout is newline-delimited `fa.publication-situation/1` JSON. Each page contains
one native Known value, its historical basis, whole-cut summary, offset, bounded
attempt metadata and `enumeration_complete`. IDs, clocks, counters and sizes are
decimal strings, preserving full-width values. The completion marker means the
last page of this captured attempt enumeration, NOT a complete-world observation,
current source eligibility, acknowledgement of an unanchored suffix, or proof
that all effects are resolved. `historical: true` and
`current_eligibility: "not_observed"` make that distinction explicit. Native
continuation tokens stay process-local; the command does not accept imported
cursors or reopen a later image under an old page offset.

Exit zero means a fully verified historical report was emitted. Unresolved or
irrecoverably unknown effects are valid report content, not a false report of
success or nonexecution. Missing/corrupt history, wrong profiles, failed custody
or replay, expired elapsed allowance and output failure return nonzero without
fabricated empty data or automatic retry. Consumers must retain exit status as
well as the JSONL stream.

One elapsed allowance begins before configuration reads. It is checked around
anchor intake, canonical read/replay, finish, rendering and every output boundary.
Reads, decoding, a single original event and stdout remain cooperative synchronous
operations, not preemptible deadlines. Output is limited to 65,536 bytes per page
and 4,194,304 bytes across the invocation. An exceeded bound fails before writing
that page. A failed or late output can leave a prefix, partial line, or even a
complete final line visible despite a nonzero exit; the command never restarts
replay or repeats an output page in response.

## Operator verification and change record

2026-10-30: native captures, cooperative replay and exact historical custody were
added first, followed by this consuming operator command and bounded JSONL view.
Ten additional operator regression functions exercise real two-key unknown
abandonment, live-owner reads with unchanged files/source counters, complete empty
versus missing/corrupt history, exact custody and rollback, strict top-level
arguments, each replay deadline boundary, cumulative output limits, partial/late
stdout, and a real writer advancing while the earlier captured pages drain.
Synthetic maximum-width rendering vectors test representation only, not accepted
control histories. All eleven original action stages have distinct spellings.

The combined twenty runtime functions and two compile-fail examples remain
unexecuted here. Required native/example tests, canonical check and Clippy cannot
start because `rch` is absent; formatting cannot start because `cargo` is absent
(exit 127). Byte-preservation/whitespace checks and independent evaluation of the
actual format-string literals found a 27,706-byte full-width 64-row page and a
1,662,976-byte bound for 1,024 separate worst-width one-row pages. Those checks
are not Rust compilation, execution, performance measurements or qualification.
The general FA-136 and associated beads remain open.

## Compare changes since an independently retained cut

```sh
supervise_publication situation CONFIG --changes-since ANCHOR --page-size 32
```

Use this mode to identify newly pending work, settlement, or unresolved liability after an incident. It checks the selected external anchor against one canonical journal image, replays that image once, and compares the state at the exact anchored revision with the state after every suffix event. Add the original `--learned-recipe RECIPE` for a numerical history. Each cut uses the same selected generation and predictor bindings.

The `fa.publication-situation-changes/1` JSON lines repeat both historical bases and both complete accounting summaries. Changed attempts appear once in ascending attempt-ID order, with before and after metadata and the original external request ID where known. A null endpoint means that attempt was absent at that cut. Unchanged attempts are omitted. Empty and same-revision comparisons still return one complete page. A changed execution count with the same unresolved stage remains visible in the summaries. Endpoint metadata describes the two cuts. Intermediate transitions require the journal tail or review replay.

The options `--changes-since` and `--history-anchor` are mutually exclusive. The same independent custody, bounded runtime, original numerical replay and finite output requirements apply. Anchor, replay and output-budget failures occur before the first report byte. The historical comparison acquires no owner or reviewer role and never reconciles or retries an effect.

When either cut contains a predictor, the comparison emits
`fa.publication-situation-changes/2`. Its `knowledge.value.forecasts.before` and
`after` fields use the same complete forecast projection as single-cut reports.
Each includes its own journal revision, prediction spending, pending work,
lifetime evidence and recorded Stop incident. A null endpoint means that
the corresponding complete cut had no configured predictor. Forecast changes
can occur with zero changed publication attempts. Histories with no predictor
at either endpoint keep the original comparison schema and bytes.

## Ask about the reviewers instead

The same read-only replay can also say whether the reviewers have begun to let more
through, attacks included: [Have the reviewers gone soft?](REVIEWER_DRIFT.md)
