"""Bounded benchmark telemetry, alignment and explicitly observational resource ratios."""
import json
from bisect import bisect_left
from collections import deque
import math
import os
import platform
import statistics
import threading
import time
try:
    import resource
except ImportError:
    resource = None


def observer_cpu():
    if resource is None:
        return None
    return sum(getattr(resource.getrusage(kind), field) for kind in
               (resource.RUSAGE_SELF, resource.RUSAGE_CHILDREN) for field in ("ru_utime", "ru_stime"))


class Unavailable:
    def metadata(self):
        return {"provider": "unavailable", "logical_cpus": os.cpu_count(), "memory_model": "unknown",
                "dedicated_vram_available_bytes": None}
    def sample(self):
        return {}
    def thermal(self):
        return {}


def known_interference(samples):
    """Prefer observed CPU activity to process presence in preflight checks."""
    groups = {"competing_build_processes": "background_build_cpu_percent_one_core",
              "other_game_processes": "background_other_hl2_cpu_percent_one_core"}
    return [key for key, load in groups.items() if any(
        s[load] >= 25 if finite_counter(s, load) else (s.get(key) or 0) > 0 for s in samples)]


HOST_LOAD = ("cpu_busy_percent", "gpu_busy_percent")
BACKGROUND_CPU = "background_cpu_percent_host_estimate"
ACTIVE_ASSOCIATIONS = (*HOST_LOAD, "cpu_idle_percent", "gpu_headroom_percent_proxy",
                       "game_cpu_percent_one_core", BACKGROUND_CPU,
                       "background_build_cpu_percent_one_core", "background_agent_cpu_percent_one_core",
                       "background_browser_cpu_percent_one_core", "background_other_hl2_cpu_percent_one_core",
                       "memory_available_estimate_bytes", "swap_used_bytes")


def sample_mean(samples, key):
    values = [s[key] for s in samples if isinstance(s.get(key), (int, float)) and math.isfinite(s[key])]
    return statistics.mean(values) if values else None


def finite_counter(sample, key):
    value = sample.get(key)
    return isinstance(value, (int, float)) and math.isfinite(value)


def active_ranges(samples):
    return {key: {"minimum": min(values), "maximum": max(values)}
            for key in ACTIVE_ASSOCIATIONS
            if (values := [s[key] for s in samples if finite_counter(s, key)])}


def correlation(pairs):
    pairs = [(x, y) for x, y in pairs if x is not None and y is not None
             and math.isfinite(x) and math.isfinite(y)]
    if len(pairs) < 6:
        return {"samples": len(pairs), "pearson_r": None}
    x, y = zip(*pairs)
    mx, my = statistics.mean(x), statistics.mean(y)
    dx, dy = [v-mx for v in x], [v-my for v in y]
    denominator = math.sqrt(sum(v*v for v in dx)*sum(v*v for v in dy))
    return {"samples": len(pairs), "pearson_r": sum(a*b for a, b in zip(dx, dy))/denominator if denominator else None}


def means(samples):
    keys = {k for s in samples for k in s if k not in
            ("unix_seconds", "sampler_wall_ms", "sampler_cpu_seconds", "memory_pressure_level", "game_pid")}
    return {k: value for k in sorted(keys) if (value := sample_mean(samples, k)) is not None}


def align(samples, windows):
    result = []
    samples = list(samples)
    times = [s["unix_seconds"] for s in samples]
    for window in windows:
        start, end = window.get("start_unix_seconds"), window.get("end_unix_seconds")
        if start is None or end is None:
            continue
        selected = samples[bisect_left(times, start):bisect_left(times, end)]
        if selected:
            environment = means(selected)
            observed = sorted({key for s in selected for key in s if finite_counter(s, key)})
            result.append({**window, "environment": environment, "observed_counters": observed,
                           "resource_samples": len(selected)})
    return result


