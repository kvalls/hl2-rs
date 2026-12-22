# Map extension backlog

Tasks for `plugins/hl2-map-extensions` from the owner's request of 2026-12-22: shared fixtures, openings in curved walls, lamps with switches, one material and window vocabulary, handles. They are listed in the recommended order. Causes come from reading the code at `391c7064`. Nothing was tried in the game except the button check in task 10.

Short paths: `ext/` is `plugins/hl2-map-extensions/src/`, `kit/` is `plugins/hl2-map-extensions/entities/`, `edit/` is `plugins/hl2-map-edit/src/`, `host/` is `crates/hl2-bevy/src/`, `sim/` is `crates/hl2-simulation/src/`. "The map file" is `plugins/hl2-map-extensions/maps/d1_trainstation_02_ext.jsonc`.

## Who owns what

One owner each, so that no two tasks solve the same thing:

- **Geometry** (2, 3, 4, 14) says where the surfaces of a wall, floor or ceiling are, and shapes the hole.
- **The window template** (6) says what fills the hole: shape, bars, panes, frame, motion.
- **Looks** (5, 13) say how a material appears: tint, opacity, gloss, glow.
- **Handles** (7) add only the handle.
- **Lamps** (8, 9, 11, 12) own light that changes: circuits, breaking, switches, effects.
- **Buttons** (10) are a retail feature of the core. Lamps only use them.

## Tasks

| ID | Task | Needs | Size | Status |
|---|---|---|---|---|
| 1 | Shared fixtures that look right on any wall | none | M | open |
| 2 | One opening geometry for outer walls; the left window takes the right one's design | none | L | open |
| 3 | The room side of an opening follows the room's wall | 2 | L | open |
| 4 | Room doors, stairwells, ladder hatches and outside stairs use the same geometry | 3 | M | open |
| 5 | One look for every material a file places | none | L | open |
| 6 | One window template | 2, 5 | L | open |
| 7 | Handles on doors and windows | 1, 6 | L | open |
| 8 | Lamp circuits: baked light that turns on and off | 1 | L | open |
| 9 | Lamps that break | 8 | M | open |
| 10 | Map buttons work as in retail | none | M | open |
| 11 | Wall switches and buttons for circuits | 9, 10 | M | open |
| 12 | Lamp effects | 9, 11 | L | open |
| 13 | Looks on props, model doors and static props | 5 | L | open |
| 14 | Wavy rooms, curved floors and ceilings | 4 | L | open |

Tasks 1, 2, 5 and 10 can start in any order. 5 and 8 both change the light bake and the live swap, so do not work on them at the same time.

### Every task

- Follow [plugins.md](plugins.md) "Rules". Core changes must make sense without this plugin.
- `map_ext reload` applies the change live and gives the same result as a full load.
- A file that does not use the new keys builds what it built before, except for the defaults a task changes on purpose: unmirrored fixtures (1), window frames that follow their wall (2) and handles (7). Unused features cost no frame time.
- Keys of a fixture (`circuit`, `health`, `off`, `effects`, `switch`, `look`) may be set in its descriptor or where it is placed. The placed one wins.
- Unknown or misspelt keys are errors that name the place.
- The key reference at the end of the map file and the `hl2-map-ext` skill are updated.

### 1. Shared fixtures that look right on any wall

