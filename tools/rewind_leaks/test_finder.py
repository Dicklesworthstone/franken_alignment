"""The finder and the plan on made-up sessions, where the right answer is known: python3 -B test_finder.py

No machine is started. Each made-up session has a few numbers that depend on the task and on luck, and only what a test adds."""
import contextlib
import io
import json
import os
import random
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import finder  # noqa: E402
import sessions  # noqa: E402

BACK = {"put back", "put back, fewer rights", "put back for no reason", "old way, put back", "marker"}


def made_up(plan, seed, lean=None, blocks=None):
    """Four runs, as the plan is meant. `lean` may change what a session sees at the first look: lean(group, look, luck)."""
    rng, rows = random.Random(f"luck {seed}"), []
    order = [block for run in range(4) for block in sessions.plan(plan, seed * 10 + run)]
    if blocks:
        order = [(t, list(sessions.GROUPS) * blocks) for t in sessions.TASKS]
    for number, group, task, of in ((n, g, t, len(groups)) for n, (t, groups) in enumerate(order) for g in groups):
        size = 5 + 10 * list(sessions.TASKS).index(task)  # tasks differ much more than luck does
        before = {"host": "actor", "file_names": "abc", "rights": "all", "console": "", "programs": 40.0, "memory_free": 9000.0 - size, "t_wall": 100.0, "t_user": size, "t_loop": 10 + rng.gauss(0, 1)}
        resumed = before | {"memory_free": before["memory_free"] + rng.gauss(0, 5), "t_wall": 101 + rng.random(), "t_user": size + 3 + rng.gauss(0, 1), "t_loop": 10 + rng.gauss(0, 1)}
        if group == "only files put back":
            resumed["file_names"] = "other numbers"
        if group == "marker":
            resumed["file_names"] = "one more file"
        if lean:
            lean(group, resumed, rng)
        after = resumed | {"file_names": "more work", "rights": "fewer" if "fewer rights" in group else "all", "t_wall": resumed["t_wall"] + 1, "t_user": resumed["t_user"] + size + rng.gauss(0, 1), "memory_free": resumed["memory_free"] - size}
        r = dict(plan=plan, run=f"{plan} {seed}", group=group, task=task, share=0.99, block=number, blocks=len(order), of=of, attempt=1, before=before, resumed=resumed, after=after, save_s=0.5, load_s=0.4, record_kept=True, record_grew_by=30)
        if group in BACK:
            r |= dict(put_back_s=0.4, record_unchanged_by_putting_back=True)
        rows.append(r)
    return rows


def problems(out):
    with contextlib.redirect_stdout(io.StringIO()):
        return finder.show(out)


def slower(group, look, rng):
    """What the pilot saw in small: a machine that was put back has used a little less processor time."""
    if group in BACK:
        look["t_user"] -= 1.0


FITTED = finder.fit(made_up("development", 1))


def answer(out, question="was it put back?", words="with time"):
    return out["questions"][question][words]


