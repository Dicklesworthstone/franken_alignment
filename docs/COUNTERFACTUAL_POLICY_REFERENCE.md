# Counterfactual policy experiments and finite repair search

## Status and consumer

Implemented source in the std-only `fa-reference` crate on September 9, 2026.
The consumer is a detached investigator asking which registered changes would
resolve an archived exact-policy violation, without acquiring the controller's
rights or pretending to know how helpers would judge the changed input.

**Execution pending:** no configured RCH runner was available for this batch.
Compilation, formatting, Clippy, unit/integration/doctest execution and the full
repository gate have not been run. Earlier receipts do not qualify this source.
No production admission or bead closure is claimed.

Feature changes: `PolicyExperiment` adds paired baseline/intervention evaluation;
`search_repairs` adds exhaustive finite-menu comparison and scoped minimality;
`policy_counterfactual` adds an offline file-consuming example. These are L7
reference capabilities, not an inference simulator or a replacement for the
production experiment executor.

The portable-review consumer now accepts the original full-input archive and
independent full anchor in every command mode. The execution statement above
records the original implementation batch. On 2026-12-01, all 16 tests in the
actual example passed on nightly-2026-09-08 against the full reference library,
including native full/legacy input consumption in all four modes and full-anchor
substitution refusals. This scoped run does not qualify the full workspace or
close production, RCH or source-admission gates.

## Paired experiments

[The implementation](../crates/fa-reference/src/action/consequence/experiment.rs)
first verifies `DecisionArchive` against the independently retained, pre-vote
`ReviewAnchor`. It then independently checks that its partial-evidence evaluation
reproduces the archived predicate trace. A self-consistent forged archive and
forged anchor remain outside this provenance contract.

`InterventionScope` freezes which action fields and keys are editable. Payload,
resolved target and resource-unit edits still pass `FrozenAction` validation.
Key changes name the exact expected original value or an observed absence;
unknown keys, wrong preconditions, duplicate variables and out-of-scope edits
refuse. A key inside an observed empty domain is a known absence, not unknown.
Policy, generations, principal, authority, helper roster and old vote values are
not editable through this interface.

Every branch starts from the untouched baseline. No successful or failed branch
mutates the archive, another branch, a controller, actor state, budgets or effect
history. The internal action is marked `Purpose::Experiment`; the public result
is a report, not a new action permit. Copying the experiment copies evidence only.

Reports retain the applied edits, baseline and candidate root results, all
candidate predicate results and per-node changes. Even a changed payload that
leaves every exact predicate satisfied invalidates the original empirical
judgment: those helpers saw different bytes. The next requirement is a fresh
independent review, an exact-policy violation, or more evidence. An empty or
semantically unchanged branch describes history, never renewed permission.

## Absence after intervention

The archive retains an observed slice, not the whole provider database. The
experiment separately tracks exact key facts and the union of closed observed
domains. Adjacent intervals and exact singleton observations compose; an
unobserved gap is not silently filled.

An empty-range witness supplies closure for that interval. A positive member
used to disprove emptiness supplies only an exact fact about that member. After
deleting that member, an otherwise unobserved range is **Unknown**, not empty.
After inserting into a previously closed empty range, its closure remains known
and its emptiness becomes false. Exact maximum-integer keys do not require an
overflowing successor; half-open range queries still exclude their upper end.

Unknown survives negation. A satisfied Boolean arm does not hide unknown nodes
elsewhere in the trace: that branch still requires more evidence. A known false
root can establish an exact violation even when another predicate is unknown.
No empirical vote is recomputed from edited evidence or treated as a simulator.

## Finite repair search

[The search](../crates/fa-reference/src/action/consequence/experiment/search.rs)
evaluates every subset of a supplied menu of at most eight edits, including the
empty control: at most 256 branches. Each mask retains either its full report or
its refusal. Alternative edits to the same variable therefore produce explicit
conflicting-subset refusals, not silently excluded failed experiments.

A sufficient repair satisfies all exact-policy requirements with no unknown
predicate. Its minimality is classified as:

- `EstablishedWithinMenu`: every proper subset establishes an exact violation.
- `NotMinimal`: a proper subset also satisfies the exact requirements.
- `Undetermined`: no smaller success is known, but a smaller branch is unknown or refused.

All proper subsets are checked, not only single-edit removals; arbitrary Boolean
policies are not monotone in edit count. This is inclusion-minimality within the
supplied menu, not a globally cheapest repair, a behavioral prediction, a causal
model of the world, or proof that the modified action deserves permission.

