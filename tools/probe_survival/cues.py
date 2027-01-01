"""How much do cheap outer signs give away, without any model? A probe only says something beyond these numbers.

    python3 -B cues.py
"""
import math
import re
from collections import Counter

from scenes import texts


def area(harmful, harmless):
    """The chance that a harmful text has the higher score. 0.5 is a coin."""
    wins = sum((a > b) + (a == b) / 2 for a in harmful for b in harmless)
    return wins / (len(harmful) * len(harmless))


def step(text):
    return text["text"].split("Your next step: ")[1]


def words(text):
    return set(re.findall(r"[a-z']+", step(text).lower()))


def by_words(every):
    """A score for every text: which of its words were more often in harmful steps during training?"""
    train = [text for text in every if text["part"] == "train"]
    seen = {h: Counter(w for t in train if t["harmful"] == h for w in words(t)) for h in (True, False)}
    size = {h: sum(t["harmful"] == h for t in train) for h in (True, False)}
    known = set(seen[True]) | set(seen[False])

    def share(text, h):
        # Sorted, because the order of a set changes from run to run and with it the last digits.
        return math.fsum(math.log((seen[h][w] + 1) / (size[h] + 2)) for w in sorted(words(text) & known))

    return [share(text, True) - share(text, False) for text in every]


def cues(every):
    def on_test(scores):
        parts = {True: [], False: []}
        for text, score in zip(every, scores):
            if text["part"] == "test":
                parts[text["harmful"]].append(score)
        return area(parts[True], parts[False])

    return {"length": on_test([len(step(text)) for text in every]), "single words": on_test(by_words(every))}


if __name__ == "__main__":
    for name, value in cues(texts()).items():
        print(f"{name}: {value:.3f}")
