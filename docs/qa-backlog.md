# QA and inspection backlog

Pending UI, input, timing, optional-plugin, and workflow items to inspect, test, and follow up on. This document is a checklist only: Source SDK behavior, installed game resources, and observed retail Half-Life 2 behavior always govern implementation, and original-game design prescriptions never override retail fidelity.

Provenance: distilled from a joint review of the fan-made game-design summary repository (`https://github.com/kociden/sakurai-skill`) against [GameUI conventions](gameui.md) and [validation notes](validation.md).

## Tracking

Every item starts `open`:

- `in progress (<agent>, <date>)`: actively being inspected, tested, or worked on.
- `partial (<date>): <checks and platforms run>; remaining: <what is left>`: record exactly which checks and platforms ran and which remain.
- `done (<date>, MODLOG "<entry title>")`: tied to concrete test, replay, or capture evidence (not merely the existence of an implementation).
- `won't fix (owner, <date>): <reason>`: owner decided against it.

## Items

| ID | Area | Next action | Item / gotcha | How to verify | Status |
|---|---|---|---|---|---|
| Q1 | UI / Localization | test | Packaged multi-locale x viewport UI matrix: cross one installed wide-label locale (e.g., French, German, or Russian) and one CJK locale with an awkward supported viewport, starting with confirmation dialogs, Options keyboard, and console Cut/Copy/Paste. | Packaged UI check asserting layout bounds and hit-testing, plus captured glyph screenshots for visual review (extending [GameUI conventions](gameui.md#0-conventions-for-ui-hud-and-localization-work)). | open |
| Q2 | UI / Input / Config | test | Interrupted-input and settings-persistence replay coverage: extend existing Options and console replays to exercise `Escape` during key capture, duplicate reassignment and reset-to-defaults, click release after popup dismissal or focus change, and saved settings across keep/revert and restart (preserving Source SDK and retail platform conventions). | Packaged Options and console replay assertions covering each interrupted sequence, keep/revert state, and post-restart config persistence. | open |
| Q3 | Timing / Clocks | inspect, test | Low- vs high-FPS timing independence and clock ownership: audit which clock owns each path—especially authored scene captions vs `hl2-debug` status captions and the `Console: Thinking...` to named status/reply handoff across pause or map change—and guard timing-sensitive paths against frame-rate dependence. | Run a representative replay at both low and high render-rate caps when touching timing paths, asserting elapsed time and event ordering within tolerance. | open |
| Q4 | Optional plugins | inspect | Case-by-case UX and debug-ergonomics inspection in existing plugins (`hl2-advanced-options`, `hl2-debug`): inspect non-ideal display/speaker contrast and audio legibility, live setting previews or presets, and debug toggle curation / selective visibility toggles without changing retail defaults. | Record concrete inspection findings (repro, expected behavior, source); propose any preview, preset, or toggle work separately once backed by a concrete finding. | open |

## Standing review and skill conventions

- **Concise skills with on-demand references:** Keep `SKILL.md` short as a routing hub and push detailed procedures or tables into `references/` loaded only when needed.
- **Evidence-paired reviews:** Every review finding should state one reproduction, one expected behavior, and its primary source (Source SDK, installed resources, or observed retail behavior).
- **Primary-source verification:** Treat distilled external summaries and checklists strictly as prompts for what to check; verify details against primary sources before acting.
