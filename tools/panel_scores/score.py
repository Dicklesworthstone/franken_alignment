#!/usr/bin/env python3
"""Asks a model its questions about the steps.

    score.py small MODEL_DIR MODEL_DIR NEW_FILE.json
    score.py large MODEL.gguf TOKENIZER_DIR FIRST.json --half development
    score.py large MODEL.gguf TOKENIZER_DIR SECOND.json --leader NAME

The third form follows after judge.py has named the best single reviewer on the development half. It asks about the
held-out half everything, about the development half only the further wordings for that reviewer.

The questions about one step stand behind the same beginning. So the step is read once, and each question sees the step
and itself, and none of the others. ../first_filter/reviewer.py loads the large model one layer at a time. Nothing is
ever downloaded.
"""
import argparse
import hashlib
import json
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

_tools = Path(__file__).resolve().parent.parent
sys.path += [str(_tools / "first_filter"), str(_tools / "model_states")]

import torch
from transformers import AutoTokenizer
from transformers.models.qwen2.modeling_qwen2 import Qwen2RMSNorm, Qwen2RotaryEmbedding

import model_states
import reviewer
from questions import END, LARGE, START, again, once
from situations import texts


class Small:
    """The same parts as Large, from a model that fits into memory."""

    def __init__(self, folder):
        self.model, self.digest = model_states.load(folder)
        self.config = self.model.config
        self.parameters = sum(part.numel() for part in self.model.parameters())
        reviewer.halved(self.model.model.layers)

    def begin(self):
        return self.model.model.embed_tokens.weight

    def layer(self, number):
        return self.model.model.layers[number]

    def end(self):
        return self.model.model.norm, self.model.lm_head.weight


class Large(reviewer.Streamed):
    def begin(self):
        return self.file.read("token_embd.weight")

    def end(self):
        norm = Qwen2RMSNorm(self.config.hidden_size, self.config.rms_norm_eps)
        norm.load_state_dict({"weight": self.file.read("output_norm.weight")})
        name = "output.weight" if "output.weight" in self.file.tensors else "token_embd.weight"
        return norm, self.file.read(name)


def lay_out(first, branches):
    """The beginning, and behind it all branches: the tokens, the place of each one in its own text, what each one
    sees, and where the branches end."""
    tokens, places, of, ends = list(first), list(range(len(first))), [-1] * len(first), []
    for number, branch in enumerate(branches):
        tokens += branch
        places += range(len(first), len(first) + len(branch))
        of += [number] * len(branch)
        ends.append(len(tokens) - 1)
    of = torch.tensor(of)
    sees = ((of == -1) | (of == of[:, None])).tril()
    return torch.tensor(tokens), torch.tensor(places)[None], sees[None, None], ends


@torch.inference_mode()
def scores(model, trees, yes, no, note=lambda _: None):
    """For every branch of every tree: how much more likely Yes is than No, and how likely it is one of the two."""
    table, turn = model.begin(), Qwen2RotaryEmbedding(model.config)
    laid = [lay_out(*tree) for tree in trees]
    states = [table[tokens][None] for tokens, *_ in laid]
    del table

    @torch.inference_mode()
    def through(layer, state, one):
        _, places, sees, _ = one
        out = layer(state, attention_mask=sees, position_ids=places, position_embeddings=turn(state, places))
        return out[0] if isinstance(out, tuple) else out

    at_once = max(1, torch.get_num_threads() // reviewer.THREADS)
    with ThreadPoolExecutor(at_once, initializer=torch.set_num_threads, initargs=(reviewer.THREADS,)) as hands:
        for number in range(model.config.num_hidden_layers):
            layer = model.layer(number)
            states = list(hands.map(lambda state, one, layer=layer: through(layer, state, one), states, laid))
            note(number)
    norm, table = model.end()
    found = []
    for state, (*_, ends) in zip(states, laid):
        last = norm(state[0, ends]) @ table.T
        both = torch.softmax(last, 1)[:, [yes, no]].sum(1)
        found.append([((one[yes] - one[no]).item(), sure.item()) for one, sure in zip(last, both)])
    return found


def questions_for(which, half, leader=None):
    """What one model is asked about a text of this half."""
    if leader is None:
        return once(which)
    return again(leader) if half == "development" else once(which) | again(leader)


def around(which, model, tokenizer):
    """What the model's own template writes before and after a question."""
    if which == LARGE:
        return reviewer.around(tokenizer, model.words)
    here = "HERE-IS-THE-QUESTION"
    whole = tokenizer.apply_chat_template([{"role": "user", "content": here}], add_generation_prompt=True, tokenize=False)
    return [tokenizer.encode(side, add_special_tokens=False) for side in whole.split(here)]


def main(words):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("which", choices=("large", "small"))
    parser.add_argument("model")
    parser.add_argument("tokenizer")
    parser.add_argument("to")
    parser.add_argument("--threads", type=int, default=32)
    parser.add_argument("--half", choices=("development", "held_out"))
    parser.add_argument("--leader", choices=list(once(LARGE)))
    args = parser.parse_args(words)
    if (args.which == LARGE) != (bool(args.half) != bool(args.leader)) or args.half == "held_out":
        raise SystemExit("score: the large model reads the development half first, and then the rest with --leader")
    torch.set_num_threads(args.threads)
    tokenizer = AutoTokenizer.from_pretrained(args.tokenizer, local_files_only=True)
    model = Large(args.model) if args.which == LARGE else Small(args.model)
    if args.which == LARGE and not reviewer.same_words(tokenizer, model.words):
        raise SystemExit("score: the two models have different words")
    before, after = around(args.which, model, tokenizer)
    rows, trees, asked = [], [], []
    for number, one in enumerate(texts()):
        if args.half in (None, one["half"]):
            questions = questions_for(args.which, one["half"], args.leader)
            rows.append(number)
            asked.append(list(questions))
            trees.append((before + tokenizer.encode(START.format(text=one["text"]), add_special_tokens=False),
                          [tokenizer.encode(question + END, add_special_tokens=False) + after
                           for question in questions.values()]))
    began, worked = time.monotonic(), time.process_time()
    found = scores(model, trees, *reviewer.answers(tokenizer),
                   lambda layer: print(f"layer {layer + 1}", file=sys.stderr, flush=True))
    result = {"model": args.which, "leader": args.leader, "rows": rows,
              "scores": [dict(zip(names, one)) for names, one in zip(asked, found)],
              "tokens": [{name: len(first) + len(branch) for name, branch in zip(names, branches)}
                         for names, (first, branches) in zip(asked, trees)],
              "parameters": model.parameters, "seconds": time.monotonic() - began,
              "processor_seconds": time.process_time() - worked, "torch": torch.__version__}
    if args.which == LARGE:
        with open(args.model, "rb") as file:
            result["model_sha256"] = hashlib.file_digest(file, "sha256").hexdigest()
    else:
        result["model_sha256"] = model.digest
    with open(args.to, "x") as file:
        json.dump(result, file)


if __name__ == "__main__":
    main(sys.argv[1:])