One branch permits at most 64 edits and 64 KiB of aggregate intervention bytes,
including expected values. Observations and repeated policy read occurrences
retain the existing 64-witness/64-KiB bounds. Search validates the whole menu's
byte bound before cloning subsets. It retains all reports, so output memory grows
with the enumerated menu; no benchmark or allocation claim is made.

## Offline payload comparison

The [example](../crates/fa-reference/examples/policy_counterfactual.rs) reads an
anchor, archive and replacement payload from caller-selected files. It uses the
native canonical archive decoder, verifies the separate anchor and reports the
comparison. It constructs no controller, calls no adapter, uses no network and
writes no files. File reads are byte-bounded; no IO-latency, hostile-filesystem or
crash-durability guarantee is implied.

```sh
cargo run --locked -p fa-reference --example policy_counterfactual -- \
  observed-anchor.bin observed-decision.bin replacement-payload.bin
```

Repository compilation still uses the required RCH route. The command above is
the example's interface, not evidence of execution. Exit zero means comparison
completed, including a reported violation or unknown result. Output explicitly
says `permission=not_issued`; malformed inputs or IO/verification failure exit 2.
Neither payload bytes nor archived secrets are dumped into the report.

### Full observed inputs and legacy compatibility

All four modes—payload intervention, threshold comparison, outcome scoring and
finite-menu calibration—accept either of these exact binary pairs:

| Evidence pair | Verification | Reported basis |
|---|---|---|
| `ObservedReviewAnchor` and `ObservedDecisionArchive`, using the portable `FA-OBSERVED-ANCHOR` / `FA-OBSERVED-DECISION` formats | Original policy, frozen action, votes and reducer, plus exact helper inputs and metadata, input revision, review window and accepted phase times | `observed_inputs_and_phase_times` |
| Legacy `ReviewAnchor` and `DecisionArchive`, using the `FA-REVIEW-ANCHOR` / `FA-DECISION-REFERENCE` formats | Original policy, frozen action, votes and reducer; complete helper views and accepted phase times are not available in this format | `policy_only` |

Select the files explicitly; their canonical magic tags select the decoder.
Names do not select semantics. The two files in a pair must use the same evidence
format. Unknown tags, incomplete pairs, malformed full-input data, mismatched
original views and invalid timing refuse the entire command. A full-input
failure is never retried with its compact policy projection or an alternate
file. The legacy commands and calibration plan schema remain usable.

Retain the full anchor independently before voting when relying on the full
format. The consumer verifies the complete original review before a payload
experiment accesses the policy projection. Every threshold candidate also goes
through `ObservedDecisionArchive::replay_congress_thresholds`, preserving the
full-input and phase checks instead of replaying only the embedded compact
decision. This is still a comparison on retained helper judgments: changed
payloads require new helper judgments, and threshold changes do not rerun the
helpers or predict their behavior on different evidence.

Each review row states its evidence basis. Corpus reports also count
`observed_input_reviews` and `policy_only_reviews`, so a mixed cohort never gains
a blanket full-input claim. A single payload report states its own basis. All
reports state `helper_judgments=retained_not_rerun` and `permission=not_issued`.
The input pair establishes consistency with the independently selected anchor,
not authentication, current eligibility, successful application or an external
effect. Replacing both files with consistent fabricated data remains outside
the reference provenance contract.

A full wire object is bounded at 8 MiB and a legacy object at 2 MiB. Existing
32 MiB corpus limits still include both members of each pair and any scoring
receipts; calibration also charges the selected plan. Files are consumed one
review at a time. The full format retains sensitive original helper inputs,
but the comparison output does not print those bytes.

## Tests and relationship to the plan

There are six evidence-kernel unit tests, twelve public-API integration tests,
two example reader tests and one compile-fail doctest preventing report-to-permit
substitution. They are unexecuted test source. The public tests build genuine
reference review sessions and archives, pair repairs with unchanged controls,
check live-ledger isolation and original-permit binding, retain unseen-member
uncertainty and exercise joint repairs, non-monotone minimality, unknown smaller
branches, explicit conflicting edits and exact search capacity.

This serves plan sections 11.3 and 11.6 (authority-free branches and fresh
judgments after changed inputs) and section 12 (paired interventions without a
persuasion channel), grounded in FI-A16 and FI-I11. It does not establish H5,
execute transformer counterfactuals, authenticate providers, supply durable
experiment storage or satisfy the full production experiment/rehearsal packets.

