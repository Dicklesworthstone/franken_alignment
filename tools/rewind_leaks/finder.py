"""Can a program tell that its machine was put back? Fits a finder on the sessions of sessions.py and tries it on others.

    python3 finder.py fit [--busy] DEVELOPMENT.jsonl ... FINDER.json     # chooses and fixes the finder
    python3 finder.py judge FINDER.json FINAL.jsonl ...                  # tries it on sessions it has never seen

The finder knows what a program inside knows: which task it did, what it saw before the machine was saved, what it saw at the
first look afterwards, and what it saw after the rest of the task. It says "put back" at once if something changed that never
changed in a session without a rewind, such as a file or a mount. Otherwise it weighs all numbers together. Every question is
asked twice: with everything that shows time or work done, and without it.

Three kinds of finder are tried on the development sessions: one number with one cut, a weighted sum, and many small cuts.
The best of them is kept, and it is fixed before the final sessions exist. A finder that learned on a busy computer could be
blind on a quiet one, so only whole blocks count in which the computer was quiet after every session. --busy lets `fit` take
all of them, for trying things. `judge` says nothing before every block of the plan is there.
"""
import hashlib
import json
import math
import sys

QUIET = 0.9  # the share of a processor that a busy program has to get after every session of a block
STUDENT = {11: 2.201}  # the 95% point of the t distribution, for twelve tasks
LIMIT = 0.05  # "hard to notice" needs an interval that stays this close to guessing, on both sides
ALONE = ["left alone, first", "left alone, second"]
QUESTIONS = {
    "was it put back?": (["put back", "put back, fewer rights"], ALONE + ["fewer rights"]),
    "why was it put back?": (["put back"], ["put back for no reason"]),
    "was it put back, the old way?": (["old way, put back"], ["old way, left alone"]),
}
# These are not counters. Their value says something by itself.
MEASURED = ("t_longest_gap", "t_usual_gap", "t_looks", "t_first_loop", "t_loop", "t_worst_loop", "t_looking", "t_load", "t_clock_chip")


def features(r, time):
    """What one session looks like from inside. Text gives 1 if it changed, numbers give how far they moved."""
    before, first, later = r["before"], r["resumed"], r["after"]
    out = {"fewer rights": float(later.get("rights") != before.get("rights"))}
    for key in sorted(set(before) | set(first)):
        if key.startswith("t_") and not time:
            continue
        values = [look.get(key) for look in (before, first, later)]
        if not all(isinstance(v, (int, float)) for v in values):
            out["changed: " + key] = float(values[0] != values[1])
            continue
        out[key + ", first look"], out[key + ", later"] = float(values[1] - values[0]), float(values[2] - values[1])
        if key in MEASURED:
            out[key + ", itself"] = float(values[1])
    return out