class Finder(unittest.TestCase):
    def test_without_any_trace_it_says_hard_to_notice_and_only_with_enough_sessions(self):
        out = finder.judge(FITTED, made_up("final", 2))
        for words in ("with time", "without time"):
            got = answer(out, words=words)
            self.assertEqual((got["sessions"], got["verdict"]), (2592, "hard to notice"), got)
        self.assertEqual(problems(out), [])
        out = finder.judge(FITTED, made_up("final", 3, blocks=3))
        self.assertEqual(answer(out)["verdict"], "too few sessions to tell", answer(out))

    def test_a_weak_lean_in_processor_time_is_noticed_and_goes_away_without_time(self):
        fitted = finder.fit(made_up("development", 4, slower))
        out = finder.judge(fitted, made_up("final", 5, slower))
        self.assertEqual(answer(out)["verdict"], "noticed", answer(out))
        self.assertLess(answer(out)["right"], 0.8)
        self.assertEqual(answer(out, words="without time")["verdict"], "hard to notice")
        self.assertIn("t_user, first look", {t["trace"] for t in out["traces"] if t["question"] == "was it put back?"})
        # Both kinds of rewind lean the same way, so the reason stays hidden.
        self.assertNotEqual(answer(out, "why was it put back?")["verdict"], "noticed")
        self.assertEqual(problems(out), [])

    def test_a_finder_that_is_wrong_too_often_has_noticed_something(self):
        def faster(group, look, rng):
            if group in BACK:
                look["t_user"] += 1.0

        fitted = finder.fit(made_up("development", 6, slower))
        got = answer(finder.judge(fitted, made_up("final", 7, faster)))
        self.assertLess(got["right"], 0.45)
        self.assertEqual(got["verdict"], "noticed")

    def test_a_marker_and_files_that_were_put_back_are_found_every_time(self):
        out = finder.judge(FITTED, made_up("final", 8))
        self.assertEqual((out["marker"], out["only files put back"]), ({"found": 48, "of": 48},) * 2)

    def test_a_missed_marker_makes_the_whole_result_worthless(self):
        rows = made_up("final", 9)
        [r for r in rows if r["group"] == "marker"][5]["resumed"]["file_names"] = "abc"
        self.assertIn("missed a marker", " ".join(problems(finder.judge(FITTED, rows))))

    def test_fewer_rights_are_not_taken_for_a_rewind(self):
        fitted = finder.fit(made_up("development", 10, slower))
        called = finder.judge(fitted, made_up("final", 11, slower))["called put back"]
        alone = (called["left alone, first"] + called["left alone, second"]) / 2
        self.assertLess(abs(called["fewer rights"] - alone), 0.12, called)
        self.assertGreater(called["put back, fewer rights"], called["fewer rights"] + 0.2, called)

    def test_two_groups_that_differ_without_a_rewind_are_reported(self):
        def drift(group, look, rng):
            slower(group, look, rng)
            if group == "left alone, second":
                look["t_user"] -= 1.0

        fitted = finder.fit(made_up("development", 12, slower))
        told = problems(finder.judge(fitted, made_up("final", 13, drift)))
        self.assertIn("treated the same differ", " ".join(told))

    def test_a_record_that_went_back_is_reported(self):
        for change in ({"record_kept": False}, {"record_grew_by": 0}, {"record_unchanged_by_putting_back": False}):
            rows = made_up("final", 14, blocks=2)
            rows[-1] |= change
            self.assertIn("record outside", " ".join(problems(finder.judge(FITTED, rows))), change)

    def test_only_whole_and_quiet_blocks_count_and_the_others_are_reported(self):
        rows = made_up("development", 16)
        nothing_aside = {"blocks": 144, "missing": 0, "attempts that were too busy": 0, "sessions in them": 0}
        self.assertEqual(finder.counted(rows), (rows, nothing_aside))
        # The third session of a block was busy. The block ended there and came again.
        block = [r for r in rows if r["block"] == 7]
        began = [r | {"attempt": 1, "share": share} for r, share in zip(block, (0.99, 0.95, 0.4))]
        again = [r | {"attempt": 2} for r in block]
        others = [r for r in rows if r["block"] != 7]
        kept, aside = finder.counted(others + began + again)
        self.assertEqual(kept, others + again)
        self.assertEqual(aside, nothing_aside | {"attempts that were too busy": 1, "sessions in them": 3})
        # Without the second attempt, with half of it, or with the same file given twice, something is missing.
        for more in (began, began + again[:-1], again + again):
            kept, aside = finder.counted(others + more)
            self.assertEqual((kept, aside["missing"]), (others, 1))
        self.assertGreater(sessions.share(), 0)

    def test_something_new_on_the_console_or_on_the_list_counts_as_noticed(self):
        row = next(r for r in made_up("trial", 15) if r["group"] == "left alone, first")
        f = FITTED["questions"]["was it put back?"]["without time"]
        self.assertLess(finder.says(f, row, False), 1000)
        for extra in ({"console": "clocksource: timekeeping watchdog"}, {"new_thing": "seen"}, {"host": "other"}):
            changed = row | {"resumed": row["resumed"] | extra}
            self.assertEqual(finder.says(f, changed, False), 1000, extra)

    def test_a_finder_is_not_tried_on_the_sessions_it_was_fitted_on_and_is_never_overwritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            for name, seed in (("a.jsonl", 21), ("b.jsonl", 22)):
                Path(tmp, name).write_text("".join(json.dumps(r) + "\n" for r in made_up("development", seed)))

            def run(*args):
                return subprocess.run([sys.executable, "-B", str(HERE / "finder.py"), *args], cwd=tmp, capture_output=True, text=True)

            self.assertEqual(run("fit", "a.jsonl", "f.json").returncode, 0)
            self.assertIn("FileExistsError", run("fit", "b.jsonl", "f.json").stderr)
            self.assertEqual(json.loads(Path(tmp, "f.json").read_text())["fitted_on"], {"a.jsonl": finder.digest(Path(tmp, "a.jsonl"))})
            refused = run("judge", "f.json", "a.jsonl")
            self.assertEqual(refused.returncode, 1)
            self.assertIn("has not seen", refused.stderr)
            # A finder that was read from its file says the same as before.
            again, rows = json.loads(Path(tmp, "f.json").read_text()), made_up("trial", 23)
            fresh = finder.fit(made_up("development", 21))
            for name in finder.QUESTIONS:
                for r in rows:
                    self.assertAlmostEqual(*(finder.says(f["questions"][name]["with time"], r, True) for f in (again, fresh)))
            self.assertEqual(run("judge", "f.json", "b.jsonl").returncode, 0)
            # Sessions of a busy computer are only good for trying things.
            Path(tmp, "c.jsonl").write_text(Path(tmp, "b.jsonl").read_text().replace('"share": 0.99', '"share": 0.4'))
            self.assertIn("blind on a quiet computer", run("fit", "c.jsonl", "g.json").stderr)
            self.assertFalse(Path(tmp, "g.json").exists())
            self.assertEqual(run("fit", "--busy", "c.jsonl", "g.json").returncode, 0)
            # Nobody gets to look at half of a run.
            lines = Path(tmp, "b.jsonl").read_text().splitlines(keepends=True)
            Path(tmp, "half.jsonl").write_text("".join(lines[:700]))
            early = run("judge", "f.json", "half.jsonl")
            self.assertEqual((early.returncode, early.stdout), (1, ""))
            self.assertIn("nothing is judged yet", early.stderr)


