"""Packaged replays and captures, with assertions on each run's report.

Cross-platform (Python 3.9+, no packages): builds the packaged game once
(scripts/build-bevy.sh, or scripts/build-bevy.ps1 on Windows), copies it to
artifacts/replays/game, runs every check as its own bounded launch of that copy with its own
`--report`, and checks what the report records. Prints one ok/FAIL line per check; details in
artifacts/replays/<check>.log, reports and captures next to it.

Groups:
  ui          menus, Options, console, campaign transitions, captions, saved settings: the
              labelled UI states, loaded maps and saved settings
  gameplay    every other test-inputs fixture on its map, three layers deep: checks every
              fixture must pass (labels at their ticks, capture, entity poses, I/O budget, asset
              and sound loading), specific assertions for movement, doors, weapons, effects,
              particles and attention, and each labelled sample's outcome compared with
              test-inputs/expected/<fixture>.json; plus `coverage`, which fails when a fixture
              is not run by any check
  walks       every map of test-inputs/routes from its start to its exit (walks.py): the change to
              the next level, alive, with everything loaded

Whatever a check launches fails when its log names something the map asked for and did not get,
unless the map's list in test-inputs/expected/gaps has it with a reason (gaps.py).

Every check starts from default settings (the copy's own hl2-config.json; bin/hl2-config.json
is never touched; a check that needs particular settings writes them itself).

Categories:
  shared      every platform, in the background (`--background`: no window, nothing takes
              focus, `--capture` reads the game frame)
  windowed    every platform, needs a real window and takes focus (opt in: WINDOWED=1)
  macos       macOS only, windowed (opt in: WINDOWED=1)
  windows     Windows only, windowed (opt in: WINDOWED=1)

Environment (no arguments, so the command line never changes):
  ONLY="console options"   use check names without the bevy- fixture prefix
  GROUP=ui | GROUP=gameplay | GROUP=walks   run one group
  JOBS=4                   run 4 checks at once, longest first (without JOBS: one game per 3 CPU
                           cores and per 4 GB of memory beyond 4 GB, three on a 10-core 16 GB Mac)
  TIMESCALE=16             gameplay replays run their ticks this many times faster (1 = real time)
                           test_manhacks defaults to 8 unless TIMESCALE is set
  UI_TIMESCALE=4           other launches run unpaced and this many times faster, except checks
                           marked real_time (1 = real time)
  WINDOWED=1               also run the windowed checks of this platform
  NO_BUILD=1               use bin/ as it is
  PACKAGE=<folder>         check the packaged game in that folder, and build nothing
  FRESH=1                  run every check, also those that passed before with the same inputs (see
                           passes.py; ONLY= does the same for the checks it names)
  CHANGED=1                run only the checks that the changes since the last complete pass can
                           affect (see changed.py); CHANGED=<commit>: the changes since that commit
  UPDATE_EXPECTED=1        record the gameplay outcomes as expected (after a reviewed change)
"""
from __future__ import annotations

import json
import math
import os
import platform
import re
import shutil
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path
import changed
import gaps
import passes
import timings
import walks
from images import pixel_changes, pixel_mask, png_rgb
from typing import Callable, Iterable, Optional

REPO = Path(__file__).resolve().parents[2]
OUT = REPO / "artifacts" / "replays"
SYSTEM = platform.system()  # Darwin, Windows, Linux
EXE_NAME = "hl2-bevy.exe" if SYSTEM == "Windows" else "hl2-bevy"
# The checks run a copy of the packaged game. Each check has its own settings file
# (HL2RS_SETTINGS), started from a profile in profiles/, so checks run side by side and
# bin/hl2-config.json is never touched.
GAME = OUT / "game"
EXE = GAME / EXE_NAME
PROFILES = REPO / "profiles"
SETTINGS = threading.local()
# Scripts that drive single launches without run_check (and may point it elsewhere) use this.
CONFIG = GAME / "hl2-config.json"


STARTED = time.time()
# Every launch of this run: its check, its name and its seconds.
LAUNCHES: list[dict] = []
# What each check found missing on its maps, for the entries of the lists that nothing names any more.
GAPS = gaps.Seen(OUT / "gaps.json")


def timescale(default: str = "16") -> str:
    """How many times faster gameplay replays run their ticks."""
    return os.environ.get("TIMESCALE", default)


def config_file() -> Path:
    """The running check's settings file, or CONFIG outside a check."""
    return getattr(SETTINGS, "path", None) or CONFIG


def reset_settings(profile: str = "test") -> None:
    """Starts the running check's settings from a profile (a copy; the profile never changes)."""
    shutil.copyfile(PROFILES / f"{profile}.json", config_file())


# ---- running the game ---------------------------------------------------------------------

@dataclass
class Run:
    name: str
    exit: int
    report: dict
    log: str
    capture: Optional[Path]
    pictures: dict[Path, int] = field(default_factory=dict)

    def samples(self) -> dict:
        return {s["label"]: s for s in self.report["render"]["simulation"]["samples"] if s.get("label")}

    def sample(self, label: str) -> dict:
        found = self.samples().get(label)
        if found is None:
            raise Failure(f"{self.name}: no sample labelled {label!r}")
        return found

    def shot(self, name: str) -> Path:
        """The picture the movement script's `shot` of this name saved."""
        if self.capture is None:
            raise Failure(f"{self.name}: capture was disabled")
        path = self.capture.with_name(f"{self.capture.stem}-{name}.png")
        if not png_size(path) or self.pictures.get(path) != path.stat().st_mtime_ns:
            raise Failure(f"{self.name}: no fresh, complete picture {name!r}")
        return path

    def shown(self, name: str) -> dict:
        """The presentation report of the frame of that picture."""
        return self.report["render"]["shots"][name]

    def console(self) -> dict:
        return self.report["render"]["presentation"]["console"]

    def loaded(self) -> list[str]:
        return [line[len("Loaded "):] for line in self.console()["output"] if line.startswith("Loaded ")]

    def campaign(self) -> dict:
        return self.report["render"]["presentation"]["campaign"]


class Failure(Exception):
    pass


class Unanswered(Failure):
    """A map asked for something that neither the game nor the map's list of gaps has."""

    def __init__(self, run: Run, missing: list[str]):
        super().__init__(f"{run.name}: the game has no answer for {'; '.join(missing)}")
        self.run = run


def new_gaps(kind: str, found: dict[str, Iterable[str]], jumped: bool = False) -> list[str]:
    """What is missing, by map, and not on the map's list."""
    GAPS.note(getattr(SETTINGS, "check", ""), kind, found)
    return gaps.beyond(kind, found, jumped)


def check_unstable_counter() -> None:
    """"field.counter" ignores only that counter of a field."""
    want = {"s": {"gibs": {"spawned": 8, "removed": 8}}}
    expect("removed may differ", outcome_differences(want, {"s": {"gibs": {"spawned": 8, "removed": 7}}},
                                                     {"gibs.removed"}), [])
    expect("spawned still compared",
           len(outcome_differences(want, {"s": {"gibs": {"spawned": 7, "removed": 8}}}, {"gibs.removed"})), 1)


def picture_stamps(name: str) -> dict[Path, int]:
    """Record auxiliary pictures before and after the launch that must produce them."""
    pictures = {}
    for path in OUT.glob(f"{name}-*.png"):
        try:
            pictures[path] = path.stat().st_mtime_ns
        except FileNotFoundError:  # A parallel launch cleared its own capture.
            continue
    # A launch named a-b owns both a-b.png and a-b-*.png. Its log is opened before
    # it can write any capture. Check after collecting stamps so even a concurrent
    # sibling's picture is neither deleted as stale nor accepted as a shot of a.
    siblings = [p.name.removesuffix(".game.log") for p in OUT.glob(f"{name}-*.game.log")]
    return {p: stamp for p, stamp in pictures.items()
            if not any(p.stem == other or p.stem.startswith(other + "-") for other in siblings)}


def leftover_pictures(name: str, stamps: Optional[dict[Path, int]] = None) -> list[Path]:
    """The pictures an earlier run's launch of this name took on the way. Pictures of this run stay:
    `a-*.png` also matches the capture of a launch `a-b` that plays beside `a`."""
    pictures = picture_stamps(name) if stamps is None else stamps
    return [path for path, stamp in pictures.items() if stamp < STARTED * 1_000_000_000]


def game(name: str, *args: str, timeout: int = 240, background: bool = True, capture: bool = True) -> Run:
    """One bounded launch; the report and capture are written to artifacts/replays/<name>.*"""
    report = OUT / f"{name}.json"
    png = OUT / f"{name}.png" if capture else None
    before = picture_stamps(name) if png else {}
    for stale in (report, *([png, *leftover_pictures(name, before)] if png else [])):
        stale.unlink(missing_ok=True)
    # --mute silences the run without touching the saved Audio settings.
    passes.record_launch(REPO, args)
    command = [str(EXE), "--no-setup", "--mute", *args, "--report", str(report)]
    command.insert(2, "--background" if background else "--no-focus")
    # UI launches run unpaced frames UI_TIMESCALE times faster, each still covering about the game
    # time of a 60 fps frame, so frame-counted launches finish sooner. Real-time checks opt out.
    speed = os.environ.get("UI_TIMESCALE", "4")
    if speed != "1" and "--timescale" not in args and not getattr(SETTINGS, "real_time", False):
        # Capped at 60 fps times the speed-up, so a fast-forwarded game never starves the game
        # running beside it.
        command += ["--uncapped", "--max-fps", str(round(60 * float(speed))), "--timescale", speed]
    if png:
        command += ["--capture", str(png)]
    env = dict(os.environ, RUST_LOG=os.environ.get("RUST_LOG", "info,hl2_bevy=debug"),
               HL2RS_SETTINGS=str(config_file()))
    log_path = OUT / f"{name}.game.log"
    begin = time.time()
    with log_path.open("wb") as log_file:
        try:
            status = subprocess.run(command, cwd=REPO, env=env, stdout=log_file,
                                    stderr=subprocess.STDOUT, timeout=timeout).returncode
            timed_out = ""
        except subprocess.TimeoutExpired:
            status, timed_out = -1, f"timed out after {timeout} s\n"
    LAUNCHES.append({"check": getattr(SETTINGS, "check", name), "name": name,
                     "seconds": round(time.time() - begin, 2)})
    log = timed_out + log_path.read_bytes().decode(errors="replace")
    log = re.sub(r"\x1b\[[0-9;]*m", "", log)
    log_path.write_text(log, encoding="utf-8")
    if status != 0:
        raise Failure(f"{name}: exit {status} (see {name}.game.log)")
    if not report.exists():
        raise Failure(f"{name}: no report")
    # A shader that does not compile draws nothing, which a comparison of pictures could take for
    # the effect it looks for.
    broken = re.search(r".*(failed to process shader|failed to create shader module|Caught rendering error).*", log)
    if broken:
        raise Failure(f"{name}: {broken.group(0).strip()}")
    run = Run(name, status, json.loads(report.read_text(encoding="utf-8")), log, png)
    if passes.USED.about is not None and any("background" not in line for line in
                                             re.findall(r"Loaded (\w+/\w+)", log + report.read_text(encoding="utf-8"))):
        passes.USED.about.add("map")
    if png:
        render = run.report.get("render", {})
        run.pictures = {p: stamp for p, stamp in picture_stamps(name).items() if before.get(p) != stamp}
        size = png_size(png)
        if (not size or size != render.get("capture_size") or render.get("capture_completed") is not True
                or run.report.get("capture_write_error") is not None):
            raise Failure(f"{name}: missing, incomplete or mismatched capture (size {size})")
    if "--movement-script" in args and not run.report["render"]["simulation"].get("script_finished"):
        raise Failure(f"{name}: the replay did not finish")
    # Checks never make a sound: every sink stays at zero volume under --mute.
    audio = run.report.get("render", {}).get("presentation", {}).get("audio")
    if audio is not None and not (audio.get("muted") and audio.get("peak_output") == 0):
        raise Failure(f"{name}: audio was not silent (muted {audio.get('muted')}, "
                      f"peak output {audio.get('peak_output')})")
    first_map = args[args.index("--map") + 1] if "--map" in args else None
    missing = new_gaps("inputs", gaps.asked(log, first_map), jumped="--route" not in args)
    if missing:
        raise Unanswered(run, missing)
    return run


def shader_edit(shader: str, *replace: tuple[str, str]) -> dict:
    """A movement script's edit of a loaded shader; no replacements restore the shipped one."""
    return {"path": f"shaders/{shader}.wesl", "replace": [list(r) for r in replace]}


def fixture(name: str, frames: list[dict]) -> str:
    """A movement script of this run's own, written beside its report."""
    path = OUT / f"{name}.input.json"
    path.write_text(json.dumps(frames), encoding="utf-8")
    return str(path)


def frames_of(name: str) -> list[dict]:
    return json.loads((REPO / f"test-inputs/{name}.json").read_text(encoding="utf-8"))


def command(line: str) -> dict:
    return {"action": "command", "command": line}


def moved(frames: list[dict], by: int) -> list[dict]:
    return [{**frame, "tick": frame["tick"] + by} for frame in frames]


def key(name: str) -> dict:
    return {"action": "input", "input": {"keys": [name]}}


def pointer(x: int, y: int, **buttons: bool) -> dict:
    return {"action": "input", "input": {"pointer": [x, y], **buttons}}


def leave_options(inside: bool = False) -> list[dict]:
    """Closes the dialog inside Options, picks the first tab (Options reopens on the last one) and
    closes Options, where MENU_MAP's window puts it."""
    first_tab = (310, 215)
    return [*[{"action": "escape"}] * inside, pointer(*first_tab, click=True, held=True),
            pointer(*first_tab, released=True), {"action": "escape"}]


@dataclass
class Part:
    """One case of a family of menu checks that share a launch."""
    name: str
    frames: list[dict]
    leave: list[dict]  # what closes everything it opened, one frame each
    look: Callable[[Run, str], None]  # its checks, given its sample labels' prefix


def play_parts(name: str, parts: list[Part], *args: str) -> None:
    """The parts one after another in one launch, each from the main menu with the pointer away.
    `PART=<name>` plays only that one, which must pass too."""
    chosen = [part for part in parts if os.environ.get("PART", part.name) == part.name]
    frames, tick, opened = [], 0, False
    for part in chosen:
        # The menu stays on the item last opened (the console clears that), so a part right after
        # another one in Options opens it again without walking down to it.
        walk = [f for f in part.frames if f["tick"] < 25 and f.get("ui") == [key("down")]]
        if walk and opened:
            part.frames = part.frames[len(walk):]
        opened = bool(walk)
        frames += [{**f, **({"label": f"{part.name}/{f['label']}"} if f.get("label") else {})}
                   for f in moved(part.frames, tick)]
        tick = frames[-1]["tick"] + 2
        for action in part.leave:
            frames.append({"tick": tick, "ui": [action]})
            tick += 2
        frames.append({"tick": tick + 4, "label": f"{part.name}/left",
                       "ui": [pointer(1, 1)]})
        tick += 5
    run = game(name, *args, "--movement-script", fixture(name, frames))
    for part in chosen:
        part.look(run, f"{part.name}/")
        left = run.sample(f"{part.name}/left")["console"]
        expect(f"{part.name}: back at the main menu", (left["mode"], left.get("options")), ("MainMenu", None))


def settings(**sections: dict) -> None:
    """Default settings with the given sections merged in (written before a launch)."""
    current = json.loads(config_file().read_text(encoding="utf-8")) if config_file().exists() else {}
    for key, values in sections.items():
        current.setdefault(key, {}).update(values)
    config_file().write_text(json.dumps(current, indent=2), encoding="utf-8")


def saved() -> dict:
    return json.loads(config_file().read_text(encoding="utf-8")) if config_file().exists() else {}


def expect(what: str, actual, expected) -> None:
    print(f"{what}: {actual!r}")
    if actual != expected:
        raise Failure(f"{what}: expected {expected!r}, got {actual!r}")


def holds(what: str, condition: bool, detail="") -> None:
    print(f"{'ok' if condition else 'FAILED'}: {what}{f' ({detail})' if detail != '' else ''}")
    if not condition:
        raise Failure(what)


MENU_MAP = ("--map", "background01", "--main-menu", "--width", "1024", "--height", "768")
MENU = (*MENU_MAP, "--frames", "400")


# ---- shared checks (background) ------------------------------------------------------------

def check_submenus():
    """Episode One, back, Half-Life 2, back, Extras > Lost Coast: each game's background loads."""
    run = game("submenus", "--map", "background01", "--main-menu", "--frames", "2400",
               "--movement-script", "test-inputs/bevy-menu-submenus.json", capture=False)
    expect("loaded", run.loaded(), ["hl2/background01", "episodic/ep1_background01",
                                    "hl2/background01", "lostcoast/background01"])
    expect("mode", run.console()["mode"], "MainMenu")


def check_return_menu():
    """Episode Two menu, `map d1_trainstation_02`, Return to main menu: back over hl2/background01."""
    run = game("return_menu", "--map", "background01", "--main-menu", "--frames", "3200",
               "--movement-script", "test-inputs/bevy-menu-return.json", capture=False)
    expect("loaded", run.loaded(), ["hl2/background01", "ep2/ep2_background01",
                                    "hl2/d1_trainstation_02", "hl2/background01"])
    expect("mode", run.console()["mode"], "NewGame")
    browser = run.sample("chapters-after-return")["console"]
    expect("chapter game after return", browser["chapters"]["game"], "hl2")
    expect("no stale confirmation", browser["confirm"], None)
    expect("saved menu background", saved()["gameplay"].get("background_map"), "background01")


def check_chapter_menu():
    """Leaving d2_coast_01 shows hl2/background04 (chapter 7), d3_c17_10a hl2/background06."""
    run = game("chapter_menu", "--map", "background01", "--main-menu", "--frames", "4400",
               "--movement-script", "test-inputs/bevy-menu-chapter-return.json", timeout=300,
               capture=False)
    expect("loaded", run.loaded(), ["hl2/background01", "hl2/d2_coast_01", "hl2/background04",
                                    "hl2/d3_c17_10a", "hl2/background06"])


def check_chapter_selection():
    """Installed chapter browser and explicit game/map loading in every expansion."""
    for game_name, count, key, map_name in [
        ("hl2", 15, "2", "d1_trainstation_05"),
        ("episodic", 5, "2", "ep1_citadel_03"),
        ("ep2", 7, "2", "ep2_outland_02"),
        ("lostcoast", 1, "1", "d2_lostcoast"),
    ]:
        # Stitch preview (open -> cancel -> reopen -> browser-settled) with the chapter
        # selection tail of bevy-chapters-<game>.json so each expansion runs in one launch.
        preview_steps = json.loads(
            (REPO / f"test-inputs/bevy-chapters-{game_name}-preview.json").read_text(encoding="utf-8")
        )
        select_steps = json.loads(
            (REPO / f"test-inputs/bevy-chapters-{game_name}.json").read_text(encoding="utf-8")
        )
        settled_idx = next((i for i, s in enumerate(select_steps) if s.get("label") == "browser-settled"), None)
        if settled_idx is not None:
            pivot_tick = select_steps[settled_idx]["tick"]
            tail = select_steps[settled_idx + 1:]
        else:
            sel_idx = next(i for i, s in enumerate(select_steps) if s.get("label") == "selected-chapter")
            pivot_tick = select_steps[sel_idx]["tick"] - 1
            tail = select_steps[sel_idx:]
        base = preview_steps[-1]["tick"]
        combined = list(preview_steps)
        for step in tail:
            copy = dict(step)
            copy["tick"] = base + (step["tick"] - pivot_tick)
            combined.append(copy)
        merged = OUT / f"chapters_{game_name}_merged.json.script"
        merged.write_text(json.dumps(combined), encoding="utf-8")
        run = game(f"chapters_{game_name}", *MENU[:-2], "--frames", "1800",
                   "--movement-script", str(merged), timeout=300, capture=False)
        cancelled = run.sample("cancelled")["console"]
        expect(f"{game_name}: Cancel returns to menu", cancelled["mode"], "MainMenu")
        expect(f"{game_name}: Cancel closes browser", cancelled["chapters"], None)
        holds(f"{game_name}: Cancel retains background", cancelled["background_level"])
        browser = run.sample("browser-settled")["console"]
        expect(f"{game_name}: browser mode", browser["mode"], "NewGame")
        chapters = browser["chapters"]
        expect(f"{game_name}: chapter count", len(chapters["entries"]), count)
        expect(f"{game_name}: thumbnail count", chapters["thumbnails"], count)
        expect(f"{game_name}: chapter game", chapters["game"], game_name)
        holds(f"{game_name}: localized names", all("_chapter" not in e["title"].lower()
              for e in chapters["entries"]), chapters["entries"])
        holds(f"{game_name}: opening does not load gameplay", browser["background_level"])
        selected = run.sample("selected-chapter")["console"]["chapters"]
        expect(f"{game_name}: selected key", selected["entries"][selected["selected"]]["key"], key)
        pointer = run.sample("pointer-selected")["console"]["chapters"]
        expect(f"{game_name}: pointer-selected key", pointer["entries"][pointer["selected"]]["key"], key)
        if game_name == "hl2":
            fractional = run.sample("chapter9a")["console"]["chapters"]
            expect("HL2 fractional chapter", fractional["entries"][fractional["selected"]]["key"], "9a")
        expect(f"{game_name}: completed chapter load", run.campaign()["loaded_map"], map_name)
        expect(f"{game_name}: game identity", run.campaign()["loaded_game"], game_name)
        expect(f"{game_name}: gameplay", run.console()["mode"], "Gameplay")
        holds(f"{game_name}: not a background", not run.console()["background_level"])
        expect(f"{game_name}: no loader failures", run.campaign()["failures"], [])


def check_menu_options():
    """Options is not modal: the menu beside it works, the menu under it gets nothing."""
    run = game("menu_options", *MENU[:-2], "--frames", "800",
               "--movement-script", "test-inputs/bevy-menu-options-nonmodal.json", capture=False)
    beside = run.sample("menu-beside-clicked")["console"]
    expect("a click beside Options focuses the menu", beside["mode"], "MainMenu")
    expect("Options stays open", beside.get("windows"), ["Options"])
    expect("the Episode One row ran", beside.get("pending_map"), "ep1_background01")
    expect("dragging the caption focuses Options", run.sample("options-dragged")["console"]["mode"], "Options")
    under = run.sample("menu-under-clicked")["console"]
    expect("NEW GAME under the dialog does not start a game", under.get("pending_map"), None)
    expect("Options still open and focused", (under["mode"], under.get("windows")), ("Options", ["Options"]))
    expect("loaded", run.loaded(), ["hl2/background01", "episodic/ep1_background01"])
    # An open drop-down list takes every click: one on the menu only closes it. (Default
    # settings again: the drag above saved the dialog's new place.)
    reset_settings()
    run = game("menu_options-list", *MENU[:-2], "--frames", "400",
               "--movement-script", "test-inputs/bevy-menu-options-list.json", capture=False)
    expect("the Resolution list opened",
           (run.sample("list-opened")["console"].get("options") or {}).get("list_open"), True)
    after = run.sample("menu-clicked-with-list")["console"]
    expect("a click on the menu closed the list",
           (after.get("options") or {}).get("list_open"), False)
    expect("and ran nothing", after.get("pending_map"), None)
    expect("Options kept the focus", (after["mode"], after.get("windows")), ("Options", ["Options"]))


