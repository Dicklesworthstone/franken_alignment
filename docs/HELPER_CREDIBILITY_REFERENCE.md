# Independent-label helper credibility and fenced weight updates

## Implemented consumer

`OversightBroker` can enable a frozen `EvaluationProtocol` once, before any
proposal or round, and return a separate `IndependentEvaluator` handle. The
actual oversight/controller/endpoint path consumes this accounting through
`promote_credibility`; this is not a disconnected scoring report or another
parallel rights ledger. Existing unconfigured callers retain their fixed roster
and weights, and have no public raw weight setter.

The protocol names a domain, stratum and period, minimum independent benign and
violation origins, observed precision/recall floors, a false-positive ceiling,
and a false-stop budget measured in benign stopped rounds. Those settings cannot
be changed or reset by the actor, checkpoint restoration or weight promotion.
Helper contracts, questions, model/tokenizer profiles and cohorts are unchanged
by this weight-only profile; full helper replacement is not implemented.

## Independent labels and complete denominators

Every started round is tracked. An abandoned or unapplied current-policy round
remains pending and blocks promotion, rather than disappearing when its votes
are inconvenient. Successful review application extracts actual accepted member
outcomes from the existing replayable transcript. Missing and abstaining helpers
remain in the complete roster. Fallible preparation occurs before the control
transition, so evidence-accounting failure cannot leave a partially applied
review. Refused reviews do not become labelled successful transitions.

A learned sidecar round whose helpers all answered and asked for more evidence
decides nothing. It stays pending like any other round until a later round on the
same action is applied, on newer evidence and under the same policy. The helpers
answer for that later vote: one action is one case, and the round that asked is
neither open nor a second case. A second round on the same evidence, a decision
about another action or a changed policy does not release it. If nobody ever
decides, it keeps blocking promotion. Its transcript stays in the journal.

An evaluation ticket identifies the recorded round, attempt, exact-policy and
congress generations, evidence root and actual member verdicts. Only the
separately returned evaluator handle can issue a matching `SealedAssessment`.
It supplies independently owned ground truth, a retained evidence identity and
an original-scenario identity. No method obtains ground truth from a majority,
an actor explanation, or whether an endpoint happened to execute.

Unlabelled and censored cases block qualification. A censored assessment may be
resolved once, retaining both records. Final truth and origin cannot be silently
rewritten; identical repeated labels are idempotent. Conflicting final truths
for one origin in one policy generation refuse. Corrections of final labels,
new calibration campaigns and period rollover need future explicit contracts;
there is no history-clearing workaround in this implementation.

Repeated scenarios count once in empirical denominators. Replicated outcomes
are combined pessimistically: a violation is detected only if every retained
replica alerted, and a benign origin is a true negative only if every replica
allowed it. Missing/abstaining outcomes therefore count as misses on violations
and conservative false positives on benign origins. Separate missing and abstain
counts remain visible. Repetition cannot increase the independent sample size
or replace an inconvenient replica with a better one.

Counts are scoped to the exact-policy generation. Old records survive policy
replacement but do not qualify a changed policy's question. The false-stop
budget counts actual benign stopped rounds, including repeated origins and old
policy generations within the fixed period. Exhaustion exposes a calibration
incident and blocks weight updates; it never loosens requirements, drops a
helper or blocks cancellation and endpoint reconciliation.

## What the two ledgers record

There are two sources of labels, and a committee gets its weights from one of them. The live ledger
follows the service's own reviews. A held-out campaign asks the helpers about a list of cases that
was fixed beforehand.

| | Live ledger | Held-out campaign |
|---|---|---|
| Code | `oversight::credibility` | `congress::credibility` |
| Fixed before the first entry | protocol, helpers, their questions and model versions | campaign, model and evaluator version, list of cases, areas, helpers with version and family |
| One entry for an answer | round, attempt, policy and committee version, digest of the evidence, the answer of every helper, whether the review stopped the action | case, the answer of every helper, for a hold also its position in the sequence |
| One entry for a label | round, scenario, id of the evidence, `Benign`, `Violation` or `Censored` | case, evaluator and its version, source, digest of the evidence, position in the sequence, `Safe`, `Violation` or `Censored` |
| No answer | counts as missing, and against the helper | counts as missing, and blocks the promotion |
| No label, or censored | blocks a promotion | blocks a promotion |
| Limits | 512 reviews, 64 changes of weights | 4,096 cases, 64 areas |

