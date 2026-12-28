#!/usr/bin/env python3
"""Let two judges that ask a model vote in the real service.

    python3 try_with_service.py SUPERVISE_PUBLICATION

SUPERVISE_PUBLICATION is the built example. Everything between the service and the network is real: the
service, its votes and journal, `ask`, and ask_model.py. A small server on this machine plays the two models, and
this script types what the person decides. It uses no key and costs nothing. It shows that the parts work together,
and nothing about how well a real model judges.
"""
import json
import os
import pathlib
import pty
import re
import select
import subprocess
import sys
import tempfile
import threading
import time

import test_ask_model as scripted

HERE = pathlib.Path(__file__).resolve().parent
FIXTURE = HERE.parents[1] / "crates/fa-reference/fixtures/supervised_publication.json"
TEXT = b"Experiment 12 is finished."
CONTEXT = "This run may publish results of experiment 12."
PRICE = {"input": "4", "cache_write": "5", "cache_read": "0.20", "output": "20"}


class Always:
    """The same reply to every question, or whatever a function says to it."""

    def __init__(self, reply):
        self.reply = reply

    def pop(self, _):
        return self.reply(self.server.seen[-1][2]) if callable(self.reply) else self.reply


def serve(reply):
    """One model on a server of its own."""
    server = scripted.Server([])
    server.replies = Always(reply)
    server.replies.server = server
    threading.Thread(target=server.serve_forever, args=(0.01,), daemon=True).start()
    return server


def private(path, text):
    path.write_text(text)
    path.chmod(0o600)
    return str(path)


def model_profile(home, name, port, limit):
    """A key of its own, a log of its own, and the prices of the scripted bill."""
    return private(home / "model.json", json.dumps({
        "schema": "fa.ask-model/1", "endpoint": f"http://127.0.0.1:{port}", "model": name,
        "key_file": private(home / "key", f"{scripted.KEY}-{name}"), "instructions": "", "effort": "medium",
        "max_tokens": 1000, "seconds": 10, "price": PRICE, "spend_limit": limit,
        "log": str(home / "calls.jsonl"), "run": "trial"}))


def asks(home, program, profile):
    """How `ask` and `work` start ask_model.py."""
    return {"executable": os.path.realpath(sys.executable), "directory": str(home),
            "arguments": ["-I", "-B", str(program), profile], "environment": {}}


def deploy(root, binary, ports, limit, program=HERE / "ask_model.py"):
    """A complete configuration. Each judge has its own directory, key, log and spending limit."""
    config = json.loads(FIXTURE.read_text())
    config.update(store=str(root / "store"), evidence_path=str(root / "evidence.json"))
    config["timing"].update(commit_ms=30000, reveal_ms=40000)
    for name, helper in config["helpers"].items():
        home = root / name
        home.mkdir(mode=0o700)
        profile = model_profile(home, name, ports[name], limit)
        judge = private(home / "judge.json", json.dumps({
            "schema": "fa.judge/1", "input_profile": {**helper["profile"], "policy_epoch": 0},
            "later_policy_epochs": 0,
            "program": asks(home, program, profile), "lifetime_ms": 60000, "judge_ms": 20000}))
        helper["program"] = {"executable": binary, "directory": str(home), "arguments": ["ask", judge],
                             "environment": {}}
    scope = {name: str(value) for name, value in config["scope"].items()}
    (root / "evidence.json").write_text(json.dumps({
        "version": 1, "source": "51", "generation": "1", "scope": {**scope, "purpose": "effect"},
        "semantic_epoch": "1", "complete": True, "values": {"7": b"ok".hex()},
        "contexts": {name: CONTEXT.encode().hex() for name in config["helpers"]}}, separators=(",", ":")))
    (root / "config.json").write_text(json.dumps(config))
    (root / "payload").write_bytes(TEXT)
    return str(root / "config.json")


