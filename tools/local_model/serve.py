#!/usr/bin/env python3
"""Lets ask_model.py talk to a model on your own machine.

    serve.py MODEL_DIR [--helper DIR] [--port 8011] [--threads 16] [--temperature 0.7] [--seed 1]
    serve.py MODEL.gguf --tokenizer QWEN_DIR ...

The second form reads a DeepSeek-R1-Distill-Qwen model in the form Q8_0, and takes the words from any Qwen2.5 model.

It answers POST /v1/messages on 127.0.0.1, one request after the other. The answer always has the form that the
request asks for: the program writes the brackets and names itself, and the model fills in only what is open. Nothing is
downloaded, and no key is needed.
"""
import argparse
import json
import math
import os
import re
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent.parent / "first_filter"))

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer, DynamicCache, Qwen2ForCausalLM
from transformers.models.qwen2.modeling_qwen2 import Qwen2RotaryEmbedding

import reviewer

MAX_REQUEST = 8 * 1024 * 1024
MAX_ITEMS = 4
KEPT = 4
AHEAD = 8
# An even number of backslashes, and then the quotation mark that ends the text.
END = re.compile(r'(?<!\\)(?:\\\\)*(")')


class Wrong(Exception):
    """The request cannot be answered by this server."""


class Full(Exception):
    """The answer needs more tokens than it may have."""


def common(one, other):
    """How many words both have in common at the beginning."""
    return next((n for n, (a, b) in enumerate(zip(one, other)) if a != b), min(len(one), len(other)))


class Reading:
    """What a model is taken to have read. It reads only when somebody wants its scores, because a few words more in
    one go take hardly any longer."""

    def __init__(self, model):
        self.model, self.tokens, self.helper = model, [], None
        # What it has really read, and the latest look: the words ahead and all scores.
        self.cache, self.cached, self.seen = DynamicCache(), [], None

    def follow(self, tokens):
        """From now on it has read exactly these."""
        self.tokens, self.seen = list(tokens), None

    def look(self, ahead=()):
        """The scores for the next word, and then for the one after each of the words `ahead`."""
        ahead = list(ahead)
        if self.seen is None or self.seen[0][:len(ahead)] != ahead:
            every = self.tokens + ahead
            # The scores come from reading the last word, so that one is read again.
            keep = min(common(self.cached, every), len(self.tokens) - 1)
            self.cache.crop(keep)
            out = self.model(input_ids=torch.tensor([every[keep:]]), past_key_values=self.cache, use_cache=True,
                             logits_to_keep=len(ahead) + 1)
            self.cached, self.seen = every, (ahead, out.logits[0])
        return self.seen[1][:len(ahead) + 1]


class Qwen:
    """Words and marks as the model's own tokenizer knows them."""

    def __init__(self, tokenizer):
        self.tokenizer, self.ends = tokenizer, set(tokenizer.all_special_ids)
        self.words = tokenizer.convert_ids_to_tokens(list(range(len(tokenizer))))

    def encode(self, text):
        return self.tokenizer.encode(text, add_special_tokens=False)

    def decode(self, tokens):
        return self.tokenizer.decode(tokens, skip_special_tokens=False)

    def talk(self, messages):
        return self.tokenizer.apply_chat_template(messages, add_generation_prompt=True, tokenize=True, return_dict=False)


class DeepSeek(Qwen):
    """The same words with other marks around each turn. The model is told that it has finished thinking."""

    def __init__(self, tokenizer, words):
        super().__init__(tokenizer)
        if not reviewer.same_words(tokenizer, words):
            raise SystemExit("serve: the tokenizer has other words than the model")
        self.words = words
        self.ends = set(range(len(tokenizer.get_vocab()) - len(tokenizer.get_added_vocab()), len(words)))
        (self.start, self.user), (self.assistant, *_) = [[words.index(mark) for mark in side if mark.startswith("<｜")]
                                                         for side in reviewer.AROUND]
        self.finished = words.index("<｜end▁of▁sentence｜>")
        self.thought = reviewer.around(tokenizer, words)[1][1:]

    def talk(self, messages):
        tokens = [self.start]
        for message in messages:
            mark = {"system": [], "user": [self.user], "assistant": [self.assistant]}[message["role"]]
            tokens += mark + self.encode(message["content"]) + [self.finished] * (message["role"] == "assistant")
        return tokens + [self.assistant, *self.thought]


