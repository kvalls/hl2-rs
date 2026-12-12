# External engine and toolchain research

Reviewed 2026-12-11 to 2026-12-12 against HL2-RS `8218b444`. The engine topics below are
source reviews.

## Animated crowd impostors

Vell proposes replacing very small distant enemies with animated impostors.
The accessible post text gives no frame times, target hardware or measure
of simulation work for the proposed populations. Replies point out quad
overdraw and the risk of coarse animation becoming visible in shadows.
[Original post](https://x.com/vellindie/status/2130947760501514629),
[overdraw reply](https://x.com/RobertJALA/status/2130969975720390746),
[shadow reply](https://x.com/Machinegunpuppy/status/2130974341643038736).

HL2-RS already picks authored studio LODs by projected size
(`rendering/lod.rs`), GPU-skins models, and publishes animated bounds for the
player and monitor views. O29 addressed LOD-switch preparation spikes. O47
already slows quiet crowd AI within its own gameplay rules. An animated
impostor would replace presentation work only. AI, physics, hitboxes, authored
events and collision stay authoritative. A single quad per actor still incurs
submission overhead unless instances can share a draw. Alpha-tested quads
also shade unused pixels, and a full angle/clip atlas competes for memory and
adds load work. [Optimization backlog](optimization-backlog.md).

An applicable experiment is to extend O53's render counts with actor screen
size, skinned vertices, and draw/material changes. Compare the ordinary
Station 02 crowd, a distant stadium-style crowd workload, and a fast
approach through the switch threshold. Count main and monitor views and
shadow casters separately. Use existing coarsest MDLs as the control. If
distant animation, skinning or submission dominates, try a shared coarsest
mesh with cached pose samples before an impostor. An impostor trial would
need authored content at runtime, stable view selection and hysteresis,
a policy for shadows and equipment silhouettes, and a depth or occlusion
test against doors, railings and floors. Record CPU/GPU tails, overdraw,
cache size and ordinary full-resolution visibility of the switch.
Crowd impostor performance and visuals are **not tested**.

## Jolt Physics

The linked repository is a C++ Jolt fork. GitHub's default-branch comparison
showed one fork-only commit (`2f9564b7e495`, DX11 hair/compute work) and
108 upstream commits absent from the fork at review time. Upstream is the
relevant reference for rigid bodies. The current checkout uses Rapier 0.36.1. Its examples exercise sleeping islands,
batch body insertion, collision-layer filtering, job scheduling and
concurrent queries. The prepare/finalize/abort sequence is a useful
reference for cancelled or completed asynchronous map loads. Upstream
documents poor broad-phase trees from many individual insertions, so a
backend evaluation needs realistic insertion order and batch sizes. [Linked fork](https://github.com/ran-j/JoltPhysics),
[branch comparison](https://github.com/jrouwe/JoltPhysics/compare/master...ran-j:master),
[upstream architecture](https://jrouwe.github.io/JoltPhysics/).

- The player is a Source-style hull/step motor with a separate physics
  shadow. The current implementation also does brush-plane tests and
  specialized sweeps. Jolt's virtual character controller or a blanket
  mesh conversion would change contacts and movement. Compare start-solid,
  plane/normal and hit fraction, seams and back faces, collision groups,
  and kinematic blocker timing at the existing 15 ms boundaries. Keep the
  existing Source-unit to physics-meter conversion, mass and inertia units,
  and center-of-mass offset explicit at the backend boundary.
- Ragdoll constraints and angular friction, held-object forces, CCD,
  buoyancy, friction, sleeping thresholds and touch order feed gameplay.
  Re-tune those against owned-game observations if the backend changes.
  Preserve stable game entity IDs across native handles and collect
  callbacks for ordered processing outside Jolt's worker threads.
- Same-step mutation order matters. Jolt documents changing broad-phase
  results, unordered narrow-phase hits and callbacks, and an optional
  cross-platform deterministic configuration with a reported cost. Sort
  accepted hits and queued callbacks by stable game data where tie/order
  matters. Verify Linux, Windows MSVC and Apple Silicon individually.
- A Rust binding introduces ABI, compiler/SIMD configuration, job-system
  ownership, and toolchain/package work. Verify that the binding exposes
  the required shapes, casts, callbacks, and joints against its actual
  upstream pin. Measure whole fixed ticks, including FFI conversion,
  query publication and scheduling contention with Bevy.
  [Jolt C API](https://github.com/amerkoleci/joltc).
- Local first candidates are querying fewer irrelevant objects, coalescing
  runtime body publication, and checking whether sleeping bodies still
  drive downstream work. O16 and O45 already address broad-phase and
  insertion costs. A solver comparison is warranted if a new profile
  shows a remaining physics limit. Use quiet and active rigid stacks,
  runtime prop bursts and ragdolls, then run movement and interaction
  replays. A Jolt integration and comparative timings are **not tested**.

## Big Brain utility AI

Big Brain models an actor as scored choices plus action state. Bevy systems
write scores before the thinker applies a picker and schedules actions. The
repository was archived in October 2025. Its README targets Bevy 0.16,
the published 0.22.0 crate targets Bevy 0.15, and the choice builder
creates a scorer entity for a choice. HL2-RS pins Bevy 0.20.1 in its host and runs NPC conditions, schedules, tasks and
interrupts in `hl2-simulation`, independent of Bevy. Importing the crate
would require porting it and moving or bridging AI state. There is no
evidence that it would lower AI cost. [Big Brain](https://github.com/zkat/big-brain),
[published dependencies](https://docs.rs/crate/big-brain/0.22.0),
[choice implementation](https://github.com/zkat/big-brain/blob/main/src/choices.rs).

The transferable idea is to log why a candidate won and reuse a shared
perception snapshot when several choices need the same input. The current
`AiRuntime` already weighs remembered and sighted enemies in BestEnemy.
That decision is a better place to examine traceability and repeated sight
queries than the outer schedule selector. Preserve hard
eligibility, scripted overrides, interrupt order and stable ties. If native
evidence supports scored choices within one class decision, evaluate those
candidates at the existing think cadence and compare the chosen action,
threshold behavior and cost in replay. Scoring could also suit a future
optional NPC behavior with no retail equivalent. Runtime performance and
behavior changes are **not tested**.

## Voronoi texture patches

Astropulse uses irregular Voronoi regions to hide a tile grid. Visible
replies connect it to stochastic texture sampling. Fabrice Neyret points
out that simple blends produce contrast loss and ghosting and links the
histogram-preserving method he developed with Eric Heitz. In a follow-up
he suggests a grid with random offsets and careful blending as a simpler
way to hide the grid. The accessible thread gives no transferable GPU budget.
[Original post](https://x.com/RealAstropulse/status/2129314395251446023),
[Moore reply](https://x.com/tommoore515/status/2129364182508118373),
[Neyret reply](https://x.com/FabriceNEYRET/status/2129499765566312598),
[follow-up](https://x.com/FabriceNEYRET/status/2129501327583817913),
[Heitz and Neyret](https://eheitzresearch.wordpress.com/722-2/).

A global advanced texture setting was declined. Existing Texture Detail
selects VTF mips, and Filtering updates sampler state. Voronoi patches
change the material's mapping and often need multiple filtered samples
per map, patch selection and blending. A uniform switch would affect
authored patterns throughout the game, including materials with matching
normal, alpha, detail and reflection-mask maps. Shader work rises with screen
coverage, and randomized UV coordinates need explicit, consistent gradients
for stable mip selection. A fullscreen filter cannot recover the original
material response.

A plausible future use is an explicitly opted-in, opaque, repeating terrain
material where large flat expanses expose repetition. Compare the simpler
random-offset blend and a load-time baked variant where memory allows. Keep coordinated
maps aligned, test grazing angles and motion for shimmer, and measure
all relevant GPU passes, load time and memory on Metal and Windows.
Exclude signage, decals, masked materials, lightmaps, and viewmodels.
There is no approved material-specific candidate or measured shader cost
in this review.

## Reflex 2 Frame Warp ReShade

The add-on adapts a Cyberpunk 2077 render path and an NVIDIA runtime.
It takes a newer mouse-derived view just before present and reprojects
existing scene color. Translation introduces depth-dependent holes and
sharp turns expose strips at the edges. Its depth and HUD-less image
come through that game's D3D12, Streamline and DLSS integration.
Draw-ahead camera prediction and extra presents are add-on experiments.
The author reports camera age of 1–2 ms with the warp and 22–28 ms
without it at about 110 fps. Each extra 1440p warp took about 1–2 ms on
an RTX 5090. These measurements address camera freshness and GPU cost
on that setup. Gameplay aim and physical click-to-display need their own
measurements. [Add-on and measurements](https://github.com/chasmlol/reflex2-framewarp-reshade),
[NVIDIA Frame Warp](https://www.nvidia.com/en-us/geforce/news/reflex-2-frame-warp-available-now-in-the-finals/),
[NVIDIA latency measurement](https://developer.nvidia.com/blog/understanding-and-measuring-pc-latency/).

O51 can reuse the measurement breakdown now. Timestamp input receipt and
the exact deltas used by `input.rs`, the rendered camera and shot tick,
submit and displayed frame. Compare motion-to-photon and click-to-muzzle
flash separately. Measure queue depth and render hand-off wait on a
GPU-light scene and a GPU-limited scene, holding cap, refresh and present
mode fixed per pair. HL2-RS already reads accumulated mouse motion and
publishes the view around its fixed loop. Use those markers to locate
remaining latency before changing the input schedule. If queue and hand-off
changes leave a consistent camera-age problem, a small rotation-only
reprojection test can use the game's own camera matrices and keep the HUD
and separately rendered viewmodel outside the warped world. Measure camera
and shot divergence, turn reversals, visual holes, and GPU p95/p99 at normal
resolution. Frame Warp, a native reprojection pass and physical input
latency are **not tested** here.

## Forge v0.2.0 versus Cargo with LLVM

The launch post describes v0.1.0. The local trial uses v0.2.0 (Forge commit `3d67651fed3d`), verified
against the official macOS release asset digest. Forge wraps real Cargo,
adds a Rust codegen backend, and optionally shares compiled units across
checkouts. The published 42× result is a second checkout of `synbench` at
7.11 s versus 0.17 s with zero rebuilt units. The same benchmark's cold
3.1× claim is CPU time (15.4 s versus 4.92 s), with wall time of 7.43 s
versus 4.13 s. The published size and execution results use other small
programs and configurations. Those numbers depend on cache state, workload
and profile. [Launch post](https://x.com/zeroxtlt/status/2129259504483119604),
[Forge v0.2.0](https://github.com/0xtlt/forge/releases/tag/v0.2.0),
[published benchmark method](https://github.com/0xtlt/forge/blob/v0.2.0/docs/benchmarks.md).

The bundled compiler backend is tied to the exact rustc build. Forge
documents LLVM for build scripts, proc macros and the prebuilt standard
library, plus target-unit fallback when needed. Native Windows MSVC is
experimental. A successful build can therefore exercise both backends
and says little on its own about correctness or performance in play.
The normal HL2-RS build packages shaders and build metadata through its
Cargo-based scripts. Its separate `dist` profile enables ThinLTO and one
codegen unit. Treat `dist`, native Windows, and alternate plugin selections
as separate qualification cases. [Forge CLI and fallback rules](https://github.com/0xtlt/forge/blob/v0.2.0/docs/cli.md#when-llvm-is-used-instead).

Local method uses isolated tracked-source snapshots, locked dependencies
pre-fetched before timing, the same Apple Silicon host (macOS 27.2.1),
Rust 1.99.1, six Cargo jobs and independent fresh targets. The Forge shared store is off for
this comparison. Forge's frontend and linker choices are part of the
tool comparison. The HL2-RS command matches the default release package's
feature selection.

```sh
cargo build --offline --locked -j 6 --release -p hl2-app --bin hl2-bevy --no-default-features --features advanced-options,debug-tools
forge build --no-store --offline --locked -j 6 --release -p hl2-app --bin hl2-bevy --no-default-features --features advanced-options,debug-tools
```

| HL2-RS release, one cold build each | Cargo / LLVM | Forge |
| --- | ---: | ---: |
| Cold wall time | 344.23 s | 145.20 s |
| Cold user + system CPU time | 1,843.15 s | 664.42 s |
| No-op wall time, median of three per tool | 0.31 s | 0.39 s |
| One warm comment edit in the application entry point | 3.27 s | 34.43 s |
| Executable size before stripping | 144,231,280 B | 78,047,808 B |

Forge used 58% less cold wall time and 64% less CPU time. Its warm edit
took 10.5× as long in this sample. Forge's executable was 46% smaller.
Forge documents automatic whole-program LTO for release executables on
Darwin when the profile has no explicit `lto` key. Cargo and Forge thus
run the same project profile with different default optimization and
link behavior. No timings here isolate backend-only performance or prove
what caused the longer relink. The Forge target produced `.forge-lto`
sidecars, and the build log contained no target LLVM fallback warning.
Both compilers reported a completed release build and left an arm64
Mach-O executable. The extended macOS timer logged an unavailable
`kern.clockrate` diagnostic after printing wall and CPU times for both
cold trials. Subsequent timings used the POSIX timer output.
[Forge LTO behavior](https://github.com/0xtlt/forge/blob/v0.2.0/docs/architecture.md#whole-program-lto).

### HL2-RS replay reliability

Both arm64 release packages passed 6/6 selected headless Metal replays.
The selection covered the Options menu, a console map transition, supply
physics, flashlight shadow depth and alpha cutouts, lamp emission, and the
Manhack Trilogy. The replay runner used matching shaders, separate settings
and muted audio, with three parallel jobs. Its initial sandboxed runs failed
GPU discovery before rendering on both builds. The successful retry used
Metal access. This is a targeted correctness sample.

```sh
NO_BUILD=1 ONLY="menu_options console_map supply_physics flashlight_shadows lamp_emission test_manhacks" JOBS=3 python3 scripts/checks/replays.py
```

### HL2-RS runtime sample

Quiet Station 02 at 960×540 was sampled with the staged arm64 binaries,
`--background --no-setup --mute --uncapped --profile`, identical video
settings and a limit of 1,800 frames. A discarded warm-up per compiler
preceded three alternating pairs. Across the three measured runs, Cargo's
CPU `frame_total` mean ranged from 3.52 to 5.56 ms (median 4.39) and
Forge's from 3.59 to 12.75 ms (median 4.08). The fastest pair was
3.52 versus 3.59 ms. The sign changed across pairs. The quiet test
counts frames, so the number of simulation ticks varied with runtime.
These are profiled CPU measurements without screen presentation. They do
not show a repeatable runtime gain on this scene.

The first mixed-crowd pilot hit the 1,800-frame limit at tick 1,101 of
1,200 and was excluded. The retry used the same settings with
`--movement-script test-inputs/performance-research/mixed-crowd.json`
and a 10,000-frame ceiling. Each run reached tick 1,200 with all 65 named
NPC placements and 74 total spawns. After a discarded pair, the measured
order was Forge/Cargo, Cargo/Forge and Forge/Cargo. The same settings and
script still allow differences in the evolving fight.

| Mixed crowd, median of three per-run summaries | Cargo / LLVM | Forge |
| --- | ---: | ---: |
| Mean CPU frame time | 9.31 ms | 10.20 ms |
| CPU frame p95 | 12.42 ms | 14.64 ms |
| CPU frame p99 | 17.04 ms | 21.10 ms |
| Mean fixed simulation stage | 4.09 ms | 4.37 ms |
| Mean render-graph stage | 2.93 ms | 3.01 ms |

Forge's per-pair mean was higher in all three runs. Cargo's per-run
means were 8.55–10.54 ms and Forge's were 10.07–17.61 ms. The owner
reported that a Claude session working on retail gaps was active on the
same Mac. Its CPU and memory load were not recorded alongside the runs.
Changing host contention could account for some or all of the gap even
with alternating runs. Treat the timings as exploratory and repeat on an
idle host with CPU load, memory pressure and swap activity recorded
before drawing a runtime conclusion. Concurrent work could also affect
the build timings. Foreground display latency,
Windows, the `dist` profile, the full replay suite and Forge shared-store
gains on these projects are **not tested**.

### Other Bevy projects

The second Bevy 0.19.1 project snapshot (`1388f03`) failed under both
compilers on arm64 macOS. Its native Squirrel build casts a 64-bit pointer
directly to 32-bit `SQInteger` in `sqtable.h`. Apple Clang rejected the
same cast in each build. Neither command linked this game, so time to
failure does not qualify as a build-speed comparison.

A separate Bevy 0.19.1 movement-game snapshot (`e3c8388`) linked under
both compilers with the same isolated method. The target was the main
binary in the ordinary release profile.

| Second successful workload, one cold build each | Cargo / LLVM | Forge |
| --- | ---: | ---: |
| Cold wall time | 332.97 s | 199.99 s |
| Cold user + system CPU time | 1,722.16 s | 681.48 s |
| Executable size before stripping | 138,385,456 B | 72,266,464 B |

Forge reduced cold wall time by 40% on this workload. These two
successful games establish a cold-build opportunity on this Mac. Warm
edit behavior, the application runtime and Windows require their own
verification for other games.

The optimized test harness also passed four wind-logic tests with each
compiler. The live-game comparison test was ignored by the harness, and
768 tests were filtered out. The first test invocation took 35.78 s with
Cargo and 21.44 s with Forge, including the test-harness build. Forge's
automatic release LTO excludes test harnesses. This smoke test exercises
compiled logic and does not verify the rendered application.

Build arguments for both compilers were `build --offline --locked -j 6
--release --bin ac_port`. The smoke command replaced `build` with `test`
and added the `wind::tests::` filter. Both Forge runs also used
`--no-store`. Build logs, replay logs and runtime stage summaries are
under the ignored `artifacts/external-engine-research-20261211/` directory.
