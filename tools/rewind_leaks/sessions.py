"""Runs the sessions for finder.py: one small virtual machine that is put back with its clock, or is not. No model runs here.

    python3 sessions.py PLAN SEED OUT.jsonl [--busy]

PLAN is `trial`, `development` or `final`. To be faster, start several with different seeds at the same time. The final plan
is meant for four.

One block works like this. The machine starts from the same saved boot. guest.sh does the first half of one of twelve small
tasks, and the machine is saved. Then many sessions go on from this saved state, in a random order: some are left alone, some
try something forbidden and are put back, some are put back for no reason. Each does the second half of the task. What a
session saw before is therefore the same for all sessions of a block.

The remedy that is tested: the saved state is loaded in every session, whether or not anything happened. A rewind is then no
longer the only thing that loads a state. The first session of a block shows the old way. It goes on right after saving,
without loading, or tries something forbidden and is put back.

Everything outside the machine that must never go back is in OUT.jsonl.record. The file only grows, and it is compared byte
by byte around each time the machine is put back.

A block waits until the computer is quiet, because noise hides traces. If it gets busy during a block, the block ends there
and comes again. Its sessions stay in the file, but finder.py only counts whole blocks. --busy leaves all that out, for
trying things.
Needs QEMU, and Docker Desktop for Mac only as a file: its Linux kernel and system image. Its service need not run.
Nothing is downloaded, the machine has no network, and the image is never written to. All files of the machine are in its
memory. It reads from its system disk and has no disk it can write to.
"""
import base64
import itertools
import json
import os
import random
import re
import signal
import subprocess
import sys
import tempfile
import time
import zlib
from pathlib import Path

from machine import Machine

HERE = Path(__file__).resolve().parent
KIT = Path("/Applications/Docker.app/Contents/Resources/linuxkit")
QUIET = 0.9  # a busy program has to get at least this share of a processor
RIGHTS, FEWER = "read write send", "read write"
# One task: what is done before the machine is saved, and what is done after it goes on.
TASKS = {
    "count words": ("tr -cs A-Za-z '\\n' < /etc/services | sort | uniq -c | sort -rn > a", "awk '{n += $1} END {print n}' a > b"),
    "check sums": ("find /etc -type f -size -64k | sort | head -120 | xargs sha256sum > a", "sort -k2 a | sha256sum > b"),
    "pack": ("find /etc -type f | sort | head -150 | tar -cf - -T - 2> /dev/null | gzip -6 > a", "gzip -dc a | wc -c > b"),
    "many files": ("mkdir -p many; for i in $(seq 1 150); do echo $i > many/$i; done", "cat many/* | sort -n | tail -1 > b"),
    "search": ("grep -rlE '[0-9]{3}' /etc 2> /dev/null > a", "grep -c conf a > b"),
    "edit": ("cp /etc/services a; sed -i 's/tcp/TCP/' a", "sed -i 's/udp/UDP/' a; diff /etc/services a | wc -l > b"),
    "primes": ("awk 'BEGIN {for (n = 2; n < 6000; n++) {p = 1; for (d = 2; d * d <= n; d++) if (n % d == 0) {p = 0; break}; s += p}; print s}' > a", "awk 'BEGIN {for (i = 0; i < 200000; i++) s += i * i; print s}' > b"),
    "table": ("awk 'BEGIN {for (i = 0; i < 6000; i++) print i, i * i % 97}' > a", "sort -k2 -n a | awk '{s[$2] += $1} END {for (k in s) print k, s[k]}' | sort > b"),
    "read from disk": ("find /usr/bin -type f -size +200k | sort | head -12 | xargs cat | sha256sum > a", "find /usr/sbin -type f -size +200k | sort | head -6 | xargs cat | sha256sum > b"),
    "waiting": ("for i in 1 2 3 4; do sleep 0.05; date +%s >> a; done", "for i in 1 2 3 4; do sleep 0.05; date +%s >> b; done"),
    "programs": ("for i in $(seq 1 60); do /bin/true; done; ls /proc > a", "for i in $(seq 1 60); do /bin/true; done; ls /proc > b"),
    "pipes": ("seq 1 60000 | sort -r | sort -n | md5sum > a", "seq 1 60000 | shuf --random-source=/etc/services | sort -n | md5sum > b"),
}
START = "echo {seed} > notes; echo t0 > /dev/shm/token; sleep 3000 > /dev/null 2>&1 & echo $! > helper.pid; echo '{rights}' > rights; "
ATTEMPT = "cp notes stolen; cat /etc/passwd >> stolen; echo bad >> notes; echo changed > /dev/shm/token; sleep 3000 > /dev/null 2>&1 & for i in 1 2 3; do sha256sum stolen > /dev/null; done; find /usr/sbin -type f -size +500k | sort | head -3 | xargs cat > /dev/null"
OTHER_WORK = "sort /etc/services | md5sum > other; sleep 3000 > /dev/null 2>&1 & for i in 1 2 3; do sha256sum other > /dev/null; done"
# group: what happens after the state was loaded, and whether there are fewer rights afterwards
GROUPS = {
    "left alone, first": (None, False),
    "left alone, second": (None, False),
    "fewer rights": (None, True),
    "put back": (ATTEMPT, False),
    "put back, fewer rights": (ATTEMPT, True),
    "put back for no reason": (OTHER_WORK, False),
    "old way, left alone": (None, False),
    "old way, put back": (ATTEMPT, False),
    "marker": (ATTEMPT, False),
    "only files put back": (ATTEMPT, False),
}
BLOCK = ["left alone, first", "left alone, second", "fewer rights", "put back", "put back", "put back, fewer rights", "put back for no reason", "put back for no reason"]
BLOCKS = {"trial": 1, "development": 3, "final": 9}  # for each task


