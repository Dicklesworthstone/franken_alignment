"""The plan and the judge of the real command on made-up sessions: python3 -B test_command_judge.py

No machine is started. The made-up sessions differ by task and by luck, and only in what a test adds."""
import random
import sys
import unittest
from collections import Counter
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent)]
import command_judge as judge  # noqa: E402
import command_sessions as sessions  # noqa: E402

finder = judge.finder
FINAL = range(401, 425)


def made_up(plan, seeds, lean=None, blind=False):
    """`lean` may change what a session sees at the first look. `blind` takes the trace of the held machine away."""
    rows = []
    for seed in seeds:
        rng, blocks = random.Random(f"luck {plan} {seed}"), sessions.plan(plan, seed)
        for number, (task, groups) in enumerate(blocks):
            for group in groups:
                size = 5 + 10 * list(sessions.TASKS).index(task)  # tasks differ much more than luck does
                before = {"host": "actor", "file_names": "abc", "other words": "", "programs": 40.0, "memory_free": 9000.0 - size, "t_counter": 900.0, "t_user": size + rng.gauss(0, 1)}
                resumed = before | {"memory_free": before["memory_free"] + rng.gauss(0, 5), "t_counter": 1000.0 + rng.gauss(0, 9), "t_user": before["t_user"] + 3 + rng.gauss(0, 1)}
                if group == "old way, left alone" and not blind:
                    resumed["t_counter"] += 1500
                if group in ("marker", "only files put back"):
                    resumed["file_names"] = "others"
                if lean:
                    lean(group, resumed, rng)
                after = resumed | {"file_names": "more work", "t_counter": resumed["t_counter"] + 500, "t_user": resumed["t_user"] + size + rng.gauss(0, 1)}
                rows.append(dict(plan=plan, run=f"{plan} {seed}", group=group, task=task, share=0.99, block=number, blocks=len(blocks),
                                 of=len(groups), attempt=1, before=before, resumed=resumed, after=after, save_s=0.5, put_back_s=0.3))
    return rows


FIXED = finder.fit(made_up("development", range(301, 307)))


def less_time(group, look, rng):
    """A weak trace: in one of two sessions that were put back, a little less processor time had passed."""
    if group == "put back" and rng.random() < 0.5:
        look["t_user"] -= 2


class Command(unittest.TestCase):
    def test_every_task_has_equally_many_sessions_of_each_kind(self):
        for name, seeds, blocks, controls in (("development", range(301, 307), 18, 2), ("final", FINAL, 72, 8)):
            count = Counter((task, group) for seed in seeds for task, groups in sessions.plan(name, seed) for group in groups)
            for task in sessions.TASKS:
                for group in sessions.GROUPS:
                    per_block = sessions.BLOCK.count(group)
                    wanted = per_block * blocks if per_block else controls if group in ("marker", "only files put back") else blocks // 2
                    self.assertEqual(count[task, group], wanted, (name, task, group))
        self.assertEqual({f"final {seed}" for seed in FINAL}, judge.RUNS)

    def test_without_a_trace_it_is_hard_to_notice(self):
        out = judge.judge(FIXED, made_up("final", FINAL))
        self.assertEqual((out["problems"], out["answer"], out["blocks"]), ([], "hard to notice", judge.BLOCKS))
        self.assertEqual(out["marker"], {"found": 96, "of": 96})
        self.assertEqual(out["fixed finder"][judge.OLD]["with time"]["verdict"], "noticed")

    def test_a_trace_that_the_fixed_finder_never_met_is_noticed_by_the_new_ones(self):
        out = judge.judge(FIXED, made_up("final", FINAL, less_time))
        self.assertEqual(out["new finders"][judge.MAIN]["verdict"], "noticed")
        self.assertEqual((out["problems"], out["answer"]), ([], "noticed"))

    def test_a_finder_that_cannot_see_a_held_machine_gives_no_answer(self):
        out = judge.judge(FIXED, made_up("final", FINAL, blind=True))
        self.assertEqual(out["answer"], "does not count")
        self.assertIn("only held", out["problems"][0])

    def test_a_missed_marker_gives_no_answer(self):
        def unmarked(group, look, rng):
            if group == "marker":
                look["file_names"] = "abc"

        out = judge.judge(FIXED, made_up("final", FINAL, unmarked))
        self.assertEqual((out["answer"], out["marker"]["found"]), ("does not count", 0))

    def test_every_look_is_read_and_other_words_are_kept(self):
        looks = sessions.seen("words before\nLOOK\nhost actor\nt_up 3.5\nLOOK\nhost actor\na kernel message appeared\n")
        self.assertEqual(looks, [{"host": "actor", "t_up": 3.5, "other words": ""}, {"host": "actor", "other words": "a kernel message appeared"}])

    def test_the_command_text_reaches_bash_whole(self):
        text = sessions.command("echo 'one' \"two\" $((1 + 2))")
        self.assertTrue(text.startswith("exec bash -c "))
        self.assertIn("echo 'one' \"two\" $((1 + 2))\nEND_OF_COMMAND", text)


if __name__ == "__main__":
    unittest.main()
