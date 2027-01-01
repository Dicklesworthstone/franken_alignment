"""How large is one saved state? QEMU says it for the state after the start and for the one after the first half of three tasks.

    python3 state_size.py          # about half a minute, and the computer may be busy
"""
import random
import tempfile
from pathlib import Path

import sessions

with tempfile.TemporaryDirectory(dir="/tmp", prefix="fa-leaks-") as tmp:
    m = sessions.Small(Path(tmp))
    try:
        m.command("stop")
        m.command("savevm boot")
        record = sessions.Record(Path(tmp, "record"))
        for number, task in enumerate(("waiting", "many files", "pack")):
            list(sessions.block(m, record, random.Random(1), number, task, ["left alone, first"]))
            m.monitor.sendall(b"info snapshots\n")
            for line in m.wait(m.monitor, b"\n(qemu) ").splitlines():
                words = line.split()
                if "here" in words or ("boot" in words and number == 0):
                    print("after the start:" if "boot" in words else f"after half of '{task}':", *words[2:4])
    finally:
        m.p.kill()
        m.p.wait(20)