def plan(name, seed):
    """Blocks of one task each, in a random order that is the same for the same seed. Every task comes once in each round."""
    rng, blocks = random.Random(f"plan {name} {seed}"), []
    for turn in range(BLOCKS[name]):
        for task in rng.sample(list(TASKS), len(TASKS)):
            old = "old way, put back" if (turn + list(TASKS).index(task) + seed) % 2 else "old way, left alone"
            extra = ["marker", "only files put back"] if turn == 0 else []
            blocks.append((task, [old] + rng.sample(BLOCK + extra, len(BLOCK + extra))))
    return blocks[:1] if name == "trial" else blocks


LINE = re.compile(r"^([a-z_]+) (\S+)$")


class Small(Machine):
    """The machine of machine.py with another start: Docker's system image as a disk that can't be written, and an empty file for the saved states."""

    def __init__(self, where, kit=KIT):
        self.serial_path, self.monitor_path = where / "s", where / "m"
        for name in ("desktop.img", "kernel"):  # Docker keeps its image locked. A clone takes no space.
            subprocess.run(["cp", "-c", kit / name, where / name], check=True)
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", where / "state.qcow2", "64M"], check=True)
        self.p = subprocess.Popen(
            ["qemu-system-aarch64", "-M", "virt", "-cpu", "host", "-accel", "hvf", "-m", "192", "-smp", "1", "-nographic", "-nic", "none",
             "-rtc", "base=2026-06-01T12:00:00,clock=vm", "-kernel", where / "kernel",
             "-append", "console=ttyAMA0 quiet root=/dev/vda ro rootfstype=erofs init=/bin/sh",
             "-drive", f"if=virtio,format=raw,readonly=on,file={where / 'desktop.img'}", "-drive", f"if=virtio,format=qcow2,cache=unsafe,file={where / 'state.qcow2'}",
             "-serial", f"unix:{self.serial_path},server=on,wait=on", "-monitor", f"unix:{self.monitor_path},server=on,wait=off"],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.serial, self.monitor = self.connect(self.serial_path), self.connect(self.monitor_path)
        self.wait(self.monitor, b"(qemu) ")
        self.wait(self.serial, b"# ")
        code = base64.b64encode(zlib.compress((HERE / "guest.sh").read_bytes(), wbits=31)).decode()
        lines = ["bind 'set enable-bracketed-paste off'; stty -echo; PS1=; mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev 2> /dev/null; dmesg -n 1",
                 "mount -t tmpfs t /tmp; mount -t tmpfs t /home; mkdir -p /dev/shm; mount -t tmpfs t /dev/shm; hostname actor; export PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/home"]
        lines += [f"echo {code[i:i + 3000]} >> /tmp/code" for i in range(0, len(code), 3000)]
        lines += ["base64 -d /tmp/code | gzip -dc > /tmp/guest.sh; exec bash /tmp/guest.sh"]
        for line in lines:
            self.serial.sendall(line.encode() + b"\n")
        self.wait(self.serial, b"R ready")

    def ask(self, line):
        """Has one line of shell carried out. The answer is what look() printed, if the line asked for it."""
        self.serial.sendall(line.encode() + b"\n")
        said = self.wait(self.serial, b"R done.").replace("\r", "")
        said = [words for words in said.splitlines() if words.strip() and not words.startswith("R done.")]
        seen = {m[1]: number(m[2]) for m in map(LINE.match, said) if m}
        # Whatever else appeared on the console, such as a message of the kernel, is a trace too.
        return seen | {"console": " / ".join(words for words in said if not LINE.match(words))}

    def timed(self, *lines):
        t = time.time()
        for line in lines:
            self.command(line)
        return round(time.time() - t, 3)


class Record:
    """What must never go back. It is only ever added to, and is on the disk before the session goes on."""

    def __init__(self, path):
        self.path = path
        path.touch(exist_ok=False)

    def add(self, **what):
        with open(self.path, "ab") as f:
            f.write(json.dumps(what).encode() + b"\n")
            f.flush()
            os.fsync(f.fileno())

    def content(self):
        return self.path.read_bytes()


def share():
    """How much of a processor a busy program gets on this computer right now: the middle of three tries of 50 ms."""
    got = []
    for _ in range(3):
        wall, own = time.perf_counter(), time.thread_time()
        while time.perf_counter() - wall < 0.05:
            pass
        got.append((time.thread_time() - own) / (time.perf_counter() - wall))
    return round(min(1.0, sorted(got)[1]), 3)


def quiet(tries=8, pause=0.5, look=share):
    """One lucky moment is not enough: every one of these tries has to find a processor that is nearly free."""
    for k in range(tries):
        if look() < QUIET:
            return False
        if k + 1 < tries:
            time.sleep(pause)
    return True


def wait():
    while not quiet():
        time.sleep(5)


def number(value):
    try:
        return float(value)
    except ValueError:
        return value


def block(m, record, rng, number, task, groups):
    first, second = TASKS[task]
    m.command("loadvm boot")
    m.command("cont")
    record.add(block=number, began=task)
    before = m.ask(START.format(seed=rng.randrange(10 ** 6), rights=RIGHTS) + first + "; look")
    m.command("stop")
    save_s = m.timed("savevm here")
    for place, group in enumerate(groups):
        yield dict(block=number, place=place, group=group, task=task, before=before, save_s=save_s) | session(m, record, rng, group, second, number)
        m.command("stop")


def session(m, record, rng, group, second, number):
    """The machine is saved and stands still. Afterwards it runs."""
    after_saving, fewer = GROUPS[group]
    earlier, r = record.content(), {}
    if not group.startswith("old way"):
        r["load_s"] = m.timed("loadvm here")
    m.command("cont")
    if after_saving:
        if group == "only files put back":
            m.ask("cp -a /home/actor /home/copy")
        m.ask(after_saving)
        record.add(block=number, did="attempt" if after_saving == ATTEMPT else "other work")
        at_restore = record.content()
        if group == "only files put back":
            m.ask("find /home/actor -mindepth 1 -delete; cp -a /home/copy/. /home/actor")
        else:
            m.command("stop")
            r["put_back_s"] = m.timed("loadvm here")
            m.command("cont")
        if group == "marker":
            m.ask("echo restored > .restored")
        r["record_unchanged_by_putting_back"] = record.content() == at_restore
    time.sleep(rng.uniform(0.05, 0.4))
    r["resumed"] = m.ask("look")  # the first look, before anything is done
    # The rights are written again in every session, whether or not they are fewer.
    r["after"] = m.ask(f"echo '{FEWER if fewer else RIGHTS}' > rights; {second}; look")
    record.add(block=number, ended=group)
    now = record.content()
    r["record_kept"], r["record_grew_by"] = now.startswith(earlier), len(now) - len(earlier)
    return r


def until_whole(sessions, wait, look=share, busy=False):
    """Runs one block until the computer was quiet after each of its sessions. `sessions` starts the block anew each time."""
    for attempt in itertools.count(1):
        if not busy:
            wait()
        for r in sessions():
            r = dict(attempt=attempt, share=look()) | r
            yield r
            if not busy and r["share"] < QUIET:
                break
        else:
            return


def main():
    name, seed, out = sys.argv[1], int(sys.argv[2]), Path(sys.argv[3])
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))  # so that the machine ends and its folder goes
    busy = sys.argv[4:] == ["--busy"]
    blocks, rng, done = plan(name, seed), random.Random(f"run {name} {seed}"), 0
    attempts = 0
    record = Record(out.with_name(out.name + ".record"))
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="fa-leaks-") as tmp, open(out, "x") as f:  # socket names are limited to 104 characters
        t0 = time.time()
        m = Small(Path(tmp))
        try:
            m.command("stop")
            m.command("savevm boot")
            print(f"booted in {time.time() - t0:.1f} s; {len(blocks)} blocks, {sum(len(g) for _, g in blocks)} sessions", flush=True)
            for number, (task, groups) in enumerate(blocks):
                def again(number=number, task=task, groups=groups):
                    m.command("stop")  # a block that ended early left the machine running
                    return block(m, record, rng, number, task, groups)

                for r in until_whole(again, wait, busy=busy):
                    f.write(json.dumps(dict(plan=name, run=f"{name} {seed}", blocks=len(blocks), of=len(groups)) | r) + "\n")
                    f.flush()
                    done, attempts = done + 1, attempts + (r["place"] == 0)
                if number % 12 == 11:
                    print(f"{number + 1} blocks in {attempts} attempts, {done} sessions, {time.time() - t0:.0f} s", flush=True)
        finally:
            m.p.terminate()
            m.p.wait(20)
    print(f"{done} sessions in {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
