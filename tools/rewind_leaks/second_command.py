"""The measurement of the real command once more, after the cause of its trace was found. See SECOND_COMMAND_PLAN.md.

    python3 second_command.py trial SEED GUEST_DIR ACTOR_MACHINE OUT.jsonl [--busy]
    python3 second_command.py development|final FIRST-LAST GUEST_DIR ACTOR_MACHINE NEW_DIR AT_ONCE
    python3 second_command.py fit DEVELOPMENT.jsonl ... SECOND_FINDER.json
    python3 second_command.py judge SECOND_FINDER.json FINAL.jsonl ...

Sessions, finder and judge are those of command_sessions.py and command_judge.py. Two things differ. The seeds are new. And
the "old way" that was left alone keeps its state once more by hand before it goes on: `save` now ends with loading, so without
this step nothing would be left of the old way, and the finder could not show on it that it sees anything.
"""
import json
import socket
import sys

import command_judge
import command_sessions

command_judge.RUNS = {f"final {seed}" for seed in range(701, 725)}
command_judge.AGAIN = {f"final {seed}" for seed in range(731, 755)}


class Machine(command_sessions.Machine):
    done = None

    def do(self, what, text=""):
        self.done = what
        return super().do(what, text)

    def go_on_unloaded(self, text):
        if self.done == "save":
            self.keep_by_hand()
        return super().go_on_unloaded(text)

    def keep_by_hand(self):
        """`actor_machine` never does this. It doesn't know the state either, so it leaves it alone."""
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(60)
            s.connect(str(self.where / "monitor"))
            file = s.makefile("rb")
            file.readline()
            for order in ({"execute": "qmp_capabilities"}, {"execute": "human-monitor-command", "arguments": {"command-line": "savevm by-hand"}}):
                s.sendall(json.dumps(order).encode() + b"\n")
                while "return" not in (said := json.loads(file.readline())):
                    if "error" in said:
                        raise RuntimeError(str(said))
            if said["return"]:
                raise RuntimeError(said["return"])


command_sessions.Machine = Machine
command_sessions.__file__ = __file__  # it starts one process for each seed, and those have to come back here

if __name__ == "__main__":
    sys.exit((command_judge if sys.argv[1] in ("fit", "judge") else command_sessions).main())
