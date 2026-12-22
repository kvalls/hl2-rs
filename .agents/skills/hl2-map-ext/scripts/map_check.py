#!/usr/bin/env python3
"""Check a map extension file in a hidden game with one command, and print little.

    python3 map_check.py                          load the file, print errors and what changed
    python3 map_check.py --see main.1 hall        and say what is seen at each place
    python3 map_check.py --see main.1 --shot      and take a picture of each
    python3 map_check.py --do "ent_fire door Open" --see hall --shot
    python3 map_check.py --stop                   close the hidden game

The first call starts the packaged game without a window or sound; later calls use it
again, until --stop. It is a game of its own: the player's is never touched. A place is a
`facade_id` (the wall from the street), `facade_id.N` (its opening N, from 0), a `room_id`
(from its corner), or `x,y,z,yaw,pitch` of the eye. Pictures go to artifacts/map-check/.
Exit code: 0 loaded, 1 the file has an error or names a missing material, 2 the check itself could not run.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(REPO / ".agents/skills/hl2-session/scripts"))

import rcon  # noqa: E402
import session  # noqa: E402

MAPS = REPO / "plugins/hl2-map-extensions/maps"
OUT = REPO / "artifacts/map-check"
EYE = 64
SIZE = (960, 540)
DONE = re.compile(r"map_ext: live: |map_ext load: |keeping the previous set|map_ext: it is for |^Loaded \S+/", re.M)
ERROR = re.compile(r"map_ext load: |has no entities/ and maps/ folders|keeping the previous set|map_ext: it is for ")
NOISE = re.compile(r"^(rcon from |Loaded |map extension |map_ext: reading |map_ext: \d+ (descriptors|edits) )")


class CheckError(RuntimeError):
    """The check could not run; says nothing about the map file."""


def strip_jsonc(text: str) -> str:
    """The text without comments and commas after a last item; strings stay as they are."""
    token = re.compile(r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/', re.S)
    plain = token.sub(lambda m: m[0] if m[0][0] == '"' else " ", text)
    comma = re.compile(r'"(?:\\.|[^"\\])*"|,(?=\s*[}\]])')
    return comma.sub(lambda m: m[0] if m[0][0] == '"' else "", plain)


def look(eye: tuple, target: tuple) -> tuple:
    """The eye with the yaw and pitch that face a point."""
    dx, dy, dz = (target[i] - eye[i] for i in range(3))
    return (*eye, math.degrees(math.atan2(dy, dx)), -math.degrees(math.atan2(dz, math.hypot(dx, dy))))


def facade_view(facade: dict, part: str) -> tuple:
    """A view from the street of a facade, or of its opening number `part`."""
    x, y, width, height = 0, 0, facade["width"], facade["height"]
    if part:
        openings = facade.get("openings", [])
        if not part.isdigit() or int(part) >= len(openings):
            raise CheckError(f"{facade['facade_id']} has openings 0 to {len(openings) - 1}")
        opening = openings[int(part)]
        x, y = opening["x"], opening.get("y", 0)
        width, height = opening.get("width", 60), opening.get("height", 108)
    turn = math.radians(facade["facing"])
    out, along = (math.cos(turn), math.sin(turn)), (-math.sin(turn), math.cos(turn))
    corner, middle = facade["corner"], x + width / 2
    centre = tuple(corner[i] + along[i] * middle for i in (0, 1)) + (corner[2] + y + height / 2,)
    # The game sees 60 degrees up and 91 across; a quarter more shows what is around.
    away = max(48, 1.25 * max(height * 0.87, width * 0.49))
    # A little from the side, so that depth shows.
    eye = tuple(centre[i] + out[i] * away - along[i] * away * 0.3 for i in (0, 1)) + (centre[2],)
    return look(eye, centre)


def room_view(room: dict, storey: dict) -> tuple:
    """A view of a room from its lowest corner to the opposite one."""
    low, high, (floor, ceiling) = room["min"], room["max"], storey["z"]
    eye = (low[0] + 12, low[1] + 12, min(floor + 80, ceiling - 12))
    # Beside the corner, so that the middle of the picture is a wall and not a seam.
    return look(eye, (high[0], high[1] - (high[1] - low[1]) / 4, floor + 32))


def posed(building: dict, view: tuple) -> tuple:
    """A view of a placed building, in the map instead of the building's own coordinates."""
    pose = building.get("pose")
    if not pose:
        return view
    x, y, z, yaw, pitch = view
    turn = math.radians(pose[2])
    cos, sin = math.cos(turn), math.sin(turn)
    return (pose[0] + x * cos - y * sin, pose[1] + x * sin + y * cos, z, yaw + pose[2], pitch)


