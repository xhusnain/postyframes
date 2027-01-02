import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import race


@unittest.skipIf(os.name == "nt", "ps")
class Race(unittest.TestCase):
    def go(self, tools, films=("a", "b"), rounds=2, more=()):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            (d / "kept").mkdir()
            (d / "kept" / "old").write_text("old")
            (d / "race.json").write_text(json.dumps({"rounds": rounds, "films": list(films), "tools": tools}))
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                code = race.main([str(d / "race.json"), "--json", str(d / "all.json"), *more])
            return code, said.getvalue(), json.loads((d / "all.json").read_text()), (d / "kept" / "old").exists()

    def test_tools_take_turns_and_every_render_is_counted(self):
        code, said, rows, _ = self.go({"x": {"command": "echo {film} > {out}"}, "y": {"command": "echo y > {out}"}})
        self.assertEqual(code, 0)
        self.assertEqual([r["tool"] for r in rows], ["x", "y", "y", "x", "y", "x", "x", "y"])
        self.assertIn("| All, time |", said)

    def test_time_computing_and_memory_of_children_count(self):
        burn = "python3 -c \"import time; x = bytearray(150000000); t = time.process_time()\nwhile time.process_time() - t < 0.6: pass\" & wait; echo done > {out}"
        _, _, rows, _ = self.go({"calm": {"command": "sleep 0.5; echo x > {out}"}, "busy": {"command": burn}}, ["a"], 1)
        calm, busy = (next(r for r in rows if r["tool"] == t) for t in ("calm", "busy"))
        self.assertGreater(calm["time"], 0.45)
        self.assertLess(calm["computing"], 0.3)
        self.assertGreater(busy["computing"], 0.5)
        self.assertGreater(busy["memory"], calm["memory"] + 100)

    def test_a_failed_render_and_a_missing_video_are_named(self):
        code, said, _, _ = self.go({"broken": {"command": "echo no such film >&2; exit 3"}, "silent": {"command": "true"}}, ["a"], 1)
        self.assertEqual(code, 1)
        self.assertIn("no such film", said)
        self.assertIn("| a | failed | failed |", said)

    def test_kept_work_is_put_aside_and_comes_back(self):
        code, _, _, there = self.go({"x": {"command": "test ! -e kept && mkdir kept && echo x > {out}", "clean": ["kept"]}}, ["a"], 2)
        self.assertEqual((code, there), (0, True))
        for bad in ("..", "."):
            with self.assertRaises(SystemExit):
                self.go({"x": {"command": "true", "clean": [bad]}}, ["a"], 1)

    def test_other_programs_are_seen_and_the_film_is_raced_again(self):
        burner = subprocess.Popen([sys.executable, "-c", "while True: pass"])
        try:
            _, said, rows, _ = self.go({"x": {"command": "sleep 2; echo x > {out}"}}, ["a"], 1, ["--others", "0.4", "--again", "1"])
        finally:
            burner.kill()
            burner.wait()
        self.assertIn("NOT QUIET: ", said)
        self.assertIn("a is raced again", said)
        self.assertEqual([r["counted"] for r in rows], [False, True])

    def test_the_warm_round_is_not_counted_and_the_videos_stay(self):
        with tempfile.TemporaryDirectory() as d:
            kept = Path(d) / "videos"
            _, _, rows, _ = self.go({"x": {"command": "echo x > {out}"}}, ["a"], 1, ["--warm", "--keep", str(kept)])
            self.assertEqual([r["counted"] for r in rows], [False, True])
            self.assertEqual(sorted(p.name for p in kept.iterdir()), ["round0-a-x-0.mp4", "round1-a-x-0.mp4"])

    def test_a_render_that_hangs_is_stopped(self):
        code, said, _, _ = self.go({"x": {"command": "sleep 30"}}, ["a"], 1, ["--limit", "1"])
        self.assertEqual(code, 1)
        self.assertIn("stopped after 1 s", said)

    def test_a_busy_computer_is_said(self):
        _, said, _, _ = self.go({"x": {"command": "echo x > {out}"}}, ["a"], 1, ["--load", "-1"])
        self.assertIn("1 of 1 renders began on a busy computer", said)


if __name__ == "__main__":
    unittest.main()