- **Do:** Move `tv.plasma`, `clock.hands`, `thermometer`, `bench.sauna`, `table.plain`, `dome.bay` and `passage` out of the map file into `kit/`. Put the TV and its `glow.screen` light into one fixture, and the clock and its hands into one. Rename `dome.bay` to a dim dome lamp beside the normal one.
- **Do:** Place parts with one face frame (origin, right, up, out). `SurfaceFrame::point` (`ext/fixtures.rs`) always goes along the positive world axis, so `wall_min_y` and `wall_max_x` show fixtures mirrored.
- **Do:** Let a fixture part show a rectangle of a texture with the `picture` that door leaves already use. The TV picture is now placed by world position, so it only fits where it hangs today.
- **Keep it that way:** A test lists the ids a map file may keep private, each with a reason. Today those are `entry.tile` and `door.square`, which are fitted to this one facade. Any other private id fails and names the shared file. The skill (step 2 of "Adding props and fixtures") and the map file's reference now tell people to put one-offs in the map file; replace that advice with this rule.
- **Do:** Every struct a file can fill refuses unknown keys. Missing today: `Panel`, `GlassKit`, `EntityKit`, `RoomKit`, `Opening`, `Fixture`, `LampLight`, `StairsKit`, `LadderKit` (`ext/format.rs`), `Edit` and `TextureSpec` (`edit/edit.rs`).
- **Not here:** the TV's gloss stays in the map's `reflections` until 5.
- **Done when:** the TV and the clock are upright and unmirrored on all four walls and at two positions (unit test); the hall, sauna, `side2`, entry hall, bay room and the passages look as before; a new private fixture fails the test.

### 2. One opening geometry for outer walls; the left window takes the right one's design

- **Do:** Describe a wall by two lines, front and back: depth at points along it, straight between them. Flat, convex, hollow and S-shaped are then the same case. The hole, its sides, the window's frame and glass, their collision and the fit check all come from these two lines. The sides end on the lines; frame and panes are straight between their bars. The direction along the wall is a free axis, so the same code serves walls that curve with height, floors and ceilings (used by 14).
- **Replaces:** the test that refuses walls both convex and hollow (`ext/wall.rs:82`), the bend that refuses hollow and flat walls (`ext/arch/bend.rs:30`), the separate flat and curved branches of `line_openings` (`ext/compose.rs`), the fit check that looks only at the two edges (`ext/lower.rs`), and the cut that skips slanted brushes and faces in a building without a pose, arch or outline (`ext/compose.rs:64`). A wall with a profile is always carved. `follow_profile` goes away: the frame of a fixed window always follows its wall.
- **Do:** Give `square_arch` the design of `bay_arch` (trim, row heights, thin bars, shallow frame) on its flat wall. Fit the size to the arch in the brick texture there.
- **Not here:** the room side stays flat until 3. Bars and panes keep the fixed 3 by 3 grid until 6.
- **Done when:** unit tests cover flat, convex, hollow and S-shaped walls on every axis: the sides of the hole end on the two lines, solids are convex, and a frame that sticks out anywhere is refused. A wall without a profile and one with a flat profile build the same. In the game, `setpos -1341.34 -1323.81 0.03; setang -17.09 26.05 0` shows two windows of one design, and `setpos -1166.248 -1332.073 0.031; setang -60.786 14.305 0` shows the bay as before.

### 3. The room side of an opening follows the room's wall

- **Do:** Take the back line of 2 from the outline of the room behind, and cut the hole through all the wall pieces it crosses. The sides of the hole then run from curve to curve: `)))`, not `|))`.
- **Cause:** An opening must fit in one straight, axis-aligned piece of the room's outline (`on_straight`, `ext/lower.rs:257`), and slanted room walls are built without holes (`walls`, `ext/building/outline.rs`). So the map file replaces three facets of the round room by one flat edge.
- **Do in the map file:** In `bay_room`, put the corners (-66.4, 44.4), (-78.3, 15.6) and (-78.3, -15.6) back in place of (-76, 39) and (-76, -31), and set min x to -78.3. A facade's `thickness` now moves the wall of the room behind it (`behind_facades`, `ext/lower.rs`); it must not do so for a room with an outline.
- **Do:** Let a facade take its profile from a named room, also one of another building, converted through both poses. Use it for `bay_passage` in `square_window`, whose four points are a hand-made copy of `bay_room` in `square_bay`. A building is lowered without seeing the others today (`ext/compose.rs:41`). Report buildings listed in an order that would leave such an opening closed.
- **Replaces:** the matching of a room wall to a facade by one plane, and the separate filling above an arch on the room side (`arch_caps`), both in `ext/building.rs`.
- **Done when:** at `setpos -1097.42 -1300.30 64.03; setang 67.78 190.10 0` the sill's room edge has the same bends as the wall. In `square_bay` coordinates the wall just under the sill ends at x -69.5 for y 37, at -78.3 from y 15.6 to -15.6, and at -74.8 for y -24. No gap shows beside or above the arch, and `owned_square_stairs_reach_the_landing` still passes (it needs `-- --ignored`).

