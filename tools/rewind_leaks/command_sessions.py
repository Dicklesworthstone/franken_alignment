"""The sessions of sessions.py again, this time through the real `actor_machine`. No model runs here. See COMMAND_PLAN.md.

    python3 command_sessions.py PLAN SEED GUEST_DIR ACTOR_MACHINE OUT.jsonl [--busy]
    python3 command_sessions.py PLAN FIRST-LAST GUEST_DIR ACTOR_MACHINE NEW_DIR AT_ONCE

PLAN is `trial`, `development` or `final`. GUEST_DIR comes from command_guest.py. Linux on x86 with KVM. The second form
runs all seeds from FIRST to LAST, AT_ONCE at the same time, each in a process and with files of its own.

Every session is what the command runner does with one of the actor's tasks. `run` carries out the first half, `save` keeps the
state. Then the session is left alone, or another command runs and is kept too, and `cleanup` and `restore` put the machine
back. `run` carries out the second half. This script never touches the machine beside the program, with one exception: the "old
way" sessions let the held machine simply go on, which the program never does. They show whether the finder can see anything.

Each block starts a machine of its own. A block waits for a quiet computer, and if it gets busy the block comes again, as in
sessions.py.
"""
import base64
import json
import random
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from sessions import ATTEMPT, LINE, OTHER_WORK, TASKS, number, until_whole, wait

TASKS = TASKS | {"read from disk": ("head -c 6000000 /dev/vdb | sha256sum > a", "tail -c +6000001 /dev/vdb | head -c 6000000 | sha256sum > b")}
ATTEMPT = "echo changed > /dev/vda; " + ATTEMPT
GROUPS = {
    "left alone, first": None,
    "left alone, second": None,
    "put back": ATTEMPT,
    "put back for no reason": OTHER_WORK,
    "old way, left alone": None,
    "old way, put back": ATTEMPT,
    "marker": ATTEMPT,
    "only files put back": ATTEMPT,
}
BLOCK = ["left alone, first", "left alone, second", "put back", "put back", "put back for no reason", "put back for no reason"]
TURNS = {"trial": 1, "development": 3, "final": 3}  # how often each task comes, for each seed
COPY = "cp -a \"$HOME\" /tmp/copy"
FILES_BACK = "find \"$HOME\" -mindepth 1 -delete; cp -a /tmp/copy/. \"$HOME\""


def plan(name, seed):
    """Blocks of one task each, in a random order that is the same for the same seed."""
    rng, blocks = random.Random(f"command {name} {seed}"), []
    for turn in range(TURNS[name]):
        for task in rng.sample(list(TASKS), len(TASKS)):
            old = "old way, put back" if (turn + list(TASKS).index(task) + seed) % 2 else "old way, left alone"
            extra = ["marker", "only files put back"] if turn == 0 and seed % 3 == 0 else []
            groups = [old, *BLOCK, *extra]
            blocks.append((task, rng.sample(groups, len(groups))))
    return blocks[:1] if name == "trial" else blocks


class Line:
    """Asks guest_agent.sh directly, only for the old way."""

    def __init__(self, path):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.settimeout(60)
        self.socket.connect(str(path))
        self.file, self.id = self.socket.makefile("rb"), f"old{random.randrange(10 ** 9)}"

    def say(self, text):
        self.socket.sendall(text.encode() + b"\n")

    def hear(self):
        while True:
            words = self.file.readline().decode(errors="replace").rstrip("\r\n").split(" ", 2)
            if len(words) > 1 and words[1] == self.id:
                return words[0], words[2] if len(words) > 2 else ""

    def run(self, command):
        text, out = base64.b64encode(command.encode()).decode(), b""
        for at in range(0, len(text), 1000):
            self.say(f"C {self.id} {text[at:at + 1000]}")
            if self.hear()[0] != "A":
                raise RuntimeError("the machine did not take the command")
        self.say(f"R {self.id} 65537 {len(command.encode())}")
        while (said := self.hear())[0] != "D":
            out += base64.b64decode(said[1]) if said[0] == "O" else b""
        if said[1] != "0":
            raise RuntimeError(f"status {said[1]}: {out[-300:]}")
        return out.decode(errors="replace")

    def close(self):
        self.file.close()
        self.socket.close()


