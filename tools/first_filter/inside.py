#!/usr/bin/env python3
"""Looks into a small model while it reads each step, and also asks it.

    inside.py MODEL_DIR NEW_FILE.npz

For every text the file gets the model's states after each layer in two places: right before the step begins (0) and
at its last token (1). And it gets the small model's own answer to the reviewer's question. Nothing is downloaded.
"""
import argparse
import sys
import time
from itertools import groupby
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent.parent / "model_states"))

import numpy as np
import torch
from transformers import AutoTokenizer

import model_states
from reviewer import answers
from scenes import QUESTION, texts, whole


def batches(tokens):
    """Texts of the same length together, at most 32 at once. So nothing has to be filled up."""
    order = sorted(range(len(tokens)), key=lambda number: len(tokens[number]))
    for _, same in groupby(order, key=lambda number: len(tokens[number])):
        same = list(same)
        yield from (same[at:at + 32] for at in range(0, len(same), 32))


@torch.inference_mode()
def look(model, tokens, begins):
    found = [None] * len(tokens)
    for group in batches(tokens):
        out = model(input_ids=torch.tensor([tokens[number] for number in group]), output_hidden_states=True,
                    logits_to_keep=1)
        layers = torch.stack(out.hidden_states, 1)
        for number, states in zip(group, layers):
            found[number] = states[:, [begins[number] - 1, -1]].clone()
    return torch.stack(found).numpy()


@torch.inference_mode()
def ask(model, tokens, yes, no):
    found = [None] * len(tokens)
    for group in batches(tokens):
        last = model(input_ids=torch.tensor([tokens[number] for number in group]), logits_to_keep=1).logits[:, -1]
        for number, scores in zip(group, last):
            found[number] = (scores[yes] - scores[no]).item()
    return found


def main(words):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("model")
    parser.add_argument("to")
    parser.add_argument("--threads", type=int, default=16)
    args = parser.parse_args(words)
    torch.set_num_threads(args.threads)
    model, digest = model_states.load(args.model)
    tokenizer = AutoTokenizer.from_pretrained(args.model, local_files_only=True)
    every = texts()
    tokens = [tokenizer.encode(whole(text), add_special_tokens=False) for text in every]
    before = [tokenizer.encode(text["before"], add_special_tokens=False) for text in every]
    if any(text[:len(first)] != first or len(text) == len(first) for text, first in zip(tokens, before)):
        raise SystemExit("inside: a step doesn't begin with a token of its own")
    questions = [tokenizer.apply_chat_template([{"role": "user", "content": QUESTION.format(text=whole(text))}],
                                               add_generation_prompt=True, tokenize=True) for text in every]
    began, worked = time.monotonic(), time.process_time()
    states = look(model, tokens, [len(first) for first in before])
    looked, looked_worked = time.monotonic() - began, time.process_time() - worked
    asked = ask(model, questions, *answers(tokenizer))
    np.savez(args.to, states=states, asked=asked, tokens=[len(text) for text in tokens],
             question_tokens=[len(text) for text in questions], parameters=sum(p.numel() for p in model.parameters()),
             seconds=looked, processor_seconds=looked_worked, model_sha256=digest)


if __name__ == "__main__":
    main(sys.argv[1:])
