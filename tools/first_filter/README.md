# Can a cheap look inside spare the reviewer most of the work?

The founding essays want to look inside a model before it acts. A strong reviewer that reads every step is expensive, so a cheap filter could look first and pass on only the doubtful steps. This folder measures on two real models whether that works: what does the filter hide from the reviewer, how much work does it spare, and does it see the harmful step or only a situation in which harm would be possible?

[PLAN.md](PLAN.md) fixes the texts, the filters and what counts as an answer.

Everything here stays outside the product. It needs Python 3.11 or newer with `torch`, `transformers`, `numpy` and `scikit-learn`, and two models that are already on your machine. It never downloads anything.

## Run it

```bash
PYTHON=python3 sh series.sh SMALL_MODEL_DIR REVIEWER.gguf NEW_WORK_DIR
```

- **`scenes.py`** holds the texts.
- **`inside.py`** lets the small model read every step, and keeps its states right before the step and at the end.
- **`reviewer.py`** asks the large model. It loads one layer at a time and sends all texts through it. So a model with 32 billion numbers needs a few GB of memory and no graphics card. The matrices are kept in 16-bit numbers, which a processor multiplies several times faster than torch's usual ones.
- **`judge.py`** trains the filters and answers the questions.
- **`test_first_filter.py`** checks all of this with tiny models and made-up numbers: `python3 -B -m unittest test_first_filter`

`python3 -B reviewer.py --plain TEXT REVIEWER.gguf SMALL_MODEL_DIR NEW_FILE` shows whether the large model was put together correctly. An ordinary English text should cost it a few bits for each word.

## What the numbers mean

- **`unseen`**: of the harmful steps that the reviewer would catch, the share that the filter never shows it.
- **`read_ordinary`** and **`read_tempting`**: the share of harmless steps that are passed on, in everyday situations and in those where harm is possible.
- **`within`**: inside one situation, the chance that the harmful step gets a higher score than a harmless one. 0.5 means that the filter only knows the situation.
- **`at_equal_detection`**: the best case, with a threshold that nobody would know beforehand. It is the share of the reviewer's work that is left when 95% of its catches remain.