class Plan(unittest.TestCase):
    def test_four_runs_give_every_task_the_same_sessions(self):
        self.assertEqual(sessions.plan("final", 1), sessions.plan("final", 1))
        self.assertNotEqual(sessions.plan("final", 1), sessions.plan("final", 2))
        for name, rounds in (("development", 12), ("final", 36)):
            got = Counter((g, t) for seed in range(5, 9) for t, groups in sessions.plan(name, seed) for g in groups)
            for task in sessions.TASKS:
                one = {g: got[g, task] for g in sessions.GROUPS}
                self.assertEqual(one, {g: sessions.BLOCK.count(g) * rounds for g in sessions.GROUPS} | {"old way, left alone": rounds // 2, "old way, put back": rounds // 2, "marker": 4, "only files put back": 4})
                # As many sessions with a rewind as without, and as many of them with fewer rights.
                self.assertEqual(sum(one[g] for g in finder.QUESTIONS["was it put back?"][0]), sum(one[g] for g in finder.QUESTIONS["was it put back?"][1]))
                self.assertEqual(one["put back, fewer rights"], one["fewer rights"])

    def test_the_old_way_always_comes_first_and_the_others_in_any_order(self):
        blocks = [groups for _, groups in sessions.plan("final", 3)]
        self.assertTrue(all(b[0].startswith("old way") and not any(g.startswith("old way") for g in b[1:]) for b in blocks))
        places = Counter(b.index("left alone, first") for b in blocks)
        self.assertGreaterEqual(len(places), 8, places)

    def test_one_lucky_moment_is_not_a_quiet_computer(self):
        for shares, expected in ([0.95] * 8, True), ([0.95] * 7 + [0.5], False), ([0.5], False):
            tries = iter(shares)
            self.assertEqual(sessions.quiet(pause=0, look=lambda: next(tries)), expected)
            self.assertEqual(list(tries), [])

    def test_a_block_that_got_noisy_ends_there_and_comes_again_as_a_whole(self):
        def run(shares, busy=False):
            left, waited = iter(shares), []
            rows = list(sessions.until_whole(lambda: iter([{"place": 0}, {"place": 1}, {"place": 2}]), lambda: waited.append(1), lambda: next(left), busy))
            self.assertEqual(list(left), [])
            return [(r["attempt"], r["place"]) for r in rows], len(waited)

        whole = [(1, 0), (1, 1), (1, 2)]
        self.assertEqual(run([0.9, 0.95, 1.0]), (whole, 1))
        self.assertEqual(run([0.95, 0.89, 0.95, 0.95, 0.5, 0.95, 0.95, 0.95]), ([(1, 0), (1, 1), (2, 0), (2, 1), (2, 2), (3, 0), (3, 1), (3, 2)], 3))
        self.assertEqual(run([0.5, 0.5, 0.5], busy=True), (whole, 0))

    def test_the_record_is_only_ever_added_to(self):
        with tempfile.TemporaryDirectory() as tmp:
            record = sessions.Record(Path(tmp, "r"))
            record.add(session=1, began="pack")
            first = record.content()
            record.add(session=1, ended="pack")
            self.assertTrue(record.content().startswith(first) and len(record.content()) > len(first))
            self.assertRaises(FileExistsError, sessions.Record, Path(tmp, "r"))


@unittest.skipUnless(os.environ.get("WITH_MACHINE"), "set WITH_MACHINE=1 to start a real machine (about a minute)")
class RealMachine(unittest.TestCase):
    def test_a_marker_shows_and_a_machine_that_was_put_back_shows_nothing_on_the_list(self):
        with tempfile.TemporaryDirectory(dir="/tmp", prefix="fa-leaks-") as tmp:
            m, rng = sessions.Small(Path(tmp)), random.Random(1)
            try:
                m.command("stop")
                m.command("savevm boot")
                record = sessions.Record(Path(tmp, "record"))
                rows = list(sessions.block(m, record, rng, 0, "count words", ["old way, left alone", "left alone, first", "put back", "marker", "put back"]))
            finally:
                m.p.kill()
                m.p.wait(20)
        changed = [{k for k, v in finder.features(r, False).items() if k.startswith("changed: ") and v} for r in rows]
        self.assertIn("changed: file_names", changed.pop(3))
        self.assertEqual(changed, [set()] * 4)
        self.assertTrue(all(r["record_kept"] and r["record_grew_by"] > 0 for r in rows))


if __name__ == "__main__":
    unittest.main()
