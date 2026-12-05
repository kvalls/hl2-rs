# Game-development vocabulary crosswalk

Maps common game-development terms to where HL2-RS already tracks them, and lists the terms that
are not tracked yet and fit the current focus: retail gaps and performance gains. The full glossary
with verdicts for every term is kept outside this repository. Nothing here is measured yet unless a
backlog item says so.

## Already tracked

| Term | Where |
| --- | --- |
| Coyote time, jump buffering | [responsiveness-research.md](responsiveness-research.md) (research only, no change) |
| Hitstop, impact frame, perceived latency | [responsiveness-research.md](responsiveness-research.md) |
| Optimistic UI, graceful degradation, progressive disclosure, information scent | [responsiveness-research.md](responsiveness-research.md) |
| Liveness, deadlock freedom, linearizability, vacuously true | [responsiveness-research.md](responsiveness-research.md) |
| Frame pacing, percentile frame times, hitches | [optimization-backlog.md](optimization-backlog.md) O3, O19, O22, O27 |
| CPU-bound vs GPU-bound, draw calls, instancing | [performance.md](performance.md), O1, O3, O37 |
| Culling (visibility, areaportals), LOD | O28, O29, O38 |
| Shader pipeline compiles, shader cache | O9, O27 |
| Material re-preparation, heap churn | O14, O21 |
| Aim assist, mouse and joystick sensitivity | [gameui.md](gameui.md) |
| Easing curves (UI transitions) | [gameui.md](gameui.md) |
| Root motion, friction, air control, step-up, slopes | [features.md](features.md) |
| Localization, accessibility (subtitles) | [gameui.md](gameui.md) |

## Candidates for the current focus

Each candidate needs a measure or a retail check before any change. Items that already have a
backlog row point to it.

- **Data-oriented design and cache locality.** O40 (per-tick scan of every map entity) and O41
  (per-entity material copies) are the places to measure cache misses first.
- **State changes.** Backlog item O53: count pipeline, bind-group and material switches per frame.
- **Voice limiting and priority.** Backlog item O54: the audio output thread is busy about one core.
- **Debounce and throttle for settings.** Video settings that reload the world should coalesce rapid
  changes, so one slider drag does not rebuild the scene many times. Not measured yet.
- **Input dead zones and response curves.** Retail gamepad dead-zone and response cvars are not in
  the gamepad options page. Check the retail values before wiring them.
- **Safe area on macOS.** The No Border display mode on notched screens needs a check that the HUD
  and menus stay clear of the notch and the menu bar. Not tested.
- **Property-based tests and fuzzing** for the console parser and the resource readers. No check
  covers them yet.
- **Specular aliasing and occlusion.** Waiting on $phong and envmap-mask specular support.
- **Temporal anti-aliasing.** An alternative to the current multisample writeback (O1). It changes
  the native-resolution image, so it needs the owner's decision first.

## Retail gap candidates

Found while mapping the terms (2026-12-05). Evidence is a Source SDK path, a cvar the installed
binaries expose, and a search of this repository's code. None is in
[retail-differences.md](retail-differences.md) yet; move each there before work starts, after
checking that file and open branches for a claim. Retail behaviour of each is **not tested** in
play.

| Term | Retail evidence | HL2-RS today |
| --- | --- | --- |
| Camera smoothing on stairs | Source SDK `game/shared/baseplayer_shared.cpp` `CBasePlayer::SmoothViewOnStairs`; client cvar `smoothstairs` | No stair view smoothing: the eye follows each step |
| Sound obscuring | Engine cvar `snd_obscured_gain_dB` | No obscured-sound attenuation |
| Gamepad rumble | Client cvar `cl_rumblescale` | None; `hl2-simulation` `screen_shake.rs` lists rumble as not in |
| Foot IK | Source SDK `game/client/c_baseanimating.cpp` (`CIKContext`) | No IK code. Whether installed models carry IK chains is not checked |
| Colour correction | Source SDK `game/client/colorcorrectionmgr.cpp`; which installed maps use it is not checked | Only the Color Correction option row; no rendering. May fall under effects work already in progress |

## Not in scope now

Multiplayer netcode and rollback, motion matching, path tracing and hardware ray tracing, and
adaptive triggers. HL2 retail does not use them, and they are not needed for the current focus.
