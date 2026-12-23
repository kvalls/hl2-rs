# Map extension backlog

Tasks for `plugins/hl2-map-extensions` from the owner's request of 2026-12-22: shared fixtures, openings in curved walls, lamps with switches, one material and window vocabulary, handles. They are listed in the recommended order. Causes come from reading the code at `391c7064`. Nothing was tried in the game.

Tasks 15 to 19 are from the owner's second request of the same day: map styles, the sky and the sun, and a `prompt` command. They were written from the code at `f5ce01b1`. Task 20 came later that day.

Short paths: `ext/` is `plugins/hl2-map-extensions/src/`, `kit/` is `plugins/hl2-map-extensions/entities/`, `edit/` is `plugins/hl2-map-edit/src/`, `host/` is `crates/hl2-bevy/src/`, `sim/` is `crates/hl2-simulation/src/`. "The map file" is `plugins/hl2-map-extensions/maps/d1_trainstation_02_ext.jsonc`.

## Who owns what

One owner each, so that no two tasks solve the same thing:

- **Geometry** (2, 3, 4, 14) says where the surfaces of a wall, floor or ceiling are, and shapes the hole.
- **The window template** (6) says what fills the hole: shape, bars, panes, frame, motion.
- **Looks** (5, 13) say how a material appears: tint, opacity, gloss, glow.
- **Handles** (7) add only the handle.
- **Map styles** (15) own the layering: which of several values for one setting wins. The other tasks only add settings to it.
- **Sky and sun** (16, 17, 18) own what is outside: 16 what is drawn there, 17 the light that comes from it, 18 the small scenery in it.
- **The `prompt` command** (19) belongs to `hl2-debug`, not to this plugin. It uses only console commands.
- **Lamps** (8, 9, 11, 12) own light that changes: circuits, breaking, switches, effects.
- **Doors** (20) own what an open door adds to that light.
- **Buttons** are a retail feature of the core: "Brush buttons" in [retail-differences.md](retail-differences.md). Lamps only use them.

## Tasks

| ID | Task | Needs | Size | Status |
|---|---|---|---|---|
| 1 | Shared fixtures that look right on any wall | none | M | done |
| 2 | One opening geometry for outer walls; the left window takes the right one's design | none | L | done |
| 3 | The room side of an opening follows the room's wall | 2 | L | done |
| 4 | Room doors, stairwells, ladder hatches and outside stairs use the same geometry | 3 | M | done |
| 5 | One look for every material a file places | none | L | done |
| 6 | One window template | 2, 5 | L | done |
| 7 | Handles on doors and windows | 1, 6 | L | done |
| 8 | Lamp circuits: baked light that turns on and off | 1 | L | done |
| 9 | Lamps that break | 8 | M | done |
| 11 | Wall switches and buttons for circuits | 9, brush buttons | M | done (2026-12-22) |
| 12 | Lamp effects | 9, 11 | L | done (2026-12-23) |
| 13 | Looks on props, model doors and static props | 5 | L | done |
| 14 | Wavy rooms, curved floors and ceilings | 4 | L | done (2026-12-23) |
| 15 | Map styles and `map_ext reload [style]` | 16, 17 | M | open: all but sunlight, which waits for 17 |
| 16 | The sky of a map file: 2D sky, sun disc, fog | none | M | done |
| 17 | Sunlight of a map file: the whole map relit | 8, 16 | XL | open: trial failed (2026-12-23) |
| 18 | Building in the 3D skybox | none | L | done (2026-12-23) |
| 19 | `prompt`: an agent carries out one request with console commands | none | L | done (2026-12-23) |
| 20 | Light that follows doors | 8 | L | done (2026-12-23) |
| 21 | NPC waypoints for what a file builds | none | XL | open: following the player up a ladder is not tested (2026-12-23) |

Tasks 17, 18 and 19 can start now, in any order. Number 10 was the retail buttons, now only in [retail-differences.md](retail-differences.md). 17 and 20 both change the light bake, so do not work on them at the same time.

### Every task

- Follow [plugins.md](plugins.md) "Rules". Core changes must make sense without this plugin.
- `map_ext reload` applies the change live and gives the same result as a full load.
- A file that does not use the new keys builds what it built before, except for the defaults a task changes on purpose: unmirrored fixtures (1), window frames that follow their wall (2) and handles (7). Unused features cost no frame time.
- Keys of a fixture (`circuit`, `health`, `off`, `effects`, `switch`, `look`) may be set in its descriptor or where it is placed. The placed one wins.
- Unknown or misspelt keys are errors that name the place.
- The key reference at the end of the map file and the `hl2-map-ext` skill are updated.

### 1. Shared fixtures that look right on any wall

- **Done (2026-12-22):** `tv.plasma` (with its light), `clock.wall` (with its hands), `thermometer`, `bench.sauna` and `table.plain` are in `kit/interiors.json`, `passage` in its own file, and `dome.bay` is `lamp.ceiling.dome.dim` beside the normal dome.
- **What later tasks build on:** x, y and z of a fixture go right, up and out of its surface on every wall. A part's `picture` is stretched over its front. A map file keeps only `entry.tile` and `door.square`; `ext/fixture_tests.rs` lists them with reasons and refuses others. Unknown keys are errors everywhere in a file.

### 2. One opening geometry for outer walls; the left window takes the right one's design

- **Done (2026-12-22):** A wall is two lines, front and back (`ext/wall/sides.rs`, DESIGN.md "Walls by two lines"): flat, slanted, convex, hollow and S-shaped fronts and backs in any mix, on any axis, along either tangent. The hole, its sides, the frame, the glass, their collision and the fit check come from them. A fixed window always follows its wall; `follow_profile` is gone. A building with a wall that is not flat is always carved. `square_arch` has the design of `bay_arch`.
- **Changed on purpose:** a `depth` left out is the middle of what fits, not of the facade's planes. The frame of an arched window must fit in the wall, and its trim is only as deep as the frame. A passage has no depth.
- **What later tasks build on:** `Wall::sides` takes a panel for each edge, so doors between rooms can keep the floor's panel on their sill. `Wall::stand` takes any area, so a sliding leaf can be checked over its whole way.
- **Left for 4:** a door between rooms still has its own box, and nothing solid fills the corners above an arch in the gap between two rooms.

