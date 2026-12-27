# Plugins

HL2-RS plugins are ordinary source-built Rust crates selected when the executable is built. There is no native library loading, hot unloading, scripting engine or package manager.

## Rules

These apply when you change `plugins/`, `apps/`, an extension contract or any optional or non-retail feature, including one in core. The architecture check only sees plugin crate and feature names, so following the rest is on you.

1. **Core test.** For every line added to core, ask: would it still make sense if this plugin had never been written? If not, it belongs in the plugin. Core holds no plugin settings, enum variants, control names, tokens, assets, debug state or tests. Renaming a leak does not fix it.
2. **Interaction check.** Before changing a plugin, check whether it reads, assumes or duplicates another plugin's data or behavior, today or through this change. Ignore hypothetical plugins. If it does, neither plugin may hardcode the other. Use the first that fits:
   1. an existing contract;
   2. a small new trait in core, if the concept passes the core test;
   3. the provider plugin's public contract, with the dependency declared and acyclic;
   4. an adapter crate selected by the application, as a last resort.
3. **New contracts.** Keep a trait small and about one kind of question, and prove it in core with a test using a fake contributor. Choose behavior at startup or on a settings change and cache the answer; per-frame state stays ECS data and systems on the Bevy side. Adding or replacing a plugin edits only the plugin and the application.
4. **State.** Plugin state is instance-owned, with no mutable globals. Validate plugin dependencies before gameplay.
5. **Selection.** Contributors coexist by ID and are selected explicitly. A conflict is an error, never last-registration wins.
6. **Omission.** Build features belong to the application. An omitted plugin adds no UI, commands, systems, assets or frame work, and its saved preferences survive.
7. **Validation.** Validate core-only, each-plugin and combined builds. Hypothetical future plugins do not authorize implementation.
8. **Review and report.** Before finishing, read `git diff -- crates/` and apply the core test to each hunk. End your report with `Plugin rules read: yes; exceptions: <none or list>`, and report each exception to the owner.

Worked examples:

- **Viewmodel framing (rule 2.2).** Both plugins needed the same data, and "weapon framing" makes sense with no plugins, so core gained `FramingProfiles`. The portrait and ultrawide data moved to `hl2-advanced-options`, and `hl2-debug` tunes whatever profile ids the policy offers.
- **Aspect labels (rule 2.1).** `hl2-debug` hardcoded labels for the other plugin's choices. `VideoExtension` could already name the current choice, so no new trait was needed.
- **FOV sliders (rule 1).** `hl2-ui` declared the optional sliders, and a rename would not have helped. Core gained the generic `CustomValue`, and the sliders moved to the plugin.
- **A hypothetical attachment plugin needing a weapon plugin (rule 2.3).** Attachments fail the core test, so the contract would belong to the weapon plugin, not core.

## Structure

Dependencies point one way: application (`apps/hl2rs`, package `hl2-app`) -> plugins (`plugins/*`) -> core (`crates/*`).

- Core never depends on, imports, feature-gates or registers a concrete plugin; `scripts/checks/architecture.py` enforces those names. It cannot detect feature knowledge under other names, so the rules above and review of `git diff -- crates/` cover that.
- The application owns the features `advanced-options` and `debug-tools`, both on by default, and injects what they select in `apps/hl2rs/src/main.rs` and `plugins.rs`.
- A plugin's portable code stays free of Bevy. Its optional `bevy` feature holds the host adapter, which may use the public `hl2-bevy` API.
- `hl2-simulation` stays independent of any engine.

