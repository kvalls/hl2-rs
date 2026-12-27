"""Where the time of a replay suite goes: one line for the console and a file of the last runs."""
from __future__ import annotations

import json
from pathlib import Path

# Runs kept in the file, and checks named in the line.
KEPT = 10
NAMED = 5


def summary(checks: dict[str, float], launches: list[dict]) -> str:
    """The launches, the seconds they took together and the dearest checks."""
    dearest = sorted(checks.items(), key=lambda item: item[1], reverse=True)[:NAMED]
    names = ", ".join(f"{name} {seconds:.0f} s" for name, seconds in dearest)
    total = sum(launch["seconds"] for launch in launches)
    return f"Times: {len(launches)} launches, {total:.0f} game-seconds; dearest checks: {names}"


def keep(path: Path, run: dict) -> None:
    """Adds a run to the file, newest last, and drops the oldest beyond KEPT."""
    try:
        runs = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        runs = []
    path.write_text(json.dumps([*runs, run][-KEPT:], indent=1), encoding="utf-8")
