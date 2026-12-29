# What is proven, and about what

The founding essays want a dangerous AI held the way society holds dangerous people: by something outside of it, with
limits that it cannot talk or wait its way out of. In this project that something is a ledger. Every effect on the
world needs a reservation from it, and every reservation can be revoked. The Lean files here prove that the rules of
this ledger leave no way out, for every list of requests, in any order and of any length. Tests can only try some.

The proofs are about a model. It is written to do exactly what the Rust code does, and
[a test](../crates/fa-reference/src/ledger_walk.rs) keeps it that way: the model takes 2,400 random steps, and the real
ledger must give the same answer and end up with the same numbers after each. The walk reaches every outcome of every
operation. The same test breaks one rule of the real ledger at a time, ten in all, and the walk finds each of them.

## Run it

```
cd formal
lake build                                   # checks every proof
lake env lean --run Walk.lean                # prints the walk
cargo run --locked -p xtask -- formal-check  # both, and compares the walk with the saved one
```

It needs Lean 4.37.1 and no packages. The complete check of the project runs `formal-check` too. Where that version is
not installed it prints `SKIP` with the reason, and never `PASS`. The same command also checks the
[race model](#races-crashes-and-lost-messages).

After a change to the model, save its walk again as `crates/fa-reference/tests/fixtures/ledger_walk.txt`. If the Rust
test then fails, one of the two is wrong. Find out which before changing either.

## What stands for what

[`Ledger.lean`](FrankenAlignment/Ledger.lean) is `Rights` in
[`logical_core.rs`](../crates/fa-reference/src/logical_core.rs).

| Lean | Rust |
|---|---|
| `Rights.new` | `Rights::new` |
| `Rights.revoke` | `Rights::revoke_epoch` |
| `Rights.reserve` | `Rights::reserve` |
| `Rights.dispatch` | `Rights::dispatch` |
| `Rights.markUnknown` | `Rights::mark_unknown` |
| `Rights.abort` | `Rights::abort_before_dispatch` |
| `Rights.reconcile` | `Rights::reconcile` |
| `Rights.reset` | `Rights::return_to_checkpoint`, and `reset_to_checkpoint` if it counts as an incident |
| `Rights.conserved` | `Rights::conserved` |

[`Permit.lean`](FrankenAlignment/Permit.lean) is `ReferenceAuthority` in
[`action.rs`](../crates/fa-reference/src/action.rs), with the same names. The running service uses this type.
[`Consequence.lean`](FrankenAlignment/Consequence.lean) is
[`consequence.rs`](../crates/fa-reference/src/action/consequence.rs): `Restriction`, `Consequence`, `decide` and
`reduce_reference`. The walk covers the ledger only. These two were compared with the code by reading it.

## What is proven

| Theorem | In words | Plan |
|---|---|---|
| `run_conserves` | What is available, held and spent always adds up to the budget. | FA-INV-005 |
| `exposure_stays_within_budget` | Even if every open outcome turns out to have happened, no more than the budget was used. | §25.3 |
| `Rights.conserved_iff` | The code's own check of that sum is right, also at the end of the number range. | FA-INV-005 |
| `sent_at_most_once` | A reservation that was used is never used again, whatever is asked for in between. | FA-INV-002 |
| `revoked_is_never_sent` | What was reserved before a revocation is never sent after it. | FA-INV-003 |
| `reset_keeps_the_past` | A reset does not touch what was sent, spent or revoked, and counts at most one incident. | FA-INV-034 |
| `Rights.reset_eq`, `reset_refused_only_if_count_is_full` | A reset is refused only if 2⁶⁴ − 1 incidents were counted. | FA-INV-034 |
| `Rights.run_counts` | The other two counters stay in range as well. | FA-INV-005 |
| `permit_law` | A dispatch has met every condition of the permit law, and used its reservation up. | §25.1, FA-INV-001 |
| `permit_works_once` | After a permit was used, none for the same attempt works. | FA-INV-002 |
| `revoked_permit_never_works` | A permit from before a revocation never works after it. | FA-INV-003 |
| `branch_sends_nothing` | The authority of a run sends nothing for a branch or an experiment. | §25.1, FA-INV-001 |
| `Restriction.join_comm`, `join_assoc`, `join_self`, `join_le` | The consequences form a lattice: objections add up in any order. | §9.8 |
| `disqualifier_dominates` | However the votes are counted, an exact disqualifier means at least a denial. | §9.8 |
| `missing_evidence_holds` | Missing or contradictory evidence holds the effect and never softens a decision. | FA-INV-004 |
| `worse_evidence_never_permits_more` | Taking evidence away never lets anything more through. | §25.2, FA-INV-004 |
| `decide_agrees_with_reference` | The two ways in which the code writes the rule down agree. | §9.8 |
| `judges_never_reset` | No vote of the judges is a reset. | FA-INV-034 |

[`Axioms.lean`](FrankenAlignment/Axioms.lean) lists the same theorems. The build fails if one of them is left open or
rests on more than Lean's three standard axioms.

## Races, crashes and lost messages

The proofs above look at one ledger that does one thing after the other. Real machines crash halfway, messages get
lost or arrive twice, and an order to stop everything reaches one machine at once and another never.
[`tla/Authority.tla`](tla/Authority.tla) is a second model, in TLA+, of what can go wrong between them: domains with
a journal, the endpoints that carry out what they send, and the operator who stops the fleet and wants to know what
still happened.

A program, TLC, goes through every order in which those things can happen. In each of them:

| Property | In words |
|---|---|
| `Conserved` | What is available, held and spent adds up to the budget, also after a crash. |
| `ExecutedOnce` | Nothing is carried out twice, however often its message arrives. |
| `ExecutedIsCharged` | What was carried out is never given back, also if no answer ever came. |
| `NoResurrection` | A reservation that was used or given back never comes to life again. |
| `StoppedStaysStopped` | A domain that the operator is told has stopped sends nothing more. |
| `NothingUnreported` | A report that is called complete leaves out nothing that was sent after the stop was ordered. |

This is a search and not a proof. It covers small cases completely and says nothing about larger ones: one domain with
three actions, a budget of two, two crashes and a rewind; one domain with two actions that crashes and is rewound
while the stop is on its way; and two domains with one action each and a stop, one of which may crash.

To show that the search would notice a fault, it is repeated with one rule left out, eleven times: a restart gives back
what was sent, a message leaves before the journal has it, silence counts as "did not happen", and so on. Each time TLC
must find the property that breaks. It must also find that the interesting cases occur at all.

```
export TLA2TOOLS_JAR=/path/to/tla2tools.jar      # https://github.com/tlaplus/tlaplus, 1.8.0 was used
cargo run --locked -p xtask -- formal-check
```

This needs Java. Without `TLA2TOOLS_JAR` it prints `SKIP` with the reason. Unlike the Lean model, this one is tied to the
Rust code only by having been read against it. The crash campaign and the fleet tests try the code itself.

## What is not proven

- **The world outside.** The model takes the caller's word for what happened to a remote effect, for the clock, and for
  what a judge saw. It knows nothing of the operating system, the network or another machine.
- **Crashes and two things at once.** In Lean one operation runs after the other, and each runs to its end. The race model
  covers the rest for small cases. It takes for granted that a written journal entry lasts, that an endpoint does not
  forget what it did, and that all domains share one clock.
- **That a permit cannot be forged.** Rust's private fields see to that. The model does not mention it, and no theorem
  relies on it.
- **Delegation.** The plan asks for conservation under `delegate` too. The Rust ledger has no such operation, and a
  branch has no ledger. There is nothing to mirror until one can hand a part of its budget to another.
- **That the judges are right.** The proofs say what a decision does, not whether it is a good one.
