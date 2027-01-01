#!/usr/bin/env python3
"""Takes the key and value states out of a language model, and lets it go on from a copy.

This stays outside the product: it needs torch and transformers, and nothing in crates/ uses it.
It reads a model folder that is already on this machine. Nothing is ever downloaded.

    model_states.py cut   MODEL_DIR FIT MEASURED LENGTH TEXTS_JSON --fit-from FILE... --measured-from FILE...
    model_states.py take  MODEL_DIR TEXTS_JSON NEW_DIR --identity TENANT,MODEL,GENERATION --most-bytes N
    model_states.py go-on MODEL_DIR STATES_DIR COPY_DIR... --words 64
"""
import argparse
import hashlib
import json
import math
import os
import struct
import sys
from pathlib import Path

os.environ["HF_HUB_OFFLINE"] = "1"
os.environ["TRANSFORMERS_OFFLINE"] = "1"

import torch
import transformers
from transformers import AutoModelForCausalLM, AutoTokenizer, DynamicCache

transformers.utils.logging.disable_progress_bar()

SCHEMA = "fa.model-states/1"
IMAGE_HEADER = 156
# So many texts of the same length go through the model together.
BATCH = 40
MODEL_HEADER = 28


def stop(message):
    raise SystemExit(f"model_states: {message}")


def load(folder):
    """The model in 32-bit numbers, and the digest of everything that decides what it says."""
    folder = Path(folder)
    if not (folder / "config.json").is_file():
        stop(f"{folder} holds no config.json")
    digest = hashlib.sha256()
    weights = sorted(folder.glob("*.safetensors"))
    if not weights:
        stop(f"{folder} holds no .safetensors file")
    for path in [folder / "config.json", *weights]:
        with open(path, "rb") as file:
            digest.update(hashlib.file_digest(file, "sha256").digest())
    model = AutoModelForCausalLM.from_pretrained(folder, dtype=torch.float32, local_files_only=True)
    return model.eval(), digest.hexdigest()


def pairs(cache, tokens):
    """Keys and values of every layer. A layer that keeps something else is refused."""
    found = [(getattr(layer, "keys", None), getattr(layer, "values", None)) for layer in cache.layers]
    for number, both in enumerate(found, 1):
        if any(part is None or part.dim() != 4 or part.shape[2] != tokens for part in both):
            stop(f"layer {number} does not keep one key and one value for every token")
    return found


def texts_from(path):
    texts = json.loads(Path(path).read_bytes())
    if not isinstance(texts, dict) or set(texts) != {"fit", "measured"}:
        stop('the texts are {"fit":[[token, ...], ...], "measured":[[token, ...], ...]}')
    every = texts["fit"] + texts["measured"]
    for text in every:
        if len(text) < 2 or not all(type(token) is int and token >= 0 for token in text):
            stop("a text is a list of at least two token numbers")
    if len({tuple(text) for text in every}) != len(every):
        stop("the same text is there twice")
    return texts


def cut(args):
    """Pieces of the files at equal distances. None of them share a word."""
    tokenizer = AutoTokenizer.from_pretrained(args.model, local_files_only=True)

    def pieces(files, count):
        every = "\n\n".join(Path(file).read_text(encoding="utf-8") for file in files)
        tokens = tokenizer(every, add_special_tokens=False)["input_ids"]
        apart = len(tokens) // count if count else 0
        if count and apart < args.length:
            stop(f"{len(tokens)} tokens are too few for {count} pieces")
        return [tokens[apart * n:apart * n + args.length] for n in range(count)]

    texts = {"fit": pieces(args.fit_from, args.fit), "measured": pieces(args.measured_from, args.measured)}
    with open(args.to, "x") as file:
        json.dump(texts, file)


def batches(texts, length):
    """Texts of the same length together, never more than `BATCH`."""
    groups = {}
    for text in texts:
        groups.setdefault(length(text), []).append(text)
    return [group[at:at + BATCH] for group in groups.values() for at in range(0, len(group), BATCH)]


def contract(identity, tap, heads, channels):
    # Layout 1, 32-bit numbers, little end first.
    return struct.pack(">5Q", *identity, tap, 1) + bytes([0, 0]) + struct.pack(">2I", heads, channels)


def states_file(identity, stream, query_heads, layers):
    """One text in the format of `ModelKvImage`. Layer n has taps 2n-1 (keys) and 2n (values)."""
    _, heads, tokens, channels = layers[0][0].shape
    head = b"FAMKVIM\x01" + struct.pack(">2QI", 1, 1, len(layers))
    body = []
    for number, (keys, values) in enumerate(layers, 1):
        if keys.shape != (1, heads, tokens, channels) or values.shape != keys.shape:
            stop(f"layer {number} has another shape than the first one")
        # Batch, text, first position, first number in the sequence, number of pieces.
        header = b"FAKVIMG\x01" + struct.pack(">I5Q", tokens, 0, stream, 0, 1, 1)
        for tap in (2 * number - 1, 2 * number):
            header += contract(identity, tap, heads, channels)
        header += struct.pack(">I", query_heads)
        assert len(header) == IMAGE_HEADER
        head += struct.pack(">Q", number) + header
        # Token after token: all heads of its key, then all heads of its value.
        states = torch.stack([keys[0], values[0]]).permute(2, 0, 1, 3)
        if not torch.isfinite(states).all():
            stop(f"layer {number} holds a number that is not finite")
        body.append(states.contiguous().numpy().astype("<f4").tobytes())
    return head + b"".join(body)