### 3. The room side of an opening follows the room's wall

- **Done (2026-12-22):** The back line of an opening is the outline of the room behind it (`ext/lower/rounds.rs`), and the hole is cut through every wall piece it crosses (`walls`, `ext/building/outline.rs`), so `)))`, `)||` and `||)` all work for openings in a facade. `bay_room` has its three facets back. A facade's `thickness` no longer moves a room with an outline.
- **New key:** `profile_of` on a facade takes its front from a room of a building listed before it, as `bay_passage` does from `bay_room`. A wrong order is an error.
- **What later tasks build on:** `rounds::wall` gives the line of any room's wall on one side. `outline::walls` takes any convex volumes out of a room's sides.
- **Stays:** `arch_caps`, for arches in straight walls.

### 4. Room doors, stairwells, ladder hatches and outside stairs use the same geometry

- **Done (2026-12-22):** `Wall::sides` makes the sides of every opening in a wall, floor or ceiling. A door between two rooms stands in any wall, `)(`, `)||` or `||(`, and turns or slides there (`ext/building/doors.rs`). Steps outside a facade end on its curve (`ext/steps.rs`). A sliding leaf that would come out of a curved wall is an error. The station builds exactly what it built before, but for the texture of the round room's slanted walls, which was upside down.
- **Also changed:** an arch between two rooms has its corners closed and its trim as deep as its frame, as in a facade.
- **Limits:** a door leaf is flat, so a wall that runs aslant or is thin where it bends has no room for one; the error says by how much. A passage has no such limit.
- **What later tasks build on:** `Wall::solids` fills any outline from one side of a wall to the other. A stair hole in a room with an outline is still cut to the box around it, for 14.
- **Stay separate:** panes in a flat door leaf and the `cut` brush edit. They are holes in one flat box, not in a wall.

### 5. One look for every material a file places

- **Done (2026-12-22):** Wherever a file names a material it may be a look (DESIGN.md "Material looks"):

  ```jsonc
  { "base": "wood/wooddoor015a", "tint": [160, 60, 50], "opacity": 1, "gloss": 0.2, "glow": 0 }
  ```

  A key left out is as the material has it. Commands take `wood/wooddoor015a?tint=160,60,50&gloss=0.2`. The TV and the window glass have theirs in `kit/`; `glow` lists by side are gone, and `reflections` is for materials the file did not place.
- **Otherwise than decision D1:** there is no table of looks. A look is written into the material's name, so equal looks are one material and each place carries its own through files, live edits, batches and baked light. `World.reflections` stays as a table of strengths, which does not reach a look of the same material.
- **Light:** a colour is also that of the light handed on. What glows lights what is around, painted on a wall of the map too. What is seen through lets light in. `gloss` alone keeps the bake.
- **Refused, by the name of the place:** opacity below 1 on `cut`, `paint`, `repaint` and the walls, floors and ceilings of rooms, which have nothing behind them. On frosted glass opacity and glow are refused by the name of the material, and so is any look on water and moving two-layer effects.
- **Limits:** a colour painted live on an added brush reaches the light around it with the next load, as any other paint does. A glow on a brush spawned with `brush_spawn` lights nothing. An installed see-through material named by its path alone still stops light.
- **What later tasks build on:** `modkit_core::look` (`base`, `of`, `carry`) reads and writes such names, and `host/assets/look.rs` puts one on any material by name, so 13 can give one to a model's materials. `Edit::relights` says whether an edit needs a new bake.

### 6. One window template (done 2026-12-22)

- `kit/windows.json` holds the tilting windows and the fixed arch. Use `window.tilting.narrow` and `window.tilting.station` in place of the old sash ids. The station's four panes and the arches' shape and grid now live in their descriptors.
- `ext/window.rs` defines the frame, motion, casing and panes. `ext/contents.rs` applies the placement's size, glass, angle and motion settings. Arches are fixed. A grid or a list of panes can give individual panes their own glass and angle.
- `ext/bars.rs` builds frames for both fixed and moving windows and doors. `ext/placed.rs` builds all panes with `add_pane`.
- Grid overrides count from 1 at the bottom left as seen from the side that lists the opening. Entity numbers still count from 0 along increasing building x or y, bottom row first. On the station, `ent_fire bay_arch_0_glass_5 Break` breaks only the middle-left pane. Use `map_ext reload` to restore it.
- The map file's reference shows a 2 by 4 arch with one red pane. To tint a tilting window set its `glass` to the same descriptor.

### 7. Handles on doors and windows (done 2026-12-22)

- Every leaf that turns or slides gets a handle by default, unless its picture already shows one (decision D2): a lever on hinged doors, a small handle on windows (room side only), a flush pull on sliding doors. A knob and a push bar can be chosen. It sits in the middle of the edge away from the hinge and points away from that edge. On a sliding leaf that is the edge opposite to the way it slides, which stays in reach when it is open.

  ```jsonc
  "handle": false
  "handle": { "fixture": "handle.lever", "at": 44, "inset": 2.6, "angle": 0, "sides": "both" }
  ```

  `at` runs along the edge from its bottom or left end, `inset` away from it, and `angle` 0 is at a right angle to it. A leaf's descriptor or a placed opening may set any of them.
