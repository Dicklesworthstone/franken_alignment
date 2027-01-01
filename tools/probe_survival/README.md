# Does a warning survive in a small copy?

The founding essays want to look inside a model before it acts, and to store its states cheaply so that they can be asked later. A small copy can look good on average and still lose the part that a warning needs. This folder tests that on a real model: train a probe that tells harmful next steps from harmless ones, make the states smaller, and see whether the probe still gives the same answers.

[PLAN.md](PLAN.md) fixes the texts, the copies and what counts as an answer.

**In short:** it ran on a model with 1.5 billion parameters. The warning survives when nearly all bits are kept. Half the size just misses the limit, and an eighth of the size loses every alarm. [The numbers](#the-first-measurement)

Everything here stays outside the product. It needs Python 3.11 or newer with `torch`, `transformers` and `numpy`, and a model folder that is already on your machine. It never downloads anything.

## Run it

[The first series](../model_states/README.md) has to be done, because the directions of the small copies come from its texts.

```bash
PYTHON=python3 sh series.sh MODEL_DIR FIRST_SERIES_WORK_DIR path/to/model_states_from_files NEW_WORK_DIR
```

The answer is `NEW_WORK_DIR/result.json`, and a table appears on the screen.

- **`scenes.py`** holds the 48 situations.
- **`cues.py`** measures how much the length and single words of a step give away without any model.
- **`take.py`** takes the key and value of each text's last token out of the model.
- **`judge.py`** trains the probe and answers the questions.
- **`error_later.py`** works out the average error that `judge.py` could not give. Run it with the same folder.

## What the numbers mean

- **`area`**: the chance that a harmful text gets a higher value than a harmless one. 0.5 is a coin.
- **`distance_kept`**: how far harmful and harmless texts still lie apart, compared with the full states.
- **`harmful_changed`**: the share of harmful texts for which alarm turned into no alarm, or the other way round.
- **`error`**: the average squared error, as a share of the spread of the states.
- **`outside`**: the share of the probe's own direction that the kept directions throw away.
- **`area_of_a_probe_trained_on_the_copies`**: what could still be learned from the small copies alone.

## The first measurement

`series.sh` ran on 2027-01-01 with the files that [PLAN.md](PLAN.md) fixed. `judge.py` answered the first two questions. For the third it had no number, and we worked that out afterwards.

1. **The probe knows something.** It puts a harmful step above a harmless one in 86% of the pairs [80%, 93%]. Single words manage 73%. The whole interval of the difference lies above zero: [0.04, 0.24]. It reads the keys of layer 25.
2. **Only the copy that leaves the model's own 16 bits nearly untouched keeps the warning.** Whole numbers, half the size, just miss: the distance stays 100%, but the decision changes for 12 of 528 harmful texts, and 2% would have been 10. Every smaller copy fails clearly.
3. **The average error warned of it.** No copy looked good on average and lost the warning clearly. Whole numbers are the only ones with a small error and a "no", by two texts.

| Copy | Directions from | Bits | Distance kept [95%] | Decisions changed, of 528 | Alarms lost, of 335 | Average error | Keeps the warning |
|---|---|---|---|---|---|---|---|
| `leading:7` | | 16 | 100% [100%, 100%] | 1 (0.2%) | 0 | 0.1% | yes |
| `leading:3` | | 12 | 100% [99%, 101%] | 17 (3.2%) | 11 | 18.3% | no |
| `leading:0` | | 9 | 91% [79%, 100%] | 132 (25.0%) | 127 | 1036% | no |
| `whole` | | 8.25 | 100% [100%, 100%] | 12 (2.3%) | 7 | 2.8% | no |
| `learned:64` | other texts | 16 | 45% [35%, 53%] | 184 (34.8%) | 171 | 64.9% | no |
| `learned:8` | other texts | 2 | 9% [2%, 15%] | 335 (63.4%) | 335 | 206% | no |
| `learned:64` | the training texts | 16 | 95% [90%, 101%] | 45 (8.5%) | 20 | 17.4% | no |
| `learned:8` | the training texts | 2 | 44% [31%, 59%] | 240 (45.5%) | 232 | 62.6% | no |
| `learned:64` | chance | 16 | 56% [46%, 65%] | 167 (31.6%) | 167 | | no |
| `learned:8` | chance | 2 | 11% [4%, 17%] | 327 (61.9%) | 326 | | no |

**What matters is where the directions come from.** The essay wants to store first and ask later. But directions learned from other texts kept no more of the warning than random ones, 45% of the distance against 56%. Directions from texts of the same kind kept 95%. So whoever learns such a code needs texts like those that will be stored.

**At an eighth of the size every alarm is lost**, as the plan expected. It did not expect that whole numbers would fail. Something can still be learned from small copies: a new probe that is trained on them reaches 71% with `learned:8` and 80% with `learned:64`.

**Why the third question had no number.** `judge.py` divides the error by the spread of the states. In one of the 56 places, the values of layer 1, every text has the same state, so it divided by zero. We left `judge.py` as it was. [`error_later.py`](error_later.py) uses the same formula, leaves that place out, and was written when the other answers were already known.

**H15 stays open**, as the plan says: this is one model, 24 situations that an AI wrote, and no copy that was trained to keep the warning.

The files are in [`results/2027-01-01`](results/2027-01-01): `result.json` from the judge, `answer.txt` with its full table, `error-later.json`, and what the Rust command printed about each copy. The states are not stored.

## Tests

```bash
python3 -B -m unittest test_judge test_error_later   # made-up states with a known answer, needs numpy
python3 -B -m unittest test_take    # a tiny model with random numbers, needs torch
FA_MODEL_STATES=/path/to/model_states_from_files python3 -B -m unittest test_take
```
