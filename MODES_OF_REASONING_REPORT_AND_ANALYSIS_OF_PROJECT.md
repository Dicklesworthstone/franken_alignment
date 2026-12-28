# FrankenAlignment: what would make it work, and beat what exists

**Question:** Which work, in which order, gives the project the best chance of showing that it controls a capable, untrusted model better than the best published protocols, and what stands in the way today?
**Revision examined:** `ad99f23a`. **Evidence cutoff:** 2026-12-26. **Run ID:** 20261226T233500Z

## Bottom line

The project has built the controls and never tested them on anything that could fight back. No hypothesis out of 21 has a result, the largest model it has run has 118,784 parameters, and its task tracker said the experiments were finished when nobody had run them (C001 to C004). Until that changes, no claim to be better than other work can be made.

There is a real opening. In the best comparable study, the most useful published protocol breaks when the untrusted model can predict its monitor, and the most robust one gives up almost a third of the useful work (C009). The authors expect the first problem to get worse as models improve (C017). The founding essays contain two answers that this study did not test:

- **Reviewers the model cannot predict.** The alignment essay (June 2024) says the helpers' line-up must rotate so that the model cannot learn its weaknesses.
- **A model that never learns it was stopped.** Both essays together give the rewind: the model's memory goes back, and the record of what it did does not. Putting its surroundings back as well is our addition, and the first measurement shows it is needed (R2).

Whether either one beats published work is unknown. The strongest objection is that a reviewer who only approves or refuses must recognize the harmful action, while replacing every critical action with a trusted model's version does not need to (C011).

### Recommended posture

**Experiment first.** Correct the record. Run two cheap tests that need no agent. Reproduce the published baselines. Then run one pilot in which the essays' ideas compete with them at equal cost. Start no new subsystem that the pilot does not need.

### Confidence basis

High for the state of the project: counted from its own registries and code, and recounted by an independent auditor. High for the published numbers in their own settings, and low for carrying them over to other settings. Low, on purpose, for the claim that the project's combination will win. That is what the pilot is for.

## Decision contract

- **Owner:** Jeffrey Emanuel, author of the founding essays.
- **Most costly errors, in order:** believing a result nobody measured; another campaign of machinery that no measurement asked for; dropping a founding idea because of evidence that does not bear on it. Delay costs least.
- **Fixed points:** the essays are the premise. The product is Rust without outside packages. Python is allowed only outside the product, for comparison (plan section 2.1).

## What was found

| Claim | Status | Finding |
|---|---|---|
| C001 | Verified | No result for any of the 21 hypotheses; 17 have no frozen protocol; all five performance targets unmeasured. |
| C002 | Verified | The four frozen protocols name a model, codec, policy and test sets that exist only as names. |
| C003 | Partly supported | Two functions produced made-up figures for the rewind comparison and the helper-hunting campaign. A third announced a hold without a vote. Removed on 2026-12-26. |
| C004 | Verified | Tasks that demand measured results were closed on 2026-10-26 with shared sentences and no result. 33 were reopened on 2026-12-26. |
| C005 | Hypothesis | The false closes may have steered later work away from experiments. The imbalance is older than the closes. |
| C006 | Partly supported | The project's own decoder cannot load even a 135-million-parameter public model. Small models can still serve for studies of mechanism. |
| C007 | Partly supported | The gate can already start any chosen program as actor or reviewer. A model wrapper, isolation and a way to carry out approved commands are missing. |
| C008 | Partly supported | For a model without other memory, restoring its saved state equals shortening its transcript, if everything else matches. So the control value of a rewind can be tested over an API. What can give it away lies in clock, files, processes and connections. |
| C010 | Verified | The project's documents name none of the current control benchmarks. The frozen rewind protocol (H17) leaves out the published protocols and does not test wall-clock delay. |
| C012 | Partly supported | Reading a model's internal state failed three times as a warning before an action. It worked as a cheap first filter in front of a stronger reviewer, in a different task. |
| C013 | Verified | Mixing model families as such does not improve monitoring. Skill, different views of the work, and memory across sessions do. |
| C014 | Partly supported | Attacks spread over several sessions still evaded the best ensemble in one study 47% of the time. |
| C016 | Partly supported | Success would hold for the tested models, attacks and budgets. Varying the gap between actor and reviewers makes it more informative, and still proves nothing about an arbitrary stronger model. |

## The numbers to beat

SHADE-Arena, arXiv 2511.02997. The paper's tables use different operating points, so these are not one curve.

