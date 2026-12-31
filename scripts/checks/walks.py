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


def ending(report: dict, map_: str) -> tuple[bool, list[str]]:
    """Death and level changes from the route's map, excluding direct console loads."""
    simulation = report["render"]["simulation"]
    history = report["render"]["presentation"]["campaign"]["history"]
    dead = simulation["dead"] or simulation["player"]["dead"]
    return dead, [row.get("to") or "?" for row in history if row["from"] == map_ and not row["direct"]]


def progress(report: dict, map_: str) -> str:
    """What happened in this run, independently of why the route is marked unfinished."""
    dead, exits = ending(report, map_)
    simulation = report["render"]["simulation"]
    state = "dead" if dead else "alive"
    change = f"transition to {exits[0]}" if exits else "no transition"
    note = f"{state}, {change}, tick {simulation['host_tick']}"
    for sample in reversed(simulation.get("samples") or []):
        if sample.get("label"):
            return f"{note}, last sample {sample['label']!r}"
    return note


def faults(report: dict, map_: str) -> list[str]:
    """Why the walk through `map_` did not get to its exit."""
    dead, exits = ending(report, map_)
    wrong = []
    if dead:
        wrong.append("the player died")
    if not exits:
        feet = [round(x) for x in report["render"]["simulation"]["player"]["feet"]]
        wrong.append(f"no level change out of {map_}, he stands at {feet} in {report['map']}")
    return wrong


# Somebody who walks or runs this long (seconds) and stays within so many units treads on the spot.
TREADS, ROOM = 8., 16.


def play_rows(play_log: Iterable[str], last_tick: int | None) -> Iterable[dict]:
    """Fresh logs cover the host ticks across map changes. Older logs may end mid-line."""
    tick, marker = 0, False
    for number, text in enumerate(play_log, 1):
        if not text.endswith("\n"):
            if last_tick is None:
                break
            raise ValueError(f"play log line {number} is truncated")
        try:
            row = json.loads(text)
        except json.JSONDecodeError as error:
            raise ValueError(f"play log line {number}: {error.msg}") from error
        if last_tick is not None:
            if not isinstance(row, dict):
                raise ValueError(f"play log line {number} is not an object")
            if "map" in row:
                if marker or len(row) != 1 or not isinstance(row["map"], str) or not row["map"]:
                    raise ValueError(f"play log line {number} is an invalid map marker")
                marker = True
            else:
                if tick == 0 and not marker:
                    raise ValueError(f"play log line {number} precedes the first map")
                tick += 1
                marker = False
                if type(row.get("k")) is not int or row["k"] != tick:
                    raise ValueError(f"play log line {number} expected tick {tick}, got {row.get('k')!r}")
                now = row.get("t")
                if type(now) not in (int, float) or not math.isfinite(now):
                    raise ValueError(f"play log line {number} has invalid scene time {now!r}")
        yield row
    if marker:
        raise ValueError("play log ended with a map marker")
    if last_tick is not None and tick != last_tick:
        raise ValueError(f"play log ended at tick {tick}, report ended at {last_tick}")


def treading(play_log: Iterable[str], *, last_tick: int | None = None) -> dict[str, dict[str, str]]:
    """Who walked and got nowhere on each map, and where and for how long.
    Pass the report's last host tick for a fresh run to require a complete log."""
    walking, found, map_, now = {}, {}, "", 0.

    def stopped(id_: int) -> None:
        since, place, who = walking.pop(id_, (now, None, ""))
        if now - since >= TREADS:
            how = f"at {[round(x) for x in place]} for {now - since:.0f} s from {since:.0f} s on"
            found.setdefault(map_, {}).setdefault(who, how)

    for line in play_rows(play_log, last_tick):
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