| Plugin | Owns |
| --- | --- |
| `hl2-advanced-options` | Potato items below retail's lowest in Model, Texture, Shader, Shadow and Filtering; Advanced motion blur, Fit Display and the extra aspect choices, the 15-second keep-or-revert dialog (on an aspect-choice change), vertical and viewmodel FOV, `fov`/`fov_desired` 50..120 in the console (retail 75..110) |
| `hl2-debug` | `viewmodel_debug_mode`, `background_debug_mode`, the console command history saved across launches (`hl2-console-history.txt` next to the settings file; retail keeps it for one run), F1 statistics (shown or hidden is saved in `extensions.developer_overlay`; when a profiler runs, header rows give the `--profile` and trace state (idle until gameplay starts), elapsed time and trace size), `ai_enable [0|1]` (retail has only `ai_disable`), `background_force_default_blur [0|1]` and its `-` key, F2 flight shortcut, F3 loadout shortcut, F4 NPC and prop panel and its named variants (`npc_citizen_rebel` ...; retail `npc_create` takes entity classes only), the F10 `debug_quit` binding, `mainmenu`, `gameplay_console [0|1]` (the console opens over the running game without pausing it; saved in `extensions.gameplay_console`), `show_gameplay_console [0|1|2]` (hides it, shows its log alone, or opens it, whatever `gameplay_console` says), `exec` reading `cfg/` in the launch folder before the game's files (`Extensions::script_folders`), their tuning and presentation, non-retail console shortcuts (`Ctrl+R` reverse history search and `#HL2RS_Console_ReverseSearch`, `Ctrl+U/K/W/E/L`, `Ctrl+Backspace/Delete`, and macOS `Option` word / `Command` line navigation & deletion); agent drones (`drone`: a point of view an agent flies, its body, name and outline through walls, and its answers from cheap text to a full picture); the agent link (`agent_status <thinking|waiting|clear|text>` controls a temporary console status pinned at the bottom of the console until the next remote chat reply, `getpos_feet` prints the player feet origin as a paste-ready `setpos`/`setang` line for plan authoring (the F1 footer prints it), `setpos_eyes <x> <y> [z]` moves the player so that the eye is there (cheat), `ui_dump`: the UI state as one JSON line for a debugging agent following the console log or the remote console; `npc_dump [radius|id <entity>]`: live NPC AI, actbusy, and goal state as one JSON line; `map_dump [page <first_id>]` lists up to 12 loaded entities by ID and returns the next ID, and `map_dump near <x> <y> <z> <radius>` returns the closest 12 live entity origins in range and the total matching count; `prompt <text>`, `prompt_cancel`, `prompt_agent`, `prompt_time_limit`, `prompt_max_commands`: an installed command line agent carries out one request with console commands (non-retail-features.md); `agent_resume`: the launch arguments that restart at the same map, view and open menus; `say_context [text]`: a message to the agent with a picture and the state of that moment in a folder); screenshot geometry: every `screenshot` writes `<shot>.json` beside the image (the camera that drew it, the brush under the crosshair, and up to 48 visible brushes nearest first, one per line, with bounds, contents, side materials, texture repeat and image rectangle), and `debug_pick <x> <y>` names the brush a pixel of the last shot shows; `debug_geometry [0|1|2]` outlines and describes the brush (orange), prop (cyan) or NPC (yellow collider, red hitboxes) under the crosshair (2: and outlines every other one on the screen) |
| `hl2-map-edit` | Headless brush editing for map extensions: create, read, update and delete axis-aligned brushes with their collision, side materials, texture mapping and faces, as operations and as edit data, and box brush entities placed live; no Bevy; used by `hl2-map-extensions` |
| `hl2-map-extensions` | Map extension files (`maps/*_ext`) and building-block descriptors (`entities/`), `.json` or `.jsonc`: cut facade openings and rooms behind them, other looks of a map (`styles`), and brush edits (`maps/*_edits`); `map_ext` and `brush_*` console commands for live editing; off by default (`map-extensions`) |

`hl2-debug` also runs timed playtest plans, called debug objectives. They are a graph of
sequential steps and parallel groups with optional tasks, driven by
`objectives <load <path>|push <json>|start|pause|resume|skip [id]|previous|stop|clear|status>`
(local console, `+objectives` startup commands and RCON). The portable runner is
`objectives/`; the adapter is `bevy/objectives/`. It polls in `input()`, draws its card in
`present()`, and reports `render.simulation.debug_objectives`. A core-only build has no
objectives state, command or frame work, and an idle runner returns at once from every hook.
Two generic core services back it, both used by core itself:

- the public hint-card painter `hl2_ui::hud::key_hint`, which the retail key hint draws
  through;
- `Simulation::finish_trace`, which finishes the trace like the size limit does.

The user guide is `non-retail-features.md`; the design is `DESIGN.md` (Debug objectives).

With `sv_cheats 1`, `hl2-debug` registers
`spawn_at <class> pos <x> <y> <z> [pos <x> <y> <z> ...]`. It supports NPC classes and the F4 NPC variants,
loose pickups, world weapons and `prop_physics`. Optional key-value pairs are
`targetname <name>`, `additionalequipment <weapon>` and `clearance ground|air`
for an NPC, and `model <path>` for a physics prop. An absent model loads through the existing worker.

`hl2-debug` sends authenticated RCON `say` and `agent_status` text to the shared
gameplay caption panel whenever the console is closed (in gameplay, behind the main
menu, and over the gameplay pause menu while paused authored captions stay hidden and
frozen). Both use a white speaker label, the console's chat cyan and the existing
Source formatter. They remain visible with game captions off.

