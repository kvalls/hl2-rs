"""Record benchmark host conditions around a command or compare two sidecars."""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import time

from bench_environment import Monitor, pair_environment


def render_benchmark(path):
    render = json.loads(path.read_text(encoding="utf-8"))["render"]
    hud = render["presentation"]["hud"]
    frame = hud["developer_overlay"]["benchmark"]
    return frame, hud["viewport"], {key: render.get(key) for key in ("adapter", "backend")}


@contextmanager
def capture(executable, output, report_path=None, whole_workload=False):
    output.parent.mkdir(parents=True, exist_ok=True)
    previous = report_path.stat().st_mtime_ns if report_path and report_path.is_file() else None
    monitor = Monitor(executable, 0.5)
    started = None
    try:
        with monitor:
            started = time.time()
            try:
                yield monitor
            except BaseException:
                monitor.metadata["workload_interrupted"] = True
                raise
    finally:
        if started is not None:
            finish_capture(monitor, output, report_path, previous, started, time.time(), whole_workload)


def finish_capture(monitor, output, report_path, previous, started, ended, whole_workload):
    if report_path and report_path.is_file() and report_path.stat().st_mtime_ns != previous:
        try:
            frame, size, adapter = render_benchmark(report_path)
        except (ValueError, KeyError, TypeError):
            monitor.errors.append("frame report unreadable")
        else:
            monitor.metadata.update(adapter)
            if whole_workload:
                monitor.metadata["workload_cpu_expected"] = True
                monitor.finish_command(output, started, ended)
            else:
                monitor.finish(output, frame, size)
            return
    if report_path:
        monitor.errors.append("no fresh usable frame report")
    monitor.finish_command(output, started, ended)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    run = commands.add_parser("run")
    run.add_argument("--out", type=Path, required=True)
    run.add_argument("--report", type=Path)
    run.add_argument("command", nargs=argparse.REMAINDER)
    compare = commands.add_parser("compare")
    compare.add_argument("sidecars", nargs=2, type=Path)
    args = parser.parse_args(argv)
    if args.action == "compare":
        results = [json.loads(path.read_text(encoding="utf-8"))["summary"] for path in args.sidecars]
        comparison = pair_environment(*results)
        print(json.dumps(comparison, indent=2))
        return 0 if comparison["comparable"] else 2
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("a benchmark command is required after --")
    if args.out.exists():
        parser.error("choose a fresh --out path to retain the earlier benchmark")
    with capture(command[0], args.out, args.report) as monitor, subprocess.Popen(command) as process:
        monitor.track(process.pid, game=args.report is not None)
        exit_code = process.wait()
        monitor.metadata["workload_exit_code"] = exit_code
        return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
