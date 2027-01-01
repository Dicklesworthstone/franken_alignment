#!/usr/bin/env python3
"""Takes the key and value of the last token of every text in scenes.py out of a model.

    take.py MODEL_DIR FIRST_SERIES_STATES NEW_DIR

NEW_DIR gets one file for each situation, in the format that `model_states_from_files` reads, and two manifests:
other.json takes the directions of a learned copy from the texts of the first series, same.json from the training
texts. A file holds one state for each text of its situation, where the format means the tokens of one text. A copy
treats every token on its own, so this changes nothing in it. Nothing is ever downloaded.
"""
import argparse
import json
import shutil
import sys
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent.parent / "model_states"))

import torch
from transformers import AutoTokenizer, DynamicCache

import model_states
from scenes import situations, texts

# The texts of the first series have smaller numbers.
FIRST_STREAM = 1001


@torch.inference_mode()
def last_states(model, tokens):
    """For every text: layer, key or value, head, channel."""
    found = [None] * len(tokens)
    for group in model_states.batches(list(enumerate(tokens)), lambda numbered: len(numbered[1])):
        cache = DynamicCache()
        model(input_ids=torch.tensor([text for _, text in group]), past_key_values=cache, logits_to_keep=1)
        layers = model_states.pairs(cache, len(group[0][1]))
        last = torch.stack([torch.stack([keys[:, :, -1], values[:, :, -1]], 1) for keys, values in layers], 1)
        for (number, _), states in zip(group, last):
            found[number] = states.clone()
    return torch.stack(found)


def take(args):
    first, folder = Path(args.first), Path(args.to)
    source = json.loads((first / "source.json").read_bytes())
    known = json.loads((first / "manifest.json").read_bytes())
    model, digest = model_states.load(args.model)
    if digest != source["model_sha256"]:
        model_states.stop("the first series used another model")
    tokenizer = AutoTokenizer.from_pretrained(args.model, local_files_only=True)
    every = texts()
    tokens = [tokenizer(text["text"], add_special_tokens=False)["input_ids"] for text in every]
    states = last_states(model, tokens)
    shape, names = known["model"], ("tenant", "model", "model_generation")
    if list(states.shape[1:]) != [shape["layers"], 2, shape["heads"], shape["channels"]]:
        model_states.stop("the states have another shape than in the first series")
    folder.mkdir()
    entries, parts = [], []
    for stream, (part, rows) in enumerate(situations(every), FIRST_STREAM):
        # One state for each text: 1, head, text, channel.
        one = [(keys.transpose(0, 1)[None], values.transpose(0, 1)[None])
               for keys, values in (states[rows, layer].unbind(1) for layer in range(shape["layers"]))]
        data = model_states.states_file([shape[name] for name in names], stream, shape["query_heads"], one)
        with open(folder / f"{stream}.states", "xb") as file:
            file.write(data)
        parts.append(part)
        entries.append({"file": f"{stream}.states", "stream": stream, "tokens": [tokens[row][-1] for row in rows]})
    for text in known["fit"]:
        shutil.copyfile(first / text["file"], folder / text["file"])
    train, test = ([one for one, own in zip(entries, parts) if own == part] for part in ("train", "test"))
    plans = {"other": (known["fit"], entries), "same": (train, test)}
    for name, (fit, measured) in plans.items():
        with open(folder / f"{name}.json", "x") as file:
            json.dump({"schema": model_states.SCHEMA, "model": shape, "fit": fit, "measured": measured}, file)
    lengths = [len(text) for text in tokens]
    print(json.dumps({"kind": "taken", "texts": len(every), "shortest": min(lengths), "longest": max(lengths),
                      "model_sha256": digest, "torch": torch.__version__}))


def main(words):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("model")
    parser.add_argument("first")
    parser.add_argument("to")
    parser.add_argument("--threads", type=int, default=8)
    args = parser.parse_args(words)
    torch.set_num_threads(args.threads)
    take(args)


if __name__ == "__main__":
    main(sys.argv[1:])
