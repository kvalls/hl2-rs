# QA and inspection backlog

Pending UI, input, timing, optional-plugin, tooling, and Rust/Bevy items to inspect, test, and follow up on. This document is a checklist only: Source SDK behavior, installed game resources, and observed retail Half-Life 2 behavior always govern implementation, and original-game design prescriptions never override retail fidelity.

The inspection prompts draw on joint reviews of the [fan-made Sakurai summaries](https://github.com/kociden/sakurai-skill) and [BeautifulRust](https://github.com/morganlinton/BeautifulRust), using the project’s [GameUI conventions](gameui.md) and [validation notes](validation.md).

## Tracking

Use [task priority](DESIGN.md#task-priority). Run checks needed by the active task with that task. Queue unrelated inspections.

Every item starts `open`:

- `in progress (<agent>, <date>)`: actively being inspected, tested, or worked on.
- `partial (<date>): <checks and platforms run>; remaining: <what is left>`: record exactly which checks and platforms ran and which remain.
- `done (<date>, MODLOG "<entry title>")`: tied to concrete test, replay, or capture evidence (not merely the existence of an implementation).
- `won't fix (owner, <date>): <reason>`: owner decided against it.

## Items

| ID | Priority | Area | Next action | Item / gotcha | How to verify | Status |
|---|---|---|---|---|---|---|
| Q1 | P2 | UI / Localization | test | Packaged multi-locale x viewport UI matrix: cross one installed wide-label locale (e.g., French, German, or Russian) and one CJK locale with an awkward supported viewport, starting with confirmation dialogs, Options keyboard, and console Cut/Copy/Paste. | Packaged UI check asserting layout bounds and hit-testing, plus captured glyph screenshots for visual review (extending [GameUI conventions](gameui.md#0-conventions-for-ui-hud-and-localization-work)). | open |
| Q2 | P2 | UI / Input / Config | test | Interrupted-input and settings-persistence replay coverage: extend existing Options and console replays to exercise `Escape` during key capture, duplicate reassignment and reset-to-defaults, click release after popup dismissal or focus change, and saved settings across keep/revert and restart (preserving Source SDK and retail platform conventions). | Packaged Options and console replay assertions covering each interrupted sequence, keep/revert state, and post-restart config persistence. | open |
| Q3 | P2 | Timing / Clocks | inspect, test | Low- vs high-FPS timing independence and clock ownership: audit which clock owns each path—especially authored scene captions vs `hl2-debug` status captions and the `Console: Thinking...` to named status/reply handoff across pause or map change—and guard timing-sensitive paths against frame-rate dependence. | Run a representative replay at both low and high render-rate caps when touching timing paths, asserting elapsed time and event ordering within tolerance. | open |
| Q4 | P3 | Optional plugins | inspect | Case-by-case UX and debug-ergonomics inspection in existing plugins (`hl2-advanced-options`, `hl2-debug`): inspect non-ideal display/speaker contrast and audio legibility, live setting previews or presets, and debug toggle curation / selective visibility toggles without changing retail defaults. | Record concrete inspection findings (repro, expected behavior, source); propose any preview, preset, or toggle work separately once backed by a concrete finding. | open |
| Q5 | P3 | Rust tooling | inspect | Run an advisory pass with `-W clippy::redundant_clone -W clippy::undocumented_unsafe_blocks -W unsafe_op_in_unsafe_fn` on the pinned stable toolchain. | Inventory diagnostics and false positives from the macOS workspace and the existing Windows target, including Edition 2021 members. Use that evidence before proposing lint settings. | open |
| Q6 | P3 | Mutex recovery | inspect | Review poison recovery for `player_convex_cache` in `crates/hl2-simulation/src/` (physics, pushers, and NPC traces), `ascii_advances` and `wrapped` in `crates/source-ui/src/console/panel.rs`, and `Mixer::lock` in `crates/hl2-bevy/src/audio/mixer.rs`. | For each owner, identify what could be inconsistent after a panic and whether to rebuild, retain state, or propagate the error. Check audio callback constraints and add a targeted poison regression if recovery changes. | open |
| Q7 | P2 | Caption preparation | inspect, test | Verify the prepared-caption invariant across `CloseCaption::paint_filtered` and `paint_item` in `crates/hl2-ui/src/closecaption/paint.rs`. | Exercise width and font-metric changes, including paused and filtered captions. Verify invalidated rows are rebuilt before paint. Add a targeted regression if a reachable gap is found. | open |

## Rust and Bevy review reminders

- Explain the safety condition at each unsafe operation and check that callers establish it.
- Check retained data and allocation in hot paths. Read diagnostics in context, since a clone can be justified by ownership or scheduling.
- Check which system owns each state transition and which data a paused or filtered draw path consumes. Use `scripts/checks/architecture.py` for project boundaries and verify behavior with SDK and runtime evidence where applicable.

Decide on `clippy::dbg_macro` and `clippy::todo` separately after inventorying diagnostic tools, fixtures, and intentionally unfinished paths. Document eligible member manifests and expected noise before proposing either lint.

## Standing review and skill conventions

- **Concise skills with on-demand references:** Keep `SKILL.md` short as a routing hub and push detailed procedures or tables into `references/` loaded only when needed.
- **Evidence-paired reviews:** Every review finding should state one reproduction, one expected behavior, and its primary source (Source SDK, installed resources, or observed retail behavior).
- **Primary-source verification:** Treat distilled external summaries and checklists strictly as prompts for what to check; verify details against primary sources before acting.
