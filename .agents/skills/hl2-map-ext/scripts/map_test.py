#!/usr/bin/env python3
"""Test a map extension file in a hidden game from a list of steps, and print a short table.

    python3 map_test.py steps.txt [--verbose]

One step a line; `#` starts a comment. A failed check does not stop the ones after it. The
game is the one of map_check.py (`map_check.py --stop` closes it).

    load FILE [STYLE]      load a map file live; fails if it has an error. FILE is relative to the
                           steps, or names one of the plugin's maps; one outside a maps/
                           folder gets the plugin's own entities/
    look PLACE             stand at a place of map_check.py: a room, a facade, x,y,z,yaw,pitch
    use [SECONDS]          press the Use key on what is in the middle of the view
    do COMMAND             run a console command
    wait SECONDS
    light < N, light > N   the mean brightness of the view, 0 to 255, without the geometry panel
    console REGEX          the console said this since the last `load`, `use` or `do`
    shot NAME              keep a picture in artifacts/map-check/

Exit code: 0 all passed, 1 a check failed, 2 the test itself could not run.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
import time
from pathlib import Path

import map_check
from map_check import CheckError, Game

sys.path.insert(0, str(map_check.REPO / "scripts/checks"))

from images import png_rgb  # noqa: E402

ARGUMENTS = {"load": r"\S+( \S+)?", "look": r"\S+", "use": r"([\d.]+)?", "do": r".+", "wait": r"[\d.]+",
             "light": r"[<>] ?[\d.]+", "console": r".+", "shot": r"[\w.-]+"}


def parse(text: str) -> list[tuple[int, str, str]]:
    """The line number, name and argument of every step; a wrong one is an error that names it."""
    steps = []
    for number, line in enumerate(text.splitlines(), 1):
        line = re.sub(r"(^|\s)#.*", "", line).strip()
        if not line:
            continue
        name, _, argument = line.partition(" ")
        argument = argument.strip()
        if name not in ARGUMENTS:
            raise CheckError(f"line {number}: no step {name}; there are {', '.join(ARGUMENTS)}")
        if not re.fullmatch(ARGUMENTS[name], argument):
            raise CheckError(f"line {number}: {line!r} is not right; see --help")
        steps.append((number, name, argument))
    if not steps or steps[0][1] != "load":
        raise CheckError("the first step must load a map file")
    return steps


def placed(file: Path, folder: Path) -> Path:
    """A copy of a lone map file in a folder the game can load, with the plugin's entities."""
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(map_check.MAPS.parent / "entities", folder / "entities")
    (folder / "maps").mkdir()
    return Path(shutil.copy(file, folder / "maps" / file.name))


def brightness(image: Path) -> float:
    pixels = png_rgb(image)[2]
    return sum(pixels) / len(pixels)


class Test:
    """The steps carried out in the game."""

    def __init__(self, game: Game, folder: Path):
        self.game, self.folder = game, folder
        self.data: dict = {}
        self.style, self.since = "", 0

    def run(self, name: str, argument: str) -> tuple[bool | None, str]:
        """Whether a check passed (`None`: the step checks nothing), and what was found."""
        return getattr(self, f"step_{name}")(argument)

    def step_load(self, argument: str) -> tuple[bool, str]:
        path, _, self.style = argument.partition(" ")
        file = (self.folder / path).resolve()
        if not file.exists():
            file = map_check.MAPS / path
        self.data = json.loads(map_check.strip_jsonc(file.read_text(encoding="utf-8")))
        self.game.ready(self.data["map"])
        if file.parent.name != "maps":
            file = placed(file, self.game.folder / "test")
        self.since = len(self.game.console())
        lines, bad = self.game.load(file, self.style)
        return not bad, "; ".join(lines)

    def step_look(self, argument: str) -> tuple[None, str]:
        self.game.aim(map_check.place_view(self.data, argument, self.style))
        self.game.send("debug_geometry 0")
        time.sleep(0.3)
        return None, ""

    def step_use(self, argument: str) -> tuple[None, str]:
        self.since = len(self.game.console())
        self.game.send("+use")
        try:
            time.sleep(float(argument or 0.1))
        finally:
            self.game.send("-use")
        return None, ""

    def step_do(self, argument: str) -> tuple[None, str]:
        self.since = len(self.game.console())
        return None, self.game.send(argument).strip()

    def step_wait(self, argument: str) -> tuple[None, str]:
        time.sleep(float(argument))
        return None, ""

    def step_light(self, argument: str) -> tuple[bool, str]:
        image = self.game.picture()
        found = brightness(image)
        image.unlink()
        limit = float(argument[1:])
        return (found < limit if argument[0] == "<" else found > limit), f"{found:.1f}"

    def step_console(self, argument: str) -> tuple[bool, str]:
        text = self.game.console()[self.since:]
        found = re.search(argument, text)
        return bool(found), found[0] if found else "not said"

    def step_shot(self, argument: str) -> tuple[None, str]:
        target = map_check.OUT / f"{argument}.png"
        target.parent.mkdir(parents=True, exist_ok=True)
        self.game.picture().replace(target)
        return None, str(target.relative_to(map_check.REPO))


def test(steps: list[tuple[int, str, str]], run, verbose: bool) -> int:
    """Carries out the steps; prints the checks, or all steps, and how many passed."""
    passed = failed = 0
    for number, name, argument in steps:
        good, found = run(name, argument)
        passed += good is True
        failed += good is False
        if good is False or verbose or name in ("light", "console", "shot"):
            word = {True: "ok", False: "FAILED", None: "-"}[good]
            print(f"{word:6} {number:3} {name} {argument}".rstrip() + (f": {found}" if found else ""))
        if good is False and name == "load":
            print("the rest was not run: it needs that file")
            break
    print(f"{passed} passed, {failed} failed")
    return int(failed > 0)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("steps", type=Path, help="the file with the steps")
    parser.add_argument("--verbose", action="store_true", help="print every step and what it answered")
    args = parser.parse_args(argv)
    try:
        steps = parse(args.steps.read_text(encoding="utf-8"))
        run = Test(map_check.own_game(), args.steps.resolve().parent).run
        return test(steps, run, args.verbose)
    except (CheckError, OSError, ValueError, KeyError, map_check.rcon.RconAuthError) as error:
        print(f"map_test: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
