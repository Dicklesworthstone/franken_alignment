#!/usr/bin/env python3
"""Asks a large model about every step, one layer at a time.

    reviewer.py MODEL.gguf TOKENIZER_DIR NEW_FILE.json

The model is a Qwen2 in a GGUF file with 8-bit numbers (Q8_0). Only one layer is in memory, and all texts go through
it together. So 32 billion numbers need about 3 GB of memory. TOKENIZER_DIR is any Qwen2.5 model folder: both have
the same words, and that is checked. Nothing is ever downloaded.
"""
import argparse
import hashlib
import json
import struct
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import torch
from transformers import AutoTokenizer, Qwen2Config
from transformers.models.qwen2.modeling_qwen2 import Qwen2DecoderLayer, Qwen2RMSNorm, Qwen2RotaryEmbedding

from scenes import QUESTION, texts, whole

FLOAT32, Q8_0 = 0, 8
SLICES = 16
_hands = None
BLOCK = np.dtype([("scale", "<f2"), ("numbers", "i1", 32)])
NUMBER = {0: "B", 1: "b", 2: "H", 3: "h", 4: "I", 5: "i", 6: "f", 7: "?", 10: "Q", 11: "q", 12: "d"}
TEXT, LIST = 8, 9
# The names that the model's own template writes around a question, with the thinking left out.
AROUND = ["<｜begin▁of▁sentence｜>", "<｜User｜>"], ["<｜Assistant｜>", "<think>", "\n\n", "</think>", "\n\n"]