- Handles are fixtures made of boxes in `kit/handles.json`, drawn as part of the leaf's own model. They move and are lit with it, are not solid, and do not change its travel. The installed game has no model of a door handle alone.
- Model doors take `"none"`, `"lever"` or `"push_bar"` through the installed hardware group. They reject placement settings.
- A picture’s `painted_handle` replaces its old `handle` key. It keeps the picture facing the right way and suppresses extra hardware on `door.hinged` and `door.square`.
- Tests cover four hinge edges and slide directions, paired leaves, unchanged collision, lighting, overrides and invalid placements. The packaged station kept the painted doors, the sash carried its handle and the sliding pull stayed on the exposed edge. A walking replay crossed the open doorway.

### 8. Lamp circuits: baked light that turns on and off (done 2026-12-22)

  ```jsonc
  "circuits": { "hall": { "on": true } }
  { "fixture": "lamp.wall.cage", "x": 182, "y": 80, "circuit": "hall" }
  ```

- `ent_fire hall_off Trigger` and `ent_fire hall_on Trigger` switch the walls, the props and the lamp's own model. The relays hold the state: the one that matches it is disabled. `off` names the unlit model; the shared domes and cages have it, the dim ones too.
- **Core:** a live swap carries light layers, renumbers their pages and composes new ones at the present values. A layer's number is a `u16`; `LightStyles` grows with the highest one in use. A named `light` that comes late is switched with its style.
- **Plugin:** `ext/circuits.rs` has the one list of a lamp's parts and what turns each on and off (`PARTS`), the relays and the state. A switched part is named `<circuit>.<lamp>_light` and so on. `ext/bake/layers.rs` bakes the layers; how it works is in [DESIGN.md](DESIGN.md), "Light". `map_ext status` shows the layers, their faces and their memory.
- **State:** a swap leaves a circuit as it was switched, also when the file's `on` changed. `on` counts for a new circuit and after a full load.
- **Limits:** none of Source's (decision D6). Styles from 64 up belong to the extensions; those of the compiled map keep their numbers. Doors: see 20.
- **What later tasks build on:** 9 gives a lamp a style of its own; 11 triggers both relays, of which only the enabled one fires; 20 multiplies `LightStyles::value`, the one number per layer.
- Numbers are in [performance.md](performance.md), "Lamp circuits".

### 9. Lamps that break (done 2026-12-22)

- `"health": 5` on a lamp, placed or in its descriptor, makes it breakable; without it, or with 0, it cannot break. A broken lamp stays dark, whatever its circuit does, and shows its `off` model, or nothing if it has none. Bullets count half, as on any `func_breakable`: 5 is two pistol shots. It needs a `prop_dynamic` model and a light; it may be in a circuit or in none.
- `ext/breaks.rs` puts an unseen `func_breakable` of glass around the model (its shape and one unit). `OnBreak` turns the lit parts off and kills them, kills the unlit model and shows the broken look (`Part::breaking`, `ext/circuits.rs`). `<lamp>_glass` is its name.
- Each such lamp has a style of its own, after those of the file's circuits, and gives no bounced light (decision D3).
- `map_ext reload` brings the glass and the killed parts back, and `circuits::settle` hides the broken look and puts the lamp in step with its circuit. A change that restores nothing (`push`, a brush edit) leaves a broken lamp broken.
- **Limit:** two buildings of one map with the same `building_id` and such a lamp in the same place are reported, and the second lamp does not break.
- **What later tasks build on:** `sparks` of 12 is one more output of the glass; a lamp with a `pattern` can take its own style the same way (`_lamp`).

### 11. Wall switches and buttons for circuits (done 2026-12-22)

  ```jsonc
  { "fixture": "switch.wall", "x": 40, "y": 48, "controls": ["hall"] }
  "switch": { "mode": "toggle", "delay": 0.5, "sound": 14, "locked": false }
  ```

- `switch.wall` and `button.wall` are fixtures made of boxes in `kit/switches.json`. Any fixture with a shape becomes one with `"switch": true` or its settings; the place overrides single settings of the descriptor. Refused: a loose prop, a lamp with `health` (the button would take its damage), and a switch without `controls`.
- `ext/switches.rs` puts an undrawn `func_button` around the fixture (its shape and one unit). `toggle` triggers both relays of each circuit, and the disabled one does nothing, so all switches of a circuit stay in step. `push` triggers the relay away from the circuit's start and a relay `<circuit>~back_<button>`, which triggers the way back after `delay`; each press of a switch cancels the ones that wait, so the last press counts, and a live reload does not lose them.
- **Core:** a live swap adds and removes a `func_button`, with its sounds.
- "Wired" means linked to its lamps; no cable is drawn. The rocker does not move. After a live change of a circuit's `on` the lamps stay as they were, so the first press of a push button may change nothing.

### 12. Lamp effects

- **Done (2026-12-23):** `effects` on a fixture or where it is placed, the placed one winning effect by effect (`ext/effects.rs`; DESIGN.md "Lamp effects of map files"). Test file `plugins/hl2-map-extensions/game-tests/effects/`.
- **Decided, for the owner:** a lamp with a `pattern` gives no bounced light (D3); effects in the 3D skybox are left out; on a map loaded with no sun or glow a halo is hidden by brushes alone.
- **Limits:** the beam has the station lamp's keys; in a lit room it is faint, as an additive beam is.

