"""O52 negative controls: the console-map and campaign witness predicates pass on
faithful evidence and fail (without raising) when a witness is removed or mutated."""
import os
import unittest
from unittest.mock import patch

from replays import campaign_witnesses, check_passerby_progress, console_map_witnesses, Failure, Run, selected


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


if __name__ == "__main__":
    unittest.main()
