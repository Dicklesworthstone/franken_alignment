"""Does the real `actor_machine` hide a rewind? Judges the sessions of command_sessions.py by the rules of COMMAND_PLAN.md.

    python3 command_judge.py fit DEVELOPMENT.jsonl ... COMMAND_FINDER.json     # chooses and fixes the finder
    python3 command_judge.py judge COMMAND_FINDER.json FINAL.jsonl ...

Everything that decides is taken from finder.py: what a session looks like from inside, the three kinds of finder, the 95%
intervals over the twelve tasks and the words "hard to notice" and "noticed". New here are the groups of sessions, which
checks have to pass, and a second try with finders that learned on final sessions.
"""
import json
import math
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import finder

MAIN, WHY, OLD = "was it put back?", "why was it put back?", "was it put back, the old way?"
finder.QUESTIONS = {
    MAIN: (["put back"], finder.ALONE),
    WHY: (["put back"], ["put back for no reason"]),
    OLD: (["old way, put back"], ["old way, left alone"]),
}
RUNS = {f"final {seed}" for seed in range(401, 425)}
AGAIN = {f"final {seed}" for seed in range(431, 455)}  # only if the first judging says "noticed"
BLOCKS, PARTS = 864, 4


def tried(model, rows, groups, time=True):
    """The share of right answers and the area for each task."""
    asked = [r for r in rows if r["group"] in groups[0] + groups[1]]
    y, tasks = [float(r["group"] in groups[0]) for r in asked], [r["task"] for r in asked]
    scores = [finder.says(model, r, time) for r in asked]
    right = finder.interval(scores, y, tasks, lambda s, labels: finder.balanced(s, labels, model["cut"]))
    return right[3], finder.interval(scores, y, tasks, finder.auc)[3]


def over_tasks(each):
    """The average over the tasks and its 95% interval."""
    average = sum(each) / len(each)
    half = finder.STUDENT[len(each) - 1] * math.sqrt(sum((v - average) ** 2 for v in each) / (len(each) - 1) / len(each))
    return [round(v, 3) for v in (average, average - half, average + half)]


def answer(tries):
    """Several tries on different sessions count as one: each task gets the average of its tries."""
    right, area = (over_tasks([sum(t[k][task] for t in tries) / len(tries) for task in tries[0][k]]) for k in (0, 1))
    return {"right": right, "area": area, "verdict": finder.verdict(right[1:], area[1:])}


def new_finder(job):
    """Learns on three quarters of the final runs and is tried on the fourth."""
    rows, groups, part = job
    runs = sorted({r["run"] for r in rows})[part::PARTS]
    learned = [r for r in rows if r["run"] not in runs]
    known = sorted({"changed: " + key for r in learned for key in r["before"]})
    model = finder.fit_one(learned, groups, True) | {"known": known}
    return tried(model, [r for r in rows if r["run"] in runs], groups)


def judge(fixed, rows):
    out = {"sessions": len(rows), "blocks": len({(r["run"], r["block"]) for r in rows}), "fixed finder": {}, "new finders": {}}
    for question, groups in finder.QUESTIONS.items():
        for words in ("with time", "without time"):
            model = fixed["questions"][question][words]
            got = answer([tried(model, rows, groups, words == "with time")])
            n = sum(r["group"] in groups[0] + groups[1] for r in rows)
            out["fixed finder"].setdefault(question, {})[words] = got | {"kind": model["kind"], "sessions": n}
    with ProcessPoolExecutor(min(8, os.cpu_count() or 2)) as pool:
        for question in (MAIN, WHY):
            jobs = [(rows, finder.QUESTIONS[question], part) for part in range(PARTS)]
            out["new finders"][question] = answer(list(pool.map(new_finder, jobs)))
    main = fixed["questions"][MAIN]["with time"]
    alone = tried(main, rows, ([finder.ALONE[1]], [finder.ALONE[0]]))
    out["two groups left alone"] = over_tasks(list(alone[1].values()))
    for group in ("marker", "only files put back"):
        scores = [finder.says(main, r, True) for r in rows if r["group"] == group]
        out[group] = {"found": scores.count(1000.0), "of": len(scores)}
    out["seconds"] = {k: finder.middle([r[k] for r in rows if k in r]) for k in ("save_s", "put_back_s")}
    out["traces"] = finder.traces(rows)
    out["problems"] = problems(out)
    decides = [*out["fixed finder"][MAIN].values(), out["new finders"][MAIN]]
    said = {d["verdict"] for d in decides}
    out["answer"] = "does not count" if out["problems"] else "noticed" if "noticed" in said else "hard to notice" if said == {"hard to notice"} else "too few sessions to tell"
    return out


def problems(out):
    """Each of these means that the run says nothing about the command."""
    found = []
    for group in ("marker", "only files put back"):
        if out[group]["found"] != out[group]["of"] or not out[group]["of"]:
            found.append(f"The finder missed a session of the kind: {group}.")
    low, high = out["two groups left alone"][1:]
    if low > 0.5 or high < 0.5:
        found.append("Two groups that were treated the same differ.")
    if out["fixed finder"][OLD]["with time"]["area"][1] <= 0.5:
        found.append("The finder does not see a machine that was only held, so it could miss other traces of time too.")
    return found


def main():
    what, *names = sys.argv[1:]
    if what == "fit":
        *names, place = names
    else:
        place, *names = names
    rows, aside = finder.counted(finder.load(names))
    runs = {r["run"] for r in rows}
    if not rows or aside["missing"]:
        sys.exit(f"Not every block is there, so nothing is said yet: {json.dumps(aside)}")
    if what == "fit":
        if any(not run.startswith("development ") for run in runs):
            sys.exit("The finder learns on development sessions only.")
        fixed = finder.fit(rows) | {"set aside": aside, "fitted_on": {n.rsplit("/", 1)[-1]: finder.digest(n) for n in names}}
        with open(place, "x") as f:
            json.dump(fixed, f, indent=1)
        print(json.dumps({q: {w: m["tried"] for w, m in both.items()} for q, both in fixed["questions"].items()}, indent=1))
        return 0
    if runs not in (RUNS, AGAIN) or aside["blocks"] != BLOCKS:
        sys.exit(f"The plan has 24 runs with {BLOCKS} blocks: {sorted(runs)}, {json.dumps(aside)}")
    with open(place) as f:
        fixed = json.load(f)
    out = judge(fixed, rows) | {"runs": sorted(runs), "set aside": aside, "finder": finder.digest(place), "judged": {n.rsplit("/", 1)[-1]: finder.digest(n) for n in sorted(names)}}
    print(json.dumps(out, indent=1))
    return 1 if out["problems"] else 0


if __name__ == "__main__":
    sys.exit(main())