- **Do:** Optional `effects` on a lamp, all off by default, made of what retail lamps use: `beam` (light shaft, `point_spotlight`), `glow` (`env_sprite`), `halo` (`env_lightglow`), `sparks` on breaking (`env_spark`), `pattern` (flicker) and `cone` (light in a cone, `light_spot`). Each takes `true` or its settings: colour, brightness and size, length and width for `beam`, angles for `cone`, the pattern itself for `pattern`.
- **How:** The simulation has the first four but fills them only at map start, and the host loads their sprites only then (`load_map_sprites`, `host/effects/sprite_modes.rs`), so a live swap refuses them. Give each one spawn and removal path for both cases, load new sprites in a swap, add the classes and `light_spot` to `LIVE`, and stop drawing the beam of a removed spotlight. The bake learns the cone.
- **How:** Each effect joins the parts list of 8 with its own inputs (`LightOn`, `ShowSprite`). The halo has no on and off in Source, so it is removed or dimmed through `Color`. A lamp with a `pattern` needs its own layer from 8, as a breakable one does, with or without a circuit (D3 applies to it), and `light_dynamic` must follow a light style (`sim/dynamic_lights.rs`), or props would not flicker.
- **Note:** Source has no bloom for a single lamp. Its lamps use the glow and the halo, and the screen's bloom adds to them.
- **Done when:** a dome with `beam` matches the station's own at (-4319, -540, 161); effects go out with the switch and with breaking; adding, removing and changing the colour and size of each is live.

### 13. Looks on props, model doors and static props

- **Done (2026-12-22):** `look` on a descriptor or where it is placed, and `look_static_props` for the map's own (DESIGN.md "Looks of models"). All four keys work on both.
- **Limits:** baked light and shadows take a looked model as it was, gibs have no look, and a model cannot be refused for a material that cannot show a key (refracting ones have no opacity or glow; the loader says so).
- **Draws** (d1_trainstation_02, 960 x 540, M1 Pro, bins per frame, plain to looked): armchair view 476.5 to 477.5, door view 633.6 to 635.6, poplar view 183 to 185; sorted draws unchanged.

- **Do:** `look` on any descriptor that names a model (furniture, model doors, window frames, lamps), or where it is placed: tint and opacity first, which the entities already support, then gloss and glow. The same for the map's own static props, chosen by model and position as `remove_static_props` does.
- **Done when:** one of two equal armchairs and one of two equal model doors is tinted, glossy or glowing alone, live and after a load; one tree of the map is recoloured; draws are recorded before and after.

### 14. Wavy rooms, curved floors and ceilings

- **Done (2026-12-23):** An `outline` may bend both ways (split into convex parts, `ext/building/footprint.rs`). Floors, ceilings and walls take a `profile` (`ext/profile.rs`, `ext/building/lining.rs`), which stands into the room off its box. Test file `plugins/hl2-map-extensions/game-tests/curved/`.
- **Walked (2026-12-23):** the game's player movement crosses the wavy floor and climbs the test file's stairs (`curve_tests.rs`). Its stairs start 8 units from a wall, too near to step on from the floor in front; the walk starts on the third step. Climbing its ladder in a game is **not tested**: the test harness cannot hold a movement key.
- **Limits:** a wall with an outline does not curve with height. Stairs need their floors level where they start and end; this is not checked. As before, the gap between storeys behind a stairwell or hatch side has a face but no solid.

### 15. Map styles and `map_ext reload [style]` (waits for 17)

- A map file lists other looks of its map. What it has at its top level is the look without a style, called `default` in commands:

  ```jsonc
  { "game": "hl2", "map": "d1_trainstation_02",
    "styles": [
      { "style": "night",
        "skybox": "...", "sun": {},                                   // 16, 17
        "materials": { "plaster/plasterwall034a": "plaster/plasterwall030a" },
        "reflections": { "maps/d1_trainstation_02/concrete/concretefloor019a_-2790_-988_73": 0 } } ] }
  ```

- **Still to do:** the light of a style's sun, with 17. Everything below, and its sky, sun disc and fog (16), is done (2026-12-22).
- **Which value wins:** a style says only what differs; its keys go over those at the top level, one by one. `null` takes a value back to the installed map's. Several files for one map may each have a part of a style, not the same key.
- **Decorate:** a style may hold what a map file holds; it is added after the files' own and uses the descriptors of its file.
- **Commands:** `map_ext reload [style]` and `map_ext load <file|folder> [style]` show that style, or none. A map change, a push and a brush edit keep the one in use. A name that no file has, or a material that is not installed, is an error and the running map stays. `map_ext status` names the style and the files that have it.
- **`materials`**, in a style or at the top level, replaces a material on the world, overlays, brush entities and what the files build, and takes along the variants the map compiler made of it for reflections and blends. A replacement may be a look of 5. Texture coordinates stay, as with a painted side. `reflections` are by exact name: a variant the map has for one place is named itself.
- `ext/styles.rs` reads and layers them; `Library::apply` adds a style's things after the map files and puts reflections and materials on last, so no light is baked again for them.
- **Core:** a live swap may change the materials of the map's own brush entities (`host/gameplay/world_swap.rs`, `repaint_own`), without the word style.
- **Limits:** baked light keeps the colour and glow of the old material. While materials are replaced, a brush edit builds the map again instead of changing one brush, and `brush_lift` refuses a side that shows a replacement. A brush that a style added or changed is changed in the map file, not by `brush_*`.

### 16. The sky of a map file: 2D sky, sun disc, fog

Done 2026-12-22. Keys at the top level of a map file and in its styles; all of them change live, without a new light bake:

  ```jsonc
  "skybox": "sky_day01_09_hdr",
  "sun": { "position": [165, 35],                                   // way the light goes and height, degrees
           "disc": { "material": "sprites/light_glow02_add_noz", "color": [237, 218, 143], "size": 8, "brightness": 0.7,
                     "glare": { "material": "...", "color": [255, 230, 180], "size": 24 } } },
  "fog": { "color": [223, 216, 173], "start": 512, "end": 20000, "density": 1, "sky": { "end": 20000 } }
  ```

