"""Remembered passes of the replay checks: a check whose inputs are all unchanged is not run again.

What a check depends on is recorded, never listed by hand:
  shared   the staged executable and its assets, the installed game, the machine, the speed
           settings, and every file of the checkout except those named in NOT_READ
  code     the check's own function and everything of replays.py that it can reach
  inputs   the files and folders of the checkout that it opened or gave to the game

An unknown file therefore counts for every check. Only a pass is remembered, and only when nothing
changed while the check ran. A check that both passed and failed with the same inputs is flaky: it
is named in the summary and never remembered for them.
"""
from __future__ import annotations

import ast
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import threading
from pathlib import Path
from typing import Iterable, Optional, Sequence

# Files neither the game nor a check reads while it runs. The executable stands for the Rust
# sources, `code` for replays.py, and the recorded inputs for the fixtures.
NOT_READ = re.compile(r"(\.md|\.rs)$|^(docs|scripts|\.agents|\.claude|\.github|\.vscode)/|^launch-[^/]*$"
                      r"|(^|/)Cargo\.(toml|lock)$|^test-inputs/(routes/|expected/((windows|gaps)/)?)?[^/]+\.json$|^(LICENSE|\.gitignore)$")
# Folders of data; what Git ignores in them counts too.
READ = ("cfg", "plugins", "profiles", "test-inputs")
# Results kept for each check, so that going back to an earlier state finds its pass.
KEPT = 6


def digest(value) -> str:
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()[:20]


