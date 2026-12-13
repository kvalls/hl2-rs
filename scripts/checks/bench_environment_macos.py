"""Read-only macOS host counters. Driver utilisation is not a FLOPS measurement."""
import ctypes
import ctypes.util
import os
import plistlib
import re
import subprocess
import time
from pathlib import Path
from bench_process_macos import ProcessUsage, swap_usage


def command(*args):
    try:
        return subprocess.check_output(args, stderr=subprocess.DEVNULL, timeout=3)
    except (OSError, subprocess.SubprocessError):
        return None


def vm_pages(raw):
    text = raw.decode() if isinstance(raw, bytes) else raw
    match = re.search(r"page size of (\d+) bytes", text)
    if not match:
        return {}
    size = int(match[1])
    pages = {k.strip('"'): int(v) for k, v in re.findall(r'^"?([^:\n]+?)"?:\s+(\d+)\.', text, re.M)}
    return {"memory_free_bytes": pages.get("Pages free", 0)*size,
            "memory_available_estimate_bytes": sum(pages.get(k, 0) for k in
                ("Pages free", "Pages inactive", "Pages speculative"))*size,
            "memory_compressed_bytes": pages.get("Pages occupied by compressor", 0)*size,
            "swapout_bytes_counter": pages.get("Swapouts", 0)*size,
            "pageout_bytes_counter": pages.get("Pageouts", 0)*size}


def gpu_stats(raw):
    """One Apple GPU is supported; multiple devices are explicitly ambiguous."""
    devices = []
    def visit(node):
        if isinstance(node, list):
            for child in node:
                visit(child)
        elif isinstance(node, dict):
            if isinstance(node.get("PerformanceStatistics"), dict):
                devices.append(node["PerformanceStatistics"])
            for key, child in node.items():
                if key != "PerformanceStatistics" and isinstance(child, (dict, list)):
                    visit(child)
    visit(plistlib.loads(raw))
    result = {"gpu_counter_device_count": len(devices)}
    if len(devices) != 1:
        return result
    keys = {"Device Utilization %": "gpu_busy_percent", "Renderer Utilization %": "gpu_renderer_percent",
            "Tiler Utilization %": "gpu_tiler_percent", "Alloc system memory": "gpu_driver_allocated_system_bytes",
            "In use system memory": "gpu_in_use_system_bytes"}
    for source, target in keys.items():
        value = devices[0].get(source)
        if isinstance(value, (float, int)) and (not target.endswith("percent") or 0 <= value <= 100):
            result[target] = value
    if "gpu_busy_percent" in result:
        result["gpu_headroom_percent_proxy"] = 100-result["gpu_busy_percent"]
    return result


def cpu_percent(previous, current):
    if previous is None:
        return None
    delta = [(b-a) % (1 << 32) for a, b in zip(previous, current)]
    total = sum(delta)
    return 100*(total-delta[2])/total if total else None


def cpu_seconds(text):
    days, _, clock = text.partition("-")
    seconds = int(days)*86400 if clock else 0
    clock = clock or text
    for index, part in enumerate(reversed(clock.split(":"))):
        seconds += float(part)*60**index
    return seconds


def process_group(name):
    name = name.lower()
    if name in ("cargo", "rustc", "cargo-clippy", "clippy-driver", "forge", "ld", "clang", "clang++"):
        return "build"
    if name.startswith(("claude", "codex")):
        return "agent"
    if any(browser in name for browser in ("chrome", "chromium", "safari", "firefox", "edge helper", "webkit")):
        return "browser"
    if name in ("hl2-bevy", "hl2-bevy.exe"):
        return "other_hl2"
    return "other"


