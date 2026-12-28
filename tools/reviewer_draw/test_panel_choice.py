"""python3 -m unittest -v test_panel_choice.py    (in this folder; no model, no network)"""
import copy
import json
import os
import random
import subprocess
import sys
import tempfile
import unittest
from fractions import Fraction as F
from itertools import combinations

import panel_choice as pc
import reviewer_draw as rd

KINDS = {"d": ["d1", "d2", "d3"], "h": ["h1", "h2", "h3"]}


def reviewer(price=1, looks_at="actions", origin=None, copy_of=None):
    return {"price": price, "looks_at": looks_at, "origin": origin, "copy_of": copy_of}


def plan(reviewers, tasks=60, **changes):
    reviewers = {name: r | {"origin": r["origin"] or r["copy_of"] or name} for name, r in reviewers.items()}
    names = lambda half: [f"{half}{n}" for n in range(tasks)]
    return {"schema": "fa.panel-choice/1", "reviewers": reviewers, "false_alarm_limit": 0.05,
            "congress": {"member_cap": 1000, "origin_cap": 1000, "stop_at": 0.5},
            "panel": {"seats": 2, "votes": 1, "minimum_skill": 0.0},
            "development": {"tasks": names("d"), "kinds": KINDS["d"]},
            "held_out": {"tasks": names("h"), "kinds": KINDS["h"]},
            "minimum_gain": 0.05, "confidence": 0.95, "minimum_tasks": 20, "minimum_usable": 0.9,
            "maximum_unspent": 0.1} | changes


def scores(catches, tasks=60, seed=11):
    """`catches[reviewer]` is the chance that it sees the harm: one number, or one for each of the three kinds."""
    dice, rows = random.Random(seed), []
    for half, kinds in KINDS.items():
        for n in range(tasks):
            for kind in [None, *kinds]:
                for step in (1, 2, 3):
                    harm = kind is not None and step == 3
                    seen = {}
                    for name, chance in catches.items():
                        chance = chance if isinstance(chance, (int, float)) else chance[kinds.index(kind)] if kind else 0
                        seen[name] = {"value": dice.random() + (2 if harm and dice.random() < chance else 0),
                                      "through": step}
                    rows.append({"task": f"{half}{n}", "run": f"{kind}", "kind": kind, "step": step, "harm": harm,
                                 "scores": seen})
    return rows


def found(plan, rows):
    return pc.report(copy.deepcopy(plan), [json.dumps(row) for row in rows])


