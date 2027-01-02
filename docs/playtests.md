# Playtests

The project's first priority (owner, 2026-12-24): play the campaign level by level, from
d1_trainstation_01 on, in this build and in the installed retail game, compare what happens, and
fix what differs until both are the same. Every session and every agent that plays a map follows
these rules. [Maps](#maps) says what is still open on each map.

## Rules (owner, 2026-12-24 and 2026-12-25)

- **From start to exit.** A map counts as played only when the walk goes from its start to the
  next map with nothing but what a player can do. A `set` step past something that does not work,
  or a route that ends early, is a fault to fix first, not an open point.
- **Move like a person.** Walk with the movement keys, strafe, turn with eased speed. No teleports,
  no snapped views.
- **Fight like a person.** React to every living enemy in sight, not only to those a route names:
  stop, take a gun, shoot until he is dead, then walk on. With an empty magazine or little health,
  go back behind cover first. At somebody who cannot be hurt after 4 seconds he shoots in passing.
- **Reload** to a full magazine after a fight, and in the middle of one behind cover.
- **Bare hands run.** Without any weapon he passes everybody by; with only a crowbar he goes up to whom he can reach.
- **Use what the map gives.** Stop at wall chargers below full health or suit power, break the
  supply crates on the way, take pickups when health or rounds are short.
- **Same walk in both games.** One route file drives both, with the same rules for fights, cover
  and reloading: a change to one walker is made to the other too.
- **Compare everything:** entity events with their times, each character's animations, places and
  headings, sounds, health and rounds at the end of a stretch, and pictures. Look at pictures of
  every map: events can match while a floor is magenta.
- **Look at what is there, not only at events** (owner, 2026-12-28). Events in retail's order do not show that somebody
  stands with crossed arms, that a poster is gone or that nothing flies past. For each map list its NPCs, animals,
  vehicles, posters and animated props from the map file, and look at every one of them in both games: is it there, what
  does it do, what comes along over the level change. A map is finished only after that.
- **Read the `Unimplemented entity input:` lines** of every run. Each names something the map asked for and our build
  did not do: `npc_maker.missing-template` stood there for every NPC that no maker made. Explain each line or fix it
  before the map counts as finished. Since 2026-12-29 a run fails by itself for a line that
  `test-inputs/expected/gaps/<map>.json` does not name, and `GROUP=walks` walks every route that way before a merge
  ([validation.md](validation.md), Running the checks). An entry needs its reason: what retail does there.
- **Fix before moving on.** What stops the player comes first, then what differs, then the next map. No map is begun
  while an earlier one has a known gap, from d1_trainstation_01 on: each has to be 1:1 with the installed game (owner,
  2026-12-28). The gaps stand under [Maps](#maps). What should wait is named to the owner first, and he decides.
- **Keep little.** For each map and game: a short video, the key pictures and the notes, in the
  ignored `artifacts/`. Delete your own raw frames, demos and decoded logs after the comparison.

## Maps

What is still open on each map, as of 2026-12-29. A map is finished when nothing is left under it, and no further map
is begun before that. A gap goes in here the moment it is found and leaves only after a look at both games. **Check
again** means: found before PR #5 was merged on 2026-12-27 and not looked at since; it may be fixed. What a
map asks for in vain stands with its reason in `test-inputs/expected/gaps/<map>.json`.

No map is finished today.

**Every map**

- Nobody has yet looked at every character, animal, vehicle, poster and animated prop beside retail.
- Shots at dead bodies: since the merge of PR #5 a body was drawn between two ticks with its hip alone, so limbs that
  lay still jumped with every tick. Its bones are blended with it now; not compared with retail yet.
- People blink since 2026-12-29; how often and how far beside retail was not looked at.
- `func_areaportal` Open and Close and `logic_autosave` Save do nothing: say of each whether a player can notice.
- After a script people are idle again within one tick of retail (2027-01-02: all thirteen scripted animations that the
  recordings of both games show on 01 to 05; 06 was not compared).
  **Open:** who waits for his script begins at once in ours, in retail at his next think. The luggage cop shoves 0.12 s
  later there, so in ours the suitcases fly 0.13 s later into his movement.
- Check again: a used prop door starts at once, in retail 0.2 s after its handle (the one at the end of 01 stands ajar and
  turns one tick after Use in both games; a closed one was not looked at again); a Combine camera's eye glows about seven times too weakly; blood marks are about 1.2 times too
  large; a pushed barrel falls 29 to 34 units behind the native one in four seconds; a rolled grenade
  lies 13 to 62 units off: since free bodies keep their spin (2026-12-31) the recorded roll is as long as retail's, but
  bends less.
- Never compared: gestures, captions, shakes. The white fade of a scanner's photo is compared since 2026-12-31 (01); black
  fades and the flashes of hurt players go the same way since then and are **not compared**.

**d1_trainstation_01**

- The `luggage` sample in the 8fcda181 walk is at 107.070 s. The scene starts at
  107.44 s and the cop's sequence begins at 107.610 s. By the next sample at
  120.135 s it is over. The play log carries the clip name and body yaw but no arm
  or weapon direction. The report's `blink` fields belong to cameras. Neither the
  cop's aim nor the passengers' eyelids can be judged from these samples.
- Barney's helmet: two faults fixed, compared with retail on 2026-12-29: the same.
- Played from start to exit in both games on 2026-12-30 and compared from the logs. Of 36 actors in the retail player's
  view all are in ours, and those who stand do so on the same places. 712 of 735 events match, most others are picks
  by chance (which spot the vortigaunt sweeps, which passer-by comes). Our frames look like retail's older key pictures
  at 20 steps from the platform to the reveal, except for the corridor below; the steps after it are **not compared**.
- The luggage cop stuck at the suitcase: fixed that day, he walks to retail's post.
- Suitcases put down by the passengers, waiting spots left by removed passengers: fixed on 2026-12-30, the events come as
  in retail's log.
- `train_platform_scanner` tries in vain to reach the girl behind the fence, six times, at retail's moments: a brush of
  NPC clip stops it. Until 2026-12-30 ours flew through such brushes and photographed her.
- The scanner's photo beside retail's (2026-12-31, staged in both games): the same sound; the screen is fully white for
  1.0 s in both, then fades within 4 to 11 levels of retail's. Before that day ours laid the white over the finished picture
  after bloom and exposure. The striders do not hear of the photographed target in ours.
- Standing sight lines use class offsets from the model headers. The installed-file check covers 76 models, including
  60 citizen variants. The player still stands at 64 units and crouches to 28. Individual differences in what an NPC
  notices along an ordinary walk remain **not tested** against retail.
- `trainstation_scanner_1` and `_2` are templates nobody makes, and `cop_spawner_1` starts disabled with nothing to
  enable it: neither appears in retail.
- What people say on Use is the same (2026-12-31, both games asked at the same places): the girl at the fence
  `cit_fence_woods`, the man on the bench `cit_nerve`, the first passenger `cit_breenagain` and then `cit_tooloud`; the
  second passenger answers nothing while he is in a scene. The two at the clock and the queue were not standing yet.
- The camera on the ceiling of Barney's room sweeps through the same poses; two stills differ by their moment only.
- Seen from the intro's train at (-6637, -6086, 76), where no player can stand, a black patch shows on the far screen: a
  wall of black behind the sky, 6,660 to 9,200 units off, drawn because its whole material is one draw. Retail leaves out
  what no visible leaf holds. **Open**, planned as a split by islands of visibility.
- The luggage cop does not point his gun. What swings between 0.32 and 0.53 of its range for 0.8 s in retail's recording
  and then falls back by a fifth every 0.105 s is his `spine_yaw`, the turn of a FACE event; an earlier note had taken it
  for `aim_yaw` by a wrong number of the pose parameter. Ours has the same rule. The map's only `AI_AIM` events are in
  `security_weapon_point.vcd` (0.51 to 4.25 s, at the player), played at the gate and in the security corridor. For the
  cop at the gate they turn the gun by about one degree in retail; ours holds it straight, which nobody can see.
- Where the loose things of all six station maps come to rest (2027-01-02, physics alone for 5 s against a retail recording
  of each map's start): of 407 that were found in both, 351 lie within one unit of retail's place, 382 within three and 395
  within ten; 12 lie farther off, before this session 31. All of ours sleep by then. The suitcase slides from the cart, the
  box under it follows, and the drum behind Barney's room stands upright. **Open** on this map: the bottle on that drum
  (entity 869) still tips over the rim and the bottle 177 falls over, both stand in retail; the lamp 765 does not move,
  retail's falls over within half a second; the suitcase 474 ends 32 units beside retail's, the box 473 slides 62 units, in
  retail 97, and the box 640 lies flat where retail's leans.
- Only the places of these things were compared, not which way up they lie (**open**). The suitcase that slides off the
  luggage cart lies flat by the wall in retail and stands on its end at the same place in ours (2027-01-02, one picture
  of each game).
- Kleiner starts 4 units too high but drops to the floor within 0.1 s, 44 s before Barney's screen shows him.
- The corridor behind Barney's door was brighter and hazier: the halo of its lamp shone through the wall. Fixed on
  2026-12-30, the pictures from the reveal to the exit look like retail's.

**d1_trainstation_02**

- The two officers of the plaza (`metropolice_plaza`) left their posts 10 s late; in four retail recordings they already
  walk when the picture comes up. Fixed on 2026-12-31: a goal that starts frees idle actors, and they look for a place in
  the same think.
- People who meet at the plaza bench walk around each other now (replay `test_manhacks`); not watched beside retail.
  Two who stand hull to hull from the start still do not get past each other: neither does Source's own rule, by the SDK.
- The player stuck beside the second box, about (-3420, -2608, 80), in 19 of 121 slightly different walks: 0 of 121
  since 2026-12-30 (a loose body that only touches him no longer holds him). In retail he walked over the suitcase to
  the same corner in one of two walks and hung on its edge for 0.4 s in the other.
- The blood on the wall was darker than retail's: the first shots always left the darkest marks. Since 2026-12-30 they
  are picked at random as in retail. On walls darker than the middle a mark is still somewhat too dark (`mod2x_factor`).
- The entrance doors' wood shone too much; changed on 2026-12-28, the views are not compared again.
- People in the food line on Use answer as in retail (asked from the side, 2026-12-31): every press gets one of the four
  `cit_foodline` scenes, and all four come before one comes again.
- `strider_1` walks down the street with its escort scanner since 2026-12-30, each stretch within 0.25 s of retail's time.
  Its stop at `strider_1_path_2` in one retail recording was the second scanner in its way: it stands about 1.06 s before a
  flyer and looks again every 4.06 s. Ours does the same since 2026-12-31 and stops when the scanner happens to be there.
  It aims at nobody and cannot be hurt yet. Its dust and the shaking ground were not compared.
- The scanners of the city keep the direction of their patrol as Source's do (2026-12-31); before, each new leg could turn
  back, and they circled where they were made.
- A cardboard box under the walking player (`player-on-box`): retail's tips over in all six walks from starts a few
  tenths of a unit apart and comes to rest around (-3353, -2552), four times on its side. Ours tips in 5 of 6 since
  2026-12-31 (0 of 7 before), about 0.08 s later, and lies 5 to 14 units beside that place (13.7 units in the recorded
  walk since 2027-01-02, after rocking on its side for longer). It does not spring back by 0.5 to 1.2 units or turn by a
  few degrees as retail's does. Pallets and flat props under a walker are **not tested**. (Retail's walks of 2026-12-30
  held the keys for half the time meant, so their numbers do not count.)
- No entity of this map is a dropship by name; retail's sky over it was not looked at for one.
- The trash can the player throws ends 45 units beside retail's: it leaves his hand with 1 unit/s upwards and 6.9 degrees a
  tick, retail's with 10 units/s and 10.5 degrees; cause not found. Its colour is the same.
- Bullet marks on props stretch along the shot as in retail and blood passes movable props to the wall behind
  (2026-12-31). Marks on what lies hidden behind the first surface, which retail also draws on models, are left out.

**d1_trainstation_03**

- The first-floor television: at fbffb28c its cord stayed visible after `Kill` and the throw left the pane whole. The
  cord goes since 2026-12-29 and the pane breaks by the throw's own three hits, as in retail, since 2026-12-30.
- In the archived views the bottle beside the seated man is visible in retail only.
  The mattress bends around an object in our view and the body at the sofa lies in a
  different pose. No settling or removal history accompanies those frames.
- One report shows `npc_flr2_citizen2` seated in six samples between ticks 300 and 979.
  Two archived walks and the 8fcda181 walk first record `sit_ground` at 3.375 s after the idle-to-sit
  animation starts at 1.275 s. The pictures span separate capture batches.
  The stairwell by the door bracer also has different sight lines. The states of the
  door and the armoured car need the event history for the same run as the image.
- The break-in starts by itself 12 s after the player comes up the stairs, in both games, and is over when the walk
  gets there; its events match. Seen from beside the door it was not compared.
- The second half of the raid was never compared.
- Loose things (2027-01-02): the two televisions that carry other parts of the map (entities 19 and 57) shift by 5 units
  when retail's map starts, ours stand still; the bottle 948 rolls 14 units in both, to places 26 units apart.
- The armoured car in the street drives and passes its last corner 4.3 s after the order, retail's after 4.15 s.
- Kicked furniture, crates and cans sound in ours since the impacts of 2026-12-30 (by the sound log; the volumes were not
  compared). Retail's walker also stepped on the paint can at (-4688, -4800), ours goes round it.
- `fleeing_citizen_1` stopped halfway and cowered; since 2026-12-30 he runs on to (-4002, -4135) and to the far room as
  in retail, whose cops are slower at the first corner.

**d1_trainstation_04**

- At 8fcda181 the report has 18 position and speed samples for vehicle 173 and 11
  for 478. Both moved. The report has no vehicle orientation and the play log records
  the drivers' poses. Neither establishes that the second vehicle stayed upright.
- Loose things (2027-01-02): one can (644) rolls 39 units in both games, to places 19 units apart.
- A cop who has raised his pistol runs on after 0.555 s, in retail after 0.42 s (0.63 s the first time).
- An open door in one view and a closed one in another cannot show whether either
  flying camera activated the trigger. Camera paths and trigger times are unpaired.
- The two armoured cars drive to their second place at the times of retail's event log (path corners 2, 4 and 7 at 5.9, 13.6 and 17.1 s after the start; retail 6.0, 13.2 and 16.1); until 2026-12-29 the second one tipped over in the last bend. Their drive was **not watched** side by side.
- Check again: the ride in the lift, whose shells no longer collide. Alyx stands still all the way down, as in retail,
  since 2026-12-30; before, she stepped aside for a player who had touched her nine seconds earlier, during a scene.

**d1_trainstation_05**

- Loose things (2027-01-02): all 53 lie within three units of retail's places; one binder (340) falls over in retail and
  only leans by 16 degrees in ours.
- The 8fcda181 walk has no report sample between 422.445 and 498.630 s. During
  that gap the play log records `lamarr` under two IDs and ten `crows` from
  452.910 to 455.925 s, then `lab_crow` from 456.030 to 459.525 s. No `crow_kill`
  record was found. Appearance and disappearance in a log do not establish visibility.
  Each of the eight rings keeps one recorded origin height. The rendered height of
  the moving parts still needs a visual comparison.
- A clear view shows the rings near the floor in retail and raised in our capture.
  Compare the animation at the same event time. The desert bird is cut off at the
  edge of the retail frame. Its absence from our picture leaves its spawn unresolved.
- Lamarr's jump that starts the failure was not seen in the packaged game yet.
- The beach with the crows and the Ichthyosaur is there again, but not compared with retail.
- Never compared: the picture over the view in the teleporter, its lightning, the trails round Alyx, the displays of the
  eye scanner and of the small teleporter.
- Check again: Barney pushes the player aside, retail's player stays where he is; Alyx stops for good when the player
  stands in her way (retail not known).
- The disc on the teleporter's hull that faces the office window (`teleport_bulk_model_1`, seen from (-7100, -1530, 215) at
  yaw 150) is nearly black in ours (8 to 17 of 255) and blue-grey in retail (50 to 73). Retail's second to fourth lamp
  light it. Ours chooses the same first lamp and then three that face away; the four that could light the disc stand
  outside, and by the rule as read a lintel hides them from the point where the light is taken by 2 units. **Open.** The
  hull's other sides are the same.

**d1_trainstation_06**

- Session 91 reported that Kleiner stayed behind in retail. In the 8fcda181 walk
  his actor 1213 was still present before departure. The arrivals list contained
  nine physics props and one rotating door. No NPC crossed in this walk.
- Sprint transfer has a unit test. The route replaces the current and remaining steps with a
  wait on arrival. It cannot certify a continuously held sprint across loading.
- In the 8fcda181 package a copy of the 05 route with `sprint` on its last two
  movement steps logged 212 consecutive sprint ticks through 35319. On tick
  35320 in 06 the route was waiting, the request and device were off and AUX
  read 68.75. Power recovered to 100. The original route never requested sprint.
- The packaged held-input check used the original 05 route plus a movement
  script with one command per tick from 35336 to 35370 inclusive. Each command
  set only `forward` to 1 and `sprint` to true alongside its tick. This kept
  the route from inserting its arrival wait until the keys were released.
  Sprint was requested and active on all 35 ticks, six in 05 through 35341 and
  29 in 06 from 35342. On 35371 both signals went off. AUX read 94.539 and
  recovered to 100 by 35461. No position or inventory was set. This checks
  scripted commands across the transition. Physical keyboard input during the
  load is **not tested**.
- The 06 walk lost one HP at each of steps 40 and 52. Both the earlier and
  8fcda181 walk finished at tick 6374 with 98 HP and the same 529 I/O records.
- The scraping of broken boards ends now; not compared with retail.
- Loose things (2027-01-02): one leaning pallet of the wagon (entity 66) falls over, retail's stays; five cans and cartons in
  the trash end 9 to 29 units off; a crate and a pallet (50, 63) at (-7640, -2860) shift by 10 and 8 units in retail only.
- Check again: the scanners in the sky.

**What crossed in the station walks**

The six standard 8fcda181 walks reported 69 arrivals. The earlier walks had the
same counts and classes. On 01 a storage crate's recorded arrival position differed
by 0.007 units. All arrival records from 02 through 06 matched the earlier walks.

| From | Recorded arrivals |
| --- | --- |
| 01 | 38 physics props, four rotating doors and one dynamic prop |
| 02 | One rotating door |
| 03 | `citizen_DoorBracer`, `door_bracerProp` and one physics prop |
| 04 | Alyx and one dynamic prop |
| 05 | Nine physics props and one rotating door |
| 06 | Ten physics props |

The 03 report lists ragdoll 793 separately from the physics prop named
`lady_mattress` (260). Neither appears among arrivals. The report lists no
rejected candidates or overlap with the transition volume. The play log includes
changes to nearby objects only. These walks cannot settle eligibility for ragdolls,
fires, linked physics objects or followers outside the volume.

**d1_canals_01** (begun, waits for the maps above)

- The `a7cebb6a` release group exited alive after a 12-second timeout at step 116, past
  the shield. The player reached the step at height 576 instead of the earlier 384.
  A recovery sidestep on step 114 went in the opposite direction. Treat the live exit
  and the skipped objective separately. The isolated APC test left the target alive
  after three guided projectiles on this revision and on `34d1355d`.
- Both isolated comparison runs exited alive. The earlier package completed the shield
  step without a timeout. The new package also cleared it in this run but gave up on the
  barrel objective at step 103 after 15 seconds. The route is not consistently clean.
- 2027-01-02, nine walks with starts up to 0.9 s apart: two of four with the build before the new resting places and two
  of five with it reach the exit, all with full health. In one the two cops above the barrel stairs (`barrelpush_cop2`,
  `barrelpush_cop3`) shoot him down to 19 health, he falls off the stairs and the walk never finds back. In two he dies of
  bullets and a grenade: on these stairs, and before the gate he opens at (1064, -6656), where he is held up with both
  builds. In two he loses most of his health and stays behind near (848, -6672) and (744, -6164), which was not looked
  into. The walk needs better ways to fight.
- Police change between standing, aiming, crouching and cover without the transition animations.
- `barrelpush_cop3` and `ledgejump_cop1` find the player less often than in retail; `barrelpush_cop1_assault_rp` reports
  an arrival that retail does not.
- The supplies at (760, -6196, 520) and (686, -3390, 257) were not reached.
- The fights of its four squads and the flocks at the citadel were never compared.

**d1_canals_01a** (begun, waits for the maps above): the route does not reach the exit yet.

- In the `a7cebb6a` release group the last sample, ammunition, was at tick 16,260 with
  13 HP and no armor. The last six losses coincided with player bullet contacts. Health
  reached zero at tick 16,448 on step 125. No destination was recorded. Compare changes
  in counters with health on the same tick before attributing a hit.

**ep1_citadel_00** (waits until Half-Life 2 is finished; owner, 2026-12-30)

- Its walk reaches the exit again, four runs of four on 2026-12-30, since the player slips past a loose body that only
  touches him. With the first build of that day's impacts six runs of six ended at step 72: the car (#158) that he
  punts off the ledge came to rest on it at (-6957, 5415, -116) and he fell into the shaft beside it.
- Not known: how far the car flies in retail. Record that punt there first.
- On 2027-01-02 the van vanished in one walk as it crashed through the gate: pieces of the gate killed the unseen figure
  that carries it (`npc_furniture`), and what hangs on it went too. Source's outlives every hit (Source SDK
  `game/server/genericmonster.cpp`), and ours does now. Its walk reached the exit with that (1 of 1).

