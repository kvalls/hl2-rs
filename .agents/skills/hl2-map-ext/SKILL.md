---
name: hl2-map-ext
description: Edits HL2-RS map extensions and reusable JSON templates for props, furniture, fixtures, lamps, materials, facades, rooms and brushes. Use to add or change these and check them live in a hidden game without rebuilding. Not for changing the plugin's Rust code.
---

# Map extension edits

Edit the file, check it with one command, look at one picture. This page is enough for most edits: do not read the plugin's source, `docs/plugins.md` or `docs/DESIGN.md` for them.

## Steps

1. Read only the part you change: `grep -n '_id"\|"opening"' <file>`, then those lines. For the keys of one thing, read its part of `docs/map_ext.md`: `grep -n -A12 "door.hinged  " docs/map_ext.md`.
2. Make every change of the request in one go. Keep the player's comments and layout.
3. `python3 .agents/skills/hl2-map-ext/scripts/map_check.py --see <place>...` loads the file in a hidden game of its own and prints errors, what changed and what stands at each place. Fix what it names; repeat.
4. When the text is right, run it once more with `--shot` and open one picture, the one that shows the change. `--plain` leaves out the orange outline and its panel, to judge looks.
5. To check behaviour (a switch, a door, a lamp that breaks), write the steps once instead of single commands: `python3 .agents/skills/hl2-map-ext/scripts/map_test.py steps.txt` prints a short table. `--help` lists the steps; `plugins/hl2-map-extensions/game-tests/switches/` is an example.
6. `map_check.py --stop` when done. For a player already using the file, `map_ext reload` rereads it and its catalogs. From a fresh game or `map_ext builtin`, first run `map_ext load plugins/hl2-map-extensions/maps/d1_trainstation_02_ext.jsonc` (substitute the target file).

A place is a `facade_id` (from the street), `facade_id.N` (its opening N, from 0), a `room_id`, or an eye `x,y,z,yaw,pitch`. The check prints each place's eye numbers: change them for another angle. `--do "<console command>"` runs first and may be repeated, such as `--do "ent_fire main_1 Open"`. Another file: name it before the options. Outside a checkout's `maps/` folder it needs the `entities/` folder beside.

With a template-aware packaged game, **JSON/JSONC edits need no rebuild**, including new templates and model paths. The checker loads the file from disk. Rebuild for Rust changes or to refresh the embedded `map_ext builtin` copy.

## Adding props and fixtures

1. Under `plugins/hl2-map-extensions/`, search the map and `entities/` for the id or model path. Reuse an existing fixture directly, for example `"fixtures": [{"fixture":"armchair","x":232,"y":0}]` on a room wall. Confirm new models and materials exist in mounted content.
2. For a new fixture or variant, append **one** entry to `"descriptors"` in `entities/interiors.json`, even if only one map uses it today. Choose a unique id that says what it is, not where it stands. Skip separate fixture/model files and Rust registrations. The map file's own `"descriptors"` are only for what is fitted to one place of that map; a test refuses others.
3. Pick a template from `entities/interiors.json`. Use `prop` for solid furniture, `decor` for non-solid objects, `lamp` for a lit prop, and `panel` or `plaster` for surfaces. The first three create both the fixture and `<id>.model`. For multiple parts, use `model` for individual entities and list their ids in a `kind: "fixture"` descriptor (see `table.chess`). Boxes go in its `parts`, together with the models and the light they belong to (see `clock.wall`, `tv.plasma`).

Example variant of the existing floor lamp and its placement on a room wall:

```jsonc
// In the descriptors of entities/interiors.json
{ "id": "lamp.reading", "use": "lamp", "model": "models/props_interiors/furniture_lamp01a.mdl",
  "offset": [0, 33.6, 11], "light": { "brightness": 60 } }
// In the wall's fixtures
{ "fixture": "lamp.reading", "x": 80, "y": 0 }
```

Override only what differs. Objects merge by key, so brightness keeps the inherited color and falloff. Arrays such as `offset` replace the whole value. For repeated defaults, add a named entry under `"templates"` without an id. It can itself inherit via `"use"`. Keep placement in the map and model alignment in the descriptor. Check the room with `--see` and `--shot --plain` for clipping, orientation and light.

## Numbers

- Units are map units, z is up. A player is 32 wide and 72 high, the eye 64 up, a step at most 18, a storey here 128.
- `corner`, `min`, `max`, `origin` are map coordinates. On a wall `x` and `y` start at its bottom left corner as you face it, a facade from the street, a room's wall from inside. On a floor or ceiling they start at the room's `min`.
- A door's or window's `x`, `y` are its bottom left corner; a lamp's are its middle.
- `facing`: 0 is +x, 90 +y, 180 -x, 270 -y. Seen from the street, right is +y for 0, -x for 90, -y for 180, +x for 270.
- `x` on a wall from a map coordinate: how far it is from the left corner. The facade `main` (corner y -912, facing 0) has map y -868 at `x` 44.
- `depth` goes from the face it is listed on to the middle of the door or window.

