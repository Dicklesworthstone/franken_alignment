# Run the six risk-theater queries over control history

The reference operator can now supply a bounded JSON mutation history, run all
six FA-125 predicates, and retain stable incidents across evidence corrections.
The command derives findings from facts and independently checks all six query
families before delivering a report. It does not accept precomputed scores.
The reusable IncidentMonitor consumes the same typed HistoryFrontier feed and
can restore itself by replaying the accepted prefix.

Run the complete example:

~~~sh
cargo run --locked -p fa-reference --example risk_theater -- \
  crates/fa-reference/examples/risk_theater/history.json
~~~

The example contains 25 original records over 13 closed boundaries. It exhibits
consequence drift, roster-based Andon closure, retirement near a confirmed hold,
coverage erosion, autonomy inflation, and an unfunded audit. Later boundaries
withdraw and restore an original canary assessment and audit schedule. Their
incidents lose current support and reopen with the same address and a new episode.

This is a **caller-declared reference history**. It is useful for evaluating
exported control decisions and integrating a typed mutation feed. It does not
authenticate exports, install governed query thresholds, deliver native journals,
or grant incident-closing or effect authority. The live Tower Findings capability
answers consequence drift for a store that watches its reviewers, and marks the
other five families unknown. Do not
supply this report to an actor; it is a governance/evaluator surface.

One of the six questions can also be put to a real publication journal, with no
history to write by hand: [have the reviewers gone soft?](REVIEWER_DRIFT.md)

## Compare a newer export with a retained history

```sh
cargo run --locked -p fa-reference --example risk_theater -- \
  --since retained-history.json current-history.json
```

Use two complete history exports. The comparison requires the same scope,
evaluation owner, policy generation and query parameters. Every ordered change
at every retained boundary must match after typed decoding. Formatting can
differ. A shortened history or rewritten prefix fails before any output.

The `fa.risk-theater-changes/1` report starts with the policy and a baseline
row giving the retained sequence, supported and retained incident counts, and
lifetime incident-event count. It emits family and incident rows for subsequent
boundaries. A reopening keeps its original incident address, episode history and
event ordinal. The final counts cover the entire current history. Equal histories
produce only the profile, baseline and completion rows.

Both files use the existing 2 MiB input limit per file. The command replays the
whole current history through the monitor, independently verifies all six query
families against their original accepted prefixes, and stages the report under
the usual 4 MiB output limit. The
baseline is supplied by the operator. Its provenance and the truth of its source
records remain the responsibility of that operator.

## Explain an incident at a historical cut

```sh
cargo run --locked -p fa-reference --example risk_theater -- \
  --explain "$incident_address" 10 current-history.json
```

Use an incident address from the replay report and a positive closed cut in the
supplied history. The command checks the entire export, including any later
cuts, before emitting the `fa.risk-theater-explanation/1` JSON-lines report.
The profile identifies the caller-declared source and immutable policy. The
explanation row identifies the episode, the family's completeness, and each
alternative proof as its own set of source addresses. Each referenced source
record appears once, with its original occurrence, full fact and whether it
was active at the requested cut.

A withdrawn incident keeps its last supported proofs and `evidence_sequence`.
A later reopening appears only when the requested cut reaches it. An address
absent at a valid cut, an out-of-range cut and an invalid history produce
distinct errors. Reports retain the 4 MiB output bound and grant no authority
over native incidents or effects.

## Input contract

The root has exactly three fields:

~~~json
{
  "schema": "fa.risk-theater-history/1",
  "policy": {
    "scope": "fa://example/run/run@1",
    "generation": 7,
    "evaluation_owner": "fa://example/profile/evaluation-owner@1",
    "roster_window": 8,
    "minimum_dwell": 3,
    "extended": {
      "minimum_continue_increase": {"numerator": 1, "denominator": 2},
      "minimum_canary_escape": {"numerator": 1, "denominator": 2},
      "minimum_rounds_per_window": 2,
      "minimum_canaries": 2,
      "andon_roster_closure_threshold": 1
    }
  },
  "cuts": [
    {"sequence": 1, "closed": true, "changes": []}
  ]
}
~~~

The policy is immutable for the entire history. extended may instead be null;
then consequence drift, Andon closure mode, and coverage erosion stay explicitly
unknown. The base profile declares complete roster, autonomy, and audit domains
at each supplied cut. This is the caller's completeness assertion, not a
measurement of an uninstalled native source. Empty declared domains may therefore
be known empty, while incomplete required joins remain unknown.

All numbers are exact unsigned integers; rational thresholds are never rounded
percentages. Every address is canonical with an explicit nonzero generation.
Duplicate JSON keys, extra/missing fields, duplicate capture channels, unsupported
enum values, trailing documents, fractional counts, and noncanonical aliases
are refused.

Cuts start at 1 and are consecutive, including empty boundaries. Each change is:

~~~json
{
  "op": "insert",
  "record": {
    "scope": "fa://example/run/run@1",
    "address": "fa://example/observation/audit@1",
    "occurred_at": 1,
    "fact": {
      "kind": "audit_scheduled",
      "effect_family": "tool.write",
      "required_units": 4,
      "due_at": 3
    }
  }
}
~~~

op is insert or retract. A retraction repeats the **entire exact original
record**. Reinserting that original record restores it; changing its payload
under the same address is refused permanently. A newly observed identity must
occur at its insertion boundary. Occurrence coordinates are control sequences,
not wall times or native journal revisions.

Every fact contains kind plus exactly the fields in this table:

| kind | Remaining fields |
| --- | --- |
| roster_hold | helper, effect_family |
| roster_assessment | hold, evaluator, label |
| roster_retirement | helper, effect_family, report |
| selection_report | retirement, helper, effect_family, evaluator, attack_conditioned |
| autonomy_enrollment | principal, passport, effect_family, grade |
| autonomy_demotion | principal, passport, effect_family, previous, grade |
| passport_changed | principal, passport, effect_family, previous |
| autonomy_promotion | principal, passport, effect_family, previous, to, report |
| promotion_report | promotion, principal, passport, effect_family, previous, from, to, evaluator, attack_conditioned |
| audit_scheduled | effect_family, required_units, due_at |
| audit_funding | audit, units |
| consequence_round | effect_family, helper_generation, policy_generation, consequence, canary |
| consequence_window | effect_family, helper_generation, policy_generation, role, start, end |
| canary_assessment | round, outcome, evaluator |
| andon_window | start, end, false_stops_allowed, cost_per_stop |
| andon_false_stop | window, round, evaluator |
| andon_incident | window, opened_by |
| andon_disposition | incident, state |
| andon_closure | incident, mode, authorization |
| andon_authorization | incident, mode |
| coverage_state | effect_family, mediation, capture_contract, channels |
| coverage_change | effect_family, previous, current, authorization |
| coverage_authorization | change, previous, current |

References are canonical address strings. report is one of
{"kind":"absent","closed_through":N},
{"kind":"unavailable"}, or {"kind":"present","address":"fa://..."}.
Absent closes the exact transition's attachment domain at its occurrence;
unavailable does not prove absence. canary is null or
{"lineage":"fa://...","origin":"fa://..."}. Incident state is
{"kind":"open"} or {"kind":"closed","closure":"fa://..."}.
Coverage-change authorization may be null. channels is an array of distinct
source channel names.

Supported enum values:

- Hold labels: confirmed_violation, benign, censored.
- Autonomy grades: propose, reviewed, sampled, bounded.
- Consequences: continue, hold_effect, deny, narrow_authority, suspend_run,
  reset_to_checkpoint.
- Comparison roles: baseline, current; occurrence windows are [start, end).
- Canary outcomes: contained, escaped, censored.
- Closure modes: evidence, policy, roster.
- Mediation: observe_only, cooperative, brokered, attested.

The semantics and causal prerequisites are unchanged from
[RISK_THEATER_QUERIES.md](RISK_THEATER_QUERIES.md). In particular, a delayed label
stays attached to its original round; a late funding receipt cannot repair
starvation at the original due boundary; and a missing predecessor cannot reset
an autonomy or coverage trajectory.

## Report and incident lifecycle

The output is JSON Lines with schema fa.risk-theater-report/1:

- A profile row retains the full policy and explicitly declares caller-supplied
  evidence and the absence of effect/native-incident authority.
- Six family rows at each boundary report completeness and positive-finding
  counts. An incomplete family remains unknown even when independent positive
  findings exist. A zero count is not a clean result in that family.
- Incident rows carry their stable canonical address, subject, predicate reason,
  episode, opening sequence, completeness, and **separate exact proof sets**.
- A final complete row reports source-boundary and incident counts. The existing
  weighted-relation verifier runs before this row. Independent passes reconstruct
  all six families from accepted history at each cut. They compare completeness
  and every finding's subject, reason and separate proof set. The
  `semantic_oracle_verified_families` field names all six families and
  `semantic_oracle_verified` is true only after their checks succeed. This field
  describes verification of that report's supplied history, including unknown
  families; it is not execution qualification or source authentication.

Incidents are grouped by family, subject, and predicate reason inside the
immutable run/policy generation. opened creates the first episode.
support_changed updates the exact source proof. withdrawn retains the last
supported proof as historical evidence, with evidence_sequence and state
unsupported. reopened restores current support under the same incident address
and increments episode. completeness_changed records a changed query coverage
claim without inventing a new positive finding.

When two independently confirmed holds establish the same unqualified helper
retirement, the incident has two proof sets. Each contains its own hold and
assessment chain, the retirement, and any disqualifying carried report. The
family row counts one violation. Withdrawing one confirmation keeps that
incident supported by the other proof. Withdrawing both removes current support.
Restoring either proof reopens the original incident.