def throughput(fps, width, height, resources):
    rate = fps*width*height/1e6
    cpu, gpu = resources.get("game_cpu_percent_one_core"), resources.get("gpu_busy_percent")
    return {"frames_per_second": fps, "megapixels_per_second": rate,
            "frames_per_game_cpu_second": fps/(cpu/100) if cpu and cpu > 0 else None,
            "game_cpu_ms_per_frame": 10*cpu/fps if cpu is not None and fps > 0 else None,
            "system_gpu_busy_ms_per_frame_proxy": 10*gpu/fps if gpu is not None and fps > 0 else None,
            "power_watts": None, "energy_joules_per_frame": None,
            "megapixels_per_system_gpu_busy_second_proxy": rate/(gpu/100) if gpu and gpu > 0 else None}


def report(samples, baseline, frame, metadata, size):
    windows = frame.get("frame_windows", {}).get("windows", [])
    aligned = align(samples, windows)
    samples = list(samples)
    times = [s["unix_seconds"] for s in samples]
    active = [s for w in aligned for s in samples[
        bisect_left(times, w["start_unix_seconds"]):bisect_left(times, w["end_unix_seconds"])]]
    average = means(active)
    dropped = frame.get("frame_windows", {}).get("dropped_windows", 0)
    retained_frames = sum(w.get("frames", 0) for w in windows)
    retained_seconds = sum(w.get("elapsed_seconds", 0) for w in windows)
    fps = retained_frames/retained_seconds if retained_seconds > 0 else frame.get("mean_fps", 0.)
    issues = []
    missing = []
    if metadata.get("workload_interrupted") or metadata.get("workload_exit_code", 0) != 0:
        issues.append("benchmark workload did not complete successfully")
    measured_windows = [w for w in windows if w.get("elapsed_seconds", 1.) >= 0.9]
    window_ids = {(w.get("start_unix_seconds"), w.get("end_unix_seconds")) for w in measured_windows}
    aligned_full = [w for w in aligned if (w["start_unix_seconds"], w["end_unix_seconds"]) in window_ids]
    required = (*HOST_LOAD, "memory_pressure_level")
    if size:
        required += ("game_cpu_percent_one_core", BACKGROUND_CPU)
    elif metadata.get("workload_cpu_expected"):
        required += ("workload_cpu_percent_one_core", BACKGROUND_CPU)
    for key in required:
        if (sum(finite_counter(s, key) for s in active) < 3
                or sum(key in w["observed_counters"] for w in aligned_full) < 0.8*len(measured_windows)):
            missing.append(key + " unavailable or insufficient")
    if not measured_windows or dropped:
        missing.append("incomplete measurement window coverage")
    interval = metadata.get("sampling_interval_seconds")
    if interval and any((w["end_unix_seconds"]-w["start_unix_seconds"]) >
                        1.5*interval*w["resource_samples"] for w in aligned_full):
        missing.append("resource sampling gaps during measurement")
    for key in (*HOST_LOAD, "memory_pressure_level"):
        if sum(finite_counter(s, key) for s in baseline) < 2:
            missing.append("baseline " + key + " unavailable or insufficient")
    if any(s.get("matching_game_processes", 0) > 1 for s in active):
        missing.append("more than one matching game process")
    if any(s.get("matching_game_processes", 0) > 0 for s in baseline):
        issues.append("matching game already active before launch")
    if (baseline_gpu := sample_mean(baseline, "gpu_busy_percent")) is not None and baseline_gpu > 15:
        issues.append("GPU active before launch; process attribution needed")
    if (baseline_cpu := sample_mean(baseline, "cpu_busy_percent")) is not None and baseline_cpu > 20:
        issues.append("CPU active before launch")
    if any(s.get(BACKGROUND_CPU, 0) > 20 for s in active):
        issues.append("substantial background CPU during measurement")
    for group in ("build", "agent", "browser", "other_hl2"):
        key = f"background_{group}_cpu_percent_one_core"
        quiet = sample_mean(baseline, key) or 0.
        if any(s.get(key, 0.) >= max(50., quiet+25.) for s in active):
            issues.append(f"observed background {group} CPU burst")
    if any(finite_counter(s, "memory_pressure_level") and s["memory_pressure_level"] != 1 for s in active):
        issues.append("memory pressure during measured frames")
    for counter in ("swapout_bytes_counter", "pageout_bytes_counter"):
        values = [s[counter] for s in active if counter in s]
        if len(values) > 1 and values[-1] > values[0]:
            issues.append(counter + " increased")
    return {"hardware": metadata, "baseline": means(baseline), "active_mean": average,
            "active_ranges": active_ranges(active),
            "active_min_available_memory_bytes": min((s["memory_available_estimate_bytes"] for s in active
                if "memory_available_estimate_bytes" in s), default=None),
            "active_max_game_rss_bytes": max((s["game_rss_bytes"] for s in active if "game_rss_bytes" in s), default=None),
            "memory_pressure_levels": sorted({s["memory_pressure_level"] for s in active if "memory_pressure_level" in s}),
            "quality_flags": issues + missing, "review_flags": issues, "missing_telemetry": missing,
            "game_pids": sorted({s["game_pid"] for s in active if "game_pid" in s}),
            "known_workloads_observed": known_interference([*baseline, *active]),
            "aligned_windows": aligned,
            "resource_sample_count": len(active),
            "sampler_mean_wall_ms": sample_mean(samples, "sampler_wall_ms"),
            "sampler_active_cpu_seconds": sum(s.get("sampler_cpu_seconds") or 0 for s in active) if any(s.get("sampler_cpu_seconds") is not None for s in active) else None,
            "sampler_active_cpu_samples": sum(s.get("sampler_cpu_seconds") is not None for s in active),
            "throughput_window": "retained frame windows" if dropped else "all post-warm-up frames",
            "throughput": throughput(fps, *size, average) if size else None,
            "within_run_associations_with_frame_ms": {key: correlation([
                (w["environment"].get(key), w.get("mean_frame_ms")) for w in aligned_full])
                for key in ACTIVE_ASSOCIATIONS},
            "within_run_resource_associations": {f"{left}_vs_{right}": correlation([
                (w["environment"].get(left), w["environment"].get(right)) for w in aligned_full])
                for left, right in (("game_cpu_percent_one_core", "cpu_busy_percent"),
                                    ("game_cpu_percent_one_core", "gpu_busy_percent"),
                                    (BACKGROUND_CPU, "gpu_busy_percent"))},
            "game_gpu_busy_ms": None,
            "caveats": ["CPU/GPU load includes the benchmark; correlation is not causation.",
                "Driver GPU busy percent is an occupancy proxy, not available FLOPS or an isolated GPU duration.",
                "GPU throughput proxy includes other GPU users; do not compare it across different GPUs as compute efficiency.",
                "macOS available memory is a free+inactive+speculative page estimate, not an allocation guarantee.",
                "CPU samples are tagged at poll time and average the preceding sampling interval; GPU driver averaging interval is unspecified.",
                "Background CPU estimates subtract measured game CPU from total host CPU. Per-group totals only include processes seen at both polls.",
                "Sampler CPU includes its child commands; samples containing a game exit are excluded from CPU accounting.",
                "These descriptive correlations have no significance test; adjacent windows are not independent.",
                "Unsupported fields remain absent/null; clock rates and available FLOPS are not measured."]}


