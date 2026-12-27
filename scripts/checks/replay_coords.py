#!/usr/bin/env python3
"""Replay positions stay in the playable space, judged from the map files outside the game.

Every placement a movement-script fixture in test-inputs/ makes (a step's `eye`, a `setpos`
console command) is checked against its map's BSP: the eye inside the sealed map, the player
hull (or a flying camera's 1-unit box) clear of brushes and displacements, and a walking player
standing on ground. The BSP reading is the game's own (the `source-assets` crate), run through
the owned-install test `crates/source-assets/tests/replay_coords.rs`.

Only new or changed placements are checked: the ones already judged are kept in
scripts/checks/replay-coords.json, so with no coordinate change this runs no game code and needs
no installation (CI). A placement that leaves the playable space on purpose goes into
OUT_OF_BOUNDS with its reason.

Environment: RECHECK=1 judges every placement again.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from replays import GAMEPLAY_MAPS  # noqa: E402

RECORD = REPO / "scripts/checks/replay-coords.json"
FIXTURES = REPO / "test-inputs"
REQUEST = REPO / "artifacts/replay-coords/request.txt"

# The start map of the UI-check fixtures that place the player (replays.py runs them by hand);
# `<game>:<map>` for a map outside hl2/.
UI_MAPS = {
    "bevy-escort": "d3_c17_09",
    "bevy-campaign-squad": "d3_c17_10a",
    "bevy-campaign-transfer": "d1_trainstation_01",
    "bevy-campaign": "d1_trainstation_01",
    "bevy-console": "d1_trainstation_02",
    "bevy-console-map": "d1_trainstation_02",
    "bevy-debug-objectives": "d1_trainstation_02",
    "bevy-canals-lamp": "d1_canals_01",
    "bevy-flashlight-availability": "d1_canals_01",
    "bevy-flashlight-depth-actor": "d1_trainstation_02",
    "bevy-flashlight-depth-fence": "d1_trainstation_02",
    "bevy-flashlight-viewmodel-pistol": "d1_trainstation_02",
    "bevy-flashlight-viewmodel-smg": "d1_trainstation_02",
    "bevy-lostcoast-commentary": "lostcoast:d2_lostcoast",
    "bevy-spawn-at": "d1_trainstation_02",
    "bevy-supply-physics": "d1_trainstation_02",
    "bevy-test-manhacks": "d1_trainstation_02",
    "bevy-objectives-rerun": "d1_trainstation_02",
    "bevy-viewmodel-motion-blur": "d1_trainstation_02",
}
# Level changes a fixture causes without a console `map` command: fixture -> {tick: map}; a
# placement at or after the tick is on the new map.
MAP_CHANGES: dict[str, dict[int, str]] = {
    "bevy-campaign-squad": {55: "d3_c17_09", 83: "d3_c17_10a"},
    "bevy-campaign-transfer": {101: "d1_trainstation_02"},
    "bevy-campaign": {101: "d1_trainstation_02", 151: "d1_trainstation_03"},
}
# Placements outside the playable space on purpose: (fixture, step tick) -> why.
OUT_OF_BOUNDS: dict[tuple[str, int], str] = {
    ("bevy-flashlight-availability", 140): "a fatal fall: the flashlight goes out on death",
    ("bevy-movement", 1): "starts in the air to land on the bench",
    ("bevy-player-death", 1): "a fatal fall",
    ("bevy-player-on-npc-hull", 60): "drops onto the posed NPC's hull",
}

MAP_COMMAND = re.compile(r"(?:^|;)\s*(?:map|changelevel)\s+(\S+)")
SETPOS = re.compile(r"(?:^|;)\s*setpos\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)")
SPAWN_AT = re.compile(r"\bspawn_at\s+\S+\s+pos\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)")
EXEC_CMD = re.compile(r"(?:^|;)\s*exec\s+(\S+)")
PLAN_CMD = re.compile(r"""\bobjectives\s+load\s+([^\s;"']+\.json)""")
EYE_HEIGHT = 64


def number(value: float) -> str:
    return f"{value:g}"


def strip_comment(line: str) -> str:
    """The line before a `//` comment outside quotes, as the console tokenizer reads it."""
    quoted = False
    for i, c in enumerate(line):
        if c == "\"":
            quoted = not quoted
        elif not quoted and line.startswith("//", i):
            return line[:i]
    return line


def _resolve_cfg(name: str) -> Path | None:
    raw = name.strip("\"'")
    if not raw or "\\" in raw or ":" in raw or ".." in raw or raw.startswith("/"):
        return None
    rel = raw if "." in raw.rsplit("/", 1)[-1] else f"{raw}.cfg"
    path = REPO / "cfg" / rel
    return path if path.is_file() else None


def _scan_plan(value, level: str, label: str, tick: int,
               found: list[dict], seen_scripts: set[Path]) -> str:
    if isinstance(value, list):
        for entry in value:
            level = _scan_plan(entry, level, label, tick, found, seen_scripts)
        return level
    if not isinstance(value, dict):
        return level
    map_name = value.get("map")
    if isinstance(map_name, str) and map_name.strip():
        level = map_name.strip()
    for key, entry in value.items():
        if key.startswith("on_") and isinstance(entry, list):
            for hook in entry:
                if isinstance(hook, str):
                    level = _scan_command(hook, level, label, tick, found, seen_scripts)
        else:
            level = _scan_plan(entry, level, label, tick, found, seen_scripts)
    return level


def _scan_command(command: str, level: str, label: str, tick: int,
                  found: list[dict], seen_scripts: set[Path]) -> str:
    for x, y, z in SETPOS.findall(command):
        found.append({"map": level, "mode": "walk", "label": label, "tick": tick,
                      "eye": [float(x), float(y), float(z) + EYE_HEIGHT]})
    for x, y, z in SPAWN_AT.findall(command):
        found.append({"map": level, "mode": "fly", "label": label, "tick": tick,
                      "eye": [float(x), float(y), float(z)]})
    for target in EXEC_CMD.findall(command):
        cfg = _resolve_cfg(target)
        if cfg is not None and cfg not in seen_scripts:
            seen_scripts.add(cfg)
            for raw_line in cfg.read_text(encoding="utf-8", errors="replace").splitlines():
                if raw_line.lstrip().startswith("#"):
                    continue
                clean = strip_comment(raw_line)
                if clean.strip():
                    level = _scan_command(clean, level, f"{label}:{cfg.name}", tick,
                                          found, seen_scripts)
    for target in PLAN_CMD.findall(command):
        plan = REPO / target
        if not plan.is_relative_to(REPO) or ".." in Path(target).parts or plan in seen_scripts:
            continue
        if plan.is_file():
            seen_scripts.add(plan)
            data = json.loads(plan.read_text(encoding="utf-8"))
            level = _scan_plan(data, level, f"{label}:{plan.name}", tick, found, seen_scripts)
    changed = MAP_COMMAND.findall(command)
    return changed[-1] if changed else level


def placements(name: str, steps: list, start_map: str) -> list[dict]:
    """The fixture's placements in order: map, mode (walk or fly), eye, step tick and label."""
    found, fly, level, label = [], False, start_map, ""
    changes = MAP_CHANGES.get(name, {})
    for step in steps:
        tick = step.get("tick", 0)
        for at in sorted(t for t in changes if t <= tick):
            level = changes[at]
        label = step.get("label", label)
        fly = step.get("fly", fly)
        if "eye" in step:
            found.append({"map": level, "mode": "fly" if fly else "walk", "eye": step["eye"],
                          "label": label, "tick": tick})
        for ui in step.get("ui", []):
            command = ui.get("command", "") if ui.get("action") == "command" else ""
            level = _scan_command(command, level, label, tick, found, set())
    return found


def key(fixture: str, placement: dict) -> str:
    eye = " ".join(number(v) for v in placement["eye"])
    return f"{fixture} {placement['map']} {placement['mode']} {eye}"


def collect() -> tuple[dict[str, tuple[str, dict]], list[str]]:
    """Every fixture placement by key, and the fixtures with placements but no known map."""
    maps = {**GAMEPLAY_MAPS, **UI_MAPS}
    found, unmapped = {}, []
    for path in sorted(FIXTURES.glob("*.json")):
        steps = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(steps, list):
            continue
        fixture = path.stem
        start = maps.get(fixture)
        listed = placements(fixture, steps, start or "?")
        if listed and start is None:
            unmapped.append(fixture)
            continue
        for placement in listed:
            if (fixture, placement["tick"]) not in OUT_OF_BOUNDS:
                found[key(fixture, placement)] = (fixture, placement)
    return found, unmapped


def judge(pending: list[tuple[str, dict]]) -> dict[int, str]:
    """Runs the BSP check on the pending placements: index -> issue (absent when valid)."""
    REQUEST.parent.mkdir(parents=True, exist_ok=True)
    REQUEST.write_text("".join(
        f"{i} {p['map']} {p['mode']} {' '.join(number(v) for v in p['eye'])}\n"
        for i, (_, p) in enumerate(pending)), encoding="utf-8")
    result = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-q", "-p", "source-assets", "--test",
         "replay_coords", "--", "--ignored", "--nocapture"],
        cwd=REPO, env={**os.environ, "REPLAY_COORDS_REQUEST": str(REQUEST)},
        capture_output=True, text=True)
    lines = [line.split(" ", 2) for line in result.stdout.splitlines() if line.startswith("coord ")]
    if result.returncode != 0 or len(lines) != len(pending):
        sys.exit(f"replay coordinate check could not run (needs the installed game):\n"
                 f"{result.stdout[-2000:]}{result.stderr[-2000:]}")
    return {int(i): issue for _, i, issue in lines if issue != "ok"}


def main() -> int:
    found, unmapped = collect()
    if unmapped:
        print("fixtures with placements but no map in GAMEPLAY_MAPS or UI_MAPS: "
              + ", ".join(unmapped))
        return 1
    record = json.loads(RECORD.read_text(encoding="utf-8")) if RECORD.exists() else []
    checked = set() if os.environ.get("RECHECK") == "1" else set(record) & set(found)
    pending = [(k, found[k]) for k in sorted(set(found) - checked)]
    if pending:
        issues = judge([p for _, p in pending])
        for i, (k, (fixture, placement)) in enumerate(pending):
            if i in issues:
                print(f"OUT OF BOUNDS {fixture} '{placement['label']}' {placement['map']} "
                      f"{placement['mode']} eye {placement['eye']}: {issues[i]}")
            else:
                checked.add(k)
    if sorted(checked) != record:
        RECORD.write_text(json.dumps(sorted(checked), indent=0) + "\n", encoding="utf-8")
    failed = len(found) - len(checked)
    print(f"replay coordinates: {len(found)} placements, {len(pending)} checked now, "
          f"{failed} out of bounds, {len(OUT_OF_BOUNDS)} allowed out of bounds")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
