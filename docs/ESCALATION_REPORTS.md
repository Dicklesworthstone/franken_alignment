# The report that calls on the congress

In the first founding essay a helper that notices something "would then prepare a report outlining what it
deems to be the troubling behavior or pattern detected and supply the hard evidence" (¶8, FI-A06). The other
helpers then judge that evidence. This page describes the report (plan §9.10, packet FA-106) and how a round of
votes is bound to it.

The code is `oversight/escalation.rs` for the report and `oversight/broker/reports.rs` for the round.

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

`ReportRules` says which helpers may report, what each may propose and which patterns each may name. The operator
sets it before the first review. A report is checked against the inputs that the judges were shown. The first rule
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

After `require_reports`, a review goes like this:

1. `record_inputs` records what the judges are shown.
2. `file_report` checks a helper's report against it and keeps the report. The recorded inputs are withdrawn.
3. `inputs_with_report` returns the inputs with the report in them, and a root: SHA-256 over the action, every
   judge's input and the report. `record_inputs` records these inputs.
4. `begin_review` compares the inputs and the root with the report. Without a report it answers `Incomplete`. If a
   judge would not get the report, or the root is another one, it answers `Binding`. No round is used up.
5. Every sealed vote covers the root. A vote for one report does not open in a round about another.

Whoever replaces the report withdraws the inputs again. A round that has already begun can still end, but it can no
longer approve the action. A new round is needed.

## What it does not do

- A report that passes the check may still be wrong. That is for the judges to decide.
- Nothing shows that the report really came from the helper it names. The process that runs the helpers is trusted
  with that, as it is with their votes.
- It does not hold the action by itself. Without a review that approves it, an action does not happen anyway.
- The durable service and its commands do not use reports yet. The helpers' protocol has no message for one.
- What the helpers learn from each other after the vote is another part of FA-106 and is not built.
