# Objectives backlog

The [December playtest](non-retail-features.md#debug-objectives-timed-playtests)
covers playable changes from `968d4c3c` through `012cd179` inclusive. The current plan
(`cfg/playtest_14_12_26.json`) has 45 manual cards and six automatic checks; they run
in route order to limit map changes.
Keep visual and audio judgments manual even when a predicate can verify setup.

| Priority | Cards | Smallest useful check |
| --- | --- | --- |
| P1 | All manual cards | Keep the current caption available on demand after it fades. Let testers record pass or fail separately from skip in the timeline. |
| P2 | bank, wade, drop, bottom, rise | Match player water level and count entry and exit transitions. |
| P2 | motion, wake, carry | Check motion enabled and held prop identity before and after release. |
| P2 | zoom, toggle | Match suit zoom state and return to the original field of view. |
| P1 | All cards with a teleport | Anchor rule ([DESIGN](DESIGN.md#playtest-spawn-grounding-2026-12-16)): every `setpos` traces to a named subject, an entity origin or a harvested `getpos_feet` pair, with computed `setang`; audit counts unanchored cards. |
| P2 | All cards | Spawn check asserts settled feet within tolerance of the commanded `setpos` and samples inherited-position cards too; synthetic inside-solid/sunk/floating spawns must fail. |
| P2 | All cards | One screenshot per card from the spawn-check run, reviewed for subject framed and not clipped. |
| P2 | strip_on, strip_exit, coast | Compare suit charge, inventory and health against the task baseline. |
| P2 | scrape, geiger, coast | Report loop start and stop or click counts separately from perceived loudness. |
| P3 | cloud, fx, flicker | Locate repeatable views for single-strength Modulate, depth writes, strobe, fade, distort and hologram variants. |
| P3 | bind | Test unbindall only with isolated disposable bindings and verify restoration. |
