# Non-retail features

HL2-RS adds the following controls and developer tools beyond retail Half-Life 2.
These are deliberate extensions, not claims of retail fidelity. This guide describes
current behavior; implementation history is in [GameUI notes](gameui.md).

They are optional source-built plugins, both on by default, and a build can leave
either out ([plugins](plugins.md)). `hl2-advanced-options` owns motion blur tiers,
aspect choices, the keep-or-revert dialog, the FOV sliders, the wider console FOV and portrait and ultrawide
weapon framing. `hl2-debug` owns the debug modes below and binds the F1, F2, F3, F4 and F10 keys
([developer keys](#developer-keys)). It also adds
`mainmenu` (show the main menu), lets `exec` read `cfg/` beside the launch folder before the
game's own files, and lets `spawn_at` and the F4 panel spawn named variants such as
`npc_citizen_rebel`, which retail `npc_create` does not accept.
Saved values for an omitted plugin are kept and apply again when it returns.

## Advanced motion blur

Open **Options > Video > Advanced > Motion Blur**. The three choices are:

| Choice | Behavior |
| --- | --- |
| Disabled | Motion blur off. |
| Enabled | Retail-style camera motion blur. |
| Advanced | Retail-style camera blur plus reconstructed weapon/viewmodel animation blur and multi-sample motion streaks on flying ejected shells. |

Advanced is an HL2-RS extension (legacy saved configs that had the removed Ultra world-blur flag fall back to Advanced). Cost depends on resolution, antialiasing and hardware; no sustained FPS guarantee is established.
See [performance evidence](performance.md) and [validation](validation.md).
The selected tier is saved with the video settings.

## Additional aspect ratios

Open **Options > Video > Aspect Ratio**. Alongside the retail aspect choices,
HL2-RS offers:

- **Fit Display**: follows the current window or display shape dynamically, bounded
  between 9:16 and 32:9. The Resolution selector is disabled in this mode and shows
  the active content size. Internal rendering detail and presentation size remain
  distinct; a larger display can upscale the rendered frame.
- **Ultrawide 21:9** and **Super-ultrawide 32:9**.
- **Square 1:1**.
- **Portrait 3:4**, **Portrait 10:16** and **Portrait 9:16**.

Fixed aspect choices offer matching resolution lists. Fit Display fills the window
within its supported bounds; shapes beyond them retain bars. These choices are
separate from **HUD Aspect Ratio**, which controls HUD placement rather than the
3D rendering frame. Aspect settings are saved with the video settings.

## Keep or revert video changes

Applying a different **aspect-ratio choice**, including entering or leaving Fit
Display, opens a keep/revert confirmation after applying the new mode. Its countdown
is **15 seconds**. **OK** keeps the mode; **Cancel**, the close button, Escape or
expiry restores the previous resolution, display mode and Fit Display setting.
Cancel is initially focused, and unrelated settings are preserved on revert.

The current trigger compares aspect-ratio choices: changing only the resolution
within the same aspect ratio, or only the display mode, does not open this dialog.
It is therefore not a confirmation for every resolution change. The dialog shares
`source-ui::MessageBox` layout with the quit and return-to-menu confirmations.

## Wider console FOV

Retail keeps `fov` and `fov_desired` within its Options slider, 75–110 degrees. With
`hl2-advanced-options` the console accepts 50–120. A value outside retail's range stays
saved without the plugin, which then uses it clamped to 75–110.

## Vertical FOV slider

Open **Options > Video > Advanced > Vertical FOV**. **Auto** derives the gameplay
camera's vertical field of view from the normal FOV and aspect-dependent framing.
An explicit value overrides that vertical angle, currently **40–120 degrees** on the
slider. The `vertical_fov` console command accepts 40–100.
Weapon and scripted zoom still scale the view. Main-menu background projection
ignores this gameplay setting. The value is saved with the video settings.

## Viewmodel FOV slider

Open **Options > Video > Advanced > Viewmodel FOV**. This changes the weapon camera's
base field of view: currently **30–110 degrees** on the slider, with a default of
**54 degrees**. The `viewmodel_fov` console command accepts 40–80.
The angle is horizontal at the 4:3 reference aspect, not a vertical FOV. A larger
value makes the weapon appear smaller and exposes more of the model. Zoom and
per-weapon/aspect framing adjustments still apply. The value is saved with the
video settings.

## Viewmodel debug mode

Load a gameplay map, open the developer console and enter `viewmodel_debug_mode 1`.
This runtime tool shows the active weapon, aspect profile, FOV offset and separate
X/Y/Z offsets. It cannot start on a menu background or while a map is loading.

| Control | Effect |
| --- | --- |
| `[` / `]` | Decrease / increase the FOV offset. |
| `,` / `.` | Decrease / increase X, the forward offset. |
| Left / Right | Increase / decrease Y, the leftward offset. |
| Up / Down | Increase / decrease Z, the upward offset. |
| Shift | Use a 1.0 step instead of the default 0.1. |
| Alt / Option | Use a 0.01 step. |
| `0` or `viewmodel_tweak_reset` | Zero the current weapon/profile's FOV and position offsets. |
| `viewmodel_debug_mode 0` | End the session and discard its temporary edits. |

Adjustment keys repeat while held. Normal movement, aiming, firing, reloading and
weapon selection remain available. Pause and Options suspend adjustment without
ending the session, allowing aspect changes between comparisons. Edits are retained
by weapon and aspect profile within that session; a map load or return to the main
menu ends it. F5 and F6 are not bound to this tool.

Each adjustment removes the previous tuning snapshot and appends the latest complete
tuning JSON at the end of the console log, after any intervening ordinary output. Zero FOV offsets and entirely zero offset arrays are omitted, including in
untouched profiles. Zero components remain in nonzero arrays, for example
`"standard": {"offset": [0.0, 0.0, 0.2]}`. The tool does not save its edits automatically: copy that JSON into
`plugins/hl2-advanced-options/assets/ui/tuning.json` to retain authored changes. Without
that plugin only a `standard` profile exists, the snapshot lists just the session's edits,
and there is no framing data file to copy them into.

## Menu background debug mode

`background_force_default_blur 0|1` (`hl2-debug` plugin) is a saved option that works independently of
debug mode. **0** (the default) selects widescreen blur artwork on wide aspect
ratios, with the normal existing fallback when that artwork is unavailable. **1**
always selects the normal blur texture, even on wide frames. The choice applies to
menu and loading backgrounds and survives restarting the game. Both variants fill
the frame by center-cropping against their authored aspect (normal 4:3, wide 16:9),
so normal artwork loses top/bottom portions on wide frames without stretching.
With the override enabled, the background camera matches this 4:3 crop; disabling
it restores the original aspect-based FOV. Toggling resets temporary debug FOV
tuning; arrows and reset then use the selected artwork baseline. Query it by entering
`background_force_default_blur` without an argument.


From the main menu, enter `background_debug_mode 1` in the developer console.
It focuses the menu so its debug keys work immediately. The overlay reports the
background state, map, pre-blurred texture, overlay opacity and camera FOV. This is
a tool for comparing the live background with the installed pre-blurred artwork,
not an Advanced motion-blur setting.

| Control | Effect |
| --- | --- |
| Up / Down | Increase / decrease the background camera's vertical FOV. |
| `0` | Restore the authored background FOV. |
| `-` | Toggle the saved `background_force_default_blur` option; its 0/1 state and this binding appear in the overlay. |
| `,` / `.` | Decrease / increase overlay opacity by one percentage point. |
| Left / Right | Toggle opacity to 0% / 100%; repeat to restore the base opacity. |
| `1`, `2`, `3`, `4` | Switch to the initial background for Half-Life 2, Episode One, Episode Two or Lost Coast, using installed resources. |
| `[` / `]` | Previous / next unique chapter background across installed games, wrapping at the ends. |
| Shift / Alt or Option | FOV step 1.0 / 0.01, instead of the default 0.1. |
| `background_debug_mode 0` | Disable the mode and clear its temporary FOV override. |

FOV and incremental opacity keys repeat while held. Opening the console suspends
the debug keys. `background_blur_opacity 0..100` sets opacity while debug mode is
active; `background_map_fov [degrees]` queries or sets the background FOV override
(the explicit range is 1–170 degrees).

The mode is limited to the main-menu background/loading context. Starting gameplay
disables it, and background debug and viewmodel debug modes exclude each other.
During background loading or failure, the loading presentation can force the blur
fully opaque; the opacity comparison becomes meaningful once the background is
ready. The FOV/opacity tools are runtime diagnostics, not saved gameplay camera settings.
The standard-blur override is the saved exception: turning debug mode off does not
reset it. Holding `-` does not repeat the toggle, and the key is inactive while the
console is open.

## Live AI debug session (agent link)

When built with `hl2-debug` (`debug-tools`, on by default), HL2-RS exposes agent-link
commands over the retail `-condebug` console log and `-usercon` Source RCON server:

- `ui_dump`: prints UI state (mode, open windows, menus, pending map, loaded map, eye position, angles, paused/loading state) as one `ui_dump {json}` line.
- `getpos_feet` (debug tools only): prints the player feet origin as `setpos x y z; setang pitch yaw 0`, paste-ready for playtest plans. Retail `getpos` prints the eye, so pasting it into `setpos` lifts the player by the eye height; the F1 overlay footer prints the feet line.
- `setpos_eyes <x> <y> [z]` (debug tools only, needs `sv_cheats 1`): moves the player so that the eye is at the point, so the numbers retail `getpos` prints can be pasted as they are. Without z the eye keeps its height.
- `npc_dump [radius|id <entity>]`: prints nearby (default 512 units) or one entity's NPC AI, actbusy, and goal state as one `npc_dump {json}` line.
- `say_context [text]`: sends the agent a message together with a snapshot of the moment Enter was pressed (see below). Retail `say` is unchanged.
- A map file's `entities` list (at its top or in a style) removes, moves or changes the
  installed map's own entities by Hammer ID (`map_dump` shows them), keeping names and outputs,
  and adds new ones by class. Follow and lead goals (`ai_goal_follow`, `ai_goal_lead`) take
  hold and let go on the running map; `ent_create` makes one for this run only.
  NPCs a file adds, changes or removes apply on the running map (a class not on the map is
  loaded first; one with its own `model` needs an NPC with that model there). Bringing back an
  NPC of the map, or changing other point entities, loads the map again where you stand;
  `map_ext clear` brings the originals back.
- `chat_mode <0|1|2|3>` selects no prefix, `say `, `say_context ` or `prompt `. Erase the prefix to enter a command.
- `agent_status [--speaker <name>] <thinking|waiting|clear|text>`: updates or clears the replaceable inline console status line (`thinking` / `waiting` presets or custom status text, pinned as the last line beneath incoming console output until replaced, cleared, or superseded by a remote `say`; `agent_status` is omitted from `sv_rcon_log` output).
  The name labels the console status and its gameplay caption. Pass `--speaker <name>` to the
  RCON helper for an agent-sent status. The watcher sends its automatic notices as `Console:`.
- `agent_resume`: prints launch arguments that restart at the current map, eye position, view angles, and open menus (`--map`, `--position`, `--yaw`, `--pitch`, `+gamemenucommand`, `+gameui_activate`, `+showconsole`).
  For a living player on a gameplay map, the arguments include a map-bound equipment snapshot.
  The debug plugin restores suit, health, armor, weapons, loaded clips, reserve ammo, and the
  active weapon. A missing active weapon model uses the normal asynchronous weapon loader.

The `/hl2-session` skill and its cross-platform Python 3 helper scripts (`session.py`,
`rcon.py`, `watch.py`, `restart.py`) live in
`.agents/skills/hl2-session/SKILL.md`, with a
forwarding entry at
`.claude/skills/hl2-session/SKILL.md` for
Claude Code.

Authenticated RCON clients can send named chat with `say_as <speaker> <text>`. The
session helper uses it for greetings and for `--speaker <speaker> "say <message>"`.
The name labels the message in the console and captions. Plain remote `say` uses
`Console`. Names are display labels supplied by the authenticated client.

### Console over the running game (`gameplay_console`)

`gameplay_console 1` (off by default, saved) makes the console key open the console across the
screen over the running game, below the F1 header or at the top without it. It is the same
console: log, history, completion, selection, the Edit menu and the `chat_mode` prefix. It takes
the keyboard and the mouse, so the player stands still, but nothing pauses and commands act at
once. Escape closes an open list or search first, then the console; `showconsole`, `hideconsole`
and `toggleconsole` work on it too. The console and the F4 panel never show together: opening one
closes the other.

It shows five lines of the log. The completion list has the overlay's colors on a slightly paler
background, opens below the command line, off the log, and takes at most three lines, `...`
ending the last when there are more.

`show_gameplay_console 0|1|2` shows it whatever `gameplay_console` says, and is not saved:

- `0` hides it.
- `1` shows its last five lines alone, to read while playing. It takes no key and no mouse, and the
  F4 panel opens below it. It stays through a map change. A console opened over it goes back to it
  when closed.
- `2` opens all of it, as the console key does with `gameplay_console 1`; the same keys close it.

Typed in the console over the pause menu, `1` and `2` go back to the game. They need a loaded map.
`bind F6 "incrementvar show_gameplay_console 0 1 1"` turns the log on and off. No bound key runs while
the whole console is open; close that with the console key or Escape.

`pause` opens the pause menu as always, and the console is back when the
game goes on. In the pause menu, in the main menu and while a map loads, the key opens the
usual console window. Loading a map closes the console.

### Losing the window focus

The game does not pause when another window gets the focus: it frees the mouse and goes on, at the
`engine_no_focus_sleep` frame rate and silent while mute-when-unfocused is on. The mouse is the
game's again when the focus is back.

### Developer keys

F1 to F4 are ordinary bindings of console commands, set where the key and the command have no
binding yet. `bind`, `unbind` and `bind F1` work on them.

| Default | Command |
| --- | --- |
| `bind F1 "incrementvar debug_overlay 0 2 1"` | `debug_overlay [0\|1\|2]` (saved): 0 shows nothing. 1 shows one line at the top (map on the left, statistics on the right) and one at the bottom (position, frame time, counts). 2 adds the key hints, the friendly fire line and the rows of running profilers. On a narrow screen the top line of 1 drops its first statistics, so the two ends never meet |
| `bind F2 "debug_noclip"` | `noclip` without `sv_cheats` |
| `bind F3 "debug_loadout"` | `impulse 101` without `sv_cheats` |
| `bind F4 "debug_spawn_menu"` | Opens or closes the NPC and prop spawn menu; from the pause menu's console it also goes back to the game |

F1 also works in menus, and F4 closes the menu while its filter has the keyboard. A key other
than a function key does neither, as it would be typing. A key saved for the older `loadout`
binding moves to `debug_loadout`, and an overlay saved as shown comes back as level 2.

### Size of the developer overlays

F1, F4, the viewmodel and background tuning values and `debug_geometry` use the developer
console's font and size, which follow the screen height: 12 pixels at 720, 18 at 1080.

### Messages with a snapshot (`say_context`)

The agent often reads a message a minute later, when you have walked on. `say_context make this
door wider` therefore saves what you saw, and prints one line once it is saved:

`Player to agent #4: make this door wider [d1_trainstation_02, func_door 212] -> <folder>`

Aim at what you mean, open the console, type, press Enter. Quotes and semicolons are kept, and
the text stays out of the saved command history. Without text the spot is marked, so the command
can be bound: `bind mouse4 say_context`. From a bound key or RCON the line is split like any other
command, so a semicolon there ends it. With `chat_mode 2`, Enter on the bare prefill also marks
the spot.

The folder holds:

| File | Content |
| --- | --- |
| `summary.json` | Text, number, time, map, feet, eye and angles with a line that goes there, and what is under the crosshair: kind, number, bounds, size, material, exact point. Written last |
| `view.png` | The game without console and menus. With either open, also without HUD: the crosshair is the centre of the picture. Otherwise the frame as you see it |
| `ui.png` | The screen with its menus, when one is open (the console alone is none) |
| `geometry.json` | As beside a screenshot, plus up to 64 props and brush entities within 1024 units |
| `entities.json` | Every entity, nearest first, with its state and all its keys |
| `npcs.json` | What `npc_dump 2048` prints |
| `ui.json` | What `ui_dump` prints, the inventory, and the arguments of `agent_resume` |

Folders are numbered on from the highest in `<temp>/hl2rs-agent-session/messages/`, so they
survive a restart of the game. Without that folder they are in `agent-messages/` beside the
settings file. The newest 50 are kept; a picture is not compressed (6 MB at 1920x1080, so about 340 MB for all). Clean-up
touches only folders with the feature's marker file, and only files it wrote. Nothing is written
into the installed game, and no password or launch argument of the game is saved. The pictures
need the offscreen game frame and are left out while the window is being resized.

## One request to an agent (`prompt`)

`prompt make this wall brick and add a lamp over the door` starts an installed command line
agent, which does it with console commands in the running game, answers in one chat line and
ends. Set it up once with the `.agents/skills/hl2-prompt` skill, or: `prompt_agent <none|claude|opencode>` (saved,
`none` by default). The agent's own program holds its sign-in.

**Your words and a snapshot of the view, picture included, go to the agent's provider.**

- Only you start it: a line typed in the local console (sent as written, quotes and semicolons
  too) or a key you bound (there a `;` ends the text, as for any command). Config files, `+`
  startup lines, map logic, replays and RCON are refused, since it costs money.
- It also gets the console's last 200 lines (`console.log`, repeats collapsed, what follows
  "password", "token" and the like removed), which go to its provider too.
- "This" and "here" mean what you look at when you send it (the `say_context` snapshot). The
  status line shows that it works; the commands it runs are printed as `prompt: ] ...`.
- Your request shows in the console as chat does (`Player: ...`) and, like chat, is kept in the
  console's history for that run only.
- Its tools are served by the game on loopback for that one request behind its own token: run a
  console command, take new pictures of your view or of what its drone sees (to check its work), and list, read and edit the running map's
  extension files (in the folder `map_ext` uses; an edit that does not load is refused, and
  `map_ext reload` shows it). No other files, shell or web.
- It may run every command, cheats too (after `sv_cheats 1`; the answer says if that was
  turned on), except those in one table in `plugins/hl2-debug/src/prompt.rs`: `quit`, `exec`,
  `bind`, `alias`, `prompt*`, RCON settings and others that end the game, outlast the request,
  write files or get around the table. An alias of yours is refused as well.
- One at a time. `prompt_cancel`, `prompt_time_limit` (seconds, 600), `prompt_max_commands`
  (200) and closing the game end the agent and what it started.
- Brush edits it makes are stored like yours; `brush_undo` takes them back one by one. No
  console command hangs a lit lamp on a wall, so a "lamp" it adds is a prop without light.

## Agent drones (`drone`)

A drone is an agent's own point of view, shown to you as a tinted city scanner with its name:
Claude orange, AGY blue, Codex white, OpenCode black. It is a ghost: it flies through walls, and
nothing in the game notices it (no collision, damage, triggers, NPC attention or saves). Hidden
by a wall, or farther than 1500 units, it shows as an outline in its colour with its distance;
too small for that, as a ring. So it is found from the other end of a map.

| Command | Does |
| --- | --- |
| `drone` | Lists the drones |
| `drone spawn <name> [claude\|agy\|codex\|opencode] [x y z]` | A new one; the colour comes from the name when it starts with an agent's. It follows you, or stays at the given point |
| `drone go <name> <x y z> [pitch yaw]`, `look <name> <x y z>`, `turn <name> <pitch yaw>` | Flies there, faces a point, turns (positive pitch looks down) |
| `drone follow <name>`, `drone stay <name>` | Keeps beside you, out of your face; stops |
| `drone pos`, `map`, `npc <name> [radius]` | Where it is, and what `map_dump` and `npc_dump` know around it |
| `drone geometry <name> [radius] [brushes\|props\|colliders\|decals]` | The nearest 12 of each kind with their boxes, whether they are in its view (walls in between ignored), and what its middle meets |
| `drone picture <name> [low\|full] [force]` | A PNG, 480x270 or 1280x720; the line with `done` gives its path |
| `drone picture player [low\|full] [force]` | The same from your eyes, without the drones, your weapon and the HUD |
| `drone status <name> [text]` | A word on what its agent is doing, under its name; without text, none |
| `drone watch <name>`, `drone watch off` | You see through it while your player stands still |
| `drone remove <name\|all>` | |

The four steps cost more each, so an agent takes the first that settles its question: position
and lists; geometry; a low picture (layout: flat sky, no fog, plain exposure); a full one
(light, textures, animation). Asked the same with nothing changed, it answers `unchanged`:
for a list, asking once more gives all of it; for a picture, the old file is named and `force`
draws anyway, as after a change of light alone. An NPC that moves behind a wall in the direction
of the view counts as a change of the picture. Pictures are drawn in one frame and read back
without waiting; between requests nothing is drawn. Pictures lack the view's own water
reflection, bloom and colour correction; sprites, ropes and particles face your camera, and
drones are not in them. The last 50 are kept in `<temp>/hl2rs-agent-session/drones-<pid>/`.

A drone without a status of its own shows its agent's `agent_status` line (`Thinking...`), as
`prompt` sets by itself. When an agent gets a picture of your view (a `say_context` message, the
snapshot of a `prompt`, its `look`), bodies, names and outlines are gone for those one or two
frames. Your own `screenshot` keeps them.

At most 8 drones. They come along to the next map. One spawned by a `prompt` request goes when
the request ends, is cancelled or its map changes; one spawned from the console or by a session
agent stays until removed.

## Screenshot geometry and the geometry overlay

With debug tools enabled, every `screenshot` writes `<shot>.json` beside the PNG (the
image is the same name). The file holds:

- the map, the image name and size;
- the world camera that drew the image: origin, forward, right and up axes (Source axes)
  and the vertical field of view, so any pixel turns into a ray and any point into a pixel;
- the player's feet;
- the brush under the crosshair: index, side (`+z`...), point and distance;
- up to 48 brushes in view, nearest first, one per line: index, bounds, contents,
  distance, image rectangle `[x0, y0, x1, y1]` (`partial` when part of it is behind the
  camera) and, per side, its material, the material of the face drawn there when it
  differs, and the texture repeat. A brush counts as in view when a ray through the centre
  or a corner of its image rectangle meets it first, so thin slivers may be left out.

`debug_pick <x> <y>` prints the brush a pixel of the last screenshot shows, with the same
summary as `brush_look`.

A brush a generator made (`World::provenance`) names its maker in all three: the summary
adds `made by station_west/ground/hall/wall_min_y, the point at [210, 64] in its frame`,
and the dump gives `made_by` for each brush and `in_frame` for the crosshair. The frame is
the one its file measures in: for a map-extension wall, along it from its low end and up
from the floor (an opening's `x` and `y`); for a floor, ceiling or link, from the
room's min corner. Facade brushes name the facade, without a frame.

`debug_geometry 1` outlines what is under the crosshair and describes it in a panel across
the screen, above the F1 footer or at the bottom edge when F1 is off. A brush is bright
orange, with its index, its width, height and depth as seen from there, the point aimed at in
the world and on that side (to the right and up from its bottom left corner, as a map file's
`x` and `y`; on a floor or ceiling, from its lowest corner), each side's material, face and
texture repeat, and last the bounds the `brush_*` commands take; a brush that is not a box
gives the size of the box around it. So is a brush entity (a door, a window pane), with its class,
name, origin, angles, size and materials. A prop or an item is bright cyan, with its model,
origin, angles, size and skin. Both give the point aimed at in the world and from their own
origin, turned with them. `debug_geometry 2` also outlines every other brush (dim
orange) and prop (dim cyan) on the screen, the nearest 24 with their number; after a turn
it takes about a quarter of a second to find them all. `debug_geometry 0` turns it off;
with no argument it prints the mode. All of it is drawn over the map and under the menus
and the console, so it never crosses their text. A prop shows the box around its model; terrain is
not outlined.

An NPC shows its collider (the box it moves and touches with) in yellow and its hitboxes (what
bullets hit, turned with the bones) in red, bright under the crosshair and dim elsewhere. The
panel gives its class, name, model, origin, angles, the collider's size, the number of hitboxes,
and the hitgroup and bone of the hitbox a shot from there would meet. An NPC whose model has no
hitboxes shows only the collider.

`debug_geometry 3` shows what NPCs move by. It keeps the outline and the panel of the crosshair,
and leaves out mode 2's other outlines and the hitboxes, which would bury the rest:

| Drawn | Colour |
|---|---|
| Node on the ground (a square), and a link that is walked | green |
| Node in the air (a box), and a link that is flown | light blue |
| Climb node (a box with a line where it faces), and a link that is climbed | magenta |
| Link that is only jumped | violet |
| Link an NPC failed to move along in the last seconds, which routes avoid | dark red |
| Link that is switched off (`info_node_link`) | grey |
| The box an NPC moves with | yellow |
| What ended an NPC's move, with its name | red |
| What physics presses against an NPC | pink |
| What an NPC stands on | white |

A link has the colour of the way a person's hull travels it, or else the first hull that can; one
that is both walked and jumped is green. Nodes show within 1024 units and fade with the distance,
NPCs within 2048, and both only in view: a node behind a wall is left out, and a link shows when
one of its ends does. The ladders and walk points of map extensions count too.

The contacts are the simulation's own (`Physics::npc_stop`, `npc_touching`, `npc_footing`), not
boxes that overlap, and are drawn over the crosshair's outline. What ended a move stays for two seconds, as a blocked NPC waits 1.5 s before
it tries again. It may be a clip brush, which nobody sees otherwise, another NPC, or a door. Terrain
and the player stop NPCs too but are not outlined. A jump, a climb, a helicopter and a dropship
report no stop. To step through all modes with a key, bind
`incrementvar debug_geometry 0 3 1`.

## Debug objectives (timed playtests)

With debug tools enabled, run `objectives load cfg/playtest_14_12_26.json` in the
console for the [December playtest](objectives-backlog.md). It reloads Station 02,
enables cheats, moves the player and changes maps. Use a disposable session with
sound on. Restore the previous cheat setting afterwards.

During focused gameplay with a running plan, press **9** for `objectives previous`
or **0** for `objectives skip` on the number row. Each press moves once. The shortcuts
leave saved bindings alone and yield to the console, menus and debug modes.
Previous restarts the preceding step of the current sequence with fresh checks,
returning to its map if needed. A parallel group is one step. The timeline keeps
earlier attempts. At the first step there is no previous step.

On death, release the controls and press Jump to respawn. A same-map death reload
keeps the objective clock, active tasks and accumulated counters. It reruns active
`on_start` commands for that map, so use repeatable setup. The map rebuilds its
world and inventory. Earlier physics state and player position are not saved.
Ordinary map changes outside the plan still clear it.

`hl2-debug` runs timed playtest plans for guided profiling captures. A plan is a JSON file
of tasks: walk to a point, toggle the flashlight, equip or fire a weapon, throw a grenade,
break props, spawn entities, open a door (`entity_moved` with `min_angle` for rotating
doors), or hold a view for N seconds. The root and each child use `id` and `title`
and can be a leaf, a nonempty `sequence` or a nonempty `parallel`.
Omit `condition` on a leaf for manual inspection. It waits for skip and accepts
neither a task deadline nor `fail_if`. Group and session limits still apply.
A manual skip advances the sequence and is recorded as skipped. It earns no
completion credit. Children can be leaves or
more groups, up to 16 group levels below the root. A sequence runs its children in
array order. Apart from manual skips, it stops on an unsuccessful child unless `continue_on_failure` is true.
Parallel children start together. A child task or group can be `optional`, and
`min_completed` counts completed direct children. Deadlines apply to all descendants.
`objectives skip <group-id>` skips that group's remaining descendants. Only top-level
steps are numbered. The console status and report retain the hierarchy.
A card in the retail key-hint look at the top
right lists the tasks you can do now, with live progress and `%command%` keys. It also
shows the capture time and, while a profiler records, the trace size. A count such as
`3/5` shows only when a task needs more than one. Performance plans can also trigger
from live rolling 1 s FPS via `{"fps_below": {"max_fps": 115.0}}` (or `hold` `while`
`fps_below`), and objective transitions log to `game.log` for external profiler triggers. The card displays
hold time as elapsed/target and the distance to a reach objective's completion radius in
Source units. A reach takes either `pos` and `radius` (the eye within that sphere) or `mins`
and `maxs` (the eye inside that world box, whose distance is to its nearest point). A negated sphere reach with no facing requirement
displays distance from the start and the radius to leave, such as `120/180 u`. The task's deadline remains a
separate countdown. Captions emitted directly by objective hooks last 1.5 times as
long as a regular runtime caption. Named agent chat and gameplay status captions
last twice as long.

### Authoring spawns

`setpos` sets the feet and retail `getpos` prints the eye, so harvest
positions with `getpos_feet` (the F1 footer prints the same feet line) instead of
converting by hand. Anchor each teleport to a named subject or a harvested position,
compute `setang` from eye to subject (`yaw = atan2(dy,dx)` degrees,
`pitch = -asin(dz/len)`, positive pitch looks down), always give all three `setpos`
coordinates (an omitted z keeps the previous height), and delete the teleport when the
previous card already ends in the right place. See the spawn-grounding plan in
[DESIGN](DESIGN.md#playtest-spawn-grounding-2026-12-16).

A task with several mutually exclusive ways to complete it gives its `condition` as
`{"one_of": [{"id": "crowbar", "title": "...", "condition": {...}, "on_complete": [...]},
...]}`: at least two cases with unique ids, and only as the task's whole condition (not
inside `all`, `any`, `not`, `hold` or `fail_if`). The task completes when any case holds;
the first case in list order that holds on that frame is credited, and its `on_complete`
lines run after the task's own. The card shows the task as `[ ] Label:` with one indented
`• case label` row per way (no optional mark: one of them is needed); once done, only the
credited way stays. `objectives status` prints `done (<case id>)`, and the report's task
and its `complete` timeline entry carry `case`.

- `objectives load <path>` arms a plan file, read off the frame thread. Paths are
  relative to the working directory.
- `objectives push <json>` arms an inline plan. Write it with `'` quotes, because the
  console strips `"`.
- `objectives start | pause | resume | skip [id] | previous | stop | clear | status`: `skip` with no
  id skips every active task, so a blocked door never stalls a capture.
  `status` lists every step, group and task with its state (active, done, skipped,
  dropped, timed out, failed). Completion shows what each operation does.
- At startup, use `+objectives load <path>`. Every command also works over the remote
  console.
- A plan whose text contains `//` must be pushed in double quotes with single quotes inside,
  for example `objectives push "{'id':'drill','title':'A//B','sequence':[...]}"`, because `//` outside quotes
  starts a console comment.

Kill and survivor conditions: `{"kills": {"count": 5, "weapon": "weapon_357", "classname":
"npc_manhack"}}` completes after five matching kills since the task unlocked (both filters
optional, class names in any case). Only the player's bullet and melee kills carry a weapon;
projectile, physics and NPC kills are not counted. `{"entities_alive": {"classname": "...",
"min": m, "max": n}}` compares the live count with inclusive bounds (give at least one). With
`"max": 0, "require_seen": true` it holds only after a live target was seen and none is left, which
leaves time for late-loaded spawns; as `fail_if` it fails a kill task once every target is dead,
whoever killed it. When the last target also gives the last required kill, completion wins.
`"targetname": "name"` narrows the count to entities with that name, for example one named boss
among other manhacks.

Delivery condition: `{"deliver": {"parent_classname": "npc_manhack", "count": n, "mins": [x, y,
z], "maxs": [x, y, z]}}` completes once `n` (default 1) distinct gibs of entities of that class,
each held by the player (by hand or with the gravity gun) since the task unlocked, have been let go
with their centre inside the world box; a gib counts once however often it is delivered. A gib held
inside the box, or one lying there that was never carried, does not count. With `n` above 1 the
task shows its count. On a task with a single `deliver` condition, the predicate
`"delivery_shortfall"` in `fail_if` checks whether live, undelivered gibs of the right class
can still cover the remaining count. A held gib is available, and a delivery stays credited
after it fades.

**`spawn_at <class> pos <x> <y> <z> [pos <x> <y> <z> ...] [targetname n] [model p]
[additionalequipment w] [clearance ground|air]`.** Spawns one entity per `pos` (up to 32), in order, at exact
coordinates; the options apply to each, and `pos` groups may come before or after them, as
space-separated keyword pairs like `ent_create`'s. A batch sharing one targetname is reached by a
single `ent_fire <name> <input>`, for example `ent_fire mh_wave1 kill`. NPCs go through the NPC
spawner, everything else (items, weapons, `prop_physics` with `model`) is queued as a model spawn.
For NPCs, `clearance ground` checks the descent to the floor and `clearance air` checks the
spawn hull. Both try nearby positions at the requested height when a spot is blocked.

**`caption <text>`.** Shows the text as a subtitle on the game HUD for 4-15 seconds (by length),
through the same runtime-speech path as the remote Console speaker, so it appears whatever the
Options > Audio closed-caption setting is. Plain text is white; the retail caption tags style it
the same way the installed captions are, through the shared caption HUD: `<clr:r,g,b>` colors the
text after it, `<B>` and `<I>` toggle bold and italic, `<cr>` breaks the line. The line is also
logged to the console as `caption: <text>`. The manhack playtest writes its objective messages in
orange, `caption <clr:255,160,40>Too slow: three more behind you.`, apart from the game's white
captions and the agent's cyan chat.

**`on_map_loaded ["line"]`.** Runs one console line once the next gameplay map has finished
loading, after the loading screen; a failed load drops it with a console line. No argument prints
the pending line, `""` clears it, and a new line replaces the pending one. Retail console scripts
have no such wait (maps use `logic_auto` OnMapSpawn).

**Station manhack challenge.** With `hl2-debug` and the repository as the working directory,
enter `objectives load cfg/manhack_trilogy.json` anywhere: from the main menu, on any map or
again after a run. Its top-level `"map": "d1_trainstation_02"` with `"map_force_reload": true` reloads the map as
a fresh game, waits to arm until the map finishes loading, and its root `on_start` enables
`sv_cheats 1`, makes the player mortal (`global_set gordon_invulnerable 0`), places the player
before the opening to the courtyard facing it, gives the suit, crowbar, .357 and one box of
.357 rounds with retail `give` (six rounds loaded, six in reserve), seven batteries (100 armor),
and spawns two waves of five manhacks in the walled courtyard. One standalone JSON file holds the
setup, story, rewards, penalties and finale commands (`manhack_trilogy`).

- stage 1, together: kill five manhacks with the revolver in 40 seconds of live play (success
  gives a large .357 box, a shotgun and a box of buckshot; a timeout spawns three manhacks behind the player; no
  manhack left first brings a stunstick metrocop) and kill all ten with anything (the SMG, two
  SMG1 ammo clips and an SMG1 grenade).
  Killing one with the crowbar is optional (two batteries); if the required tasks close first it
  is dropped and a second wave of five arrives. However stage 1 ends, stage 2 follows;
- stage 2: carry two manhack gibs (+USE; the gravity gun comes later in the campaign) to the
  trash can next to the can cop and let them go inside. Two manhacks spawn away from the
  bin when the step opens, supplying fresh gibs if the courtyard pieces faded. There is no
  countdown. Once all manhacks are gone, too few undelivered gibs fails the step
  and ends the plan. Gibs can begin fading 25 seconds after they fall when out of view.
  After both deliveries, kill any remaining manhacks as the last task within stage 2.
  If none are alive, the cleanup stays hidden and the finale starts automatically;
- stage 3, "Return of the Manhack": the two gibs combine and come back to life above the can
  as one practically unkillable manhack (5000 health, set by `ent_fire mh_boss sethealth`).
  Its one-way `SetRelationship` overrides make the player its only hostile target.
  Lead it to the plaza doors (`station_entrance`); as you reach them two rebels appear
  in the plaza. The squad is hostile to the boss. Three
  seconds on, the boss drops to 25 health, the health of a normal manhack. At completion
  the rebels put away their weapons and join the plaza citizens' activity goal. One has a
  preferred plaza seat. After sitting for up to 20 seconds, each walks away to an authored
  exit and leaves, using the same replacement relay as the plaza citizens.
  The lure comes first; once it is done the second task, "Defeat the reborn manhack"
  (180 seconds of live play), opens and lists its three ways: finish it with the crowbar
  (an extra caption), let the rebels finish it (a killing blow by either squad member), or
  destroy it any other way. Whichever way kills it is credited, the first listed when
  several hold at once, and the card keeps only that way beneath the done task.
  Timing out on either finale task ends the plan. Run `objectives load cfg/manhack_trilogy.json`
  to start a new attempt; completing the finale strips weapons, ammo, and the HEV suit via
  `player_weaponstrip` (`StripWeaponsAndSuit`) and restores `gordon_invulnerable` to `1`.

`objectives status` shows each task's progress and time. A plan file has no 1024-byte alias
limit; any root or sequential subgroup/task (disallowed inside `parallel` groups) can also declare
`"map": "<name>"` to load a gameplay map before unlocking. An already loaded matching
gameplay map is reused unless `"map_force_reload": true`. The flag defaults to false and
has no effect without a `map`. Outcome lines can chain another plan with `objectives push`
or `objectives load`.

Run `objectives load cfg/3crowds_spawn.json` to spawn three crowds in Station 02:
nine AR2 elites in the courtyard, sixteen SMG and sixteen shotgun soldiers in the plaza,
and thirty manhacks at the playground. Ground troops spawn above standing height and
drop into place. Reload the plan to add another batch to the current map. Its three
parallel tasks track the surviving members of their respective crowds, including any
survivors from previous batches.

Two clocks run. The capture budget (`session_deadline_s`) is wall time and never pauses.
Task deadlines and `hold` count only live play, so menus, the console, loading and
death pause them. `on_finish` is `keep_open`, `finish_trace` or `auto_exit`, which quits
on budget and writes the report. The run report gains
`render.simulation.debug_objectives`: each task's outcome and a timeline of every
transition. Each entry is stamped with `unix_seconds` (to slice `frame_windows` and
resource samples) and `stage_sample` (to slice `pipeline_compiles` and `cpu_stages`).
`test-inputs/objectives/smoke.json` is an example; `docs/DESIGN.md` (Debug objectives)
describes every field.

## Long-session slow-spot record (`perf_record`)

`perf_record <path> [budget_ms]` (console, `+` launch argument or RCON) records live play to a
JSON-lines file for as long as a session runs, without `--profile` and without growing memory.
Loading, pauses, menus and deaths are left out. The default budget, 8.33 ms, is one refresh at
120 Hz. A second is slow when its mean frame time is over budget and a hitch when its slowest
frame is over twice the budget.

What the file gets:

- **`start`**: the settings.
- **`map`** for each map visit: frames, mean frame time, a fixed histogram (bounds 4.17, 8.33,
  11.1, 16.7, 25, 33.3, 50 and 100 ms), the slow and hitch second counts, and the five worst
  seconds with the player's position and view.
- **`episode`**: a run of slow seconds within 512 units of where it began, as one line with
  its worst second. Up to three normal live seconds may fall inside it, so standing in a slow
  place adds one line, not one a second.
- **`waypoint`**: the position and view every 256 units of travel. This is the route for later
  scripted replays of the same places.
- **`capped`**: written once the file reaches 64 MB. Episodes and waypoints then stop, and their
  count is reported, while map summaries continue.
- **`stop`**: totals.

Output is buffered and flushed every 10 s and when recording stops or the game shuts down. A
crash loses at most the last 10 s. `perf_record stop` ends the record; `perf_record` or
`perf_record status` reports the bytes written. A synthetic ten-hour session (unit test) writes
2.5 MB. To find bottlenecks, re-run an episode's position headless with `--profile` for full
stage tables.

## Performance tracing (`/hl2-performance-trace`)

The `/hl2-performance-trace` skill and its cross-platform Python 3 scripts
(`capture.py`, `trace_summary.py`, `trace_waste.py`, `resource_sampler.py`,
`metal_gpu.py`, `sample_summary.py`) live in
`.agents/skills/hl2-performance-trace/SKILL.md` (with a forwarding stub at
`.claude/skills/hl2-performance-trace/SKILL.md`). `capture.py` wraps preflight
checks (`status`, disk headroom, idle GPU sample), profiling builds (`stages`,
`pacing`, `trace`, `trace-alloc`), live `/hl2-session` or `--background` headless
captures under `artifacts/perf-traces/`, macOS `xctrace` / `sample` recording,
automated trace/waste/resource/GPU analysis with safe raw-trace pruning, and
restoring the everyday non-trace build (`restore`).

## Map extensions (proof of concept)

To edit a map file with an assistant, start from the one-page guide in `.agents/skills/hl2-map-ext/SKILL.md`. Its `map_check.py` loads the file in a hidden game and prints only errors, what changed and what stands at the places asked for.

Off by default; build with `--plugins advanced-options,debug-tools,map-extensions`. Automatic loading is off by default: a map file applies only once enabled or loaded by command. `map_ext enabled [0|1]` prints or saves whether the default map extensions load automatically across restarts (stored in `extensions.map_ext_enabled`) and updates the running map; explicit session selections (`map_ext load`, `builtin`, `push` or `HL2_RS_MAP_EXTENSIONS`) keep priority. `map_ext load <folder>/maps/<map>_ext.jsonc` uses that file alone and, if its map is being played, changes the running map to match, as `push`, `reload`, `builtin` and `clear` do (for another map it names the one to run); `map_ext load <folder>` uses every file of a folder with `entities/` and `maps/` inside, and plain `map_ext load` the folder in use, or the plugin's own from a checkout. `map_ext wall` measures the map wall under the crosshair: its width and height from the ground, the way it faces, places with no wall in it, and for each storey how deep the space behind is free along it, in 16-unit steps up to 512 deep, and what comes then (the map's own space, the sky or what an edit built); it then prints a building to paste into a map file, with that wall as the facade and a room with a door (a window upstairs) at the crosshair. It changes nothing, and only sees straight walls along x or y. `map_ext builtin` uses the files built into the plugin, `map_ext clear` goes back to the map as installed, and `map_ext status` names what is loaded. A map file may list `styles`, other looks of the map with their own materials, reflections and additions: `map_ext reload <style>` (or `map_ext load <path> <style>`) shows one, without a name the file as it is. At startup, use `+map_ext load <path>` or `HL2_RS_MAP_EXTENSIONS=<path>`. A map file (`maps/<map>_ext.jsonc`) lists buildings: facades, the parts of the map's outer wall with every door and window onto the street, and the storeys of rooms behind them, joined by doors, stairs and ladders. Map files and descriptors are `.json` or `.jsonc`, read the same way: `//` and `/* */` comments and a comma after the last item are fine (the `edits` file loses its comments when a command rewrites it), and one file may not be there under both names. The end of `maps/d1_trainstation_02_ext.jsonc` lists everything a map file can place, with the keys and their defaults. A facade has the `corner` at its bottom left as seen from the street, the way it faces (`facing`: 0 is +x, 90 is +y; only multiples of 90 so far), its `width` and `height`, and optionally `thickness` (16 units if unset: how far behind its face the rooms its openings lead to start, whatever `min` or `max` they give on that side) and `repaint` (a `panel`, from `y` up). On every wall `x` and `y` start at the bottom left corner as you face it, a facade from the street and a room's wall from inside; on a floor or ceiling, at the room's min corner. They place a door or window by its own bottom left corner and a lamp by its middle. `to` names the room behind the opening; the hole goes through whatever the map has between the facade and that room. An opening that meets no wall is named in the console. A map brush that reaches into a room loses that part; the rest of it stays. Where the map's wall is thinner than the space between the facade and the room, the room's own wall fills it. Grass goes from ground that an edit paints, covers or takes away. Rooms are composed from `entities/*.json` descriptors: panels (installed material, thickness, texture repeat) and room kits.

`skybox`, `sun` and `fog`, at the top level of a map file or in a style, change
the 2D sky, the sun's disc with its glare, the fog of the map and of its 3D
skybox, and the way the shadows of moving things fall. They change live. The
light in the map stays as it was compiled. `map_ext style` prints those of the
running map as keys to start from.

An `opening` descriptor has a size and may place models such as the rotating
`door.wood`, the two leaves of `door.frosted` or the frame of `window.wood`.
It can also place a fixed pane and a moving leaf. A door's `leaf` descriptor
sets its material, thickness, motion and speed (in `keyvalues`). Its `windows`
list cuts individual breakable panes into the door. Give each pane `x`, `y`
from the bottom left, `width`, `height` and optionally `glass` (default
`glass.window`) and a clockwise texture `angle`.

The shared windows in `entities/windows.json` include the four panes of
`window.tilting.station` and the fixed arch of `window.arched`. A `window`
descriptor can specify a frame around a grid or individual panes. Rectangular
windows can also turn or slide. Place one by id and optionally change its size,
`glass` or `angle`. Individual panes keep any glass or angle they specify.
A `glass`, `leaf` or `window` descriptor can fill an opening directly.
Supply both dimensions for `glass.window` and `window.tilting.narrow`.

Use opens and closes moving leaves. For `door.hinged` and `window.tilting`
choose a `hinge` (left, right, bottom or top as seen from the side that lists
it), `turn` in degrees up to 90, and `opens` (in, out or both). A tilting sash
sits in a fixed casing. For `door.sliding`, set `slide` to left (default),
right, up or down. The metal door leaves a 4-unit edge to press when open.

`width` and `height` also resize an `opening` descriptor whose parts are built to size, hole included; one made of models (`door.plain`, `door.frosted`, `window.wood`) keeps its size. `depth` sets how deep in the wall the middle of any door or window stands, from the face it is listed on (the street's, or the room's that lists it); halfway through if unset. A leaf that slides must stay inside the wall. A tilting window's glass breaks like any other and its frame stays. `stairs` on an opening of a facade builds steps along the wall from the foot of the facade up to it, so they follow the door: `from` (`left` or `right`, the end they start at), `style` (`solid`, or `hollow`: slabs `thickness` thick that stick out of the wall), `width`, `height` (the highest a step may be; 8 if unset, as in the station) or `steps` (their number with the landing), `depth`, `landing` (its length) and the materials `side`, `riser` and `tread`. A step over 18 high, which a player cannot walk up, is refused. Neither makes a sound. Wall panels: `wall.plaster`, `wall.indoor.plaster`, `wall.indoor.tile`, `wall.indoor.wood`, `wall.outdoor.brick`, `wall.outdoor.metal`, `wall.outdoor.siding` and `wall.outdoor.stone`. `style.walls` or a wall's `panel` puts one inside a room (any of them works there), and a facade's `repaint` paints the map's own wall around the openings. The only extension so far opens a station window and glazed, breakable upper-floor windows, a street-level doorway with a wooden door and a tilting window beside it, in a wall repainted as brick, on the d1_trainstation_02 plaza into a wood-panelled room with a sliding door to a tiled one, lit by a ceiling lamp and a wall lamp, with two storeys above it reached by stairs and a ladder, and a second 2nd-storey room behind a frosted glass door on the south side, with a tilting window where the street wall shows a painted one. Open the door (Use) on the station's west facade and walk in. `remove_static_props` in a map file takes out the map's own static props, each named by `model` and `origin` (within a unit): the model, its collision and its baked shadow go. Buildings are lit as the map compiler would: the sun, the sky and the map's lamps shine in through new openings, lamps shine out, new steps shade the ground (terrain too), and the map's trees, posts and other fixed models shade what is new. Brushes that the console adds, changes or removes are lit the same way. Stains, ivy and posters on the map's walls take the new light, go in and out with their wall, and are cut with it. That takes a second or two the first time a file is used and about half a second for a brush edit, beside the running game. Brush doors, `door.plain` and `door.frosted` let more light through as they open. Fixed props and surfaces follow them. For an opaque `prop_door_rotating` in an opening, set `closed_bounds` on its entity descriptor to the two local corners of its closed panel before scaling, as in `door.wood`. A glazed model such as `door.frosted` also lists its glass in `closed_windows`, two corners each along the panel's width and up. `map_ext props [radius]` lists those around you, ready to paste; a listed prop that is not there is named in the console. The plaza file removes the tree in front of the door. To edit live, load a file or folder, save it, then `map_ext reload`: what is loaded is read again and only what differs changes. The game keeps running: characters, props, doors and the player stay as they are, and an extension entity whose description did not change keeps its state (an open door stays open). `reload` also brings back the extension's entities that were broken or killed in play, with or without an edit: a window has its glass again, in its sash as it stands; the other commands leave them gone. The console says what changed. A change the running map cannot take (water or two-layer materials, and entity classes other than doors, breakables, ladders, lights, `func_brush` and props) says why and loads the map again where the player stands. `map_ext` and brush commands sent while the map changes wait for it. `map_ext push <json>` adds or replaces one descriptor or map file, written with `'` for `"`. A file with an error is named in the console and the previous set is kept. Brushes can be edited from the console too: `brush_look` describes the brush under the crosshair (bounds, contents, each side's material and texture repeat), `brush_find <x y z> [radius]` lists brushes near a point, and `add <x0 y0 z0 x1 y1 z1> <material> [repeat]`, `remove <brush>`, `move <brush> <dx dy dz>`, `reshape <brush> <box>`, `cut <brush> <box> <material>` and `paint <brush> <side> <material|-> [repeat [u v]]` change it, where `<brush>` is its six bounds or `look`, `<side>` is `-x` to `+z` or `look`, and a `<box>` is six numbers or `@look <sx sy sz>`: that size, centred on the point under the crosshair, standing out of the surface (sunk into it for `cut`), snapped along it to `brush_grid <units>` (whole units at first). `look` also prints that point. `brush_spawn <box> <material> [repeat]` places a box as a brush entity without a reload and prints its id, and `brush_kill <entity>` removes it or any of the map's own brush entities (`func_brush`, doors, breakables), `brush_move <entity> <x y z>` puts its origin at a point and `brush_rotate <entity> <pitch yaw roll>` turns it to those angles, both at once and without a reload (a spawned box turns about its centre; a door keeps its travel from the new place; `func_tracktrain`, `func_train` and `func_rotating` drive their own pose and are refused); `brush_size <entity> <6 numbers>` gives a placed brush new bounds about its own origin, each side keeping its material and texture in place (the map's own brush entities are refused); `brush_paint <entity> <side|all> <material|-> [repeat] [u v]` paints a placed brush (`-` keeps the material; sides are the brush's own, before its rotation), and `paint` with a map brush or `look` also shows at once, without a reload. A spawned brush is lit like a model (no lightmap). Every change to a placed brush is saved at once in the `placed` list of `maps/<map>_edits.json`, and a load that reads that folder (`map_ext load` or `reload`) brings the brushes back. Brush edits join the files in use; when the map already has an `edits` file that is not loaded, they are refused until it is (`map_ext load <folder>/maps/<map>_edits.json`). `brush_lift <brush|look>` turns one of the map's own box-shaped brushes into a placed one: it looks the same, keeps its baked light wherever it goes, and then moves, turns, resizes and paints like any other. What it hid on its neighbours gets faces, as after `remove`, `reshape`, `move` and `cut`. Sky sides get none: where a wall stood on the sky shell around the level, or hid it, the map's sky shows, as it would in a map compiled without the wall. An opening onto the nothing outside the level shows no sky of its own. From a dim room a bright sky looks white. `brush_list` shows each one's entity id (new after every load), saved id, pose, box and materials. `brush_undo` takes back changes to placed brushes without a reload. Moving, turning or killing one of the map's own brush entities is neither saved nor undone. A material the map had not loaded is read in the background and shows when ready; water and two-layer (`UnlitTwoTexture`) materials load the map again on its own brushes and are refused on placed ones. `brush_materials <part of a name>` lists installed materials, and an edit naming a material the installation lacks is refused. Brush commands sent while a map loads wait for it. Each edit is appended to `maps/<map>_edits.json` in the folder in use (the plugin's own by default); `paint` shows at once, while the other edits are saved and shown a moment later, with the light around them, as `map_ext reload` would; `brush_undo` takes edits back one at a time. Design: docs/DESIGN.md, "Map extensions proof of concept".

Add shared variants to `entities/interiors.json` or private ones to a map's
`descriptors` array. A variant needs an `id` and can `use` a named template.
Templates can inherit other templates. Objects merge by key, arrays and scalars
replace, and a nested `use` starts a new object. The loader rejects cycles,
missing templates and duplicate descriptor ids. A `prop` creates a fixture and
its `<id>.model` entity. Use `model` for an entity in a multi-part fixture,
`decor` for a non-solid prop, `lamp` for a lit prop and `panel` for a surface.
The station reference includes examples. Reload after editing a catalog.

A material anywhere in these files is its path or a look of it, for that place
alone: `{ "base": "wood/wooddoor015a", "tint": [160, 60, 50], "opacity": 1,
"gloss": 0.2, "glow": 0 }`. Keys left out are as the material has them. In brush
commands write `wood/wooddoor015a?tint=160,60,50&gloss=0.2`. Opacity below 1 is
for what is added, such as brushes, fixtures, glass and doors, not for walls.