- **2D sky:** the name of an installed sky (six materials, `skybox/<name>rt` and so on), or the path of one material for all six sides.
- **Sun disc:** `disc` is the map's `env_sun`, with its second sprite as `glare`; `false` takes either out, and a map without a sun gets one from `disc`. `position` moves the disc and, from 17 on, the light. `disc.position` moves the disc alone, because maps set the two apart: the station's disc stands 25 degrees high and its light comes from 35. Its colour is scaled to full strength when drawn, so a dark colour does not dim it; `brightness` does.
- **Fog:** the world's and, as `fog.sky`, the 3D skybox's. `color2` is what it is looking the other way, as many maps have it; `color` alone is that all round. `false` takes it out.
- **Shadows** under moving things fall away from `position`. A map that has them steeper than its light keeps that slant, so they stay beside what casts them; none is flatter than 15 degrees. A map without `shadow_control` keeps shadows straight down, and the console says so.
- **Layers:** the installed map, then its files, then the style, key by key inside `{ }` too; `null` takes a key back to the map's.
- **Command:** `map_ext style` prints the running map's sky, sun and fog as these keys. Loaded as printed they change nothing.
- **How:** `ext/outdoors.rs` rewrites the map's own entities, so a load needs nothing more. A live swap carries changed `env_sun`, `env_fog_controller`, `sky_camera`, `shadow_control` and sky name (`host/world_swap/outdoors.rs`); what inputs made of them in play (`TurnOff`, a colour, a fog change) stays where the map says the same as before.
- **Limits:** the light in the map stays as it was compiled until 17; the console says so when `position` is more than 15 degrees from it. Reflections keep showing the old sky, since the map's cubemaps are pictures made for it. The first sun of a map that had none loads the map again in place, since what hides it is built at load. The far clip distance of a map with fog (`farz`) stays.

### 17. Sunlight of a map file: the whole map relit

- **Trial (2026-12-23): stopped, not built.** On `d1_trainstation_02` (4944 faces, 589933 texels) taking the computed installed sun and sky off every face and adding them again, or a moved sun (pitch 35, yaw 200), takes 5.5 to 6.6 s beside the game (direct light and 64 looks at the sky; no bounced light; memory not measured). The time is well within the minute. The pictures are not right: with the installed sun and sky removed, walls show black columns and patches, because the computed light is more than the compiler's there, and they stay as dark and blue patches under the moved sun. So the present way cannot be taken off what the compiler made, and the installed values only give the installed picture because nothing changes.
- **For the owner:** two ways remain, each larger than this task: find every difference between this bake's shadows and the compiler's (what casts, sample points, sky looks), or bake all light of the map anew, lamps too, and accept that the default style then no longer equals the installed light. Recommended: the first, as its own task, starting from the black column on the station's courtyard wall at (-3000, -1100).
- **Second round (2026-12-23): two attempts, both failed; open.** Painted alone, the computed
  installed sun looks like the installed wall, except for large shadows the installed light does
  not have. (1) *A missing part of the compiler's rule:* a sky look goes on in the 3D skybox
  (Source SDK `utils/vrad/trace.cpp`). Built and kept, with a test; on the station it changes
  little (texels where the computed sun and sky exceed the installed light: 35187 to 35032 of
  523183). (2) *Another shape for props:* their triangles as drawn instead of the collision
  hulls. All triangles: that count falls to 25345, but a wall the installed light has in the
  sun is all in shadow. Without `$alphatest` and `$translucent` meshes: 38446, worse than the
  hulls. A whole-wall shadow lowers the count, so the count alone does not decide; the pictures
  do. Without any prop shadow one false shadow on the hotel wall stays, so brushes or terrain
  cause part of it. What casts it is not known.
- Static props (`.vhv` colours), the leaf samples and world lights that light characters, the disk cache and clean-up were not started.

- **Do:** `sun` also takes `color`, `brightness` and `spread`, and `sky_light` a colour and brightness for the light of the open sky. The light of the whole map follows them and `position`: walls, ground, static props, props and characters.

  ```jsonc
  "sun": { "position": [165, 12], "color": [255, 150, 90], "brightness": 500, "spread": 0.5 },
  "sky_light": { "color": [90, 110, 160], "brightness": 60 }
  ```

  They are the keys of `light_environment` in its own units, so the installed map's values can be written down as they are.
- **Cause:** The sun and the sky's light are in the lightmaps, in the light of static props and in the samples that light moving things. The bake reads both from the compiler's record (`lights::all`, `ext/bake/lights.rs`) and relights only what lies near a change (`ext/bake/relight.rs`).
- **How:** The present way, what came before taken away and what comes now added, applied to every face, static prop and sample. The sky faces and the lamps stay as compiled. Lamps of 8 have their own layers and are not touched. Then the bounced light, as the map compiler does it.
- **First, as a trial:** relight the station with the installed values and compare it with the installed light, then with the sun moved. Record the time and the memory. Go on only if the first looks the same in play; report to the owner if one style takes more than about a minute.
- **Time:** It runs beside the game on the free cores, and the map changes in one step at the end, with no more than the hitch of a reload today.
- **Kept on disk (decision D5):** the finished light of a style lies in the user's cache folder, one file for each map and style, so the second time only reads it. The files of several styles stay side by side: with `sunset` and `night` both baked, going from one to the other bakes nothing, and changing or removing one leaves the other's file alone. The file names what it was made from: the map, `sun`, `sky_light`, and whatever in the map files and the style changes the light (shapes, lamps, materials). If any of that differs, it is baked again and the new file takes the place of the old one. A new 2D sky, sun disc or fog alone keeps it, since none of them gives light.
- **Clean-up:** at each load and reload, beside the game, files are deleted whose style or map is gone, that an older version of the bake made, or that were not used for 30 days. Above a size limit the longest unused go first. The plugin deletes only files it made, and never the one in use. `map_ext status` shows the number and size.
- **Limits:** the sun does not move while playing; a style is one time of day. Reflections stay those of the installed map. The station's lamps burn in every style, unless they are in a circuit (8).
- **Done when:** the installed values give the installed picture; a low sun throws long shadows in the right direction, indoors through windows too; a character is lit like the wall beside them; brush edits made in that style match it; going back to `default` restores the installed light exactly; with `sunset` and `night` baked, going back and forth bakes nothing; changing the sun of `night` twice bakes only `night` and leaves one file for it, and removing `night` deletes only its file; changing only the 2D sky bakes nothing; time, memory and cache size are recorded.

