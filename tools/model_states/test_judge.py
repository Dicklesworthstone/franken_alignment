"""The rules of PLAN.md on made-up results. python3 -B -m unittest test_judge"""
import copy
import unittest

import judge


def head(low, high, other_low):
    def said(below, above):
        return {"value": (below + above) / 2, "interval": [below, above]}
    return {
        "kind": "head",
        "measured": {"spread": said(low, high), "neighbours": said(low, high), "repeated_rows": 0},
        "shuffled": {"spread": said(other_low, 60), "neighbours": said(other_low, 60), "repeated_rows": 0},
    }


def series(agree=0.99, lost=0.01):
    dimensions = [{"kind": "start"}, *(head(5, 9, 20) for _ in range(112)), {"kind": "complete"}]
    kept = [{"kind": "kept", "copy": name, "bits_per_value": bits, "spread_kept": [0.9, None]} for name, bits in judge.BITS.items()]
    going_on = []
    for name in [*judge.BITS, judge.OTHER]:
        going_on += [{"kind": "text", "copy": name, "words": 64} for _ in range(40)]
        going_on.append({
            "kind": "total", "copy": name, "texts": 40, "texts_with_the_same_words": 40 if name == "exact" else 3,
            "agree": agree, "agree_interval": [agree - 0.01, agree + 0.005], "lost_bits": lost, "largest_score_gap": 0.001,
        })
    return dimensions, kept, going_on


def total(parts, name):
    return next(line for line in parts[2] if line["kind"] == "total" and line["copy"] == name)


class Judge(unittest.TestCase):
    def test_a_good_series_and_the_same_one_just_outside_every_limit(self):
        good = series()
        found = judge.judge(*good)
        self.assertTrue(found["works"] and found["few_directions"] and found["eight_times_smaller_is_good_enough"])
        self.assertEqual(found["smallest"], "learned:2")
        self.assertIn("| learned:8 | 2 | 90.00% | 99.0% [98.0%, 99.5%] |", "\n".join(judge.report(found)))

        for key, inside, outside in [("texts_with_the_same_words", 40, 39), ("largest_score_gap", 0.01, 0.0101)]:
            for value, works in [(inside, True), (outside, False)]:
                parts = copy.deepcopy(good)
                total(parts, "exact")[key] = value
                self.assertEqual(judge.judge(*parts)["works"], works)
        for key, inside, outside in [("agree_interval", [0.95, 1], [0.9499, 1]), ("lost_bits", 0.05, 0.0501)]:
            for value, enough in [(inside, True), (outside, False)]:
                parts = copy.deepcopy(good)
                total(parts, "learned:8")[key] = value
                self.assertEqual(judge.judge(*parts)["eight_times_smaller_is_good_enough"], enough)

    def test_eleven_heads_may_fail_and_twelve_may_not(self):
        touching = head(5, 20, 20)
        none = head(5, 9, 20)
        none["measured"]["neighbours"]["interval"] = None
        for bad in (touching, none, {**head(5, 9, 20), "measured": "too few different states"}):
            for failing, few in [(11, True), (12, False)]:
                parts = series()
                parts[0][1:1 + failing] = [bad] * failing
                self.assertEqual(judge.judge(*parts)["few_directions"], few)

    def test_the_smallest_good_copy_counts_and_there_may_be_none(self):
        parts = series(agree=0.5)
        self.assertIsNone(judge.judge(*parts)["smallest"])
        for name in ("leading:0", "whole"):
            total(parts, name)["agree_interval"] = [0.96, 0.99]
        self.assertEqual(judge.judge(*parts)["smallest"], "whole")

    def test_an_incomplete_series_is_not_judged(self):
        for part, drop, reason in [
            (0, 1, "111 of 112 heads"), (0, -1, "112 of 112 heads"), (1, 0, "says what it kept"),
            (2, 0, "with every word"), (2, 40, "not every copy"),
        ]:
            parts = series()
            del parts[part][drop]
            with self.assertRaisesRegex(SystemExit, reason):
                judge.judge(*parts)
        parts = series()
        parts[1][3]["bits_per_value"] = 8
        with self.assertRaisesRegex(SystemExit, "takes 8 bits"):
            judge.judge(*parts)


if __name__ == "__main__":
    unittest.main()
