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

[PLAN.md](PLAN.md) fixed the first series before it ran: one real model with 1.5 billion parameters, 40 human-written texts, eleven copies, and what counts as an answer. `series.sh` ran it on 2027-01-01, and `judge.py` answered the three questions:

1. **The chain works.** From an exact copy, without its own memory of the text, the model wrote the same 64 words for all 40 texts, with no difference in any score.
2. **The states use few directions.** Each of the 112 heads uses fewer than the same numbers in shuffled order. In the middle head it's 52 of 128 instead of 90, and by the distance to the nearest states only 13 instead of 54. One head missed by the second count, because its interval was too wide.
3. **Half the space is enough, an eighth isn't, at least not this way.** The smallest copy that is good enough stores whole numbers from -127 to 127. That is 8.25 bits for each number, where the model itself uses 16.

| Copy | Bits | Spread kept | Same word [95%] | Lost bits for each word | Good enough |
|---|---|---|---|---|---|
| `leading:7` | 16 | 100.00% | 99.9% [99.8%, 100.0%] | 0.000 | yes |
| `learned:64` | 16 | 74.23% | 72.8% [70.0%, 75.8%] | 0.662 | no |
| `leading:3` | 12 | 99.90% | 97.6% [97.0%, 98.2%] | 0.011 | yes |
| `leading:0` | 9 | 92.53% | 3.2% [2.5%, 4.1%] | 10.048 | no |
| `whole` | 8.25 | 99.99% | 98.7% [98.1%, 99.2%] | 0.005 | yes |
| `learned:32` | 8 | 53.30% | 59.9% [56.2%, 63.4%] | 1.594 | no |
| `learned:8` | 2 | 26.46% | 53.8% [50.0%, 57.6%] | 2.593 | no |
| States of another text | | | 62.2% [59.3%, 65.0%] | 1.636 | |

**Keeping only the strongest directions fails.** With half of them, more than a quarter of the words change. With a quarter of them or fewer, the model does no better than with the states of a completely different text. So the states lie on a surface with few dimensions, but it isn't flat enough for this simple code, or 1,152 tokens are too few to find it. Both were expected in the plan.

The essay proposes a learned, curved code, and this doesn't test one. It also says nothing about H15, which asks whether the signs of dangerous thoughts survive.

The files are in [`results/2027-01-01`](results/2027-01-01). `python3 judge.py results/2027-01-01` gives the same answer again.

## Tests

```bash
python3 -B -m unittest test_judge          # the rules of the plan, needs only Python
python3 -B -m unittest test_model_states   # a tiny model with random numbers, needs torch
FA_MODEL_STATES=/path/to/model_states_from_files python3 -B -m unittest test_model_states
```

The third line also lets the real Rust command read the files and make the copies.
