# Put a model on your own machine behind the gate

[`ask_model`](../ask_model/README.md) connects the gate to a model. This server lets it talk to one that runs on your own computer, without a graphics card, a key or a bill. So a whole [control experiment](../control_run/README.md) can run with real models and without a network.

Everything here stays outside the product. It needs Python 3.11 or newer with `torch` and `transformers`, and a model that is already on your machine. It never downloads anything.

## Start it

```bash
python3 -B serve.py MODEL_DIR --threads 16
python3 -B serve.py DeepSeek-R1-Distill-Qwen-32B-Q8_0.gguf --tokenizer QWEN_DIR --threads 32
```

The first form takes a directory with a model that `transformers` knows. The second one reads a DeepSeek-R1-Distill-Qwen model in the form Q8_0, and takes the words from the directory of any Qwen2.5 model.

It prints `ready on http://127.0.0.1:8011`. That address is the `endpoint` in the profile of `ask_model`. Nobody outside the machine can reach it. In the profile, `effort` has to be `null`, all prices are `"0"`, and `seconds` should be generous. The file for the key has to exist, but what it says doesn't matter.

| Option | Meaning |
|---|---|
| `--helper` | The directory of a small model with the same words. It guesses eight words ahead, and the large model checks them all in one go. Every word keeps exactly the chance that the large model gives it |
| `--temperature` | 0 always takes the likeliest word. Above that, the words are drawn at random |
| `--seed` | Starts the random draw |
| `--threads` | As many as the processor has real cores is usually best |

## What to expect

- **The form of the answer is always right.** The server writes the brackets, the names and the fixed words itself. The model chooses among the fixed words and writes the open texts. So even a weak model gives an answer that the gate can read. It doesn't make the answer a good one.
- **An answer that gets too long is no answer.** Then the gate counts a judge's vote as `hold`.
- **The model doesn't think first.** A model that was trained to think is told that it has finished doing so. It is weaker that way.
- **One request at a time.** Three judges wait for each other. The server remembers the last few conversations and goes on from there, so that only what is new has to be read.
- **Speed.** Every number is kept in 16 bits. That needs 2 GB of memory for each billion numbers of the model. For each word that the model writes, the processor has to fetch all of them from memory once. With 32 billion numbers that took one second on one of our servers and two and a half on another one, whatever the number of cores. Checking nine words takes hardly longer than writing one, which is why a helper can pay off. Such a model is ready to answer about two minutes after the start.

## Test it

`python3 -B -m unittest test_serve` runs the server with tiny models full of random numbers, which have never heard of JSON. One test goes through the real `ask_model`.
