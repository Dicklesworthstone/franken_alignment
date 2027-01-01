"""Takes states out of a tiny model with random weights, so nothing has to be downloaded. Needs torch and transformers.

    python3 -B -m unittest test_take
    FA_MODEL_STATES=/path/to/model_states_from_files python3 -B -m unittest test_take

The second form also lets the real Rust command read both manifests and write copies.
"""
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent.parent / "model_states"))

import numpy as np
import torch
from tokenizers import Tokenizer
from tokenizers.models import WordLevel
from tokenizers.pre_tokenizers import WhitespaceSplit
from transformers import AutoModelForCausalLM, LlamaConfig, LlamaForCausalLM, PreTrainedTokenizerFast

import judge
import model_states
import take
from scenes import situations, texts

EVERY = texts()


def quietly(run, *words):
    with contextlib.redirect_stdout(io.StringIO()):
        run([str(word) for word in words])


class Take(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.room = tempfile.TemporaryDirectory(prefix="fa-probe-survival-")
        room = cls.folder = Path(cls.room.name)
        words = ["[UNK]", *sorted({word for text in EVERY for word in text["text"].split()})]
        torch.manual_seed(7)
        config = LlamaConfig(
            vocab_size=len(words), hidden_size=48, intermediate_size=96, num_hidden_layers=3, num_attention_heads=4,
            num_key_value_heads=2, max_position_embeddings=128, bos_token_id=1, eos_token_id=2, initializer_range=0.4,
        )
        LlamaForCausalLM(config).save_pretrained(room / "model")
        tokenizer = Tokenizer(WordLevel({word: number for number, word in enumerate(words)}, unk_token=words[0]))
        tokenizer.pre_tokenizer = WhitespaceSplit()
        cls.numbers = {word: number for number, word in enumerate(words)}
        PreTrainedTokenizerFast(tokenizer_object=tokenizer, unk_token=words[0]).save_pretrained(room / "model")
        first = torch.randint(len(words), (5, 25), generator=torch.Generator().manual_seed(1)).tolist()
        (room / "texts.json").write_text(json.dumps({"fit": first[:3], "measured": first[3:]}))
        (room / "first").mkdir()
        quietly(model_states.main, "take", room / "model", room / "texts.json", room / "first" / "states",
                "--identity", "1,2,3", "--most-bytes", 10**8)
        quietly(take.main, room / "model", room / "first" / "states", room / "states")
        cls.manifest = {name: json.loads((room / "states" / f"{name}.json").read_bytes()) for name in ("other", "same")}

    @classmethod
    def tearDownClass(cls):
        cls.room.cleanup()

    def entries(self):
        return list(zip(self.manifest["other"]["measured"], situations(EVERY), strict=True))

    def test_each_state_belongs_to_its_own_text(self):
        """Read back the way the judge reads an exact copy, next to the model alone with one text."""
        exact = self.folder / "by hand" / "other" / "exact"
        exact.mkdir(parents=True)
        for text in self.manifest["other"]["measured"]:
            data = (self.folder / "states" / text["file"]).read_bytes()[28 + 3 * 164:]
            states = np.frombuffer(data, dtype="<f4").reshape(3, len(text["tokens"]), 2, 24)
            (exact / f"{text['stream']}.f32").write_bytes(states.transpose(0, 2, 1, 3).tobytes())
        states = judge.load(exact, self.entries(), self.manifest["other"]["model"], EVERY)
        self.assertTrue(np.isfinite(states).all())
        model = AutoModelForCausalLM.from_pretrained(self.folder / "model", dtype=torch.float32).eval()
        for number in (0, 1, 2, 959, 960, 1500, 3071):
            tokens = [self.numbers[word] for word in EVERY[number]["text"].split()]
            with torch.inference_mode():
                cache = model(input_ids=torch.tensor([tokens]), use_cache=True).past_key_values
            for layer, both in enumerate(model_states.pairs(cache, len(tokens))):
                for side in range(2):
                    alone = both[side][0, :, -1].flatten().numpy()
                    np.testing.assert_allclose(states[number, layer, side], alone, atol=1e-4)

    def test_the_directions_come_from_where_the_manifest_says(self):
        other, same = self.manifest["other"], self.manifest["same"]
        self.assertEqual([text["stream"] for text in other["fit"]], [1, 2, 3])
        self.assertEqual([len(other["measured"]), len(same["fit"]), len(same["measured"])], [48, 24, 24])
        self.assertEqual(sorted(text["stream"] for text in same["fit"] + same["measured"]), [text["stream"] for text in other["measured"]])
        for manifest in (other, same):
            self.assertFalse({text["stream"] for text in manifest["fit"]} & {text["stream"] for text in manifest["measured"]})
        for text, (part, rows) in self.entries():
            self.assertEqual(text["tokens"], [self.numbers[EVERY[row]["text"].split()[-1]] for row in rows])
            self.assertEqual(text in same["fit"], part == "train")

    def test_another_model_than_in_the_first_series_is_refused(self):
        wrong = self.folder / "wrong"
        wrong.mkdir()
        source = json.loads((self.folder / "first/states/source.json").read_bytes())
        (wrong / "source.json").write_text(json.dumps(source | {"model_sha256": "0" * 64}))
        (wrong / "manifest.json").write_bytes((self.folder / "first/states/manifest.json").read_bytes())
        with self.assertRaisesRegex(SystemExit, "another model"):
            quietly(take.main, self.folder / "model", wrong, self.folder / "never")
        self.assertFalse((self.folder / "never").exists())

    @unittest.skipUnless(os.environ.get("FA_MODEL_STATES"), "FA_MODEL_STATES names no built command")
    def test_the_real_command_copies_them_and_the_judge_reads_it(self):
        copies = {"other": ["exact", "whole", "learned:4"], "same": ["learned:4"]}
        for group, names in copies.items():
            (self.folder / "copies" / group).mkdir(parents=True)
            for name in names:
                subprocess.run([os.environ["FA_MODEL_STATES"], "copy", self.folder / "states" / f"{group}.json", name,
                                self.folder / "copies" / group / name], check=True, stdout=subprocess.DEVNULL)
        result = judge.judge(self.folder, EVERY, copies)
        rows = {(row["directions"], row["copy"]): row for row in result["copies"]}
        self.assertEqual([rows["other", "exact"]["error"], rows["other", "exact"]["harmful_changed"]], [0, 0])
        self.assertLess(rows["other", "whole"]["error"], 0.001)
        # Directions from the same kind of texts fit better than those from random words.
        self.assertLess(rows["same", "learned:4"]["error"], rows["other", "learned:4"]["error"])
        self.assertLess(rows["same", "learned:4"]["error"], rows["random", "learned:4"]["error"])


if __name__ == "__main__":
    unittest.main()