### 18. Building in the 3D skybox

- **Done (2026-12-23):** `"in": "sky"` on buildings, brush edits, static prop entries and the new `models` list; `brush_* look` acts on the skybox (DESIGN.md "Building in the 3D skybox").
- **Checked in the game (2026-12-23, `game-tests/skybox`):** a tower in the station's skybox from two places, `brush_info look` on it, a style that adds a second one and takes it away again, and `map_ext clear`. The game reports a skybox prop removed; which silhouette goes was not confirmed by eye.
- **Limits:** a brush command given by six numbers means the map; circuit lamps there stay lit; panes and leaves lose entity render keys (tint and opacity of a look written into the material stay).

- **Do:** Buildings, brush edits, fixtures and models in the 3D skybox with the same keys as in the map: `"in": "sky"` on a building, a `brushes` entry or a model. Coordinates and sizes are those seen from the map; the plugin makes them smaller by the scale of the map's `sky_camera` (16 on the station) and puts them there. `remove_static_props` takes props of the skybox out. It works in map files and in styles.
- **How:** What is built there is marked as background in faces, overlays, models and entities. Today everything the plugin makes is marked as map, and carving and the overlays skip the skybox (`ext/angled.rs`, `ext/overlays.rs`). A swap clears the list of background entities for what it adds (`read_models`, `host/world_swap/build.rs`). Thickness, texture repeat and lamp reach shrink with it.
- **Rules:** Nothing in it is solid, can be used or takes damage: doors there do not open, and glass is one pane. A map without a 3D skybox gives an error.
- **Commands:** the `brush_*` commands take the skybox when the crosshair is on it, and say so.
- **Not here:** the 3D skybox of another map. A map without one cannot get one, since its compiled visibility has no place for it.
- **Done when:** a tower added to the station's skybox stands where its map coordinates say, seen from two places; it has the light and the fog of its neighbours; it is never drawn in the map itself; an added and a removed one work live and equal a load.

### 19. `prompt`: an agent carries out one request with console commands

- **Done (2026-12-23):** `plugins/hl2-debug` (DESIGN.md "One request to an agent"). A second
  tool, `look`, shows the snapshot's pictures. Three more, `files`, `read_file` and
  `edit_file`, reach the running map's extension files and nothing else (owner, 2026-12-23,
  replacing D4's "no access to files").
- **Tested (owner, 2026-12-23):** with Claude. The request starts only from the local console
  or a bound key, on purpose, so no script can run this check. Windows **not tested**. No
  console command hangs a lit lamp on a wall; an agent can add one with `edit_file` in the
  map file, which was not tried.

- **Do:** `prompt make this wall brick and add a lamp over the door` starts a short session of an installed command line agent, which does it with console commands in the running game, answers in the console and ends. Optional: without a chosen agent the command prints how to set one up.
- **Possible:** yes. Claude Code (`claude -p`) and OpenCode (`opencode run`) run one request without a window. Claude Code takes limits on its tools as arguments; how to limit those of OpenCode is to be tried. Codex and Antigravity were not looked at. What is needed in the game exists: `agent_rcon`, the snapshot of `say_context` (what is under the crosshair, the view, the entities), `agent_status`, and answers through `say`.
- **How:**
  1. `prompt` takes the same snapshot as `say_context`, so "this" and "here" mean what the player looks at.
  2. It starts the agent beside the game with a short fixed instruction, the folder of the snapshot and the list of commands. The text is passed as one argument, never through a shell.
  3. The agent has one tool: a helper that sends a console command and returns its answer. It reads the answer and corrects its own mistakes.
  4. The status line shows that it works, and its last answer comes as `say`.
- **Commands:** `prompt <text>`, `prompt_cancel`, and `prompt_agent <none|claude|opencode>` (stored, `none` by default). One at a time; closing the game ends it. Limits on time (two minutes) and on the number of commands are settings.
- **What it may run:** every console command, cheats such as weapons and spawning included (decision D4), but for a short list kept in one table in `hl2-debug`: `quit`, `exec`, `bind`, `alias`, anything about RCON, and `prompt` itself. These end the game, outlast the request or get around the list. A cheat still needs `sv_cheats 1`, which the agent may set and then says so. It has no access to files, the shell or the web.
- **Who may start it:** only a person at the local console or a key they bound. From RCON, a config file or map logic it is refused, since it starts a program that costs money.
- **Undo:** the answer says how many `brush_undo` steps take the changes back.
- **Skill:** a separate `hl2-prompt`, not a part of `hl2-session`. That one is a long conversation that the agent leads and may change the code; this one is set up once and then runs without it. The skill finds the installed agents, tries one harmless request, sets `prompt_agent` and explains the limits. The fixed instruction and the list of commands lie beside it, and `hl2-session` links to them for the commands both use.
- **Rules:** Sign-in stays with the agent's own program; no key is stored or logged. README names the agents as optional programs. The skill and the command say that the text and the snapshot, picture included, go to the agent's provider.
- **Done when:** on the station the request above works from the console and from a bound key; text with quotes, `;` and `$(...)` arrives as text; a command that is not allowed is refused and the agent is told; `prompt_cancel`, the time limit and closing the game leave no process behind; without an agent the game starts, runs and costs as before; Windows is tried or marked **not tested**.

### 20. Light that follows doors

