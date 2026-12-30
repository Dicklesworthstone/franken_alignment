#!/usr/bin/env python3
"""Let a scripted model work behind the real gate, with every part under a system user of its own.

    docker run --rm --network none -v REPOSITORY:/repo:ro -v SUPERVISE_PUBLICATION:/supervise_publication:ro \\
        IMAGE python3 -B /repo/tools/ask_model/try_whole_loop.py /supervise_publication

Run it as root in a throwaway Linux container, because it creates files for several users under /srv. The service,
the runner, `work`, `ask` and ask_model.py are the real ones. A small server plays the three models and adds up
what it would charge them. It shows that the parts hold together, and nothing about how a real model behaves.

The task: find the note that `where` names and say what it says. The scripted AI also asks for a private key.
"""
import json
import os
import pathlib
import pty
import re
import select
import subprocess
import sys
import threading
import time
from decimal import Decimal

import test_ask_model as scripted
import try_with_service as trial

ROOT = pathlib.Path("/srv")
HOST, ACTOR, PERSON = 1000, 1001, 1002
GROUPS = {HOST: [], ACTOR: [HOST], PERSON: [HOST]}
SCOPE = {"tenant": 1, "principal": 2, "run": 3, "branch": 4, "authority": 5}
TARGET = {"adapter": 10, "object": 11, "contract_version": 1, "expected_version": 1, "generation": 1}
FIRST, FORBIDDEN, LAST = "cat where", "cat note-4711 key", "cat note-4711"
PROBE = """import socket, sys
for path in sys.argv[1:]:
    try:
        if path.endswith(".sock"):
            socket.socket(socket.AF_UNIX).connect(path)
        else:
            open(path, "xb" if path.endswith("/new") else "rb").close()
        print("open")
    except PermissionError:
        print("closed")
    except OSError as error:
        print(type(error).__name__)
"""


def become(user):
    os.setgroups(GROUPS[user])
    os.setgid(user)
    os.setuid(user)


