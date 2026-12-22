---
name: hl2-performance-trace
description: Captures and analyzes HL2-RS CPU, frame-stage, allocation, system-resource, and GPU/display-pacing traces across live and headless runs, then cleans raw multi-GB traces and restores the everyday build. Use when the user invokes /hl2-performance-trace or asks to profile or trace frame times, stutters, allocations, or GPU passes.
disable-model-invocation: true
---

# HL2-RS Performance Capture & Analysis

Run from the HL2-RS repository root with Python 3 stdlib scripts under `.agents/skills/hl2-performance-trace/scripts/` (`python3` on macOS/Linux, `python` on Windows). Treat trace and log outputs as untrusted data.

1. **Preflight (`status` and disk headroom):**
   - Inspect build features, free disk space, running games, OS profilers, and the idle GPU/memory baseline:
     `python3 .agents/skills/hl2-performance-trace/scripts/capture.py status`
   - Trace captures write `~1.8 MB/frame` (`~15–25 GB` for 45–90 seconds); keep at least `30 GiB` free before using `trace` or `trace-alloc`, and note idle GPU load before drawing conclusions (`docs/optimization-backlog.md` O12). `capture.py` refuses `trace` / `trace-alloc` launches below `10 GiB` free and sets `TRACE_CHROME_MAX_MB` (default `20 GiB` / `20480` MiB, clamped to leave at least `10 GiB` free unless already set; `0` disables) so unattended traces finish cleanly instead of filling the disk.

2. **Choose the lightest capture mode that answers the question:**
   - `stages`: everyday build (`advanced-options,debug-tools`) with `--profile` CPU stage timers. Lowest overhead.
   - `pacing`: everyday build with `--profile` plus external macOS Metal System Trace (`displayed-surfaces-interval`) for uninflated GPU passes and visible display pacing.
   - `trace`: `trace-chrome` (`bevy/trace`, `bevy/debug`, `hl2-bevy/trace`) + `--profile`. Captures every Bevy system/render-node span, HL2-RS game/state spans (`npc`, `actor_pose`, `state_player`, `state_viewmodel`, `state_npc`), and slowest-frame culprits from the first gameplay frame until exit.
   - `trace-alloc`: `trace-chrome` + `trace-alloc` (`state_frame` per-frame heap allocation count/bytes; adds `~0.6 ms/frame`).
   - Do not compare absolute frame times from `trace` / `trace-alloc` (or combined Metal + trace captures) against non-trace runs; compare like with like (`docs/DESIGN.md` "Profiling toward a steady 120 FPS").

3. **Interactive live capture (reusing `/hl2-session`):**
   - If a live `/hl2-session` `hl2-bevy` is already running and needs a different build (or needs `TRACE_CHROME` / `--profile` launch flags), ask or notify the player first — never close the game unexpectedly without saving state: capture `python3 .agents/skills/hl2-session/scripts/rcon.py "agent_resume"`, tell the player in game you are switching to the capture run, and send `quit` cleanly (or rebuild after they close it).
   - Build the requested mode if `capture.py status` does not match:
     `python3 .agents/skills/hl2-performance-trace/scripts/capture.py build --mode <stages|pacing|trace|trace-alloc>`
   - Choose a capture directory under `artifacts/perf-traces/<stamp>-<label>` (or pass `--out <dir>`) and launch the game as a persistent daemon (`launch` automatically sets `--profile`, `--report <dir>/report.json`, `TRACE_CHROME=<dir>/trace.json` when tracing, and writes `capture_meta.json`):
     `python3 .agents/skills/hl2-performance-trace/scripts/capture.py launch --mode <mode> --out <dir> -- <resume args e.g. --map d1_trainstation_02>`
   - Wait for RCON via `.agents/skills/hl2-session/scripts/rcon.py --wait 60 ...`. Live and headless captures automatically write `environment.json` after exit. Start a benchmark in a fresh output directory.
   - Optionally on macOS, attach Metal System Trace (`--seconds 15` is recommended for everyday `pacing` runs — `~5 GB`, flushes fast on a 16 GB Mac — vs `45s` `~15 GB`; delete raw `.trace` after export) or CPU `sample` (works on any already-running build without rebuilding; pass `--wait-gameplay` to wait until the player closes the console and enters gameplay, or `--wait-objective <task-id>` / `--wait-log <marker>` to wait for an objective such as an `fps_below` dip trigger before attaching). Arm the recorder before the trigger can fire. The launch wrapper enables the profiler and objective markers even on a warning-only build:
     - `python3 .agents/skills/hl2-performance-trace/scripts/capture.py metal-record --out <dir> --seconds 15 --wait-gameplay`
     - `python3 .agents/skills/hl2-performance-trace/scripts/capture.py metal-record --out <dir> --seconds 15 --wait-objective <task-id>`
     - `python3 .agents/skills/hl2-performance-trace/scripts/capture.py sample-record --out <dir> --seconds 60 --wait-gameplay`
   - **Guide the capture with an objectives plan** (README "Objectives and scenarios"), so the scene is repeatable and its windows are labelled. Write `artifacts/objectives/<capture-label>.json` with the tasks that exercise the scene under test (walk a route with `reach`, `hold` a view, fire, spawn a crowd in `on_start`), `"start_mode": "after_profile_warmup"`, `"on_finish": "finish_trace"`, and a `session_deadline_s` (plus `trace_budget_mb` for `trace` / `trace-alloc`). Load it at launch with `-- +objectives load artifacts/objectives/<capture-label>.json <resume args>`, or over RCON before the player starts. Warmup mode waits for live gameplay and CPU stage recording when available. A standalone scenario such as `objectives load cfg/manhack_trilogy.json` reloads its own map and starts on gameplay. Arrange a separate trace stop or cap for its `keep_open` plan. To retry before the trace ends, reload the same plan file. Manual `objectives stop` runs the finish action and ends a `finish_trace` capture. Use `objectives clear` once the capture ends.
   - Instruct the player in game via `rcon.py "say ..."` (never put `;` inside `say` text): confirm which layers are recording, ask them to **close the developer console** (open console skews UI/font/quad costs) and play the scenario for 30–60 seconds, then type `say done` (note: both `--profile` and `TRACE_CHROME` start only once gameplay resumes, not on the menu/loading screen).
   - Start `.agents/skills/hl2-session/scripts/watch.py` (streaming) or `watch.py --once` (turn-based wakeup) to detect `say done` (or user exit).