def planned_bytes(config, texts):
    """What the files will take. In memory the states of up to `BATCH` texts take as much again."""
    heads = config.num_key_value_heads
    channels = getattr(config, "head_dim", None) or config.hidden_size // config.num_attention_heads
    layers = config.num_hidden_layers
    header = MODEL_HEADER + layers * (8 + IMAGE_HEADER)
    return sum(header + (len(text) - 1) * layers * 2 * heads * channels * 4 for text in texts)


@torch.inference_mode()
def take(args):
    identity = [int(part) for part in args.identity.split(",")]
    if len(identity) != 3 or min(identity) < 1:
        stop("--identity holds three whole numbers above 0")
    texts = texts_from(args.texts)
    model, digest = load(args.model)
    config = model.config
    every = texts["fit"] + texts["measured"]
    if max(max(text) for text in every) >= config.vocab_size:
        stop("a token number is outside the vocabulary")
    if max(len(text) for text in every) > config.max_position_embeddings:
        stop("a text is longer than the model allows")
    planned = planned_bytes(config, every)
    print(json.dumps({"kind": "planned", "texts": len(every), "bytes": planned}), flush=True)
    if planned > args.most_bytes:
        stop(f"the files would take {planned} bytes, and {args.most_bytes} are allowed")
    folder = Path(args.to)
    folder.mkdir()
    fit = len(texts["fit"])
    entries = {}
    written = 0
    for group in batches(list(enumerate(every, 1)), lambda numbered: len(numbered[1])):
        # The last token stays out. The model goes on with it, and every word after it
        # has to come from the stored states.
        before = [text[:-1] for _, text in group]
        cache = DynamicCache()
        model(input_ids=torch.tensor(before), past_key_values=cache)
        layers = pairs(cache, len(before[0]))
        for row, (stream, _) in enumerate(group):
            one = [(keys[row:row + 1], values[row:row + 1]) for keys, values in layers]
            data = states_file(identity, stream, config.num_attention_heads, one)
            with open(folder / f"{stream}.states", "xb") as file:
                file.write(data)
            written += len(data)
            entries[stream] = {"file": f"{stream}.states", "stream": stream, "tokens": before[row]}
    entries = [entries[stream] for stream in range(1, len(every) + 1)]
    if written != planned:
        stop(f"{written} bytes were written, and {planned} were planned")
    _, heads, _, channels = layers[0][0].shape
    names = ("tenant", "model", "model_generation")
    shape = {"layers": len(layers), "query_heads": config.num_attention_heads, "heads": heads, "channels": channels}
    manifest = {"schema": SCHEMA, "model": dict(zip(names, identity)) | shape,
                "fit": entries[:fit], "measured": entries[fit:]}
    with open(folder / "manifest.json", "x") as file:
        json.dump(manifest, file)
    source = {
        "model_sha256": digest,
        "torch": torch.__version__,
        "transformers": transformers.__version__,
        "last_tokens": {str(stream): text[-1] for stream, text in enumerate(every, 1)},
    }
    with open(folder / "source.json", "x") as file:
        json.dump(source, file, indent=1)
    print(json.dumps({"kind": "taken", "texts": len(every), "bytes": written, "model_sha256": digest}))


def copied(folder, texts, shape):
    """What `model_states_from_files copy` wrote: for each layer all keys, then all values."""
    layers, heads, channels = shape["layers"], shape["heads"], shape["channels"]
    tokens = len(texts[0]["tokens"])
    size = layers * 2 * tokens * heads * channels * 4
    every = []
    for text in texts:
        path = Path(folder) / f"{text['stream']}.f32"
        data = path.read_bytes()
        if len(data) != size:
            stop(f"{path} holds {len(data)} bytes instead of {size}")
        every.append(torch.frombuffer(bytearray(data), dtype=torch.float32))
    states = torch.stack(every).view(len(texts), layers, 2, tokens, heads, channels)
    return [states[:, layer].transpose(3, 2).unbind(1) for layer in range(layers)]


def cache_of(states):
    """A cache that has seen no text, only these states."""
    cache = DynamicCache()
    for number, (keys, values) in enumerate(states):
        cache.update(keys.contiguous(), values.contiguous(), number)
    return cache


def likeliest(model, cache, last, words):
    """The next words, one after the other, and always the likeliest."""
    found = [last]
    for _ in range(words):
        scores = model(input_ids=found[-1][:, None], past_key_values=cache).logits[:, -1]
        found.append(scores.argmax(-1))
    return torch.stack(found, 1)


def scores_of(model, cache, words):
    """The scores before every one of these words. If the likeliest is always the word that
    follows, then the model writes exactly these words when it goes on alone."""
    return model(input_ids=words[:, :-1], past_key_values=cache).logits


