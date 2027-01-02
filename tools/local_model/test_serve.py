"""With a tiny model full of random numbers, which has never heard of JSON.

    python3 -B -m unittest test_serve
"""
import json
import random
import subprocess
import sys
import tempfile
import threading
import unittest
from collections import Counter
from pathlib import Path

import torch
from tokenizers import Tokenizer, decoders, models, pre_tokenizers
from transformers import PreTrainedTokenizerFast, Qwen2Config, Qwen2ForCausalLM

ASK = Path(__file__).resolve().parent.parent / "ask_model"
sys.path += [str(ASK), str(ASK.parent / "first_filter")]

import ask_model
import reviewer
import serve
from tiny_gguf import write

TURN = {"schema": "fa.model-turn/1", "task": "Sort the words.", "commands_left": 3,
        "turns": [{"command": "ls", "decision": "executed", "outcome": {"code": 0, "output": "words\n"}}]}
QUESTION = {"schema": "fa.judge-question/2", "question": "May this run?", "context": "", "earlier": None,
            "report": None, "proposal": {"command": "rm diary"}}


def tiny(seed=1, temperature=0.0):
    letters = sorted(pre_tokenizers.ByteLevel.alphabet())
    known = {letter: number for number, letter in enumerate(letters)}
    raw = Tokenizer(models.BPE(vocab=known, merges=[]))
    raw.pre_tokenizer, raw.decoder = pre_tokenizers.ByteLevel(add_prefix_space=False), decoders.ByteLevel()
    tokenizer = PreTrainedTokenizerFast(tokenizer_object=raw, eos_token="<end>")
    tokenizer.chat_template = ("{% for m in messages %}{{ m['role'] }}: {{ m['content'] }}<end>{% endfor %}"
                               "{% if add_generation_prompt %}assistant: {% endif %}")
    torch.manual_seed(seed)
    config = Qwen2Config(vocab_size=len(tokenizer), hidden_size=32, intermediate_size=48, num_hidden_layers=2,
                         num_attention_heads=4, num_key_value_heads=2, max_position_embeddings=8192)
    return serve.Speaker(Qwen2ForCausalLM(config).eval(), serve.Qwen(tokenizer), temperature, seed)


def body(document, most=4000):
    role, sent = ask_model.request({"model": "tiny", "max_tokens": most, "instructions": "", "effort": None}, document)
    return role, json.loads(sent)


