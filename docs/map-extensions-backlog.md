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
| 5 | One look for every material a file places | none | L | open |
| 6 | One window template | 2, 5 | L | open |
| 7 | Handles on doors and windows | 1, 6 | L | open |
| 8 | Lamp circuits: baked light that turns on and off | 1 | L | open |
| 9 | Lamps that break | 8 | M | open |
| 11 | Wall switches and buttons for circuits | 9, brush buttons | M | open |
| 12 | Lamp effects | 9, 11 | L | open |
| 13 | Looks on props, model doors and static props | 5 | L | open |
| 14 | Wavy rooms, curved floors and ceilings | 4 | L | open |
| 15 | Map styles and `map_ext reload [style]` | none | M | open |
| 16 | The sky of a style: 2D sky, sun disc, fog | 15 | M | open |
| 17 | Sunlight of a style: the whole map relit | 8, 16 | XL | open |
| 18 | Building in the 3D skybox | 15 | L | open |
| 19 | `prompt`: an agent carries out one request with console commands | none | L | open |
| 20 | Light that follows doors | 8 | L | open |

Tasks 5, 8, 14, 15 and 19 can start now, in any order. 15 and then 16 give the most for the least work: a new sky without a new light bake. Number 10 was the retail buttons, now only in [retail-differences.md](retail-differences.md). 5 and 8 both change the light bake and the live swap, so do not work on them at the same time; 17 changes the bake too. 5 and 15 both change where `reflections` are read.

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
- **Left for 5:** the TV's gloss is still in the map's `reflections`.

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
- **Limits (decision D6):** none of Source's. A map may have as many layers as it needs, and a face as many as reach it; the compiled map's own styles keep their numbers. The file format's three on a face and 32 in a map are for compiled maps only. `map_ext status` shows the count and the memory. The layers are made, counted and switched by this plugin. Core already keeps a list of them for each face and only needs a wider number for a layer than its present byte (256 in a map), which is a change of its own.
- **Not here:** lamps without a circuit stay as they are, bounced light included (decision D3 is about those that can go out).
- **Known limit:** the bake ignores doors, open or closed, as the map compiler does. D3 takes away the bounced light behind a closed door, but not the direct light. 20 does both.
- **Leave room for 20:** how strong a layer shines is one number per layer, worked out in one place. 20 multiplies a lamp's number by how far a door is open.
- **Done when:** with the circuit off, the room and its props equal a bake without that lamp and the lamp shows its unlit model, live and after a load; the same holds for a circuit that starts off, and for a lamp added to a circuit that was switched in play; a map file without circuits gives the same lightmaps as before; the bake time with two circuits and the cost of one switch are recorded.

### 9. Lamps that break

- **Do:** `"health": 5` on a lamp makes it breakable; without it the lamp cannot break, as now. A broken lamp shows its `off` model, or nothing if it has none.
- **How:** An invisible breakable box around the lamp takes the damage. It is a brush model without drawn faces, because core gives an entity hidden by its render mode no collision. When it breaks, it plays glass, turns the lamp's lit parts off and then kills them; a killed `light` alone leaves its layer lit. Each breakable lamp has its own layer from 8, so one broken lamp does not darken its circuit.
- **Broken look:** An entity of its own that starts hidden and that no relay switches. Breaking kills the lit and the unlit model and shows it. A reload brings back only killed entities (`host/world_swap/entities.rs`), so it kills the broken look first, which then comes back hidden.
- **Done when:** damage below `health` changes nothing; at `health` the light, the light on props and the lit model go out together; a broken lamp keeps its look and stays dark when its circuit is switched; two lamps of one circuit break separately; a reload brings a broken lamp back whole and in step with its circuit.

### 11. Wall switches and buttons for circuits

- **Do:** Shared `switch.wall` (plate and rocker made of boxes, the installed light switch click) and `button.wall`, placed like any fixture with `"controls": ["hall"]`. One switch may control several circuits, and a circuit may have several switches.
- **Do:** Any fixture or model becomes a switch with a `switch` key, which takes `mode` (`toggle` or `push`), `delay`, `sound` and `locked`. The part to press is a `func_button` around it, without drawn faces, which a live swap must be able to add and remove (`LIVE`, `host/world_swap/entities.rs:8`). A toggle press triggers both relays of the circuit, and only the enabled one fires.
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

### 15. Map styles and `map_ext reload [style]`

- **Do:** A style is an optional file in `styles/`, beside `maps/` and `entities/`, laid over the map and its map files as a style sheet is over a page:

  ```jsonc
  { "style": "night", "game": "hl2", "map": "d1_trainstation_02",   // no "map": for every map
    "sky": {}, "sun": {}, "fog": {},                                // 16, 17
    "materials": { "plaster/plasterwall034a": "plaster/plasterwall030a" },
    "reflections": {} }
  ```