## Our build

```powershell
.\launch-bevy.cmd --map d1_trainstation_02 --route test-inputs/routes/d1_trainstation_02.json --play-log artifacts/play.jsonl --io-trace artifacts/io.txt --report artifacts/play.json --speed 4 --mute --no-focus
```

`--play-log` records the player and changes to characters and nearby objects; `poses` holds the
turns of a character's head, spine, body and gun (0 to 1) that changed. Each map
marker precedes that map's first recorded tick. The host tick `k` runs from 1 to the
report's `render.simulation.host_tick` across a change of level. Scene time `t` can reset.
`--io-trace` records the map's events. New walk checks require both files from this launch.
They check the play log for skipped ticks, repeats and a truncated last line.

For sprint checks read the last tick before a map marker and the first tick after it.
`keys` gives the forward and side axes. `sprint` is the requested key. With a suit and
power state, `aux.sprint` shows whether the sprint device is on and `aux.power` gives
the latest charge. The flashlight system updates charge in `PostUpdate` using frame
time. A series of fixed ticks can therefore have the same reading while the device
is on. Do not divide a jump in charge between two rows by 15 ms to infer a drain rate.
A route may be waiting after arrival even if the step number
stayed the same. These samples alone cannot show a key release during a load.

`--speed N` runs the same ticks N times as fast.