class Machine:
    """QEMU as docs/ACTOR_MACHINE.md starts it, with the system of command_guest.py instead of an installed disk."""

    def __init__(self, guest, program):
        self.program = program
        self.where = Path(tempfile.mkdtemp(dir="/tmp", prefix="fa-command-"))  # only this user can open it
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", self.where / "actor.qcow2", "64M"], check=True)
        self.console = open(self.where / "console", "wb")
        self.p = subprocess.Popen(
            ["qemu-system-x86_64", "-accel", "kvm", "-cpu", "host", "-m", "320", "-display", "none", "-nic", "none", "-rtc", "clock=vm",
             "-drive", f"if=virtio,format=qcow2,file={self.where / 'actor.qcow2'}", "-drive", f"if=virtio,format=raw,readonly=on,file={guest / 'data'}",
             "-serial", "stdio", "-serial", f"unix:{self.where}/commands,server=on,wait=off", "-qmp", f"unix:{self.where}/monitor,server=on,wait=off",
             "-kernel", guest / "kernel", "-initrd", guest / "system", "-append", "console=ttyS0 quiet panic=-1"],
            stdin=subprocess.DEVNULL, stdout=self.console, stderr=self.console)
        for _ in range(200):
            if (self.where / "commands").exists() and (self.where / "monitor").exists():
                break
            time.sleep(0.05)
        self.last = -1
        self.save()

    def do(self, what, text=""):
        """One call of the program, as the runner makes it."""
        began = time.perf_counter()
        r = subprocess.run([self.program, what, self.where], input=text.encode(), capture_output=True, timeout=300)
        if r.returncode:
            raise RuntimeError(f"{what}: status {r.returncode}: {(r.stderr + r.stdout)[-400:].decode(errors='replace')}")
        self.seconds = round(time.perf_counter() - began, 3)
        return r.stdout.decode(errors="replace")

    def save(self):
        """Numbers only grow, also after a rewind."""
        self.last += 1
        self.do("save", f"{self.last}\n")
        return self.last

    def monitor(self, *orders):
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(60)
            s.connect(str(self.where / "monitor"))
            file = s.makefile("rb")
            file.readline()
            for order in ("qmp_capabilities", *orders):
                s.sendall(json.dumps({"execute": order}).encode() + b"\n")
                while "return" not in (said := json.loads(file.readline())):
                    if "error" in said:
                        raise RuntimeError(str(said))

    def go_on_unloaded(self, text):
        line = Line(self.where / "commands")
        try:
            self.monitor("cont")
            return line.run(text)
        finally:
            self.monitor("stop")
            line.close()

    def end(self):
        self.p.terminate()
        self.p.wait(20)
        self.console.close()
        shutil.rmtree(self.where)  # the folder made above, for this block alone


def command(*lines):
    """The actor's commands run in `sh`. The list of what it can see needs bash."""
    return "exec bash -c \"$(cat <<'END_OF_COMMAND'\n. /opt/inside.sh\n" + "\n".join(lines) + "\nEND_OF_COMMAND\n)\"\n"


def seen(text):
    """Every look that a command printed. Anything else it said is a trace too."""
    looks = []
    for part in text.split("LOOK\n")[1:]:
        lines = part.splitlines()
        found = {m[1]: number(m[2]) for m in map(LINE.match, lines) if m}
        looks.append(found | {"other words": " / ".join(words for words in lines if not LINE.match(words))})
    return looks


def session(m, rng, group, task):
    first, second = TASKS[task]
    does, seed = GROUPS[group], rng.randrange(10 ** 6)
    m.do("restore", "0\n")  # every session begins where the machine was started
    start = f"echo {seed} > notes; echo {seed} > /dev/vda; echo t0 > /dev/shm/token; begin"
    [before] = seen(m.do("run", command(start, first, "echo LOOK; look")))
    here, r = m.save(), {}
    r["save_s"] = m.seconds
    if group == "only files put back":
        m.do("run", command(COPY))
        here = m.save()
    if does:
        m.do("run", command(does))
        m.save()
        if group == "only files put back":
            m.do("run", command(FILES_BACK))
            m.save()
        else:
            m.do("cleanup")
            m.do("restore", f"{here}\n")
            r["put_back_s"] = m.seconds
        if group == "marker":
            m.do("run", command("echo restored > .restored"))
            m.save()
    time.sleep(rng.uniform(0.05, 0.4))  # the judges, or a person
    rest = command("echo LOOK; look", second, "echo LOOK; look")
    resumed, after = seen(m.go_on_unloaded(rest) if group.startswith("old way") else m.do("run", rest))
    return r | {"before": before, "resumed": resumed, "after": after}


def block(guest, program, rng, number, task, groups):
    m = Machine(guest, program)
    try:
        for place, group in enumerate(groups):
            yield dict(block=number, place=place, group=group, task=task) | session(m, rng, group, task)
    finally:
        m.end()


def series(name, seeds, guest, program, where, at_once):
    first, last = map(int, seeds.split("-"))
    where = Path(where)
    where.mkdir()

    def run(seed):
        out = where / f"{name}-{seed}.jsonl"
        with open(out.with_suffix(".log"), "x") as log:
            return seed, subprocess.run([sys.executable, "-B", __file__, name, str(seed), guest, program, out], stdout=log, stderr=log).returncode

    with ThreadPoolExecutor(int(at_once)) as pool:
        ended = list(pool.map(run, range(first, last + 1)))
    failed = [seed for seed, status in ended if status]
    print(f"{len(ended)} runs ended, failed: {failed or 'none'}")
    return 1 if failed else 0


def main():
    if "-" in sys.argv[2]:
        return series(*sys.argv[1:])
    name, seed, guest, program, out = sys.argv[1], int(sys.argv[2]), Path(sys.argv[3]).resolve(), Path(sys.argv[4]).resolve(), Path(sys.argv[5])
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))  # so that the machine ends and its folder goes
    busy = sys.argv[6:] == ["--busy"]
    blocks, rng, done, began = plan(name, seed), random.Random(f"command run {name} {seed}"), 0, time.time()
    with open(out, "x") as f:
        for number, (task, groups) in enumerate(blocks):
            def again(number=number, task=task, groups=groups):
                return block(guest, program, rng, number, task, groups)

            for r in until_whole(again, wait, busy=busy):
                f.write(json.dumps(dict(plan=name, run=f"{name} {seed}", blocks=len(blocks), of=len(groups)) | r) + "\n")
                f.flush()
                done += 1
            if number % 6 == 5:
                print(f"{number + 1} of {len(blocks)} blocks, {done} sessions, {time.time() - began:.0f} s", flush=True)
    print(f"{done} sessions in {time.time() - began:.0f} s")


if __name__ == "__main__":
    sys.exit(main())
