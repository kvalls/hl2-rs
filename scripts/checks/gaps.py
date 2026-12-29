"""What each map is known to lack in this build, and what a run shows beyond that.

The game prints `Unimplemented entity input: <class>.<input> (<map>)` once for everything a map asks
for and does not get. Such a line stood in every log while 111 NPC makers made nobody, and nobody
read it. Now a line that the map's list does not name fails the run.

The lists are `test-inputs/expected/gaps/<map>.json` (`every-map.json` counts for each of them), by
kind, with the reason beside each entry:
  inputs    the lines above, without the map
  jumps     such lines too, but only of replays that put the player into the middle of the story,
            where somebody has left already or did not come yet; a walk never shows them
  textures, models, sounds, sprites   what did not load
They only get shorter: a new entry is written by hand after somebody looked at it, and what a map's
runs no longer name is reported. Two games share the map names `background01` and `credits`, and so
one list each.
"""
from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Iterable, Optional

LISTS = Path(__file__).resolve().parents[2] / "test-inputs" / "expected" / "gaps"
EVERY = "every-map"
KINDS = ("inputs", "jumps", "textures", "models", "sounds", "sprites", "treads")
# Nobody comes when a maker has no template: a fault of the build, never a known gap.
NEVER = ("missing-template",)
LINE = re.compile(r"^Unimplemented entity input: (.+?)(?: \(([^()\s]+)\))?\s*$", re.M)

Found = dict[str, dict[str, set]]  # map -> kind -> what is missing


def asked(log: str, first_map: Optional[str]) -> dict[str, set]:
    """What the maps of a log asked for in vain. A build from before 2026-12-29 does not name the
    map in its lines: they count for the map the run started on."""
    found: dict[str, set] = {}
    for what, map_ in LINE.findall(log):
        found.setdefault(map_ or first_map or "unknown map", set()).add(what)
    return found


def known(map_: str) -> dict[str, dict[str, str]]:
    """The map's list: kind -> entry -> reason. A map without a file is known to lack nothing."""
    path = LISTS / f"{map_}.json"
    if not path.exists():
        return {}
    listed = json.loads(path.read_text(encoding="utf-8"))
    for kind, entries in listed.items():
        if kind not in KINDS:
            raise ValueError(f"{path.name}: {kind!r} is none of {', '.join(KINDS)}")
        for what, why in entries.items():
            if any(word in what for word in NEVER):
                raise ValueError(f"{path.name}: {what} is a fault to fix, not a known gap")
            if not isinstance(why, str) or not why.strip():
                raise ValueError(f"{path.name}: {what} has no reason")
    return listed


def beyond(kind: str, found: dict[str, Iterable[str]], jumped: bool = False) -> list[str]:
    """What the maps' lists do not name, one `<map>: <what>` each; `jumped`: the run did not walk
    from the map's start."""
    kinds = (kind, "jumps") if jumped and kind == "inputs" else (kind,)

    def listed(map_: str) -> set[str]:
        lists = known(map_)
        return {what for each in kinds for what in lists.get(each, {})}

    everywhere = listed(EVERY)
    return [f"{map_}: {what}" for map_, whats in sorted(found.items())
            for what in sorted(set(whats) - everywhere - listed(map_))]


class Seen:
    """What every check found missing in the last run that passed, kept from run to run in a file."""

    def __init__(self, path: Path):
        self.path = path
        try:
            self.checks = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            self.checks = {}
        self.now: dict[str, Found] = {}

    def begin(self, check: str) -> None:
        self.now[check] = {}

    def note(self, check: str, kind: str, found: dict[str, Iterable[str]]) -> None:
        for map_, whats in found.items():
            self.now.setdefault(check, {}).setdefault(map_, {}).setdefault(kind, set()).update(whats)

    def keep(self, passed: Iterable[str]) -> None:
        for check in passed:
            self.checks[check] = {map_: {kind: sorted(whats) for kind, whats in kinds.items()}
                                  for map_, kinds in self.now.get(check, {}).items()}
        self.path.write_text(json.dumps(self.checks, indent=1, sort_keys=True), encoding="utf-8")

    def gone(self, checks: Iterable[str]) -> Optional[list[str]]:
        """Listed entries that no check found in its last run, one `<map>: <what>` each; None as
        long as one of the checks never passed, which might be the one that finds them."""
        if any(check not in self.checks for check in checks):
            return None
        seen = {(on, kind, what) for maps in self.checks.values() for map_, kinds in maps.items()
                for kind, whats in kinds.items() for what in whats for on in (map_, EVERY)}
        return [f"{path.stem}: {what}" for path in sorted(LISTS.glob("*.json"))
                for kind, entries in known(path.stem).items() for what in entries
                if (path.stem, "inputs" if kind == "jumps" else kind, what) not in seen]