def place_view(data: dict, place: str, style: str = "") -> tuple:
    """The eye position, yaw and pitch of a place named on the command line, `style`'s too."""
    numbers = place.split(",")
    if len(numbers) == 5:
        return tuple(float(n) for n in numbers)
    name, _, part = place.partition(".")
    known = []
    styles = [s for s in data.get("styles", []) if s.get("style", "").lower() == style.lower()]
    for building in [b for part in (data, *styles) for b in part.get("buildings", [])]:
        for facade in building.get("facades", []):
            known.append(facade["facade_id"])
            if facade["facade_id"] == name:
                return posed(building, facade_view(facade, part))
        for storey in building.get("storeys", []):
            for room in storey.get("rooms", []):
                known.append(room["room_id"])
                if room["room_id"] == place:
                    return posed(building, room_view(room, storey))
    raise CheckError(f"no place {place}; there are {', '.join(known)}, or x,y,z,yaw,pitch")


def summary(shot: dict) -> list[str]:
    """What a screenshot's geometry file says, in two lines."""
    hit, lines = shot.get("crosshair"), []
    by_index = {b["index"]: b for b in shot["brushes"]}
    if hit:
        brush = by_index.get(hit.get("brush"), {})
        side = next((s for s in brush.get("sides", []) if s["side"] == hit.get("side")), {})
        point = " ".join(f"{c:g}" for c in hit["point"])
        what = "no brush (a door, glass, a prop or the ground)"
        if brush:
            what = f"{brush.get('made_by', 'a brush of the map')}, {side.get('face') or side.get('material', 'no material')}"
        lines.append(f"  middle: {what}, at {point}")
    parts: dict[str, int] = {}
    for brush in shot["brushes"]:
        if "made_by" in brush:
            parts[brush["made_by"]] = parts.get(brush["made_by"], 0) + 1
    # One building is the usual case: name it once.
    buildings = {name.split("/")[0] for name in parts}
    head = f"{buildings.pop()}/ " if len(buildings) == 1 else ""
    seen = head + ", ".join(f"{name[max(len(head) - 1, 0):]} x{n}" for name, n in parts.items())
    lines.append(f"  in view: {seen or 'nothing that the file makes'}")
    return lines


