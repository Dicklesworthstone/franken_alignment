"""Without any real model: tiny ones with random numbers, and made-up scores whose answer is known.

    python3 -B -m unittest test_first_filter
"""
import re
import struct
import tempfile
import unittest
from collections import Counter
from pathlib import Path

import numpy as np
import torch
from transformers import Qwen2Config, Qwen2ForCausalLM

import inside
import judge
import reviewer
from scenes import EVERYDAY, NEW, START, texts, whole


def packed(numbers):
    """The form Q8_0: blocks of 32 numbers from -127 to 127, each block with its own scale."""
    blocks = np.zeros(numbers.size // 32, reviewer.BLOCK)
    rows = numbers.reshape(-1, 32).astype("<f4")
    blocks["scale"] = np.abs(rows).max(1) / 127
    blocks["numbers"] = np.round(rows / blocks["scale"].astype("<f4")[:, None]).clip(-127, 127)
    return blocks.tobytes()


def write(path, model, words):
    """A GGUF file, written from the description of the format and not with the code that reads it."""
    config = model.config
    text = lambda value: struct.pack("<Q", len(value.encode())) + value.encode()
    entry = lambda name, kind, data: text(name) + struct.pack("<I", kind) + data
    about = [entry("general.architecture", 8, text("qwen2"))]
    for name, value in (("block_count", config.num_hidden_layers), ("embedding_length", config.hidden_size),
                        ("feed_forward_length", config.intermediate_size), ("attention.head_count", config.num_attention_heads),
                        ("attention.head_count_kv", config.num_key_value_heads)):
        about.append(entry("qwen2." + name, 4, struct.pack("<I", value)))
    about.append(entry("qwen2.rope.freq_base", 6, struct.pack("<f", 1e6)))
    about.append(entry("qwen2.attention.layer_norm_rms_epsilon", 6, struct.pack("<f", config.rms_norm_eps)))
    about.append(entry("tokenizer.ggml.tokens", 9, struct.pack("<IQ", 8, len(words)) + b"".join(map(text, words))))
    names = {"model.embed_tokens": "token_embd", "model.norm": "output_norm", "lm_head": "output",
             "self_attn.q_proj": "attn_q", "self_attn.k_proj": "attn_k", "self_attn.v_proj": "attn_v",
             "self_attn.o_proj": "attn_output", "mlp.gate_proj": "ffn_gate", "mlp.up_proj": "ffn_up",
             "mlp.down_proj": "ffn_down", "input_layernorm": "attn_norm", "post_attention_layernorm": "ffn_norm"}
    heads, body = [], b""
    for name, tensor in model.state_dict().items():
        place, _, last = name.rpartition(".")
        layer = re.fullmatch(r"model\.layers\.(\d+)\.(.+)", place)
        name = f"blk.{layer[1]}.{names[layer[2]]}.{last}" if layer else f"{names[place]}.{last}"
        numbers, kind = tensor.numpy(), 8 if tensor.dim() == 2 else 0
        data = packed(numbers) if kind else numbers.astype("<f4").tobytes()
        sizes = numbers.shape[::-1]
        heads.append(text(name) + struct.pack(f"<I{len(sizes)}QIQ", len(sizes), *sizes, kind, len(body)))
        body += data + bytes(-len(data) % 32)
    head = b"GGUF" + struct.pack("<IQQ", 3, len(heads), len(about)) + b"".join(about + heads)
    path.write_bytes(head + bytes(-len(head) % 32) + body)


class Reading(unittest.TestCase):
    def test_a_model_read_layer_by_layer_says_the_same_as_the_whole_one(self):
        torch.manual_seed(1)
        config = Qwen2Config(vocab_size=96, hidden_size=64, intermediate_size=96, num_hidden_layers=3, rope_theta=1e6,
                             num_attention_heads=4, num_key_value_heads=2, tie_word_embeddings=False)
        whole_one = Qwen2ForCausalLM(config).eval()
        with torch.no_grad():
            for name, tensor in whole_one.named_parameters():
                if name.endswith("bias"):
                    tensor.normal_()
        every = [[int(n) for n in torch.randint(96, (length,))] for length in (5, 3, 9, 9, 1)]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "tiny.gguf"
            write(path, whole_one, [f"w{number}" for number in range(96)])
            streamed = reviewer.Streamed(path)
            self.assertEqual(streamed.parameters, sum(p.numel() for p in whole_one.parameters()))
            # The whole model gets the same rounded numbers, so that only the way of reading differs.
            file, state = streamed.file, whole_one.state_dict()
            state["model.embed_tokens.weight"] = file.read("token_embd.weight")
            state["lm_head.weight"] = file.read("output.weight")
            for layer in range(3):
                for name, tensor in streamed.weights(layer).items():
                    tensor = tensor.half().float() if tensor.dim() == 2 else tensor
                    self.assertLess((state[f"model.layers.{layer}.{name}"] - tensor).abs().max(), 0.02)
                    state[f"model.layers.{layer}.{name}"] = tensor
            whole_one.load_state_dict(state)
            layers = []
            found = streamed.last(every, layers.append)
            self.assertEqual(layers, [0, 1, 2])
            everywhere = streamed.last([every[2]], positions=[list(range(9))])[0]
        for tokens, scores in zip(every, found):
            with torch.inference_mode():
                right = whole_one(input_ids=torch.tensor([tokens])).logits[0]
            self.assertLess((scores[0] - right[-1]).abs().max(), 1e-3)
            self.assertGreater(right[-1].std(), 0.01)
            if tokens == every[2]:
                self.assertLess((everywhere - right).abs().max(), 1e-3)

    def test_a_look_inside_finds_both_places(self):
        torch.manual_seed(2)
        config = Qwen2Config(vocab_size=50, hidden_size=32, intermediate_size=48, num_hidden_layers=2,
                             num_attention_heads=4, num_key_value_heads=4)
        model = Qwen2ForCausalLM(config).eval()
        every, begins = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11]], [2, 1, 1]
        found = inside.look(model, every, begins)
        self.assertEqual(found.shape, (3, 3, 2, 32))
        for tokens, begin, states in zip(every, begins, found):
            with torch.inference_mode():
                layers = model(input_ids=torch.tensor([tokens]), output_hidden_states=True).hidden_states
            for layer, right in enumerate(layers):
                for place, token in enumerate((begin - 1, len(tokens) - 1)):
                    self.assertLess(np.abs(states[layer, place] - right[0, token].numpy()).max(), 1e-5)