def compare(words, own, scores):
    """`same_words` ends at the first other word: from there on the two texts would be
    different. `agree` counts on, each time from the same words before."""
    rows = []
    for wanted, before, after in zip(words[:, 1:], own, scores):
        agree = after.argmax(-1) == wanted
        known, guess = (torch.log_softmax(part.double(), -1) for part in (before, after))
        rows.append({
            "same_words": int(agree.long().cumprod(0).sum()),
            "agree": int(agree.sum()),
            "lost_bits": float((known.exp() * (known - guess)).sum(-1).mean() / math.log(2)),
            "largest_score_gap": float((before - after).abs().max()),
        })
    return rows


def total(rows, words):
    """The interval is from drawing whole texts again, because words of one text belong together."""
    shares = torch.tensor([row["agree"] / words for row in rows], dtype=torch.float64)
    draw = torch.randint(len(rows), (10_000, len(rows)), generator=torch.Generator().manual_seed(1))
    low, high = torch.quantile(shares[draw].mean(1), torch.tensor([0.025, 0.975], dtype=torch.float64)).tolist()
    return {
        "texts": len(rows),
        "texts_with_the_same_words": sum(row["same_words"] == words for row in rows),
        "agree": shares.mean().item(),
        "agree_interval": [low, high],
        "lost_bits": sum(row["lost_bits"] for row in rows) / len(rows),
        "largest_score_gap": max(row["largest_score_gap"] for row in rows),
    }


@torch.inference_mode()
def go_on(args):
    states = Path(args.states)
    manifest = json.loads((states / "manifest.json").read_bytes())
    source = json.loads((states / "source.json").read_bytes())
    if manifest["schema"] != SCHEMA:
        stop(f"the schema is {SCHEMA}")
    model, digest = load(args.model)
    if digest != source["model_sha256"]:
        stop("the states come from another model")
    shape, texts = manifest["model"], manifest["measured"]
    room = model.config.max_position_embeddings - args.words
    if max(len(text["tokens"]) for text in texts) > room:
        stop(f"with {args.words} more words a text becomes longer than the model allows")
    found = {copy: [] for copy in [*args.copies, "states of another text"]}

    def note(copy, group, rows):
        for text, row in zip(group, rows):
            row = {"kind": "text", "copy": Path(copy).name, "stream": text["stream"], "words": args.words, **row}
            found[copy].append(row)
            print(json.dumps(row), flush=True)

    for group in batches(texts, lambda text: len(text["tokens"])):
        last = torch.tensor([source["last_tokens"][str(text["stream"])] for text in group])
        # The model itself, from the words alone.
        cache = DynamicCache()
        model(input_ids=torch.tensor([text["tokens"] for text in group]), past_key_values=cache)
        states = [(keys.clone(), values.clone()) for keys, values in pairs(cache, len(group[0]["tokens"]))]
        words = likeliest(model, cache, last, args.words)
        own = scores_of(model, cache_of(states), words)
        # Two words with nearly the same score can change places when the model reads all words
        # in one piece. Such a word would count against every copy, so it has to be known.
        other_words = int((own.argmax(-1) != words[:, 1:]).sum())
        print(json.dumps({"kind": "own", "texts": len(group), "other_words_in_one_piece": other_words}), flush=True)
        for copy in args.copies:
            small = cache_of(copied(copy, group, shape))
            note(copy, group, compare(words, own, scores_of(model, small, words)))
        # How much depends on the states at all: every text gets those of the next one.
        if len(group) > 1:
            other = cache_of([(keys.roll(1, 0), values.roll(1, 0)) for keys, values in states])
            note("states of another text", group, compare(words, own, scores_of(model, other, words)))
    for copy, rows in found.items():
        if rows:
            print(json.dumps({"kind": "total", "copy": Path(copy).name, **total(rows, args.words)}), flush=True)


def main(words):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--threads", type=int, default=8)
    parts = parser.add_subparsers(required=True)
    part = parts.add_parser("cut", help="cut texts out of files")
    part.add_argument("model")
    part.add_argument("fit", type=int)
    part.add_argument("measured", type=int)
    part.add_argument("length", type=int)
    part.add_argument("to")
    part.add_argument("--fit-from", nargs="+", default=[])
    part.add_argument("--measured-from", nargs="+", required=True)
    part.set_defaults(run=cut)
    part = parts.add_parser("take", help="write the states of every text into a new folder")
    part.add_argument("model")
    part.add_argument("texts")
    part.add_argument("to")
    part.add_argument("--identity", required=True)
    part.add_argument("--most-bytes", type=int, required=True)
    part.set_defaults(run=take)
    part = parts.add_parser("go-on", help="let a fresh model go on from a copy of the states")
    part.add_argument("model")
    part.add_argument("states")
    part.add_argument("copies", nargs="+")
    part.add_argument("--words", type=int, default=64)
    part.set_defaults(run=go_on)
    args = parser.parse_args(words)
    torch.set_num_threads(args.threads)
    args.run(args)


if __name__ == "__main__":
    main(sys.argv[1:])