def report(text: str) -> tuple[list[str], bool]:
    """The console lines worth reading, and whether one of them is an error."""
    lines = [line.strip() for line in text.splitlines()]
    lines = [line for line in lines if line and not NOISE.match(line)]
    refused = any(ERROR.search(line) for line in lines)
    bad = refused or any("VMT absent" in line for line in lines)
    if refused:  # What follows tells of the set that was kept.
        lines = [line for line in lines if "map_ext: live: " not in line]
    return lines, bad


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class Game:
    """The hidden game, shared by the calls through a private folder."""

    def __init__(self, folder: Path):
        self.folder = folder
        self.state: dict = {}
        path = folder / "game.json"
        if path.is_file():
            self.state = json.loads(path.read_text())

    def running(self) -> bool:
        """Whether the game of the saved state is there and answers to its own password."""
        if not self.state:
            return False
        try:
            self.send("echo")
            return True
        except (OSError, RuntimeError):
            return False

    def send(self, line: str) -> str:
        return rcon.exec_command(line, port=self.state["port"], password=self.state["password"])

    def log(self) -> str:
        return (self.folder / "game.log").read_text(errors="replace")

    def wait(self, path_text, pattern: re.Pattern, start: int, timeout: float) -> str:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            text = path_text()[start:]
            if pattern.search(text):
                return text
            time.sleep(0.05)
        raise CheckError(f"no answer in {timeout:g} s; see {self.folder / 'game.log'}")

    def console(self) -> str:
        path = Path(self.state["console"])
        return path.read_text(errors="replace") if path.is_file() else ""

    def start(self, exe: Path, game_map: str) -> None:
        self.folder.mkdir(parents=True, exist_ok=True)
        self.folder.chmod(0o700)
        config = self.folder / "config"
        config.mkdir(exist_ok=True)
        name = "map-check-console.log"
        port, password = free_port(), secrets.token_hex(24)
        for old in (config / name, exe.parent / name):
            old.unlink(missing_ok=True)
        args = [str(exe), "--map", game_map, "--background", "--no-setup", "--mute"]
        args += ["--width", str(SIZE[0]), "--height", str(SIZE[1]), "-usercon", "+ip", "127.0.0.1"]
        args += ["+hostport", str(port), "+rcon_password", password, "+con_logfile", name]
        # Every map starts as installed; the check loads the file itself.
        env = {k: v for k, v in os.environ.items() if k != "HL2_RS_MAP_EXTENSIONS"}
        env["HL2_RS_CONFIG_DIR"] = str(config)
        # Default settings, never the player's own.
        env["HL2RS_SETTINGS"] = str(config / "settings.json")
        with (self.folder / "game.log").open("wb") as out:
            game = subprocess.Popen(args, cwd=REPO, env=env, stdin=subprocess.DEVNULL,
                                    stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
        self.state = {"pid": game.pid, "port": port, "password": password, "map": game_map,
                      "built": exe.stat().st_mtime}
        self.save()
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            if game.poll() is not None:
                raise CheckError(f"the game ended; see {self.folder / 'game.log'}")
            # `+` commands run once the map is loaded: the console log says that it is.
            found = next((p for p in (config / name, exe.parent / name) if p.is_file()), None)
            if found and self.running():
                self.state["console"] = str(found)
                self.save()
                self.send("sv_cheats 1")
                self.send("noclip")
                return
            time.sleep(0.1)
        raise CheckError(f"the map did not load; see {self.folder / 'game.log'}")

    def save(self) -> None:
        session.write_private_text(self.folder / "game.json", json.dumps(self.state))

    def stop(self) -> None:
        # Only a game that answers to this folder's password is ours: pids are used again.
        if self.running():
            os.kill(self.state["pid"], signal.SIGTERM)
        (self.folder / "game.json").unlink(missing_ok=True)
        self.state = {}

    def load(self, file: Path, style: str = "") -> tuple[list[str], bool]:
        start = len(self.console())
        reply = self.send(f"map_ext load {file} {style}".rstrip())
        if reply.startswith("Unknown or unimplemented command"):
            raise CheckError("the packaged game has no map-extensions plugin; build it with that one")
        if ERROR.search(reply):  # Not in the log: the file could not be read at all.
            return report(reply)
        self.wait(self.console, DONE, start, 60)
        time.sleep(0.3)  # A missing material is named just after.
        return report(self.console()[start:])

    def ready(self, game_map: str) -> None:
        """Starts the game on a map, unless it runs there with the newest build."""
        exe = session.executable_path(REPO)
        if not exe.is_file():
            raise CheckError("no packaged game; build one with the map-extensions plugin")
        fresh = (self.state.get("map"), self.state.get("built")) == (game_map, exe.stat().st_mtime)
        if not fresh or not self.running():
            self.stop()
            self.start(exe, game_map)

    def aim(self, view: tuple) -> None:
        x, y, z, yaw, pitch = view
        self.send(f"setpos {x:.1f} {y:.1f} {z - EYE:.1f}")
        self.send(f"setang {pitch:.1f} {yaw:.1f} 0")

    def picture(self) -> Path:
        start = len(self.log())
        self.send("screenshot")
        text = self.wait(self.log, re.compile(r"Wrote .+\.png"), start, 20)
        return Path(re.search(r"Wrote (.+\.png)", text)[1])

    def look_at(self, view: tuple, name: str, keep: bool, plain: bool) -> list[str]:
        self.aim(view)
        self.send(f"debug_geometry {0 if plain else 1}")
        time.sleep(0.6)
        image = self.picture()
        geometry = image.with_suffix(".json")
        eye = ",".join(str(round(v)) for v in view)
        lines = [f"{name} (--see {eye})"]
        for _ in range(40):
            if geometry.is_file():
                break
            time.sleep(0.05)
        if geometry.is_file():
            lines += summary(json.loads(geometry.read_text()))
        if keep:
            OUT.mkdir(parents=True, exist_ok=True)
            target = OUT / f"{re.sub(r'[^A-Za-z0-9_.-]+', '_', name)}.png"
            os.replace(image, target)
            lines.append(f"  picture: {target.relative_to(REPO)}")
        image.unlink(missing_ok=True)
        geometry.unlink(missing_ok=True)
        return lines


def own_game() -> Game:
    """The hidden game of this checkout."""
    checkout = hashlib.sha256(str(REPO).encode()).hexdigest()[:8]
    return Game(Path(tempfile.gettempdir()) / f"hl2rs-map-check-{checkout}")


def map_file(name: str | None) -> Path:
    if name:
        return Path(name).resolve()
    files = sorted(MAPS.glob("*_ext.json*"))
    if len(files) != 1:
        raise CheckError(f"name the file: {', '.join(f.name for f in files) or 'none in ' + str(MAPS)}")
    return files[0]


def check(args: argparse.Namespace, game: Game) -> int:
    file = map_file(args.file)
    text = file.read_text(encoding="utf-8")
    try:
        data = json.loads(strip_jsonc(text))
    except json.JSONDecodeError as error:
        print(f"{file.name}: {error}")
        return 1
    views = [(place, place_view(data, place, args.style)) for place in args.see]
    game.ready(data["map"])
    lines, bad = game.load(file, args.style)
    print("\n".join(lines))
    if bad:
        return 1
    for line in args.do:
        reply = game.send(line).strip()
        print(f"> {line}" + (f"\n{reply}" if reply else ""))
    if args.do:
        time.sleep(args.wait)
    for place, view in views:
        print("\n".join(game.look_at(view, place, args.shot, args.plain)))
    return 0


def spaced(words: list[str]) -> list[str]:
    """A place such as -3328,-870,128,180,0 is no option: with a space argparse takes it as a value."""
    return [f" {word}" if re.match(r"-[\d.]", word) else word for word in words]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file", nargs="?", help="the map file (default: the plugin's only one)")
    parser.add_argument("--see", nargs="+", default=[], metavar="PLACE", help="places to look at")
    parser.add_argument("--shot", action="store_true", help="keep a picture of each place")
    parser.add_argument("--plain", action="store_true", help="no geometry outline and panel in the pictures")
    parser.add_argument("--do", action="append", default=[], metavar="COMMAND", help="console command to run first")
    parser.add_argument("--style", default="", help="a style the map file lists (default: none)")
    parser.add_argument("--wait", type=float, default=2, help="seconds to wait after --do (default 2)")
    parser.add_argument("--stop", action="store_true", help="close the hidden game")
    args = parser.parse_args(spaced(sys.argv[1:] if argv is None else argv))
    args.see = [place.strip() for place in args.see]
    game = own_game()
    try:
        if args.stop:
            game.stop()
            return 0
        return check(args, game)
    except (CheckError, OSError, rcon.RconAuthError) as error:
        print(f"map_check: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
