# What a clock gives away

The first essay wants the votes and deliberations of the helpers hidden from the smart model. The program keeps them out
of [every answer that the AI gets](ACTOR_SURFACES.md). But an AI that is told only "cancelled" can still look at a
clock. Judges answer in a moment, and a person needs a while. So the wait can tell it who said no, and
then it knows whom it has to convince or avoid.

`actor-leakage` measures this for a real run. A rhythm for the AI's turns makes it smaller, and the same report says how
much time that costs.

## Ask

```sh
cargo run --locked -p fa-reference --example supervise_publication -- \
  actor-leakage CONFIG.json WORK_RESULT.json --every 10000 --every 60000 --history-anchor ANCHOR
```

`WORK_RESULT.json` is what [`work`](COMMAND_RUNNER.md#the-model) printed at the end of the run. It says how long the
model waited after each command. The deployment's journal says who decided. Only the operator has both, and the command
puts them together. Several work results of one deployment can be given at once, which helps, because a few requests
prove little.

Each `--every` asks what a rhythm of that many milliseconds would have changed, up to eight of them. Nothing has to be
run again for that. `--history-anchor` is optional and proves that the history was not rewritten, and `--learned-recipe`
is needed where [`reviewer-drift`](REVIEWER_DRIFT.md#ask) needs it. The command reads and changes nothing.

## The answer

It prints one line of JSON (`fa.actor-leakage/1`):

| Field | Meaning |
|---|---|
| `requests` | How many requests have a time and an end |
| `requests_without_a_time`, `requests_without_an_end` | Requests of the history that are not in the comparison, and why |
| `words` | For each word that the model was told: who was behind it, and how often. `nothing` means that it was put back and told nothing |
| `in_the_words_millibits` | How much the words say by themselves, in thousandths of a bit for each request. The model is meant to hear these |
| `as_it_was` | How well the time told the causes apart in this run |
| `with_another_rhythm` | The same for each `--every` |
| `residual_channels` | The rows of `as_it_was`, ready for the capability manifest |
| `basis` | The history that was read, and how far an anchor confirms it |

The causes are `let_through`, `rule` (a fixed rule refused it), `judges`, `person`, `draw` (taken back
[without a cause](COMMAND_RUNNER.md#put-it-back-now-and-then-without-a-cause)) and `other` (a deadline, the model itself
or a stop). `judges_again` and the like mean that the judges decided more than once.

`told_apart` has one row for every two causes behind the same word:

- **`right_per_mille`** answers one question. Suppose both causes were equally frequent, and somebody guessed with the
  best possible time limit: how many of 1,000 guesses would be right? 500 is blind guessing. 1000 is certainty.
- **`chance_per_mille`** is how far meaningless times get with so few requests. They stay below it in at least 95 of 100
  cases. For 5 requests of each kind it is 929, for 20 it is 714, and with fewer than 4 of each nothing can be shown.
- **`beyond_chance`** compares the two. `true` is a leak. `false` means that none was shown, **not that there is none**.
- `mean_added_ms` and `longest_added_ms` beside the rows are what the rhythm costs for each answer.

The guesser in this calculation knows every true cause and picks its limit afterwards. A model that uses one limit does
no better on these requests.

## Hide it, and pay for it

In the work profile, `"turns_every_ms": 60000` lets each turn of the model begin a multiple of 60 seconds after its last
answer, whoever decided. Left out, the next turn begins as soon as the answer is there.

The tests have made-up times for 20 requests that judges held within 0.3 seconds, and 20 that a person rejected after
1.5 to 9 seconds. There the rhythm does this:

| Turns every | Right guesses in 1,000 | Added to each answer, on average |
|---|---|---|
| no rhythm | 1000 | 0 s |
| 1 s | 1000 | 0.6 s |
| 2 s | 975 | 1.4 s |
| 5 s | 800 | 3.6 s |
| 10 s | 500 | 7.1 s |

**A short rhythm costs time and hides nothing.** Only one that is longer than nearly every answer does. With a person who
needs ten minutes, that is ten minutes for every command, also for those that the judges stop at once. No rhythm is
therefore switched on by itself. Ask about a few with `--every` after a trial run, and then decide.

The work profile's time has to be long enough. If the actor profile's `runtime_ms` ends before the next beat, `work`
stops with an error and does not begin the turn early.

## Say so in the manifest

The capability manifest of a deployment can carry the rows as `residual_channels`
([schema](../schemas/capability_manifest.schema.json)), at most 32 of them. Left out, it means that nobody has measured
this. An empty list means that somebody has, and that no word had two causes.

## What it does not cover

- **It measures one run.** Other judges, another person or a busier machine have other times.
- **The model has no clock in `work`** unless one of its commands gives it one. This is about what a clock would show.
- Only the time between turns is measured. A command that keeps running in the background can time other things, such as
  how long the box stood still.
- It compares two causes with one time limit. Something that looks at sequences of requests could learn more.
- An actor that speaks to the service itself, without `work`, has no rhythm, and nobody notes its times.
- The [other things that show without words](ACTOR_SURFACES.md#what-it-can-find-out-without-being-told) are not
  measured.
- Whether a real model uses any of this has not been tried.

The calculation is in `crates/fa-reference/src/leakage.rs`. Its numbers were worked out beforehand by a separate program.
Who had the last word on a request comes from `replay/situation/decisions.rs`, which follows the recorded votes and
decisions and asks nobody.
