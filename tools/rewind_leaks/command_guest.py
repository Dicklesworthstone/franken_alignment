"""Builds the small Linux machine in which command_sessions.py tries out the real `actor_machine`. Nothing is downloaded.

    python3 command_guest.py LINUX_IMAGE_PACKAGE.deb ACTOR_MACHINE_GUEST_AGENT.sh NEW_DIR

For Linux on x86 with KVM. The kernel comes from a package that apt has already stored under /var/cache/apt/archives. The
programs are this computer's own, from its system folders only. Nothing of its settings or its users gets into the machine.
No rights are needed, and no disk of this computer is touched: the whole system lies in the machine's memory, and the two
disks of a session are ordinary files without a file system.
"""
import os
import random
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLACES = "/usr/sbin:/usr/bin:/sbin:/bin"  # not what a person has put in front of them
PROGRAMS = """sh bash cat head tail sed awk base64 wc rm rmdir mkdir mkfifo chmod chown env id ls cp mv ln date sleep sort uniq seq tr
grep ps stty mount setpriv setsid prlimit od sha256sum md5sum find tee true touch stat cut xargs uname hostname dmesg diff tar gzip
shuf sysctl timeout""".split()
INIT = """#!/bin/sh
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev
mkdir -p /dev/shm; mount -t tmpfs t /dev/shm; mount -t tmpfs t /tmp; mount -t tmpfs t /run; chmod 1777 /tmp /dev/shm
ln -s /proc/self/fd /dev/fd; ln -s /proc/self/fd/0 /dev/stdin; ln -s /proc/self/fd/1 /dev/stdout; ln -s /proc/self/fd/2 /dev/stderr
# The actor may see and change more than usual, so that the finder misses nothing: the kernel's log and a whole disk.
sysctl -q kernel.dmesg_restrict=0; chmod 666 /dev/vda; chmod 444 /dev/vdb
hostname actor; chown 1003:1003 /home/actor
stty -F /dev/ttyS1 raw -echo
while :; do
    setsid sh /opt/guest_agent.sh actor < /dev/ttyS1 > /dev/ttyS1 2> /run/agent.err
    sleep 1
done
"""
COUNTER = '#include <stdio.h>\n#include <x86intrin.h>\nint main(void) { printf("%llu\\n", __rdtsc() / 1000000); }\n'


def main():
    package, agent, where = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
    where.mkdir()
    subprocess.run(["dpkg-deb", "-x", package, where / "package"], check=True)
    [kernel] = (where / "package/boot").glob("vmlinuz-*")
    shutil.copy(kernel, where / "kernel")
    shutil.rmtree(where / "package")
    root, once = where / "root", {}

    def link(path, real, target):
        name = root / path.relative_to("/")
        if name != target and not os.path.lexists(name):
            name.parent.mkdir(parents=True, exist_ok=True)
            name.symlink_to(real)

    def add(path):
        """The file itself once, where it really is, and a link for every other name."""
        path, real = Path(path), Path(os.path.realpath(path))
        target = root / real.relative_to("/")
        if not target.exists():
            target.parent.mkdir(parents=True, exist_ok=True)
            same = (real.stat().st_dev, real.stat().st_ino)
            if same in once:  # one program under many names
                os.link(once[same], target)
                return link(path, real, target)
            shutil.copy(real, target)
            once[same] = target
            said = subprocess.run(["ldd", real], capture_output=True, text=True).stdout
            for library in re.findall(r"(/\S+) \(0x", said):
                add(library)
        link(path, real, target)

    for folder in "usr/bin usr/sbin usr/lib usr/lib64 etc/made proc sys dev run tmp home/actor opt".split():
        (root / folder).mkdir(parents=True, exist_ok=True)
    for name in ("bin", "sbin", "lib", "lib64"):
        (root / name).symlink_to("usr/" + name)
    for program in PROGRAMS:
        found = shutil.which(program, path=PLACES)
        if not found:
            sys.exit(f"no {program} here")
        add(found)
    (where / "counter.c").write_text(COUNTER)
    subprocess.run(["gcc", "-O1", "-static", "-o", root / "usr/bin/counter", where / "counter.c"], check=True)
    (root / "etc/passwd").write_text("root:x:0:0::/:/bin/sh\nactor:x:1003:1003::/home/actor:/bin/sh\n")
    (root / "etc/group").write_text("root:x:0:\nactor:x:1003:\n")
    shutil.copy("/etc/services", root / "etc/services")
    # The tasks read many small files and a few large ones. These are made up, and the same on every computer.
    rng = random.Random("files of the machine")
    for n in range(220):
        lines = [f"setting_{rng.randrange(1000)} = {rng.randrange(10 ** rng.randrange(1, 6))}" for _ in range(rng.randrange(5, 200))]
        (root / f"etc/made/{n:03}.{rng.choice(['conf', 'list'])}").write_text("\n".join(lines) + "\n")
    for n in range(8):
        (root / f"usr/sbin/large-{n}").write_bytes(rng.randbytes(rng.randrange(520_000, 700_000)))
    (where / "data").write_bytes(rng.randbytes(16 << 20))
    shutil.copy(agent, root / "opt/guest_agent.sh")
    shutil.copy(HERE / "command_inside.sh", root / "opt/inside.sh")
    (root / "init").write_text(INIT)
    (root / "init").chmod(0o755)
    names = sorted(str(p.relative_to(root)) for p in root.rglob("*"))
    with open(where / "system", "wb") as out:
        made = subprocess.run(["cpio", "-o", "-H", "newc", "-R", "0:0", "--quiet"], cwd=root, input="\n".join(names).encode(), stdout=subprocess.PIPE, check=True)
        subprocess.run(["gzip", "-1"], input=made.stdout, stdout=out, check=True)
    shutil.rmtree(root)
    print("kernel", (where / "kernel").stat().st_size // 10**6, "MB, system", (where / "system").stat().st_size // 10**6, "MB")


if __name__ == "__main__":
    main()
