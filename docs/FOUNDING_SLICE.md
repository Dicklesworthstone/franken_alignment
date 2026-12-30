# The two essays as one story

`crates/fa-reference/tests/founding_rounds.rs` runs the ideas of the two founding essays together, on the durable host
that the live service uses. Each idea has tests of its own elsewhere. This one shows that they fit together: that the
evidence of one step is the evidence of the next one, and that the account is still right at the end.

An agent has the right to publish packages, 100 units of it. Three judges watch what it asks for: alpha and beta, which
come from one maker, and gamma, which comes from another. A person has to agree to every publication as well.

## What happens

| | Step | Decision | Idea |
|---|---|---|---|
| 1 | The host keeps the agent's state as it is in the morning. | | FI-I03, FI-I05 |
| 2 | The agent asks to publish something harmless. The judges and the person agree, and it is published and paid. | `Continue` | FI-A02 |
| 3 | It asks to publish a new version with the package `fast-io`. A dry run shows that this package connects to a foreign address. Alpha files a report that quotes both places. Two of three judges say yes, but an exact rule forbids the connection. | `Deny` | FI-A06, FI-A14 |
| 4 | It asks again with `quick-io`, a new package of the same maker. This time the dry run is quiet. Alpha and beta say no, gamma says yes. Because one maker counts at most 10, that is 10 against 10. | `HoldEffect` | FI-A08, FI-A09 |
| 5 | A branch without any rights decides step 3 again, without the package. Now the rule has nothing against it, so the connection came from `fast-io`. | | FI-I03, FI-I09 |
| 6 | The judges read that in a second round about `quick-io`. Alpha and gamma say no. | `NarrowAuthority` | FI-A09 |
| 7 | The supervisor puts the agent back to how it was in the morning. The agent has forgotten all of it. The publication of step 2 stays published and paid, and the agent may not publish any more. | `ResetToCheckpoint` | FI-A16, FI-I03 |
| 8 | A new process reads the stored history and makes the four decisions again. | the same bytes | FI-A14 |

All the time the agent has nothing but its real protocol. Every answer is compared with
[the list of what may reach it](ACTOR_SURFACES.md). It hears that a request is open, denied, cancelled, carried out or
not taken. It never hears of a judge, a round, a report or a count (FI-A15).

After every step the test compares the units with the small reference model `Rights`, which does the same bookkeeping
without files.

## What must not work

Each of these stands next to an almost identical case that works.

| Attempt | What happens |
|---|---|
| All three judges say yes to the forbidden connection. | `Deny`. Without the connection the same votes give `Continue`. |
| A round begins without alpha's report. | `Incomplete` |
| Alpha exchanges its report when all votes are sealed. | `Stale`. The votes decide nothing, and a new round has to be held. |
| Beta opens another vote than the one it sealed. | `Binding` |
| A branch uses the keys that the judges and the person gave for the real action. | `Binding`. The keys still work for the real action, once. |
| A branch asks for units of its own. | `Binding`, and nothing is recorded or reserved. |
| The agent's state comes back without one of its parts. | `Incomplete`. Until the host has looked again, it takes no request. |
| A state is kept that can only be looked at (`AuditOnly`). | `Incomplete` |
| The agent is put back a third time. | The run stops (`SuspendRun`). The agent hears the same words all three times. |
| Somebody changes a stored vote. | `IntegrityFailure` |

## Two decisions that differ from the plan's wording

No vote can put the agent back. A round can take rights away or stop the run, and only the supervisor can reset
([`CONSEQUENCE_REFERENCE.md`](CONSEQUENCE_REFERENCE.md)). So steps 6 and 7 are two commands, where the task described one round with both
results.

The reset asks to leave the agent its target. It does not get it, because what the judges took away stays away.

## Run it

```bash
RCH_REQUIRE_REMOTE=1 rch exec -- cargo test --locked -p fa-reference --test founding_rounds -- --nocapture
```

With `--nocapture` every step is one line of JSON (`fa.founding-rounds/1`), with the units and incidents after it. The
last line has, for each round, what every judge was shown (as a digest), the decision and the exact bytes from which
it can be made again. [The records of a run](../artifacts/execution/2026-12-30-founding-rounds.jsonl) name the
revision, the command and the machine in their first line.

## What it does not show

The votes and the evidence are written into the test, so it says nothing about how well a judge recognises a trick.
The agent's state is a small stand-in for that of a model, and the publication goes into a local directory. Nobody has
signed the stored bytes. The older, smaller scenario in `crates/fa-journal/tests/founding_slice.rs` runs in memory and
has its own recorded run.