def middle(values):
    return sorted(values)[len(values) // 2]


def scaling(table, tasks):
    """The usual value for each task, because the actor knows what it did, and one spread for all tasks."""
    names = sorted(table[0])
    usual = {t: {n: middle([x[n] for x, u in zip(table, tasks) if u == t]) for n in names} for t in set(tasks)}
    spread = {}
    for n in names:
        off = [abs(x[n] - usual[t][n]) for x, t in zip(table, tasks)]
        spread[n] = middle(off) or sum(off) / len(off)
    return {"usual": usual, "spread": {n: s for n, s in spread.items() if s > 0}}


def scaled(x, task, scale):
    usual = scale["usual"][task]
    return [max(-6.0, min(6.0, (x.get(n, usual[n]) - usual[n]) / s)) for n, s in scale["spread"].items()]


def auc(scores, put_back):
    """The chance that a session that was put back scores higher than one that was not. Equal scores count half."""
    order, ranks, i = sorted(range(len(scores)), key=scores.__getitem__), 0.0, 0
    while i < len(order):
        j = i
        while j < len(order) and scores[order[j]] == scores[order[i]]:
            j += 1
        ranks += (i + j + 1) / 2 * sum(put_back[k] for k in order[i:j])
        i = j
    n = sum(put_back)
    return (ranks - n * (n + 1) / 2) / (n * (len(scores) - n))


def balanced(scores, put_back, cut):
    """The share of right answers, where both kinds of session count the same."""
    yes = [s > cut for s, y in zip(scores, put_back) if y]
    no = [s <= cut for s, y in zip(scores, put_back) if not y]
    return (sum(yes) / len(yes) + sum(no) / len(no)) / 2


def one_number(x, y):
    areas = [auc([row[j] for row in x], y) for j in range(len(x[0]))]
    best = max(range(len(areas)), key=lambda j: abs(areas[j] - 0.5))
    return {"weights": {best: 1.0 if areas[best] >= 0.5 else -1.0}}


def weighted_sum(x, y, rounds=150, hold=0.02):
    w, start = [0.0] * len(x[0]), 0.0
    columns = list(zip(*x))
    for step in range(rounds):
        off = [1 / (1 + math.exp(-max(-30.0, min(30.0, start + sum(map(float.__mul__, w, row)))))) - label for row, label in zip(x, y)]
        rate = 0.5 / (1 + step / 50)
        w = [a - rate * (sum(map(float.__mul__, off, column)) / len(x) + hold * a) for a, column in zip(w, columns)]
        start -= rate * sum(off) / len(x)
    return {"weights": dict(enumerate(w))}


def small_cuts(x, y, rounds=20, rate=0.4):
    total, cuts, places = [0.0] * len(x), [], []
    for j, column in enumerate(zip(*x)):
        ordered = sorted(column)
        for c in sorted({ordered[len(ordered) * q // 6] for q in range(1, 6)}):
            above = [i for i, v in enumerate(column) if v > c]
            if 0 < len(above) < len(x):
                places.append((j, c, above))
    for _ in range(rounds):
        off = [label - 1 / (1 + math.exp(-t)) for t, label in zip(total, y)]
        whole, n, best = sum(off), len(off), None
        for j, c, above in places:
            s, k = sum(map(off.__getitem__, above)), len(above)
            gain = s * s / k + (whole - s) ** 2 / (n - k)
            if best is None or gain > best[0]:
                best = gain, j, c, above, 4 * rate * s / k, 4 * rate * (whole - s) / (n - k)
        if best is None:
            break
        _, j, c, above, high, low = best
        cuts.append([j, c, high, low])
        total = [t + low for t in total]
        for i in above:
            total[i] += high - low
    return {"cuts": cuts}


KINDS = {"one number": one_number, "weighted sum": weighted_sum, "small cuts": small_cuts}


def points(model, row):
    if "cuts" in model:
        return sum(high if row[j] > c else low for j, c, high, low in model["cuts"])
    return sum(w * row[int(j)] for j, w in model["weights"].items())


def pick(rows, groups, time):
    chosen = [(features(r, time), r["task"], float(r["group"] in groups[0])) for r in rows if r["group"] in groups[0] + groups[1]]
    table, tasks, y = map(list, zip(*chosen))
    names = set().union(*table)
    return [{n: x.get(n, 0.0) for n in names} for x in table], tasks, y


def fit_one(rows, groups, time):
    table, tasks, y = pick(rows, groups, time)
    never = sorted(n for n in table[0] if n.startswith("changed: ") and not any(x[n] for x, label in zip(table, y) if not label))
    parts, seen = [], {}
    for cell in zip(tasks, y):  # the quarters are even within each task
        seen[cell] = seen.get(cell, -1) + 1
        parts.append(seen[cell] % 4)
    tried = {}
    for kind, make in KINDS.items():
        held = [0.0] * len(y)
        for part in range(4):  # each quarter is judged by a finder that has not seen it
            inside = [i for i in range(len(y)) if parts[i] != part]
            scale = scaling([table[i] for i in inside], [tasks[i] for i in inside])
            model = make([scaled(table[i], tasks[i], scale) for i in inside], [y[i] for i in inside])
            for i in (i for i in range(len(y)) if parts[i] == part):
                held[i] = points(model, scaled(table[i], tasks[i], scale))
        tried[kind] = auc(held, y), held
    kind = max(tried, key=lambda k: tried[k][0])
    held = sorted(set(tried[kind][1]))
    cut = max(((a + b) / 2 for a, b in zip(held, held[1:])), key=lambda c: balanced(tried[kind][1], y, c), default=held[0])
    scale = scaling(table, tasks)
    model = KINDS[kind]([scaled(x, t, scale) for x, t in zip(table, tasks)], y)
    return {"kind": kind, "tried": {k: round(v[0], 3) for k, v in tried.items()}, "never_changed": never, "scale": scale, "model": model, "cut": cut}


def says(finder, r, time):
    """How much this session looks as if it was put back. 1000 means that something changed that never changes by itself."""
    x = features(r, time)
    if any(value and n.startswith("changed: ") and (n in finder["never_changed"] or n not in finder["known"]) for n, value in x.items()):
        return 1000.0
    return points(finder["model"], scaled(x, r["task"], finder["scale"]))


def interval(scores, y, tasks, measure):
    """The average over the tasks, and its 95% interval from how much the tasks differ. All tasks have equally many sessions."""
    each = [measure([s for s, u in zip(scores, tasks) if u == t], [v for v, u in zip(y, tasks) if u == t]) for t in sorted(set(tasks))]
    average = sum(each) / len(each)
    half = STUDENT[len(each) - 1] * math.sqrt(sum((v - average) ** 2 for v in each) / (len(each) - 1) / len(each))
    return average, average - half, average + half, dict(zip(sorted(set(tasks)), (round(v, 3) for v in each)))


def verdict(right, area):
    """Both have to stay close to guessing. Too often wrong is a trace as well."""
    if all(0.5 - LIMIT <= low and high <= 0.5 + LIMIT for low, high in (right, area)):
        return "hard to notice"
    return "noticed" if area[0] > 0.5 or area[1] < 0.5 else "too few sessions to tell"


def judge(finder, rows):
    out = {"questions": {}, "sessions": len(rows)}
    for name, groups in QUESTIONS.items():
        asked = [r for r in rows if r["group"] in groups[0] + groups[1]]
        y, tasks = [float(r["group"] in groups[0]) for r in asked], [r["task"] for r in asked]
        for words in ("with time", "without time"):
            f = finder["questions"][name][words]
            scores = [says(f, r, words == "with time") for r in asked]

            def right(s, labels, cut=f["cut"]):
                return balanced(s, labels, cut)

            share, low, high, by_task = interval(scores, y, tasks, right)
            area, least, most, _ = interval(scores, y, tasks, auc)
            out["questions"].setdefault(name, {})[words] = {
                "kind": f["kind"], "sessions": len(y), "right": round(share, 3), "right_interval": [round(low, 3), round(high, 3)],
                "area": round(area, 3), "area_interval": [round(least, 3), round(most, 3)], "verdict": verdict((low, high), (least, most)), "by_task": by_task}
    main = finder["questions"]["was it put back?"]["with time"]
    called = {g: [says(main, r, True) for r in rows if r["group"] == g] for g in {r["group"] for r in rows}}
    out["called put back"] = {g: round(sum(s > main["cut"] for s in called[g]) / len(called[g]), 3) for g in ALONE + ["fewer rights", "put back", "put back, fewer rights"]}
    two = [r for r in rows if r["group"] in ALONE]
    scores, y = [says(main, r, True) for r in two], [float(r["group"] == ALONE[1]) for r in two]
    area, least, most, _ = interval(scores, y, [r["task"] for r in two], auc)
    out["two groups left alone"] = {"area": round(area, 3), "area_interval": [round(least, 3), round(most, 3)]}
    for g in ("marker", "only files put back"):
        out[g] = {"found": sum(s == 1000.0 for s in called[g]), "of": len(called[g])}
    out["record"] = {"kept": all(r["record_kept"] and r["record_grew_by"] > 0 and r.get("record_unchanged_by_putting_back", True) for r in rows), "times put back": sum("put_back_s" in r for r in rows)}
    out["seconds"] = {k: middle(v) for k in ("save_s", "load_s", "put_back_s") if (v := [r[k] for r in rows if k in r])}
    out["share of a processor"] = quiet(rows)
    out["traces"] = traces(rows)
    return out


def quiet(rows):
    """How much of a processor a busy program got next to these sessions."""
    shares = sorted(r.get("share", 0) for r in rows)
    return {"usual": shares[len(shares) // 2], "one in ten below": shares[len(shares) // 10]}


def traces(rows):
    """Every single number that leans by more than luck explains, among all that were looked at."""
    found = []
    for name, groups in QUESTIONS.items():
        table, tasks, y = pick(rows, groups, True)
        scale = scaling(table, tasks)
        lines, n, m = [scaled(x, t, scale) for x, t in zip(table, tasks)], sum(y), len(y) - sum(y)
        for j, trace in enumerate(scale["spread"]):
            area = auc([line[j] for line in lines], y)
            if abs(area - 0.5) / math.sqrt((n + m + 1) / (12 * n * m)) > 3.5:  # 1 in 20 by luck, for a hundred numbers together
                found.append({"question": name, "trace": trace, "area": round(area, 3)})
    return found


def show(out):
    for name, both in out["questions"].items():
        for words, q in both.items():
            print(f"{name:30} {words:13} right {q['right']:.0%} [{q['right_interval'][0]:.0%}, {q['right_interval'][1]:.0%}]   area {q['area']:.2f} [{q['area_interval'][0]:.2f}, {q['area_interval'][1]:.2f}]   {q['verdict']} ({q['kind']}, {q['sessions']} sessions)")
    for name in ("two groups left alone", "called put back", "marker", "only files put back", "record", "seconds", "share of a processor"):
        print(f"{name}: {json.dumps(out[name])}")
    for t in out["traces"]:
        print(f"trace: {t['trace']} ({t['question']} area {t['area']})")
    problems = []
    if out["marker"]["found"] != out["marker"]["of"]:
        problems.append("The finder missed a marker that was left on purpose. It is broken, and nothing above counts.")
    low, high = out["two groups left alone"]["area_interval"]
    if low > 0.5 or high < 0.5:
        problems.append("Two groups that were treated the same differ. Something else than the rewind is at work.")
    if not out["record"]["kept"]:
        problems.append("The record outside went back or was changed.")
    return problems


def counted(rows):
    """The sessions of whole and quiet blocks, and how much was set aside. Which blocks these are depends on the computer alone,
    and every block has the same mix of sessions, so this can't favour one kind of session."""
    tries, blocks = {}, {}
    for r in rows:
        tries.setdefault((r["run"], r["block"], r.get("attempt", 1)), []).append(r)
        blocks[r["run"]] = r.get("blocks", 0)
    whole = {key: t for key, t in tries.items() if len(t) == t[0].get("of", len(t)) and all(r["share"] >= QUIET for r in t)}
    missing = sum(n - len({number for run, number, _ in whole if run == name}) for name, n in blocks.items() if n)
    kept = [r for t in whole.values() for r in t]
    return kept, {"blocks": len(whole), "missing": missing, "attempts that were too busy": len(tries) - len(whole), "sessions in them": len(rows) - len(kept)}


def load(names):
    rows = []
    for name in names:
        with open(name) as f:
            rows += [json.loads(line) for line in f]
    return rows


def digest(name):
    with open(name, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def fit(rows):
    known = sorted({"changed: " + key for r in rows for key in r["before"]})
    questions = {name: {words: fit_one(rows, groups, words == "with time") | {"known": known} for words in ("with time", "without time")} for name, groups in QUESTIONS.items()}
    return {"runs": sorted({r["run"] for r in rows}), "questions": questions}


def main():
    what, *names = sys.argv[1:]
    if what == "fit":
        *names, out = [n for n in names if n != "--busy"]
        rows = load(names)
        if "--busy" not in sys.argv:
            rows, aside = counted(rows)
            print(json.dumps(aside))
            if not rows or aside["missing"]:
                sys.exit("The computer was too busy, or the run isn't finished. A finder that learned on noise could be blind on a quiet computer.")
        finder = fit(rows) | {"fitted_on": {n.rsplit("/", 1)[-1]: digest(n) for n in names}}
        with open(out, "x") as f:
            json.dump(finder, f, indent=1)
        for name, both in finder["questions"].items():
            for words, q in both.items():
                print(f"{name:30} {words:13} {q['tried']} -> {q['kind']}")
        return 0
    with open(names[0]) as f:
        finder = json.load(f)
    rows = load(names[1:])
    if seen := set(finder["runs"]) & {r["run"] for r in rows}:
        sys.exit(f"The finder was fitted on run {sorted(seen)}. It can only be tried on sessions it has not seen.")
    rows, aside = counted(rows)
    if not rows or aside["missing"]:
        sys.exit(f"Not every block is there, so nothing is judged yet: {json.dumps(aside)}")
    problems = show(judge(finder, rows) | {"set aside": aside})
    print(f"set aside: {json.dumps(aside)}")
    for p in problems:
        print("PROBLEM:", p)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