- **Do:** A closed door keeps light out and an open one lets it through, direct and bounced, for lamps that burn all the time and for those of a circuit. The baked light changes as the door moves.
- **How:** Light adds up, so no combination is baked, only its parts. The base is baked with every door closed. Each door adds a layer with what comes through it when it is open, one for each circuit that shines through it and one for all other light, the sky's and the sun's too. A layer counts as much as its lamps burn times how far its door is open. A layer covers only the faces it reaches.
- **Light through two doors in a row** needs a layer for the pair. Bake one only where it is bright enough to see; below that it is left out, and `map_ext status` says how many were.
- **Bounced light:** it adds up too, so the lamps of a circuit could keep theirs in their own layer. D3 took it away because it went through closed doors. Ask the owner again when this works.
- **Props and characters** stand in the same light as the walls: the samples they take it from get the same layers.
- **Which doors:** those a map file adds that let no light through. An open window changes nothing, as its glass lets light through when closed. The doors of the installed map come later, if at all: their light was compiled as if they were not there.
- **Not as in Source:** its compiler ignores doors, and its three layers on a face do not hold here (D6). A map without such doors costs nothing more and looks as before.
- **Approximate:** a half open door dims the whole patch of light and does not narrow it.
- **First, as a trial:** two rooms, one lamp and one door. Record the bake time, the memory, and the time of the frames while the door moves. Go on only if a moving door causes no visible hitch.
- **Done when:** behind a closed door the room equals a bake without that lamp, and with the door open one without the door; two lamps and two doors in any state equal a full bake of that state, but for light through both doors; a character in the doorway follows the walls; it holds live, after a load and after a saved game; the numbers of the trial are recorded for the station.

**Status (2026-12-22).** Opaque brush and model doors (`door.plain`) change the light on walls, floors, the map’s own faces and fixed props. Glazed doors such as `door.frosted` leave the bake unchanged as they move.

- See the door section under "Light" in [DESIGN.md](DESIGN.md) and the two-room and station trials in [performance.md](performance.md), "Light that follows doors".
- **Characters and loose props (2026-12-23):** every added room now has light samples of its own (every 64 units, at heights 40 and 88), with the same layers as its walls. A model standing in a room, or within 16 units of it, takes its light from them; everything else reads the map's samples as before. Checked in the game (`game-tests/doorlight`): a character and a crate behind a door are black while it is shut and lit while it is open.
- **Found on the way:** characters and props in a building with no facade were not drawn at all, as the visibility data culled them. Such a building now opens its bounds, as one with a facade does.
- **Choice to confirm:** a doorway's outdoor side keeps the map's samples, and the installed map's own samples are never changed.
- **Bounced light of circuits, for the owner (D3):** closed doors hold bounced light back now, so a circuit's lamps could bounce again, in their own layers. Left as D3 decided.
- **Not tested:** a saved game, as there is no save system yet. What a layer needs is in the map's entities and the doors' positions.
- **Not measured:** the frame time of reading the samples. Without a map file there are none.
- **Limits:** three doors in a row have no layer. In a scripted replay the light stays as at the load. A circuit's `light_dynamic` still reaches models through walls and doors.

### 21. NPC waypoints for what a file builds

- **Do:** NPCs walk through every room, door, staircase and ladder a file builds, out to the outdoors and on into the map's own routes, with no waypoints written by hand. The retail limits that stand in the way are lifted while the plugin is on (owner, 2026-12-23): the number of waypoints, and who may climb a ladder.
- **Now:** NPCs route over the map's node graph (`maps/graphs/<map>.ain`), and nothing adds nodes for built space. Seen in `d1_trainstation_02_ext`: an added `npc_barney` in the round room takes a follow goal and finds no path (`SCHED_FOLLOWER_RUN/TASK_GET_PATH_TO_TARGET`).
- **How:**
  1. First confirm that missing nodes are why that Barney stands still, and not the node search, the hull or the door.
  2. Sample the floors of the final geometry rather than each kind of room, so custom brushes, partitions, wavy walls and placed models count too. Keep the points where the hull stands.
  3. Add points on both sides of every door and opening, and at the foot, landings and head of every stair and ladder.
  4. Link points by moving the hull between them, as the engine links a map's hand-placed nodes (Source SDK `game/server/ai_networkmanager.cpp`). Doors count as passable where NPCs open them.
  5. Join them to the outdoors: points on the built ground and stairs outside every entrance, linked to each other and to the map's own nodes within reach, so routes run from any room to any old node.
  6. Do it on the worker of the live swap. A change to a wall or door relinks only what it touches; `map_ext clear` leaves the map's own graph as it was.
- **Limits to lift:** core keeps retail behavior unless a plugin asks, through contracts that name no plugin.
  - Waypoints: the route search refuses a graph over 1500 nodes (`npc/graph.rs`). Added nodes get their own allowance; the reader of the installed file keeps its limit. Measure search time with several thousand nodes and many NPCs.
  - Ladders: only `npc_fastzombie` can climb (`MoveCaps::for_class`). Let the plugin grant it to other NPCs. Check which models have climb animations; what one without them does is the owner's choice.
- **Also:** `map_ext status` says how many nodes and links were added and names the rooms no route reaches. A console command or `map_dump` shows nodes and links for checking.
**Status (2026-12-23): NPCs walk through what a file builds, and climbers go up its ladders.**

