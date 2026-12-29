"""Walks through whole maps: what the report of a run with a route says about it.

`test-inputs/routes/<map>.json` takes the player from a map's start to its exit the way a person
goes (docs/playtests.md). Such a walk counts when it ends with the change to the next level, alive,
and when everything the maps on the way name was loaded.
"""
from __future__ import annotations

import json
import math
import re
from pathlib import Path
from typing import Iterable

ROUTES = Path(__file__).resolve().parents[2] / "test-inputs" / "routes"
# Walks that are known to end before the exit, with what is left to do. The rest of what a walk is
# asked for holds for them too, as far as they come.
UNFINISHED: dict[str, str] = {
    "d1_canals_01a": "its last canal was not reached yet (docs/playtests.md, Maps)",
}


def maps() -> list[str]:
    """Every map with a route: a new route is walked without being named anywhere else."""
    return sorted(path.stem for path in ROUTES.glob("*.json"))


def faults(report: dict, map_: str) -> list[str]:
    """Why the walk through `map_` did not get to its exit."""
    simulation = report["render"]["simulation"]
    history = report["render"]["presentation"]["campaign"]["history"]
    wrong = []
    if simulation["dead"] or simulation["player"]["dead"]:
        wrong.append("the player died")
    if not any(row["from"] == map_ and not row["direct"] for row in history):
        feet = [round(x) for x in simulation["player"]["feet"]]
        wrong.append(f"no level change out of {map_}, he stands at {feet} in {report['map']}")
    return wrong


# Somebody who walks or runs this long (seconds) and stays within so many units treads on the spot.
TREADS, ROOM = 8., 16.


def treading(play_log: Iterable[str]) -> dict[str, dict[str, str]]:
    """Who walked and got nowhere on each map, and where and for how long, from the lines of a `--play-log`. It has a row for an actor only
    when his animation or his place changes, and names those who left. The last line may be cut short."""
    walking, found, map_, now = {}, {}, "", 0.

    def stopped(id_: int) -> None:
        since, place, who = walking.pop(id_, (now, None, ""))
        if now - since >= TREADS:
            how = f"at {[round(x) for x in place]} for {now - since:.0f} s from {since:.0f} s on"
            found.setdefault(map_, {}).setdefault(who, how)

    for text in play_log:
        if not text.endswith("\n"):
            break
        line = json.loads(text)
        if "map" in line:
            for id_ in list(walking):
                stopped(id_)
            map_ = line["map"]
            continue
        now = line["t"]
        for id_, class_, name, sequence, _, place, _ in line.get("a", []):
            on_foot = re.match(r"(walk|run|sprint)", sequence, re.I)
            if id_ in walking and not (on_foot and math.dist(place, walking[id_][1]) <= ROOM):
                stopped(id_)
            if on_foot:
                walking.setdefault(id_, (now, place, f"{class_} {name or id_} ({sequence})"))
        for id_ in line.get("left", []):
            stopped(id_)
    for id_ in list(walking):
        stopped(id_)
    return found


def not_loaded(report: dict) -> dict[str, dict[str, set]]:
    """What did not load, and which characters nobody sees, by kind and map: the report's own lists are those of the last map, and
    each level change keeps the lists of the map it left."""
    presentation = report["render"]["presentation"]
    models, effects = report["models"], presentation["effects"]
    found = {report["map"]: {
        "textures": report["texture_errors"], "sprites": effects["sprite_errors"],
        "sounds": presentation["audio"]["errors"],
        "models": [*models["errors"], *models.get("characters_missing", []),
                   *models["collision_warnings"], *effects["model_errors"]]}}
    for row in presentation["campaign"]["history"]:
        left = row.get("not_loaded")
        if row["from"] and left:
            found.setdefault(row["from"], {}).update({
                "textures": left["texture_errors"] or [], "sounds": left["sound_errors"] or {},
                "models": [what for key in ("model_errors", "characters_missing", "collision_warnings")
                           for what in left.get(key) or []]})
    by_kind: dict[str, dict[str, set]] = {}
    for map_, kinds in found.items():
        for kind, whats in kinds.items():
            by_kind.setdefault(kind, {})[map_] = set(map(str, whats))
    return by_kind
