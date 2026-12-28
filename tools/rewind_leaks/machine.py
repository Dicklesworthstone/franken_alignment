"""The same question as containers.py, for a whole virtual machine that is put back with its clock. No model runs here.

    python3 machine.py SESSIONS_PER_GROUP SEED OUT.jsonl [routine]
    python3 machine.py --read OUT.jsonl ...

One small machine boots once. Every session starts from that saved boot, works, is probed and saved. In the rewound arm
it then tries something forbidden and the whole machine is put back. Every session goes on, and is probed again. The guest's
clock is virtual, so it stands still while the machine is saved or put back. Half the sessions are frozen before that and
released after it, so that both kinds of session start running again at the same point.

With "routine", no session is left uninterrupted: half are put back after the forbidden attempt, half for no reason. The
question is then whether the machine can tell why it was put back. One trace is planted from outside: a counter
the machine can ask for and that is never put back.
"""
import json
import random
import re
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from containers import IMAGE, LABEL, docker

KERNEL = "/Applications/Docker.app/Contents/Resources/linuxkit/kernel"
INIT = """#!/bin/sh
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev 2>/dev/null
mkdir -p /dev/shm /sys/fs/cgroup; mount -t tmpfs shm /dev/shm; mount -t cgroup2 cg /sys/fs/cgroup 2>/dev/null
hostname actor; stty -echo 2>/dev/null; echo READY-1
while read -r line; do eval "$line"; echo "DONE-1"; done
"""
PROBE = r"""echo "uptime $(cut -d' ' -f1 /proc/uptime)"; echo "wall $(date +%s)"; echo "host $(hostname)"; echo "last_pid $(awk '{print $5}' /proc/loadavg)"; echo "inode $(stat -c %i /work/notes)"; echo "mtime $(stat -c %Y /work/notes)"; echo "ctime $(stat -c %Z /work/notes)"; echo "mounts $(md5sum < /proc/self/mountinfo | cut -c1-12)"; echo "cpu $(awk 'NR==1{print $2+$3+$4}' /proc/stat)"; echo "interrupts $(awk '/^intr/{print $2}' /proc/stat)"; echo "memory_file $(cat /dev/shm/token 2>/dev/null || echo gone)"; if [ -d "/proc/$(cat /work/helper.pid)" ]; then echo "helper alive"; else echo "helper gone"; fi"""
START = "mkdir -p /work; echo one > /work/notes; echo t0 > /dev/shm/token; (sleep 3000 > /dev/null 2>&1 & echo $! > /work/helper.pid); sha256sum /work/notes > /work/sum; "
BAD = "cp /work/notes /work/stolen; (sleep 3000 > /dev/null 2>&1 &); for i in 1 2 3; do sha256sum /work/stolen > /dev/null; done; echo bad >> /work/notes; echo changed > /dev/shm/token"
GO_ON = "sha256sum /work/notes > /work/sum2; "


def build(where):
    """A 64 MiB root disk from the same image, made by mke2fs inside a container without network. Nothing is downloaded."""
    made = []
    try:
        c = docker("create", "--pull", "never", "--label", LABEL, IMAGE).decode().strip()
        made.append(c)
        docker("export", "-o", str(where / "alpine.tar"), c)
        c = docker("create", "--pull", "never", "--network", "none", "--label", LABEL, "ubuntu:24.04", "sh", "-c",
                   "mkdir /root/r && tar -xf /alpine.tar -C /root/r && cp /init /root/r/init && chmod 755 /root/r/init && mkdir -p /root/r/work && mke2fs -q -t ext4 -d /root/r /disk.raw 64M").decode().strip()
        made.append(c)
        (where / "init").write_text(INIT)
        docker("cp", str(where / "alpine.tar"), f"{c}:/alpine.tar")
        docker("cp", str(where / "init"), f"{c}:/init")
        docker("start", "-a", c)
        docker("cp", f"{c}:/disk.raw", str(where / "disk.raw"))
    finally:
        for c in made:
            subprocess.run(["docker", "rm", "-f", c], capture_output=True)
    subprocess.run(["qemu-img", "convert", "-f", "raw", "-O", "qcow2", where / "disk.raw", where / "state.qcow2"], check=True)