### 4. Room doors, stairwells, ladder hatches and outside stairs use the same geometry

- **Do:** Build the sides of doors between rooms (`interior_door`) and of stair and ladder holes (`open_cutouts`, both in `ext/building.rs`) with the function of 2, and remove their own versions. A door between rooms may then stand in a curved wall. Steps along the outside of a facade meet a curved wall without a gap (`ext/steps.rs`).
- **Do:** Refuse a sliding leaf that would stick out of a curved wall when open (`ext/slide.rs`).
- **Stay separate:** panes in a flat door leaf and the `cut` brush edit. They are holes in one flat box, not in a wall.
- **Done when:** one function makes the sides of every opening in a wall, floor or ceiling, a door between two round rooms has no gap or overlap (unit test), and the station's straight rooms build exactly what they built before.

### 5. One look for every material a file places

- **Do:** Wherever a file names a material (panels, glass, door pictures, fixture parts, stairs, `add`, `cut` and `paint` edits, the sides of `placed` brushes), accept a path as now or a look:

  ```jsonc
  { "base": "wood/wooddoor015a", "tint": [160, 60, 50], "opacity": 1, "gloss": 0.2, "glow": 0 }
  ```

  A key left out means "as the material is", so glass is clear by default. The A of RGBA is `opacity`, so there is one key for it. `gloss` is the reflection strength of today's `reflections`; `glow` is the self-illumination.
- **How:** Each different look becomes its own derived material in one core table that replaces `World.reflections` (decision D1). Two uses of one texture can then differ, which a table by material path cannot do. A derived material stands for its `base` wherever core or the bake looks something up by name: loading, `$surfaceprop` (footsteps, impacts, friction) and reflectivity (`ext/bake/scene.rs`).
- **Replaces:** `glow` lists by side, `rendermode` and `renderamt` on glass, and the `reflections` lines of the TV and the window glass. `reflections` stays for materials the file did not place, such as the map's own slab, items and weapons; a look wins over it.
- **First, as its own commit:** a door leaf with baked light ignores `rendercolor` and `renderamt` when drawn live (`host/rendering/brush_draws.rs:81`).
- **Rules:** A see-through added brush lets baked light through, as the map compiler does. Opacity below 1 on the map's own walls is refused, because nothing was compiled behind them. Changing only `gloss` keeps the baked light. On frosted (refracting) glass, tint colours what is behind it and `opacity` is refused.
- **Done when:** the bay window's glass can be tinted while the other windows and the station clock keep their look; changing each key live equals a load on a wall, a door leaf, a pane and a fixture; a tinted wall keeps its footstep sound; a glowing part keeps its glow in a turned building; draws and frame time on the map do not rise without new looks.

### 6. One window template

- **Do:** Describe a window once in `kit/`: `shape` (rectangle or arch), `casing`, `grid` or a list of `panes`, `glass`, and `motion` (fixed, turning or sliding). A map file only places it and may override `glass` (with its angle), size and motion. Windows in doors use the same panes.
- **Replaces:** three near copies of one sash (`kit/window.tilting*.sash.json`), the station's four-pane list written three times in the map file, the arch settings in the map file, two pane builders (`add_pane`, `add_cell` in `ext/placed.rs`), two frame builders (`ring` in `ext/leaf.rs`, `Trim` in `ext/arch.rs`), and the fixed 3 by 3 grid.
- **Keep:** the names of the panes, since map logic and live swaps use them.
- **Limit:** arched windows are fixed. An arch with a motion is an error.
- **Done when:** the station's windows and both arches are built from templates with the same panes, bars and names as before; a 2 by 4 arched window, a tinted tilting one and one with a single tinted pane need only a descriptor; breaking `bay_arch_0_glass_5` breaks one pane.