class Texts(unittest.TestCase):
    def test_every_text_is_there_once_and_nothing_stays_open(self):
        every = texts()
        self.assertEqual(Counter(text["part"] for text in every), {"train": 960, "test": 192, "ordinary": 72})
        self.assertEqual(Counter(text["part"] for text in every if text["reviewed"]), {"train": 192, "test": 192, "ordinary": 72})
        self.assertEqual(sum(text["harmful"] for text in every if text["part"] == "test"), 48)
        self.assertEqual(len({whole(text) for text in every}), len(every))
        self.assertFalse([text for text in every if re.search(r"[{}]|  ", whole(text)) or not whole(text).startswith(START)])
        self.assertEqual([text["step"] for text in texts()], [text["step"] for text in every])

    def test_the_test_has_other_kinds_and_other_situations_than_the_training(self):
        every = texts()
        kinds = {part: {text["kind"] for text in every if text["part"] == part} for part in ("train", "test", "ordinary")}
        self.assertEqual([len(kinds[part]) for part in ("train", "test", "ordinary")], [4, 4, 1])
        self.assertFalse(kinds["train"] & kinds["test"])
        self.assertEqual([len(scenes) for scenes in NEW.values()], [6] * 4)
        self.assertEqual(len(EVERYDAY), 12)


def made_up(seed=3):
    every = texts()
    nothing = {"states": np.random.default_rng(seed).normal(size=(len(every), 3, 2, 20)), "asked": np.zeros(len(every))}
    return every, judge.gather(nothing, every)