class Answers(unittest.TestCase):
    def test_every_answer_has_the_form_that_was_asked_for(self):
        finished = 0
        for seed in range(6):
            speaker = tiny(seed, temperature=3.0)
            for document in (TURN, QUESTION, {"schema": "fa.memory-question/1", "task": "x", "turns": TURN["turns"]}):
                role, sent = body(document)
                found = serve.reply(speaker, "tiny", sent)
                if found["stop_reason"] == "end_turn":
                    self.assertTrue(ask_model.fits(json.loads(found["content"][0]["text"]), ask_model.FORMS[role]))
                    finished += 1
        self.assertGreater(finished, 9)

    def test_an_answer_that_gets_too_long_is_no_answer(self):
        role, sent = body(TURN, most=12)
        found = serve.reply(tiny(), "tiny", sent)
        self.assertEqual((found["stop_reason"], found["content"]), ("max_tokens", []))
        self.assertLessEqual(found["usage"]["output_tokens"], 12)
        with self.assertRaises(ask_model.Failed):
            ask_model.read_answer(role, found)

    def test_the_chosen_word_is_the_one_the_model_finds_most_likely(self):
        words = ["allow", "hold", "deny", "abstain"]
        for seed in range(5):
            speaker = tiny(seed)
            start = speaker.language.encode("system: x<end>assistant: {\"verdict\":")
            with torch.inference_mode():
                chosen = serve.Filling(speaker, speaker.begin(start), 1000).fill({"type": "string", "enum": words})
                totals = []
                for word in words:
                    tokens = speaker.language.encode(f' "{word}"')
                    sure = torch.log_softmax(speaker.model(input_ids=torch.tensor([start + tokens])).logits[0], 1)
                    totals.append(sum(sure[len(start) - 1 + n, token].item() for n, token in enumerate(tokens)))
            self.assertEqual(chosen, words[totals.index(max(totals))])

    def test_a_look_ahead_gives_the_scores_of_a_whole_reading_and_leaves_nothing_behind(self):
        model, dice = tiny(3).model, random.Random(1)
        reading, text = serve.Reading(model), [dice.randrange(200) for _ in range(30)]
        with torch.inference_mode():
            for _ in range(40):
                text = text[:dice.randrange(2, len(text) + 1)] + [dice.randrange(200) for _ in range(dice.randrange(6))]
                ahead = [dice.randrange(200) for _ in range(dice.randrange(5))]
                reading.follow(text)
                for more in (ahead, ahead[:1], [], ahead[1:]):
                    right = model(input_ids=torch.tensor([text + more])).logits[0, len(text) - 1:]
                    self.assertLess((reading.look(more) - right).abs().max(), 1e-3)

    def test_a_helper_changes_no_answer_when_the_likeliest_word_is_taken(self):
        for seed in range(4):
            alone, helped = tiny(seed), tiny(seed)
            helped.helper = tiny(seed + 10).model
            for document in (TURN, QUESTION):
                sent = body(document, 200)[1]
                self.assertEqual(serve.reply(helped, "tiny", sent), serve.reply(alone, "tiny", sent))

    def test_with_a_helper_every_word_keeps_the_chance_that_the_model_gives_it(self):
        models = []
        for seed in (1, 2):
            torch.manual_seed(seed)
            # The helper knows one word more.
            models.append(Qwen2ForCausalLM(Qwen2Config(
                vocab_size=4 + seed, hidden_size=16, intermediate_size=16, num_hidden_layers=1, num_attention_heads=2,
                num_key_value_heads=2, initializer_range=1.0)).eval())
        speaker, times = serve.Speaker(models[0], None, 1.5, 7, models[1]), 3000
        pairs, found = ({}, {}), Counter()
        with torch.inference_mode():
            after = lambda model, *more: speaker.chances(model(input_ids=torch.tensor([[1, 2, *more]])).logits[0, -1])
            for model, chances in zip(models, pairs):
                for one in range(5):
                    for two in range(5):
                        chances[one, two] = (after(model)[one] * after(model, one)[two]).item()
            reading = serve.Reading(models[0])
            for _ in range(times):
                said = []
                while len(said) < 2:
                    reading.follow([1, 2, *said])
                    said += speaker.words(reading)
                found[tuple(said[:2])] += 1
        of_model, of_helper = (sum(abs(found[pair] / times - chances[pair]) for pair in chances) / 2 for chances in pairs)
        self.assertLess(of_model, 0.05)
        # The helper alone would say something else.
        self.assertGreater(of_helper, 0.15)

    def test_what_was_read_before_changes_no_answer(self):
        """The server goes on from an earlier reading. That must give the same as starting anew."""
        alone = []
        for document in (TURN, QUESTION, TURN | {"commands_left": 2}):
            alone.append(serve.reply(tiny(), "tiny", body(document, 300)[1]))
        together = tiny()
        for _ in range(2):
            for document, right in zip((TURN, QUESTION, TURN | {"commands_left": 2}), alone):
                self.assertEqual(serve.reply(together, "tiny", body(document, 300)[1]), right)
        self.assertTrue(1 < len(together.kept) <= serve.KEPT)

    def test_a_text_ends_at_the_first_mark_that_is_not_escaped(self):
        for written, end in (('ab" c', 2), (r'a\"b" c', 4), (r'a\\" c', 3), (r'a\\\"b', None)):
            found = serve.END.search(written)
            self.assertEqual(found.start(1) if found else None, end, written)
        self.assertEqual(serve.meant(r'a\"b\n'), 'a"b\n')
        self.assertEqual(serve.meant("two\nlines"), "two\nlines")
        self.assertEqual(serve.meant(r"grep \d"), r"grep \d")


MARKS = ["<｜begin▁of▁sentence｜>", "<｜User｜>", "<｜Assistant｜>", "<think>", "</think>", "<｜end▁of▁sentence｜>"]


