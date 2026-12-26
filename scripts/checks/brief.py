#!/usr/bin/env python3
"""Run a check and print only what matters: what failed, where the time went and the totals.

    python3 scripts/checks/brief.py cargo test --locked -p hl2-map-extensions
    python3 scripts/checks/brief.py bash scripts/checks/validate.sh

The whole output goes to artifacts/logs/, and the last line names the file. The exit code is
that of the command.
"""

from __future__ import annotations

import re
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LOGS = REPO / "artifacts" / "logs"
# Lines of failures shown; the log has them all.
MOST = 80
START = re.compile(r"^(error(\[E\d+\])?:|warning: (?!.*generated \d+ warning)|thread '.*' .*panicked at|"
                   r"---- .* stdout ----|FAIL(ED|:)|ERROR:|Traceback |Error:|Diff in )|\.\.\. FAILED$|\bFAILED\b.*:")
RESULT = re.compile(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored")
PYTHON = re.compile(r"^Ran (\d+) tests? in ")
# The line in which a check says where its time went.
TIMES = "Times: "


def problems(lines: list[str]) -> list[str]:
    """Each failure with the lines after it, up to an empty one and at most 14."""
    shown, last = [], -1
    for i, line in enumerate(lines):
        if i <= last or not START.search(line):
            continue
        last = i
        while last + 1 < len(lines) and last - i < 13 and lines[last + 1].strip():
            last += 1
        shown += lines[i:last + 1]
    return shown


def totals(lines: list[str]) -> str:
    """How many tests ran, over all suites."""
    found = [[int(n) for n in m.groups()] for m in map(RESULT.match, lines) if m]
    python = sum(int(m[1]) for m in map(PYTHON.match, lines) if m)
    parts = []
    if found:
        passed, failed, ignored = (sum(column) for column in zip(*found))
        parts.append(f"{passed} tests passed, {failed} failed, {ignored} ignored")
    if python:
        parts.append(f"{python} Python tests ran")
    return ", ".join(parts)


def brief(output: str, code: int, seconds: float, log: str) -> str:
    lines = output.splitlines()
    shown = problems(lines)
    if code and not shown:  # Something else went wrong: its end says what.
        shown = lines[-20:]
    if len(shown) > MOST:
        shown = shown[:MOST] + [f"... {len(shown) - MOST} more lines in the log"]
    shown += [line for line in lines if line.startswith(TIMES)][-1:]
    last = [("ok" if code == 0 else f"FAILED (exit {code})"), totals(lines), f"{seconds:.0f} s", log]
    return "\n".join([*shown, ", ".join(part for part in last if part)])


def main(command: list[str]) -> int:
    if not command or command[0] in ("-h", "--help"):
        print(__doc__)
        return 0 if command else 2
    LOGS.mkdir(parents=True, exist_ok=True)
    name = re.sub(r"[^A-Za-z0-9.]+", "-", " ".join(Path(word).name or word for word in command))
    log = LOGS / f"{name.strip('-')[:80]}.txt"
    start = time.monotonic()
    with log.open("wb") as out:
        try:
            code = subprocess.run(command, stdout=out, stderr=subprocess.STDOUT).returncode
        except OSError as error:
            print(f"brief: {error}", file=sys.stderr)
            return 2
    text = log.read_text(encoding="utf-8", errors="replace")
    print(brief(text, code, time.monotonic() - start, log.relative_to(REPO).as_posix()))
    return code if code >= 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
