"""Do the counters in results/machine.jsonl lean the same way in every group of sessions? Exploratory.

    python3 lean.py results/machine.jsonl

The groups are the first run, and the later runs with and without freezing. Sessions are shuffled only within their
group. A finder with one cut is fitted on the first run and tried on the later ones, which it has not seen.
"""
import json
import random
import sys

from machine import auc

FIRST = 20261227


def grew(r, key):
    return float(r["after"][key]) - float(r["before"][key])


def pooled(groups):
    weights = [len(x) * len(y) / (len(x) + len(y)) for x, y in groups]
    return sum(w * auc(x, y) for w, (x, y) in zip(weights, groups)) / sum(weights)


def right(rows, key, cut):
    put_back = [grew(r, key) <= cut for r in rows if r["arm"] == "put back"]
    others = [grew(r, key) > cut for r in rows if r["arm"] != "put back"]
    return (sum(put_back) / len(put_back) + sum(others) / len(others)) / 2


def main():
    rows = [json.loads(line) for line in open(sys.argv[1])]
    first, later = [r for r in rows if r["run"] == FIRST], [r for r in rows if r["run"] != FIRST]
    split = [first, [r for r in later if r["frozen"]], [r for r in later if not r["frozen"]]]
    rng = random.Random(0)
    for key in ("uptime", "wall", "last_pid", "cpu", "interrupts"):
        groups = [([grew(r, key) for r in g if r["arm"] == "put back"], [grew(r, key) for r in g if r["arm"] != "put back"]) for g in split]
        got, more = pooled(groups), 0
        for _ in range(4000):
            shuffled = []
            for x, y in groups:
                both = x + y
                rng.shuffle(both)
                shuffled.append((both[:len(x)], both[len(x):]))
            more += abs(pooled(shuffled) - 0.5) >= abs(got - 0.5) - 1e-9
        drawn = sorted(pooled([(rng.choices(x, k=len(x)), rng.choices(y, k=len(y))) for x, y in groups]) for _ in range(2000))
        cut = max({grew(r, key) for r in first}, key=lambda c: right(first, key, c))
        on_later = right(later, key, cut)
        tried = sorted(right(rng.choices(later, k=len(later)), key, cut) for _ in range(2000))
        print(f"{key:11} {got:.2f} [{drawn[50]:.2f}, {drawn[1949]:.2f}] p {(more + 1) / 4001:.3f}; cut from the first run: right {right(first, key, cut):.0%} there, {on_later:.0%} [{tried[50]:.0%}, {tried[1949]:.0%}] on the later runs")


if __name__ == "__main__":
    main()