def plain(value):
    """A table's value in an order that does not change between runs."""
    if isinstance(value, (set, frozenset)):
        return sorted(map(plain, value))
    if isinstance(value, dict):
        return {str(k): plain(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    return value if isinstance(value, (str, int, float, bool, type(None))) else str(type(value))


# ---- the checkout, the package and the installed game --------------------------------------

def git(repo: Path, *args: str, **env: str) -> str:
    return subprocess.run(["git", "-C", str(repo), *args], env={**os.environ, **env}, check=True,
                          capture_output=True, text=True, encoding="utf-8").stdout


def snapshot(repo: Path) -> str:
    """The checkout as it is now, uncommitted and new files included, as a Git tree. The
    checkout's own index is not touched."""
    with tempfile.TemporaryDirectory() as folder:
        index = {"GIT_INDEX_FILE": str(Path(folder) / "index")}
        git(repo, "read-tree", "HEAD", **index)
        git(repo, "add", "--all", **index)
        return git(repo, "write-tree", **index).strip()


def files_of(repo: Path, tree: str) -> dict[str, str]:
    """Every file of a tree with the identity of its content."""
    entries = git(repo, "ls-tree", "-r", "-z", tree).split("\0")
    return {path: about.split()[2] for about, _, path in (e.partition("\t") for e in entries) if path}


def ignored_files(repo: Path) -> dict[str, str]:
    """Files Git leaves out of a tree, in the folders that the game or a check could read."""
    names = git(repo, "ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--", *READ).split("\0")
    return {name: hashlib.sha256((repo / name).read_bytes()).hexdigest()
            for name in names if name and not name.endswith(".DS_Store")}


def content(files: dict[str, str], path: str) -> Optional[str]:
    """What stands for a recorded input: a file's content, or a folder's (`name/`) file names."""
    if path.endswith("/"):
        return digest(sorted({p[len(path):].split("/")[0] for p in files if p.startswith(path)}))
    return files.get(path)


def folder_digest(folder: Path) -> str:
    return digest({p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                   for p in sorted(folder.rglob("*")) if p.is_file()})


def remembered_installation() -> Path:
    """Where the game keeps the folder it was told to use."""
    home = Path.home()
    base = {"Darwin": home / "Library/Application Support",
            "Windows": Path(os.environ.get("LOCALAPPDATA", home))}.get(
                platform.system(), Path(os.environ.get("XDG_CONFIG_HOME", home / ".config")))
    folder = os.environ.get("HL2_RS_CONFIG_DIR")
    return (Path(folder) if folder else base / "hl2-rs") / "installation.json"


def installations() -> list[Path]:
    """Every folder the game could choose as its installation, without asking which it takes."""
    found = [Path(os.environ["HL2_ROOT"])] if os.environ.get("HL2_ROOT") else []
    try:
        found.append(Path(json.loads(remembered_installation().read_text(encoding="utf-8"))["game"]))
    except (OSError, ValueError, KeyError, TypeError):
        pass
    home = Path.home()
    libraries = [Path(r"C:\Program Files (x86)\Steam"), Path(r"C:\Program Files\Steam"),
                 home / "Library/Application Support/Steam", home / ".steam/steam", home / ".local/share/Steam"]
    for steam in list(libraries):
        try:
            text = (steam / "steamapps/libraryfolders.vdf").read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        libraries += [Path(p.replace("\\\\", "\\")) for p in re.findall(r'"path"\s+"([^"]+)"', text)]
    found += [library / "steamapps/common/Half-Life 2" for library in libraries]
    return [path for path in dict.fromkeys(found) if (path / "hl2").is_dir() or path.name.lower() == "hl2"]


def installed_state(folders: Iterable[Path]) -> Optional[str]:
    """Name, size and time of every installed file; None when no installation was found."""
    state = {}
    for folder in folders:
        for root, _, names in os.walk(folder):
            for name in names:
                about = os.stat(os.path.join(root, name))
                state[os.path.join(root, name)] = [about.st_size, about.st_mtime_ns]
    return digest(state) if state else None


def shared_state(files: dict[str, str], executable: Path, assets: Path, installed: Optional[str],
                 settings: dict) -> Optional[str]:
    """What every check depends on; None when that cannot be told, and then nothing is remembered."""
    if installed is None:
        return None
    return digest({
        "files": {path: blob for path, blob in files.items() if not NOT_READ.search(path)},
        "executable": hashlib.sha256(executable.read_bytes()).hexdigest(),
        "assets": folder_digest(assets), "installed": installed, "settings": settings,
        "machine": [platform.platform(), platform.machine(), platform.python_version()]})


# ---- the code of a check -------------------------------------------------------------------

class Code:
    """The top-level definitions of a script, and which of them each one names."""

    def __init__(self, path: Path):
        self.nodes: dict[str, list[ast.AST]] = {}
        self.imported: dict[str, str] = {}  # name -> text of the helper module it comes from
        self.always: list[str] = []  # statements that define nothing may change anything
        for node in ast.parse(path.read_text(encoding="utf-8")).body:
            if isinstance(node, (ast.FunctionDef, ast.ClassDef)):
                self.nodes.setdefault(node.name, []).append(node)
            elif isinstance(node, (ast.Assign, ast.AnnAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                for name in {n.id for t in targets for n in ast.walk(t) if isinstance(n, ast.Name)}:
                    self.nodes.setdefault(name, []).append(node)
            elif isinstance(node, (ast.Import, ast.ImportFrom)):
                for alias in node.names:
                    module = getattr(node, "module", None) or alias.name
                    helper = path.with_name(f"{module}.py")
                    text = helper.read_text(encoding="utf-8") if helper.exists() else ast.dump(node)
                    self.imported[(alias.asname or alias.name).split(".")[0]] = text
            elif not (isinstance(node, ast.If) and "'__main__'" in ast.dump(node.test)
                      or isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)):
                self.always.append(ast.dump(node))
        self.used = {name: self.names_in(nodes) for name, nodes in self.nodes.items()}

    @staticmethod
    def names_in(nodes: list[ast.AST]) -> dict[str, bool]:
        """The names used, and whether each is only used as a table for the check's own `fixture`:
        `TABLE[fixture]`, `TABLE.get(fixture, ...)` or `fixture in TABLE`."""
        fixture = lambda node: isinstance(node, ast.Name) and node.id == "fixture"
        keyed = set()
        for node in (n for top in nodes for n in ast.walk(top)):
            if isinstance(node, ast.Subscript) and fixture(node.slice):
                keyed.add(id(node.value))
            elif isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) \
                    and node.func.attr == "get" and node.args and fixture(node.args[0]):
                keyed.add(id(node.func.value))
            elif isinstance(node, ast.Compare) and fixture(node.left):
                keyed.update(id(c) for c in node.comparators)
        names: dict[str, bool] = {}
        for node in (n for top in nodes for n in ast.walk(top)):
            if isinstance(node, ast.Name):
                names[node.id] = names.get(node.id, True) and id(node) in keyed
        return names

    def reach(self, roots: Iterable[str], fixture: Optional[str], tables: dict) -> tuple[str, set[str]]:
        """The identity of everything the roots can reach, and its names. For a check of one
        `fixture`, a table of `tables` used by that key alone counts with that entry."""
        found: dict[str, object] = {"": self.always}
        todo = list(roots)
        while todo:
            name = todo.pop()
            if name in found:
                continue
            if name in self.imported:
                found[name] = self.imported[name]
            elif name in self.nodes:
                found[name] = [ast.dump(node) for node in self.nodes[name]]
                for used, keyed in self.used[name].items():
                    if not (keyed and fixture is not None and used in tables):
                        todo.append(used)
                    elif f"{used}[]" not in found:
                        entry = tables[used].get(fixture)
                        found[f"{used}[]"] = plain(entry)
                        if callable(entry):
                            root, _, cells = origin(entry)
                            found[f"{used}[]"] = cells
                            todo.append(root)
        return digest(found), set(found)


def origin(function) -> tuple[str, Optional[str], list]:
    """The top-level function a check's function was made by, its fixture, and its fixed values."""
    cells = dict(zip(function.__code__.co_freevars, (c.cell_contents for c in function.__closure__ or ())))
    return function.__qualname__.split(".")[0], cells.get("fixture"), [[k, plain(v)] for k, v in sorted(cells.items())]


# ---- what a check read ---------------------------------------------------------------------

class Used(threading.local):
    """The running thread's check: the files of the checkout it opened, and what it is about."""
    files: Optional[set] = None
    about: Optional[set] = None


USED = Used()


def record_reads(repo: Path, own: Path) -> None:
    """From now on every file or folder of the checkout that a check opens is one of its inputs,
    except below `own`, where the runs write."""
    repo_text, own_text = (os.path.abspath(p) + os.sep for p in (repo, own))

    def hook(event: str, args: tuple) -> None:
        if event not in ("open", "os.scandir", "os.listdir") or USED.files is None:
            return
        if isinstance(args[0], (str, os.PathLike)):
            path = os.path.abspath(args[0])
            if path.startswith(repo_text) and not (path + os.sep).startswith(own_text):
                name = path[len(repo_text):].replace(os.sep, "/")
                USED.files.add(name if event == "open" else name + "/")
    sys.addaudithook(hook)


# Options followed by a file the game writes: an earlier run's is not read.
WRITTEN = ("--capture", "--io-trace", "--play-log", "--report")


def record_launch(repo: Path, args: Sequence[str]) -> None:
    """The game reads the files it is given, and those they name, from the checkout."""
    if USED.files is None:
        return
    if "--main-menu" not in args:
        USED.about.add("map")
    for option, arg in zip(("", *args), args):
        path = repo / arg
        if option not in WRITTEN and not arg.startswith("-") and path.is_file():
            text = path.read_text(encoding="utf-8", errors="replace")  # recorded by the hook
            if '"ui"' in text:
                USED.about.add("console")
            for name in re.findall(r"[\w./-]+\.\w+", text):
                if (repo / name).is_file():
                    USED.files.add(Path(name).as_posix())


# ---- the memory ----------------------------------------------------------------------------

class Passes:
    """The results of earlier runs, by check and by the state of everything it depends on."""

    def __init__(self, path: Path, shared: Optional[str], files: dict[str, str]):
        self.path, self.shared, self.files = path, shared, files
        try:
            self.data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            self.data = {}

    def same(self, result: dict, code: str) -> bool:
        return self.shared is not None and result["shared"] == self.shared and result["code"] == code \
            and all(was is not None and content(self.files, path) == was for path, was in result["inputs"].items())

    def last(self, check: str) -> Optional[dict]:
        """The latest result, whatever its state: what the check read and what it is about."""
        return next(iter(self.data.get("checks", {}).get(check, [])), None)

    def passed(self, check: str, code: str) -> bool:
        results = [r for r in self.data.get("checks", {}).get(check, []) if self.same(r, code)]
        return bool(results) and all(r["passed"] and not r["failed"] for r in results)

    def add(self, check: str, code: str, ok: bool, inputs: Iterable[str], about: Iterable[str]) -> bool:
        """Keeps a result; true when the same state had the other result before."""
        results = self.data.setdefault("checks", {}).setdefault(check, [])
        old = next((r for r in results if self.same(r, code)), None)
        if old:
            results.remove(old)
        new = {"shared": self.shared, "code": code, "about": sorted(about),
               "inputs": {path: content(self.files, path) for path in sorted(inputs)},
               "passed": ok + (old["passed"] if old else 0),
               "failed": (not ok) + (old["failed"] if old else 0)}
        # A failing check may stop before it read everything.
        if old:
            new["inputs"] = {**old["inputs"], **new["inputs"]}
        results.insert(0, new)
        del results[KEPT:]
        return bool(new["passed"] and new["failed"])

    def write(self) -> None:
        temporary = self.path.with_suffix(".tmp")
        temporary.write_text(json.dumps(self.data, indent=1, sort_keys=True), encoding="utf-8")
        os.replace(temporary, self.path)
