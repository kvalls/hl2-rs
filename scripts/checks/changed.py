"""Which replay checks a change can affect (`CHANGED=1`).

The table is coarse on purpose: maps are full of NPCs, so gameplay code counts for every check that
plays a map. A path no row knows picks every check, and so does a check without an earlier result.
The full suite stays the gate before a commit.
"""
from __future__ import annotations

import re
from typing import Callable, Optional

# What is known about a check: its group, what its last run was about, and what it read.
Facts = dict

NOTHING: Callable[[str, Facts], bool] = lambda path, check: False
EVERYTHING: Callable[[str, Facts], bool] = lambda path, check: True

TABLE: list[tuple[str, Callable[[str, Facts], bool]]] = [
    (r"\.md$|^docs/|^\.(agents|claude|github|vscode)/|^launch-|^LICENSE$", NOTHING),
    # Test-only Rust: compiled into no package.
    (r"(^|/|_)tests?\.rs$|/(tests|game-tests)/", NOTHING),
    # The checks' package is built without this plugin.
    (r"^plugins/hl2-map-extensions/.*\.rs$", NOTHING),
    (r"^scripts/checks/(replays|images|gaps|walks)\.py$", lambda path, check: check["code_changed"]),
    (r"^scripts/checks/", NOTHING),
    (r"^test-inputs/(routes/|expected/((windows|gaps)/)?)?[^/]+\.json$",
     lambda path, check: path in check["inputs"] or path.rpartition("/")[0] + "/" in check["inputs"]),
    (r"\.(wesl|wgsl)$", lambda path, check: "pictures" in check["about"]),
    (r"^crates/(source-ui|hl2-ui)/", lambda path, check: check["group"] == "ui" or "console" in check["about"]),
    (r"^crates/hl2-simulation/", lambda path, check: check["group"] == "gameplay" or "map" in check["about"]),
]


def rule(path: str) -> Callable[[str, Facts], bool]:
    return next((test for pattern, test in TABLE if re.search(pattern, path)), EVERYTHING)


def affected(paths: list[str], check: Optional[Facts]) -> bool:
    """Whether any of the changed paths can change the check's result; unknown checks always."""
    return check is None or any(rule(path)(path, check) for path in paths)
