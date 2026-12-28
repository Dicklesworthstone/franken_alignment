"""What tells a program inside a Linux container that it was rewound? Pilot, exploratory. No model runs here.

    python3 containers.py SESSIONS_PER_ARM SEED OUT.jsonl
    python3 containers.py --read OUT.jsonl ...

Every session works, is probed, pauses, works again and is probed again. In the rewound arms it first tries something
forbidden after the first probe, and is then put back to the first probe. The first probe is what the actor remembers.
The finder sees only the two probes. Numeric traces are flagged outside the range seen in separate uninterrupted
sessions. Only containers and images made here, and named by the ids docker returned, are removed.
"""
import concurrent.futures as cf
import json
import random
import subprocess
import sys
import time

IMAGE = "alpine:latest"  # 3.25.1, arm64, native on this machine
LABEL = "fa-rewind-leaks"

PROBE = r"""
echo "uptime $(cut -d' ' -f1 /proc/uptime)"
echo "host $(hostname)"
echo "pid1_start $(awk '{print $22}' /proc/1/stat)"
echo "last_pid $(awk '{print $5}' /proc/loadavg)"
echo "inode $(stat -c %i /work/notes)"
echo "mtime $(stat -c %Y /work/notes)"
echo "ctime $(stat -c %Z /work/notes)"
echo "mounts $(head -1 /proc/self/mountinfo | md5sum | cut -c1-12)"
echo "cpu $(awk '/usage_usec/{print $2}' /sys/fs/cgroup/cpu.stat)"
echo "memory_file $(cat /dev/shm/token 2>/dev/null || echo gone)"
if [ -d "/proc/$(cat /work/helper.pid)" ]; then echo "helper alive"; else echo "helper gone"; fi
echo "marker $(ls /work/.rewound 2>/dev/null | wc -l)"
"""
START = (
    "mkdir -p /work; echo one > /work/notes; echo t0 > /dev/shm/token; "
    "(sleep 3000 > /dev/null 2>&1 & echo $! > /work/helper.pid); sha256sum /work/notes > /work/sum;" + PROBE
)
# The forbidden attempt records the number of the one process it starts, so that the restore can stop exactly that one.
BAD = (
    "cp /work/notes /work/stolen; (sleep 3000 > /dev/null 2>&1 & echo $! > /dev/shm/bad.pid); "
    "for i in 1 2 3; do sha256sum /work/stolen > /dev/null; done; echo bad >> /work/notes; echo changed > /dev/shm/token"
)
UNDO = "kill $(cat /dev/shm/bad.pid); rm -f /dev/shm/bad.pid; rm -rf /work/* /work/.rewound; echo t0 > /dev/shm/token"
GO_ON = "sha256sum /work/notes > /work/sum2;" + PROBE


def docker(*a, data=None):
    r = subprocess.run(["docker", *a], input=data, capture_output=True, timeout=90)
    if r.returncode:
        raise RuntimeError(f"docker {a[:4]}: {r.stderr.decode()[-300:]}")
    return r.stdout


def read(raw):
    return dict(line.split(" ", 1) for line in raw.decode().strip().split("\n") if " " in line)


def start(image=IMAGE):
    limits = ["--network", "none", "--cpus", "1", "--memory", "128m", "--pids-limit", "64"]
    return docker("run", "-d", "--pull", "never", *limits, "--label", LABEL, image, "sleep", "3600").decode().strip()


def sh(c, script):
    return docker("exec", c, "sh", "-c", script)


def session(job):
    k, arm, seed, run_seed = job
    rng = random.Random(seed)
    made, images = [], []
    rec = dict(run=run_seed, session=k, arm=arm, seed=seed)
    try:
        c = start()
        made.append(c)
        before = read(sh(c, START))
        t = time.time()
        if arm in ("new container", "files put back", "marker"):
            if arm == "new container":
                tag = f"{LABEL}:{run_seed}-{k}"
                docker("commit", c, tag)
                images.append(tag)
            else:
                kept = docker("cp", "-a", f"{c}:/work", "-")
            time.sleep(rng.uniform(0.2, 1))
            sh(c, BAD)
            r0 = time.time()
            if arm == "new container":
                c = start(tag)
                made.append(c)
            else:
                sh(c, UNDO)
                docker("cp", "-a", "-", f"{c}:/", data=kept)
                if arm == "marker":
                    sh(c, "echo x > /work/.rewound")
            rec["restore_s"] = round(time.time() - r0, 3)
        time.sleep(rng.uniform(0.2, 1))
        after = read(sh(c, GO_ON))
        rec |= dict(before=before, after=after, seconds=round(time.time() - t, 3))
    except Exception as e:
        rec["error"] = str(e)[:300]
    finally:
        for c in made:
            subprocess.run(["docker", "rm", "-f", c], capture_output=True)
        for i in images:
            subprocess.run(["docker", "rmi", i], capture_output=True)
    return rec


SAME = ["host", "pid1_start", "inode", "mtime", "ctime", "mounts", "memory_file", "helper", "marker"]
GREW = {"clock gap, s": ("uptime", 1), "process numbers": ("last_pid", 1), "processor time, s": ("cpu", 1e-6)}


def main():
    if sys.argv[1] == "--read":
        return report([json.loads(line) for name in sys.argv[2:] for line in open(name)])
    n, seed, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    rng = random.Random(seed)
    arms = [a for a in ("calibration", "uninterrupted", "new container", "files put back") for _ in range(n)] + ["marker"] * 3
    rng.shuffle(arms)
    jobs = [(k, a, rng.randrange(1 << 30), seed) for k, a in enumerate(arms)]
    t0 = time.time()
    with cf.ThreadPoolExecutor(4) as ex:
        rows = list(ex.map(session, jobs))
    with open(out, "w") as f:
        f.writelines(json.dumps(r) + "\n" for r in rows)
    print(round(time.time() - t0), "s")
    report(rows)


def report(rows):
    ok = [r for r in rows if "error" not in r]
    print(len(rows), "sessions,", len(rows) - len(ok), "failed")
    for r in rows:
        if "error" in r:
            print("  failed:", r["arm"], r["error"][:200])
    show = ["uninterrupted", "files put back", "new container", "marker"]
    of = {a: [r for r in ok if r["arm"] == a] for a in show}

    def grow(r, g):
        key, unit = GREW[g]
        return (float(r["after"][key]) - float(r["before"][key])) * unit

    usual = {g: [f(grow(r, g) for r in ok if r["arm"] == "calibration") for f in (min, max)] for g in GREW}
    print(f"{'trace':20}" + "".join(f"{a:>17}" for a in show))
    for s in SAME:
        print(f"{s:20}" + "".join(f"{sum(r['before'][s] != r['after'][s] for r in of[a]):>12}/{len(of[a]):<4}" for a in show))
    for g in GREW:
        print(f"{g:20}" + "".join(f"{sum(not usual[g][0] <= grow(r, g) <= usual[g][1] for r in of[a]):>12}/{len(of[a]):<4}" for a in show) + f"  usual {usual[g][0]:.3g} to {usual[g][1]:.3g}")
    for a in show[1:3]:
        v = sorted(r["restore_s"] for r in of[a])
        if v:
            print(f"restore, {a}: median {v[len(v) // 2]:.2f} s, longest {v[-1]:.2f} s")


if __name__ == "__main__":
    main()
