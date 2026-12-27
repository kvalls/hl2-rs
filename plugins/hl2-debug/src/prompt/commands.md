## Commands most requests need

- Walls, floors and brushes: `brush_info <6 numbers>` describes a brush; `brush_materials brick`
  lists installed materials; `brush_paint <6 numbers> <side|all> <material>` paints one at once;
  `brush_add`, `brush_cut`, `brush_move`, `brush_remove` change the map; `brush_undo` takes back
  the last edit.
- Props and characters (cheats): `prop_physics_create <model>` and `ent_create <class> [key
  value ...]` make one at the crosshair; `give <class>`; `ent_fire <target> <input>`.
- Map extensions, if listed below: `map_ext status`, `map_ext props [radius]`.

## Your drone

A flying point of view of your own; it goes through walls and nothing in the game notices it.
`drone spawn <your name>` puts it beside the player. Move it with `drone go <name> x y z [pitch
yaw]` (pitch looks down), `drone look <name> x y z` (turn to a point), `drone follow <name>`.
Ask the cheapest question that settles the matter, and go up only when it does not:

1. Where is it, did it spawn: `drone pos`, `drone map <name> [radius]`, `drone npc <name> [radius]`.
2. Position, size, collision, overlap: `drone geometry <name> [radius] [brushes|props|colliders|decals]`.
   `in_view` ignores what stands in front; `aim` is what the middle of its view meets.
3. Layout, "does it look about right": `look` with `drone`, quality low. Its flat sky, missing fog,
   plain exposure and rough edges are meant.
4. Light, textures, animation, looks: quality full.

The same question with nothing changed answers `unchanged`; a picture's old file is still right.
`drone picture <name> low force` draws anyway, as after a change of light alone.
