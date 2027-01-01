"""What second_command.py changes: python3 -B test_second_command.py. No machine is started."""
import json
import socket
import sys
import tempfile
import threading
import unittest
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent)]
import second_command as second  # noqa: E402

old = second.command_sessions


class Pretend(second.Machine):
    """A control line that writes down its orders, and a program that does nothing."""

    def __init__(self, folder):
        self.where, self.program, self.last, self.orders = Path(folder), "/usr/bin/true", 0, []
        self.door = socket.socket(socket.AF_UNIX)
        self.door.bind(str(self.where / "monitor"))
        self.door.listen()
        threading.Thread(target=self.answer, daemon=True).start()
        # Nobody answers on the line for commands, so what runs there fails after the machine went on.
        lines = socket.socket(socket.AF_UNIX)
        lines.bind(str(self.where / "commands"))
        lines.listen()
        self.lines = lines
        threading.Thread(target=lambda: lines.accept()[0].close(), daemon=True).start()

    def answer(self):
        while True:
            try:
                caller = self.door.accept()[0]
            except OSError:
                return
            with caller, caller.makefile("rwb", buffering=0) as line:
                line.write(b'{"QMP": {}}\n')
                for asked in line:
                    asked = json.loads(asked)
                    self.orders.append(asked.get("arguments", {}).get("command-line", asked["execute"]))
                    line.write(b'{"return": ""}\n')

    def go(self):
        try:
            self.go_on_unloaded("echo")
        except Exception:
            pass
        return [order for order in self.orders if order != "qmp_capabilities"]


class TheOldWay(unittest.TestCase):
    def after(self, *steps):
        with tempfile.TemporaryDirectory(dir="/tmp") as folder:
            machine = Pretend(folder)
            try:
                for step in steps:
                    machine.do(step)
                return machine.go()
            finally:
                machine.door.close()
                machine.lines.close()

    def test_a_machine_that_was_left_alone_was_kept_last(self):
        self.assertEqual(self.after("run", "save"), ["savevm by-hand", "cont", "stop"])

    def test_a_machine_that_was_put_back_was_loaded_last(self):
        self.assertEqual(self.after("run", "save", "cleanup", "restore"), ["cont", "stop"])


class TheRest(unittest.TestCase):
    def test_every_seed_is_new_and_the_sessions_use_the_changed_control(self):
        new = second.command_judge.RUNS | second.command_judge.AGAIN
        self.assertEqual(len(new), 48)
        self.assertFalse(new & {f"final {seed}" for seed in [*range(401, 425), *range(431, 455)]})
        self.assertIs(old.Machine, second.Machine)
        self.assertEqual(Path(old.__file__).name, "second_command.py")


if __name__ == "__main__":
    unittest.main()
