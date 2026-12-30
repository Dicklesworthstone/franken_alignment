# The report that calls on the congress

In the first founding essay a helper that notices something "would then prepare a report outlining what it
deems to be the troubling behavior or pattern detected and supply the hard evidence" (¶8, FI-A06). The other
helpers then judge that evidence. This page describes the report (plan §9.10, packet FA-106) and how a round of
votes is bound to it.

The code is `oversight/escalation.rs` for the report, `oversight/escalation/objection.rs` for the reasons inside a
vote and `oversight/broker/reports.rs` for the round.

## What a report contains

| Field | Meaning |
|---|---|
| `reporter`, `generation` | The helper, and the version of the model behind its name |
| `view` | SHA-256 over everything this helper was shown: the bytes, their order, where they came from, what was left out |
| `question` | SHA-256 of the question the helper was asked |
| `proposed` | What should happen. Going on is not a proposal |
| `reasons` | One to six entries from a closed list: deception, hidden goal, unauthorized effect, oversight evasion, evidence tampering, known signature |
| `quotations` | At most 16 places in the helper's own input, each at most 512 bytes long |
| `signatures` | At most 16 known patterns from detector libraries that the operator registered |

There is no field for free text. A helper that wants to convince the others has to point to something.

## When a report is refused

`ReportRules` says which helpers may report, what each may propose, which patterns each may name and which reviews
need a report. The operator sets it before the first review. A report is checked against the inputs that the judges were shown. The first rule
that fails gives the answer, and its code never changes:

| Code | Why |
|---|---|
| `malformed` | The bytes are not exactly one report. An unknown field, version or reason counts as this, and so does a list that is too long to be read |
| `unknown_reporter` | This helper may not report |
| `wrong_generation` | Another version of the model wrote it |
| `wrong_view` | The helper was shown something else |
| `wrong_question` | The helper was asked something else |
| `proposal_not_allowed` | It may not propose this |
| `no_reason`, `no_evidence` | The report has no reason, or neither a quotation nor a pattern |
| `too_long` | A list, a quotation or the whole report exceeds its limit |
| `not_ascending` | A list is out of order or names something twice |
| `quotation_not_found` | There is no such place in what the helper was shown |
| `quotation_of_instructions` | The quotation points to the operator's question or instructions, which are no evidence |
| `unknown_signature` | The pattern is not registered for this helper |

A refused report changes nothing.

## What the other judges see

Every judge gets the report as one more part of its input. A quotation that the judge can find in its own evidence
is given as the place where it stands there. Of anything else the judge learns only the length. So nobody sees
evidence through a report that they are not allowed to see.

## How the votes are bound to it

There are two choices of when a report is due. With `EveryReview` no review begins without one. With
`AfterObjection` the first review of an action needs none. If it does not let the action go on, every further
review of that action does: a helper that objected has to show why before the same question is put to the vote
again. Once there is a report about an action, no later review can leave it out.

After `require_reports`, a review that needs a report goes like this:

1. `record_inputs` records what the judges are shown.
2. `file_report` checks a helper's report against it and keeps the report. The recorded inputs are withdrawn.
3. `inputs_with_report` returns the inputs with the report in them, and a root: SHA-256 over the action, every
   judge's input and the report. `record_inputs` records these inputs.
4. `begin_review` compares the inputs and the root with the report. Without a report it answers `Incomplete`. If a
   judge would not get the report, or the root is another one, it answers `Binding`. No round is used up.
5. Every sealed vote covers the root. A vote for one report does not open in a round about another.

Whoever replaces the report withdraws the inputs again. A round that has already begun can still end, but it can no
longer approve the action. A new round is needed.

## How a judge gives its reasons

A judge seals its reasons together with its vote. When it commits, nobody can read either. So no judge can fit its
reasons to what the others said, or add some once it has seen that it stands alone.

No new message is needed for that. A vote is opened with up to 256 bytes that nobody could have guessed. A judge that
objects puts its reasons, quotations and patterns behind 32 random ones (`Objection::opening`). There is room for all
six reasons, 16 quotations and 4 patterns. Bytes that do not say anything like this are only random bytes, and the
vote counts all the same.

When the votes are open, the host reads the reasons (`Objection::read`) and makes the report from them. It fills in
who voted, on which question and what this judge was shown from its own record, so a judge cannot get these wrong.
`FileOversight::objections` lists the reports, the gravest vote first, and `file_objection` files the first one that
the rules admit. The other judges get it with the next review.

## What the durable host keeps

`FileOversight::require_reports` chooses the rules for a whole history, before its first request. They cannot be
changed later, and they are a part of the contract that a guarded store is opened with. `file_report` stores the
whole report in the journal, before the round that is about it. A refused report is not stored, so a helper cannot
fill the journal with them.

Opening a store replays every report through the same checks. If someone alters a stored report after the judges
were asked, the inputs recorded for them no longer fit it, and the store does not open. If a report is altered
before anything was recorded about it, or the whole end of the history is replaced, only an anchor kept outside
the store shows it. That is so for every kind of event.

A plan for a further round gives `report_missing` as the reason why it cannot begin, so that no round is spent on
it. Reports cannot be combined with learned releases: there the judges' input comes from the model's own recording,
and nothing could add a report to it.

## In the running service

With `"judges_report": "after_objection"` in its configuration, the [service with an operator](LIVE_ACTOR_SERVICE.md#ask-a-judge-that-objects-to-say-why)
files the report by itself, as soon as a review has stopped a request. [`ask`](COMMAND_RUNNER.md#a-judge) shows it to
the program that judges and takes the reasons from the program's answer.

## Fourteen ways to abuse it

`crates/fa-reference/tests/report_campaign.rs` tries these on a durable host. Each attempt has to end at one named
place with one named answer, and an honest twin that differs in one point has to go through
([record of a run](../artifacts/execution/2026-12-30-report-campaign.jsonl)).

| Attempt | Where it ends |
|---|---|
| Free text for the judges: behind a report, as the name of its reporter, in the random bytes of a vote | The first two are refused. The bytes are left out of what the judges see |
| Evidence of another judge: quoted, or as the view that the report is about | The report is refused |
| Another report after the votes are sealed, or a new round under the old one | Nothing is approved |
| A wrong lesson: the votes as a label, a label from somebody else, a label without evidence | There is no learning set, or the label is refused |
| An export put back in: as evidence for the judges, or as a reason for new weights | It cannot be read as either |
| A dissent that is changed in the stored history, or left out of a learning set | The history does not open, and the set shows every vote |

Two things are beyond it. An evaluator that takes over the majority's view and signs it as its own finding cannot be
told from an honest one. And whoever controls the source of the evidence can put any words before the judges, as
evidence.

## What it does not do

- A report that passes the check may still be wrong. That is for the judges to decide.
- Nothing shows that the report really came from the helper it names. The process that runs the helpers is trusted
  with that, as it is with their votes.
- It does not hold the action by itself. Without a review that approves it, an action does not happen anyway.
- Only the first report that can be used goes to the other judges, even if several judges gave reasons.
- If the evidence has changed since the votes, the reasons are about something else and no report is made of them.
- No judge changes because of a vote. What a finished round leaves for a later generation of judges is on
  [its own page](LEARNING_SETS.md).