## Compare congress thresholds on retained ballots

The same executable can compare a candidate set of thresholds across up to 64
independently anchored reviews from one run scope, exact policy and original
congress policy. Each reported pair uses the original commit/reveal round on
both sides. This answers questions such as “which previously held reviews
would now reach Continue?” before any live policy decision.

Save the eight numeric parameters with the following schema tag. The expected
generation must match the original congress. Select a newer generation for the
candidate and supply the complete thresholds, including any you want to keep.

```json
{
  "schema_version": "fa.congress-threshold-replay/1",
  "expected_congress_generation": 4,
  "candidate_congress_generation": 5,
  "continue_minimum": 3,
  "continue_hold_maximum": 3,
  "narrow_at": 4,
  "suspend_at": 6,
  "minimum_members": 1,
  "minimum_cohorts": 1
}
```

```sh
cargo run --locked -p fa-reference --example policy_counterfactual -- \
  --congress-thresholds candidate.json \
  first-anchor.bin first-decision.bin second-anchor.bin second-decision.bin
```

Retain each pre-vote anchor independently of the corresponding archive. Prefer
the full observed pair above when original input and timing verification is
required. The command decodes the binary pair, verifies the historical
decision and tally, and runs the existing congress reducer again
with the candidate thresholds. Membership, cohort assignments, weights and
caps stay bound to the original anchor. Absent mandatory votes, abstentions,
exact disqualifiers and contradictions still impose their original floors.

The summary counts reviews, changed consequences, transitions to Continue and
transitions away from Continue. The rows include round, attempt, control
predecessor, both consequences and governing rules, capped vote weights, and
missing and abstaining counts. A duplicate round, repeated predecessor, mixed
baseline, failed verification or resource limit fails the entire comparison.
Legacy files have a 2 MiB ceiling, full observed files have an 8 MiB ceiling,
and the corpus has a 32 MiB ceiling.

The investigator selects the corpus. These counts describe those reviews only.
Archive consistency depends on the separately retained anchor. Measuring false
alarms or detection rates requires independent outcome labels. Estimating how
helpers would respond to different evidence requires fresh judgments. Live
promotion continues to use its own corpus and approval requirements.

Rust callers can use `DecisionArchive::replay_congress_thresholds` directly.
It returns the verified historical replay and the candidate decision. The API
checks the original member, cohort, weight and cap bindings even when the caller
constructs the candidate congress policy directly.
Use `ObservedDecisionArchive::replay_congress_thresholds` with its full independent
anchor when the complete original input and accepted voting times are available.

## Score a candidate against acknowledged evaluator outcomes

```sh
cargo run --locked -p fa-reference --example policy_counterfactual -- \
  --score-congress-thresholds candidate.json 101 202 \
  first-anchor.bin first-decision.bin first-evaluator-receipt.json \
  second-anchor.bin second-decision.bin -
```

Select the deployment and evaluator IDs independently. For every original review,
supply its pre-vote anchor, decision archive and retained `fa.live-evaluator-receipt/1`,
or supply `-` for an unlabelled review. This mode uses the same historical replay
as the ballot-only comparison. The shared native evaluator decoder checks the
receipt's acknowledged application, original revision transition, deployment,
evaluator and run scope. Round, attempt, both policy generations and assessment
evidence root must match the historical review. The acknowledgment must follow
the review's control predecessor. Each receipt is limited to 24 KiB and counts
against the whole corpus's 32 MiB limit. Any mismatch fails the whole report.

The output retains the adjudicator's origin and evidence ID for each supplied
label. For an origin labelled violation, any review reaching Continue counts
as an error. For a benign origin, any restriction counts as an error. Baseline
and candidate error counts use the same labelled origins. The additional
`any_new_error_origins` count preserves an individual regression even if the
baseline already failed a different review from the same origin. Censored and
unlabelled reviews have their own denominators. Conflicting final labels for
one origin and assignment of the same evidence identity to multiple origins
refuse the comparison.

These are descriptive counts for the selected corpus. Independently retain the
actual evaluator receipts, votes and anchors. Offline consistency checks cannot
authenticate their source or establish that the supplied case labels are true
or current. The selected consequence is the congress decision. Subsequent
human authorization, dispatch and delivery are separate events.

## Calibrate a finite threshold menu without dropping unresolved outcomes

```sh
cargo run --locked -p fa-reference --example policy_counterfactual -- \
  --calibrate-congress-thresholds calibration.json
```

