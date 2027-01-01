#!/usr/bin/env python3
"""The average error of each copy, over the places whose states differ between texts at all.

    error_later.py WORK_DIR > error-later.json

Written on 2027-01-01, after judge.py had answered. judge.py divides by the spread of the states, and in one of the 56
places every text has the same state. So its `error` is infinite or no number, and question 3 of PLAN.md got no answer.
This file changes nothing in judge.py. It leaves such places out and prints the rest with the same formula.
"""
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

from judge import COPIES, SIDES, SMALL_ERROR, Test, load
from scenes import situations, texts


def errors(states, full, rows):
    """The squared error as a share of the spread, for each layer and side. None where there is no spread."""
    middle = full[rows].mean(0, dtype=float)
    spread = ((full[rows] - middle) ** 2).sum((0, 3), dtype=float)
    lost = ((states[rows] - full[rows]) ** 2).sum((0, 3), dtype=float)
    return np.divide(lost, spread, out=np.full(spread.shape, np.nan), where=spread > 0)


def one(job):
    work, group, name, every = job
    manifest = json.loads((work / "states" / "other.json").read_bytes())
    shape = manifest["model"]
    entries = list(zip(manifest["measured"], situations(every), strict=True))
    full, states = (load(work / "copies" / folder / copy, entries, shape, every)
                    for folder, copy in (("other", "exact"), (group, name)))
    return errors(states, full, Test(every).rows)


def later(work, every=None, copies=COPIES, at_once=6):
    every = every or texts()
    jobs = [(work, group, name, every) for group, names in copies.items() for name in names]
    answers = []
    with ProcessPoolExecutor(at_once) as pool:
        for (_, group, name, _), error in zip(jobs, pool.map(one, jobs)):
            average = float(np.nanmean(error))
            answers.append({
                "directions": group, "copy": name, "error": average, "middle_place": float(np.nanmedian(error)),
                "largest": float(np.nanmax(error)), "small": average <= SMALL_ERROR,
            })
    same = [f"{layer + 1} {SIDES[side]}" for layer, side in np.argwhere(np.isnan(error))]
    return {"places": int(np.isfinite(error).sum()), "left_out_because_all_texts_are_the_same": same, "copies": answers}


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    json.dump(later(Path(sys.argv[1])), sys.stdout, indent=1)
    print()