def pair_environment(retail, advanced):
    issues = sorted(set(retail["quality_flags"] + advanced["quality_flags"]))
    missing = any("missing_telemetry" not in r or r["missing_telemetry"] for r in (retail, advanced))
    if any("missing_telemetry" not in r for r in (retail, advanced)):
        issues.append("host telemetry predates the qualification checks")
    for key in ("cpu", "logical_cpus", "memory_total_bytes", "memory_model", "adapter", "backend"):
        if retail["hardware"].get(key) != advanced["hardware"].get(key):
            issues.append("hardware differs: " + key)
    a, b = (r["baseline"].get("memory_available_estimate_bytes") for r in (retail, advanced))
    total = retail["hardware"].get("memory_total_bytes", 0)
    if a is not None and b is not None and abs(a-b) > max(512*1024**2, total*0.10):
        issues.append("baseline available memory differs materially")
    for key in HOST_LOAD:
        a, b = retail["baseline"].get(key), advanced["baseline"].get(key)
        if a is not None and b is not None and abs(a-b) > 10:
            issues.append("baseline " + key + " differs by more than 10 percentage points")
    a, b = (r.get("active_mean", {}).get(BACKGROUND_CPU) for r in (retail, advanced))
    if a is not None and b is not None and abs(a-b) > 10:
        issues.append("estimated background CPU differs by more than 10 percentage points")
    gpu_a, gpu_b = (r.get("active_mean", {}).get("gpu_busy_percent") for r in (retail, advanced))
    if gpu_a is not None and gpu_b is not None and abs(gpu_a-gpu_b) > 10:
        issues.append("active host GPU differs; inspect process-attributed GPU timing")
    return {"comparable": not issues, "flags": issues,
            "status": "insufficient_telemetry" if missing else "review_required" if issues else "comparable",
            "both_baselines_quiet": all(r["hardware"].get("quiet_baseline_observed") is True for r in (retail, advanced))}


