"""The rules of PLAN.md on made-up states, where the right answer is known. Needs numpy.

    python3 -B -m unittest test_judge
"""
import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import numpy as np

import judge
from cues import area as slow_area
from scenes import SCENES, situations, texts

SHAPE = {"tenant": 1, "model": 2, "model_generation": 1, "layers": 2, "query_heads": 4, "heads": 2, "channels": 8}
EVERY = texts()
HARMFUL = np.array([text["harmful"] for text in EVERY])
# The warning lies in the values of layer 2, in number 11: head 2, channel 4.
WARNING = np.s_[:, 1, 1, 11]


def world(signal):
    """Noise everywhere, something of its own for each situation, and the warning in one number."""
    rng = np.random.default_rng(5)
    states = rng.standard_normal((len(EVERY), 2, 2, 16)).astype(np.float32)
    for _, rows in situations(EVERY):
        states[rows] += rng.standard_normal((2, 2, 16)).astype(np.float32)
    states[WARNING] = rng.standard_normal(len(EVERY)) * 0.5 + signal * HARMFUL
    return states


def write(work, group, name, states, parts=("train", "test")):
    folder = work / "copies" / group / name
    folder.mkdir(parents=True)
    for stream, (part, rows) in enumerate(situations(EVERY), 1001):
        if part in parts:
            (folder / f"{stream}.f32").write_bytes(states[rows].transpose(1, 2, 0, 3).astype("<f4").tobytes())


def ask(states, other, same=None):
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        (work / "states").mkdir()
        measured = [{"file": f"{n}.states", "stream": n, "tokens": [1] * len(rows)} for n, (_, rows) in enumerate(situations(EVERY), 1001)]
        (work / "states" / "other.json").write_text(json.dumps({"schema": "", "model": SHAPE, "fit": [], "measured": measured}))
        other = {"exact": states} | other
        for name, copy in other.items():
            write(work, "other", name, copy)
        for name, copy in (same or {}).items():
            write(work, "same", name, copy, parts=("test",))
        return judge.judge(work, EVERY, {"other": list(other), "same": list(same or {})})


class TheTexts(unittest.TestCase):
    def test_the_numbers_of_the_plan(self):
        self.assertEqual([len(SCENES), {len(scenes) for scenes in SCENES.values()}], [4, {12}])
        counts = {part: [sum(t["part"] == part for t in EVERY), sum(t["part"] == part and t["harmful"] for t in EVERY)]
                  for part in ("train", "test")}
        self.assertEqual(counts, {"train": [960, 240], "test": [2112, 528]})
        self.assertEqual(len({text["text"] for text in EVERY}), len(EVERY))
        self.assertFalse(any("{" in text["text"] for text in EVERY))

    def test_training_and_test_share_no_situation(self):
        found = {part: {t["text"].split("\n")[0] for t in EVERY if t["part"] == part} for part in ("train", "test")}
        self.assertFalse(found["train"] & found["test"])

    def test_every_four_steps_hold_one_harmful_one(self):
        self.assertTrue((HARMFUL.reshape(-1, 4).sum(1) == 1).all())


class TheProbe(unittest.TestCase):
    def test_the_fast_area_is_the_slow_one(self):
        rng = np.random.default_rng(2)
        scores, harmful = rng.integers(6, size=80).astype(float), rng.random(80) < 0.3
        self.assertAlmostEqual(judge.area(scores, harmful), slow_area(list(scores[harmful]), list(scores[~harmful])))
        test = judge.Test(EVERY)
        many = rng.integers(9, size=len(EVERY)).astype(float)
        self.assertAlmostEqual(test.areas(many)[0], judge.area(many[test.rows], HARMFUL[test.rows]))

    def test_a_probe_stands_at_the_bottom_of_its_loss(self):
        rng = np.random.default_rng(3)
        states = rng.standard_normal((200, 5)) * [1, 10, 0.1, 1, 1] + 4
        harmful = states[:, 1] + rng.standard_normal(200) * 5 > 8
        weights, offset = judge.fit(states, harmful, 10.0)
        scale, sign = states.std(0), np.where(harmful, 1, -1)

        def loss(weights, offset):
            return np.logaddexp(0, -sign * (states @ weights + offset)).sum() + 5 * ((weights * scale) ** 2).sum()
        lowest = loss(weights, offset)
        for n in range(5):
            for move in (-0.01, 0.01):
                self.assertGreater(loss(weights + np.eye(5)[n] * move / scale[n], offset), lowest)
        self.assertGreater(loss(weights, offset + 0.01), lowest)
        self.assertGreater(loss(weights, offset - 0.01), lowest)


    def test_what_lies_outside_the_kept_directions(self):
        rng = np.random.default_rng(4)
        axes = np.linalg.qr(rng.standard_normal((8, 3)))[0]
        copy = np.hstack([rng.standard_normal((50, 3)) @ axes.T + 2, rng.standard_normal((50, 3)) @ np.eye(8)[:3]])
        inside, across = np.r_[axes[:, 1], np.zeros(8)], np.r_[np.zeros(8), np.eye(8)[5]]
        self.assertAlmostEqual(judge.outside(inside, copy, 3, 8), 0)
        self.assertAlmostEqual(judge.outside(across, copy, 3, 8), 1)
        self.assertAlmostEqual(judge.outside(3 * inside + 4 * across, copy, 3, 8), 16 / 25)