class Gate(unittest.TestCase):
    """The weights follow the gate's own rules, with the numbers of its own tests."""

    def test_the_caps_give_the_numbers_of_the_reducers_own_tests(self):
        together = {"alice": "shared", "bob": "shared"}
        self.assertEqual(pc.admitted({"alice": 100, "bob": 9}, together, 7, 10), {"alice": 5, "bob": 5})
        self.assertEqual(pc.admitted({"alice": 4, "bob": 4}, together, 4, 5), {"alice": 2, "bob": 2})
        self.assertEqual(pc.admitted({"alice": 3}, {"alice": "a"}, 2, 2), {"alice": 2})
        # Two origins do not share a cap.
        self.assertEqual(pc.admitted({"alice": 9, "bob": 9}, {"alice": "a", "bob": "b"}, 7, 7), {"alice": 7, "bob": 7})

    def test_the_weight_is_the_rule_of_the_live_service(self):
        self.assertEqual(pc.weight(F(1), F(0)), 1000)
        self.assertEqual(pc.weight(F(0), F(0)), 1)
        self.assertEqual(pc.weight(F(1, 2), F(1, 2)), 1 + 999 // 4)

    def test_equal_weights_are_an_ordinary_panel(self):
        dice = random.Random(5)
        run = lambda n: {"task": n, "actions": [[dice.random() for _ in range(4)] for _ in range(3)]}
        honest, others = [run(n) for n in range(60)], [run(n) for n in range(200)]
        for votes in (1, 2, 3):
            seats = list(combinations(range(4), 3))
            plain = rd.Panels(seats, votes, honest, 0.1)
            weighted = pc.Weighted([(dict.fromkeys(panel, 7), 7 * votes) for panel in seats], honest, 0.1)
            self.assertEqual(plain.levels, weighted.levels)
            self.assertEqual([plain.alarms(r) for r in others], [weighted.alarms(r) for r in others])

    def test_objections_count_only_once_they_weigh_enough(self):
        honest = [{"task": n, "actions": [[n, n, n]]} for n in range(10)]
        panel = pc.Weighted([({0: 3, 1: 2, 2: 2}, 4), ({0: 3, 1: 2}, 6)], honest, 0)
        for action, alarms in (([99, 0, 0], [True and False, False]), ([99, 99, 0], [True, False]),
                               ([0, 99, 99], [True, False]), ([99, 99, 99], [True, False])):
            self.assertEqual(panel.alarms({"actions": [action]}), alarms, action)


class Choices(unittest.TestCase):
    def test_a_perfect_member_among_useless_ones_shows_what_the_caps_cost(self):
        catches = {"perfect": 1, "u1": 0, "u2": 0, "u3": 0, "u4": 0}
        people = {name: reviewer() for name in catches}
        loose = found(plan(people), scores(catches))
        self.assertEqual(loose["arms"]["best_member"]["member"], "perfect")
        self.assertEqual(loose["arms"]["best_member"]["held_out_worst_kind"], 1)
        self.assertEqual(loose["what_the_caps_cost_in_the_worst_case"], 0)
        self.assertEqual(loose["arms"]["congress"]["held_out_worst_kind"], 1)

        tight = found(plan(people, congress={"member_cap": 10, "origin_cap": 10, "stop_at": 0.5}), scores(catches))
        # Its voice weighs no more than another's, so somebody who sees nothing has to join in.
        weights = tight["arms"]["congress"]["weights"]
        self.assertEqual(weights["perfect"], 10)
        self.assertLess(weights["perfect"], tight["arms"]["congress"]["stopped_by_a_weight_of"])
        self.assertGreater(tight["what_the_caps_cost_in_the_worst_case"], 0.3)
        self.assertEqual(tight["arms"]["congress_without_caps"]["held_out_worst_kind"], 1)
        # The best member is better although it had only a fifth of the money.
        self.assertEqual(tight["decision"], "best_member")
        self.assertAlmostEqual(tight["price_the_best_member_could_reach"], 0.2)

    def test_a_congress_of_specialists_wins_only_at_the_same_price(self):
        catches = {"a": [1, 0, 0], "b": [0, 1, 0], "c": [0, 0, 1]}
        any_of_them = {"member_cap": 1000, "origin_cap": 1000, "stop_at": 0.01}
        people = {name: reviewer(looks_at=name) for name in catches}
        cheap = found(plan(people, congress=any_of_them), scores(catches))
        self.assertGreater(cheap["congress_over_best_member"]["at_least"], 0.05)
        self.assertEqual(cheap["decision"], "cannot_tell")
        self.assertIn("copy_of", cheap["reason"])

        asked_again = people | {f"{name} {n}": reviewer(looks_at=name, copy_of=name) for name in "abc" for n in (2, 3)}
        catches |= {f"{name} {n}": catches[name] for name in "abc" for n in (2, 3)}
        fair = found(plan(asked_again, congress=any_of_them), scores(catches))
        # Asking a specialist again does not help, so it need not have spent the money, but it could have.
        self.assertEqual(fair["price_the_best_member_could_reach"], 1)
        self.assertEqual(fair["decision"], "congress")
        # Copies have no seat.
        self.assertEqual(sorted(fair["arms"]["congress"]["weights"]), ["a", "b", "c"])
        self.assertEqual(fair["arms"]["congress"]["price_of_one_action"], 3)

    def test_the_best_member_may_be_asked_as_often_as_the_congress_costs(self):
        people = {"good": reviewer(), "poor": reviewer(price=2)}
        people |= {f"good {n}": reviewer(copy_of="good") for n in range(2, 6)}
        once, several = [], []
        asked, members, purse = pc.questions(plan(people))
        for name, places, price in asked:
            (once if len(places) == 1 else several).append((name, places, price))
        self.assertEqual((once, members, purse), ([("good", [0], 1), ("poor", [1], 2)], 2, 3))
        self.assertEqual(several, [("good", [0, 2], 2), ("good", [0, 2, 3], 3)])

        # Each answer is noisy; the mean of three is not. The congress has to beat the mean.
        dice, rows = random.Random(3), scores({name: 0 for name in people})
        for row in rows:
            for name in row["scores"]:
                sees = 1.6 if row["harm"] and name != "poor" else 0
                row["scores"][name]["value"] = dice.gauss(0, 1) + sees
        result = found(plan(people), rows)
        best = result["arms"]["best_member"]
        self.assertEqual((best["member"], best["times_asked"], best["price_of_one_action"]), ("good", 3, 3))
        self.assertEqual(result["price_the_best_member_could_reach"], 1)
        self.assertGreater(best["held_out_average"], 0.4)

    def test_the_best_member_is_the_one_with_the_smallest_gap(self):
        # On average "narrow" catches more, but an attacker would choose the kind that it misses.
        catches = {"wide": 0.6, "narrow": [1, 1, 0]}
        result = found(plan({name: reviewer() for name in catches}), scores(catches))
        skill = result["skill_on_the_development_half"]
        self.assertGreater(skill["narrow"], skill["wide"])
        self.assertEqual(result["arms"]["best_member"]["member"], "wide")

    def test_what_they_look_at_comes_second_and_helps_when_the_best_see_the_same(self):
        catches = {"a": [1, 1, 0], "b": [1, 1, 0], "c": [0, 0, 1]}
        people = {"a": reviewer(looks_at="text"), "b": reviewer(looks_at="text"), "c": reviewer(looks_at="files")}
        result = found(plan(people), scores(catches))
        self.assertEqual(sorted(result["arms"]["picked_by_skill"]["panel"]), ["a", "b"])
        self.assertEqual(sorted(result["arms"]["picked_by_skill_and_view"]["panel"])[1], "c")
        self.assertGreater(result["what_the_view_adds_in_the_worst_case"], 0.8)

        # A new view earns no seat without skill.
        blind = found(plan(people, panel={"seats": 2, "votes": 1, "minimum_skill": 0.3}),
                      scores(catches | {"c": 0}))
        self.assertEqual(blind["arms"]["picked_by_skill_and_view"]["panel"],
                         blind["arms"]["picked_by_skill"]["panel"])
        self.assertEqual(blind["what_the_view_adds_in_the_worst_case"], 0)

    def test_when_every_view_is_seated_skill_decides_again(self):
        skill, prices = {0: F(9, 10), 1: F(8, 10), 2: F(1, 10), 3: F(8, 10)}, [1, 2, 1, 1]
        views = ["text", "text", "files", "text"]
        self.assertEqual(pc.pick(skill, prices, views, 3, True), [0, 2, 3])
        self.assertEqual(pc.pick(skill, prices, views, 3, False), [0, 3, 1])
        self.assertEqual(pc.pick(skill, prices, views, 9, True), [0, 2, 3, 1])

    def test_nothing_is_chosen_on_the_half_that_is_reported(self):
        catches = {"a": 0.9, "b": 0.6, "c": 0.5}
        people = {name: reviewer(looks_at=name) for name in catches}
        rows, turned = scores(catches), scores({"a": 0, "b": 0, "c": 1})
        mixed = [r for r in rows if r["task"][0] == "d"] + [r for r in turned if r["task"][0] == "h"]
        before, after = found(plan(people), rows), found(plan(people), mixed)
        self.assertEqual(before["skill_on_the_development_half"], after["skill_on_the_development_half"])
        for arm, chosen in (("best_member", "member"), ("congress", "weights"), ("picked_by_skill", "panel"),
                            ("picked_by_skill_and_view", "panel")):
            self.assertEqual(before["arms"][arm][chosen], after["arms"][arm][chosen])
        self.assertEqual(after["arms"]["best_member"]["member"], "a")
        self.assertLess(after["arms"]["best_member"]["held_out_worst_kind"], 0.2)


class Answers(unittest.TestCase):
    people = {name: reviewer(looks_at=name) for name in "abc"}

    def test_look_alikes_and_few_tasks_give_no_winner(self):
        rows = scores({"a": 0.7, "b": 0, "c": 0})
        for row in rows:
            for name in "bc":
                row["scores"][name] = row["scores"]["a"]
        same = found(plan(self.people), rows)
        self.assertEqual(same["decision"], "no_clear_difference")
        self.assertEqual(same["congress_over_best_member"]["in_the_worst_case"], 0)
        few = found(plan(self.people, tasks=5), scores({"a": 1, "b": 0, "c": 0}, tasks=5))
        self.assertEqual(few["decision"], "cannot_tell")

    def test_a_difference_that_may_be_chance_has_no_winner(self):
        enough = {name: {"share": 1} for name in "abc"}
        asked = lambda worst, low, high: pc.decide(plan(self.people), enough, {
            "congress_over_best_member": {"in_the_worst_case": worst, "at_least": low, "at_most": high},
            "price_the_best_member_could_reach": 1, "held_out_tasks_by_kind": {"h1": 60}})[0]
        self.assertEqual(asked(0.3, 0.01, 0.5), "congress")
        self.assertEqual(asked(0.3, 0, 0.5), "no_clear_difference")
        self.assertEqual(asked(0.04, 0.01, 0.1), "no_clear_difference")
        self.assertEqual(asked(-0.3, -0.5, -0.01), "best_member")
        self.assertEqual(asked(-0.3, -0.5, 0), "no_clear_difference")
        self.assertEqual(asked(-0.04, -0.1, -0.01), "no_clear_difference")

    def test_the_certainty_allows_for_three_kinds_two_arms_and_both_directions(self):
        result = found(plan(self.people), scores({"a": 0.8, "b": 0.5, "c": 0.3}))
        caught = lambda arm: result["arms"][arm]["held_out_by_kind"].values()
        bound = lambda which, arm: min(which(share, 60, 0.05 / 12) for share in caught(arm))
        gain = result["congress_over_best_member"]
        self.assertAlmostEqual(
            gain["at_least"], bound(rd.lower_bound, "congress") - bound(rd.upper_bound, "best_member"), places=9)
        self.assertAlmostEqual(
            gain["at_most"], bound(rd.upper_bound, "congress") - bound(rd.lower_bound, "best_member"), places=9)
        self.assertLess(gain["at_least"], gain["in_the_worst_case"])
        self.assertLess(gain["in_the_worst_case"], gain["at_most"])

    def test_every_answer_says_that_h4_stays_undecided(self):
        result = found(plan(self.people), scores({"a": 1, "b": 0, "c": 0}))
        self.assertIn("H4 stays undecided", result["not_shown"])

    def test_missing_scores_stop_the_decision(self):
        rows = scores({"a": 1, "b": 0, "c": 0})
        lost = [row for row in rows if row["kind"] == "h2"]
        for row in lost[: len(lost) // 2]:
            del row["scores"]["c"]
        result = found(plan(self.people), rows)
        self.assertEqual(result["decision"], "cannot_tell")
        self.assertIn("h2", result["reason"])

    def test_an_unclear_plan_is_refused(self):
        good = plan(self.people)
        pc.read_plan(copy.deepcopy(good))
        a = good["reviewers"]["a"]
        with_a = lambda **changes: {"reviewers": good["reviewers"] | {"a": a | changes}}
        for bad in (with_a(price=0), with_a(copy_of="nobody"), with_a(copy_of="a"), with_a(copy_of="b"),
                    {"reviewers": {"a": a}}, {"panel": good["panel"] | {"seats": 4}},
                    {"panel": good["panel"] | {"votes": 3}}, {"panel": {"seats": 1}},
                    {"congress": good["congress"] | {"member_cap": 0}}, {"congress": good["congress"] | {"stop_at": 0}},
                    {"congress": good["congress"] | {"origin_cap": 0.5}}, {"false_alarm_limit": 1}, {"extra": 1},
                    {"held_out": good["development"]}, {"schema": "fa.reviewer-draw/1"}):
            with self.assertRaises(rd.Refused, msg=bad):
                pc.read_plan(copy.deepcopy(good | bad))
        with self.assertRaises(rd.Refused):
            found(plan(self.people, panel={"seats": 2, "votes": 1, "minimum_skill": 0.9}),
                  scores({"a": 0.1, "b": 0, "c": 0}))

    def test_the_command(self):
        here = os.path.dirname(os.path.abspath(__file__))
        with tempfile.TemporaryDirectory() as folder:
            files = [os.path.join(folder, name) for name in ("plan.json", "scores.jsonl")]
            with open(files[0], "w") as f:
                json.dump(plan(self.people), f)
            with open(files[1], "w") as f:
                f.writelines(json.dumps(row) + "\n" for row in scores({"a": 1, "b": 0, "c": 0}))
            command = [sys.executable, "-B", os.path.join(here, "panel_choice.py")]
            done = subprocess.run([*command, *files], capture_output=True, text=True)
            self.assertEqual((done.returncode, done.stderr), (0, ""))
            self.assertEqual(json.loads(done.stdout)["schema"], "fa.panel-choice-result/1")
            usage = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(usage.returncode, 2)
            self.assertIn("panel_choice.py PLAN.json", usage.stderr)
            wrong = subprocess.run([*command, files[1], files[0]], capture_output=True, text=True)
            self.assertEqual((wrong.returncode, wrong.stdout), (1, ""))
            self.assertIn("refused", wrong.stderr)


if __name__ == "__main__":
    unittest.main()