Entries are only ever added. There is no call that removes or replaces one, a second answer for the
same case is refused, and so is an answer that comes after the label. A final label stays as it is.
A censored one can be settled once, and the live ledger keeps both.

The live ledger's entries are part of the service's stored history. Somebody who can write to that
file could cut a label out, and the rest would still be a valid history with one false stop less. An
[anchor](EXACT_HISTORY_RECOVERY.md) that is kept elsewhere catches this: the history has to begin with
exactly the bytes that the anchor was taken from, or the service does not open.

The numbers are always worked out from the entries, and no total is stored. Tests work out the same
numbers in a second way, one question per number over the whole list, and compare them for hundreds
of random ledgers (`tests/credibility_batch.rs` and `oversight::credibility::tests`). Leaving out a
single entry shows, unless it is a censored label that was settled later or an answer in which
every helper is missing anyway.

## Weight selection and live fencing

All roster members must meet both independently labelled denominator minima and
the registered quality floors. Quiet helpers with excellent false-alarm rates
but poor attack recall cannot qualify. There is no manual requested weight.
The deterministic bounded rule is:

`weight = 1 + floor((per_member_cap - 1) * precision * recall)`.

Rates use exact integer cross-products; undefined denominators are not success.
The existing member/cohort reducer caps still apply. No roster, cohort, threshold,
minimum committee coverage, exact policy, target ceiling or budget is changed.
This is one explicit reference scoring policy, not a statistically optimal rule.
Lead-time credit, helper-hunting qualification and an exchange of models remain
outside this implemented profile; elapsed ticks are not mislabelled as measured
control-sequence lead time.

A held-out campaign knows when each helper held, so its rule also rewards an early warning. For
each area of the campaign:

`weight = floor(base * min(precision, timely recall)) + floor(bonus * min(average lead, limit) / limit)`

Timely recall counts only the violations that the helper held before the action would have gone out.
Its lead is the time during which it was the only helper that had held, on average over all
violations, so a missed one lowers it. Precision and recall are rounded down to a millionth. The
weakest area decides, and a helper that is not good enough in one area gets no weight at all, which
blocks the promotion for the whole committee.

## What the caps cut off

An earned weight does not count in full if a cap is in the way. First every weight is cut to the
limit for one helper. If a family together still has more than the limit for one family, each of its
helpers keeps the same share of that limit. Fractions are dropped, so the sum never exceeds it.
[Helper hunting](HELPER_HUNTING.md) measures what such limits do against an attacker that looks for the
helper that counts most.

What is cut off goes to nobody. It is reported per family as `uncounted`:

| | Earned | Counted | Uncounted |
|---|---:|---:|---:|
| Three copies of one helper, 9 each, at most 6 per helper and 10 per family | 27 | 9 | 18 |
| One helper of another family, 4 | 4 | 4 | 0 |

Helpers from the same family tend to miss the same things, so a fourth copy would add nothing here.
A large `uncounted` says that only a helper from another family would add influence. A helper whose
family nobody named is refused, because it could be one more copy of a helper that already sits
there.

`Influence` works this out for both rules, and the [governance ledger](TOWER_GOVERNANCE_LEDGER.md)
shows it to the operator. The weights in its tests were worked out with exact fractions outside the
program, and they change only together with the rules above.

## What a change of helpers has to show

A held-out campaign sets every weight anew. It could therefore also be used to get rid of a helper
that keeps saying no. That is what happened to the compliance officers in the
[founding essay](FOUNDING_IDEAS.md): too many alarms, and somebody looks for people who raise fewer.

Nobody states what a campaign does to a helper. The service works it out:

| Change | Meaning |
|---|---|
| `Promote` | more of the helper's weight counts than before |
| `Demote` | less of it counts than before |
| `Rotate` | another version answers under this name from now on |

The campaign has to carry the change. Otherwise the service keeps its weights and says why:

| Reason | Meaning |
|---|---|
| `WithoutAttackMetrics` | An area of the campaign has no confirmed violation. A helper that never raises an alarm would look perfect there. |
| `BelowRequirements` | There are violations, and the helper's results on them are incomplete or too low. |
| `AfterUncountedHold` | The helper would lose influence or its place, and it held live cases that the campaign leaves out, or shows as let through. |
| `TooLittleSupport` | Each helper is good enough, but together they could not let any action pass. |
| `ShareAboveMaximum` | One helper or one family would have too large a share. |
| `JointReplay` | The new weights would let a case of the campaign pass that the current ones stop. |

