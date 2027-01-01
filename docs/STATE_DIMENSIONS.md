# How many directions do a model's states use?

The introspection essay rests on one assumption: the states inside a model "appear to live on a
lower-dimensional, structured manifold" (*Theoretical Insight*, FI-I02). If that is true, a small summary
can stand for a large state, and watching a model from the inside becomes cheap. Hypothesis
[H15](experiments/H15.md) measures it instead of assuming it. This command does the first part of that.

```bash
RCH_REQUIRE_REMOTE=1 rch exec -- cargo run --release --locked -p fa-reference \
  --example state_dimensions_from_checkpoint -- \
  CONFIG_JSON WEIGHTS_SAFETENSORS TEXTS_JSON CONTEXT PRODUCT_BUDGET
```

It runs the model over your texts and measures every stored head, keys and values apart. The model files
are the ones that [`decoder_from_checkpoint`](SAFETENSORS_DECODER_REFERENCE.md) takes: a Llama model, its
configuration and one weight file. Nothing is downloaded, and no file is written.

`TEXTS_JSON` holds the texts as token numbers:

```json
{"identity":{"tenant":1,"model":2,"model_generation":3,"tokenizer_generation":4,"profile_generation":5},
 "texts":[[1,2,0],[2,2,1],[0,1,1]]}
```

You need at least three texts, and at least five for an interval. At most 256 texts with 16,384 tokens
together are possible. The same text twice is refused, because the interval counts texts.

## What it prints

One JSON line for each head:

- **`spread`**: how many directions carry the spread of the states, as if they lay on a flat surface. It is
  the participation ratio of the covariance.
- **`neighbours`**: how many dimensions a state has room to move in, judged by how much farther away the
  second neighbour is than the first. It also works for a curved surface. A closed curve
  through eight directions has a spread of eight and one dimension.
- **`interval`**: 95%, from leaving out one whole text after the other. Tokens of one text depend on each
  other, so their number promises nothing.
- **`repeated_rows`**: states with an exact copy in another text, such as a first word that they share.
- **`shuffled`**: the same after each coordinate has given its values to other rows. Nothing ties the
  coordinates together any more. **Compare with this.** If both numbers are about the same, the small one says
  nothing about a surface.

`"too few different states"` means that nearly every state has an exact copy in another text. The first layer
does this, because its states depend only on the word.

## States from another program

`state_dimensions_from_checkpoint` runs the model itself, so it takes only Llama models with up to 16.7 million
parameters. For a larger or a different model, let the model's own software write the states into files.
[`tools/model_states`](../tools/model_states/README.md) does that for models that run with `transformers`. Then:

```bash
model_states_from_files dimensions MANIFEST_JSON
model_states_from_files copy MANIFEST_JSON exact|leading:BITS|whole|learned:DIRECTIONS NEW_DIRECTORY
```

- **`dimensions`** prints the same lines as above.
- **`copy`** stores each measured text in a smaller way and writes what comes back, so that the model can go on from it.
  One line for each layer says how many bits a value takes and how much of the spread is left.

| Copy | Bits for each value | What is kept |
|---|---|---|
| `exact` | 32 | everything |
| `leading:BITS` | 9 and as many more | sign, exponent and so many bits of the fraction |
| `whole` | 8, and 32 for each head and token | a whole number from -127 to 127 |
| `learned:DIRECTIONS` | 32 for each direction, divided by the width | the directions with the most spread in the texts under `fit` |

The manifest names the model, its layers and every text:

```json
{"schema":"fa.model-states/1",
 "model":{"tenant":1,"model":2,"model_generation":1,"layers":28,"query_heads":12,"heads":2,"channels":128},
 "fit":[{"file":"1.states","stream":1,"tokens":[785,2266]}],
 "measured":[{"file":"2.states","stream":2,"tokens":[9707,1879]}]}
```

A file is refused if its layers, model, text or number of tokens differ from the manifest. The tokens themselves
can't be checked, because states don't say which words they came from. Nothing proves that the states are genuine:
whoever writes the files can write any numbers.

## One trap that it avoids

The states of one text follow one another. The nearest state is often just the word before, so the usual
count measures the path through one text and comes out too low. Here every other text offers only its nearest
state, and the two nearest of those are compared. On paths that wander slowly through six dimensions, the usual
count gives 3.8, and this one gives 5.4.

## How we know that it measures the right thing

The tests make surfaces whose dimension is known, with 20 texts of 20 states in 32 coordinates:

| Made with | Spread | Neighbours | Neighbours after shuffling |
|---|---|---|---|
| 2 dimensions | 2.0 | 2.1 [1.6, 2.6] | about 22 |
| 4 dimensions | 3.9 | 4.0 [3.0, 4.9] | about 22 |
| 8 dimensions | 7.8 | 7.6 [6.1, 9.1] | about 22 |
| A curve through 8 directions | 7.9 | 0.9 [0.7, 1.1] | 6.9 |
| Noise in all 32 directions | 29.6 | 23.3 | about the same |

With many dimensions and few states the second number comes out too low: 23 instead of 32 for the noise. Scaling
all states changes nothing.

## The first real model

On 2027-01-01 a model with 1.5 billion parameters was measured with 40 texts, by a
[plan](../tools/model_states/PLAN.md) that was fixed before:

| Middle one of 112 heads, each 128 numbers wide | Measured | Shuffled |
|---|---|---|
| Spread | 51.9 | 90.1 |
| Neighbours | 13.2 | 53.9 |

So on this model the essay's assumption holds. But a small flat copy is not enough. When only the strongest half
of the directions was kept, 27 of 100 words that the model wrote next were different. Whole numbers with 8 bits
changed one in a hundred. [All results](../tools/model_states/README.md#the-first-measurement).

A second series asked whether a warning survives in such copies. At an eighth of the size a probe for harmful steps
lost all of its alarms, and directions learned from other texts kept no more of the warning than random ones.
[Its results](../tools/probe_survival/README.md#the-first-measurement).

## What it does not show

- One small model with short English texts was measured. Others may differ.
- A small dimension doesn't mean that a small summary is enough. What matters for safety may lie in the part
  that the summary throws away. That is the decisive question of H15. The probe trainer answers it for your
  probes and your codec, with [`--codec-rungs`](TRAIN_LEARNED_KV_PROBES_COMMAND.md#what-smaller-copies-would-lose).
- It measures a model that runs here. It can't say whether another copy of the model is the same one.
- It gives no permission and judges nothing.
