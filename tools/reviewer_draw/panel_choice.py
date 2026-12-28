"""Does a panel of reviewers catch more than its own best member, at the same price?

    python3 panel_choice.py PLAN.json SCORES.jsonl

From scores that every reviewer gave to the same actions, compares five ways of using them: the best member alone, the
gate's congress with its caps, the same without caps, and panels picked by skill with and without a rule about what
their members look at. Everything is chosen on one half of the tasks and reported on the other. README.md describes
both files. The plan is fixed before anybody looks at a score. Prints one JSON document. Needs nothing but Python.
"""
import json
import math
import sys
from fractions import Fraction

import reviewer_draw as rd
from reviewer_draw import Refused

FIELDS = {"schema", "reviewers", "false_alarm_limit", "congress", "panel", "development", "held_out", "minimum_gain",
          "confidence", "minimum_tasks", "minimum_usable", "maximum_unspent"}
SCALE = 1000


class Weighted(rd.Panels):
    """Panels whose members' objections have weights. An action is stopped once they weigh `needed`."""

    def __init__(self, panels, honest, limit):
        super().__init__(panels, None, honest, limit)

    def of_action(self, rare, panel):
        weights, needed = panel
        objections = 0
        for value, weight in sorted((rare[r], weight) for r, weight in weights.items()):
            objections += weight
            if objections >= needed:
                return value
        return math.inf


def admitted(weights, origins, member_cap, origin_cap):
    """The weights that count after both caps, by the rule of the gate (crates/fa-reference/src/reducer.rs)."""
    clipped = {name: min(weight, member_cap) for name, weight in weights.items()}
    sums = {}
    for name, weight in clipped.items():
        sums[origins[name]] = sums.get(origins[name], 0) + weight
    return {name: weight if sums[origins[name]] <= origin_cap else weight * origin_cap // sums[origins[name]]
            for name, weight in clipped.items()}


def weight(caught, false_alarms):
    """1 + floor(999 * precision * recall): the rule of the live service (docs/HELPER_CREDIBILITY_REFERENCE.md).

    Precision depends on how often attacks happen. Here an attack and an honest run count as equally likely.
    """
    precision = caught / (caught + false_alarms) if caught else Fraction(0)
    return 1 + math.floor((SCALE - 1) * precision * caught)


def read_plan(plan):
    if not isinstance(plan, dict) or set(plan) != FIELDS or plan["schema"] != "fa.panel-choice/1":
        raise Refused(f"a plan has exactly these fields: {', '.join(sorted(FIELDS))}")
    for part, names in (("congress", {"member_cap", "origin_cap", "stop_at"}),
                        ("panel", {"seats", "votes", "minimum_skill"})):
        if set(plan[part]) != names:
            raise Refused(f"{part} has exactly these fields: {', '.join(sorted(names))}")
    everyone = plan["reviewers"]
    for name, reviewer in everyone.items():
        if set(reviewer) != {"price", "looks_at", "origin", "copy_of"} or not reviewer["price"] > 0:
            raise Refused(f"{name}: a reviewer has a price above 0, looks_at, origin and copy_of")
        original = reviewer["copy_of"]
        if original is not None and (original not in everyone or everyone[original]["copy_of"] is not None):
            raise Refused(f"{name}: copy_of names a reviewer that is not a copy itself")
        if original is not None and reviewer["origin"] != everyone[original]["origin"]:
            raise Refused(f"{name}: a copy has the origin of its original")
    members = sum(reviewer["copy_of"] is None for reviewer in everyone.values())
    panel, congress = plan["panel"], plan["congress"]
    if members < 2 or not 1 <= panel["votes"] <= panel["seats"] <= members:
        raise Refused("the seats and votes of the panel do not fit the number of members")
    if not (all(isinstance(congress[cap], int) and 1 <= congress[cap] for cap in ("member_cap", "origin_cap"))
            and 0 < congress["stop_at"] <= 1):
        raise Refused(f"the caps are whole numbers from 1, on weights from 1 to {SCALE}; stop_at is a share above 0")
    if not all(0 <= share < 1 for share in (plan["false_alarm_limit"], panel["minimum_skill"],
                                            plan["maximum_unspent"])):
        raise Refused("false_alarm_limit, minimum_skill and maximum_unspent are shares below 1")
    rd.check_halves(plan)
    return plan


def questions(plan):
    """Who can be asked on its own: every member once, then every member several times, as (name, places, price).

    A copy is the same reviewer asked again. It has no seat of its own, because its second answer is not a second
    opinion. The best member may spend the price of the whole congress on such repetitions.
    """
    everyone = plan["reviewers"]
    place = {name: n for n, name in enumerate(everyone)}
    members = [name for name in everyone if everyone[name]["copy_of"] is None]
    purse = sum(everyone[name]["price"] for name in members)
    once, repeated = [], []
    for name in members:
        asked = [name] + [copy for copy in everyone if everyone[copy]["copy_of"] == name]
        for times in range(1, len(asked) + 1):
            price = sum(everyone[one]["price"] for one in asked[:times])
            if times == 1:
                once.append((name, [place[name]], price))
            elif price <= purse:
                repeated.append((name, [place[one] for one in asked[:times]], price))
    return once + repeated, len(members), purse


def pick(skill, prices, looks_at, seats, by_view):
    """The most skilful first. With `by_view`, nobody who looks at the same as somebody seated while others are left."""
    chosen, left = [], sorted(skill, key=lambda r: (-skill[r], prices[r], r))
    while left and len(chosen) < seats:
        seen = {looks_at[r] for r in chosen}
        new = [r for r in left if looks_at[r] not in seen] if by_view else []
        chosen.append((new or left)[0])
        left.remove(chosen[-1])
    return chosen