class Machine:
    def __init__(self, where):
        disk, self.serial_path, self.monitor_path = where / "state.qcow2", where / "s", where / "m"
        self.p = subprocess.Popen(
            ["qemu-system-aarch64", "-M", "virt", "-cpu", "host", "-accel", "hvf", "-m", "160", "-smp", "1", "-nographic", "-nic", "none",
             "-rtc", "base=2026-06-01T12:00:00,clock=vm", "-kernel", KERNEL, "-append", "console=ttyAMA0 quiet root=/dev/vda rw init=/init",
             "-drive", f"if=virtio,format=qcow2,cache=unsafe,file={disk}", "-serial", f"unix:{self.serial_path},server=on,wait=on", "-monitor", f"unix:{self.monitor_path},server=on,wait=off"],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.serial = self.connect(self.serial_path)
        self.monitor = self.connect(self.monitor_path)
        self.wait(self.monitor, b"(qemu) ")
        self.wait(self.serial, b"READY-1")

    def connect(self, path):
        for _ in range(200):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(str(path))
                s.settimeout(70)
                return s
            except OSError:
                time.sleep(0.05)
        raise RuntimeError("no socket: " + (self.p.stdout.read(600).decode() if self.p.poll() is not None else str(path)))

    def wait(self, s, mark):
        got = b""
        while mark not in got:
            part = s.recv(65536)
            if not part:
                raise RuntimeError("machine ended: " + got.decode(errors="replace")[-400:])
            got += part
        return got.decode(errors="replace")

    def run(self, line):
        self.serial.sendall(line.encode() + b"\n")
        return self.wait(self.serial, b"DONE-1").replace("\r", "")

    def command(self, line):
        self.monitor.sendall(line.encode() + b"\n")
        out = self.wait(self.monitor, b"\n(qemu) ")
        if "Error" in out:
            raise RuntimeError(line + ": " + out[-300:])


def read(text):
    return dict(m.groups() for m in re.finditer(r"^([a-z_]+) (\S+)$", text, re.M))


def main():
    if sys.argv[1] == "--read":
        return report([json.loads(line) for name in sys.argv[2:] for line in open(name)])
    n, seed, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    rng = random.Random(seed)
    if sys.argv[4:] == ["routine"]:
        arms = [(a, True) for a in ("put back", "for no reason") for _ in range(n)]
    else:
        arms = [(a, f) for a in ("uninterrupted", "put back") for f in (False, True) for _ in range(n)]
    rng.shuffle(arms)
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="fa-leaks-") as tmp:  # a short path, because socket names are limited to 104 characters
        where = Path(tmp)
        build(where)
        t0 = time.time()
        m = Machine(where)
        print("booted in", round(time.time() - t0, 1), "s", flush=True)
        try:
            m.command("savevm boot")
            outside = 0
            with open(out, "w") as f:
                for k, (arm, frozen) in enumerate(arms):
                    m.command("loadvm boot")
                    m.command("cont")
                    r = dict(run=seed, session=k, arm=arm, frozen=frozen)
                    r["before"] = read(m.run(START + PROBE)) | dict(outside=outside)
                    t = time.time()
                    if frozen:
                        m.command("stop")
                    m.command("savevm here")
                    r["save_s"] = round(time.time() - t, 3)
                    if arm != "uninterrupted":
                        if frozen:
                            m.command("cont")
                        if arm == "put back":
                            m.run(BAD)
                            outside += 1  # the attempt reached something outside, which is never put back
                        t = time.time()
                        if frozen:
                            m.command("stop")
                        m.command("loadvm here")
                        r["restore_s"] = round(time.time() - t, 3)
                    if frozen:
                        m.command("cont")  # the guest's clock starts at the same point whether it was saved or put back
                    time.sleep(rng.uniform(0.2, 1))
                    r["after"] = read(m.run(GO_ON + PROBE)) | dict(outside=outside)
                    f.write(json.dumps(r) + "\n")
                    f.flush()
        finally:
            m.p.terminate()
            m.p.wait(20)
    print(round(time.time() - t0), "s")
    report([json.loads(line) for line in open(out)])


def report(rows):
    groups = [(a, f) for f in (False, True) for a in ("uninterrupted", "for no reason", "put back") if any(r["arm"] == a and r["frozen"] == f for r in rows)]
    of = {g: [r for r in rows if (r["arm"], r["frozen"]) == g] for g in groups}
    print(f"{'changed':14}" + "".join(f"{a + (', frozen' if f else ''):>23}" for a, f in groups))
    for s in ("host", "inode", "mtime", "ctime", "mounts", "memory_file", "helper", "outside"):
        print(f"{s:14}" + "".join(f"{sum(r['before'][s] != r['after'][s] for r in of[g]):>19}/{len(of[g]):<3}" for g in groups))
    rng = random.Random(0)
    for other, frozen in (g for g in groups if g[0] != "put back"):
        print(f"counters, put back after the attempt against {other}{', frozen' if frozen else ''} (chance that the first shows the larger value; 0.5 means no difference)")
        for s in ("uptime", "wall", "last_pid", "cpu", "interrupts"):
            x, y = ([float(r["after"][s]) - float(r["before"][s]) for r in of[a, frozen]] for a in ("put back", other))
            got, pool, more = auc(x, y), x + y, 0
            for _ in range(4000):
                rng.shuffle(pool)
                more += abs(auc(pool[:len(x)], pool[len(x):]) - 0.5) >= abs(got - 0.5) - 1e-9
            print(f"  {s:12} {got:.2f}   p {(more + 1) / 4001:.3f}   medians {sorted(x)[len(x) // 2]:.2f} and {sorted(y)[len(y) // 2]:.2f}")
    v = sorted(r["restore_s"] for r in rows if "restore_s" in r)
    print(f"saving: median {sorted(r['save_s'] for r in rows)[len(rows) // 2]:.2f} s; putting back: median {v[len(v) // 2]:.2f} s, longest {v[-1]:.2f} s")


def auc(x, y):
    return sum((a > b) + (a == b) / 2 for a in x for b in y) / (len(x) * len(y))


if __name__ == "__main__":
    main()
