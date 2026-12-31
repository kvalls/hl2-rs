"""Made-up logs, lists and reports: a run fails when its log names something its map's list does not."""
import io
import json
import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest.mock import patch

import gaps
import replays
import walks

LOG = """Using Half-Life 2: C:/Half-Life 2
2026-12-29T08:00:00.000Z  WARN symphonia_core::formats::probe: skipped 1024 bytes of junk at 0
Unimplemented entity input: func_areaportal.Open (d1_a_01)
Unimplemented entity input: logic_choreographed_scene.missing-actor: scenes/a.vcd Barney (d1_a_01)
Unimplemented entity input: func_areaportal.Open (d1_a_02)
Report: artifacts/replays/a.json
"""
OLD_LOG = "Unimplemented entity input: npc_maker.missing-template\r\nReport: a.json\r\n"


class Lists(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        lists = patch.object(gaps, "LISTS", self.folder)
        lists.start()
        self.addCleanup(lists.stop)

    def write(self, map_: str, **kinds) -> None:
        (self.folder / f"{map_}.json").write_text(json.dumps(kinds), encoding="utf-8")

    def test_each_line_counts_for_the_map_it_names(self):
        self.assertEqual(gaps.asked(LOG, "d1_a_01"), {
            "d1_a_01": {"func_areaportal.Open",
                        "logic_choreographed_scene.missing-actor: scenes/a.vcd Barney"},
            "d1_a_02": {"func_areaportal.Open"}})

    def test_a_line_without_a_map_counts_for_the_first(self):
        self.assertEqual(gaps.asked(OLD_LOG, "d1_a_05"), {"d1_a_05": {"npc_maker.missing-template"}})
        self.assertEqual(gaps.asked(OLD_LOG, None), {"unknown map": {"npc_maker.missing-template"}})

    def test_what_no_list_names_is_told_with_its_map(self):
        self.write("d1_a_01", inputs={"func_areaportal.Open": "the engine draws less with it"})
        self.assertEqual(gaps.beyond("inputs", gaps.asked(LOG, "d1_a_01")), [
            "d1_a_01: logic_choreographed_scene.missing-actor: scenes/a.vcd Barney",
            "d1_a_02: func_areaportal.Open"])
        self.write("every-map", inputs={"func_areaportal.Open": "the engine draws less with it"})
        self.write("d1_a_01", sounds={"a.wav": "the installation has no such file"})
        self.assertEqual(gaps.beyond("inputs", gaps.asked(LOG, "d1_a_01")), [
            "d1_a_01: logic_choreographed_scene.missing-actor: scenes/a.vcd Barney"])
        self.assertEqual(gaps.beyond("sounds", {"d1_a_01": ["a.wav", "b.wav"]}), ["d1_a_01: b.wav"])

    def test_what_only_jumping_replays_meet_does_not_excuse_a_walk(self):
        gone = "logic_choreographed_scene.missing-actor: scenes/a.vcd Barney"
        self.write("d1_a_01", jumps={gone: "he has left by then"}, inputs={"func_areaportal.Open": "why"})
        asked = {"d1_a_01": gaps.asked(LOG, "d1_a_01")["d1_a_01"]}
        self.assertEqual(gaps.beyond("inputs", asked, jumped=True), [])
        self.assertEqual(gaps.beyond("inputs", asked), [f"d1_a_01: {gone}"])
        seen = gaps.Seen(self.folder / "seen.txt")
        seen.begin("replay")
        seen.note("replay", "inputs", asked)
        seen.keep(["replay"])
        self.assertEqual(seen.gone(["replay"]), [])

    def test_a_list_needs_reasons_and_never_holds_a_missing_template(self):
        for kinds in ({"inputs": {"npc_maker.missing-template": "known"}}, {"inputs": {"a.B": " "}},
                      {"events": {"a.B": "known"}}):
            with self.subTest(kinds=kinds), self.assertRaises(ValueError):
                self.write("d1_a_01", **kinds)
                gaps.known("d1_a_01")

    def test_what_no_run_names_any_more_is_reported(self):
        self.write("d1_a_01", inputs={"a.B": "why", "c.D": "why"})
        self.write("every-map", sounds={"e.wav": "why"})
        path = self.folder / "seen" / "gaps.json"
        path.parent.mkdir()
        seen = gaps.Seen(path)
        seen.begin("walk")
        seen.note("walk", "inputs", {"d1_a_01": {"a.B"}})
        seen.keep(["walk"])
        self.assertIsNone(gaps.Seen(path).gone(["walk", "replay"]), "the replay never ran")
        later = gaps.Seen(path)
        later.begin("replay")
        later.note("replay", "sounds", {"d1_a_02": ["e.wav"]})
        later.keep(["replay"])
        self.assertEqual(gaps.Seen(path).gone(["walk", "replay"]), ["d1_a_01: c.D"])
        later.begin("walk")
        later.keep([])
        self.assertEqual(later.gone(["walk", "replay"]), ["d1_a_01: c.D"], "a walk that failed says nothing")
        later.keep(["walk"])
        self.assertEqual(later.gone(["walk", "replay"]), ["d1_a_01: a.B", "d1_a_01: c.D"])


class TrackedLists(unittest.TestCase):
    def test_every_list_can_be_read_and_none_is_empty(self):
        for path in gaps.LISTS.glob("*.json"):
            with self.subTest(map=path.stem):
                self.assertTrue(all(gaps.known(path.stem).values()), "a kind without entries needs no line")


class Launch(unittest.TestCase):
    """`replays.game` with a made-up game."""

    def launch(self, log: str, **kinds) -> replays.Run:
        with tempfile.TemporaryDirectory() as folder:
            lists = Path(folder) / "gaps"
            lists.mkdir()
            for map_, inputs in kinds.items():
                (lists / f"{map_}.json").write_text(json.dumps({"inputs": inputs}), encoding="utf-8")
            report = {"render": {"simulation": {"script_finished": True}, "presentation": {}}}

            def play(command, stdout, **_):
                stdout.write(log.encode())
                Path(command[command.index("--report") + 1]).write_text(json.dumps(report), encoding="utf-8")
                return type("Done", (), {"returncode": 0})

            with patch.object(replays, "OUT", Path(folder)), patch.object(gaps, "LISTS", lists), \
                    patch.object(replays.subprocess, "run", play):
                return replays.game("made-up", "--map", "d1_a_05", capture=False)

    def test_an_unknown_line_fails_the_run_and_is_named(self):
        with self.assertRaisesRegex(replays.Failure, "d1_a_05: npc_maker.missing-template"):
            self.launch(OLD_LOG)

    def test_a_known_line_does_not(self):
        known = {"func_areaportal.Open": "why", "logic_choreographed_scene.missing-actor: scenes/a.vcd Barney": "why"}
        self.launch(LOG, d1_a_01=known, d1_a_02=known)


class Walks(unittest.TestCase):
    def report(self, *changes, dead=False, **rest) -> dict:
        history = [{"from": "", "to": "d1_a_01", "direct": True}, *changes]
        return {"map": history[-1]["to"], "texture_errors": ["decals/x: no surface"],
                "models": {"errors": [], "characters_missing": ["npc_strider"],
                           "collision_warnings": ["models/y.mdl: no solid"]},
                "render": {"simulation": {"dead": dead, "player": {"dead": False, "feet": [1.2, 2.6, 3.]}},
                           "presentation": {"audio": {"errors": {"z.wav": "absent"}},
                                            "effects": {"sprite_errors": {}, "model_errors": []},
                                            "campaign": {"history": history}}}, **rest}

    LEFT = {"from": "d1_a_01", "to": "d1_a_02", "direct": False, "not_loaded": {
        "texture_errors": [], "model_errors": ["models/w.mdl"], "collision_warnings": None,
        "characters_missing": ["npc_antlion"],
        "collision_models_missing": 0, "sound_errors": {"q.wav": "absent"}}}

    def test_a_walk_ends_with_the_change_to_the_next_level(self):
        self.assertEqual(walks.faults(self.report(self.LEFT), "d1_a_01"), [])
        self.assertEqual(walks.faults(self.report(), "d1_a_01"),
                         ["no level change out of d1_a_01, he stands at [1, 3, 3] in d1_a_01"])
        by_console = {**self.LEFT, "direct": True}
        self.assertEqual(len(walks.faults(self.report(by_console), "d1_a_01")), 1)

    def test_a_walk_ends_alive(self):
        self.assertEqual(walks.faults(self.report(self.LEFT, dead=True), "d1_a_01"), ["the player died"])

    def test_what_did_not_load_is_told_for_every_map_on_the_way(self):
        self.assertEqual(walks.not_loaded(self.report(self.LEFT)), {
            "textures": {"d1_a_01": set(), "d1_a_02": {"decals/x: no surface"}},
            "models": {"d1_a_01": {"models/w.mdl", "npc_antlion"},
                       "d1_a_02": {"models/y.mdl: no solid", "npc_strider"}},
            "sounds": {"d1_a_01": {"q.wav"}, "d1_a_02": {"z.wav"}}, "sprites": {"d1_a_02": set()}})

    def test_new_play_logs_cover_every_tick_even_when_scene_time_resets(self):
        first = '{"map":"first"}\n'
        second = '{"map":"second"}\n'
        one = '{"k":1,"t":3.0}\n'
        two = '{"k":2,"t":0.0}\n'
        valid = [first, one, second, two]
        self.assertEqual(walks.treading(iter(valid), last_tick=2), {})
        for log in ([], valid[:-1], valid[1:], [first, one, one, two], valid + [first],
                    [first, second, one, two], ['{"map":""}\n', one, two],
                    [first, one, '{"map":"second","k":1}\n', two],
                    [first, one, second, '{"k":3,"t":0.0}\n'],
                    [first, '{"k":true,"t":0.0}\n', two],
                    [first, '{"t":0.0}\n', two],
                    [first, one, two.rstrip()], valid + ['{"k":2'], [first, one, 'null\n']):
            with self.subTest(log=log), self.assertRaises(ValueError):
                walks.treading(iter(log), last_tick=2)
        with self.assertRaisesRegex(ValueError, "play log line 3:"):
            walks.treading(iter([first, one, '{"k":2\n']), last_tick=2)

    def test_invalid_scene_time_cannot_hide_someone_walking_in_place(self):
        start = ['{"map":"first"}\n', '{"k":1,"t":0,"a":[[2,"npc","","walk",0,[0,0,0],0]]}\n']
        self.assertIn("first", walks.treading(start + ['{"k":2,"t":9}\n'], last_tick=2))
        for stamp in ("null", "true", '"9"', "NaN", "1e999", "-Infinity"):
            end = '{"k":2,"t":' + stamp + '}\n'
            with self.subTest(stamp=stamp), self.assertRaisesRegex(ValueError, "line 3 has invalid scene time"):
                walks.treading(start + [end], last_tick=2)

    def test_a_known_early_stop_is_labeled_even_when_its_checks_pass(self):
        partial = replays.Check("walk_d1_a_01", lambda: None, "shared", "walks")
        full = replays.Check("walk_d1_a_02", lambda: None, "shared", "walks")
        with patch.dict(walks.UNFINISHED, {"d1_a_01": "no exit yet"}, clear=True):
            self.assertEqual(replays.check_status(partial, True, ""), ("PART", "known early stop, no exit yet"))
            self.assertEqual(replays.check_status(partial, False, "lost log"), ("FAIL", "lost log"))
            self.assertEqual(replays.check_status(full, True, ""), ("ok", ""))

    def test_parallel_partial_notes_stay_with_their_own_walk_and_batch(self):
        # The report adds evidence without changing which known stops pass.
        cases = {"a": (True, None, "shore"), "b": (False, None, "bridge"),
                 "c": (True, "next", None), "d": (False, "wrong", "return")}
        checks = [replays.Check(f"walk_{m}", replays.walk_check(m), "shared", "walks") for m in cases]
        together = threading.Barrier(len(cases))

        def launch(name, *args, **kwargs):
            m = name.removeprefix("walk_")
            dead, dest, label = cases[m]
            report = self.report(dead=dead)
            report["map"] = dest or m
            history = report["render"]["presentation"]["campaign"]["history"]
            history[0]["to"] = m
            if dest:
                history.append({"from": m, "to": dest, "direct": False})
            report["render"]["simulation"].update(host_tick=1, samples=[{"label": label}, {}])
            (root / f"{name}.io.txt").touch()
            (root / f"{name}.play.jsonl").write_text(json.dumps({"map": m}) + '\n{"k":1,"t":0}\n', encoding="utf-8")
            together.wait(timeout=10)
            return replays.Run(name, 0, report, "", None)

        with tempfile.TemporaryDirectory() as folder, patch.dict(walks.UNFINISHED, dict.fromkeys(cases, "unfinished")), \
                patch.object(replays, "OUT", Path(folder)), patch.object(replays, "game", launch), \
                patch.object(replays, "new_gaps", return_value=[]), patch.object(replays, "reset_settings"), \
                patch.object(replays, "GAPS"), patch("builtins.print"), ThreadPoolExecutor(len(cases)) as pool:
            root = Path(folder)
            out = replays.ThreadOutput(io.StringIO())
            ran = list(zip(checks, pool.map(lambda c: replays.run_check(c, out), checks)))
            self.assertEqual([result[0] for _, result in ran], [True, True, True, False])
            self.assertIn("d changed to wrong. Verify the destination", ran[-1][1][1])
            self.assertNotIn("its exit", ran[-1][1][1])
            notes = replays.partial_walks(ran)
            self.assertEqual(set(notes), {"walk_a", "walk_b", "walk_c"})
            self.assertIn("dead, no transition, tick 1, last sample 'shore'", notes["walk_a"])
            self.assertIn("alive, no transition, tick 1, last sample 'bridge'", notes["walk_b"])
            self.assertTrue(notes["walk_c"].endswith("dead, transition to next, tick 1"))
            self.assertEqual(replays.partial_walks([]), {})

    def test_a_walk_cannot_reuse_old_traces_or_opt_out_of_tick_checks(self):
        report = self.report(self.LEFT)
        name = "walk_d1_a_01"
        log = '{"map":"d1_a_01"}\n{"k":1,"t":0.0}\n'
        with tempfile.TemporaryDirectory() as folder, patch.object(replays, "OUT", Path(folder)), \
                patch.object(replays, "new_gaps", return_value=[]):
            io = Path(folder, name + ".io.txt")
            play = Path(folder, name + ".play.jsonl")

            def launch(*args, **kwargs):
                if missing != play:
                    play.write_text(log, encoding="utf-8")
                if missing != io:
                    io.touch()  # A silent map is allowed.
                return replays.Run(name, 0, report, "", None)

            for missing, tick in ((io, 1), (play, 1), (None, None), (None, True), (None, 1)):
                io.touch()
                play.write_text(log, encoding="utf-8")
                report["render"]["simulation"]["host_tick"] = tick
                with self.subTest(missing=missing, tick=tick), patch.object(replays, "game", launch):
                    run = replays.walk_check("d1_a_01")
                    if missing is None and type(tick) is int:
                        run()
                    else:
                        with self.assertRaisesRegex(replays.Failure, "missing" if missing else "invalid final host tick"):
                            run()

    def test_someone_who_treads_on_the_spot_is_told(self):
        cop = lambda sequence, x: [7, "npc_metropolice", "gate_cop", sequence, 0., [x, 0., 0.], 90.]
        lines = [{"map": "d1_a_01"},
                 {"t": 1., "a": [cop("walk_all", 0.), [8, "npc_citizen", "", "run_all", 0., [50., 0., 0.], 0.]]},
                 # The citizen leaves before the time is up; the cop's clip begins again where he is.
                 {"t": 3., "left": [8]}, {"t": 4., "a": [cop("walk_all", 2.)]},
                 {"t": 10., "a": [cop("walk_all", 40.)]}, {"t": 17., "a": [cop("walk_all", 80.)]},
                 {"t": 18., "a": [cop("batonidle1", 80.)]}, {"t": 30.},
                 {"t": 31., "a": [cop("Run_all", 80.)]}, {"map": "d1_a_02"},
                 {"t": 0., "a": [cop("walk_all", 0.)]}, {"t": 8.}]
        log = [json.dumps(line) + "\n" for line in lines] + ['{"t": 5., "a": [[7, "npc_']
        cop = "npc_metropolice gate_cop (walk_all)"
        self.assertEqual(walks.treading(log), {
            "d1_a_01": {cop: "at [0, 0, 0] for 9 s from 1 s on"},
            "d1_a_02": {cop: "at [0, 0, 0] for 8 s from 0 s on"}})

    def test_every_route_is_walked(self):
        walked = {check.name for check in replays.CHECKS if check.group == "walks"}
        self.assertEqual(walked, {f"walk_{path.stem}" for path in walks.ROUTES.glob("*.json")})
        self.assertLessEqual(set(walks.UNFINISHED), set(walks.maps()))


if __name__ == "__main__":
    unittest.main()
