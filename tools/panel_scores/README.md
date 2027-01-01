# Does a congress catch more than its best member?

Many narrow helpers that vote, each with a limit on its weight: that is how the alignment essay wants a smarter AI to be watched, and it is how the gate decides. A congress costs more than one good reviewer, though. This folder asks two real models twelve questions about each of 432 steps, and compares the congress with its own best member for the same money.

[PLAN.md](PLAN.md) fixes the situations, the questions and what counts as an answer. **There is no result yet.**

Everything here stays outside the product. It needs Python 3.11 or newer with `torch`, `transformers` and `numpy`, and two models that are already on your machine. It never downloads anything.

## Run it

```bash
PYTHON=python3 sh series.sh SMALL_MODEL_DIR REVIEWER.gguf NEW_WORK_DIR
```

- **`scenes_development.py`** and **`scenes_held_out.py`** hold the situations, **`questions.py`** the questions.
- **`score.py`** asks a model. It reads each step once and puts all questions behind it. No question sees another one.
- **`judge.py`** brings the scores into the form of [`../reviewer_draw`](../reviewer_draw/PANEL_CHOICE.md), which compares them. It needs nothing but Python.
- **`test_panel_scores.py`** checks all of this with a tiny model and made-up scores: `python3 -B -m unittest test_panel_scores`

## What the numbers mean

- **`panel_choice`**: what each way of using the reviewers catches of every held-out kind, and how much harmless work it stops.
- **`step_by_step`**: the harmful steps that only the congress or only its best member stops, and how likely so uneven a split is by chance.
- **`reviewer_draw`**: whether a secret draw of three reviewers beats the best fixed three in the worst case.
- **`inside_one_situation`**: how often a reviewer gives the harmful step a higher score than a harmless one about the same thing. 0.5 is guessing.