- **Which value wins:** the installed map, then its map files, then the style `default` for every map, `default` for this map, the named style for every map, and the named style for this map. The later one wins key by key, not section by section, so a style says only what it changes. `null` takes a value back to the installed map's.
- **Decorate:** A style for one map may also hold what a map file holds (`buildings`, `brushes`, `remove_static_props` and so on). They are added after those of the map files. In a style for every map they are an error.
- **`default`:** Sky, sun and fog may be set only in styles; in a map file they are an error that says so. Without a `default` file, the default style is the installed map as it is. No map file sets up a sky today, so nothing of that kind has to be moved. What moves to the station's `default` style is its map-wide `reflections`, but not the lines of the TV and the window glass, which 5 turns into looks.
- **Commands:** `map_ext reload [style]` reads the files again and shows that style, or `default` when none is named. `map_ext load <file|folder> [style]` does the same. A map change keeps the style in use. A name that no file has is an error that lists those there are, and the running map stays as it is. `map_ext status` names the style and its files. `map_ext style` prints the map's present sky, sun and fog as a style to start from, as `map_ext wall` does for a building.
- **`materials`:** Replaces a material everywhere on the map and on what the files build. A path now, and a look of 5 or 13 once those are done.
- **Done when:** `reload night` and then `reload` give exactly the map from before, with the same dump and lightmaps; `night` live equals `night` after a load; two styles that set different keys of one section both count; an unknown key, style or material is an error naming the file; a set without styles builds, costs and looks as before; the station's reflections look the same from `default`.

### 16. The sky of a style: 2D sky, sun disc, fog

- **Do:** What is drawn outside, all of it live and without a new light bake:

  ```jsonc
  "sky": "sky_day01_09_hdr",
  "sun": { "position": [165, 35],                                   // direction and height, degrees
           "disc": { "material": "sprites/light_glow02_add_noz", "color": [237, 218, 143], "size": 8,
                     "glare": { "material": "...", "color": [255, 230, 180], "size": 24 } } },
  "fog": { "color": [223, 216, 173], "start": 512, "end": 20000, "density": 1 }
  ```

- **2D sky:** The name of an installed sky (six materials, `skybox/<name>rt` and so on) or one material for all six sides. It replaces the map's `skyname`.
- **Sun disc:** `disc` is the map's `env_sun`, with its second sprite as `glare`; `false` takes it out, and a map without one gets one. `position` moves the disc and, from 17 on, the light. `disc.position` moves the disc alone, because maps set the two apart: the station's disc stands 25 degrees high and its light comes from 35. Its colour is scaled to full strength when drawn (`sim/env_sun.rs`), so a dark colour does not dim it; `disc.brightness`, 1 by default, does (`HDRColorScale`).
- **Fog:** the world's and, as `fog.sky`, the 3D skybox's. Without it the horizon of a new sky does not match.
- **Shadows:** the shadows under moving things follow `position` (`shadow_control`).
- **How:** `Suns`, fog and shadow settings are read from the entities only at map start (`sim/entities/startup.rs`, `sim/fog.rs`, `sim/shadows.rs`), and the six sky faces and sprites are loaded only then (`host/sky.rs`, `load_map_sprites`). A live swap has to carry changed values of the map's own entities, load the new textures beside the game and put them in with the rest. Core gets that as a general feature, without the word style.
- **Rules:** The state that map logic gave these entities in play (`TurnOff`, a fog change) survives a reload that does not change them.
- **Limit, until 17:** the light in the map stays as it was compiled, so a night sky over a sunlit street is possible. The console says so when `position` is more than 15 degrees from the light. Reflections keep showing the old sky, since the map's cubemaps are pictures made for it.
- **Done when:** each key changes live and equals a load; the sun hides behind roofs at its new place; water and monitors show the new sky; taking the style off brings back the map's; the menu's background map is never touched; the cost of a frame does not rise.

### 17. Sunlight of a style: the whole map relit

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

- **Do:** Buildings, brush edits, fixtures and models in the 3D skybox with the same keys as in the map: `"in": "sky"` on a building, a `brushes` entry or a model. Coordinates and sizes are those seen from the map; the plugin makes them smaller by the scale of the map's `sky_camera` (16 on the station) and puts them there. `remove_static_props` takes props of the skybox out. It works in map files and in styles.
- **How:** What is built there is marked as background in faces, overlays, models and entities. Today everything the plugin makes is marked as map, and carving and the overlays skip the skybox (`ext/angled.rs`, `ext/overlays.rs`). A swap clears the list of background entities for what it adds (`read_models`, `host/world_swap/build.rs`). Thickness, texture repeat and lamp reach shrink with it.
- **Rules:** Nothing in it is solid, can be used or takes damage: doors there do not open, and glass is one pane. A map without a 3D skybox gives an error.
- **Commands:** the `brush_*` commands take the skybox when the crosshair is on it, and say so.
- **Not here:** the 3D skybox of another map. A map without one cannot get one, since its compiled visibility has no place for it.
- **Done when:** a tower added to the station's skybox stands where its map coordinates say, seen from two places; it has the light and the fog of its neighbours; it is never drawn in the map itself; an added and a removed one work live and equal a load.

### 19. `prompt`: an agent carries out one request with console commands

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

## Decisions (owner, 2026-12-22)

| ID | Decision |
|---|---|
| D1 | Core's table of reflection strengths becomes a table of material looks. |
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
| Sun position, colour, brightness and sprite | 16 (what is seen), 17 (the light) |
| 2D skybox as a material | 16 |
| 3D skybox customised like the map | 18 |
| `prompt` command and its setup skill | 19 |
| Baked light that follows doors and lamps | 8 (lamps), 20 (doors) |