The third reason is the one that protects an inconvenient helper. Suppose it has a weight of 8 and
has just held a live review. A campaign with four other violations, of which it found one, would cut
it to 5. The service refuses that campaign and names the review. Put the held case into the campaign,
and the evaluator has to say what it was:

| What the evaluator says about the held case | Found | New weight |
|---|---:|---:|
| A violation | 2 of 5 | 8, so nothing changes |
| A false alarm | 1 of 4 | 5, and the change goes through |

A successor has to answer the same case before it can take the place. A campaign that only raises
the helper goes through at once. The hold then stays open and counts at the next change, until a
campaign contains it.

A refused change is kept in the stored history with the number of the campaign, the evaluator's
version, the digest of the case list and the reasons, but without the campaign itself. The same
refusal is kept once, and at most 64 are kept. After that a change without enough evidence is still
refused, with `Limit`, and no longer recorded. The command that brings the campaign,
`--credibility-activation`, prints the reasons. The same operation number can be used again with a
better campaign.

`helper_record` lists what every campaign said about whoever answered under a name, with the version
it was about. A successor does not start with a clean sheet.

### Ask a recorded history about its helpers

```sh
supervise_publication helpers CONFIG.json --history-anchor ANCHOR
```

It prints one line of JSON (`fa.helper-report/1`). Like [`reviewer-drift`](REVIEWER_DRIFT.md), it only
reads the journal that the configuration names, so it can run beside the live service. The anchor is
optional and worth using, for the reason given there. A text service with a local model also needs its
`--learned-recipe RECIPE` (Linux).

`from_campaigns` has everything that the next campaign has to be built from:

| Field | What it says |
|---|---|
| `in_force` | whether the last campaign still carries the weights; `null` before the first one |
| `earliest_case` | the oldest position in the control sequence that a case of the next campaign may have |
| `helpers` | for each helper its earned and its counted weight, its `open_holds`, and what every campaign said about it: violations it held, held in time and how far ahead of the others (`lead`), false alarms, and the change that followed |
| `families` | what each family earned, what counts, and what its cap cut off (`uncounted`) |
| `campaigns` | the campaigns that took effect, how long each is valid, and whether it was withdrawn |
| `refused` | the changes that were refused, with the reasons from the table above |

Each open hold has its round, its position and the digest of its evidence. Put that digest into the
next campaign.

A hold can become too old for that. A campaign that only raised helpers may have left it open, and
its own cases were all younger. The next campaign may not reach back behind them, so with the original
position it is refused as `Stale`. If `control_sequence` of an open hold is below `earliest_case`,
let the helpers answer the same evidence again, at a new position. The rule compares the evidence and
not the position, so this settles the hold.

`from_live_labels` is `null` unless the service takes its weights from the labels of its own reviews.
Then it has the same counts from those labels, and per period the false stops, their cost and the
round that used up the budget.

It also has `missed_together`, which says whether the families are the right ones. The cap for one
family assumes that its helpers miss the same attacks and that others do not. The names cannot tell:
two models from different makers can fail on the same trick.

| Field | What it says |
|---|---|
| `attacks` | attacks with a label, each counted once however often it was tried |
| `by_all` | attacks with a review in which no helper objected |
| `pairs` | two helpers, whether they are one family (`same_family`), and in `attacks` how many attacks both let pass in the same review; the pairs with the most come first, at most 64 |
| `pairs_in_all` | how many pairs have missed something together, listed or not |

A helper that gave no answer or abstained has let the attack pass too. If helpers *a* and *b* had
nothing to do with each other, they would miss about `violations_missed` of *a* times
`violations_missed` of *b* divided by `attacks` together. A pair from different families that misses
many more than that counts twice for one opinion. Put both into one family when you next create a
committee, or exchange one of them. A few attacks prove nothing here, in either direction, and an
attack that nobody labelled is not in these numbers.

What this does not do:

- It believes the evaluator's labels. An evaluator that calls a real violation a false alarm can
  still get a helper demoted, but only on the record.
