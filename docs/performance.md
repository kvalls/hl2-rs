# Performance measurements - 2026-10-05

## Body removal in isolation (2026-12-31)

Ryzen 7 3700X, RTX 3070, Windows 11. One optimized CPU test thread, no renderer.
Twelve measured samples per case after two warmups. Compared the same removal code
with a copied collider list and a full ID search, with a borrowed list, and with both
the borrowed list and a search restricted to the existing runtime ID range. Timed only
the removals. Each sample checked surviving bindings, colliders, bodies and materials.
Medians below are ns per body in a batch of 16 boxes.

| Unrelated ordinary IDs | Copied | Borrowed | Borrowed and restricted | Paired middle half vs copied |
|---:|---:|---:|---:|---:|
| 0 | 711.2 | 637.5 | 681.2 | −5.8% to −1.3% |
| 128 | 1,518.8 | 1,240.4 | 914.1 | −47.5% to −36.1% |
| 1,024 | 5,462.5 | 5,361.2 | 752.3 | −86.6% to −84.3% |

With no ordinary IDs the range lookup added work compared with borrowing alone.
With 128 and 1,024 IDs the combined change was quicker in all twelve box batches.
The synthetic ID counts are controls, not measured map populations. This test excludes
the projectile update, world stepping and rendering.

## Packaged station 02 plaza walk (2026-12-31)

Windows 11, Ryzen 7 3700X, RTX 3070, Vulkan, 1600 × 900 windowed, uncapped, muted.
Compared the preceding release with `083c5183`. Both ran the same 1,150-tick script
with profiling, the same settings, shaders and plugin selections. Excluded one warmup
per build. Paired values are mean frame times in ms for each launch.

| Pair | Order | Earlier release | Updated release | Difference |
|---|---|---:|---:|---:|
| 1 | Earlier first | 7.653 | 7.294 | −0.359 |
| 2 | Updated first | 7.168 | 7.392 | +0.224 |
| 3 | Earlier first | 6.416 | 6.554 | +0.138 |

The medians of the three means were 7.168 and 7.294 ms. All nine labels and the
player path and health matched. The direction of each difference followed the
change in background CPU use, which ranged from about 39% to 54% during measurement.
The host was busy at startup, and memory pressure data was unavailable. Stage sampling
starts after a frame count, so even the fixed-tick call counts in the measured window
differed. These are exploratory timings. No change in frame rate can be attributed to
the sight or projectile work from these pairs.

## Reading the posed sight origin (2026-12-31)

Ryzen 7 3700X, RTX 3070, Windows 11. Single-threaded optimized test, 15 alternating
pairs, 4,096 passes over 34 synthetic actors per path. The control reused the precomputed
standing point. The trial checked for an occupied activity and looked up the eyes in the
existing collider sample when needed. Both used the same compiler barriers. The mixed
case had four actors in an occupied activity. Times exclude ray casts and pose sampling.

| State | Standing ns/lookup | Trial ns/lookup | Paired median added µs/34 |
|---|---:|---:|---:|
| Before first pose | 1.59 | 20.91 | 0.650 |
| All ordinary | 1.67 | 8.76 | 0.239 |
| Mixed | 1.68 | 19.88 | 0.628 |
| All occupied, cached | 1.65 | 93.07 | 3.108 |
| Disabled | 1.43 | 19.74 | 0.611 |
| Overridden | 1.32 | 17.67 | 0.558 |
| Restored | 1.30 | 87.60 | 2.930 |

This is the cost of a lookup on a shared one-bone rig. The game skips the lookup for an
observer that already failed the player distance, view cone or attention tests.

## Projectile pool maintenance (2026-12-31)

Ryzen 7 3700X, RTX 3070, Windows 11. Single-threaded optimized test, no renderer.
Twelve alternating pairs used the same projectile step and physics queries. The control
snapshotted all bodies and searched the survivors. The revised pass keeps the vector
and records only the retiring handles after each step. Times are median ns per tick.
The last column is the interquartile range of the percentage change within pairs.

| Case | Bodies | Control | Revised | Paired middle half |
|---|---:|---:|---:|---:|
| Empty | 0 | 103.8 | 75.7 | −36% to −10% |
| Flight | 1 | 419.6 | 249.2 | −43% to −38% |
| Flight | 16 | 5,293.8 | 4,046.0 | −25% to −20% |
| Flight | 100 | 40,985.2 | 32,972.2 | −22% to −13% |
| Removal | 1 | 6,912.5 | 6,487.5 | −27% to +1% |
| Removal | 16 | 72,137.5 | 82,691.7 | −8% to +33% |
| Removal | 100 | 535,312.5 | 488,587.5 | −22% to +15% |

Flight was quicker in 35 of 36 pairs. Removal results varied in both directions. The
16-body removal median increased and only four of its twelve pairs improved. These
measurements predate the separate held-body flag cleanup. They do not measure frame rate.

## Impacts of physics objects (2026-12-30)

Ryzen 7 3700X, Windows 11, release, no other build or game. `benchmark_station02_physics_step` (owned
`d1_trainstation_02`, 65 bodies, 300 steps at rest and 300 after all were pushed), the code before and after the impacts
of session 100 in turn, six runs each. Medians of the six runs, in ms per 15 ms step:

| | mean | median | p95 | max |
|---|---|---|---|---|
| At rest, before | 0.042 | 0.035 | 0.074 | 0.100 |
| At rest, after | 0.054 | 0.050 | 0.110 | 0.200 |
| All pushed, before | 0.183 | 0.121 | 0.554 | 0.933 |
| All pushed, after | 0.205 | 0.138 | 0.510 | 1.009 |

A step costs 0.01 to 0.02 ms more, about a thousandth of the time it has. Frame rate in play: **not tested**.

## Station effects on Windows (2026-12-29)

Ryzen 7 3700X, RTX 3070, Windows 11, Vulkan, release, 1280 × 720, full HDR, high shadows,
world water, trilinear filtering and motion blur. Runs used `--uncapped --profile` with the
developer overlay, no parallel builds or games, and one editor open. Each scene used one
warm-up per build, followed by A B B A A B. Columns show the median of three run means and
the medians of their p95 and p99 upper bounds, in ms. The Windows host provider returned
insufficient telemetry, even for the adjacent A repeats. The measurements describe these
runs only. Background load could account for the differences.

The cable control used the same executable from `fbffb28c` and the same 20 other shaders.
Only `rope.wesl` changed. The camera in `d1_trainstation_03` was at (-4455, -4933, 301),
yaw -78, looking 13 degrees down for 700 ticks. The rope pipeline reported the requested
sample counts. Consecutive baseline means without MSAA were 7.62 and 7.80 ms. At 4× they
were 7.05 and 7.09 ms.

| Scene | Before, mean / p95 / p99 | After, mean / p95 / p99 |
|---|---|---|
| Apartment cable, MSAA off | 7.80 / 12 / 19 | 7.14 / 11 / 14 |
| Apartment cable, 4× MSAA | 7.09 / 11 / 14 | 7.03 / 10 / 13 |

The next comparisons use the same host and alternating order without MSAA, comparing
`fbffb28c` with release `db00e1269d09dcea` (lighting, decals, visibility and glass together).
Treat these as whole scene timings. The 670-tick apartment run includes a forced break at tick
285 to exercise fragments. It cannot establish whether the throw alone breaks the glass.
The other two cameras remained still for 700 ticks.

| Scene | Before, mean / p95 / p99 | After, mean / p95 / p99 | Median prop loading, before / after |
|---|---|---|---|
| 03, apartment TV and fragments | 6.47 / 9 / 12 | 6.56 / 10 / 12 | 195 / 232 |
| 04, door at (-7365, -3996, 445) | 5.40 / 8 / 10 | 5.51 / 8 / 10 | 157 / 208 |
| 05, office at (-13564, -110, 66) | 6.61 / 11 / 14 | 5.42 / 8 / 10 | 270 / 342 |

Prop loading runs once per map. The slowest 04 prop load took 523 ms, against 196 and
208 ms on the two other measured candidate runs. Median request-to-install times for 03
were 1,148 and 1,157 ms. For 04 they were 1,070 and 1,065 ms, and for 05 they were
1,436 and 1,563 ms. Profile the lighting work separately before attributing the difference
to any one change.

## Windows before and after PR #5, direct drawing, and two stutters (2026-12-27)

Windows 11, Ryzen 7 3700X, RTX 3070, Vulkan, release builds, a 1920x1080 window on the second monitor, muted,
`--uncapped --profile`, one settings file for every build (full HDR, no antialiasing, trilinear, world water, high
shadows, motion blur). Builds alternate, one run of 15 s a side and scene; another editor was open throughout, repeats
of the same build agree to 0.4 ms, once to 0.9. Frame time in ms, mean / 99th percentile / slowest.

| Scene | Main (session 84) | Main (session 87) | PR #5 merged | With direct drawing |
|---|---|---|---|---|
| Plaza, `d1_trainstation_02` | 17.0 / 35 / 77 | 16.9 / 32 / 50 | 9.4 / 12 / 13 | 5.9 / 9 / 13 |
| The same, on foot | not measured | 17.9 / 41 / 56 | 8.5 / 13 / 20 | 5.9 / 9 / 13 |
| The same with 24 metrocops | not measured | 26.1 / 44 / 61 | 11.5 / 16 / 27 | 6.9 / 11 / 14 |
| Canal, `d1_canals_01` | not measured | 16.9 / 34 / 45 | 11.6 / 15 / 29 | 6.5 / 12 / 21 |
| Coast road, `d2_coast_03` | not measured | 24.0 / 30 / 35 | 17.3 / 21 / 21 | 7.5 / 11 / 16 |

**Direct drawing is the default on every adapter now.** Until this day only the M1 Pro had it, by name. Bevy writes
four buffers for every indirect batch set, in every view and phase, and wgpu makes a staging buffer for each write. Our
materials are not bindless, so nearly every mesh is a batch set of its own (1,191 meshes and 966 materials on the
plaza), and the render thread spent most of its frame on them while the graphics card waited: all timed GPU passes
together take under 1.5 ms here. Stage means in ms, indirect to direct:

| Stage | Plaza | Coast road | 24 metrocops |
|---|---|---|---|
| `render_write` | 1.29 to 0.05 | 4.05 to 0.05 | 1.90 to 0.05 |
| `render_bindgroups` | 1.32 to 0.32 | 3.61 to 0.36 | 1.85 to 0.31 |
| `render_graph` | 3.96 to 2.71 | 6.79 to 4.27 | 4.90 to 3.01 |

The cost is the processor's and does not depend on the adapter, so the choice by name is gone; `HL2RS_DIRECT_DRAW=0`
goes back to indirect drawing. Other adapters and drivers are **not tested**.

### Two places where frames were uneven

`perf_record` along the route of `d1_canals_01` named the seconds, and new marks inside `sim_sounds` and `effects` the
parts. Both sides below draw directly; one run a side, the first three rows from 62 s of the route, the last from
standing at the canal.

| `d1_canals_01` | Before | After |
|---|---|---|
| Frame, 95th / 99th percentile | 11.3 / 14.0 ms | 8.5 / 10.5 ms |
| Frames over 11.1 ms | 471 of 10,079 | 76 of 10,285 |
| Slowest `effects` | 13.6 ms | 2.6 ms |
| Slowest game step | 16.2 to 16.9 ms (four runs) | 6.7 ms |

- **The suit at the start of the map.** `models/items/hevsuit.mdl` is the only installed pickup without physics. It got
  a tumbling body from its drawn mesh (2,838 triangles), and every contact asked the mesh for the material it touched
  by testing the whole mesh again for each of its triangles: up to 8.8 ms a contact, several in one step. Such an item
  stands still now, as in the Source SDK, and the search looks at each triangle's box once. Bullet marks on models use
  the same search. 65 campaign maps place a suit; in 41 it was free to tumble. The body came with `22feb75a` (loose
  pickups get physics, 2026-11-25), the question at every contact with `d090a4f2` (scrape sounds, 2026-12-14); the
  slow search is as old as the bullet marks (`c0855a75`, 2026-10-05), and `35e4bd17` gave an index to the world only.
- **A person between the player and the sun.** The sun's 16 lines of sight each posed every triangle of the models near
  them again (`fc65ebec`, 2026-12-13). On the stairs at `-367 -6854 520` a metrocop stands there. A model is posed once
  now, only the triangles the lines can meet are kept, and the result is the same.

```
bin/hl2-bevy --mute --map d1_canals_01 --route test-inputs/routes/d1_canals_01.json --ticks 4135 --uncapped \
  --profile --report artifacts/canals.json +perf_record artifacts/canals.jsonl
```

### Where the last slow frames come from on Windows

Between two frames the main thread was one stage, `main_schedule.outside`. A profile now names its parts:
`outside_wait` (the render thread is not done yet), `outside_extract` (copying the frame for it) and `outside_events`
(the window's event loop). The render thread's remainder is named too: `render_commands`, `render_sort`,
`render_cleanup`. The report keeps the eight slowest samples of every stage. 62 s of five routes, direct drawing, both
fixes above, uncapped; ms:

| Route | Frame, mean / p95 / p99 / max | Game step, mean / p99 / max | `outside_events`, mean / p99 / max | Of the 8 slowest frames, mostly event loop |
|---|---|---|---|---|
| `d1_trainstation_02` | 5.9 / 7.9 / 9.2 / 17 | 2.3 / 3.5 / 5.2 | 0.36 / 2.9 / 12 | 5 |
| `d1_trainstation_03` | 6.6 / 9.5 / 13.0 / 464 | 2.5 / 3.5 / 171 | 0.60 / 6.0 / 457 | 5 |
| `d1_trainstation_05` | 5.8 / 8.5 / 11.0 / 18 | 1.9 / 2.8 / 4.4 | 0.44 / 4.6 / 13 | 4 |
| `d1_trainstation_06` | 5.2 / 7.0 / 9.0 / 19 | 1.4 / 2.2 / 5.1 | 0.45 / 4.5 / 14 | 6 |
| `d1_canals_01` | 6.6 / 9.8 / 12.8 / 278 | 2.5 / 4.0 / 7.4 | 0.71 / 5.8 / 271 | 7 |

- **The event loop waits for Windows, not for the game.** Bevy's window library draws a frame only when Windows sends
  the window a paint message, so every frame makes a few calls into the window system. Those take turns with every other
  program on the desktop. The same calls in an empty window without the game, on the same busy desktop: asking for the
  repaint 0.17 ms in the median and 1.6 at the 99th percentile, the paint message 0.25 and 3.2, once 165 ms. An editor,
  monitoring tools and a chat program were open. No shader was compiled near these frames. Changing it needs a
  different event loop than Bevy's; closing other programs should help (**not tested**).
- **One step of 171 ms** on the stairs of `d1_trainstation_03` was in the scene stage. It did not come back in three
  recorded runs and one with the main thread's stack sampled (slowest scene stage 1.5 ms), so its cause is not known.
- **One thread instead of many for a schedule's small jobs (O61).** `PostUpdate`, `ExtractSchedule` or `Render` on
  Bevy's single-threaded executor, two alternating rounds each, mean frame in ms against the default:

| Scene | Default | `PostUpdate` | `ExtractSchedule` | `Render` |
|---|---|---|---|---|
| 24 metrocops | 7.15 | 7.11 | 7.37 | 6.99 |
| Plaza | 6.11 | 5.94 | 6.18 | 5.83 |

  Repeats differ by up to 0.17 ms. Extraction gets slower, `PostUpdate` is within the noise here (0.22 ms on the
  M1 Pro), and `Render` was the fastest in all four rounds, by 0.13 to 0.29 ms. Nothing was changed yet.
- **Thread priority (O34).** 24 metrocops, two alternating rounds each; the busy machine has ten threads of another
  program at full load on the 16 of the Ryzen 7 3700X. Frame in ms, mean / p95 / p99 / slowest:

| Machine | Scheduler class and raised level (as shipped) | Raised level alone | Neither |
|---|---|---|---|
| Quiet | 7.3, 7.2 / 11, 10 / 13, 13 / 17 | 7.2, 7.2 / 10, 10 / 12, 11 / 15 | 7.2, 7.2 / 10, 10 / 12, 12 / 17 |
| Busy | 9.4, 9.5 / 13, 13 / 17, 17 / 33 | 9.5, 9.5 / 14, 14 / 17, 18 / 32 | 10.7, 10.9 / 18, 18 / 27, 29 / 69 |

  It costs nothing on a quiet machine and takes a third off the slow frames on a busy one, so it stays.

## Map loads: shader and audio waits (2026-12-27, O49)

Apple M1 Pro, macOS Metal, release builds, hidden and muted at 1280x800. Time from the request until the map can be
played: installed, warm-up over and no pipeline waiting (`request_to_settled_ms`, new in the report's campaign
history). Builds alternate; medians of three runs, one run for a first start. A first start has an empty Metal
shader cache (a bundle id never used before) and none of the installation in the file cache.

| Load | First start, before | after | Files not cached, before | after | Hot, before | after |
|---|---|---|---|---|---|---|
| `background01` (menu) | 15.1 s | 7.5 s | 0.87 s | 0.62 s | 0.79 s | 0.55 s |
| `d1_trainstation_01`, first of the process | 23.0 s | 9.5 s | 2.26 s | 1.56 s | 2.06 s | 1.36 s |
| `d1_trainstation_02`, second | 4.3 s | 2.4 s | 1.59 s | 1.20 s | 1.48 s | 1.19 s |
| `d1_trainstation_02` again | 1.6 s | 1.2 s | 1.38 s | 1.02 s | 1.26 s | 1.02 s |

Request to installed, hot: 245 to 224 ms (background), 807 to 555, 661 to 440 and 691 to 425 ms. Peak memory of the
background fell from 1.97 to 1.57 GB; that of the gameplay loads did not change beyond the noise (5.65 and
5.58 GB hot). The table is of the build before the review fixes; one confirming run of the final build gave 7.8 s and
9.1 s for the two first starts and 0.54, 1.42, 1.25 and 1.15 s hot.

Where a first start of `d1_trainstation_01` spends its hold now, in one probe: 3.9 s in about 46 pipelines of Bevy
itself, one after another; 2.7 s in 102 material pipelines on all cores; 0.10 s composing their 73 variants; 0.16 s in
Bevy's own pass over them. Hot, the same steps take 85, 33, 106 and 163 ms.

Frame time, `d1_canals_03`, 1500 uncapped frames, two rounds: mean 6.34 and 6.40 ms before, 6.46 and 6.19 ms after,
and no pipeline compiled in play in any run.

## Stage 5: what the crowd `PostUpdate` and the held weapon are made of (2026-12-26)

Apple M1 Pro, macOS Metal, release builds of `f40b3381`, headless, muted, `--uncapped --profile`,
3456x2168, the O56 settings file. Attribution only, nothing tuned. Three alternating runs per case
after a discarded warm-up. Host records: of 32 runs 18 `review_required`, 12 `comparable`, 2 `insufficient_telemetry` (an agent process used about a fifth of one core
before and during the session); repeats agree to about 0.2 ms except as
noted. The first crowd run with the default executor (10.39 ms) is left out as disturbed.

### A. `PostUpdate` on the main thread

One trace per scene, `PostUpdate` wall time split among the systems running (a temporary log line
listed the schedule's 209 systems). Traced `PostUpdate` is 2.85 ms static and 6.09 crowd against
2.24 and 5.36 untraced, so traced figures are 27% (static) and 14% (crowd) high. The five timed stages
(animation, entity shadows, effects, eyes, HUD) leave 2.36 ms untimed on the untraced crowd, as the
2.34 of stage 2. Traced, ms a frame:

| Part of the untimed time | Static | Crowd | Grows with NPCs |
|---|---|---|---|
| No `PostUpdate` system running | 0.61 | 0.54 | No |
| Bevy visibility, bounds, lights (CPU culling 0.22 and skinned bounds 0.16 on the crowd) | 0.43 | 0.60 | Some |
| Bevy material and mesh change checks, one or two per material type | 0.36 | 0.35 | No |
| Bevy transform propagation and dirty trees | 0.20 | 0.27 | Some |
| `studio_decals::present` | 0.00 | 0.22 | With combat (decals) |
| `audio::queue` | 0.05 | 0.19 | Yes |
| `present_lighting` (`model lighting`, already a stage) | 0.01 | 0.14 | Yes |
| `visibility::present` (`source_pvs`, already a stage) | 0.04 | 0.11 | Some |
| Applying deferred commands | 0.12 | 0.14 | No |
| Shells, body swaps, state trace, runtime spawns, LOD | - | 0.15 | - |
| Smaller hl2-rs systems | - | 0.14 | - |
| Smaller Bevy systems | 0.09 | 0.09 | - |

The named rows, the whole no-system-running row among them, cover 92% of the 2.95 ms traced
untimed time; 0.23 ms is spread over small systems. Of that row only 0.22 ms untraced is shown to be
the executor (below); the rest is inferred to be hand-off, run conditions and trace overhead.

- Timed stages, traced, static to crowd: animation 0.12 to 1.38, shadows 0.11 to 0.74, effects 0.20 to
  0.54, eyes 0.25 to 0.31, HUD 0.13 to 0.17.
- **Waiting.** Nothing in `PostUpdate` waited for the render thread or the GPU: in the gaps the main
  thread ran almost no traced span, and that wait is in `main_schedule.outside`. The gaps are partly
  the multithreaded executor handing systems to workers. The schedule has little parallel work: the
  system times add up to 2.81 ms in a 2.85 ms schedule (static), 6.36 in 6.09 (crowd).
- **Single-threaded executor** (temporary switch, untraced, not committed): `PostUpdate` 2.24 to
  2.02 ms static and 5.36 to 5.13 crowd. `frame_total` static 6.09 to 6.05 (GPU-bound); crowd 9.41
  to 9.27 (the main thread gets shorter and the fence wait longer).
- **No new `--profile` stages.** Scopes cannot reach the executor gaps or Bevy's systems, and the
  two large untimed hl2-rs systems are functions already over the 100-line limit (171 and 149 lines).
- **Not tested:** whether any system's own parallel tasks wait on busy workers, and Windows.

### B. A held weapon on Canals

Eye `320 -6400 520`, yaw 94, pitch -10, flashlight off. `frame_total` mean / p95 / p99, ms:

| Case | Frame | GPU busy mean (p99), one Metal trace each | Main thread |
|---|---|---|---|
| No weapon | 7.43 / 8.18 / 8.82 | 6.55 (6.73) | 3.92 |
| Crowbar | 9.36 / 10.73 / 12.33 | 8.68 (10.17) | 4.12 |
| Crowbar, viewmodel motion blur off | 8.18 / 8.92 / 9.46 | 7.43 (7.89) | 4.11 |

The crowbar's p99 includes one run with 14.80 (the others 11.56 and 10.64). The cost is GPU time:
the main thread grows by 0.2 ms and the render-thread stages by a few hundredths each.

GPU pass time the weapon adds, ms a frame (passes overlap; GPU busy is the total):

| Pass | Blur on | Blur off |
|---|---|---|
| Viewmodel camera `main_pass_3d`, fragment and vertex | 1.26 | 0.74 |
| Depth and motion `early prepass` of the viewmodel camera | 0.47 | - |
| `weapon_reduce_4`, `weapon_reduce_32`, dilate, blur (in 53% of frames) | 0.38 | - |
| Mesh preprocessing and blits | 0.13 | 0.11 |

- **Viewmodel motion blur costs 1.18 ms of frame time** (measured on and off).
- **The blur is uneven**: the reduce, dilate and blur passes run in 53% of frames, so their 0.38 ms
  average is about 0.7 ms in each frame that has them.
- **The rest of the weapon costs 0.71 ms**, split by a temporary switch (not committed) that kept the
  viewmodel camera on with no weapon, three alternating runs, all with its blur off: no weapon
  7.39 ms, camera forced on 7.54, crowbar 8.10. **The camera alone costs 0.15 ms; drawing the model
  0.56 ms.** A trace of the forced case shows the third main pass with a vertex interval and no
  fragment interval: with nothing drawn, the GPU does not load or resolve the frame. So the empty
  camera cannot size that reload. That most of the 0.56 ms (0.71 ms of pass fragment time) is the
  reload and resolve of the whole 4x MSAA HDR frame for a small model is a **guess**.
- Bloom moves to the viewmodel camera; it does not run twice.

### Causes by the time a fix could save

| # | Cause | Saving, ms a frame | Evidence | Simplest fix that keeps the picture |
|---|---|---|---|---|
| 1 | Viewmodel motion blur: prepass, costlier pass, blur chain (O59) | up to 1.18 with a weapon | Fact | Keep the effect and limit its prepass and passes to the weapon's screen rectangle (guess that the picture and the saving hold). |
| 2 | Second camera for the viewmodel (O60) | up to 0.71 with a weapon (camera 0.15, model draw and its pass 0.56) | Cost fact, make-up of the 0.56 guess | Draw the viewmodel at the end of the world's last pass with a compressed depth range, so the frame is not loaded and resolved again (guess). |
| 3 | Crowd `PostUpdate` in Bevy bookkeeping: visibility, bounds, transforms, change checks (O61) | about 1.1 present, no saving shown | Fact for the time | Give the visibility and change checks less to look at: fewer visible-checked entities (guess). |
| 4 | Multithreaded executor on a schedule with almost no parallel work | 0.22 main thread, 0.14 frame in the crowd | Fact | Run `PostUpdate` on the single-threaded executor; one line, after checking that no system relies on parallel timing. |
| 5 | `studio_decals::present` on the crowd | about 0.2 | Fact for the time | Skin only the hit triangles, or move the skinning off the main thread (guess). |

Causes already in stage 2 (animation 1.37, shadows 0.77, effects 0.39 ms untraced) are unchanged.

## Stage 2: the largest costs at maxed settings (2026-12-25)

Apple M1 Pro, macOS Metal, release build of the O56 fix, headless, muted, `--uncapped --profile`,
3456x2168, the O56 settings file (video block unchanged by the runs). Static spawn, `quiet.json`,
`door-glass.json` and the crowd CPU stages are the O56 runs. New today: Canals with the flashlight and
a full crowd trace (the earlier one covered 198 frames at the end of the run).

`d1_canals_01` views, three runs each, one discarded warm-up; `frame_total` mean / p95 / p99 in ms.
The flashlight is turned on by `give item_suit; impulse 100` in a movement script, with
`sv_infinite_aux_power 1`; the eye stays still and **no weapon is held** (with one: below).

| View (eye, yaw, pitch) | Flashlight on | Off |
|---|---|---|
| Outdoors along the canal, `320 -6400 520`, 94, -10 | 8.34 / 9.03 / 9.34 | 7.28 / 7.96 / 8.27 |
| Lamp wall, `607.53 -8173.45 -25.545`, 0, 0 (the beam fills the wall) | 4.19 / 4.67 / 5.00 | 3.06 / 3.73 / 4.08 |

Host records of those 12 runs: 9 `comparable`, 1 `insufficient_telemetry`, 2 `review_required`. The
2026-12-02 figure of 9.73 ms is GPU busy p99 over a route walked in a live window with the key pressed
by the player. The nearest number here is the traced GPU busy p99 of the outdoor view, 8.29 ms, from
another view and without a weapon, so the two are not a comparison.

**With a weapon held** (crowbar), the same outdoor view and method on the build that fixed the black
surfaces (below), 3456x2168, three runs each after a warm-up, mean / p95 / p99 in ms:

| Outdoors along the canal | Flashlight on | Off |
|---|---|---|
| Crowbar held | 10.35 / 11.25 / 11.64 | 9.21 / 10.06 / 10.42 |
| No weapon, one control run each, same build | 8.32 / 9.03 / 9.39 | 7.28 / 7.93 / 8.24 |

The weapon costs about 2 ms a frame (viewmodel camera, its passes and motion blur; not split
further), so this view is over 8.33 ms with the flashlight off as well. The fix costs nothing: one run
each with the light off took 9.14 ms before it and 9.19 after. Host records of the six runs: 4
`comparable`, 2 `insufficient_telemetry`.

**The black surfaces with a weapon, fixed 2026-12-25.** The last 3D camera copies the picture into the
game frame. When a weapon first came out, the viewmodel camera did so with Bevy's default output mode,
which alpha-blends every camera after the first over a cleared frame. Opaque surfaces keep the depth
under the nearest water plane in alpha, 0 above it, so walls and props turned black on any map with
fogged water below the eye (seen on `d1_canals_01` and `d2_coast_01`; `d1_trainstation_02` has no such
water and was right). Default settings and maxed ones without
motion blur, MSAA or HDR showed it too. The copy now always replaces the frame. The tables
below were taken without a weapon and miss the cost of the viewmodel.

GPU ms per frame by pass, fragment plus vertex, Metal System Trace (one trace per scene). Passes
overlap, so they do not add up to GPU busy. A dash is a pass that was not among the listed rows.

| Pass | Static | Quiet | Door glass | Crowd | Canals out, lit | Canals out, off | Lamp, lit |
|---|---|---|---|---|---|---|---|
| `main_pass_3d` | 2.94 | 2.94 | 4.34 | 6.61 | 3.98 | 3.17 | 3.11 |
| `main_transmissive_pass_3d` | 1.75 | 1.75 | 1.38 | 2.08 | 1.55 | 1.58 | - |
| `simple_pass_3d` (sky, water reflection, monitor views) | 0.73 | 0.73 | - | 0.82 | 1.39 | 1.39 | - |
| `source_bloom` | 0.45 | 0.45 | 0.36 | 0.74 | 0.55 | 0.56 | 0.41 |
| Blits | 0.27 | 0.26 | 0.22 | 0.45 | 0.26 | 0.26 | - |
| Spot shadow | - | - | - | - | 0.12 | - | 0.06 |
| GPU busy, mean | 5.96 | 5.96 | 6.37 | 9.51 | 7.79 | 6.59 | 3.93 |
| GPU busy, p99 | 6.40 | 6.36 | 6.76 | 10.67 | 8.29 | 7.01 | 4.32 |
| Frames over 8.33 ms | 0/843 | 1/695 | 0/673 | 438/438 | 2/540 | 1/743 | 0/1086 |

CPU ms per frame, means. Main thread is the sum of the main schedules; `fixed_simulation` and the
`sim_*` stages are per tick times ticks per frame.

| | Static | Quiet | Door glass | Crowd |
|---|---|---|---|---|
| `frame_total` (p95 / p99) | 5.99 (6.34 / 6.51) | 6.01 (6.38 / 6.58) | 6.44 (6.80 / 7.03) | 9.28 (11.97 / 14.77) |
| Main thread | 2.97 | 2.9 | 3.3 | 8.2 |
| of which `PostUpdate` | 2.15 | 2.13 | 2.33 | 5.28 |
| of which fixed loop | 0.50 | 0.49 | 0.65 | 2.51 |
| `render_prepare` / `render_assets` | 0.75 / 0.33 | 0.74 / 0.32 | 0.72 / 0.32 | 1.17 / 0.65 |
| `render_graph` (includes the GPU fence wait) | 3.92 | 3.97 | 4.47 | 4.04 |

**Crowd: what sets the frame.** Main thread, render thread and GPU overlap: 8.2 ms of main
schedules, about 3.7 ms of render-thread stages outside `render_graph` and about 9 ms of GPU busy fit
in a 9.3 ms frame. In the untraced runs the main thread is slightly ahead: 8.2 ms plus 1.1 ms of
`main_schedule.outside`, which is what that stage also reads when the main thread is far slower than
the rest (inferred: extraction and waiting are not timed apart). The GPU reads 8.9 ms in the O56
trace, which covered only the end of a run, so it does not match the whole-run CPU means; in today's
traced run (10.49 ms frames, 1.84 outside) the GPU, 9.5 ms, was ahead. Both are over 8.33 ms, so
fixing one alone will not reach the target. A shorter O56 window without MSAA fell from 10.29 to
7.33 ms, with the main thread also falling from 7.8 to 6.35. Which side the slowest frames come from
is **not tested**.

**Ranking.** ms per frame; GPU rows are pass time, CPU rows main-thread time. Rows overlap (CPU with
GPU, the flashlight with the main pass), so they do not add up.

| # | Cost | Scene | ms | Backlog row |
|---|---|---|---|---|
| 1 | Main pass shading | Crowd; door glass; Canals outdoors; lamp; static | 6.61; 4.34; 3.98; 3.11; 2.94 | O1 (of which 1.1 to 1.5 of the static and door figures unattributed: none) |
| 2 | `PostUpdate` on the main thread | Crowd | 5.28: animation 1.33 (face flex 0.31 inside), entity shadows 0.76, effects 0.38, eyes 0.30, HUD 0.17, unattributed 2.34 | O6 for animation; the rest none |
| 3 | Fixed simulation | Crowd | 2.36 (3.87 a tick): physics 0.56, AI 0.51, scene 0.42 | O58, O31, O40; AI none |
| 4 | Transmissive pass and its frame copy | Crowd; static; Canals; door glass | 2.08; 1.75; 1.55; 1.38 | O57 static (the halo costs 1.49 GPU busy); O55 door glass; crowd and Canals cause not separated |
| 5 | `simple_pass_3d` | Canals; crowd; static | 1.39; 0.82; 0.73 | none |
| 6 | Flashlight (`frame_total`, on minus off) | Lamp wall; Canals outdoors | 1.13; 1.06 | none |
| 7 | Bloom | Crowd; Canals | 0.74; 0.55 | none |

Over 8.33 ms: the crowd (mean 9.28) and Canals outdoors with the flashlight (mean 8.34, p99 9.34) or
with a weapon held (mean 9.21, with the flashlight 10.35).
**Not tested** then: a live window and pacing, Windows, a flashlight route in motion, GPU passes with a weapon (since done, stage 5),
the pass split of the lamp view without the light.

## The main pass cost: two shader traps (2026-12-25, O56)

Apple M1 Pro, macOS Metal, release builds, headless, muted, `--uncapped --profile`, 3456x2168, the
owner's maxed settings (4x MSAA, full HDR, anisotropic 16x, viewmodel motion blur) from one file.
Before is `c50e4061`, after is the fix; order before, after, after, before, before, after. Means of
three runs, `frame_total` in ms (p95); the crowd leaves out its first pair, which ran cold (39.30 and
10.11 ms). 2026-12-05 is one run of `4c578542` in the same session.

| Scene | 2026-12-05 | Before | After |
|---|---|---|---|
| Static spawn, `d1_trainstation_02` | 3.27 (3.73) | 22.92 (23.40) | 6.00 (6.34) |
| `door-glass.json` | 4.91 (5.26) | 40.29 (40.82) | 6.44 (6.80) |
| `shield-barricade.json` | 4.49 (4.87) | 32.44 (33.20) | 5.52 (5.95) |
| `quiet.json` | 3.29 (3.72) | 22.92 (23.39) | 6.01 (6.38) |
| `mixed-crowd.json` | 8.32 (11.01) | 36.2 (38.2) | 9.3 (12.0) |
| `d1_canals_01` spawn (one run before, two after) | 3.53 (4.25) | 8.40 (9.02) | 4.08 (4.71) |

The stages of the same runs, ms before to after; the two simulation columns are per tick:

| Scene | `render_graph` | `fixed_simulation` | `sim_physics` |
|---|---|---|---|
| Static spawn | 20.80 to 3.92 | 0.97 to 1.01 | 0.17 to 0.18 |
| `door-glass.json` | 38.10 to 4.47 | 1.41 to 1.33 | 0.74 to 0.67 |
| `shield-barricade.json` | 29.87 to 3.20 | 1.00 to 1.00 | 0.18 to 0.20 |
| `quiet.json` | 20.84 to 3.97 | 0.99 to 1.03 | 0.17 to 0.18 |
| `mixed-crowd.json` | 33.0 to 4.05 | 3.47 to 3.88 | 0.89 to 0.91 |

`main_pass_3d` fragment, Metal System Trace, ms a frame: static 19.45 to 2.75, quiet 19.54 to
2.76, door glass 37.91 to 4.19, crowd 30.49 to 4.81. GPU busy: quiet 23.0 to 6.0 (1 of 695 frames
over 8.33 ms), door glass 41.9 to 6.4 (no frame over 8.33 ms), shield
5.5 after (1 of 787 over). The crowd went from 35.2 to 8.9 with **every traced frame still over
8.33 ms**, so it does not hold 120 FPS. Later runs of the weapon
views and of the quiet trace are not in the counts below.
Of 41 runs with host records 24 are `comparable`, 12 `review_required` and 5 lack telemetry; the idle
GPU was at 2 to 3% before the runs of the tables and at about 11% before some of the merge pairs below.

Cause, found by swapping only `source.wesl` in one build (27 versions of the file, then parts of it):

1. **Two tangent frames in one shader** (`012cd179`, 2026-12-14): `bump_normal` chose between the
   world's and the studio models' frame by a material flag read at run time. That version of the file
   alone took the static scene from 5.8 to 15.1 ms. The cost then grows with the sample count (render
   graph 3.2, 8.5 and 14.8 ms at 1x, 2x and 4x MSAA); with one frame it grows far less (2.3 ms at 1x,
   3.9 at 4x). The authored
   vertex tangents (`b1d7a597`) added a third path with the same effect on NPCs. Now the flag is a
   pipeline variant (`SOURCE_STUDIO_NORMAL`) and the vertex tangent is picked with `select`.
2. **A `discard` in every opaque shader** (`50c6b513`, 2026-12-06): the window imposter's test stood
   outside `SOURCE_MAY_DISCARD`. Opaque surfaces with a `discard` lose the GPU's hidden-surface
   removal. Gating it gave 22.9 to 16.9 ms on the static scene and 40.3 to 25.4 on door glass. In the
   shader of 2026-12-05 the same line costs almost nothing: it multiplies the first trap.

Why the Metal compiler behaves so in the first case is inferred from the scaling, not read from its
output. A unit test keeps every `discard` gated and the two frames apart. The formulas are the same,
and captures of the plaza, door glass, Canals water, apartment windows, the crowd, and the pistol and
SMG with the flashlight on a bumped wall look alike.

What is left against 2026-12-05:

- **Static spawn and quiet, 2.7 ms.** The build of 2026-12-17 with the same shader fix takes 3.43 ms.
  - About 1.6 ms is the lamp halo in view (O57). `2760bfbb` (2026-12-23) blends halos in gamma space,
    which needs a copy of the frame and splits the main pass. A build whose halos do not read the
    frame took 4.59 and 4.42 ms against 6.23 and 6.00.
  - About 1.1 ms is in the main pass itself (3.09 ms without the halo, 2.09 on 2026-12-17), from
    later shader work. It is **not attributed** to a change.
- **Shield, 1.0 ms**: already there on 2026-12-17 (5.67 and 5.94 ms). **Door glass, 1.5 ms**: not the
  halo (6.52 ms without it). Neither is attributed.
- **The merge `f19a89a4` did not change rendering cost**: `033c5a68` with the same shaders takes 6.15 ms
  against 6.16 on the static scene, 6.00 and 6.17 against 6.10 and 6.11 on quiet, 7.21 and 6.64
  against 6.63 and 6.65 on door glass.
- **Crowd physics** (O58): that merge took it from 0.81 to 0.91 ms a tick (p95 1.20 to 1.64) at equal
  frame rate, three runs each. By macOS `sample`, two runs each, `BroadPhaseBvh::update` grew from 0.14
  to 0.21 ms, most of the rise. The build of 2026-12-05 took 1.06 ms in one run.

Settings, one off at a time on the static scene of a build with only the `discard` gated: MSAA was the
only one that mattered. Texture detail and motion blur were not switched off.

**Not tested**: a live window and its pacing, Windows, other GPUs.
## Where the frame rate went (2026-12-25, O56)

**Settled the same day** by the section above. Read from the existing records, nothing new was run. Apple M1 Pro, macOS Metal, 3456x2168.

| Scene | Earlier | 2026-12-16 (`dfd8b7a0`) |
|---|---|---|
| `door-glass.json`, `frame_total` mean | 4.48 ms (2026-12-05) | 37.80 ms |
| `shield-barricade.json`, `frame_total` mean | 4.19 ms (2026-12-05) | 30.73 ms |
| `main_pass_3d` fragment, per frame | 2.1 to 3.0 ms (live Canals, 2026-12-01) | 31.79 ms (live door glass) |
| `main_pass_3d` vertex, per frame | 0.19 to 0.48 ms | 0.15 ms |
| `source_bloom` fragment, per frame | 0.35 to 0.63 ms | 0.29 ms |

- Bloom, upscaling and vertex work cost no more than before, so a slower GPU clock or an unfocused
  window does not explain the main pass. The O55 note of 2026-12-16 put it down to the window.
- The likely range is 2026-12-05 to 2026-12-16: detail textures, fog, directional lightmaps,
  water reflections, prop reflections, studio normal maps, phong. No commit is named yet.
- Not a controlled comparison: the scenes of the pass rows differ, the settings of 2026-12-16 are
  not recorded, the runs of 2026-12-05 may not have waited for the GPU as headless runs do, and
  the shield capture of 2026-12-16 began with the GPU at 100% and exited with code 1.
  A build of 2026-12-05 against HEAD under one settings file is **not tested**.

## HEAD baseline after the merges (2026-12-25, O56)

Apple M1 Pro, macOS Metal, release builds, `capture.py headless --mode stages` on
`d1_trainstation_02` at 3456x2168, muted. Owner's video settings for both: everything at its
highest, 4x MSAA, anisotropic 16x, full HDR, motion blur of the viewmodel, VSync off, map
extensions off. Old is `033c5a68`, before the merge of main's sessions 80 to 82; new is
`f19a89a4`. Order old, new, new, old; means of the two runs, in ms.

| Scene | Stage | Old | New |
|---|---|---|---|
| Static spawn (one run each) | `frame_total` / `render_graph` | 23.15 / 21.05 | 23.04 / 20.95 |
| | `fixed_simulation` per tick | 1.03 | 1.02 |
| `quiet.json` | `frame_total` / `render_graph` | 23.67 / 21.21 | 22.86 / 20.73 |
| | `fixed_simulation` per tick | 1.04 | 1.01 |
| `mixed-crowd.json` | `frame_total` / `render_graph` | 37.21 / 33.46 | 38.19 / 34.77 |
| | `fixed_simulation` per tick | 3.30 | 3.46 |
| | `sim_physics` per tick, mean / p95 | 0.78 / 1.09 | 0.92 / 1.57 |
| | `sim_ai` / `sim_scene` per tick | 0.82 / 0.54 | 0.76 / 0.55 |
| | `animation` / `shadows` / `render_assets` per frame | 1.18 / 0.83 / 0.95 | 1.15 / 0.81 / 0.69 |

- The merge does not change the frame beyond the spread of the runs (crowd: 36.6 and 39.7 ms for
  the same build). Crowd physics is dearer in both new runs than in either old one.
- Against 2026-12-16 `render_graph` is about 5 ms higher in every scene, in both builds. That
  record names no video settings, so a change of settings is not ruled out. One run with
  anisotropic 8x was too noisy to use.
- The settings file sits beside the executable. A build in a fresh checkout runs with the
  defaults and showed 6.2 ms for the same static scene: set `HL2RS_SETTINGS` for both sides.
- Seven of the eight paired runs had background CPU load or memory pressure (`review_required`).
  GPU time per pass, a live window and Windows are **not tested**.

## Messages with a snapshot, `say_context` (2026-12-20)

Apple M1 Pro CPU and GPU, macOS Metal, release, d1_trainstation_02 (1,155 entities), muted
`--background` game, `perf_record`. Another game ran on the machine, the same for every run.
Frame times in a background game stand at about 19 ms whatever the settings, so they show
hitches but not small costs; those are in the other rows.

| | Without | With |
|---|---:|---:|
| Idle: CPU time of the game in 10 s, order B A A B | 6.00, 6.08 s | 5.99, 6.22 s |
| Idle: longest frame, 1280x720 | 20.2 to 20.4 ms | 20.2 to 20.6 ms |
| 8 messages in 6 s: longest frame, 1920x1080 | 20.2 ms | 20.1 ms |
| 5 `screenshot` commands in 5 s, for comparison: longest frame | | 166 ms |

Copying the state takes 0.27 to 0.46 ms on the frame of a message, 1.2 to 2.6 ms for the first
message of a run, which also starts the thread. In one of seven timed runs, 50 messages in
all, two frames took 33 to 37 ms. A message takes 6.8 MB at 1920x1080 and 3.3 MB at 1280x720, and
with a menu open, which adds a second picture, 13 MB at 1920x1080. So the 50 that are kept take
about 340 MB there, 650 MB if all had a menu open.

## Lightmap upload packing (2026-12-19)

Apple M1 Pro CPU and GPU, macOS Metal, release `01a10068` before and with the
change, 1280×720, muted background window, uncapped `--profile`. The `console-map`,
`campaign` and `campaign-squad` replay routes, runs in the order B A B B A A B.
Host load was not sampled. Main-thread ms of each route's last map load, median (range).

| Route | `install_draws` before → after | Whole install before → after | Request to installed before → after |
|---|---:|---:|---:|
| Station 02 console load | 67.9 (67.8–74.6) → 18.7 (12.5–32.3) | 72.1 (71.9–80.4) → 24.0 (17.0–43.8) | 740 → 697 |
| Station changelevels | 65.9 (65.6–68.5) → 11.2 (10.0–11.3) | 70.9 (70.7–74.7) → 15.8 (14.8–16.4) | 456 → 407 |
| City 17 changelevels | 65.8 (65.0–66.3) → 10.8 (10.2–11.2) | 70.4 (68.7–71.8) → 15.1 (14.1–16.3) | 483 → 422 |

The ranges of both install columns do not overlap on any route. One `trace-chrome`
run per side, every map install on the three routes (tracing adds its own cost):

| Span | Before | After |
|---|---:|---:|
| `campaign::poll` on the install frame | 72–105 | 17–31 |
| First `apply_lightstyles` of a map with styled pages (Station 02) | 62.8 | 14.8 |
| Install to the first gameplay tick | 87–138 | 34–64 |

Not changed: Bevy's mesh extraction after the install (34–154 ms) and the longest frame
within two seconds of it (183–1,206 ms, both sides).
## Studio lighting (2026-12-18)

Apple M1 Pro CPU and GPU, macOS Metal, release `a3d63b15` before and with
the studio changes. [Five views](validation.md#studio-tangents-and-reflections-2026-12-18)
at 1280×720 full HDR, muted, background, uncapped, `--profile`.
One run per side, CPU means in ms, no diagnostic shading.

| View | Frame before → after | Render graph before → after |
|---|---:|---:|
| Drum front | 3.963 → 4.232 | 1.826 → 1.906 |
| Drum offset | 3.889 → 4.156 | 1.753 → 1.816 |
| Reflective doors | 3.956 → 4.260 | 1.683 → 1.764 |
| Plain control | 2.792 → 3.216 | 0.970 → 1.069 |
| Pistol and officer | 5.064 → 5.063 | 2.768 → 2.701 |

The plain control slowed more than the bumped views. Host contention was
uncontrolled and validation overlapped the run series. These samples cannot
isolate shader cost. Foreground GPU and swapchain timing remain **not tested**.

## Water and refraction (2026-12-18)

Apple M1 Pro CPU and GPU, macOS Metal, release d3b9e550 before and with
the water changes, 1280×720, muted background window, uncapped `--profile`.
One run per side. Means in ms from the CPU report. Host load was uncontrolled.
These checks cannot isolate GPU cost or establish a speedup.

| View | Frame before → after | Render graph before → after |
|---|---:|---:|
| Coast submerged timing probe | 4.446 → 4.508 | 1.924 → 1.913 |
| Coast dry timing probe | 4.933 → 5.028 | 2.333 → 2.395 |
| Station 03 door glass | 3.223 → 3.265 | 1.181 → 1.191 |
| Station 02 shield | 3.626 → 3.817 | 1.467 → 1.522 |

All 11 packaged checks completed with zero GPU completion errors and zero
pose or visibility mismatches. Positions are fly-camera eyes, angles yaw/pitch.

- `d2_coast_03` timing probes at (-2496, -5888, -20), 90/14 and Z 74,
  90/-14, tick 180. The submerged probe intersects terrain. Reject it for visual review.
- Clear Coast views at (0, -5888, -36), 180/14 and Z 48, 180/-14, tick 180.
  Dive from Z 48 at tick 85 with pitch 14 and capture at 240. Reverse at
  tick 90 with pitch -14 and capture at 180. The submerged skyline distorts
  and the surface reflection returns on exit. The bottom VMT selects
  `effects/water_warp01` with amount 0.04, blur and 0.1 scroll at 45 degrees.
- `d1_canals_01` at (703, -600, -38), 90/-14, tick 180 shows the water,
  floating props and reflected structures.
- `test-inputs/performance-research/` door-glass and shield-barricade
  fixtures at 900 ticks. Also checked both endpoints in flight after adding
  5 degrees yaw at tick 85 and capturing at 180.

Continuous native motion, the live masked tear, focused GPU pass attribution,
foreground pacing and O55's Retina A-B-B-A series are **not tested**.

## O33 manhack cost and combat entry (2026-12-18)

**Rejected. The return does not justify the combat timing risk.** Even removing every candidate decision
would recover only about 0.02 ms per rendered frame in the largest sweep
at the observed frame rate. Real deferral still needs periodic work and
interrupt checks. This finding applies to these fixtures and the manhack
path only.

Apple M1 Pro CPU/GPU, macOS Metal, release from `d5057948` with temporary
timers. Used the [audit fixtures](#o33-decision-timing-and-workload-audit-2026-12-17)
with `--profile`. Discarded a 100-spawn warm-up and ran the five counts
then mixed, then reversed the order. All 12 reached tick 1200 at 1920 × 1080
with no reported GPU completion or pose/visibility errors. The host monitor
flagged competing CPU activity in both orders, page-outs in several runs
and memory pressure on mixed. Treat these as exploratory within-run costs.
No speedup or clean A/B is claimed.

| Spawns | Total NPC AI ms/frame | Idle candidate ms/frame | First combat tick | First hit tick |
|---|---|---|---|---|
| 0 | 0.0236–0.0237 | 0 | — | — |
| 10 | 0.0451–0.0474 | 0.00152–0.00160 | 495 | 796 |
| 30 | 0.0846–0.0867 | 0.00468–0.00490 | 472 | 954 |
| 60 | 0.1448–0.1773 | 0.00992–0.01180 | 468 | 944 |
| 100 | 0.3125–0.3654 | 0.01985–0.02250 | 467 | 776 |
| Mixed (65 including 3 manhacks) | 0.3855–0.4726 | 0.00003 | 45 | 106 |

Timed the full `npc_ai` scope and individual `think` calls, divided elapsed
time by total report frames. Candidate calls entered and left idle with no
enemy and a slower base band using current player visibility, facing and
distance. Unknown visibility was excluded. Hits are the first reported
melee or player hit by any spawned manhack. First combat and first hit
can belong to different actors. Both orders agreed on event ticks.
At 100 spawns, 88 entered combat exactly seven ticks after their preceding
decision. Of 15,743 decisions, 6,933 stayed idle and 1,908–1,910 met the
band test. All idle calls together cost 0.066–0.075 ms/frame. Flight and
contact cost 0.084–0.096 ms/frame separately and would remain active.

A separate live station test on the owned recompiled Linux build for macOS
observed one manhack with other citizens and police removed. At 15 ms/tick,
standard wakes stayed eight ticks apart. Idle decisions ranged from eight
to sixteen ticks in view and forty to forty-eight outside the PVS. Returning
to the plaza and restoring targeting gave combat at tick 1902, then decisions
every eight ticks. A second trace also showed eight-tick combat spacing.
The rewrite used seven ticks through combat entry. The targets and paths
differ, so absolute acquisition and hit latency are not comparable. Excluded
startup and input trials without actor records and a batch of commands that
did not separate the visibility phases. Windows retail and matched hit timing
are **not tested**. The temporary probes were removed from the Rust build.


## O33 decision timing and workload audit (2026-12-17)

**The remaining gate is NPC decision timing.** No unfinished map coordinator
has a demonstrated effect on the decision clock in these two workloads.
Keep ally behavior as a campaign gap and repeat the City 17 escort control
after a scheduler change. O33 remains open.

### Native timing evidence

Static review of the owned PC server, cross-checked against Source SDK
`game/server/ai_basenpc.cpp` (`NPCThink` and `UpdateEfficiency`), found
two clocks. The manhack and base NPC virtual tables share the think,
decision and efficiency entries. Manhacks have class-specific work inside
the decision path. Citizens have an efficiency override.

* A standard awake think checks a floating-point deadline before running
  AI. Only a completed decision sets the next deadline. Movement, yaw and
  animation work can continue between decisions. A custom next think
  resets the standard decision deadline. Sleeping actors use a separate
  dormant state.
* The next standard think is scheduled for 100 ms if either movement or
  decision efficiency is normal, otherwise 200 ms. Movement stays normal
  in the potentially visible set (PVS) when facing the NPC or closer than
  300 units, and with expanded client visibility.
* The server rounds think times to the nearest tick. At 15 ms, 100 ms
  rounds to seven ticks and 200 ms to thirteen. A 195 ms wake can still
  be early for a 200 ms decision deadline. Rebalancing and the frame
  budget can shift wakes further. The table gives requested delays,
  **not measured retail decision rates**.

Base decision delay in milliseconds, before overrides, from the server's
27 entries. Each cell lists near / middle / far. Inside the PVS, ranges
split at 600 and 2400 units with a normal floor below 180. Outside, they
split at 300 and 1200. Facing means a positive forward dot product.

| State | In PVS facing | In PVS turned away | Outside PVS |
|---|---|---|---|
| Idle | 100 / 200 / 200 | 200 / 200 / 400 | 400 / 600 / 600 |
| Alert or script | 100 / 200 / 200 | 100 / 200 / 200 | 200 / 400 / 600 |
| Combat | 100 / 100 / 200 | 100 / 200 / 200 | 100 / 200 / 400 |

A recent attack under 150 ms forces normal. Attacks or damage under 200 ms,
forced condition gathering, choreography, nearby danger sounds and visibility
can further constrain the choice. The PC defaults enable efficiency, think
rebalancing and frame limits with default-efficient off. Combat alone does
not guarantee 100 ms. Live settings and actual native dispatch under load
are **not tested**.

### Packaged observations

Revision `87056cb5`, Apple M1 Pro CPU/GPU, macOS Metal, 1920 × 1080,
one muted background release run per fixture on `d1_trainstation_02`.
All six reached tick 1200. These are simulation counts, with no performance
comparison. The [quiet decision work](#source-style-npc-decision-cadence)
already defers eligible stationary NPCs in `ai/runtime/decisions.rs`.
Manhacks are excluded. Their steering has its own clock and their bodies
advance every tick in `ai/runtime/manhacks.rs`.

| O32 spawned | End idle / combat | Decisions per spawned actor, ticks 205–1200 | Slower base band at ready / end |
|---|---|---|---|
| 0 | 0 / 0 | — | 0 / 0 |
| 10 | 2 / 8 | 142–143 | 3 / 2 |
| 30 | 3 / 27 | 142–143 | 10 / 3 |
| 60 | 10 / 50 | 142–143 | 20 / 7 |
| 100 | 12 / 88 | 142–143 | 31 / 7 |

All added manhacks were idle at ready. At 100, the 995-tick window
contained 14,215 decisions. At end, all 88 combat actors mapped to 100 ms.
Three idle actors mapped to 200 ms and four to 600 ms. These are snapshot
candidates before overrides. They do not establish how long an actor was
eligible or how much CPU time could be saved.

The mixed fixture created 65 NPCs. Only 47 spawn IDs had decision records
in the AI actor table. Of those, 37, 41 and 43 were in combat at ticks
141, 670 and 1200. Only one actor in the entire AI table showed a longer
interval at any of these samples, an alert headcrab at 200 ms at tick 670.
Keep the 18 untracked spawns separate from decision-rate denominators.
The mixed log also reported missing Barney and floor turret idle animations.

### Coordinator scope

* The installed map contains one `ai_speechfilter` targeting `npc_citizen`
  with `NeverSayHello=1` and `IdleModifier=0`. Its native listener binds
  talking NPCs. Ally speech events occurred, but the filter has no identified
  role in choosing a decision interval. Retain speech as a regression check.
* No `ai_goal_standoff`, `ai_battle_line`, `ai_ally_manager`, `ai_sound`,
  `logic_compare`, follow or lead entities occur in the BSP or fixture
  requests. No sampled escort was active. This does not exclude indirect
  native creation. Danger sounds still matter independently of `ai_sound`.
* Police goals, actbusy, a queue, relationships and script conditions are
  present. All six reports register eight police goals and two actbusy
  ranges. Keep those paths active. Registration alone cannot prove execution.

### Reproduction and next check

Use `scripts/checks/crowd_scaling.py` functions `fixture(count)` for each
`COUNTS` value and `settings((1920, 1080))` for the settings file. Run each
generated script and `test-inputs/performance-research/mixed-crowd.json`
with the same settings via `HL2RS_SETTINGS` and the packaged executable
using `--no-setup --background --mute --uncapped --map d1_trainstation_02
--width 1920 --height 1080 --movement-script <script> --report <report>`.
Join successful `gameplay.npc_spawns` requests by entity ID to each
sample's `gameplay.ai.actors`. Exclude weapon drops. Subtract ready
`decisions.count` from end for the same IDs. Reconstruct player-only
visibility with the installed BSP visibility index from eye
(-2020, -2680, 158), yaw 90, pitch -14, testing actor origin through
origin +64 Z as in `eyes.rs`. Apply the base table to the sampled state.
This estimate omits monitor views, expanded PVS and temporal overrides.

Next compare native idle manhacks inside and outside PVS through the first
combat transition. Record actual think and decision ticks, steering,
damage and danger wakeups, first enemy acquisition and first hit. Preserve
the escort control. Before accepting any O33 change, measure `npc_ai` per
frame against population on both workloads and compare replay outcomes
under matched host load. Those measures and Windows runtime are **not tested**.

## O4 render-thread attribution (2026-12-16)

Apple M1 Pro, macOS Metal, trace build (`--profile` plus `trace-chrome`),
headless `stages` at 3456x2168: static spawn (177 frames) and
`mixed-crowd.json` (297 frames; the script does not finish in 300). Trace
spans inflate absolute times, so read the shares.

| Span per frame | Static | Crowd |
|---|---|---|
| `Render` schedule | 17.96 ms | 26.64 ms |
| GPU fence wait (`gpu_completion::wait`) | 14.31 | 20.66 |
| Render span minus wait (ms) | 3.65 | 5.98 |
| `submit_pending_command_buffers` | 0.59 | 1.07 |
| `camera_driver` | 0.66 | 1.04 |
| `finish_command_buffers` | 0.39 | 0.82 |
| `ExtractSchedule` | 0.56 | 0.76 |
| `main_pass_3d` finish | 0.29 | 0.72 |
| `shadows::update` | — | 0.58 |
| `studio_decals::present` | — | 0.53 |
| mesh allocator | 0.16 | 0.74 |
| `PostUpdate` (main world) | 2.15 | 6.37 |
| `fixed_step` per tick | 0.96 | 5.79 |

The GPU wait dominates both headless profiles. Subtracting the wait
leaves elapsed time that can include scheduling and overlapping work.
This measurement alone cannot rule out CPU improvements. Windowed 120 Hz pacing
remains an owner-present measurement. Captures:
`artifacts/perf-traces/20261216-102359-o4-trace-static`,
`20261216-102418-o4-trace-crowd`. Windows **not tested**.

## O40 Scene::tick attribution (2026-12-16)

Apple M1 Pro, macOS Metal, release build, headless `mixed-crowd.json` run
sampled for 8 s with macOS `sample` (1 ms interval; 2,276 samples on the
main thread). The stage profiler puts `sim_scene` at **0.57 ms/tick**
(p95 0.74, 1,030 samples; `fixed_simulation` 3.35), so the scan is a real
share of the fixed tick. Inside `Scene::tick` the sample leaves are
dominated by animation pose composition for parented children
(`Scene::attachment_frames_for_instance` -> `Scene::compose_actor` ->
`GestureLayers::compose_blended_of` -> `Rig::accumulate` ->
`Clip::sample_posed_of`, 44 leaf samples of the largest interpolation
iterator alone), then `Entity::class` string comparisons and `memcmp`
(35 together), with the rest spread thin over triggers, filters and
touch. There is no single per-entity scan hotspot: the backlog row's
idle-entity sleep restructure would target the smaller share, while the
attachment posing is inherent to recomposing a parent's skeleton per
child. Raw sample: `artifacts/perf-traces/o40-sample/sample.txt`.
Windows **not tested**.

The class comparisons were then cached: each entity's `State` stores
`TickFlags` computed once at spawn (scripted sequence, mover, trigger,
logic timer), so the tick loop tests bits instead of comparing class
strings per entity per tick. Crowd `stages` A-B-B-A at 3456x2168
(`A`: `083542`, `105456`; `B`: `105217`, `105306`): `sim_scene`
`0.570 / 0.555 -> 0.510 / 0.513 ms/tick` (means `0.563 -> 0.511`, p95
`0.727 -> 0.673`) and `fixed_simulation` `3.35 / 3.24 -> 3.30 / 3.17`
(means `3.29 -> 3.24`). Only `sim_scene` separates both B runs from both A runs. Its
0.05 ms gap exceeds the 0.015 ms A spread. `1163` simulation tests pass;
`campaign` and `console_map` replays ran on the change (see MODLOG).

## O53 render-state switches (2026-12-16)

Apple M1 Pro, macOS Metal, release build with `--profile`, headless
`stages` captures at 3456x2168 with the installation's remembered
(maxed) settings, one view per frame: static spawn (900 frames),
`mixed-crowd.json` (574 frames, the script ends first) and
`plaza-crowd.json` (360). The new switch counter (`rendering::switches`, reported as
`render_switches` in the `--profile` diagnostics JSON) walks the sorted and batched main
3D phases and estimates queued state changes from the binned phases' batch sets and
bins (opaque, alpha mask) and the sorted phases' draws and pipeline,
material and mesh changes (transparent, transmissive, each batch
counted once). Scope excludes shadows, 2D/HUD and the simple pass of
sky and monitor cameras. Bins inside multidraw batch sets are not
reachable from outside Bevy and are not counted, so binned bins are a
lower bound.

| Scene | Binned sets / bins | Binned pipeline / material switches | Sorted items / draws | Sorted pipeline / material / mesh switches | `render_prepare` mean |
|---|---|---|---|---|---|
| Static spawn | 61 / 61 | 9 / 59 | 31 / 31 | 4 / 30 / 30 | 0.71 ms |
| `mixed-crowd.json` | 281.3 / 281.3 | 18.6 / 243.2 | 441.4 / 415.6 | 107.5 / 370.2 / 403.9 | 1.10 ms |
| `plaza-crowd.json` | 139.5 / 139.5 | 11.1 / 137.5 | 69.8 / 69.8 | 13.8 / 65.9 / 65.1 | 0.78 ms |

Reading: the binned phases already group by pipeline (few pipeline
switches over many draws) but alternate material groups, since bins are
drawn in queue order; the sorted phases change material and mesh almost
every draw, which back-to-front transparent ordering cannot avoid.
These counts do not measure driver calls or the time saved by removing
state changes. Metal System Trace state-change counts per scene are **not
tested**: the trace tooling exports GPU intervals and display pacing,
not encoder state changes, and validating them needs an owner-present
window session. Captures:
`artifacts/perf-traces/20261216-083517-o53-static-20261216`,
`20261216-083542-o53-mixed-crowd-20261216`,
`20261216-083611-o53-plaza-crowd-20261216`. Windows **not tested**.

## Squad and lab replay costs (2026-12-17)

Apple M1 Pro CPU and 16-core GPU, 16 GiB unified memory, macOS Metal,
1024×768, muted release packages, background rendering. Used the
[scripted checks](validation.md#npc-scripting-and-review-follow-up-2026-12-17)
and `scripts/checks/benchmark_host.py run` with `--report` and `--out`.
The initial comparison with a draft build had sampling gaps and browser
activity on the lab run, plus concurrent compilation and pageouts on
the squad run. The integrated lab replay ran alongside validation.
Lab hitbox stage means were 0.02063 ms/tick on `6e084555` and 0.02238
on the integrated build. Rejected for performance conclusions.

Repeated the squad check sequentially once other checks finished. Local
reports and host records are in `artifacts/dec17-close/{before,final}`
under `recheck`. Means in ms per tick except the frame row.

| Stage | 6e084555 | f01198b5 with follow-up |
|---|---:|---:|
| sim_hitboxes | 0.02780 | 0.02871 |
| sim_ai | 0.04708 | 0.04695 |
| fixed_simulation | 0.90618 | 0.89923 |
| frame_total (ms/frame) | 3.59841 | 3.58670 |

CPU idle averaged 53.45 / 56.61%, GPU busy 73.88 / 73.37%, estimated
background CPU 16.85 / 13.58%. Memory pressure level 1, at least 6.26 GiB
estimated available, 4.32–4.43 GiB swap used. No thermal limit reported.
`benchmark_host.py compare` rejected this pair for sampling gaps and
background CPU bursts despite quiet starting baselines. Treat both runs
as shared-host observations. O31 crowd firefight sampling and isolated
token cost **not tested**.

## O31 hitbox posing at 30 Hz (2026-12-16)

Apple M1 Pro, macOS Metal, release build, headless `stages` captures of
`mixed-crowd.json` at 3456x2168 (900-frame cap, `--item O31`), baseline
`dfd8b7a0` capture vs this change. Hitbox poses quantize to 30 Hz
buckets (retail poses on trace demand; our bulk Rapier posing cannot):
the initial version reused collider positions within each bucket. It also
used map time for animation sampling, which broke sequence restarts. The
2026-12-17 correction caches the actor-local skeleton in physics and moves
it with the current frame. The partial-pose memo is again tick-local. The
numbers below describe the earlier build.

| Stage | Baseline mean | After mean |
|---|---|---|
| `sim_hitboxes` | 0.356 ms/tick | 0.184 ms/tick |
| `fixed_simulation` | 3.528 ms/tick | 3.279 ms/tick |

Crowd `frame_total` unchanged within noise (33.02 → 33.88 ms mean,
headless present-bound). `test_manhacks`, `supply_physics` and
`spawn_at` replays pass (hit outcomes within their assertions).
Captures: `artifacts/perf-traces/20261216-025039-baseline-crowd-20261216`,
`20261216-073628-crowd-hitbox-30hz-v3`. Windows **not tested**.

The 2026-12-17 review repeated the headless workload above on Apple M1
Pro CPU/GPU, macOS Metal, with sound muted. The existing package
(`3c1e1d91`, 584 frames) and the reviewed build (`4b806ceb` with fixes,
606 frames) averaged 0.191 / 0.190 ms for hitboxes, 3.351 / 3.334 ms
for fixed simulation and 34.582 / 33.297 ms for the frame.
`benchmark_host.py compare` rejected the pair due to background CPU,
memory pressure and a GPU baseline gap above ten percentage points.
The builds include other changes. No speedup or equivalence is established.
Captures are under `artifacts/perf-traces/review-5d3a24a4-{before,after}`.
The sampled hitbox share is **not tested**.

## O55 transmission copy cost (2026-12-16)

Apple M1 Pro, macOS Metal, release `dfd8b7a0` at 3456x2168. A 15 s Metal
System Trace attached to a live `door-glass` view (`d1_trainstation_03`,
456 frames; unfocused window, so absolute times run ~2x the focused
figures and only ratios carry): `main_transmissive_pass_3d` fragment
**1.190 ms/frame** (the refract draws shading against the transmission
copy) against the framebuffer copy blit at **0.200 ms/frame**
(`Blit Command 0`), plus 0.035 ms pending-writes. A half-resolution copy
would save at most ~0.1 ms of the blit; the transmissive fragment cost is
the refract shading itself over the pane's screen area, which retail also
pays. The cheaper-copy experiment is therefore not worth its render-graph
risk and fidelity exposure at current evidence; O55 stays open at P3 for
the screen-rectangle copy idea only if a focused capture shows the copy
materially larger. Trace: `artifacts/perf-traces/o55-door-metal/`
(`gpu_passes.txt`). Displayed-surface pacing **not tested** (unfocused
window); Windows **not tested**.

## HEAD baseline reprofile (2026-12-16, O1/O4)

Apple M1 Pro, macOS Metal, release `dfd8b7a0` (plugins advanced-options,debug-tools),
`capture.py headless` at 3456x2168 stamped `--item O1`/`O4`. Headless
`render_graph` includes the profiler's GPU fence wait (see O48), so these CPU
stage means are not directly comparable with the windowed history; they are
the consistent baseline for future A/B on this capture path. Idle GPU at
capture: 4% device (stamp), swap 932 MB.

| Scene | frame_total mean/p95 (ms) | render_graph mean | fixed_simulation mean | Samples |
|---|---|---|---|---|
| Static spawn (pacing mode) | 17.32 / 18.11 | 15.33 | 0.99 (525) | 449 |
| quiet.json | 17.32 / 18.21 | 15.30 | 0.97 (430) | 368 |
| mixed-crowd.json | 33.02 / 35.61 | 29.65 | 3.53 (1034, ≈2.3 ticks/frame) | 458 |

Crowd detail: `sim_ai` 0.66 ms/tick, `animation` 1.10, `shadows` 0.79,
`render_assets` 0.83, `render_prepare` 1.03, `sim_physics` 1.02/tick.
Captures: `artifacts/perf-traces/20261216-024919-baseline-static-20261216`,
`20261216-025026-baseline-quiet-20261216`,
`20261216-025039-baseline-crowd-20261216`. GPU per-pass times **not tested**
(headless pacing produced no Metal intervals; live `pacing` needs an
owner-present foreground session). Windows runtime **not tested**.

## Flashlight specular term (2026-12-16)

Apple M1 Pro, macOS Metal. Muted `--profile` release captures on
`d1_trainstation_02` (SMG raised, flashlight on, 150 ticks), before/after
by shader stash cycle. The specular add runs only inside `SOURCE_PHONG`
draws (four Station 02 materials); the shared `flashlight()` computes the
pow for beam-lit fragments generally but only `SOURCE_PHONG` consumption
uses it.

| Run | Mean / p95 `frame_total` (ms) | Samples |
|---|---|---|
| Before | 44.78 / 50.33 | 32 |
| After | 44.45 / 50.68 | 33 |

Unchanged within noise (windowed, present-bound runs).

## env_headcrabcanister tick (2026-12-16)

Apple M1 Pro, macOS Metal. Muted `--profile` release captures on
`d1_canals_05` (eye `[5068,900,-200]`, 220 ticks), control vs
`ent_fire cannister_shanty_3 SpawnHeadcrabs`. The subsystem scans its
canister map per tick (14 entries) and traces only on fire/impact ticks.

| Run | Mean / p95 `frame_total` (ms) | Samples |
|---|---|---|
| Control | 20.61 / 25.50 | 19 |
| SpawnHeadcrabs | 20.57 / 25.17 | 17 |

Sample counts are small; recorded as no large regression only.

## env_entity_maker tick (2026-12-16)

Apple M1 Pro, macOS Metal. Muted `--profile` release captures on
`d1_canals_06` (eye `[-335,3592,231]`, 150 ticks), control vs
`ent_fire eem_crate ForceSpawn` at tick 1. The maker tick scans the maker
map each tick (empty on most maps) and drains queued copy requests only
when a maker fires.

| Run | Mean / p95 `frame_total` (ms) | Samples |
|---|---|---|
| Control | 8.62 / 9.74 | 118 |
| ForceSpawn | 8.62 / 9.56 | 113 |

Unchanged within noise; the spawn itself is a one-off runtime-entity
creation on the existing maker path.

## Phong specular variant (2026-12-16)

Apple M1 Pro, macOS Metal. Muted `--profile` release captures on
`d1_trainstation_02` (eye `[-3104,-2018,128]`, SMG1 raised, 150 ticks),
before/after by stash cycle with identical settings; the term compiles only
into the new `SOURCE_PHONG` variant (four Station 02 materials), so other
draws are unchanged by construction.

| View | Before mean / p95 `frame_total` (ms) | After | Samples |
|---|---|---|---|
| Sun-facing door (yaw 200) | 32.87 / 42.24 | 32.46 / 42.27 | 56 / 49 |
| Plaza (yaw 12) | 50.00 / 50.73 | 23.42 / 33.25 | 21 / 74 |

The door pair is unchanged within noise. The plaza pair's sample counts
differ (short windowed runs; shared-host load unmeasured), so it is
inconclusive and records no gain or regression. No per-frame CPU work was
added: the constants are material uniforms and the exponent texture is
sampled only by phong fragments.

## Canals studio normals (2026-12-14)

Apple M1 Pro CPU/GPU, 16 GB, macOS Metal. [Profiled fixed cameras](validation.md#canals-studio-normals-2026-12-14)
at 1280×720, full HDR, 4× MSAA, 120 warmup frames. Baseline executable
SHA-256 prefix `2636e5ca635b`, updated `c888e771dfce` with source.wesl
`b8410eb80ce9`. Updated repeat ran in reverse order.

| View | Baseline mean / p95 bound (ms) | Updated | Repeat |
|---|---|---|---|
| Front | 4.71 / 7 | 5.58 / 7 | 5.37 / 6 |
| Offset | 3.98 / 6 | 5.16 / 7 | 4.91 / 6 |

Shared-host observations only. Snapshots around baseline, updated and repeat
showed CPU idle 68/77/77%, GPU activity 14/40/62%, memory free estimates
48/60/60% and swap used 819/2127/2127 MiB. No thermal warning reported.
The early snapshot was during reference preparation. Background activity
included window compositing and browser processes. No aligned host samples
or per-process GPU intervals. These runs cannot isolate shader cost or
establish a regression. Repeat both builds under matched load before tuning.

## Swimmer contact checks (2026-12-13)

Apple M1 Pro CPU and GPU, macOS Metal. One uncapped muted 1280×800 Canals 01 sequence per build using the placements in docs/validation.md. From fc65ebec to the revised swimmer, mean frame time was 3.928 ms over 2,648 measured frames and 3.989 ms over 2,600. Both p95 upper bounds were 5 ms. Median whole simulation step across the 61 labeled samples was 0.918 and 0.916 ms respectively. The paths diverge after contact and there is no paired host telemetry. These runs only check for a large regression. The extra recovery sweeps run on an overlapping start.

## Moving geometry and camera-leaf fog (2026-12-13)

Apple M1 Pro CPU and GPU, 16 GiB unified memory, macOS Metal. Station 02 at (−2900, −2050, 660), yaw −15°, pitch 25°, tick 680, 1280×800, uncapped muted release. A is 1f0f5e74 and B includes moving occluders and water. Each run collected 19–20 host samples.

| Run | Frames | Mean ms | Effects ms | CPU busy % | GPU busy % | Background CPU estimate % |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A1 | 2713 | 3.623 | 0.105 | 40.5 | 59.4 | 10.8 |
| B1 | 2708 | 3.628 | 0.112 | 39.1 | 59.4 | 9.5 |
| B2 | 2608 | 3.764 | 0.116 | 46.2 | 57.9 | 16.4 |
| A2 | 2551 | 3.845 | 0.109 | 45.8 | 62.8 | 16.7 |

Frame medians 3.734 → 3.696 ms, paired ratios 1.001 and 0.979. All p95 upper bounds were 5 ms. Median effects cost rose about 0.007 ms. Both comparisons were flagged for background CPU bursts. This view does not establish worst-case skinned geometry cost or underwater throughput.

## Static mesh and miniature sun samples (2026-12-13)

macOS Metal, Apple M1 Pro CPU and GPU, 16 GiB unified memory. Station 02 plaza eye (−2900, −2050, 660), yaw −15°, pitch 25°, fly at tick 1, end at tick 680. Muted 1280×800 release with HUD, profiling and uncapped rendering. A is 205683a0. B reuses the existing world triangle index and adds a background index on maps with a sun and miniature sky camera. Cutout alpha is decoded once per material at map load. No additional render pass.

| Run | Frames | Frame mean ms | Effects mean ms | CPU busy % | GPU busy % | Background CPU estimate % |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A1 | 2646 | 3.703 | 0.106 | 39.2 | 67.0 | 9.8 |
| B1 | 2603 | 3.773 | 0.109 | 42.9 | 65.7 | 13.3 |
| B2 | 2580 | 3.802 | 0.110 | 43.1 | 67.8 | 14.0 |
| A2 | 2618 | 3.747 | 0.108 | 41.1 | 67.0 | 11.7 |

Median of run means 3.725 → 3.787 ms. Paired frame ratios 1.019 and 1.015. Effects medians 0.107 → 0.109 ms. All p95 upper bounds were 5 ms. There were 20 aligned samples per trial with memory pressure level 1. Both pairs returned `review_required` for GPU activity before launch and background CPU bursts. The effects timings account for little of the observed frame difference. Attribution remains inconclusive. Map-load cost and memory impact **not tested**.

## Solid prop visibility for the sun (2026-12-13)

Station 02 plaza, Apple M1 Pro CPU and GPU, 16 GiB unified memory, macOS Metal. Muted release at 1280×800, HUD enabled, uncapped and profiled, tick 680 at the [validation](validation.md) plaza eye. A is 1aabf2e3, B uses the shared visibility result per simulation tick and interpolates the fade every frame. No new render pass.

| Run | Frames after warm-up | Frame mean ms | Effects mean ms | CPU busy % | GPU busy % | Background CPU estimate % |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A1 | 2671 | 3.676 | 0.110 | 43.4 | 61.7 | 14.1 |
| B1 | 2676 | 3.670 | 0.107 | 43.1 | 61.7 | 14.0 |
| B2 | 2634 | 3.727 | 0.108 | 45.3 | 61.9 | 16.1 |
| A2 | 2673 | 3.679 | 0.110 | 42.5 | 62.1 | 13.4 |

Median run means 3.678 → 3.698 ms. Paired B/A ratios 0.998 and 1.013. All p95 upper bounds were 5 ms, memory pressure level 1, 19 aligned samples per trial. Both pairs had quiet baselines but resource sampling gaps and background agent/browser CPU bursts. Both returned `insufficient_telemetry`. No controlled speed or cost conclusion.

An earlier version queried the same geometry every rendered frame. Its single pair showed effects 0.110 → 0.135 ms and frame mean 3.690 → 3.769 ms with pre-launch GPU activity and background CPU flags. Removed those repeated queries before the four runs above.

## Coast road overlays and Station sun (2026-12-13)

Apple M1 Pro CPU and GPU, 16 GiB unified, macOS Metal, release 1280×800, muted, uncapped, profiling enabled. See [validation](validation.md) for cameras. Coast 01 used tick 810 and the HUD enabled for frame timing. A is ecaaf06e. B includes terrain overlays. Clipping runs at BSP load, and resulting geometry uses existing overlay batches.

| Run | Frames after 120 | Mean ms | Host CPU % | GPU busy % | Estimated background CPU % |
| --- | ---: | ---: | ---: | ---: | ---: |
| A1 | 3317 | 3.552 | 44.4 | 66.1 | 14.4 |
| B1 | 3262 | 3.609 | 46.0 | 70.8 | 15.6 |
| B2 | 3292 | 3.577 | 42.0 | 71.5 | 12.2 |
| A2 | 3369 | 3.494 | 42.3 | 67.0 | 12.1 |

Median run means were 3.523 → 3.593 ms, paired B/A ratios 1.016 and 1.024. All p95 upper bounds were 5 ms, memory pressure level 1, 23–24 aligned samples per run. Both comparisons returned `review_required` despite quiet baselines. Browser bursts affected both pairs and agent activity affected the first. The observed increase cannot be attributed reliably to the overlays. The earlier short and extended `--no-hud` runs had no frame windows and were excluded.

The Station 02 plaza single-pair profiler mean was 3.578 → 3.637 ms (e1261d71 → d1e413b7). No host telemetry was recorded for this preliminary comparison. The sun uses five BSP sky probes and existing glow batches. Neither scene establishes a controlled performance delta.

## Dust, glow coverage and terrain normals (2026-12-13)

Apple M1 Pro CPU and GPU, macOS Metal, release, 1280×800 uncapped with profiling and muted audio. One completed run per view per build. See [validation](validation.md) for the cameras. Times in ms, 675e02ec → updated. These are short controlled observations. Timing variation and concurrent map activity limit comparisons.

| View | Frame mean | Frame p95 | Effects mean |
| --- | --- | --- | --- |
| City 17 motes | 4.321 → 4.487 | 6.627 → 6.832 | 0.128 → 0.180 |
| Prison clouds | 3.175 → 3.192 | 3.672 → 3.808 | 0.154 → 0.207 |
| Station 05 suit | 7.933 → 7.636 | 8.485 → 8.342 | 0.101 → 0.136 |
| Outland 06 terrain | 5.468 → 5.305 | 7.928 → 7.796 | 0.080 → 0.068 |

The initial 16-ray grid took effects means to 0.328, 0.380 and 0.302 ms in the first three views. Testing the outer cells first lets a single convex blocker reject the other 12 rays. Different blockers still require interior sampling. Dust reuses material strings and existing batches. The terrain shader shares the first bump's sampler. No new pass. GPU-only cost and audible mixer load **not tested**.

## Glass edge and piece follow-up (2026-12-12)

Same M1 Pro CPU/GPU, 16 GB, macOS Metal and muted City 17 setup as below. Both builds broke 150 panes. C is the previous glass package (a06f647a source), D adds edges and loose pieces.

| Run | frame_total samples | Mean ms | p95 ms |
|---|---:|---:|---:|
| C1 | 311 | 4.188 | 5.003 |
| D1 | 315 | 4.137 | 4.878 |
| D2 | 319 | 4.116 | 4.914 |
| C2 | 320 | 4.099 | 4.812 |

Mean changes of −0.050 and +0.017 ms (−1.2%, +0.4%) give no consistent direction. Edge masks share the cracked brush draw. This direct Shatter case does not measure a sustained cascade of loose pieces.

## Breakable windows (2026-12-12)

Apple M1 Pro CPU/GPU, 16 GB, macOS Metal. Sequential muted release runs at 1280×800 with `--uncapped --profile --frames 600`, ending at the script's final label. See docs/validation.md for the d3_c17_10a camera. A is 00f1067f (Shatter unhandled), B adds progressive glass, clearing 15 windows at tick 100. The measurements include the intact interval and the burst through tick 125.

| Run | frame_total samples | Mean ms | p95 ms |
|---|---:|---:|---:|
| A1 | 306 | 4.093 | 4.723 |
| B1 | 296 | 4.303 | 5.150 |
| B2 | 297 | 4.330 | 5.209 |
| A2 | 316 | 4.083 | 4.745 |

The two pairs cost 0.210 and 0.247 ms per frame (5.1% and 6.1%). This includes active shard simulation and drawing. Steady-state cost after the particles expire is **not tested**. Mesh updates use the monotonic broken count, and bursts share the limited debris pool.

## Benchmark host availability

Use a thermally settled host and match cache warm-up, workload and power
conditions. Record host telemetry before launch and throughout every timing run.
Live and headless performance captures write `environment.json`. Blur, loading
and effect benchmarks write one `*.environment.json` per trial. For separate
build, game or replay commands, use:

```sh
python3 scripts/checks/benchmark_host.py run --out artifacts/my-run.environment.json -- <command>
python3 scripts/checks/benchmark_host.py compare <baseline-sidecar> <candidate-sidecar>
```

Add `--report <report.json>` before `--` for a profiled HL2-RS replay. Use a
fresh path per run. The wrapper records wall-time conditions for builds and
aligns replay telemetry to the report's frame windows. Loading checks use the
whole launch interval, including map installation. The comparison exits 2 when
conditions require review or evidence is insufficient. Keep raw timings for
these trials. The adjacent text summary shows baseline and measured loads and
frame-time associations. Comparable host conditions are one check alongside equivalent
gameplay, multiple paired runs and an A/A noise control.

On macOS, inspect host CPU/GPU activity, the game's CPU time, estimated
background CPU, competing process groups, memory pressure and swap activity.
Process groups use CPU-time deltas and omit process names. Short-lived processes
can evade group accounting. Percent-of-one-core may exceed 100 for parallel
work. GPU occupancy covers the whole system. A change during play could reflect
the game itself or another application. The standard sampler leaves game GPU
time unset. Use Metal System Trace's game-owned GPU intervals to measure it,
with the same profiler configuration and equivalent scenes in both runs.
Capture analysis uses the sampled game PID when the sidecar identifies one
instance. Older captures identify Metal results by process name.

The guardrail reviews runs for baseline CPU/GPU averages above 20%/15%,
estimated background CPU above 20% of host capacity in a sample, sizeable
build/browser/agent/game CPU bursts, memory pressure, swap/page-outs, thermal
limits or material A/B load differences. These are screening thresholds.
Missing counters and sparse sampling require more evidence. Correlations
describe aligned windows. Scene workload can drive both resource use and
frame time, so check render stages and a controlled repeat before attributing
a gap. Unsupported host counters remain missing and cannot qualify a
comparison.

## Refract glass: the transmission copy (2026-12-05)

New render pass: a `Refract` draw puts its view through Bevy's screen-space transmission copy
of the opaque frame, the same path refractive water uses. Measured on Apple M1 Pro / Metal,
packaged release builds before and after the change, alternating A-B-B-A with one discarded
warm-up per side.

Settings and scene: maxed Retina (3456x2168, 4x MSAA, full HDR, motion blur, anisotropic 8x),
uncapped, `--profile`, `test-inputs/performance-research/door-glass.json` (d1_trainstation_03,
looking at the `door02_double` frosted glass).

| View | Before (glass drew the missing texture) | After | Delta |
|---|---|---|---|
| Door glass in view (4 runs each) | frame mean 3.00 ms, p95 3.75, p99 4.38 | 4.48 ms, p95 4.82, p99 4.99 | +1.48 ms, almost all in `render_graph` (1.04 to 2.60 ms) |
| Same spot, turned away (2 runs each) | 2.80 ms | 2.87 ms | noise |
| `shield-barricade` (d1_trainstation_02 Combine barricade shields, tint texture and scroll; 4 runs each) | frame mean 3.51 ms, p95 3.89, p99 4.15 (shields drew their tint texture flat) | 4.19 ms, p95 4.61, p99 4.82 | +0.68 ms (`render_graph` 1.40 to 2.07 ms) |

Backlog item O55 tracks cutting this copy.

The cost is the full-frame copy of the 4x MSAA HDR target, plus deferring transparent draws
to a pass after it (`main_pass.rs`). It is paid only while a refracting draw is visible.
Retail also copies the frame for refraction (`_rt_FullFrameFB`). Narrowing the copy to the
glass's screen rectangle would need Bevy's transmission node changed: **not tested**. A
headless Metal System Trace recorded no GPU intervals, so GPU pass times are **not tested**.

## Recording output for hours-long sessions (2026-12-05)

Owner question: will a long walkthrough's profiling write gigabytes? Measured on Apple M1 Pro:

- **`--profile` is bounded.** Each stage keeps 4,096 exact samples, then a fixed histogram;
  pipeline compile events are capped. A 25-minute live Canals capture (2026-12-01) wrote a
  0.7 MB report and 0.45 MB of resource samples.
- **Metal System Trace is not bounded.** That capture's 15 s Metal trace was 375 MB raw and
  95 MB after export. Chrome traces grow the same way. Keep both to short windows.
- **What fails over hours:**
  - The per-second frame windows keep only the last 3,600 seconds.
  - The report is written only at exit, so a crash loses all of it.
  - Stage timings are whole-run totals, with no location.
  - `--profile`'s GPU timestamp diagnostics have failed in long live runs ("Cannot allocate
    sample buffer").

`perf_record` (hl2-debug, see docs/non-retail-features.md) addresses these for live sessions:

| Run | Length | Output | Lines |
|---|---|---|---|
| Unit test: synthetic play across three maps, walking at 200 u/s, a 30 s slow stretch every 10 min and a lone hitch every 97 s | 10 h | 2.54 MB | 10 map summaries, 60 stretch episodes plus about 370 hitch episodes, about 27,000 waypoints |
| Packaged headless `mixed-crowd`, stretched to 12,000 ticks, default budget 8.33 ms | 178 s | 5.8 KB | 37 waypoints (the script's camera setup), 1 map summary, 3 episodes (the whole crowd fight at a 20.7 ms mean is one 176-second episode) |

In the packaged run the process RSS stayed between 1.55 and 1.92 GB, sampled every 12 s. The
level shift was the game's own: the recorder holds only the open episode and five worst
seconds per map. While no record runs, its per-frame hook returns at once.

A live windowed session and a session over 3 minutes are **not tested**.

## Weapon and viewmodel cost per action and graphics tier (2026-12-04)

Benchmark run A: what each weapon action costs a frame in a quiet scene, and how it scales
with settings. Packaged release build at `c4f18b09`, Apple M1 Pro / Metal, headless,
muted, uncapped, `--profile`, `--no-ai`, `d1_trainstation_02` spawn looking 10 degrees
down. One movement script gives the full loadout, then walks every weapon (pistol, SMG1,
shotgun, frag, crowbar, .357, AR2, crossbow, RPG, gravity gun, bug bait) through five
phases, each inside its own profile window: draw (75 ticks), idle (60), primary fire (120:
held every tick for SMG1 and AR2, pressed every 12 ticks for the rest), reload (120), and
secondary fire (90). Ammo counts in the report confirm the shots (for example 24 SMG1 and
18 AR2 rounds a fire phase). Tiers:

- **Max:** maxed Retina, 3456x2168, full HDR, 4x MSAA, very high detail, motion blur.
- **Mid:** 1920x1080, no HDR, medium models, high textures and shaders, medium shadows,
  2x MSAA, trilinear, no motion blur.
- **Potato:** 320x240, full Low and every Potato option.

`frame_total` mean per phase, three runs each (ms):

| Tier | Idle (median of weapons) | Most expensive phase | Phases over idle by more than 1 ms |
|---|---|---|---|
| Max | 4.14 / 3.99 / 3.98 | crossbow fire 7.03 / 6.21 / 6.34 | every fire phase except bug bait; SMG1, AR2, .357 and shotgun secondary; most reloads |
| Mid | 2.90 / 3.07 / 2.98 | about 3.2–3.8, in no consistent phase | none consistently |
| Potato | 2.82 / 2.77 / 2.66 | about 3.0–3.3, in no consistent phase | none consistently |

- **Weapons are cheap.** No weapon action costs more than 7.1 ms on average at Max, or
  3.9 ms at Mid and Potato.
- **The Max firing cost is motion blur.** Max variants, idle and fire phases in ms:

  | Variant | SMG1 fire | AR2 fire | Crossbow fire |
  |---|---|---|---|
  | Max (1st run) | 5.83 (idle 3.77) | 6.27 (idle 4.14) | 7.03 (idle 4.32) |
  | 1920x1080 | 3.79 (3.53) | 3.66 (3.50) | 3.84 (3.74) |
  | No MSAA | 4.38 (3.48) | 4.50 (3.55) | 4.72 (3.69) |
  | No HDR | 5.61 (3.44) | 5.87 (3.60) | 5.93 (3.68) |
  | Low shadows | 5.91 (3.79) | 6.35 (4.14) | 6.38 (4.13) |
  | No motion blur | 4.14 (4.00) | 3.72 (3.58) | 4.37 (4.34) |

  The cost grows with pixels and MSAA samples and goes away with motion blur off. It appears
  in every phase that moves the viewmodel: the crowbar swing and the dry gravity gun punt
  too. This is the viewmodel motion blur already measured and reduced under O20 (above 1 ms
  a frame while the weapon moves at maxed Retina). It is the cost of the option, not new
  waste.
- **A fixed CPU floor dominates low settings.** Potato at 320x240 costs nearly what Mid costs
  at 1920x1080 (about 2.5–2.8 ms against 2.9–3.0 ms). In a quiet idle scene,
  `main_schedule.PostUpdate` is about 1.3 ms, `render_graph` 0.9 ms, `render_prepare`
  0.8 ms and `fixed_simulation` 0.7 ms a frame, whatever the resolution. This is what a
  slower CPU will hit first. It is the next profiling target for low-end hardware.
- **Spikes.** Slowest frames above 60 ms appeared once and not again in two repeats:
  potato pistol secondary 120 ms, potato frag 61–63 ms, and Max RPG draw 65 ms (with
  `sim_hitboxes` 33 ms in one tick). In these, every stage stretched together, which points to
  a system stall rather than weapon code. Crossbow fire at Max had a 21–23 ms frame in 2 of 3
  runs, all of it in `render_graph`; the cause was not traced. Every other slowest frame
  stayed under 20 ms.
- **Not tested:** GPU pass times (no Metal trace), capped energy per frame, live windowed
  presentation, and NPCs or effects in view.

## Capped frame pacing (2026-12-05)

Scene: `test-inputs/performance-research/mixed-crowd.json` on `d1_trainstation_02` (its last
label moved to tick 8000 so the crowd fight stays up), windowed, focused, muted, V-sync on, M1
Pro 120 Hz panel. Maxed: 3456x2168, HDR full, 4x MSAA, very high detail, motion blur. Potato:
320x240 frame, every setting at its lowest, every Potato item. Pacing is the game surface's
`displayed-surfaces-interval` table from 10 s of Metal System Trace (how many refreshes each
frame stayed up; the target is 2 at 60 and 4 at 30). CPU watts and CPU ms per frame are the
process's `proc_pid_rusage` energy and CPU time over the trace attach and record (about 45 s);
GPU busy is the system `Device Utilization %`. No `--profile`. Run-to-run spread of CPU watts
in this chaotic crowd is about 25%; differences below that are noise.

| Run | Effective FPS | Frames on target | CPU W | CPU ms/frame | GPU busy |
|---|---|---|---|---|---|
| old limiter, maxed 60 | 56.0 | 65% (11% 1, 22% 3) | 2.35 | 21.0 | 52% |
| old limiter, maxed 30 | 28.5 | 70% | 1.46 | 24.8 | 28% |
| old limiter, potato 60 | 56.1 | 85% | 1.80 | 16.3 | 9% |
| old limiter, potato 30 | 28.6 | 76% | 1.14 | 19.2 | 5% |
| V-sync only (uncapped), maxed | 117.1 | 98% at 1 | 3.91 | 18.1 | 76% |
| pacer + hold, maxed 60 (2 runs) | 59.4, 59.3 | 72%, 80% | 2.46, 2.48 | 20.7, 21.0 | 55%, 58% |
| pacer + hold, maxed 30 | 30.1, 30.1 | 83%, 95% | 1.52, 1.53 | 23.3, 23.5 | 28%, 29% |
| pacer + hold, potato 60 | 59.7, 59.9 | 98%, 81% | 1.87, 1.87 | 15.3, 15.2 | 9% |
| pacer + hold, potato 30 | 30.1, 29.9 | 28%, 98% | 1.20, 1.18 | 19.0, 18.1 | 5% |
| pacer + hold, potato `+fps_max 30` | 30.1 | 84% | 1.18 | 18.1 | 5% |

The pacer alone (deadline wait, no hold; two runs each) gave maxed 60 65%, 71%; maxed 30
76%, 75%; potato 60 92%, 88%; potato 30 83%, 94%. Its hold then covered the slowest of 120
frames, and one hitch turned it off for two seconds (logged); it now covers all but the three
slowest. Frames on target now depend on where the hand-off lands against the refresh in each
launch (potato 30: 28% and 98%), which the game cannot read: wgpu exposes no presented time.
CPU work per frame is unchanged; watts rise with the rate the old limiter missed. Capping at 60
instead of V-sync at 120 cuts CPU power by about 37% and GPU busy from 76% to 55% at maxed.

Where the CPU goes at a cap (macOS `sample`, 15 s of the same fight, no Metal trace, 2026-12-05):
maxed 60 and potato 60 both use about 0.75 of a core (1.6 and 1.5 W). The 66.7 Hz simulation
is about 160 ms of CPU a second at both, the same at any cap (`Physics::tick`, NPC pose
composition for hitboxes and attachments, AI think, `Scene::tick`, NPC hull traces). Per-frame
presentation is small: `present_entities` 0.38-0.47 ms a frame, `shadows::update` 0.27 (maxed
only), `effects::present` 0.19, the `GpuShaderBuffer` re-uploads (the light-row buffer is
written whole when any row changes) 0.13, `eyes::present` 0.1. A lower cap therefore saves
the renderer and GPU work in proportion and leaves the simulation as is; further cuts belong
to per-tick simulation cost. Under `taskpolicy -b` (efficiency cores, background QoS) the game
ran at 8-12 FPS and lost window focus: too extreme to stand in for a low-end machine.

## Live Canals sky and flashlight pacing (2026-12-02, O1/O9)

Apple M1 Pro / Metal, ordinary release `74eb8c1a75fe0415` (runtime
`cae38f28`, checkout `7c1c203f`), `d1_canals_01` at 3456×2168
render resolution, 3456×2234 surface at 120 Hz, full HDR, 4× MSAA and
motion blur. Four guided tasks completed in 93.7 seconds of live play.
Two 10-second foreground Metal System Traces began after the outdoors
marker and the deliberate flashlight-on marker. The game exited
cleanly and wrote the release profile.

| Metal window | Displayed frames | 1-refresh frames | Repeated refreshes | Effective FPS | GPU busy mean / p95 / p99 (ms) |
|---|---:|---:|---:|---:|---:|
| First outdoor window, mixed flashlight state | 1,193 | 94.7% | 69 | 113.4 | 6.44 / 7.88 / 8.50 |
| Flashlight on | 864 | 57.8% | 373 | 83.8 | 7.98 / 9.15 / 9.73 |

The player briefly turned on the flashlight during the first outdoor
hold. The hold took 28.1 seconds to accumulate its final uninterrupted
21 seconds. The external recorder ran for its original 10 seconds.
Classifying the game frames by `shadow_spot_light_0` within each
`hud_pass_2d` boundary gives:

| Window and spotlight pass | GPU frames | Mean / p95 / p99 GPU busy (ms) | Over 8.33 ms |
|---|---:|---:|---:|
| First, without pass | 1,020 | 6.27 / 7.50 / 7.90 | 4 / 1,020 |
| First, with pass | 175 | 7.38 / 8.50 / 9.52 | 17 / 175 |
| Second, with pass | 867 | 7.98 / 9.15 / 9.73 | 274 / 867 |

The shadow encoder in the second trace averaged 0.152 ms vertex and
0.047 ms fragment per game frame. The traces include player movement
and changing views. The grouped results show the flashlight pressure
on this route and leave a matched fixed-view comparison open.

The release profiler recorded zero pipeline compiles and zero dropped
compile events across the playthrough. Complete one-second frame windows
averaged 119.9 FPS approaching the canal, 115.8 in the first outdoor
objective and 93.8 in the flashlight-on objective. These are frame-loop
rates. Across all 12,990 profiled frame samples, frame mean was 8.90 ms,
p95 bounded by 12.50, p99 bounded by 17.00 and max 58.76 ms. The worst
sample came after the objectives. This release capture has stage maxima.
Per-system trace attribution and Windows runtime are **not tested**.
O1 and O9 remain partly done.

## O18 paired NPC scaling and sight-ray verification (2026-12-02)

Apple M1 Pro / Metal, packaged everyday release, Station 02 at 1920×1080.
Rebuilt A from `118bc26f` (`ba4e7a7264e9fd42`); B was `cae38f28`
(`74eb8c1a75fe0415`). Shader assets matched. Used
`capture.py headless --mode stages --item O18`, `--uncapped`, and the
unchanged mixed and plaza scripts plus the five populations generated by
`scripts/checks/crowd_scaling.py`. Three alternating pairs per case after
warm-up, with two extra pairs in the 30-manhack case. The unsampled timings
and CPU stack samples ran separately.

| Workload | AI decisions each run | Median AI ms/tick, A → B | Median AI ms/frame, A → B | Median whole-frame mean ms, A → B |
|---|---:|---:|---:|---:|
| 0 added manhacks | 2,805 | 0.078 → 0.076 | 0.020 → 0.017 | 3.906 → 3.552 |
| 10 manhacks | 4,360 | 0.176 → 0.162 | 0.044 → 0.040 | 3.825 → 3.786 |
| 30 manhacks | 7,631 | 0.305 → 0.269 | 0.083 → 0.074 | 4.161 → 4.174 |
| 60 manhacks | 12,425 | 0.501 → 0.425 | 0.150 → 0.128 | 4.579 → 4.584 |
| 100 manhacks | 18,358 | 0.813 → 0.701 | 0.287 → 0.246 | 5.389 → 5.341 |
| Plaza, 30 spawns | 3,714 | 0.320 → 0.271 | 0.086 → 0.072 | 4.219 → 4.156 |
| Mixed firefight, 71 reported spawns | 9,414 | 0.783 → 0.714 | 0.356 → 0.321 | 7.085 → 6.810 |

AI per render frame is recorded AI time divided by frame samples. At 100
manhacks, subtracting the same package's zero-spawn AI median gives
7.35 → 6.25 µs per added manhack per tick. For plaza and mixed, gross AI time
divided by the reported spawn counts was 10.68 → 9.04 and 11.02 → 10.06 µs
per spawn per tick, including authored map AI in both arms. Every sweep run
passed its spawn, completion, viewport and actor-bounds assertions. The mixed
runs each had 433 shots.

Mixed frame mean was 6.944–7.244 ms for A and 6.736–6.921 ms for B.
The median paired change was −4.46%. Frame p99 medians were
11.109 → 10.622 ms. That whole-frame comparison includes O47's ragdoll changes.
Two early 30-manhack B runs had 8–9 ms p99 bounds. The repeat's A and B runs
all held 7 ms. The adjacent zero-spawn A/A frame means varied and the AI
distributions overlapped, so the table makes no zero-spawn speedup claim.

### Separate sight-ray samples

Four-second macOS CPU samples at 2 ms intervals after the setup. Counted one
inclusive sight-ray stack within `fixed_step`. The sampler reports A's
`PhysicsSight` wrapper and B's `masked_ray_blocked` under AI; the O32 helper
now recognizes both. These fractions describe sampled CPU stacks.

| Workload | Sight / fixed stacks, A | Sight / fixed stacks, B |
|---|---:|---:|
| 100 manhacks | 35 / 238 (14.7%) | 15 / 238 (6.3%) |
| Plaza crowd | 13 / 160 (8.1%) | 8 / 150 (5.3%) |
| Mixed firefight | 37 / 336 (11.0%) | 43 / 389 (11.1%) |

Sight share decreased in the manhack and plaza captures and stayed similar
in the mixed sample, where the unsampled AI timing still fell. All 114 replays
passed on package B in the O47 checkpoint. Windows runtime is **not tested**.

## O47 matched ragdoll control and packaged comparison (2026-12-02)

On Apple M1 Pro / Metal, the everyday package at `cae38f28` (the same runtime
as `68cc41c1`, executable SHA-256 prefix `74eb8c1a75fe0415`) passed all
114 packaged replays in 454 s with `NO_BUILD=1 JOBS=2 python3 scripts/checks/replays.py`.

### Same eight ragdolls, same view

Station 02 plaza, 1920×1080, HDR Full, high shadows, no MSAA. Used everyday
`capture.py headless --mode stages --item O47` with `--uncapped --no-ai`
and a movement script. Held the fly camera at `-2020 -2680 158`, yaw 90,
pitch -14. Spawned eight named Combine soldiers at x=-2456 and -2360,
y=-2556, -2492, -2428 and -2364, z=12. Sent each `SetHealth 0` at tick 320.
The camera, ragdoll IDs and total population matched at both ends of the
321–409 and 820–908 tick windows. There were zero NPC shots and 58 recorded
`sim_physics` samples per window after warm-up. Pilot excluded from the
three runs below.

| Run | Simulating ragdolls, falling → settled | Awake bodies, falling → settled | Physics mean (ms/tick) | Fixed simulation mean (ms) |
|---|---:|---:|---:|---:|
| 1 | 8 → 0 | 121 → 1 | 0.919 → 0.095 | 1.586 → 0.765 |
| 2 | 8 → 0 | 121 → 1 | 0.916 → 0.097 | 1.577 → 0.766 |
| 3 | 8 → 0 | 121 → 1 | 0.912 → 0.097 | 1.578 → 0.775 |

Keeping the same retained corpses and camera, settling removed about
0.82 ms/tick of physics work. This isolates the cost of active bodies within
one package. The package comparison below measures the change in code.

### Unsampled mixed crowd, four alternating pairs

Replayed `test-inputs/performance-research/mixed-crowd.json` with the same
1920×1080 settings and the everyday stages mode, AI enabled. Baseline A was the
archived `bc47a7a2` executable (`ba910833bafe5117`, matching the earlier
attribution capture). B was `cae38f28`. Packaged shader assets matched.
Discarded one warm-up per binary, then ran A–B–B–A twice, in serial.
Each run finished 1,200 ticks with 71 successful reported NPC spawns,
433 shots and 21 ragdolls spawned. Pre-launch device busy was 63–66%.
No CPU sampler or Metal trace ran during these timings.

| Metric | A median (range), ms | B median (range), ms | Median paired change |
|---|---:|---:|---:|
| Physics mean per tick | 0.881 (0.877–0.893) | 0.856 (0.853–0.868) | −2.68% |
| Fixed simulation mean | 3.555 (3.537–3.625) | 3.507 (3.482–3.596) | −1.61% |
| Frame mean | 6.681 (6.672–6.904) | 6.714 (6.661–7.053) | +0.36% |
| Frame p95 | 9.312 (9.291–9.703) | 9.328 (9.280–9.866) | −0.16% |
| Frame p99 | 10.586 (10.423–11.409) | 10.679 (10.477–11.390) | +0.89% |

All four B runs had a lower physics mean than every A run. Whole-frame
results overlapped. The adjacent A/A runs had frame means 6.673 and
6.904 ms (3.46% apart), so this comparison found no reliable whole-frame
change. The six-stop locality measurements below still show the larger
post-fight savings. Active falling ragdolls remain a measurable solver cost.
Live Canals sky/flashlight pacing and Windows runtime are **not tested** in
this checkpoint.

## O50 late precache verification summary (2026-12-02)

The O50 measurements are complete on macOS across the
`f0a7dd3b` weapon and `5a11544c` NPC/prop changes and the
[foreground Canals verification](#live-canals-01-pacing-outdoor-metal-gpu-slice-and-f3f4-check-2026-12-01-o1o3o9o20o22o50).

- Station 02 load: reported total 740.25 → 547.76 ms, request-to-installed
  809.82 → 608.20 ms, and GPU-skinned meshes 227 → 193.
- Late-spawn package checks: warm `PostUpdate` installation peak
  22.55–23.25 → 4.18–4.48 ms, with peak RSS 3,226–3,380 → 3,367–3,381 MB.
- Foreground Canals: `F3` and `F4` installation peaks 12.76 and 13.86 ms,
  with process RSS up to 1,218.0 MB and six reported pipeline compiles
  across the developer-action and post-spawn windows.

Windows-target strict Clippy passed in the implementation checkpoints.
Windows runtime scheduling is **not tested**. Remaining pipeline compilation
hitches are tracked under O9.

## O47 debris ragdoll-vs-ragdoll collision parity and sleeping pose skip (2026-12-02)

Follow-up on `O47` combat physics (`bc47a7a2` / `d07b5916` -> HEAD on Apple M1 Pro / Metal, `crates/hl2-simulation/src/{physics.rs,physics/hooks.rs,ragdolls.rs}`):

- **Debris ragdoll-vs-ragdoll filtering (`physics.rs`, `physics/hooks.rs`, `ragdolls.rs`):** `WorldSideMaterials::ragdoll_bodies` stores `(serial, debris)` via `spawn_ragdoll` (`true` for client ragdolls and gibs, `flags & SF_RAGDOLLPROP_DEBRIS != 0` with `SF_RAGDOLLPROP_DEBRIS = 4` for `prop_ragdoll`), and `filter_contact_pair` skips inter-ragdoll contact pairs when `(sa != sb && da && db)` while preserving intra-ragdoll `CRagdollCollisionRules` self-pairs and debris-vs-solid `prop_ragdoll` / solid-vs-solid pairs (`sim_physics` collision/island step savings).
- **Sleeping-ragdoll `Ragdolls::update` skip (`ragdolls.rs`):** `Ragdoll::pose_settled` tracks whether a resting ragdoll's final pose has been written to `scene.ragdoll_matrices`, skipping matrix recomputation and `scene.ragdoll_frame` advances once all bodies sleep until removed or woken (`post_physics_impacts` / `fixed_simulation` / render pose-signature savings, outside `sim_physics`).

### `scripts/checks/sector_locality.py` (`bc47a7a2` vs candidate `--rounds 2 --require-local`, `fights`)

| Stop (`fights`, 80 NPCs) | Baseline `sim_physics` R1 / R2 (`ms/tick`) | Candidate `sim_physics` R1 / R2 (`ms/tick`) | Baseline -> Candidate simulating ragdolls (R1 / R2 end) |
|---|---:|---:|---|
| `before-trashcan` | `1.413 / 1.430` | `1.388 / 1.431` | `9 / 9` (`21–22` spawned falling) -> `10 / 9` |
| `backyard` | `1.229 / 1.291` | `1.237 / 1.181` | `9` -> `6 / 8` |
| `plaza-hall` | `0.943 / 1.280` | `0.975 / 1.151` | `5` -> `6 / 5` |
| `plaza` | `1.288 / 1.118` | **`0.841 / 0.753`** (`-34.7%` / `-32.6%`) | `7` -> `3 / 3` |
| `playground-corridor` (`0` shots) | `1.204 / 1.354` | **`0.778 / 0.534`** (`-35.4%` / `-60.6%`) | `6` -> `2 / 1` |
| `playground` (`0` shots) | `0.683 / 1.107` | **`0.601 / 0.332`** (`-12.0%` / `-70.0%`) | `2` -> `1 / 0` |

In `before-trashcan` and `backyard`, `8–10` freshly spawned ~16-body ragdolls are actively falling against floor geometry simultaneously, so active-dying `sim_physics` remains `~1.2–1.4 ms/tick` (`fixed_simulation` `4.464 / 4.537` vs `4.459 / 4.520 ms`). Once corpses rest in a shared corridor/playground (`plaza` onward), eliminating corpse-on-corpse piling drops simulating ragdoll count (`6 -> 2 / 1`) and `sim_physics` (`-33%` to `-70%`), bringing Round 2 `playground-corridor` `fixed_simulation` from `3.851 -> 2.879 ms` (`frame_p95 7.837 -> 6.759 ms`) and `playground` `fixed_simulation` from `3.288 -> 2.409 ms` (`frame_p95 7.505 -> 6.608 ms`).

### Headless `mixed-crowd.json` (`d1_trainstation_02`, `10 ms` sampler + `--profile`)

Measured under the `10 ms` stack sampler (`20 s` window, `76/76` spawns, `Combat: 41, Alert: 6, dead: 0`): `ragdolls.forced_sleeps` fell **`29 -> 22`** (`-24.1%`), `StagedIslandSolver` share of `fixed_step` fell **`9.4% -> 7.0%`**, `NarrowPhase::compute_contacts > process_pair` fell **`7.5% -> 4.9%`**, and `Ragdolls::update` dropped out of the top-25 `fixed_step` entries (`3 -> <2`); sampled stage means shifted `sim_physics 0.782 -> 0.773 ms`, `sim_ai 0.582 -> 0.570 ms`, `fixed_simulation 3.318 -> 3.418 ms`, `fight frame 6.00 -> 6.24 ms`, and `frame_total 7.633 -> 7.838 ms` (higher wall-clock sampling jitter under the 20s sampler).

### Verification & remaining gaps

- `hl2-simulation` unit tests passed (including `debris_ragdolls_ignore_each_other_while_solid_ragdolls_still_collide` covering debris-vs-debris, solid-vs-solid, debris-vs-solid, and same-serial self-collision pairs, and `sleeping_ragdoll_skips_update_and_frame_bump_until_woken` covering spawned-asleep, awake-to-sleep, woken active corpses, and `prop_ragdoll` entries), `validate.sh`, `check_windows.sh`, and `13/13` targeted physics/ragdoll replays (`crossbow`, `pallet-*`, `physcannon*`, `crate-*`) passed.
- [Follow-up verification](#o47-matched-ragdoll-control-and-packaged-comparison-2026-12-02) covers the matched awake/settled benchmark, unsampled mixed-crowd comparison, and full replay suite. Live Canals sky/flashlight pacing and Windows runtime remain **not tested** in that checkpoint.

## O47 physics during active combat and after ragdolls settle (2026-12-02)

Packaged release `bc47a7a2` on macOS Apple M1 Pro / Metal, Station 02, 1920×1080.
Replayed the `fights` fixture generated by `scripts/checks/sector_locality.py`
with `--background --uncapped --profile`. Added a console marker at the start
of each selected profile window and attached macOS `sample` for two seconds
at 10 ms intervals. Stage means cover each 220-tick window. Sample counts are
inclusive and can overlap.

| Window | Shots | Physics mean per tick | Awake bodies, start → end | Simulating ragdolls, start → end | Awake ragdoll solids, start → end |
|---|---:|---:|---:|---:|---:|
| Before trash can (499–719) | 364 | 1.986 ms | 1 → 151 | 0 → 9 | 0 → 135 |
| Playground (2255–2475) | 0 | 0.380 ms | 19 → 3 | 1 → 0 | 15 → 0 |

The fight sample contained 23 physics-pipeline stacks, including 13 in
collision detection (9 in narrow-phase contact calculation) and 7 in island
build/constraint solving. The broad-phase update appeared within 4 stacks.
The playground sample had 2 physics-pipeline stacks. Eight ragdolls remained
present at the end of the playground window, with all their solids asleep.

The previous two rounds of the same packaged executable had zero playground
shots, but ended that window with 2 and 5 simulating ragdolls (25 and 71 awake
solids), at 0.683 and 1.107 ms/tick. Their playground controls without added
NPCs measured 0.124–0.127 ms/tick, separated crowds 0.168–0.178 ms/tick, and
supplies 0.143 ms/tick in both rounds. The fight windows differed in combat,
camera and awake actors. The measurements associate the higher cost with
awake ragdolls and point to contacts and constraint solving for follow-up.
A controlled comparison with the same placement and ragdoll population in
awake and settled states, Windows runtime, and live Canals pacing are
**not tested**. O47 remains partly done.

## O18/O47 bitmask sight rays, early-exit LOS, superset pose reuse, and eye-target caching (2026-12-02)

Target `fixed_simulation` (`sim_ai`, `sim_scene`, `eyes`, and studio hitbox setup) CPU cost in heavy crowds on packaged release `bin/hl2-bevy` (`118bc26f` baseline vs HEAD on Apple M1 Pro / Metal):

- **Bitmask sight filtering and early-exit LOS (`crates/hl2-simulation/src/physics/rays.rs`, `ai/host.rs`):** `SIGHT_GROUPS` excludes `NPC_GROUP` in the interaction bitmask before query predicates run, and `masked_ray_blocked` (`intersect_ray().next().is_some()`) short-circuits boolean queries without full closest-hit traversal (`sight_blocked` for `SightWorld::visible`, `ray_blocked` for gaze occlusion). `PhysicsSight::first_solid` uses `filtered_sight_ray` (`SIGHT_GROUPS`) with shared `blocks_sight` filtering.
- **Per-frame scratch reuse & early-exit gaze fallback (`crates/hl2-bevy/src/eyes.rs`):** `nearest_visible_candidate` reuses a per-frame `in_cone` candidate scratch `Vec` across `eyes::present` calls (removing per-actor allocation), sorts by `(distance.total_cmp, original_ordinal)` to preserve tie-break order, and stops on the first `!ray_blocked` candidate.
- **Superset partial-mask `PoseMemo` reuse and `eye_cache` (`crates/hl2-simulation/src/entities/choreography/pose.rs`, `choreography.rs`):** `PoseMemo` keys partial-mask (`Some(bones)`) requests by `(actor, rig)` and reuses covering masks via `covers` (retaining broader partial masks on overwrite) so attachment, hitbox, and gaze callers share skeletons within the same tick while full-body requests bypass the memo; `update_heads` adds a pass-local `eye_cache` invalidated per actor after updating `self.heads`.
- **Precomputed hitbox bone masks and one-shot disable skipping (`crates/hl2-simulation/src/physics/hitboxes.rs`, `gameplay.rs`):** `StudioHitboxSet` caches `rig.hitbox_bones()`, and `pose_studio_hitboxes` skips disabled actors once `disabled_applied` is recorded (invalidated in `set_npc_hitboxes` and `enable_hitboxes`).

### Headless `mixed-crowd.json` (`d1_trainstation_02`, `10 ms` sampler + `--profile`)

Measured under the `10 ms` stack sampler (`20 s` window, `75/75` spawns, `Combat: 41, Alert: 6, dead: 0`):

| Metric | Baseline (`118bc26f`) | Final (HEAD) | Delta |
|---|---:|---:|---:|
| Snapshots / fight frame (last 8 windows) | `1429` / `6.10 ms` | `1297` / `6.00 ms` | `-0.10 ms` |
| `fixed_step` busy samples (`ms/f`) | `472` (`33.0%` / `2.01 ms`) | `266` (`20.5%` / `1.23 ms`) | **`-43.6%` (`-38.8%` ms/f)** |
| `AiRuntime::think` samples | `67` | `34` | **`-49.3%`** |
| `pose_npc_hitboxes` (`actor_matrices_of`) | `48` (`43`) | `35` (`33`) | **`-27.1%`** |
| `Scene::attachment_frames_for_instance` | `43` | `14` | **`-67.4%`** |
| `eyes::present` ray queries | `37` (`projectile_ray`) | `2` (`ray_blocked`) | **`-94.6%`** |
| Run-mean `eyes` stage (`--profile`) | `0.320 ms` | `0.235 ms` | **`-26.5%`** |
| Run-mean `sim_ai` stage | `0.633 ms` | `0.582 ms` | **`-8.1%`** |
| Run-mean `sim_scene` stage | `0.629 ms` | `0.608 ms` | **`-3.3%`** |
| Run-mean `sim_hitboxes` stage | `0.383 ms` | `0.385 ms` | flat |
| Run-mean `sim_physics` stage | `0.854 ms` | `0.782 ms` | `-8.4%` |
| Run-mean `fixed_simulation` stage | `3.490 ms` | `3.318 ms` | **`-4.9%`** |
| Run-mean `animation` / `frame_total` | `0.825` / `7.485 ms` | `0.853` / `7.633 ms` | `+0.028` / `+0.148 ms` |

### `scripts/checks/sector_locality.py` (`118bc26f` 1 round vs Final `--rounds 2 --require-local`)

- `crowds` (`80` NPCs) `sim_ai` across the 6 stops: Baseline `[0.223, 0.236, 0.225, 0.275, 0.278, 0.326] ms` vs Round 1 `[0.224, 0.229, 0.221, 0.272, 0.257, 0.283] ms` and Round 2 `[0.205, 0.212, 0.209, 0.255, 0.246, 0.282] ms` (2-round mean `[0.214, 0.221, 0.215, 0.263, 0.251, 0.282] ms`, `-4.0%` to `-13.5%`). `sim_hitboxes` stayed flat on living crowds (`[0.406..0.449]` vs R1 `[0.411..0.450]` / R2 `[0.391..0.459] ms`) because actor `animation_time` advances every tick.
- `fights` (`80` NPCs): `sim_ai` `[0.710, 0.503, 0.522, 0.445, 0.412, 0.322] ms` -> R1 `[0.693, 0.485, 0.525, 0.393, 0.396, 0.340] ms` / R2 `[0.685, 0.505, 0.402, 0.451, 0.368, 0.355] ms`; `sim_physics` remains the dominant simulation consumer in `fights` (`1.413 / 1.430 ms` at `before-trashcan` vs `1.392 ms` baseline). Because `sector_locality.py` runs with `--uncapped`, `visibility::present` updates `set_pvs` on wall-clock render frames, causing `UpdateEfficiency` / decision phase jitter between runs of the same binary (`seeded` `ai_thinks` `2588` in R1 vs `2590` in R2; R1 matched baseline `fights` engaging counts identically through the first four stops `77, 69, 70, 71` and differed `-2`/`-1` late, while R2 varied `79, 67, 67, 67, 55, 55` with `shots 364/65/29/17/3/0`).

### Verification & remaining gaps

- Final-patch tests passed: `hl2-simulation` (`926 passed; 0 failed; 41 ignored`), `hl2-bevy --lib eyes` (`5 passed; 0 failed`), and targeted packaged replays (`9/9`: `attention`, `monitors-breen-screen`, `pistol-level`, `face-security-1805`, `crossbow`, `physcannon-npc-impact`, `studio-decal-cop`, `trace-bleed-cop-wall`, `flashlight_shadows`); the full `114/114` replay pass ran before trimming the transient live pose-hash check and was **not re-run** on the final tree.
- [Packaged follow-up](#o18-paired-npc-scaling-and-sight-ray-verification-2026-12-02) covers the plaza, paired O32 manhack sweep, unsampled mixed-crowd A/B and final replay suite. Multi-round baseline `sector_locality.py` and Windows runtime are **not tested**.

## Live Canals foreground standing & moving pacing re-capture (2026-12-01, `d574afa6`, O1/O9/O20/O22)

Live foreground `d1_canals_01` session (`a5aa471b04129184`, everyday release `advanced-options,debug-tools`, Apple M1 Pro / Metal, maxed Retina `(3456, 2234)` at 120 Hz, 4x MSAA, full HDR, Advanced motion blur — after Ultra world blur removal, `O20` blur cuts, and `O9` sky warm-up):

- Completed 4-task session plan (`standing_prep` 2 s, `standing` 12 s, `prepare_move` 6 s, `outdoor_action` 25 s) plus two sequential Metal System Traces (`10 s` standing, `15 s` moving). `resources.jsonl` (`566` samples over `567.3 s`): CPU `171.2%` mean / `183.6%` p50, RSS `450.7 MB` mean / `1035.4 MB` max, GPU `76.1%` mean / `79.0%` p50, GPU memory `1346.5 MB` mean / `1925.6 MB` max, swap delta `+161.4 MB` (`1193.8 -> 1355.2 MB`).

| Metric | Capture 5 (`aa2a7eec`, outdoor moving) | Slowdown slice (`423f463c`, moving) | Standing (`d574afa6`, 10 s Metal) | Moving (`d574afa6`, 15 s Metal) |
|---|---:|---:|---:|---:|
| Displayed frames (`120 Hz`) | `1,753` | `1,613` | `1,253` | `1,843` |
| 1-refresh frames | `94.9%` (`1,664`) | `89.3%` (`1,441`) | **`99.6%`** (`1,248`) | **`99.6%`** (`1,836`) |
| Multi-refresh frames | `84` (2x), `2` (3x), `3` (4x) | `166` (2x), `1` (3x), `1` (5x), `3` (6x), `1` (64x) | `3` (2x), `2` (4x) | `4` (2x), `1` (4x), `2` (5x) |
| Repeated refreshes / effective FPS | `97` / `113.7 FPS` | `250` / `103.9 FPS` | **`9` / `119.1 FPS`** | **`15` / `119.0 FPS`** |
| GPU busy mean / p50 (`ms`) | `6.86` / `6.36` | `7.32` / `7.17` | `5.56` / `5.52` | **`5.18` / `5.20`** |
| GPU busy p95 / p99 / max (`ms`) | `10.34` / `11.43` / `12.46` | `10.21` / `11.62` / `15.58` | **`6.66` / `7.24`** / `9.85` | **`6.28` / `8.22`** / `12.79` |
| GPU frames `> 8.33 ms` | `322/1,755` (`18.3%`) | `348/1,634` (`21.3%`) | **`1/1,256` (`0.08%`)** | **`17/1,847` (`0.92%`)** |
| `main_pass_3d` Frag + Vert (`ms/f`) | `2.685 + 0.479` (`2.0/f`) | `2.958 + 0.192` (`2.0/f`) | `2.093 + 0.406` (`2.0/f`) | `2.329 + 0.405` (`2.0/f`) |
| `early prepass` Frag + Vert (`ms/f`) | `0.936 + 0.333` (`1.0/f`) | `0.495 + 0.057` (`1.0/f`) | `0.449 + 0.056` (`1.0/f`) | `0.485 + 0.055` (`1.0/f`) |
| `viewmodel_animation_blur` Frag (`ms/f`, active mean / p99) | `0.502` (`2.293` / `4.098`, `0.2/f`) | `1.354` (`1.387` / `4.210`, `1.0/f`) | `0.453` (`0.483` / `0.924`, `0.9/f`) | **`0.369` (`0.453` / `0.811`, `0.8/f`)** |
| `weapon_reduce_4` Frag (`ms/f`, active mean / p99) | `~0.25` | `0.682` (`0.702` / `1.744`, `1.0/f`) | `0.142` (`0.152` / `0.203`, `0.9/f`) | **`0.068` (`0.083` / `0.140`, `0.8/f`)** |
| `weapon_reduce_32` / `weapon_motion_dilate` Frag (`ms/f`) | `~0.25` combined | `0.199` / `0.071` | `0.130` / `0.191` | `0.079` / `0.116` |
| `source_motion_blur` Frag (`ms/f`) | `~1.112` (`0.9/f` Ultra world) | `0.403` (`1.300` mean, `0.3/f`) | `0.082` (`1.337` mean, `0.1/f`) | `0.153` (`1.322` mean, `0.1/f` camera only) |
| `source_bloom` Frag + Vert (`ms/f`) | `0.512 + 0.107` (`4.1/f`) | `0.350 + 0.061` (`4.1/f`) | `0.629 + 0.055` (`4.1/f`) | `0.618 + 0.055` (`4.1/f`) |
| `simple_pass_3d` (`SkyCamera`) Frag + Vert (`ms/f`) | `0.508 + 0.071` (`1.0/f`) | `—` | `0.600 + 0.068` (`1.0/f`) | `0` (non-sky portion of run) |

- **Notes & gaps:** Neither the standing nor moving slice used the flashlight (`shadow_spot_light_0` `0/f`), and the `15 s` moving slice covered non-sky leaves (`simple_pass_3d` `0/f`). Because `--report` (`report.json`) was not flushed when the live window closed, live `--profile` CPU stage distributions and live `pipeline_compiles` counts from that session are **not tested**; however, headless `d1_canals_01` (`spawn_sky_visibility` `false/false -> frames_2d=6, frames_3d=6`) and `pvs-walk.json` (`d1_trainstation_02`, `frames_2d=1235, frames_3d=1235`) at `d574afa6` both verified `pipeline_compiles.total = 0` (`dropped_events = 0`).

## O20 tight viewmodel bounds, sub-rect snapshot, and blur shader reduction (2026-12-01)

Target viewmodel motion reconstruction cost at maxed Retina (`3456x2168`, 4x MSAA, full HDR, Advanced motion blur, Apple M1 Pro / Metal) in `plugins/hl2-advanced-options`:

- **Near-plane AABB edge clipping & sub-rect snapshot (`weapon_blur/region.rs`, `weapon_blur.rs`):** `project` clips straddling AABB edges against `w = 1e-4` instead of failing open to `[0, 0, 1, 1]` whenever a viewmodel back corner sits behind the camera, and `snapshot` copies only `MotionRegion::pixel_rect` (the dilated tile bounds + 1 px margin) rather than the entire `3456x2168` target.
- **Single-sample reduction & zero-motion depth skip (`weapon_blur.wesl`):** `reduce_raw` reads sample 0 (`textureLoad(raw, p, 0).xy`) matching `weapon_tap` and skips `raw_depth` when motion is zero; `reduce_tiles` skips `previous_field` reads when `data.flags.z == 0.0`.
- **Reach-gated dilation & composite loop (`weapon_blur.wesl`):** `dilate` skips tiles whose motion extent cannot reach the center tile, and `composite` scales trail samples (`5..15` odd taps), skips `sqrt`/projection math when `sample.z == 0.0`, hoists loop invariants, and guards `frame`/`base` accumulation on non-zero weights.

### Headless `animated-fire.json` Metal System Trace A-B-B-A (`d2aa281a` vs final `dilate` build)

All four runs on `d1_trainstation_02` at `3456x2168`, 4x MSAA, full HDR, Advanced motion blur (`6 s` trace window each):

| Run | GPU busy mean / p50 / p95 / p99 / max (ms) | `>8.33 ms` | `viewmodel_animation_blur` Frag (ms/f / call mean / p99) | `weapon_reduce_4` Frag (ms/f / call mean / p99) | `weapon_reduce_32` Frag (ms/f) | `weapon_motion_dilate` Frag (ms/f) |
|---|---|---:|---|---|---|---|
| `1-A` (`d2aa281a`) | `6.78 / 6.13 / 11.08 / 11.87 / 17.01` | `44/216` | `0.843` / `1.626` / `3.851` (`0.5/f`) | `0.292` / `0.574` / `1.160` | `0.098` | `0.040` |
| `2-B` (HEAD) | `6.94 / 6.55 / 9.78 / 11.34 / 11.82` | `76/392` | `0.884` / `1.480` / `4.067` (`0.6/f`) | `0.149` / `0.250` / `0.620` | `0.137` | `0.112` |
| `3-B` (HEAD) | `7.00 / 6.63 / 9.96 / 11.17 / 12.42` | `74/373` | `0.936` / `1.479` / `3.859` (`0.6/f`) | `0.156` / `0.248` / `0.606` | `0.142` | `0.118` |
| `4-A` (`d2aa281a`) | `7.34 / 6.46 / 11.72 / 14.86 / 21.93` | `96/299` | `1.144` / `1.944` / `4.668` (`0.6/f`) | `0.373` / `0.660` / `1.684` | `0.122` | `0.047` |

Per-call `weapon_reduce_4` dropped `-60%` (`0.574 / 0.660 -> 0.250 / 0.248 ms`, `p99 1.160 / 1.684 -> 0.620 / 0.606 ms`), active `viewmodel_animation_blur` fell `1.626 / 1.944 -> 1.480 / 1.479 ms/call`, and `Blit Command 0` fell `0.256 / 0.308 -> 0.221 / 0.215 ms/f`, while reach-gating `dilate` added `+0.07 ms/f` (`0.040–0.047 -> 0.112–0.118 ms/f`). Across active `0.6/f` runs (`4-A` vs `2-B`/`3-B`), `>8.33 ms` frames fell `32.1%` (`96/299`) to `19.4–19.8%` (`76/392`, `74/373`), `p95` fell `11.72 -> 9.78–9.96 ms`, `p99` fell `14.86 -> 11.17–11.34 ms`, and `max` fell `21.93 -> 11.82–12.42 ms`.

### `check_blur_performance.py` (`3456x2168`, 4x MSAA, 3 alternating retail Enabled vs Advanced pairs)

| Scene | Retail Enabled median / p95 / p99 | Advanced median / p95 / p99 | Ratio | Guards (`mean`, `p95`) | Env comparable pairs |
|---|---|---|---:|---|---|
| `still` (pre-tweak `dilate`) | `5.015 / 6.0 / 7.0 ms` | `5.379 / 7.0 / 10.0 ms` | `1.073x` | pass / pass | `2/3` (`1` GPU baseline drift) |
| `turn` (pre-tweak `dilate`) | `5.302 / 7.0 / 12.0 ms` | `5.958 / 7.0 / 8.0 ms` | `1.124x` | pass / pass | `0/3` (`2` GPU, `1` CPU baseline drift) |
| `swing` (`o20-final` HEAD) | `5.067 / 6.0 / 7.0 ms` | `5.726 / 8.0 / 8.0 ms` | `1.130x` | pass / pass | `2/3` (`1` CPU+GPU baseline drift; pre-tweak `3/3` at `1.059x`) |

Re-running `still` and `turn` (`BLUR_LABEL=o20-after-stillturn`, pre-tweak `dilate`) also passed all `mean` and `p95` guards (`still` `1.089x`: `5.181 -> 5.640 ms`, `p95 6.0 -> 7.0`, `2/3` comparable; `turn` `1.212x`: `5.317 -> 6.446 ms`, `p95 7.0 -> 8.0`, `0/3` comparable from idle GPU baseline drift). `still` and `turn` on the final `sqrt`-free `dilate` build were **not re-run**.

### Functional, regression, and visual checks

- `hl2-advanced-options --all-features` unit tests: **`59/59` passed** (including `near_plane_clipping_keeps_off_axis_viewmodel_box_tight` and `pixel_rect_covers_dilated_tiles_with_margin_and_stays_in_bounds`).
- Targeted replays (`motion_blur_options`, `viewmodel_motion_blur`): **`2/2` passed**.
- `check_weapon_blur.py`: all `8/8` surface cases (`pistol`, `switch`, `reload`, `smg` x `none`/`x4`) passed (`0` borrowed/lost coverage), `crowbar_120`, `smg_120` (`26,351` reversed in counts), and `idle` passed; `weapon_turnover_smg_45` varied with `--timescale 1 --max-fps 45` wall-clock tick alignment (`33` and `95` in two suite runs vs `26,295` when run standalone vs `13,033` on `d2aa281a`).
- Side-by-side look captures (`crowbar-air`, `crowbar-ground`, `revolver-fire`, `revolver-reload`, `smg-fire`, `grenade-throw`, `bugbait-throw`) verified matching weapon trails without banding or clipping.
- Live foreground Canals `pacing` re-capture and Windows runtime remain **not tested**.


## Live Canals slowdown capture (2026-12-01, O1/O3/O9/O20/O22)

Packaged release at `423f463c` (`1c7cb703430ded99`, advanced-options and debug-tools), Apple M1 Pro / Metal, `d1_canals_01`, foreground `3456×2234` surface at 120 Hz. Ran live `pacing` with `--profile`, objective markers, resource sampling and a 15-second Metal trace when HUD FPS stayed below 115 for two seconds. Started objectives manually after the automatic start remained gated. Used the console log when the trigger was absent from the game log. The seven-minute wall budget yielded 90 seconds of active objectives. F3/F4 never unlocked.

| Metric | Capture 5 (`aa2a7eec`) | Slowdown capture (`423f463c`) |
|---|---:|---:|
| Effective FPS in Metal slice | 113.7 | 103.9 |
| Frames displayed for one refresh | 94.9% | 89.3% |
| Repeated refreshes | 97 | 250, including one 64-refresh interval |
| GPU busy mean / p95 / p99 | 6.86 / 10.34 / 11.43 ms | 7.32 / 10.21 / 11.62 ms |
| GPU busy over 8.33 ms | 322/1,755 (18.3%) | 348/1,634 (21.3%) |
| Active viewmodel blur fragment mean / p99 | 2.29 / 4.10 ms | 1.39 / 4.21 ms |
| Ordinary-play pipeline compiles | 10 | 1 |

The new trace deliberately targeted a slow stretch. The route, blur workload and selected windows differ from Capture 5, so the measurements describe the two runs and cannot isolate the effect of the intervening changes. Viewmodel blur ran almost every frame in the new slice, averaging 1.35 ms of fragment work across all frames. The main 3D pass accounted for 3.15 ms/frame across vertex and fragment work.

- Excluding paused intervals, seven complete standing windows had a median of 120.0 FPS. Of 77 complete ordinary-play windows, 48 were below 115 FPS and 23 below 100 FPS. Median was 110.2 FPS and the slowest frame was 52.82 ms. The report retained 562 frame windows with zero drops.
- One ordinary-play `source.wesl` opaque variant compiled with `msaa=4` and `cull=none`. It occurred during the first-use objective. Zero compile events were dropped. The specific triggering action is **not tested**.
- Across the full profile, `render_views` averaged 4.79 ms, with p99 bounded by 11.50 ms. Its worst samples fell outside active objective play.
- Separate standing compositor pacing, the full O1/O9 scene matrices, the O20 comparative crowbar test, F3/F4, and Windows runtime are **not tested** in this capture.

## O18/O47 lazy attention, PVS-culled shadows, and culled animation (2026-12-01)

Target heavy-crowd and multi-sector CPU scaling (`crates/hl2-simulation/src/attention.rs`, `crates/hl2-bevy/src/{shadows.rs,shadows/caster.rs,visibility.rs,rendering/animated.rs}`), A/B measured on packaged release `bin/hl2-bevy` (`9ad7854f` baseline vs HEAD on Apple M1 Pro / Metal):

- **Lazy `attention::think` (`hl2-simulation/src/attention.rs`):** `LookTargets::fade_random_for_scripted` and `needs_candidates` now short-circuit before building look candidates, querying eye attachments, or casting LOS rays unless the actor's random glance timer is due.
- **PVS-culled casters and dynamic silhouette caching (`hl2-bevy/src/{shadows.rs,shadows/caster.rs}`):** `potentially_visible` distinguishes un-tested (`0`), all-culled (`1`), and visible (`2`) entities when active PVS draws exist so culled casters skip shadow placement/projection; dynamic casters track `last_silhouette = (clip, key, layers, rotation_bits)` (cleared in `Caster::invalidate`) and skip re-rasterization when neither pose nor rotation changed.
- **Culled animation and flex skipping (`hl2-bevy/src/{visibility.rs,rendering/animated.rs}`):** `present_entities` skips skinning and facial flexes via `skip_culled_animation` when an actor already has a valid `sampled` pose, is not during `VariantWarmup`, and is either `draw_hidden` or confirmed PVS-culled in a stable camera cluster (`camera_cluster_stable` / `point_visible`).

### `sector_locality.py --rounds 1 --require-local` (`crowds`, `fights`, `supplies`, `control`)

| Run | Metric | Before (`9ad7854f`) | After (Commit 3) | Delta |
|---|---|---|---|---|
| `crowds` (80 NPCs) | `shadows.rebuilds` | `27,767` | `8,784` | **-68.4%** |
| `crowds` | `shadows.silhouettes` | `192,353` | `57,346` | **-70.2%** |
| `crowds` | `animation` mean | `0.570 ms` | `0.297 ms` | **-47.9%** |
| `crowds` | `face_flex` mean | `0.140 ms` | `0.049 ms` | **-64.7%** |
| `crowds` | `shadows` mean | `0.730 ms` | `0.268 ms` | **-63.3%** |
| `crowds` | 6-stop `frame_total` / `p95` | `4.01–5.10` / `5.39–6.97 ms` | `3.91–4.95` / `5.09–5.94 ms` | `p95` improved at all 6 stops |
| `fights` (80 NPCs) | `shadows.rebuilds` | `87,722` | `42,667` | **-51.4%** |
| `fights` | `shadows.silhouettes` | `120,312` | `46,337` | **-61.5%** |
| `fights` | `animation` mean | `0.622 ms` | `0.296 ms` | **-52.3%** |
| `fights` | `face_flex` mean | `0.157 ms` | `0.047 ms` | **-70.0%** |
| `fights` | `shadows` mean | `0.591 ms` | `0.245 ms` | **-58.6%** |
| `fights` (`before-trashcan`) | `frame_total` / `p95` | `7.42` / `11.91 ms` | `6.77` / `10.53 ms` | **`-0.65 ms` mean / `-1.38 ms` p95** |

### Headless `mixed-crowd.json` (`d1_trainstation_02`, `--profile --report`)

| Metric | Before (`9ad7854f`) | After (Commit 3) | Delta |
|---|---|---|---|
| `pipeline_compiles.total` | `0` | `0` | unchanged |
| `shadows.rebuilds` | `37,063` | `30,313` | **-18.2%** |
| `shadows.silhouettes` | `61,172` | `32,702` | **-46.5%** |
| `shadows` mean | `0.708 ms` | `0.450 ms` | **-36.5%** |
| `animation` mean | `0.998 ms` | `0.901 ms` | **-9.8%** |
| `face_flex` mean | `0.315 ms` | `0.295 ms` | **-6.5%** |
| `main_schedule.PostUpdate` mean | `4.119 ms` | `3.935 ms` | **-4.5%** |
| `render_graph` mean | `2.827 ms` | `2.692 ms` | **-4.8%** |
| `fixed_simulation` mean | `3.940 ms` | `3.889 ms` | **-1.3%** |
| `frame_total` mean / `p95` | `7.835` / `11.061 ms` | `7.978` / `10.837 ms` | single non-deterministic crowd run (`eyes` `0.368 -> 0.449 ms`) |

- Targeted replays (`flashlight_shadows`, `monitors-breen-screen`, `attention`, `face-security-1805`): **4/4 passed (`37 s`)**.
- Also baseline-measured `O46` on `9ad7854f` (`scripts/checks/prop_scaling.py --rounds 1` on `empty-0`, `mixed-100`, `battery-100`): `settled_mean_ms` rose `+0.148 ms/f` (`3.907 -> 4.054 ms`, `frame_total 3.581 -> 3.768 ms`) for `mixed-100` and `+0.232 ms/f` (`3.907 -> 4.138 ms`, `frame_total 3.581 -> 3.795 ms`) for `battery-100` (`render_assets 0.315 -> 0.324 ms/f`, `shadows 0.106 -> 0.157 / 0.161 ms/f`, `p95 = p99 = 5.0 ms`).
- Not tested in this pass: full shared replay suite, `O32` manhack sweep, multi-round `sector_locality.py`, Low/High shadow split & 30/60 counts for `O46`, live foreground run, and Windows runtime.


## O9 ragdoll-fade warm-up & pause prepass retention (2026-12-01)

Eliminated remaining mid-play `source.wesl` ragdoll-fade and pause-toggle shader recompiles surfaced by Capture 5 (`d1_canals_01`):

- **Skinned & morphed ragdoll-fade warm-up (`effects/warmup.rs`, `rendering/lighting.rs`):** `spawn_ragdoll_fade_warmups` warms distinct `(MaterialKey, morphed)` `AlphaMode::Blend` variants for skinned `ModelLit` draws behind the loading cover (`skinned_triangle_mesh` / `skinned_morphed_triangle_mesh`), promoting `envmap_tint.w = 1.0` when `lit.reflects()` is true (reflecting models initialize with `envmap_tint.w = 0.0` before `present_lighting` assigns a cubemap). On headless `mixed-crowd.json` (`d1_trainstation_02`, packaged release `--profile`), mid-play `pipeline_compiles` dropped **`2 -> 0`** (`events: []`, `frame_total` mean `7.835 ms`, `render_graph` mean `2.827 ms`).
- **Pause prepass retention (`hl2-advanced-options` `bevy.rs`, `bevy/host.rs`, `bevy/viewmodel_blur.rs`):** `BlurFrame::paused` separates pause gating from camera prepass attachment so `ViewmodelCamera` retains `MotionVectorPrepass` and motion textures while paused (`WeaponBlur.max = 0.0` skips `snapshot`/`reconstruct` work while paused and re-warms over 3 frames on resume), avoiding non-`MOTION_VECTOR_PREPASS` weapon compiles on pause/unpause. `motion_blur_options` and `viewmodel_motion_blur` replays passed (`2/2`).
- **Compile diagnostics (`performance/pipeline_compiles.rs`):** `describe` now appends non-default `cull=` (`none`/`front`), `depth=` (`always`/`never`), and `blend=` (`add`/`alpha_add`/`mul`/`mod2x`/`custom`) tags.
- Live foreground `d1_canals_01` re-capture and Windows runtime remain **not tested**.


## Remove Ultra world motion blur: headless `d1_canals_01` Metal check (2026-12-01, O1/O20)

Headless `d1_canals_01` (`artifacts/perf-traces/20261201-no-ultra-canals`, `1,500` frames at `3456x2168`, 4x MSAA, full HDR, Advanced motion blur, legacy `motion_blur_world: true` config resolved cleanly to `Advanced`) with a 10 s headless Metal System Trace (`gpu.trace` `255.7 MiB` pruned after export):

- GPU busy per frame (`44,087` intervals over `1,623` frames attributed by `hud_pass_2d`): **mean `2.91 ms`, p50 `2.77`, p95 `4.17`, p99 `4.96`, max `29.91`; `3/1,623` frames > `8.33 ms`**.
- World blur passes eliminated (`0` calls): `world_motion_blur`, `world_blur_composite`, `world_blur_downsample`, `world_blur_environment`, and `world_object_gather` are all absent; `raw_world` reported `0` passes / `0` texels, and `blur_memory` dropped to `1` unique 4x motion texture (`119.9 MB`, `6` unique textures total / `157.4 MB`).
- Pass breakdown (`ms/frame`): `main_pass_3d` `1.404` Frag + `0.170` Vert (`1.8–1.9/f`), `early prepass` `0.411` Frag + `0.060` Vert (`0.9/f`, vs `2.0/f` with world prepass), `source_bloom` `0.330 + 0.058`, `viewmodel_animation_blur` `0.172` Frag (`0.402` mean / `1.139` p99 at `0.4/f`), `weapon_reduce_4` `0.106` (`0.249` mean), `upscaling` `0.139 + 0.033`, `hud_pass_2d` `0.092 + 0.023`.
- `--profile` (`1,349` samples): `frame_total` **mean `4.340 ms`, p95 `4.984`, p99 `5.537`**, `render_graph` **mean `1.909 ms`, p95 `2.282`, p99 `2.564`**, `PostUpdate` `1.893 ms`, `fixed_simulation` `1.075 ms`, `0` mid-play `pipeline_compiles`.
- Headless static spawn excludes live outdoor scene traversal and combat (`main_pass_3d` `1.57 ms/f` vs `3.16 ms/f` outdoors in Capture 5); live windowed `pacing` re-capture after removing Ultra and Windows runtime are **not tested**.


## Live Canals 01 pacing, outdoor Metal GPU slice, and F3/F4 check (2026-12-01, O1/O3/O9/O20/O22/O50)

Foreground window on Apple M1 Pro / Metal (`aa2a7eec`, everyday release package `advanced-options,debug-tools`, `executable_sha256` `3f97994631ed5b02`, `trace_build=False`), maxed Retina `3456x2168` (`(3456,2234)` surface, 120 Hz, 4x MSAA, full HDR, Ultra motion blur), idle GPU `25.0%`, free memory `64.5 MB`, swap `1,220.0 MB`, `d1_canals_01` (`artifacts/perf-traces/20261201-live-canals-pacing`), `--profile` + `resource_sampler.py` (`1,478` samples, `1,483.5 s`) + 15 s Metal System Trace attached during outdoor play (`gpu.trace` `375.1 MiB` pruned after XML export).

Guided objectives (`live_perf_20261201_cont`, after initial opening 10 s + flashlight + attacks + kill): `outdoor_pacing` `30.01 s` (`stage_sample 134,256..144,806`, `unix 1796139669.8..1796139763.7`), `dev_late_precache` `25.78 s` (`144,806..147,640`, `unix 1796139763.7..1796139789.5`: `dev_loadout` `F3` at `145,756`, `dev_grenade` at `146,364`, `dev_spawn` `F4` at `147,640`).

### Outdoor 15 s Metal System Trace (`displayed_surfaces.xml` & `gpu_intervals.xml`)

- Display pacing (`1,753` displayed frames at 120 Hz): `1,664` (`94.9%`) 1-refresh, `84` (`4.8%`) 2-refresh, `2` (`0.1%`) 3-refresh, `3` (`0.2%`) 4-refresh; **97 repeated refreshes**, **effective FPS 113.7** (versus `118.3 FPS` on the fast stretch in `artifacts/perf-traces/live-20261128`).
- GPU busy per frame (`76,948` intervals over `1,755` frames attributed by `hud_pass_2d`): **mean `6.86 ms`, p50 `6.36`, p95 `10.34`, p99 `11.43`, max `12.46`; `322/1,755` frames (`18.3%`) > `8.33 ms`**.

| Pass | Calls / frame | Fragment (ms/f) | Vertex (ms/f) | Call mean / p99 / max (ms) |
|---|---|---|---|---|
| `main_pass_3d` | 2.0 | 2.685 | 0.479 | Frag 1.342 / 1.835 / 2.62 |
| `early prepass` | 2.0 | 0.936 | 0.333 | Frag 0.468 / 0.759 / 1.00 |
| `viewmodel_animation_blur` | 0.2 | 0.502 | 0.008 | Frag 2.293 / 4.098 / 4.48 |
| `weapon_reduce_4` / `32` / `dilate` | 0.3 | 0.226 | 0.024 | `reduce_4` Frag 0.452 / 1.026 / 1.38 |
| `world_motion_blur` + `composite` + `downsample` + `env` + `gather` | 0.9 | 0.949 | 0.160 | `motion_blur` Frag 0.548 / 0.880 / 1.00 |
| `source_bloom` | 4.1 | 0.512 | 0.107 | Frag 0.124 / 0.545 / 1.47 |
| `simple_pass_3d` | 1.0 | 0.508 | 0.071 | Frag 0.508 / 0.639 / 1.25 |
| `upscaling` + `present_pass_2d` | 1.0 | 0.336 | 0.064 | Frag 0.177 + 0.159 |
| `hud_pass_2d` | 1.0 | 0.051 | 0.025 | Frag 0.051 / 0.064 / 0.42 |

### Full-run `--profile`, `pipeline_compiles`, and `resources.jsonl`

- `--profile` (`163,325` samples over `176,393` frames): `frame_total` mean `8.533 ms`, p95 `<=9.250`, p99 `<=17.500`, max `54.97` (`render_views` mean `4.349`, p99 `<=10.750`, max `46.26`; `render_graph` mean `1.764`, p99 `<=4.125`, max `38.19`; `PostUpdate` mean `1.864`, p99 `<=3.125`, max `13.86`; `render_assets` mean `0.293`, max `10.70`; `hud` mean `0.615`, max `10.70`; `fixed_simulation` mean `0.163`, max `3.82`). The two `frame_total` maxima (`54.97 ms` / `48.99 ms` at `samples 156,478` / `157,836`) fell late during background `xctrace` bundle flush.
- `frame_windows` retained only the trailing `129` 1 s windows (`1796139808..1796139938`, `1,367` earlier windows dropped by the ring cap): `75/129` windows ran under 115 FPS (`48/129` under 100 FPS; `85.2–93.3 FPS` dips recorded at `1796139809..1796139814` prior to `xctrace`). Earlier `frame_windows` outside those 129 s were **not captured**.
- `pipeline_compiles` (`16` total, `0` dropped): **0** flashlight depth-shadow compiles (down from `4` in `live-20261128`). Ordinary play (`10` compiles across 5 frames: `2,902`, `35,577`, `66,646`, `135,132`, `137,270`) compiled `3` `effects.wesl` alpha-blend pipelines and `7` `source.wesl` variants (`render_graph` peaks `34.99 ms` at `2,752` and `34.37 ms` at `137,120`). `dev_late_precache` and post-spawn (`6` compiles across 3 frames: `146,422` x1, `148,910` x4 after `F4`, `154,121` x1, all `source.wesl`; `PostUpdate` `F3`/`F4` phase peaks `12.76 ms` at `145,189` and `13.86 ms` at `145,909`), versus a single 9-compile `~64 ms` `impulse 101` frame in `live-20261128`.
- `resources.jsonl` (`1,478` samples): overall CPU mean `152.9%` (max `256.0%`), RSS p50 `1,115.5 MB` (max `1,218.0 MB`), GPU busy mean `79.9%` (max `99.0%`), swap `1,220.0 -> 1,200.5 MB` (`-19.5 MB`). Phase slices: `outdoor_pacing` GPU mean `95.0%` (max `99.0%`), `dev_late_precache` GPU mean `92.1%` (max `99.0%`, CPU `203.1%`), `metal_rec` GPU mean `89.0%` (max `92.0%`, CPU `234.9%`).
- Windows runtime is **not tested**.


## O9 first entry into an area: what compiled, and the fix (2026-11-28)

A temporary render-world probe (removed; never committed) logged each pipeline waiting in Bevy's `PipelineCache` per frame on `pvs-walk.json`. The stalled frame (first entry into the outside area) queued 15 pipelines, all Bevy PBR `prepass_pipeline` / `*_mesh_pipeline` variants. Against the closest pipeline already compiled with the same label, they differ in two ways:

- `SKINNED` + `HAS_PREVIOUS_SKIN` (+ `MOTION_VECTOR_PREPASS`): skinned models drawn with the previous frame's skin. Bevy keys this on whether the skin was in the previous frame's skin buffer (`set_mesh_motion_vector_flags`), so a skinned draw has it only from its second drawn frame; the two warm-up frames queued it too late.
- No `MULTISAMPLED`: the monitor camera (`Msaa::Off`), which stays inactive until a screen comes into view.

Single probe runs of the walk, worst frame in the walk window:

| Warm-up | Worst frame |
|---|---|
| unchanged (two frames) | 125-139 ms |
| world `PvsDraw` draws warmed in place, monitors, four frames | 25.6 ms |
| monitors, four frames | 16.9 ms |
| monitors, two frames | 87.5 ms |

Kept: four warm-up frames and every eligible monitor counted as seen during the warm-up. Everyday packages at maxed Retina, A-B-B-A, four runs per side after a discarded one each (`ad414a26` vs `a5c77582`):

| Scene | Metric | A | B |
|---|---|---|---|
| `pvs-walk` | worst frame (window) | 124.9-125.3 ms | 16.1-17.1 (one run 36.1) |
| `pvs-walk` | mean / p99 | 3.98 / 6.38 | 3.96 / 6.38 |
| `quiet` | mean / p99 | 3.50 / 4.30 | 3.47 / 4.22 |
| `mixed-crowd` (two passes) | mean | 9.31, 9.32 | 9.49, 9.53 |
| `mixed-crowd` | p95 | 13.18, 13.12 | 13.71, 13.81 |
| `mixed-crowd` | `render_graph` max | 25.7-26.0 | 24.7-25.0 |
| console map load (3 rounds) | request to installed | 519-549 ms | 523-535 |
| console map load | worst frame (behind the loading screen) | 299-322 ms | 380-396 (first run from a new package path 2,576, cold) |

The crowd's `+0.2 ms` mean: one `trace-chrome` run per side shows it in physics (`solve_constraints` `5.23 -> 5.51 ms/f`, solver calls `7,038 -> 7,330` per frame), `npc_ai` (`0.37 -> 0.47`) and fixed ticks per frame (`1.17 -> 1.21`), not in the warm-up, render or monitor systems; draw counts are identical. The two extra warm-up frames most likely shift when the crowd fight starts, so it runs a different but repeatable course (inferred, not proven). A package with only the monitor change matched A's tick and frame counts.

## O28 PVS walk on Bevy 0.20.1 (2026-11-27)

Everyday package at `740db40c` (`advanced-options,debug-tools`), headless `d1_trainstation_02` at default settings, `test-inputs/performance-research/pvs-walk.json`: ten stops (spawn, hall, outside, entrance, boxes, plaza, bench, barrier, tic-tac-toe, hall again), each a teleport followed by walking or sprinting forward, ticks 60-1260 inside a `profile_window`, ending paused at the spawn pose. Each stop's report sample has the player's feet at the intended position (spawn `-4304,-224`, outside `-3104,-2018`, plaza `-2070,-2180`, barrier `-1856,-780`, tic-tac-toe `-4540,-3599`, ...). The report keeps view clusters only for the final pose, so the area change at each stop is inferred from these positions, not listed.

| Run | Samples | `source_pvs` mean | p95 | p99 | max | `culled_draws` / checked |
|---|---|---|---|---|---|---|
| 0 (discarded) | 4,304 | 0.035 | 0.055 | 0.066 | 1.176 | 984 / 1,122 |
| 1 | 3,850 | 0.039 | 0.061 | 0.090 | 1.161 | 984 / 1,122 |
| 2 | 4,349 | 0.035 | 0.054 | 0.064 | 1.161 | 984 / 1,122 |
| 3 | 4,203 | 0.037 | 0.059 | 0.074 | 1.194 | 984 / 1,122 |

Capture 3 had `source_pvs` p99 `1.804 ms` when moving across areas; the walk's p99 is `0.06-0.09 ms` and one transition per run reaches `1.16-1.19 ms`.

Every run also has one `127-133 ms` frame about 27% into the window (frames 1135 / 1227 / 1194), near the first entry into the outside area: `main_schedule.outside` `124.9-130.5 ms` and `render_graph` `23.0-24.8 ms` in the same frame, then a `25-28 ms` frame. Followed up under O9.

## O13 particle replays and mesh owners on Bevy 0.20.1 (2026-11-27)

Everyday and `trace` packages at `0c0f22b9` plus a temporary probe (removed; never committed) that counted each frame's `AssetEvent<Mesh>` events and classified each `Modified` mesh by the marker of the draw entity holding it (effect quads, eyes, shadow decals, animated models, HUD, decals, studio decals, gibs). Headless `d1_trainstation_02`, default settings.

The listed `effect-grenade` and `effect-explosion` replays are fidelity snapshots: they pause one tick after the effect starts, so all 12 stage calls fall in the 30-call warm-up. `test-inputs/performance-research/effect-burst.json` keeps their setup (loadout, SMG, the entrance closed), fires four SMG grenades 80 ticks apart, watches from the smoke replay's withdrawn camera, and wraps ticks 79-460 in a `profile_window`.

Rewritten meshes per frame (probe, 50-frame windows):

| Scene | Runs | Effect quads | Shadows | Animated | Eyes | HUD |
|---|---|---|---|---|---|---|
| `particles-smoke` | 3 | 0 | 0 | 0 | 0-0.1 | 1 idle, 9-12 with the weapon HUD |
| `effect-grenade` | 3 | 0 | 0 | 0 | 0 | 1 idle, 9-12.5 |
| `effect-explosion` | 3 | 0 | 0 | 0 | 0 | 1 idle, 9.4-12.9 |
| `effect-burst` | 4 | 0 | 0 | 0 | 0 | window mean 5.14 / 5.30 / 5.32 |

Effect quads draw from GPU storage buffers since O39 and rewrite a CPU mesh only on overflow, which none of these scenes reach. The load frame adds about 27 meshes once.

`effect-burst` `stages`, windowed, three runs after a discarded one (`715-722` samples each):

| Run | `render_assets` mean / p95 / p99 | `effects` mean | `hud` mean | `frame_total` mean / p99 |
|---|---|---|---|---|
| 1 | 0.404 / 0.564 / 0.642 | 0.144 | 0.176 | 7.51 / 12.64 |
| 2 | 0.398 / 0.557 / 0.610 | 0.143 | 0.180 | 7.47 / 12.45 |
| 3 | 0.393 / 0.543 / 0.605 | 0.143 | 0.178 | 7.45 / 12.40 |

`effect-burst` `trace` (three runs): `allocate_and_free_meshes` `0.226 / 0.286 / 0.278 ms/f` mean, p99 `1.33 / 1.71 / 2.09` (trace-inflated; compare with traces only). The crowd's traced `allocate_and_free_meshes` (`0.317 ms/f`) is in the backlog row.

Crowd, same probe on `c53b74b4` (everyday `stages`, `mixed-crowd.json` to the script's end, four runs, run 0 discarded):

| Run | Samples | `render_assets` mean / p95 / p99 / max | `frame_total` mean / p99 | Eyes / HUD rewritten per frame |
|---|---|---|---|---|
| 0 (discarded) | 1,706 | 0.575 / 0.855 / 1.152 / 4.68 | 9.87 / 16.31 | — |
| 1 | 1,714 | 0.555 / 0.827 / 1.258 / 3.69 | 9.89 / 16.70 | 0.17 / 1.12 |
| 2 | 1,657 | 0.578 / 0.867 / 1.234 / 3.53 | 10.14 / 16.97 | 0.18 / 1.12 |
| 3 | 1,737 | 0.552 / 0.831 / 1.193 / 3.55 | 9.75 / 15.99 | 0.15 / 1.11 |

No effect quad, shadow decal or animated model mesh is rewritten in the crowd (on 2026-11-22: 22 eye meshes, 20 shadow decals, 11 animated models per frame); `render_assets` `4.13 ms` after the 2026-11-22 particle fix.

## O21 crowd allocations on Bevy 0.20.1 (2026-11-27)

`trace-alloc` package at `0c0f22b9` (`executable_sha256` `fc24509f...`), headless `d1_trainstation_02` running `test-inputs/performance-research/mixed-crowd.json` to its end (`--frames 3000`; the script ends the run at `633-650` frames; a `--frames 400` run now stops with "movement script did not finish"). `state_frame` per frame, three runs:

| Run | Frames | Allocations mean | p50 | p99 | max | Bytes mean | Bytes max |
|---|---|---|---|---|---|---|---|
| 1 | 633 | 355,500 | 296,199 | 1,021,795 | 1,234,806 | 38,079 KB | 123.8 MB |
| 2 | 639 | 360,365 | 289,754 | 1,041,364 | 1,153,499 | 38,410 KB | 121.3 MB |
| 3 | 650 | 357,957 | 298,834 | 1,064,269 | 1,297,284 | 38,087 KB | 123.4 MB |

After the 2026-11-23 fix the crowd ran `412,528` allocations and `46,560 KB` per frame over its first 400 frames; the whole-script window holds more firefight frames, so the `-13%` allocations and `-18%` bytes are a conservative comparison. Traced frames average `29.3-29.8 ms`, about two fixed ticks each; the waste report's repeated `actor_pose` groups are one call per tick (the O6 memo is per tick), not duplicates. The static half (`quiet.json`, `62,911` allocations, `7,039 KB` per frame) is in the backlog row.

## Viewmodel motion at a reversal (2026-11-27)

The Advanced and Ultra weapon filter keeps a quarter-resolution velocity and
depth texture. At 1920×1080, 4× MSAA, the Advanced blur texture inventory rose
from 42,006,720 to 43,561,920 bytes. This includes the extra channels in the
first reduction. Both history textures are single-sampled. The gather keeps
its existing tap limit. Idle regions skip the copy with the reconstruction.
Headless Metal System Trace A-B-B-A (`animated-fire`, maxed Retina, uncapped) against the
previous commit: the weapon blur passes rose from 1.59 and 1.68 to 1.84 and 2.08 ms per frame
(about +0.3 ms), almost all in `viewmodel_animation_blur` (1.36-1.55 to 2.09-2.24 ms per call),
whose trail taps now also read the history texture; GPU busy per frame 7.62 and 7.67 to
8.00 and 8.25 ms. The owner accepts up to 0.4 ms for weapon blur fidelity.

## O45 — Publish runtime collider handles on insertion (2026-11-25)

Runtime model installation queues its new collider handles directly. For NPCs,
the queue includes the class hull and any live studio hitboxes after the
temporary model traces are replaced. Sorting the new suffix preserves the
old arena order, including reused handle slots. Focused tests checked a
multi-piece pickup and an NPC with a reused studio slot before and after
the query refresh.

The two Metal release packages contain identical instrumentation. `install_ms`
times the host create call after asset preparation, including placement,
entity insertion and collider creation. `load_ms` measures the request's wait
for model preparation and polling. Its sum can include overlapping requests.
`sim_query_refresh` covers the first incremental refresh in the fixed tick.
The wake and rest windows also report the physics step and whole-frame CPU time.

The fixture reuses the O44 plaza placement order, asserts each body identity
and wakes up to 100 props over two adjacent physics ticks. `Contacting` counts
spawned bodies with at least one active contact. It measures spawning, resting,
the wake and landing interval, and the final settled interval. The timed
runs were preceded by a discarded 100-prop warm-up for each package.

Apple M1 Pro / Metal at 1920 × 1080, using the pre-change instrumented
`af7e0d18` and direct-registration `a1d4bbb1` release packages. All 42 runs
completed in three alternating pairs per population. The table lists medians
in milliseconds. Total install time sums individual creates across the path.
The two physics columns are CPU time per fixed tick.

| Population | Sum of installs A → B | Typical install A → B | Awake physics A → B | Resettled physics A → B |
| --- | ---: | ---: | ---: | ---: |
| Empty control | — | — | 0.075 → 0.076 | 0.080 → 0.081 |
| 30 mixed | 7.97 → 2.30 | 0.245 → 0.058 | 0.361 → 0.367 | 0.099 → 0.099 |
| 30 batteries | 7.07 → 1.39 | 0.232 → 0.042 | 0.229 → 0.229 | 0.102 → 0.103 |
| 60 mixed | 17.06 → 5.27 | 0.262 → 0.061 | 0.502 → 0.501 | 0.122 → 0.123 |
| 60 batteries | 14.35 → 2.81 | 0.236 → 0.044 | 0.336 → 0.334 | 0.116 → 0.115 |
| 100 mixed | 30.09 → 10.71 | 0.263 → 0.061 | 0.696 → 0.705 | 0.144 → 0.147 |
| 100 batteries | 24.51 → 4.70 | 0.242 → 0.045 | 0.481 → 0.479 | 0.139 → 0.136 |

For 100 mixed props, summed installs were 29.84–32.01 ms before and
10.35–10.77 ms after. For 100 batteries they were 24.25–25.00 ms before
and 4.59–4.74 ms after. The median paired reductions were 64.4% and 81.0%.
The two 100-prop cases' median summed request-wait times were 20.88 → 21.52 ms
for mixed and 5.82 → 5.24 ms for batteries. In the spawning window, the first
query refresh was 0.038 → 0.044 ms/tick for mixed and 0.038 → 0.040 for
batteries. It was 0.030 → 0.030 and 0.031 → 0.032 in the awake window.
The two 100-prop cases' awake CPU frame p95/p99 medians were
6.13/7.22 → 5.57/6.13 ms and 5.61/6.22 → 5.17/6.09 ms.
Pre-launch GPU device use ranged from 77% to 82%. The consistent gain is in
installation. Whole-frame and steady solver results varied by window.

All 21 pairs matched native shape counts and body diagnostics at every
checkpoint. The 100-prop mixes each woke all their bodies. At the landing
sample, 82 mixed props and 97 batteries had an active contact. At the final
sample, 6 mixed props and 7 batteries were still awake. Six packaged
regression checks passed, covering positioned spawns, loose supply carry
and collection, NPC hulls, gravity-gun use and campaign transitions.
Full phase statistics are in `artifacts/o45/paired/summary.json`.
Spawned pickups on both sides of a single map transition, Windows runtime,
and displayed FPS are **not tested**.

## O11 — Full-run CPU stage profiles (2026-11-25)

On M1 Pro / Metal, both release packages rendered 6,200 frames of
`d1_trainstation_02` at 960 × 540 with `--uncapped --profile`. After warm-ups,
three alternating pairs (`A-B-B-A-A-B`) each recorded 6,079 `frame_total`
calls. Baseline `84d93a3d` (package `bd0f165d`) stopped retaining samples at
4,096. Candidate package `c0f81dae` reported all 6,049 after omitting the
30 per-stage warm-up calls. Sample counts, boot conditions and executable
digests are in `artifacts/o11/summary.json` and the stamped capture metadata.

For short captures, percentiles still use the original exact order
statistics. Long reports label p95/p99 as upper bounds. Normal-range buckets
use 32 subdivisions per factor of two, with exact maximum and the slowest
samples (three, eight since 2026-12-27) retained for the full run. The analyzer carries the exactness
flag into JSON and rounds displayed bounds upward. Focused tests placed
hitches after sample 4,096 and verified that replay-window resets start a
fresh exact recording. The F1 recorder test verified a growing frame count
past 4,096.

Reproduce with `capture.py headless --mode stages --map d1_trainstation_02
--frames 6200 --item O11 --out artifacts/o11/run --analyze -- --uncapped
--width 960 --height 540`. The timing summaries use different sample
windows, so these captures establish coverage. Isolated recorder overhead
and Windows runtime are **not tested**.

## O47 — Separated workloads in Station 02 (2026-11-25)

Measured the packaged release on Apple M1 Pro / Metal at 1920 × 1080, uncapped and
headless with `advanced-options,debug-tools`. The route seeds the backyard, plaza
and playground with `notarget` enabled, then disables it in the room before the
trash-can test. Each stop has 80 settling ticks and a 220-tick (3.3 seconds of
simulation) timing window. The CPU profiler omits its first 30 samples per stage
in each window. The plaza and playground approaches use stepped camera movement.

The authored map is present in all cases. The control adds zero entities. Crowds
add 16 rebels, 32 Combine and 32 zombies in separate sectors. Fights add 10 rebels
and 6 manhacks, 16 Combine and 16 rebels, and 16 zombies and 16 metrocops. Supplies
add 20 medkits, 32 SMGs and 32 batteries. Two passes ran in reverse order. The
initial combat pair is excluded because Station 02's precriminal state left the
plaza citizens and Combine neutral. Two replacement combat runs interleaved the
plaza teams and applied mutual hostility through `SetRelationship` to the named
test NPCs only. All three sectors engaged their own opponents in both runs.

Each cell is the median of the two run means for **CPU frame / AI tick / physics
tick**, in milliseconds. For the room, the two whole-frame means were 4.885 and
4.951 for the control, 5.685 and 5.766 for crowds, 9.214 and 9.487 for fights, and
5.342 and 5.377 for supplies. The corresponding median frame p99s were 6.06, 9.03,
13.96 and 6.96 ms.

| Observation stop | Control | Crowds | Fights | Supplies |
| --- | ---: | ---: | ---: | ---: |
| Room before trash cans | 4.918 / 0.087 / 0.077 | 5.726 / 0.735 / 0.141 | 9.350 / 1.060 / 1.713 | 5.360 / 0.098 / 0.109 |
| Backyard | 3.218 / 0.084 / 0.077 | 4.704 / 0.569 / 0.154 | 5.902 / 0.724 / 1.092 | 3.364 / 0.087 / 0.111 |
| Hall before plaza | 4.752 / 0.084 / 0.081 | 5.900 / 0.602 / 0.219 | 7.268 / 0.587 / 1.227 | 4.893 / 0.085 / 0.114 |
| Plaza | 4.596 / 0.111 / 0.083 | 5.690 / 0.414 / 0.156 | 7.091 / 0.537 / 1.343 | 4.756 / 0.127 / 0.114 |
| Corridor before playground | 3.852 / 0.100 / 0.083 | 4.313 / 0.424 / 0.154 | 5.113 / 0.421 / 0.963 | 3.994 / 0.117 / 0.116 |
| Playground | 3.736 / 0.108 / 0.085 | 4.786 / 0.452 / 0.158 | 5.427 / 0.415 / 0.551 | 3.865 / 0.129 / 0.113 |

All 80 NPCs in each scenario thought while the player was in the room. Crowds
still had 64 distant actors thinking in the backyard and 48 in the remaining
windows. With combat, 37–40 distant actors thought in the backyard, 37–38 in the
plaza hall, 32–33 in the plaza, and 26–28 at and approaching the playground.
The fights recorded 327 and 346 shots during the room windows alone. Fixed
simulation in the room averaged 0.906 ms/tick for control, 2.466 for crowds and
5.436 for fights. In the supply runs, 81/84 bodies slept at every checkpoint.
Three plaza SMGs stayed awake in both runs with small movements at their spawn
sites. The room's physics stage added 0.032 ms/tick with the supply population.

The test attributes activity to the spawn sector and treats the next sector as
near at both approach stops. Body sleep is sampled at the end of each window.
The report preserves per-stage means, frame tails and raw NPC/prop snapshots.
Displayed FPS, GPU-stage attribution, Windows runtime and ordinary play are
**not tested**. Run the route and its optional strict assertion as described in
[validation.md](validation.md#station-02-placed-spawns-and-workload-locality-2026-11-25).

### Source-style NPC decision cadence

The first candidate capture found an invalid BSP leaf at the original room
camera. With no visibility row, every actor correctly ran at normal cadence.
The comparison below uses a valid view over the Station 02 nav node before the
trash-can test at `(-3888, -816, 152)` in both packages. Keep the earlier results
above as a record of that fixture and use the matched route for the new A/B.

The candidate profiles decisions independently of whether an actor thought at
least once. For each spawn sector, the rate divides completed decisions by the
number of tracked actors present at both ends and the elapsed simulation time.
The presence of an occasional distant think is expected. Approaching the next
sector during the route raises decision frequency before the player reaches it.

Apple M1 Pro / Metal, headless at 1920 × 1080, with a control warm-up discarded
per package. The baseline is `f109619c` (`4d71b5ea` executable) and the candidate
has executable digest `bd0f165d`. Three paired runs alternated package order.
In the quiet crowd case all 80 actors continued to think. Room-wide decisions,
including authored map actors, fell from 3,012 to 945 per 3.3-second window.
The table uses medians of run means in milliseconds and candidate decision rates
in decisions per NPC per second.

| Stop | CPU frame A → B | AI tick A → B | Backyard rate | Plaza rate | Playground rate |
| --- | ---: | ---: | ---: | ---: | ---: |
| Room before trash cans | 5.077 → 4.967 | 0.690 → 0.330 | 1.70 | 1.64 | 1.72 |
| Backyard | 4.582 → 4.522 | 0.386 → 0.243 | 9.55 | 1.60 | 1.61 |
| Hall before plaza | 5.606 → 5.542 | 0.397 → 0.239 | 1.82 | 4.85 | 1.52 |
| Plaza | 5.534 → 5.543 | 0.417 → 0.295 | 1.82 | 9.55 | 1.54 |
| Corridor before playground | 4.423 → 4.378 | 0.407 → 0.323 | 1.52 | 1.69 | 4.85 |
| Playground | 4.801 → 4.828 | 0.432 → 0.348 | 1.74 | 1.52 | 7.47 |

The quiet room AI stage fell 52.1% by median paired ratio. Fixed simulation fell
from 2.559 to 2.196 ms/tick and the CPU frame p99 fell from 9.15 to 8.63 ms.
The three CPU frame means in the room ranged from 5.046 to 5.082 ms before,
and from 4.926 to 4.972 ms after.

The other cases preserve authored map activity and active combat. These cells
list median CPU frame means in milliseconds. For supplies, 81 of 84 bodies
slept in every candidate window. The same three plaza SMGs remained awake.

| Stop | Control A → B | Fights A → B | Supplies A → B |
| --- | ---: | ---: | ---: |
| Room before trash cans | 4.013 → 4.027 | 9.331 → 9.758 | 4.055 → 4.038 |
| Backyard | 3.161 → 3.198 | 6.023 → 6.243 | 3.289 → 3.284 |
| Hall before plaza | 4.633 → 4.786 | 7.407 → 7.510 | 4.889 → 4.889 |
| Plaza | 4.593 → 4.522 | 7.034 → 7.292 | 4.621 → 4.638 |
| Corridor before playground | 3.789 → 3.819 | 5.314 → 5.354 | 3.821 → 3.875 |
| Playground | 3.558 → 3.617 | 5.533 → 5.855 | 3.722 → 3.689 |

Combat engaged in all three sectors. In the room window, the fights fired
338–356 shots before and 366–374 after. AI tick time in that window went from
0.966 to 1.031 ms, and frame p99 from 15.20 to 17.32 ms. The opening fight
CPU frame means were 9.155, 9.331 and 9.333 ms before, and 10.701, 9.758
and 9.656 ms after. These are outcomes from evolving NPC fights. Shot count,
ragdolls and physics varied, so the timing delta cannot isolate scheduler cost.
A replicated timing comparison with equivalent combat activity is still open.
The supplies' room physics tick was 0.126 → 0.124 ms. The unchanged room
authored AI count of 499 in the control and supplies matches across all six
build and repetition combinations for each case.

All 24 timed routes verified the requested spawn counts and completed the six
stops. All three candidate crowd runs passed the strict decision-rate check.
Stage timings, p95/p99, activity counts and control deltas are saved in
`artifacts/o47-cadence/paired/summary.json`. The 15 targeted packaged
replays include the Breen monitor and playground constraints. An early,
rejected policy slowed story civilians and changed both replays' I/O results.
Both pass with civilian and active-goal decisions on normal cadence.
Live retail cadence and Windows runtime are **not tested**.

## `O42` — `LightingIndex`, `32 x 32 x 128` light-cache cell sharing, and `MeshTag` lighting deduplication (2026-11-24)

Measured on Apple M1 Pro / Metal (`advanced-options,debug-tools`, everyday release baseline `sha256 fa4db9f9` vs `O42` `sha256 f8f85a8d`):

- **Changes:**
  - `crates/modkit-core/src/lighting/{accel.rs,brushes.rs}`, `crates/modkit-core/src/lighting.rs`, `crates/source-assets/src/model_lighting.rs`: added `LightingIndex` preserving exact `state_at` output (`active_lights` pre-filters baked `DWL_FLAGS_INAMBIENTCUBE` and `SkyAmbient` lights and tightens conservative `max_dist_sq`, keeping `51` of `1,941` lights on `d1_trainstation_02`), replaced per-call `kept: Vec` heap allocations with fixed stack storage, moved `brushes::entry` to a single pass, added conservative brush AABBs + exact axial `entry_aabb`, and built the index inside `model_lighting::read_with`.
  - `crates/hl2-bevy/src/rendering/lighting.rs`: added `StaticLightCache` caching map-scoped `32 x 32 x 128` `cache_cell` centers (`4,096`-entry cap with retail center-trace occlusion fallback), preserving static post-boost `LightState` across transient dynamic `elights`, caching `ModelIllumination` on `ModelLit`, skipping non-reflective `envmap` clones/lookups, and deduplicating shared `MeshTag` draws across both updated and skipped paths.
- **Owned-map bit-exact parity & microbenchmark (`cargo test --release -p source-assets --locked owned_station02_indexed_lighting_matches_unindexed_and_benchmarks -- --ignored --nocapture`):**
  - `d1_trainstation_02` (`1,941` world lights: `1,907` surface, `10` point, `22` spot, `1` sky, `1` sky-ambient, `51` active; `1,903` brushes): `200/200` sample points matched `unindexed.state_at(p) == indexed.state_at(p)` bit-for-bit; `500` calls `20.90 -> 15.13 us/call` (`1.38x`).
- **Headless `--uncapped --profile` A/B (1 discarded warm-up + 3 alternating `A-B-B-A-A-B` pairs per scene, `fa4db9f9` vs `f8f85a8d`, medians & spreads in ms):**
  - **`d1_trainstation_02` `test-inputs/performance-research/mixed-crowd.json` (maxed Retina `3456x2168`):**
    - `model lighting` mean (median): **`0.419 -> 0.082 ms` (`-80.49%`, `-0.337 ms`)** (`spread 0.022` / `0.005`), `p95` **`0.851 -> 0.163 ms` (`-80.84%`)**.
    - `main_schedule.PostUpdate` mean: `6.236 -> 6.202 ms` (`-0.54%`, `p95 7.793 -> 7.733 ms`); `frame_total` mean (GPU-bound): `12.772 -> 12.942 ms` (`+1.33%`, `p95 15.122 -> 15.260 ms`, `p99 18.0 -> 21.0 ms`).
    - Stamped `--item O42` `capture.py` run (`1,388` frames): `frame_total 13.528 ms`, `PostUpdate 6.347 ms`.
  - **`d1_trainstation_02` `test-inputs/performance-research/mixed-crowd.json` (`320x240` Potato CPU-isolated):**
    - `model lighting` mean (median): **`1.000 -> 0.086 ms` (`-91.38%`, `-0.914 ms`)** (`spread 0.044` / `0.005`), `p95` **`2.526 -> 0.327 ms` (`-87.06%`)**.
    - `main_schedule.PostUpdate` mean: **`3.937 -> 3.175 ms` (`-19.35%`)**, `p95` **`6.462 -> 4.636 ms` (`-28.26%`)**.
    - `frame_total` mean (median): **`7.668 -> 6.757 ms` (`-11.88%`, `-0.911 ms`)**, `p95` **`11.966 -> 10.367 ms` (`-13.36%`)**, `p99` **`16.0 -> 14.0 ms` (`-12.50%`)**.
  - **`d1_trainstation_02` `test-inputs/performance-research/animated-fire.json` (maxed Retina):**
    - `model lighting` mean (median): **`0.054 -> 0.018 ms` (`-66.45%`)** (`spread 0.003` / `0.001`), `p95` **`0.128 -> 0.064 ms` (`-50.20%`)**; `frame_total`: `12.491 -> 12.366 ms` (`-1.00%`, `p95 16.949 -> 16.783 ms`).
  - **`d1_trainstation_02` `test-inputs/performance-research/quiet.json` (maxed Retina):**
    - `model lighting`: `0.007 -> 0.007 ms` (`-3.00%`, `p95 0.010 -> 0.009 ms`); `frame_total`: `6.435 -> 6.438 ms` (`+0.05%`, `p95 7.633 -> 7.610 ms`).
- **Verification & replays:** `hl2-bevy` (`10` lighting tests), `modkit-core` (`15` lighting tests), `source-assets` (`5` + `2` owned `#[ignore]` tests), `scripts/checks/validate.sh`, `scripts/checks/check_windows.sh`, and **`7/7`** targeted lighting/effect packaged replays (`lamp_emission`, `flashlight_shadows`, `flashlight_viewmodel`, `pallet-gibs-fade`, `entities-weapons`, `face-security-1805`, `particles-smoke`, `33 s`) passed; Windows runtime/linking **not tested**.

## `O39` — GPU storage-buffer quads (`QUAD_ROWS`) and pooled shadow vertex batches (`SHADOW_VERTS`) (2026-11-24)

Measured on Apple M1 Pro / Metal (`advanced-options,debug-tools`, everyday release `O16` `sha256 20136538` vs `O39` `sha256 0560458f`; `--mode trace` `sha256 e3032d13` vs `79573cd7`):

- **Changes:**
  - `crates/hl2-bevy/src/effects/quads/gpu.rs`, `effects/quads{.rs,/batch.rs}`, `effects/material.rs`, `effects{.rs,/initial.rs}`, `lib.rs`, `assets/shaders/{effects,effects_depth}.wgsl`: allocate `QUAD_ROWS` (`4,096 x 6` `Vec4` rows) once at `Startup` (`install_quad_buffer`), cache immutable `RENDER_WORLD` bucket template meshes (`[1, 2, 4, 8, 16, 32, 64, 128, 256, 512]` quads with `[quad, corner, 0.0]` in `ATTRIBUTE_POSITION` and `NoAutoAabb` on `QuadDraw`), pack quad geometry/UVs/color once per frame into `QUAD_ROWS` via `write_rows_range` on dirty ranges, split runs at `512` quads, index slices in `@vertex` via `MeshTag` (`(start << 16) | count`, preserving depth/motion prepass in `effects_depth.wgsl`), keep `QuadDraws` disjoint from `GrenadeDraw` (`Without<quads::QuadDraw>`), and fall back to `MeshTag(0)` CPU meshes on overflow (releasing `cpu_mesh` on GPU recovery or empty batch).
  - `crates/hl2-bevy/src/shadows/draw.rs`, `shadows{.rs,/caster.rs,/material.rs,/texture.rs}`, `assets/shaders/shadow.wgsl`: allocate `SHADOW_VERTS` (`8,192` triangles x `3` verts x `2` `Vec4` rows) once at `Startup` (`install_shadow_buffer`), consolidate visible shadow decals onto two pooled `ShadowDraw` entities (`atlas` and `blob`) with immutable `[64..=8192]` bucket templates and `NoAutoAabb`, re-sync only when `shown`/`rebuilt`/`use_atlas`/`rect` changes, and fall back to `MeshTag(0)` CPU meshes above `8,192` triangles or if `SHADOW_VERTS` is absent.
- **Headless `--uncapped --profile` A/B (1 discarded warm-up + 3 alternating `A-B-B-A-A-B` pairs per scene, `20136538` vs `0560458f`, medians & spreads in ms):**
  - **`d1_trainstation_02` `test-inputs/performance-research/mixed-crowd.json`:**
    - `render_assets` mean (median): **`1.466 -> 0.539 ms` (`-63.25%`, `-0.927 ms`)** (`A: 1.466 / 1.472 / 1.459`, `B: 0.541 / 0.535 / 0.539`; spread `0.013` / `0.005`), `p95` **`2.583 -> 0.849 ms` (`-67.14%`)**.
    - `frame_total` mean (median): **`13.906 -> 13.706 ms` (`-1.44%`)** (`A: 13.906 / 13.909 / 13.829`, `B: 13.686 / 13.766 / 13.706`), `p95` `16.855 -> 16.744 ms` (`-0.66%`), `p99` `18.0 -> 18.0 ms`.
    - `main_schedule.PostUpdate` mean: **`6.396 -> 6.242 ms` (`-2.41%`)**, `p95` **`8.028 -> 7.641 ms` (`-4.82%`)**; `render_prepare`: **`1.062 -> 1.001 ms` (`-5.79%`)**; `shadows`: `0.832 -> 0.845 ms` (`+1.50%`); `render_graph`: `9.344 -> 10.370 ms` (`+10.98%`, pipelined wait shift while `frame_total` improved).
    - Official stamped `--item O39` `capture.py` run (`1,237` frames): `render_assets` `0.567 ms` mean (`p95 0.876 ms`), `frame_total` `15.128 ms` mean (`p95 18.173 ms`).
  - **`d1_trainstation_02` `test-inputs/performance-research/animated-fire.json`:**
    - `frame_total` mean (median): **`14.144 -> 13.487 ms` (`-4.64%`, `-0.657 ms`)** (`A: 14.144 / 14.386 / 14.081`, `B: 13.421 / 13.487 / 13.488`), `p95` **`19.254 -> 18.625 ms` (`-3.27%`)**, `render_graph` **`11.996 -> 11.191 ms` (`-6.71%`)**.
    - `render_assets` mean (median): `0.314 -> 0.385 ms` (`+0.071 ms`, `+22.56%`; `p95 0.423 -> 0.518 ms`) due to whole-buffer `ShaderBuffer` updates (`QUAD_ROWS` `384 KiB` / `SHADOW_VERTS` `768 KiB`) when active emitters/casters tick; `shadows` `0.183 -> 0.206 ms`.
  - **`d1_trainstation_02` `test-inputs/performance-research/shadow-plaza.json`:**
    - `frame_total` mean (median): `7.238 -> 7.206 ms` (`-0.44%`), `p95` `9.031 -> 8.922 ms` (`-1.21%`); `render_assets` `0.341 -> 0.347 ms` (`+1.83%`, `p95 0.232 -> 0.228`); `shadows` `0.044 -> 0.043 ms` (`-2.62%`).
  - **`d1_trainstation_02` `test-inputs/performance-research/quiet.json`:**
    - `frame_total` mean (median): **`7.161 -> 6.957 ms` (`-2.86%`)**, `p95` **`8.954 -> 8.658 ms` (`-3.31%`)**, `render_graph` `5.153 -> 5.044 ms` (`-2.11%`), `PostUpdate` `1.919 -> 1.863 ms` (`-2.91%`); `render_assets` `0.191 -> 0.232 ms` (`+0.041 ms` from `ShaderBuffer` updates).
- **Headless `--mode trace` A/B (`allocate_and_free_meshes` + `render_assets`, full script, `e3032d13` vs `79573cd7`):**
  - **`mixed-crowd.json` (`867` vs `921` observed trace frames):** `allocate_and_free_meshes` mean **`1.454 -> 0.310 ms` (`-78.71%`)**, `p99` **`3.365 -> 2.332 ms` (`-30.70%`)**, total **`1261.72 -> 285.39 ms` (`-77.38%`)** (`max 4.670 -> 13.899 ms` from initial bucket-template allocation at spawn); `render_assets` mean **`1.658 -> 0.633 ms` (`-61.81%`, `p95 2.678 -> 0.945 ms`)**; `frame_total` mean **`22.157 -> 21.309 ms` (`-3.83%`)**.
  - **`animated-fire.json`:** `allocate_and_free_meshes` mean **`0.282 -> 0.239 ms` (`-15.07%`)**, `p99` **`0.740 -> 0.639 ms` (`-13.64%`)**, total **`177.01 -> 158.95 ms` (`-10.21%`)** (`max 1.276 -> 4.447 ms`); `render_assets` `0.333 -> 0.454 ms`; `frame_total` mean **`14.463 -> 13.720 ms` (`-5.14%`, `p95 20.448 -> 19.017 ms`)**.
- **Visual parity & replays:**
  - Frame-matched `--tonemap-scale 1.0` `1280x720` captures (`20136538` vs `0560458f`): `particles-smoke` `mean_abs_rgb=0.1951 (0.0765%)`, `shadow-plaza` `mean_abs_rgb=0.0173 (0.0068%)` (`67` changed pixels >2 from the F1 overlay frame timing text; visual inspection confirmed identical smoke/embers and Metrocops sidewalk shadow decal).
  - Restored everyday release build (`0560458f`) passed `hl2-bevy` unit tests (`265 passed; 0 failed`), `validate.sh`, Windows-target Clippy, `10/10` targeted effect/shadow replays (`22 s`), and **`109/109`** shared packaged replays (`211 s`, `0` failed). Windows runtime **not tested**.

## `O16` — Split static/dynamic `SplitBroadPhase`, player-shadow rest guard, and zero-alloc hitbox posing (2026-11-24)

Measured on Apple M1 Pro / Metal (`advanced-options,debug-tools` release build, `7a3a53e4` `sha256 ad387905` vs `O16` `sha256 20136538`):

- **Changes:**
  - `crates/hl2-simulation/src/physics/broad_phase.rs`, `crates/hl2-simulation/src/physics/queries.rs`, `crates/hl2-simulation/src/physics.rs`: implemented `SplitBroadPhase` (`impl BroadPhase`) wired into `RecordingBroadPhase`, partitioning fixed colliders without `FIXED_FIXED` into a lazy `static_tree: Qbvh<ColliderHandle>` and keeping only dynamic/kinematic/promoting colliders in `moving_tree: Qbvh<ColliderHandle>`. Active pairs are maintained in sorted per-collider lists for exact two-pointer `AddPair`/`DeletePair` parity (including seamless `Static -> Moving` promotion when a door/brush moves), prediction-distance growth rebuilds, non-finite AABB guards, and zero steady-state per-tick allocations; covered by 7 randomized parity and `PhysicsPipeline::step` tests (`broad_phase/tests.rs`).
  - `crates/hl2-simulation/src/physics/shadow_push.rs`, `crates/hl2-simulation/src/physics.rs`, `crates/hl2-simulation/src/physics/tests/shadow.rs`: extracted `clip_shadow_sweep_velocity` (early-returning without cloning `world_sides.shadow` or running `cast_shape` when `velocity` is zero) and `sync_player_shadow_body` (skipping mutable body borrows and `wake_up = true` calls when translation and zero velocity are unchanged), shrinking `physics.rs` (`3148 -> 3106` lines) and `update_player_shadow` (`238 -> 195` lines) and covered by 2 shadow sleep/wake tests.
  - `crates/hl2-simulation/src/physics/hitboxes.rs`, `crates/hl2-simulation/src/gameplay.rs`: replaced per-tick `studio_hitbox_entities()` `Vec<(usize, String)>` + `String` clones in `pose_npc_hitboxes` with `Physics::pose_studio_hitboxes` sharing `apply_npc_hitboxes`.
- **macOS `sample` (`test-inputs/performance-research/mixed-crowd.json`, 12s @ 1ms, call-graph counts under `simulation::fixed_step`):**
  - `simulation::fixed_step` denominator: `2,219` (A) vs `2,221` (B).
  - `PhysicsPipeline::step`: **`568` (`25.60%`) -> `196` (`8.82%`, `-16.78 pp`)**.
  - `broad_phase` (`BroadPhaseMultiSap` -> `SplitBroadPhase`): **`304` (`13.70%`) -> `24` (`1.08%`, `-12.62 pp`, 12.7x lower)**.
  - `narrow_phase`: **`133` (`5.99%`) -> `43` (`1.94%`, `-4.05 pp`)**.
  - `island_solver`: `99` (`4.46%`) -> `100` (`4.50%`, `+0.04 pp`).
  - `pose_npc_hitboxes`: **`223` (`10.05%`) -> `176` (`7.92%`, `-2.13 pp`)**.
- **Headless `--uncapped --profile` A/B (1 discarded warm-up + 3 alternating `AB/BA/AB` pairs per scene, `ad387905` vs `20136538`):**
  - **`d1_trainstation_02` `test-inputs/performance-research/mixed-crowd.json`:**
    - `fixed_simulation` mean (median): **`5.199 -> 4.347 ms` (`-16.39%`, `-0.852 ms`)** (`A: 5.151 / 5.220 / 5.199`, `B: 4.469 / 4.347 / 4.318`), `p95` **`7.113 -> 6.175 ms` (`-13.19%`)**.
    - `main_schedule.RunFixedMainLoop` mean (median): **`4.875 -> 4.048 ms` (`-16.96%`)**, `p95` **`7.434 -> 6.382 ms` (`-14.15%`)**.
    - `frame_total` mean (median): `13.792 -> 13.729 ms` (`-0.46%`, `A: 12.962 / 13.945 / 13.792`, `B: 12.873 / 13.767 / 13.729`), `p95` **`16.813 -> 16.278 ms` (`-3.18%`)**, `p99` **`19.0 -> 18.0 ms` (`-5.26%`)**; official `--item O16` `capture.py` run: `fixed_simulation` `4.257 ms` (`p95 5.973 ms`).
  - **`d1_trainstation_02` `test-inputs/performance-research/quiet.json` (idle static spawn):**
    - `fixed_simulation` mean (median): **`1.927 -> 1.088 ms` (`-43.55%`, `-0.839 ms`)** (`A: 1.931 / 1.927 / 1.924`, `B: 1.088 / 1.082 / 1.092`), `p95` **`2.291 -> 1.423 ms` (`-37.88%`)**.
    - `main_schedule.RunFixedMainLoop` mean (median): **`0.965 -> 0.567 ms` (`-41.26%`)**; headless GPU-bound `frame_total` remained flat (`7.069 -> 7.085 ms`), shifting freed main-thread time into `main_schedule.outside` (`3.802 -> 4.259 ms`).
- **Correctness & replays:** `hl2-simulation` unit suite (`899 passed; 0 failed; 40 ignored`), `scripts/checks/validate.sh`, Windows-target Clippy, `15/15` targeted physics packaged replays, and all **`109/109`** shared packaged replays (`206 s`, `0` failed) passed; Windows runtime **not tested**.

## O30 GPU facial flexes (2026-11-23)

The packaged O41 release (`c8c336b4`, A) and the revised GPU morph release (`db6ecd38`, B) ran on the Apple M1 Pro with the Metal backend. Both used the advanced-options and debug-tools plugins. The 1280×720 uncapped stage runs used the same default settings and tick scripts. Each scene had one discarded A warm-up followed by three pairs in AB, BA, AB order. Frame and stage times are median run means in milliseconds.

| Scene | Frame total | Animation | Render assets | Flex mesh rewrites/frame | Mesh allocator ms/frame |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mixed crowd, station 02 | 11.203 → 10.037 | 1.409 → 1.177 | 2.540 → 1.004 | 51.015 → 0.000 | 4.565 → 2.096 |
| Security face, station 01 | 3.733 → 3.582 | 0.563 → 0.529 | 0.296 → 0.159 | 13.385 → 0.000 | 0.613 → 0.181 |

Release frame means per pair (A/B, ms) were crowd 10.990/10.043, 11.866/10.037, 11.203/9.986, face 3.733/3.582, 3.716/3.587, 3.734/3.564.

The last two columns use separate trace builds of the same sources (`c181954b` / `97c8e5fa`). Each ran the full script at 2×. The middle half of complete gameplay frames excludes startup and exit. Crowd contributed 65/72 frames and face 756/761. A temporary span counted each flex-driven position-buffer rewrite, with separate spans for CPU reskinning and GPU weight updates. Neither revised scene took the CPU fallback. B updated weights 76.35 times/frame in the crowd and 12.75 in the face replay. The allocator column sums Bevy’s `allocate_and_free_meshes` duration per frame across all meshes.

All four security-face, three gesture and two Breen monitor replay checks passed on B. At normal speed, two captures per build used camera `camera_tv_breen`, froze at tick 1674 and ended at tick 1704. Mean absolute RGB differences (0–255) for the matched AB and BA pairs were 0.048 / 0.232 in the player view and 0.000 / 0.083 in the monitor texture. The first pair also matched render frame 1339 and differed by 0.00005 per monitor RGB channel. The within-build A/A and B/B controls measured 0.004 / 0.180 and 0.000 / 0.083, respectively. Accelerated player-view captures had greater exposure variation (A/A 14.970).

The initial GPU release (`8cad383f`) measured 11.94 → 11.05 ms in the crowd and 4.25 → 4.17 ms on the face replay before the CPU fallback, runtime-template and bodygroup fixes. An initial sandboxed O41 visual capture failed before gameplay because it had no GPU. Windows runtime and ordinary campaign play are **not tested**.

## `O41` — Share non-reflective lit `SourceMaterial`s via `MeshTag` and split `LIGHT_ROWS` storage buffer (2026-11-23)

Measured on Apple M1 Pro across 3 alternating `--profile` release pairs per scene (`28078e30` `sha256 5a7f0038` vs `O41` `sha256 c8c336b4`):

- **Changes:**
  - `crates/hl2-bevy/assets/shaders/source.wgsl`, `crates/hl2-bevy/src/material_slots/lighting.rs`, `crates/hl2-bevy/src/rendering/lighting.rs`, `crates/hl2-bevy/src/rendering.rs`, `crates/hl2-bevy/src/rendering/runtime.rs`, `crates/hl2-bevy/src/map_install.rs`: read per-draw `MeshTag` via `mesh_functions::get_tag(instance_index)` in `@fragment` (`tag > 0` -> `slot = tag - 1`), assign `MeshTag` at spawn time (`1024` slots, initialized with `ModelLighting::fallback`, cleared on map install via `slots.clear_lights()`, released on `RemovedComponents<ModelLit>`) so non-reflective, non-two-texture, non-commentary lit models share `SourceMaterial` handles across entities at both map load and runtime spawns while keeping `present_lighting`, `present_ragdoll_fades`, and `present_render_colors` read-only on `MeshMaterial3d` and `MeshTag` (with `detach_tagged_material` copy-on-write `dynamic.w = 1` on fade/rendercolor, and `copy_asset` fallback for reflective models or slot overflow).
  - `crates/hl2-bevy/src/material_slots.rs`, `crates/hl2-bevy/src/rendering/material.rs`, `crates/hl2-bevy/src/sky.rs`: move lighting slots into a dedicated `@binding(22)` `LIGHT_ROWS` buffer (`1024 x 31` rows = `496 KiB`) separate from animated `MATERIAL_ROWS` (`@binding(21)`, `256 x 4` rows = `16 KiB`), upload `material_slots::upload` `.after(rendering::present_lighting)`, and replace full-buffer `encase` serialization with in-place dirty-range `write_rows_range`.
  - Earlier iterations measured on the way here: an initial prototype using `&mut MeshMaterial3d` / `&mut MeshTag` in `present_lighting` with `2048` slots in the combined buffer regressed `PostUpdate` parallel scheduling (`5.44 -> 6.31 ms` crowd), and putting `1024` lighting slots in the combined buffer (`560 KiB`) regressed `quiet.json` `render_assets` (`0.125 -> 0.136 ms`, `+8.3%`) because animated monitors triggered a `560 KiB` buffer copy every frame; splitting `LIGHT_ROWS` and writing dirty slices eliminated that overhead.
- **`d1_trainstation_02` `test-inputs/performance-research/mixed-crowd.json` (`O25` `5a7f0038` vs `O41` `c8c336b4`, 3 pairs):**
  - Map-load `render.materials`: **`1,886 -> 1,267` (`-619`, `-32.8%`)**.
  - `render_graph` mean (median): **`4.7654 -> 4.5998 ms` (`-3.5%`, `-0.166 ms`)** (`A: 4.7447 / 4.8287 / 4.7654`, `B: 4.6141 / 4.5884 / 4.5998`; `p95 5.7434 -> 5.5496`).
  - `frame_total` mean (median): **`12.2437 -> 12.1551 ms` (`-0.7%`)** (`A: 12.2437 / 12.2796 / 12.1088`, `B: 12.1809 / 12.0420 / 12.1551`).
  - `fight_ms` median: **`11.77 -> 11.66 ms` (`-0.9%`)**; `run_ms` median: **`12.14 -> 12.08 ms` (`-0.5%`)**.
  - `main_schedule.PostUpdate` mean (median): **`5.4131 -> 5.3878 ms` (`-0.5%`)**; `render_prepare`: `0.9561 -> 0.9571 ms`.
- **`d1_trainstation_02` `test-inputs/performance-research/quiet.json` (static spawn with lit props, 3 pairs, `0.03–0.07 ms` spread):**
  - `frame_total` mean (median): **`4.3820 -> 4.3430 ms` (`-0.9%`)** (`A: 4.3835 / 4.3820 / 4.3579`, `B: 4.3911 / 4.3195 / 4.3430`).
  - `fight_ms` median: **`4.37 -> 4.33 ms` (`-0.9%`)**; `run_ms` median: **`4.38 -> 4.35 ms` (`-0.7%`)**.
  - `render_graph` mean (median): **`1.9639 -> 1.9358 ms` (`-1.4%`)**.
  - `render_assets` mean (median): **`0.1239 -> 0.1155 ms` (`-6.8%`**, `p95 0.2368 -> 0.2057 ms` [`-13.1%`]).
  - `render_prepare` mean (median): **`0.6985 -> 0.6944 ms` (`-0.6%`)**.
  - `main_schedule.PostUpdate` mean (median): `1.9824 -> 1.9994 ms` (`+0.017 ms`, offset by `-28 us` `render_graph` + `-8 us` `render_assets`).
- **Fidelity:** `flashlight_shadows`, `flashlight_viewmodel`, `lamp_emission`, `campaign`, `commentary`, `pallet-gibs-fade`, and `entities-weapons` packaged replay checks all pass (`7/7`, 0 failed); `lighting` (`7/7`) and `material_slots` (`8/8`) unit tests pass.

## `O25` — Replace `update_mesh_previous_global_transforms` in `PreUpdate` to skip inactive motion views and static world meshes (2026-11-23)

Measured on Apple M1 Pro (400-frame headless `--mode trace` A/B capture on `d1_trainstation_02` with `test-inputs/performance-research/quiet.json` and Ultra motion vectors active, baseline `1177db81` vs `O25`):

- **Root cause fixed:** Bevy's default `bevy_pbr::prepass::update_mesh_previous_global_transforms` ran whenever any `Camera3d` was active (even when `MotionVectorPrepass` was disabled), inserted `PreviousGlobalTransform` via `Commands` onto every `With<Mesh3d>` entity (including ~1,000–2,000 static world geometry batches, sky faces, effect quads, and shadow decals), and ran `meshes.par_iter_mut()` across the full `Mesh3d` table every frame.
- **Change:** `rendering::drawing::install_previous_transforms` (`crates/hl2-bevy/src/rendering/drawing.rs`, wired in `launch::add_presentation_systems`) removes Bevy's system from `PreUpdate` via `Schedules::remove_systems_in_set` (`ScheduleCleanupPolicy::RemoveSystemsOnly`) and registers `hl2_bevy::rendering::drawing::update_mesh_previous_global_transforms`, which returns immediately unless an active `Camera3d` carries `MotionVectorPrepass`, filters to movable entity and weapon meshes (`With<Mesh3d>, Or<(With<SourceEntity>, With<WeaponMesh>)>`) so static world meshes keep `HAS_PREVIOUS_TRANSFORM = false` in `mesh_preprocess.wgsl`, and writes `PreviousGlobalTransform` only when `previous.0 != transform.affine()` (`previous_transforms_track_only_movable_meshes_when_motion_vectors_are_active`).
- **400-frame `--mode trace` A/B capture (`quiet.json`, walking the static spawn with motion vectors on, `o25-trace-a` vs `o25-trace-b`):**
  - `update_mesh_previous_global_transforms` (`398` calls):
    - `mean`: **`0.0796 -> 0.0079 ms` (`-90.0%`, 10.0x faster)**.
    - `p99`: **`0.4770 -> 0.0210 ms` (`-95.6%`, 22.8x lower p99)**.
    - `max`: **`0.5453 -> 0.0425 ms` (`-92.2%`, 12.8x lower max)**.
    - `total`: **`31.67 -> 3.16 ms` (`-90.0%`)**.
  - `main_schedule.PreUpdate` (`--profile` stage, `249` post-warmup samples):
    - `mean`: **`0.452 -> 0.412 ms` (`-8.8%`)**.
    - `p95`: **`0.632 -> 0.537 ms` (`-15.0%`)**.
    - `max`: **`0.89 -> 0.70 ms` (`-21.3%`)**.
  - `schedule: name=PreUpdate` (trace): `mean` `0.4419 -> 0.4080 ms` (`-7.7%`), `p99` **`0.8010 -> 0.6505 ms` (`-18.8%`)**.
- **Fidelity:** `motion_blur_options` and `viewmodel_motion_blur` replay checks pass with 0 failures.

## `O21` — Eliminate pure-waste per-frame heap allocations in `eyes`, `material_slots`, `Canvas`, and `Rig` (2026-11-23)

Measured on Apple M1 Pro (`--mode trace-alloc` A/B captures on `d1_trainstation_02`, baseline `e6563cd7` vs `O21`):

- **Root causes fixed:**
  1. `crates/hl2-bevy/src/eyes.rs`: `eyes::present` built `serde_json::json!` maps and formatted target-label `String`s (`"player"`, `"view"`, `format!("#{id}")`) inside per-actor and per-eye-draw loops on every frame even when no report was generated, and cloned `eyes.rows` (`32 KiB`) twice on dirty frames (`buffer.set_data(eyes.rows.clone())` and `eyes.uploaded = eyes.rows.clone()`). Replaced with typed `OriginRecord`, `ProjectionRecord`, and `TargetLabel` structs that reuse `Vec` capacity across frames and serialize only inside `Eyes::report`, plus a `dirty: bool` flag in `Eyes::set_rows`.
  2. `crates/hl2-bevy/src/material_slots.rs`: `material_slots::upload` called `buffer.set_data(slots.rows.clone())`, cloning `19,968 Vec4` (`312 KiB`) and allocating a new `312 KiB` `Vec<u8>` inside `ShaderBuffer::set_data` on every dirty frame. Added `material_slots::write_rows` (reused by `eyes::present`), which writes directly into `buffer.data`'s existing `Vec<u8>` buffer via `encase::StorageBuffer::new(&mut bytes)` (`write_rows_reuses_the_existing_shader_buffer_allocation`).
  3. `crates/source-ui/src/canvas.rs` and `crates/hl2-bevy/src/canvas_renderer.rs`: `Canvas::drain` took `state.commands` with `std::mem::take`, dropping capacity every frame so the next frame's HUD drawing reallocated `0 -> 4 -> ... -> 512` `Quad`s. Added `Canvas::drain_into` and `Hud::scratch_quads` to swap buffers and retain capacity.
  4. `crates/modkit-core/src/animation.rs` and `crates/hl2-simulation/src/physics/hitboxes.rs`: added `Rig::clip` to check already-lowercase clip keys before allocating `to_lowercase()`, and deduplicated changed collider pushes in `Physics::set_npc_hitboxes`.
- **`--mode trace-alloc` (`state_frame`) A/B results (`d1_trainstation_02`):**
  - **Static spawn (`300` frames, `o21-alloc-static-a` vs `o21-alloc-static-b`):**
    - Heap allocations per frame: **`108,983 -> 108,056` mean (`-927/frame`)**, `p99` **`192,301 -> 181,004` (`-11,297/frame`, `-5.9%`)**.
    - Bytes requested per frame: **`11,754 -> 11,160 KB` mean (`-594 KB/frame`, `-5.1%`)**.
    - `RenderExtractApp`: **`4.237 -> 3.884 ms` mean (`-8.3%`**, `p99 5.372 -> 4.828 ms`); `main app` `7.089 -> 6.690 ms` mean (`-5.6%`).
  - **Crowd (`400` frames on `test-inputs/performance-research/mixed-crowd.json`, `o21-alloc-crowd-a` vs `o21-alloc-crowd-b`):**
    - Heap allocations per frame: **`418,338 -> 412,528` mean (`-5,810/frame`)**, `p99` **`1,413,298 -> 1,392,403` (`-20,895/frame`)**.
    - Bytes requested per frame: **`47,965 -> 46,560 KB` mean (`-1,405 KB/frame`, `-2.9%`)**.
    - **`eyes` stage**: **`0.781 -> 0.609 ms` mean (`-22.0%`**, `p95` **`1.104 -> 0.841 ms`, `-23.8%`**, `max 1.25 -> 0.99 ms`).
    - `main_schedule.PostUpdate`: `9.209 -> 9.006 ms` mean (`p95 11.715 -> 11.456 ms`, `max 21.94 -> 18.56 ms`).

## `O29` — Share immutable LOD flex vertex data via `Arc<lod::Vertices>` (2026-11-23)

Measured on Apple M1 Pro (`d1_trainstation_02`, `test-inputs/performance-research/mixed-crowd.json`, baseline `808989b5` from `6fe185eb` vs `1a9830af`):

- **Root cause fixed:** `AnimatedMesh` and `lod::Level` stored separate heap `Vec` copies of immutable per-vertex `bind`, `normals`, `flex`, and `flex_base` tables. Every `AnimatedMesh::copy_for` (runtime NPC spawn from a template) and every facial-flex LOD switch in `hl2_bevy::rendering::lod::switch_levels` cloned all three/four `Vec`s (bursting on spawn frames when distant NPCs step off `LOD0`).
- **Change:** `AnimatedMesh` and `lod::Level` share `Arc<lod::Vertices>` (`bind`, `normals`, `flex`), and `AnimatedMesh` replaces the duplicate `flex_base` table with `deformed: Option<Vec<glam::Vec3>>` populated only for the CPU skinning fallback when facial flexes are active. `switch_levels` and `AnimatedMesh::copy_for` clone the `Arc` pointer in $O(1)$ without heap allocation (`level_switches_and_template_copies_share_immutable_vertex_tables`).
- **400-frame `--mode trace` A/B capture (`mixed-crowd.json`, covering spawn burst and movement across LOD switch distances):**
  - `hl2_bevy::rendering::lod::switch_levels`:
    - `max`: **`0.6614 -> 0.0536 ms` (`-91.9%`, 12.3x lower max spike)**.
    - `mean`: **`0.0219 -> 0.0183 ms` (`-16.5%`)**.
    - `p99`: `0.0431 -> 0.0400 ms` (`total 8.74 -> 7.30 ms` over 399 calls).
- **Three alternating `--profile` stage pairs on `mixed-crowd.json` (`808989b5` vs `1a9830af`):**
  - `animation`: **`1.685 -> 1.637 ms` median (`-2.9%`**, A `1.721 / 1.685 / 1.684`, B `1.665 / 1.637 / 1.626`; `p95` **`2.178 -> 2.096 ms`, `-3.8%`**).
  - `main_schedule.PostUpdate`: **`5.641 -> 5.565 ms` median (`-1.4%`**, A `5.766 / 5.569 / 5.641`, B `5.694 / 5.565 / 5.550`; `p95` `6.998 -> 6.910 ms`).
  - `frame_total`: **`13.02 -> 12.89 ms` median (`-1.0%`**, A `13.27 / 12.95 / 13.02`, B `13.31 / 12.89 / 12.84`).

## `O5` — `ClusterConfig::Single` on non-lit 3D cameras and dynamic `FlyCamera` clustering (2026-11-23)

Measured on Apple M1 Pro (everyday `stages` release build, `--uncapped --profile`, three alternating A/B pairs after one discarded warm-up run, baseline `0e02e9b1` from `5d7950c5` vs `808989b5`):

- **Root cause fixed:** all `Camera3d` entities (`FlyCamera`, `ViewmodelCamera`, `SkyCamera`, `MonitorCamera`, `IntroCamera`) defaulted to `ClusterConfig::FixedZ` (4,096 light clusters per view), running `assign_objects_to_clusters` (`main_schedule.PostUpdate`) and `prepare_clusters_for_cpu_clustering` (`render_prepare`) across thousands of clusters on views that never use clustered dynamic lights, and on `FlyCamera` even while the player's flashlight `SpotLight` is off.
- **Change:** `ViewmodelCamera`, `SkyCamera`, `MonitorCamera`, and `IntroCamera` spawn with `ClusterConfig::Single`; `FlyCamera` spawns with `ClusterConfig::Single` and `flashlight::update` (`sync_camera_clusters`) toggles `FlyCamera` to `ClusterConfig::FixedZ` only while `host.light.is_some()`.
- **Three alternating `--profile` stage pairs (`0e02e9b1` vs `808989b5`):**
  - **`quiet.json` (flashlight off):**
    - `render_prepare`: **`0.908 -> 0.681 ms` median (`-25.0%`**, A `0.903 / 0.908 / 0.908`, B `0.681 / 0.678 / 0.682`; `p95` **`1.141 -> 0.873 ms`, `-23.5%`**).
    - `main_schedule.PostUpdate`: **`2.065 -> 1.958 ms` median (`-5.2%`**, A `2.065 / 2.058 / 2.075`, B `1.953 / 1.958 / 1.961`; `p95` `2.401 -> 2.298 ms`).
    - `frame_total`: **`4.54 -> 4.32 ms` median (`-4.8%`**, A spread `0.04 ms`, B spread `0.03 ms`).
  - **`test-inputs/bevy-flashlight-depth-actor.json` (`--capture-live --frames 450`, flashlight on):**
    - `render_prepare`: **`1.526 -> 1.464 ms` median (`-4.1%`**, A `1.536 / 1.526 / 1.505`, B `1.431 / 1.464 / 1.496`), while `FlyCamera` uses `ClusterConfig::FixedZ` and the non-lit cameras stay on `ClusterConfig::Single`.
    - `frame_total`: `6.01 -> 6.01 ms` median.
- **Fidelity:** `flashlight_shadows` packaged replay check and `fly_camera_uses_single_cluster_only_while_flashlight_is_off` unit test pass with 0 failures.

## `O1` / `O20` — Moving-mesh `MotionRegion` scissoring across world and weapon motion blur and 25-tap jittered viewmodel gather (2026-11-23)

Measured on Apple M1 Pro at maxed Retina (`3456x2168`, 4x MSAA, full HDR, Ultra motion blur, anisotropic 8x; everyday `stages` release build, baseline `c8f8e9ea` from `d8208f77` vs `365827f5` / `a14a1f8a`):

- **Root causes fixed:**
  1. `crates/hl2-bevy/assets/shaders/object_motion.wgsl` (`if all(current == previous) { return vec2(0.0); }`) exports zero object velocity for any mesh whose world vertex positions did not change between frames, even while the camera turns. However, `plugins/hl2-advanced-options/src/bevy/weapon_blur/region.rs` only computed `MotionRegion` for `WeaponCamera` (`!blur.world`) and only scissored `weapon_reduce_4` on `!blur.world`, leaving `FlyCamera` (`blur.world`) to run full-screen `weapon_reduce_4` (`0.700 ms/frame`), `weapon_reduce_32` (`0.116 ms/frame`), `weapon_motion_dilate` (`0.139 ms/frame`), and `world_object_gather` (`0.112 ms/frame`) across `3456x2168` every frame.
  2. Using Bevy's raw `Changed<GlobalTransform>` boolean on `SkinnedMesh` `Joint` entities triggered on every tick of sub-pixel idle breathing animations (`"idle01"` on the crowbar and `"idle_subtle"` on plaza citizens). `region.rs` (`mesh_world_displacement`) now multiplies changed joint `GlobalTransform`s by `SkinnedMeshInverseBindposes` to cancel bone-origin lever arms, bounds the maximum world-space displacement across the mesh's `Aabb`, projects it to physical screen pixels at the mesh's camera distance, and filters at `MIN_PIXEL_MOTION = 0.8` pixels (below the shader's hard `1.0` pixel early-out where `smoothstep(1.0, 3.0, pixel_motion) == 0.0`).
  3. When `MotionRegion` is empty and the camera is stationary, `snapshot` (full-screen `3456x2168` `Rgba16Float` copy on `WeaponCamera`) and `reconstruct` skip all passes. Otherwise, `weapon_reduce_4`, `weapon_reduce_32`, `weapon_motion_dilate`, and `world_object_gather` (`world.rs`) are all scissored to the moving region (`pass_scissor` / `tile_scissor` / `gather_scissor`) while `LoadOp::Clear` clears the full intermediate targets.
  4. `plugins/hl2-advanced-options/assets/shaders/weapon_blur.wgsl` (`viewmodel_animation_blur`) caps viewmodel trail taps at `15..25` odd taps (`i32(clamp(ceil(length(vector * data.params.zw) * 0.5), 15.0, 25.0)) | 1`), keeping `phase = 0.5` on `center_tap = count / 2` so thin surfaces never lose coverage while jittering non-center taps with interleaved gradient noise.
- **Headless Metal System Trace (`d1_trainstation_02`, maxed Retina `3456x2168`, `c8f8e9ea` vs `365827f5` / `a14a1f8a`):**
  - **Static spawn (no script, `20261123-o2-after-static-1` vs `20261123-o20-after-static-1`):**
    - GPU busy per frame: **`8.07 -> 6.97 ms` mean** (`p50 8.47 -> 6.50`, `p95 9.01 -> 7.99`, `p99 10.08 -> 9.16`, `max 10.42 -> 9.58`; frames > 8.33 ms: `410/763` [`53.7%`] -> `11/874` [`1.3%`]).
    - `weapon_reduce_4` Fragment: **`0.707 -> 0.015 ms/frame`** (`-97.9%`).
    - `weapon_reduce_32` Fragment: **`0.117 -> 0.017 ms/frame`** (`-85.5%`).
    - `weapon_motion_dilate` Fragment: **`0.142 -> 0.041 ms/frame`** (`-71.1%`).
    - `world_object_gather` Fragment: **`0.116 -> 0.018 ms/frame`** (`-84.5%`).
    - `--profile` stages (`2,849` post-warmup samples): `frame_total` **`8.693 -> 7.111 ms` mean** (`p95 10.336 -> 8.936 ms`), `render_graph` **`5.874 -> 4.310 ms` mean** (`p95 7.752 -> 6.246 ms`).
  - **`quiet.json` (`20261123-o2-after-quiet-1` vs `20261123-o20-after-quiet-1` and `20261123-o20-after-quiet-2`):**
    - GPU busy per frame: **`7.88 -> 6.73 / 7.31 ms` mean** (`p50 7.40 -> 6.27 / 7.74`, `p95 8.91 -> 8.01 / 8.20`, `p99 10.11 -> 8.15 / 9.34`; frames > 8.33 ms: `176/435` [`40.5%`] -> `2/509` [`0.4%`] / `11/378` [`2.9%`]).
    - `weapon_reduce_4` Fragment: **`0.700 -> 0.014 / 0.013 ms/frame`** (`-98.1%`).
    - `weapon_reduce_32` Fragment: **`0.116 -> 0.015 / 0.017 ms/frame`** (`-86.2%`).
    - `weapon_motion_dilate` Fragment: **`0.139 -> 0.034 / 0.045 ms/frame`** (`-71.6%`).
    - `world_object_gather` Fragment: **`0.112 -> 0.017 / 0.015 ms/frame`** (`-85.7%`).
    - `--profile` stages: `frame_total` **`8.419 -> 7.001 / 7.822 ms` mean** (`p95 10.498 -> 9.002 / 9.712 ms`), `render_graph` **`5.879 -> 4.448 / 5.137 ms` mean** (`p95 7.866 -> 6.425 / 7.154 ms`).
- **`check_blur_performance.py` (`3456x2168`, 4x MSAA, 3 alternating pairs per scene):**
  - `still`: `raw_weapon` processed texels `37.2M -> 18.2M` (`24.6% -> 11.8%`), `raw_world` processed texels `150.8M -> 78.2M` (`100% -> 51.4%`, bounding the walking citizens and flying scanners across the plaza), `still` Advanced/Ultra mean frame time `12.08 -> 11.51 ms`.
  - `swing`: `raw_weapon` processed texels `31.9M -> 20.2–21.2M`, `swing` Advanced/Ultra mean frame time `12.78 -> 12.32 ms`, `p95` upper bound `18.0 -> 16.0 ms` (`p95` performance guard passes), `max` frame time `20.20 -> 16.39–17.20 ms` (retail Enabled `9.18 ms` median, which omits the full-scene 4x MSAA `MotionVectorPrepass` + `DepthPrepass` and post-process composites).
- **Fidelity:** `motion_blur_options` and `viewmodel_motion_blur` replay checks (including `viewmodel_blur_swing`, `viewmodel_blur_sharp`, `viewmodel_vectors_none`, `viewmodel_vectors_x4`, `viewmodel_silhouette_trail`, `still`, `paused`, `switch`, `off`, `retail`) pass with 0 failures.

## `O2` / `O1` — Single sky camera merge, direct 1x `Hud2d` pass (`Msaa::Off`), `OwnTarget` MSAA exclusion, and `metal_gpu.py` `depth == 0` fix (2026-11-23)

Measured on Apple M1 Pro at maxed Retina (`3456x2168`, 4x MSAA, full HDR, Ultra motion blur, anisotropic 8x; everyday `stages` release build, baseline `45fa0eaf` vs `c8f8e9ea`):

- **Root causes fixed:**
  1. `.agents/skills/hl2-performance-trace/scripts/metal_gpu.py` previously filtered `if row["depth"] >= 1:`, dropping non-overlapping `depth == 0` Metal GPU intervals (including `upscaling` frame markers and `early prepass` intervals), which had made the earlier 2026-11-22 single-sky-camera test appear to regress on GPU.
  2. `crates/hl2-bevy/src/sky.rs` spawned two full-Retina 4x MSAA `Camera3d` entities (`order: -2` for six 2D sky quads on layer 3 and `order: -1` for miniature 3D sky on layer 4). A single `SkyCamera` (`order: -1`) now draws both layer 3 and layer 4, keeping the six `SkyFace` quads centred on the active sky camera at `FACE_DISTANCE = 16,000` units (`far: 32,000`, `32,000 * sqrt(3) < 65,504` FP16 limit; verified across all 15 owned HL2 campaign maps by `source_assets::sky::owned_sky_depth`, max miniature sky reach `14,320` units in `d1_canals_05`).
  3. Because Bevy 0.19 keys `MainTargetTextures` on `(target, usage, format, msaa)`, `HudCamera` (`Camera2d`, `order: 2`) previously either had to use `Msaa::Sample4` (paying a full-Retina 4x `msaa_writeback` blit of `~0.50 ms/frame` plus a 4x MSAA `main_transparent_pass_2d` of `~0.60 ms/frame`) or allocate a separate target texture that discarded the 3D scene. `crates/hl2-bevy/src/canvas_renderer/hud_pass.rs` (`Hud2d` schedule) now renders `Transparent2d` directly onto `target.out_texture_color_attachment(clear)` (`GameFrame`) at `Msaa::Off` and `MsaaWriteback::Off` after the last active 3D camera resolves into `GameFrame` (`video/outputs.rs` `skip_covered_outputs`).
  4. `crates/hl2-bevy/src/video/msaa.rs` (`sync_antialiasing`) now excludes `Without<OwnTarget>` alongside `Without<PresentCamera>` and `Without<HudCamera>` so `MonitorCamera` (`256x256`) and `IntroCamera` keep `Msaa::Off` on their standalone 1x render targets.
- **Headless Metal System Trace (`d1_trainstation_02`, maxed Retina `3456x2168`):**
  - **Static spawn (no script, `20261123-o2-head-static-1` vs `20261123-o2-after-static-1`):**
    - GPU busy per frame: **`9.15 -> 8.07 ms` mean** (`p50 8.95 -> 8.47`, `p95 10.22 -> 9.01`, `p99 11.57 -> 10.08`, `max 17.41 -> 10.42`; frames > 8.33 ms: `649/652` [`99.5%`] -> `410/763` [`53.7%`]).
    - `main_opaque_pass_3d` Fragment: **`3.202 -> 2.712 ms/frame`** (`3.0 -> 2.0` passes/frame).
    - `msaa_writeback` Fragment: **`0.485 -> 0.000 ms/frame`** (`1.0 -> 0` passes/frame).
    - 2D HUD pass: `main_transparent_pass_2d` **`0.600 ms/frame` (4x MSAA) -> `hud_pass_2d` `0.185 ms/frame` Fragment + `0.035 ms/frame` Vertex (1x)**.
  - **`quiet.json` (`20261123-o2-head-quiet-1` vs `20261123-o2-after-quiet-1` and `audit-hud2d-1`):**
    - GPU busy per frame: **`9.82 -> 7.88 / 7.82 ms` mean** (`p50 9.99 -> 7.40 / 7.30`, `p95 11.45 -> 8.91 / 8.94`, `p99 11.80 -> 10.11 / 10.22`; frames > 8.33 ms: `352/352` [`100%`] -> `176/435` [`40.5%`] / `271/724` [`37.4%`]).
    - `main_opaque_pass_3d` Fragment: **`3.370 -> 2.640 / 2.625 ms/frame`** (`3.0 -> 2.0` passes/frame).
    - `msaa_writeback` Fragment: **`0.509 -> 0.000 ms/frame`** (`1.0 -> 0` passes/frame).
    - 2D HUD pass: `main_transparent_pass_2d` **`0.635 ms/frame` -> `hud_pass_2d` `0.178 / 0.168 ms/frame` Fragment + `0.038 / 0.040 ms/frame` Vertex**.
- **Three alternating `--profile` stage pairs at maxed Retina (`3456x2168`, `A-B-B-A-A-B` after warm-up, `45fa0eaf` vs `c8f8e9ea`):**
  - **`quiet.json`:** `frame_total` median **`10.16 -> 8.37 ms` (`-17.6%`**, A `10.38 / 10.16 / 9.94`, B `8.42 / 8.21 / 8.37`, `p95 13.21 -> 10.87 ms`), `render_graph` **`7.77 -> 6.07 ms` (`-21.9%`**, `p95 10.53 -> 8.55 ms`), `render_prepare` **`1.06 -> 0.95 ms` (`-10.4%`)**, `PostUpdate` `2.60 -> 2.52 ms`.
  - **`bevy-monitors-breen-screen.json` (`--frames 600`):** `frame_total` median **`17.53 -> 15.93 ms` (`-9.1%`**, A `17.58 / 17.51 / 17.53`, B `15.94 / 15.75 / 15.93`, `p95 22.19 -> 18.97 ms`), `render_graph` **`15.17 -> 13.63 ms` (`-10.2%`**, `p95 19.67 -> 16.66 ms`), `render_prepare` **`1.02 -> 0.94 ms` (`-7.8%`)**.
- **Fidelity:** `monitors-breen-screen`, `hud`, and `dev_overlay` packaged replay checks and `owned_sky_depth` (15 campaign maps) pass with 0 failures.

## A/A noise floor and stashed lockstep control (2026-11-22)

Measured at `6c680b59` (`bin/hl2-bevy`, everyday `stages` release build, `--uncapped --profile`,
three alternating A/A pairs of the same binary after one discarded cold warm-up run) on
`d1_trainstation_02` with `test-inputs/performance-research/quiet.json`:

- **Wall clock (`1,923–1,942` frames/run):** `frame_total` median A `4.57` vs B `4.58 ms` (`+0.2%`,
  A spread `0.06 ms` over `4.56–4.62`, B spread `0.03 ms` over `4.57–4.59`), `fixed_simulation`
  median `1.98` vs `1.98 ms` (`-0.2%`), `fight_ms` median `4.58` vs `4.60 ms`.
- **Stashed `--lockstep` experiment (one 15 ms fixed tick per rendered frame and synchronous
  runtime loads; `601` frames/run):** `frame_total` median A `5.11` vs B `5.14 ms` (`+0.5%`, A
  spread `0.07 ms` over `5.07–5.13`, B spread `0.15 ms` over `5.09–5.24`), `fixed_simulation` median
  `1.88` vs `1.90 ms` (`+0.7%`), `fight_ms` median `5.12` vs `5.17 ms`.
- **Crowd and physics determinism notes:** on `mixed-crowd.json`, two `--lockstep` runs matched
  workload totals (`1,201` frames, `73/73` spawns, `43` Combat / `4` Alert / `0` dead) while
  differing in `1,585` of `88,249` simulated float values (`frame_total` `13.93 ms` cold with a
  `140 ms` hitch vs `13.16 ms` warm). In-process `Physics::new` stepped twice on
  `d1_trainstation_02` diverged on tick 0 because `parry3d` keeps composite-shape contact manifolds
  in a randomly seeded `hashbrown` map unless Rapier's `enhanced-determinism` feature is on.
- **Outcome:** `--lockstep` did not lower run-to-run timing noise on the quiet scene and altered the
  simulation-to-render ratio (`~0.31` ticks/frame on wall clock vs `1.0` under lockstep). The
  `--lockstep` code and its two failing determinism tests remain stashed (not committed); the
  retained tooling stamps `executable_sha256`, `args`, `backlog_item`, and `backlog_measure` into
  `capture_meta.json` (`capture.py` / `session.py`).

## Batch 1 CPU optimizations (`O6`, headless `trace` on `mixed-crowd.json`, M1 Pro, 2026-11-22)

Matched headless `trace` captures on `d1_trainstation_02` (`400` static spawn frames at `4278c1ee`, `300` frames running `test-inputs/performance-research/mixed-crowd.json` at `4278c1ee` vs each change; absolute trace times include `trace-chrome` instrumentation, compare like with like):

- **Baseline at `4278c1ee`:**
  - Everyday `stages` (`d1_trainstation_02` static, 400 frames, 249 post-warmup samples): `frame_total` `9.826 ms` mean (`p95 13.169`, `max 17.22`), `render_graph` `5.641 ms`, `render_assets` `1.506 ms`, `PostUpdate` `2.832 ms`, `PreUpdate` `0.598 ms`, `fixed_simulation` `2.131 ms`, `animation` `0.662 ms`, `hud` `0.225 ms`.
  - Static `trace` (`d1_trainstation_02`, 400 frames): `allocate_and_free_meshes` `1.795 ms` mean, `prepare_erased_assets<SourceMaterial>` `0.824 ms` mean; `0` `present_entities + update` duplicate `actor_pose` groups because static spawn holds no animating rigged casters continuously in view (`silhouettes: 34` total).
  - Crowd `trace` (`mixed-crowd.json`, 300 frames, `65` spawned NPCs in the plaza): `frame_total` `58.136 ms` mean (`main app` `43.111 ms`), `shadows::update` `1.048 ms` mean (`p99 2.439`, `max 4.21`), `--profile` `shadows` stage `1.244 ms` mean (`p95 1.504`, `max 3.82`), `actor_pose` `597.7` calls/frame (`4.460 ms/frame`), **`7,308` duplicate `actor_pose` groups by `present_entities + update`**, `visibility::present` `0.407 ms` (`p99 1.834`, `max 2.26`), `rendering::lod::switch_levels` `0.052 ms` (`max 8.77`).
- **`O6` — Share `ActorPoses` in `shadows::update` (`shadows/caster.rs`):**
  - Crowd `trace` (`mixed-crowd.json`, 300 frames): **`present_entities + update` duplicate `actor_pose` groups `7,308 -> 0`**, `shadows::update` **`1.048 -> 0.617 ms`** mean (`p99 2.439 -> 1.119`, `max 4.21 -> 1.38`), `--profile` `shadows` stage **`1.244 -> 0.811 ms`** mean (`p95 1.504 -> 1.004`, `max 3.82 -> 1.37`), total `actor_pose` **`597.7 -> 463.4`** calls/frame (**`4.460 -> 2.729 ms/frame`**), `frame_total` `58.136 -> 43.030 ms` mean.

- **`O28` — PVS bitset rows and per-draw cluster lists (`hl2-bevy/src/visibility.rs`, `source-assets/src/visibility.rs`):** everyday `stages` build, headless `d1_trainstation_02` with the whole `mixed-crowd.json` run (`--frames 2000`, the script ends first; about 740-770 post-warmup samples), three runs each side, one at a time, at `3283ac47` against the change:
  - `source_pvs` stage mean `0.180 / 0.181 / 0.180 -> 0.156 / 0.160 / 0.157 ms` (about `-12%`), `p95 0.216 / 0.215 / 0.214 -> 0.189 / 0.190 / 0.187`, `max 0.263 / 0.261 / 0.265 -> 0.256 / 0.239 / 0.234`.
  - Same culling: `checked_draws 2396`, `culled_draws 468` in every run on both sides; `reused_bounds_tests` 886-894 both sides (the remaining ~1,500 per frame are crowd draws whose animated bounds move every frame and keep the early-exit tree walk).
  - `frame_total` unchanged within noise (`21.13-21.37 -> 20.72-21.72 ms` mean); this headless path never shows capture 3's live `1.8 ms` p99 spike, so the transition gain (whole-scene re-walks on a view-cluster change now cost bitset lookups for draws whose bounds stay put) needs the next live capture to confirm.

- **`O13` / `O8` — HUD canvas atlas (`hl2-bevy/src/canvas_renderer/atlas.rs`):** static `d1_trainstation_02` spawn, 1,000 frames, everyday `stages` build with the F1 overlay shown (saved setting), three runs each side at `6c97a6c5` against the change:
  - HUD: `446` quads in `432 -> 4` pooled batch meshes (2 atlas pages); before, about 52 batch meshes were rewritten per frame because the overlay's frame-time line shifted every later glyph batch.
  - `render_assets` mean `1.160 / 1.127 / 1.137 -> 0.555 / 0.568 / 0.570 ms` (p95 `2.19 / 2.16 / 2.13 -> 0.91 / 0.92 / 0.93`), `PostUpdate` `2.60 -> 2.51 ms`; `frame_total` `8.57 -> 8.58 ms` (unchanged: headless at maxed settings is GPU-bound here, also with `--uncapped`), `render_graph` `4.93 -> 5.61 ms` (the freed render-thread time becomes swapchain wait).
  - Headless `trace` (400 frames, same spawn) per frame: `allocate_and_free_meshes` `1.71 -> 0.23 ms`, `main_transparent_pass_2d` encode `0.34 + 0.23 -> 0.05 + 0.02 ms`, `submit_pending_command_buffers` `0.82 -> 0.31 ms`, `render_system` `6.18 -> 5.56 ms`, `specialize_material2d_meshes<HudMaterial>` `0.032 -> 0.008 ms`.
  - Fidelity: full-frame captures differ in 65 pixels, the overlay's elapsed-time digits; text and panels match.

- **`O13` crowd — particles drawn per effect and material (`hl2-simulation/src/explosion_particles.rs`):** headless `d1_trainstation_02` running `mixed-crowd.json` to the end (a firefight: about 970 effect quads, 325 debris and 112 smoke particles live), everyday `stages` build, three runs per side alternating, at `4a0d9e35` against the change:
  - Effect-quad run meshes rewritten per frame `207 -> 88` (temporary mesh-owner probe, frames 300-700); other rewritten meshes unchanged (22 eye meshes, 20 shadow decals, 11 animated models).
  - `frame_total` mean `19.58 / 19.37 / 19.99 -> 17.63 / 17.92 / 17.76 ms` (p95 `27.98 / 26.96 / 26.49 -> 24.49 / 24.99 / 24.83`), `render_assets` `5.58 / 5.37 / 5.81 -> 4.12 / 4.21 / 4.06 ms`, `render_graph` `7.32 / 7.21 / 7.24 -> 6.76 / 6.74 / 6.77 ms`; about 10% more frames rendered over the same script.
  - Fidelity: the end-of-script frames show the same scene (ragdoll poses differ between any two runs of this script); the order change is per effect, as Source sorts a particle effect as one translucent object and draws it per material.

- **`O14` step 1 — per-frame material values in a shared buffer (`hl2-bevy/src/material_slots.rs`):** everyday `stages` build, three alternating runs per side at `a3f9a390` against the change; static spawn 1,000 frames, crowd `mixed-crowd.json` to the end:
  - Static spawn: `render_assets` mean `0.558 / 0.561 / 0.560 -> 0.192 / 0.192 / 0.191 ms` (p95 `0.91 -> 0.25`), `render_prepare` `1.11 / 1.10 / 1.10 -> 0.96 / 0.96 / 0.96 ms`; `frame_total` unchanged (8.56 -> 8.60 ms, GPU-bound headless).
  - Crowd: `frame_total` `17.26 / 17.52 / 17.23 -> 16.72 / 16.87 / 16.57 ms` (p95 `23.5 / 24.8 / 23.7 -> 23.3 / 23.4 / 22.5`), `render_assets` `4.08 / 4.08 / 4.02 -> 3.65 / 3.71 / 3.59 ms`, `render_prepare` `1.58 / 1.57 / 1.58 -> 1.36 / 1.35 / 1.36 ms`.
  - Before (temporary material probe): about 25 `SourceMaterial` re-prepares per frame at the spawn and 43 + 2 in the crowd from texture-scroll and monitor tint; these now update slot rows only.
  - Fidelity: the frame-matched `bevy-monitors-breen-screen` replay capture differs from the old build by 0.31 mean per channel, less than two runs of the old build differ from each other (0.59).

- **Crowd ranking by macOS `sample` (2026-11-22, everyday build at `f3d2b5a1`, 20 s sampled at 10 ms once the crowd fights, fight frame 10.4 ms):** `fixed_step` 3.36 ms/frame (Rapier step 32% of it, AI think 10%, hitbox poses 6%, attachment poses 5%), `allocate_and_free_meshes` 2.15, `present_entities` 1.83 (of which `apply_facial_flexes` about 63%), `camera_driver` 1.53, `submit_pending_command_buffers` 0.91, HUD `present` 0.84 ms. The trace build had inflated the partial-pose cost (1.86 ms/frame from about 355 small spans).
- **`O30` CPU side — dense facial flex deltas (`source-assets/src/flexes.rs`, `hl2-bevy/src/rendering/face_flex.rs`):** crowd `stages` A/B, three alternating runs per side at `f3d2b5a1` against the change: `animation` stage mean `3.50 / 3.41 / 3.51 -> 2.11 / 2.13 / 2.10 ms` (p95 `4.77 / 4.64 / 4.78 -> 2.62 / 2.61 / 2.59`), `PostUpdate` `8.02 / 7.93 / 8.08 -> 6.74 / 6.62 / 6.67 ms`, `frame_total` `16.92 / 16.55 / 17.19 -> 16.04 / 15.92 / 15.76 ms` (p95 `23.4 / 23.7 / 23.9 -> 21.5 / 20.4 / 20.9`). Frame-matched `face-security-1805` replay captures: old vs new 0.47-1.63 mean per channel, two old-build runs 1.75.

- **`O6` — per-tick memo of partial actor poses (`hl2-simulation/src/entities/choreography/pose.rs`, owner-approved):** crowd `stages` A/B at `382fd37e`, three alternating runs per side:
  - First version also memoized whole skeletons: `fixed_simulation` `5.53 -> 5.44 ms` mean (p95 `8.17 -> 7.17`) but host `animation` `2.12 -> 2.20 ms` (hashing inputs and copying every presented skeleton into a memo cleared before reuse), so whole skeletons now skip it.
  - Partial skeletons only: `fixed_simulation` `5.66 / 5.62 / 5.63 -> 5.42 / 5.48 / 5.43 ms` (p95 `8.38 / 8.25 / 8.27 -> 7.23 / 7.15 / 7.25`, max `11.7 / 11.8 / 11.7 -> 10.9 / 9.7 / 9.8`), `animation` `2.10 / 2.09 / 2.12 -> 2.10 / 2.09 / 2.09 ms`, `frame_total` `16.26 / 16.31 / 16.39 -> 16.09 / 15.99 / 16.18 ms`, p99 bound `30 / 29 / 27 -> 27 / 26 / 26 ms`.

- **`O14` step 2 — model lighting slots (`hl2-bevy/src/material_slots/lighting.rs`):** at `be5e4927` against the change, three alternating runs per side each:
  - Crowd `stages`: `render_prepare` `1.414 / 1.423 / 1.398 -> 1.289 / 1.293 / 1.296 ms`, `render_assets` `3.85 / 3.75 / 3.80 -> 3.67 / 3.80 / 3.68 ms`, `frame_total` `16.10 / 15.96 / 16.20 -> 15.78 / 16.00 / 15.84 ms`; p99 bounds `26 / 25 / 26 -> 25 / 26 / 27`.
  - Crowd GPU (headless Metal System Trace, 8 s attached 3 s after gameplay starts, 3456x2234): opaque fragment `1.70 / 1.69 / 1.67 -> 1.68 / 1.71 / 1.82 ms` per frame, transparent fragment `1.42 / 1.24 / 1.43 -> 1.47 / 1.41 / 1.32`, GPU busy mean `8.15 / 7.61 / 8.12 -> 8.43 / 8.08 / 7.99 ms`; the opaque vertex pass, whose shader did not change, moved `2.02 / 1.92 / 2.11 -> 2.19 / 2.12 / 2.00`, so differences of a few percent are this scene's run-to-run noise.
  - Fidelity: frame-matched replay captures (`face-security-1805`, `gestures-security-1805`, the flashlight-lit pistol and SMG viewmodels) differ from the old build no more than two runs of one build differ; the SMG pair's only steady difference is the HUD ammo digits' glow.

- **Thread priority (`hl2-bevy/src/priority.rs`) and application metadata (`apps/hl2rs/Info.plist`):** frame threads (main and Bevy's compute pool) ask for user-interactive QoS, asset/IO pools for user-initiated; App Nap off; crowd `stages` A/B at `2b23906a`:
  - Under load (ten `yes` processes on the ten-core M1 Pro, two alternating runs per side): `frame_total` `41.21 / 37.89 -> 33.92 / 31.21 ms` mean (p95 `65.5 / 63.2 -> 60.6 / 49.8`, max `99.5 / 94.1 -> 75.3 / 70.4`, p99 bounds `85 / 81 -> 81 / 66`), `fixed_simulation` `7.42 / 7.17 -> 6.65 / 6.11 ms`.
  - Without load (six alternating runs per side): `frame_total` median `16.30 -> 16.28 ms` (`15.93-16.62` against `15.93-17.14`, one slow run on the new side), p99 bounds `27-32` against `25-38`: no change.
  - Game Mode: macOS labels the game and turns Game Mode on only when it runs full screen from an application bundle (O35); the embedded Info.plist alone is not enough.
  - Game Mode A/B (full screen, same binary bare and from a scratch bundle, maxed saved settings, crowd script, ten `yes` processes, six alternating pairs, Game Mode state confirmed per run in the system log): mean frame `20.03 -> 20.30 ms` (off -> on), p95 `26.1 -> 27.4`, p99 bound `33.0 -> 34.5`, simulation `5.47 -> 5.51`; first three pairs `20.62 -> 20.42` mean, second three `19.45 -> 20.18`. No measurable gain once the frame threads have user-interactive QoS.

## Uninflated Retina pacing and Metal GPU passes on M1 Pro (2026-11-22, Capture 4)

Everyday release build (`22332865`, `advanced-options,debug-tools`, no Chrome trace), windowed
`d1_trainstation_02` at native Retina `(3456, 2234)` / 120 Hz, 4x MSAA, full HDR, motion blur,
anisotropic 8x, VSync, with `--profile`, external once-a-second process sampler, and a 15 s macOS
`Metal System Trace` auto-attached when gameplay started (`58%` idle GPU, `879 MB` swap before
launch). Compare against Capture 3 (`48100633`, `trace-alloc`, 5,610 traced frames) in
`docs/optimization-backlog.md` for CPU/allocation culprits (`O6`, `O13`, `O25`–`O29`).

- **Visible display pacing (`displayed-surfaces-interval`, 962 frames at 120 Hz):** **62.0 FPS effective**
  (899 repeated refreshes): 1 refresh `186` frames (19.3%), 2 refreshes (60 Hz) `723` (75.2%),
  3 refreshes `47` (4.9%), 4–6 refreshes `5` (0.5%), and `1` frame at 64 refreshes (0.1%).
- **Metal GPU intervals (63,095 intervals over 817 frames):** GPU busy **6.00 ms mean**, p50 `5.30`,
  p95 `14.31`, p99 `20.10`, max `29.69` ms; `183/817` frames (22.4%) exceeded 8.33 ms. Top
  per-frame passes (ms/frame across all frames): `main_transparent_pass_3d` Fragment `1.520`
  (1.7/frame, p99 `3.618`, max `4.11`), `main_opaque_pass_3d` Fragment `1.099` + Vertex `0.542`,
  `source_bloom` Fragment `0.565` + Vertex `0.084` (2.3 Fragment passes/frame), `early prepass`
  Fragment `0.467`, `msaa_writeback` Fragment `0.406` + Vertex `0.040`, world motion blur
  (`world_motion_blur` `0.390` + `world_blur_composite` `0.208` + downsample/env `0.064` + vertex
  `0.049`, `world_object_gather` `0.049` avg / p99 `2.138`), 2D Fragment `0.147 + 0.098`,
  `upscaling` `0.143 + 0.050`. Weapon motion blur was mostly idle in this 15 s window
  (`weapon_reduce_4` `0.100` at 0.2/frame, `weapon_reduce_32` `0.098`, `weapon_motion_dilate` `0.068`).
- **`--profile` CPU stages (4,096 post-warmup of 10,518 frames):** `frame_total` **13.350 ms mean**
  (p95 `18.305`, max `94.46`), `render_graph` **7.091 ms** (p95 `9.995`, max `72.48`),
  `main_schedule.outside` **6.809 ms** (p95 `11.228`, max `86.39`), `main_schedule.PostUpdate`
  `3.966 ms`, `render_assets` `2.141 ms` (p95 `4.607`), `fixed_simulation` `1.939 ms`,
  `render_prepare` `1.513 ms`, `render_views` `1.047 ms` (p95 `5.316`), `animation` `0.924 ms`,
  `diagnostics` `0.003 ms`.
- **Process resources (132 samples, 131.5 s):** GPU `84.1%` mean (`max 99.0%`), `gpu_mem` `1941.1 MB`
  mean (`max 2377.0 MB`), CPU `165.5%` mean (`top_thread 34.3%`), RSS `1472.1 MB` mean (`max
  2622.2 MB`), `swap 878.6 -> 995.1 MB` (`+116.5 MB`).

## Maxed Retina on M1 Pro: GPU-bound, render thread second (2026-11-21)

Owner run, packaged release with `trace-chrome`, windowed d1_trainstation_02 at 3456x2168, 4x MSAA,
full HDR, motion blur, anisotropic 8x, VSync, the player running for about two minutes, with
`--profile`, a Chrome trace and an external once-a-second sampler. Writing the trace (17 GB) inflates
absolute times; use this run for structure, not budgets.

- GPU: Device/Renderer/Tiler utilization median 97%, mean 89%, max 100% (macOS driver statistics);
  driver memory in use median 1.99 GB. The GPU is the first limit at these settings.
- CPU: process 244% mean; the busiest thread 54% mean, 92% max; no thread saturated.
- Render thread (trace, 7,224 frames): `Render` 15.5 ms mean, p99 32.7 ms; inside it the render
  graph 6.5 ms, `camera_driver` 4.9 ms and `prepare_windows` 4.5 ms mean (p99 21.6 ms, max 193 ms):
  the wait for the next swapchain image, which is how the GPU limit reaches the CPU. Main app 8.3 ms
  mean, p99 18.5 ms. Five 3D camera passes per frame (`Core3d` 4.9 per frame) and two 2D.
- `--profile` stages: `frame_total` 16.3 ms mean, p95 26.2, max 138; `render_views` (`PrepareViews`)
  4.6 ms mean, p95 13.9; the new `render_create_views` 0.17 ms and `render_specialize` 0.15 ms mean,
  so the view-stage spikes are in `PrepareViews`.
- Spikes: a fixed step of 32 ms (frame 2074), a 29 ms `prepare_windows` (frame 2663), and
  `allocate_and_free_meshes` up to 598 ms during loading.
- Memory: RSS 1.6 GB median, 4.7 GB peak; the 16 GB machine kept about 70 MB of free pages, with
  swap unchanged at 932 MB.

Next: GPU time per pass and per camera with Instruments' Metal System Trace (`xcrun xctrace record
--template 'Metal System Trace'`), to see which of the five 3D passes and the post-processing at
Retina use the GPU.

## GPU shadow silhouettes (2026-11-15, default since 2026-11-19)

Dirty model silhouettes are drawn into the shadow atlas on the GPU whenever a renderer exists.
`HL2RS_GPU_SILHOUETTES=0` keeps the CPU rasterizer as the reference and fallback. The paired station02 tests,
GPU readback and receiver-pixel comparisons are in the
[performance research report](performance-research.md#gpu-shadow-silhouettes-on-station02).

## Dense report labels distort frame time (2026-11-12, session 55)

RTX 3070, Ryzen 7 3700X, Windows 11, packaged session 55 build (c20abc1), 1920x1080 borderless on the second
monitor, `--uncapped --profile`, d1_trainstation_02 plaza, static fly view (eye -2330 -2272 60, yaw 0, pitch -8).
Session 52's plaza fixtures (artifacts/s52/plaza.json, plaza-empty.json) label every 3 ticks from tick 150 for
the idle-wobble test; each label samples the report. With them, four runs measured 45.6, 56.7, 52.1 and 29.0 ms a
frame (17 to 35 fps) with 370-550 ms frames every few seconds, all in the `diagnostics` scope (mean 2.2 ms,
max 538 ms). The same fixture with labels only at ticks 1, 150 multiples and 1500 (artifacts/s55/plaza-sparse.json):
17.1 ms mean (58.5 fps), p95 24 ms, max 44 ms over 1195 measured frames; per-scope means fixed_simulation 5.2 ms
(max 38.8), render_graph 5.5 (max 108), render_prepare 2.3, animation 2.0, render_assets 1.4 (one 598 ms upload
at the start), shadows 0.8, render_bindgroups 0.8. Use sparse labels for any frame-time claim; the session 52
numbers above that came from the dense fixtures are inflated by the sampling.

## Owner's manhack plaza on Windows: where the frame goes (2026-11-10, session 52)

RTX 3070, Ryzen 7 3700X, Windows 11, packaged build 078d8d1 with a temporary lap probe in `Gameplay::tick`
(not committed), the owner's saved video settings (1920x1080 borderless, HDR Full, High details, motion
blur, no AA), `--uncapped --profile`, 1,500 ticks, labels every 150 ticks (dense labels add 2-3 ms of
report sampling to the `diagnostics` scope). Fixtures: artifacts/s52 make_walk.py, make_plaza.py,
make_crowd.py.

| Scenario | Mean frame | About |
| --- | ---: | ---: |
| d1_town_02, flying, no manhacks | 9.55 ms | 105 fps |
| d1_town_02, flying, 30 manhacks hovering (unsensed) | 18.85 ms | 53 fps |
| d1_trainstation_02 plaza, walking, no manhacks | 13.6 ms | 73 fps |
| plaza, walking, 30 manhacks hunting the player (no damage on this map) | 42.1 ms | 24 fps; F1 read 25 fps, 1,064,474 triangles, 1,329 entities |
| plaza, flying, 30 manhacks and a citizen every 0.9 s | 58.0 ms | 17 fps |

Native: the owner's screenshot of the plaza with a comparable crowd of manhacks shows 276 fps (3.6 ms). It was
not a matched fixture; no native timing was taken in this session.

One 15 ms simulation tick, ms, averages over 300 ticks (the lap probe):

| Stage | Plaza, empty | Plaza, 30 manhacks hunting |
| --- | ---: | ---: |
| scene and npc_makers | 0.69 | 0.67 |
| weapons and entity poses | 0.20 | 0.21 |
| NPC hitboxes and projectile spawns | 0.27 | 0.45 |
| query refresh | 0.13 | 0.13 |
| AI (`ai.tick`) | 0.68-0.88 | 3.9-6.1 |
| after the AI (results, NPC fire, effects, projectiles, zombies) | 0.20 rising to 1.14 | 0.29-0.94 |
| Rapier (`physics.tick`) | 2.55-2.85 | 2.43-2.79 |
| the rest (ragdolls, sounds) | 0.28-0.36 | 0.28-0.37 |
| total | about 5.3 | about 10.5 |

Per frame (`--profile` scopes): render_graph 3.4-3.8 ms, render_prepare 1.7-2.2, render_write 0.5-0.9,
render_assets 0.3-1.5, bind groups 0.5-0.7; shadows 0.04 empty and 1.5-1.7 with 30 casters; animation
0.4-1.2. Bevy's instrumented GPU passes add up to under 1 ms (our own passes are not instrumented).

Reading: the frame is CPU-bound and the GPU mostly idle. The fixed tick costs 5.3 ms on the empty plaza and
10.5 ms with the hunting crowd; once a frame takes over 15 ms the next one runs more than one tick, so the
frame rate falls faster than the work grows (about 2.8 ticks a frame at 42 ms). Rapier's 2.5 ms a tick is the
largest fixed cost and does not depend on the NPCs; the AI costs about 0.15 ms a tick per hunting manhack;
the render CPU is 8-9 ms a frame at these settings whatever the scene. The after-AI stage grows over an empty
run (0.2 to 1.1 ms in 18 s): something accumulates there. Not measured: Source's own server tick and render
CPU on this machine.

Step 1 findings, same scene (plaza, walking, 30 manhacks), temporary probes reverted afterwards:

| Rapier step, ms (averages over 300 ticks) | Hitboxes posed every tick | Hitbox posing switched off |
| --- | ---: | ---: |
| whole step | 2.39-2.41 | 2.31-2.32 |
| broad phase (BroadPhaseMultiSap) | 1.04 | 0.99 |
| query pipeline update | 0.99-1.00 | 1.03 |
| narrow phase | 0.30 | 0.22 |
| islands, solver, CCD | under 0.04 | under 0.04 |
| awake bodies / contact pairs | 4 / 0 | 4 / 0 |
| fixed_simulation per tick | 8.50 | 6.49 |
| mean frame | 37.8 ms | 24.4 ms |

Rapier's 2.4 ms is not the NPC hitboxes and not motion: with 4 awake bodies and no contacts, about 1 ms goes
to the broad phase over 5,659 colliders and about 1 ms to the query pipeline we pass into
`PhysicsPipeline::step`, whose last substep refits and rebalances the whole tree every tick (rapier3d 0.26.1
pipeline/physics_pipeline.rs, read, not changed; `update_incremental(.., remaining_substeps == 0)`). Posing the
NPCs' hitboxes every tick costs about 2 ms a tick elsewhere (the skinning matrices of every NPC, and possibly
manhack traces meeting moving hitboxes), and the frame falls from 37.8 to 24.4 ms without it. Rejected
hypothesis: hitbox moves as Rapier's cost (one A/B, recorded). Rapier timings came from its `profiler`
feature in a temporary build (Cargo.toml and Cargo.lock restored).

Flight traces in one sweep (committed after step 1): `ai::host::flight_trace`, which scanners, manhacks
and birds fly with, traced again past every NPC it met (up to eight), each sweep testing the NPCs'
hitbox colliders (CONTENTS_MONSTER). It now masks CONTENTS_MONSTER out of one sweep: the same result for
npc_* entities. Plaza crowd, two runs: fixed_simulation 7.95 and 7.75 ms a tick against 8.50; frames
39.8 and 37.1 ms against 37.8-42.1 (within run-to-run noise). AI sight has the same pattern: `PhysicsSight::
first_solid` casts a projectile ray again past every NPC, up to eight; Source's line of sight
(MASK_BLOCKLOS) never tests monsters. Then changed the same way: `first_solid` casts one
`filtered_ray` whose filter leaves npc_* colliders out. Plaza crowd, two runs: frames 27.9 and 28.4 ms
(35 fps) against 37.1-39.8 ms (25-26 fps); fixed_simulation 7.22 and 7.29 ms a tick against 7.75-7.95.
The frame gains more than the tick: fewer ticks a frame.

Next bounded steps (DESIGN 14s for the first two; then sight rays without NPC colliders): hitboxes posed on demand; our query pipeline updated by us instead of inside Rapier's step; laps inside
`ai.tick` for a manhack (senses, the flight trace that traces again for every NPC it passes, the swarm); the
growing after-AI stage; the cameras and passes per frame at the plaza; a matched native measurement on the
same spot.

## Low settings: what bounds the frame (2026-11-01)

Apple M1 Pro/Metal, packaged, headless, uncapped, `--profile`, spawn views, 1,500 frames, muted. Low is every Video > Advanced
option at its lowest, HDR None, no AA, bilinear, 1280x720. One option at a time was set back to maximum from Low (three runs each, median):

| Variant | station02 frame ms | coast01 frame ms | Sampled GPU busy % |
| --- | ---: | ---: | ---: |
| All Max, 3456x2168, 4x AA, HDR Full | 11.78 | 15.63 | 99-100 |
| All Low | 7.16 | 6.44 | 69-71 |
| 640x360 | 7.06 | 6.47 | 69-71 |
| 1920x1080 | 7.12 | 6.56 | 72-74 |
| 3456x2168 | 7.28 | 6.57 | 73-77 |
| 4x AA | 7.31 | 6.88 | 58-74 |
| HDR Full | 7.01 | 6.60 | 51-72 |
| Texture Very High | 7.05 | 6.45 | 58-77 |
| Model High | 6.81 | 6.61 | 49-72 |
| Shadow High | 6.69 | 6.58 | 49-58 |
| 16x anisotropic | 6.70 | 6.60 | 48-64 |
| Motion blur | 7.00 | 7.27 | 54-73 |
| Color correction | 6.68 | 6.54 | 48-70 |

At Low the frame is CPU-bound: uncapped frame time ignores a GPU-side option until the GPU becomes the slower side, and only the
combined Max reaches that. Captures confirm 640x360 and 3456x2168 frames are really that size. GPU busy is a noisy system-wide driver
counter sampled once a second, and it drifted during the batch, so it is not a pass timing; Metal pass timers in the report read 0 here.
Texture and Model detail do save memory: peak RSS 3.26 GB at Low, 4.36 and 4.70 GB with them raised on station02.

Waste removed, no visual change intended, alternating runs before then after:

| Change | station02 ms | coast01 ms |
| --- | ---: | ---: |
| CPU light clustering instead of GPU | 8.16, 7.23 -> 6.12, 6.10 | 6.52, 6.73 -> 5.49, 5.46 |
| Facial flex weights per actor | 5.82, 6.17 -> 5.43, 5.16 | 5.40, 5.38 -> 5.08, 4.98 |
| Flex and unchanged HUD meshes together | 5.49, 5.56 -> 4.96, 4.94 | 5.16, 5.04 -> 4.47, 4.42 |
| Only the last camera copies to the frame | within noise | 4.61, 4.51 -> 4.34, 4.35 |

Thin LTO with one codegen unit is the `dist` profile, selected by `--dist` and kept out of everyday builds. An early Low-only batch suggested 3-5% (station02 4.76, 4.77, 5.41 -> 4.65, 4.55, 4.63 ms; coast01 4.38, 4.41, 4.23
-> 4.41, 4.11, 4.09 ms) for a 4.5-minute build. The later comparison on the final code, three alternating
rounds, release then dist, shows less: Low station02 5.35, 4.82, 4.78 -> 4.70, 4.51, 4.71 ms and coast01 4.72, 4.45, 4.38 -> 4.43, 4.40, 4.06 ms; Max station02 11.03, 9.45, 9.38 -> 11.07,
9.36, 9.40 ms and coast01 14.13, 12.16, 12.17 -> 12.14, 12.14, 12.26 ms (no gain, GPU-limited). CPU per frame including loading is about 4% lower. A clean dist build took 5m 13s. The first
release run of each Max series is slower than the rest of its session, so compare within a table, not across them. Measured with a temporary switch, not
implemented: no sky cameras, station02 5.66, 4.88, 4.73 -> 4.09, 4.02, 4.43 ms and coast01 4.53, 4.19, 4.74 -> 3.69, 3.73, 3.95 ms. That
removes the sky, so it is not a Low change.

Base commit against these changes, same session, three alternating rounds, median (range):

| Tier, map | Before ms | After ms | Change |
| --- | ---: | ---: | ---: |
| Max, station02 | 12.14 (12.02-12.41) | 10.84 (10.25-10.99) | -11% |
| Max, coast01 | 14.88 (14.32-15.51) | 13.80 (13.34-13.93) | -7% |
| Low, station02 | 6.98 (6.93-7.13) | 5.24 (5.13-5.57) | -25% |
| Low, coast01 | 6.61 (6.41-6.69) | 4.57 (4.53-4.67) | -31% |

Max stays GPU-saturated (99-100% busy), and CPU time per frame including loading falls from about 28-32 ms to 22-26 ms.

The advanced options plugin lists a Potato item below retail's lowest in five combos. Each was measured alone from all-Low, three runs,
median, frame ms and peak RSS:

| Potato item | Gives up | station02 ms | coast01 ms | RSS GB (station02 / coast01) |
| --- | --- | ---: | ---: | ---: |
| None (all Low) | | 5.22 | 4.52 | 3.20 / 2.86 |
| Model | One further level of detail, except models with faces | 5.21 | 4.50 | 2.81 / 2.53 |
| Texture | One further mip | 5.07 | 4.72 | 3.17 / 2.85 |
| Shader | Environment maps, sky cameras (flat sky) | 4.46 | 4.15 | 3.22 / 2.86 |
| Shadow | All dynamic shadows | 5.01 | 4.58 | 3.20 / 2.89 |
| Filtering | Texture and frame filtering | 5.28 | 4.74 | 3.22 / 2.89 |
| All five | | 4.13 | 4.01 | 2.74 / 2.49 |

Only Shader moves frame time clearly; Model saves memory; Texture, Shadow and Filtering are within noise on frame time and set the look.
Those runs predate the fix that extends unfiltered sampling to world textures. Measured again after it, three runs, median: all Low 5.34 and 4.69 ms,
Filtering alone 5.27 and 4.73 ms, all five 4.45 and 4.03 ms (station02, coast01). Water Detail has no item because nothing renders it yet. The Model row and all-five rows were measured before models with faces were held at the Low root level, so their memory saving is now smaller; not measured again.

At saved settings of 3456x2168, 4x AA, HDR Full, Ultra blur and Shadow High, with the flashlight on at a fixed station02 view, one run each: base 16.07 ms,
these changes 13.31 ms. The two captures differ by a mean under 0.01 per channel and at most 3 of 255.

CPU stages at Low on coast01 after these changes: render graph 2.96 ms (per-camera encoding), fixed simulation 2.72 ms per tick (mostly
Rapier), render prepare 1.24 ms, animation 0.58 ms (1.24-1.90 before). These are overlapping wall scopes with profiling fences, and the
headless runs have no window present. Interactive frame time, Windows and power are **not tested**. Compare ratios, not absolutes.

## Ultra softening and brightness experiment (2026-10-30)

Apple M1 Pro/Metal, 3456x2168, 4x MSAA, HDR None. Three alternating triples,
reversed middle order; three priming runs retained separately. Original Ultra,
half-strength RG16F candidate and brightness-adaptive prototype respectively:

| Variant | Raw mean frame times (ms) | Median (ms) |
| --- | --- | --- |
| baseline | 16.808, 17.183, 16.529 | 16.808 |
| candidate | 16.665, 16.568, 16.661 | 16.661 |
| adaptive | 16.592, 16.636, 16.666 | 16.636 |

All pairs fail environment qualification due to memory pressure; one original/adaptive
pair also has baseline CPU/GPU drift. No speedup or energy saving is established.
GPU occupancy is 98.25-98.94%, host CPU busy 27.87-37.33%, and available-memory
estimates 3.14-3.43 GiB. Game CPU use is about 193-199% of one core. These are
system-wide occupancy proxies and observational associations, not isolated pass timers.
Dedicated VRAM and watts remain unavailable on unified memory. Full raw telemetry,
CPU/GPU work per frame, timestamp-aligned within-run Pearson correlations, priming,
paired ratios and rejected flags: artifacts/ultra-soft-efficient/timing.

RG16F retains XY half-float precision and reduces the two cameras' reduction payload
by 3,863,808 bytes at this resolution. It does not halve total GPU memory. Among 50
reference/candidate captures, 19 PNGs are byte-identical; projectile frames diverge
substantially, so these uncontrolled scene differences do not establish pixel equivalence.
Camera/lamp/projectile captures render without errors and preserve reported poses.
The brightness prototype gives vertical fluorescent trails more coverage; still images
do not establish reduced perceived afterimages. Keep it experimental pending controlled
GPU reduction readback equivalence, clean idle/turn/swing comparisons and display testing.


## Map install: shared LOD meshes (2026-11-20)

The load report times the main-thread install in steps (`install_monitors`, `install_draws`,
`install_effects`, `install_sky`, `install_rest`; `install_ms` stays the total). On
d1_trainstation_01/02, `install_draws` took 430-510 ms; about 200 ms of it built the coarser LOD
meshes of 400-530 entity draws, most of them repeats of the same model, material and scale.
Every studio vertex carries a reference to its source mesh, so every studio draw counted as
facially flexed and built private copies. Map install now builds each model, material, scale and
skinning combination's coarser levels once and shares them (`lod::SharedLevels`), as runtime
copies already did, unless the model's facial flexes move one of the draw's vertices (those keep
their own meshes and per-level vertex data). Three gameplay replays (M1 Pro, one game at a time):
`install_draws` 427-507 -> 326-330 ms, request to playable 1849-2015 -> 1758-1849 ms. Runtime
spawns are unchanged.

## Map loading: entity rigs on all cores (2026-11-20)

The map worker's models phase now reports `model_props` (prop meshes, physics and rigs),
`model_gibs` and `model_rigs` (weapon and player rigs) in `render.map_metadata.loading_ms`.
Timing inside `model_props` on d1_trainstation_01/02 showed the entity rigs (skeletons and
kept sequences of NPCs, props and ragdolls) took about 440-460 ms of 580-670 ms, loaded one model
at a time; model files (already read on all cores) took 25 ms. Rigs now load on all cores
before instances are placed, each stored at the instance that would have loaded it, so later
steps see the same rigs; the map's sequence names are collected once instead of per rig.
Three gameplay replays (M1 Pro, one game at a time): `model_props` 581-668 -> 268-315 ms,
request to playable 2163-2373 -> 1848-1932 ms. All 109 packaged checks kept their outcomes;
`monitors-kleiner-scene` missed one gib removal once with three games in parallel (also seen
before this change) and passed alone twice.

## Background/shared map loading: parallel preparation and content reuse (2026-10-30)

The serial timing baseline is `2bf2290`; the first complete pipeline checkpoint is
`8261813`. Compare retained packaged executables, not ordinary terminal wall time:
`render.map_metadata.loading_ms.request_to_installed_ms` measures request-to-host
installation CPU time, including worker polling, view/physics handoff and host
installation. It excludes completion of deferred GPU work. It is not a first-window
or GPU-present timestamp. Background visual readiness now precedes audio readiness;
authored clocks wait for audio while the menu is usable. Gameplay waits for all
sound/speech metadata.

The change removes throwaway startup gameplay/audio precache and hidden F4 spawn
preparation from backgrounds, overlaps materials with HUD/face/sky/flashlight work,
uses bounded wave/VOX decoders, and shares immutable audio across map loads. Gameplay
retains its full spawn templates and resource set. No render pass or frame-system
file read is added. Normal inactive polling is an optional resource check; caches
are accessed during loading and diagnostic snapshots, not playback decoding.

### Initial complete-pipeline comparison

Apple M1 Pro, 10 logical CPUs, 16 GiB unified memory, Metal, owned default-detail
content, HDR/AA off, 1024x768, muted isolated processes. Three pairs per scene,
ordered baseline/current, current/baseline, baseline/current; no concurrent builds
or other game processes reported. Each process starts with empty application
caches. OS file caches were not purged. Each run renders 240 profiled frames;
frame comparison uses the 120 measured frames after warm-up, with world_running
and complete audio verified. Resource sampling runs at 0.5 seconds with a discarded
primer. Retained executable SHA prefixes: baseline `fa0cd3483912`, first pipeline
`424ab1ca2d5b`. Raw reports, package copies, environment samples and paired summaries
remain in ignored artifacts/loading-performance.

| Scene | Baseline installed CPU ms (raw) | Pipeline ms (raw) | Median before → after | Paired after/before |
| --- | --- | --- | --- | --- |
| Base background01 | 2805.6, 2526.5, 2509.3 | 391.5, 375.0, 370.2 | 2526.5 → 375.0 | .140, .148, .148 |
| Episode Two background | 2644.1, 2500.1, 2483.5 | 287.3, 320.4, 295.4 | 2500.1 → 295.4 | .109, .128, .119 |
| d1_trainstation_02 | 3442.9, 3283.0, 3269.3 | 2141.3, 2186.4, 2123.1 | 3283.0 → 2141.3 | .622, .666, .649 |

The initial median reductions are 85%, 88% and 35%. Background worker medians fall
from 2119/2103 ms to 312/267 ms; host installation from 321/315 to 47/24 ms.
Gameplay worker time falls from 2766 to 1646 ms; installation remains substantial
(415→398 ms). This is a shared improvement, without omitting gameplay resources.

| Scene | Mean-frame ms median before → after | Per-run frame ranges, before / after |
| --- | --- | --- |
| Base background | 15.622 → 14.987 | 15.578–15.861 / 14.840–15.077 |
| Episode Two | 14.044 → 13.390 | 13.828–14.050 / 13.255–13.508 |
| Gameplay | 6.945 → 6.917 | 6.935–6.963 / 6.915–6.919 |

These short runs show no added steady frame cost; they do not establish sustained
FPS. Whole-process wall time also falls, but includes the rendered frames, GPU
initialization, capture/report work and shutdown, so it is not reported as load time.

The background active CPU/GPU occupancy medians are about 25.2/27.5% before versus
25.0/29.5% after for base HL2, and 26.4/40.3% versus 23.8/42.8% for Episode Two.
GPU percentages are occupancy proxies, not FLOPS or isolated pass cost. Dedicated
VRAM is unavailable on this unified-memory host. Sampled peak game RSS ranges are
1469–3856 versus 1349–1383 MiB (base background), 1330–3023 versus 1107–1116 MiB
(Episode Two), and 1325–1802 versus 1527–2201 MiB (gameplay). These are sampled
process peaks, not total CPU/GPU allocation accounting. Gameplay runs report memory
pressure level 2 and insufficient aligned CPU/GPU samples in their short measured
windows; backgrounds report level 1. Quiet-preflight and thermal-limit evidence is
incomplete. Do not interpret the small gameplay frame difference as causal or use
these samples as a hardware-independent guarantee.

### Final visual-first launch order

The remaining serial edge was resource kickoff: audio metadata planning (17–43 ms)
ran before HUD/sky preparation started. Launch the independent visual worker first,
then plan/start audio, checking parent cancellation again before spawning more work.
This leaves resource adoption, decode concurrency and gameplay completeness unchanged.
The owned cancellation test additionally checks that the old map-owned entity is gone.

Repeated all three alternating pairs per scene with the same retained baseline,
a separate final package and artifacts/loading-performance-final. Final executable
SHA prefix `d2475f02abd8`. CPU/GPU warm-up conditions and caveats above still apply.
All 18 final reports have complete audio, world_running=true and advancing scene
clocks. The final round reports memory pressure level 1, but gameplay's short aligned
CPU/GPU windows remain insufficient. Different memory pressure between rounds means
the rounds themselves are not a controlled isolated launch-order experiment.

| Scene | Baseline raw installed CPU ms | Final raw ms | Median before → final | Paired final/baseline |
| --- | --- | --- | --- | --- |
| Base background01 | 2625.5, 2517.3, 2517.6 | 368.8, 368.7, 375.1 | 2517.6 → 368.8 | .140, .146, .149 |
| Episode Two | 2508.4, 2467.1, 2510.1 | 263.8, 278.9, 269.9 | 2508.4 → 269.9 | .105, .113, .108 |
| Gameplay station02 | 3382.2, 3234.4, 3271.7 | 2160.8, 2182.9, 2141.0 | 3271.7 → 2160.8 | .639, .675, .654 |

Background medians improve about 85%/89%, gameplay about 34%, relative to the serial
baseline. Visual-auxiliary waiting is now 0.006–0.011 ms in these runs; its work
finishes during planning/material preparation. The prior Episode Two worker had
about 38 ms of auxiliary waiting in the recorded first pair. This establishes the
removed dependency; it does not isolate an overall speedup due solely to kickoff order.

Final mean-frame medians before→after: base 15.939→15.261 ms, Episode Two
13.965→13.689 ms, gameplay 6.945→7.005 ms. Gameplay's +0.060 ms lies within overlapping
run ranges (baseline 6.911–7.100, current 6.965–7.385); Episode Two also has an
isolated higher current run. Short, insufficiently aligned resource windows and
ordinary scene/host variation do not establish a causal frame regression or a
sustained frame guarantee. The loading improvement is much larger and consistent
across the separated per-run load ranges. No new recurring decode or render pass
was introduced. Remaining gameplay model preparation and host installation are
still visible costs; they were not replaced with feature/quality reductions.

Reproduce the separate final round with:

```sh
LOADING_BASELINE=artifacts/loading-performance/baseline-game LOADING_OUTPUT=artifacts/loading-performance-final python3 scripts/checks/check_loading_performance.py
```

### Reuse, cancellation and rejected trials

The 192 MiB wave/256 MiB VOX LRU limits account retained encoded identities and
decoded payloads; allocator/container overhead and other live resources are extra.
Decoded samples share Arc storage with current playback, so cache retention is not
a second decoded copy. Fresh cue libraries, entity bindings, RNG and soundscape
playback state remain per map. Exact resolved bytes plus loop/distance policy
protect game, loose-file and embedded-pak overrides.

A live four-background sequence (HL2→Episode One→HL2→Lost Coast) records 1,214 wave
hits, 1,441 VOX hits and no evictions, retaining about 317 MiB of accounted content.
A background→gameplay transition reuses 482 VOX words and 488 waves, retains all
785 gameplay waves and has no evictions. Its exploratory audio preparation is
214 ms; this run verifies reuse behavior and was not a controlled paired benchmark.
Five additional VOX entries across expansions are valid distinct content. A warm
test's initial assumption of completely identical word content failed; the recorded
counters and an independent fixture with alternate wave bytes verify correct
separation instead of masking those differences.

An initial 32 MiB VOX cache evicted 390 of 482 entries, defeating useful reuse.
Its package/report is retained as a rejected sizing trial; the final measured base
word working set is about 148 MiB including identities. The first paired harness
stopped before launch on a null CPU sample; the shared telemetry checker now treats
unavailable counters as unknown and has a regression test. Both rejected logs remain
in artifacts alongside accepted results.

Owned headless tests hold old late audio, start background/gameplay replacements,
verify cooperative cancellation before the new worker completes, check old scene
removal and real replacement installation. Unit tests verify owner tokens across
world copies, cancellation before adoption, channel/panic failures, ordered events,
budgeted eviction and exact content matches. A rapid return to a background whose
late audio was cancelled requires fresh loading, preventing permanent silent reuse.

Sky preparation was only 13–17 ms in the serial pilot and now overlaps materials.
Persistent CPU/GPU sky caching is not implemented; isolated sky upload benefit is
unmeasured. Final captures retain the pre-existing Lost Coast unsupported water
fallback, verified against the retained baseline. Native image/audio parity, audible
ordinary play, Windows GPU runtime and lower-core runtime are not tested.

Reproduce after retaining the instrumented prior package and building current:

```sh
LOADING_BASELINE=artifacts/loading-performance/baseline-game python3 scripts/checks/check_loading_performance.py
```

The harness defaults to three alternating pairs. LOADING_OUTPUT can select another
ignored artifact folder without overwriting a retained comparison. LOADING_RUNS
supports 1–9; source/package hashes, raw observations and environment flags are kept.

## SMG opacity repair: bounded timing smoke (2026-10-29)

The weapon gather retains opaque coverage when rejecting another weapon surface's motion,
using the current surface color for that rejected contribution. It adds arithmetic inside
existing taps; it adds no pass, attachment, texture fetch, tap count, worker or off-mode work.

Three alternating old/new packaged SMG runs at 1024x768, 4x AA, HDR None, Advanced,
uncapped headless Metal, after 120 warmup frames:

| Pair | Before mean ms | After mean ms | Before p95 upper bound ms | After p95 upper bound ms |
| --- | ---: | ---: | ---: | ---: |
| 1 | 8.839 | 8.966 | 12 | 12 |
| 2 | 10.571 | 9.815 | 24 | 18 |
| 3 | 10.788 | 9.480 | 27 | 12 |

Median means: 10.571 -> 9.480 ms. These are exploratory smoke measurements: compilation
was active during part of the batch, workloads are short, and resource/thermal controls
were not collected. They do not establish a speedup or sustained FPS guarantee. No
consistent extra frame-time cost is observed. Raw per-frame-window reports and the
rejected original shader control are retained in ignored artifacts.


## Final tier interpretation and native idle checkpoint (2026-10-27)

The owner split legacy Advanced into Advanced (retail camera + strong weapon animation)
and Ultra (adds dense world/camera and projectiles). Historical full-reconstruction series
labelled Advanced therefore describe today's Ultra. No existing save is promoted to Ultra.

| Current tier | Native idle median ms | FPS | p95 upper bound ms |
| --- | ---: | ---: | ---: |
| Enabled | 10.74 | 93.1 | 12 |
| Advanced | 12.86 | 77.8 | 14 |
| Ultra path measured before label split | 16.31 | 61.3 | 18 |

3456x2168, 4x AA, HDR None, uncapped completion-bounded headless M1 Pro/Metal. Three
alternating pairs per dataset, separately retained declared priming. Advanced's time guards
pass but two pairs flag pressure; Ultra's strict guards fail. These are provisional/cross-
batch observations, not interactive FPS guarantees or an isolated world-pass GPU timer.
Artifacts: advanced-only-native, region-native-still, tier-activation. Weapon raw reduction
processes about 24% of full texels in the idle probe; projection costs about 0.002 ms/call.

Supported direct drawing is automatic only on the measured M1 Pro/Metal adapter (on every
adapter since 2026-12-27), with a startup override. It cuts render buffer-write CPU
cost from several ms to about 0.02 ms. At 720p the earlier Ultra path improves about 58 to
110 FPS; CPU work/frame falls about 34% across batches. No watt/energy claim is made.
Both cooperative kernels retain correct GPU results but no Metal speedup; their code,
GPU comparator and timing are archived. Keep fragment reduction. Future work needs final
Ultra probes and matched-resource turns/swings; 120 FPS/native Ultra is not established.

## Uncapped main-depth baseline (2026-10-27)

The background profiler now runs with zero application-loop interval, keeping the two-GPU-
marker bound. Every run checks its reported interval, completed GPU work and script completion.
Ordinary replays retain their pacing; interactive FPS is not tested by these runs.

| Workload | Enabled median frame ms / FPS | Advanced median frame ms / FPS | Median p95 ms Enabled / Advanced |
| --- | ---: | ---: | ---: |
| Native 3456x2168, 4x AA, idle | 14.27 / 70.1 | 19.17 / 52.2 | 15 / 23 |
| Native, turning | 15.03 / 66.5 | 20.58 / 48.6 | 18 / 25 |
| Native, swinging | 14.28 / 70.0 | 21.49 / 46.5 | 15 / 30 |
| 1280x720, no AA, idle | 12.62 / 79.3 | 17.31 / 57.8 | 14 / 19 |
| 1920x1080, no AA, idle | 12.78 / 78.2 | 17.42 / 57.4 | 14 / 19 |

Thirty packaged runs total: three alternating pairs per row, middle order reversed. All native
turn pairs and all 720p pairs are resource-comparable. Native idle/swing and 1080p have some
memory-baseline/pressure flags, retained in their raw results. Every row fails the unchanged
performance budget; no optimisation is qualified. Native differs in AA and aspect ratio, so
these rows cannot isolate resolution bandwidth. The matching-aspect no-AA rows indicate a
substantial fixed cost. Earlier paced observations cannot be used as uncapped throughput.

In representative native/720p runs, render-phase buffer writes are 2.3-2.4 ms Enabled and
4.5-4.7 ms Advanced. These are CPU wall stage scopes, not direct GPU timers; scopes overlap.
Animation is about 2.5-2.7 ms per call, fixed simulation about 2.7-2.9 ms per call. These values
motivate testing supported direct drawing before adding more filter complexity. CPU work/frame
is tracked separately from maximum FPS; GPU busy-time/frame remains a system-wide proxy.
Power watts and joules/frame are null: local powermetrics requires privileged access, and
utilisation cannot establish energy. Future energy tests require matched FPS and power/thermal
conditions. Data: artifacts/blur-performance-regression/uncapped-main-depth-native,
uncapped-main-depth-720p-noaa and uncapped-main-depth-1080p-noaa. No interactive, Windows-runtime,
120 FPS or energy-efficiency success is claimed.


## Background frame pacing prevents an uncapped FPS claim (2026-10-27)

Source inspection finds main.rs configures every --background loop, including --profile,
with a 1/60 s ScheduleRunnerPlugin interval. GPU completion pacing does not remove that
application-loop interval. Existing measurements include this pacing: they show observed
regressions/resource use, but cannot establish maximum low-settings throughput or predict
120 FPS. No new uncapped or interactive run has verified the underlying work budget.
Before further optimisation qualification, provide an uncapped profiling-only loop, retain
ordinary replay pacing and the fixed two-marker GPU bound, then repeat matched measurements.
Earlier data stays archived with this interpretation; no frame-budget result is silently
rewritten as an uncapped GPU measurement.


## Main-depth follow-up: incomplete timing (2026-10-27)

Sampling main depth after drawing avoids its separate multisampled prepass export/copy.
Packaged world and weapon probes pass, but cost remains unqualified. A first native batch
overlaps another packaged replay and is interrupted, retaining its data. A second completes
three idle pairs: Enabled mean-frame median 19.43 ms (19.39-19.45), Advanced 20.26 ms
(20.11-20.30), median p95 24/24 ms. Both timing budgets pass. Two pairs are resource-comparable;
one has a material baseline-memory shift. The guard then detects a competing compiler and
stops before Advanced turns. No turning/swing qualification or direct-colour-versus-depth
speedup is established. Artifacts main-depth-repeated and main-depth-isolated remain separate,
including preflight evidence. Further timing requires an exclusive window; thresholds stand.

## Repeated direct-source experiment (2026-10-27; rejected for qualification)

Completed 18 packaged runs: three alternating Enabled/Advanced pairs for idle, continuous
turns and crowbar swings, reversing the middle pair. Apple M1 Pro / Metal, 16 GiB unified
memory, 3456x2168, 4x MSAA, HDR None, VSync off, completion-paced headless --profile.
The candidate reads resolved colour inputs directly and removes two native foreground
images/copies; weapon filtering math is retained. It is archived separately and unqualified.

| Scene | Enabled median mean (range), ms | Advanced median mean (range), ms | Median p95 Enabled / Advanced, ms | Resource comparability |
| --- | ---: | ---: | ---: | --- |
| Idle | 19.46 (18.27-23.61) | 30.76 (20.56-44.72) | 24 / 106 | All pairs flagged; builds and memory pressure |
| Turns | 18.01 (18.01-18.82) | 22.24 (22.06-22.37) | 23 / 27 | All pairs flagged; pressure/pageouts or baseline mismatch |
| Swing | 18.26 (18.23-18.30) | 23.60 (23.53-23.79) | 22 / 33 | Three comparable pairs; no quality flags |

The comparable swing pairs consistently fail the unchanged mean and p95 budgets. Their
Advanced/Enabled mean-frame ratios are 1.294, 1.303 and 1.286. Average host CPU busy is
43.2-45.7% Advanced versus 44.4-46.1% Enabled; GPU busy is 98.7-99.0% versus 73.8-74.5%.
Minimum available-memory estimates are 3.48-3.62 GiB versus 3.92-4.04 GiB, without measured
pressure/pageouts. This supports a GPU throughput bottleneck in this workload; precise
per-pass cost and causality remain unmeasured. It does not excuse the failed budget.

Swing output is 315-318 versus 409-411 Mpixel/s, or 22.0-22.1 versus 28.3-28.7 frames per
consumed game CPU-second. The system GPU-busy-time proxy is 319-322 versus 551-555 Mpixel/s
of GPU-busy time; it is not isolated GPU efficiency or available FLOPS. Dedicated VRAM and
GPU clocks remain unavailable. The loaded idle runs show positive CPU/frame-time associations
(r=0.60-0.75) and lower GPU occupancy during stalls; these small adjacent-window samples are
descriptive, not causal. All raw iterations, resource windows, correlations and ratios are
retained in artifacts/blur-performance-regression/direct-sources-repeated. No runs were
removed from the medians. No comparison here establishes interactive FPS or a copy-removal
speedup against the previous candidate. Visual qualification is recorded separately.

## Completion pacing changes measurement interpretation (2026-10-27)

Offscreen tests now keep at most two pending GPU completion markers during --profile.
The completion-paced swing reports about 2.23 GiB driver-managed memory, against 4.40 GiB
in the earlier unpaced resolved-world case; pressure flags disappear. This supports queue
growth as a contributor to memory pressure. The 23.14/25.44 ms frame figures are exploratory
and do not isolate pacing overhead or a rendering speedup. Interactive mode retains its
existing surface presentation and installs no new limiter.

Pre-pacing headless FPS is CPU-produced-frame cadence, not independent proof of completed
GPU throughput. New qualification requires observed completions and a maximum of two
pending markers, alongside the existing resource and frame-time checks. The baseline GPU
primer is excluded; stable moderate host inputs are compared instead of presuming full
idleness. Failed earlier flags/results remain in ignored evidence. Rendering candidates
are still unqualified; exact GPU-pass durations and isolated marker overhead are untested.

## Resource/output correlation batch (2026-10-27; not qualified)

Apple M1 Pro / Metal, 10 logical CPUs, 16 GiB unified memory, 3456x2168 / 4x MSAA. Driver
GPU utilisation is system-wide occupancy, not an isolated shader timer or available FLOPS.
All numbers below are observational. All pairs are rejected for optimisation qualification.

| Scene | Retail / experimental Advanced frame ms | Advanced / retail cost | Retail / Advanced GPU busy | Retail / Advanced min available memory |
| --- | ---: | ---: | ---: | ---: |
| Idle | 18.22 / 22.96 | 1.260 | 68.5 / 96.9% | 4.51 / 2.03 GiB |
| Turns | 18.25 / 27.97 | 1.533 | 81.9 / 94.9% | 4.50 / 1.96 GiB |
| Swing | 19.61 / 27.58 | 1.407 | 70.1 / 96.4% | 3.42 / 1.72 GiB |

Advanced runs show VM pressure/pageouts, and the swing pair includes competing build work.
In the idle pair, driver-reported in-use system memory averages about 1.69/4.45 GiB; these
are aggregate driver counters, not per-game VRAM or the renderer's exact allocation size.
Idle Advanced's available-memory/frame-time association has r=-0.85 over 15 windows. This
small autocorrelated sample does not establish cause: the renderer also changes resource
use itself. A later retail run records 21.29 ms / p95 49 ms with CPU busy 65.0% and competing
builds, compared with 18.22 ms / p95 22 ms / CPU busy 30.9% in the first run.

Sampler accounting observes 1.366 CPU-seconds across 17 active samples over a 16.758-second
retail window. This includes child commands and is not an isolated FPS-overhead measurement.
Raw samples, aligned windows, correlations and input/output ratios are retained in ignored
artifacts/blur-performance-regression/environment-loaded and environment-observer. Ratios
include pixels per second, frames per consumed game CPU-second and explicitly labelled
system GPU busy-time throughput proxies. Dedicated VRAM and precise GPU durations remain
unavailable; no causal normalisation is used to loosen the performance guard.

## Native-resolution Advanced regression: investigation open (2026-10-27)

The owner's 3456x2168 / 4x MSAA case supersedes the earlier 1024x768/no-AA qualification
below. Copied f7369cd packages reproduce 40.45 ms idle / 110.94 ms turning. Direct a8a050b
crowbar fixtures give 19.23 ms idle / 19.05 ms turning / 21.01 ms swinging. These earlier
fixtures are investigation evidence; they are not accepted timings for a final fix.

The native owned guard now records mean, p95/p99 upper bounds and maximum after 120 warm-up
frames, and includes the crowbar. Its thresholds are unchanged while investigating. A
quarter camera filter plus native object gather improves some scenes but still fails the
swing budget; no rendering optimisation is qualified or committed yet. Extra full-size
resolved-motion caches and an auxiliary single-sample camera fail the idle budget.

GPU durations returned by the encoder-boundary Metal timestamp probe are all zero, so
individual pass GPU times remain unavailable. Report CPU encoding and end-to-end frame
timing separately. Profile-only histogram collection adds one bounded update per measured
frame with no allocation; isolated overhead is not tested and no ordinary-play speedup is
claimed. See docs/validation.md for the opt-in guard and artifact evidence.

## Advanced world/projectile reconstruction (2026-10-27)

Packaged Metal / Apple M1 Pro, hl2/d1_trainstation_02, 1024x768, HDR None, MSAA off,
VSync off, muted background. Baseline a8a050b and final implementation use identical
900-tick fixtures: fixed plaza view, or repeated yaw sweeps of +/-70 degrees. Three
alternating pairs per scene, reversed order in the middle pair. All 12 scripts finish;
555-572 frames are measured after 120 warm-up frames over 10.900-11.076 seconds each.
No overlapping builds, game captures or image analysis in this final batch.

| View | Prior Advanced mean | Current Advanced mean | Prior range | Current range |
| --- | ---: | ---: | ---: | ---: |
| Still | 19.694 ms | 19.638 ms | 19.639-19.758 ms | 19.570-19.680 ms |
| Repeated turns | 19.510 ms | 19.258 ms | 19.465-19.550 ms | 19.225-19.309 ms |

No frame-time regression in this scene; the observed reductions do not establish a general
speedup, native equivalence or FPS guarantee. The new world prepass can also reduce main-pass
overdraw, so scene totals are not an isolated blur GPU cost. GPU timestamps are unavailable.
CPU encoding spans for still/turn (ms): prepass 0.17848/0.20674, 4x reduction
0.000501/0.000416, 32-pixel reduction 0.000330/0.000336, dilation 0.000377/0.000302,
world composite 0.000386/0.000350. These exclude GPU execution and color-copy cost.

Advanced adds world motion/depth prepasses and shares three reduced motion passes plus a
composite with the weapon backend. The world owns one full-size color copy and three small
fields (1/4, 1/32, 1/32 resolution); it skips the weapon background snapshot. Textures,
bind groups and pipelines are reused; there is no steady-frame allocation or asset access.
Camera-only regions avoid dynamic-object gathers; static regions return immediately.
World gathers use dense odd 17-257 taps, 1.25-frame exposure and 12% UV reach. Disabled/retail
Enabled do not add world prepass/reconstruction work; weapon taps remain 17-97.

The exploratory timing-summary.json batch overlapped architecture/fmt work and predates the
sky/history fixes; it is rejected for final timing claims. Accepted evidence:
artifacts/advanced-world-blur/benchmark-final.py, timing-final-summary.json,
timing-final-aggregate.json and final-*.json/log. Windows/Linux runtime and other scenes,
resolutions, frame rates or particle-heavy cases are not tested.


## Advanced surface-motion fix (2026-10-27)

Packaged Metal / Apple M1 Pro, 1024x768, HDR None, MSAA off, VSync off, muted background
hl2/d1_trainstation_02. Identical executable with original/fixed shader; fixed camera,
pistol/SMG/crowbar firing and switches, 1,100-tick fixture, 2,000-frame cap. Three isolated
runs per version, alternating and reversing the middle pair. Each measures 766-777 frames
after 120 warm-up frames over 13.959-14.157 seconds; all scripts finish.

| Shader | Mean frame | Range |
| --- | ---: | ---: |
| Original | 18.215 ms | 18.206-18.223 ms |
| Fixed | 18.213 ms | 18.181-18.238 ms |

Difference -0.002 ms, with overlapping ranges. No regression measured in this scene; this
is not a general speedup or FPS guarantee. CPU encoding spans (original/fixed ms): 4x
reduction 0.000676/0.000692, 32-pixel reduction 0.000332/0.000342, dilation
0.000369/0.000378, reconstruction 0.000265/0.000289. These measure encoding, not GPU execution;
GPU timestamps are unavailable. No extra passes, textures, buffers or off-mode work.
Gathers now use odd 17-97 taps instead of 16-96 so a center tap exists. Slow covered pixels
no longer inherit unrelated long rays, and onset blends over 1-3 pixels. Exposure/reach
remain 1.25 frames/12%. Evidence: artifacts/advanced-blur-flicker/timing-summary.json and
performance-summary.json, scripts and per-run logs/reports. Timing runs were separate from captures, image analysis and builds; no overlapping
capture/build timing round is included.

## Retail quick-info size and horizontal centering (2026-10-27)

Before/after/after/before packaged runs on Metal / Apple M1 Pro, default settings,
1280x720 d1_trainstation_02 HUD fixture, background/muted, profiling enabled.
No concurrent builds, replays or image analysis; only brief documentation writes.
120 warm-up frames, 148-151 measured frames per run. Mean frame times:
18.9647 ms before (range 18.6965-19.2329), 19.0175 ms after (18.7215-19.3136).
HUD CPU means: 0.08457 -> 0.07553 ms. The ranges overlap; +0.0528 ms overall
cannot establish a causal regression, and the lower HUD mean is not a speed claim.

The change preserves quad counts and arc spacing. Glyph bounds stay cached; no
new render pass, per-frame allocation or file access is introduced. Font-profile
selection parses the already-read scheme once more during load, never in a frame
system. Reproduce with artifacts/quickinfo-horizontal/benchmark.py; paired reports,
packages and timing-summary.json are retained. This bounded replay does not establish
sustained FPS or exact native renderer performance.

## Quick-info symbol placement (2026-10-27)

Metal / Apple M1 Pro, packaged before/after builds, default settings, 1280x720,
controlled d1_trainstation_02 HUD replay, profiling enabled, background and muted.
The final reverse-order pair measured 18.65495 ms/frame before and 18.66357 ms/frame
after (+0.00862 ms); HUD CPU means were 0.07757 and 0.07479 ms. Each run used
120 warm-up frames and 152/154 measured frames. This short pair does not establish
a speedup or isolate a causal cost; no material regression is evident in this sample.

An earlier pair overlapped documentation/architecture checks and is retained in
the aggregate report, excluded from the comparison above. The change queries
cached glyph geometry, adds no render pass or frame file access and does not
change glyph sizes or counts. Exact native rasterization and sustained FPS
are not established. Reproduce using artifacts/quickinfo-layout/benchmark.py;
individual reports, timing-summary.json and prior/final package copies are retained.

## Background-loading wait policy (2026-10-27)

Packages 6019af3 (prior) and fa4a000 (wait gate), Metal on Apple M1 Pro, default
settings, 1024x768 hl2/background01 with chapter browser open. Three isolated pairs
ordered prior/current, current/prior, prior/current. No concurrent builds, replays,
windowed test or image analysis. The benchmark waits for all validation processes
to finish. Same perf-browser.json fixture, host tick 1100, 2000-frame safety cap,
120 warm-up frames, 751–759 measured frames/run (about 14 seconds after warm-up).
All six runs complete in NewGame; the current package reports menu.visible=true.

| Package | Mean frame | Run range | HUD/UI CPU mean |
| --- | ---: | ---: | ---: |
| Prior | 18.693 ms | 18.672–18.709 ms | 0.1550 ms |
| Wait gate | 18.743 ms | 18.705–18.773 ms | 0.1581 ms |

The ranges overlap slightly. The +0.051 ms frame / +0.0031 ms HUD means do not
isolate a causal cost or establish a speedup. The gate adds simple state checks,
no render pass, allocation or asset access. During the wait, it omits menu/title
and window painting. This is a steady-state cost check; worker-load input latency,
wait-state GPU cost and final physics/GPU installation stalls are not measured.
The policy makes users wait instead of claiming responsive controls under load.

Reproduce with artifacts/chapter-loading-gate/benchmark.py; retained package metadata,
individual timing reports/logs, timing-summary.json and timing-aggregate.json identify
all samples. The prior copy is the retained 6019af3 package. Other native platforms,
retail frame/input latency and sustained FPS guarantees remain not tested.

## Chapter/loading bug fixes (2026-10-27)

Prior package `7171e3f`, fixed production source/package `6019af3`, Metal on Apple
M1 Pro, 1024x768 default settings, live hl2/background01 with the browser open.
Three alternating pairs (prior/current, current/prior, prior/current), no concurrent
builds, replays or image analysis. Use the same perf-browser.json fixture as the
chapter benchmark: finish host tick 1100, 2000-frame safety cap, profiling enabled,
120 warm-up frames. All six scripts finish with NewGame mode and 728–757 measured
frames per run (about 14 seconds after warm-up).

| Package | Mean frame | Run range | HUD/UI CPU mean |
| --- | ---: | ---: | ---: |
| Prior | 18.947 ms | 18.692–19.404 ms | 0.1670 ms |
| Fixed | 18.878 ms | 18.698–19.079 ms | 0.1615 ms |

Ranges overlap; the 0.069 ms difference does not establish a speedup. No steady
browser-frame regression is measured in this scene. No new render pass is added.
The runtime loader no longer reconstructs an unused GameUI: chapter thumbnails,
menu resources and fonts stay owned by the existing console. That avoids redundant
worker work, but this steady-state benchmark does not isolate loading latency,
input latency, GPU time or peak installation stalls. Physics construction and GPU
resource installation still run on the main thread and can hitch. Zero-hitch
loading and sustained FPS guarantees remain not tested.

Reproduction and evidence: artifacts/chapter-bugs/finish_validation.py waits for
packaged checks/build completion, repeats the affected committed-package replays,
then runs the six isolated processes against retained package copies. It resets
only each copy's own config. timing-summary.json, timing-aggregate.json, individual
timing reports/logs, package-hashes.json and prior/current copies are retained there.

## Chapter browser (2026-10-27)

Packaged Metal on Apple M1 Pro, 1024x768, default settings, live hl2/background01.
Prior package: d7dbc5b; final source package: 7171e3f. Three runs per build/state,
ordered prior idle/current idle/current browser, reversed for the middle round.
No concurrent builds, replays or image analysis. Each scripted run finishes at
host tick 1100 with a 2000-frame safety cap, profiling enabled and no capture.
All reports confirm completion, the intended UI mode and at least 684 measured
frames after 120 warm-up frames (ranges 684–761; roughly 14 measured seconds).

| Package/state | Mean frame | HUD/UI CPU mean |
| --- | ---: | ---: |
| Prior, browser closed | 20.187 ms | 0.2786 ms |
| New, browser closed | 20.138 ms | 0.2748 ms |
| New, browser open | 18.703 ms | 0.1562 ms |

Closed-browser frame ranges overlap: prior 20.011–20.429 ms, new
19.912–20.486 ms. No closed-browser regression is measured in this scene; the
0.048 ms difference does not establish a speedup. Open-browser frames range
18.671–18.757 ms. Opening the window also fades the underlying menu and suppresses
its outlines, so this is a different UI workload, not an isolated widget cost or
proof that extra UI makes every scene faster. HUD CPU includes the whole HUD/UI
scope; its profiler warm-up/history window differs from the frame benchmark.
GPU-only widget time and sustained FPS guarantees are not established.

The browser adds no render pass. Cards, textures, layout values and ellipsized
labels are prepared once; input/drawing do no asset reads or card-list allocation.
Closed windows do no card rendering. The toolkit extraction also avoids cloning
an extra decoded-thumbnail catalog while preparing textures.

Reproduce from the matching package copies with:

```sh
python3 artifacts/chapter-menu/benchmark.py
```

The script runs muted/background copies with their own default config, alternates
all nine runs, and asserts completion/mode/sample count. Scripts perf-idle.json
and perf-browser.json, timing-summary.json, timing-aggregate-toolkit.json and all
nine reports/logs are retained in artifacts/chapter-menu. The earlier pre-toolkit
measurements are retained in before-toolkit and excluded from this table. Native
visual comparison and Windows/Linux runtime remain not tested.


## Stronger Advanced weapon silhouette blur (2026-10-26)

Packaged Metal / Apple M1 Pro, 1024x768, HDR None, MSAA off, VSync off, muted background
`hl2/d1_trainstation_02`. Baseline cbe521b and current package, fixed player view, repeated
crowbar swings every 40 ticks, 900-tick fixture and 2,000-frame cap. Three isolated runs
per build/mode, reversed order for the middle round. Accepted runs measure 552-559 frames
after 120 warm-up frames over 10.922-11.052 seconds; all scripts complete.

| Mode | Prior mean frame | Current mean frame | Prior range | Current range |
| --- | ---: | ---: | ---: | ---: |
| Enabled (retail) | 19.770 ms | 19.797 ms | 19.721-19.808 ms | 19.736-19.882 ms |
| Advanced | 19.744 ms | 19.751 ms | 19.691-19.786 ms | 19.729-19.791 ms |

Advanced differs by +0.008 ms; the unchanged retail control differs by +0.027 ms. Ranges
overlap and these scene totals do not isolate GPU cost or establish an FPS guarantee.
CPU encoding spans average 0.000554 ms (4x reduction), 0.000347 ms (32-pixel tile reduction),
0.000249 ms (tile dilation), and 0.000320 ms (reconstruction). They exclude colour copies
and the prepass; GPU timestamps are unavailable. These are command encoding timings, not
GPU execution times.

Compared with the old filter, Advanced adds one pre-weapon colour snapshot, depth coverage,
and three small motion-field passes. Two full-size colour textures and 1/4 plus two 1/32
resolution motion textures are cached. Tile dilation avoids a full-resolution neighbourhood
search. The adaptive gather runs 16-96 samples only in moving neighbourhoods; stationary
hand detail returns unchanged. No new resources/passes are owned by Disabled/retail Enabled
or absent visible GPU-skinned weapon views. No steady-frame CPU allocation, file access or
vertex-history copies are introduced. Warm-up frames skip snapshots/reconstruction.

The initial third round overlapped CPU image analysis and is retained as rejected-overlap-*
reports/logs. All four third-round runs were replaced, with no concurrent builds, replays
or image analysis. Accepted aggregate contains the original first two rounds and isolated
third-round replacements only. Evidence: artifacts/viewmodel-blur-strength/benchmark.py,
benchmark-third-round.py, timing-summary.json, timing-aggregate.json and individual logs.

## Motion blur Advanced / weapon animation (2026-10-26)

Packaged Metal, Apple M1 Pro, 1024x768, HDR None, MSAA off, VSync off, muted background
`hl2/d1_trainstation_02`. Fixed player view, crowbar attacks every 40 ticks from tick 100,
900-tick script, 2,000-frame safety cap. Preserved parent package: 553ad19; current package:
this checkpoint atop that parent. Three runs per build/mode, reversed order for the middle
round; no concurrent build/replay during timing. All scripts finish, measuring 595-609
frames after 120 warm-up frames, 11.035-11.228 measured seconds each.

| Mode | Prior mean frame | Current mean frame | Prior range | Current range |
| --- | ---: | ---: | ---: | ---: |
| Disabled | 18.444 ms | 18.509 ms | 18.386-18.526 ms | 18.428-18.590 ms |
| Enabled (retail) | 18.403 ms | 18.430 ms | 18.391-18.411 ms | 18.402-18.456 ms |
| Advanced | unavailable | 18.481 ms | unavailable | 18.408-18.546 ms |

Advanced averages +0.051 ms versus current Enabled, +0.078 ms versus prior Enabled.
Ranges overlap; the Disabled difference is itself +0.066 ms, so these scene means do not
isolate GPU cost or establish an FPS guarantee. The new reconstruction draw's recorded
CPU encoding span averages 0.000588 ms; it excludes the frame copy and prepass. GPU
timestamp values are unavailable in these reports, so the CPU span is not a GPU timing.

Advanced adds the weapon-only motion-vector prepass, one cached full-size frame copy,
and a seven-tap half-frame reconstruction (moving pixels only, capped at 4% UV distance).
No weapon prepass, scratch, bind group or draw exists in Disabled or retail Enabled, or
without a visible GPU-skinned weapon. No asset reads, CPU skinning or vertex-history
allocation are introduced per frame. History strings change only on weapon/time resets;
buffers/bind groups are cached. Nine material uniform buffers become one shared buffer,
which also avoids Metal's vertex-binding limit with previous-pose skinning.

Evidence: artifacts/viewmodel-motion-blur/benchmark.py, benchmark.input.json,
timing-summary.json, timing-aggregate.json and all fifteen timing reports/logs. Runtime
shader diagnostic/capture checks and Windows/Linux limitations: docs/validation.md.

## Options platform filtering and development hints (2026-10-26)

Packaged Metal, Apple M1 Pro, 1024x768, default settings, live `hl2/background01` menu,
Mouse tab. Baseline is `2ca7c3d`; new package is this Options checkpoint atop it. Three
runs per build/state, alternating with reversed order for the middle pair, with no concurrent
builds or replays. Pointer idle outside the dialog versus hovering Aim-Assist: prior orange
help alone, new orange help plus cyan status. Platform-hidden controls also change the UI
workload. These numbers do not isolate a single cause or establish an FPS guarantee.

| State | Prior mean frame | New mean frame | Prior HUD CPU | New HUD CPU |
| --- | ---: | ---: | ---: | ---: |
| Idle | 25.145 ms | 22.351 ms | 0.3783 ms | 0.3300 ms |
| Hint hover | 25.496 ms | 25.032 ms | 0.3988 ms | 0.3919 ms |

Frame ranges: idle prior 24.007-27.250 / new 22.083-22.515 ms; hover prior 25.232-25.805 /
new 24.950-25.119 ms. No frame regression was measured in this scene. The first idle baseline
is noticeably slower; the lower new means do not prove a general speedup. The HUD column
is the existing `cpu_stages.hud` mean, including the whole HUD/UI preparation; its profiler
warm-up/history window differs from the frame benchmark. It is not an isolated hint CPU slice.

Scripts finish at tick 900 idle / 1,500 hover with a 2,000-frame safety cap. All accepted
reports confirm completion, Mouse tab and at least 300 measured frames after 120 warm-up
frames: idle 341-466 (9.29-10.49 measured seconds), hover 725-768 (18.29-19.29 seconds).
The first hover control still used the shorter 900-tick script while the hover window was
being extended. Its report/log is retained as `rejected-short-hover.*`; a matching 1,500-tick
control replaces it in the accepted aggregate. No short control is mixed into the hover mean.

No new render pass or asset-loading path. Development text and wrapping are prepared on
hover changes and reused while hovering the same control. Typed status lookup is constant
policy; platform filtering and settings binding normalization add no heap allocation.
Markers add one small quad per unfinished control, only while Options is drawn.

Evidence: `artifacts/options-status/timing-summary.json`, `timing-aggregate.json`, each
`timing-*.json`/log and retained package metadata. Reproduce with
`python3 artifacts/options-status/benchmark.py` (own package copies, muted, default settings).
Windows/Linux runtime and different UI sizes/scenes are **not tested**.

## Flashlight lifecycle (2026-10-26)

Packaged Metal, Apple M1 Pro, canal fixture view, 1920x1080, HDR None, Medium shadows.
Control is the lamp-fixed package (`70732bc` behavior); new package includes the reviewed
availability/lifetime implementation. Three runs per build per off/on state, alternating
and reversing order for the middle pair. No concurrent builds/replays. Tick 900 with a
2,000-frame safety cap; every report confirms script completion and the expected light
state. After 120 warm-up frames, runs measure 549-559 frames over about 10.88-11.09 seconds.

| State | Prior mean frame | New mean frame | Prior range | New range |
| --- | ---: | ---: | ---: | ---: |
| Off | 19.891 ms | 19.875 ms | 19.823-19.946 ms | 19.802-19.915 ms |
| On | 19.861 ms | 19.920 ms | 19.828-19.893 ms | 19.810-19.990 ms |

Ranges overlap; these results do not isolate a speedup or establish an FPS guarantee.
No new render pass/light, frame asset access or normal-frame allocation is introduced.
Permission requests allocate only when authored inputs arrive; their vector is retained.
The old per-frame game-name String allocation is removed. This measures total frame time,
not a separately instrumented controller CPU slice. Evidence: `artifacts/lighting-bugs/
lifecycle-timing-summary.json`, `lifecycle-aggregate.json`, per-run reports/logs and
`lifecycle-timings.py`. The script checks at least 300 measured frames and expected light
state. Reproduce from the retained packages with `python3 artifacts/lighting-bugs/lifecycle-timings.py`.

## Fluorescent self-illumination (2026-10-26)

Packaged Metal, Apple M1 Pro, 1920x1080 HDR None, canal fixture camera recorded in
`test-inputs/bevy-canals-lamp.json`. Prior package `e3713d0`, corrected shader atop
`02e6546`. Three alternating runs per package, no concurrent builds/replays; tick 900,
2,000-frame safety cap, completed scripts. Each measured 561-607 frames after 120 warm-up
frames (11.10-11.21 seconds). Prior/new means: **18.875/18.921 ms** (+0.045 ms).
Pairs: 18.420/18.473, 18.485/18.511, 19.721/19.778 ms. The third pair slowed in both
packages; this does not isolate GPU shader cost or establish an FPS guarantee.

No CPU loop, allocation, file read, light or render pass was added. The change preserves
unlit emissive albedo before baked modulation and uses it only in the selfillum branch.
Evidence: `artifacts/lighting-bugs/lamp-summary.json`, each package's `*-timing-*.json`
and logs. Reproduce each package three alternating times with `--background --no-setup
--mute --map d1_canals_01 --width 1920 --height 1080 --frames 2000 --movement-script
artifacts/lighting-bugs/lamp-benchmark.json --report artifacts/lighting-bugs/reproduce.json`.

## Flashlight on the weapon (2026-10-25)

Packaged Metal, Apple M1 Pro, `d1_trainstation_02`, 1920x1080, HDR Full, Medium shadows.
Clear close-wall view: eye -4324 -224 64, yaw 180, pitch 0; pistol selected at tick 20.
Baseline: `cdaf4be`; new package: this continuation atop it. Three alternating runs per
build/state, with rotated order, no concurrent builds or other agent replays. Scripts end
at tick 900 (13.5 simulated seconds), with a 2,000-frame safety cap. Each report confirms
completion and at least 300 measured frames. Actual reports contain 559-574 measured
frames after 120 warm-up frames (679-694 total), about 10.9-11.1 measured seconds per run.

| State | Prior mean frame | New mean frame | Prior model-light CPU | New model-light CPU |
| --- | ---: | ---: | ---: | ---: |
| Flashlight off | 19.484 ms | 19.490 ms | 0.02638 ms | 0.02710 ms |
| Flashlight on | 19.525 ms | 19.328 ms | 0.02726 ms | 0.02864 ms |

Frame ranges: off prior 19.463-19.497 / new 19.388-19.576 ms; on prior 19.491-19.575 /
new 19.190-19.435 ms. No frame regression was measured in this view. The lower new on
mean does not isolate a speedup or GPU cost. Model-light presentation adds about
0.0007 ms off and 0.0014 ms on. No extra light, render pass or shadow map was added;
the beam matrix is computed once per frame when lit, and changed uniforms are published
only to viewmodel materials. Off/dark returns disabled data without projection work.
No frame allocations, asset reads or font work were added. These results do not establish
a general FPS guarantee, costs for every weapon/view, or native timing parity.

Evidence: `artifacts/flashlight-viewmodel/timing-summary.json`,
`perf-{baseline,current}-{off,on}-{1,2,3}.json` and their logs; `benchmark.py` records the
rotated launch order and fails below 300 measured frames. Reproduce one launch from the
retained copy and its timing script (reset the copy's saved settings to the values above):

```sh
artifacts/flashlight-viewmodel/current/hl2-bevy --background --no-setup --mute --map d1_trainstation_02 --width 1920 --height 1080 --frames 2000 --profile --movement-script artifacts/flashlight-viewmodel/perf-on.json --report artifacts/flashlight-viewmodel/reproduce.json
```

Repeat off/on three times per package using `perf-off.json` for off. Capture fixtures pause
at tick 120 and are not timing substitutes. Earlier High and power-HUD descriptions below
have been corrected: their 600-frame cap was not reached because the script ended sooner.
Their numbers remain recorded with the actual short-window limitation.

## High flashlight depth shadows (2026-10-25)

Packaged Metal on Apple M1 Pro, `d1_trainstation_02`, 1920x1080, HDR Full,
a 600-frame safety cap, profiling on. Prior package: `f0d6945` (High still had no flashlight depth
map); new package: this continuation's constant-tap filter. Three runs per state,
without concurrent builds/replays. Cameras: plaza eye -3104 -2018 200, yaw 12, pitch -10;
citizen queue eye -4040 -2460 136, yaw 90, pitch -8. The queue capture visibly contains
three ordinary citizen NPCs. Scripts grant the suit/toggle the light at tick 1, finish
at tick 240 and end the launch early. These runs do not reach 600 frames.

| View and state | Mean frame | Median | Run range |
| --- | ---: | ---: | ---: |
| Plaza, prior High (no depth) | 20.044 ms | 19.943 ms | 19.066-21.124 ms |
| Plaza, new Medium | 20.600 ms | 20.758 ms | 20.274-20.768 ms |
| Plaza, new High | 21.979 ms | 22.052 ms | 21.377-22.507 ms |
| Three citizens, prior High (no depth) | 17.525 ms | 17.456 ms | 17.070-18.049 ms |
| Three citizens, new Medium | 17.576 ms | 17.266 ms | 17.135-18.326 ms |
| Three citizens, new High | 21.359 ms | 20.205 ms | 19.821-24.050 ms |

Correction recorded in the viewmodel continuation: these are short script-limited windows,
not 600-frame measurements. The nine `opt-plaza-*` reports contain 126-179 total frames
and only 6-59 measured frames after the 120-frame warm-up. Retain the numbers as observed,
noisy evidence; they need longer runs before precise cost attribution.

High minus Medium adds about 1.38 ms in the plaza and 3.78 ms mean in the citizen
view (2.94 ms by medians). The citizen High result includes a 24.05 ms outlier. These
are total frame costs of the requested depth pass and filter, not isolated GPU timings
or FPS guarantees. The plaza's shared lit path is 0.56 ms above the prior mean, within
the prior run range; that difference has not been isolated. In the citizen view the
Medium/prior means differ by 0.05 ms.

A later paired flashlight-off plaza set has prior/new medians 19.422/19.286 ms,
means 21.171/19.310 ms and ranges 19.289-24.803 / 19.185-19.458 ms. The prior set has a
large outlier; it does not demonstrate a speedup. No off regression was measured in these
runs. Off, Low/Medium and zero-brightness battery flicker create no depth pass. The final
battery-flicker guard was added after these timed runs; its normal lit-beam path is
unchanged and the packaged image checks were repeated afterward.

Cost controls: only High/lit enables the 1024-square map; cookie-zero, far-faded and
back-facing fragments skip its eight comparison samples. Existing Bevy visibility,
GPU skinning and opaque draws are reused; alpha-tested casters sample alpha in the
custom depth fragment. Inspection established that Bevy already omits the opaque fragment
stage, so a redundant override was removed. Moving the Poisson table to shader constants
preserved decoded capture pixels (fence identical, actor max one level); no measurable
speedup is claimed. A single depth-only control (maps rendered, filter bypassed) was too
noisy to isolate filter cost. Render-graph wall times include waits; GPU timestamps were
unavailable, so those times are not attributed to the shadow pass. Further batching or
filter tradeoffs need new evidence and fidelity review; no extra batching mode was enabled.

Evidence in `artifacts/flashlight-shadows`: `timing-summary.json`,
`perf-baseline-plaza-high-*`, `opt-plaza-{medium,high}-*`,
`final-crowd-{baseline-high,optimized-medium,optimized-high}-*`,
`final-plaza-{baseline,optimized}-off-*` reports and logs. Earlier `citizens`-named runs
showed mostly cops/benches; they are retained as a supplemental view, excluded from the
citizen table. Initial mismatched-resolution/HDR captures and two wall-facing fence views
are rejected, as recorded in STATUS and validation. No native timing comparison or
Windows runtime measurement was performed.

Reproduce a timed High run from the disposable package and its retained timing script:

```sh
artifacts/flashlight-shadows/optimized/hl2-bevy --background --no-setup --mute --map d1_trainstation_02 --width 1920 --height 1080 --frames 600 --profile --movement-script artifacts/flashlight-shadows/perf-crowd-high.json --report artifacts/flashlight-shadows/reproduce.json
```

Reset the copy's saved video settings to 1920x1080, HDR Full before each run; repeat
High/Medium three times using `perf-crowd-medium.json` for Medium. Use
`perf-plaza-{high,medium,off}.json` for the plaza. Public capture fixtures pause at tick
120 and are not timing substitutes. The optimized copy retains the timed package; the
final package adds only the zero-brightness gate described above.

## Flashlight power HUD (2026-10-25)

Packaged Metal, Apple M1 Pro, `d1_trainstation_02` spawn corridor, eye -4304 -224 64,
yaw -90, pitch -10, 1920x1080, a 600-frame safety cap, profiling on. Three alternating flashlight-off
and flashlight-on runs of each build, without a build or another replay running alongside.
Baseline package: `822e5f8`; new package: power HUD changes atop that revision. Copies use
the same saved settings; timing scripts give the suit and toggle the flashlight at tick 1,
then finish at tick 240, which ends the launch before its frame cap.

| State | Prior mean frame | New mean frame | Prior HUD CPU | New HUD CPU |
| --- | ---: | ---: | ---: | ---: |
| Off / fully recharged | 18.330 ms | 18.243 ms | 0.0365 ms | 0.0390 ms |
| On / auxiliary panel visible | 18.509 ms | 18.672 ms | 0.0383 ms | 0.0566 ms |

These power-HUD runs contain 182-189 total frames and 62-69 measured frames after warm-up;
the earlier 600-frame wording described a cap that was not reached.

The active HUD adds about 0.018 ms CPU to the prior on case, emitting 55 HUD quads instead
of 20. Off emits the same 20 quads. New on runs are 19.147, 18.470 and 18.399 ms, versus
18.536, 18.544 and 18.446 ms before. Frame time is noisy; the mean increase does not isolate
the GPU cost of this small panel or establish an FPS guarantee. No render pass was added.
Labels/icons are prepared on the map worker; drawing uses retained glyph quads.

Evidence: `artifacts/power-hud/timing-summary.json`, `base_bounded_{off,on}_{1,2,3}.json`,
`current_{off,on}_{1,2,3}.json` and their logs. With the completed 240-tick evidence script,
run the packaged copy as follows (substitute `off` for the other state):

```sh
artifacts/power-hud/current/hl2-bevy --background --no-setup --mute --map d1_trainstation_02 --width 1920 --height 1080 --frames 600 --profile --movement-script artifacts/power-hud/bounded_script_on.json --report artifacts/power-hud/reproduce.json
```

Those scripts preserve the camera above and exit when the script finishes, without pausing. Repeat off/on three
times per build. The replay fixtures also validate the HUD but pause for their final capture,
so they are not substitutes for the timing scripts.
Rejected sandbox launches could not access Metal. The first GPU launch rejected a 900-tick
script before completion at 600 frames; none of those rejected runs enter the table.


2026-10-08 owner-report milestone: prepared frame textures are shared and frame updates perform no asset I/O. Encoded/decoded budgets are bounded. Performance impact and FPS on the new material path are **not tested**; capture bursts verify visibility stability, not throughput. Existing measurements below retain their original scope.

Performance is a current limitation, not a completed migration milestone. The user reported about22 FPS versus about60 in the retained build. A local packaged station02 spawn run reproduced about30 FPS at1920x1080 on the RTX3070/Vulkan adapter. The hosts use different texture mip limits (Bevy2048, retained512); neither a matched native benchmark nor144 FPS is established.

Optional `--profile` measures bounded CPU scopes after the first30 calls. It does not measure GPU execution or the entire render-thread cost. The same600-frame default-VSync scene before/after changed-collider query refresh and sampled reports measured:

| CPU scope | Before mean ms | After mean ms |
| --- | ---: | ---: |
| Fixed simulation, per15ms tick | 4.02 | 2.61 |
| Full diagnostics, per presentation | 1.39 | 0.022 |
| CPU mesh animation, per presentation | 5.79 | 5.75 |

Frame rate remained about30.2 versus30.6 FPS. A subsequent constant-pose upload fix plus `--uncapped` measured about35.1 FPS with animation4.63ms. This last run also changes presentation mode and is not an isolated FPS comparison for that fix. The remaining render/animation cost needs investigation. Do not infer a144 FPS ceiling or promise that this build reaches it.

Physics previously rebuilt the query tree twice every fixed step and marked unchanged poses as moved. It now incrementally refreshes actual changes;400 swept collision comparisons match full rebuilds across moves, rotations and visibility changes. Animated surfaces share rig samples, and constant poses no longer dirty/upload their meshes every frame. Full diagnostic snapshots were sampled every 60 frames; since 2026-11-21 they are built only on the first frame and for capture requests, scripted/bounded completion and UI quit (the periodic snapshot was a 4-12 ms hitch every 60 frames in all play).

Reproduce with `launch-bevy.cmd --width 1920 --height 1080 --frames 600 --profile --report artifacts/performance.json`. Add `--uncapped` to request no-VSync presentation. Capture/JSON writes occur after shutdown. Current priorities are GPU upload/render-stage measurements, visible/PVS animation workload and a verified GPU skinning path. Preserve animation/eye/collision behavior when optimizing; do not lower fidelity silently to improve a benchmark.

## GPU skinning follow-up

The packaged binary uses Cargo's **release** profile. Development dependencies already have optimization overrides; changing those overrides does not change the release executable. The regression was reproduced in release mode.

Source still samples the same engine-independent animation clips. The Bevy adapter now sends joints and inverse bind poses to Bevy's GPU skinning pipeline instead of replacing each mesh's vertex positions every frame. Bone matrices include the Source-to-Bevy basis and model scale; weights preserve the CPU adapter's normalization and bind fallback. Surfaces of one actor share a skeleton. Models beyond Bevy's 256-joint budget retain CPU skinning. Eye UVs use the same sampled pose, and dynamically transformed joint bounds conservatively enclose animated vertices for frustum culling. Unchanged entity transforms are no longer marked dirty each frame.

`--cpu-skinning` selects the previous CPU path for controlled comparisons. `--profile` now records render-stage CPU wall times and Bevy's GPU/pass diagnostics; profiling adds timing fences and GPU queries, and per-pass GPU aggregates combine views with the same diagnostic name. They are not a complete GPU-frame measurement. The HUD report includes an average after 120 warm-up frames alongside its rolling one-second FPS.

The first controlled GPU run reached roughly 68 FPS uncapped at 1920x1080, versus roughly 35 with CPU skinning. CPU animation was about 0.25 ms and asset preparation about 0.56 ms, versus 4.77 and 11.60 ms. A subsequent matched-package 900-frame run averages 35.05 FPS with CPU skinning and 66.85 FPS with GPU skinning after 120 warm-up frames. See validation for scope and limitations. This is a substantial improvement, not verification of 144 FPS or Source performance parity.

Two controlled station01 close-ups compare Barney's monitor and player LOOKAT interests on both paths. Eye targets/projections agree exactly in reports, and the actor image region differs by less than 0.006 mean channel values on the 0-255 scale. Dynamic physics props elsewhere can differ between independent runs; whole-image identity is not claimed. This validates the migrated presentation against the previous Rust adapter, not the original engine's complete animation behavior.

## BSP PVS follow-up

Debug compilation was not the cause of this regression: the packaged executable is release-built, and development dependencies already have optimization overrides. Profiling instead showed substantial work preparing and binding geometry outside the current room. BSP PVS rejection now supplements Bevy's frustum culling. It uses a validated cached tree, padded current bounds, cached cluster rows and the union of active player/monitor cameras. It never suspends gameplay simulation or bases animation decisions on the previous frame's visibility.

Matched-package 900-frame uncapped/profiled station02 spawn runs at1920x1080, with120 warm-up frames, give:

| Measurement | PVS disabled | PVS enabled |
| --- | ---: | ---: |
| Average FPS | 66.69 | 156.94 |
| Average frame, ms | 14.995 | 6.372 |
| Render preparation CPU, ms | 5.857 | 1.518 |
| Render graph CPU wall interval, ms | 7.392 | 3.318 |
| Source visibility CPU, ms | 0.009 | 0.032 |

PVS rejects824 of886 tagged draws at this position. An inspected spawn comparison is pixel-identical.798 bounds checks were reusable at the final sample; the initial implementation retraversed every bound and cost about0.96ms per frame. The loaded mesh/material counts stay fixed across900 frames; they are not visible draw counts. Finer render preparation timers identify phase-buffer writes and bind-group preparation as major costs reduced by rejection.

Reproduce with `launch-bevy.cmd --width 1920 --height 1080 --frames 900 --uncapped --profile --report artifacts/pvs-on.json`; add `--no-pvs` for the reference run. Do not compile or run another host concurrently with a benchmark. The camera is stationary but autonomous scene time advances: faster runs cover fewer simulation seconds. These are room-specific measurements with profiling overhead, not a matched native campaign benchmark or proof of sustained144 FPS. Area portals/occluders, Source LODs and spatial partitioning of broad material batches still need work.

## Shared material handles

The map adapter now reuses a material handle for the same authored material and lightmap pair. Owner transforms, skeletons and eye UVs remain independent. Current implemented monitor proxies depend on the authored definition and shared scene clock; each shared handle is evaluated once, and unchanged proxy values no longer dirty the GPU asset. Future entity-specific material inputs will require separate handles or copy-on-write.

Station02 material assets fall from921 to743 with all921 draw meshes retained. Station01 uses695 material assets for1109 meshes. The reported material count now counts unique map material handles; it is not a visible draw or texture count. The station02 spawn image and Breen feed are pixel-identical to preceding captures. A matching Barney player-interest image crop is also exact, with unchanged per-actor eye origins/targets/projections. Global eye reports include the intervening Kleiner idle fix, so they are not claimed identical to pre-activity reports.

A sequential900-frame1080p uncapped/profiled spawn run averages174.72FPS/5.723ms after120 warm-up frames, compared with154.96FPS/6.453ms in the preceding activity package. Asset preparation averages0.159ms versus0.541ms; render preparation1.476ms versus1.521ms. This is an observed package comparison in one room, with autonomous scene time and normal run-to-run variation, not a whole-campaign144FPS guarantee. No simulation, texture resolution, model geometry or gaze updates were disabled.

## Optional spatial batches

`--world-partition` groups whole opaque/cutout world triangles into1024-unit cells during map setup. It preserves vertex attributes and winding, retains actual bounds for triangles spanning cells, and leaves entity, sky and translucent batches unchanged. Invalid data or more than64 cells falls back to the original batch. It is disabled by default pending broader benchmarks.

Station02 retains324429 triangles and743 materials, while loaded draw meshes rise921→1670. In the inspected plaza, union-of-view candidates fall69425→32011 triangles; its image is pixel-identical. These are candidates after PVS/frustum/layer checks, excluding sky/viewmodels, not GPU draw-call or fragment counts. Preliminary sequential900-frame1080p profiles measured159.74→165.91FPS at spawn and125.65→127.01FPS in the plaza; normal run variation and different autonomous scene durations prevent a robust general speed claim. A later frozen-scene diagnostic intentionally ends before its script completes and returns an incomplete-script error; it is excluded from these comparisons.

An initial hall camera intersected a pillar and was rejected as visibility evidence. Area portals, occluders, native LODs and campaign-wide culling validation remain unfinished.


## Bounded performance research: fixed-duration indoor sensitivity (2026-11-11)

An isolated release package at `2208bcb618adfd3072ea5fd00553babdcb9a7866` (SHA256
`51cf256188b5e0446165cc2dc55ad90729768143683151f9c4e5182c41895fc5`) ran on M1 Pro / Metal,
10 logical CPUs / 16 GiB, advanced-options/debug-tools plugins. Station02 indoor spawn,
fixed script ending tick 600, muted headless, uncapped/profiled, no capture while timing;
1920x1080, FOV75, HDR Full, High details/shadows, no AA, trilinear, motion blur/color correction
on. Three interleaved rounds: median of mean frame times, baseline 5.811 ms (5.751–5.879),
720p 5.781 (5.735–5.982), no-PVS 7.736 (7.674–7.784), partition 5.775 (5.773–5.811), CPU
skinning 12.568 (12.476–12.640), Low 5.680 (5.650–5.796). Baseline p95 bucket upper bounds
10/9/9 ms, p99 13/11/11; exact p50 is unavailable. Full trial and tail table:
[performance-research.md](performance-research.md).

All 18 valid runs exited 0, reached tick 600 and completed; two invalid-Low config attempts
remain rejected. Existing PVS/GPU skinning reduce median frame time substantially versus their
disabled/fallback controls; this is no new runtime optimization. Partition cuts candidate
triangles 52,768 to 7,257 but barely changes frame time; 720p and partition differences are within
variation. Low changes quality and overlaps baseline variation. CPU candidates are not GPU draws.
The untimed 1080p capture shows the indoor stairwell, not the crowd/plaza.

The 120-frame warmup covers different simulation intervals at different throughput. CPU scope
windows include setup and overlap; graph CPU wall intervals are not GPU timestamps. Existing
compression/about 640 MiB swap qualify timings; full GPU/power/thermal counters are unavailable.
The package omits four newer upstream-main commits, including flight/sight query improvements.
Windows RTX 3070 matched reproduction, live presentation, local crowds, native settings and general FPS
improvements are **not tested**. No source/build modification or installed-game write occurred.

Evidence and reproduction: `artifacts/performance-research-2026-11-11/summary.json`,
`measurements.json`, per-run reports/logs/configs, `baseline-visual.png`, environment snapshots;
`python3 artifacts/performance-research-2026-11-11/benchmark.py` from the repository root.


### Correction: original performance observation hardware (2026-11-11)

Subsequent direct clarification of the original observation identifies RTX 3070, not the
previously supplied RTX 5070: native station02 plaza with many colliding/sparking manhacks
read 276 FPS, while the rewrite reportedly averaged barely 60 FPS and less with many manhacks.
The observer reports a 16-thread CPU at 4 GHz and 64 GB RAM at 3200; exact CPU model, resolution,
quality, view, actor count and timing method are not established. The earlier RTX 5070 account
is conflicting/provisional. The historical Windows profile remains a separate instrumented
session; none of the fresh Mac measurements changed. A separate contemporaneous observation
reports M1 Pro / maximum graphics / 3456x2168 / idle plaza 65–80 FPS at `2208bcb`, not the controlled
1080p indoor headless workload. No new runtime test or speedup follows from this correction.


## Implemented effect/glow experiments: no established frame gain (2026-11-11)

M1 Pro / Metal, 10 logical CPUs / 16 GiB, identical explicit High/HDR Full/no-AA settings and plugins,
three paired rounds over five fixed 600-tick cases (30 launches), no capture/competing build during
timing. Baseline 2208bcb SHA256 51cf256188b5e0446165cc2dc55ad90729768143683151f9c4e5182c41895fc5;
candidate a22f6a0 plus source-manifest runtime edits, SHA256
51002f989e04e2f8d72dc96bfa0fc55d1ce1c38ce17b7f776b7939f310cd07ab. Shader hashes match.

Median frame ms before→after:quiet 5.5359→5.5493; frozenfire5.9949→5.9566; animated fire7.4000→7.3968;
crowd 1080p13.5671→13.6421; crowd3456x2168 13.8773→13.8715. All 15 full gameplay-state pairs match.
Ranges overlap, and 1080p crowd p99 bucket bounds worsen 23/23/23→24/25/26ms. Frozen contained-window
median 5.9182→5.7931ms is secondary/mixed, not an established whole-game win. Swap 706→2339 MiB and
~1.66 GiB system swapout traffic qualify interpretation. Complete trials/tails/methods:
[performance-research.md](performance-research.md).

The geometry helper improves ~0.242→0.0086 us, but 142 hypothetically changed quads save only ~0.033 ms;
the frozen baseline already skipped unchanged geometry. Glow 30 actors / 1k-prefix saves ~0.0108 ms.
These presentation helpers do not reduce NPC decisions, exact world sweeps, Rapier or draw count.
Current crowd scopes remain millisecond-scale (median means: fixed 5.648 ms/call, graph 2.582,
assets 1.951, prepare 1.035), overlap and include setup; the assets mean includes ~501 ms setup cost.

Separate 1800-tick current-only sampled diagnostics conserve thread observations:shared static
brush trace295quiet/710 crowd, optimized glow 10 crowd / quad pool 2 frozen. Crowd fixed-system 1527,
physics-step 379 includes rebalance 141 / broadphase 161; do not sum ancestors/descendants or treat
counts as milliseconds. Main 2101/2129 snapshots wait while workers run. The full brush-plane scan
is shared by NPC/player hull traces, mostly NPC flight in this crowd. First validate/profile
latest shared baseline including published flight/sight fixes before a new candidate-index
experiment; preserve ordered exact plane/epsilon/start/all-solid/normal behavior and fallback
brushes. This diagnosis is not a speedup measurement or a completed next-cycle change.

All 6 fixed-exposure particle checks pass; fire/smoke images exact, ball 61 pixels / max 1 RGB remains
unresolved. Ordinary HDR cross-build AND baseline-repeat byte checks fail; retained separately.
No original 30 timing run was replaced by fixed-exposure timing. Evidence:
`artifacts/performance-implementation-2026-11-11/paired-summary.json`,source/package manifest,
raw reports/logs,controlled/regression summaries,CPU experiments and diagnostics/stack-summary.json.
Windows/native matched timing and full-campaign/all-camera runtime parity remain **not tested**.

## O32 plaza population sweep and O12 pre-launch GPU load (2026-11-24)

On Apple M1 Pro / Metal, release `fa90617c` (executable SHA-256 prefix
`98ec717c`), the same 100-position camera path, final plaza view, 1920×1080 settings and
1,200 fixed ticks ran at each population. The single class was `npc_manhack`; the zero
case still includes map-authored NPCs. Only the first N positions issue a spawn command.
The benchmark checks unique successful placements and emits two labeled snapshots. Run
`python3 scripts/checks/crowd_scaling.py --out artifacts/o32-stages` using a fresh output
directory. Add `--mac-trace` with a second directory for Metal and sight-ray stack samples.

| Added NPCs | AI thinks | Fixed simulation | AI tick | Hitbox pose | Animation | Render assets | Render graph CPU | Frame mean | Frame p95 / p99 bounds |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 2,767 | 0.969 | 0.082 | 0.165 | 0.231 | 0.164 | 2.361 | 4.221 | 5 / 6 |
| 10 | 4,328 | 1.184 | 0.213 | 0.194 | 0.269 | 0.191 | 2.502 | 4.402 | 6 / 6 |
| 30 | 7,574 | 1.355 | 0.353 | 0.229 | 0.318 | 0.216 | 2.741 | 4.793 | 6 / 8 |
| 60 | 12,443 | 1.920 | 0.708 | 0.307 | 0.455 | 0.286 | 2.807 | 5.709 | 10 / 11 |
| 100 | 18,342 | 3.071 | 1.624 | 0.386 | 0.643 | 0.387 | 2.911 | 7.145 | 12 / 14 |

Times are milliseconds per stage invocation. AI and hitbox scopes run per simulation tick.
Frame tails are histogram upper bounds. Each row is one headless run including the placement
phase. The existing profiler caps each stage at 4,096 samples (O11). The 60-to-100 interval
added 0.916 ms per AI tick, compared with 0.355 ms from 30 to 60. This identifies a target
for profiling. The sweep alone cannot establish algorithmic complexity or live display pacing.

Four-second instrumented repeats used the single HUD fragment pass to delimit each GPU
frame. The default upscaling marker appeared twice per frame in this view. Sight counts
are inclusive CPU stack samples inside a fixed step (`PhysicsSight::visible` or
`first_solid`), with nested calls counted once. The zero case had no identifiable sight
samples in this window. The counts measure sampled time, not ray calls.

| Added NPCs | GPU frames | GPU busy mean / p95 / p99 (ms) | Sight / fixed-step samples |
|---:|---:|---:|---:|
| 0 | 699 | 3.92 / 5.54 / 6.29 | 0 / 103 |
| 10 | 528 | 4.09 / 5.99 / 6.45 | 10 / 119 |
| 30 | 471 | 4.58 / 6.28 / 6.92 | 19 / 130 |
| 60 | 473 | 4.38 / 6.60 / 7.08 | 34 / 185 |
| 100 | 350 | 5.07 / 7.46 / 8.61 | 118 / 340 |

A repeat of the final recorder path, attaching four seconds after gameplay started,
measured 5.006 ms mean GPU busy over 417 frames at 100 manhacks. Sight accounted for
146/370 fixed-step samples.

O12 verification: the status preflight showed 95% GPU device utilization before the sweep.
The capture metadata recorded 68%, 79%, 79%, 77% and 14% immediately before launching the
0, 10, 30, 60 and 100 cases respectively (the 100 case ran first). Both live and headless
entry points take this sample before spawning the game. Four earlier live metadata files
also contain readings of 17%, 56%, 56% and 58%. Each percentage is one driver reading.

The dedicated O12 preflight later read 34%, followed by 7% in the stamped capture.
That 100-manhack isolation run (`--no-animation`) finished all 1,200 ticks and retained
100 successful placements. The animation stage disappeared and AI measured 1.610 ms/tick,
compared with 1.624 ms/tick with presentation animation enabled. This was a single
isolation control. The graphics settings and idle load limit comparisons with other runs.

O24 changes only the capture fixture. At normal speed the 1024×768 pistol-fire bursts
recorded positive reconstruction with no borrowed motion or uncovered holes; see
docs/validation.md for the accelerated and unequal-bloom captures that were rejected.


## Shadow quality crossfade near AR2 props (2026-11-25)

A controlled `d1_trainstation_02` path spawned 48 copies of the AR2 world model with
`prop_physics_create` on an 8×6 grid and moved the camera across the group and back.
The second scene held the shadow plaza view using
`test-inputs/performance-research/shadow-plaza.json`. The M1 Pro / Metal release packages
ran headlessly with High shadow detail, uncapped rendering and per-run settings. The
720p comparison interleaved the hard switch, 200 ms, and 800 ms builds. The Retina
comparison used 3456×2168, Full HDR, 4× MSAA and anisotropic 8× filtering. Capture logs
and reports are under ignored `artifacts/shadow-handoff/`.

The 800 ms transition keeps an outgoing atlas fragment resident until the fade finishes.
The frame still budgets 32 casters for silhouette updates. The two existing pooled
shadow draws carry complementary weights during the transition. An atlas-cell resize
reuses the blob projection when the caster did not move.

720p results are medians of three run means (milliseconds). The walk reached 167 handoffs
in each 800 ms run. A separate burst captured the receiver shadows after a camera jump.

| Scene and build | Shadows | Render assets | Whole frame |
|---|---:|---:|---:|
| AR2 walk, hard switch | 0.0873 | 0.1786 | 4.4638 |
| AR2 walk, 200 ms | 0.1014 | 0.2227 | 4.3680 |
| AR2 walk, 800 ms | 0.1118 | 0.2600 | 4.3730 |
| Held plaza, hard switch | 0.0375 | 0.1762 | 3.8248 |
| Held plaza, 800 ms | 0.0414 | 0.1925 | 3.8761 |

At Retina, over two runs per build, shadows averaged 0.128–0.135 ms with hard switches
and 0.156–0.160 ms with the 800 ms fade. Render assets rose from 0.231–0.241 to
0.302–0.303 ms. Whole-frame means overlapped at 7.34–7.59 and 7.42–7.57 ms. Pre-launch
GPU device load varied from 33% to 98%, so the frame-time comparison resolves no
consistent penalty under this load. Live display pacing and Windows runtime are
**not tested**.

## O44 loose props on the train station plaza (2026-11-25)

`python3 scripts/checks/prop_scaling.py --out artifacts/prop-scaling/run` runs the
packaged release on `d1_trainstation_02` at 1920×1080, Full HDR, High shadows, no MSAA
and uncapped in the background. Each round starts a fresh process for the zero-spawn
control, then each of 30, 60 and 100 mixed props and the same counts of batteries.
The second round reverses the order. The control keeps the authored map bodies.
All cases follow the same 100-position placement path and hold the same plaza view
from tick 305 to tick 780. The mixed list cycles battery, healthkit, health vial,
AR2 ammo, SMG ammo, AR2, pop can, watermelon and wooden crate.

The runner verifies successful spawns, draw presence, class mix, movable bodies with
positive mass, capture size, completion and GPU completion errors. It records fall
and awake counts at ticks 490 and 780. Whole-run profile stages include placement
and settling. The frame mean after placement uses complete windows between six and
one seconds before exit. Frame percentile values are reported histogram upper bounds.
The sweep exercises staggered settling plus the resting load. A synchronized wake
and GPU-pass attribution remain separate backlog measures under O45 and O46.

M1 Pro / Metal, three rounds on executable SHA-256 prefix `a74090d1`. All 21
runs matched their entity and body counts. Pre-launch GPU use ranged from 42% to
78%. The table gives medians of run statistics in milliseconds. Physics, scene
and fixed simulation are per fixed tick. Shadow, render and frame times are per
rendered frame.

| Props | Fixed simulation | Physics | Scene | Shadows | Render assets | Render graph | Frame mean | Post-placement mean | Frame p95 / p99 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 added | 0.948 | 0.120 | 0.281 | 0.090 | 0.187 | 2.275 | 4.228 | 4.486 | 5 / 6 |
| 30 mixed | 1.045 | 0.177 | 0.288 | 0.119 | 0.219 | 2.338 | 4.287 | 4.578 | 6 / 6 |
| 30 battery | 1.025 | 0.161 | 0.287 | 0.110 | 0.221 | 2.337 | 4.295 | 4.570 | 6 / 6 |
| 60 mixed | 1.125 | 0.224 | 0.295 | 0.120 | 0.231 | 2.399 | 4.412 | 4.627 | 6 / 6 |
| 60 battery | 1.086 | 0.198 | 0.290 | 0.121 | 0.230 | 2.385 | 4.364 | 4.681 | 6 / 6 |
| 100 mixed | 1.232 | 0.291 | 0.296 | 0.104 | 0.226 | 2.475 | 4.507 | 4.725 | 6 / 6 |
| 100 battery | 1.181 | 0.248 | 0.299 | 0.122 | 0.226 | 2.429 | 4.432 | 4.746 | 6 / 6 |

At the finish checkpoint, the 30, 60 and 100 groups retained 2, 4 and 8 awake added
bodies in either mix. Mixed 100 had 11 awake bodies at tick 490. The battery-only
group added 100 authored convex pieces at 100 spawns, and the mixed group added 111.
Ordinary props use a placement hull and tend to start close to the floor,
so some mixed props moved down by less than the one-unit fall marker.
The 100-prop mixed run added 0.171 ms per physics tick over the control. Batteries
added 0.128 ms. The post-placement whole-frame mean increased about 0.24–0.26 ms.
Small differences between the two mixes can fall within run-to-run GPU variation.
One mixed-100 run had a 7 ms p99 bound. Synchronized waking, Retina GPU passes,
live pacing and Windows runtime are **not tested** in this sweep.

The final package (SHA-256 prefix `bfcfb247`) repeated mixed 100
with 100 verified bodies, 0.293 ms per physics tick,
4.793 ms post-placement mean and a 6 ms p99 bound.


## O1/O4 unified Simple3d pass for SkyCamera and MonitorCamera + Hud2d depth discard (2026-11-26)

On Apple M1 Pro Metal (`1c8aa0cd` SHA-256 `9a7006f8` vs candidate SHA-256 `1e93e393`), the sky and monitor cameras moved from full `Core3d` to a single-pass `Simple3d` schedule (`3456×2168` headless / `3456×1978` windowed, 4× MSAA, full HDR, Ultra motion blur, 8× anisotropic, VSync):

1. `Simple3d` (`crates/hl2-bevy/src/rendering/simple_pass.rs`, `rendering.rs`, `lib.rs`, `sky.rs`, `monitors.rs`): draws `Opaque3d`, `AlphaMask3d`, and `Transparent3d` in a single `simple_pass_3d` render pass with `StoreOp::Discard` depth and GPU mesh preprocessing parity (`clear_indirect_parameters_metadata`, `unpack_bins`, `early_gpu_preprocess`, `main_build_indirect_parameters` checked via `GpuPreprocessingSupport::is_available()` in `finish()`, since `PreprocessPipelines` is inserted later in `RenderStartup`). `MonitorCamera` (`Msaa::Off`, `Rgba8UnormSrgb`) renders directly onto `_rt_Camera` without `upscaling`; `SkyCamera` renders directly onto the shared 4× MSAA target without a separate transparent pass or depth store.
2. `Hud2d` depth discard (`crates/hl2-bevy/src/canvas_renderer/hud_pass.rs`): changed `hud_pass_2d`'s depth attachment from `StoreOp::Store` to `StoreOp::Discard`.

All Metal GPU intervals were analyzed by `hud_pass_2d`. Both `main_opaque_pass_3d`, `main_transparent_pass_3d`, and `upscaling` dropped to `1.0/f` across all four scenes (while `early_mesh_preprocessing` remained `3.0/f` in `plaza-hall` and `2.0/f` in `plaza`), cutting GPU busy by `0.47–1.20 ms/f` and CPU `render_graph` to `4.12–4.93 ms`. Every scene now holds GPU busy p99 below `8.33 ms` (`8.16`, `7.88`, `7.17`, `6.83 ms`, with zero frames > 8.33 ms in either windowed scene), windowed `plaza-hall` rose `103.6 → 114.9 FPS` (`95.8%` 1x refreshes, repeated `173 → 53`), and windowed `plaza` reached **`119.3 FPS`** (`99.4%` 1x refreshes, repeated `19 → 7`).

| Scene | Idle GPU % (A → B) | GPU busy mean (ms) | GPU busy p50 / p95 / p99 | Frames > 8.33 ms | `main_opaque` + `main_transparent` + `simple_pass_3d` Frag (passes/f) | `upscaling` Frag (passes/f) | Displayed FPS / repeated refreshes | CPU `frame_total` mean / p95 | CPU `render_graph` mean / p95 |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|
| `plaza-hall-headless` | 57% → 60% | 6.83 → 6.11 | 6.67 / 8.04 / 8.71 → 6.13 / 7.48 / 8.16 | 27/1262 (2.1%) → 9/1353 (0.67%) | `1.547 (1.0)` + `1.211 (1.0)` + `0.765 (2.0)` | 0.165 (2.0) → 0.176 (1.0) | — | 7.961 / 9.204 → 7.151 / 8.606 | 5.337 / 6.233 → 4.660 / 5.736 |
| `plaza-headless` | 64% → 62% | 7.14 → 5.94 | 7.05 / 8.46 / 8.90 → 5.82 / 7.54 / 7.88 | 121/1391 (8.7%) → 8/1521 (0.53%) | `1.849 (1.0)` + `1.184 (1.0)` + `0.609 (1.0)` | 0.187 (1.0) → 0.191 (1.0) | — | 7.364 / 9.006 → 6.543 / 7.981 | 4.896 / 6.482 → 4.121 / 5.087 |
| `plaza-hall` (windowed) | 63% → 66% | 6.35 → 5.88 | 6.36 / 7.12 / 7.45 → 5.87 / 6.70 / 7.17 | 1/1097 (0.09%) → 0/1204 (0.0%) | `1.501 (1.0)` + `1.118 (1.0)` + `0.798 (2.0)` | 0.146 (2.0) → 0.147 (1.0) | 103.6 (173/1093) → 114.9 (53/1201; 1150 1x [95.8%], 49 2x, 2 3x) | 9.201 / 13.406 → 8.623 / 9.401 | 5.287 / 6.621 → 4.929 / 6.153 |
| `plaza` (windowed) | 55% → 49% | 6.62 → 5.94 | 6.74 / 7.09 / 7.19 → 5.96 / 6.63 / 6.83 | 0/1241 (0.0%) → 0/1264 (0.0%) | `1.839 (1.0)` + `1.173 (1.0)` + `0.565 (1.0)` | 0.156 (1.0) → 0.161 (1.0) | 118.2 (19/1236) → 119.3 (7/1260; 1253 1x [99.4%], 7 2x) | 8.470 / 9.188 → 8.427 / 9.146 | 4.629 / 5.776 → 4.418 / 5.401 |

In `o1-simple3d-plaza-hall-headless/report.json`, `monitors.rendered_frames = 2532`, `sky.frames_2d = 2534`, `sky.frames_3d = 2534`, and `tonemap.readbacks = 317`. Visually verified `artifacts/replays/video.png`, `background_reveal.png`, `bevy-monitors-breen-slate.png`, `bevy-monitors-breen-screen.png`, `window-console-resolution.png`, and `artifacts/perf-top-five/check-sky-fixed.png` (full 2D sky, 3D miniature skybox, and monitor output). Verified with unit tests (`rendering::simple_pass` 2 passed; `sky` 3 passed; `monitors` 3 passed; `video` 27 passed, 1 ignored), strict Clippy (`hl2-bevy --all-targets`), `cargo fmt --check`, `scripts/checks/architecture.py`, 14 targeted packaged replays, and `WINDOWED=1 ONLY='window' replays.py` (`1/1` passed). Multi-pair interleaved A/B runs, interactive live play, and Windows runtime are **not tested**.

## O4/O1 direct swapchain Present2d and idle ViewmodelCamera disable (2026-11-26)

On Apple M1 Pro Metal (`36cca73f` SHA-256 `fb94db74` vs candidate SHA-256 `9a7006f8`), two render-graph and camera-count reductions ran against maxed Retina settings (`3456×2168` headless / `3456×1978` windowed, 4× MSAA, full HDR, Ultra motion blur, 8× anisotropic, VSync):

1. `Present2d` direct swapchain (`crates/hl2-bevy/assets/shaders/present.wgsl`, `crates/hl2-bevy/src/video/present_pass.rs`, `crates/hl2-bevy/src/video.rs`): replaced `Material2dPlugin::<PresentMaterial>` with a fullscreen `PresentPipeline` specialized directly to `target.out_texture_view_format()` (`Bgra8UnormSrgb` on Metal), caching the bind group by `(TextureViewId, SamplerId)` and updating the gamma uniform only on changes, drawing inside clamped viewport/scissor bounds on the swapchain (`present_pass_2d`) and removing the redundant `PresentCamera` `upscaling` copy pass.
2. Idle `ViewmodelCamera` deactivation (`crates/hl2-bevy/src/rendering/weapons.rs`, `crates/hl2-bevy/src/effects.rs`, `crates/hl2-bevy/src/rendering.rs`, `crates/hl2-bevy/src/launch.rs`): `sync_viewmodel_camera` deactivates `ViewmodelCamera` whenever no `WeaponMesh` or layer-1 `QuadDraw` effect is visible and hands off `SourceBloom` and `SourceColorCorrection` to `FlyCamera` so post-processing and exposure readbacks (`tonemap.readbacks = 284` with populated histogram in `o4-cpu-plaza-hall-headless/report.json`) remain on the last active 3D camera.

All Metal GPU intervals were analyzed by `hud_pass_2d`. Windowed `plaza` reached **118.2 FPS** effective (98.5% 1x refreshes, repeated refreshes `165 → 19`, zero frames over 8.33 ms GPU busy) and windowed `plaza-hall` rose from **93.8 → 103.6 FPS** (`276 → 173` repeated refreshes).

| Scene | Idle GPU % (A → B) | GPU busy mean (ms) | GPU busy p50 / p95 / p99 | Frames > 8.33 ms | `upscaling` Frag (passes/f) | `main_opaque_pass_3d` Vert (passes/f) | Displayed FPS / repeated refreshes | CPU `frame_total` mean / p95 | CPU `render_graph` mean / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `plaza-hall-headless` | 58% → 57% | 7.17 → 6.83 | 7.11 / 8.44 / 9.30 → 6.67 / 8.04 / 8.71 | 79/1170 (6.8%) → 27/1262 (2.1%) | 0.172 (2.0) → 0.165 (2.0) | 0.985 (4.0) → 0.927 (3.0) | — | 8.273 / 9.783 → 7.961 / 9.204 | 5.636 / 6.752 → 5.337 / 6.233 |
| `plaza-headless` | 69% → 64% | 7.21 → 7.14 | 7.10 / 8.55 / 9.27 → 7.05 / 8.46 / 8.90 | 176/1347 (13.1%) → 121/1391 (8.7%) | 0.187 (1.0) → 0.187 (1.0) | 0.791 (3.0) → 0.683 (2.0) | — | 7.597 / 9.117 → 7.364 / 9.006 | 5.064 / 6.596 → 4.896 / 6.482 |
| `plaza-hall` (windowed) | 65% → 63% | 6.64 → 6.35 | 6.65 / 7.42 / 7.97 → 6.36 / 7.12 / 7.45 | 5/991 (0.5%) → 1/1097 (0.09%) | 0.306 (3.0) → 0.146 (2.0) | 1.006 (4.0) → 0.936 (3.0) | 93.8 (276/986) → 103.6 (173/1093; 921 1x [84.3%], 171 2x, 1 3x) | 9.775 / 13.772 → 9.201 / 13.406 | 5.767 / 7.285 → 5.287 / 6.621 |
| `plaza` (windowed) | 57% → 55% | 6.91 → 6.62 | 7.06 / 7.37 / 7.50 → 6.74 / 7.09 / 7.19 | 2/1101 (0.18%) → 0/1241 (0.0%) | 0.329 (2.0) → 0.156 (1.0) | 0.825 (3.0) → 0.702 (2.0) | 104.3 (165/1097) → 118.2 (19/1236; 1218 1x [98.5%], 17 2x, 1 3x) | 9.246 / 13.825 → 8.470 / 9.188 | 5.099 / 6.411 → 4.629 / 5.776 |

Verified with unit tests (`video` 27 passed, 1 ignored; `rendering::weapons` 1 passed; `bloom` 8 passed; `tonemap` 3 passed), strict Clippy (`hl2-bevy --all-targets`), `cargo fmt --check`, `scripts/checks/architecture.py` (`68 long functions, 10 large files, 109 duplicated blocks known, none grown`), 14 targeted packaged replays (`flashlight_shadows`, `lamp_emission`, `monitors-breen-screen`, `flashlight_viewmodel`, `entities-weapons`, `face-security-1805`, `viewmodel_motion_blur`, `physcannon-pallet`, `pistol-level`, `monitors-kleiner-scene`, `crowbar-surfaces`, `video`, `effect-decal`, `hud`), and the `WINDOWED=1` `window` replay (`1/1` passed). Multi-pair interleaved A/B runs, interactive live play, and Windows runtime are **not tested**.

## O1/O4 bloom bilinear downsample, monitor frustum culling, shader specialization and Present2d (2026-11-26)

On Apple M1 Pro Metal (`2c776f98` SHA-256 `148ba99f` vs candidate SHA-256 `fb94db74`), four targeted GPU and scene-culling optimizations ran against maxed Retina settings (`3456×2168` headless / `3456×1978` windowed, 4× MSAA, full HDR, Ultra motion blur, 8× anisotropic, VSync):

1. `bloom.wgsl` (`crates/hl2-bevy/assets/shaders/bloom.wgsl`): `shape` / `shaped_tap` replace 16 `textureLoad` + 16 `encode()` calls with 4 hardware bilinear `textureSample` taps at `(base + vec2(1/3, 1/3)) * inv` (4× fewer texture reads, 60 → 16 `pow()` calls per quarter-resolution pixel).
2. `monitors.rs` (`crates/hl2-bevy/src/monitors.rs`): frustum-culled `MonitorCamera` against `FlyCamera`'s `Frustum` (`monitor_in_view`, `monitor_bounds_in_frustum`), deactivating off-screen monitor cameras (`camera_tv_breen` in the plaza view).
3. `rendering/material.rs` & `source.wgsl`: added `MaterialKey::model_lit` (`SOURCE_MODEL_LIT`) and `MaterialKey::envmap` (`SOURCE_ENVMAP`) shader defs to strip model lighting, eye iris projection, and envmap/bump paths from plain lightmapped world pipelines and skip `lightmap_texture` sampling on unlit/sky faces.
4. `video/present_pass.rs`, `video.rs`, `canvas_renderer/hud_pass.rs`, `lib.rs`: moved `PresentMaterial` into `video/present_pass.rs` (bringing `video.rs` under the 1,000-line limit; architecture baseline tightened from 11 → 10 large files), shared `target_clear_color` with `Hud2d`, and added the `Present2d` schedule. `Present2d` eliminated `main_transparent_pass_2d`, while falling back to `upscaling` on macOS Metal because the swapchain view format (`Bgra8UnormSrgb`) differs from Bevy's `Rgba8UnormSrgb` `Material2d` target format.

All Metal GPU intervals were analyzed by `hud_pass_2d`. `o1-b2-*` used 4,000 headless / 4,500 windowed frames so `xctrace` completed capture shutdown cleanly. Both windowed scenes now hold GPU busy p99 under 8.33 ms (`7.97 ms` in `plaza-hall`, `7.50 ms` in `plaza`), shifting the 120 Hz limiter to CPU `render_graph` (`5.10–5.77 ms`).

| Scene | Idle GPU % (A → B) | GPU busy mean (ms) | GPU busy p50 / p95 / p99 | Frames > 8.33 ms | `source_bloom` Frag (ms/f) | `main_opaque_pass_3d` Frag/Vert (passes/f) | Displayed FPS / repeated refreshes | CPU `frame_total` mean / p95 | CPU `render_graph` mean / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `plaza-hall-headless` | 40% → 58% | 7.63 → 7.17 | 7.51 / 9.10 / 10.53 → 7.11 / 8.44 / 9.30 | 127/1204 (10.5%) → 79/1170 (6.8%) | 0.805 → 0.504 (-37.4%) | 2.228/1.082 (3.0/4.0) → 2.231/0.985 (3.0/4.0) | — | 8.031 / 9.920 → 8.273 / 9.783 | 5.515 / 6.892 → 5.636 / 6.752 |
| `plaza-headless` | 0% → 69% | 8.10 → 7.21 | 8.10 / 8.86 / 9.66 → 7.10 / 8.55 / 9.27 | 381/1219 (31.3%) → 176/1347 (13.1%) | 0.854 → 0.529 (-38.1%) | 2.828/1.235 (3.0/4.0) → 2.573/0.791 (2.0/3.0) | — | 8.477 / 9.817 → 7.597 / 9.117 | 5.942 / 7.173 → 5.064 / 6.596 |
| `plaza-hall` (windowed) | 78% → 65% | 7.46 → 6.64 | 7.51 / 8.29 / 8.83 → 6.65 / 7.42 / 7.97 | 38/955 (4.0%) → 5/991 (0.5%) | 0.735 → 0.421 (-42.7%) | 2.057/1.023 (3.0/4.0) → 2.045/1.006 (3.0/4.0) | 95.3 (247/952) → 93.8 (276/986; 716 1x, 265 2x, 4 3x, 1 4x) | 10.031 / 13.793 → 9.775 / 13.772 | 6.109 / 7.774 → 5.767 / 7.285 |
| `plaza` (windowed) | 62% → 57% | 8.33 → 6.91 | 8.38 / 8.99 / 9.14 → 7.06 / 7.37 / 7.50 | 525/945 (55.6%) → 2/1101 (0.18%) | 0.756 → 0.441 (-41.7%) | 2.691/1.155 (3.0/4.1) → 2.466/0.825 (2.0/3.0) | 90.2 (311/941) → 104.3 (165/1097; 934 1x [85.1%], 161 2x, 2 3x) | 10.310 / 15.357 → 9.246 / 13.825 | 5.811 / 7.165 → 5.099 / 6.411 |

In `plaza` (`plaza-headless` and `plaza` windowed), culling `MonitorCamera` also dropped `main_transparent_pass_3d` `3.0 → 2.0/f` and `upscaling` `2.0 → 1.0/f` (headless) / `3.0 → 2.0/f` (windowed). Verified with unit tests (`rendering` 36 passed, 1 ignored; `monitors` 3 passed; `video` 26 passed, 1 ignored; `bloom` 7 passed), strict Clippy (`hl2-bevy --all-targets`), `cargo fmt --check`, tightened `scripts/checks/architecture.py` (`68 long functions, 10 large files, 109 duplicated blocks`), and 12 targeted packaged replays (`video`, `hud`, `monitors-breen-screen`, `monitors-breen-slate`, `monitors-kleiner-scene`, `flashlight_shadows`, `flashlight_viewmodel`, `lamp_emission`, `face-security-1805`, `viewmodel_motion_blur`, `effect-decal`, `effect-decal-door`) plus `video`+`hud` re-verification after the `AtomicBool` `NeedsUpscaling` fix in `present_pass.rs`. Multi-pair interleaved A/B runs, interactive live play, and Windows runtime are **not tested**.

## O4/O1 shadow encoder batching, presample readback gating and bloom caching (2026-11-26)

On Apple M1 Pro Metal (`77509a52` SHA-256 `e54cddd0` vs candidate SHA-256 `148ba99f`), four targeted render-graph and post-processing cuts ran against maxed Retina settings (`3456×2168`, 4× MSAA, full HDR, Ultra motion blur, 8× anisotropic, VSync):

1. `shadows/gpu` (`crates/hl2-bevy/src/shadows/gpu/raster.rs`, `shadows/gpu.rs`): `Raster::encode` records dirty shadow-cell uploads and render passes onto `RenderContext::command_encoder()` in `RenderGraphSystems::Begin` instead of creating a standalone `CommandEncoder` and calling `queue.submit(...)` every frame (keeping `#[cfg(test)] Raster::draw` for tests).
2. `tonemap::update` (`crates/hl2-bevy/src/tonemap.rs`): `should_request_readback` / `apply_bloom_frame` attach `bloom.presample` only on frames that actually spawn a histogram `Readback` (`INTERVAL = 8` frames), skipping the extra `source_bloom` presample pass on the other 7 of 8 frames. `o4-batch-plaza-hall-headless/report.json` confirmed `tonemap.readbacks = 282` with a populated `histogram` and `scale = 1.9999914`.
3. `bloom.rs` (`crates/hl2-bevy/src/bloom.rs`): `BloomCache` caches bind groups by `(source.id(), glow.id(), uniform_id)` (capped at 16 entries) instead of allocating bind groups 4–5×/frame, and `sync_blur_uniforms` skips redundant blur uniform buffer writes whenever `(width, height, amount)` is unchanged (`source_bloom` tightened below 100 lines).
4. `bloom.wgsl` (`crates/hl2-bevy/assets/shaders/bloom.wgsl`): `composite` returns `frame` early when `all(glow <= vec3(0.0)) && all(frame.rgb <= vec3(1.0))`, skipping `encode`/`decode` power math on non-glowing LDR pixels while preserving HDR highlight clamping above `1.0`.

All Metal GPU intervals were analyzed by `hud_pass_2d`. Windowed runs (`--no-focus`) presented at `3456×1978` inside the macOS desktop area; headless runs (`--background`) rendered `3456×2168`. Note that `plaza-headless` ran with `75% -> 0%` preflight idle GPU load variance.

| Scene | Idle GPU % (A → B) | GPU busy mean (ms) | GPU busy p50 / p95 / p99 | Frames > 8.33 ms | `source_bloom` Frag/Vert (passes/f) | `Blit Command 0` (ms/f) | Displayed FPS / repeated refreshes | CPU `frame_total` mean / p95 | CPU `render_graph` mean / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `plaza-hall-headless` | 29% → 40% | 8.04 → 7.63 | 7.98 / 9.85 / 10.99 → 7.51 / 9.10 / 10.53 | 456/1170 (39.0%) → 127/1204 (10.5%) | 0.933/0.116 (5.0) → 0.805/0.107 (4.1) | 0.180 → 0.064 | — | 8.841 / 10.843 → 8.031 / 9.920 | 6.210 / 8.133 → 5.515 / 6.892 |
| `plaza-headless` | 75% → 0% | 8.17 → 8.10 | 8.19 / 8.85 / 9.07 → 8.10 / 8.86 / 9.66 | 473/1195 (39.6%) → 381/1219 (31.3%) | 0.919/0.114 (5.0) → 0.854/0.111 (4.1) | 0.145 → 0.106 | — | 8.775 / 10.241 → 8.477 / 9.817 | 6.217 / 7.491 → 5.942 / 7.173 |
| `plaza-hall` (windowed) | 79% → 78% | 7.47 → 7.46 | 7.50 / 8.32 / 8.63 → 7.51 / 8.29 / 8.83 | 46/944 (4.9%) → 38/955 (4.0%) | 0.807/0.104 (5.0) → 0.735/0.101 (4.1) | 0.060 → 0.039 | 90.6 → 95.3 (306/943 → 247/952) | 10.156 / 14.768 → 10.031 / 13.793 | 5.997 / 7.438 → 6.109 / 7.774 |
| `plaza` (windowed) | 64% → 62% | 8.36 → 8.33 | 8.41 / 9.03 / 9.20 → 8.38 / 8.99 / 9.14 | 524/907 (57.8%) → 525/945 (55.6%) | 0.827/0.106 (5.0) → 0.756/0.103 (4.1) | 0.061 → 0.029 | 86.6 → 90.2 (348/902 → 311/941) | 10.912 / 15.779 → 10.310 / 15.357 | 5.960 / 7.416 → 5.811 / 7.165 |

Verified with `cargo test --locked -p hl2-bevy --lib shadows` (8 passed, 2 ignored), `bloom` (7 passed, including `blur_uniform_cache_skips_redundant_writes`), `tonemap` (3 passed, including `presample_is_attached_only_on_readback_frames`), strict Clippy (`hl2-bevy --all-targets`), `cargo fmt --check`, tightened `scripts/checks/architecture.py` baseline (`bloom.rs::source_bloom` now within limit), and 7 targeted packaged replays (`lamp_emission`, `flashlight_shadows`, `monitors-breen-screen`, `viewmodel_motion_blur`, `video`, `hud`, `face-security-1805`, with `readbacks = 16` and populated histogram in `bevy-monitors-breen-screen.json`). Multi-pair interleaved A/B runs (these are single pairs per scene), interactive live play, and Windows runtime are **not tested**.

## O1 opaque shader HSR, flashlight early-out and neutral gamma present (2026-11-26)

On Apple M1 Pro Metal (`19eff634` SHA-256 `64b50490` vs candidate SHA-256 `e54cddd0`), three zero-behavioral-change shader specializations targeted `main_opaque_pass_3d`, `early prepass`, and `main_opaque_pass_2d` at maxed Retina settings (`3456×2168`, 4× MSAA, full HDR, Ultra motion blur, 8× anisotropic, VSync):

1. `MaterialKey::may_discard` (`SOURCE_MAY_DISCARD` in `crates/hl2-bevy/src/rendering/material.rs`) omits `discard` and the `base_texture` alpha test from `AlphaMode::Opaque` pipelines in `source.wgsl` and `source_depth.wgsl`, preserving Apple TBDR hidden-surface removal and early depth testing on opaque world geometry, props, and actors.
2. `source.wgsl` reuses a single `srgb_to_linear(base.rgb)` conversion, skips the lightmap sample on unlit/camera paths, and gates `flashlight(...)` behind `has_spot_lights()` when the view uses a single cluster (`ClusterConfig::Single`) with zero spot lights.
3. `present.wgsl` returns `frame` directly when `mat_monitorgamma` is neutral (`2.2`, `abs(present.params.x - 1.0) < 1e-4`), skipping per-pixel sRGB encode/power/decode across the 2D presentation pass.

All Metal GPU intervals below were analyzed by `hud_pass_2d` (single real-frame boundary, avoiding multi-`upscaling` splits when `camera_tv_breen` or `PresentCamera` is active). Windowed runs (`--no-focus`) presented at `3456×1978` inside the macOS desktop area; headless runs (`--background`) rendered `3456×2168`.

| Scene | Idle GPU % (A → B) | GPU busy mean (ms) | GPU busy p50 / p95 / p99 | Frames > 8.33 ms | `main_opaque_pass_3d` Frag | `early prepass` Frag | `main_opaque_pass_2d` Frag | Displayed FPS / repeated refreshes | CPU `frame_total` mean / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `plaza-hall-headless` | 19% → 29% | 8.23 → 8.04 | 8.06 / 10.07 / 12.28 → 7.98 / 9.85 / 10.99 | 311/1081 (28.8%) → 456/1170 (39.0%) | 2.668 → 2.489 | 0.634 → 0.524 | — | — | 8.99 / 12.05 → 8.84 / 10.84 |
| `plaza-headless` | 84% → 75% | 8.75 → 8.17 | 8.80 / 9.43 / 9.57 → 8.19 / 8.85 / 9.07 | 862/1125 (76.6%) → 473/1195 (39.6%) | 3.365 → 2.815 | 0.626 → 0.588 | — | — | 9.12 / 10.64 → 8.78 / 10.24 |
| `plaza-hall` (windowed) | 29% → 79% | 7.97 → 7.47 | 7.98 / 8.82 / 9.30 → 7.50 / 8.32 / 8.63 | 215/904 (23.8%) → 46/944 (4.9%) | 2.391 → 2.071 | 0.570 → 0.498 | 0.271 → 0.113 | 86.2 → 90.6 (353/901 → 306/943) | 10.46 / 15.41 → 10.16 / 14.77 |
| `plaza` (windowed) | 33% → 64% | 8.90 → 8.36 | 8.97 / 9.62 / 9.77 → 8.41 / 9.03 / 9.20 | 786/886 (88.7%) → 524/907 (57.8%) | 3.162 → 2.670 | 0.610 → 0.570 | 0.271 → 0.127 | 84.9 → 86.6 (364/881 → 348/902) | 11.14 / 16.59 → 10.91 / 15.78 |

Verified with 35 `hl2-bevy` rendering unit tests (`material_key_only_enables_discard_for_non_opaque_or_alpha_tested_materials` added), strict Clippy, `cargo fmt --check`, architecture check, and 10 targeted packaged replays (`flashlight_shadows`, `flashlight_viewmodel`, `monitors-breen-screen`, `face-security-1805`, `hud`, `effect-decal`, `effect-decal-door`, `video`, `viewmodel_motion_blur`, `lamp_emission`). Multi-pair interleaved A/B runs (these are single pairs per scene with idle GPU variance noted), interactive live play, and Windows runtime are **not tested**.

## O1/O20 camera-only world blur reductions (2026-11-26)

The camera-only world filter can run while the object motion region is
explicitly empty. The pipeline omits the raw and tile reductions and
dilation in that case. The object gather still clears to transparent
before the final composite. A missing region keeps the conservative
full path.

On Apple M1 Pro Metal, the isolated camera-turn probes held simulation
and skeletal presentation still at 1031×773, 4× MSAA. The Canals lamp
and Station 02 views each had zero recorded object-motion texels.
Both packages recorded the world camera filter. The baseline recorded
raw and tile reduction passes and the candidate recorded neither.
Each matched rendered RGB image was pixel-identical.
The single-run whole-frame means were mixed, 2.53 → 2.34 ms at the
lamp and 4.50 → 4.66 ms at Station 02. These pairs establish output
parity and omitted passes. They leave the frame-time effect uncertain.

The packaged `viewmodel_motion_blur` replay passed. The existing 3456×2168
4× MSAA performance guard produced three pairs per scene. On the
candidate, the turn median means were 7.87 ms Enabled and 10.32 ms
Ultra, with p95 bounds of 9 and 12 ms. Swing means were 6.66 and 10.51 ms,
with p95 bounds of 8 and 13 ms. The turn mean and both swing guards
failed. Four of six pairs exceeded the preflight GPU load difference
threshold. The earlier baseline swing Ultra mean was 10.08 ms and
p95 was 12 ms. The non-interleaved sequence and environment differences
leave the swing delta unresolved.

Focused checks:

- `NO_BUILD=1 ONLY=viewmodel_motion_blur python3 scripts/checks/replays.py`
- `NO_BUILD=1 PYTHONPATH=scripts/checks python3 -c 'import check_world_blur as c; c.configure(); c.check_camera_only()'`
- `NO_BUILD=1 BLUR_SCENES='turn swing' BLUR_LABEL=o20-camera-only python3 scripts/checks/check_blur_performance.py`

Candidate Metal per-pass timestamps and interactive displayed-frame
pacing are **not tested**. O1 and O20 remain partly done.

## O23 swap and O10 memory baseline (2026-11-26)

M1 Pro, 16 GB, macOS Metal. Everyday packaged release at `02ff411f`,
executable SHA-256 prefix `98cfefa4cc908458`. Each launch used isolated
settings at 1920×1080. The external sampler took game RSS, host swap use
and cumulative `vm_stat` swap counters about every two seconds. Each run
used `--background --no-setup --mute --width 1920 --height 1080`
with the relevant `--map`, `--movement-script` and `--report`. The
engine profiler and Metal recorder were off.

For O23, replay `test-inputs/performance-research/mixed-crowd.json` on
`d1_trainstation_02`, adding a final marker at tick 8000 (120 seconds of
simulation). Each run reached the marker and exited normally. The three
runs took approximately 124 wall-clock seconds each. Idle controls ran
for approximately 31 seconds before each run and after the last one.

| Crowd run | Samples | Host swap start → end (MB as reported) | Host swapout traffic (MiB) | Game RSS median / sampled peak (sampler MB) |
|---|---:|---:|---:|---:|
| 1 | 62 | 2719.62 → 2703.62 | 0 | 2500.9 / 4399.0 |
| 2 | 62 | 2703.62 → 2687.62 | 0 | 2391.9 / 4006.1 |
| 3 | 62 | 2687.62 → 2687.62 | 0 | 1548.8 / 3951.7 |

The first idle control moved from 3540.56 to 2719.62 MB of swap in use while
recording 303.20 MiB of swapouts. Later idle controls recorded zero swapouts.
The counters describe the whole host, and shorter RSS spikes can fall
between samples. The crowd runs complete O23's check for swap growth
without trace recorders. Longer interactive sessions and other platforms
are **not tested**.

For O10, the same package ran each station from a fresh process for 600
frames. The campaign replay (`test-inputs/bevy-campaign.json`) loaded
Stations 01, 02 and 03 in order and preserved the inventory. Its first
sampled RSS peak was 3587.7 MB at a two-second interval. Three repeats
sampled roughly every 0.3 seconds and caught higher peaks.

| Scenario | Game RSS median / sampled peak (sampler MB) | Final meshes | Final images | Final material slots |
|---|---:|---:|---:|---:|
| Station 01 fresh | 2529.6 / 2530.3 | 1318 | 762 | 48 |
| Station 02 fresh | 2631.0 / 2631.4 | 1239 | 799 | 43 |
| Station 03 fresh | 2158.5 / 2160.0 | 1340 | 676 | 2 |
| Station 01 → 02 → 03, three repeats | 3047.0–3261.1 / 3890.8–4095.1 | 1352–1353 | 676 | 2 |
| Station 02 mixed crowd, three repeats | 1548.8–2500.9 / 3951.7–4399.0 | 3065–3079 | 896 | 43 |

The campaign peak exceeded the sampled peak of every fresh station launch.
The final counts show the number of live asset handles at exit. Peak
allocation attribution requires byte measurements during the transition. O10 remains open. Compare live asset bytes and temporary loader
buffers across the changelevel before selecting an optimization.

## Light bake of a map extension (2026-12-20)

Off without the `map-extensions` feature; no cost on a frame. Apple silicon Mac, release build,
`d1_trainstation_02` with its extension file (434 new faces, 9,992 new texels; 475,275 texels of
the map looked at, 2,711 relit in the first version counted):

| Step | Time |
|---|---:|
| First use of a file: new faces | 0.75 s |
| First use of a file: the map's own faces | 0.95 s |
| All edits of the file, first time | 1.72 s |
| All edits of the file, kept light | 0.008 s |
| `map_ext load` in a running game | 1,712 ms beside the game, 13.9 ms in it |
| `map_ext reload`, nothing changed | 152-156 ms beside the game, 0.9 ms in it |

The bake uses every core, so the game beside it stutters once: on the plaza in a background game
(19.2 ms a frame, 20 ms at most when idle), the first load had 15 of 167 frames over 25 ms, the
longest 125 ms. With the light kept, the longest was 29 ms. The owner accepts a hitch of up to a
second for an extension reload (2026-12-20), so the bake is not held back.

With static props, terrain and brush edits in the bake (later on 2026-12-20, same Mac, map and
file): all edits the first time 1.86 s, with the light kept 0.008 s. The shapes of the map's 76 prop
models read in 14 ms, and only when there is something to bake. In a background game above the
plaza (21.3 ms a frame, 23.5 ms at most when idle):

| Step | Beside the game | In it |
|---|---:|---:|
| `map_ext load`, first time | 1,980 ms | 12 ms |
| `brush_add` of one box | 404-570 ms | 2-4 ms |
| `brush_remove`, `brush_lift` of it | 264-462 ms | 2 ms |
| `brush_undo` | 150-156 ms | 2 ms |

The longest frame was 94 ms during the first load and 28 ms during a lift. Idle frames with the
extension loaded: 21.5 ms against 21.3 ms without.

On d1_canals_06 (293 pieces of terrain, 19,072 triangles) a box added over a slope took 525 ms
beside the game and 2.8 ms in it, and idle frames 19.25 ms after it against 19.10 ms before.

Before the bake took the sun and shadows in, the same load took 206 ms beside the game and 9.7 ms
in it. Trees parted by surface area instead of in the middle took the new faces from 0.96 to
0.55-0.70 s; smaller shares of work for each core took the map's own from 1.27 to 0.92 s.

Accuracy: faces of the map baked as if new, over the light they were compiled with (10th, 25th,
50th, 75th, 90th percentile): station interior 0.90, 0.98, 1.01, 1.06, 1.29; street 1.01, 1.01,
1.08, 1.27, 1.73. All 124 street samples that come out sunlit here but not in the map have a
static prop toward the sun, which the bake does not see.

## Light that follows doors (2026-12-22)

Apple M1 Pro, macOS Metal, release build, d1_trainstation_02, 1280x720 in a muted background
window with `--profile`. Each figure comes from one run before the fix for single-door
paths on existing faces and reuse of the door and style buffers. Host load was not recorded.
These observations do not establish the cost of the final build.

| | Two rooms, a lamp, a door | Built-in map file |
| --- | --- | --- |
| Bake | 3.0 s | 8.4 s, against 7.5 s without door layers |
| Layers | 1 on 15 faces, 0.2 MB | 3 on 101 faces, 0.9 MB; one pair of doors left out |
| `light styles` while the door moves | 0.05 ms mean, 0.15 max | 0.13 ms mean, 0.39 max |
| Frame, door still / moving | 3.81 / 3.85 ms | 3.49 / 3.41 ms |

On the final build, two 2,400-frame runs at `-1500 -1150 64`, yaw 45, with the same
settings and uncapped rendering gave the following CPU timings in ms. The second run
alternated `Open` and `Close` on `square_door_0` once a second from 3 s.

| Stage | Samples | Mean | p95 | Max |
| --- | ---: | ---: | ---: | ---: |
| Whole frame, still | 2,249 | 3.60 | 4.34 | 32.52 |
| Whole frame, moving | 2,249 | 3.49 | 4.24 | 14.02 |
| Light styles, moving | 294 | 0.130 | 0.147 | 0.181 |

The one-minute host load average fell from 68.66 to 43.78 after the tests. With one
run per state and changing load, the difference in whole-frame means is inconclusive.
GPU upload cost was **not measured**.

- With the doors still and the lamps unchanged, the trial recorded no `light styles` stage.
  The plugin still checks the leaves each frame.
- **Accuracy**, in tests against full bakes, for light of up to about 2: one door open or closed is
  at most 0.007 apart, all 16 states of two doors and two circuits at most 0.02. On the map's own
  ground, where steps too small to see are not followed, it is at most 0.05. After a later edit,
  rooms with open doors are no farther than 0.02 beyond what they are off with the doors shut.

## Lamp circuits (2026-12-22)

Apple M1 Pro, macOS Metal, release build, d1_trainstation_02 with the built-in map file.

- **Bake:** 8.7 s with ten of the 14 lamps in two circuits, 6.3 s with the same lamps in none
  (one run each, repeated once within 0.1 s). A file without circuits bakes as before.
- **Memory:** two layers on 577 faces take 3.9 MB; one lamp's layer on 118 faces takes 1.0 MB.
- **One switch:** the `light styles` stage took 0.29 ms on average and 0.53 ms at most over 12
  switches of that one lamp, at 1280x720 in a muted background window with `--profile`. Composing
  364 faces at once took 0.56 ms in a test. The GPU's part of the upload was **not measured**.
- **Without a switch** the stage does not run: a run of 2,879 frames recorded none.

## Sky, sun and fog of a map extension (2026-12-22)

Apple M1 Pro, macOS Metal, release build, d1_trainstation_02 at `-2585 -994 160`, yaw 345,
1280x720 uncapped in a muted background window, 1,385 frames after 120 to warm up. The evening
file sets another sky, a larger sun with its own glare and thicker fog.

| | Frame, two runs each |
| --- | --- |
| A map file without these keys | 4.64, 4.53 ms |
| The evening file | 4.70, 4.63 ms |

The difference is within that between runs. Nothing runs on a frame for these keys: a change
takes 130 to 155 ms beside the game and 0.9 to 2.2 ms in it.

## Walk routes of map files (2026-12-23)

Apple M1 Pro, packaged build, `d1_trainstation_02` with its map file: 225 added nodes and 619 links, linked in 179 movement ticks, 47 ms in all (mean 0.26 ms, p50 0.17 ms, p95 0.62 ms, worst 0.88 ms per tick). Route search time on the larger graph was not measured.
