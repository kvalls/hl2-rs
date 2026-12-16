"""O52 negative controls: the console-map and campaign witness predicates pass on
faithful evidence and fail (without raising) when a witness is removed or mutated."""
import unittest

from replays import campaign_witnesses, console_map_witnesses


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
    }


def campaign_good():
    return (campaign_samples(),
            {"active_map": "d1_trainstation_03", "failures": [], "loading": None,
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

    def test_wrong_final_map_fails(self):
        samples, campaign, loaded = campaign_good()
        campaign["active_map"] = "d1_trainstation_02"
        witnesses = by_what(campaign_witnesses(samples, campaign, loaded))
        self.assertFalse(witnesses["ends on station 03 without failures"])


def console_map_samples():
    player = {"feet": [0, 0, 0], "yaw": 10}
    return {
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
            {"failures": ["CModelLoader::Map_IsValid:  No such map "
                          "'maps/hl2_rs_missing_test_map.bsp'"], "loading": None},
            ["hl2/d1_trainstation_01", "hl2/d1_trainstation_02"])


class ConsoleMapWitnesses(unittest.TestCase):
    def test_faithful_evidence_passes(self):
        samples, campaign, loaded = console_map_good()
        for what, ok, detail in console_map_witnesses(samples, campaign, loaded):
            self.assertTrue(ok, f"{what}: {detail}")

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


if __name__ == "__main__":
    unittest.main()
