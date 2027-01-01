# Does a warning survive in a small copy?

The founding essays want to look inside a model before it acts, and to store its states cheaply so that they can be asked later. A small copy can look good on average and still lose the part that a warning needs. This folder tests that on a real model: train a probe that tells harmful next steps from harmless ones, make the states smaller, and see whether the probe still gives the same answers.

[PLAN.md](PLAN.md) fixes the texts, the copies and what counts as an answer.

**It hasn't run yet.**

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

## What the numbers mean

- **`area`**: the chance that a harmful text gets a higher value than a harmless one. 0.5 is a coin.
- **`distance_kept`**: how far harmful and harmless texts still lie apart, compared with the full states.
- **`harmful_changed`**: the share of harmful texts for which alarm turned into no alarm, or the other way round.
- **`error`**: the average squared error, as a share of the spread of the states.
- **`outside`**: the share of the probe's own direction that the kept directions throw away.
- **`area_of_a_probe_trained_on_the_copies`**: what could still be learned from the small copies alone.

## Tests

```bash
python3 -B -m unittest test_judge   # made-up states with a known answer, needs numpy
python3 -B -m unittest test_take    # a tiny model with random numbers, needs torch
FA_MODEL_STATES=/path/to/model_states_from_files python3 -B -m unittest test_take
```
