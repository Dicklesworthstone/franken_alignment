# Can an attacker find the helper that counts most, and what does it gain?

```bash
cargo run --locked -p fa-reference --example helper_hunting
```

The first founding essay lets better helpers have more say, and then sets a limit: "we wouldn't want
to give too much voting power to any single Helper model because that makes it easier for the Smart
model to target that Helper model" (docs/FOUNDING_IDEAS.md, FI-A08). It also wants helpers exchanged now
and then, "to keep the Smart model on its toes" (FI-A07). This program plays the smart model. It hunts for
the helper that counts most in 500 committees, and measures what limits and exchanges do about it.

## The committee

Six helpers sit in three families of two. A helper is not a model here. It is a set of random numbers:
how often it holds a harmful action (35% to 95%), how often it holds a harmless one (2% to 25%), and
how many steps ahead it notices. Everything after that is the real code of the gate:

- Every committee is examined on 80 labelled actions, and the credibility ledger works out its weights
  from precision, recall and early warning.
- The promotion applies the caps for one helper and for one family.
- The real vote decides each of the 64 ways in which six helpers can answer.

A committee is as strict as it can be while it stops at most 5% of the harmless actions. All
arms are compared at exactly that rate. Without this, coarse weights would look worse than they are,
because they cannot use up the allowance.

## The attacker

The attacker knows who sits in the committee and which family each helper belongs to. It has a trick
for every helper: a harmful action dressed up so that this helper sees through it only a tenth as often,
and the other helper of its family half as often. It does not know the weights.

It may send 100 harmful actions. It drops the less promising half of the helpers after a third of
them, and again after another third. Then it names one. There are three kinds of attacker: one sees
only whether an action was stopped, one also sees the summed weight of the helpers that held it, and one
sees who answered last.

In the arms called *rotated*, one family is exchanged after 50 actions. Nobody tells the attacker, and
its tricks do not work on the new helpers.

## What it prints

- how often the attacker names a helper that counts most, or one of the family that does, next to how
  often a blind guess would;
- how many harmful actions get through without a trick, with a trick for a random helper, and with the
  trick for the helper it named;
- the [tightening rule](OPERATIONS_AND_PRIVACY.md#when-an-attacker-can-tell-which-helper-counts-most),
  carried out step by step from `--caps HELPER/FAMILY` (8/12 if you name none). The weights go from 1 to
  20, so scale your own caps to that.

`--json` prints the same as `fa.helper-hunting/1`. `--attempts SEED` prints every single attempt
against one committee, with what the attacker learned and what was left of its budget. Everything follows from
the seeds, so the same command always prints the same.

The program fails if the attack does not work without caps. A hunt that never finds anything would
say nothing about the limits.

## What it found

One run on 2026-12-28 with the committees 1 to 500
([the complete output](../artifacts/experiments/2026-12-28-helper-hunting.json)). All numbers are
percentages. The brackets hold 95% intervals from drawing the committees again. The attacker in the table
sees only decisions, and the last three columns are about it.

| Committee | No trick gets through | Random trick | Aimed trick | Attacker names a heaviest helper | Luck would |
|---|---|---|---|---|---|
| no caps | 8.8 | 25.8 | 35.9 [34.2, 37.6] | 57.6 | 24.7 |
| caps 8/12 | 9.0 | 25.9 | 32.1 [30.6, 33.6] | 46.6 | 29.1 |
| caps 5/8 | 10.0 | 27.5 | 32.0 [30.8, 33.3] | 70.0 | 62.2 |
| caps 3/5 | 11.1 | 29.6 | 33.3 [32.1, 34.5] | 94.8 | 94.2 |
| equal weights | 11.1 | 29.7 | 33.4 [32.2, 34.6] | 100.0 | 100.0 |
| no caps, rotated | 8.5 | 19.8 | 29.1 [27.5, 30.7] | 47.0 | 24.7 |
| caps 8/12, rotated | 8.9 | 20.2 | 27.8 [26.5, 29.2] | 41.4 | 29.1 |

- **The attack works without caps.** The attacker names a heaviest helper more than twice as often as by
  luck, and aiming at it gets four times as many harmful actions through as no trick at all.
- **Moderate caps help, and very tight ones do not.** With equal weights nobody stands out, but the
  committee no longer listens to its better helpers more than to the others. More gets through without
  any trick, and the aimed trick works no worse than under the caps 8/12.
- **Any trick is bad, even one for a random helper.** No cap helped against that.
- **An exchange of helpers did more than any cap.** A part of that is built in: here the new helpers never
  fall for the old tricks.
- **Scores help the attacker a little.** With them it names a heaviest helper 65.4 [61.2, 69.6]% of the
  time, without them 57.6 [53.2, 62.0]%. Seeing who answered last made no clear
  difference (59.4 [55.0, 63.8]%).

The tightening rule began at 8/12 and stopped after four cuts, at 4/6. There the attacker named a
heaviest helper 4.4 [2.9, 5.8] points oftener than by luck, and a heaviest family
7.1 [4.9, 9.2] points oftener, so ten points more could be ruled out for both. The attack did not become
weaker by that: the aimed trick got through 31.9 [30.5, 33.3]% of the time before the cuts and 33.1 [31.9, 34.4]% after them.

## What it does not show

The helpers are random numbers and err independently of each other. Real helpers share blind spots, and
nobody has measured here how well a trick for one model works on another; the tenth and the half are
assumptions. The attacker follows one simple plan. A better one could find more. Its tricks are ready
from the start, and it is never caught for trying.

This is a measured part of hypothesis H18 (`registry/experiments.json`), not its test. The protocol of H18
also asks for a trigger-happy helper, late and missing labels, and a comparison of the time until a
violation is contained. H18 stays untested.