class Probe:
    def __init__(self, executable):
        self.executable = str(Path(executable).resolve())
        self.lib = ctypes.CDLL(ctypes.util.find_library("System"))
        self.lib.mach_host_self.restype = ctypes.c_uint
        self.lib.host_statistics.argtypes = [ctypes.c_uint, ctypes.c_int,
            ctypes.POINTER(ctypes.c_uint), ctypes.POINTER(ctypes.c_uint)]
        self.host = self.lib.mach_host_self()
        self.usage = ProcessUsage()
        self.cpu = None
        self.target_pid = None
        self.track_as_game = True
        self.process_times = {}
        self.previous_time = None

    def metadata(self):
        result = {"provider": "macos-host/ioreg", "logical_cpus": os.cpu_count(),
                  "memory_model": "unified" if os.uname().machine == "arm64" else "unknown",
                  "dedicated_vram_available_bytes": None}
        for name, key in (("hw.memsize", "memory_total_bytes"), ("hw.physicalcpu", "physical_cpus"),
                          ("machdep.cpu.brand_string", "cpu")):
            raw = command("sysctl", "-n", name)
            if raw:
                value = raw.decode().strip()
                result[key] = int(value) if value.isdigit() else value
        return result

    def thermal(self):
        raw = command("pmset", "-g", "therm")
        values = re.findall(r"(CPU_Speed_Limit|CPU_Scheduler_Limit|CPU_Available_CPUs)\s*=\s*(\d+)", raw.decode() if raw else "")
        return dict((key, int(value)) for key, value in values)

    def sample(self):
        result = {}
        current = (ctypes.c_uint*4)()
        count = ctypes.c_uint(4)
        now = time.monotonic()
        if self.lib.host_statistics(self.host, 3, current, ctypes.byref(count)) == 0:
            result["cpu_busy_percent"] = cpu_percent(self.cpu, current)
            self.cpu = tuple(current)
            if result["cpu_busy_percent"] is not None:
                result["cpu_idle_percent"] = 100-result["cpu_busy_percent"]
        for args, decode in ((('vm_stat',), vm_pages),
                             (('ioreg', '-r', '-c', 'IOAccelerator', '-d', '1', '-a'), gpu_stats)):
            raw = command(*args)
            if raw:
                try:
                    result.update(decode(raw))
                except (ValueError, TypeError, plistlib.InvalidFileException):
                    pass
        pressure = command("sysctl", "-n", "kern.memorystatus_vm_pressure_level")
        if pressure and pressure.strip().isdigit():
            result["memory_pressure_level"] = int(pressure)
        swap = command("sysctl", "-n", "vm.swapusage")
        if swap:
            result.update(swap_usage(swap))
        processes = command('ps', '-A', '-o', 'pid=,ppid=,time=,rss=,comm=')
        if processes:
            result.update(self.processes(processes.decode(), now))
        self.previous_time = now
        return result

    def processes(self, text, now):
        result = {"competing_build_processes": 0, "other_game_processes": 0}
        previous = self.process_times
        current = {}
        elapsed = now-self.previous_time if self.previous_time is not None else 0
        loads = dict.fromkeys(("build", "agent", "browser", "other_hl2", "other"), 0.)
        rows = [parts for line in text.splitlines() if len(parts := line.split(None, 4)) == 5]
        if root := self.target_pid:
            parents = {}
            for pid, parent, *_ in rows:
                parents.setdefault(parent, []).append(pid)
            targets, pending = {root}, [root]
            while pending:
                children = set(parents.get(pending.pop(), ())) - targets
                targets.update(children)
                pending.extend(children)
        else:
            targets = {pid for pid, _, _, _, path in rows if path == self.executable}
            result["matching_game_processes"] = len(targets)
            if len(targets) == 1:
                result["game_pid"] = int(next(iter(targets)))
        for pid, _, cpu, rss, path in rows:
            target = pid in targets
            group = process_group(Path(path).name)
            if group == "build" and not target:
                result["competing_build_processes"] += 1
            elif group == "other_hl2" and not target:
                result["other_game_processes"] += 1
            if target and path == self.executable:
                result["game_rss_bytes"] = int(rss)*1024
                result.update(self.usage.sample(int(pid)))
            key = (pid, path)
            try:
                total = cpu_seconds(cpu)
            except ValueError:
                continue
            current[key] = total
            if elapsed > 0 and key in previous and total >= previous[key]:
                load = 100*(total-previous[key])/elapsed
                if target:
                    result["workload_cpu_percent_one_core"] = result.get("workload_cpu_percent_one_core", 0.) + load
                else:
                    loads[group] += load
        if previous and current and elapsed > 0:
            result.update({f"background_{group}_cpu_percent_one_core": load for group, load in loads.items()})
            result["background_observed_cpu_percent_one_core"] = sum(loads.values())
        if self.track_as_game and "workload_cpu_percent_one_core" in result:
            result["game_cpu_percent_one_core"] = result["workload_cpu_percent_one_core"]
        self.process_times = current
        return result
