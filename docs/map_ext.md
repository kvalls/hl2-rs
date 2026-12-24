# Map extension files: keys and defaults

How to edit and check them: `.agents/skills/hl2-map-ext/SKILL.md`. Tests read this page and place
every name it lists with its defaults.

```text
REFERENCE: everything this file can name, with its keys and their defaults.
"required" keys have no default. A name or key that is not known is an error in the console.
New ones go into entities/interiors.json, or a file of their own in entities/, so that every map can use
them. "descriptors" beside "buildings" are private to this file: only for what is fitted to one place of
this map, and a test lists each with its reason. Keep the "id" on the variant. "use" inherits a template's defaults.
Objects merge by key, arrays replace. A prop makes a fixture and its <id>.model automatically.
  { "id": "seat", "use": "prop", "model": "models/props_interiors/furniture_couch02a.mdl", "offset": [0, 21.8, 20] }
  { "id": "paint", "use": "plaster", "material": "plaster/plasterwall040a" }
  { "id": "reading", "use": "lamp", "model": "models/props_interiors/furniture_lamp01a.mdl", "light": { "brightness": 80 } }
A fixture may also be made of boxes, built as brushes with the keys of a brush edit. Their x goes to the
right, y up and z out of the surface as you face it, on every wall alike (on a floor or ceiling, up is +y):
  { "id": "gauge", "kind": "fixture", "parts": [ { "min": [0, 0, 0], "max": [4, 8, 1], "material": "wood/woodwall009a",
    "sides": { "+z": { "base": "plaster/plasterwall034a", "glow": 0.6 } }, "texture": { "repeat": 64 } } ] }
A "picture" is stretched over the front of a box (+z), upright wherever it hangs; "texture" lines up with the
map instead. "face_px" is the part it shows: left, top, right and bottom in a texture of "texture_px":
    "picture": { "material": "a/texture", "texture_px": [1024, 1024], "face_px": [0, 256, 1024, 837] }
Single descriptors in entities/<name>.json (or .jsonc) also work.
Files there that are only parts of these (door.wood, window.frame.wood, lamp.wall.cage.model, ...)
are not placed by name.

DOORS AND WINDOWS ("openings" of a facade, or of a room's wall)
  "remove_brush_doors" at file level takes Hammer IDs of original brush doors.
  Doors with something parented to them reload the map. Other doors keep their entity indices.
  A facade whose wall is not flat has a "profile": [distance right, inset] pairs from left
  to right, one where it starts, one at each bend and one where it ends. It may bend out, in
  (a round room seen from inside) or both ways, or be straight and slanted. Holes, their
  sides and fixed windows follow it. Doors and what turns stay flat, and must fit in the
  wall from end to end: an error says which depths do.
  "profile_of" takes the front from a room instead: "room_id" or "building_id/room_id", of a
  building listed before this one. The facade is then that room's wall, seen from in there, as
  where a corridor opens into a round room.
  The room behind an opening may have an "outline". The sides of the hole then reach its wall
  wherever that is, and "thickness" does not move the room.
  An opening between two rooms does the same, whichever of them have an outline. They may be up
  to 32 apart where it is. A door is flat, so a curved wall needs room for all of it: an error
  says how much is missing. A sliding door may not come out of the curve when it is open.
  "opening"          own size    "width", "height"      extra keys
  door.plain         48 x 108    fixed (a model)
  passage            72 x 104    any size, open without a door
  door.frosted       60 x 108    fixed (two models)
  door.sliding       48 x 108    any size               "slide": "left" ("right", "up", "down")
  door.hinged        48 x 108    any size               "hinge": "left", "turn": 90
  window.wood        56 x 64     fixed (a model)
  window.tilting     56 x 64     each over 16           "hinge": "bottom", "turn": 15, "glass", "angle"
  window.tilting.station  40 x 103.5  must fit its panes "hinge": "bottom", "turn": 15, "glass", "angle"
                     (the window painted on the station's facade: its bars fit at x 44, y 7.5)
  window.arched      64 x 80     must fit the top row   "glass", "angle"
                     (fixed; 3 x 3 panes under an arch that rises 12)
  Parts that fill the size you give them:
  glass.window                 none        both required
  glass.frosted                none        both required
  door.sliding.leaf            none        both required          "slide": "left"
  door.hinged.leaf             none        both required          "hinge": "left", "turn": 90
  door.square                  none        both required          two leaves sharing one picture
  Set "paired" on a solid rotating leaf descriptor to split its width and picture
  equally between outer hinges. List a single opening without a hinge override.
  window.tilting.narrow        none        both required, over 10 "hinge": "bottom", "turn": 15, "glass", "angle"
  Keys of every opening:
    "x"       required; its left edge, as seen from the side that lists it
    "y"       0; its bottom edge
    "depth"   halfway through what is there of the wall; how far in the middle of the door or window is,
              from the flat plane of the facade, or for what is fixed (glass.window, glass.frosted, window.arched)
              from the wall itself
              (a sliding door's leaf is 4 thick and stays inside the wall: 2 to the wall's thickness less 2;
              a fixed window's frame does too; a passage has none)
    "to"      required; the "room_id" behind it
  Handles on moving leaves. Set "handle" on the descriptor or the opening.
  The opening overrides the fields it gives. Use false for none, true for the default or
    "handle": { "fixture": "handle.lever", "at": 44, "inset": 2.6, "angle": 0, "sides": "both" }
  Fixtures in entities/handles.json (or use your own boxes, +x toward the hinge, +z out):
    handle.lever       turning door, inset 2.6
    handle.pull        sliding door, inset 2 on the edge that stays in reach
    handle.window      moving window, halfway across the frame, room side only
    handle.knob        optional
    handle.push_bar    optional, needs 26 units toward the hinge
  "at" starts at the bottom or left of the free edge of each leaf, as seen from the side
  that lists it. Default halfway. "inset" runs toward the hinge or in the slide direction.
  "angle" turns clockwise from that direction in degrees. "sides" is "room", "other" or "both".
  Both sides on doors. A picture's "painted_handle" ("left" or "right") suppresses the
  default fixture, as on door.hinged and door.square. Fixed glass and passages take no handle.
  On door.plain and door.frosted use "handle": "none", "lever" or "push_bar" without placement.
  Keys of what turns (door.hinged, window.tilting and their parts):
    "hinge"   the edge it turns about: "left", "right", "bottom" or "top", as seen from the side that lists it
    "turn"    how far it opens into the room, in degrees, up to 90
    "opens"   "in"; which way: "in" to the room that lists it (on a facade, the room behind it), "out" the other way, or "both", away from whoever opens it
  Keys of windows (window.tilting, .narrow, .station and window.arched):
    "glass"   that of the window: "glass.window" (clear); "glass.frosted", or a glass descriptor of your own
    "angle"   0; how far the pattern of the glass is turned, in degrees clockwise
              Both are for all its panes but those that name their own in the descriptor.
  door.plain and brush doors without "windows" let light through as they open. Glazed doors leave the bake unchanged.
  Keys of doors that slide or turn:
    "windows"  none; a list of { "x", "y", "width", "height", "glass", "angle" }
               "x", "y"   its bottom left corner, from that of the door, inside it
               "glass"    "glass.window"
               "angle"    0
  A "glass" descriptor shows its material once across each pane. With "texture": { "repeat", "offset" } (T of
  the brush commands) it tiles instead, in the wall's own units, x to the right as seen from its front and y up.
  Add these two descriptors in entities/windows.json for a window with one red pane:
    { "id": "glass.red", "kind": "glass", "classname": "func_breakable", "thickness": 0.4,
      "material": { "base": "models/props_c17/frostedglass_01a", "tint": [255, 40, 40] },
      "keyvalues": { "material": "0", "health": "1", "spawnflags": "0" } },
    { "id": "window.shop", "kind": "window", "width": 60, "height": 90, "shape": { "arch": { "rise": 14 } },
      "glass": "glass.window", "frame": { "panel": "trim.wood", "width": 2, "depth": 3 },
      "grid": { "columns": 2, "rows": 4, "panes": [{ "column": 1, "row": 1, "glass": "glass.red" }] } }
    "width", "height"  none; its size where a map file gives none
    "shape"    "rectangle"; or { "arch": { "rise": required } }: its top and that of its hole follow an arch
               that high over the middle. An arched window is fixed.
    "glass"    required
    "angle"    0
    "frame"    none, a bare pane; { "panel": required, "width": required, "depth": required }: bars around the
               panes and between them. In a wall that bends a fixed frame bends at its bars, so every pane is flat
    "grid"     none, one pane; { "columns", "rows": required }, whatever its size
               "bar"         the frame's width; that of the upright bars between the panes
               "rail"        "bar"; that of the level ones
               "row_height"  equal rows; from the foot of the frame to the middle of the first rail, and on
               "panes"       none; [{ "column": from the left as you face it, "row": from the bottom, "glass", "angle" }]
    "panes"    instead of a grid, a nonempty list as "windows" of a door, from the corner of the frame. They keep their
               size and place when the window gets another size
    "picture"  none; what the front and back of the frame show, stretched over the window
    "motion"   "fixed"; { "turn": { "hinge": required, "degrees": required, "opens": "in" } } or { "slide": "left" }
    "casing"   none; of one that turns: { "panel", "width", "depth", "stop" }, all required: the fixed frame around it,
               with a stop that far over its edges. A positive stop needs a casing deeper than the frame.
               Panes then count from the frame inside it.
    "keyvalues" none; of the door it moves as: "speed", "wait", "spawnflags"
    "use": "tilting" inherits a bottom hinge, casing and door keys. For fixed or sliding windows start
    with "kind": "window" instead. A fixed window takes its entity keys from its glass.
  Doors and windows are named "<facade_id>_<number in its openings>" on a facade and "<building_id>_door_<storey>_<number>"
  between rooms, all from 0. Their panes add "_glass", with "_0", "_1"... if there are more: in the order of "panes" or
  "windows", or in a grid from the bottom row up, along each to the higher x or y of the building.
  Stairs up to an opening of a facade:
    "stairs"   none; { "side", "riser", "tread": materials, required, ... }: steps along the wall from the
               foot of the facade (the z of its "corner") to the opening's "y"
               "style"    "solid", down to the ground; or "hollow", slabs that stick out of the wall, "thickness": 2
               "from"     "left"; the end they start at, as seen from the street ("right")
               "width"    48; how far they stand out from the wall
               "height"   8; the highest a step may be: there are as many as that takes
               "steps"    none; how many there are with the landing, whatever "height" says (none over 18 high)
               "depth"    12; of each step
               "landing"  64; the length of the top one, centred on the opening
  Where the facade bends, the steps end on it.
  A sliding door needs wall beside it, on the side it slides to, that hides the whole leaf.
  Glass and windows break; "ent_fire <name> Break" does it from the console.

LAMPS AND FURNITURE ("fixtures" of a floor, ceiling or wall; on a wall they face into the room)
  lamp.ceiling.dome    for ceilings
  lamp.ceiling.dome.dim  for ceilings, with less light for a small room
  lamp.wall.cage       for walls
  lamp.wall.cage.dim   for walls, dim and warm
  stove.sauna          for floors: an iron stove with a weak fire glow; 15 from the wall behind it
  bathtub              for floors, its taps to the lower x; 52 from the wall behind them, 15 from the one beside it
  toilet.skibidi       for floors, its back to the higher x; 13 from the wall behind it
  toilet               for floors: as toilet.skibidi, without its head
  table.chess          for floors
  table.plain          for floors, without the board
  bucket               for floors
  sink.pedestal        for walls, with a tap; "y" 22.8 stands it on the floor
  picture              for walls
  clock.wall           for walls; it shows three o'clock
  doll.hula            for walls; "y" is what it stands on
  lamp.floor           for walls; "y" 0 stands it on the floor
  couch                for walls; "y" 0 stands it on the floor
  armchair             for walls; "y" 0 stands it on the floor
  chair                for walls; "y" 0 stands it on the floor, facing into the room
  lounge.set           for walls; "y" 0 stands it on the floor: a couch with a chair at each end
  shelf                for walls; "y" 0 stands it on the floor
  drawers              for walls; "y" 0 stands it on the floor, a radio on them
  tv                   for walls; "y" 0 stands it on the floor, on a low table
  washing.machine      for walls; "y" 0 stands it on the floor
  heater               for walls; "y" 0 stands it on the floor
  bench.station        for walls; "y" 0 stands it on the floor
  suitcase             for walls; "y" 0 stands it on the floor
  tv.plasma            for walls: a black TV with a shining picture that lights the room; "x", "y" are the
                       middle of its bottom edge. Its "gloss" and "glow" are in its picture.
  thermometer          for walls: a board, its scale, marks and red column
  bench.sauna          for walls: three steps, the highest at the wall
  switch.wall          for walls: a light switch; "y" 48 puts it at hand. Needs "controls"
  button.wall          for walls: a red button that switches for 20 seconds. Needs "controls"
    "x", "y"   the middle of the surface; give both or neither
    "seat_name"  of furniture to sit on: its seats' hints are "<seat_name>_seat0", "_seat1" ...
    "seat_group" of the same: the "hintgroup" of characters who sit there by themselves;
               "<building_id>_seats" without it
    "circuit"  none; of a lamp: the one of "circuits" (below) that switches it. Its light is then baked apart
               and does not bounce. Without one a lamp stays on
               A box of the fixture that glows, such as a screen, shows only while the circuit is on
    "off"      of a lamp in a circuit: its model when switched off. The domes and cages have one; without it
               the lamp keeps its model
  "off_look" of a lamp: what its model looks like while off or broken, over its "look", such as
             { "glow": 0 } to take a material's own light; needs no other model. Also in the descriptor
    "health"   none; of a lamp with a model: the damage that breaks it. Bullets count half: 5 is two pistol
               shots. It then stays dark and
               shows its "off" model, or nothing without one. "ent_fire <circuit>.<building_id>_<fixture>_<n>_glass
               Break" does it from the console, without "<circuit>." for a lamp in none; <n> counts the fixtures
               of the building from 0. "map_ext reload" mends it. A lamp that breaks does not bounce its light
               "circuit", "off" and "health" may also be in the descriptor of a lamp; 0 there or here is none
    "effects"  none; of a fixture with a light: { "beam": true, "glow": {}, "halo": false, ... }, each true,
               false or its settings, here or in its descriptor; the one placed wins, effect by effect.
               They go out with the switch and with breaking. Colours are [r, g, b], the light's unless given
                 "beam"    a light shaft: "color", "brightness" 0.7, "length" 256, "width" 64,
                           "angles" [pitch, yaw, roll], else out of the surface
                 "glow"    a sprite: "color", "brightness" 200 (to 255), "size" 0.5
                 "halo"    keeps its size on screen: "color", "brightness" 0.5 (a share of the colour), "size" 30
                 "sparks"  as it breaks, so only with "health": "magnitude" 2, "trail" 2
                 "pattern" true for the map's flicker, or letters, "a" dark, "m" normal, ten a second. The
                           lamp's light is then baked apart and does not bounce
                 "cone"    light in a cone: "inner" 30, "outer" 45 degrees from the middle, "exponent" 1,
                           "angles" as of "beam"
    "controls" none; of a switch: ["hall", ...], the circuits it switches. A circuit may have several switches
    "switch"   none; true, or { "mode": "toggle", "delay": 0.5, "sound": 14, "locked": false } makes any of these a
               switch that the Use key presses: not a loose prop, nor a lamp with "health". "mode" "toggle"
               switches over with each press; "push" switches for "delay" seconds, then back to how the circuit
               starts, unless a switch of the circuit is pressed before that. "delay" of a "toggle" is how soon
               it can be pressed again. "sound" is the number of an installed Buttons.snd<n>, false for none:
               14 a light switch, 9 a button, 21 a lever. "locked" only makes a sound, until "ent_fire <building_id>_<fixture>_<n>_button Unlock"
               "controls" and "switch" may also be in its descriptor; "switch": false here is none

STAIRS AND LADDERS ("links" of a room; they climb to the storey above, which needs a room there)
  stairs.wood    48 wide, 8 up and 12 deep per step; "x", "y" are the middle of the foot
  ladder.metal   its hatch is 52 x 52; "x", "y" are its foot at the wall behind it
    "x", "y"    required; from the room's "min"
    "yaw"       0; where the stairs climb to, or the ladder faces: 0, 90, 180 or 270
    "link_id"   its number in the list; only names it in messages
    of stairs only:
    "style"     "solid" or "hollow", steps with nothing under them
    "thickness" 2; of a hollow step
    "beam"      none; how wide the slanted plank is at each end of hollow steps that is not at a wall

LOOKS OF MODELS
  "look"    { "tint": [r, g, b], "opacity", "gloss", "glow" }, only the keys that change, for every material of a
            model: in an entity or prop descriptor, in a fixture descriptor or where a fixture is placed, and in a
            door or window where it is placed (one with a model: door.plain, door.frosted, window.wood). The one
            placed wins key by key. A lamp that shows its "off" model does not glow. A model seen through still
            blocks baked light, and the pieces of one that breaks have no look. For the map's static props:
            "look_static_props" below

MATERIALS, wherever one is named: its path, or a look of it, for this place alone:
    { "base": "wood/wooddoor015a", "tint": [160, 60, 50], "opacity": 1, "gloss": 0.2, "glow": 0 }
    "base"      required; its path. Every other key left out is as the material has it
    "tint"      times its colour, [255, 255, 255] being none; on frosted glass, of what is behind it
    "opacity"   times its own, 0 to 1. Below 1 it is seen through and lets light in: for added brushes,
                fixtures, partitions, stairs, glass and doors, not for walls, floors, ceilings, "repaint",
                "cut" or "paint"; frosted glass has none
    "gloss"     times its reflection, 0 being none; above 0 a material without one gets one
    "glow"      its light whatever falls on it, 1 being the material as it is and 0 none; it lights what is
                around. Frosted glass has none
  In a command: wood/wooddoor015a?tint=160,60,50&gloss=0.2

PANELS ("walls", "floor", "ceiling" of a "style", or "panel" of one surface or "repaint")
  with thickness 8:
    wall.plaster         wall.indoor.plaster   wall.indoor.tile      wall.indoor.wood
    wall.outdoor.brick   wall.outdoor.metal    wall.outdoor.siding   wall.outdoor.stone
    floor.wood           ceiling.plaster
    floor.tile           ceiling.plaster.worn
    wall.indoor.plaster.twotone (yellow over green, for a storey from z 64, 192, 320...)
    wall.indoor.plaster.wallpaper (with a skirting board, for the same storeys)
    wall.indoor.plaster.faded (yellow over pale green, with a skirting board, for the same storeys)
  with thickness 0 (on a wall, give it a "thickness"):
    floor.wood.planks    floor.metal    ceiling.wood    ceiling.metal    reveal.concrete
  with thickness 1, made for frames:
    trim.wood            trim.metal     trim.painted          trim.station

THE 3D SKYBOX
  "in": "sky"     on a building, a "brushes" entry, a model or a static prop entry puts it in the map's 3D
                  skybox, or takes it from there. Coordinates and sizes are those seen from the map; the
                  plugin makes them smaller by the scale of the map's sky_camera. Nothing there is solid,
                  moves or can be used: doors stay shut, panes are one face that cannot break, lamps stay
                  lit. It has the light and fog of the skybox. A map without one is an error.
                  "brush_* look" and "@look" act on the skybox when the crosshair is on the sky

BUILDING
  "building_id"   required
  "kit"           required; room.basic is the only one: walls wall.plaster, floor floor.wood,
                  ceiling ceiling.plaster, sides of holes reveal.concrete
  "pose"          none: [x, y, yaw] of the building's own coordinates in the map, yaw in degrees
                  about z; its rooms, facades, fixtures and stairs are placed and turned by it
  "style"         the kit's; a storey's "style" goes over it, then a room's, then a surface's "panel"
    "walls", "floor", "ceiling"   a panel
    "thickness"                   the wall panel's own
  "facades"       none
    "facade_id", "corner", "facing", "width", "height"   required
    "thickness"   16, up to 64; how far behind its face the rooms its openings lead to start,
                  whatever their "min" or "max" says on that side
    "repaint"     none: the map's own material stays; { "panel": required, "y": 0 }
    "openings"    none
  "storeys"       none; from the lowest up
    "storey_id"   its number in the list
    "z"           required; [floor, ceiling]
    "style"       the building's
    "rooms"       none
      "room_id", "min", "max"   required
      "outline"                 optional list of up to 64 [x,y] corners counterclockwise, spanning min to max in
                                building coordinates; it may bend both ways. A named side is what of it looks that
                                way. min and max are the outermost the room goes.
      "style"                   the storey's
      "floor", "ceiling"        { "panel": the style's, "fixtures": none, "profile": none, "along": "x" or "y" }
                                "profile": [distance along from min, distance into the room] pairs, straight
                                between and flat past the ends; a floor no steeper than 45 degrees
      "wall_min_x", "wall_max_x", "wall_min_y", "wall_max_y"
                                { "panel": the style's, "thickness": the style's, "openings": none, "fixtures": none,
                                  "profile": none }; a wall's "profile" is [height over the floor, distance into
                                the room] pairs, only in a room without an outline
      "partitions"              none: [{ "from": [x, y], "to": [x, y], "panel" }], walls inside the room from
                                one point of its footprint to another, at any angle, floor to ceiling
      "links"                   none

THE MAP ITSELF (keys beside "buildings"; all none by default)
  "name"                  none; a second file for the same map needs one, and is then maps/<map>_<name>
  "circuits"              { "hall": { "on": true } }: lamps join one with "circuit". "ent_fire hall_off Trigger" and
                          "ent_fire hall_on Trigger" switch it. "on" is how it starts; a reload leaves it as it is
                          switched. A name is made of a-z, 0-9, "_", "-" and ".", and is used once in a map
  "entities"              the map's own entities: { "hammerid": required, "model", "origin", "angles", "keys": {} } or
                          { "hammerid": required, "op": "remove" }; "map_dump near x y z r" gives the Hammer ID.
                          A new one: { "op": "add", "class": required, "origin": required, "angles", "keys": {} }
  "remove_static_props"   { "model": required, "origin": required }; "map_ext props" lists those around you
                          An added model changes with a circuit by the keys "targetname", "_circuit": "hall"
                          and "_off_look": "glow=0" (tint=r,g,b, opacity, gloss, glow joined by "&"): it is
                          shown that way while the circuit is off, in place of a second entity
  "look_static_props"     { "model": required, "origin": required, "look": required }: static props shown otherwise
  "models"                models standing by themselves: { "model": required, "origin": required, "angles": [0, 0, 0],
                          "skin": 0, "scale": 1, "look": none, "in": "map" }. In the map solid where it has a shape
  "brushes"               changes to the map's own brushes, in order; "brush" is [min, max] of an existing one
    { "op": "add", "min": required, "max": required, "material": required, "sides": none or { "+z": "a/material" }, "texture": T }
    { "op": "remove", "brush": required }
    { "op": "reshape", "brush": required, "min": required, "max": required, "texture": each face's own }
    { "op": "cut", "brush": required, "hole": [min, max], "material": required, "texture": T }
    { "op": "paint", "brush": required, "side": "-x" to "+z" or "all", "material" or "texture": one required }
    T is { "repeat": 128, "offset": [0, 0], "angle": 0 }: units per tile, a shift in units, and degrees the texture is turned
  "reflections"           { "a/material": 1 }: strength of the reflections of one of the map's own materials. 0 turns
                          them off, 1 keeps the map's, more than 1 boosts them. Above 0, plain surfaces and props
                          reflect what is near too. The name is exact: a variant the map has for one place
                          (maps/<map>/..._x_y_z) is named itself. What this file places has "gloss" in its look
  "materials"             { "a/material": "b/material" }: shown in its place all over the map and on what the files build.
                          The new one may have a look, { "base": "b/material", "tint": [255, 220, 180] }; one without keeps
                          the look of the old. The variants a map has of a material for reflections go with it, unless
                          they are named themselves (maps/<map>/...). Baked light stays that of the old material
  "skybox"                the map's; "sky_day01_09_hdr", an installed 2D sky, or "a/material" for all six sides
  "sun"                   the map's; false inside takes a part out. "map_ext style" prints this and the two beside it
    "position"            [yaw the light goes to, height], degrees: moves the disc and the shadows of moving things. The
                          light in the map stays as it is
    "disc"                false or { "material": "a/sprite", "color": [r, g, b], "size", "brightness": 1, "position":
                          that of the sun, "glare": false or { "material", "color", "size" } }
  "fog"                   the map's; false or { "color": [r, g, b], "color2": none, seen looking the other way, "start",
                          "end", "density": 0 to 1, "sky": the same keys for the 3D skybox }
  "styles"                [{ "style": "night", ... }]: other looks of the map. "map_ext reload night" shows one,
                          "map_ext reload" the file as it is without one. Each has
    "style"               required; its name
    "materials", "reflections", "skybox", "sun", "fog"
                          as above; only what differs, and null takes a key back to the installed map
    "buildings", "descriptors", "circuits", "brushes", "models", "entities", "remove_static_props",
    "look_static_props"
                          as in the file: added after its own, and gone with the style
```