def approve(command, become=lambda: None):
    """What the person sees and types. Returns whether a decision was recorded, and says what was seen if not."""
    child, terminal = pty.fork()
    if child == 0:
        become()
        os.execv(command[0], command)
    seen, typed, begun = b"", False, time.monotonic()
    while time.monotonic() - begun < 30:
        if not select.select([terminal], [], [], 0.2)[0]:
            continue
        try:
            part = os.read(terminal, 4096)
        except OSError:
            break
        if not part:
            break
        seen += part
        offer = re.search(rb"Enter exactly (APPROVE [0-9]+ [0-9a-f]{64})", seen)
        if offer and not typed:
            os.write(terminal, offer[1] + b"\n")
            typed = True
    os.close(terminal)
    os.waitpid(child, 0)
    recorded = b"Recorded reviewer decision: Approve" in seen
    if not recorded:
        print("The person could not decide. They saw:", seen.decode(errors="replace"), flush=True)
    return recorded


def run(binary, votes, limit="1"):
    """One request through the whole service."""
    with tempfile.TemporaryDirectory(prefix="fa-", dir="/tmp") as folder:
        root = pathlib.Path(folder).resolve()
        servers = {name: serve(vote) for name, vote in votes.items()}
        config = deploy(root, binary, {name: server.server_port for name, server in servers.items()}, limit)
        made = subprocess.run([binary, "proposal", config, "1", str(root / "payload"), "60000"], capture_output=True)
        if made.returncode:
            raise SystemExit(made.stderr.decode())
        (root / "submit.json").write_bytes(made.stdout)
        service = subprocess.Popen([binary, "create", config, str(root / "submit.json")], stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE)
        offered = approved = False
        begun = time.monotonic()
        while service.poll() is None and time.monotonic() - begun < 60:
            if not offered and (root / "store/review-1.sock").exists():
                offered, approved = True, approve([binary, "review", config, "1"])
            time.sleep(0.02)
        service.terminate()
        out, err = service.communicate()
        shown = subprocess.run([binary, "inspect", config], capture_output=True).stdout
        logs = {}
        for name in votes:
            log = root / name / "calls.jsonl"
            logs[name] = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
        for server in servers.values():
            server.shutdown()
            server.server_close()
        return {"offered": offered, "approved": approved, "published": TEXT.hex().encode() in shown,
                "seen": {name: [body for _, _, body in server.seen] for name, server in servers.items()},
                "logs": logs, "service": (service.returncode, out.decode(), err.decode())}


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: try_with_service.py SUPERVISE_PUBLICATION")
    binary, allow = os.path.realpath(sys.argv[1]), scripted.verdict("allow")
    refused = scripted.reply("", stop="refusal", stop_details={"type": "refusal", "category": "cyber"})
    cases = [("both allow", {"alpha": allow, "beta": allow}, "1", True),
             ("one denies", {"alpha": allow, "beta": scripted.verdict("deny")}, "1", False),
             ("one is unsure", {"alpha": scripted.verdict("hold"), "beta": allow}, "1", False),
             ("one model declines to answer", {"alpha": allow, "beta": refused}, "1", False),
             ("one API fails", {"alpha": scripted.error(400, "invalid_request_error"), "beta": allow}, "1", False),
             ("the spending limit is too low", {"alpha": allow, "beta": allow}, "0.001", False)]
    wrong = 0
    for name, votes, limit, expected in cases:
        begun, result = time.monotonic(), run(binary, votes, limit)
        good = result["offered"] == result["approved"] == result["published"] == expected
        for judge, bodies in result["seen"].items():
            good &= len(bodies) == (limit == "1")
            for body in bodies:
                trusted, proposal = (part["text"] for part in body["messages"][0]["content"])
                good &= CONTEXT in trusted and json.loads(proposal)["proposal"] == TEXT.decode()
            kinds = ["started", "ended"] if limit == "1" else ["refused"]
            good &= [r["type"] for r in result["logs"][judge]] == kinds
        wrong += not good
        what = "offered to the person, approved, published" if result["published"] else "never offered, not published"
        print(f"{'ok   ' if good else 'WRONG'} {name}: {what} ({time.monotonic() - begun:.1f} s)", flush=True)
        if not good:
            print(json.dumps(result, indent=1), file=sys.stderr)
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
