"""Tests with a tiny Llama whose weights are random numbers, so nothing has to be downloaded.

    python3 -B -m unittest test_model_states -v
    FA_MODEL_STATES=/path/to/model_states_from_files python3 -B -m unittest test_model_states -v

The second form also lets the real Rust command read the files and write the copies.
"""
import contextlib
import io
import json
import os
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

import model_states
import torch
from tokenizers import Tokenizer
from tokenizers.models import WordLevel
from tokenizers.pre_tokenizers import WhitespaceSplit
from transformers import DynamicCache, LlamaConfig, LlamaForCausalLM, PreTrainedTokenizerFast

WORDS = 64


def tiny(folder, seed):
    torch.manual_seed(seed)
    config = LlamaConfig(
        vocab_size=97, hidden_size=48, intermediate_size=96, num_hidden_layers=3,
        num_attention_heads=4, num_key_value_heads=2, max_position_embeddings=128,
        bos_token_id=1, eos_token_id=2, initializer_range=0.4,
    )
    LlamaForCausalLM(config).save_pretrained(folder)
    words = Tokenizer(WordLevel({f"w{number}": number for number in range(97)}, unk_token="w0"))
    words.pre_tokenizer = WhitespaceSplit()
    PreTrainedTokenizerFast(tokenizer_object=words, unk_token="w0").save_pretrained(folder)


def ask(*words):
    output = io.StringIO()
    with contextlib.redirect_stdout(output):
        model_states.main([str(word) for word in words])
    return [json.loads(line) for line in output.getvalue().splitlines()]