## Where things go

| To change | Edit |
|---|---|
| a door or window onto the street | the facade's `openings`, with `to` the room behind |
| a door between two rooms | the wall of one of them, once; either room may have a curved `outline` |
| what a room's walls, floor, ceiling are made of | `style` of the room, storey or building, or `panel` of one surface |
| a floor, ceiling or wall that curves | `profile` of that surface; a bending footprint is `outline`; example `game-tests/curved/` |
| stairs outside | `stairs` of the facade's opening; they follow the door |
| stairs or a ladder inside | `links` of the lower room |
| a lamp | `fixtures` of a wall or ceiling |
| lamps that switch | `"circuits": { "hall": { "on": true } }` beside `buildings`, `"circuit": "hall"` on each lamp; try `--do "ent_fire hall_off Trigger"` (then `hall_on`) |
| a door that keeps light out | Use `door.plain` or a brush door without `windows`. Glazed doors such as `door.frosted` leave the bake unchanged. Compare both states with `--do "ent_fire <door> Open"` |
| a wall switch for lamps | `{ "fixture": "switch.wall", "x": 40, "y": 48, "controls": ["hall"] }`, or `button.wall`; any other fixture with `"switch": true` too; try `--do "ent_fire <building_id>_switch.wall_<n>_button Press"` |
| a model that changes as lamps switch | `off_look` on its fixture, or `_circuit` and `_off_look` on an added entity: `docs/map_ext.md` |
| a lamp that breaks | `"health": 5` on it; `map_ext reload` mends it |
| a lamp's shaft, glow, halo, sparks, flicker or cone | `"effects": { "beam": true, "glow": {}, "halo": true, "sparks": true, "pattern": true, "cone": { "outer": 30 } }` on it; `sparks` needs `health` |
| a material all over the map, how strongly materials reflect | `materials`, `reflections` beside `buildings` |
| the sky, sun disc and fog | `skybox`, `sun`, `fog` beside `buildings` or in a style; `--do "map_ext style"` prints the map's as keys to start from. No new light |
| another look of the map | `"styles": [{ "style": "night", "skybox": "...", "materials": {} }]` beside `buildings`; it may add buildings too; check it with `--style night` |
| something far off, past the level: a tower, a skyline | `"in": "sky"` on a building, a `brushes` entry, a `models` entry or a static prop, in coordinates as seen from the map; nothing there moves or is solid |
| a model standing by itself | `models` beside `buildings`: `{ "model", "origin", "angles", "scale" }` |
| a character, door, prop or other entity of the map removed, moved or changed | top-level (or a style's) `entities`: `{ "hammerid": 1234, "model", "origin", "angles", "keys": {} }`, or `"op": "remove"`; `map_dump near x y z r` gives the Hammer ID. A new one is `{ "op": "add", "class": "npc_barney", "origin": [x, y, z], "angles", "keys": { "targetname": "..." } }`, its origin at its feet. Names and outputs stay (`keys` may not set `classname`, `hammerid`, `targetname`). A scene or script that needs a removed one goes without it |
| furniture characters sit on | fixtures with `seats` (`couch`, `armchair`, `chair`, `lounge.set`, `bench.sauna`, `bench.station`); `seat_name` / `seat_group` where placed; a character uses them with that `hintgroup` and an `ai_goal_actbusy`, or `ForceNPCToActBusy` with `<seat_name>_seat0`. Do not spawn it overlapping furniture |\n| a tree, bench or post of the map | `remove_static_props`; `--do "map_ext props 200"` beside it lists them ready to paste |
| a chair, door or lamp model painted or glowing | `"look": { "tint": [200, 80, 60] }` where it is placed, or in its entity, prop or fixture descriptor (a door's is `door.wood`, not the opening `door.plain`); also `opacity`, `gloss`, `glow` |
| a tree or bench of the map recoloured | `look_static_props`: `{ "model", "origin", "look" }`; find them with `map_ext props` |
| the map's own walls and ground | `brushes`; `--do "brush_find <x y z> 32"` gives their bounds |
| a window's panes, bars, shape or motion | its descriptor in `entities/windows.json`; its size and glass where it is placed |
| model, material, light or speed | its entry in `entities/interiors.json` or `entities/<name>.json` |

Names: doors `door.plain`, `door.frosted`, `door.sliding`, `door.hinged`; windows `window.wood`, `window.tilting`, `window.tilting.station`, `window.arched`, and to fill a given size `window.tilting.narrow`, `glass.window`, `glass.frosted`; lamps `lamp.ceiling.dome`, `lamp.wall.cage`; links `stairs.wood`, `ladder.metal`; panels `wall.plaster`, `wall.indoor.plaster|tile|wood`, `wall.outdoor.brick|metal|siding|stone`, `floor.wood`, `floor.wood.planks`, `floor.metal`, `ceiling.plaster|wood|metal`.

## Door and window handles

Set `handle` on a moving leaf or window descriptor or on the opening. A placement overrides only the fields it gives. A turning door gets `handle.lever`, a sliding door gets `handle.pull` and a moving window gets `handle.window` on the room side. A picture with `painted_handle` set to `left` or `right` turns that default off. Use `true` to add hardware anyway, or `false` to remove it.

For example, `"handle": {"fixture":"handle.knob","at":44,"inset":2.6,"sides":"both"}`. Measure `at` from the bottom or left of the edge opposite the hinge or slide direction, halfway by default. Measure `inset` inward and `angle` clockwise from inward. Choose `room`, `other` or `both`. For a push bar use `handle.push_bar`. Check both open and closed. The fixtures in `entities/handles.json` use boxes with +x inward and +z out of the face.

Model doors (`door.plain`, `door.frosted`) take `"handle": "none"`, `"lever"` or `"push_bar"` at their built-in position. Omit the key on fixed glass and passages.

## Recipes

```jsonc
// A window in a facade, 34 x 97 at 47 from the left and 138 up, that tilts 10 degrees into the room:
{ "opening": "window.tilting.narrow", "x": 47, "y": 138, "width": 34, "height": 97, "depth": 5, "turn": 10, "to": "side2" }
// The same design in frosted glass, its pattern turned:
{ "opening": "window.tilting.station", "x": 44, "y": 7.5, "depth": 5, "glass": "glass.frosted", "angle": 90, "to": "bathroom" }
// Another design: descriptors in entities/windows.json, placed as "opening": "window.shop". 2 columns by 4 rows
// under an arch, the pane at the bottom left (as you face it) in red glass. Without "shape" it is a rectangle:
// A glass shows its material once across each pane; "texture": { "repeat": 256, "offset": [-65, 255] } tiles it in
// the wall's units instead (x right from the front, y up), so that panes share one picture:
{ "id": "glass.red", "kind": "glass", "classname": "func_breakable", "thickness": 0.4,
  "material": { "base": "models/props_c17/frostedglass_01a", "tint": [255, 40, 40] },
  "keyvalues": { "material": "0", "health": "1", "spawnflags": "0" } },
{ "id": "window.shop", "kind": "window", "width": 60, "height": 90, "shape": { "arch": { "rise": 14 } }, "glass": "glass.window",
  "frame": { "panel": "trim.wood", "width": 2, "depth": 3 },
  "grid": { "columns": 2, "rows": 4, "panes": [{ "column": 1, "row": 1, "glass": "glass.red" }] } },
// One that tilts, all of it in that glass:
{ "id": "window.tilting.red", "use": "tilting", "width": 40, "height": 60, "glass": "glass.red" }
// A door that opens away from whoever uses it:
{ "opening": "door.hinged", "x": 44, "y": 64, "to": "hall", "hinge": "left", "opens": "both" }
// A room; its wall towards the facade stands where the facade ends, whatever min and max say:
{ "room_id": "store", "min": [-3424, -1180], "max": [-3104, -936], "wall_max_y": { "openings": [{ "opening": "door.sliding", "x": 88, "to": "hall" }] } }
// Other paving: the brush is named by the bounds that brush_find gives:
{ "op": "paint", "brush": [[-3072, -1024, -15], [-2944, -768, 0]], "side": "+z", "material": "concrete/concretefloor019a" }
```

Colour, opacity, reflection or light of its own for one place: a material may be written as a look wherever one is named, `{ "base": "wood/wooddoor015a", "tint": [160, 60, 50], "opacity": 1, "gloss": 0.2, "glow": 0 }`, with only the keys that change. For glass, make a `glass` descriptor with that material and name it as the `glass` of the window, of one pane of its grid, or of one of a door's `windows`. In a command: `wood/wooddoor015a?tint=160,60,50`.

A new facade: `--see x,y,z,yaw,pitch --do "setpos ..." --do "setang ..." --do "map_ext wall"` in front of the wall measures it and prints a building to paste (`setpos` takes the feet, 64 under the eye).

## Reading the answer

- `keeping the previous set`: the file was refused; the path before it says where (`station_west/facades/main/openings/2`).
- `VMT absent`: that material is not installed. `--do "brush_materials <part of a name>"` lists those that are. After `loading the map again` (water and two-layer materials need that) missing materials are not named: look.
- `nothing differs`: the file is as it was loaded last, or the wrong file was edited.
- `in view` counts the brushes each part of the file made. Doors, glass and lamps are entities and not among them: use the picture.

## Before a commit

`cargo test --locked -p hl2-map-extensions`. New keys or names also go into `docs/map_ext.md`. Never commit the player's own uncommitted edits of a map file unasked.