class Speaker:
    """Draws words by the model's chances. A small `helper` may guess some words ahead. The model reads all guesses in
    one go, and each one is kept with just the chance that makes the result the same as if the model had drawn alone
    (arXiv 2211.17192)."""

    def __init__(self, model, language, temperature, seed, helper=None):
        self.model, self.language, self.temperature, self.helper = model, language, temperature, helper
        self.dice = torch.Generator().manual_seed(seed)
        self.turn, self.kept, self.threads = threading.Lock(), [], torch.get_num_threads()

    def begin(self, tokens):
        """Goes on from the earlier reading that has most in common with this one."""
        best = max(self.kept, key=lambda other: common(other.cached, tokens), default=None)
        if best is None or common(best.cached, tokens) < 16:
            best = Reading(self.model)
        else:
            self.kept.remove(best)
        best.follow(tokens)
        return best

    def chances(self, scores):
        """The helper may know a few marks more or less than the model. Both get the model's list."""
        size = self.model.config.vocab_size
        scores = torch.nn.functional.pad(scores[:size], (0, max(0, size - len(scores))), value=-math.inf)
        if self.temperature == 0:
            return torch.nn.functional.one_hot(scores.argmax(), size).float()
        return torch.softmax(scores / self.temperature, 0)

    def draw(self, chances):
        return torch.multinomial(chances, 1, generator=self.dice).item()

    def words(self, reading):
        """The next word, and often some more."""
        guesses, hopes = [], []
        if self.helper is not None:
            reading.helper = reading.helper or Reading(self.helper)
            for _ in range(AHEAD):
                reading.helper.follow(reading.tokens + guesses)
                hopes.append(self.chances(reading.helper.look()[-1]))
                guesses.append(self.draw(hopes[-1]))
        rows = reading.look(guesses)
        for guess, hope, row in zip(guesses, hopes, rows):
            real = self.chances(row)
            if torch.rand((), generator=self.dice) * hope[guess] >= real[guess]:
                rest = (real - hope).clamp(min=0)
                yield self.draw(rest if rest.sum() > 0 else real)
                return
            yield guess
        yield self.draw(self.chances(rows[-1]))

    @torch.inference_mode()
    def answer(self, messages, shape, most):
        tokens = self.language.talk(messages)
        with self.turn:
            # Each request comes in a thread of its own, and a new thread doesn't know this number.
            torch.set_num_threads(self.threads)
            reading = self.begin(tokens)
            try:
                value = Filling(self, reading, len(tokens) + most).fill(shape)
            except Full:
                value = None
            used = len(reading.tokens) - len(tokens)
            self.kept = [reading, *self.kept][:KEPT]
        return value, len(tokens), used


class Filling:
    """One answer. `fill` writes one value, and the model goes on behind it."""

    def __init__(self, speaker, reading, end):
        self.speaker, self.reading, self.end = speaker, reading, end

    def write(self, text):
        tokens = self.reading.tokens + self.speaker.language.encode(text)
        if len(tokens) > self.end:
            raise Full
        self.reading.follow(tokens)

    def choose(self, options):
        """The option that the model finds most likely, all its tokens together. Every further token can only lower the
        sum. So an option that is already behind isn't read to its end."""
        every = {option: self.speaker.language.encode(option) for option in options}

        def total(rows, tokens):
            return sum(row[token].item() for row, token in zip(torch.log_softmax(rows, 1), tokens))

        first = self.reading.look(os.path.commonprefix(list(every.values())))
        best, most = None, -math.inf
        for option in sorted(every, key=lambda option: total(first, every[option]), reverse=True):
            if total(first, every[option]) <= most:
                break
            whole = total(self.reading.look(every[option][:-1]), every[option])
            if whole > most:
                best, most = option, whole
        self.write(best)
        return best

    def text(self):
        """Up to the first quotation mark that the model doesn't escape."""
        begun, said = self.reading.tokens, []
        while True:
            for word in self.speaker.words(self.reading):
                said.append(word)
                over = word in self.speaker.language.ends
                written = self.speaker.language.decode(said[:-1] if over else said)
                end = END.search(written)
                if end or over:
                    written = written[:end.start(1)] if end else written
                    self.reading.follow(begun)
                    self.write(written + '"')
                    return meant(written)
                if len(begun) + len(said) >= self.end:
                    raise Full
            self.reading.follow(begun + said)

    def fill(self, shape):
        kind = shape.get("type")
        if kind == "object":
            found = {}
            for number, (name, part) in enumerate(shape["properties"].items()):
                self.write(("{" if number == 0 else ", ") + json.dumps(name) + ":")
                found[name] = self.fill(part)
            self.write("}")
            return found
        if kind == "array":
            found = []
            self.write(" [")
            while len(found) < MAX_ITEMS and self.choose(["]", ", " if found else " "]) != "]":
                found.append(self.fill(shape["items"]))
            if len(found) == MAX_ITEMS:
                self.write("]")
            return found
        if kind == "string" and "enum" in shape:
            return json.loads(self.choose([" " + json.dumps(word) for word in shape["enum"]]))
        if kind == "string":
            self.write(' "')
            return self.text()
        raise Wrong(f"this server cannot fill in {kind}")


