"""Tests of the map extension check (no game is started)."""

import json
from pathlib import Path
import sys
import unittest

REPO = Path(__file__).resolve().parents[2]
SKILL = REPO / ".agents" / "skills" / "hl2-map-ext"
sys.path.insert(0, str(SKILL / "scripts"))

import map_check  # noqa: E402

FACADE = {"facade_id": "main", "corner": [0, 0, 0], "facing": 0, "width": 128, "height": 128,
          "openings": [{"opening": "glass.window", "x": 100, "y": 20, "width": 20, "height": 40}]}
ROOM = {"room_id": "hall", "min": [-200, 0], "max": [-16, 100]}
DATA = {"buildings": [{"facades": [FACADE], "storeys": [{"z": [64, 184], "rooms": [ROOM]}]}]}


class MapCheckTests(unittest.TestCase):
    def test_comments_go_and_strings_stay(self):
        text = '{ // note\n "a": "x // y, ]", /* b */ "c": [1, 2,], }'
        self.assertEqual(json.loads(map_check.strip_jsonc(text)), {"a": "x // y, ]", "c": [1, 2]})

    def test_every_map_file_and_each_of_its_places_is_understood(self):
        for file in map_check.MAPS.glob("*_ext.json*"):
            data = json.loads(map_check.strip_jsonc(file.read_text(encoding="utf-8")))
            for building in data["buildings"]:
                for facade in building["facades"]:
                    map_check.place_view(data, facade["facade_id"])
                    for number in range(len(facade["openings"])):
                        map_check.place_view(data, f"{facade['facade_id']}.{number}")
                for storey in building["storeys"]:
                    for room in storey["rooms"]:
                        map_check.place_view(data, room["room_id"])

    def test_an_opening_is_seen_from_the_street_on_every_side(self):
        # The middle of the opening is 110 along the wall, to the right as seen from the street.
        for facing, along, out in ((0, (0, 1), (1, 0)), (90, (-1, 0), (0, 1)),
                                   (180, (0, -1), (-1, 0)), (270, (1, 0), (0, -1))):
            x, y, z, yaw, pitch = map_check.facade_view(dict(FACADE, facing=facing), "0")
            away = x * out[0] + y * out[1]
            self.assertGreater(away, 0)
            self.assertEqual((z, round(pitch)), (40, 0))
            radians = map_check.math.radians(yaw)
            step = away / -(map_check.math.cos(radians) * out[0] + map_check.math.sin(radians) * out[1])
            hit = (x + step * map_check.math.cos(radians), y + step * map_check.math.sin(radians))
            self.assertAlmostEqual(hit[0] * along[0] + hit[1] * along[1], 110, places=3)

    def test_places(self):
        self.assertEqual(map_check.place_view(DATA, "1,2,3,90,-5"), (1, 2, 3, 90, -5))
        x, y, z, _, _ = map_check.place_view(DATA, "hall")
        self.assertTrue(-200 < x < -16 and 0 < y < 100 and 64 < z < 184)
        for wrong, named in (("attic", "main, hall"), ("main.4", "0 to 0")):
            with self.assertRaisesRegex(map_check.CheckError, named):
                map_check.place_view(DATA, wrong)

    def test_a_style_has_places_of_its_own(self):
        data = {**DATA, "styles": [{"style": "Night", "buildings": DATA["buildings"]}]}
        data["buildings"] = []
        self.assertEqual(map_check.place_view(data, "hall", "night"), map_check.place_view(DATA, "hall"))
        with self.assertRaises(map_check.CheckError):
            map_check.place_view(data, "hall")

    def test_a_place_may_start_with_a_minus(self):
        self.assertEqual(map_check.spaced(["--see", "-3328,-870,128,180,0", "hall", "--shot"]),
                         ["--see", " -3328,-870,128,180,0", "hall", "--shot"])

    def test_report_keeps_what_matters(self):
        noise = 'rcon from "127.0.0.1:1": command "x"\nmap_ext: reading m\nmap_ext: 3 edits on hl2/m\n'
        good = noise + "map_ext: live: 2 surfaces changed"
        self.assertEqual(map_check.report(good), (["map_ext: live: 2 surfaces changed"], False))
        refused = "map_ext: m: main: unknown room x; keeping the previous set"
        self.assertEqual(map_check.report(f"{noise}{refused}\nmap_ext: live: nothing differs"), ([refused], True))
        missing = "a/b: VMT absent: materials/a/b.vmt"
        self.assertEqual(map_check.report(f"{good}\n{missing}")[1], True)

    def test_a_file_the_game_cannot_read_fails_at_once(self):
        game = map_check.Game(Path("no such folder"))
        game.console = lambda: ""
        refused = "map_ext load: a.jsonc: unknown field `wall`"
        game.send = lambda line: refused
        self.assertEqual(game.load(Path("a.jsonc")), ([refused], True))
        sent = []
        game.send = lambda line: sent.append(line) or refused
        game.load(Path("a.jsonc"), "night")
        self.assertEqual(sent, ["map_ext load a.jsonc night"])
        game.send = lambda line: "Unknown or unimplemented command: map_ext"
        with self.assertRaises(map_check.CheckError):
            game.load(Path("a.jsonc"))

    def test_summary_names_the_parts_in_view(self):
        sides = [{"side": "+x", "material": "wood/a"}]
        shot = {"crosshair": {"brush": 7, "side": "+x", "point": [1.5, 2, 3]},
                "brushes": [{"index": 7, "made_by": "house/hall/floor", "sides": sides},
                            {"index": 8, "made_by": "house/hall/floor"}, {"index": 9}]}
        self.assertEqual(map_check.summary(shot), ["  middle: house/hall/floor, wood/a, at 1.5 2 3",
                                                   "  in view: house/ hall/floor x2"])

    def test_the_guide_names_only_what_exists(self):
        guide = (SKILL / "SKILL.md").read_text(encoding="utf-8")
        entities = REPO / "plugins/hl2-map-extensions/entities"
        # A file may contain one descriptor or a catalog. Recipes can also
        # define a window locally before referring to it by name.
        names = set()
        for path in entities.glob("*.json*"):
            data = json.loads(map_check.strip_jsonc(path.read_text(encoding="utf-8")))
            names.update(entry["id"] for entry in data.get("descriptors", [data]))
        names.update(map_check.re.findall(r'"id": "([^"]+)", "kind": "window"', guide))
        for name in map_check.re.findall(r'"opening": "([^"]+)"', guide):
            self.assertIn(name, names)


if __name__ == "__main__":
    unittest.main()
