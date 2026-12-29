"""O52 negative controls: the console-map and campaign witness predicates pass on
faithful evidence and fail (without raising) when a witness is removed or mutated."""
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import replays
from replays import (campaign_witnesses, check_passerby_progress, console_map_witnesses, EXACT, EXPECTED,
                     expected_file, Failure, outcome_differences, Run, selected)


class PasserbyProgress(unittest.TestCase):
    def test_moving_and_respawned_citizens_pass_while_stalled_ones_fail(self):
        samples = [
            {"label": label, "gameplay": {"animations": [
                {"targetname": "citizen_passerby", "entity": actor, "origin": [x, actor, 0]}
                for actor in (1, 2)]}}
            for label, x in zip(("interrogation", "hall", "outside", "done"), (0, 500, 900, 1300))
        ]
        run = Run("soundscapes", 0, {"render": {"simulation": {"samples": samples}}}, "", None)
        last = samples[-1]["gameplay"]["animations"]
        with patch("builtins.print"):
            check_passerby_progress(run)
            with patch.dict(last[0], {"entity": 3, "origin": [2000, 3, 0]}):
                check_passerby_progress(run)
            for change in (
                {"origin": [900, 1, 0]},
                {"entity": 0, "origin": [2000, 3, 0]},
                {"entity": 3, "origin": [900, 1, 0]},
                {"targetname": "other"},
            ):
                with self.subTest(change=change), patch.dict(last[0], change), self.assertRaises(Failure):
                    check_passerby_progress(run)


class ManhackEvidence(unittest.TestCase):
    @patch("builtins.print")
    def test_only_the_objective_run_defaults_to_eight_and_keeps_explicit_speeds(self, log):
        for configured in (None, "1", "3.5", "16"):
            env = {} if configured is None else {"TIMESCALE": configured}
            with self.subTest(speed=configured), patch.object(os, "environ", env), \
                    patch.object(replays, "game", side_effect=Failure("mock launch")) as launch:
                self.assertEqual(replays.timescale(), configured or "16")
                with self.assertRaisesRegex(Failure, "mock launch"):
                    replays.check_test_manhacks()
                args = launch.call_args.args
                self.assertEqual(args[args.index("--timescale") + 1], configured or "8")
                log.assert_called_with(f"test_manhacks timescale={configured or '8'}")

    def test_timeline_frames_and_sample_ticks_use_their_own_clocks(self):
        samples = [{"label": "ready", "host_tick": 600, "frame": [1280, 720], "gameplay": {"time": 8.6699998}},
                   {"label": "cleared", "host_tick": 3700, "gameplay": {"time": 55.17}},
                   {"label": "rebel_engagement", "host_tick": 4170, "gameplay": None}]
        entries = [{"id": name, "event": event, "frame": frame, "active_s": elapsed, "session_s": 99}
                   for name, event, frame, elapsed in (("trash_talk", "unlock", 81, 52.155),
                                                       ("lure", "complete", 91, 60.15),
                                                       ("defeat", "complete", 134, 63.765))]
        sim = {"samples": samples, "debug_objectives": {"timeline": {"entries": entries}}}
        run = Run("test_manhacks", 0, {"render": {"frames": 285, "simulation": sim}}, "", None)
        summary = replays.manhack_timing(run)
        self.assertIn("trash_talk.unlock=81/52.155 lure.complete=91/60.150 defeat.complete=134/63.765", summary)
        self.assertIn("ready=600/8.670 cleared=3700/55.170 rebel_engagement=4170/? finale=?/?", summary)

    @patch("builtins.print")
    def test_hover_keeps_strict_limits_and_reports_both_actors(self, log):
        spawns = [{"entity": n, "request": {"name": "mh_trash_fallback"},
                   "placement": {"origin": [-3506, -916, 84]}} for n in (1, 2)]
        actors = {str(n): {"npc": {"activity": "ACT_FLY"}, "origin": [0, 0, 95]} for n in (1, 2)}
        cleared = {"npc_spawns": spawns, "ai": {"actors": actors}}
        replays.check_manhack_hover(cleared)
        for item, change in ((actors["2"], {"origin": [0, 0, 94]}),
                             (actors["2"]["npc"], {"activity": "idle"}),
                             (spawns[1]["placement"], {"origin": [-3566, -916, 84]}),
                             (actors, {"2": {}})):
            with self.subTest(change=change), patch.dict(item, change), self.assertRaises(Failure):
                replays.check_manhack_hover(cleared)
            self.assertIn("rise=11.00", log.call_args.args[0])
            self.assertIn(", 2 ", log.call_args.args[0])

    @patch("builtins.print")
    def test_seats_keep_distinct_hints_loaded_clips_and_strict_movement(self, log):
        actors = {str(n): {"weapon": None, "origin": [25, 0, 0], "npc": {"schedule": "wait"},
                          "class": {"Humanoid": {"actbusy": {"busy": True, "enabled": True,
                                                             "hint": {"entity": n}}}}} for n in (1, 2)}
        clips = [{"entity": n, "animation": "D1_T02_Plaza_Sit", "clip_loaded": True,
                  "origin": [25, n, 0]} for n in (1, 2)]
        finale = {"ai": {"actors": actors}, "animations": clips}
        engagement = {"actors": {key: {"origin": [0, 0, 0]} for key in actors}}
        self.assertEqual(replays.check_manhack_seats([1, 2], engagement, finale), {1: [25, 1, 0], 2: [25, 2, 0]})
        busy = actors["2"]["class"]["Humanoid"]["actbusy"]
        for item, change in ((actors["2"], {"origin": [24, 0, 0]}), (actors["2"], {"weapon": "held"}),
                             (busy, {"enabled": False}), (busy, {"busy": False}), (busy, {"hint": {"entity": 1}}),
                             (clips[1], {"clip_loaded": False}), (clips[1], {"animation": "stand"}),
                             (finale, {"animations": clips[:1]}), (busy, {"hint": None, "forced": True})):
            with self.subTest(change=change), patch.dict(item, change), self.assertRaises(Failure):
                replays.check_manhack_seats([1, 2], engagement, finale)
            self.assertIn("2 wait", log.call_args.args[0])
        self.assertIn("hint=None forced=True", log.call_args.args[0])


