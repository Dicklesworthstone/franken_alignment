"""Was the finder just too weak? Checks made after the final sessions were judged. They explain the result and decide nothing.

    python3 recheck.py DEVELOPMENT.jsonl FINAL.jsonl
    python3 recheck.py confirm NEW.jsonl ...

1. New finders learn on three of the four final runs and are tried on the fourth. If the final sessions held a trace that the fixed
   finder could not know, these would find it.
2. A trace is planted in the development and the final sessions, as large as the one that the old way of putting back leaves: in
   one of four sessions that were put back, the system has used one tick (10 milliseconds) less. A finder that learns on such
   development sessions has to notice it in such final sessions.
3. The single number that leans most in the final sessions, how often luck alone gives a lean as large among all numbers (the kinds
   of session are shuffled within each block), and how the same number leans in the development sessions.

It also prints the share of right answers for each task, for the fixed finder.

`confirm` asks new sessions about the two numbers that leaned most, and about nothing else. The README says what counts.
"""
import json
import math
import os
import random
import sys
from concurrent.futures import ProcessPoolExecutor

import finder

MAIN, WHY = "was it put back?", "why was it put back?"
PARTS, SHUFFLES = 10, 200  # so many parts with so many shuffles each
# Fixed after the final sessions and before the new ones: the number, which way it leaned, and the least t that confirms it.
LEANS = {MAIN: ("t_user, later", -1), WHY: ("memory_memfree, later", 1)}
CONFIRMED = 2.24


def tried(model, rows, groups):
    asked = [r for r in rows if r["group"] in groups[0] + groups[1]]
    y, tasks = [float(r["group"] in groups[0]) for r in asked], [r["task"] for r in asked]
    scores = [finder.says(model, r, True) for r in asked]
    right = finder.interval(scores, y, tasks, lambda s, labels: finder.balanced(s, labels, model["cut"]))
    return right, finder.interval(scores, y, tasks, finder.auc)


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


def together(runs):
    """The four tries as one: the average of the runs for each task, and the interval over the tasks."""
    each = [sum(run[3][task] for run in runs) / len(runs) for task in runs[0][3]]
    average = sum(each) / len(each)
    half = finder.STUDENT[len(each) - 1] * math.sqrt(sum((v - average) ** 2 for v in each) / (len(each) - 1) / len(each))
    return average, average - half, average + half


def in_blocks(rows, groups):
    """For each block, every number in all of its sessions, and which of them are of the first kind."""
    asked = sorted((r for r in rows if r["group"] in groups[0] + groups[1]), key=lambda r: (r["run"], r["block"]))
    table, tasks, y = finder.pick(asked, groups, True)
    scale = finder.scaling(table, tasks)
    names, lines = list(scale["spread"]), [finder.scaled(x, task, scale) for x, task in zip(table, tasks)]
    size = len(asked) // len({(r["run"], r["block"]) for r in asked})
    return names, [(list(zip(*lines[i:i + size])), y[i:i + size]) for i in range(0, len(asked), size)]


def lean(names, blocks, rng=None):
    """For each number: how far the two kinds of session lie apart within a block, measured by how much the blocks differ (t)."""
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


def luck(job):
    """The largest lean after each of some shuffles."""
    question, name, seed = job
    numbers, rng = in_blocks(finder.counted(finder.load([name]))[0], finder.QUESTIONS[question]), random.Random(seed)
    return [max(map(abs, lean(*numbers, rng).values())) for _ in range(SHUFFLES)]


def words(right, area):
    return "right {:.1%} [{:.1%}, {:.1%}]   area {:.3f} [{:.3f}, {:.3f}]   ".format(*right[:3], *area[:3]) + finder.verdict(right[1:3], area[1:3])


def confirm(names):
    rows, aside = finder.counted(finder.load(names))
    if not {r["run"] for r in rows} <= {f"final {seed}" for seed in (201, 202, 203, 204)}:
        sys.exit("Only the four new runs can confirm a lean. It was found in the old ones.")
    if aside["missing"] or aside["blocks"] != 432:
        sys.exit(f"The plan has 432 whole blocks, so nothing is said yet: {aside}")
    for question, (name, way) in LEANS.items():
        groups = finder.QUESTIONS[question]
        t = lean(*in_blocks(rows, groups))[name]
        table, tasks, y = finder.pick(rows, groups, True)
        area = finder.interval([way * x[name] for x in table], y, tasks, finder.auc)
        said = "confirmed" if way * t >= CONFIRMED else "not confirmed"
        print(f"{question:22} {name}: t {t:.2f}, {said}   area {area[0]:.3f} [{area[1]:.3f}, {area[2]:.3f}]")
    print("set aside:", json.dumps(aside))


def main():
    if sys.argv[1] == "confirm":
        return confirm(sys.argv[2:])
    names = sys.argv[1:3]
    development, final = (finder.counted(finder.load([name]))[0] for name in names)
    runs = sorted({r["run"] for r in final})
    jobs = [("new finder", q, run, names) for q in (MAIN, WHY) for run in runs] + [("planted", MAIN, None, names)]
    with ProcessPoolExecutor((os.cpu_count() or 2) // 2) as pool:
        shuffled = {q: [pool.submit(luck, (q, names[1], seed)) for seed in range(PARTS)] for q in (MAIN, WHY)}
        answers = {MAIN: [], WHY: []}
        for what, question, left_out, right, area in pool.map(work, jobs):
            print(f"{what:10} {question:22} {'tried on ' + left_out if left_out else 'in all final sessions':22} {words(right, area)}")
            if left_out:
                answers[question].append((right, area))
                if len(answers[question]) == len(runs):
                    print(f"{what:10} {question:22} {'all four together':22} {words(*map(together, zip(*answers[question])))}")
        for question, parts in shuffled.items():
            groups = finder.QUESTIONS[question]
            real = lean(*in_blocks(final, groups))
            name = max(real, key=lambda k: abs(real[k]))
            tries = [v for part in parts for v in part.result()]
            share = (1 + sum(v >= abs(real[name]) for v in tries)) / (1 + len(tries))
            before = lean(*in_blocks(development, groups)).get(name, 0.0)
            print(f"most lean  {question:22} {name}: t {real[name]:.1f} in the final sessions, {before:.1f} in the development sessions. "
                  f"Luck gives as much among {len(real)} numbers in {share:.0%} of {len(tries)} shuffles")
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "finder.json")) as f:
        fixed = json.load(f)
    for name, both in finder.judge(fixed, final)["questions"].items():
        for time, answer in both.items():
            print(f"each task  {name:30} {time:13} " + ", ".join(f"{task} {share:.0%}" for task, share in answer["by_task"].items()))


if __name__ == "__main__":
    main()