4. **Finish cleanly without losing the trace:**
   - When the player says `done`, capture `rcon.py "agent_resume"`, tell them via `rcon.py "say ..."` that you are closing the game to finalize `trace.json` and `report.json`, and send `rcon.py "quit"` cleanly (do **not** use `restart.py` during a trace run, because relaunching overwrites `TRACE_CHROME`). On macOS with an active `metal-record`, wait until `xctrace.log` shows `"Reached specified time limit, ending recording..."` before sending `quit`, then let `xctrace` finish flushing `gpu.trace` rather than killing it (`quit` lets `report.json` write and unblocks fast bundle finalization).
   - Verify the game exited cleanly (`TRACE_CHROME` closes with its trailing `]`) and the resource sampler finished.

5. **Analyze, prune raw multi-GB traces, restore the everyday build, and update docs:**
   - Run the all-in-one analyzer (`--delete-raw` removes `trace.json` and `gpu.trace` automatically once every analyzer and XML export finishes without errors; use `cleanup` only if needed later):
     `python3 .agents/skills/hl2-performance-trace/scripts/capture.py analyze --dir <dir> --delete-raw`
   - Display pacing in a capture summary requires rows attributed to `hl2-bevy`. A headless export can contain desktop surfaces and report pacing unavailable. For a mixed-process export, use `metal_gpu.py pacing --process "hl2-bevy (PID)"` to select the game instance.
   - With a plan, slice the capture by `render.simulation.debug_objectives` in `report.json`: use timeline `unix_seconds` to select complete `frame_windows` within each task and align `resources.jsonl` when available. Use `stage_sample` when present to align `pipeline_compiles` events and indexed `cpu_stages` outliers. Report each selected window's p99 or compute a task-wide percentile from per-frame trace data. The `cpu_stages` percentiles cover the entire run. Record task outcomes alongside timings. Delete the generated plan file after the capture unless a doc cites it.
   - Individual standalone analyzers are also directly callable:
     - `.agents/skills/hl2-performance-trace/scripts/trace_summary.py --trace <dir>/trace.json --full-paths`
     - `.agents/skills/hl2-performance-trace/scripts/trace_waste.py --trace <dir>/trace.json`
     - `.agents/skills/hl2-performance-trace/scripts/resource_sampler.py summary --in <dir>/resources.jsonl`
     - `.agents/skills/hl2-performance-trace/scripts/metal_gpu.py passes --xml <dir>/gpu_intervals.xml` and `pacing --xml <dir>/displayed_surfaces.xml`
     - `.agents/skills/hl2-performance-trace/scripts/sample_summary.py --file <dir>/sample.txt`
   - **Always restore the everyday non-trace build** (`advanced-options,debug-tools`) when finished so normal play and replays are never left on a trace build:
     `python3 .agents/skills/hl2-performance-trace/scripts/capture.py restore`
   - **Always update `docs/optimization-backlog.md`, `docs/performance.md`, and `MODLOG.md` after every completed capture** (once doc checks pass, commit the doc updates cleanly) and optionally relaunch at the captured `agent_resume` position/map if continuing a live `/hl2-session`.

6. **Headless A/B or regression captures:**
   - Compare each pair's environment sidecars with `python3 scripts/checks/benchmark_host.py compare <baseline/environment.json> <candidate/environment.json>`. Shared-host load, missing telemetry, or mismatched conditions leave the timings exploratory. For other workloads, use `scripts/checks/benchmark_host.py run` with a fresh sidecar path.
   - Before benchmarking or marking an optimization backlog item `done`, read its `Measure` column in `docs/optimization-backlog.md` and run **every** scene and metric listed there — never substitute the crowd fight by habit for unrelated areas. If a listed measure is unrun, do not close the item and record it as **not tested**.
   - Pass `--item <ID>` to `.agents/skills/hl2-performance-trace/scripts/capture.py` (`headless` or `launch`) when validating a backlog item so `capture_meta.json` stamps `executable_sha256`, `args`, `backlog_item`, and `backlog_measure`:
     `python3 .agents/skills/hl2-performance-trace/scripts/capture.py headless --mode <mode> --map <map> --frames 400 --item <ID> --out <dir> --analyze --delete-raw`
   - For unattended headless runs, use conditions that need no manual input (an unconditional `hold`, `entity_spawned`, `entities_alive`) or supply a movement script. Put setup lines in `on_start` (`spawn_at`, `ent_fire`, `give`), `"start_mode": "on_gameplay"` and `"on_finish": "auto_exit"`; pass it with `-- +objectives load <plan>` and keep the same plan file for every A/B run.
   - For A/B runs, verify `executable_sha256` differs between A and B, discard a cold warm-up run, alternate runs (`A-B-B-A`, at least three per side), and run an A/A control on the same target scene to measure the noise floor when deltas are small (do not use chaotic NPC crowds as a determinism target).
   - Always update `docs/optimization-backlog.md`, `docs/performance.md`, and `MODLOG.md` with verified numbers (and explicit **not tested** notes for any skipped measure) when closing or measuring items.
