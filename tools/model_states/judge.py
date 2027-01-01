#!/usr/bin/env python3
"""Answers the three questions of PLAN.md from the files that series.sh wrote.

    python3 judge.py WORK_DIR

It needs nothing but Python. What is missing counts as a no, and an incomplete series is refused.
"""
import json
import statistics
import sys
from pathlib import Path

BITS = {
    "exact": 32, "leading:7": 16, "leading:3": 12, "leading:0": 9, "whole": 8.25,
    "learned:64": 16, "learned:32": 8, "learned:16": 4, "learned:8": 2, "learned:4": 1, "learned:2": 0.5,
}
OTHER = "states of another text"
TEXTS, WORDS, HEADS = 40, 64, 112
LARGEST_GAP, FEWEST_HEADS = 0.01, 101
LEAST_AGREE, MOST_LOST_BITS = 0.95, 0.05


def lines(path):
    return [json.loads(line) for line in Path(path).read_text().splitlines()]


def few_directions(head, estimate):
    """The measured interval lies below the one of the shuffled copy."""
    measured, shuffled = head["measured"], head["shuffled"]
    if isinstance(measured, str) or isinstance(shuffled, str):
        return False
    below, above = measured[estimate]["interval"], shuffled[estimate]["interval"]
    return bool(below and above and below[1] < above[0])


def good_enough(total):
    return total["agree_interval"][0] >= LEAST_AGREE and total["lost_bits"] <= MOST_LOST_BITS


def judge(dimensions, kept, going_on):
    heads = [line for line in dimensions if line["kind"] == "head"]
    if len(heads) != HEADS or dimensions[-1]["kind"] != "complete":
        raise SystemExit(f"{len(heads)} of {HEADS} heads were measured")
    totals = {line["copy"]: line for line in going_on if line["kind"] == "total"}
    rows = [line for line in going_on if line["kind"] == "text"]
    if set(totals) != {*BITS, OTHER} or any(total["texts"] != TEXTS for total in totals.values()):
        raise SystemExit("not every copy was continued for every text")
    if len(rows) != TEXTS * len(totals) or any(row["words"] != WORDS for row in rows):
        raise SystemExit("not every text was continued with every word")
    spread = {}
    for line in kept:
        if line["kind"] == "kept":
            if abs(line["bits_per_value"] - BITS[line["copy"]]) > 0.001:
                raise SystemExit(f"{line['copy']} takes {line['bits_per_value']} bits")
            # A head whose states never change has no spread that a copy could lose.
            spread.setdefault(line["copy"], []).extend(part for part in line["spread_kept"] if part is not None)
    if set(spread) != set(BITS):
        raise SystemExit("not every copy says what it kept")

    exact = totals["exact"]
    works = exact["texts_with_the_same_words"] == TEXTS and exact["largest_score_gap"] <= LARGEST_GAP
    counts = {name: sum(few_directions(head, name) for head in heads) for name in ("spread", "neighbours")}
    good = [copy for copy in BITS if good_enough(totals[copy])]
    return {
        "works": works,
        "heads_with_few_directions": counts,
        "few_directions": min(counts.values()) >= FEWEST_HEADS,
        "good": good,
        "smallest": min(good, key=BITS.get) if good else None,
        "eight_times_smaller_is_good_enough": "learned:8" in good,
        "totals": totals,
        "spread_kept": {copy: statistics.median(parts) for copy, parts in spread.items()},
        "median": {
            name: {
                part: statistics.median(head[part][name]["value"] for head in heads if not isinstance(head[part], str))
                for part in ("measured", "shuffled")
            }
            for name in ("spread", "neighbours")
        },
        "not_measured": sum(isinstance(head["measured"], str) for head in heads),
    }


def report(found):
    yes = {True: "yes", False: "no"}
    counts, median = found["heads_with_few_directions"], found["median"]
    yield f"1. Does the chain work? {yes[found['works']]}. Exact copy: " \
        f"{found['totals']['exact']['texts_with_the_same_words']} of {TEXTS} texts go on with the same " \
        f"{WORDS} words, largest score gap {found['totals']['exact']['largest_score_gap']:.2g}."
    yield f"2. Do the states use few directions? {yes[found['few_directions']]}. Below the shuffled copy: " \
        f"{counts['spread']} of {HEADS} heads by spread, {counts['neighbours']} by neighbours, " \
        f"{found['not_measured']} could not be measured."
    for name, both in median.items():
        yield f"   Median head of 128 numbers, {name}: {both['measured']:.1f}, shuffled {both['shuffled']:.1f}."
    yield f"3. Smallest copy that is good enough: {found['smallest']}. " \
        f"Eight times smaller (learned:8): {yes[found['eight_times_smaller_is_good_enough']]}."
    yield ""
    yield "| Copy | Bits | Spread kept (median head) | Same word [95%] | Lost bits for each word | All 64 words the same | Good enough |"
    yield "|---|---|---|---|---|---|---|"
    for copy in [*sorted(BITS, key=BITS.get, reverse=True), OTHER]:
        total = found["totals"][copy]
        low, high = total["agree_interval"]
        kept = f"{found['spread_kept'][copy]:.2%}" if copy in BITS else ""
        yield f"| {copy} | {BITS.get(copy, '')} | {kept} | {total['agree']:.1%} [{low:.1%}, {high:.1%}] | " \
            f"{total['lost_bits']:.3f} | {total['texts_with_the_same_words']} of {TEXTS} | " \
            f"{yes[copy in found['good']] if copy in BITS else ''} |"


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    work = Path(sys.argv[1])
    found = judge(*(lines(work / f"{name}.jsonl") for name in ("dimensions", "kept", "go-on")))
    print("\n".join(report(found)))
