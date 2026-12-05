"""Tests for replay_coords.py: which placements a fixture makes and on which map."""
import unittest

import replay_coords


class Placements(unittest.TestCase):
    def test_fly_carries_over_and_setpos_places_the_feet(self):
        steps = [
            {"tick": 1, "eye": [1, 2, 3], "fly": True, "label": "a"},
            {"tick": 2, "eye": [4, 5, 6]},
            {"tick": 3, "fly": False, "ui": [{"action": "command", "command": "sv_cheats 1; setpos 7 8 9"}]},
        ]
        found = replay_coords.placements("f", steps, "m")
        self.assertEqual([(p["mode"], p["eye"], p["label"], p["tick"]) for p in found], [
            ("fly", [1, 2, 3], "a", 1), ("fly", [4, 5, 6], "a", 2), ("walk", [7.0, 8.0, 73.0], "a", 3)])

    def test_a_map_command_moves_the_following_placements(self):
        steps = [
            {"tick": 1, "eye": [0, 0, 0], "ui": [{"action": "command", "command": "map other"}]},
            {"tick": 2, "eye": [1, 1, 1]},
        ]
        self.assertEqual([p["map"] for p in replay_coords.placements("f", steps, "start")],
                         ["start", "other"])

    def test_listed_level_changes_apply_from_their_tick(self):
        replay_coords.MAP_CHANGES["changes"] = {10: "next"}
        try:
            steps = [{"tick": 9, "eye": [0, 0, 0]}, {"tick": 10, "eye": [0, 0, 0]}]
            self.assertEqual([p["map"] for p in replay_coords.placements("changes", steps, "first")],
                             ["first", "next"])
        finally:
            del replay_coords.MAP_CHANGES["changes"]

    def test_spawn_at_and_an_execd_repository_cfg_are_placements(self):
        import tempfile
        from pathlib import Path
        saved = replay_coords.REPO
        with tempfile.TemporaryDirectory() as root:
            (Path(root) / "cfg").mkdir()
            (Path(root) / "cfg" / "scene.cfg").write_text(
                "# a hash line\n"
                "echo \"a//b\"; setpos 10 20 30 // a comment: setpos 1 1 1\n"
                "spawn_at npc_manhack pos 4 5 6 targetname m\n", encoding="utf-8")
            replay_coords.REPO = Path(root)
            try:
                steps = [{"tick": 1, "ui": [{"action": "command",
                                             "command": "spawn_at item_battery pos 1 2 3; exec scene"}]}]
                found = replay_coords.placements("f", steps, "m")
            finally:
                replay_coords.REPO = saved
        self.assertEqual([(p["mode"], p["eye"]) for p in found], [
            ("fly", [1.0, 2.0, 3.0]), ("walk", [10.0, 20.0, 94.0]), ("fly", [4.0, 5.0, 6.0])])

    def test_comments_outside_quotes_only(self):
        self.assertEqual(replay_coords.strip_comment('echo "a//b"; x // c'), 'echo "a//b"; x ')
        self.assertEqual(replay_coords.strip_comment("no comment"), "no comment")

    def test_nested_objective_hooks_reached_through_a_launcher_are_scanned(self):
        import tempfile
        from pathlib import Path
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "cfg").mkdir()
            (root / "cfg" / "scene.cfg").write_text(
                'alias setup "objectives load cfg/scene.json"; setup', encoding="utf-8")
            (root / "cfg" / "scene.json").write_text(
                '{"steps":[{"group":"outer","tasks":[{"group":"inner","tasks":['
                '{"id":"a","on_start":["spawn_at item_battery pos 1 2 3"],'
                '"on_failed":["exec scene"]}]}]}]}', encoding="utf-8")
            steps = [{"tick": 1, "ui": [{"action": "command", "command": "exec scene"}]}]
            with patch.object(replay_coords, "REPO", root):
                found = replay_coords.placements("f", steps, "m")
        self.assertEqual([p["eye"] for p in found], [[1., 2., 3.]])

    def test_standalone_plan_with_map_sets_level_for_hooks(self):
        import tempfile
        from pathlib import Path
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "cfg").mkdir()
            (root / "cfg" / "solo.json").write_text(
                '{"id":"solo","title":"Solo","map":"d1_trainstation_02",'
                '"on_start":["setpos 10 20 30","spawn_at npc_manhack pos 4 5 6"],'
                '"condition":{"shots_fired":{"count":1}}}',
                encoding="utf-8",
            )
            steps = [{"tick": 1, "ui": [{"action": "command", "command": "objectives load cfg/solo.json"}]}]
            with patch.object(replay_coords, "REPO", root):
                found = replay_coords.placements("f", steps, "start")
        self.assertEqual([(p["map"], p["mode"], p["eye"]) for p in found], [
            ("d1_trainstation_02", "walk", [10.0, 20.0, 94.0]),
            ("d1_trainstation_02", "fly", [4.0, 5.0, 6.0]),
        ])

    def test_multi_map_plan_switches_map_for_sequential_children(self):
        import tempfile
        from pathlib import Path
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "cfg").mkdir()
            (root / "cfg" / "tour.json").write_text(
                '{"id":"tour","title":"Tour","map":"map_a","sequence":['
                '{"id":"one","title":"One","on_start":["setpos 1 2 3"],"condition":{"shots_fired":{"count":1}}},'
                '{"id":"two","title":"Two","map":"map_b","on_start":["setpos 4 5 6"],"condition":{"shots_fired":{"count":1}}}'
                ']}',
                encoding="utf-8",
            )
            steps = [{"tick": 1, "ui": [{"action": "command", "command": "objectives load cfg/tour.json"}]}]
            with patch.object(replay_coords, "REPO", root):
                found = replay_coords.placements("f", steps, "start")
        self.assertEqual([(p["map"], p["mode"], p["eye"]) for p in found], [
            ("map_a", "walk", [1.0, 2.0, 67.0]),
            ("map_b", "walk", [4.0, 5.0, 70.0]),
        ])

    def test_every_placing_fixture_has_a_map_and_the_record_is_current(self):
        found, unmapped = replay_coords.collect()
        self.assertEqual(unmapped, [])
        record = set(replay_coords.json.loads(replay_coords.RECORD.read_text(encoding="utf-8")))
        self.assertEqual(sorted(set(found) - record), [],
                         "new or changed replay coordinates: run scripts/checks/replay_coords.py")


if __name__ == "__main__":
    unittest.main()