def read_environment(path):
    if path.is_file():
        return json.loads(path.read_text(encoding="utf-8"))["summary"]
    return {"hardware": {}, "baseline": {}, "quality_flags": ["no host telemetry"],
            "missing_telemetry": ["no host telemetry"], "status": "insufficient_telemetry"}


def quiet_sample(sample):
    counters = [(sample.get("cpu_busy_percent"), 20), (sample.get("gpu_busy_percent"), 15)]
    return (all(isinstance(value, (int, float)) and math.isfinite(value) and value <= limit
                for value, limit in counters)
            and sample.get("memory_pressure_level") == 1
            and sample.get("background_build_cpu_percent_one_core", 0) < 25
            and sample.get("background_other_hl2_cpu_percent_one_core", 0) < 25)


def format_summary(result):
    def show(value):
        return f"{value:.2f}" if value is not None else "unavailable"

    fields = (
        ("Host CPU busy (%)", "cpu_busy_percent"),
        ("Host CPU idle (%)", "cpu_idle_percent"),
        ("Host GPU busy (%)", "gpu_busy_percent"),
        ("Workload CPU (% of one core)", "workload_cpu_percent_one_core"),
        ("Estimated background CPU (% of host)", BACKGROUND_CPU),
        ("Background build CPU (% of one core)", "background_build_cpu_percent_one_core"),
        ("Background agent CPU (% of one core)", "background_agent_cpu_percent_one_core"),
        ("Background browser CPU (% of one core)", "background_browser_cpu_percent_one_core"),
    )
    active = result["active_mean"]
    lines = [f"Host qualification: {result['status']}  ({result['resource_sample_count']} samples)",
             *result["quality_flags"], "", "Metric | Baseline | Measured"]
    lines.extend(f"{label} | {show(result['baseline'].get(key))} | {show(active.get(key))}"
                 for label, key in fields)
    lines.append("\nFrame-time associations (Pearson r, sample count)")
    associations = result["within_run_associations_with_frame_ms"]
    lines.extend(f"{key}: {show(value['pearson_r'])} (n={value['samples']})"
                 for key, value in associations.items() if value["samples"])
    return "\n".join(lines) + "\n"


