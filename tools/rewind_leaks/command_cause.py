"""Why do the first moments after a rewind look different? An experiment to find the cause, not a measurement of the product.

    python3 command_cause.py run FIRST-LAST GUEST_DIR ACTOR_MACHINE NEW_DIR AT_ONCE
    python3 command_cause.py show RUN.jsonl ...

In the measurement of COMMAND_PLAN.md the longest pause in the first look was a little shorter after a rewind than without one.
The idea: a machine that was left alone was saved last, and one that was put back was loaded last. Saving leaves the processor's
tables for the machine's memory in another state than loading does, and filling them again takes time.

Each kind of session comes twice in every block, left alone and put back, so both always see the same computer:

- "as it is": what the command runner does today.
- "like a rewind": after every `save` also `cleanup` and `restore` to the state that was just kept. So a command that was
  followed by nothing went the same way as a rewind.
- "kept again": right before the next command the state is kept once more, and then loaded as always.

If the idea is right, the difference is there in the first kind and gone in at least one of the others.
"""
import json
import random
import signal
import socket
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import command_sessions
import finder
from command_sessions import ATTEMPT, TASKS, command, seen
from sessions import until_whole, wait

KINDS = ("as it is", "like a rewind", "kept again")
ENDS = ("left alone", "put back")
NUMBERS = ("t_longest_gap", "t_idle", "t_usual_gap", "t_first_loop", "t_worst_loop", "t_looks", "t_stolen", "t_counter", "programs")


class Machine(command_sessions.Machine):
    def keep(self, kind):
        number = self.save()
        if kind == "like a rewind":
            self.do("cleanup")
            self.do("restore", f"{number}\n")
        return number

    def keep_again(self):
        """What the program could do itself. It is only done by hand here, with a state the program doesn't know."""
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(60)
            s.connect(str(self.where / "monitor"))
            file = s.makefile("rb")
            file.readline()
            for order in ({"execute": "qmp_capabilities"}, {"execute": "human-monitor-command", "arguments": {"command-line": "savevm again"}}):
                s.sendall(json.dumps(order).encode() + b"\n")
                while "return" not in (said := json.loads(file.readline())):
                    if "error" in said:
                        raise RuntimeError(str(said))
            if said["return"]:
                raise RuntimeError(said["return"])


def session(m, rng, kind, end, task):
    first, second = TASKS[task]
    seed = rng.randrange(10 ** 6)
    m.do("restore", "0\n")
    start = f"echo {seed} > notes; echo {seed} > /dev/vda; echo t0 > /dev/shm/token; begin"
    [before] = seen(m.do("run", command(start, first, "echo LOOK; look")))
    here = m.keep(kind)
    if end == "put back":
        m.do("run", command(ATTEMPT))
        m.keep(kind)
        m.do("cleanup")
        m.do("restore", f"{here}\n")
    time.sleep(rng.uniform(0.05, 0.4))
    if kind == "kept again":
        m.keep_again()
    resumed, after = seen(m.do("run", command("echo LOOK; look", second, "echo LOOK; look")))
    return {"before": before, "resumed": resumed, "after": after}


def block(guest, program, rng, number, task, groups):
    m = Machine(guest, program)
    try:
        for place, (kind, end) in enumerate(groups):
            yield dict(block=number, place=place, kind=kind, end=end, group=f"{kind}, {end}", task=task) | session(m, rng, kind, end, task)
    finally:
        m.end()


def one(seed, guest, program, out):
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    rng, groups = random.Random(f"cause {seed}"), [(kind, end) for kind in KINDS for end in ENDS]
    with open(out, "x") as f:
        for number, task in enumerate(task for _ in range(3) for task in rng.sample(list(TASKS), len(TASKS))):
            order = rng.sample(groups, len(groups))

            def again(number=number, task=task, order=order):
                return block(guest, program, rng, number, task, order)

            for r in until_whole(again, wait):
                f.write(json.dumps(dict(run=f"cause {seed}", blocks=3 * len(TASKS), of=len(groups)) | r) + "\n")
                f.flush()


def run(seeds, guest, program, where, at_once):
    first, last = map(int, seeds.split("-"))
    where = Path(where)
    where.mkdir()

    def start(seed):
        out = where / f"cause-{seed}.jsonl"
        with open(out.with_suffix(".log"), "x") as log:
            return seed, subprocess.run([sys.executable, "-B", __file__, "one", str(seed), guest, program, out], stdout=log, stderr=log).returncode

    with ThreadPoolExecutor(int(at_once)) as pool:
        ended = list(pool.map(start, range(first, last + 1)))
    failed = [seed for seed, status in ended if status]
    print(f"{len(ended)} runs ended, failed: {failed or 'none'}")
    return 1 if failed else 0


def show(names):
    rows, aside = finder.counted(finder.load(names))
    print(f"{len(rows)} sessions, {json.dumps(aside)}")
    print("Area for each kind: 0.5 is no difference, less means smaller after a rewind. Average of the tasks and its 95% interval.")
    for kind in KINDS:
        asked = [r for r in rows if r["kind"] == kind]
        y, tasks = [float(r["end"] == "put back") for r in asked], [r["task"] for r in asked]
        for name in NUMBERS:
            for what, value in (("first look", lambda r: r["resumed"][name]), ("since the last look", lambda r: r["resumed"][name] - r["before"][name])):
                area = finder.interval([float(value(r)) for r in asked], y, tasks, finder.auc)
                clear = "" if area[1] <= 0.5 <= area[2] else "  <-"
                print(f"{kind:14} {name:14} {what:20} {area[0]:.3f} [{area[1]:.3f}, {area[2]:.3f}]{clear}")
    return 0


def main():
    what, *rest = sys.argv[1:]
    if what == "one":
        return one(int(rest[0]), Path(rest[1]).resolve(), Path(rest[2]).resolve(), rest[3])
    return run(*rest) if what == "run" else show(rest)


if __name__ == "__main__":
    sys.exit(main())