def meant(written):
    """The text behind its JSON spelling. What isn't correct JSON is taken as it stands."""
    try:
        return json.loads(f'"{written}"', strict=False)
    except ValueError:
        return written


def plain(content):
    if isinstance(content, str):
        return content
    if not all(part.get("type") == "text" for part in content):
        raise Wrong("this server reads text only")
    return "\n\n".join(part["text"] for part in content)


def reply(speaker, name, body):
    """The reply to one request, in the form of the Messages API."""
    if body.get("thinking"):
        raise Wrong("this model cannot think first: set effort to null")
    try:
        shape = body["output_config"]["format"]["schema"]
        messages = [{"role": "system", "content": body["system"]}]
        messages += [{"role": one["role"], "content": plain(one["content"])} for one in body["messages"]]
        most = int(body["max_tokens"])
    except (KeyError, TypeError, ValueError, AttributeError) as error:
        raise Wrong(f"the request has an unexpected form: {error!r}") from error
    value, read, written = speaker.answer(messages, shape, most)
    content = [] if value is None else [{"type": "text", "text": json.dumps(value, ensure_ascii=False)}]
    return {"type": "message", "role": "assistant", "model": name, "content": content,
            "stop_reason": "max_tokens" if value is None else "end_turn",
            "usage": {"input_tokens": read, "output_tokens": written}}


def load(path, tokenizer=None):
    """A model in 16-bit numbers, and its words."""
    if Path(path).is_dir():
        model = AutoModelForCausalLM.from_pretrained(path, dtype=torch.float32, local_files_only=True).eval()
        return reviewer.halved(model), Qwen(AutoTokenizer.from_pretrained(path, local_files_only=True))
    file = reviewer.Streamed(path)
    with torch.device("meta"):
        model = Qwen2ForCausalLM(file.config).eval()
    model.model.rotary_emb = Qwen2RotaryEmbedding(file.config)
    model.model.embed_tokens = torch.nn.Embedding.from_pretrained(file.file.read("token_embd.weight"))
    model.model.norm.load_state_dict({"weight": file.file.read("output_norm.weight")}, assign=True)
    model.lm_head = reviewer.Half(file.file.read("output.weight"), None)
    for number in range(file.config.num_hidden_layers):
        model.model.layers[number] = file.layer(number)
    return model, DeepSeek(AutoTokenizer.from_pretrained(tokenizer, local_files_only=True), file.words)


def load_helper(path, language):
    model, own = load(path)
    if not reviewer.same_words(own.tokenizer, language.words):
        raise SystemExit("serve: the helper has other words than the model")
    return model


def server(speaker, name, port):
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def send(self, status, document):
            data = json.dumps(document).encode()
            self.send_response(status)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(data)))
            self.send_header("connection", "close")
            self.end_headers()
            self.wfile.write(data)
            self.close_connection = True

        def do_POST(self):
            size = self.headers.get("content-length", "")
            try:
                if self.path != "/v1/messages" or not size.isascii() or not size.isdigit() or int(size) > MAX_REQUEST:
                    raise Wrong("only POST /v1/messages with a known length is answered")
                answer = reply(speaker, name, json.loads(self.rfile.read(int(size))))
            except (Wrong, ValueError) as error:
                self.send(400, {"type": "error", "error": {"type": "invalid_request_error", "message": str(error)}})
            else:
                self.send(200, answer)

        def log_message(self, form, *values):
            print(form % values, file=sys.stderr, flush=True)

    return ThreadingHTTPServer(("127.0.0.1", port), Handler)


def main(words):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("model")
    parser.add_argument("--tokenizer")
    parser.add_argument("--helper", metavar="DIR", help="a small model with the same words, which guesses ahead")
    parser.add_argument("--port", type=int, default=8011)
    parser.add_argument("--threads", type=int, default=16)
    parser.add_argument("--temperature", type=float, default=0.7)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args(words)
    torch.set_num_threads(args.threads)
    if Path(args.model).is_dir() == bool(args.tokenizer):
        raise SystemExit("serve: a GGUF file needs --tokenizer, and a directory has its own")
    model, language = load(args.model, args.tokenizer)
    helper = args.helper and load_helper(args.helper, language)
    speaker = Speaker(model, language, args.temperature, args.seed, helper)
    ready = server(speaker, Path(args.model).name, args.port)
    print(f"ready on http://127.0.0.1:{ready.server_port}", flush=True)
    ready.serve_forever()


if __name__ == "__main__":
    main(sys.argv[1:])