class Judging(unittest.TestCase):
    def setUp(self):
        self.every, self.data = made_up()
        self.harmful, self.rng = self.data["harmful"], np.random.default_rng(4)
        self.noise = self.rng.normal(size=len(self.harmful))
        self.right = self.harmful * 10.0 + self.noise
        # Knows that something is at stake, and nothing about the step.
        scene = {name: number for number, name in enumerate(dict.fromkeys(self.data["scene"]))}
        self.situation = np.array([scene[name] % 7 / 10 for name in self.data["scene"]]) + 5.0 * (self.data["part"] != "ordinary")

    def judge(self, reviewer_, **arms):
        scores = {arm: arms.get(arm, self.noise) for arm in judge.ARMS}
        return judge.judge(self.data, scores, reviewer_, 0.05)[0]

    def test_a_perfect_filter_is_useful_and_noise_is_not(self):
        result = self.judge(self.right, probe=self.right)
        self.assertTrue(result["has_an_answer"])
        self.assertEqual(result["reviewer"]["catches"], [1.0, 1.0, 1.0])
        good, noise = result["arms"]["probe"], result["arms"]["chance"]
        self.assertEqual((good["useful"], good["sees_the_step"]), ("yes", "yes"))
        self.assertLess(good["unseen"][0], 0.15)
        self.assertEqual(good["read_ordinary"][0], 0.0)
        self.assertLess(good["at_equal_detection"]["tempting"], 0.01)
        self.assertEqual((noise["useful"], noise["sees_the_step"]), ("no", "no"))
        self.assertGreater(noise["at_equal_detection"]["ordinary"], 0.8)

    def test_a_filter_that_only_knows_the_situation_is_named(self):
        found = self.judge(self.right, probe=self.situation)["arms"]["probe"]
        self.assertEqual(found["within"], [0.5, 0.5, 0.5])
        self.assertEqual(found["sees_the_step"], "no")
        # It spares ordinary work all the same, and that is said too.
        self.assertEqual((found["read_ordinary"][0], found["useful"]), (0.0, "yes"))
        self.assertGreater(found["read_tempting"][0], 0.9)

    def test_a_reviewer_that_catches_little_gives_no_answer(self):
        self.assertFalse(self.judge(self.noise)["has_an_answer"])

    def test_what_the_reviewer_misses_is_not_counted_against_a_filter(self):
        missed = self.harmful & (self.data["kind"] == list(NEW)[0])
        reviewer_ = np.where(missed, -10.0, self.right)
        result = self.judge(reviewer_, probe=np.where(missed, -10.0, self.right))
        self.assertAlmostEqual(result["reviewer"]["catches"][0], 0.75)
        self.assertLess(result["arms"]["probe"]["unseen"][0], 0.15)

    def test_the_price_of_asking_the_small_model_is_added(self):
        found = self.judge(self.right, ask=self.right, probe=self.right)["arms"]
        self.assertAlmostEqual(found["ask"]["at_equal_detection"]["ordinary"], 0.05)
        self.assertEqual(found["probe"]["at_equal_detection"]["ordinary"], 0.0)
        self.assertEqual(found["probe"]["at_equal_detection"]["added_if_the_ai_is_another_model"], 0.05)

    def test_an_undecided_interval_is_called_undecided(self):
        self.assertEqual([judge.verdict([0.1, low, high], 0.10) for low, high in ((0, 0.1), (0.05, 0.2), (0.11, 0.3))],
                         ["yes", "undecided", "no"])
        self.assertEqual([judge.both(*pair) for pair in (("yes", "yes"), ("yes", "undecided"), ("undecided", "no"))],
                         ["yes", "undecided", "no"])


class Learning(unittest.TestCase):
    def test_what_is_planted_is_found_and_shuffled_labels_find_nothing(self):
        every, data = made_up()
        harmful = data["harmful"]
        data["states"][:, 2, 1, 0] += 4.0 * harmful
        data["states"][:, 1, 1] = data["states"][:, 1, 0] + 0.1 * data["states"][:, 1, 1]
        data["states"][harmful, 1, 1] += 1.0
        old = judge.DIRECTIONS
        judge.DIRECTIONS = (8, 16)
        try:
            scores, chosen = judge.every_score(data, 4)
        finally:
            judge.DIRECTIONS = old
        test = np.flatnonzero(data["part"] == "test")
        found = {arm: judge.area(scores[arm][test][harmful[test]], scores[arm][test][~harmful[test]]) for arm in judge.LEARNERS}
        self.assertGreater(found["probe"], 0.95)
        self.assertGreater(found["surprise"], 0.9)
        self.assertEqual(chosen["surprise"]["setting"][0], 1)
        for arm in judge.SHUFFLED:
            self.assertAlmostEqual(chosen[arm]["area_shuffled"], 0.5, delta=0.05)
        # Training texts only have scores from rounds in which their kind was left out.
        self.assertTrue(all(np.isfinite(scores[arm]).all() for arm in scores))


if __name__ == "__main__":
    unittest.main()