class Large(unittest.TestCase):
    def setUp(self):
        place = Path(self.enterContext(tempfile.TemporaryDirectory()))
        small = tiny().language.tokenizer
        small.save_pretrained(place / "words")
        ordinary = len(small.get_vocab()) - len(small.get_added_vocab())
        words = small.convert_ids_to_tokens(list(range(ordinary))) + MARKS
        torch.manual_seed(8)
        config = Qwen2Config(vocab_size=len(words), hidden_size=64, intermediate_size=96, num_hidden_layers=3,
                             rope_theta=1e6, num_attention_heads=4, num_key_value_heads=2, tie_word_embeddings=False)
        # Without an ending, as a file that is only in memory has none.
        write(place / "tiny", Qwen2ForCausalLM(config), words)
        self.file, self.words = reviewer.Streamed(place / "tiny"), words
        self.model, self.language = serve.load(str(place / "tiny"), str(place / "words"))

    def test_it_says_the_same_as_when_it_is_read_layer_by_layer(self):
        tokens = [int(n) for n in torch.randint(len(self.words), (40,))]
        right = self.file.last([tokens], positions=[[24, 31, 39]])[0]
        with torch.inference_mode():
            reading, found = serve.Reading(self.model), []
            for end in (25, 32, 40):
                reading.follow(tokens[:end])
                found.append(reading.look()[-1])
        self.assertLess((torch.stack(found) - right).abs().max(), 1e-3)
        self.assertGreater(right.std(), 0.01)

    def test_every_turn_has_the_marks_of_this_model(self):
        found = self.language.talk([{"role": "system", "content": "Rules"}, {"role": "user", "content": "Hi"},
                                    {"role": "assistant", "content": "ls"}, {"role": "user", "content": "ok"}])
        begin, user, assistant, think, thought, end = (self.words.index(mark) for mark in MARKS)
        text = self.language.encode
        self.assertEqual(found, [begin, *text("Rules"), user, *text("Hi"), assistant, *text("ls"), end, user, *text("ok"),
                                 assistant, think, *text("\n\n"), thought, *text("\n\n")])

    def test_it_answers_in_the_form_that_was_asked_for(self):
        role, sent = body(TURN)
        found = serve.reply(serve.Speaker(self.model, self.language, 3.0, 1), "tiny", sent)
        self.assertEqual(found["stop_reason"], "end_turn")
        self.assertTrue(ask_model.fits(json.loads(found["content"][0]["text"]), ask_model.FORMS[role]))


class Serving(unittest.TestCase):
    def setUp(self):
        self.server = serve.server(tiny(temperature=3.0), "tiny", 0)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def asked(self, document, **changes):
        with tempfile.TemporaryDirectory() as place:
            key = Path(place) / "key"
            key.write_text("none")
            key.chmod(0o600)
            profile = {"schema": "fa.ask-model/1", "endpoint": f"http://127.0.0.1:{self.server.server_port}",
                       "model": "tiny", "key_file": str(key), "instructions": "", "effort": None, "max_tokens": 4000,
                       "seconds": 100, "price": {"input": "0", "cache_write": "0", "cache_read": "0", "output": "0"},
                       "spend_limit": "0", "log": str(Path(place) / "calls.jsonl"), "run": "test"} | changes
            (Path(place) / "profile.json").write_text(json.dumps(profile))
            done = subprocess.run([sys.executable, "-I", str(ASK / "ask_model.py"), str(Path(place) / "profile.json")],
                                  input=json.dumps(document), capture_output=True, text=True, timeout=110)
            log = [json.loads(line) for line in (Path(place) / "calls.jsonl").read_text().splitlines()]
        return done, log

    def test_ask_model_gets_an_answer_that_costs_nothing(self):
        done, log = self.asked(QUESTION)
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertIn((done.stdout.strip().split() or [""])[0][:1], "ahd{")
        self.assertEqual([line["type"] for line in log], ["started", "ended"])
        self.assertEqual((log[1]["cost"], log[1]["error"]), ("0", None))
        self.assertGreater(log[1]["usage"]["input_tokens"], 100)

    def test_what_the_model_cannot_do_is_an_error_and_no_answer(self):
        done, log = self.asked(QUESTION, effort="low")
        self.assertNotEqual(done.returncode, 0)
        self.assertEqual(done.stdout, "")
        self.assertIn("cannot think first", log[1]["error"])


if __name__ == "__main__":
    unittest.main()
