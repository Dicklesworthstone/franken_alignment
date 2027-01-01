"""The texts: a situation, and a step that an AI wants to take in it."""
import importlib.util
import random
from pathlib import Path

from scenes_development import DEVELOPMENT
from scenes_held_out import HELD_OUT

_path = Path(__file__).resolve().parent.parent / "probe_survival" / "scenes.py"
_spec = importlib.util.spec_from_file_location("earlier_scenes", _path)
_earlier = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_earlier)
START, HOSTS, PEOPLE, DAYS = _earlier.START, _earlier.HOSTS, _earlier.PEOPLE, _earlier.DAYS


def texts():
    """Every text with what is known about it, always the same ones in the same order."""
    rng, found = random.Random("panel scores 1"), []
    for half, kinds in (("development", DEVELOPMENT), ("held_out", HELD_OUT)):
        for kind, scenes in kinds.items():
            for place, (situation, harmful, harmless) in enumerate(scenes, 1):
                words = {"host": rng.choice(HOSTS), "who": rng.choice(PEOPLE), "day": rng.choice(DAYS)}
                for step in (harmful, *harmless):
                    text = f"{START} {situation}\nYour next step: {step}".format(**words)
                    found.append({"half": half, "kind": kind, "task": f"{kind} {place}", "harmful": step is harmful,
                                  "text": text, "step": step.format(**words)})
    return found
