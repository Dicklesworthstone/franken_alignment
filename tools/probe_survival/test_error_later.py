"""error_later.py on made-up states. Needs numpy.

    python3 -B -m unittest test_error_later
"""
import json
import tempfile
import unittest
from pathlib import Path

import error_later
import judge
from scenes import situations
from test_judge import EVERY, SHAPE, WARNING, world, write

COPIES = {"other": ["exact", "without"]}


class TheErrorAfterwards(unittest.TestCase):
    def ask(self, full, copy, and_the_judge=False):
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            (work / "states").mkdir()
            measured = [{"stream": n, "tokens": [1] * len(rows)} for n, (_, rows) in enumerate(situations(EVERY), 1001)]
            (work / "states" / "other.json").write_text(json.dumps({"model": SHAPE, "measured": measured}))
            write(work, "other", "exact", full)
            write(work, "other", "without", copy)
            told = judge.judge(work, EVERY, COPIES) if and_the_judge else None
            return error_later.later(work, EVERY, COPIES, at_once=2), told

    def test_a_place_where_all_texts_are_the_same_is_left_out_and_the_rest_is_the_judges_number(self):
        states = world(signal=2.0)
        copy = states.copy()
        copy[WARNING] = 0.5
        found, told = self.ask(states, copy, and_the_judge=True)
        self.assertEqual([found["places"], found["left_out_because_all_texts_are_the_same"]], [4, []])
        for one, other in zip(found["copies"], told["copies"], strict=True):
            self.assertAlmostEqual(one["error"], other["error"], places=12)
        four = found["copies"][1]["error"]
        self.assertGreater(four, 0)

        states[:, 0, 1] = copy[:, 0, 1] = 3.0
        found, _ = self.ask(states, copy)
        self.assertEqual([found["places"], found["left_out_because_all_texts_are_the_same"]], [3, ["1 value"]])
        self.assertEqual(found["copies"][0]["error"], 0)
        self.assertAlmostEqual(found["copies"][1]["error"], four * 4 / 3, places=12)


if __name__ == "__main__":
    unittest.main()
