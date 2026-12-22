# Game-development vocabulary crosswalk

Maps common game-development terms to where HL2-RS already tracks them, for the current focus:
retail gaps and performance gains (2026-12-05). The full glossary with a verdict for every term is
kept outside this repository. Nothing here is measured unless a backlog item says so.

## Already tracked

| Term | Where |
| --- | --- |
| Coyote time, jump buffering, hitstop, impact frame, perceived latency | [responsiveness-research.md](responsiveness-research.md) (research only, no change) |
| Optimistic UI, graceful degradation, progressive disclosure, information scent | [responsiveness-research.md](responsiveness-research.md) |
| Liveness, deadlock freedom, linearizability, vacuously true | [responsiveness-research.md](responsiveness-research.md) |
| Frame pacing, percentile frame times, hitches | [optimization-backlog.md](optimization-backlog.md) O3, O9, O19, O22, O27 |
| CPU-bound vs GPU-bound, draw calls, instancing | [performance.md](performance.md); O1, O3, O37 |
| Culling (PVS, areaportals), LOD | O28, O38; O29 |
| Shader pipeline compiles | O9, O27 |
| Material re-preparation, heap churn | O14, O21 |
| Data-oriented design, cache locality | O40 (per-tick scan of every map entity), O41 (per-entity material copies) |
| State changes (pipeline, bind-group, material switches) | O53 |
| Colour grading (`env_colorcorrection`, `mat_colorcorrection`) | [gameui.md](gameui.md) section 23b, implemented |
| Screen shake (`env_shake`) | `hl2-simulation` `screen_shake.rs` |
| Aim assist, mouse and gamepad sensitivity | [gameui.md](gameui.md); [retail-differences.md](retail-differences.md) Aim assist |
| Easing curves (UI transitions) | [gameui.md](gameui.md) |
| Root motion, friction, air control, step-up, slopes | [features.md](features.md) |
| Sound occlusion, DSP room effects (reverb), voice mixing | [retail-differences.md](retail-differences.md) Audio |

## Retail gaps added from this mapping

Each now has a row in [retail-differences.md](retail-differences.md); behaviour in play is **not
tested**.

- **Gamepad input and rumble** (HUD, GameUI and input): retail exposes `cl_rumblescale` and calls
  rumble effects from weapons, vehicles and shakes; HL2-RS reads no gamepad.
- **Stair view smoothing** (Player systems): Source SDK `CBasePlayer::SmoothViewOnStairs`, client
  cvar `smoothstairs`; no smoothing in HL2-RS.
- **Foot IK** (NPC animation): Source SDK `CIKContext`; no IK in HL2-RS. Whether installed models
  carry IK chains is not checked.

## Candidates without a row yet

- **Property-based tests and fuzzing** for the console parser and the resource readers. No check
  covers them yet.
- **Temporal anti-aliasing** as an alternative to the current multisample writeback (O1). It
  changes the native-resolution image, so it needs the owner's decision first.

## Rejected or not applicable

- **Voice limiting for CPU** (O54, rejected): the HL2RS mixer already cut the audio thread to 1.6%.
- Multiplayer netcode and rollback, motion matching, path tracing and hardware ray tracing,
  adaptive triggers, day-night cycles and large-world origin rebasing (Source maps stay within
  ±16384 units). HL2 retail does not use them.
