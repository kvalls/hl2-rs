"""Tests of the step list of the map extension test (no game is started)."""

import contextlib
import io
from pathlib import Path
import sys
import unittest

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / ".agents" / "skills" / "hl2-map-ext" / "scripts"))

import map_test  # noqa: E402


class MapTestTests(unittest.TestCase):
    def test_steps_are_read_with_their_lines(self):
        text = "# lamps\nload a.jsonc\n\nlook hall  # the room\nuse\nlight > 40\ndo ent_fire a#2 Break\n"
        self.assertEqual(map_test.parse(text), [
            (2, "load", "a.jsonc"), (4, "look", "hall"), (5, "use", ""), (6, "light", "> 40"),
            (7, "do", "ent_fire a#2 Break")])

    def test_every_step_has_a_function_and_a_line_of_help(self):
        for name in map_test.ARGUMENTS:
            self.assertTrue(callable(getattr(map_test.Test, f"step_{name}")))
            self.assertIn(f"\n    {name} ", map_test.__doc__)

    def test_wrong_steps_are_named(self):
        for text, why in (("look hall", "first step"), ("", "first step"), ("load a\nlite > 4", "line 2: no step lite"),
                          ("load a\nlight 40", "line 2"), ("load a\nwait", "line 2")):
            with self.subTest(text), self.assertRaisesRegex(map_test.CheckError, why):
                map_test.parse(text)

    def test_only_checks_are_printed_and_a_failed_one_does_not_stop_the_rest(self):
        found = {"load": (True, "live"), "use": (None, ""), "light": (False, "3.0"), "console": (True, "yes")}
        steps = map_test.parse("load a\nuse\nlight > 40\nconsole yes")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = map_test.test(steps, lambda name, _: found[name], False)
        self.assertEqual(code, 1)
        self.assertEqual(out.getvalue().splitlines(), [
            "FAILED   3 light > 40: 3.0", "ok       4 console yes: yes", "2 passed, 1 failed"])

    def test_nothing_runs_after_a_file_that_did_not_load(self):
        ran = []
        with contextlib.redirect_stdout(io.StringIO()):
            map_test.test(map_test.parse("load a\nuse"), lambda name, _: ran.append(name) or (False, "bad"), False)
        self.assertEqual(ran, ["load"])


if __name__ == "__main__":
    unittest.main()