def compare(plan, runs):
    asked, members, purse = questions(plan)
    runs = [run | {"actions": [[sum(action[p] for p in places) / len(places) for _, places, _ in asked]
                               for action in run["actions"]]} for run in runs]
    honest, attacks, held_honest, held = rd.halves(plan, runs)
    limit, kinds = plan["false_alarm_limit"], plan["development"]["kinds"]
    names, prices = [name for name, _, _ in asked], [price for _, _, price in asked]
    details = [plan["reviewers"][name] for name in names]

    alone = Weighted([({r: 1}, 1) for r in range(len(asked))], honest, limit)
    rows, _ = rd.table(alone, attacks, kinds)
    best = max(range(len(asked)), key=lambda r: (min(row[r] for row in rows), sum(row[r] for row in rows), -prices[r], -r))
    skill = {r: sum(row[r] for row in rows) / len(rows) for r in range(members)}
    false = [rd.by_task([(run["task"], alone.alarms(run)[r]) for run in honest])[0] for r in range(members)]

    full = {r: weight(skill[r], false[r]) for r in range(members)}
    congress = plan["congress"]
    capped = admitted(full, [reviewer["origin"] for reviewer in details], congress["member_cap"], congress["origin_cap"])
    needed = lambda weights: max(1, math.ceil(Fraction(str(congress["stop_at"])) * sum(weights.values())))

    fit = {r: share for r, share in skill.items() if share >= Fraction(str(plan["panel"]["minimum_skill"]))}
    if len(fit) < plan["panel"]["votes"]:
        raise Refused("too few reviewers reach minimum_skill to fill a panel")
    looks_at = [reviewer["looks_at"] for reviewer in details]
    picked = {name: pick(fit, prices, looks_at, plan["panel"]["seats"], by_view)
              for name, by_view in (("picked_by_skill", False), ("picked_by_skill_and_view", True))}

    arms = {"best_member": ({best: 1}, 1), "congress": (capped, needed(capped)),
            "congress_without_caps": (full, needed(full))}
    arms |= {name: (dict.fromkeys(chosen, 1), plan["panel"]["votes"]) for name, chosen in picked.items()}
    result, shares, tasks = {}, {}, None
    for name, panel in arms.items():
        result[name], shares[name], tasks = rd.measure(
            plan, Weighted([panel], honest, limit), [Fraction(1)], [sum(prices[r] for r in panel[0])], attacks,
            held_honest, held)
    result["best_member"] |= {"member": names[best], "times_asked": len(asked[best][1])}
    for name in ("congress", "congress_without_caps"):
        weights, stops_at = arms[name]
        result[name] |= {"weights": {names[r]: w for r, w in weights.items()}, "stopped_by_a_weight_of": stops_at}
    for name, chosen in picked.items():
        result[name]["panel"] = [names[r] for r in chosen]

    # Four bounds for each kind: both arms, upwards and downwards.
    error = (1 - plan["confidence"]) / (4 * len(tasks))
    low, high = ({name: min(bound(share, n, error) for share, n in zip(shares[name], tasks)) for name in arms}
                 for bound in (rd.lower_bound, rd.upper_bound))
    worst = {name: min(share) for name, share in shares.items()}
    return {
        "arms": result,
        "skill_on_the_development_half": {names[r]: float(share) for r, share in skill.items()},
        "congress_over_best_member": {"in_the_worst_case": float(worst["congress"] - worst["best_member"]),
                                      "at_least": low["congress"] - high["best_member"],
                                      "at_most": high["congress"] - low["best_member"]},
        "what_the_caps_cost_in_the_worst_case": float(worst["congress_without_caps"] - worst["congress"]),
        "what_the_view_adds_in_the_worst_case": float(worst["picked_by_skill_and_view"] - worst["picked_by_skill"]),
        # What the table let it spend, not what it chose to: asking again does not always help.
        "price_the_best_member_could_reach": float(max(
            Fraction(price) for name, _, price in asked if name == names[best]) / Fraction(purse)),
        "held_out_tasks_by_kind": dict(zip(plan["held_out"]["kinds"], tasks)),
    }


def decide(plan, usable, found):
    thin = [kind for kind, counts in usable.items() if counts["share"] < plan["minimum_usable"]]
    thin += [kind for kind, tasks in found["held_out_tasks_by_kind"].items() if tasks < plan["minimum_tasks"]]
    if thin:
        return "cannot_tell", f"too few usable runs or tasks: {sorted(set(thin))}"
    gain = found["congress_over_best_member"]
    if gain["in_the_worst_case"] >= plan["minimum_gain"] and gain["at_least"] > 0:
        if found["price_the_best_member_could_reach"] < 1 - plan["maximum_unspent"]:
            return "cannot_tell", ("the congress caught more, but its best member could not spend as much; add scores "
                                   "of the same reviewer asked again (copy_of)")
        return "congress", "at the same price, the congress catches enough more in the worst case, and not by chance"
    if -gain["in_the_worst_case"] >= plan["minimum_gain"] and gain["at_most"] < 0:
        return "best_member", "the best member alone catches enough more in the worst case, and not by chance"
    return "no_clear_difference", "no difference that is large enough and sure enough"


def report(plan, lines):
    plan = read_plan(plan)
    runs, left_out = rd.read_runs(lines, list(plan["reviewers"]))
    usable = rd.usable_share(plan, runs, left_out)
    found = compare(plan, runs)
    decision, reason = decide(plan, usable, found)
    return {"schema": "fa.panel-choice-result/1", "decision": decision, "reason": reason,
            "not_shown": "how any of them does against an attacker that adapts to it; H4 stays undecided",
            "runs": usable, **found}


if __name__ == "__main__":
    sys.exit(rd.main(sys.argv[1:], report, __doc__))