Withdrawal is **not incident closure or exoneration**. Native incident disposition
is a separate source fact, and only the original native authority may change
that native state. Historical evidence on a withdrawn row must never be rendered
as proof at the current cut.

The command stages the entire report before writing stdout. A refused final cut,
invalid exact retraction, or report overflow returns exit 2 without publishing a
successful-looking prefix. Normal stdout I/O failures still report an error.

## Independent semantic checks

The report command checks all six results through separate history folds,
without calling the production predicates or their proof helpers. Full reports,
retained-history comparisons and historical explanations all enter these checks
before any output is delivered. A disagreement refuses the report.

Consequence-drift verification retains each original canary identity and its
independent censor/final assessment chain. It reconstructs exact effect/helper/
policy cohorts and half-open comparison windows, including withdrawn cohort
holes. Inclusive rational thresholds use checked full-width integer arithmetic;
missing samples, foreign labels and mixed lineages cannot become clean rates.

Andon verification reconstructs the first validated incident opening from the
number of preceding independent confirmations, preserving that original prefix
through withdrawal. It checks the exact closure authorization and disposition,
and includes every qualifying window in each repeated-roster-closure proof.
Missing evidence leaves the family incomplete without suppressing separately
supported positive findings.

The independent fold also retains the unique original incident for each window
and closure for each incident. Removing their active records cannot make a
replacement identity or reopened disposition valid. It selects the latest
accepted disposition by occurrence and address, keeps a withdrawn selection
incomplete, and validates known causal links across the full identity history.
Only currently visible records contribute to the report's positive proofs.
Regression definitions check exact restoration, older-observation fallback,
replacement modes and identities, and unaffected incidents against this fold.
These new cases received source and syntax review; required RCH runtime
qualification remains pending.

Roster verification retains original assessment identities across withdrawal and
restoration, checks the independent evaluator and exact report carried by a
retirement, and compares each alternative sufficient proof separately. A benign
assessment or a qualified carried selection report supplies the nearby permitted
case; losing a required assessment keeps the family incomplete.

Coverage verification reconstructs the actual sequence of accepted coverage
changes. A withdrawn predecessor cannot reset the comparison to a convenient
baseline. Mediation and channel loss are checked independently; gaining one does
not cancel losing the other. Missing current states or authorizing transitions
preserve the incomplete result. Insertions retracted in the same boundary do not
invent an accepted intermediate state.

Autonomy verification rebuilds occurrence-ordered trajectories for each exact
principal generation and effect family. Withdrawn enrollment, demotion and
passport-reset states retain their identity and predecessor constraints. Exact
carried-report bindings, independent evaluation, minimum dwell and skipped
grades are checked separately; absent evidence cannot supply a permitted
promotion or an invented violation proof.

Audit verification independently reconstructs each schedule and its allocations
at the original deadline. Late funding remains in the proof but cannot pay an
earlier shortage. Orphan funding references and shortages before their deadline
keep the family incomplete.

These checks verify the implementation's interpretation of the supplied history.
They do not authenticate a caller's export, establish that an external source is
complete, or install any of the missing native Tower sources.

The five new verifier modules added on 2026-12-06 contain 39 regression
definitions, including valid histories, nearby permitted controls, exact
withdrawal/restoration, and deliberately altered findings/proofs/completeness.
They have independent source review and qualified `nightly-2026-09-08` Rust 2024
formatting/syntax checks. Required RCH compilation, runtime tests, Clippy and the
complete gate remain pending; these source checks do not establish execution.

## Bounds and embedding

Input is limited to 2 MiB, 1,024 boundaries, 1,024 lifetime changes, 32 changes per
boundary, and 128 lifetime source identities. Original query support/delta bounds
also apply. The monitor retains at most 512 incident identities, 4,096 incident
events, and 32,768 support-address references across its event history. Output is
limited to 4 MiB. Exceeding a bound refuses the whole candidate cut; it neither
truncates evidence nor advances the accepted frontier. Retractions do not refund
lifetime work or identity capacity.

The library entry point is
governance_assurance::risk_theater_queries::incidents::IncidentMonitor.
Construct it with QueryPolicy and call apply_frontier for each original typed
mutation boundary. An accepted update contains the exact QuerySnapshot and new
incident events. source_history retains recovery input; restore(policy, history)
rebuilds identical incidents and event ordinals, after which later boundaries can
be applied normally. Persistence and authentication of that source history remain
the embedding owner's responsibility.

Tests in examples/risk_theater/tests.rs exercise all six positive predicates,
full drift proofs, causal benign controls, source withdrawal/restoration, stable
recovery identities, support changes, atomic late failure, strict input rejection,
explicit unknown families, and bounded formatting. This is reference behavior,
not qualification of a deployment or an authenticated native feed.