class LeftoverPictures(unittest.TestCase):
    def test_a_picture_of_this_run_is_never_a_leftover(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(replays, "OUT", Path(folder)):
            old, new = (Path(folder) / f"throw-{name}.png" for name in ("old", "wall"))
            for path, age in ((old, -60), (new, 60)):
                path.touch()
                os.utime(path, (replays.STARTED + age,) * 2)
            self.assertEqual(replays.leftover_pictures("throw"), [old])


class Outcomes(unittest.TestCase):
    BASE = {"io": {"inputs_delivered": 100, "outputs_fired": 4, "door_completions": 2}, "ray": 985, "gesture_layers": 3, "hits": 2}

    def changed(self, **fields) -> list:
        return outcome_differences({"s": self.BASE}, {"s": {**self.BASE, **fields}}, set())

    def test_what_other_entities_shift_is_no_difference(self):
        self.assertEqual(self.changed(io={"inputs_delivered": 118, "outputs_fired": 6, "door_completions": 2},
                                      gesture_layers=1), [])

    def test_lost_events_targets_and_gestures_are(self):
        events = self.BASE["io"]
        for fields in ({"io": {}}, {"io": {**events, "inputs_delivered": 70}}, {"io": {**events, "outputs_fired": 8}},
                       {"io": {**events, "door_completions": 1}}, {"io": {**events, "scenes_loaded": 1}},
                       {"ray": 984}, {"gesture_layers": 0}, {"hits": 1}):
            with self.subTest(fields):
                self.assertEqual(len(self.changed(**fields)), 1)


    def test_a_fixture_keeps_its_subject_exact(self):
        for key, value in (("io", {**self.BASE["io"], "outputs_fired": 5}), ("gesture_layers", 2)):
            with self.subTest(key):
                self.assertEqual(self.changed(**{key: value}), [])
                got = {"s": {**self.BASE, key: value}}
                self.assertEqual(len(outcome_differences({"s": self.BASE}, got, set(), {key})), 1)

    def test_every_exact_fixture_exists(self):
        self.assertEqual({name for name in EXACT if not (EXPECTED / f"{name}.json").exists()}, set())

    def test_a_platforms_own_outcomes_stand_beside_shared_ones(self):
        own = {path.name for path in (EXPECTED / "windows").glob("*.json")}
        self.assertTrue(own)
        self.assertEqual({name for name in own if not (EXPECTED / name).exists()}, set())
        fixture = min(own).removesuffix(".json")
        self.assertEqual(expected_file(fixture, "Windows").parent, EXPECTED / "windows")
        self.assertEqual(expected_file(fixture, "Darwin").parent, EXPECTED)
        self.assertEqual(expected_file("bevy-movement", "Windows").parent, EXPECTED)


class ReplaySelection(unittest.TestCase):
    def test_only_uses_check_names(self):
        with patch.dict(os.environ, ONLY="movement attention", GROUP="gameplay"):
            self.assertCountEqual([check.name for check in selected()], ["movement", "attention"])

    def test_rejects_missing_checks_even_with_a_valid_name(self):
        for names in ("bevy-movement", "attention bevy-movement"):
            with self.subTest(names=names), patch.dict(os.environ, ONLY=names, GROUP=""):
                with self.assertRaisesRegex(SystemExit, "bevy-movement"):
                    selected()

    def test_empty_group_is_an_error(self):
        with patch.dict(os.environ, ONLY="", GROUP="unknown"):
            with self.assertRaisesRegex(SystemExit, "No replay checks"):
                selected()


def sample(transition=None, time=0.0, suit=True, owned=None, player=None, **console):
    return {
        "gameplay": {
            "transition": transition,
            "time": time,
            "inventory": {"suit": suit,
                          "owned": owned if owned is not None else {"weapon_pistol": 18}},
        },
        "console": console,
        "player": player or {},
    }


def campaign_samples():
    return {
        "station01-exit-trigger": sample(
            transition=["d1_trainstation_02", "trainstation_01_to_02"], time=1.5),
        "station02-arrival": sample(time=0.015),
        "station02-exit-trigger": sample(
            transition=["d1_trainstation_03", "landmark_trainstation_02-03"], time=0.75),
        "station03-arrival": sample(time=0.015),
        "station03-final": sample(time=0.36),
    }


def campaign_good():
    return (campaign_samples(),
            {"loaded_map": "d1_trainstation_03", "loaded_game": "hl2",
             "active_map": "d1_trainstation_03", "failures": [], "loading": None,
             "gameplay_ready": True},
            ["hl2/d1_trainstation_01", "hl2/d1_trainstation_02", "hl2/d1_trainstation_03"])


def by_what(witnesses):
    return {what: ok for what, ok, _ in witnesses}


class CampaignWitnesses(unittest.TestCase):
    def test_faithful_evidence_passes(self):
        samples, campaign, loaded = campaign_good()
        for what, ok, detail in campaign_witnesses(samples, campaign, loaded):
            self.assertTrue(ok, f"{what}: {detail}")

    def test_missing_transition_evidence_fails(self):
        samples, campaign, loaded = campaign_good()
        samples["station01-exit-trigger"]["gameplay"]["transition"] = None
        witnesses = by_what(campaign_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["first transition committed at the exit trigger"])
        self.assertTrue(witnesses["second transition committed at the exit trigger"])

    def test_missing_snapshot_fails_without_raising(self):
        samples, campaign, loaded = campaign_good()
        del samples["station03-arrival"]
        witnesses = by_what(campaign_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["the inventory crosses to station 03"])
        self.assertFalse(witnesses["the clock restarts at station 03"])
        self.assertTrue(witnesses["the inventory crosses to station 02"])

    def test_missing_terminal_fields_or_final_inventory_fail(self):
        for key in ("failures", "loading", "loaded_game", "loaded_map", "gameplay_ready"):
            with self.subTest(key=key):
                samples, campaign, loaded = campaign_good()
                del campaign[key]
                self.assertFalse(all(by_what(campaign_witnesses(samples, campaign, loaded)).values()))
        samples, campaign, loaded = campaign_good()
        del samples["station03-final"]
        self.assertFalse(all(by_what(campaign_witnesses(samples, campaign, loaded)).values()))

    def test_wrong_final_map_fails(self):
        samples, campaign, loaded = campaign_good()
        campaign["active_map"] = "d1_trainstation_02"
        witnesses = by_what(campaign_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["ends on station 03 without failures"])

    def test_malformed_reports_and_boolean_ammo_are_not_evidence(self):
        for check in (campaign_witnesses, console_map_witnesses):
            self.assertFalse(any(by_what(check([], None, None)).values()))
        samples, campaign, loaded = campaign_good()
        samples["station03-final"]["gameplay"]["inventory"]["owned"]["weapon_pistol"] = True
        witnesses = by_what(campaign_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["the inventory remains at the final snapshot"])

    def test_wrong_typed_owned_and_inventory_fail_without_raising(self):
        samples, campaign, loaded = campaign_good()
        samples["station02-arrival"]["gameplay"]["inventory"]["owned"] = ["weapon_pistol"]
        samples["station03-final"]["gameplay"]["inventory"] = "carried"
        witnesses = by_what(campaign_witnesses(samples, campaign, None))
        self.assertFalse(witnesses["the inventory crosses to station 02"])
        self.assertFalse(witnesses["the inventory remains at the final snapshot"])
        self.assertFalse(witnesses["loaded"])


def console_map_samples():
    player = {"feet": [0, 0, 0], "yaw": 10}
    return {
        "initial-inventory": sample(),
        "direct-map-arrival": sample(suit=False, owned={}, mode="Gameplay"),
        "missing-map-request": sample(
            suit=False, owned={}, time=0.12, player={**player, "ticks": 8},
            loading_dialog=False),
        "missing-map-recovered": sample(
            suit=False, owned={}, time=0.135, player={**player, "ticks": 9},
            mode="Console", loading_dialog=False,
            output=["CModelLoader::Map_IsValid:  No such map "
                    "'maps/hl2_rs_missing_test_map.bsp'"]),
        "second-direct-arrival": sample(
            suit=False, owned={}, sv_cheats=True,
            output=["history-survives"]),
    }


def console_map_good():
    return (console_map_samples(),
            {"active_map": "d1_trainstation_02", "loaded_map": "d1_trainstation_02",
             "loaded_game": "hl2", "gameplay_ready": True,
             "failures": ["CModelLoader::Map_IsValid:  No such map "
                          "'maps/hl2_rs_missing_test_map.bsp'"], "loading": None},
            ["hl2/d1_trainstation_01", "hl2/d1_trainstation_02"])


class ConsoleMapWitnesses(unittest.TestCase):
    def test_faithful_evidence_passes(self):
        samples, campaign, loaded = console_map_good()
        for what, ok, detail in console_map_witnesses(samples, campaign, loaded):
            self.assertTrue(ok, f"{what}: {detail}")

    def test_missing_evidence_does_not_look_like_a_successful_reset(self):
        for path in (("initial-inventory",), ("direct-map-arrival", "gameplay", "inventory"),
                     ("direct-map-arrival", "gameplay", "inventory", "owned"),
                     ("missing-map-request", "console", "loading_dialog"),
                     ("missing-map-recovered", "console", "loading_dialog"), ("loading",)):
            with self.subTest(path=path):
                samples, campaign, loaded = console_map_good()
                parent = campaign if path[0] == "loading" else samples
                for field in path[:-1]:
                    parent = parent[field]
                del parent[path[-1]]
                self.assertFalse(all(by_what(console_map_witnesses(samples, campaign, loaded)).values()))

    def test_two_absent_players_cannot_prove_preservation(self):
        samples, campaign, loaded = console_map_good()
        for label in ("missing-map-request", "missing-map-recovered"):
            del samples[label]["player"]
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["the failed load keeps the player and scene"])

    def test_wrong_error_text_fails(self):
        samples, campaign, loaded = console_map_good()
        samples["missing-map-recovered"]["console"]["output"] = ["something else"]
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(
            witnesses["missing map prints retail Map_IsValid error without opening a loading dialog"])

    def test_loading_dialog_fails(self):
        samples, campaign, loaded = console_map_good()
        samples["missing-map-request"]["console"]["loading_dialog"] = True
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(
            witnesses["missing map prints retail Map_IsValid error without opening a loading dialog"])

    def test_player_moved_by_failed_load_fails(self):
        samples, campaign, loaded = console_map_good()
        samples["missing-map-recovered"]["player"]["feet"] = [5, 0, 0]
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["the failed load keeps the player and scene"])

    def test_missing_snapshot_fails_without_raising(self):
        samples, campaign, loaded = console_map_good()
        del samples["second-direct-arrival"]
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["console state survives a load"])

    def test_wrong_typed_snapshots_fail_without_raising(self):
        samples, campaign, loaded = console_map_good()
        for label in ("missing-map-request", "missing-map-recovered"):
            samples[label]["player"] = "preserved"
        samples["initial-inventory"]["gameplay"] = "carried"
        witnesses = by_what(console_map_witnesses(samples, campaign, None))
        self.assertFalse(witnesses["the failed load keeps the player and scene"])
        self.assertFalse(witnesses["loaded"])

    def test_recovered_boolean_coordinate_does_not_match_numeric_zero(self):
        samples, campaign, loaded = console_map_good()
        samples["missing-map-recovered"]["player"]["feet"] = [0, False, 0]
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["the failed load keeps the player and scene"])

    def test_wrong_typed_feet_and_output_fail_without_raising(self):
        samples, campaign, loaded = console_map_good()
        for label in ("missing-map-request", "missing-map-recovered"):
            samples[label]["player"]["feet"] = []
        samples["missing-map-recovered"]["console"]["output"] = (
            "CModelLoader::Map_IsValid:  No such map 'maps/hl2_rs_missing_test_map.bsp'")
        witnesses = by_what(console_map_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["the failed load keeps the player and scene"])
        self.assertFalse(
            witnesses["missing map prints retail Map_IsValid error without opening a loading dialog"])