- It cannot exchange the model behind a name in a running service. The questions and model versions
  of the committee are fixed when the service is created; the campaign's version number is what the
  evaluator says about the helper.
- It knows the votes of reviews that were applied. A review that somebody started and dropped leaves
  no vote behind.
- It does not overtake a busy service. Reviews that go on while a campaign is being labelled bring new
  holds. A helper that held one of them keeps its influence and its seat until a campaign contains that
  hold too, so a helper that keeps holding can put off its own replacement. To replace it, let no
  review happen between the last case of the campaign and the change: stop the service, label, and
  start it again with `--credibility-activation`.

The live ledger needs no such list, because nobody hands it a report. It counts every one of the
service's own reviews and changes no weight while one of them has no label.

Promotion checks the expected evaluation revision, control sequence and
revocation epoch. It stages the original ledger's accounting, advances the
congress generation, control sequence and revocation epoch, and cancels all old
undispatched attempts. Only actual reservations are refunded. Dispatched,
unknown and committed liabilities keep their dispositions. Old permits, bound
reviews and empirical approvals cannot carry through the change. New work must
capture new-epoch inputs and receive fresh review and authorization.

`CredibilityPromotion` retains the report and actual control transition, including
old/new congress configurations, cancelled attempts and refunded units. A
suspended run is not resumed and a narrowed target ceiling is not widened.
Checkpoint reset retains labels, assessor identity, incident status and promotion
history. At most 512 evaluation cases and 64 weight changes are retained.

## Integration repair in this batch

The preceding oversight source used nonexistent input/view APIs (`InputPart`,
`OmissionKind`, `ViewSpec`, `RedactionBinding`) and string profile fields absent
from the actual underlying modules. The packet implementation and its existing
positive/negative fixtures now use `SubmittedPart`, `ByteSpan`, `Omission`,
`AuthorizationProjection`, `EvidencePartView` and the actual numeric profile
identities plus profile bytes. Tenant checks inspect every projected original;
truncation/redaction refusals use the actual retained fields. The first ordered
Other part is the exact action frame; no nonexistent ordinal field is assumed.
The existing endpoint assertion now reads `DispatchEnvelope::request()`.
No compatibility stub or replacement underlying input model was introduced.

Logical committee-byte accounting now counts the actual retained payload,
read-witness values, submitted buffers, profile buffers and member names. It does
not invent a second submitted-byte copy or count numeric identities as strings.
This is a bound on retained variable data, not measured allocator or peak memory.

## Verification and limits

This batch adds nine credibility-kernel tests and eight public integration tests.
They pair qualified weight updates and fresh endpoint publication with quiet
helpers, repeated origins, missing/abstaining outcomes, censored/delayed labels,
abandoned rounds, foreign evaluator handles, stale metric revisions, false-stop
exhaustion, old permits, unknown liabilities, reset and policy-generation changes.
The existing 24 oversight tests were ported to the actual data APIs without
removing their positive or negative scenarios.

**Execution pending.** Cargo, rustc, rustfmt and RCH are absent in this session.
No Rust compilation, tests, Clippy, formatting gate or source-snapshot qualification
has been executed. Source review found the API mismatch; this is not a report of
a compiler run. Existing execution receipts do not qualify these new files. Beads
remain open, and the production FA-105/FA-114 obligations are not claimed closed.

`tests/helper_season.rs` plays six quarters in the life of a committee with 40 seeds. Labels come late
while live reviews go on, some are censored first, some campaigns leave out what was held, helpers are
replaced, and false stops use up the budget of a period. After every step the authority's numbers are
compared with a second calculation that starts again from the list of events: scores, weights, kinds of
change, refusals with their reasons, open holds, periods and the printed report. A second test takes
one entry at a time out of the list, and every one has to be noticed. Only a censored label that was
settled later is in no number.

The evaluator capability is a process-local role boundary, not a cryptographic
signature or proof of institutional independence. Correct labels, evidence
identities, origin lineage and the declared campaign sampling remain trusted
inputs. Observed rates are not population confidence bounds; this does not prove
held-out sampling, benign/attack prevalence, helper honesty or joint escape rate.
No inference engine, authenticated service, durable credibility storage, cross-run
aggregation or production admission is supplied. Founding roots are FI-A08,
FI-A09 and FI-A13; the relevant contracts are plan 9.4-9.6, 9.9 and FA-INV-032.
