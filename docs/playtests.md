# Playtests

The project's first priority (owner, 2026-12-24): play the campaign level by level, from
d1_trainstation_01 on, in this build and in the installed retail game, compare what happens, and
fix what differs until both are the same. Every session and every agent that plays a map follows
these rules. STATUS.md says which maps are done and which one is next.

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
- **Read the `Unimplemented entity input:` lines** that every run writes at its end. Each names something the map asked
  for and our build did not do: `npc_maker.missing-template` stood there for every NPC that no maker made. Explain each
  line or fix it before the map counts as finished.
- **Fix before moving on.** What stops the player comes first, then what differs, then the next map.
- **Keep little.** For each map and game: a short video, the key pictures and the notes, in the
  ignored `artifacts/`. Delete your own raw frames, demos and decoded logs after the comparison.

## Our build

```powershell
.\launch-bevy.cmd --map d1_trainstation_02 --route test-inputs/routes/d1_trainstation_02.json --play-log artifacts/play.jsonl --io-trace artifacts/io.txt --report artifacts/play.json --speed 4 --mute --no-focus
```

`--play-log` records the player and every character per tick, `--io-trace` the map's events.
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