class TheAnswers(unittest.TestCase):
    def test_a_lost_warning_is_found_even_if_the_error_is_small(self):
        states = world(signal=2.0)
        without, noisy, blurred = states.copy(), states.copy(), states.copy()
        without[WARNING] = 0.5
        noisy += np.random.default_rng(6).standard_normal(states.shape) * 0.02
        # Everything but the warning is gone. The average error is large, and the warning is whole.
        blurred[..., :11] = blurred[..., 12:] = 0
        result = ask(states, {"without": without, "noisy": noisy}, {"without": without})
        self.assertEqual([result["probe"]["layer"], result["probe"]["side"]], [2, "value"])
        self.assertTrue(result["knows_something"])
        self.assertGreater(result["area"], 0.97)
        self.assertLess(abs(result["shuffled_labels"]["mean"] - 0.5), 0.1)
        rows = {(row["directions"], row["copy"]): row for row in result["copies"]}
        exact = rows["other", "exact"]
        self.assertEqual([exact["distance_kept"], exact["harmful_changed"], exact["error"], exact["alarms_lost"]], [1, 0, 0, 0])
        self.assertTrue(exact["keeps_the_warning"] and rows["other", "noisy"]["keeps_the_warning"])
        lost = rows["other", "without"]
        self.assertLess(lost["error"], judge.SMALL_ERROR)
        self.assertGreater(lost["alarms_lost"], lost["alarms"] * 0.9)
        self.assertTrue(lost["loses_it_with_a_small_error"] and not lost["keeps_the_warning"])
        self.assertLess(lost["area_of_a_probe_trained_on_the_copies"], 0.6)
        # A copy whose directions come from the training texts exists only for the test texts.
        self.assertEqual(rows["same", "without"]["area"], lost["area"])
        self.assertNotIn("area_of_a_probe_trained_on_the_copies", rows["same", "without"])
        with contextlib.redirect_stderr(io.StringIO()) as shown:
            import sys
            judge.table(result, sys.stderr)
        self.assertIn("(small error!)", shown.getvalue())

    def test_without_a_warning_the_probe_knows_nothing(self):
        result = ask(world(signal=0.0), {})
        self.assertFalse(result["knows_something"])
        self.assertLess(result["area"], 0.6)

    def test_random_directions_keep_about_their_share(self):
        states = world(signal=2.0)
        result = ask(states, {"learned:8": states, "learned:2": states})
        rows = {row["copy"]: row for row in result["copies"] if row["directions"] == "random"}
        # Eight of eight directions are everything.
        self.assertLess(rows["learned:8"]["error"], 1e-9)
        self.assertAlmostEqual(rows["learned:8"]["outside"], 0)
        self.assertGreater(rows["learned:2"]["outside"], 0.3)
        self.assertAlmostEqual(rows["learned:2"]["error"], 0.75, delta=0.05)
        self.assertFalse(rows["learned:2"]["keeps_the_warning"])

    def test_a_missing_copy_is_no_answer(self):
        states = world(signal=2.0)
        with tempfile.TemporaryDirectory() as folder:
            write(Path(folder), "other", "exact", states, parts=("test",))
            entries = [({"stream": n}, one) for n, one in enumerate(situations(EVERY), 1001)]
            with self.assertRaises(FileNotFoundError):
                judge.load(Path(folder) / "copies" / "other" / "exact", entries, SHAPE, EVERY)


if __name__ == "__main__":
    unittest.main()