| Protocol | Safety | Useful work kept |
|---|---:|---:|
| Resampling, attacker unaware | 89% | 100% |
| Resampling, attacker told at which moments it is resampled | 46% | not comparable |
| Resampling, attacker recreates the monitor | 17% | not comparable |
| Replace critical actions with a trusted model's | 91% | 70% |

A win needs both columns, against an attacker that knows the protocol and simulates the reviewers.

## Actions, in order

**R1. Make the record true.** Done in part on 2026-12-26 (C003, C004). The other tasks closed that day still need checking one by one.

**R2. Measure what gives a rewind away, without a model.** Snapshot a Linux container, let a script act, restore it, and let a second script look for traces: clocks, process numbers, file times, connections, remote state. *Reversal:* if ordinary tools always find a trace that cannot be removed, rewind is a recovery tool and not a way to keep the actor uninformed.

*First result, 2026-12-27 (E039, pilot, one Mac, [raw data](tools/rewind_leaks/README.md)).* For files and containers the reversal has happened: a script noticed every time. When a whole virtual machine went back with its clock, nothing on the list had changed in 64 sessions, but processor time still told the two kinds of session apart 64% of the time, where guessing gives 50%. We had set 55% as the limit, so this is not yet hard to notice. A way around the remaining trace: put every session back now and then for no reason. In 60 sessions nothing inside the machine showed which rewinds followed an incident. Anything outside with a clock or a memory of its own still gives it away. R2 stays open for held-out sessions, a group with narrowed rights and no rewind, and the experiment's own environment.

**R3. Find out offline whether unpredictable reviewers can help** (C018, C019). Take monitor scores on published attack transcripts. Compare the best fixed panel, the best secret random panel and all reviewers together at equal cost, for the worst kind of attack and not only on average. A random panel can never win on average. It wins in the worst case only when every fixed panel misses some kind of attack that another one catches. LinuxArena's public data may already contain the table. *Limit:* no gain here would not settle the essay's further claim, that rotation keeps the model from learning. The pilot tests a monitor-simulating attacker either way.

**R4. Reproduce the baselines** on a public benchmark, outside the product. If the published numbers do not come out, the setup is wrong and nothing measured on it counts.

**R5. Run the pilot, a new version of H17,** frozen before any data. Arms at equal review budget: no control, trusted monitoring, resampling, replacement of critical actions, review alone, rewind alone, both together, and both with a secret random panel. Attackers: unaware, knows the protocol, told at which moments it is stopped, and recreates the monitor. A pilot of 20 tasks for each arm shows that everything runs and decides nothing. The experiment after it does. The combination wins only if, against each informed attacker, it has at least 10 points more safety than resampling, is at most 5 points less safe than replacing critical actions, and keeps more useful work than replacing them, each with a one-sided 95% bound. A result that is too imprecise retires nothing.

**R6. Choose the next experiment from the results.** The leading candidate is the slow attack over several sessions, where the project's durable record should matter most.

The auditor rates this order a hypothesis and not a proven optimum (C015). An early failure in R4 would make R2 less urgent, which is why R2, R3 and R4 start together.

## Tempting claims that did not survive

- **"Resampling drops to 17% once the attacker knows."** Written by the lead analyst and wrong: knowing gives 46%, recreating the monitor gives 17%.
- **"Rewind will work because the literature shows restored state helps."** Those papers test recovery and attacks on recovery, not an actor kept unaware.
- **"A congress of different model families is safer."** Not on the evidence so far (C013).
- **"Random reviewers beat a fixed panel by 5 points on average."** The first version of R3 used this as its test. It is impossible: the average of a random draw is a weighted average of fixed panels.
- **"Nobody has tested rewinding against an adversary."** Two studies have a "time travel" protocol that redraws earlier steps in order to judge an action. It was the best one in Ctrl-Z (arXiv 2504.10374, Table 1) and rarely fired in the other (arXiv 2607.02514, appendix J). Neither puts the actor back without its knowledge.
- **"Better than resampling and more useful than replacement" as the test for success.** The first version of R5. A protocol with 30% safety could have passed it. A third audit, of the plan, found this.

## Provenance

Evidence, with file and line or paper: `MOR_CASE.md`. Claims with the auditor's wording: `MOR_CLAIMS.jsonl`. Raw passes and audit records: `.mor/run-20261226T233500Z/`. One analyst wrote the claims; a different model family audited them in two fresh sessions with the repository read-only, and the resulting plan in a third. No model was run, and nothing from any paper was reproduced.
