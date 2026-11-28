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

    def test_every_placing_fixture_has_a_map_and_the_record_is_current(self):
        found, unmapped = replay_coords.collect()
        self.assertEqual(unmapped, [])
        record = set(replay_coords.json.loads(replay_coords.RECORD.read_text(encoding="utf-8")))
        self.assertEqual(sorted(set(found) - record), [],
                         "new or changed replay coordinates: run scripts/checks/replay_coords.py")


if __name__ == "__main__":
    unittest.main()