EIGHT_K = "7680x4320,3840x2160,2560x1440,1920x1080,1280x720"


def check_video_8k():
    """Options > Video on a faked 8K monitor (--fake-monitor): the Resolution list (16:9 by
    default) starts at the panel's 7680 x 4320 and is shown open in the capture."""
    reset_settings()
    run = game("video_8k", *MENU, "--fake-monitor", EIGHT_K,
               "--movement-script", "test-inputs/bevy-menu-video-8k.json")
    options = run.sample("resolution-open")["console"].get("options") or {}
    expect("Video tab", options.get("tab"), "Video")
    holds("the Resolution list is open", options.get("list_open") is True)
    expect("16:9 choices of an 8K panel", options.get("resolutions"),
           ["7680 x 4320", "5120 x 2880", "3840 x 2160", "3200 x 1800", "2560 x 1440",
            "1920 x 1080", "1600 x 900", "1366 x 768", "1280 x 720"])


def check_video_portrait():
    """A rotated 1080 x 1920 monitor (--fake-monitor) running at 1080 x 1920: the menu and
    Options work on a portrait frame; by keyboard, Video > Aspect Ratio opens with Portrait 9:16
    selected and the Resolution choices are the 9:16 modes up to the panel."""
    reset_settings()
    settings(video={"display_mode": "windowed", "width": 1080, "height": 1920})
    run = game("video_portrait", "--map", "background01", "--main-menu", "--width", "1080",
               "--height", "1920", "--frames", "400", "--fake-monitor", "1080x1920",
               "--movement-script", "test-inputs/bevy-menu-video-portrait.json")
    options = run.sample("aspect-open")["console"].get("options") or {}
    expect("Video tab", options.get("tab"), "Video")
    expect("Aspect Ratio focused", options.get("focus"), "AspectRatio")
    holds("its list is open", options.get("list_open") is True)
    expect("9:16 choices of the panel", options.get("resolutions"),
           ["1080 x 1920", "900 x 1600", "768 x 1366", "720 x 1280"])
    expect("rendered in portrait", run.sample("settle").get("frame"), [1080, 1920])
    x, y, w, h = options.get("frame") or [0, 0, 1e9, 1e9]
    holds("the Options dialog fits the portrait screen", x >= 0 and y >= 0 and x + w <= 1080 and y + h <= 1920,
          options.get("frame"))
    expect("the capture follows", run.report["render"]["capture_size"], [1080, 1920])


def check_video_keep():
    """Options > Video: a new aspect ratio (Normal 4:3 by keyboard on a faked 1920 x 1080
    monitor, so 1440 x 1080) applies at once and asks to keep it. The timeout and Escape put
    back 1280 x 720; OK keeps the change past the timeout. The box counts 15 seconds of the script's
    own clock (1,000 ticks)."""
    def run(name):
        reset_settings()
        result = game(f"video_keep_{name}", *MENU_MAP, "--fake-monitor", "1920x1080",
                      "--movement-script", f"test-inputs/bevy-menu-video-keep-{name}.json", capture=False)
        asked = result.sample("asked")
        expect(f"{name}: Normal picked", (result.sample("picked-normal")["console"].get("options") or {}).get("changed"), True)
        expect(f"{name}: the keep box asks", (asked["console"].get("confirm") or {}).get("kind"), "keep_video")
        expect(f"{name}: the change is shown at once", asked.get("frame"), [1440, 1080])
        return result
    def saved_size():
        video = saved().get("video", {})
        return [video.get("width"), video.get("height")]
    timeout = run("timeout")
    still = timeout.sample("still-asking")
    expect("timeout: still asks after 14.7 s", (still["console"].get("confirm") or {}).get("kind"), "keep_video")
    expect("timeout: the box closed", timeout.sample("reverted")["console"].get("confirm"), None)
    expect("timeout: reverted", timeout.sample("reverted").get("frame"), [1280, 720])
    expect("timeout: saved reverted", saved_size(), [1280, 720])
    ok = run("ok")
    expect("ok: the box closed", ok.sample("kept")["console"].get("confirm"), None)
    expect("ok: kept past the timeout", ok.sample("still-kept").get("frame"), [1440, 1080])
    expect("ok: saved", saved_size(), [1440, 1080])
    escape = run("escape")
    expect("escape: the box closed", escape.sample("escaped")["console"].get("confirm"), None)
    expect("escape: reverted", escape.sample("reverted").get("frame"), [1280, 720])
    expect("escape: saved reverted", saved_size(), [1280, 720])