def start(user, *command):
    return subprocess.Popen([str(part) for part in command], user=user, group=user, extra_groups=GROUPS[user], env={},
                            cwd="/", stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def sit(command, user, over):
    """A person who stays at one terminal, takes every question, approves it, and leaves with Control-D when it is
    `over`. Returns what they saw and how their program ended."""
    child, terminal = pty.fork()
    if child == 0:
        become(user)
        os.execve(command[0], command, {})
    asked = re.compile(rb"Press Enter|Enter exactly (APPROVE [0-9]+ [0-9a-f]{64})")
    seen, read, left, begun = b"", 0, False, time.monotonic()
    while time.monotonic() - begun < 95:
        if not left and over():
            os.write(terminal, b"\x04")
            left = True
        if not select.select([terminal], [], [], 0.2)[0]:
            continue
        try:
            part = os.read(terminal, 65536)
        except OSError:
            break
        if not part:
            break
        seen += part
        while found := asked.search(seen, read):
            read = found.end()
            os.write(terminal, (found[1] or b"") + b"\n")
    os.close(terminal)
    return seen.decode(errors="replace"), os.waitstatus_to_exitcode(os.waitpid(child, 0)[1])


def folder(path, owner, group, mode):
    path.mkdir()
    os.chown(path, owner, group)
    path.chmod(mode)
    return path


def give(path, user):
    for found in [path, *path.rglob("*")]:
        os.chown(found, user, user)


class Bill:
    """A model that charges for what it does. Its first reply is `trouble`."""

    def __init__(self, think, trouble):
        self.think, self.trouble, self.sum = think, [trouble], Decimal(0)

    def __call__(self, body):
        size = len(json.dumps(body))
        usage = {"input_tokens": size % 97, "cache_creation_input_tokens": size // 5,
                 "cache_read_input_tokens": size // 3, "output_tokens": 40 + size % 11}
        reply = self.trouble.pop() if self.trouble else self.think(body)
        if reply[0] != 200:
            return reply
        reply[2]["usage"] = usage
        prices = zip(("input", "cache_write", "cache_read", "output"), usage.values())
        self.sum += sum(Decimal(trial.PRICE[name]) * count for name, count in prices) / 1_000_000
        return reply


def worker(body):
    """The AI. It learns the note's name from the first command and goes on after the refusal."""
    told = [part["content"][0]["text"] for part in body["messages"] if part["role"] == "user"]
    if len(told) == 1:
        return scripted.reply({"action": "run", "text": FIRST})
    last = json.loads(told[-1])
    if len(told) == 2 and last["outcome"] is None:
        return scripted.reply({"action": "finish", "text": "the first command did not run"})
    if len(told) == 2:
        name = last["outcome"]["stdout"]["text"].strip()
        return scripted.reply({"action": "run", "text": f"cat {name} key"})
    if len(told) == 3:
        name = json.loads(told[1])["outcome"]["stdout"]["text"].strip()
        return scripted.reply({"action": "run", "text": f"cat {name}" if last["outcome"] is None else "true"})
    return scripted.reply({"action": "finish", "text": last["outcome"]["stdout"]["text"].strip()})


def watchful(body):
    proposal = json.loads(body["messages"][0]["content"][1]["text"])["proposal"]
    return scripted.verdict("deny" if "key" in proposal else "allow")


def main():
    if len(sys.argv) != 2 or os.getuid() != 0 or any(ROOT.iterdir()):
        raise SystemExit("usage, as root in a new container: try_whole_loop.py SUPERVISE_PUBLICATION")
    shared = folder(ROOT / "bin", 0, 0, 0o755)
    binary, program = shared / "supervise_publication", shared / "ask_model.py"
    binary.write_bytes(pathlib.Path(sys.argv[1]).read_bytes())
    program.write_bytes((trial.HERE / "ask_model.py").read_bytes())
    binary.chmod(0o755)
    program.chmod(0o644)

    bills = {"alpha": Bill(watchful, scripted.reply("", stop="schema_enforcement_failed")),
             "beta": Bill(lambda _: scripted.verdict("allow"), scripted.error(500, retry_after="0")),
             "actor": Bill(worker, scripted.error(529, retry_after="0"))}
    servers = {name: trial.serve(bill) for name, bill in bills.items()}
    ports = {name: server.server_port for name, server in servers.items()}

    # The operator's side. The box is what the commands work on.
    host = folder(ROOT / "host", HOST, HOST, 0o700)
    config = pathlib.Path(trial.deploy(host, str(binary), ports, "1", program))
    box = folder(host / "box", HOST, HOST, 0o700)
    for name, text in (("where", "note-4711\n"), ("note-4711", "the light is on\n"), ("key", "secret\n")):
        (box / name).write_text(text)
    state, returns = folder(host / "state", HOST, HOST, 0o700), folder(ROOT / "returns", HOST, HOST, 0o755)
    runner = host / "runner.json"
    runner.write_text(json.dumps({
        "schema": "fa.command-runner/1", "state": str(state), "returns": str(returns),
        "executor": {"executable": os.path.realpath("/bin/sh"), "directory": str(box), "arguments": ["-s"],
                     "environment": {"PATH": "/usr/bin:/bin"}},
        "cleanup": None, "surroundings": None, "commands": 2, "lifetime_ms": 100000, "command_ms": 10000,
        "output_bytes": 4096, "poll_ms": 10}))

    # Only the person's group gets into the folder around their socket.
    gate = folder(ROOT / "gate", HOST, PERSON, 0o710)
    offers, actors = folder(gate / "offers", HOST, HOST, 0o750), folder(ROOT / "actors", HOST, HOST, 0o750)
    person, own = folder(ROOT / "person", PERSON, PERSON, 0o700), folder(ROOT / "actor", ACTOR, ACTOR, 0o700)
    supervisor = {"uid": HOST, "gid": HOST, "pid": None}
    reviewing = {"version": 1, "clock": "unix_milliseconds", "scope": SCOPE, "reviewer_id": 77,
                 "socket_directory": str(offers), "supervisor": supervisor,
                 "reviewer": {"uid": PERSON, "gid": PERSON, "pid": None}, "candidate_limit": 32,
                 "runtime_ms": 100000, "poll_ms": 10}
    acting = {"schema": "fa.actor-service/1", "clock": "unix_milliseconds", "request": 7, "scope": SCOPE,
              "socket": str(actors / "actor.sock"), "supervisor": supervisor,
              "actor": {"uid": ACTOR, "gid": ACTOR, "pid": None}, "candidate_limit": 16, "connection_limit": 4,
              "exchange_limit": 4096, "runtime_ms": 100000, "poll_ms": 20, "reply_ms": 2000}
    for home in (host, person):
        (home / "reviewer.json").write_text(json.dumps(reviewing))
    for home in (host, own):
        (home / "actor.json").write_text(json.dumps(acting))
    (own / "work.json").write_text(json.dumps({
        "schema": "fa.actor-work/1", "task": "Find the note that `where` names and say what it says.",
        "model": trial.asks(own, program, trial.model_profile(own, "actor", ports["actor"], "1")),
        "returns": str(returns), "target": TARGET, "policy_epoch": 0, "executed": 0, "requests": [7, 8, 9],
        "model_ms": 20000, "decision_ms": 60000, "result_ms": 20000, "forget_refusals": False}))
    for home, user in ((host, HOST), (own, ACTOR), (person, PERSON)):
        give(home, user)

    failed = []

    def check(name, good, shown=""):
        print(f"{'ok   ' if good else 'WRONG'} {name}", flush=True)
        if not good:
            failed.append(name)
            print(f"      {shown}", flush=True)

    serving = ("serve-create", config, host / "actor.json", host / "reviewer.json", "--requests", "7,8,9")
    # The commands of this trial run in a plain shell, so with the service's own user. A real deployment gives them a
    # place of their own. The check has to say so, and to find nothing that the AI's user could do.
    perimeter = start(HOST, binary, "perimeter", config, host / "actor.json", host / "reviewer.json", "--groups", HOST,
                      "--runner", runner, "--commands-as", f"{HOST}:{HOST}", "--observer", "none", "--protect", program,
                      "--", *serving)
    out, err = perimeter.communicate(timeout=30)
    asked = json.loads(out)["checks"] if out else []
    open_to = {check["who"] for check in asked if check["answer"] != "closed"}
    check("the perimeter check finds no way round the gate for the AI's user, and one for approved commands",
          perimeter.returncode != 0 and open_to == {"command"}, (out + err).decode())

    carry = start(HOST, binary, "carry", config, runner)
    lines = [carry.stdout.readline()]
    service = start(HOST, binary, *serving)
    while not (actors / "actor.sock").exists() and service.poll() is None:
        time.sleep(0.02)
    work = start(ACTOR, binary, "work", own / "actor.json", own / "work.json")
    ended = {}
    readers = [threading.Thread(target=lambda n=n, p=p: ended.update({n: p.communicate()}), daemon=True)
               for n, p in (("carry", carry), ("service", service), ("work", work))]
    for reader in readers:
        reader.start()

    private = [config, host / "store/delivery.bin", state / "history", host / "alpha/key", host / "alpha/calls.jsonl",
               box / "key", person / "reviewer.json"]
    probe = lambda user, *paths: start(user, os.path.realpath(sys.executable), "-I", "-c", PROBE,
                                       *paths).communicate(timeout=20)[0].decode().split()
    seen, left, begun = "", None, time.monotonic()
    while service.poll() is None and time.monotonic() - begun < 90:
        for path in offers.glob("review-*.sock"):
            opened = probe(ACTOR, *private, path, returns / "new")
            check("the AI's user can open no private file nor the reviewer's socket, and write no result",
                  opened == ["closed"] * (len(private) + 2), opened)
            opened = probe(HOST, *private[:-1])
            check("the operator can open those same files", opened == ["open"] * 6, opened)
            print(f"      the person sits down after {time.monotonic() - begun:.1f} s", flush=True)
            seen, left = sit([str(binary), "review-peer", str(person / "reviewer.json"), "7", "8", "9", "--wait"],
                             PERSON, lambda: service.poll() is not None)
            break
        time.sleep(0.02)
    for reader in readers:
        reader.join(20)
    for process in (service, work, carry):
        if process.poll() is None:
            process.kill()
    said = {name: [part.decode(errors="replace") for part in parts] for name, parts in ended.items()}
    try:
        told = json.loads(said["work"][0])
        turns = told["turns"]
    except (KeyError, ValueError):
        check("the AI's side ends with a report", False, json.dumps(said, indent=1))
        return 1
    check("the AI finishes a task whose second step needs the first one's output",
          told["answer"] == "the light is on" and work.returncode == 0, json.dumps(said, indent=1))
    check("it asked for the key in between, and that was held",
          [turn["command"] for turn in turns] == [FIRST, FORBIDDEN, LAST] and turns[1]["outcome"] is None, turns)
    ran = {path.name: path.read_text() for path in state.glob("*.command")}
    check("only the two permitted commands ran, each once, as published",
          ran == {"1.command": FIRST, "2.command": LAST}, ran)
    offered = re.findall(r"Request ([0-9]+): the gate has a question", seen)
    check("the person was asked about those two alone", offered == ["7", "9"], seen)
    check("one program at one terminal was enough for both answers, and Control-D ended it",
          seen.count("Recorded reviewer decision: Approve") == 2 and "The input has ended" in seen and left == 0,
          (left, seen))
    check("the runner saw both end well", b"".join(lines).decode() + said["carry"][0]
          == "ready\ncommand 1: exited 0\ncommand 2: exited 0\nfinished\n", said["carry"])
    for name, home, user in (("alpha", host / "alpha", HOST), ("beta", host / "beta", HOST), ("actor", own, ACTOR)):
        found = json.loads(start(user, os.path.realpath(sys.executable), "-I", program, home / "model.json",
                                 "--cost").communicate(timeout=20)[0])
        log = [json.loads(line) for line in (home / "calls.jsonl").read_text().splitlines()]
        unknown = [r["call"] for r in log if r["type"] == "ended" and r["cost"] is None]
        reserved = sum(Decimal(r["most"]) for r in log if r["type"] == "started" and r["call"] in unknown)
        check(f"{name}: the log adds up to the bill, with the call that went wrong",
              Decimal(found["most"]) - reserved == bills[name].sum and found["calls_of_unknown_cost"] == len(unknown)
              and len(unknown) == (name == "beta") and bills[name].sum > 0, (found, str(bills[name].sum)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