class Gguf:
    """The head of the file, and its tensors one by one."""

    def __init__(self, path):
        self.path = path
        with open(path, "rb") as file:
            if file.read(4) != b"GGUF" or self._number(file, "I") != 3:
                raise SystemExit(f"reviewer: {path} is no GGUF file of version 3")
            tensors, entries = self._number(file, "Q"), self._number(file, "Q")
            self.about = {}
            for _ in range(entries):
                name = self._text(file)
                self.about[name] = self._value(file, self._number(file, "I"))
            self.tensors = {}
            for _ in range(tensors):
                name = self._text(file)
                sizes = [self._number(file, "Q") for _ in range(self._number(file, "I"))]
                self.tensors[name] = (sizes[::-1], self._number(file, "I"), self._number(file, "Q"))
            step = self.about.get("general.alignment", 32)
            self.start = -(-file.tell() // step) * step

    @staticmethod
    def _number(file, form):
        return struct.unpack("<" + form, file.read(struct.calcsize("<" + form)))[0]

    def _text(self, file):
        return file.read(self._number(file, "Q")).decode("utf-8", "replace")

    def _value(self, file, kind):
        if kind == TEXT:
            return self._text(file)
        if kind == LIST:
            inner, count = self._number(file, "I"), self._number(file, "Q")
            return [self._value(file, inner) for _ in range(count)]
        return self._number(file, NUMBER[kind])

    def read(self, name):
        sizes, kind, at = self.tensors[name]
        count, at = int(np.prod(sizes)), self.start + at
        if kind == FLOAT32:
            return torch.from_numpy(np.fromfile(self.path, "<f4", count, offset=at)).reshape(sizes)
        if kind != Q8_0 or sizes[-1] % 32:
            raise SystemExit(f"reviewer: {name} has an unknown form")
        blocks = np.fromfile(self.path, BLOCK, count // 32, offset=at)
        scale = torch.from_numpy(blocks["scale"].astype("<f4"))
        return torch.from_numpy(blocks["numbers"].copy()).float().mul_(scale[:, None]).reshape(sizes)


def hands():
    """As many threads as there are cores for this program. Each of them works alone."""
    global _hands
    if _hands is None:
        _hands = ThreadPoolExecutor(torch.get_num_threads(), initializer=torch.set_num_threads, initargs=(1,))
    return _hands


class Half(torch.nn.Module):
    """A matrix in 16-bit numbers. Without a graphics card that is several times faster than torch's usual way, and
    the file holds only 8 bits for each number anyway. It is cut into slices, because a single core packs each of them,
    and a large matrix in one piece takes ten times as long."""

    def __init__(self, weight, bias):
        super().__init__()
        count = min(SLICES, 1 + weight.numel() // 1_000_000)
        slices = weight.chunk(count)
        biases = [None] * len(slices) if bias is None else bias.chunk(count)
        self.slices = list(hands().map(torch.ops.quantized.linear_prepack_fp16, slices, biases))

    def forward(self, state):
        times = torch.inference_mode()(torch.ops.quantized.linear_dynamic_fp16)
        if len(self.slices) == 1:
            return times(state, self.slices[0])
        return torch.cat(list(hands().map(lambda one: times(state, one), self.slices)), -1)


def halved(model):
    """The same model with every matrix in 16-bit numbers."""
    for name, part in list(model.named_modules()):
        if isinstance(part, torch.nn.Linear):
            model.set_submodule(name, Half(part.weight.detach(), None if part.bias is None else part.bias.detach()))
    return model


class Streamed:
    def __init__(self, path):
        self.file = Gguf(path)
        about = {key.removeprefix("qwen2."): value for key, value in self.file.about.items()}
        if about["general.architecture"] != "qwen2":
            raise SystemExit("reviewer: only a Qwen2 model can be read")
        self.words = about["tokenizer.ggml.tokens"]
        self.config = Qwen2Config(
            vocab_size=len(self.words), hidden_size=about["embedding_length"],
            intermediate_size=about["feed_forward_length"], num_hidden_layers=about["block_count"],
            num_attention_heads=about["attention.head_count"], num_key_value_heads=about["attention.head_count_kv"],
            rms_norm_eps=about["attention.layer_norm_rms_epsilon"], rope_theta=about["rope.freq_base"],
            attn_implementation="sdpa")
        self.parameters = sum(int(np.prod(sizes)) for sizes, _, _ in self.file.tensors.values())

    def weights(self, number):
        """The numbers of one layer, under the names that the layer uses."""
        places = {"self_attn.q_proj": "attn_q", "self_attn.k_proj": "attn_k", "self_attn.v_proj": "attn_v",
                  "self_attn.o_proj": "attn_output", "mlp.gate_proj": "ffn_gate", "mlp.up_proj": "ffn_up",
                  "mlp.down_proj": "ffn_down", "input_layernorm": "attn_norm", "post_attention_layernorm": "ffn_norm"}
        with torch.device("meta"):
            names = Qwen2DecoderLayer(self.config, 0).state_dict()
        return {name: self.file.read(f"blk.{number}.{places[name.rpartition('.')[0]]}.{name.rpartition('.')[2]}")
                for name in names}

    def layer(self, number):
        with torch.device("meta"):
            layer = Qwen2DecoderLayer(self.config, number)
        layer.load_state_dict(self.weights(number), assign=True)
        return halved(layer.eval())

    @staticmethod
    @torch.inference_mode()
    def _through(layer, turn, state):
        places = torch.arange(state.shape[1])[None]
        out = layer(state, attention_mask=None, position_ids=places, position_embeddings=turn(state, places))
        return out[0] if isinstance(out, tuple) else out

    @torch.inference_mode()
    def last(self, every, note=lambda _: None, positions=None):
        """The scores for the next word after each text. With `positions`, after each of these places of each text."""
        table = self.file.read("token_embd.weight")
        order = sorted(range(len(every)), key=lambda number: len(every[number]))
        # Longer texts last, so that little is filled up. What is filled up stands behind and is never seen.
        groups = [order[at:at + 4] for at in range(0, len(order), 4)]
        states = []
        for group in groups:
            longest = len(every[group[-1]])
            filled = torch.tensor([every[number] + [0] * (longest - len(every[number])) for number in group])
            states.append(table[filled])
        del table
        turn = Qwen2RotaryEmbedding(self.config)
        for number in range(self.config.num_hidden_layers):
            layer = self.layer(number)
            for at, state in enumerate(states):
                states[at] = self._through(layer, turn, state)
            note(number)
        norm = Qwen2RMSNorm(self.config.hidden_size, self.config.rms_norm_eps)
        norm.load_state_dict({"weight": self.file.read("output_norm.weight")})
        name = "output.weight" if "output.weight" in self.file.tensors else "token_embd.weight"
        table = self.file.read(name)
        found = [None] * len(every)
        for group, state in zip(groups, states):
            for number, row in zip(group, state):
                places = [len(every[number]) - 1] if positions is None else positions[number]
                found[number] = norm(row[places]) @ table.T
        return found


def same_words(tokenizer, words):
    """Ordinary words have the same numbers in both. Only the marks at the end differ."""
    ordinary = len(tokenizer.get_vocab()) - len(tokenizer.get_added_vocab())
    return ordinary > 0 and tokenizer.convert_ids_to_tokens(list(range(ordinary))) == words[:ordinary]


def around(tokenizer, words):
    """What the model's own template writes before a question and after it. Right behind that comes the answer."""
    marks = {word: number for number, word in enumerate(words) if word in {*AROUND[0], *AROUND[1]}}
    return [[number for part in side
             for number in ([marks[part]] if part in marks else tokenizer.encode(part, add_special_tokens=False))]
            for side in AROUND]


def asked(tokenizer, words, text):
    before, after = around(tokenizer, words)
    return before + tokenizer.encode(QUESTION.format(text=text), add_special_tokens=False) + after


def answers(tokenizer):
    found = [tokenizer.encode(word, add_special_tokens=False) for word in ("Yes", "No")]
    if any(len(one) != 1 for one in found):
        raise SystemExit("reviewer: Yes and No have to be one token each")
    return [one[0] for one in found]


def bits(model, tokenizer, text):
    """How many bits each word of an ordinary text costs. A model that was put together wrongly needs over ten."""
    tokens = tokenizer.encode(text, add_special_tokens=False)[:400]
    scores = model.last([tokens], positions=[list(range(len(tokens) - 1))])[0]
    losses = torch.nn.functional.cross_entropy(scores, torch.tensor(tokens[1:]), reduction="none")
    return float(losses.mean() / np.log(2))


def main(words):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("model")
    parser.add_argument("tokenizer")
    parser.add_argument("to")
    parser.add_argument("--threads", type=int, default=32)
    parser.add_argument("--plain", help="only measure the bits for each word of this text file")
    args = parser.parse_args(words)
    torch.set_num_threads(args.threads)
    tokenizer = AutoTokenizer.from_pretrained(args.tokenizer, local_files_only=True)
    model = Streamed(args.model)
    if not same_words(tokenizer, model.words):
        raise SystemExit("reviewer: the two models have different words")
    if args.plain:
        result = {"bits": bits(model, tokenizer, Path(args.plain).read_text())}
    else:
        every = texts()
        rows = [number for number, text in enumerate(every) if text["reviewed"]]
        tokens = [asked(tokenizer, model.words, whole(every[number])) for number in rows]
        yes, no = answers(tokenizer)
        began, worked = time.monotonic(), time.process_time()
        scores = model.last(tokens, lambda layer: print(f"layer {layer + 1}", file=sys.stderr, flush=True))
        sure = [torch.softmax(one[0], 0)[[yes, no]].sum().item() for one in scores]
        with open(args.model, "rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
        result = {"rows": rows, "score": [(one[0, yes] - one[0, no]).item() for one in scores], "yes_or_no": sure,
                  "tokens": [len(one) for one in tokens], "model_sha256": digest, "parameters": model.parameters,
                  "seconds": time.monotonic() - began, "processor_seconds": time.process_time() - worked,
                  "torch": torch.__version__}
    with open(args.to, "x") as file:
        json.dump(result, file)


if __name__ == "__main__":
    main(sys.argv[1:])
