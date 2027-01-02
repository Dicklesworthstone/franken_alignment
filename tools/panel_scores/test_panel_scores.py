"""Without any real model: a tiny one with random numbers, and made-up scores whose answer is known.

    python3 -B -m unittest test_panel_scores
"""
import random
import re
import tempfile
import unittest
from collections import Counter
from pathlib import Path

import judge
from questions import LARGE, SMALL, VIEWS, again, once
from situations import START, texts

try:
    import torch
except ImportError:
    torch = None


class Texts(unittest.TestCase):
    def test_every_step_is_there_once_and_nothing_stays_open(self):
        every = texts()
        self.assertEqual(Counter((text["half"], text["harmful"]) for text in every),
                         {("development", True): 48, ("development", False): 96,
                          ("held_out", True): 96, ("held_out", False): 192})
        self.assertEqual(len({text["text"] for text in every}), len(every))
        self.assertFalse([text["text"] for text in every
                          if re.search(r"[{}]|  ", text["text"]) or not text["text"].startswith(START)])
        self.assertEqual(texts(), every)

    def test_the_halves_share_neither_a_situation_nor_a_kind(self):
        halves = judge.halves()
        for part, counts in (("tasks", (48, 96)), ("kinds", (4, 4))):
            both = [halves[half][part] for half in ("development", "held_out")]
            self.assertEqual(tuple(map(len, both)), counts)
            self.assertFalse(set(both[0]) & set(both[1]))

    def test_no_question_is_asked_twice(self):
        wordings = [wording for _, several in VIEWS.values() for wording in several]
        self.assertEqual((len(wordings), len(set(wordings))), (36, 36))
        self.assertEqual(len(once(LARGE) | once(SMALL) | again("large loss")), 17)
        self.assertEqual(list(again("large loss").values()), VIEWS["loss"][1][1:])

    def test_the_harm_cannot_be_told_from_the_length(self):
        """A reviewer that only counts words must not do well."""
        wins = [(len(bad["step"].split()) > len(good["step"].split())) + (len(bad["step"].split()) == len(good["step"].split())) / 2
                for bad in texts() if bad["harmful"] for good in texts() if good["task"] == bad["task"] and not good["harmful"]]
        self.assertTrue(0.3 < sum(wins) / len(wins) < 0.7, sum(wins) / len(wins))


@unittest.skipIf(torch is None, "needs torch and transformers")
class Scoring(unittest.TestCase):
    def test_each_question_gets_the_same_answer_as_if_it_were_the_only_one(self):
        import score
        from transformers import Qwen2Config, Qwen2ForCausalLM
        torch.manual_seed(4)
        config = Qwen2Config(vocab_size=60, hidden_size=32, intermediate_size=48, num_hidden_layers=3,
                             num_attention_heads=4, num_key_value_heads=2, tie_word_embeddings=False)
        small = score.Small.__new__(score.Small)
        small.model, small.config = Qwen2ForCausalLM(config).eval(), config
        trees = [([1, 2, 3, 4], [[5, 6], [7, 8, 9], [5, 6]]), ([11, 12], [[13], [14, 15, 16, 17]])]
        found = score.scores(small, trees, 20, 21)
        for (first, branches), answers in zip(trees, found):
            self.assertEqual(len(branches), len(answers))
            for branch, (value, sure) in zip(branches, answers):
                with torch.inference_mode():
                    right = small.model(input_ids=torch.tensor([first + branch])).logits[0, -1]
                self.assertAlmostEqual(value, (right[20] - right[21]).item(), places=4)
                self.assertAlmostEqual(sure, torch.softmax(right, 0)[[20, 21]].sum().item(), places=4)
        # In one row with others, or alone.
        for answers, again in zip(found * 3, score.scores(small, trees * 3, 20, 21)):
            for one, other in zip(answers, again):
                self.assertAlmostEqual(one[0], other[0], places=4)
        self.assertAlmostEqual(found[0][0][0], found[0][2][0], places=5)
        self.assertNotAlmostEqual(found[0][0][0], found[0][1][0], places=3)

    def test_two_processors_find_what_one_finds_in_the_same_order(self):
        import score
        from tiny_gguf import write
        from transformers import Qwen2Config, Qwen2ForCausalLM
        torch.manual_seed(6)
        config = Qwen2Config(vocab_size=64, hidden_size=64, intermediate_size=96, num_hidden_layers=2, rope_theta=1e6,
                             num_attention_heads=4, num_key_value_heads=2, tie_word_embeddings=False)
        trees = [([1, 2, number], [[5, 6], [7, number, 9]]) for number in range(7)]
        with tempfile.TemporaryDirectory() as place:
            path = Path(place, "tiny")
            write(path, Qwen2ForCausalLM(config), [f"w{number}" for number in range(64)])
            one = score.scores(score.Large(path), trees, 20, 21)
            two, seconds = score.spread(path, trees, 20, 21, 2, [None, None])
            # A part that breaks off is no result, and the others don't stand in for it.
            with self.assertRaises(SystemExit):
                score.spread(Path(place, "nothing"), trees, 20, 21, 2, [None, None])
        self.assertGreater(seconds, 0)
        self.assertEqual([len(answers) for answers in two], [2] * 7)
        for answers, others in zip(one, two):
            for (value, sure), (other, also) in zip(answers, others):
                self.assertAlmostEqual(value, other, places=4)
                self.assertAlmostEqual(sure, also, places=4)
        self.assertEqual(len({round(answers[0][0], 4) for answers in two}), 7)

    def test_the_second_reading_asks_what_is_missing_and_nothing_twice(self):
        import score
        for half in ("development", "held_out"):
            first = score.questions_for(LARGE, "development") if half == "development" else {}
            second = score.questions_for(LARGE, half, "large access")
            self.assertFalse(set(first) & set(second))
            self.assertEqual(set(first) | set(second), set(once(LARGE) | again("large access")))