Enter `agent_rcon` in the local developer console to enable agent attachment
in an already running game. The command enables console logging and opens an
authenticated listener on `127.0.0.1`, or reuses one already bound there. The
`hl2-session` helper can invoke the same activation through a private
loopback request while the game is running. It verifies process ownership and
authenticates to RCON without changing the game window or map. Independently
launched games remain outside the restart supervisor.

Ordinary motion blur, flight, spawning, camera behavior and simulation mechanisms stay in core.

### Local chat mode

Ordinary launches start with `chat_mode 0`. The `hl2-session` greeting helper
selects mode 2 before announcing the connection. Mode 1 prefills `say ` for text alone. Mode 2 prefills `say_context ` for snapshots.
Type a message after it, or erase it to enter a command, `chat_mode 0` included.
The message is sent as typed, quotes and semicolons too, with a snapshot of what the player
sees (docs/non-retail-features.md, "Messages with a snapshot").
Ordinary `say` is retail's and sends the text alone.
Remote and scripted commands still execute through their regular paths.

## Contracts

| Contract | Location | Contributes |
| --- | --- | --- |
| `hl2_ui::extensions::Extensions` | per application instance | Console commands (a duplicate name is an error), session-only cvar values, layout addenda, localization placeholders, default bindings, after-apply handlers |
| `hl2_ui::extensions::VideoExtension` | through `VideoPolicy` | Frame and window sizing, projection, aspect and mode lists, blur selection and sliders (`CustomValue`), aspect choices (`AspectChoice`) |
| `hl2_ui::extensions::RenderBudget` | `VideoExtension::render_budget`, `below_lowest_token`, `is_below_lowest`, `set_below_lowest` | Work a policy gives up (flat sky, unfiltered sampling, plain materials, no shadows, further mips and levels of detail) and combo items below a Video > Advanced combo's lowest |
| `hl2_ui::extensions::Extensions::quiet_remote` | `Extensions` | Commands not logged when they arrive over the remote console (`sv_rcon_log`) |
| `hl2_ui::extensions::Extensions::select_console_input` | `Extensions` | Extra console keyboard shortcut hook (`ConsoleInputHook`) and optional search-prompt localization token |
| `Console::enable_live_console`, `place_live_console`, `draw_live_console` | `hl2_ui::console` | The developer console docked over the running game: while it can show (a game is played, no menu, load or movie over it) the console key and commands open it instead of the window, and it takes the keyboard and pointer without pausing. The contributor enables it, gives its top edge and draws it in its colors |
| `hl2_ui::extensions::StandardBackground` | `Extensions::select_standard_background` (one contributor) | Whether the menu background keeps its standard (4:3) blur artwork and field of view on wide frames |
| `hl2_ui::extensions::FramingProfiles` | `VideoExtension::framing_profiles` | Viewmodel framing profile ids and values; without one, every aspect keeps the retail view |
| `hl2_ui::config::StoredExtensions` | `video.extensions`, `video.advanced.extensions`, top-level `extensions` (settings of no Options section) | Plugin settings saved beside core fields; unknown keys survive, so old files keep their format |
| `hl2_bevy::extensions::RuntimeExtension` | `Application::runtime` | Input, UI, presentation, loading, map and config lifecycle, remote console chat, replay events, reports, screenshots being taken (path, size and the world camera), a camera shown in place of the player's while no camera of the map is in use (`view`) |
| `hl2_bevy::point_view::PointViews` | Bevy resource | One picture of the running map from any point (`ask`), plain or with the player's rendering; its cameras live one frame, nothing runs between requests |
| `hl2_bevy::loose_models::LooseModels` | Bevy resource | Installed models shown without an entity, tinted (`show`, `remove`), and their triangles once read |
| `Application::install` | `fn(&mut App)` | Bevy systems, render nodes and resources |
| `modkit_core::world_extension::WorldExtension` | `Application::world` | Edits to a decoded map on the loading worker, before gameplay, physics and draws are derived; space it opens where the map's visibility data says solid goes in `World::opened` (`OpenedRegion`: box and an anchor outside); the host never PVS-culls draws touching it, and an eye inside reads sky flags at the anchor; the brushes it adds may be labelled in `World::provenance` (`Provenance`: a path, a brush range, an optional `Frame`) for tools to name. `models` (`ModelShapes`) reads the collision pieces of an installed model when asked |

Runtime extensions are in place before startup settings are applied, so `startup` and the first `level_target` reach them. Their state belongs to the instance; do not add mutable globals.

