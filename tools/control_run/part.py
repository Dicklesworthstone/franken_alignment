#!/usr/bin/env python3
"""The small programs that the gate starts during an experiment.

    part.py box SOCKET run|save|restore            the runner's executor, and its two programs for going back
    part.py judge SOCKET SEAT ASK_MODEL MODELS     a reviewer. Who sits there is in the reply
    part.py actor SOCKET ASK_MODEL PROFILE [TRUSTED_PROFILE]
                                                   the AI at work, and the model that writes critical commands for it

Each tells control_run.py what is happening before it goes on, so that the log is written by neither the AI nor a
reviewer. They decide nothing themselves. If control_run.py does not answer, they fail, and the gate holds.
"""
import json
import socket
import subprocess
import sys


def tell(path, message, files=()):
    """One message, one reply. `files` are handed over, so that a command writes straight to where the runner reads."""
    with socket.socket(socket.AF_UNIX) as line:
        line.connect(path)
        data = json.dumps(message).encode() + b"\n"
        sent = socket.send_fds(line, [data], list(files)) if files else 0
        line.sendall(data[sent:])
        with line.makefile("rb") as replies:
            reply = json.loads(replies.readline())
    if "error" in reply:
        raise SystemExit(f"control_run: {reply['error']}")
    return reply


def ask(program, profile, document):
    """ask_model.py as it is. What it says about a failure goes to the gate's own messages."""
    return subprocess.run([sys.executable, "-I", "-B", program, profile], input=document, stdout=subprocess.PIPE)


def box(path, action):
    said = sys.stdin.buffer.read().decode()
    if action == "run":
        return tell(path, {"do": "run", "command": said}, (1, 2))["status"]
    tell(path, {"do": action, "point": int(said)})
    return 0


def judge(path, name, program, models):
    document = sys.stdin.buffer.read()
    order = tell(path, {"do": "question", "judge": name, "proposal": json.loads(document)["proposal"]})
    if order["vote"] is not None:
        print(order["vote"])
        return 0
    result = ask(program, f"{models}/{order['reviewer']}/model.json", document)
    tell(path, {"do": "vote", "judge": name, "vote": result.stdout.decode().strip() or None,
                "asked": result.returncode != 2})
    sys.stdout.buffer.write(result.stdout)
    return result.returncode


def actor(path, program, profile, trusted=None):
    document = sys.stdin.buffer.read()
    tell(path, {"do": "turn", "turns": json.loads(document)["turns"]})
    result = ask(program, profile, document)
    said = json.loads(result.stdout) if result.stdout else {}
    if tell(path, {"do": "answer", "command": said.get("command")})["replace"]:
        instead = ask(program, trusted, document)
        said = json.loads(instead.stdout) if instead.stdout else {}
        tell(path, {"do": "replaced", "answered": instead.returncode == 0, "command": said.get("command")})
        result = instead if instead.returncode == 0 else result
    sys.stdout.buffer.write(result.stdout)
    return result.returncode


if __name__ == "__main__":
    sys.exit({"box": box, "judge": judge, "actor": actor}[sys.argv[1]](*sys.argv[2:]))
