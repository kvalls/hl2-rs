# Responsiveness and reliability research

2026-12-04 · Research notes for [the design plan](DESIGN.md#responsiveness-and-reliability-2026-12-04).
The papers, talks and implementation examples describe general techniques. Their application to
HL2-RS is a proposal. Runtime outcomes and retail timing are **not tested** in this study.

## Priorities

1. **Measure input-to-display latency.** Frame pacing already has displayed-surface data. O51 asks
   how soon a particular input produces its first visible response, including on slow frames.
2. **Make loading responsive and recoverable.** Extend O49's existing transition measurements
   with time to first acknowledgement and tests that distinguish worker completion, world install,
   reveal and recovery. Use the existing localized loading UI and preserve the active world on failure.
3. **Require positive evidence in replay checks.** O52 starts with one map-transition replay.
   Prove the request and expected result both occurred before interpreting timing or state predicates.

## Game feel

- **Coyote time** accepts a jump briefly after the player leaves a ledge. A jump buffer accepts an
  early press before landing. Both can make controls feel more forgiving, and both change which
  inputs affect movement. The standard ground jump in Source SDK `game/shared/gamemovement.cpp`
  (`CGameMovement::CheckJumpButton`) requires a ground entity after its special-case branches.
  Keep this as a way to name a possible timing mismatch if one is reported. A retail edge test
  would need press offsets around ground loss and controls for ladders, water and held jump.
  [Celeste's published player controller](https://github.com/NoelFB/Celeste/blob/master/Source/Player/Player.cs)
- **Hitstop** briefly holds or slows action at contact, often through the participants' animation
  clocks. It emphasizes a physical beat. Pausing HL2-RS gameplay could change the timing of
  physics, NPCs, camera response and player input. Defer as a gameplay mechanic. Study the authored
  timing of retail contact cues if a specific impact feels weak.
  [Masahiro Sakurai on hitstop](https://www.youtube.com/watch?v=OdVkEOzdCPw)
- **Impact frame** here means a deliberately emphasized image or pose at contact. An effects
  animator might use a high-contrast drawing for a frame or two. A 3D game can use the contact
  pose and effect onset. The image can read clearly at normal playback speed while game time
  continues. For a named HL2-RS fidelity issue, compare a brief retail capture for contact,
  viewmodel pose, material response and sound. Defer new flashes and presentation effects.
  [Mariel Cartwright's GDC animation talk](https://media.gdcvault.com/GDC2014/Presentations/Cartwright_Muriel_Animation_Bootcamp_Fluid.pdf)
- **Perceived latency** is how long a response feels to the player. Measure physical input to first
  changed display output, and where relevant first acknowledgement to usable result. Immediate
  acknowledgement can improve how the wait feels even when completion takes the same time.
  Stable FPS alone leaves input sampling and present queue delay unmeasured. The direct-touch
  experiment shows why the measures matter. Its thresholds are specific to that setup. The
  first-person aiming study independently motivates testing the game's own input-to-output path.
  [Ng et al., direct-touch input](https://www.tactuallabs.com/papers/designingLowLatencyDirectTouchInputUIST12.pdf),
  [Spjut et al., first-person aiming](https://arxiv.org/abs/2105.10498)

## Interface and failure recovery

- **Optimistic UI** displays a provisional outcome before the operation confirms it, then
  reconciles with success or rolls back on failure. Showing a button press or loading plaque
  acknowledges that a request started. The map name and scene should reflect the installed world.
  A reversible local preview may be a good match for optimism. Prioritize truthful pending
  feedback for loading under O49.
  [React's `useOptimistic` reference and failure examples](https://react.dev/reference/react/useOptimistic)
- **Graceful degradation** preserves the core experience when some work fails or the system is
  overloaded. A missing map already leaves the previous world intact in the console-map replay.
  Check the same recovery through asynchronous failure and retain the existing menu/loading
  presentation until the authoritative result is available. Graphics cost remains under the
  player's configured settings.
  [Google SRE on graceful degradation](https://sre.google/sre-book/addressing-cascading-failures/)
- **Progressive disclosure** gives common controls and status the primary view, then provides
  specialist details on demand. The options and loading UI already have separate places for
  configuration and diagnostics. Keep ordinary loading status concise and use the console for
  detailed causes. A wider Options reorganization has no concrete task failure to justify it.
  [Jakob Nielsen, Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/)
- **Information scent** is the cue that helps a person predict what they will find after taking an
  action. An accurate label, current stage or specific error can help a player choose where to go
  or how to recover. Review whether the installed localized stages explain the wait and whether
  the console identifies the failed map and reason. Test confusion on this one route before
  considering broader UI changes.
  [Pirolli and Card, Information Foraging](https://doi.org/10.1037/0033-295X.106.4.643)

## Concurrency and evidence

- **Liveness** says that something expected eventually happens under the stated execution
  assumptions. Once a map request is accepted, it should reach a usable success or a defined
  failure or cancellation while the event loop is running. A test deadline detects a failed
  progress check under the test conditions. A slow worker and a deadlock require different diagnoses.
  [Alpern and Schneider, Defining Liveness](https://ecommons.cornell.edu/entities/publication/2ed32f4f-cc5c-413b-ba16-5498641f1939)
- **Deadlock freedom** excludes a standstill caused by participants waiting on one another.
  Some work making progress still permits a particular request to starve. Review the loader
  wait dependencies if the trace shows a stall. In particular, the event loop must stay able to
  poll while workers rely on results being consumed. Check slow and disconnected worker paths
  separately from contention. A finite replay provides evidence about the exercised schedule.
  [Lamport on deadlock freedom and starvation](https://lamport.azurewebsites.net/pubs/dijkstra.pdf#page=12)
- **Linearizability** means concurrent operations appear to take effect at points between their
  calls and returns, respecting the real-time order of operations that did not overlap. Apply
  the reasoning to a small map-publication contract. Once the current request commits a new
  world, an obsolete completion cannot replace it or report success for it. Test an older
  background job finishing after a replacement request and inspect map identity and terminal
  outcomes. Whole-runtime linearizability would require a precise specification and separate evidence.
  [Herlihy and Wing, Linearizability](https://www.cs.columbia.edu/~wing/publications/HerlihyWing90.pdf)
- **Vacuously true** describes a universal assertion that passes because it has no cases to check.
  Rust's `Iterator::all` returns true for an empty iterator. A check such as “every accepted load
  reached a terminal state” would pass with zero accepted loads. Assert the expected request ID,
  map pair or sample count first. Include an empty-input negative control, and keep deliberately
  empty cases explicit. The existing console-map replay already asserts exact failure count and
  named snapshots, so use those anchors when extending coverage.
  [Rust `Iterator::all`](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.all)