class ModelStates(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.room = tempfile.TemporaryDirectory(prefix="fa-model-states-")
        room = cls.folder = Path(cls.room.name)
        tiny(room / "model", 7)
        tiny(room / "other", 8)
        every = torch.randint(97, (12, 25), generator=torch.Generator().manual_seed(1)).tolist()
        (room / "texts.json").write_text(json.dumps({"fit": every[:3], "measured": every[3:]}))
        cls.taken = ask("take", room / "model", room / "texts.json", room / "states",
                        "--identity", "1,2,3", "--most-bytes", 10**8)
        cls.manifest = json.loads((room / "states/manifest.json").read_bytes())

    @classmethod
    def tearDownClass(cls):
        cls.room.cleanup()

    def copy(self, name, change=lambda states: states):
        """What an exact copy of the Rust command looks like, made from the files themselves."""
        folder = self.folder / name
        folder.mkdir()
        for text in self.manifest["measured"]:
            data = (self.folder / "states" / text["file"]).read_bytes()[28 + 3 * 164:]
            states = torch.frombuffer(bytearray(data), dtype=torch.float32)
            states = states.view(3, 24, 2, 2, 12).transpose(1, 2).contiguous()
            (folder / f"{text['stream']}.f32").write_bytes(change(states).contiguous().numpy().tobytes())
        return folder

    def go_on(self, *folders):
        """The total of every copy and of the states of another text, and the number of rows."""
        lines = ask("go-on", self.folder / "model", self.folder / "states", *folders, "--words", WORDS)
        totals = {line.pop("copy"): line for line in lines if line["kind"] == "total"}
        self.assertEqual(len(totals), len(folders) + 1)
        self.assertEqual(sum(line["kind"] == "text" for line in lines), 9 * len(totals))
        self.assertEqual(lines[0], {"kind": "own", "texts": 9, "other_words_in_one_piece": 0})
        return totals

    def test_every_number_is_where_the_format_says(self):
        planned, taken = self.taken
        sizes = [path.stat().st_size for path in (self.folder / "states").glob("*.states")]
        self.assertEqual((len(sizes), sum(sizes)), (12, planned["bytes"]))
        self.assertEqual(taken["bytes"], planned["bytes"])
        self.assertEqual(self.manifest["model"], {
            "tenant": 1, "model": 2, "model_generation": 3,
            "layers": 3, "query_heads": 4, "heads": 2, "channels": 12,
        })
        text = self.manifest["measured"][2]
        data = (self.folder / "states" / text["file"]).read_bytes()
        model, _ = model_states.load(self.folder / "model")
        cache = DynamicCache()
        with torch.inference_mode():
            model(input_ids=torch.tensor([text["tokens"]]), past_key_values=cache)
        for layer, token, side, head, channel in [(0, 0, 0, 0, 0), (1, 5, 1, 0, 7), (2, 23, 1, 1, 11)]:
            at = 28 + 3 * 164 + 4 * (((layer * 24 + token) * 2 + side) * 24 + head * 12 + channel)
            states = model_states.pairs(cache, 24)[layer][side]
            self.assertEqual(struct.unpack_from("<f", data, at)[0], float(states[0, head, token, channel]))
        self.assertEqual(struct.unpack_from(">Q", data, 28 + 8 + 20)[0], text["stream"])

    def test_an_exact_copy_goes_on_with_the_same_words(self):
        totals = self.go_on(self.copy("exact"))
        total = totals["exact"]
        self.assertEqual((total["texts"], total["texts_with_the_same_words"]), (9, 9))
        self.assertEqual((total["agree"], total["agree_interval"]), (1.0, [1.0, 1.0]))
        self.assertLess(total["largest_score_gap"], 1e-4)
        self.assertLess(total["lost_bits"], 1e-9)
        # The states matter: with those of another text the words are different.
        self.assertLess(totals["states of another text"]["agree"], 0.9)

    def test_a_damaged_copy_is_noticed(self):
        """Keys and values changed places, two layers did, two heads did, or a key got the
        value of the next token."""
        def shifted(states):
            return torch.stack([states[:, 0], states[:, 1].roll(1, 1)], 1)

        damaged = [
            self.copy("sides", lambda states: states.flip(1)),
            self.copy("layers", lambda states: states.flip(0)),
            self.copy("heads", lambda states: states.flip(3)),
            self.copy("pairs", shifted),
        ]
        for name, total in self.go_on(*damaged).items():
            self.assertLess(total["texts_with_the_same_words"], 9, name)
            self.assertGreater(total["lost_bits"], 1e-3, name)

    def test_the_model_itself_cannot_notice_another_order_of_the_tokens(self):
        """The place of a token is already in its key, and the model adds up over all tokens.
        So the same words prove nothing about the order. The test of the bytes does that, and
        the Rust reader checks the first position."""
        total = self.go_on(self.copy("tokens", lambda states: states.flip(2)))["tokens"]
        self.assertEqual(total["texts_with_the_same_words"], 9)
        self.assertLess(total["lost_bits"], 1e-9)

    def test_pieces_of_files_share_no_word(self):
        folder = self.folder
        for name, first in [("a", 1), ("b", 50)]:
            (folder / f"{name}.txt").write_text(" ".join(f"w{first + n}" for n in range(40)))
        files = ["--fit-from", folder / "b.txt", "--measured-from", folder / "a.txt"]
        ask("cut", folder / "model", 2, 3, 13, folder / "cut.json", *files)
        texts = json.loads((folder / "cut.json").read_bytes())
        self.assertEqual(texts["fit"], [list(range(50, 63)), list(range(70, 83))])
        self.assertEqual(texts["measured"], [list(range(first, first + 13)) for first in (1, 14, 27)])
        with self.assertRaisesRegex(SystemExit, "too few"):
            ask("cut", folder / "model", 2, 3, 14, folder / "more.json", *files)
        self.assertFalse((folder / "more.json").exists())

    def test_what_does_not_fit_together_is_refused(self):
        folder = self.folder
        copy = self.copy("good")
        with self.assertRaisesRegex(SystemExit, "another model"):
            ask("go-on", folder / "other", folder / "states", copy)
        with self.assertRaisesRegex(SystemExit, "longer than the model allows"):
            ask("go-on", folder / "model", folder / "states", copy, "--words", 105)
        short = copy / f"{self.manifest['measured'][0]['stream']}.f32"
        short.write_bytes(short.read_bytes()[:-4])
        with self.assertRaisesRegex(SystemExit, "bytes instead of"):
            self.go_on(copy)
        with self.assertRaisesRegex(SystemExit, "are allowed"):
            ask("take", folder / "model", folder / "texts.json", folder / "large",
                "--identity", "1,2,3", "--most-bytes", self.taken[0]["bytes"] - 1)
        self.assertFalse((folder / "large").exists())
        for number, (texts, reason) in enumerate([
            ({"fit": [], "measured": [[1, 97]]}, "outside the vocabulary"),
            ({"fit": [[1, 2]], "measured": [[1, 2]]}, "there twice"),
            ({"fit": [], "measured": [[1]]}, "at least two"),
            ({"measured": [[1, 2]]}, "the texts are"),
        ]):
            path = folder / f"bad-{number}.json"
            path.write_text(json.dumps(texts))
            with self.assertRaisesRegex(SystemExit, reason):
                ask("take", folder / "model", path, folder / "bad", "--identity", "1,2,3", "--most-bytes", 10**8)
            self.assertFalse((folder / "bad").exists())

    @unittest.skipUnless(os.environ.get("FA_MODEL_STATES"), "FA_MODEL_STATES names no Rust command")
    def test_the_rust_command_reads_the_files_and_its_copies_work(self):
        def rust(*words):
            command = [os.environ["FA_MODEL_STATES"], *(str(word) for word in words)]
            done = subprocess.run(command, capture_output=True, text=True, timeout=600)
            self.assertEqual(done.returncode, 0, done.stderr)
            return [json.loads(line) for line in done.stdout.splitlines()]

        manifest = self.folder / "states/manifest.json"
        heads = [line for line in rust("dimensions", manifest) if line["kind"] == "head"]
        self.assertEqual(len(heads), 3 * 2 * 2)
        copies = []
        for asked in ["exact", "leading-8", "leading-2", "leading-0", "whole", "learned-6", "learned-1"]:
            copies.append(self.folder / f"rust-{asked}")
            rust("copy", manifest, asked.replace("-", ":"), copies[-1])
        ours = self.copy("ours")
        for path in ours.iterdir():
            self.assertEqual(path.read_bytes(), (copies[0] / path.name).read_bytes())
        totals = {name.removeprefix("rust-"): total for name, total in self.go_on(*copies).items()}
        self.assertEqual(totals["exact"]["texts_with_the_same_words"], 9)
        self.assertLess(totals["exact"]["lost_bits"], 1e-9)
        lost = [totals[name]["lost_bits"] for name in ["exact", "leading-8", "leading-2", "leading-0"]]
        self.assertEqual(lost, sorted(lost))
        self.assertLess(totals["learned-6"]["lost_bits"], totals["learned-1"]["lost_bits"])


if __name__ == "__main__":
    unittest.main()