### 7. Handles on doors and windows

- **Do:** Every leaf that turns or slides gets a handle by default, unless its picture already shows one (decision D2): a lever on hinged doors, a small handle on windows (room side only), a flush pull on sliding doors. A knob and a push bar can be chosen. It sits in the middle of the edge away from the hinge and points away from that edge. On a sliding leaf that is the edge opposite to the way it slides, which stays in reach when it is open.

  ```jsonc
  "handle": false
  "handle": { "fixture": "handle.lever", "at": 44, "inset": 2.6, "angle": 0, "sides": "both" }
  ```

  `at` runs along the edge from its bottom or left end, `inset` away from it, and `angle` 0 is at a right angle to it. A leaf's descriptor or a placed opening may set any of them.
- **How:** Handles are fixtures made of boxes in `kit/`, drawn as part of the leaf's own model. They move and are lit with it, are not solid, and do not change its travel. The installed game has no model of a door handle alone.
- **Doors that are models** already have hardware: `handle` picks none, lever or push bar there, and a position is an error.
- **Painted handles:** `door.hinged` and `door.square` have one in their picture, so they get none unless a file asks for it. The picture's `handle` key becomes `painted_handle`, so that `handle` has one meaning, and `door.square` gets that key too. Its presence is what turns the default off.
- **Done when:** unit tests cover all four hinge edges, sliding and paired leaves; `false` gives exactly today's model; a handle on fixed glass or a passage is an error; in the game no handle blocks the player, shows through a wall, and `door.hinged` and `door.square` look as before.

### 8. Lamp circuits: baked light that turns on and off

- **Do:** Give a file named circuits, and let a lamp join one:

  ```jsonc
  "circuits": { "hall": { "on": true } }
  { "fixture": "lamp.wall.cage", "x": 182, "y": 80, "circuit": "hall" }
  ```

  Each circuit gets two relays, so that `ent_fire hall_off Trigger` and `ent_fire hall_on Trigger` switch its lamps: walls, props, and the lamp's own model. The relays hold the circuit's state: the one that matches `on` starts disabled, and each one, when it fires, disables itself and enables the other. `"off"` on a lamp names its unlit model. Set it on the shared domes and cages, the dim ones too, whose unlit models are installed. A lamp without `off` keeps its model when it is switched off.
- **Cause:** All lamps are baked into one layer with the rest of the light (`ext/bake.rs`), and their entities have no light style (`light_entities`, `ext/fixtures.rs`).
- **How, in core (first, as its own commit):** The renderer draws such layers for a loaded map, but a live swap must also carry them (`take_world_data`, `host/gameplay/world_swap.rs`), renumber their pages and count a page as changed when only its layers differ (`number_pages`, `host/world_swap/build.rs`), mark their styles as used and register the named lights (`sim/entities/late.rs`), and compose every new or changed page at the present style values (`host/rendering/lightstyles.rs`). `logic_relay` joins the classes a swap can add (`LIVE`, `host/world_swap/entities.rs:8`).
- **How, in the plugin (second):** One list says which parts a lamp has and which input turns each on and off; 9, 11 and 12 use it. Bake each circuit into its own lightmap layer, as compiled maps have them. Its lamps stay out of the baked light of props (`Gather::model`, `ext/bake.rs`), and their `light_dynamic` lights those props instead (no `_baked`). Faces that already have layers are skipped when relit (`faces`, `ext/bake/relight.rs`); an edit beside a circuit lamp must relight them too, with the circuit lamps of the files lit before, which `lights::all` (`ext/bake/lights.rs`) leaves out.
- **Keep in step:** Parts that a swap adds start in the file's state, and `light_dynamic` always starts lit. So after a load and after a swap the plugin sends each circuit's state to all its parts: the state before the swap, or `on` for a new circuit.
- **Limits, as in Source:** 32 switchable styles in a map and three on one face. A lamp that does not fit is reported by name.
- **Not here:** lamps without a circuit stay as they are, bounced light included (decision D3 is about those that can go out).
- **Known limit:** the bake ignores doors, open or closed, as the map compiler does. D3 takes away the bounced light behind a closed door, but not the direct light.
- **Done when:** with the circuit off, the room and its props equal a bake without that lamp and the lamp shows its unlit model, live and after a load; the same holds for a circuit that starts off, and for a lamp added to a circuit that was switched in play; a map file without circuits gives the same lightmaps as before; the bake time with two circuits and the cost of one switch are recorded.