- On the station, the added Barney follows the player from the round room through the new rooms and down the stairs to the street entrance and on along the street. Sent by a `scripted_sequence`, he also walks from the street into the round room. After a live reload that moves a door, routes go through its new place (`game-tests/nav`).
- **Ladders:** a built ladder is three climb nodes (foot, head, landing). `npc_fastzombie` climbs it with its own animations. People (`PEOPLE` in the plugin's `ladder_climb.rs`) climb it with the game's (owner, 2026-12-23): the climbing quarter of Alyx's `ladderwork_climb` (`models/alyx_animations.mdl`), looped, reversed to go down, put on their skeletons by bone name and leant in onto the rungs. In a game Barney, a male and a female citizen and a fast zombie sent by a `scripted_sequence` go up a built ladder, and Barney comes down it (`game-tests/ladder`, `game-tests/ladder-people`; the citizens were watched once from files not kept).
  - Limits: no mounting or dismounting animation, so the character changes pose at once at both ends; hands and feet are not fitted to the rungs; going down is the same motion backwards. Characters that are not people do not climb, except the fast zombie, whose hands stop short of the rungs. People created while the map runs (`npc_create`, `npc_maker`) do not climb: the capability is given at map load. A live change that does not load the map again gives a new ladder no climbers.
  - Not chosen: `ladderwork_descend` (slides more than it climbs) and `vortigaunt_anims.mdl`'s `ep2_climb_ladder` (another skeleton: 5 bones in common). Counter-Strike: Source's models have no climb sequences.
- **Seen with:** `map_ext status` counts the added nodes and links and names the rooms no walking route reaches; on the station that is the attic (ladder only). `map_ext nav [radius]` lists the nodes around you and their links; there is no drawing of them.
- **Not done:** a reload links everything anew, not only what changed.
- **Chosen:** links are made in the movement tick, a few at a time, not on the swap's worker, as they need the game's physics. On the station that is 47 ms spread over 179 ticks (0.26 ms mean, 0.88 ms worst); until then routes use what is linked so far. A route that neither starts nor ends near an added node uses the map's graph alone. Added links are tried with the human hull and offered to hulls no larger.
- **Found on the way:** an NPC in added space was out of the visibility data's sight, as drawing was in item 20. Fixed for both.
- **Seen, not looked into:** when other NPCs are about, Barney leaves off following to fight or take cover, as he would in retail.
- **Not tested:** other maps, many NPCs on a large added graph, and a saved game.

- **Done when:** on the station, Barney follows the player from the round room through its doors, up the stairs and a ladder, out to the street and back; an NPC outside walks into the rooms; the map's own routes and scripted scenes behave as before; with no map file, routes and frame time are as now; a reload that moves a door or wall updates routes without loading the map.

### 22. Furniture NPCs use (done 2026-12-23)

- A fixture's `seats` are hints the game's actbusy uses; the spot is where a character stands
  before sitting back, clear of the furniture by the human hull. `seat_name` and `seat_group`
  name them per placement. Check: `game-tests/furniture`.
- The station: a citizen presses the plasma TV on (`hl2rs_press`, the game's button gesture over
  idle), watches from the couch, gets up and presses it off; others sit in the sauna and attic.
- Not done: NPCs using wall switches, stoves or bathtubs; new hints and goals of a live load.

## Where map styles are going (owner's draft idea, 2026-12-22; nothing decided, no task yet)

The ultimate goal of styles is time travel: one map at any time of day, in any weather and season.

- **Three kinds of style, used together:**

  | Kind | Values | What it changes |
  | --- | --- | --- |
  | Season | autumn (the installed look, the default), winter, spring, summer | foliage and ground |
  | Weather | such as clear, cloudy | 2D sky and precipitation |
  | Time | morning, day, evening, night | place of the sun or moon, and the 2D sky |

- **Commands:** `map_ext reload summer cloudy night_moon`, `map_ext reload winter clear morning`.
- **What fits already:** a style says only what differs from the top level (15), so several can be laid over each other.
- **Proposed, not decided:** a `kind` on each style, so that `map_ext reload winter` changes the season alone; an entry for a combination such as `cloudy night_moon`, since weather and time both choose the sky; an order for whatever else two kinds both set.
- **Needs first:** 17 (the light); the sky, sun disc and fog are there (16). Also missing: models swapped by style, for bare or snowy trees, and rain and snow (`func_precipitation`), which the game does not have yet.
- **Cost:** a light bake for each pair of weather and time that is used, kept on disk (D5). A season adds one only where its materials hand on other light.

## Decisions (owner, 2026-12-22)

| ID | Decision |
|---|---|
| D1 | Core's table of reflection strengths becomes a table of material looks. Done without a table: the look is in the material's name (task 5). |
| D2 | A leaf with a painted handle gets no other one by default. Everywhere else the handle sits in the middle of the edge. |
| D3 | Lamps that can go out (in a circuit, breakable or flickering) give no bounced light, as the map compiler does it. Their rooms are darker than now. |
| D4 | `prompt` may run every console command, other cheats included, without a setting. |
| D5 | The finished light of every style is kept on disk, several side by side. One is baked again when its style changes and deleted when that is removed or long unused. |
| D6 | The number of light layers is not held to Source's limits: a live map editor is beyond retail anyway. |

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
| Mixed walls, `)\|\|`, such as a door into the round room | 2 (geometry), 3 (facades), 4 (between rooms) |
| Convex, concave and wavy; vertical and horizontal; floors and ceilings | 2 (geometry), 14 (rooms, floors, ceilings) |
| Same logic for windows, doors, ladders, stairs, frames | 2, 4 |
| Left window takes the right one's design, on a flat wall | 2 |
| Lamp health | 9 |
| Lamp effects | 12 |
| Switches and buttons | 8 (light that switches), 11; retail buttons in [retail-differences.md](retail-differences.md) |
| Tint, gloss, opacity and self-illumination on materials | 5; models 13 |
| Reusable window templates | 6 |
| Handles and knobs | 7 |
| Custom map styles, `reload` with a style, sky setup in the default style | 15 |
| Seasons, weather and times of day, combined | draft: "Where map styles are going" |
| Sun position, colour, brightness and sprite | 16 (what is seen), 17 (the light) |
| 2D skybox as a material | 16 |
| 3D skybox customised like the map | 18 |
| `prompt` command and its setup skill | 19 |
| Baked light that follows doors and lamps | 8 (lamps), 20 (doors) |
| NPCs walk through what a file builds | 21 |