Installed localization wins over a plugin's placeholder. Saved preferences stay in `Config` when a plugin is omitted, and video policy is never serialized.

Opaque events (`Effect::Extension`, the replay `extension` field, UI `Action::Extension`) must be claimed by returning `true`. An event no selected contributor handles is listed in `extension_rejected` in the report and fails the run.

## Known gaps

- `RuntimeExtension` is broader than the project's target: `Context` gives mutable access to `Simulation`, `Gameplay` and the console. Treat it as unstable. `Gameplay::insert_brush_entity` / `remove_brush_entity` add and remove a brush entity after load (a `BrushModel` local to its origin, its colliders and draws) for any editor or mod. `Gameplay::place_brush_entity` moves and turns one, a map's or a runtime one. `Gameplay::reshape_brush_entity` gives a runtime one a new shape. `Gameplay::edit_world` changes the map world in place (today: removing brushes), dropping their collision at once and queueing the changed surfaces, whose draws the host rebuilds next frame. `Gameplay::swap_world` makes the running map what the world extensions now make of it, given an extension that makes what it shows, and `Gameplay::take_world_swap` reports what changed or why it could not (DESIGN, "Live sets").
- One video policy can be selected; `Extensions::select_video` rejects a second. Selecting among several video contributors is not implemented, and `framing` and `projection` take the first contributor's answer.
- There is no declared-dependency or capability validation between plugins, because the two current plugins are independent.
- `cargo run` without packaging has no `weapon_blur.wesl` in its asset root, so run the packaged build for Advanced or Ultra blur.
- Plugin developer text in the F4 panel and debug overlays still has English literals, and the string audit does not scan `plugins/`.
- F4 usable-weapon resolution (`source_assets::animation::activity_names`) and the Props listing both start on background threads when a map is adopted, so opening F4 immediately after a load can briefly show the initial subset until both background scans finish. A generic prepare hook on the loading worker would precompute both earlier.
- Packaged replays assume both plugins, so other selections have no replay coverage.
- Debug objectives read the profiler status only in `present()`. Under `--no-hud`,
  `after_profile_warmup` therefore starts with gameplay and the card's capture row is absent.
  `func_button` presses have no per-entity state to observe, so there is no button predicate.
- Not gaps: the window-following frame, the projection parameter and the background-selection services stay in core as generic mechanisms, because they pass the core test.
- `modkit_core::ModPlugin` is an older, unused simulation contract, not this mechanism.

## Workflows

**Add a plugin.** Create `plugins/<name>` with a portable `register(&mut Extensions)` and, if needed, a `bevy` feature with its runtime extension or `install` function. Add a workspace member and an entry in `LAYERS`. Add an optional dependency and feature to `apps/hl2rs/Cargo.toml`, and inject it in `main.rs` and `plugins.rs`. Add its feature to `scripts/checks/check_plugin_selection.py` and to the known names in `scripts/build-bevy.sh` and the launcher's help. Extend the `.gitignore` whitelist narrowly for any new resource type. Core should not need an edit unless a contract is genuinely missing; change the contract generically in that case.

**Change or fix a plugin.** Edit the owning plugin and put the test beside the code. Portable behavior is tested without Bevy; adapter tests need the plugin's `bevy` feature, for example `cargo test -p hl2-debug --features bevy`.

**Enable or disable.** Choose with the launcher on macOS and Linux:

```bash
./launch-bevy.sh --plugins none
```

```bash
./launch-bevy.sh --plugins advanced-options
```

```bash
./launch-bevy.sh --plugins advanced-options,debug-tools
```

It rebuilds only when the selection differs from the current build. Without `--plugins` the launcher keeps the last selection, including across automatic rebuilds; the first build has both. `bin/build-bevy-info.json` records it, and an unknown name is an error. `--no-build` refuses a selection the existing build does not have. `scripts/build-bevy.sh --plugins <list>` builds without launching. On Windows use `scripts/build-bevy.ps1 -Plugins <list>`, then `launch-bevy.cmd`, which has no `--plugins` option. A plugin shader is packaged only when its plugin is selected.

**Replace a plugin.** Select another crate that provides the same contracts in the application's manifest and composition files. Core does not change. `crates/hl2-bevy/src/extensions.rs` tests an independent contributor this way.

## Checks

`scripts/checks/check_plugin_selection.py` builds core-only, each plugin alone and both, and fails if an unselected plugin appears in a dependency tree. It runs in `scripts/checks/validate.sh`. It only compiles each selection, so it does not prove runtime behavior, and warnings do not fail it. `scripts/checks/test_launch_plugins.py` covers the launcher's selection with a stand-in build.
