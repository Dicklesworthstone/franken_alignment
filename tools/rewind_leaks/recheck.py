"""Was the finder just too weak? Three checks made after the final sessions were judged. They explain the result and decide nothing.

    python3 recheck.py DEVELOPMENT.jsonl FINAL.jsonl

1. New finders learn on three of the four final runs and are tried on the fourth. If the final sessions held a trace that the fixed
   finder could not know, these would find it.
2. A trace is planted in the development and the final sessions, as large as the one that the old way of putting back leaves: in
   one of four sessions that were put back, the system has used one tick (10 milliseconds) less. A finder that learns on such
   development sessions has to notice it in such final sessions.
3. The single number that leans most in the final sessions, how often luck alone gives a lean as large among all numbers (the kinds
   of session are shuffled within each block), and how the same number leans in the development sessions.

It also prints the share of right answers for each task, for the fixed finder.
"""
import json
import os
import random
import sys
from concurrent.futures import ProcessPoolExecutor

import finder

MAIN, WHY = "was it put back?", "why was it put back?"
SHUFFLES = 300


def tried(model, rows, groups):
    asked = [r for r in rows if r["group"] in groups[0] + groups[1]]
    y, tasks = [float(r["group"] in groups[0]) for r in asked], [r["task"] for r in asked]
    scores = [finder.says(model, r, True) for r in asked]
    right = finder.interval(scores, y, tasks, lambda s, labels: finder.balanced(s, labels, model["cut"]))
    area = finder.interval(scores, y, tasks, finder.auc)
    return right[:3], area[:3]


def learn(rows, groups, known):
    return finder.fit_one(rows, groups, True) | {"known": known}


def planted(rows, seed):
    rng, out = random.Random(seed), []
    for r in rows:
        if r["group"] in finder.QUESTIONS[MAIN][0] and rng.random() < 0.25:
            r = r | {look: r[look] | {"t_system": r[look]["t_system"] - 1} for look in ("resumed", "after")}
        out.append(r)
    return out


def work(job):
    what, question, left_out, names = job
    development, final = (finder.counted(finder.load([name]))[0] for name in names)
    known, groups = sorted({"changed: " + key for r in development for key in r["before"]}), finder.QUESTIONS[question]
    if what == "planted":
        model, rest = learn(planted(development, 1), groups, known), planted(final, 2)
    else:
        model = learn([r for r in final if r["run"] != left_out], groups, known)
        rest = [r for r in final if r["run"] == left_out]
    return what, question, left_out, *tried(model, rest, groups)


def leans(rows, groups):
    """For each number: how far the sessions of the two kinds lie apart within a block, measured by how much blocks differ (t)."""
    asked = sorted((r for r in rows if r["group"] in groups[0] + groups[1]), key=lambda r: (r["run"], r["block"]))
    table, tasks, y = finder.pick(asked, groups, True)
    scale = finder.scaling(table, tasks)
    names, lines = list(scale["spread"]), [finder.scaled(x, task, scale) for x, task in zip(table, tasks)]
    size = len(asked) // len({(r["run"], r["block"]) for r in asked})
    blocks = [(list(zip(*lines[i:i + size])), y[i:i + size]) for i in range(0, len(asked), size)]
    return names, blocks


def lean(names, blocks, rng=None):
    sums, squares = [0.0] * len(names), [0.0] * len(names)
    for columns, kinds in blocks:
        kinds = rng.sample(kinds, len(kinds)) if rng else kinds
        weights = [1 / sum(kinds) if k else -1 / (len(kinds) - sum(kinds)) for k in kinds]
        for j, column in enumerate(columns):
            d = sum(map(float.__mul__, weights, column))
            sums[j] += d
            squares[j] += d * d
    n = len(blocks)
    spread = [(q - s * s / n) / (n - 1) for s, q in zip(sums, squares)]
    return {name: s / n / (v / n) ** 0.5 for name, s, v in zip(names, sums, spread) if v > 1e-12}


def largest(job):
    question, names = job
    development, final = (finder.counted(finder.load([name]))[0] for name in names)
    groups, rng = finder.QUESTIONS[question], random.Random(7)
    numbers = leans(final, groups)
    real = lean(*numbers)
    name = max(real, key=lambda k: abs(real[k]))
    luck = [max(map(abs, lean(*numbers, rng).values())) for _ in range(SHUFFLES)]
    before = lean(*leans(development, groups)).get(name, 0.0)
    return question, name, real[name], len(real), (1 + sum(v >= abs(real[name]) for v in luck)) / (1 + SHUFFLES), before


def words(right, area):
    return "right {:.0%} [{:.0%}, {:.0%}]   area {:.2f} [{:.2f}, {:.2f}]   ".format(*right, *area) + finder.verdict(right[1:], area[1:])


def main():
    names = sys.argv[1:3]
    final = finder.counted(finder.load([names[1]]))[0]
    jobs = [("new finder", q, run, names) for q in (MAIN, WHY) for run in sorted({r["run"] for r in final})] + [("planted", MAIN, None, names)]
    with ProcessPoolExecutor(min(len(jobs) + 2, (os.cpu_count() or 2) // 2)) as pool:
        most = pool.map(largest, [(q, names) for q in (MAIN, WHY)])
        for what, question, left_out, right, area in pool.map(work, jobs):
            print(f"{what:10} {question:22} {'tried on ' + left_out if left_out else 'in all final sessions':22} {words(right, area)}")
        for question, name, t, of, luck, before in most:
            print(f"most lean  {question:22} {name}: t {t:.1f} in the final sessions, {before:.1f} in the development sessions. Luck gives as much among {of} numbers in {luck:.0%} of shuffles")
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "finder.json")) as f:
        fixed = json.load(f)
    for name, both in finder.judge(fixed, final)["questions"].items():
        for time, answer in both.items():
            print(f"each task  {name:30} {time:13} " + ", ".join(f"{task} {share:.0%}" for task, share in answer["by_task"].items()))


if __name__ == "__main__":
    main()