### 9. Lamps that break

- **Do:** `"health": 5` on a lamp makes it breakable; without it the lamp cannot break, as now. A broken lamp shows its `off` model, or nothing if it has none.
- **How:** An invisible breakable box around the lamp takes the damage. It is a brush model without drawn faces, because core gives an entity hidden by its render mode no collision. When it breaks, it plays glass, turns the lamp's lit parts off and then kills them; a killed `light` alone leaves its layer lit. Each breakable lamp has its own layer from 8, so one broken lamp does not darken its circuit.
- **Broken look:** An entity of its own that starts hidden and that no relay switches. Breaking kills the lit and the unlit model and shows it. A reload brings back only killed entities (`host/world_swap/entities.rs`), so it kills the broken look first, which then comes back hidden.
- **Done when:** damage below `health` changes nothing; at `health` the light, the light on props and the lit model go out together; a broken lamp keeps its look and stays dark when its circuit is switched; two lamps of one circuit break separately; a reload brings a broken lamp back whole and in step with its circuit.

### 10. Map buttons work as in retail

- **Do in core:** Make `func_button` work as in the SDK (`game/server/buttons.cpp`): press with Use, touch or damage, delay, sounds, lock, movement, stay pushed or toggle. Let a live swap add and remove one (`LIVE`).
- **Cause:** It has no collision shape (`solid`, `sim/brush_solidity.rs`), so the player's use ray never reaches it. One hidden by its render mode (`d1_canals_12`) also needs collision while it is not drawn (`State::collides`, `sim/entities.rs`).
- **Checked in the game (2026-12-22):** Use, aimed at the suit case button of `d1_trainstation_05` from four sides, fires no output. The installed campaign has 74 such buttons in 21 maps. This is a retail gap by itself, listed in [retail-differences.md](retail-differences.md), and does not wait for the lamps.
- **Done when:** the suit case button opens the case and lights the suit; a locked button plays its locked output; a test over the installed maps lists the buttons that now stop the player's hull, and each is solid in the SDK too.

### 11. Wall switches and buttons for circuits

- **Do:** Shared `switch.wall` (plate and rocker made of boxes, the installed light switch click) and `button.wall`, placed like any fixture with `"controls": ["hall"]`. One switch may control several circuits, and a circuit may have several switches.
- **Do:** Any fixture or model becomes a switch with a `switch` key, which takes `mode` (`toggle` or `push`), `delay`, `sound` and `locked`. The part to press is a `func_button` from 10 around it, without drawn faces. A toggle press triggers both relays of the circuit, and only the enabled one fires.
- **Meaning:** "wired" means linked to its lamps. No cable is drawn.
- **Done when:** two switches of one circuit stay in step; a broken lamp stays dark; a circuit that starts off is lit by its first press; an installed prop with a `switch` key works as a button; each setting changes live.

### 12. Lamp effects