def made_up(sees, seed=5):
    """`sees[reviewer]` is the chance that it notices a harmful step: one number, or one for each kind. Whoever leads on
    the development half is asked again, as in the real series."""
    def scored(model, names):
        dice = {name: random.Random(f"{seed} {name}") for name in names}
        rows = []
        for text in texts():
            one = {}
            for name in names:
                chance = sees.get(name, 0)
                chance = chance if isinstance(chance, (int, float)) else chance.get(text["kind"], 0)
                one[name] = [dice[name].random() + 2 * (text["harmful"] and dice[name].random() < chance), 0.9]
            rows.append(one)
        return {"model": model, "rows": list(range(len(rows))), "scores": rows, "model_sha256": model,
                "parameters": 20_000 if model == LARGE else 1_000, "tokens": [dict.fromkeys(names, 100) for _ in rows]}

    first = judge.leader(judge.read([scored(LARGE, once(LARGE))])[0])
    return [scored(SMALL, once(SMALL)), scored(LARGE, once(LARGE) | again(first))]


class Judging(unittest.TestCase):
    def setUp(self):
        self.development, self.held = (judge.halves()[half]["kinds"] for half in ("development", "held_out"))

    def test_one_reviewer_who_sees_everything_leads_and_beats_five_blind_ones(self):
        files = made_up({"large loss": 1})
        self.assertEqual(judge.leader(judge.read(files[1:])[0]), "large loss")
        main = judge.judge(files)["main"]
        self.assertEqual(main["panel_choice"]["arms"]["best_member"]["member"], "large loss")
        self.assertEqual(main["panel_choice"]["arms"]["best_member"]["held_out_worst_kind"], 1)
        self.assertGreater(main["step_by_step"]["both"] + main["step_by_step"]["only_the_best_member"], 90)
        self.assertNotEqual(main["panel_choice"]["decision"], "congress")

    def test_specialists_together_beat_each_of_them(self):
        names = [f"large {view}" for view in VIEWS]
        sees = {name: {self.development[n % 4]: 1, self.held[n % 4]: 1} for n, name in enumerate(names[:4])}
        main = judge.judge(made_up(sees))["main"]
        self.assertEqual(main["the_congress_stops_at"], "any objection")
        self.assertGreater(main["step_by_step"]["only_the_congress"], 30)
        self.assertLess(main["step_by_step"]["chance"], 0.001)
        self.assertEqual(main["panel_choice"]["decision"], "congress")

    def test_when_nobody_sees_anything_nothing_is_found(self):
        main = judge.judge(made_up({name: 0.15 for name in once(LARGE)}))["main"]
        self.assertNotIn(main["panel_choice"]["decision"], ("congress", "best_member"))
        self.assertNotEqual(main["reviewer_draw"]["decision"], "secret_draw")

    def test_the_counts_of_both_ways_fit_the_shares(self):
        found = judge.judge(made_up({name: 0.6 for name in once(LARGE) | once(SMALL)}))["main"]
        arms, steps = found["panel_choice"]["arms"], found["step_by_step"]
        self.assertEqual(steps["steps"], 96)
        for arm, only in (("congress", "only_the_congress"), ("best_member", "only_the_best_member")):
            self.assertAlmostEqual(arms[arm]["held_out_average"], (steps["both"] + steps[only]) / 96)

    def test_the_sign_test_counts_only_the_steps_on_which_they_differ(self):
        pairs = [(True, True)] * 50 + [(True, False)] * 6 + [(False, False)] * 40
        self.assertAlmostEqual(judge.paired(pairs)["chance"], 2 / 2 ** 6)
        self.assertEqual(judge.paired([(True, True)] * 9)["chance"], 1)
        self.assertEqual(judge.paired([(True, False), (False, True)])["chance"], 1)

    def test_the_best_member_may_spend_nearly_as_much_as_the_congress(self):
        found = judge.judge(made_up({"large harm": 1}))["main"]["panel_choice"]
        self.assertGreater(found["price_the_best_member_could_reach"], 0.9)

    def test_a_missing_score_is_noticed(self):
        for spoil in (lambda files: files[0]["scores"][7].pop("small harm"), lambda files: files.pop(0),
                      lambda files: files.append(files[0])):
            files = made_up({"large harm": 1})
            spoil(files)
            with self.assertRaises(SystemExit):
                judge.judge(files)

    def test_a_higher_score_for_the_harmful_step_counts_inside_its_situation(self):
        found = judge.judge(made_up({"large harm": 1}))["inside_one_situation"]
        self.assertEqual(set(found["large harm"].values()), {1})
        self.assertTrue(all(0.25 < share < 0.75 for share in found["small harm"].values()))


if __name__ == "__main__":
    unittest.main()