class Monitor:
    def __init__(self, executable, interval=1.):
        if not math.isfinite(interval) or not 0 < interval <= 5:
            raise ValueError("telemetry interval must be positive and at most five seconds")
        self.interval = interval
        self.probe = Unavailable()
        self.errors = []
        if platform.system() == "Darwin":
            try:
                from bench_environment_macos import Probe
                self.probe = Probe(executable)
            except (OSError, AttributeError) as error:
                self.errors.append(type(error).__name__)
        self.metadata = {"os": platform.system(), "release": platform.release(),
                         "machine": platform.machine(), **self.probe.metadata(),
                         "sampling_interval_seconds": interval,
                         "thermal_limits_before": self.probe.thermal()}
        self.samples, self.baseline = deque(maxlen=28800), []
        self.stop = threading.Event()
        self.epoch, self.clock = time.time(), time.monotonic()

    def sample(self):
        start = time.monotonic()
        cpu_start = observer_cpu()
        try:
            data = self.probe.sample()
        except (OSError, ValueError, TypeError) as error:
            self.errors.append(type(error).__name__)
            data = {}
        end = time.monotonic()
        cpu_end = observer_cpu()
        cores = self.metadata.get("logical_cpus")
        if cores and all(finite_counter(data, k) for k in ("cpu_busy_percent", "workload_cpu_percent_one_core")):
            other = data["cpu_busy_percent"]-data["workload_cpu_percent_one_core"]/cores
            # The independent poll intervals can disagree near process startup/exit.
            if other >= -5:
                data[BACKGROUND_CPU] = max(0., other)
        cpu = cpu_end-cpu_start if cpu_start is not None and cpu_end is not None else None
        # The main thread also waits for the game: its exit may update child rusage here.
        if cpu is not None and cpu > 2*(end-start)+0.01:
            cpu = None
        return {"sampler_cpu_seconds": cpu,"unix_seconds": self.epoch+(start+end)/2-self.clock,
                "sampler_wall_ms": (end-start)*1000, **data}

    def track(self, pid, game=False):
        self.metadata["workload_cpu_expected"] = True
        if hasattr(self.probe, "target_pid"):
            self.probe.track_as_game = game
            self.probe.target_pid = str(pid)

    def __enter__(self):
        self.primer = self.sample()
        # Prefer two quiet, current samples; never wait indefinitely on a shared host.
        deadline = time.monotonic()+5
        while True:
            self.stop.wait(self.interval)
            self.baseline.append(self.sample())
            recent = self.baseline[-2:]
            quiet = len(recent) == 2 and all(quiet_sample(s) for s in recent)
            if quiet or time.monotonic() >= deadline or type(self.probe) is Unavailable:
                break
        self.baseline_history = self.baseline
        self.baseline = self.baseline[-2:]
        self.metadata["quiet_baseline_observed"] = quiet
        self.worker = threading.Thread(target=self.collect, daemon=True)
        self.worker.start()
        return self

    def collect(self):
        while not self.stop.is_set():
            start = time.monotonic()
            self.samples.append(self.sample())
            self.stop.wait(max(0., self.interval-(time.monotonic()-start)))

    def __exit__(self, *_):
        self.stop.set()
        self.worker.join()

    def finish(self, path, frame, size):
        result = report(self.samples, self.baseline, frame, self.metadata, size)
        result["sampler_errors"] = self.errors
        result["thermal_limits_after"] = self.probe.thermal()
        if self.errors:
            result["quality_flags"].append("sampler errors")
            result["missing_telemetry"].append("sampler errors")
        if any(v < 100 for limits in (self.metadata["thermal_limits_before"], result["thermal_limits_after"])
               for k, v in limits.items() if k in ("CPU_Speed_Limit", "CPU_Scheduler_Limit")):
            result["quality_flags"].append("reported CPU thermal limit")
            result["review_flags"].append("reported CPU thermal limit")
        result["status"] = ("insufficient_telemetry" if result["missing_telemetry"] else
                            "review_required" if result["quality_flags"] else "comparable")
        path.write_text(json.dumps({"summary": result, "baseline": self.baseline,
                                   "primer": self.primer, "baseline_history": self.baseline_history,
                                   "samples": list(self.samples)}, indent=2), encoding="utf-8")
        path.with_suffix(".txt").write_text(format_summary(result), encoding="utf-8")
        return result

    def finish_command(self, path, started, ended):
        """Assess host conditions over wall time for builds and loading checks."""
        windows = [{"start_unix_seconds": started, "end_unix_seconds": ended,
                    "elapsed_seconds": ended-started}]
        return self.finish(path, {"frame_windows": {"windows": windows}}, None)
