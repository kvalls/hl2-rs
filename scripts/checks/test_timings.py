import json
import tempfile
import unittest
from pathlib import Path

import timings


class Timings(unittest.TestCase):
    def test_the_line_counts_launches_and_names_the_dearest_checks(self):
        checks = {f"check{n}": float(n) for n in range(1, 8)}
        launches = [{"check": "check7", "name": "a", "seconds": 3.4},
                    {"check": "check7", "name": "b", "seconds": 3.2}]
        self.assertEqual(timings.summary(checks, launches),
                         "Times: 2 launches, 7 game-seconds; dearest checks: "
                         "check7 7 s, check6 6 s, check5 5 s, check4 4 s, check3 3 s")

    def test_only_the_last_runs_are_kept_and_a_broken_file_starts_again(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "timings.json"
            path.write_text("{", encoding="utf-8")
            for n in range(timings.KEPT + 2):
                timings.keep(path, {"run": n})
            runs = [run["run"] for run in json.loads(path.read_text(encoding="utf-8"))]
            self.assertEqual(runs, list(range(2, timings.KEPT + 2)))


if __name__ == "__main__":
    unittest.main()
