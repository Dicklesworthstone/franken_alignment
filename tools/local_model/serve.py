#!/usr/bin/env python3
"""Lets ask_model.py talk to a model on your own machine.

    serve.py MODEL_DIR [--port 8011] [--threads 16] [--temperature 0.7] [--seed 1]
    serve.py MODEL.gguf --tokenizer QWEN_DIR ...

The second form reads a DeepSeek-R1-Distill-Qwen model in the form Q8_0, and takes the words from any Qwen2.5 model.

It answers POST /v1/messages on 127.0.0.1, one request after the other. The answer always has the form that the
request asks for: the program writes the brackets and names itself, and the model fills in only what is open. Nothing is
downloaded, and no key is needed.
"""
import argparse
import json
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
# An even number of backslashes, and then the quotation mark that ends the text.
END = re.compile(r'(?<!\\)(?:\\\\)*(")')


class Wrong(Exception):
    """The request cannot be answered by this server."""


class Full(Exception):
    """The answer needs more tokens than it may have."""


class Reading:
    """What the model has read so far. It can be taken back to an earlier length."""

    def __init__(self, model, tokens, cache):
        self.model, self.tokens, self.cache = model, tokens, cache
        self.scores = None

    def read(self, tokens):
        if tokens:
            out = self.model(input_ids=torch.tensor([tokens]), past_key_values=self.cache, use_cache=True, logits_to_keep=1)
            self.tokens, self.cache, self.scores = self.tokens + tokens, out.past_key_values, out.logits[0, -1]

    def back_to(self, length):
        self.cache.crop(length)
        self.tokens = self.tokens[:length]
        self.scores = None


class Qwen:
    """Words and marks as the model's own tokenizer knows them."""

    def __init__(self, tokenizer):
        self.tokenizer, self.ends = tokenizer, set(tokenizer.all_special_ids)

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
    def __init__(self, model, language, temperature, seed):
        self.model, self.language, self.temperature = model, language, temperature
        self.dice = torch.Generator().manual_seed(seed)
        self.turn, self.kept = threading.Lock(), []

    def begin(self, tokens):
        """Goes on from the earlier reading that has most in common with this one."""
        common = lambda other: next((n for n, (a, b) in enumerate(zip(other.tokens, tokens)) if a != b),
                                    min(len(other.tokens), len(tokens)))
        best = max(self.kept, key=common, default=None)
        if best is None or common(best) < 16:
            reading = Reading(self.model, [], DynamicCache())
        else:
            self.kept.remove(best)
            reading = best
            # The last token is always read again, because its scores are needed.
            reading.back_to(min(common(reading), len(tokens) - 1))
        reading.read(tokens[len(reading.tokens):])
        return reading

    @torch.inference_mode()
    def answer(self, messages, shape, most):
        tokens = self.language.talk(messages)
        with self.turn:
            reading = self.begin(tokens)
            try:
                value = Filling(self, reading, len(tokens) + most).fill(shape)
            except Full:
                value = None
            used = len(reading.tokens) - len(tokens)
            self.kept = [reading, *self.kept][:KEPT]
        return value, len(tokens), used


class Filling:
    """One answer. `fill` writes one value, and the model has read all of it afterwards."""

    def __init__(self, speaker, reading, end):
        self.speaker, self.reading, self.end = speaker, reading, end

    def write(self, text):
        tokens = self.speaker.language.encode(text)
        if len(self.reading.tokens) + len(tokens) > self.end:
            raise Full
        self.reading.read(tokens)

    def choose(self, options):
        """The option that the model finds most likely, all its tokens together."""
        here, found = len(self.reading.tokens), []
        first = torch.log_softmax(self.reading.scores, 0)
        for option in options:
            tokens, sure = self.speaker.language.encode(option), first
            total = 0.0
            for token in tokens:
                total += sure[token].item()
                self.reading.read([token])
                sure = torch.log_softmax(self.reading.scores, 0)
            self.reading.back_to(here)
            found.append(total)
        best = options[found.index(max(found))]
        self.write(best)
        return best

    def text(self):
        """Up to the first quotation mark that the model doesn't escape."""
        here, said = len(self.reading.tokens), []
        while len(self.reading.tokens) < self.end:
            scores, heat = self.reading.scores, self.speaker.temperature
            said.append(scores.argmax().item() if heat == 0 else
                        torch.multinomial(torch.softmax(scores / heat, 0), 1, generator=self.speaker.dice).item())
            over = said[-1] in self.speaker.language.ends
            written = self.speaker.language.decode(said[:-1] if over else said)
            end = END.search(written)
            if end or over:
                written = written[:end.start(1)] if end else written
                self.reading.back_to(here)
                self.write(written + '"')
                return meant(written)
            self.reading.read(said[-1:])
        raise Full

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


def load(path, tokenizer):
    """A model in 16-bit numbers, and its words."""
    if not path.endswith(".gguf"):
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
    parser.add_argument("--port", type=int, default=8011)
    parser.add_argument("--threads", type=int, default=16)
    parser.add_argument("--temperature", type=float, default=0.7)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args(words)
    torch.set_num_threads(args.threads)
    if args.model.endswith(".gguf") != bool(args.tokenizer):
        raise SystemExit("serve: a .gguf file needs --tokenizer, and a directory has its own")
    model, language = load(args.model, args.tokenizer)
    ready = server(Speaker(model, language, args.temperature, args.seed), Path(args.model).name, args.port)
    print(f"ready on http://127.0.0.1:{ready.server_port}", flush=True)
    ready.serve_forever()


if __name__ == "__main__":
    main(sys.argv[1:])