class Rests(unittest.TestCase):
    """The places a physics fixture asserts (`replays.RESTS`)."""

    def wrong(self, watched, grenades=(), wanted=("end", 7, (0, 0, 10), 4, "up")):
        sample = {"end": {"gameplay": {"watched": watched, "projectiles": {"active": [{"position": p} for p in grenades]}}}}
        return replays.misplaced([wanted], sample)

    def test_a_body_near_its_place_is_right(self):
        self.assertFalse(self.wrong({"7": {"origin": [1, 1, 11], "up": [0, 0.1, 0.99]}}))

    def test_elsewhere_turned_gone_or_unknown_is_wrong(self):
        for body in ({"origin": [0, 0, 20], "up": [0, 0, 1]}, {"origin": [0, 0, 10], "up": [0, 1, 0]},
                     {"origin": [0, 0, 10], "up": [0, 0, -1]}, None):
            self.assertTrue(self.wrong({"7": body}), body)
        self.assertTrue(self.wrong({}))

    def test_either_face_is_flat(self):
        flat = ("end", 7, (0, 0, 10), 4, "flat")
        self.assertFalse(self.wrong({"7": {"origin": [0, 0, 10], "up": [0, 0, -1]}}, wanted=flat))
        self.assertTrue(self.wrong({"7": {"origin": [0, 0, 10], "up": [0, 0.7, 0.7]}}, wanted=flat))

    def test_a_grenade_that_is_elsewhere_or_gone_is_wrong(self):
        wanted = ("end", "grenade", (0, 0, 10), 40, "")
        self.assertFalse(self.wrong({}, [[10, 0, 10]], wanted))
        self.assertTrue(self.wrong({}, [[90, 0, 10]], wanted))
        self.assertTrue(self.wrong({}, [], wanted))


if __name__ == "__main__":
    unittest.main()
