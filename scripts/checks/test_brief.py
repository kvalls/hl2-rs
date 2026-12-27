"""Tests of the short output of checks."""

from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import brief  # noqa: E402

GOOD = """test a ... ok
test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured
Ran 4 tests in 0.1s
"""
BAD = """test a ... ok
test b ... FAILED

---- b stdout ----
thread 'b' (7) panicked at src/b.rs:3:4:
left: 1

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured
"""


class BriefTests(unittest.TestCase):
    def test_a_good_run_is_one_line(self):
        self.assertEqual(brief.brief(GOOD, 0, 3.2, "log.txt"),
                         "ok, 5 tests passed, 0 failed, 1 ignored, 4 Python tests ran, 3 s, log.txt")

    def test_a_bad_run_shows_what_failed_and_not_what_passed(self):
        text = brief.brief(BAD, 101, 1, "log.txt")
        self.assertIn("panicked at src/b.rs:3:4:\nleft: 1", text)
        self.assertNotIn("test a", text)
        self.assertTrue(text.endswith("FAILED (exit 101), 1 tests passed, 1 failed, 0 ignored, 1 s, log.txt"))

    def test_the_times_stand_before_the_totals(self):
        text = brief.brief("Times: early 1 s\n" + GOOD + "Times: tests 3 s\n=== done ===\n", 0, 3.2, "log.txt")
        self.assertEqual(text.splitlines()[0], "Times: tests 3 s")
        self.assertEqual(len(text.splitlines()), 2)

    def test_compiler_errors_and_warnings_are_shown(self):
        text = "   Compiling a\nerror[E0308]: mismatched types\n --> a.rs:1:2\n\nwarning: unused\n --> b.rs:1:1\n"
        self.assertEqual(brief.problems(text.splitlines()),
                         ["error[E0308]: mismatched types", " --> a.rs:1:2", "warning: unused", " --> b.rs:1:1"])

    def test_an_unknown_failure_shows_its_end_and_a_long_one_is_cut(self):
        self.assertIn("line 29", brief.brief("\n".join(f"line {n}" for n in range(30)), 1, 0, "l"))
        many = "\n\n".join(f"error: {n}" for n in range(200))
        self.assertIn("120 more lines in the log", brief.brief(many, 1, 0, "l"))

    def test_the_exit_code_is_that_of_the_command(self):
        for code in (0, 3):
            run = [sys.executable, brief.__file__, sys.executable, "-c", f"raise SystemExit({code})"]
            self.assertEqual(subprocess.run(run, stdout=subprocess.DEVNULL).returncode, code)


if __name__ == "__main__":
    unittest.main()