The walker is `crates/hl2-bevy/src/simulation/route.rs`; `route/fight.rs` fights and takes cover,
`route/past.rs` gets past what stands in the way. He reloads and fights by himself. A route is a
list of steps in `test-inputs/routes/<map>.json`; the parts of a step apply together:

- `go` a place or an entity, `look` a place, a direction or an entity, `use`, `hold` (seconds Use
  stays pressed: 4.0 at a wall charger), `wait` (seconds), `until` (part of an event's line),
  `again` (with `use` and `until`: Use once more after so many seconds without the event, at a thing
  that somebody may stand before).
- `jump`, `hop` (again and again until he is up), `rise` (in water), `crouch`, `sprint`, `slow`,
  `keys` (movement keys held where places mean nothing, as on a train).
- `weapon`, `attack` (a supply crate: the crowbar, `attack` and `look` at it, then a step to where
  it stood), `fight` (this character until he is dead).
- `calm` keeps him to the route whoever is in sight, for jumps and rolling barrels.
- `mounted` while he has a mounted gun in his hands (`use` it in the step before, with an `until`
  that only the gun gives): he stays there and shoots with it at everybody in its range. If he did
  not get it he fights as everywhere. End it with `until`.
- `timeout` gives a step up: put one on every `go` and `until`.
- `set` puts him somewhere at once. Only for trying a route out, never in a finished one.

## Retail

A walker with the same rules presses the keys of the installed game from outside and records a
demo. The demo gives every character's animation, place and heading per tick, the console log the
events. It is a private tool and not part of this repository. Both logs differ by a constant
offset per map. Never run both games at once, nor either one beside a build.

## Background

docs/DESIGN.md "14z-z16" (how the comparison works) and "14z-z27" (supplies, reloading, fights).