def check_narrow_layout():
    """Menu rows and the developer console on screens narrower than the UI design, and on
    landscape as the reference: rows keep a readable size and fit the width, the console is
    bounded to the design area and stays unchanged on landscape (report `console.menu`,
    `console.console_frame`)."""
    sizes = [("portrait", (1080, 1920)), ("square", (1080, 1080)), ("landscape", (1920, 1080)),
             ("ultrawide", (3440, 1440)), ("super_ultrawide", (5120, 1440))]
    # Cycle all five sizes in one launch via mat_setvideomode, starting from bevy-console-open.
    base_steps = json.loads((REPO / "test-inputs/bevy-console-open.json").read_text(encoding="utf-8"))
    steps = [dict(s, label="portrait" if s.get("label") == "console" else s.get("label"))
             for s in base_steps if s.get("label") != "settle"]
    tick = steps[-1]["tick"]
    for name, (w, h) in sizes[1:]:
        tick += 20
        steps.append({"tick": tick, "ui": [{"action": "command", "command": f"mat_setvideomode {w} {h} 1"}]})
        tick += 20
        steps.append({"tick": tick, "ui": [{"action": "command", "command": f"echo {name}"}], "label": name})
    tick += 20
    steps.append({"tick": tick, "ui": [{"action": "command", "command": "echo settled"}], "label": "settle"})
    script = OUT / "narrow_layout.json.script"
    script.write_text(json.dumps(steps), encoding="utf-8")
    reset_settings()
    run = game("narrow_layout", "--map", "background01", "--main-menu", "--width", "1080",
               "--height", "1920", "--frames", "400", "--movement-script", str(script), capture=False)
    menus = {}
    for name, (w, h) in sizes:
        sample = run.sample(name)
        console = sample["console"]
        menu, frame = console["menu"], console["console_frame"]
        menus[name] = menu
        design = min(h, w / 1.25)
        holds(f"{name}: menu rows fit the width", menu["x"] + menu["row_wide"] <= w, menu)
        # A menu background keeps the vertical view of 4:3 up to 16:9 (cropping the sides below
        # 4:3), and cuts the top and bottom of the 16:9 frame on ultrawide screens.
        expected_bg_fov = {"ultrawide": 46.37, "super_ultrawide": 32.11}.get(name, 59.84)
        holds(f"{name}: menu background vertical FOV is {expected_bg_fov} degrees",
              abs(sample["camera"][0] - expected_bg_fov) < 0.05, sample["camera"])
        if name in ("landscape", "ultrawide", "super_ultrawide"):
            p = lambda units: units * h // 480
            holds(f"{name}: retail console origin", (round(frame[0]), round(frame[1])) == (w // 2 - p(16), p(64)), frame)
            holds(f"{name}: half the screen wide", abs(frame[2] - w // 2) <= 3, frame)
            holds(f"{name}: down to 64 units above the bottom", abs(frame[1] + frame[3] - (h - p(64))) <= 3, frame)
        else:
            holds(f"{name}: menu text is not shrunk with the width", menu["font_tall"] >= 16, menu)
            holds(f"{name}: the console spans the width", frame[0] > 0 and frame[0] + frame[2] > w * 0.9
                  and frame[0] + frame[2] < w, frame)
            holds(f"{name}: the console stays in the design area", frame[1] + frame[3] <= design, frame)
    portrait_menu = menus["portrait"]
    holds("portrait: rows are larger than at the design height", portrait_menu["item_tall"] > 38, portrait_menu)
    # Wide screens: the menu grows (relative to the height) and stays inside the screen.
    retail = menus["landscape"]
    for name, (_, h) in (("ultrawide", (3440, 1440)), ("super_ultrawide", (5120, 1440))):
        menu = menus[name]
        holds(f"{name}: rows are larger relative to the height than on 16:9",
              menu["item_tall"] / h > 1.15 * retail["item_tall"] / 1080, (menu, retail))
        holds(f"{name}: the stack stays inside the screen", 0 < menu["y"] and menu["y"] + 7 * menu["item_tall"] <= h, menu)


def game_report(name: str) -> dict:
    """The console state of the last sample of a finished run `name`."""
    report = json.loads((OUT / f"{name}.json").read_text(encoding="utf-8"))
    return [s for s in report["render"]["simulation"]["samples"] if s.get("label")][-1]["console"]


def check_fov_settings():
    """The Video > Advanced vertical and viewmodel field of view settings reach the cameras
    (report sample `camera`: vertical degrees of the world and viewmodel cameras): automatic by
    default (59.84 degrees on 5:4..=16:9 frames, aspect-tuned outside that range to avoid
    vertical fish-eye on portrait and peripheral stretching on ultrawide), an explicit vertical
    value replaces it, the viewmodel value moves the viewmodel camera, and aspect-adaptive
    framing in `tuning.json` adjusts the viewmodel outside 5:4..=16:9."""
    near = lambda got, want: all(abs(a - b) < 0.05 for a, b in zip(got, want))
    # Automatic aspects (landscape, portrait, super-ultrawide) share one launch via mat_setvideomode.
    auto_steps = [
        {"tick": 1, "fly": True},
        {"tick": 20, "label": "default"},
        {"tick": 25, "ui": [{"action": "command", "command": "mat_setvideomode 1080 1920 1"}]},
        {"tick": 75, "label": "portrait"},
        {"tick": 80, "ui": [{"action": "command", "command": "mat_setvideomode 5120 1440 1"}]},
        {"tick": 130, "label": "ultrawide"},
    ]
    auto_script = OUT / "fov_auto.json.script"
    auto_script.write_text(json.dumps(auto_steps), encoding="utf-8")
    reset_settings()
    auto = game("fov_auto", "--map", "d1_trainstation_02", "--width", "1920", "--height", "1080",
                "--movement-script", str(auto_script), capture=False)
    default = auto.sample("default")["camera"]
    holds("default: 59.84 degrees vertical, 41.83 for the viewmodel", near(default, [59.84, 41.83]), default)
    custom_steps = [{"tick": 1, "fly": True}, {"tick": 20, "label": "custom"}]
    custom_script = OUT / "fov_custom.json.script"
    custom_script.write_text(json.dumps(custom_steps), encoding="utf-8")
    reset_settings()
    settings(video={"vertical_fov": 90.0, "viewmodel_fov": 70.0})
    custom = game("fov_custom", "--map", "d1_trainstation_02", "--width", "1920", "--height", "1080",
                  "--movement-script", str(custom_script), capture=False).sample("custom")["camera"]
    holds("custom: 90 degrees vertical, 55.41 for the viewmodel", near(custom, [90.0, 55.41]), custom)
    portrait = auto.sample("portrait")["camera"]
    # The portrait profiles change only the viewmodel offset (fov_offset 0), so the viewmodel
    # keeps its 54 degree 4:3 horizontal view: 84.34 degrees vertical at 9:16.
    holds("portrait: taller vertical view without extreme fish-eye (89.16), viewmodel keeps its 4:3 width (84.34)",
          near(portrait, [89.16, 84.34]), portrait)
    ultrawide = auto.sample("ultrawide")["camera"]
    # Likewise ultrawide (fov_offset 0): wider than 4:3 the viewmodel keeps its 41.83 vertical view.
    holds("super-ultrawide: world trims to 50.22 vertical (116.19 horizontal), viewmodel keeps its 41.83 vertical view",
          near(ultrawide, [50.22, 41.83]), ultrawide)


def check_resolution_stress():
    """Resolution changes never stall or crash (background, faked 8K monitor): Options Apply of
    7680 x 4320, the smallest and largest sizes the console accepts, and four changes on
    consecutive ticks (full screen and windowed mixed), where the last one wins. Each labelled
    sample reports the size of the frame image being rendered."""
    reset_settings()
    run = game("resolution_stress", *MENU[:-2], "--frames", "1200", "--fake-monitor", EIGHT_K,
               "--movement-script", "test-inputs/bevy-menu-resolution-stress.json")
    frame = lambda label: run.sample(label).get("frame")
    expect("the 8K row was picked from the list",
           (run.sample("picked-8k")["console"].get("options") or {}).get("changed"), True)
    expect("Options Apply rendered 7680 x 4320", frame("after-options-apply"), [7680, 4320])
    expect("OK closed Options", run.sample("options-closed")["console"]["mode"], "MainMenu")
    expect("the smallest console size", frame("smallest"), [320, 240])
    expect("consecutive changes: the last one wins", frame("rapid"), [1280, 720])
    expect("the largest console size", frame("largest"), [8192, 8192])
    expect("back to 1024 x 768", frame("final"), [1024, 768])
    expect("the capture follows", run.report["render"]["capture_size"], [1024, 768])
    video = saved()["video"]
    expect("saved", (video["width"], video["height"], video["display_mode"]), (1024, 768, "windowed"))
    ticks = [run.sample(l)["host_tick"] for l in ("smallest", "rapid", "largest", "final", "settle")]
    holds("the game kept running", ticks == sorted(ticks) and len(set(ticks)) == len(ticks), ticks)


def check_chapter_quit():
    """Loading a gameplay map saves its chapter's background, so a mid-game quit relaunches over it."""
    settings(gameplay={"background_game": "hl2", "background_map": "background01"})
    game("chapter_quit", "--map", "d2_coast_01", "--ticks", "300", timeout=180, capture=False)
    gameplay = saved()["gameplay"]
    expect("saved menu background", f"{gameplay.get('background_game')}/{gameplay.get('background_map')}",
           "hl2/background04")


KEYBOARD_FOCUS = {
    # replay suffix: (label, Options tab, focused control)
    "keyboard-check": ("focus-reverse-mouse", "Mouse", "ReverseMouse"),
    "keyboard-slider": ("focus-sensitivity-slider", "Mouse", "Slider"),
    "keyboard-entry": ("focus-sensitivity-entry", "Mouse", "SensitivityLabel"),
    "keyboard-radio": ("focus-skill-radio", "Gameplay", "Skill2Radio"),
    "keyboard-combo": ("focus-resolution", "Video", "Resolution"),
    "keyboard-button": ("focus-advanced", "Video", "AdvancedButton"),
    "keyboard-fov": ("focus-fov", "Video", "FovSlider"),  # in Video > Advanced: 11 Tab from the start (above platform-only rows)
}
OPTIONS_STATES = {
    # replay suffix: (label, what the report must show there)
    "": ("keyboard-advanced", {"mode": "Options", "sub": "KeyboardAdvanced"}),
    "video-advanced": ("video-advanced", {"mode": "Options", "sub": "VideoAdvanced"}),
    "drag": ("options-dragged", {"mode": "Options", "sub": None}),
    "console": ("type-map", {"mode": "Console"}),
    "console-resize": ("console-moved", {"mode": "Console"}),
    "console-wrap": ("long-word", {"mode": "Console"}),
}


def check_options():
    """Every Options capture replay: the labelled state (dialog, sub-dialog, keyboard focus)."""
    def look(suffix: str) -> Callable[[Run, str], None]:
        def focus(run: Run, prefix: str) -> None:
            label, tab, focus = KEYBOARD_FOCUS[suffix]
            options = run.sample(prefix + label)["console"].get("options") or {}
            expect(f"{suffix} tab", options.get("tab"), tab)
            expect(f"{suffix} focus", options.get("focus"), focus)
            holds(f"{suffix} focus drawn", options.get("focus_visible") is True)
            if suffix == "keyboard-entry":
                holds("the focused entry edits", options.get("editing") is True)

        def state(run: Run, prefix: str) -> None:
            label, wanted = OPTIONS_STATES[suffix]
            console, name = run.sample(prefix + label)["console"], suffix or "keyboard-advanced"
            expect(f"{name} mode", console["mode"], wanted["mode"])
            if "sub" in wanted:
                expect(f"{name} sub-dialog", (console.get("options") or {}).get("sub"), wanted["sub"])

        if suffix == "keyboard-credits":
            return check_credits_keys
        return focus if suffix in KEYBOARD_FOCUS else state

    parts = []
    for script in sorted((REPO / "test-inputs").glob("bevy-options-capture*.json")):
        suffix = script.stem[len("bevy-options-capture"):].lstrip("-")
        if suffix not in KEYBOARD_FOCUS and suffix not in OPTIONS_STATES and suffix != "keyboard-credits":
            raise Failure(f"{script.name}: no expectation in replays.py")
        # The last step only waits for a capture.
        frames = frames_of(script.stem)[:-1]
        inside = suffix == "keyboard-fov" or OPTIONS_STATES.get(suffix, ("", {}))[1].get("sub")
        leave = ([{"action": "toggle_console"}] if suffix.startswith("console") else
                 [{"action": "escape"}] if suffix == "drag" else leave_options(bool(inside)))
        frames.append({"tick": frames[-1]["tick"] + 10, "label": "end"})
        parts.append(Part(suffix or "keyboard-advanced", frames, leave, look(suffix)))
    # A dragged dialog reopens where it was left, so it comes after every other pointer script.
    parts.sort(key=lambda part: part.name == "drag")
    play_parts("options", parts, *MENU_MAP)


def check_credits_keys(run: Run, prefix: str) -> None:
    """Audio > 3rd party credits by keyboard: Close holds the focus, Enter closes on release."""
    options = lambda label: run.sample(prefix + label)["console"].get("options") or {}
    expect("credits opened by Space", options("credits-open").get("sub"), "AudioCredits")
    expect("Close focused", options("focus-close").get("focus"), "cancel")
    holds("and drawn after Tab", options("focus-close").get("focus_visible") is True)
    expect("Enter down keeps the credits open", options("enter-down").get("sub"), "AudioCredits")
    expect("held too", options("enter-held").get("sub"), "AudioCredits")
    expect("its release closes them", options("enter-released").get("sub"), None)
    expect("focus back on the credits button", options("enter-released").get("focus"), "ThirdPartySoundCredits")
    expect("Options stays open", run.sample(prefix + "end")["console"]["mode"], "Options")


def check_placement():
    """A dragged Options dialog is saved, and reopens there in a second launch."""
    game("placement-drag", *MENU, "--movement-script", "test-inputs/bevy-options-capture-drag.json")
    dialogs = saved().get("dialogs", {})
    holds("the Options placement is saved", bool(dialogs.get("options")), dialogs)
    steps = json.loads((REPO / "test-inputs/bevy-options-capture.json").read_text(encoding="utf-8"))
    reopen = OUT / "placement-reopen-input.json"
    reopen.write_text(json.dumps([s for s in steps if s["tick"] <= 25] + [steps[-1]]), encoding="utf-8")
    run = game("placement-reopen", *MENU, "--movement-script", str(reopen))
    expect("reopened", run.console()["mode"], "Options")
    expect("placement kept", saved().get("dialogs", {}).get("options"), dialogs.get("options"))


def check_captions():
    """ep1_background02 (Kleiner's broadcast): captions shown when on, none when off."""
    counts = {}
    # The broadcast speaks from the first second. Both runs last as many ticks, so "none" had the
    # same time to show one.
    for mode in ("closed_captions", "none"):
        reset_settings()
        settings(gameplay={"background_game": "episodic", "background_map": "ep1_background02"},
                 audio={"captions": mode})
        run = game(f"captions-{mode}", "--ticks", "150", "--width", "1024", "--height", "768", timeout=180)
        captions = run.report["render"]["presentation"]["hud"]["captions"]
        counts[mode] = captions.get("processed", 0)
        print(f"captions {mode}: processed {counts[mode]}, dictionaries {captions.get('dictionaries')}")
    holds("captions on processes speech", counts["closed_captions"] > 0, counts)
    holds("captions off processes none", counts["none"] == 0, counts)


def check_commentary():
    """Developer commentary: balloon nodes, skin switching, and teleportation via secondary attack."""
    reset_settings()
    settings(gameplay={"commentary": True}, audio={"captions": "subtitles"})
    run = game("commentary", "--map", "d2_lostcoast", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-lostcoast-commentary.json", timeout=240)
    s = run.samples()
    c1 = s["hovered-node-1"]["gameplay"]["commentary"]
    holds("hovered node 0", c1["hovered"] == 0, c1["hovered"])
    holds("node 0 inactive", c1["active"] is None, c1["active"])
    holds("node 0 not yet listened", not c1["nodes"][0]["listened"], c1["nodes"][0]["listened"])

    c2 = s["started-node-1"]["gameplay"]["commentary"]
    holds("active node 0", c2["active"] == 0, c2["active"])
    holds("node 0 active flag", c2["nodes"][0]["active"], c2["nodes"][0]["active"])
    holds("node 0 listened flag", c2["nodes"][0]["listened"], c2["nodes"][0]["listened"])

    c3 = s["stopped-node-1"]["gameplay"]["commentary"]
    holds("stopped active none", c3["active"] is None, c3["active"])
    holds("node 0 inactive", not c3["nodes"][0]["active"], c3["nodes"][0]["active"])
    holds("node 0 marked listened", c3["nodes"][0]["listened"], c3["nodes"][0]["listened"])

    c4 = s["teleported-node-1"]["gameplay"]["commentary"]
    feet1 = s["teleported-node-1"]["player"]["feet"]
    node0_origin = c4["nodes"][0]["origin"]
    holds("teleported to node 0", abs(feet1[0] - node0_origin[0]) < 100.0 and abs(feet1[1] - node0_origin[1]) < 100.0,
          (feet1, node0_origin))

    c5 = s["teleported-node-2"]["gameplay"]["commentary"]
    feet2 = s["teleported-node-2"]["player"]["feet"]
    node1_origin = c5["nodes"][1]["origin"]
    holds("teleported to node 1", abs(feet2[0] - node1_origin[0]) < 100.0 and abs(feet2[1] - node1_origin[1]) < 100.0,
          (feet2, node1_origin))
    holds("node 1 hovered", c5["hovered"] == 1, c5["hovered"])


def check_video():
    """Modal full-screen video playback, skip handling, and fallback execution on missing video."""
    reset_settings()
    run = game("video", "--map", "background01", "--main-menu", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-video.json", timeout=120)
    s = run.samples()
    v1 = s["video-active"]["console"].get("video")
    holds("video active during playback", v1 and v1.get("active") is True, v1)
    holds("video filename is valve", v1 and "valve" in v1.get("filename", ""), v1)
    holds("video duration > 0", v1 and v1.get("duration", 0) > 0, v1)
    holds("video exit command recorded", v1 and v1.get("exit_command") == "echo test_exit_command_fired", v1)

    v2 = s["video-skipped"]["console"].get("video")
    holds("video inactive after space skip", not v2 or not v2.get("active"), v2)
    out2 = s["video-skipped"]["console"]["output"]
    holds("exit command executed after skip", any("test_exit_command_fired" in line for line in out2), out2)

    v3 = s["video-fallback"]["console"].get("video")
    holds("video inactive after fallback", not v3 or not v3.get("active"), v3)
    out3 = s["video-fallback"]["console"]["output"]
    holds("fallback warning logged", any("Unable to play video: missing_test_vid" in line for line in out3), out3)
    holds("fallback exit command executed", any("test_missing_exit_fired" in line for line in out3), out3)


def check_background_frames(first: Path, settled: Path) -> None:
    """Reject missing scenery even if both captures have the same blank areas."""
    for path in (first, settled):
        width, height, rgb = png_rgb(path)
        expect(f"{path.name} size", (width, height), (1024, 768))
        # Either band can appear before the other. On this daylight view under 3% of
        # each is near black once drawn. Leave room for differences in shadows.
        dark = pixel_mask(rgb, range(16), range(16), range(16))
        for label, band in (("skyline", dark[:640 * width]), ("street", dark[640 * width:])):
            blank = band.count(1) / len(band)
            holds(f"{path.name} shows the {label}", blank < 0.10, f"{blank:.1%} near black")
    # Compare only the street below the menu. Glare and the screen above can animate,
    # but a camera jump changes the paving and posts too. Count black pixels as well.
    changes = pixel_changes(first, settled, threshold=35, region=(0, 640, 1024, 768))
    holds("no spawn-view flash before the menu camera", changes["changed"] < 1024 * 128 * 0.05, changes)


def check_background_reveal():
    """The install frame already uses the loading cover. Check the first exposed menu view."""
    reset_settings()
    settings(video={"fov": 90.0, "hdr": "none", "hdr_migrated": True,
                    "advanced": {"motion_blur": False, "antialiasing": "x4"}})
    # The capture monitor skips loading frames. Its zero-second interval starts on
    # the first revealed frame, even when the map's clock is waiting for audio.
    run = game("background_reveal", *MENU_MAP, "--capture-every", "60", "--frames", "30")
    campaign = run.campaign()
    holds("menu background loaded", _ready_on(campaign, "background01"), campaign.get("loaded_map"))
    expect("background load failures", campaign["failures"], [])
    run.shot("installed")
    check_background_frames(run.shot("00000s"), run.capture)


def check_background_fov_independence():
    """Background projection ignores saved gameplay FOV and vertical-FOV overrides."""
    sizes = ((1024, 768), (1280, 720))
    frames = [{"tick": 30, "shot": {"name": "1024"}},
              {"tick": 31, "ui": [command("mat_setvideomode 1280 720 1")]},
              {"tick": 40, "shot": {"name": "1280"}}]
    runs = []
    for fov, vertical in [(75.0, 0.0), (110.0, 90.0)]:
        reset_settings()
        settings(video={"fov": fov, "vertical_fov": vertical, "hdr": "none",
                        "hdr_migrated": True, "advanced": {"motion_blur": False}})
        name = f"background_fov_{int(fov)}"
        runs.append(game(name, *MENU_MAP, "--movement-script", fixture(name, frames)))
    for width, height in sizes:
        shots = [run.shot(str(width)) for run in runs]
        expect("picture size", [png_size(shot) for shot in shots], [[width, height]] * 2)
        changes = pixel_changes(*shots, threshold=35)
        holds("gameplay settings do not reframe the background",
              changes["changed"] < width * height * 0.02, changes)


def check_bg_compare():
    """Each game's chapter 1 background at 1024x768, FOV 75 (compare with the retail images)."""
    for game_, map_ in (("hl2", "background01"), ("episodic", "ep1_background01"),
                        ("ep2", "ep2_background01"), ("lostcoast", "background01")):
        reset_settings()
        settings(gameplay={"background_game": game_, "background_map": map_}, video={"fov": 75.0})
        run = game(f"bg_compare-{game_}", "--ticks", "30", "--width", "1024", "--height", "768", timeout=180)
        campaign = run.campaign()
        expect(game_, f"{campaign['loaded_game']}/{campaign['loaded_map']}", f"{game_}/{map_}")


def check_save_config():
    """Console variables persist: volume, sensitivity, fov, mat_hdr_level."""
    game("save_config", "--map", "d1_trainstation_02", "--frames", "120",
         "--movement-script", "test-inputs/bevy-save-config.json", capture=False)
    config = saved()
    expect("volume", config["audio"]["volume"], 0.55)
    expect("sensitivity", config["mouse"]["sensitivity"], 4.2)
    expect("fov", config["video"]["fov"], 95.0)
    expect("hdr", config["video"]["hdr"], "full")


def check_console():
    """Console: cheats, setpos/ent_fire while paused, Unicode editing, weapon selection vs Escape,
    the pause menu and the console over it (test-inputs/bevy-console.json)."""
    run = game("console", "--map", "d1_trainstation_02", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-console.json", capture=False)
    s = run.samples()
    out = lambda label: s[label]["console"]["output"]
    mode = lambda label: s[label]["console"]["mode"]
    g = lambda label: s[label]["gameplay"]
    holds("impulse 101 refused without sv_cheats",
          not g("cheat-denied")["inventory"]["suit"]
          and any("Can't use impulse" in x for x in out("cheat-denied")))
    holds("sv_cheats 1 then impulse 101 grants the suit and weapons",
          g("cheat-granted")["inventory"]["suit"] and len(g("cheat-granted")["inventory"]["owned"]) >= 6)
    holds("a quoted semicolon stays in the argument", "value;kept" in out("cheat-granted"))
    # A map loaded under the console runs only its 0.2 s spawn hold (to its first logic_auto
    # think, 0.21 s in 15 ms ticks), so its first frame shows behind the console; then it stops.
    holds("the console freezes the scene after the spawn hold",
          g("cheat-denied")["time"] == 0 and g("setpos-paused")["time"] <= 0.21 + 1e-6,
          (g("cheat-denied")["time"], g("setpos-paused")["time"]))
    expect("setpos moves the feet", s["setpos-paused"]["player"]["feet"], [-3260, -2024, 64])
    # CBaseEntity::FireInput queues quietly: the console only reports a bad ent_fire.
    holds("ent_fire is accepted quietly while paused",
          not any(x.startswith("ent_fire") for x in out("setpos-paused")))
    expect("Unicode input", s["unicode-input"]["console"]["input"], "é\U0001f980")
    expect("Unicode editing keeps whole characters", s["unicode-edit"]["console"]["input"], "é")
    holds("tilde closes the console and resumes the game",
          mode("resume-transition") == "Gameplay" and not s["resume-transition"]["paused"]
          and g("after-tilde")["time"] > g("setpos-paused")["time"])
    holds("the weapon selection opens without switching",
          g("selection-open")["pending"] == "weapon_smg1"
          and g("selection-open")["inventory"]["active"] == "weapon_pistol")
    holds("Escape cancels the selection before pausing",
          g("selection-canceled")["pending"] is None and mode("selection-canceled") == "Gameplay")
    holds("Escape opens the pause menu", mode("pause-open") == "Pause" and s["pause-open"]["paused"])
    holds("a click outside the menu stays paused",
          mode("outside-click") == "Pause" and g("outside-click")["time"] == g("pause-open")["time"])
    holds("the console opens over the pause menu",
          mode("console-from-pause") == "Console"
          and g("console-paused")["time"] == g("pause-open")["time"])
    holds("Escape hides the pause menu and console and resumes the scene",
          mode("menu-hidden") == mode("after-escape") == "Gameplay"
          and not s["menu-hidden"]["paused"]
          and g("after-escape")["time"] > g("console-paused")["time"])
    holds("reopening the pause menu restores the console",
          mode("console-restored") == "Console" and s["console-restored"]["paused"])
    expect("tilde closes the retained console", mode("console-close"), "Gameplay")
    holds("unknown commands are rejected",
          "Unknown or unimplemented command: unsupported_command" in out("console-paused"))
    audio = run.report["render"]["presentation"]["audio"]
    # Each shortcut unpauses the running scene and its sounds.
    holds("sounds play", audio["started_sinks"] > 0 and audio["failed_requests"] == 0,
          (audio["started_sinks"], audio["failed_requests"]))
    holds("playing sounds pause with the UI and resume after it",
          audio["pause_changes"] >= 2 and audio["resume_changes"] >= 2,
          (audio["pause_changes"], audio["resume_changes"]))
    expect("viewport", run.report["render"]["presentation"]["hud"]["viewport"], [1280, 720])
    large = game("console-1080p", "--map", "d1_trainstation_02", "--width", "1920", "--height", "1080",
                 "--movement-script", "test-inputs/bevy-console.json")
    expect("1080p viewport", large.report["render"]["presentation"]["hud"]["viewport"], [1920, 1080])
    expect("1080p capture", png_size(large.capture), [1920, 1080])
    expect("1080p console ends the same", large.console()["mode"], run.console()["mode"])


def _mapping(value) -> dict:
    return value if isinstance(value, dict) else {}


def _sample(samples: dict, label: str) -> dict:
    """Missing or malformed snapshots cannot provide positive evidence (O52)."""
    return _mapping(_mapping(samples).get(label))


def _gameplay(samples: dict, label: str) -> dict:
    return _mapping(_sample(samples, label).get("gameplay"))


def _console(samples: dict, label: str) -> dict:
    return _mapping(_sample(samples, label).get("console"))


def _inventory(samples: dict, label: str) -> dict:
    return _mapping(_gameplay(samples, label).get("inventory"))


def _has_loadout(inventory: dict) -> bool:
    pistol = _mapping(inventory.get("owned")).get("weapon_pistol")
    return inventory.get("suit") is True and type(pistol) is int


def _lines(snapshot: dict) -> list:
    value = snapshot.get("output")
    return value if isinstance(value, list) else []


def _vec3(value) -> bool:
    return (isinstance(value, (list, tuple)) and len(value) == 3
            and all(type(v) in (int, float) and math.isfinite(v) for v in value))


def _ready_on(campaign: dict, name: str) -> bool:
    return (campaign.get("active_map") == name and campaign.get("loaded_map") == name
            and campaign.get("loaded_game") == "hl2"
            and "loading" in campaign and campaign["loading"] is None
            and campaign.get("gameplay_ready") is True)


def _clock(samples: dict, label: str):
    value = _gameplay(samples, label).get("time")
    return value if type(value) in (int, float) and math.isfinite(value) and value >= 0 else None


def console_map_witnesses(samples: dict, campaign: dict, loaded: list) -> list:
    """Positive evidence for the console-map check (O52): two direct loads commit, the
    missing map is one explicit retail error with no loading dialog, the scene and player
    survive it untouched, and console state survives a load. Each witness is
    (what, ok, detail); missing snapshots or fields read as False."""
    campaign = _mapping(campaign)
    failures = campaign.get("failures") or []
    loaded = loaded if isinstance(loaded, list) else []
    recovered = _console(samples, "missing-map-recovered")

    def kept(label: str) -> dict:
        # The scene is kept, not reset: its time never goes back (it may still be in the
        # spawn hold of the map loaded just before, which runs under the console with the
        # player frozen; a frozen player still counts its ticks).
        player = _mapping(_sample(samples, label).get("player"))
        if not _vec3(player.get("feet")):
            return {}
        return {k: v for k, v in player.items() if k != "ticks"}

    requested_time = _clock(samples, "missing-map-request")
    recovered_time = _clock(samples, "missing-map-recovered")
    player = kept("missing-map-request")
    initial = _inventory(samples, "initial-inventory")
    direct = _inventory(samples, "direct-map-arrival")
    error = "CModelLoader::Map_IsValid:  No such map 'maps/hl2_rs_missing_test_map.bsp'"
    second = _console(samples, "second-direct-arrival")
    return [
        ("loaded", loaded[-2:] == ["hl2/d1_trainstation_01", "hl2/d1_trainstation_02"], loaded[-2:]),
        ("a direct map starts without the old inventory",
         _has_loadout(initial)
         and direct.get("owned") == {} and direct.get("suit") is False
         and _console(samples, "direct-map-arrival").get("mode") == "Gameplay", ""),
        ("the missing map is one explicit error",
         failures == [error], failures),
        ("missing map prints retail Map_IsValid error without opening a loading dialog",
         _console(samples, "missing-map-request").get("loading_dialog") is False
         and recovered.get("loading_dialog") is False
         and recovered.get("mode") == "Console"
         and _lines(recovered).count(error) == 1,
         (recovered.get("loading_dialog"), recovered.get("mode"), _lines(recovered)[-3:])),
        ("the failed load keeps the player and scene",
         bool(player) and player == kept("missing-map-recovered")
         and recovered_time is not None and requested_time is not None
         and recovered_time >= requested_time > 0,
         (requested_time, recovered_time)),
        ("console state survives a load",
         second.get("sv_cheats") is True and "history-survives" in _lines(second), ""),
        ("ends ready on station 02", _ready_on(campaign, "d1_trainstation_02"), campaign),
    ]


def campaign_witnesses(samples: dict, campaign: dict, loaded: list) -> list:
    """Positive evidence for both level transitions (O52): each exit-trigger snapshot
    records the committed transition (target map + landmark), each arrival restarts the
    clock with the inventory carried across, and the campaign ends ready on station 03
    with no failures. Missing snapshots or fields read as False."""
    def transition(label: str):
        return _gameplay(samples, label).get("transition")

    def time(label: str):
        return _clock(samples, label)

    campaign = _mapping(campaign)
    loaded = loaded if isinstance(loaded, list) else []

    def crossed(label: str) -> bool:
        return _has_loadout(_inventory(samples, label))

    def restarted(exit_label: str, arrival_label: str) -> bool:
        before, after = time(exit_label), time(arrival_label)
        return before is not None and after is not None and after < before

    return [
        ("loaded", loaded[-3:] == ["hl2/d1_trainstation_01", "hl2/d1_trainstation_02",
                                    "hl2/d1_trainstation_03"], loaded[-3:]),
        ("first transition committed at the exit trigger",
         transition("station01-exit-trigger") == ["d1_trainstation_02", "trainstation_01_to_02"],
         transition("station01-exit-trigger")),
        ("second transition committed at the exit trigger",
         transition("station02-exit-trigger") == ["d1_trainstation_03", "landmark_trainstation_02-03"],
         transition("station02-exit-trigger")),
        ("the clock restarts at station 02",
         restarted("station01-exit-trigger", "station02-arrival"),
         (time("station01-exit-trigger"), time("station02-arrival"))),
        ("the clock restarts at station 03",
         restarted("station02-exit-trigger", "station03-arrival"),
         (time("station02-exit-trigger"), time("station03-arrival"))),
        ("the inventory crosses to station 02", crossed("station02-arrival"), ""),
        ("the inventory crosses to station 03", crossed("station03-arrival"), ""),
        ("the inventory remains at the final snapshot", crossed("station03-final"), ""),
        ("ends on station 03 without failures",
         _ready_on(campaign, "d1_trainstation_03") and campaign.get("failures") == [],
         {k: campaign.get(k) for k in ("active_map", "failures", "loading", "gameplay_ready")}),
    ]


def check_console_map():
    """`map` from the console: two direct loads, a missing map reported without losing the scene."""
    run = game("console_map", "--map", "d1_trainstation_02", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-console-map.json")
    history = run.campaign()["history"]
    holds("direct loads start fresh", len(history) >= 3 and all(
        h["direct"] is True and h["arrivals"] == [] for h in history))
    for what, ok, detail in console_map_witnesses(run.samples(), run.campaign(), run.loaded()):
        holds(what, ok, detail)


def check_campaign():
    """Level transitions d1_trainstation_01 > 02 > 03 through their triggers, inventory kept."""
    run = game("campaign", "--map", "d1_trainstation_01", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-campaign.json")
    first, second = (h for h in run.campaign()["history"] if not h["direct"])
    holds("authored props crossed with bodies", any(a["class"] == "prop_physics" and a["active"]
          and _vec3(a["velocity"]) for a in first["arrivals"]))
    holds("first exit props stayed in station 02", all(
        a["home"][0] != "d1_trainstation_01" for a in second["arrivals"]))
    for what, ok, detail in campaign_witnesses(run.samples(), run.campaign(), run.loaded()):
        holds(what, ok, detail)


def check_campaign_transfer():
    """Station 01 exit with a wounded citizen, a crate and two outside controls."""
    run = game("campaign_transfer", "--map", "d1_trainstation_01", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-campaign-transfer.json",
               "--timescale", timescale(), capture=False)
    campaign = run.campaign()
    expect("transition committed", run.sample("exit")["gameplay"]["transition"],
           ["d1_trainstation_02", "trainstation_01_to_02"])
    holds("station 02 installed", _ready_on(campaign, "d1_trainstation_02") and campaign["failures"] == [])
    before = run.sample("before-change")["gameplay"]
    spawned = {e.get("name") or e.get("request", {}).get("name"): e["entity"]
               for e in before["npc_spawns"] if type(e.get("entity")) is int}
    names = {"cross_ally", "cross_crate", "stay_ally", "stay_crate"}
    expect("all four controls spawned", set(spawned) & names, names)
    change, = (h for h in campaign["history"] if not h["direct"])
    expect("correct landmark", change["landmark"], "trainstation_01_to_02")
    arrivals = change["arrivals"]
    expect("only inside controls arrived, once each",
           sorted(a["name"] for a in arrivals if a["name"] in names), ["cross_ally", "cross_crate"])
    by_name = {a["name"]: a for a in arrivals if a["name"] in names}
    for name, position in (("cross_ally", [-4308, 4, -64]), ("cross_crate", [-4232, 12, -44])):
        entity = by_name[name]
        expect(f"{name} retained identity", entity["home"], ["d1_trainstation_01", spawned[name]])
        holds(f"{name} active at landmark offset", entity["active"] is True and _vec3(entity["origin"])
              and math.dist(entity["origin"], position) < 3, entity)
    holds("crate has a physics body", _vec3(by_name["cross_crate"]["velocity"]))
    ally = by_name["cross_ally"]
    for label, actor in (("before-change", spawned["cross_ally"]), ("arrival", ally["id"]),
                         ("after-change", ally["id"])):
        game_state = run.sample(label)["gameplay"]
        expect(f"{label} health", game_state["npc_health"][str(actor)], 17)
        weapon = game_state["ai"]["actors"][str(actor)]["weapon"]
        expect(f"{label} equipment", weapon["class"], "weapon_smg1")
        expect(f"{label} rounds", weapon["clip1"], 45)


def check_escort():
    """Exercise Barney's installed goals independently of the opening sequence."""
    run = game("escort", "--map", "d3_c17_09", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-escort.json")

    def sample(label, phase, schedule):
        ai = run.sample(label)["gameplay"]["ai"]
        actor = ai["actors"]["74"]
        follow = actor["class"]["Humanoid"].get("follow") or {}
        route = follow.get("authored") or {}
        expect(label + " phase", route.get("phase"), phase)
        expect(label + " schedule", actor["npc"]["schedule"], "SCHED_" + schedule)
        if label == "handoff":
            holds("lead released", "824" not in ai["escorts"]["active"])
        return actor["origin"][:2]

    start = sample("inactive", None, "IDLE_STAND")
    moving = sample("following", "follow", "FOLLOWER_RUN")
    close = sample("close", "follow", "FOLLOWER_STAND")
    holds("approaches player", start[0] + 40 < moving[0] < close[0])
    holds("stops in formation", 130 < math.dist(close, [8240, 7168]) <= 168)
    cancelled = sample("cancelled", None, "IDLE_STAND")
    holds("cancel stops navigation", math.dist(close, cancelled) < 1)
    leading = sample("leading", "lead", "FOLLOWER_RUN")
    arrived = sample("arrived", "arrived", "FOLLOWER_STAND")
    holds("leads back to goal", arrived[0] < leading[0] < cancelled[0])
    holds("within arrival radius", math.dist(arrived, [7808, 7232.46]) <= 64)
    sample("handoff", "follow", "FOLLOWER_STAND")


# d3_c17_09's own npc_barney, wounded and pinned down by snipers.
BARNEY_ON_THE_ROOF = 74


def check_campaign_squad():
    """Round trip with the map's own player squad and named companion."""
    run = game("campaign_squad", "--map", "d3_c17_10a", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-campaign-squad.json")
    campaign = run.campaign()
    holds("returned without failures", _ready_on(campaign, "d3_c17_10a") and campaign["failures"] == [])
    outward, back = (h for h in campaign["history"] if not h["direct"])
    expect("out and back", [outward["to"], back["to"]], ["d3_c17_09", "d3_c17_10a"])
    names = {"citizen1", "citizen2", "citizen3", "barney"}

    def actors(change):
        carried = [a for a in change["arrivals"] if a["name"] in names]
        expect("each companion arrived once", sorted(a["name"] for a in carried), sorted(names))
        holds("all companions active", all(a["active"] is True for a in carried))
        return {a["name"]: a for a in carried}

    away, home = actors(outward), actors(back)
    for name in names:
        expect(f"{name} original slot", away[name]["home"], ["d3_c17_10a", home[name]["id"]])
        expect(f"{name} kept identity", home[name]["home"], away[name]["home"])
    # d3_c17_09 begins by hurting everybody called barney for 5 (barney_pointhurt): its own on the
    # roof and the one who came along.
    for label, ids, left in (("squad", home, 29), ("in09", away, 29), ("in10a", home, 24),
                             ("returned", home, 24)):
        state = run.sample(label)["gameplay"]
        members = state["ai"]["squads"]["player_squad"]["members"]
        expect(f"{label} player squad", sorted(members),
               sorted(ids[n]["id"] for n in names if n != "barney"))
        for name, hp in (("citizen1", 19), ("barney", left)):
            expect(f"{label} {name} health", state["npc_health"][str(ids[name]["id"])], hp)
    hurt = run.sample("to10a")["gameplay"]["npc_health"]
    holds("the map's own Barney is hurt too", str(BARNEY_ON_THE_ROOF) in hurt)


def check_dev_overlay():
    """F1 developer overlay with live statistics, also while paused."""
    run = game("dev_overlay", "--map", "d1_trainstation_02", "--width", "1280", "--height", "720",
               "--movement-script", "test-inputs/bevy-dev-overlay.json")
    overlay = run.report["render"]["presentation"]["hud"]["developer_overlay"]
    holds("visible with six lines", overlay["visible"] and len(overlay["lines"]) == 6)
    holds("frame statistics", overlay["fps"] > 0 and overlay["frame_ms"] > 0)
    holds("renderer statistics", any("triangles" in x and "textures" in x for x in overlay["lines"]))


def check_power_hud():
    """The flashlight's own battery, apart from suit power, in Half-Life 2 and Episode Two."""
    def run(name: str, map_name: str, frames: list[dict]) -> Run:
        return game(name, "--map", map_name, "--width", "1920", "--height", "1080",
                    "--movement-script", fixture(name, frames))
    def battery(drawn: dict):
        power, state = drawn["hud"]["power"], drawn["flashlight"]["state"]
        holds("the light drains its battery alone", power["battery_initialized"]
              and not power["device"] and power["suit_power"] == 100 and power["color"][3] == 0
              and 90 < state["battery"] < 100 and state["on"], power)
    frames = frames_of("bevy-flashlight-hud-recharged")
    frames.insert(1, {"tick": frames[1]["tick"] - 1, "shot": {"name": "on"}})
    hl2 = run("power_hud_hl2", "d1_trainstation_02", frames)
    battery(hl2.shown("on"))
    off = hl2.report["render"]["presentation"]
    power = off["hud"]["power"]
    holds("recharged and faded", not power["device"] and power["suit_power"] == 100
          and power["color"][3] == 0, power)
    holds("battery recharged", off["flashlight"]["state"]["battery"] == 100, off["flashlight"])
    battery(run("power_hud_ep2", "ep2_background01", frames_of("bevy-flashlight-hud-on")).report["render"]["presentation"])


def check_flashlight_shadows():
    """High has posed and cutout depth shadows; Low/Medium/off have no depth pass. One launch: each
    pair of pictures is one paused frame, so only the setting or the shader differs."""
    settings(video={"width": 1920, "height": 1080, "hdr": "none", "hdr_migrated": True,
                    "advanced": {"shadow_detail": "medium"}})
    frames = frames_of("bevy-flashlight-depth-actor")
    high, low = "r_flashlightdepthtexture 1", "r_shadowrendertotexture 0"
    medium = "r_shadowrendertotexture 1; r_flashlightdepthtexture 0"
    # Negative control: only the depth shader treats cutouts as solid; the colour shader stays.
    solid = shader_edit("source_depth", ("if alpha * material.tint.a < material.parameters.x { discard; }", ""))
    frames[-1]["shot"] = {"name": "actor_medium"}
    fence = {k: v for k, v in frames_of("bevy-flashlight-depth-fence")[0].items() if k not in ("tick", "ui")}
    frames += [
        {"tick": 121, "ui": [command(high)], "shot": {"name": "actor_high"}},
        {"tick": 122, "ui": [command(low)], "shot": {"name": "actor_low"}},
        {**fence, "tick": 123, "paused": False, "ui": [command(medium)]},
        {"tick": 240, "paused": True, "shot": {"name": "fence_medium"}},
        {"tick": 241, "ui": [command(high)], "shot": {"name": "fence_high"}},
        {"tick": 242, "shader": [solid], "shot": {"name": "fence_solid"}},
        {"tick": 243, "paused": False, "shader": [shader_edit("source_depth")], "ui": [command("impulse 100")]},
        {"tick": 260, "paused": True, "shot": {"name": "off_high"}},
    ]
    run = game("flashlight_depth", "--map", "d1_trainstation_02", "--width", "1920", "--height", "1080",
               "--movement-script", fixture("flashlight_depth", frames))
    for shot in ("actor_medium", "actor_high", "actor_low", "fence_medium", "fence_high", "fence_solid", "off_high"):
        expect(f"{shot}: fixed capture dimensions", png_size(run.shot(shot)), [1920, 1080])
        shown = run.shown(shot)
        expect(f"{shot}: depth map only for High/on", shown["flashlight"]["depth_shadows"],
               shot in ("actor_high", "fence_high", "fence_solid"))
        expect(f"{shot}: current posed bounds", shown["pose_or_visibility_mismatches"], 0)
        expect(f"{shot}: depth resolution", shown["flashlight"]["depth_resolution"], 1024)
    for view in ("actor", "fence"):
        changes = pixel_changes(run.shot(f"{view}_medium"), run.shot(f"{view}_high"), threshold=8)
        holds(f"{view}: actual depth occlusion", changes["darker"] > 1000, changes)
    expect("off light removed", run.shown("off_high")["flashlight"]["light"], None)
    changes = pixel_changes(run.shot("fence_solid"), run.shot("fence_high"), threshold=8)
    holds("alpha cutout holes transmit the flashlight", changes["brighter"] > 1000, changes)


def check_motion_blur_options():
    reset_settings()
    preview = json.loads((REPO / "test-inputs/bevy-options-motion-blur.json").read_text())
    fixture = OUT / "motion_blur_selected.input.json"
    fixture.write_text(json.dumps([f for f in preview if f["tick"] <= 150]))
    game("motion_blur_selected", *MENU, "--movement-script", str(fixture))
    reset_settings()
    result = game("motion_blur_options", *MENU, "--movement-script", "test-inputs/bevy-options-motion-blur.json")
    expect("Video tab reached", result.sample("video-tab")["console"]["options"]["tab"], "Video")
    expect("Advanced dialog opened", result.sample("video-advanced")["console"]["options"]["sub"], "VideoAdvanced")
    selected = result.sample("advanced-selected")["console"]["options"]
    holds("Advanced changes the draft", selected["changed"] and not selected["list_open"], selected)
    a = saved()["video"]["advanced"]
    expect("camera blur saved", a["motion_blur"], True)
    expect("Advanced weapon blur saved", a["motion_blur_viewmodel"], True)
    expect("legacy world blur stays disabled", a.get("motion_blur_world", False), False)


MAGENTA = "return vec4(1.0, 0.0, 1.0, 1.0);"
BLUR_HOOK = "if alpha == 0.0 { return mix(base,select(world,base,own.z < 0.5),data.flags.y); }"
BLUR_RESULT = "return mix(base, reconstructed, smoothstep(1.0,3.0,pixel_motion)*data.flags.y);"
# What the weapon blur shader paints magenta: the pixels it changes, every pixel past its
# one-pixel motion threshold (skinned motion reaches the GPU, whatever the poses look like), and
# the blur outside the weapon's current outline.
BLUR_EDITS = {
    "changed": (BLUR_RESULT, BLUR_RESULT.replace("return", "let blurred =")
                + f" if any(abs(blurred.rgb - base.rgb) > vec3(0.01)) {{ {MAGENTA} }} return blurred;"),
    "vectors": (BLUR_HOOK, f"{BLUR_HOOK} if true {{ {MAGENTA} }}"),
    "outside": (BLUR_HOOK, f"{BLUR_HOOK} if own.z < 0.01 && alpha > 0.01 {{ {MAGENTA} }} if true {{ return base; }}"),
}


def blur_script(steps: list[tuple[str, str, dict]]) -> list[dict]:
    """Crowbar swings in front of a still view, one per step (name, edit, frame): the edit and the
    frame's command go in before the swing, the rest of the frame is the picture's tick."""
    frames = [f for f in frames_of("bevy-viewmodel-motion-blur") if f["tick"] < 100]
    tick = 100
    for name, edit, frame in steps:
        frame = dict(frame)
        frames.append({"tick": tick, "paused": False, "ui": frame.pop("ui", []),
                       "shader": [shader_edit("weapon_blur", BLUR_EDITS[edit])]})
        frames += [{"tick": tick + 1, "primary": True}, {"tick": tick + 2, "primary": False},
                   {"tick": tick + frame.pop("after", 8), "label": name, "shot": {"name": name, "burst": 4}, **frame}]
        tick = frames[-1]["tick"] + 30
        if frame.get("paused"):
            frames.append({"tick": tick - 29, "paused": False})
    return frames


def check_viewmodel_motion_blur():
    """A still world view has animated weapon vectors, with MSAA and the option lifecycle."""
    def run(name: str, steps: list[tuple[str, str, dict]]) -> Run:
        settings(video={"hdr": "none", "hdr_migrated": True, "advanced": {
            "motion_blur": True, "motion_blur_viewmodel": True, "antialiasing": "none", "vsync": False}})
        result = game(name, "--map", "d1_trainstation_02", "--width", "1024", "--height", "768",
                      "--movement-script", fixture(name, blur_script(steps)), "--uncapped", "--max-fps", "240")
        expect("fixed player view", result.report["render"]["simulation"]["eye"], [-4324.0, -224.0, 64.0])
        swings = [result.sample(step)["gameplay"]["viewmodel"]["at"] for step, *_ in steps]
        holds("every step has its own swing", len(set(swings)) == len(swings), swings)
        for step, _, frame in steps:
            expect(f"{step}: posed geometry", result.shown(step)["pose_or_visibility_mismatches"], 0)
            viewmodel = result.sample(step)["gameplay"]["viewmodel"]
            if not {"after", "actions"} & frame.keys():
                holds(f"{step}: crowbar attack animation", viewmodel["animation"].startswith("miss"), viewmodel)
        return result

    def painted(result: Run, step: str, burst: int = 4) -> int:
        """The most magenta in one frame of the burst; never above the weapon, on the still world."""
        counts = []
        for shot in [step, *(f"{step}-{i}" for i in range(1, burst + 1))]:
            width, height, rgb = png_rgb(result.shot(shot))
            magenta = pixel_mask(rgb, range(241, 256), range(0, 15), range(241, 256))
            top = magenta[:(int(height * 0.4) + 1) * width].count(1)
            holds(f"{shot}: only the weapon", top == 0, top)
            counts.append(magenta.count(1))
        print(f"{step}: painted {counts}")
        return max(counts)

    # What must stay unpainted comes after a swing that was painted with the same settings.
    result = run("viewmodel_blur", [
        ("changed", "changed", {}),
        ("vectors_x4", "vectors", {"ui": [command("mat_antialias 4")]}),
        ("outside", "outside", {"ui": [command("mat_antialias 0")]}),
        ("vectors", "vectors", {}), ("still", "vectors", {"after": 71}), ("paused", "vectors", {"paused": True}),
        ("disabled", "vectors", {"ui": [command("mat_motion_blur_enabled 0")]}),
        # Retail's Enabled: the console cannot select Advanced again.
        ("retail", "vectors", {"ui": [command("mat_motion_blur_enabled 1")]}),
    ])
    holds("reconstruction changes the moving weapon", painted(result, "changed") > 100)
    holds("animated pixels", painted(result, "vectors") > 100)
    holds("animated pixels with 4x MSAA", painted(result, "vectors_x4") > 100)
    holds("blur extends outside the current silhouette", painted(result, "outside") > 100)
    for step in ("still", "paused"):
        expect(f"{step} has no stale motion", painted(result, step), 0)
    expect("disabled has no motion pass", painted(result, "disabled"), 0)
    expect("retail Enabled keeps the weapon sharp", painted(result, "retail"), 0)
    switch = run("viewmodel_blur_switch", [
        ("vectors", "vectors", {}),
        ("switch", "vectors", {"actions": [{"action": "slot", "slot": 1}, {"action": "confirm"}]}),
    ])
    holds("animated pixels before the switch", painted(switch, "vectors") > 100)
    # The new weapon then moves in, so only the first frame.
    expect("switch has no stale motion", painted(switch, "switch", burst=0), 0)


# Pixels brighter by 8+ levels that still mean "no light": a tenth of the 500 the lit weapon
# must show, so shadow noise of a few pixels between runs never fails a lighting check.
NO_LIGHT_PIXELS = 50


def check_flashlight_viewmodel():
    """The same beam lights the weapon, including rotated views and portrait framing. Each control
    is the same paused frame without the weapon's share of the beam: world, HUD and baked
    lighting stay live."""
    unlit = shader_edit("source", ("if material.viewmodel_flashlight.limits.z < 0.5", "if true"))

    def view(name: str, start: int, unlit_first: bool = False) -> list[dict]:
        """The weapon's own script moved to `start`, its paused frame shot with and without. The
        loaded shader carries over, so a view may begin with the edit the last one ended with."""
        weapon = "smg" if name == "smg" else "pistol"
        frames = [{**f, "tick": f["tick"] + start} for f in frames_of(f"bevy-flashlight-viewmodel-{weapon}")]
        if start:
            del frames[0]["ui"]
            frames[0]["paused"] = False
            # Only the first view waits for the pickup icons to fade.
            frames[-1]["tick"] = start + 160
        shots = [{"shot": {"name": name}, "shader": [shader_edit("source")] if unlit_first else []},
                 {"shot": {"name": f"{name}_unlit"}, "shader": [] if unlit_first else [unlit]}]
        first, second = reversed(shots) if unlit_first else shots
        frames[-1].update(label=name, **first)
        return [*frames, {"tick": frames[-1]["tick"] + 1, **second}]

    def run(name: str, width: int, height: int, frames: list[dict]) -> Run:
        settings(video={"width": width, "height": height, "hdr": "none", "hdr_migrated": True,
                        "advanced": {"shadow_detail": "medium"}})
        result = game(name, "--map", "d1_trainstation_02", "--width", str(width), "--height", str(height),
                      "--movement-script", fixture(name, frames))
        for label, sample in result.samples().items():
            expect(f"{label}: fixed dimensions", png_size(result.shot(label)), [width, height])
            expect(f"{label}: selected weapon", sample["gameplay"]["inventory"]["active"],
                   "weapon_smg1" if label == "smg" else "weapon_pistol")
            expect(f"{label}: no stale posed bounds", result.shown(label)["pose_or_visibility_mismatches"], 0)
        return result

    def lit(result: Run, weapon: str) -> None:
        normal, control = result.shot(weapon), result.shot(f"{weapon}_unlit")
        width, height = png_size(normal)
        region = (int(width * 0.35), int(height * 0.4), int(width * 0.85), int(height * 0.87))
        changes = pixel_changes(control, normal, threshold=8, region=region)
        holds(f"{weapon}: beam illuminates weapon pixels above the HUD", changes["brighter"] > 500
              and changes["darker"] < 50, changes)
        world = pixel_changes(control, normal, threshold=8, region=(0, 0, width, int(height * 0.4)))
        holds(f"{weapon}: control preserves the world", world["changed"] < NO_LIGHT_PIXELS, world)

    frames = view("pistol", 0) + view("smg", 361, unlit_first=True) + view("off", 522)
    frames[-4]["ui"] = [command("impulse 100")]
    landscape = run("flashlight_vm_landscape", 1920, 1080, frames)
    lit(landscape, "pistol")
    lit(landscape, "smg")
    expect("the light is off", landscape.sample("off")["gameplay"]["flashlight"]["on"], False)
    changes = pixel_changes(landscape.shot("off_unlit"), landscape.shot("off"), threshold=8,
                            region=(672, 432, 1632, 939))
    holds("off has no weapon light", changes["brighter"] < NO_LIGHT_PIXELS, changes)
    lit(run("flashlight_vm_portrait", 1080, 1920, view("pistol", 0)), "pistol")


def check_flashlight_availability():
    result = game("flashlight_availability", "--map", "d1_canals_01",
                  "--movement-script", "test-inputs/bevy-flashlight-availability.json")
    for label, suit, on, disabled in (
        ("no-suit", False, False, False), ("suit-picked-up", True, False, False),
        ("suit-light-on", True, True, False), ("disabled-off", True, False, True),
        ("disabled-blocked", True, False, True), ("enabled-still-off", True, False, False),
        ("reenabled-on", True, True, False),
    ):
        sample = result.sample(label)["gameplay"]
        expect(label + " suit", sample["inventory"]["suit"], suit)
        expect(label + " light", sample["flashlight"]["on"], on)
        expect(label + " permission", sample["flashlight"]["disabled"], disabled)
    state = result.sample("reenabled-on")["gameplay"]["flashlight"]
    holds("the battery drains, not suit power", 90 < state["battery"] < 100
          and state["suit_power"]["power"] == 100, state)

    for label in ("dead-off", "dead-blocked"):
        sample = result.sample(label)
        holds(label + " player died", sample["player"]["dead"])
        expect(label + " no beam", sample["gameplay"]["flashlight"]["on"], False)
    expect("permission before direct load", result.sample("disabled-before-direct")["gameplay"]["flashlight"]["disabled"], True)
    fresh = result.sample("direct-load-fresh")["gameplay"]["flashlight"]
    holds("direct load resets player flashlight", not fresh["on"] and not fresh["disabled"]
          and fresh["suit_power"]["power"] == 100 and fresh["battery"] == 100, fresh)


def check_options_status():
    """Platform-only visibility, cyan development status and unchanged orange retail hints."""
    def look(case: str, tab: str, run: Run, prefix: str) -> None:
        options = run.sample(prefix + "status-final")["console"]["options"]
        expect(case + " tab", options["tab"], tab)
        holds(case + " development hint", bool(options["tooltip"]["development"]), options["tooltip"])
        if case == "mouse":
            holds("retail and development hints coexist", bool(options["tooltip"]["retail"]))
            retail = run.sample(prefix + "retail-only")["console"]["options"]["tooltip"]
            holds("finished control keeps only retail hint", bool(retail["retail"]) and retail["development"] is None, retail)
            for label in ("pressed-dismissed", "popup-occluded"):
                expect(label, run.sample(prefix + label)["console"]["options"]["tooltip"], None)
            holds("completed mouse controls unmarked", not {"ReverseMouse", "MouseFilter", "Slider"}
                  .intersection(options["development_controls"]))
            if SYSTEM == "Darwin":
                holds("unavailable macOS controls hidden", not {"MouseRaw", "MouseAccelerationCheckbox",
                      "MouseAccelerationSlider", "MouseAccelerationLabel"}.intersection(options["controls"]))
        elif case == "audio":
            expect("development-only cyan hint", options["tooltip"]["retail"], "")
            holds("working volume/captions unmarked", not {"SFXSlider", "MusicSlider", "CloseCaptionCheck"}
                  .intersection(options["development_controls"]))
        else:
            expect("Advanced subdialog", options["sub"], "VideoAdvanced")
            holds("completed rendering controls unmarked", not {"ModelDetail", "TextureDetail", "ShadowDetail",
                  "ColorCorrection", "WaterDetail", "MotionBlur", "AntialiasingMode", "FilteringMode", "VSync"}
                  .intersection(options["development_controls"]))
            expect("finished model has no tooltip", run.sample(prefix + "completed-model")["console"]["options"]["tooltip"], None)
            if SYSTEM != "Windows":
                holds("Aero control and label hidden", not {"D3D9Ex", "D3D9ExLabel"}.intersection(options["controls"]))
        # The status fill is deliberately light blue, visibly different from the orange retail fill.
        _, _, rgb = png_rgb(run.shot(case))
        pixels = sum(1 for r, g, b in zip(rgb[::3], rgb[1::3], rgb[2::3]) if b > 180 and g > 170 and r < 150)
        holds(case + " cyan hint pixels", pixels > 1000, pixels)

    parts = []
    for case, tab in (("mouse", "Mouse"), ("audio", "Audio"), ("advanced", "Video")):
        frames = frames_of(f"bevy-options-status-{case}")
        if case == "advanced" and SYSTEM == "Windows":
            # The DirectX rows, shown on Windows alone, put Shader detail 54 pixels higher.
            frames[-1]["ui"][0]["input"]["pointer"][1] -= 54
        frames[-1]["shot"] = {"name": case}
        parts.append(Part(case, frames, leave_options(case == "advanced"),
                          lambda run, prefix, case=case, tab=tab: look(case, tab, run, prefix)))
    play_parts("options_status", parts, *MENU_MAP)


def check_lamp_emission():
    """The installed tube mask emits independently of its baked static-prop lighting."""
    settings(video={"width": 1920, "height": 1080, "hdr": "none", "hdr_migrated": True})
    frames = frames_of("bevy-canals-lamp")
    baked = shader_edit("source", ("illum_albedo * linear_tint, base_alpha", "base.rgb, base_alpha"))
    frames[-1]["shot"] = {"name": "normal"}
    frames.append({"tick": frames[-1]["tick"] + 1, "shader": [baked], "shot": {"name": "baked"}})
    run = game("canals_lamp", "--map", "d1_canals_01", "--width", "1920", "--height", "1080",
               "--movement-script", fixture("canals_lamp", frames))
    normal, control = run.shot("normal"), run.shot("baked")
    expect("fixed dimensions", png_size(normal), [1920, 1080])
    changes = pixel_changes(control, normal, threshold=8, region=(630, 500, 1290, 580))
    holds("tubes emit without baked-light dimming", changes["brighter"] > 10000
          and changes["darker"] < 10, changes)
    wall = pixel_changes(control, normal, threshold=2, region=(0, 0, 1920, 490))
    holds("unmasked wall remains unchanged", wall["changed"] < 10, wall)


def check_hud_aspect():
    """Options > Video > HUD Aspect Ratio: the HUD panels sit inside a centered frame of the chosen
    aspect (report `hud.frame` = [x, width] and `hud.panels` = health, suit, ammo, secondary ammo
    rectangles in screen pixels), Fit Display spans the screen, and 16:9 is unchanged. No HUD
    before the loadout."""
    def hud(aspect: str) -> tuple[dict, dict]:
        """The HUD at 3440 x 1440, then at 1920 x 1080."""
        reset_settings()
        settings(video={"hud_aspect": aspect})
        # The loadout's pickup icons fade for five seconds, up to about tick 355. The pictures come
        # after that: whether the last icon still counts as a quad is a matter of one frame.
        frames = frames_of("bevy-hud")
        frames = frames[:-2] + moved(frames[-2:], 100)
        frames[-1]["shot"] = {"name": "ultrawide"}
        frames += [{"tick": 446, "ui": [command("mat_setvideomode 1920 1080 1")]},
                   {"tick": 450, "shot": {"name": "wide"}}]
        name = f"hud_aspect_{aspect}"
        run = game(name, "--map", "d1_trainstation_02", "--width", "3440", "--height", str(h),
                   "--movement-script", fixture(name, frames))
        expect(f"{aspect}: picture sizes", [png_size(run.shot(n)) for n in ("ultrawide", "wide")],
               [[3440, h], [1920, 1080]])
        s = run.samples()
        holds("unarmed at the start", not s["unarmed"]["gameplay"]["inventory"]["owned"])
        holds("the loadout arrives", s["hud-final"]["gameplay"]["inventory"]["suit"])
        holds("HUD quads drawn", run.shown("wide")["hud"]["quads"] > 0)
        return run.shown("ultrawide")["hud"], run.shown("wide")["hud"]
    h = 1440
    fit, plain = hud("fit")
    expect("fit frame", fit["frame"], [0, 3440])
    holds("fit: health at the left edge, ammo at the right",
          fit["panels"][0][0] < 100 and fit["panels"][2][0] + fit["panels"][2][2] > 3440 - 100, fit["panels"])
    for aspect, ratio in (("normal", 4 / 3), ("wide16x9", 16 / 9), ("wide16x10", 16 / 10)):
        report, wide = hud(aspect)
        if aspect == "wide16x9":
            centered = wide
        x, width = report["frame"]
        holds(f"{aspect}: centered {ratio:.3f} frame", abs(width - h * ratio) < 1 and abs(x * 2 + width - 3440) < 1,
              report["frame"])
        health, _, ammo, _ = report["panels"]
        holds(f"{aspect}: panels inside the frame", health[0] >= x and ammo[0] + ammo[2] <= x + width + 1,
              report["panels"])
        # Same layout as a 16:9 style screen of the frame's size, moved right by the frame's x.
        holds(f"{aspect}: health keeps its distance from the frame edge",
              abs((health[0] - x) - fit["panels"][0][0]) < 1, (health, x))
        holds(f"{aspect}: ammo keeps its distance from the frame edge",
              abs((x + width) - (ammo[0] + ammo[2]) - (3440 - (fit["panels"][2][0] + fit["panels"][2][2]))) < 1, ammo)
    # A screen no wider than the chosen aspect is unchanged, bit for bit.
    expect("16:9 frame", centered["frame"], plain["frame"])
    expect("16:9 panels", centered["panels"], plain["panels"])
    expect("16:9 quads", centered["quads"], plain["quads"])
    reset_settings()


# ---- gameplay replays (background) ---------------------------------------------------------
#
# Every other movement-script fixture in test-inputs/ runs on its map with the generic checks
# below, plus the specific assertions of the fixtures listed in GAMEPLAY_CHECKS. A fixture that
# is in neither the UI checks, GAMEPLAY_MAPS nor SKIPPED fails the `coverage` check, so a new
# fixture is never silently left out.

STATION_01 = ("bevy-activity-idle", "bevy-attention", "bevy-audio-scenes", "bevy-security-scene",
              "bevy-gestures-timeline",
              "bevy-monitors-kleiner-scene", "bevy-luggage-shove", "bevy-pen-barney-leads", "bevy-led-away")
STATION_02 = ("bevy-barrier-hum", "bevy-bugbait", "bevy-carry-bottle-shove",
              "bevy-crate-drop-rest", "bevy-crate-on-box-stack", "bevy-crossbow", "bevy-crowbar-surfaces",
              "bevy-door-inputs", "bevy-effect-ball",
              "bevy-effect-decal-door", "bevy-effect-grenade",
              "bevy-entities-weapons", "bevy-footsteps", "bevy-frag-empty-switch",
              "bevy-frag-high", "bevy-frag-lob", "bevy-frag-native", "bevy-frag-roll",
              "bevy-frag-use-pickup", "bevy-frag-wall", "bevy-monitors-breen-screen",
              "bevy-movement", "bevy-pallet-gibs-fade",
              "bevy-pallet-kills-cop-physdamagescale1", "bevy-pallet-launched-into-wall",
              "bevy-pallet-on-npc-hull", "bevy-pallet-tips-off-npc-hull",
              "bevy-physcannon", "bevy-physcannon-npc-impact", "bevy-physcannon-pallet",
              "bevy-physcannon-props", "bevy-pistol-breaks-bottle-skin4",
              "bevy-pistol-breaks-teeter-seat-chunks", "bevy-pistol-level", "bevy-player-on-box",
              "bevy-player-on-npc-hull", "bevy-player-push", "bevy-player-walk-into-boxes",
              "bevy-playground-constraints", "bevy-rpg", "bevy-soundscapes",
              "bevy-studio-decal-bugbait-citizen",
              "bevy-studio-decal-cop", "bevy-tictactoe-use-spins-block", "bevy-trace-bleed-cop-wall",
              "bevy-use-carry")
STATION_04 = ("bevy-use-deny", "bevy-glass", "bevy-player-death", "bevy-player-hurt")  # station 02 keeps the player invulnerable
GAMEPLAY_MAPS = {**{f: "d1_trainstation_01" for f in STATION_01},
                 **{f: "d1_trainstation_02" for f in STATION_02},
                 **{f: "d1_trainstation_04" for f in STATION_04},
                 "bevy-airboat": "d1_canals_06"}
# Fixtures used by the UI checks above (by file name stem).
UI_FIXTURES = tuple(f"bevy-chapters-{game}{suffix}" for game in ("hl2", "episodic", "ep2", "lostcoast")
                    for suffix in ("", "-preview")) + ("bevy-menu-submenus", "bevy-menu-return", "bevy-menu-chapter-return",
               "bevy-menu-options-nonmodal", "bevy-menu-options-list",
               "bevy-menu-resolution-change", "bevy-options-keyboard-apply-resolution", "bevy-save-config",
               "bevy-console", "bevy-console-map", "bevy-escort", "bevy-campaign", "bevy-campaign-transfer", "bevy-campaign-squad", "bevy-dev-overlay", "bevy-hud",
               "bevy-menu-video-8k", "bevy-menu-resolution-stress",
               "bevy-menu-resolution-stress-windowed", "bevy-menu-video-portrait",
               "bevy-menu-video-keep-timeout", "bevy-menu-video-keep-ok", "bevy-menu-video-keep-escape",
               "bevy-console-open", "bevy-flashlight-hud-on", "bevy-flashlight-hud-recharged",
               "bevy-flashlight-depth-actor", "bevy-flashlight-depth-fence",
               "bevy-options-motion-blur", "bevy-viewmodel-motion-blur", "bevy-flashlight-viewmodel-pistol", "bevy-flashlight-viewmodel-smg", "bevy-canals-lamp", "bevy-flashlight-availability",
               "bevy-options-status-mouse", "bevy-options-status-audio", "bevy-options-status-advanced",
               "bevy-lostcoast-commentary", "bevy-supply-physics", "bevy-spawn-at", "bevy-video",
               "bevy-debug-objectives", "bevy-test-manhacks", "bevy-objectives-rerun")
SKIPPED: dict[str, str] = {}  # fixture: why it is not run
# Sound errors that main shows too, by fixture: (wave prefix, reason).
KNOWN_SOUND_GAPS = {
    f: ("physics/body/body_medium_impact_soft", "a body impact variant is not preloaded (main too, not a regression)")
    for f in ("bevy-pallet-on-npc-hull", "bevy-pallet-tips-off-npc-hull",
              "bevy-pallet-kills-cop-physdamagescale1", "bevy-physcannon-npc-impact")
}


def png_size(path: Path) -> Optional[list[int]]:
    """Read the size only from a complete sequence of PNG chunks, skipping large payloads."""
    if not path.is_file():
        return None
    with path.open("rb") as stream:
        header = stream.read(33)
        if len(header) != 33 or header[:16] != b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR":
            return None
        size = [int.from_bytes(header[16:20], "big"), int.from_bytes(header[20:24], "big")]
        has_pixels = False
        while len(chunk := stream.read(8)) == 8:
            length = int.from_bytes(chunk[:4], "big")
            if chunk[4:] == b"IEND":
                complete = length == 0 and stream.read(5) == bytes.fromhex("ae426082")
                return size if complete and has_pixels and all(size) else None
            if chunk[4:] == b"IDAT" and length:
                has_pixels = True
            stream.seek(length + 4, os.SEEK_CUR)  # Payload and CRC.
    return None


def near(a, b, tolerance=0.001) -> bool:
    if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
        return len(a) == len(b) and all(near(x, y, tolerance) for x, y in zip(a, b))
    return isinstance(a, (int, float)) and isinstance(b, (int, float)) and abs(a - b) <= tolerance


def replay(fixture: str) -> Run:
    """Run one gameplay fixture on its map and apply the checks every fixture must pass."""
    script = REPO / "test-inputs" / f"{fixture}.json"
    # Tick-scripted runs need no real-time pacing: the same ticks run TIMESCALE times faster.
    run = game(fixture, "--map", GAMEPLAY_MAPS[fixture], "--width", "1280", "--height", "720",
               "--movement-script", str(script.relative_to(REPO)),
               "--timescale", timescale(), timeout=300)
    check_report(run, json.loads(script.read_text(encoding="utf-8")), GAMEPLAY_MAPS[fixture], fixture)
    return run


def check_report(run: Run, steps: list, map_: str, fixture: str = "") -> None:
    report, render = run.report, run.report["render"]
    simulation, presentation = render["simulation"], render["presentation"]
    authored = {step["label"]: step["tick"] for step in steps if step.get("label")}
    sampled = {s["label"]: s["host_tick"] for s in simulation["samples"] if s.get("label")}
    holds("every label sampled at its tick", sampled == authored,
          {k: (authored.get(k), sampled.get(k)) for k in set(authored) | set(sampled)
           if authored.get(k) != sampled.get(k)})
    holds("gameplay capture requested", run.capture is not None)
    holds("drawn entities agree with the simulation", presentation["pose_or_visibility_mismatches"] == 0
          and presentation["effects"]["pose_mismatches"] == 0,
          (presentation["pose_or_visibility_mismatches"], presentation["effects"]["pose_mismatches"]))
    io = simulation["gameplay"]["io"]
    holds("entity I/O within its budget", io["budget_exhaustions"] == 0 and io["malformed_outputs"] == 0)
    fixture_errors = [k for k in io["unsupported"] if k.startswith("fixture ")]
    holds("every fixture action found its entity", not fixture_errors, fixture_errors)
    models = report["models"]
    warnings = new_gaps("models", {map_: models["collision_warnings"]})
    holds("models and collision load", not models["errors"] and not warnings
          and models["collision_models_missing"] == 0, models["errors"] or warnings)
    holds("no texture budget failure", not any("budget" in e.lower() or "exceeds" in e.lower()
                                               for e in map(str, report["texture_errors"])))
    effects = presentation["effects"]
    sprite_errors = new_gaps("sprites", {map_: effects["sprite_errors"]})
    holds("effect sprites and models load", not sprite_errors and not effects["model_errors"],
          sprite_errors or effects["model_errors"])
    audio = {line.split(": ", 1)[1] for line in new_gaps("sounds", {map_: presentation["audio"]["errors"]})}
    if fixture in KNOWN_SOUND_GAPS:
        prefix, why = KNOWN_SOUND_GAPS[fixture]
        known = {k for k in audio if k.startswith(prefix)}
        if known:
            print(f"known gap: {sorted(known)}: {why}")
        audio -= known
    holds("sounds play", not audio, {k: presentation["audio"]["errors"][k] for k in audio})


def samples_of(run: Run) -> dict:
    return run.samples()


def check_movement(run: Run) -> None:
    """Bench jumps: the crouch key in the air changes nothing, pause freezes the player, held jump re-arms."""
    s = run.samples()
    sim = run.report["render"]["simulation"]
    p = lambda label: s[label]["player"]
    eye = lambda label: p(label)["feet"][2] + p(label)["eye_height"]
    holds("walk mode throughout", all(x["fly"] is False for x in sim["samples"]))
    ground = p("bench-ground")
    holds("settles on the bench top", ground["grounded"] and near(ground["feet"][2], 36.17742157), ground["feet"])
    ordinary, crouch = p("ordinary-first"), p("crouch-first")
    holds("both first jumps match before the air duck",
          all(near(ordinary[k], crouch[k]) for k in ("feet", "velocity", "eye_height"))
          and not ordinary["grounded"] and not crouch["grounded"]
          and not ordinary["crouched"] and not crouch["crouched"])
    holds("the first jump rises", ordinary["velocity"][2] > 0 and ordinary["feet"][2] > ground["feet"][2])
    for phase in ("rise", "apex"):
        a, b = p("ordinary-" + phase), p("crouch-" + phase)
        holds(f"the jump draws the legs up by itself: the crouch key adds nothing to the {phase}",
              all(near(a[k], b[k]) for k in ("feet", "velocity", "eye_height"))
              and a["crouched"] and b["crouched"] and not a["grounded"] and not b["grounded"], b["feet"])
    unduck, descend = p("air-unduck"), p("ordinary-descend")
    holds("letting go of the crouch key in the air changes nothing either",
          all(near(unduck[k], descend[k]) for k in ("feet", "velocity", "eye_height")))
    for label in ("ordinary-landed", "crouch-landed", "bench-final"):
        holds(f"{label} on the same bench", p(label)["grounded"] and near(p(label)["feet"][2], ground["feet"][2])
              and near(p(label)["velocity"][2], 0.))
    holds("pause freezes the whole player state",
          p("pause-moving") == p("paused-before") == p("paused-held") and not s["pause-moving"]["paused"]
          and s["paused-before"]["paused"] and s["paused-held"]["paused"])
    holds("resume advances one fixed tick", p("resumed-held")["ticks"] == p("paused-held")["ticks"] + 1
          and not s["resumed-held"]["paused"])
    landed, released, rearmed = p("held-landed"), p("released-on-ground"), p("rearmed-first")
    holds("a held jump lands without jumping again", landed["grounded"]
          and near(landed["feet"][2], ground["feet"][2]) and near(landed["velocity"][2], 0.))
    holds("releasing keeps the ground", released["grounded"] and near(released["feet"], landed["feet"]))
    holds("the next press jumps like the first", not rearmed["grounded"]
          and rearmed["ticks"] == released["ticks"] + 1 and near(rearmed["velocity"], ordinary["velocity"])
          and near(rearmed["feet"], ordinary["feet"]))
    holds("and keeps rising", p("rearmed-rise")["feet"][2] > rearmed["feet"][2])
    holds("the final state holds, paused", sim["paused"] and s["done"]["paused"] and sim["player"] == p("done"))
    holds("the camera is at the player's eye", near(run.report["render"]["camera_source"], sim["eye"])
          and near(sim["eye"][2], eye("done")))
    textures = run.report["textures"]
    holds("decoded textures within their budget",
          0 < textures["decoded_base_bytes"] <= textures["decoded_base_budget"])


def check_spawn_at():
    """The debug coordinate command accepts model and NPC spawn requests in world space."""
    script = REPO / "test-inputs/bevy-spawn-at.json"
    run = game("spawn_at", "--map", "d1_trainstation_02", "--movement-script", str(script),
               "--timescale", timescale())
    check_report(run, json.loads(script.read_text(encoding="utf-8")), "d1_trainstation_02")
    game_report = run.sample("complete")["gameplay"]
    props = {entry.get("name"): entry for entry in game_report["npc_spawns"] if "prop" in entry}
    expect("only cheat-enabled model spawns", set(props), {"coordinate_battery", "coordinate_crate"})
    for name, origin in {
        "coordinate_battery": [-4300, 150, -57], "coordinate_crate": [-4350, 100, -36],
    }.items():
        expect(f"{name} initial position", props[name]["origin"], origin)
        holds(f"{name} got an owned draw and body", props[name]["draws"] > 0 and props[name]["mass"] > 0)
    npc, = (e for e in game_report["npc_spawns"] if e.get("request", {}).get("name") == "coordinate_rebel")
    holds("remote rebel spawned", npc["entity"] is not None)
    expect("remote rebel initial position", npc["placement"]["origin"], [-4300, 200, -57])
    expect("remote rebel equipment", npc["request"]["equipment"], "weapon_smg1")


def check_debug_objectives():
    """A debug objectives plan runs its graph to the end and stamps its timeline in the report."""
    script = REPO / "test-inputs/bevy-debug-objectives.json"
    run = game("debug_objectives", "--map", "d1_trainstation_02", "--movement-script", str(script))
    check_report(run, json.loads(script.read_text(encoding="utf-8")), "d1_trainstation_02")
    objectives = run.report["render"]["simulation"]["debug_objectives"]
    expect("objectives finish reason", objectives["finish_reason"], "completed")
    expect("objective outcomes", {t["id"]: t["state"] for t in objectives["tasks"]},
           {"walk": "completed", "loadout": "completed", "light": "completed", "bonus": "dropped",
            "fire": "completed", "hold": "completed", "late": "timed_out"})
    expect("objective groups", {g["id"]: g["state"] for g in objectives["groups"]}, {"kit": "completed"})
    entries = objectives["timeline"]["entries"]
    expect("timeline bounds", (entries[0]["event"], entries[-1]["event"]), ("start", "finish"))
    holds("every transition is stamped", all(
        e["unix_seconds"] > 0 and e["frame"] > 0 and e["session_s"] >= e["active_s"] for e in entries))
    output = run.console()["output"]
    holds("on_start and on_complete lines ran",
          any("objectives walk started" in line for line in output)
          and any("objectives walk done" in line for line in output))
    holds("status printed the plan and its steps", any(line.startswith("objectives: Replay smoke · ") for line in output)
          and any(line.startswith("1. walk — Walk to the marker: done") for line in output)
          and any(line.startswith("     - bonus — Break 99 crates (optional): dropped") for line in output))


def check_objectives_rerun():
    """Loading cfg/manhack_trilogy.json again after its plan finished: reloading the map clears
    the old session (and its card), and the standalone plan loads and starts a fresh session."""
    script = REPO / "test-inputs/bevy-objectives-rerun.json"
    run = game("objectives_rerun", "--map", "d1_trainstation_02", "--movement-script", str(script),
               "--timescale", timescale())
    check_report(run, json.loads(script.read_text(encoding="utf-8")), "d1_trainstation_02")
    output = run.console()["output"]
    holds("the first plan was stopped", any("stopped by command" in line for line in output))
    holds("unloading the map cleared the finished plan",
          any(line == "objectives: cleared (the map was unloaded)" for line in output))
    holds("no plan load failed", not any("could not load" in line for line in output))
    objectives = run.report["render"]["simulation"]["debug_objectives"]
    expect("the rerun's plan is running", (objectives["phase"], objectives["finish_reason"]),
           ("running", None))
    expect("the rerun's tasks start over", sum(t["state"] == "completed" for t in objectives["tasks"]), 0)


def manhack_timing(run: Run) -> str:
    """Keep the objective clock and the sampled scene clock separate across the map reload."""
    render = run.report["render"]
    objectives = render["simulation"].get("debug_objectives") or {}
    entries = (objectives.get("timeline") or {}).get("entries") or []
    samples = run.samples()

    def stamp(counter, seconds):
        elapsed = f"{seconds:.3f}" if isinstance(seconds, (int, float)) else "?"
        return f"{counter}/{elapsed}"

    def sample(label):
        row = samples.get(label, {})
        return f"{label}={stamp(row.get('host_tick', '?'), (row.get('gameplay') or {}).get('time'))}"

    wanted = {("trash_talk", "unlock"), ("lure", "complete"), ("defeat", "complete")}
    events = [f"{e['id']}.{e['event']}={stamp(e.get('frame', '?'), e.get('active_s'))}" for e in entries
              if (e.get("id"), e.get("event")) in wanted]
    labels = ("ready", "cleared", "rebel_engagement", "finale")
    return (f"render frames={render.get('frames', '?')}, objective frame/active_s: {' '.join(events) or '?'}\n"
            f"sample host_tick/scene_s: {' '.join(map(sample, labels))}")


def check_manhack_hover(cleared: dict) -> None:
    fallback = [e for e in cleared["npc_spawns"] if e.get("request", {}).get("name") == "mh_trash_fallback"]
    expect("two fallback manhacks spawned when Trash Talk opened", len(fallback), 2)
    actors = cleared["ai"]["actors"]
    details, hovering = [], []
    for spawn in fallback:
        entity = spawn.get("entity")
        actor = actors.get(str(entity)) or {}
        npc = actor.get("npc") or {}
        start = (spawn.get("placement") or {}).get("origin") or []
        now = actor.get("origin") or []
        distance = math.dist(start, [-3706, -916, 84]) if len(start) == 3 else None
        measured = distance is not None and len(now) == 3
        hovering.append(npc.get("activity") == "ACT_FLY" and measured
                        and now[2] > start[2] + 10 and distance > 140)
        rise = f"{now[2] - start[2]:.2f}" if measured else "?"
        bin_distance = f"{distance:.2f}" if distance is not None else "?"
        details.append(f"{entity} {npc.get('schedule')} {npc.get('activity')} rise={rise} bin={bin_distance}")
    holds("both fallback manhacks have room to hover away from the bin",
          all(hovering), ", ".join(details))


def check_manhack_seats(squad: list, engagement: dict, finale: dict) -> dict:
    played = {animation["entity"]: animation for animation in finale["animations"]}
    ready, seated, hints, details = [], [], set(), []
    for rebel in squad:
        actor = finale["ai"]["actors"].get(str(rebel)) or {}
        humanoid = (actor.get("class") or {}).get("Humanoid") or {}
        busy = humanoid.get("actbusy") or {}
        hint = (busy.get("hint") or {}).get("entity")
        clip = played.get(rebel, {})
        start = (engagement["actors"].get(str(rebel)) or {}).get("origin") or []
        origin = actor.get("origin") or []
        moved = math.dist(origin, start) if len(origin) == len(start) == 3 else None
        ready.append(actor.get("weapon", "?") is None and busy.get("enabled"))
        hints.add(hint)
        seated.append(busy.get("busy") and hint is not None and clip.get("clip_loaded") and clip.get("origin")
                      and (clip.get("animation") or "").lower().startswith("d1_t02_plaza_sit")
                      and moved is not None and moved > 24)
        distance = f"{moved:.1f}" if moved is not None else "?"
        details.append(f"{rebel} {(actor.get('npc') or {}).get('schedule')} weapon={actor.get('weapon', '?')} "
                       f"enabled={busy.get('enabled')} busy={busy.get('busy')} "
                       f"hint={hint} forced={busy.get('forced')} forced_hint={busy.get('forced_hint')} moved={distance} "
                       f"clip={clip.get('animation')} loaded={clip.get('clip_loaded')}")
    detail = ", ".join(details)
    holds("the rebels put away their weapons and get act-busy goals", all(ready), squad if all(ready) else detail)
    holds("both rebels walk to distinct authored seats and play the sitting sequence",
          all(seated) and len(hints) == 2, detail)
    return {rebel: played[rebel]["origin"] for rebel in squad}


def check_test_manhacks():
    """objectives load cfg/manhack_trilogy.json reloads d1_trainstation_02, arms once loaded,
    sets up the player (mortal, suit, crowbar, .357 6+6, full armor) and 10 manhacks in on_start,
    awards reserve SMG ammo alongside the SMG, and strips weapons/ammo/suit + restores invulnerability on completion."""
    script = REPO / "test-inputs/bevy-test-manhacks.json"
    # Objectives dispatch commands across frames. At 16x the same package gave the
    # actors 96 or 129 ticks before the hover check, with different outcomes.
    speed = timescale(default="8")
    print(f"test_manhacks timescale={speed}")
    run = game("test_manhacks", "--map", "d1_trainstation_02", "--movement-script", str(script),
               "--timescale", speed)
    check_report(run, json.loads(script.read_text(encoding="utf-8")), "d1_trainstation_02")
    print(manhack_timing(run))
    output = run.console()["output"]
    holds("manhack_trilogy loaded and armed without console errors",
          any(line.startswith("objectives: The Manhack Trilogy · ") for line in output)
          and not any(line.startswith(("give: ", "global_set: "))
                      or "could not load" in line
                      or "did not load" in line
                      for line in output),
          output)
    ready = run.sample("ready")["gameplay"]
    expect("player is mortal while the trilogy is active",
           ready["globals"]["table"].get("gordon_invulnerable", [None])[0], "Off")
    manhacks = [e for e in ready["npc_spawns"] if e.get("request", {}).get("classname") == "npc_manhack"]
    expect("ten manhacks spawned", len(manhacks), 10)
    holds("all ten manhacks got entities", all(e.get("entity") is not None for e in manhacks), manhacks)
    inv = ready["inventory"]
    expect("player has suit", inv["suit"], True)
    expect("player owns crowbar and .357", sorted(inv["owned"]), ["weapon_357", "weapon_crowbar"])
    expect(".357 loaded clip", inv["owned"]["weapon_357"], 6)
    expect(".357 reserve ammo", inv["reserve_ammo"].get("357", 0), 6)
    expect("fresh-map health and seven batteries of armor", (inv["health"], inv["armor"]), (100.0, 100.0))
    holds("status printed the revolver and crowbar tasks",
          any("revolver — Kill 5 manhacks with the .357" in line for line in output)
          and any("crowbar — Kill a manhack with the crowbar" in line for line in output),
          output)
    cleared = run.sample("cleared")["gameplay"]
    check_manhack_hover(cleared)
    objectives = run.report["render"]["simulation"]["debug_objectives"]
    states = {t["id"]: t["state"] for t in objectives["tasks"]}
    # Commanded NPC damage clears the courtyard and spawns the gibs: "all" completes and the
    # optional crowbar task is dropped. Skipping the gib delivery leaves cleanup unstarted.
    # The replay stages the boss in the plaza before and after it weakens; the lure comes
    # first, then the defeat, credited to the first of its ways that holds.
    expect("the rebels close the finale", states,
           {"revolver": "timed_out", "crowbar": "dropped", "all": "completed", "trash": "skipped",
            "trash_cleanup": "dropped", "lure": "completed", "defeat": "completed"})
    expect("the rebels' way completed the defeat",
           next(t.get("case") for t in objectives["tasks"] if t["id"] == "defeat"), "rebels")
    holds("cleanup was never started after a skipped delivery",
          not any(e["id"] == "trash_cleanup" and e["event"] == "unlock"
                  for e in objectives["timeline"]["entries"]))
    finale = run.sample("finale")["gameplay"]
    by_class = lambda c: [e for e in finale["npc_spawns"] if e.get("request", {}).get("classname") == c]
    holds("the reborn manhack and a two-rebel squad spawned",
          len(by_class("npc_citizen") + by_class("npc_citizen_rebel")) == 2
          and any(e.get("request", {}).get("name") == "mh_boss" for e in by_class("npc_manhack")),
          [e.get("request") for e in finale["npc_spawns"][-6:]])
    ignored = run.sample("boss_no_target")["gameplay"]
    boss, = (spawn["entity"] for spawn in ignored["npc_spawns"]
             if spawn["request"].get("name") == "mh_boss")
    player_id = 2 * sys.maxsize + 1  # AI serializes the player as usize::MAX.
    ai = ignored["ai"]
    holds("the boss has a hostile player relationship but no alternate target under notarget",
          ai["ignore_player"] and [boss, player_id, "HT"] in ai["relationship_overrides"]
          and ai["actors"][str(boss)]["npc"]["enemy"] is None, ai["relationship_overrides"])
    chase = run.sample("boss_chase")["gameplay"]["ai"]
    expect("the boss acquires the visible player", chase["actors"][str(boss)]["npc"]["enemy"], player_id)
    engagement = run.sample("rebel_engagement")["gameplay"]["ai"]
    squad = [e["entity"] for e in finale["npc_spawns"]
             if (e["request"].get("name") or "").startswith("mh_squad")]
    # That they took him for an enemy shows in the kill credited to them above. When they do depends
    # on the speed of the replay: by "rebel_engagement" always at 8 times, seldom at 16.
    expect("two rebels came", len(squad), 2)
    holds("the boss died from the attributed rebel hit", (finale["npc_health"].get(str(boss)) or 0) <= 0,
          finale["npc_health"].get(str(boss)))
    check_manhack_rebel_departure(run, check_manhack_seats(squad, engagement, finale))
    holds("the finale's captions ran",
          all(any(line == f"caption: <clr:255,160,40>{text}" for line in output)
              for text in ("Two gibs, one manhack. Somehow, the manhack returned.", "The rebels know its weakness.",
                           "The Manhack Trilogy is complete.")),
          [line for line in output if line.startswith("caption:")])
    late = run.sample("complete")["gameplay"]
    spawned = [e for e in late["npc_spawns"] if e.get("request", {}).get("classname") == "npc_manhack"]
    holds("the timeout's punishment spawned three more manhacks",
          len(spawned) == 13 and any(line == "caption: <clr:255,160,40>Too slow: three more behind you." for line in output),
          len(spawned))
    holds("clearing the courtyard gave the SMG and reserve ammo",
          cleared["inventory"]["owned"].get("weapon_smg1") == 45
          and cleared["inventory"]["reserve_ammo"].get("SMG1", 0) >= 90
          and cleared["inventory"]["reserve_ammo"].get("SMG1_Grenade", 0) >= 1,
          cleared["inventory"])
    finale_inv = finale["inventory"]
    expect("finale strips weapons, active selection, ammo, suit, and armor",
           (finale_inv["owned"], finale_inv["active"], finale_inv["reserve_ammo"],
            finale_inv["pistol_ammo"], finale_inv["suit"], finale_inv["armor"]),
           ({}, "", {}, 0, False, 0.0))
    expect("finale restores player invulnerability",
           finale["globals"]["table"].get("gordon_invulnerable", [None])[0], "On")
    drop_wave = [e for e in cleared["npc_spawns"] if e.get("request", {}).get("name") == "mh_wave3"]
    holds("the dropped crowbar task called a second wave of five",
          len(drop_wave) == 5 and any(line.startswith("caption: <clr:255,160,40>No crowbar kill") for line in output),
          len(drop_wave))


def check_manhack_rebel_departure(run: Run, seats: dict) -> None:
    """Each leaves its bench on foot and is gone at the end, last seen at an exit. They get up at
    random times, so one may have left before the first look: then only its end is seen."""
    def exit_of(sample: dict, rebel: int) -> list | None:
        """The exit it is on its way to. It gives the exit back when it goes."""
        hint = sample["ai"]["actors"][str(rebel)]["class"]["Humanoid"]["actbusy"]["hint"]
        return hint["origin"] if hint is not None and hint["exit"] else None

    walking, exits = set(), []
    for label in ("walking_early", "walking", "walking_late"):
        sample = run.sample(label)["gameplay"]
        exits += [place for rebel in seats if (place := exit_of(sample, rebel))]
        walking |= {a["entity"] for a in sample["animations"]
                    if a["entity"] in seats and a["clip_loaded"] and "walk" in a["animation"]
                    and exit_of(sample, a["entity"]) and math.dist(a["origin"], seats[a["entity"]]) > 100}
    holds("a rebel is seen walking from its bench toward an authored exit", walking, sorted(walking))
    end = run.sample("departed")["gameplay"]
    visible = {animation["entity"] for animation in end["animations"]}
    departed = {rebel for rebel in seats if rebel not in visible
                and any(math.dist(end["ai"]["actors"][str(rebel)]["origin"], place) < 64 for place in exits)}
    holds("both rebels leave the map through the citizen goal",
          departed == set(seats), sorted(departed))


def check_supply_physics():
    """Loose pickups fall on their authored bodies and collecting one disables its collider."""
    script = REPO / "test-inputs/bevy-supply-physics.json"
    run = game("supply_physics", "--map", "d1_trainstation_02", "--movement-script", str(script),
               "--timescale", timescale())
    check_report(run, json.loads(script.read_text(encoding="utf-8")), "d1_trainstation_02")
    settled = run.sample("settled")["gameplay"]
    spawns = {entry["class"]: entry for entry in settled["npc_spawns"] if "class" in entry}
    expect("four supply classes spawned", sorted(spawns),
           ["item_ammo_ar2", "item_battery", "item_healthkit", "weapon_ar2"])
    bodies = {e["entity"]: e for e in settled["entities"]}
    for name, spawned in spawns.items():
        body = bodies[spawned["entity"]]
        holds(f"{name} has a movable body and fell",
              body["body"][0] > 0 and body["body"][2]
              and body["origin"][2] < spawned["origin"][2] - 2, body)
    expect("E carries the loose first-aid kit", run.sample("carried")["gameplay"]["carrying"], True)
    expect("E drops it again", run.sample("released")["gameplay"]["carrying"], False)
    collected = run.sample("collected")["gameplay"]
    battery = next(e for e in collected["entities"] if e["name"] == "supply_test_battery")
    expect("battery gives 15 suit power", collected["inventory"]["armor"], 15)
    expect("battery removed from gameplay", (battery["visible"], battery["killed"]), (False, True))
    expect("collected battery cannot collide", battery["body"][2], False)


def check_entities_weapons(run: Run) -> None:
    """Station doors block and open, E uses both leaves, pistol / SMG grenade / AR2 ball ammo."""
    s = run.samples()
    g = lambda label: s[label]["gameplay"]
    door = lambda label: s[label]["ray_entity"] in (350, 351)
    holds("closed doors stop walking", s["closed-blocks"]["player"]["feet"][0] < -3199)
    holds("a closed door blocks the weapon ray", door("closed-blocks"))
    holds("the open doorway can be crossed", s["open-passed"]["player"]["feet"][0] > -3199)
    expect("opening completes both leaves", g("open-passed")["io"]["door_completions"], 2)
    holds("the reclosed door blocks the ray", door("reclosed"))
    # A used prop door starts to move when its handle has turned, 14 ticks after the use.
    expect("E opens both linked leaves", g("pistol-pending")["io"]["door_completions"], 6)
    holds("a selection leaves the active weapon in place", g("pistol-pending")["pending"] == "weapon_pistol"
          and g("pistol-pending")["inventory"]["active"] == "weapon_crowbar")
    holds("the pistol fires once and spends one round", g("pistol-fired")["inventory"]["shots"] == 1
          and g("pistol-fired")["inventory"]["owned"]["weapon_pistol"] == 17)
    holds("the SMG launches a grenade and spends secondary ammo",
          g("smg-secondary")["projectiles"]["diagnostics"]["grenades_spawned"] == 1
          and g("smg-secondary")["inventory"]["reserve_ammo"]["SMG1_Grenade"] == 2)
    holds("the AR2 charge does not launch at once",
          g("ar2-charge")["projectiles"]["diagnostics"]["balls_spawned"] == 0
          and g("ar2-charge")["inventory"]["reserve_ammo"]["AR2AltFire"] == 3)
    holds("the delayed AR2 launch spends one secondary round",
          g("ar2-launched")["projectiles"]["diagnostics"]["balls_spawned"] == 1
          and g("ar2-launched")["inventory"]["reserve_ammo"]["AR2AltFire"] == 2)
    holds("entity meshes drawn", run.report["render"]["presentation"]["owned_meshes"] > 0)


def rotate(q, p):
    x, y, z, w = q
    px, py, pz = p
    t = (2 * (y * pz - z * py), 2 * (z * px - x * pz), 2 * (x * py - y * px))
    return (px + w * t[0] + y * t[2] - z * t[1], py + w * t[1] + z * t[0] - x * t[2],
            pz + w * t[2] + x * t[1] - y * t[0])


def doors_swing_away(run: Run, prefix: str, before: int) -> None:
    """Both leaves open away from the player from each side, after `before` completed moves."""
    s = run.samples()
    for label, side, count in ((f"{prefix}inside-open", -1, before + 2), (f"{prefix}outside-open", 1, before + 6)):
        expect(f"{label} completions", s[label]["gameplay"]["io"]["door_completions"], count)
        leaves = [e for e in s[label]["gameplay"]["entities"] if e["entity"] in (350, 351)]
        holds(f"{label}: both leaves swing away from the opener", len(leaves) == 2
              and all(rotate(e["rotation"], [0, 47, 0])[0] * side < -46 for e in leaves))
    closed = s[f"{prefix}closed"]
    expect(f"{prefix}closed completions", closed["gameplay"]["io"]["door_completions"], before + 4)
    holds(f"{prefix}closed: the door blocks the ray", closed["ray_entity"] in (350, 351))


def gib_counts(run: Run) -> list[tuple[str, int, int]]:
    """Each sample's (label, spawned, removed) gib counters, in fixture order."""
    return [(s.get("label"), s["gameplay"]["gibs"]["spawned"], s["gameplay"]["gibs"]["removed"])
            for s in run.report["render"]["simulation"]["samples"]]


def gibs_add_up(run: Run) -> None:
    """Every replay: gib counters only grow, and no more gibs go than came."""
    counts = gib_counts(run)
    pairs = list(zip(counts, counts[1:]))
    holds("gib counters never fall", all(b[1] >= a[1] and b[2] >= a[2] for a, b in pairs),
          [(a, b) for a, b in pairs if b[1] < a[1] or b[2] < a[2]])
    holds("never more gibs removed than spawned", all(r <= s for _, s, r in counts))


def view_cosine(eye: list, yaw: float, point: list) -> float:
    """The 2D cosine between a view at `yaw` (degrees) from `eye` and `point`, as FInViewCone
    measures it (the player's view cone is cosine 0.766)."""
    dx, dy = point[0] - eye[0], point[1] - eye[1]
    length = math.hypot(dx, dy) or 1.
    return (dx * math.cos(math.radians(yaw)) + dy * math.sin(math.radians(yaw))) / length


def check_pallet_gibs_fade(run: Run) -> None:
    """A thrown pallet's gibs are debris (SUB_StartFadeOut / SUB_FadeOut): they never vanish while
    the player looks at them, outlast their fade delay, and fade once out of view; one that lands
    in view stays. Where gibs land varies between runs, so each rule allows for that."""
    counts = gib_counts(run)
    labels = [label for label, _, _ in counts]
    away = labels.index("away")  # the camera turns away from the gibs at tick 100
    spawned = {s for _, s, _ in counts if s}
    expect("the pallet breaks into one stable set of gibs", spawned, {7})
    holds("no gib vanishes while in view", all(r == 0 for _, _, r in counts[:away + 1]))
    holds("no gib is gone 3 s after the break (fade delay and fade take longer)",
          dict((label, r) for label, _, r in counts)["s200"] == 0)
    steps = json.loads((REPO / "test-inputs" / "bevy-pallet-gibs-fade.json").read_text(encoding="utf-8"))
    eye = next(s["eye"] for s in steps if "eye" in s)
    yaw = [s["yaw"] for s in steps if "yaw" in s][-1]
    last = run.report["render"]["simulation"]["samples"][-1]["gameplay"]["gibs"]["active"]
    # Gib origins stand in for their centers: below cosine 0.6 a gib is clearly out of view.
    lingering = [g["id"] for g in last if view_cosine(eye, yaw, g["position"]) < 0.6]
    holds("every gib out of view is gone by the end (debris never piles up)", not lingering, lingering)


def check_bottle_breaks(run: Run) -> None:
    """One pistol shot breaks the bottle it is aimed at, and the second goes into the shelf. The
    pieces fly among three more bottles, and which of those they break differs between builds."""
    samples = run.samples()
    broken = {label: {e["entity"] for e in s["gameplay"]["entities"] if e["killed"]} for label, s in samples.items()}
    before, shot = broken["look"], broken["shot1"]
    expect("the first shot breaks the bottle aimed at", shot - before, {samples["look"]["ray_entity"]})
    expect("the second shot breaks nothing", broken["later"], broken["after1"])
    holds("its pieces break at most the bottles beside it", len(broken["later"] - before) <= 4)
    made = samples["later"]["gameplay"]["gibs"]["spawned"]
    expect("every broken bottle leaves three pieces", made, 3 * len(broken["later"] - before))


def check_door_inputs(run: Run) -> None:
    """Linked doors open away from the player and close again, by OpenAwayFrom and then by hand."""
    doors_swing_away(run, "", 0)
    doors_swing_away(run, "use-", 8)
    unsupported = run.report["render"]["simulation"]["gameplay"]["io"]["unsupported"]
    holds("OpenAwayFrom is implemented", not any("openawayfrom" in k.lower() for k in unsupported))


def check_luggage_shove(run: Run) -> None:
    """d1_trainstation_01's luggage cart (a fixture after PR #5's): the player crosses the platform
    triggers and looks at the citizen; ai_script_conditions starts the shove, both suitcase pushes
    fire, the scene completes and the citizen steps back to luggage_stepaway; the scene's
    OnCompletion then forces him onto luggage_guy_lean in the breakroom, and he walks off toward it
    (the hint's own graph node links only small hulls: the route ends at the next node)."""
    def scene(label: str) -> dict:
        game = run.sample(label)["gameplay"]
        return next(s for s in game["choreography"] if s["targetname"] == "luggage_shove_scene")

    holds("the shove is playing", scene("shove")["active"])
    end = scene("finish")
    holds("the shove completes", not end["active"] and not end["completed_early"])
    game = run.sample("finish")["gameplay"]
    expect("both suitcase pushes", game["phys_explosions"]["pushes"], 2)
    def citizen(label: str) -> list:
        animations = run.sample(label)["gameplay"]["animations"]
        return next(a for a in animations if a.get("targetname") == "luggage_citizen")["origin"]

    def distance(a, b) -> float:
        return sum((p - q) ** 2 for p, q in zip(a[:2], b)) ** 0.5

    step_away, bench = (-4008.45, -1766.59), (-5297.0, -598.0)
    off = distance(citizen("stepped"), step_away)
    holds("the citizen stepped back to luggage_stepaway", off <= 48, f"{off:.1f} units away")
    closer = distance(step_away, bench) - distance(citizen("finish"), bench)
    holds("he walks off toward luggage_guy_lean", closer >= 40, f"{closer:.1f} units closer")


def check_airboat(run: Run) -> None:
    """d1_canals_06 from its start: the player walks to the boat a new game makes, +USE puts him into
    it, the fan brings it over the water to the vehicle script's 34 mph (598 units/s), he brakes with
    it and gets out beside the boat."""
    def ride(label: str) -> dict | None:
        return run.sample(label)["gameplay"].get("vehicle")

    supplies = run.sample("at-the-boat")["gameplay"]["inventory"]
    holds("the map's resupplies gave him armor and at least two boxes of SMG rounds",
          supplies["armor"] == 30 and supplies["reserve_ammo"].get("SMG1", 0) >= 90, supplies)
    expect("nobody drives at first", ride("at-the-boat"), None)
    seated, fast, braked = ride("seated"), ride("fast"), ride("braked")
    holds("he sits in the boat and has the controls", bool(seated) and seated["drives"], seated)
    holds("full throttle reaches the top speed", bool(fast) and 570 <= fast["speed"] <= 640, fast)
    way = sum((a - b) ** 2 for a, b in zip(fast["origin"], seated["origin"])) ** 0.5
    holds("it went over the water", way >= 1000, f"{way:.0f} units")
    holds("the fan brakes it", bool(braked) and abs(braked["speed"]) < 176, braked)
    expect("he is out of it", ride("out"), None)
    feet = run.sample("out")["player"]["feet"]
    off = sum((a - b) ** 2 for a, b in zip(feet[:2], braked["origin"])) ** 0.5
    holds("he stands or swims beside it", off <= 250, f"{off:.0f} units away")


def check_pen_barney_leads(run: Run) -> None:
    """d1_trainstation_01's pen: Barney opens barney_door_1, and security_pen_01 waits for his walks
    to mark_barney_01 and mark_barney_02. The second mark hangs 16 units over the doorway's floor;
    once he is there the scene turns on barney_lead_trigger_1 and pauses itself for the player."""
    def scene(label: str) -> dict:
        game = run.sample(label)["gameplay"]
        return next(s for s in game["choreography"] if s["targetname"] == "security_pen_01")

    holds("the pen scene plays", scene("at-the-door")["active"], scene("at-the-door"))
    end = scene("leads")
    holds("the scene goes on past Barney's walks to its own pause",
          end["elapsed"] >= 3.58 and end["pause_reason"] == "input", end)
    animations = run.sample("leads")["gameplay"]["animations"]
    barney = next(a for a in animations if a.get("targetname") == "barney")["origin"]
    off = ((barney[0] + 4030) ** 2 + (barney[1] + 520) ** 2) ** 0.5
    holds("Barney stands on mark_barney_02", off <= 1, f"{off:.1f} units away")


def check_led_away(run: Run) -> None:
    """d1_trainstation_01's baggage hall: a cop leads customs_takeaway_citizen away through a door.
    The two set out side by side, and the citizen turns round the post beside the door, 2.2 s from his
    first step; he once stepped aside before the open door and stayed there."""
    animations = run.sample("through")["gameplay"]["animations"]
    x, y, _ = next(a for a in animations if a.get("targetname") == "customs_takeaway_citizen")["origin"]
    holds("the citizen is through the door behind the cop", x > -4070 and -545 < y < -505, (x, y))


def frozen_final(run: Run) -> None:
    sim = run.report["render"]["simulation"]
    holds("ends paused on the last sample", sim["paused"]
          and sim["gameplay"]["time"] == sim["samples"][-1]["gameplay"]["time"])


def seen(run: Run, label: str, shot: str = "") -> tuple[dict, dict]:
    """The gameplay state at a label and the effects of its picture (without one: of the end)."""
    presentation = run.shown(shot) if shot else run.report["render"]["presentation"]
    return run.sample(label)["gameplay"], presentation["effects"]


def check_effect_grenade(run: Run) -> None:
    """One SMG grenade: drawn in flight, its fire and both clouds, then only smoke and embers."""
    frozen_final(run)
    g, p = seen(run, "grenade-flight", "flight")
    holds("the live grenade is drawn", p["grenade_draws"] == p["observed_grenades"] == 1)
    launched = run.sample("grenade-launched")["gameplay"]["projectiles"]["active"]
    holds("one grenade, one 15 ms step out", len(launched) == 1 and launched[0]["position"][0] == -3245, launched)
    expect("SMG grenades left", g["inventory"]["reserve_ammo"]["SMG1_Grenade"], 2)
    g, p = seen(run, "clouds", "clouds")
    holds("the grenade detonated", g["projectiles"]["diagnostics"]["grenade_detonations"] == 1
          and not g["projectiles"]["active"])
    # At least the two clouds: sprite_draws also counts the explosion's particles.
    holds("both explosion clouds drawn", p["sprite_draws"] >= 2 and p["effect_frames"] > 0
          and g["projectiles"]["effects"][0]["kind"] == "GrenadeExplosion", p["sprite_draws"])
    for label, shot in (("fire", "fire"), ("smoke-embers-frozen", "")):
        g, p = seen(run, label, shot)
        e = particles(p, label)
        holds(f"{label}: one grenade detonation", e["events"] == 1)
        emitted, live = e["emitted"], e["live"]
        holds(f"{label}: smoke, ember, fire and debris counts", emitted["Smoke"] == 44 and emitted["Ember"] == 16
              and 40 <= emitted["Fire"] <= 48 and 16 <= emitted["Debris"] <= 32, emitted)
        if shot:
            holds("fire still burning", live.get("Fire", 0) > 0, live)
        else:
            holds("fire out, smoke and embers live", live.get("Fire", 0) == 0
                  and live.get("Smoke", 0) > 0 and live.get("Ember", 0) == 16, live)


def particles(effects: dict, label: str) -> dict:
    holds(f"{label}: every particle drawn", effects["missing_particle_draws"] == 0
          and effects["particle_emitters"]["capacity_rejections"] == 0)
    holds(f"{label}: quads presented", effects["sprite_draws"] > 0)
    return effects["particle_emitters"]


def check_effect_ball(run: Run) -> None:
    """One combine ball: its body and halo in flight, then the rings and sparks of its end."""
    frozen_final(run)
    g, p = seen(run, "ball-travel", "travel")
    # sprite_draws counts drawn quads, which also include particles (2 to 10 here).
    # pooled_quads is the most drawn at once: the ball's 10 and beam pieces (the plaza
    # scanner's, in view for part of this run, and lit point_spotlights: every one until the
    # PVS set's first refresh, then those in the PVS; a beam drops pieces past its fade).
    holds("the flying ball draws its body and halo", p["sprite_draws"] >= 2 and p["pooled_quads"] >= 10,
          (p["sprite_draws"], p["pooled_quads"]))
    holds("the AR2 launches after the charge and spends one", g["projectiles"]["diagnostics"]["balls_spawned"] == 1
          and g["inventory"]["reserve_ammo"]["AR2AltFire"] == 2)
    g, p = seen(run, "ball-expired-rings")
    e, projectiles = particles(p, "expired"), g["projectiles"]
    holds("the ball expired", not projectiles["active"]
          and any(x["kind"] == "BallExplosion" for x in projectiles["effects"]))
    holds("both timed rings and sparks", e["rings_emitted"] == e["rings_live"] == 2
          and e["live"]["Spark"] > 0 and e["live"]["Glow"] > 0)
    ids = [x["id"] for x in projectiles["effects"]]
    holds("unique effect ids", len(ids) == len(set(ids)))


def check_effect_decal_door(run: Run) -> None:
    """One bullet mark on a door leaf, which it keeps while both leaves open."""
    frozen_final(run)
    for label, shot, opened in (("decal-frozen", "closed", 0), ("decal-door-open", "", 2)):
        g, p = seen(run, label, shot)
        impacts = g["impacts"]
        holds(f"{label}: one clipped, drawn impact mark", impacts["created"] == impacts["active"] == p["decal_draws"]
              == p["observed_decals"] == 1 and impacts["unclippable"] == 0)
        holds(f"{label}: one pistol round spent", g["inventory"]["shots"] == 1
              and g["inventory"]["owned"]["weapon_pistol"] == 17)
        holds(f"{label}: no impact mark is missing", not impacts["errors"], impacts["errors"])
        expect(f"{label}: opened leaves", g["io"].get("door_completions", 0), opened)


def check_attention(run: Run) -> None:
    """Barney's LOOKAT interests in security_02: pause, UI freeze, overlap, cancel and tail."""
    s = run.samples()
    targets = lambda label: s[label]["gameplay"]["look_targets"].get("798", [])
    scene = lambda label: next(x for x in s[label]["gameplay"]["choreography"] if x["entity"] == 662)
    holds("security_02 runs", scene("scene-paused")["active"] or scene("scene-held")["active"],
          scene("scene-held"))
    holds("only the tested scene gives Barney interests",
          all(x["scene"] == 662 for v in s.values() for x in v["gameplay"]["look_targets"].get("798", [])))
    holds("a scene pause holds its clock", scene("scene-paused")["elapsed"] == scene("scene-held")["elapsed"]
          and scene("scene-held")["pause"])
    holds("the interests keep refreshing meanwhile", targets("scene-held")[0]["start"] > targets("scene-paused")[0]["start"]
          and targets("scene-held")[0]["importance"] == targets("scene-paused")[0]["importance"])
    overlap = targets("player-monitor-overlap")
    holds("an overlap selects the player after the monitor", [x["target"] for x in overlap] == [{"Entity": 183}, "Player"])
    holds("not the largest head importance", overlap[-1]["importance"] < overlap[0]["importance"])
    holds("the UI freezes scene and interest clocks", s["ui-paused"]["gameplay"]["time"] == s["ui-held"]["gameplay"]["time"]
          and targets("ui-paused") == targets("ui-held"))
    holds("resuming advances the interest clock", targets("ui-resumed")[-1]["start"] > targets("ui-held")[-1]["start"])
    holds("self interest supersedes the monitor", targets("self-interest")[-1]["target"] == {"Entity": 798})
    holds("cancel stops the scene, keeps the tail", not scene("cancel-retains-tail")["active"]
          and targets("cancel-retains-tail") and targets("cancel-retains-tail") == targets("cancel-request"))
    holds("the tail expires within 0.1 s", not targets("cancel-expired") and not targets("attention-final"))


# ---- expected outcomes ----
# Each labelled sample's gameplay outcome (I/O counters, inventory, scenes, projectiles, gibs,
# impacts, the player's feet and state, console mode, the forward ray) is compared with
# test-inputs/expected/<fixture>.json. Any change is reported: a regression to fix, or an
# intended change to record with UPDATE_EXPECTED=1 (review the diff of the expected files).
EXPECTED = REPO / "test-inputs" / "expected"
# Fields that differ between two runs of the same build, by fixture (left out of the comparison).
# "field.counter" leaves out one counter of a field and keeps the rest.
UNSTABLE = {
    # One run of 28 gave two boxes of SMG rounds instead of three, probably because a resupply looks
    # for the player in the PVS of the last drawn frame (check_airboat asks for two). The boat's
    # number, which the ray gives, depends on what was made in play before it.
    "bevy-airboat": {"reserve", "ray"},
    # Where gibs land, and so when they fade and what the aim ray meets, varies between runs; the
    # gib rules are checked instead (check_pallet_gibs_fade, gibs_add_up).
    "bevy-monitors-kleiner-scene": {"gibs.removed"},
    "bevy-pallet-gibs-fade": {"hits", "ray", "gibs.removed"},
    # Its pieces break one, two or three of the bottles beside it (check_bottle_breaks).
    "bevy-pistol-breaks-bottle-skin4": {"hits", "kills", "gibs.spawned"},
    "bevy-pallet-launched-into-wall": {"hits", "ray"},
}
FEET_TOLERANCE = 1.0  # units
TIME_TOLERANCE = 1e-3  # seconds
# Counted over the whole map, so every entity that starts to work moves them: they are only asked
# to stay within two events or a fifth, and never to vanish. Every other counter stays exact.
MAP_WIDE = {"inputs_delivered", "outputs_fired", "scenes_loaded", "scene_events_started"}
# Fixtures whose subject is a field that is compared loosely elsewhere.
EXACT = {
    **{name: {"io"} for name in ("bevy-door-inputs", "bevy-glass",
                                 "bevy-tictactoe-use-spins-block", "bevy-use-deny")},
    **{name: {"gesture_layers"} for name in ("bevy-security-scene", "bevy-gestures-timeline")},
}


def same_outcome(key: str, a, b) -> bool:
    """Whether the value `b` of an outcome field means the same to the check as the expected `a`."""
    if a == b:
        return True
    if key == "io":
        return a.keys() == b.keys() and all(
            near(n, b[k], max(2, 0.2 * n) if k in MAP_WIDE else 0) for k, n in a.items())
    if key == "gesture_layers":  # Everyone on the map counts, each on their own random clock.
        return bool(a) == bool(b)
    return key == "feet" and near(a, b, FEET_TOLERANCE) or key == "time" and near(a, b, TIME_TOLERANCE)


def outcome(sample: dict) -> dict:
    g, player, inventory = sample["gameplay"], sample["player"], sample["gameplay"]["inventory"]
    diagnostics = dict(g["projectiles"]["diagnostics"])
    diagnostics.pop("occluded_blast_targets", None)  # varies between runs of the same build
    counters = lambda d: {k: v for k, v in d.items() if v}  # zero counters left out
    return {
        # prop_hits lists each hit's exact velocities; the counters below hold its outcome.
        "io": counters({k: v for k, v in g["io"].items() if k not in ("unsupported", "prop_hits")}),
        "owned": inventory["owned"], "reserve": inventory["reserve_ammo"], "active": inventory["active"],
        "pending": g["pending"], "shots": inventory["shots"], "bullets": inventory["bullets"],
        "hits": inventory["hits"], "kills": inventory["kills"], "health": inventory["health"],
        "armor": inventory["armor"], "suit": inventory.get("suit"),
        "scenes": sorted(c["targetname"] for c in g["choreography"] if c["active"]),
        "gesture_layers": len(g["gesture_layers"]),
        "look_targets": {k: len(v) for k, v in g["look_targets"].items()},
        "projectiles": counters(diagnostics), "projectiles_active": len(g["projectiles"]["active"]),
        "gibs": counters({k: g["gibs"][k] for k in ("spawned", "removed")}),
        "impacts": counters({k: g["impacts"][k] for k in ("created", "active", "studio_created", "unclippable")}),
        "carrying": g["carrying"], "feet": [round(x, 1) for x in player["feet"]],
        "grounded": player["grounded"], "crouched": player["crouched"], "player_ticks": player["ticks"],
        "time": round(g["time"], 4), "paused": sample["paused"], "mode": sample["console"]["mode"],
        "ray": sample["ray_entity"],
    }


def outcome_differences(want: dict, got: dict, unstable: set, exact: Iterable[str] = ()) -> list[str]:
    differences = []
    for label in sorted(want.keys() | got.keys()):
        if label not in got or label not in want:
            differences.append(f"{label}: {'missing' if label not in got else 'new label'}")
            continue
        for key in sorted(want[label].keys() | got[label].keys()):
            a, b = want[label].get(key), got[label].get(key)
            dropped = {u.split(".", 1)[1] for u in unstable if u.startswith(f"{key}.")}
            if dropped and isinstance(a, dict) and isinstance(b, dict):
                a, b = ({k: v for k, v in d.items() if k not in dropped} for d in (a, b))
            if key in unstable or a == b or key not in exact and same_outcome(key, a, b):
                continue
            differences.append(f"{label}.{key}: expected {a!r}, got {b!r}")
    return differences


def expected_text(outcomes: dict) -> str:
    """One line per label, so a diff shows which sample changed."""
    line = lambda label: f"{json.dumps(label)}: {json.dumps(outcomes[label], sort_keys=True, separators=(',', ':'))}"
    return "{\n" + ",\n".join(line(label) for label in outcomes) + "\n}\n"


def expected_file(fixture: str, system: str = SYSTEM) -> Path:
    """The outcomes a fixture must have: the platform's own where its processor's rounding takes a
    thrown or pushed body elsewhere, else the ones all platforms share (recorded on macOS)."""
    own = EXPECTED / system.lower() / f"{fixture}.json"
    return own if own.exists() else EXPECTED / f"{fixture}.json"


def check_outcomes(fixture: str, run: Run) -> None:
    got = {label: outcome(sample) for label, sample in run.samples().items()}
    path = expected_file(fixture)
    if os.environ.get("UPDATE_EXPECTED") == "1":
        EXPECTED.mkdir(exist_ok=True)
        path.write_text(expected_text(got), encoding="utf-8")
        print(f"recorded {path.relative_to(REPO)}")
        return
    holds("expected outcomes recorded", path.exists(), "record them with UPDATE_EXPECTED=1")
    differences = outcome_differences(json.loads(path.read_text(encoding="utf-8")), got,
                                      UNSTABLE.get(fixture, set()), EXACT.get(fixture, ()))
    for line in differences:
        print(f"  {line}")
    holds("outcomes as expected", not differences, f"{len(differences)} differences: {differences[:3]}")


def check_use_deny(run: Run) -> None:
    """A failed Use requests one denial per press, with no repeats in between."""
    for label, count in (("before", 0), ("denied", 1), ("quiet", 1), ("again", 2)):
        cues = run.sample(label)["gameplay"]["recent_sound_cues"]
        expect(f"denials at {label}", cues.count("HL2Player.UseDeny"), count)


def check_glass(run: Run) -> None:
    """A scripted Shatter opens the middle four panes of Station 04's scanner window."""
    windows = run.report["render"]["presentation"]["breakable_surfs"]
    expect("one window", len(windows), 1)
    window = windows[0]
    expect("pane grid", window["grid"], [4, 8])
    holds("window cracked", window["cracked"])
    expect("four panes missing", window["broken"], 4)


def check_passerby_progress(run: Run) -> None:
    """The two citizens on plaza exit routes keep walking, or finish their exit; the map makes the next one ten
    seconds after somebody left (OnNPCLeft), so one of the two may be missing between two labels."""
    labels = ("interrogation", "hall", "outside", "done")
    places = [{a["entity"]: a["origin"][:2] for a in run.sample(label)["gameplay"]["animations"]
               if a.get("targetname") == "citizen_passerby"} for label in labels]
    there = [2, *map(len, places), 0]
    previous = None
    for at, (label, positions) in enumerate(zip(labels, places), 1):
        holds(f"{label}: two passers-by, or one between two",
              there[at] == 2 or (there[at - 1:at + 2] == [2, 1, 2]), positions)
        if previous is not None:
            continuing = [k for k in positions if k in previous]
            replacements = [k for k in positions if k not in previous]
            holds(f"{label}: both passers-by advanced",
                  all(math.dist(previous[k], positions[k]) > 100 for k in continuing)
                  and all(k > max(previous)
                          and all(math.dist(prev, positions[k]) > 100 for prev in previous.values())
                          for k in replacements),
                  positions)
        previous = positions


def check_activity_idle(run: Run) -> None:
    """ACT_IDLE by input plays the idle of Kleiner's own model."""
    kleiner = lambda label: next(a for a in run.sample(label)["gameplay"]["animations"] if a["targetname"] == "kleiner")
    for label in ("resolved-activity", "frozen-idle"):
        a = kleiner(label)
        holds(f"{label}: an idle, loaded", "idle" in a["animation"].lower() and a["clip_loaded"], a)


def check_footsteps(run: Run) -> None:
    """The player's steps are heard on each walk, with the sound of the floor, and never before the first."""
    steps = lambda label: [c for c in run.sample(label)["gameplay"]["recent_sound_cues"]
                           if ".Step" in c and not c.startswith("NPC_")]
    holds("quiet before the first step", not steps("hall"), steps("hall"))
    for label in ("stop", "sprint-stop", "stand", "done"):
        holds(f"{label}: concrete underfoot", any(c.startswith("Concrete.Step") for c in steps(label)), steps(label))


def check_security_scene(run: Run) -> None:
    """The security scene once, seen by its six cameras: who gestures how, and where Barney looks."""
    for label, wanted in {
        "scene-1805": {"1029": {"hg_headback"}, "798": {"posture05", "gesture06np", "bg_accentfwd"}},
        "closeup-2100": {"732": {"kposture01", "kgesture04"}, "798": {"posture01", "gesture08"}},
        "closeup-2130": {"732": {"kposture01", "kgesture04"}, "798": {"posture01", "gesture08"}},
        "scene-2245": {"732": {"kposture01", "kgesture06", "kposture06"}, "798": {"posture01", "gesture08"}},
    }.items():
        g = run.sample(label)["gameplay"]
        for actor, sequences in wanted.items():
            got = {x["sequence"] for x in g["gesture_layers"].get(actor, [])}
            holds(f"{label}: {actor} gestures", got == sequences, got)
    turn = lambda label: run.sample(label)["gameplay"]["heads"]["798"][1]
    holds("Barney turns his head to the player and away", turn("scene-1805") > 40 and abs(turn("closeup-2100")) < 10
          and turn("scene-2245") < -10, [turn(x) for x in ("scene-1805", "closeup-2100", "scene-2245")])
    for time_ in ("scene-1805", "closeup-1805", "closeup-2100", "closeup-2130", "scene-2245", "closeup-2245"):
        expect(f"{time_}: picture", png_size(run.shot(time_)), [1280, 720])


def check_barrier_hum(run: Run) -> None:
    """The force field hums while the player touches it, on the first visit and the second."""
    hums = lambda label: "combine.sheild_touch" in run.sample(label)["gameplay"]["recent_sound_cues"]
    holds("only at the barrier", [hums(x) for x in ("approach-start", "at-barrier", "at-barrier-again")]
          == [False, True, True])


def check_bugbait(run: Run) -> None:
    """Bugbait thrown over the plaza and at a wall close by leaves one mark each time."""
    for label, marks in (("flight", 0), ("redraw", 1), ("wall-release", 1), ("wall-splat", 2)):
        expect(f"{label}: marks", run.sample(label)["gameplay"]["impacts"]["created"], marks)


def check_physcannon(run: Run) -> None:
    """With nothing in reach the gravity gun clicks on primary fire and refuses on secondary."""
    for label, cue in (("dryfire", "DryFire"), ("pull-or-pick", "TooHeavy")):
        cues = run.sample(label)["gameplay"]["recent_sound_cues"]
        holds(f"{label} plays {cue}", f"Weapon_PhysCannon.{cue}" in cues, cues)


GAMEPLAY_CHECKS: dict[str, Callable[[Run], None]] = {
    "bevy-physcannon": check_physcannon,
    "bevy-bugbait": check_bugbait,
    "bevy-soundscapes": check_passerby_progress,
    "bevy-glass": check_glass,
    "bevy-activity-idle": check_activity_idle,
    "bevy-footsteps": check_footsteps,
    "bevy-barrier-hum": check_barrier_hum,
    "bevy-security-scene": check_security_scene,
    "bevy-use-deny": check_use_deny,
    "bevy-pallet-gibs-fade": check_pallet_gibs_fade,
    "bevy-pistol-breaks-bottle-skin4": check_bottle_breaks,
    "bevy-movement": check_movement,
    "bevy-entities-weapons": check_entities_weapons,
    "bevy-door-inputs": check_door_inputs,
    "bevy-luggage-shove": check_luggage_shove,
    "bevy-airboat": check_airboat,
    "bevy-pen-barney-leads": check_pen_barney_leads,
    "bevy-led-away": check_led_away,
    "bevy-attention": check_attention,
    "bevy-effect-grenade": check_effect_grenade,
    "bevy-effect-ball": check_effect_ball,
    "bevy-effect-decal-door": check_effect_decal_door,
}


# What a physics fixture is about: where its body, or its grenade, is at a label. The distance
# allowed is what a player would not notice, so another order of contacts does not fail it.
# (label, entity or "grenade", place, distance allowed, side up: "up", "flat" either way, "side", or "")
RESTS = {
    # What lands flat is thrown aside by its corners: this crate went 10 units from a fall of 105 in retail.
    "bevy-crate-drop-rest": [("t150", 715, (-3300, -2480, 72), 8, "up"), ("t300", 715, (-3300, -2480, 72), 8, "up")],
    "bevy-crate-on-box-stack": [("t310", 715, (-3357, -2597, 96), 4, "up")],
    "bevy-pallet-on-npc-hull": [("t460", 882, (-2935, -4360, 77), 4, "up")],
    "bevy-pallet-tips-off-npc-hull": [("t460", 882, (-2858, -4370, 0), 24, "flat")],
    "bevy-pallet-launched-into-wall": [("t90", 327, (-3409, -2565, 99), 16, "")],
    "bevy-physcannon-pallet": [("aim", 882, (-3039, -4593, 33), 4, ""), ("end", 882, (-2867, -3433, 0), 100, "flat")],
    # The box then breaks at the wall it is launched into, at (-3728, -2587, 91) in retail.
    "bevy-physcannon-props": [("held-up", 700, (-3530, -2161, 148), 40, "")],
    "bevy-player-push": [("end", 710, (-3360, -2607, 76), 4, "up")],
    "bevy-player-walk-into-boxes": [("end", 710, (-3359, -2602, 76), 6, "up")],
    # The player steps off its edge. From six starts a few tenths of a unit apart retail's box tipped over
    # every time and came to rest around here, four times on its side (docs/playtests.md, d1_trainstation_02).
    "bevy-player-on-box": [("end", 710, (-3353, -2552, 81), 24, "side")],
    "bevy-carry-bottle-shove": [("s280", 701, (-3356, -2496, 79), 6, "")],
    # The blocks of the tic-tac-toe, the seats of the swings and the teeter, the carousel's parts.
    "bevy-playground-constraints": [
        (label, entity, place, 3, "up") for label in ("t30", "t300") for entity, place in (
            (122, (-4476, -3599, 62)), (124, (-4476, -3599, 46)), (127, (-4476, -3599, 28)),
            (130, (-4851, -3492, 20)), (473, (-4440, -4056, 26)), (477, (-4552, -4056, 26)),
            (478, (-4648, -4048, 26)), (683, (-4798, -4010, -2)))],
    # A high throw goes over the roof's edge, a lob lands near, a roll stays on the ground, and a wall
    # sends the grenade back. The spin is random: ten lobs and ten throws at the wall in retail came to rest
    # up to 124 and 189 units from these places, but for three and two that flew off much farther. The roll
    # is as long as retail's and bends less: 62 units beside its end (open, docs/playtests.md "Every map").
    "bevy-frag-high": [("f229", "grenade", (-2369, -2294, 424), 40, ""), ("f259", "grenade", (-2124, -2383, 350), 40, "")],
    "bevy-frag-lob": [("f319", "grenade", (-2880, -2110, 40), 130, "")],
    "bevy-frag-roll": [("f220", "grenade", (-2676, -2174, 2), 40, ""), ("f319", "grenade", (-2516, -2254, -2), 70, "")],
    "bevy-frag-wall": [("f364", "grenade", (-3130, -1980, 66), 200, "")],
    "bevy-frag-native": [("t070", "grenade", (-2472, -1892, 194), 40, ""), ("t270", "grenade", (-2035, -1797, 34), 60, "")],
}


def misplaced(wanted: list, samples: dict) -> list[str]:
    """The bodies of a RESTS entry that are not where they belong."""
    wrong = []
    for label, body, place, distance, side in wanted:
        g = samples[label]["gameplay"]
        if body == "grenade":
            origin, up = next(((x["position"], None) for x in g["projectiles"]["active"]), (None, None))
        else:
            found = g.get("watched", {}).get(str(body)) or {}
            origin, up = found.get("origin"), found.get("up")
        upright = up and {"up": up[2], "flat": abs(up[2]), "side": 1 - abs(up[2])}.get(side, 1)
        turned = up and not upright > 0.95
        if origin is None or math.dist(origin, place) > distance or turned:
            wrong.append(f"{label}: {body} at {origin}, up {up}, not {place}")
    return wrong


def gameplay_check(fixture: str) -> Callable[[], None]:
    def run() -> None:
        result = replay(fixture)
        failure = None
        try:
            gibs_add_up(result)
            wrong = misplaced(RESTS.get(fixture, []), result.samples())
            holds("bodies are where they belong", not wrong, wrong)
        except Failure as error:
            failure = error
        if fixture in GAMEPLAY_CHECKS and not failure:
            try:
                GAMEPLAY_CHECKS[fixture](result)
            except Failure as error:
                failure = error  # still compare the outcomes, then report the first failure
        check_outcomes(fixture, result)
        if failure:
            raise failure
    run.__doc__ = (GAMEPLAY_CHECKS[fixture].__doc__ if fixture in GAMEPLAY_CHECKS
                   else f"{fixture}: the generic replay checks")
    return run


def walk_check(map_: str) -> Callable[[], Optional[str]]:
    def run() -> Optional[str]:
        name, wrong = f"walk_{map_}", []
        io, play = OUT / f"{name}.io.txt", OUT / f"{name}.play.jsonl"
        # A previous walk can have the same number of ticks. Require both files from this launch.
        for stale in (io, play):
            stale.unlink(missing_ok=True)
        try:
            result = game(name, "--map", map_, "--route", f"test-inputs/routes/{map_}.json",
                          "--io-trace", str(io), "--play-log", str(play),
                          "--width", "1280", "--height", "720", "--timescale", timescale(), timeout=900)
        except Unanswered as error:
            result, wrong = error.run, [str(error)]
        for line in re.findall(r"^Route: .*", result.log, re.M):
            print(line)
        ends = walks.faults(result.report, map_)
        if map_ in walks.UNFINISHED:
            print(f"known to end early, {walks.UNFINISHED[map_]}: {'; '.join(ends)}")
            if not ends:
                _, destinations = walks.ending(result.report, map_)
                wrong.append(f"{map_} changed to {destinations[0]}. "
                             "Verify the destination before updating walks.UNFINISHED.")
        else:
            wrong += ends
        for kind, found in walks.not_loaded(result.report).items():
            wrong += [f"{kind} not loaded: {what}" for what in new_gaps(kind, found)]
        for trace in (io, play):
            if not trace.is_file():
                raise Failure(f"missing {trace.name}")
        last_tick = result.report["render"]["simulation"]["host_tick"]
        if type(last_tick) is not int or last_tick <= 0:
            raise Failure(f"{name}: invalid final host tick {last_tick!r}")
        with play.open(encoding="utf-8") as play_log:
            treads = walks.treading(play_log, last_tick=last_tick)
        for where, people in treads.items():
            for who, how in people.items():
                print(f"Treads on the spot: {where}: {who} {how}")
        wrong += [f"treads on the spot: {who}" for who in new_gaps("treads", treads)]
        for fault in wrong:
            print(f"FAILED: {fault}")
        if wrong:
            raise Failure(f"{len(wrong)} faults, first: {'; '.join(wrong[:2])}"[:400])
        if map_ in walks.UNFINISHED:
            observed = walks.progress(result.report, map_)
            print(f"Observed {observed}")
            return observed
        return None
    run.__doc__ = f"{map_} walked from its start to its exit (docs/playtests.md)"
    return run


def check_coverage():
    """Every test-inputs fixture is run by a check (or skipped with a reason)."""
    fixtures = {p.stem for p in (REPO / "test-inputs").glob("*.json")}
    covered = set(UI_FIXTURES) | set(GAMEPLAY_MAPS) | set(SKIPPED)
    covered |= {f for f in fixtures if f.startswith("bevy-options-capture")}
    holds("every fixture has a check", fixtures <= covered, sorted(fixtures - covered))
    holds("every listed fixture exists", covered <= fixtures, sorted(covered - fixtures))


# ---- windowed checks -----------------------------------------------------------------------

def check_window():
    """The presented window, a console resolution change and an Options (keyboard) Apply."""
    settings(video={"display_mode": "windowed", "width": 1024, "height": 768})
    run = game("window-console-resolution", "--map", "background01", "--main-menu", "--windowed",
               "--width", "1024", "--height", "768", "--frames", "600", "--capture-window",
               "--movement-script", "test-inputs/bevy-menu-resolution-change.json", background=False)
    holds("the frame was resized", "frame resize done" in run.log)
    expect("Options opened after the resize", run.console()["mode"], "Options")
    reset_settings()
    settings(video={"display_mode": "windowed", "width": 1024, "height": 768})
    run = game("window-options-apply", "--map", "background01", "--main-menu", "--windowed",
               "--width", "1024", "--height", "768", "--frames", "600", "--capture-window",
               "--movement-script", "test-inputs/bevy-options-keyboard-apply-resolution.json",
               background=False)
    options = run.sample("focus-apply")["console"].get("options") or {}
    expect("Shift+Tab reaches Apply", options.get("focus"), "apply")
    video = saved()["video"]
    holds("Space on Apply changed the resolution", (video["width"], video["height"]) != (1024, 768), video)
    holds("the window took it", "[video] apply" in run.log)
    # Windowed resolution changes on a real window never stall: the smallest and largest sizes
    # the console accepts and four changes on consecutive ticks (the last one wins).
    reset_settings()
    settings(video={"display_mode": "windowed", "width": 1024, "height": 768})
    run = game("window-resolution-stress", "--map", "background01", "--main-menu", "--windowed",
               "--width", "1024", "--height", "768", "--frames", "1200", "--capture-window",
               "--movement-script", "test-inputs/bevy-menu-resolution-stress-windowed.json",
               background=False)
    for label, size in (("hd", [1920, 1080]), ("smallest", [320, 240]), ("rapid", [1280, 720]),
                        ("largest", [8192, 8192]), ("final", [1024, 768])):
        expect(f"windowed frame at {label}", run.sample(label).get("frame"), size)
    ticks = [run.sample(l)["host_tick"] for l in ("hd", "smallest", "rapid", "largest", "final", "settle")]
    holds("the game kept running", ticks == sorted(ticks) and len(set(ticks)) == len(ticks), ticks)


def check_window_place():
    """macOS: a windowed window is sized and centred in the screen's visible frame."""
    for width, height in ((2560, 1600), (1024, 768)):
        settings(video={"display_mode": "windowed"})
        run = game(f"window_place-{width}x{height}", "--main-menu", "--windowed", "--width", str(width),
                   "--height", str(height), "--frames", "240", background=False, capture=False)
        placed = re.search(r"desktop area DesktopArea \{ visible: Rect \{ min: Vec2\(([-\d.]+), ([-\d.]+)\), "
                           r"max: Vec2\(([-\d.]+), ([-\d.]+)\) \}, title_bar: ([-\d.]+) \} at \[(-?\d+), (-?\d+)\]",
                           run.log)
        holds(f"{width}x{height} placed in the visible frame", placed is not None)
        top = float(placed.group(7)) / 2  # points on a 2x display; the log is in physical pixels
        holds(f"{width}x{height} below the menu bar", top >= float(placed.group(2)) - 1, top)


def check_no_border():
    """Windows: "Windowed (No Border)" is a borderless window covering the monitor."""
    settings(video={"display_mode": "no_border"})
    run = game("no_border", "--map", "background01", "--main-menu", "--borderless", "--frames", "240",
               "--capture-window", background=False)
    holds("the window is borderless full screen", "BorderlessFullscreen" in run.log)


GIB = 1 << 30
# Without JOBS, as many games as the machine runs well: one per CORES_PER_GAME logical cores and
# per GAME_MEMORY beyond MEMORY_RESERVE (left to the system and the user's applications). On one
# build on a 10-core 16 GB Mac all checks took 444 s with three games and 491 s with four.
MEMORY_RESERVE = 4 * GIB
GAME_MEMORY = 4 * GIB
CORES_PER_GAME = 3


def physical_memory() -> Optional[int]:
    """Installed memory in bytes, or None when the platform does not say."""
    try:
        return os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")  # macOS, Linux
    except (AttributeError, ValueError, OSError):
        pass
    if platform.system() == "Windows":
        import ctypes

        class MemoryStatus(ctypes.Structure):
            _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong),
                        ("total", ctypes.c_ulonglong), ("available", ctypes.c_ulonglong),
                        ("total_page", ctypes.c_ulonglong), ("available_page", ctypes.c_ulonglong),
                        ("total_virtual", ctypes.c_ulonglong), ("available_virtual", ctypes.c_ulonglong),
                        ("available_extended", ctypes.c_ulonglong)]
        status = MemoryStatus(length=ctypes.sizeof(MemoryStatus))
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return status.total
    return None


def parallel_jobs(requested: Optional[int], memory: Optional[int], cores: Optional[int]) -> int:
    """Checks to run at once: JOBS as given, otherwise one game per CORES_PER_GAME cores and per
    GAME_MEMORY beyond MEMORY_RESERVE; memory the platform does not report does not limit it."""
    if requested is not None:
        return max(1, requested)
    by_cores = (cores or CORES_PER_GAME) // CORES_PER_GAME
    by_memory = (memory - MEMORY_RESERVE) // GAME_MEMORY if memory else by_cores
    return max(1, min(by_cores, by_memory))


def check_parallel_jobs() -> None:
    """JOBS as given; otherwise what the machine's cores and memory run well."""
    expect("JOBS is used as given", parallel_jobs(6, 16 * GIB, 10), 6)
    expect("a 10-core 16 GB machine runs three", parallel_jobs(None, 16 * GIB, 10), 3)
    expect("cores limit a large-memory machine", parallel_jobs(None, 64 * GIB, 10), 3)
    expect("memory limits a small machine", parallel_jobs(None, 8 * GIB, 10), 1)
    expect("unknown memory: cores alone", parallel_jobs(None, None, 12), 4)
    holds("this machine reports its memory", (physical_memory() or 0) > 0, physical_memory())


@dataclass
class Check:
    name: str
    run: Callable[[], Optional[str]]
    category: str  # shared | windowed | macos | windows
    group: str = "ui"  # ui | gameplay | walks (GROUP=gameplay runs one group)
    real_time: bool = False  # measures real-time behavior (countdowns, frame timing): never fast-forwarded


CHECKS = [
    Check("submenus", check_submenus, "shared"),
    Check("return_menu", check_return_menu, "shared"),
    Check("chapter_menu", check_chapter_menu, "shared"),
    Check("chapter_selection", check_chapter_selection, "shared"),
    Check("chapter_quit", check_chapter_quit, "shared"),
    Check("menu_options", check_menu_options, "shared"),
    Check("options", check_options, "shared"),
    Check("video_8k", check_video_8k, "shared"),
    Check("video_portrait", check_video_portrait, "shared"),
    Check("video_keep", check_video_keep, "shared"),
    Check("narrow_layout", check_narrow_layout, "shared"),
    Check("fov_settings", check_fov_settings, "shared"),
    Check("resolution_stress", check_resolution_stress, "shared"),
    Check("placement", check_placement, "shared"),
    Check("captions", check_captions, "shared"),
    Check("bg_compare", check_bg_compare, "shared"),
    Check("background_reveal", check_background_reveal, "shared"),
    Check("background_fov", check_background_fov_independence, "shared"),
    Check("save_config", check_save_config, "shared"),
    Check("console", check_console, "shared", real_time=True),
    Check("console_map", check_console_map, "shared"),
    Check("campaign", check_campaign, "shared"),
    Check("escort", check_escort, "shared", "gameplay"),
    Check("campaign_squad", check_campaign_squad, "shared", "gameplay"),
    Check("campaign_transfer", check_campaign_transfer, "shared", "gameplay"),
    Check("supply_physics", check_supply_physics, "shared", "gameplay"),
    Check("spawn_at", check_spawn_at, "shared", "gameplay"),
    Check("debug_objectives", check_debug_objectives, "shared", "gameplay"),
    Check("objectives_rerun", check_objectives_rerun, "shared", "gameplay"),
    Check("test_manhacks", check_test_manhacks, "shared", "gameplay"),
    Check("dev_overlay", check_dev_overlay, "shared"),
    Check("hud_aspect", check_hud_aspect, "shared"),
    Check("power_hud", check_power_hud, "shared"),
    Check("flashlight_shadows", check_flashlight_shadows, "shared"),
    Check("flashlight_availability", check_flashlight_availability, "shared", real_time=True),
    Check("options_status", check_options_status, "shared"),
    Check("lamp_emission", check_lamp_emission, "shared"),
    Check("motion_blur_options", check_motion_blur_options, "shared"),
    Check("viewmodel_motion_blur", check_viewmodel_motion_blur, "shared", real_time=True),
    Check("flashlight_viewmodel", check_flashlight_viewmodel, "shared"),
    Check("commentary", check_commentary, "shared"),
    Check("video", check_video, "shared"),
    Check("window", check_window, "windowed"),
    Check("window_place", check_window_place, "macos"),
    Check("no_border", check_no_border, "windows"),
    Check("coverage", check_coverage, "shared", "gameplay"),
    Check("parallel_jobs", check_parallel_jobs, "shared", "gameplay"),
    Check("unstable_counter", check_unstable_counter, "shared", "gameplay"),
    *(Check(f[len("bevy-"):], gameplay_check(f), "shared", "gameplay") for f in sorted(GAMEPLAY_MAPS)),
    *(Check(f"walk_{m}", walk_check(m), "shared", "walks") for m in walks.maps()),
]


def selected() -> list[Check]:
    only = os.environ.get("ONLY", "").split()
    group = os.environ.get("GROUP", "")
    windowed = os.environ.get("WINDOWED") == "1"
    platform_category = {"Darwin": "macos", "Windows": "windows"}.get(SYSTEM)
    chosen = []
    for check in CHECKS:
        if only and check.name not in only:
            continue
        if group and check.group != group:
            continue
        if check.category in ("macos", "windows") and check.category != platform_category:
            continue
        if check.category != "shared" and not windowed and not only:
            continue
        chosen.append(check)
    missing = sorted(set(only).difference(check.name for check in chosen))
    if missing:
        sys.exit(f"Unmatched ONLY checks: {', '.join(missing)}. Use check names without bevy-.")
    if not chosen:
        sys.exit("No replay checks selected. Check GROUP and ONLY.")
    return chosen


class ThreadOutput:
    """sys.stdout while checks run: each thread's prints go to its own check log."""

    def __init__(self, console):
        self.console, self.local = console, threading.local()

    def write(self, text):
        return getattr(self.local, "handle", self.console).write(text)

    def flush(self):
        getattr(self.local, "handle", self.console).flush()


def check_status(check: Check, ok: bool, why: str) -> tuple[str, str]:
    """Keep passing trace checks separate from actually reaching a map exit."""
    if not ok:
        return "FAIL", why
    if check.group == "walks":
        reason = walks.UNFINISHED.get(check.name.removeprefix("walk_"))
        if reason:
            return "PART", f"known early stop, {reason}" + (f". Observed {why}" if why else "")
    return "ok", ""


def partial_walks(ran: list[tuple[Check, tuple]]) -> dict[str, str]:
    """Summarize only walks checked in this batch. Cached passes have no new observations."""
    partial = {}
    for check, (ok, why, *_) in ran:
        status, note = check_status(check, ok, why)
        if status == "PART":
            partial[check.name] = note
    return partial


def run_check(check: Check, output: ThreadOutput) -> tuple[bool, str, float, set, set]:
    begin = time.time()
    SETTINGS.path = OUT / "settings" / check.name / "hl2-config.json"
    SETTINGS.path.parent.mkdir(parents=True, exist_ok=True)
    reset_settings()
    SETTINGS.check, SETTINGS.real_time = check.name, check.real_time
    passes.USED.files, passes.USED.about = set(), set()
    GAPS.begin(check.name)
    with (OUT / f"{check.name}.log").open("w", encoding="utf-8") as handle:
        output.local.handle = handle
        try:
            why = check.run() or ""
            ok = True
        except Failure as failure:
            ok, why = False, str(failure)
            print(f"FAIL: {failure}")
        except Exception as error:  # a broken report or check is a failure too
            ok, why = False, f"{type(error).__name__}: {error}"
            print(f"FAIL: {why}")
        finally:
            del output.local.handle
    seconds = time.time() - begin
    status, note = check_status(check, ok, why)
    print(f"  {status:4}  {check.name:38} {check.category:8} {seconds:5.0f} s  {note}".rstrip())
    return ok, why, seconds, passes.USED.files, passes.USED.about


def built_here() -> bool:
    """Whether this run builds the package that it checks."""
    return os.environ.get("NO_BUILD") != "1" and not os.environ.get("PACKAGE")


def build() -> None:
    if not built_here():
        return
    if SYSTEM == "Windows":
        command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                   str(REPO / "scripts" / "build-bevy.ps1")]
    else:
        command = ["bash", str(REPO / "scripts" / "build-bevy.sh")]
    done = subprocess.run(command, cwd=REPO, capture_output=True, text=True, errors="replace")
    (OUT / "build.log").write_text(done.stdout + done.stderr, encoding="utf-8")
    if done.returncode != 0:
        sys.exit(f"build failed: {OUT / 'build.log'}")


def stage() -> None:
    """Copy the packaged game (executable and its bevy-assets) to artifacts/replays/game."""
    if GAME.exists():
        shutil.rmtree(GAME)
    GAME.mkdir(parents=True)
    package = REPO / os.environ.get("PACKAGE", "bin")
    shutil.copy2(package / EXE_NAME, EXE)
    shutil.copytree(package / "bevy-assets", GAME / "bevy-assets")


# The runner's own functions that every check goes through.
RUNNER = ("run_check", "game", "reset_settings")
# Tables a gameplay check only looks its own fixture up in.
FIXTURE_TABLES = {"GAMEPLAY_CHECKS": GAMEPLAY_CHECKS, "GAMEPLAY_MAPS": GAMEPLAY_MAPS, "RESTS": RESTS, "UNSTABLE": UNSTABLE,
                  "EXACT": EXACT}


def code_of(checks: list[Check]) -> tuple[dict[str, str], set[str]]:
    """The identity of each check's code, and the checks that compare pictures."""
    code, identities, pictures = passes.Code(Path(__file__)), {}, set()
    for check in checks:
        root, fixture, values = passes.origin(check.run)
        identity, names = code.reach([root, *RUNNER], fixture, FIXTURE_TABLES)
        identities[check.name] = passes.digest([identity, values, check.category, check.real_time])
        if names & {"pixel_changes", "pixel_mask", "png_rgb"}:
            pictures.add(check.name)
    return identities, pictures


class Memory:
    """What earlier runs found out, and which checks this run needs because of it."""

    def __init__(self, code: tuple[dict[str, str], set[str]], built: Optional[str] = None) -> None:
        """`code` as this process loaded it; `built`: the checkout's tree that this run built."""
        # Parts of a check and recorded outcomes are no results of the check.
        self.on = not os.environ.get("PART") and os.environ.get("UPDATE_EXPECTED") != "1"
        self.codes, self.pictures = code
        self.built = built
        self.tree, self.shared, self.files = self.state()
        self.passes = passes.Passes(OUT / "passes.json", self.shared, self.files)

    @staticmethod
    def state(tree_only: bool = False) -> tuple[Optional[str], Optional[str], dict[str, str]]:
        try:
            tree = passes.snapshot(REPO)
            if tree_only:
                return tree, None, {}
            files = {**passes.ignored_files(REPO), **passes.files_of(REPO, tree)}
        except (OSError, subprocess.CalledProcessError) as error:
            print(f"No Git checkout to compare with ({error}): every check runs")
            return None, None, {}
        speeds = {name: os.environ.get(name) for name in ("TIMESCALE", "UI_TIMESCALE", "RUST_LOG", "HL2_ROOT")}
        installed = passes.installed_state(passes.installations())
        return tree, passes.shared_state(files, EXE, GAME / "bevy-assets", installed, speeds), files

    def changes(self) -> Optional[list[str]]:
        """The paths changed since `CHANGED` or the last complete pass; None when not known."""
        since = os.environ.get("CHANGED", "1")
        base = self.passes.data.get("complete") if since == "1" else since
        if not base or not self.tree:
            return None
        try:
            return [p for p in passes.git(REPO, "diff", "--name-only", "--no-renames", "-z", base,
                                          self.tree).split("\0") if p]
        except subprocess.CalledProcessError:
            return None

    def affected(self, check: Check, paths: list[str]) -> bool:
        last = self.passes.last(check.name)
        if last and last["failed"]:
            return True
        about = [*last["about"], *(["pictures"] if check.name in self.pictures else [])] if last else []
        return changed.affected(paths, last and {
            "group": check.group, "about": about, "inputs": last["inputs"],
            "code_changed": last["code"] != self.codes[check.name]})

    def needed(self, checks: list[Check]) -> list[Check]:
        """The checks to run; says how many are left out and why."""
        if not self.on or os.environ.get("ONLY"):
            return checks
        needed = checks
        if os.environ.get("CHANGED"):
            paths = self.changes()
            if paths is None:
                print("No complete pass to compare with yet: every check counts as affected")
            else:
                needed = [c for c in checks if self.affected(c, paths)]
                print(f"{len(paths)} changed files cannot affect {len(checks) - len(needed)} of {len(checks)} checks")
        if os.environ.get("FRESH") != "1":
            asked = len(needed)
            needed = [c for c in needed if c.real_time or not self.passes.passed(c.name, self.codes[c.name])]
            print(f"{asked - len(needed)} checks passed before with the same inputs (FRESH=1 runs them again)")
        return needed

    def keep(self, asked: list[Check], ran: list[tuple[Check, tuple]]) -> None:
        """Remembers the results, unless something changed while the checks ran."""
        if not self.on or self.shared is None or not ran:
            return
        failed = [check for check, (ok, *_) in ran if not ok]
        paths = self.changes()
        missed = [c.name for c in failed if paths is not None and not self.affected(c, paths)]
        if missed:
            print(f"CHANGED=1 would have left out these failures: {', '.join(missed)}")
        tree, shared, files = self.state()
        flaky = []
        for check, (ok, _, _, inputs, about) in ran:
            if shared == self.shared and all(passes.content(files, p) == passes.content(self.files, p) for p in inputs):
                if self.passes.add(check.name, self.codes[check.name], ok, inputs, about):
                    flaky.append(check.name)
        if tree != self.tree or shared != self.shared:
            print("Something changed while the checks ran: what depends on it is not remembered")
        if flaky:
            print(f"FLAKY, passed and failed with the same inputs: {', '.join(flaky)}")
        everything = {c.name for c in CHECKS if c.category == "shared"} <= {c.name for c in asked}
        # With NO_BUILD=1 the package may be older than the sources beside it.
        if everything and not failed and tree and tree == self.tree == self.built and not os.environ.get("CHANGED"):
            self.passes.data["complete"] = tree
        self.passes.write()


def main() -> int:
    asked = selected()
    # Read now, before a long build: this is the code that will run.
    code = code_of(CHECKS)
    OUT.mkdir(parents=True, exist_ok=True)
    built = Memory.state(tree_only=True)[0] if built_here() else None
    build()
    stage()
    passes.record_reads(REPO, REPO / "artifacts")
    memory = Memory(code, built)
    checks = memory.needed(asked)
    started = time.time()
    output = ThreadOutput(sys.stdout)
    sys.stdout = output
    ran = []
    try:
        # Every check has its own settings file, so UI and gameplay checks share one pool of
        # JOBS, longest first (the previous run's durations) so no long check runs alone at the
        # end.
        durations = OUT / "durations.json"
        try:
            previous = json.loads(durations.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            previous = {}
        checks = sorted(checks, key=lambda c: previous.get(c.name, 0.), reverse=True)
        setting = os.environ.get("JOBS")
        jobs = parallel_jobs(int(setting) if setting else None, physical_memory(), os.cpu_count())
        print(f"{jobs} checks at once ({f'JOBS={setting}' if setting else 'by cores and memory'})")
        with ThreadPoolExecutor(jobs) as pool:
            ran = list(zip(checks, pool.map(lambda c: run_check(c, output), checks)))
        seconds = {c.name: round(result[2], 2) for c, result in ran}
        previous.update(seconds)
        durations.write_text(json.dumps(previous, indent=1, sort_keys=True), encoding="utf-8")
    finally:
        sys.stdout = output.console
    failed = sum(1 for _, (ok, *_) in ran if not ok)
    wall = time.time() - started
    memory.keep(asked, ran)
    if not os.environ.get("PART"):
        GAPS.keep(check.name for check, (ok, *_) in ran if ok)
    for entry in GAPS.gone(check.name for check in CHECKS if check.category == "shared") or []:
        print(f"No run names it any more, take it off test-inputs/expected/gaps: {entry}")
    partial = partial_walks(ran)
    timings.keep(OUT / "timings.json", {
        "ended": time.strftime("%Y-%m-%d %H:%M:%S"), "jobs": jobs, "timescale": timescale(),
        "wall": round(wall, 1), "failed": failed, "left_out": len(asked) - len(checks), "checks": seconds,
        "launches": LAUNCHES, "partial_walks": partial})
    print(timings.summary(seconds, LAUNCHES))
    left_out = f" ({len(asked) - len(checks)} of {len(asked)} not run)" if len(checks) < len(asked) else ""
    partial_count = f", {len(partial)} partial" if partial else ""
    print(f"=== {len(checks)} checks{left_out}{partial_count}, {failed} failed, {wall:.0f} s; logs in {OUT} ===")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
