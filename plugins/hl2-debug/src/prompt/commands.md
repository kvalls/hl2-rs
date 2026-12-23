## Commands most requests need

- Walls, floors and brushes: `brush_info <6 numbers>` describes a brush; `brush_materials brick`
  lists installed materials; `brush_paint <6 numbers> <side|all> <material>` paints one at once;
  `brush_add`, `brush_cut`, `brush_move`, `brush_remove` change the map; `brush_undo` takes back
  the last edit.
- Props and characters (cheats): `prop_physics_create <model>` and `ent_create <class> [key
  value ...]` make one at the crosshair; `give <class>`; `ent_fire <target> <input>`.
- Map extensions, if listed below: `map_ext status`, `map_ext props [radius]`.
