# Can a model go on from a small copy of its own memory?

While a language model reads, it stores a key and a value for every word in every layer. The introspection essay calls this state a save point and assumes that it can be stored in much less space. This folder tests that on a real model: take the states out, make a smaller copy, give it back to the model, and see whether the model goes on with the same words.

Everything here stays outside the product. It needs Python 3.11 or newer with `torch` and `transformers` (tested with 2.9.1, and with both 4.57.6 and 5.16.1), and a model folder that is already on your machine. It never downloads anything.

## Try it with your own model

```bash
# 1. Cut texts out of your files: 12 to find directions in, 40 to measure, 97 tokens each.
python3 model_states.py cut MODEL_DIR 12 40 97 texts.json --fit-from a.md b.md --measured-from c.md d.md

# 2. Take the states. The size is worked out first, and nothing is written if it is too large.
python3 model_states.py take MODEL_DIR texts.json states --identity 1,2,1 --most-bytes 300000000

# 3. The Rust side checks the files, counts directions and makes smaller copies.
model_states_from_files dimensions states/manifest.json
model_states_from_files copy states/manifest.json learned:16 copies/learned:16

# 4. The model goes on from the copies, without its own memory of the texts.
python3 model_states.py go-on MODEL_DIR states copies/learned:16 --words 64
```

`model_states_from_files` is an example of the crate `fa-reference`. [The guide](../../docs/STATE_DIMENSIONS.md#states-from-another-program) lists the copies it can make.

`--identity` names tenant, model and model generation with numbers that you choose. The Rust side refuses a file whose layers, model, text or length differ from the manifest.

## What `go-on` prints

The last token of each text isn't in the states. The model gets it as a word, and every word after it depends on the copy.

- **`same_words`**: how many words are the same before the first other one.
- **`agree`**: how often the likeliest next word is the same, each time with the same words before.
- **`lost_bits`**: how much worse the copy predicts, for each word.
- **`largest_score_gap`**: the largest difference between two raw scores.
- **`states of another text`**: the same with the wrong text's states. If this number is high, the words hardly depend on the states, and a good copy proves little.

The model must be one that keeps one key and one value for every token. A model with another kind of memory is refused.

**Going on with the same words doesn't prove that the order of the tokens is right.** Each key already holds its position, and the model adds up over all tokens, so it can't notice another order. The tests check the order in the bytes.

## The first measurement

[PLAN.md](PLAN.md) fixes the first series: one real model with 1.5 billion parameters, 40 human-written texts, eleven copies, and what counts as an answer. `series.sh` runs it, and `judge.py` answers the three questions.

**It hasn't run yet.**

## Tests

```bash
python3 -B -m unittest test_judge          # the rules of the plan, needs only Python
python3 -B -m unittest test_model_states   # a tiny model with random numbers, needs torch
FA_MODEL_STATES=/path/to/model_states_from_files python3 -B -m unittest test_model_states
```

The third line also lets the real Rust command read the files and make the copies.