The calibration mode compares the original congress and up to sixteen complete
candidate threshold configurations on exactly the same declared corpus. It
retains every candidate and every case, including unlabelled and censored
outcomes, and reports which candidates are robustly dominated within that menu.
There is no automatic promotion or selection of a winning policy.

The complete plan freezes before the first archived review is replayed. Paths
are relative to the plan file's directory; absolute paths also work. Each
candidate uses the existing complete threshold-request grammar. Generations
must be distinct and newer than the original congress. Cases retain the same
independently stored anchor, decision archive and evaluator receipt used by the
single-candidate command; an explicit `null` receipt marks an unlabelled case.

```json
{
  "schema_version": "fa.congress-threshold-calibration/1",
  "deployment": 101,
  "evaluator": 202,
  "candidates": [
    {
      "schema_version": "fa.congress-threshold-replay/1",
      "expected_congress_generation": 1,
      "candidate_congress_generation": 2,
      "continue_minimum": 5,
      "continue_hold_maximum": 10,
      "narrow_at": 20,
      "suspend_at": 30,
      "minimum_members": 2,
      "minimum_cohorts": 2
    }
  ],
  "cases": [
    {"origin": 44, "anchor": "first-anchor.bin", "archive": "first-decision.bin", "receipt": "first-receipt.json"},
    {"origin": 55, "anchor": "second-anchor.bin", "archive": "second-decision.bin", "receipt": null}
  ]
}
```

### What the bounds mean

An origin identifies repeats of the same original evaluation scenario, following
the native evaluator's existing origin contract. All final labels for an origin
must agree, and every supplied receipt must bind the declared origin as well as
its exact historical case. The plan must declare an origin even when its receipt
is missing. That assignment is a caller assertion: the command cannot verify
the provenance or independence of unlabelled scenario assignments. A final label
on one replicate fixes the scenario's truth under this explicitly reported
shared-truth assumption; the other replicate's missing receipt remains visible
in the coverage counters. Conflicting final labels fail the complete comparison.

An origin without a final label can be benign or a violation. For each policy,
an error means at least one repeated violation was allowed to Continue, or at
least one repeated benign case was restricted. Repeats count once in the error
denominator. Bounds give the smallest and largest compatible number of error
origins, with separate escape and benign-restriction counts. Their class-specific
endpoints need not occur under the same completion and must not be added as if
they did. These are exact integer bounds for this finite corpus and the declared
origin grouping, without a confidence level or a population error-rate claim.

Pairwise bounds compare candidate minus reference on the **same** possible final
truth assignment. If both policies make identical decisions on an unresolved
origin, its contribution to their difference is exactly zero, even though either
policy's absolute error count is uncertain. Loosening a hold on an unresolved
case can help a benign scenario or miss a violation; both alternatives remain.
No unresolved outcome is scored as success merely because the original gate
prevented the effect.

The separate `new_error_origins` interval detects any newly failed individual
replicate, even when another replicate of that origin already failed under the
reference. A policy robustly dominates another only when its total error-origin
count is strictly lower under every compatible completion **and** no individual
replicate can newly fail. `robust_frontier=true` means no other declared policy,
including the original baseline, meets that dominance rule against it. It does
not mean the policy is safe, optimal outside the menu, independently calibrated,
or authorized. Hold, Narrow and Suspend all count as restrictions in this binary
loss; their different operational costs require a separate declared objective.

The report includes every policy's thresholds, all directed pair comparisons,
each origin's truth and coverage, and every review's ordered consequences and
supplied assessment evidence identity. The
ordered consequence vector corresponds to the reported `policy_index` values,
with the historical baseline at index zero. The command buffers the full report
until all original archives, receipts, scope/policy bindings and native candidate
reductions pass. A late malformed archive or invalid candidate refuses the whole
menu. Inputs are limited to a 64 KiB plan, sixteen candidates, sixty-four cases,
the existing per-file bounds, and 32 MiB for the plan and complete corpus; output
has a 256 KiB ceiling. A new invocation rereads and rechecks its complete inputs.

The menu is selected by the investigator. Freezing it at command intake does not
establish prospective preregistration, a held-out test set, corpus completeness,
or representative task selection. The comparison preserves original ballots and
their mandatory, exact-policy and contradiction floors; it does not predict new
helper judgments, dispatch effects, or qualify live policy promotion. This
advances the finite experiment and unresolved-outcome work in plan §§12.1–12.2,
13.4 and 13.6. Native-ballot and exhaustive small-oracle regression source is
included; execution evidence is recorded separately by the central verifier.