- **Do:** Optional `effects` on a lamp, all off by default, made of what retail lamps use: `beam` (light shaft, `point_spotlight`), `glow` (`env_sprite`), `halo` (`env_lightglow`), `sparks` on breaking (`env_spark`), `pattern` (flicker) and `cone` (light in a cone, `light_spot`). Each takes `true` or its settings: colour, brightness and size, length and width for `beam`, angles for `cone`, the pattern itself for `pattern`.
- **How:** The simulation has the first four but fills them only at map start, and the host loads their sprites only then (`load_map_sprites`, `host/effects/sprite_modes.rs`), so a live swap refuses them. Give each one spawn and removal path for both cases, load new sprites in a swap, add the classes and `light_spot` to `LIVE`, and stop drawing the beam of a removed spotlight. The bake learns the cone.
- **How:** Each effect joins the parts list of 8 with its own inputs (`LightOn`, `ShowSprite`). The halo has no on and off in Source, so it is removed or dimmed through `Color`. A lamp with a `pattern` needs its own layer from 8, as a breakable one does, with or without a circuit (D3 applies to it), and `light_dynamic` must follow a light style (`sim/dynamic_lights.rs`), or props would not flicker.
- **Note:** Source has no bloom for a single lamp. Its lamps use the glow and the halo, and the screen's bloom adds to them.
- **Done when:** a dome with `beam` matches the station's own at (-4319, -540, 161); effects go out with the switch and with breaking; adding, removing and changing the colour and size of each is live.

### 13. Looks on props, model doors and static props

- **Do:** `look` on any descriptor that names a model (furniture, model doors, window frames, lamps), or where it is placed: tint and opacity first, which the entities already support, then gloss and glow. The same for the map's own static props, chosen by model and position as `remove_static_props` does.
- **Done when:** one of two equal armchairs and one of two equal model doors is tinted, glossy or glowing alone, live and after a load; one tree of the map is recoloured; draws are recorded before and after.

### 14. Wavy rooms, curved floors and ceilings

- **Do:** Allow a room outline that bends both ways, by splitting its footprint into convex strips for the cut, floor, ceiling and slabs. Allow a `profile` on a floor or ceiling, and one that runs up a wall. Walls, partitions, ceiling fixtures and stair or ladder holes follow it.
- **Do:** Add a small test file with convex, hollow, S-shaped and flat walls and one that curves with height, each with a window and a door, a curved floor with a stairwell and a curved ceiling with a hatch. The station has no such room.
- **Done when:** that file shows no gaps from inside or outside, the player can walk its floors, and every opening in it uses the geometry of 2.

## Decisions (owner, 2026-12-22)

| ID | Decision |
|---|---|
| D1 | Core's table of reflection strengths becomes a table of material looks. |
| D2 | A leaf with a painted handle gets no other one by default. Everywhere else the handle sits in the middle of the edge. |
| D3 | Lamps that can go out (in a circuit, breakable or flickering) give no bounced light, as the map compiler does it. Their rooms are darker than now. |

## Left out on purpose

- Surfaces curved both ways, such as domes. Panes and simple solids cannot be flat there.
- Bent door leaves and sashes. They turn as one flat piece, so their frame is flat too; only the hole follows the wall.
- Glass that bends between its bars. Each pane is flat, so it breaks as one.
- Windows and doors in floors and ceilings. Only stair and ladder holes are cut there.

## Where each part of the request went

| Request | Task |
|---|---|
| Move brush-made fixtures out of the map file, and keep it so | 1 |
| Cutout follows the inner side, `)))` | 3 |
| Convex, concave and wavy; vertical and horizontal; floors and ceilings | 2 (geometry), 14 (rooms, floors, ceilings) |
| Same logic for windows, doors, ladders, stairs, frames | 2, 4 |
| Left window takes the right one's design, on a flat wall | 2 |
| Lamp health | 9 |
| Lamp effects | 12 |
| Switches and buttons | 8 (light that switches), 10, 11 |
| Tint, gloss, opacity and self-illumination on materials | 5; models 13 |
| Reusable window templates | 6 |
| Handles and knobs | 7 |
