# Sources and native research

## 2026-12-27 • Check transfer and recovery against the state before loading

At both adjacent station exit and arrival pairs the saved inventory retains 11 owned slots and nine reserve entries. The reported weapon stamps agree with subtracting exit scene time, including the viewmodel and all eleven secondary stamps. The first last-shot sentinel is uninformative. The pre-transition fire label has zero shots. At tick 120 one shot is recorded. The next arrival retains it and 17 rounds in the pistol.

At 079a575c all nine individual campaign witnesses still pass when the destination loses its reserve or other weapons, the active weapon changes, the old next attack survives or the clock only rolls back by 0.001 seconds. These are isolated substitutions. Both actual arrivals report 0.015 seconds. The later fixture also changes the first exit eye and requires prop history missing from this report.

## 2026-12-27 • Lamp and flashlight image evidence

Two nonempty bands at rows 513–536 and 543–565 account for 13,312 and 12,407 brighter pixels in the saved Canals 01 pair. The largest channel increase is 201. No channel decreases and the top 490 rows match exactly. At b38e1bfb the comparison uses separate launches. At 079a575c it requests successive pictures in one run. The same combined threshold of more than 10,000 brighter pixels accepts either saved band alone.

The Station 02 actor at tick 120 matches across Low, Medium and High in reported origin, yaw and animation. Its position differs by 64.56 units from the tick 1 command. High against Medium has 86,892 darker pixels in the actor view and 29,331 in the fence view. Fence High has 162,177 pixels brighter than the solid-mask control. These counts use more than eight levels of signed change in at least one channel. They identify differences in the views without identifying an individual caster.

## 2026-12-27 • Read layout, elapsed time and visible results separately

In six archived HUD layouts the four panels move by exactly the chosen frame inset. At 3440 × 1440 those insets are 0, 760, 440 and 568 for fit, normal, wide16x9 and wide16x10. Against fit, all changes above eight RGB levels occur in rows 1296 through 1403. Thousands are outside the union of the two sets of four panel rectangles. The host reports layout before animation. At 1920 × 1080 fit and wide16x9 report identical layouts and 126 quads. Their maximum channel difference is five.

The light-on samples at tick 120 both report 1.785 simulation seconds and suit power 100. Battery is 98.0079 in Station 02 and 98.0152 in the expansion background. The host passes virtual frame time when running. The same simulation tick does not require identical battery bits. The two samples alone establish no difference in drain rate.

The historical sharp and blurred weapon pictures have identical top 300 rows. All 19,115 pixels changing by more than two levels fall inside the independent 22,091-pixel motion mask. Only the first of five frames shows the diagnostic in each positive burst. At 079a575c the first ordinary attack and capture move from 100 and 107 to 101 and 108 in the generated sequence. The new shader diagnostic measures a different quantity.

## 2026-12-27 • A moving reference in Station 02

At ticks 160 through 460, sampled every five ticks, the centered and tipped pallet histories have identical actor origins, yaw and animation names. The actor is idle at 350 and walking at 355. The centered pallet first leaves the four-unit tolerance in this interval at 360. Through 460 its origin stays about 76.75 to 76.78 above the actor, ending 69.33 from the fixed target. The tipped pallet stays on the floor. Measure the support track before diagnosing a contact failure. No collision normal or cause of the walk was observed.

Across the 31 body measurements requested at 4b856027, 28 visible entity records are within the requested distance and orientation limits. The centered pallet is the only visible miss. Two objects already marked killed retain their impact positions. One is within tolerance and one outside. The latter case also changed its starting view. Entity rows can fall back to a scene transform. The older data cannot prove that a physics pose was available. At 079a575c the plaza case is removed.

## A move can arrive short (2026-12-27)

Use a flat route, one actor, a nonrepeatable sequence with
Run and an empty action. Submit one, two or three requests
before the first 15 ms step. At X 64 the actor arrived at
34 and the begin and end counters both changed once on 49.
Repeating on 48 delayed completion to 63. Repeating on 49
reached the trace but caused no further move.

A repeat at 34 exposed a difference. At 128 units per second
the remaining distance was 0.64. Session 87 reached X 64
on 34. At c9bc6d7b the actor waited at 63.359974 through 48.
The latter controller checks for a scripted target less than
one unit away before the ordinary stand test. It uses arrival
yaw as the marker here. Both placed the actor at X 64 on 49.

With fresh short moves, both waited at 0.1. Only the earlier
PR waited at 0.1001, 0.25, 0.64 and 0.9999. Both moved
immediately at exactly 1. This test used synthetic motion
and did not measure rendered clips or the retail cutoff.

## Scope of replay evidence at 4b856027 (2026-12-27)

The newer PR 5 activity case keeps its four labels and tick
20 animation request. It also sends ForceSpawn on tick 1.
The earlier PR 5 camera was already offset from b38e1bfb.
All three archived reports differ from the PR expectation
in player feet at all four labels. Only the earlier trace
also differs in I/O. None contains the requested actor among
the 20 sampled animation rows per label.

The new activity check tests for a loaded idle by name at
two labels. In a synthetic control two different entity IDs
with different sample times satisfied it. Verify identity
across the samples and check pause stability between samples
inside the pause. The resolved label precedes the pause.

For the door input case use the fixture's exact field set.
The earlier report differed at all three labels in I/O.
The general count tolerances alone accepted it. The altered
closed pose still escaped the pose and outcome checks.
These are comparisons of saved data. They cannot establish
a result for a new launch.

## Repeated movement requests before the first tick (2026-12-27)

In the ordinary controller path, submitting one key twice
retains a single goal. The pending queue can contain updates
from both requests. While paused, the controller returned
none. The first resumed tick gave one notification per
request followed by one moving update on a flat route.

The effect is visible when the destination changes. At the
current point then a distant point the first update still
reported Arrived, followed by two Moving updates. Reversing
the requests gave Moving then Arrived without travel. Two
requests at the current point gave two Arrived updates.
A second event ID for a busy actor was blocked separately.

These are isolated controller observations. Neither equivalent
scene progress nor duplicate arrival side effects follow from
these counts. Link traversal takes a different path.

## What an ordered output trace proves (2026-12-27)

The PR 5 classname change leaves the relative order of repeated
connections intact. Session 87 reverses the collected list at
startup. Both order eligible events by due time then sequence.
Of 86 paired relay samples, 36 differed in line order. Their
selected state bits and per-sample line multisets matched.
A nested output may be emitted between two deliveries and
reach its recipient after both.

Static evidence supports inserting new actions at the head
and placing events after existing equal deadlines. See Source
SDK game/server/cbase.cpp for the corresponding operations.
Assuming property-order visits to one fresh output field,
this favors reversed emission at ties. The static path stores
single-precision times. Both simulations parse delays as
double and widen a single-precision step.

In a Canals 01 log, 19 reverse and one forward matches reduced
to 18 distinct starting rows. At 105.17 the forward pair is
also the prefix of a three-event reverse match for a different
anonymous physics prop. This check compares complete target,
input and parameter sequences under a common printed time
and caller. Neither emitter index nor output field is observed.
It does not reproduce the earlier seven-map total.

## Reactivation versus removal (2026-12-27)

A successful one-use Trigger in the ordinary static relay
path requests removal. Source SDK game/server/logicrelay.cpp
also distinguishes the removal and fast retrigger flags.
When cleanup occurs and what resolves in that same frame
remain unverified. In both Rust simulations the relay was
disabled after firing and could be enabled again. An
unlimited connection fired again on step 70 after explicit
Enable on step 2. A one-use connection did not.

For the gun relay a forced Enable after the first burst
allowed another burst. The recorded history had eighteen
later Trigger deliveries and no second Enable. Supplying
scene starts and completions in the separate reminder test
gave the sequence 1, 2, 3, 1. Killing each used relay on
the following step gave 1, 2, 3. Treat Kill as a control.
These manual inputs do not establish an ordinary loop.

In 23 scene checks per revision, a sustained look from step
2 gave BeginSequence on 9. Seven qualifying samples alone
did not. Releasing the pending actor on 75 gave Run on 76.
A release on 76 was due later than that retry and gave Run
on 143. There was no second BeginSequence. The checks drained
movement requests before movement or arrival.

## When the cannon error appears (2026-12-27)

Inspect the audio plan before issuing any request. Use an empty
world, an unrelated entity with the same mode key and separate
guns with effecthandling 0, 1 and 2. Repeat mode 1, combine 1
with 2 and repeat 2. A mode 1 gun selects the ordinary firing
cue. A mode 2 gun selects the cannon.

At b38e1bfb only the three worlds containing mode 2 reported
the missing cannon script. The other five retained 188 names.
Adding the unresolved name raised that count to 189 without
changing the 352 paths. At c9bc6d7b the two controls gave 53
names and 90 paths. All six gun worlds gave 56 names, 92 paths
and the missing key. The collector adds the whole class list.
Each comparison used the same mounted installation.

The Station 02 batch and its later trace each recorded 89 starts
and zero failed requests. The batch listed one extra referenced
name and the missing key. The 82 reported entities were filtered.
A separate check of all 1150 authored records found no func_tank.
Neither observation excludes additions after loading or identifies
the original collector. Check the actual build and insertion stage.

## Two trigger paths and one later search (2026-12-27)

In Canals 01a room 8 the view trigger and a separate touch
trigger can each request the same relay. A third brush releases
the actors. With 15 ms steps and the first qualifying view on
step 2, the relay fires on step 9. Seven samples alone fall
short. Looking away on 8 or leaving the brush on 8 shifts the
request to 16. The touch route works even when facing away.
When both requests arrive on step 9 only one BeginSequence
reaches the sequence.

If the actor is still pending, the internal search runs again
after one second. A delay of 67 fixed intervals is 1.005 s.
On that step the older search is due before a fresh zero-delay
release. Check the original caller, when the template releases
the actor and the first queued movement together. The retry
does not send a second BeginSequence.

## Reading Station replay differences (2026-12-27)

The 73 recorded failures were sound assertions. The 59 changed
outcomes came from a separate comparison. A sound failure can
stop a check before the comparison runs. Review these as two
different questions even when the same fixture appears in both.

Against the older expectations, each of four activity samples
had 12 fewer inputs, 12 fewer outputs and one fewer trigger
entry. Each of three door samples had one fewer input and
one fewer output with the same trigger count. These differences
fit the earlier isolated trigger filter checks. They do not
identify a unique activator or explain the other fixtures.

PR 5 already carries the later counts. Its door command was
unchanged. Its first activity camera moved by (−48, 16, 54).
The older recording differs from the new expected feet by the
same displacement. Compare command bytes before diagnosing a
movement error or accepting an updated expectation.

## Repeated floor contact at Canals 01a (2026-12-27)

At segment index 32 settle the standing player for one step
at rest. Both revisions start the coast at (−176, 6128,
−77.96859). Give the player X velocity −160 with no drive.
Mud leaves −152.8 for the sweep and default leaves −150.4.
In b38e1bfb the first case stops at the original position
while the second advances about 2.256 units. Both still
report grounded and neither reports stuck.

Compare the fifth hull request. The first four agree. A
horizontal sweep and its clipped retry both touch the same
plane at zero fraction. Session 87 repeats the retry, then
tries a raised path. Its raised endpoint fits. The downward
check at the mud endpoint gives fraction 1 and zero normal.
At the default endpoint it gives about 0.999999 and normal Z
above 0.99. Only the latter supplies a walkable step. PR 5
instead requests a slightly higher endpoint on repeated
contact and moves about 2.292 units under mud without a
raised step. The difference is consistent with the separate
near-parallel plane handling in the newer movement code.

## Sprint device and movement state across maps (2026-12-27)

Use the host carry helper with a suited player on a flat
floor. Test three states. Keep Sprint active through carry,
release before carry, or start fresh. Compare a moving and
a still source. Supply the first positive power update
before and after the first destination move in separate
runs. Use fresh destination movement state in all cases.

On both revisions, active carry kept the device on but
returned no sprint on all 19 requested steps. At step 20
X speed reached 190 against 320 for the controls. At 60
the positions were 160.894 and 197.283. Only active carry
from a moving source with power updated first lost 0.1875
AUX before moving. Active carry ended at 88.75 in that case
and 88.9375 otherwise. The released and fresh cases ended
at 93.4375 and 94.6875 and both restarted on steps 3 and 59.

Log the actual velocity separately from the cap. On release
the controls still moved at 300.8 with a cap of 190. Test
a scene exit with verified suit, room and movement input.
A direct map command can skip carry, and script handling
can change whether the sprint request reaches movement.

## Correcting the Canals surface check (2026-12-27)

The earlier ground check mounted the base game and skipped
the embedded map archive. Its constant friction applies
only to that control. Mount BSP lump 40 before constructing
the impact cache, as the host does. Keep the 33 placements
and one additional control separate. All unmounted rows
reproduced. Only the property, friction and step requests
differed after mounting. The one idle step from rest cannot
measure walking speed or stopping distance.

On b38e1bfb the short hits at 30–32 resolve to mud. On
c9bc6d7b they do so at 24–32. The dry speed-90 right step
changes from default at volume 0.20 to mud at 0.25.
Effective friction falls from 1 to 0.75. The longer ray
resolves mud across the whole segment. Keep the nine PR 5
grounded short misses as a separate case.

Both materials supply mud first and dirt second. They share
a game material but have different step names and friction.
For an isolated triangle test on c9bc6d7b, keep just one
collision grid and its receiving surface. Use the centers
of local triangles 38, 39, 54 and 55 on displacement 2
and 44, 45, 60 and 61 on 7. All eight hit within 0.0004
units of the expected height and selected mud. Under the
archived engine's static selector, 60 and 61 predict mud
and the other six predict dirt. The full map gives a higher
hit at six of the eight points. Keep the isolation test.
These are conditional predictions pending retail comparison.

## Local diagonal choice and collision queries (2026-12-27)

The archived engine's collision loader starts each grid at
local vertex zero. In a cell starting at j with row width W,
the two triangles share j to j+W+1 for even j and j+1 to
j+W for odd j. The collision tree uses these indices for
planes and bounds. Separate SDK implementations disagree,
so a match in a single reference file was insufficient.

On d1_canals_01a both face tables associate faces 7230 and
7235 with displacements 2 and 7 respectively. Both grids have
width nine. The vertex starts are 162 and 567. Using global
parity would pass on the first grid and invert every cell
on the second. Require local edge 0 to 10 on both and check
the next row. Both have solid contents and neither disables
ray or hull collision through its surface options.

The loader and query paths establish a static connection.
The stationary box, moving box and swept ray take separate
paths. Previous hits, the mask and leaf bounds can limit
which triangles are tested. The checks do not establish the
exact native positions or a particular player's contact.

## Terrain and obstacle controls in Canals 01a (2026-12-27)

Use the b38e1bfb waypoints as common inputs. PR 5 c9bc6d7b
lacks that route file. The archived walks do not reach
steps 52–57. The test height is a diagnostic value.

At (880,6030,−95.96875) both players start clear on level
ground. Sweep toward (352,6064) and the standing hull hits
a tilted support at 62.67 percent of the chord. Remove only
the car and the result is unchanged. Remove the support and
the first hit moves to 81.05 percent. Over 280 player steps
the fixed heading misses the goal by at least 48 units.
Steering toward it each step reaches 39 units on step 176.
Without the support both approaches miss by about 100 units.
The controls keep all scene bodies fixed. The route driver
also looks ahead and can advance after a timeout.

At the same height on the chord from (48,6048) to
(−144,6176), the car alone overlaps 20 of 33 standing samples.
All 33 are solid even after removing every model instance.
Starting a walk there does not establish a car blockage.

For the following leg take samples 0 through 32 at
(−144−i,6176−1.5i). Remove model instances and try the
standing hull at Z −59.96875, −41.96875 and −23.96875.
The earlier revision has 25, 18 and 10 blocked samples.
PR 5 has 12, 0 and 0. Brush-only checks give zero. Terrain
alone reproduces all three counts per build. Changing only
the nearby triangle indices makes both builds agree for
each of the fixed, alternating and inverse layouts. At
(−151,6165.5) a 32 by 32 by 1 downward hull hits at Z
−19.27 with fixed diagonals and −52.96 with the alternating
layout. Keep collision and rendered tessellation separate.
These measurements do not identify the native choice.

## When the Canals 06 destination closes (2026-12-27)

Read the stored exit point on each step from 670 through
746 and compare the released feet on 747. Both b38e1bfb
and c9bc6d7b held the point fixed. Both were clear through
674. On 675 the standing trace started solid and the first
positive boat depth measured about 0.20 and 0.16 units,
respectively. The largest boat depth reached 18.90 and
18.52 at release. Compare depths per collider.

On each of the 78 samples, excluding that boat cleared the
point and restoring it reproduced the initial query. The
independent run with no exclusion had the same recorded
boat states. The obstruction started 75 ms after selection,
1.08 seconds before release.

Two comparison points followed the boat, one with translation
alone and one with rotation too. Both started solid by 671
even without the boat. A new downward query at release
found standing clearance at different heights. For the
translated point that took about five units of elevation.
A clear overlap test alone says little about the next step
or whether the player can walk away.

## Trigger permission and deferred creation (2026-12-27)

For the Canals 03 gate, check both the triggering actor and the
request sequence. The trigger test uses synthetic volumes with
direct movement. In both revisions either runner can receive
the first permission. A second movement 66 fixed steps later
failed during cooldown. Movement at 67 succeeded. When both
were already inside at enable, the second needed new movement
to receive permission. Neither control puts a child in hand.

In a separate test using the owned runner template and model,
the carried child followed LHand through movement. The test
supplied the enemy, squad, take request and later creation.
A subsequent throw removed the parent and started upward
velocity at 250. After fourteen steps it was 124. Sending both
requests before creating the child left it attached and waiting.
Omitting the model left an in-hand ID with no parent. On owner
death the child detached and fell while the owner field still
held its ID. No later use of that field was established.

Test the actual host events before attributing a missed throw
to timing. The controlled cases reported an unimplemented
flight animation input.

## Airboat exit destination and movement checks (2026-12-27)

The animated seat exit selects a world-space standing position
and reuses it at release. During the intervening animation,
the boat can move. Check both the selected position and the
player hull at the release step. Trace start-solid separately
from reported contact depths. Account for the sloping bank
when comparing positions relative to the moving boat.

The recorded route also distinguishes the launch prop at step
200 from the vehicle in later samples. Use the current live
entity and its copy identity. The hidden original can share a
name and new spawns can shift runtime indices. In the reduced
library scene the copied boat was 962 on both revisions.

For campaign transitions a pre-exit firing label is insufficient.
One older report still had zero shots at the first exit and
arrival. The first shot was recorded in the next map. Check
the actual shot count and a deadline that extends beyond the
exit before testing preservation.

## View direction and relay order (2026-12-27)

On d1_canals_01a the gallery flare condition names itself as
its target. The minimum timeout is zero, the maximum ten.
Zero minimum disables the timeout check here. With true cone
off, the 45 degree field uses a horizontal half angle of 22.5.
Positive line of sight is a separate condition.

A saved run recorded Enable at 115.14 s. Across 204 distinct
logged steps through the end, closest yaw was 178.32 degrees at
step 7829. The bearing was about 202.063. Even the nearest view
missed by 23.743 degrees from center, with less than 0.006 degrees
of estimated rounding uncertainty. Two terminal steps were dead.
No claim about visibility, play between samples, exact executable
identity or cause of death follows.

In a reduced scene at b38e1bfb and c9bc6d7b, enable on step 3
and measure the first train displacement over 0.1 units.

| Case | Output | Both inputs | Motion |
| --- | --- | --- | --- |
| Aligned or 22.49 degrees off | 20 | 21 | 22 |
| 22.51 degrees off or nearest logged yaw | None | None | None |
| Turn from nearest logged yaw to center at 721 | 734 | 735 | 736 |
| Change both timeouts to one second | 71 | 72 | 73 |
| Give the target a missing name | 20 | 21 | 22 |

The last two controls retain the nearest logged yaw. Never
enabling or ignoring the aligned player left the train still
through step 830. The visibility control does not simulate
physical occlusion.

On satisfaction, b38e1bfb delivered StartForward before SetSpeed.
c9bc6d7b delivered them the other way round. Timeout reversed
both orders. The initial speed was already 800. Motion agreed.
A separate relay with equal 0.1 s delays and authored SetValue
2 then 3 ended at 2 and 3 respectively. Using Add gave 5 in
both. Delaying the second assignment to 0.2 s gave 3 in both.

## Selecting an audible danger (2026-12-27)

An audible sound can win selection while its danger condition
is suppressed. In the reviewed reference path, another candidate
must meet the current priority and be strictly closer. Given
unlocked selection and separate audible stimuli, a player sound
at 32 units considered first can survive a higher priority danger
at 96. Reversing the list can preserve the danger instead.

On b38e1bfb the idle test selected danger in both insertion
orders. The first ideal state was Alert. Player alone left it
Idle, even though it also selected the schedule to face a sound.
Danger alone during suppression left the cop standing idle.
Record actual list order, origin, flags and first ideal state
before attributing any mismatch to suppression. The reference
comparison is conditional. No native encounter was observed.

## Two distinct paths after an NPC disappears (2026-12-27)

A gallery officer's own death outputs add to four separate counters.
In the controlled copy test, session 87 queued them in reverse
property order and PR 5 in property order. All reached the targets.
The dying child was the caller. Both player and unattributed damage
used the same activator marker, which cannot identify a shooter.
Session 87 allocated all nine children separately and retained its
template. PR 5 used the held actor first and left the template name
on every child.

A maker separately removes dead children from its live set. Both
revisions consult the final survivor count once per removed child.
An empty final set allows repeated signals. The SDK's per-child
notice path instead reaches zero on the last valid notice when
there are no intervening births. Check owner redirection and double
notices separately. Live native dispatch remains unverified.

## Distinguishing an assault from a later chase (2026-12-27)

Compare the movement target before and after a route failure. One
officer approached the projected assault point before the failed
chase of the player. A different officer followed a different rally
and point chain. Do not infer diversion from gunfire. All four final
point records disallowed diversion and allowed clearing on arrival.

Three officers passed the recorded last damage origin after accounting
for the pistol height. All three matches were 399 steps after first
appearance. Only 1473 matched immediately before the final health
loss. That makes 1473 a candidate. The attacker's identity is missing
from the damage record and the sound carries no independent shooter ID.

For damage to a metrocop, keep recent enemy damage accounting separate
from the per-victim output time. The SDK's seven registered behaviors
forward damage on the ordinary path. The current native receiver was
not observed. Check a positive, unfiltered, nonlethal body hit above
half health, the attacker at acceptance, the victim's time and the
outputs before and after delivery. A health change alone cannot
establish which handler and activator produced the event.

## Damage ownership across AI steps (2026-12-27)

A pending AI report can outlive the scene tick in which the NPC
took damage. The host can process the player's weapon before AI
and NPC fire after it. A later player shot can therefore land on
a new scene tick while an earlier NPC report is still pending.

At b38e1bfb and c9bc6d7b, the controlled player hit reduced health
but emitted none of OnDamaged, OnDamagedByPlayer or
OnDamagedByPlayerSquad in that sequence. A different victim at the
same time received all three. After AI drained the reports, another
hit on the first victim at unchanged scene time emitted OnDamaged
again. Count accepted health changes, output calls, their actual
recipients and pending AI reports separately.

An NPC hit in the enabled AI fixture queued the player sentinel
as activator. Routing through !caller reached the victim. The
!activator connection failed to reach the attacking NPC, while
supplying the NPC explicitly reached its marker. A citizen present
in both the player squad and its member list still yielded only
OnDamaged. The SDK base path has additional conditions including
silent membership and damage eligibility. A squad name alone is
insufficient. Preserve attacker identity and test per-victim time
independently of the report queue.

### Camera eye visibility

Both revisions still make a binary full-length visibility test for
the camera eye. A fractional path for other sprites does not settle
this case. Separate partial coverage and per-view history from
the fallback trace. Test an occluder across the center at fixed
partial coverage, then one 98 units down a 100-unit sightline. A
four-unit forward inset changes the latter result. Keep flash and
eye histories separate. Which path ran in retail and whether it
explains the brightness difference remain open.

## Why identical Canals releases can hide different timing (2026-12-27)

In the controlled Canals 06 simulation, ship 22 released troops
134, 131 and 136 on ticks 1155, 1393 and 1701. Their scripts began
one tick later. Each action used a nonlooping 2.666667 s clip with
0.2 s fade. The end and the aircraft callback shared a tick.

- At b38e1bfb the raw 2.466667 s deadline took 165 script ticks.
- At c9bc6d7b the deadline rounded to 2.52 s. At age 168, the
  accumulated single-precision 15 ms steps were 56.33 ns short.
  The comparison succeeded at age 169.

Each of the first two callbacks encountered its own departing actor.
The one-second retry times landed on the same subsequent aircraft
updates on both revisions. At tick 1631 actor 131 was already
walking but still overlapped the placement box. The next attempt
succeeded. An SDK request to remove a separate blocker after 2.5 s
cannot explain these observed Rust rejections. Retail timing and
the purpose of that separate blocker require independent evidence.

A different hazard needs a coincident update. In a synthetic test
the callback and scheduled update requested slot one before either
request was serviced. With clearance the first soldier created for
that slot blocked the second request. That second request still
changed the retry time. With the player blocking the exit both
requests failed. Neither case created an extra soldier.

## Use can reach the former operator (2026-12-27)

Session 87's last Canals 01a walk recorded the NPC on the gun at
63.54 seconds. ForceNPCOff was delivered at 63.63. He was off the
gun at 79.23 and 81.48, despite remaining near its controls. An
earlier walk advanced to the same route step a floor below it.

At 81.48 a diagnostic ray reached the reloading cop. This is a
different query from the player's Use search. The 49 subsequent
pistol fire requests and shot count increase, without matching
turret fire, argue against successful mounted play. The third
counter input nevertheless started the gallery at 96.13 seconds.
Four spawned NPCs acquired the same assault goal. That is useful
evidence of membership in this run. It does not isolate a particular
code change or demonstrate completion.

A controlled test used the owned map and the simulation at b38e1bfb.
After dismounting the NPC, the test varied his location with the gun
free. The trigger touched the player in every case. The cop took
precedence when in front of the gun. Forcing dispatch directly to
the gun would skip that distinction. Prioritize a clear approach
and observable acquisition before changing damage or aiming.

## Independent server check of the two target flags (TA)

The reviewed bullseye table and spawn candidate agree with the SDK
on a centered 16-unit extent in each direction and separate flag tests.
With bit 16 set the selected path adds the non-solid flag. With bit 17
set it selects zero for the damage mode. The clear case of bit 17
selects two. The base entity and collision descriptions bind those
fields independently. Assuming ordinary execution, the train target
takes the zero case and the APC target takes two. A later filter or
state change can still affect an actual hit. These are file-level
checks only.

## Destination startup and target eligibility (ST–SY)

**Startup reason.** The selected retail dispatcher and Source SDK
game/server/logicauto.cpp fire the applicable load output before
OnMapSpawn for each eligible logic_auto. A global-state condition can
prevent the firing. The SDK's connection insertion reverses authored
order within a list. A delayed input can outlive its caller.

At 40f8c4b2 and the reviewed PR #5 revision 2367450c the selected
startup path emits OnMapSpawn and optionally OnNewGame afterwards.
The transition case lacks its own dispatch. Tests also expect the
current new-game order. Check the original actions, their emission
and delivery independently. A later entity insertion and an ordinary
destination load have different preconditions.

Across d1_canals_01, 01a, 02, 03, 05 and 06, the inspected 20
logic_auto entities have 44 spawn, 25 transition and seven new-game
connections. Each transition connection has an equal spawn connection
on that entity, including delay and use count. Each map also has
a new-game ForceSpawn separate from those lists. In 01a this can
release the suit, pistol and crowbar. In 02 one suit name matches
a suit and nine physics props. In 06 the new-game template includes
a boat. Substituting new-game dispatch for transition risks activating
those sources.

**Bullseyes.** The negated train trigger filter excludes a named cop.
It permits the train bullseye by name. Its non-solid and no-damage
flags are independent controls in Source SDK game/server/hl2/npc_bullseye.cpp.
An NPC identity alone cannot settle touch eligibility. The gun-room
APC target has the non-solid flag and a separate damage filter. Test
contact and damage even when both targets have the same class.

**Save descriptors.** In the selected server player data map the air,
pain and time-based damage stamps are saved time fields. The SDK
ordinarily subtracts a save base and adds a restore base for those
fields. Zero, sentinel and near-zero cases have separate handling.
Counters use different storage. Selection, spawn and later updates
can change the result during a real crossing.

## Damage, deployment and light in the selected retail paths (SJ–SQ)

### Squad damage

The selected server paths and Source SDK game/server/ai_basenpc.cpp
agree on distinct accepted and friendly-refusal cases. For an accepted
base NPC hit with a fresh timestamp, the victim is the caller and the
credited attacker is the activator. A player can trigger the generic,
player and player-squad outputs. A qualifying NPC can trigger the
generic and squad outputs. The selected NPC branch requires a live
NPC, a local player, the named player squad and non-silent membership.
Friendship alone is insufficient.

The stored damage time can suppress those three accepted-hit outputs.
The half-health check is separate and can repeat. The selected friendly
refusal path emits both special outputs for a player without the
generic one. A companion refusal there does not do so. An ordinary
filter rejection is another case. Connections and later delivery
still determine the result on a particular map.

At 40f8c4b2, check hl2-simulation's gameplay/hits.rs and
entities/npc_damage.rs together. A boolean loses non-player identity.
A test of output names alone misses the activator used by the receiver.

### Troop exit

In the selected deployment branch the ground-adjusted landing point
and an expanded human hull define the exit check. Occupancy by an NPC
or player can postpone deployment by one second. A two-second danger
sound has its own lifetime. On the successful path a separate blocker
is requested with the new NPC as owner. Before troop dispatch and the
deployment script, the ship queues a Kill for the blocker with a
2.5-second delay. The ship is both caller and activator. Later event
service, handle validity and removal determine the actual lifetime.
The timing does not define a universal delay between troops.

### Idle camera eye

Source SDK game/server/hl2/npc_combinecamera.cpp distinguishes the
initial transparency from the idle brightness target. The selected
client path agrees with game/shared/Sprite.cpp and game/client/c_sprite.cpp
on using current brightness as a separate alpha input. For the
no-dissipation path the visible fraction and a positive sight distance
still matter. The prior blend and resulting glow factor scale the
integer color channels. Alpha also reaches vertex packing separately.

For full visibility and prior blend one, an ideal steady idle green
channel and alpha are both 164. The corresponding Rust inputs on the
ordinary path are 209 and 255 before shader conversion. The owned
base material has no explicit alpha or secondary color strength. The
ordinary decoder supplies opaque alpha for the selected 64 × 64
texture. Material selection, fog, visibility, exposure and blending
still affect the result. The SDK sprite shader has distinct color-space
paths. No bound retail shader or final pixel was observed here.

## Gallery names and delayed membership (SD, SF, SG)

The selected template-maker path and destination helper in the reviewed
server image agree with Source SDK game/server/monstermaker.cpp and
game/server/baseentity.h on a conditional name assignment. A nonzero
destination token reaches the child name field before the destination
output helper. The zero case bypasses that write. The availability update
follows the call. Output delivery time is a separate question.

The retained d1_canals_01a data contain eleven destinations with eight
distinct requested names. The eight names match active assault goals.
Two names also appear as magnet targets and two as scripted actor targets.
Two names recur across destinations. Always correlate the actual child
identity. Rust's npc_makers.rs at 40f8c4b2 reports nonempty RenameNPC as
unsupported on this path and continues to the output and reuse steps.

The selected server goal families share a creation listener. It can
reschedule a membership refresh for current time plus 0.1 seconds,
converted to a tick. Additional creation can move the deadline. The
membership update distinguishes new, retained and lost members. See
Source SDK game/server/ai_goalentity.cpp. No actual callback time or
selected gallery actor was observed.

Rust can find appended actors when queried. The reviewed standoff
path polls for changes to live IDs, which need not detect a name change
on an existing ID. Assault handles explicit updates differently from a
retained membership set. Separate activation, late creation, reuse of a
held template and a newly allocated copy. Track memberships even after
the previous behavior ends. This also matters to busy goals and queues.

## What the Rust scalar test changes (RT–RW)

In the reviewed Rust source, the model reader retains group size and
range endpoints. The scalar sampler divides the range evenly. All
72 active fields in the four bounded model members have explicit keys.
Of these, 48 are uniform and 24 are uneven. The latter include all six
candidate autoplay axes and both axes of nine additional records.
The sequence endpoints agree with the outer keys in all 72 cases.
Checking endpoints alone will miss every uneven interior in this set.

For a three-cell axis, one possible test uses invented keys of minus
one, one quarter and one. Linear interpolation at zero lies 0.8 of
the way along the first interval. In reverse order it lies 0.2 of the
way along the second. The existing uniform calculation picks the
middle cell alone in both directions. Uniform controls with zero as
their interior key should retain that middle selection.

The base clip and autoplay also need separate tests. In the reviewed
rendering path a one-frame or finished nonlooping base can have a
constant key while a time-dependent autoplay layer changes. Test one
retained draw twice, then two actors with the same model and distinct
times in one update. Compare fresh matrices with cached matrices.
Other invalidations can mask the effect. This is a source-level risk,
not a demonstrated rendering fault. The three historical 151-frame
looping alternatives do not exhibit that constant-key condition.

## Which evidence belongs to a run? (RM–RP)

The eight controlled cases share five untraced reference runs. For each
traced launch, the filtered, selected and unarmed workers all agree with
their assigned reference files. Only the selected worker contributes the
handoff chain. The 39 files contain just four distinct byte strings.
Twenty-one of 32 incorrect assignments also match all three workers.
The recorded launch bindings rule out all 32. Exact byte equality alone
cannot identify the reference, prove observation was transparent or
supply a missing stop.

For the nine traces including the rejected retail interval, eleven
unordered pairs share a phase count. Ten pairs match on calls and
bytes. Three share a terminal reason and event number. None share the
complete selected identity in this data. These overlapping counts
illustrate why even identical terminal summaries need independent
process, thread, lifetime, generation and activation evidence.

An early mapping address also has a lifetime. Before the second
startup exception an unclassified mapping can unload and a fresh one
can reuse the address. An active duplicate is refused. Unloading
a classified origin is fatal. All 16 recorded early starts in the
retail interval were distinct. None recorded a matching retirement.
The later client reload at a reused address belongs to a separate
generation record outside this startup registration window.

## What an accessible prefix can establish (2026-12-26)

A standalone test allocated two pages in its own address space and
made the second inaccessible. The requests included a fully readable
region, a start in the inaccessible page and several lengths across
the boundary. The last case included a 96-byte request with the first
95 bytes readable. Every failed request left the destination sentinel
unchanged and reported zero bytes with error 299.

A separate synthetic example presents a plausible slot value in a
partially supplied buffer. Accepting that example by inspecting the
value would lose the refusal. Only a successful status and exact byte
count admit each sample. Both admitted samples must then agree.

The timing evidence also has distinct boundaries. Equal readings
bracket five event-loop checks in the handoff. Assuming a nondecreasing
clock, each check must share their recorded tick. The last check is
still before the unrecorded continuation outcome. No clock reading
connects that outcome to a later instruction.

## Why one signed grid match does not identify an angle (2026-12-26)

All 209 saved XMM1 through XMM7 images agree across two getter
histories and four initializer-return series. Under a candidate
matrix path with positive zeros for the first and third components
and ordinary rounding, the second sine must match a particular word.
The cosine sign must be clear. Flipping that sign disagrees with
three register images, including signs of zero.

The SDK's server proxy uses an unsigned turn grid with 65,536 steps.
Its default property asks for 13 bits. These are separate stages.
The client can interpolate, transform or normalize angles before
asking for render angles. That path supplies no reason to assume
one signed or unsigned grid at the final calculation.

A separate conditional argument concerns the 128 later return samples.
Suppose setup and return belong to the same activation on the same
object. If only the reviewed pointer assignments can occur from the
first test through both return samples, a nonzero pointer requires
the optional helper. Either reuse or a new assignment can fit. If
even those assignments are excluded, only reuse fits. The recorded
reads do not establish pointer continuity or the comparison operand.
The two getter records cannot inherit these conditions by association.

## The earlier time load cannot be the whole explanation (2026-12-26)

In each getter recording the low scalar in XMM0 represents a number
above seven. Its exact extended-precision expansion is present in
slot seven of the empty x87 stack. The first copied parameter replaces
that residual. An empty tag gives no active operand or provenance.

One candidate setup path loads the time argument into XMM0 for a cache
update. Nine later calls are required on that path before the final
virtual dispatch. The matrix calculation necessarily writes XMM0.
When the trigonometric operations complete normally in range with
valid storage, its final scalar is a product of two cosines bounded
in magnitude by one. A later comparison can preserve or replace that
product. Neither operation explains a time value surviving unchanged
from the cache update.

There is a second possibility. When the optional context is used,
the caller stages the time through x87 as the fourth stack argument.
Every ordinary return from the helper follows a scalar reload from
that slot, after its own matrix calculation. The following service has
a file binding that simply returns. An alternate binding permits calls
that can change the register. No sampled dispatch identifies either
binding. Two later load and pop pairs on the short path could also
account for the x87 residual.

Four earlier recordings put the model's inverse kinematics chain
count at four and show a nonzero candidate context pointer in all
128 return samples. An existing pointer can bypass the count test.
A positive count alone does not ensure a successful new allocation.
Neither earlier setup state nor a common object across recordings
has been established.

## What survives between the last two samples (2026-12-26)

The repeated reads at constructor return and just before the initializer
agree on a four-byte slot, a sixteen-byte context and 96 bytes of pose
storage. Those account for all 116 shared data addresses. The eight
additional bytes at the last stop hold two output pointers. The pointed-to
buffers were never sampled in this interval.

The same eight addresses had already held constructor arguments. Five
bytes differ between those uses. One byte takes the same value at the
earlier getter return and final stop, with a different value in between.
The shared stack addresses alone would obscure this change.

Matching the cycle value across independent recordings also loses
information. The same word appears at 23 of 128 earlier stops. Adding
the same mask leaves the first stop in each of three recordings, one
with stored ordinal zero and two with one. Neither field identifies
a common actor or activation.

## A two-result history query (2026-12-26)

The scalar helper passes a pointer to a zeroed word in its own frame.
It also passes a separate buffer for the selected indices and fraction.
Two paths in the query can write one through that pointer. Its own
success byte controls whether processing continues. At the end the
helper reloads the full word. A short wrapper preserves that result.

For example, consider one scalar sample at time 1, a supplied time of
1.25 and a delay of 0.125. With valid separate storage and the debug
option clear, the target lies after the sample. Both selected indices
identify the same entry. The query writes one and succeeds. There is
no second entry for extrapolation. The copy uses the same endpoint,
and maintenance cannot shorten a one-entry history. The caller can
return one. Moving the sample to 1.25 allows successful lookup with
zero completion.

A candidate loop calls the watcher and tests all 32 result bits.
Nonzero clears the entry's two-byte pending flag. Zero leaves it in
place and forces the accumulated result to zero. A later successful
entry cannot undo that zero within the loop. Separate decisions cover
time reversal, list removal, a change in cycle and the outer method's
return. The analysis assumes ordinary calls and stable tables. It
does not identify a live watcher or its state.

## Why a sequence number and time are insufficient here (2026-12-26)

A candidate construction path pairs the cycle field with a scalar
watcher. It selects flags 1 or 9 from an earlier byte before a later
clear. A clear after registration cannot establish which flags were
used. The SDK's client-side animation mode can exclude the watcher
from automatic interpolation. Later relevance and registration
changes matter too.

The file's candidate time entry takes a separate delay from the
watcher. The query subtracts that delay before selecting history
entries. With two suitable times it can calculate a fraction capped
at two. Another older entry, sufficient spacing and a mode check
can select a curved calculation. A separate path can copy a value
or use linear interpolation.

For close endpoints, one linear arm uses two complementary weighted
products. Another multiplies the difference before adding the base.
Those operations can round differently. The SDK's curved mode can
produce a declining segment from increasing inputs. Its possible
overshoot does not show that the observed decline used that mode.

The three fitting series do not supply a history buffer. The fourth
shows why assigning one from the ordinal and time alone would be
unreliable. Its first eight values differ from the forecast even
though the ordinal was supported and the time was in range.

## One cell can have a rate without advancing its cycle (2026-12-26)

The first three stored root sequences each have one cell. Their
references select different local animation records. All three of
those records have 151 frames at 30 frames per second with no
section frames. The SDK's older-version adjustment for nonzero
section frames does not apply to these records. At unit rate the
150 adjacent intervals span five seconds.

Without a virtual model the candidate lookup uses the local number.
With one, the sequence owner selects a group. Its animation map gives
a global number, whose group and local index select a descriptor.
A local range fallback can select index zero. That does not make an
empty table valid or validate an earlier virtual access. The ordinary
single-cell path can check a descriptor flag before reading the cell
again. Neither lookup establishes the later value.

For the proposed looping-only alternatives, the pose calculation
can use the caller's cycle. The loop flag permits normalization. It
does not advance the argument. On the reviewed paths, the first
frame calculation multiplies by the decremented count, rounds to
binary32, truncates and calculates a fraction. The integer is passed
by address. The later value and any delivered frame remain unknown.
The separate rate path uses positive weights and counts above one.

## The same address can serve different roles (2026-12-26)

At the first and third initializer returns in each of three recordings,
the frame and output arguments use the same addresses. At the second
return the stack is deeper. Its sampled quaternion range covers the
outside stops' frame, pose area and part of their quaternion range.

Within each process, the first and third reads agree at 176 shared
word addresses in total. A recorded value between them differs in
every case. This includes 24 positions in the eleven-word pose
prefix across the three processes. These are comparisons of bytes
in different roles. They do not show that an active pose array was
changed and restored within its lifetime.

If individual byte samples faithfully represent ordered states,
a distinct middle byte between equal outside bytes requires a change
in what was visible during each interval. Mapping changes can also
alter the bytes seen at a virtual address. The data cannot establish
a physical page, a specific write, an uninterrupted allocation or a
count of independent operations.

## Interpreting a failed ownership check (2026-12-26)

The older getter supervisor checked for one matching game process
and a live handle. It recorded successful helper returns. The more
recent guard also checks the foreground snapshot, desktop and clip,
additional game identities, job ownership, image and window details.
The older success cannot establish that the newer checks would pass.

In the rejected run a combined ownership test failed before either
helper. Its first part can short-circuit the child check. The failing
snapshot was never recorded. Neither earlier clean samples nor a later
foreground observation supply that missing evidence.

A background failure reported after the first eligibility check can
escape the foreground's initial error-list test. The watcher in this
run closed with an empty failure list. Under the reviewed append-only
behavior this excludes a completed ordinary error report. It does
not exclude an unsampled conflict. No cause was assigned.

A terminal notice can precede the result of continuing the event.
A separate result for the same event, evidence of later progress,
a recorded control decision, peer retirement and final closure answer
different questions. None can be supplied retrospectively by a test.

## What a blend mask includes (2026-12-26)

On the candidate setup path, a request of minus one takes a stored
mask. Either of two expansion conditions would set bits outside both
observed masks. The effective request participates in a readability
test before a later union with previous and readable bits. Provided
the forwarded value is unchanged, 0x400 requires an effective 0x400.
The later 0x600 permits 0x200, 0x400 or 0x600. Neither uniquely
identifies the original request.

The candidate primary table points to a getter returning the maximum
finite binary32. This agrees with the SDK default for the candidate
class. The equal-counter path bypasses the time test and rotation.
After a counter mismatch the test compares the virtual return with
the **stored** setup time. For a finite stored time that return clears
readable and writable masks and stores the incoming time. A positive
infinity or masked unordered comparison skips the clear. Both mismatch
paths rotate the accumulated mask and reset it. These conclusions
require the candidate dispatch and ordinary floating-point execution.

A recorded time belongs to a blend argument. It does not sample the
earlier comparison operand. A mask update can precede a failure or
a cache hit. Neither a count of blends nor a count of distinct argument
times measures cache invalidations.

## Following the saved parent of the base blend (2026-12-26)

Let B be the frame pointer in the base blend. In three older recordings
the saved parent is B + 0xec. The saved return in the next word is
client offset 0xbea79. The immediately preceding call in the backing
file directly targets the base blend. The parent preserves its original
argument anchor in a separate register, aligns the stack and forwards
model, positions, quaternions, time and mask. On return it tests a
header field. This order fits the SDK flex override. The saved return
does not show that the later test executed.

One more level up is conditional. A candidate setup routine uses the
adjusted interface, recovers the primary receiver and calls through
a slot pointing to that override in the file. With ordinary cleanup,
the setup frame supplies two local addresses 0x800 apart. The parent
rounds down to a 16-byte boundary before building its frame. That
rounding discards information about the original argument positions.
A second saved frame link and return would help distinguish callers.

The three earlier recordings and the failed handoff have different
evidence. The latter supplies neither parent link nor destination
bytes. At strides of 16 for quaternions and 12 for positions, 128
entries fit before the two complete ranges intersect. Entry 129
of the quaternion array would overlap the first position and the
first word of the second. No write is implied by that geometric test.

## Sequence diagnostics between the scalar store and construction (2026-12-26)

The setting reference belongs to `r_sequence_debug`. The client
declaration supplies an empty default string and zero flags. It follows
a parent pointer to the integer used for comparison. An empty default
does not determine the live integer. The recorded register pointing to
the declaration at two earlier stops does not supply the parent's value.

The SDK comparison with `IClientNetworkable::entindex()` fits the
candidate file layout. Two initialization blocks install the same
three interface tables. Their type locators describe offsets 0, 4 and 8.
A successful creation path passes two arguments to a routine that
stores the first dword at object offset 0x50 before another call.
There is no proof that the value survives every later operation.

With the third table still installed, the call through offset 0x24
on the adjusted receiver would read offset 0x48 from that receiver.
This is the same full word at object offset 0x50. There is no masking
or handle conversion in the four-byte candidate getter.

On equality the caller prepares a sequence diagnostic. A separate
floating-point comparison can suppress formatting. Even reaching
that helper would not establish a visible message. Both paths lead
to the constructor under ordinary returns.

## Completion, comparison and admission (2026-12-26)

A complete set of rows means the endpoint reader reached the initializer
pre-call. The nine comparisons answer separate questions. They cover
two cycle relations, constructor arguments, two sets of published fields,
two pose-region comparisons, pointer stability and output arguments.

An offline experiment changed both legs of a pair together and followed
the new pointer where required. It exercised the original plus 511
altered histories. All remained structurally complete. Each reported
exactly the chosen set of differing relations. A separate controlled
recording already demonstrates two unequal pose comparisons in a
complete record. No alteration was made to any saved observation.

The same word changed consistently at resume, publication and pre-call
can leave all nine relations true. The earlier getter comparison then
finds a changed prefix or tail word. Only eleven positions correspond
to copied parameters. The thirteen others are raw storage. Matching
output arguments at two stops also cannot establish their external
identity.

The two output arguments at the initializer pre-call reuse the last
eight bytes of the earlier constructor argument area. Both words changed
roles and values at the two stops. Later stack contents cannot recover
the earlier argument values. No completed record in this study certifies
use of the pointed-to words.

## A setter can intervene before the getter (2026-12-26)

The signed guard compares a saved sequence against the sequence count.
If the first value is smaller, it checks the field again for minus one.
Otherwise it requests zero through a virtual setter. A second read equal
to minus one also requests zero. A stable two with a count at most two
would therefore request zero. A zero count would still leave no valid
sequence. The pose count of eleven cannot stand in for the sequence count.

The examined setter can write the requested value, invalidate animation
state and enter a secondary update. Its early equality returns would
leave zero set. The longer path ends through a service. A factory call
can supply the model cache to the client cell used here. The guard checks
a neighboring cell. An existing nonzero value there skips the assignment.
The slot order fits the SDK lock pair, but does not prove a live provider.

The proposed final service path reaches two ordinary returns. One clears
carry. The other decrements a value after comparing it with one. Only
an original zero gives carry on this arm, and decrementing zero sets
sign. The observed getter dispatches have carry set and sign clear.

The calculation depends on the receiver's setter, the final service
method and the second section method resolving as proposed. None was
sampled live. With those assumptions, ordinary execution and the proposed
paths exhaustive, the direct route would require a signed count above
two. Even then the second field read is not unique. Values two and four
would both fit the comparison. No current field value follows solely
from the saved register.

### File-based alternatives

In the candidate model considered separately, the first three fresh
virtual positions retain their local positions. Each has one blend cell,
two absent selectors, no pose-driven cycle and no layers. The looping
flag is common to all three. Their local animation references differ.
This is a statement about immediate eligibility, independent of which
model or sequence the getter traces actually used.

The SDK also separates the earlier header differences. The root's flag
changes fit bump mapping and converted flex deltas. The first include
has only the latter flag change. The two other shared words fit distinct
activity and event indexing versions. Both have reset and propagation
paths. The root's low halfword fits a cache handle in implementation-
specific storage. No writer has been identified from these samples.

## Comparing all available header bytes (2026-12-26)

The two earlier initializer-return runs contained 32 stops each. Their
root samples agree over all 408 bytes. The cached first include was
available at all 32 stops of one run and seven of the other. Those
39 samples agree over 308 bytes. The comparison used the complete
observed spans, including the version and runtime fields.

| Sample | Different byte offsets against file candidate, decimal | Equal bytes |
|---|---|---:|
| Root | 4, 152, 153, 196, 200, 344 | 402 of 408 |
| First cached include | 153, 196, 200 | 305 of 308 |

The root's version is 48 in memory and 44 in the file. The native
adjustment and the SDK helper independently support a narrow explanation
for this one difference. Under the original file predicates, the routine
would clear 84 already-zero bytes in fourteen local animation records
and store version 48. Only the lowest version byte would change. None of
those stores overlaps the selected include fields, sequence records or
pose descriptors. The three included files already have version 48.

The surrounding preparation path is different. It writes the low half
of a handle, zero extended to a full word, into its input. It can call
several other routines before returning the candidate header. One
copy-like routine has a decoder warning. An indirect callback is possible.
No full preparation history follows from the narrower adjustment check.

At all 64 earlier stops the root count was three, the include offset
337552 and the low handle 249. This handle agrees with the separate
group-zero observation. The child's own handle was outside its observed
prefix. No available read intersects the local animation or sequence
descriptor tables. No read establishes the six flags in memory.

### Why these observations cannot label the getter

The two getter traces expose a receiver table associated in the backing
image with `C_AI_BaseNPC`. Neither supplies live type information,
the model bytes, an entity row or an autoplay position. The eleven
pose words have six to nine matching slots in each comparison against
the earlier stops. Slots six and seven differ throughout. In the rejected
run the mask agrees with the first stop of each earlier recording and
the two buffer offsets agree with the second. Combining them would
create a record no single stop supplied.

## When the list comes from a cache entry (2026-12-26)

The virtual-model query first checks the integer through the parent
of a console variable. Static constructor arguments and type information
identify `mod_test_not_available` with default text `0`. Nonzero
bypasses this query. The default does not establish a registered value
in a running process. A null result can lead to the separate cache entry.
An existing virtual model with zero entries stays on the vector route.

The same counting and copying routines have another pair of direct
callers. On the examined header-loading route, a nonzero include count
skips both calls. With no includes, a zero first count skips replacement.
Neither skip clears an old entry in the examined span. This does not
establish that any entry had old contents.

With a nonzero first count the helper stores that count before obtaining
storage for two bytes per index. The caller reads the entry again and
passes the current pointer and the saved count to the copying routine.
The next call does not receive a corrected size from the copy result.
Stability of the entry, header and flags is an assumption throughout.

| Candidate file in order | Includes | Local sequences | Local indices with the flag |
|---|---:|---:|---|
| Root | 3 | 7 | None |
| First include | 0 | 361 | 355–360 |
| Second include | 0 | 28 | None |
| Third include | 0 | 63 | None |

The second row describes a file considered on its own. If the root
lookup returns no virtual model, there is no evidence that the first
included file's list becomes the root entry's list. The merged slots
360–365 still depend on the separate construction and ordering assumptions.

## Identifying an activation across shared calls (2026-12-26)

Two grid routes share the same two immediate return sites, one per
dimension. Their parent returns differ. The direct grid comes back to
the autoplay loop. The other returns to a rate calculation inside an
accumulation. Direct calls from the pose calculation to a dimension
helper also have their own returns.

Primary and transition accumulations can share the setup address and
the inner return. The next wrapper return distinguishes these two
routes. A qualifying transition may repeat before autoplay. Its row
and queue position matter. Later frames and output storage reuse some
of the same stack addresses. A word found there after reuse cannot
reconstruct the earlier caller. These are static alternatives. The
actual transition count, caller chain and actor were not observed.

### A register can stay unchanged

In a standalone test, a scalar memory load copied the low word and
cleared the upper three. A register transfer preserved the destination's
upper words. In 96 of 288 cases both forms gave the same result. In 144
memory loads the low word stayed the same, including 48 in which the
whole register stayed the same. Equality is compatible with a load,
a transfer or no operation. Proving a particular read requires evidence
of the instruction, source and activation.

### Why a plausible join is insufficient

Two fictional dimension paths used the same 288 numeric cases. The
second active dimension is a control. The six file candidates lack that
second selector. Among the 576 examples, four different identity tuples
each recur 144 times. An independent reviewer interchanged earlier rows
within each group while holding the numeric case and later samples fixed.
The isolated reader accepted 448 changes to the selector. In 40 cases
this lost compatibility with a direct mapping and in 40 it gained it.
The full test also compares against the generated alternatives and
would reject these edits. No change was found in the sealed examples.

The reader also admitted different values for a single address and a
missing distinct address masked by an extra word. A count alone cannot
verify the address set. Earlier passes through the same sites were
omitted in 504 alternatives. The sample order thus describes selected
visits and cannot establish a complete event history.

## Reading the middle key in the stored direction (2026-12-26)

A selected three-key axis has two signed intervals. Four candidate tables
descend and two rise. The code compares the first interval's quotient
with one. An ordered result strictly greater than one can advance to the
second interval. Equality stays on the first. A completed unordered
comparison can also bypass advancement. Earlier loop adjustment has
a different test that skips adjustment on ordered equality with zero.

The six candidate middle keys are small, nonzero and strictly interior.
None equals the average of the outer keys. The candidate outer endpoints
agree with the matching recorded descriptor words after allowing for
orientation. The middle values come exclusively from the files. There
was no observation of a loaded key table during consumption.

| Middle value used | Strict advances | Gains against stored | Losses against stored |
|---|---:|---:|---:|
| Stored candidate | 78 | 0 | 0 |
| Physical zero | 122 | 73 | 29 |
| Mean of outer endpoints | 46 | 39 | 71 |

These are separate comparisons on 39 complete samples of six slots.
A gain and a loss both change the decision, even if they cancel in the
total. There is no inference about visible motion or a chosen animation.

### Provider names and actual arguments

The SDK declarations support the distinction between the model-info
provider taking a header and the cache taking a handle. Under the
examined desktop declaration order, the two method positions agree
with the selected indirect calls. The source interface alone does not
supply the engine implementation. The active count and copy operations
are on the raw header. A similarly named pair on the wrapper is inside
a disabled block. The source comparison covered 51 selected spans at
each of three revisions.

## A second route through autoplay (2026-12-26)

After the initial accumulation, six intervening calls precede the autoplay
wrapper. The wrapper reloads the setup pointer. A positive signed list
count allows the client to read an unsigned 16-bit sequence index. It
looks up a descriptor and checks its autoplay flag again. When that gate
passes, the client can request both dimensions in a grid calculation
before another accumulation call. Here the client calculates a rate
inline. It does not require the separate real-time timing flag.

The static interface chain passes through the model information service.
The engine substitutes a 16-bit header handle for the header argument
and transfers control to the cache, preserving the output argument. A
decompiler warning left this argument list unresolved. The instruction
and stack evidence supplies the missing distinction.

| Cache result | Pointer and count on the selected path |
|---|---|
| Invalid handle sentinel | Clear a supplied output and return zero |
| Virtual model available | Publish the vector pointer for a nonzero count and a supplied output. Read the count again for return |
| Virtual model unavailable | Use the separate cache entry's list pointer and count, assuming a valid entry |

An empty virtual list does not by itself select the last path. The virtual
list update first counts flagged descriptors, sizes storage and then
performs a second bounded scan to copy 16-bit indices. It does not use
the second scan's result to revise the recorded size at this site.
Matching counts need not mean matching membership.

### A conditional file prediction

Assume a fresh empty model, all four groups in the observed file order,
successful resolution, stable fields and no later owner changes. The
cumulative distinct label counts are 7, 366, 391 and 454. Only the first
include contains autoplay records. Its local indices 355–360 have unique
labels and become candidate virtual indices 360–365. Each has one active
axis, three keys, no auto-layer and a different potential pose slot from
3 through 8. Four key tables descend and two rise. None has an exactly
zero middle key. The observed records do not supply a live sequence
table, list, or later call with which to test this prediction.

## Sequence ownership and candidate coverage (2026-12-26)

A virtual model has its own sequence count, separate from the local header
and from the number of pose parameters. A virtual lookup can resolve a
group, then reload the sequence table to obtain its local index. On the
core's upper-bound fallback the code assigns through the supplied descriptor
pointer. The assignment covers 53 words, including 15 floating-point
load and store pairs. The source and destination may coincide. No change
to a live descriptor has been observed.

On a successful fresh append the empty root starts in local sequence
order. A later label match tests the override flag of the **current
owner's descriptor**. If it is set, the incoming record can take ownership
without changing the slot. Lookup registration follows the group loop.
Duplicate new keys within one group need separate treatment. A cached
virtual model can skip fresh construction entirely.

| Stored group | Local records | No active axis | One axis | Two axes | Real time |
|---|---:|---:|---:|---:|---:|
| Root | 7 | 6 | 1 | 0 | 0 |
| First include | 361 | 301 | 50 | 10 | 1 |
| Second include | 28 | 27 | 1 | 0 | 1 |
| Third include | 63 | 63 | 0 | 0 | 17 |
| Total | 459 | 397 | 52 | 10 | 19 |

All nineteen real-time records have both selectors missing. Every raw
cycle field equals zero, yet none enables pose-driven cycle timing.
Under the earlier group-map correspondence, the 72 active fields
refer to slots zero through eight. This says nothing about other ways
of reaching slots nine and ten.

The files contain 454 distinct labels. Four classes cross groups and
none repeats within a group. No stored record sets the override flag.
Taking the first record per class leaves 71 active dimensions. Root local
one has none. Root local five has one. The local counts, conditional
ownership and a later live selection are three separate observations
to verify.

## From a dimension selector to a possible array read (2026-12-26)

The direct calculation passes the borrowed array as the second argument
to two dimension calls, for axes zero and one. They precede the timing
decision. The sequence can fall back to zero on a signed upper-bound check.
There is no independent lower-bound check at that site.

For each dimension the helper takes a local selector from the sequence
descriptor. With a virtual model the mapper uses the sequence's group
and that group's local-to-global pose table. An input of −1 bypasses the
table. Without a virtual model the selected mapper returns its input.
The current SDK adds local bounds checks. All three source revisions
also check group and remap membership in the virtual path. These explicit
checks are absent from the bounded retail mapper. Earlier validation
remains a separate question.

| Condition | Operations in the selected code |
|---|---|
| Mapped dimension is −1 | Write two zeros and return before loading the pose pointer |
| Other mapped dimension | Resolve a descriptor, read its loop field, then load one indexed scalar from the pose array |
| Real-time flag set | Rate calculation takes priority and can request both dimensions again |
| Real-time flag clear and cycle driven by a pose | Map a separate selector and take zero for −1 or the indexed word otherwise |
| Neither flag set | Bypass that direct cycle load |

A zero loop value can skip later adjustment. It does not guard the preceding
scalar load. Descriptor resolution can use a canonical pair from a different
group. In seven earlier samples, a cached child alias had a loop of 360
while the root descriptor for the shared slot had a loop of zero. Selecting
the alias by name could therefore give a different interpretation.

Two sets of 32 earlier initializer-return samples contain four complete
group remaps over eleven slots. Three groups share slot zero. One group
has a remap even though no canonical pose pair belongs to it. A saved
object field contained one in every sample. The caller reloads that field
later. Neither its future value nor a mapping from that candidate to a
local sequence is established. These records are separate from the
rejected handoff attempt.

## What the flags and stack arguments can distinguish (2026-12-26)

A rejected observation retained arithmetic flags immediately before a
constructor call. Two paths can reach that site. On one, an unequal
comparison sets the flags. On the other, the caller discards 32 bytes of
arguments after a diagnostic. The intervening address calculations and
pushes leave those arithmetic flags alone. Assuming ordinary returns, a
stable frame and unchanged instructions, the stack adjustment cannot
produce the observed flags. The unequal comparison can. Neither branch
was directly observed.

The comparison's left operand on that path is zero. The sign and overflow
flags restrict the right operand to positive signed words. An auxiliary
borrow excludes a zero low nibble. Even parity of the negated low byte
leaves 120 possible low bytes. Each occurs 2²³ times. That leaves
1,006,632,960 bit patterns before any application-specific constraints.
This cannot identify the virtual return.

The default setup wrapper uses its receiver to supply a model and mask
along with two caller outputs. A later accumulator can pass the borrowed
pose pointer as its seventh argument to an optional callback and to the
direct pose calculation. Those are separate reads of the context field.
The latter call uses temporary outputs. A false result can bypass local
blending and still reach nonlocal layers.

One such layer path uses the borrowed pointer and a mapped index in a
scalar multiplication. It requires a positive layer count, a nonlocal
record, passage through an earlier comparison, pose-based timing and a
mapping other than the missing-index sentinel. Recursion alone cannot
establish this read. No valid index, observed value or completed call
follows from static reachability.

## Diagnostic interval from an incomplete retail run (2026-12-26)

**The retail attempt failed clean acceptance.** The observer flushed the
last marker. In the reviewed code this precedes the call to continue
the event. The records establish neither that call's outcome nor
subsequent progress.

Within the retained interval, one lifetime and one module generation account
for 43 consecutive stops. The getter's count helper returned eleven at each
of twelve checks. The eleven sampled source words agree with their destination
samples and with the prefix at caller resume. Thirteen remaining words agree
at the two sampled endpoints. They have no established parameter meaning.

At the scalar load, the low word of XMM0 changed. Its upper 96 bits were
already zero. The object and stack samples agree with the new low word.
The constructor arguments and the later four-field samples agree on a
wrapper, mask, borrowed array address and zero callback. The same nonzero
context address appears at return and immediately before the initializer
call. The two output addresses agree with the earlier samples.

These are relations between retained samples. Neither a read by a later
consumer nor continuous equality between stops follows. Four source words
differ from the earlier successful getter run. The two records come from
separate processes and have no established actor correspondence.

## What the animation context borrows (2026-12-26)

The client path in Source SDK `game/client/c_baseanimating.cpp` calls the
getter before sampling cycle and constructing the bone setup context.
Source SDK `public/bone_setup.cpp` stores a pointer to the caller's parameter
array. The default initializer takes the header, mask and two output arrays.
Accumulation is a separate possible consumer. The SDK server follows a
different path. The source names remain interpretations of the retail code.

Across three SDK revisions, 33 of 34 selected spans matched after line-ending
normalization. A local shared-index check in Source SDK `public/studio.cpp`
changed. It can affect later evaluation of an invalid index. The selected
getter and handoff spans agreed.

A separate test program exercised five short instruction windows with
substitutes for the allocator, virtual call, diagnostics and receiver.
In four calls the sampled context held the header wrapper, mask, array
address and zero callback. Both original output addresses reached the call
site. The changed-data test preserved that arrangement while the first
parameter differed from its value at caller resume. The last selected
stop precedes the initializer call. The samples cannot show a later
parameter read or rule out writes between stops.

## Handoff provenance fixture remains offline (2026-11-06 MM–MN)

Twenty-four authored examples cover twelve raw cycle patterns, partial frontiers, null allocation, unavailable/symmetrically changed reads and coherent endpoint changes. Fifty-four primary and twelve independent malformed controls reject. Independent review confirms six exact static phase sites and all 24 paired-read records. Four additional coherent changes remain diagnostics; opaque masks and coherent fictional TID renaming remain admissible authored examples. No actual RPM/debugger/OS-event/code proof is supplied, so no contiguous native handoff or pose-word consumption follows.

The final inventory matches twenty selected frozen roots without rerunning producers or admitting rejected results. Original lexical evidence paths, checker corrections and prior ownership deferrals retain their scope. Native getter history, conditional FP replay, static context forwarding and offline provenance examples remain distinct evidence categories.

## Conditional replay agrees with sampled native FP state (2026-11-06 MJ)

Under the independently extracted native getter-entry state, the exact retail getter/count/dispatch windows in an authored carrier reproduce the eleven finite normal source words. The meaningful 235-byte post-state matches both retained native post-store and caller-resume states. Relative to the seed, only retained empty ST7 payload bytes at offsets 149–153 change. The zero-count control preserves all meaningful bytes and untouched outputs. Raw FX512 images remain retained, with reserved bytes excluded under the established explicit ranges. This does not make the fixture a replay of the full retail caller or identify the actor.

The separate static handoff review confirms a pointer publication boundary rather than a pose-array copy. Intervening virtual/optional logging calls and MOVSS prevent extending getter-only FP equality or no-write claims across that path. Relocation examples are static conditional transformations, not loaded observations. The native contiguous getter-to-context handoff and later accumulation remain open.

## Native getter samples admitted (2026-11-06 MG–MI)

The first independently admitted selected retail history contains twelve actual signed count returns of 11 and eleven equal pre-FLD/post-FSTP float-word samples, then getter return and caller resume. The selector's eligibility snapshot remains separate from returned EAX. All 38 stopped FP images retain CW 027f, SW 4037, MXCSR 1fbf, empty tags and unchanged eight-XMM bytes. The final sampled output prefix agrees; tail endpoint equality does not exclude intervening writes.

Only the exact 106 retail dispatch/getter/count bytes are admitted by the retail adapter. Authored carrier setup, epilogue and alternate-target machinery are excluded. The separate prelaunch review replays all 178 authored records and accepts a coherent changed-count transcript only as a conditional parser diagnostic. The actual native capture has no forced fixture configuration. MI independently reviews raw contexts, lifetimes and instruction semantics and rejects 47 additional mutations. Unchanged raw DR6 refusals and armed thread exits are retained as explicit ownership outcomes. No named actor, model correspondence for this selected object, downstream consumer, rendered pose or campaign/Rust parity is inferred.

## Selected getter evidence remains authored (2026-11-06 ME–MF)

The first exact candidate with stable current virtual count11is selected, while actual EAX count returns remain independent evidence. Three authored runs cover normal completion, dormant-state refusal and24-store budget retirement before a25thwrite. Their178stops/214context triples preserve saved ownership and stop new arming after selection. Full output/FP baselines remain equal. No claim of retail getter execution is made yet.

MFexplicitly preserves two checker issues: the former alternate is now refused because the selected protocol accepts only the exact getter; and frozen ME/MD direct report comparisons lack integer-key JSON normalization. A separate adapter changes exactly one comparison per checker, compares every recomputed field and passes full suites. Original source, reports and captures remain unchanged. These are offline admission issues, not failed/native captures or relaxed target evidence.

## Authored loaded getter history boundaries (2026-11-06 MA–MD)

The exact retail getter/count/dispatch windows now execute in an authored PEcarrier with actual file/path/load generation evidence. Two same-base generations and22thread lifetimes per run are separately keyed. One execution slot moves through the actual indirect target entry, signed count returns, pre-FLD, post-FSTP, getter RET and caller resume; TF is never set and no target-memory write is used. Unknown targets are refused before arming their raw addresses.

Independent raw admission yields940stops/12462reads/988context triples,262sampled stores and288signed returns. Every requested/actual non-debug DWORD is preserved except the explicit WOW64 reserved EFlags bit1 relation. Two actual dormant comparators are refused unchanged; selected-module idle retirements restore saved debug state. Current fixtures have stable per-call counts, no numeric TID reuse and no active-call unload. Foreign-event/activation occurrences are668normal/324controls, not992unique OS events or proof excluding concurrent writes.

This remains authored fragment execution, not full retail caller/history, entity/actor identity, a later pose load, final/rendered pose, campaign completion or Rust parity. The single selected activation and its cap cleanup remain separate work. Original916aggregate is retained and explicitly corrected by the accepted940closure.

## Current native object/list/type evidence (2026-11-06 LW–LY)

One freshly guarded normal-build capture reaches32client initializer-return stops. Independent raw object and list interpreters plus the separate PE-based type interpreter reproduce192object/704list/640type reads. Current raw handle1b3301h selects entry301h and serial1b3h; the bounded row points to the independently observed object at every stop. The current three-prefix/COL/type-name/primary-slot/thunk bytes match C_AI_BaseNPC metadata. Returned hierarchy pointers are compared at bounded expected addresses and are not followed.

LW's80local entries/214bindings and LY's separate4/24seal preserve source, raw records, screenshot and cleanup.154additional corruption controls reject. Coherent pointer disagreement remains a valid list diagnostic; full module proof rejects nongeometry header alteration accepted by size-only extraction. These controls are copied diagnostics, not actual native mutations.

Actual current index equals masked entry in these samples; this is not a general index/handle identity rule. There is no named scene actor, entity lifetime, earlier getter/cache history, conversion execution, hierarchy walk, final/rendered pose, campaign completion or Rust parity claim. The screenshot is title-card context only and the startup Fontconfig error remains.

## Same-stop list and static conversion boundaries (2026-11-06 LG–LN)

LG appends an authored RW/nonexecuting zero-fill section to the fixture DLL while preserving all original section bytes and exact initializer401. The host supplies list/RTTI/consumer data; copied creator/consumer bytes are never executed. Full36 selects33distinct nonsentinel entries and three sentinels. Every LI read joins through its capture record to the20-field stopped identity, successful OI handle and loaded module size/generation. Nine OI refusals in the separate control capture produce dependency refusal with zero list reads. These are authored foreign-process fixtures, not current retail list initialization or row membership.

Static LH/LI show that the selected handle wrappers first dispatch lookupslot8, then null-check and dispatch networkable slot10h or entity slot18h. The retained candidate primary entity/base slots18h/1ch both target exact identity thunk10074960. Current loaded candidate slots/code and conversion execution remain unobserved. The indexed wrapper checks signed negative input but has no upper bound/serial check and cannot replace bounded handle reads. SDK method names remain inferred correspondence.

LM's bounded type reader admits exact current-metadata consistency in authored fixtures only. A valid larger caller extent is a coherent input diagnostic, not an observed module header. The original false-corruption check remains rejected and pinned; a separate corrected admission preserves captures and source pins. No named actor, entity lifetime, getter/cache history, composed/rendered pose, campaign completion or Rust parity follows from these results.

## Direct entity-list root and bounded read contract (2026-11-06 LA–LE)

Exact retail bytes and relocation sites establish interface I=M+4bf344 and complete instance B=M+4af330 for admitted client base M. The factory is a six-byte direct-address return, not a mutable pointer-slot load. Constructor writes and paired COLs independently agree on subobject displacement10014. Current initialized instance bytes remain unobserved; both instance addresses are in zero-filled writable data. The selected array has4096rows/16bytes, with pointer/serial8 at B+4+16*(handle&fff). Cached SDK handle constants remain inapplicable to this exact retail consumer.

LE's authored self-process result covers237cases/3180actual reads; it admits creator6, two current vptrs, two COL cells, two COL20records, type-name24, slot8target4, consumer51 and row8, then exact reverse rereads.22real stage faults,11reverse mutations,176injected callback API outcomes and45offline corruptions pass. Nonzero BOOL is not restricted to1. Stable mismatch/null/disagreement are explicit diagnostics. This reader has not yet run in the retail game or an integrated stopped event. LC's sole ownership check refused before spawn on the foreground owner game, and independent LD confirms no capture occurred.

## Retail capture deferral and exact handle-consumer boundary (2026-11-06 KS–KW)

The separately reviewed normal-build retail producer is deferred before spawn. At 13:49:30 UTC its fresh guard found a preexisting hl2-bevy process and refused before settings snapshots, launch pins, command construction or debugger/game spawn. Cursor was unconfined. All 180 prelaunch source bindings remain unchanged; independent KU control-flow and absent-artifact checks confirm zero actual native attempts and no retail object-word observation. The existing game and cursor received no control. This root is frozen; another capture requires a new root and fresh guard.

Offline KW binds the selected CClientEntityList consumer to 51 exact retail instruction bytes and static interface/locator evidence. It rejects raw handle ffffffff, uses entry mask fff and unsigned serial shift 12, compares the row serial, then returns the current raw row pointer or zero. The cached SDK constants instead use mask ffff and shift 16; preserve that difference. For the selected complete-list/interface displacement, row pointer and serial are at complete base+4+16*entry and base+8+16*entry. These are static relationships and authored arithmetic, not current loaded list/handle observations or lifetime proof.

Next use a fresh-root passive object-word capture only after ownership clears. Any later entity-list join first needs a byte-bound current loaded list/interface pointer, module-generation and same-stop reader admission. Sentinel, serial mismatch, null pointer and pointer disagreement remain explicit outcomes. No target lookup/cache helper may fill a missing witness. Named actor/entity lifetime, earlier getter history, loaded RTTI, composed/rendered pose, ordinary campaign completion and Rust parity remain open; first_map_finished:false.

## Passive raw object words: authored admission (2026-11-06)

The admitted reader performs six symmetric reads around the three selected fields and calls no target function. Authored integrated observations preserve negative/sentinel raw index and handle values without inventing semantic validity or handle-bit decoding. A separate control build demonstrates actual invalid-HANDLE API refusal and local reverse-buffer disagreement while the enclosing nested/model snapshots remain valid. Those controls establish observer branches; they are not retail source-memory failures or races. The normal build and a future native root retain a separate admission boundary.

## Current loaded pose metadata and object-field boundary (2026-11-06)

The earlier KH capture, now independently compared offline, retains 32 current initializer-return snapshots. Group 0 directly reads the root gman_high.mdl header and its move_yaw descriptor. Group 1 passively reads an existing Humans\male_shared.mdl cached header with nine local descriptors: move_yaw, aim_yaw, aim_pitch, body_yaw, spine_yaw, neck_trans, head_yaw, head_pitch and head_roll. The current canonical map uses root local 0 and group-1 locals 1–8. Group-1 local 0 is an alias candidate under the observed map; this is not an earlier getter-use observation. Null group-2/3 slots are unavailable, including the two canonical group-3 entries.

Across the four pinned owned candidates, every available group has exactly one selected-field correspondence: magic/checksum, all 64 header-name bytes, declared length, local pose count/table offset, complete local descriptor words and exact bounded raw names. The 32 root comparisons explicitly allow only owned v44 versus loaded v48; the other 32 matches are equal v48. This establishes bounded current metadata correspondence, not full loaded-file identity or execution of conversion.

The retained symmetric object-prefix words also map relative to the admitted image to three static vtable/locator candidates whose raw class name is C_AI_BaseNPC. Exact retail setter/getter instructions locate a raw handle word at outer object+ach. An exact secondary-interface getter and caller adjustment locate a current index candidate at outer object+50h. SDK interface names are correspondence inferences; the loaded RTTI/slots and raw index/handle values have not been read. Do not decode handle bits or infer a named actor from the model/class. A future passive reader must retain raw values and the same stopped identity.

Relocation and imported-source caveats are independent of these data boundaries. Historical path witnesses are preserved; two currently imported parser copies have pinned-byte equivalence without direct prelaunch path pins. No actor/entity lifetime, cache lifetime, earlier getter consumption, composed/rendered pose, campaign completion or Rust parity is established.

## Authored stopped metadata and independent review (2026-11-05 KCâ€“KE)

KC admits49 actual stopped fixture contexts/84 selected groups with1828 passive metadata reads and304 range-checked global/local descriptor associations. This uses authored headers around retained exact initializer/wrapper/caller fragments; it does not observe loaded native child models. Integrated outcomes are all stable. Refusal coverage remains KB standalone evidence. KD independently parses and recomputes all152 raw reader cases, with237 added corruption controls and no material C/Python disagreement. Its initial control draft expected a semantic instability result where strict trailing-row exhaustion rejected first; only the audit expectation changed. KE freezes six roots and verifies all local/external hashes without altering earlier inventories.

## Passive pose metadata geometry and transport (2026-11-05 KA/KB)

Exact retail geometry confirms that a VM pair selecting group zero indexes the root directly, bypassing cache slot zero. Nonzero groups resolve a separate header before applying the local20-byte descriptor index. A descriptor's signed first word is relative to that descriptor. Negative deltas can be valid; a zero count does not consume its unused table offset.

The standalone Windows reader validates IDST/version48, a0x134-byte prefix, signed logical length/count/table bounds and bounded NUL spans. Explicit budgets are64 MiB,64 poses,16 groups and128 name bytes; these may refuse valid larger inputs and are not retail limits. It preserves raw name bytes and flags/start/end/loop words, including empty/non-ASCII names and unusual IEEE values. Nonzero groups require neutral mutex words and equal saved/live epoch before reading an existing slot. Successful reads reverse the same original address plan. Equal endpoints do not establish lifetime or exclude ABA changes. Actual loaded descriptors and their global-index assignment require independent VM/group/current-model joins.

## Retail virtual pose map and descriptor boundary (2026-11-04)

All 32 accepted retail stops show canonical pairs `(0,0)`, `(1,1)` through `(1,8)`, then `(3,0)` and `(3,1)`. The four local-to-global vectors are `[0]`, `[0,1,2,3,4,5,6,7,8]`, `[0]` and `[9,10]`. This matches the owned candidate structure, including the two duplicate aliases into global slot zero. The raw group-handle words are present. The loaded descriptor names and their exact ranges and loop fields remain unresolved.

The exact client group-header helper tests a saved wrapper epoch against a live counter before using the cached header-pointer vector. Stale or absent slots can take mutation and fallback paths. The datacache resolution also traverses a separate generation-checked resource handle before reaching data. The capture sampled wrapper metadata without reading its epoch or vector targets. Observing existing slots under a validated live epoch gives a smaller next witness than invoking a cache accessor.

## Owned virtual-pose mapping and raw live witnesses (2026-11-04)

The pinned retail datacache path appends or aliases each model group's local descriptors against the prior groups. JF independently predicts 11 canonical pairs from four owned model files with local counts 1, 9, 1 and 2. Reordering groups or omitting one duplicate-only include can preserve the count. The first `move_yaw` descriptor retains its flags and loop fields in the candidate, while matching later descriptors contribute the endpoint merge. Both gesture descriptors preserve their authored reversed endpoints. Candidate ordering and names remain separate from the live count.

The current-map reader bounds the VM pair and group vectors, group handle word and each local-to-global remap. It re-reads the same addresses in reverse. A stable raw handle, pair or index records a current value. Loaded studio-header and descriptor association require their own witness. The integration is fixture-admitted and the native attempt deferred before spawn.

## Current poseparameter state and earlier getter boundary (2026-11-04)

JA's 32 guarded Windows startup samples observe the same active virtual-model count of 11 at the initializer return. The current loaded header for `gman_high.mdl` has one local poseparameter and three direct includes. JB independently recovers both count words, the wrapper prefix, frame, context and full 96-byte stack span from the stopped reads. The first 11 words have 352 positive-normal float32 encodings and 31 distinct tuples. The trailing 13 words have 22 distinct raw tuples, including encodings that would represent subnormals or signed zeros under float32 interpretation. The later count labels a measured span. It cannot establish the earlier getter's writes or which words downstream code used.

JD normalizes the three raw object prefix words against the same client generation. The primary word maps to client RVA `0x37119c`, a unique exact static `C_AI_BaseNPC` candidate. All three static locators share the type and hierarchy and give offsets 0, 4 and 8. The primary table's static slot at `0x371410` names the candidate getter. The loaded slot, RTTI and earlier dynamic dispatch were outside the recorded ranges. An object address and a static type candidate supply no entity handle, lifetime or named actor.

JC binds the earlier indirect call at preferred address `0x100a9bdb`, its return at `0x100a9be1` and the candidate `0x100a46d0`. The first signed count is returned at `0x100a46e8`. The loop reloads it at `0x100a4705` after each x87 store. The bounded later base path may remap an axis and load one float32 word at `0x1009a9dc`. The no-index branch skips that load. These are exact static paths with authored shape controls. The dynamic earlier copy, any live axis load, full pose and actor/frame association remain open.

## Current-count observer integrated (2026-11-03 HH)

The current-count reader is now admitted inside the authored nested observer with shared stopped identity andindependent model-prefix agreement.49samples cover full/partial caps, current local/virtual count routes andunchanged caller FP. This closes the integration prerequisite only. Actual native nested/current count, earlier getter consumption, loaded vptr/dispatch, actor/entity/cache ownership andcomplete pose/campaign/Rust parity remain unobserved. No further native attempt follows the owner-game deferral in this window.

## Current-count admission, static type candidates and evidence seal (2026-11-03 HD–HF)

A bounded static lookup records82 file-backed vtable/RTTI candidates for slot274h targeting the exact pose copier. Raw class names, hierarchy/PMD fields, locations andrelocation provenance remain static candidates; none identifies the unobserved native object vptr oractual dispatch. A separate authored reader admits the current count's wrapper/virtual/local/null routing, API BOOL/count/error, widened ranges andsymmetric rechecks. It retains negative/above24 values as raw diagnostics. Integration andactual native count/getter history remain open. The expanded35-root integrity check preserves all prior scopes andthe zero-spawn owner-game deferral. No original first-map gap is closed andno Rust parity claim is made.

## Poseparameter count, untouched tail and x87 copy (2026-11-03 HA–HC)

The next native nested observation is deferred by a fresh ownership/cursor guard before process creation. Offline exact-body/byte evidence identifies count101ba580 andcopy100a46d0: a virtual model selects its count at+50h; otherwise the root header supplies its local count ornull yields0. All32 retained GU wrappers have a nonnull virtual-model pointer, whose count word is unobserved. The four owned model candidates have local pose counts1/9/1/2 with shared names; summing them would not establish the loaded virtual count.

The copier reads actor+61ch through x87 andchecks the count again after each word. It supplies neither a24 clamp nor tail clearing. A separate isolated45case run confirms prefix stores, untouched sentinels andsignaling-NaN quieting under supplied masked precision controls. A captured96-byte span must therefore remain raw; unused tail words are not automatically pose values or bugs. Current later count/value observations would still not establish earlier getter consumption orfuture accumulation. No actual getter/count/object/actor orparity claim follows.

## Nested context contract and authored observation (2026-11-03 GX–GZ)

Static instructions and32retained saved-frame anchors derive B=innerESP+1104h. The next frame contains a pointer to an allocated16-byte context, rather than inline context fields. The context binds the current model-wrapper, mask, poseparameters at B-74h andzero callback at this initialization boundary. Separate authored reader/integration fixtures admit symmetric nested frame/context/poseparameter andbounded raw object-field reads, plus a33-byte caller setup/CALL window. Raw time/cycle/pose values are not domain-filtered or equated to earlier/future consumption. The fixed geometry scaffold andconstructor stub are authored; only specified code fragments are exact. Stopped object/type candidates still require separate entity-handle/serial-generation, actor/scene andcache/publication evidence.

## Actual outer caller boundary (2026-11-03 GT–GW)

The new native capture reads the previously missing outer return and exact loaded28-byte wrapper separately from the frozen legacy journals.32samples bind to clientRVAa9c5b, CALL100a9c56 and exact immutable caller100a9b80. The caller's ordered behavior corresponds to SDK StandardBlendingRules by inference: defaults precede base accumulation, transitions and layers. Outer caller bytes remain a static PE binding. EDI is a repeated raw object candidate; ESI/current quaternion and EBX/current model-wrapper agree in the stopped contexts, without establishing actor or entity lifetime. The saved outer EBP value now supports a precise next nested-frame plan. Native unselected preimages, later consumption/blend/cache publication, final transformed/rendered pose and campaign/Rust parity remain unobserved. Checked ownership/settings/pins/cleanup pass; image only shows the opening title card and the startup Fontconfig error remains.

## Caller sidecar admission and current references (2026-11-03 GR/GS)

The new sidecar independently retains two36-byte stack images surrounding two28-byte loaded-wrapper images and the current model/result snapshot. Every read carries API BOOL, counts/error and capture/stop/PID/TID/lifetime/generation/base/PC/stack identity. Authored reader and multithreaded full/partial-cap controls pass with legacy journals and caller FP preserved. Saved EBP contents and unknown outer returns remain raw evidence; the observed EBP relation identifies a slot address. Initializer defaults and a caller site still do not establish actor/cache ownership or a final pose. The first integrated host construction failed before any RET and is retained separately from corrected successes. Native use has not yet occurred.

Current registry release6.8.0 matches the live229-tool server/skill49. A fresh [REA source snapshot](https://github.com/morluto/rea/commit/c3647ade1e557c4179a8b825a37e0c2193cd2526) has skill59 with contracts absent from that release, so it is a separate reference; no automatic tool/configuration replacement. [Source SDK HEAD](https://github.com/ValveSoftware/source-sdk-2013/commit/be57e3d01ac7d7aa6a2cacbfef187c0b46616db0) matches the retained snapshot. No broad corpus rediscovery or Rust action.

## Actual selected default-output poststate (2026-11-03 GJ–GL)

One fresh owned native opening now observes32 stable direct-RET snapshots with15659 selected output words equal to current loaded defaults. Callee/module/generation/argument/FP/cap-member/cleanup checks pass. This is actual selected poststate, advancing beyond the prior conditional replay; it does not establish native preimages, individual stores or uninterrupted entry history. The caller binding uses actual return arguments plus exact static PE bytes, not separately read runtime caller bytes.

Independent reconstruction retains2237 slightly nonunit raw quaternion vectors andthree unselected slots with raw words differing from defaults, including words classifying as float32 subnormals. Unknown preimages prevent interpreting those slots as generated poses or missed stores. Coherent replay diagnostics keep semantic disagreement separate from capture integrity. Model/header/source identity and default poststate still do not identify an actor/frame or final composed/rendered pose. The original16-record ledger includes four missing exact procedures; no original record is closed. Full first-map AV/animation/camera/transfer andRust parity remain unverified.

## Fixed direct-RET observer admission (2026-11-03 GA–GG)

Exact static epilogue analysis admits a single direct-RET site with the original return address/four arguments still at entry-relative ESP. GB's global cap-disarm method fails two partial-cap controls and is stopped; its retained raw contexts show disarmed bookkeeping while OS debug registers remain active, without proving Windows delivery ordering. A different per-thread cap protocol passes cap1/12/36, explicit drain/exit/retirement accounting and caller FP comparisons. Separate bounds/alias/error/mutation and foreign-idle-thread retirement fixtures pass; original verifier assumptions and a caught TID comparison hole remain alongside corrected independent audits.

A generic adapter now replays four actual authored capture roots;311850 abstract schedule/cap replays check the protocol only. The proposed native output run is deferred by preexisting rewrite processes, with no launch/control. Native selected poststate, unselected preimages/store history, uninterrupted entry history and actor/pose fidelity remain separate and unobserved. Any later caller binding combines actual return arguments with exact static PE call bytes; runtime caller code bytes are not separately read. No Rust parity claim.

## Conditional replay of actual entry FP state (2026-11-03 FX/FZ)

FZ supplies retained loaded records and all32 observed initializer FP images/masks to the isolated exact initializer, with32 zero-mask controls. Every immediate235-byte meaningful FP seed matches, including observed sticky status/MXCSR. All31360 selected/untouched output words agree with an independent finite copy model; stack, guards, source/RO/code and immediate original-FP restoration pass. This is a conditional result on observed inputs, not native returned output or actor/pose fidelity.

FX's broader paired-hardware controls both rejected at the orphan-return guard; that mechanism is stopped after two real unsuccessful attempts. Only its deliberately held three-pending-call mask0 drain control is admitted, with no selected output slots. Full failed-stop context was not retained, so precise cause is unproven. All failures/raw inputs remain. No native output or Rust parity claim is taken from FX.

## Loaded default words and parent values (2026-11-03 FR–FW)

A fixture-admitted direct reader now observes32 native initializer entries with symmetric wrapper/header/flags/full70-record reads. All15120 loaded record bytes match the retained owned candidate, including490 default words and70 parent fields; the loaded parent graph derives root0/depth11 and two ancestry-closed mask subsets. This advances the prior candidate-only boundary to actual loaded source data. Output pointers are retained and their observed ranges disjoint; output contents/stores and entry/return pairing remain unobserved. Partial-range identity is not an observed conversion/loading trace, complete asset identity, actor/frame association or composed/rendered pose.

The first native run remains rejected for45-second teardown deadline and incomplete buffered files. A separate authored lifecycle fixture validates90-second bounds/QPC diagnostics before the successful retry. Authored boundary tests cover256-bone buffers, all eight forced read-failure positions and four source-region mutations; forced API errors are authored controls. Startup Fontconfig stderr and all rejected preparation/verifier drafts remain private. Hash labels now distinguish decompiler text b2ddc6f1… from401 raw executable bytes1612f3fd…. No Rust action, campaign completion or parity claim.

## Candidate parent ancestry (2026-11-02 FQ)

The owned candidate has one root at index 0, maximum parent depth 11 and 69 parent-before-child edges. Both flag-mask selections contain every selected index's candidate ancestors. Six corruptions pass. Loaded hierarchy/order and composed poses remain unobserved. Separately, FH's exact local comparisons use forced-fast globals, fixture CW 0x027f and initial MXCSR 0x1f80; they do not replay FJ/FM's later sticky entry state or observe actual dispatch globals.

## Candidate default-vector domain and integrity closeout (2026-11-02 FO/FP)

The owned G-Man candidate's 490 direct position/quaternion words contain only finite normals and two positive zeros. Its 70 quaternion norms are nonzero but not exactly unit length; no normalization is applied by the audit. Corresponding observed mask predicates select 67 or 70 candidate indices, with 0x400 excluding indices 7/12/17. These are candidate words and conditional selections, not observed loaded source/output arrays. Seven corruptions pass; the rejected offline Fraction argument draft remains private. FO independently rechecks every file/inventory/binding in 24 earlier roots, then binds FP's separate seal: 25 research roots, 1,360 local manifest entries and 130 external bindings. Passing integrity checks preserve each root's original admission/rejection boundary.

## Actual initializer entry and loaded-header association (2026-11-02 FJ–FN)

Hardware-debugged owned openings now retain160 actual client initializer entries with CW027f/SW4037/MXCSR1fbf and empty x87 stacks. A separately fixture-admitted reader binds32 entries to rechecked wrapper/header/bone-flag bytes: loaded gman_high.mdl/version48/checksum45534fe3/70 bones, direct-default predicate and entry masks selecting67 or70 flags. The owned version44 candidate agrees in402/408 header bytes and all70 ordered flag words. Differences remain explicit; neither name/checksum nor partial byte agreement proves conversion/loading or complete asset identity. Screenshots identify only the opening title card. Actor/frame/default-source/output pose, natural timing and campaign/Rust parity remain open.

Separately,6,346 admitted DELTA record states compose with corresponding owned default bones in38,076 authored one-bone cases per module under actual sequence flags. Both modules agree with prepared/reference outputs on533,064 words and raw FP/context pairs. This is conditional local composition, not a continuous native decoder-to-blend chain or assembled actor skeleton. Initial preparation/verification failures remain alongside passing audits; no rejected image ran or native rerun repaired an offline check.

## Conditional owned-default blend (2026-11-02 FG)

Both exact native full-blend bundles agree with the independent reference on60 supplied nondelta cases using owned default vectors and a deduplicated selected weight table. All23,940 numerical words/raw FP pairs/normalized contexts match; full-effective-weight vectors retain supplied raw child values.604 selected inputs derive near-same paths, so this probe adds no fast acos/scale coverage. Actual source descriptor flags remain recorded but were not applied; it is not a gesture, cache or virtual-map observation. A failed corruption label targeted C0 rather than TOP; its source/receipt remain and only the offline mutation mask changed. No native rerun or Rust/game action.

## Exceptional copy limits versus owned defaults (2026-11-02 FD/FE)

Twelve authored initializer scenarios expose full-stack/masked output changes and three unmasked OS faults, with saved faultPC and x87 producer separately bound to exact store/load instructions. OS exception labels do not replace raw x87 cause/status. Immediate original-state restore snapshots agree across235 selected x87/SSE bytes; reserved image differences remain retained. This establishes a finite boundary, not arbitrary unwind/ABI behavior.

The two selected owned models contain784 effective default words, all normal or positive zero. The exceptional source values used in FC/FD do not occur in this pair. Independent retained-range reconstruction confirms embedded/effective vectors agree within each model; the name-based cross-model diagnostic still has four position/seven quaternion matches. Exact rational norms show the raw quaternion defaults are nonzero and slightly nonunit; initializer copying does not itself renormalize them. Loaded conversion, virtual mapping, real actor/caller state and rendering/Rust parity remain separate.

## Module generations and exceptional defaults (2026-11-02 EY–FC)

The first current-session native attempt rejects a repeated client-module load before any entry; both owned processes close and selected installed settings remain unchanged. A separate authored unload/reload fixture now binds generation-specific files/code/contexts even when Windows reuses the address. A subsequent fresh prelaunch guard finds an existing rewrite and confinement, so no second native process launches. These failures/deferrals remain separate from admitted entry evidence.

An independent exact-initializer fixture supplies 15 float32 position patterns under 12 masked precision/rounding words and two available-stack contexts. Direct x87 positions quiet signaling NaNs/set invalid status and retain supplied subnormal bits/set denormal status; alternate copies preserve those signaling words without those x87 effects. Selected quaternion words remain exact in both routes. All 1,440 finite-context calls and corruption controls pass. Supplied scaffolds are not actual loaded models/actor poses; arbitrary payloads, unmasked/full-stack exceptions, native caller CW and campaign/Rust parity remain open.

## Observer source admission and perturbation (2026-11-02 ET–EX)

Loaded observer code now matches pinned PE bytes through ordered raw reads, and actual post-request OS context rereads agree with explicit debug/flag differences retained. The initial disk-header equality rejection is preserved; only the independently parsed ImageBase field is admitted as different. Sixteen paired authored runs preserve all caller states while showing substantial whole-process overhead, so debug-stop evidence cannot establish natural native timing. An authored DLL fixture adds exact loaded path/file/code binding and a 128-entry cap; the full workload completes after disarming. Wrong module and zero cap reject in real disposable runs. No native game/actor/Rust or general timing/parity claim follows.

## Independent stopped-entry context pairs (2026-11-02 ER/ES)

A Windows hardware execution breakpoint on the authored EP executable captures1,440 entries before its first observer instruction. All288 top caller pairs and1,154 retained observer pairs agree for integer/flag and235 selected x87/SSE bytes; nested helpers supply independently distinct FP contexts. RF-only normalization is explicit, raw contexts/stack reads and20 corruption controls retained. The initial unhandled WOW64 single-step attempt remains rejected. Requested resume records and an unretained remote PE check still need stronger provenance before game use. No timing/native actor/ABI/campaign/Rust claim follows, and no game or Valve DLL ran.

## Authored entry-state observation (2026-11-02 EP/EQ)

An authored136-byte x86 observer saves flags/registers and aligned FXSAVE state before its helper. Finite caller trials retain exact supplied integer/flag and235 selected x87/SSE bytes after deliberately destructive helpers, with nested calls, three disjoint thread contexts and bounded overflow. The independent caller snapshots distinguish incoming state from helper state; no retail callback or ABI is inferred. PE/instruction and raw-capture corruption checks pass. Original compiler failure and final tuple-versus-JSON report-check rejection remain retained; a separate offline audit normalizes only final metadata equality and passes without a native rerun. Reserved image bytes remain raw but excluded; AVX, arbitrary exception paths, timing and actual native actor state are unproven. No game/Valve DLL/Rust ran; first_map_finished:false.

## Acos representations and caller controls (2026-10-29 EL–EN)

EO separately binds the exact initializer first-three-instruction/six-byte boundary and continuation with four corruption controls. This does not implement or validate a detour, observer, FPU transparency, concurrency or actual actor capture; a disposable observer fixture remains the next bounded step.

Closed server/client acos subsets agree exactly under8,474 finite double inputs/two forced flags/four supplied XMM contexts, including raw x87 status. Scalar/fast paths agree at float32 but differ in8,468 raw80 and1,077 float64 pairs (max1 ULP). A stable100/160-digit reference independently compares mathematical accuracy; native path equality and reference accuracy are separate claims.

The exact scalar control helper preserves caller precision bits; a separate fixture confirms that supplied24-bit scalar precision changes1,231 float32 results versus53-bit, while64-bit changes zero float32/1,076 float64 words. Fast remains invariant across the three tested precision words. The dispatch predicate checks MXCSR masks/rounding and the low x87 mask bits while ignoring x87 precision; exhaustive Boolean admission includes reserved settings that were never executed. This explains a conditional context dependency, not the game's actual CW/dispatch state.

Fresh ownership is clear at20:56:23UTC, superseding earlier confinement as a current blocker. No game was launched; a bounded actor/FPU observer still needs independent admission and a fresh immediate ownership check. No general exception/rounding ABI, actual actor/full hierarchy/rendering/AV/campaign or Rust parity; first_map_finished:false.

## Owned defaults and conditional initializer (2026-10-29 EJ/EK)

Independent owned-member rereads admit the selected root/include models without changing their version44/direct and version48/relative-array headers. All56 bone names and parent names agree in a diagnostic join; stored default words and flags mostly differ, and raw differences alone do not establish geometric differences. Four selected sequence descriptors/weight arrays retain exact prior-source bindings.

A separate x86 process feeds the original admitted ranges at original offsets into sparse read-only buffers, supplies owned flags and68 explicit masks, and executes the exact401-byte initializer/28-byte wrapper. All272 calls/106,624 words and136 entry-pairs agree with independent conditional source replay; code/model/page/input/pin/stack/FP/cleanup checks and deliberate corruptions pass. The original LF-only verifier rejection and separate raw-CRLF offline audit remain explicit. No actual loader conversion, runtime actor/mask/virtual-map/full hierarchy/rendering/AV/campaign or Rust parity; first_map_finished:false. No game or initialized Valve DLL.

## Fast-acos and full blend integration (2026-10-29 EH/EI)

EH closes local fast-acos wrapper/body pairs (1,358 bytes/303 instructions per module), consumed literals and both bounded239-entry tables while retaining one opaque error call. EI adds these and fast asin to the full blend under explicit fixture flags. Both new server/client processes pass5,670 finite contexts/1,859,760 words and independent raw-input/mapping/canary/tail/stack/FP checks; recorded fast/scalar/module outputs, raw FP status and normalized contexts agree.

The nested copied verifier initially fails at reference-import resolution before capture reads. Pinned originals remain unchanged; a separate hash-identical canonical-reference offline audit validates both captures/controls without rerunning code. This is conditional isolated composition, not actual live dispatch/actor/cache/model/whole hierarchy/rendering/campaign or Rust parity; first_map_finished:false. No game, initialized Valve DLL or Rust action.

## Fast/scalar scale domain extension (2026-10-29 EF/EG)

EF extends the retained scale bundle to6,210 authored quaternions/74,520 rows, admitting table2/near-one inputs and all239 table1 indices. The original161 table2 indices leave six explicit gaps. EG independently enumerates/replays2,195,456 finite norm words to bound the167 possible table2 indices, supplements those six gaps, and tests the65,536-word near-one x-component family with fixed other components/one weight. All262,216 native rows match reference/path/alias expectations in four bounded authored processes.

These results are finite isolated numerical evidence and derived index/read coverage. The exhaustion scope is the declared component family, with no live branch-PC, runtime flags, arbitrary quaternion/FP/error ABI, actor/rendering/campaign or Rust-parity inference. Code/literal/source pins, canaries/input/FP/cleanup checks and controls pass; first_map_finished:false. No native game or initialized Valve DLL.

## Client scalar blend closure and separate execution (2026-10-29 ED/EE)

ED extends the local client blend comparison to16 complete selected graphs:32 exact body bindings,3,237 bytes/938 reachable instructions per module and25 equal consumed read-only literals. Ten mutable/global-context roles stay independent inputs; five descriptor4000/fast/error targets stay explicit frontiers.

EE executes the client instruction buffers in a separate authored process with the same frozen server cases and identical loader image. All1,859,760 finite words,5,670 raw FP-status pairs and1,890 pointer-normalized metadata records match the retained server run, while each process independently passes its mapping/source/canary/tail/stack/FP checks. This is actual isolated client-buffer execution, not an initialized Valve DLL or observed client actor/cache/rendering. No campaign/Rust-parity claim; first_map_finished:false.

## Conditional full blend composition (2026-10-29 EB/EC)

EC exercises the exact aligned stack allocator and page-probe tail over544 bounded cases with explicit caller ESP restoration and register/return/canary checks. EB then runs the complete server blend body with selected scalar math dependencies in an authored process. Its5,670 cases admit945 disjoint RO model/flags/weights/virtual-map graphs and compare1,859,760 words exactly, including223,830 untouched bone slots. The6,346 input decoder states and6,334 positive-effective-weight states are counted separately.

This closes a finite conditional composition contract for masks, weight clamps, DELTA order and nondelta selection. It does not observe actual actor inputs, whole skeletal hierarchy evaluation or client rendering. Descriptor4000, unadmitted fast math and error transfers trap; none executes. Controls/pins/maps/canaries/stack/FP/cleanup pass. No native game, Valve DLL initialization or Rust change; first_map_finished:false.

## Nondelta spherical interpolation and alias order (2026-10-29 DX–EA)

DX binds the nondelta caller's fixed-alignment flag, complement-weight argument, distance-aligned wrapper and spherical core, plus the descriptor4000 and stack-probe frontiers. The core uses epsilon1e-6 at same/opposite boundaries and x87 acos/FSIN coefficients; it does not normalize afterward. The opposite branch constructs a perpendicular quaternion, updates xyz and leaves the constructed w. DY binds the scalar acos/classifier/control/cleanup graph while keeping fast/error paths explicit. Static contracts do not establish live math flags or input state.

DZ runs175,008 finite isolated cases with scalar dispatch forced by authored RO globals. Execution/mapping/FP/input/canary checks pass, but its original prepared reference fails seven direct-core output-q opposite cases. EA independently reconstructs DL source memberships and complete case order, then matches every retained output using actual store/load order. Output.x overwrites q.x before the later q.x reload; a cached-input oracle changes y, including four signed-zero results. The original reference and seven failures remain unchanged. No actor/full-skeleton/rendering/campaign/Rust-parity evidence follows; first_map_finished:false.

## Optional callback and default pose initialization (2026-10-29)

DT binds the16-byte context allocator's final argument store at+0xc and three exact caller sites that supply zero. The accumulator tests this field and optionally calls vtable+4 before pose evaluation/blending. SDK IPoseDebugger is navigation-only naming; callback effects and all possible callers are not inferred. DU binds the only intervening initializer call in each first constructor-to-wrapper interval: its wrapper reads model/mask, and its401-byte call-free leaf writes stack and selected output arrays. Valid disjoint memory/no asynchronous mutation is necessary to infer the initially-zero field stays zero through those first intervals.

The initializer gates model bone flags by the supplied mask and selects direct0xd8-stride records or relative alternate arrays. DV's authored756-case replay passes296,352 exact words/378 wrapper pairs, including280,728 untouched words. Direct position FLD/FSTP quiet444 signaling-NaN words, while alternate MOVSS and quaternion integer moves preserve1,044; a raw-copy oracle is rejected. Sixteen controls, RX/RO/context/canary/FP/pin checks and owned fixture exit0 pass. These are authored graphs, not installed/live actor/default data. No final pose/client rendering/campaign/Rust-parity evidence; first_map_finished:false.

## Complete client record kernel and scale dispatch (2026-10-29)

DP proves ten complete client record-helper graphs relocation-equivalent to the admitted server kernel, including exact read-only consumed values and mapped calls. Thirty-four exact bodies/PE windows bind the caller, selector, virtual wrapper and cache interface edges separately; indirect slot60 and loaded cache bytes remain opaque. This extends conditional numerical reuse, not live client input/rendering evidence.

DQ byte-binds the mutable flag/MXCSR/x87 predicates and both inverse-sine routes. The scalar classifier's EAX/ZF and x87 stack matter; a decompiler-empty control helper executes FLDCW. Seven local graph pairs match, including directly consumed literals; mutable globals and opaque cleanup/error context remain distinct. DS additionally binds the two full239-entry table byte pairs and exact scalar cleanup bodies.

The rejected DR fixture exposes a relocation admission defect: an overlapping literal lost its native16-byte alignment and complete consumer extent. DS preserves both and guards all opaque transfers. Its58,320 finite scale outputs all match prepared/recomputed reference words and both dispatch choices/aliases. Inputs are3,638 selected DL quaternion words/6,346 record states, seven crafted quaternions and weights0/.25/.5/1. All mappings/pins/canaries and17+14+6 controls pass; owned process exits0. Explicit fixture-owned globals select the paths; no native runtime flags are inferred. The reference uses host-double asin/sin at float32 stages; finite bit agreement does not certify arbitrary transcendental domains. Table2/near-one interiors and CRT error/exception ABI are untested. No actual weighted accumulator/actor/client skeleton/rendering/campaign or Rust parity; first_map_finished:false.

## Bone weighting, DELTA order and client leaf code (2026-10-29)

DM byte-binds finite incoming-weight gating/clamp, CStudioHdr bone-flag mask filtering, sequence weights, virtual group/bone mapping and descriptor DELTA/POST branches in101301b0. The owned four child sequences have DELTA+POST and48 weights1.0; this does not admit loaded runtime flags or actual BoneSetup masks. POST calls product(existing,scaled_delta), the other DELTA branch reverses operands, both normalize and add weighted child position. Scale uses a2^-23 denominator epsilon and an x87 runtime dispatcher; its selected runtime path remains unobserved.

DN isolates only aligned product and normalization, including left-output alias recursion and x87 length return. All90,991 prepared/recomputed outputs agree with635 canonical code bytes/three literal relocations/one self-call relocation/48 literal bytes, intact canaries/non-output buffers, unchanged source/input/mappings and18 controls. Inputs include3,638 distinct DL quaternions/6,346 source states and two authored base poses. A cached float-key signed-zero error remains rejected; raw-word keys correct only the verifier.

DO proves the client product1027a360/normalizer1027a550 are closed relocation-equivalent to the server leaf bodies, with exact consumed literal values and self-call structure. Client10098720 bone blend and1027a5f0 scale local code match1071/208 bytes after address normalization, while their callee/dispatch/input contexts remain open. Ten exact cross-module bodies/10 PE windows/15 controls pass. These are conditional static/isolated numerical contracts; no client actor/cache/full-skeleton/rendering or Rust parity is observed. First_map_finished:false.

## Source-case admission and complete record composition (2026-10-29)

DI's nominal source join retains two rejected control preparations. DJ replaces metadata-led selection with independently derived sequential source IDs/headers/raw payloads/required alias membership, expands every raw RLE/default channel and admits5,759 primitive source cases plus14,660 quaternion source cases. Its14 controls reject, including the previously accepted equal-valued duplicate source assignment. All4,300 DI nominal word/route rows are corroborated;131 equal-Euler pairs yield655 helper bypass rows. DI's ideal interpolation-method comparison is a conditional source calculation, not rendering error.

DK closes the selected rotation/position record call graph:10 exact bodies/10 byte-bound PE windows/1,026 reachable instructions/18 direct calls, with the unselected Quaternion48 branch included statically. DL then executes these buffers in isolation against39 owned records/seven finite fractions/two base-input variants. All12,692 combined position/quaternion outputs match both the pre-execution reference and previously admitted isolated component outputs. The6,346 base-invariance pairs apply to these selected DELTA records.20 literal/18 call relocations,3,257 code bytes/192 literal bytes, RX/RO maps, input hashes/canaries, unchanged pins and19 controls pass; owned fixture exits0. No live cache/virtual/accumulator/actor/full-skeleton/rendering or Rust-parity claim follows. First_map_finished:false.

## Selected quaternion representation and interpolation (2026-10-29)

DG's exact retail server route resolves the previously unconfirmed interpolation helper:1045c1e0 compares squared distances to q and -q, uses the original q on a tie, linearly blends components and normalizes a nonzero norm with SQRTSS/DIVSS. The byte-bound route contains no spherical interpolation weights. The separate10458880 helper consumes radian Euler components in z/y/x half-angle order, stores x87 FSINCOS outputs as float32, then writes x/y/z/w. Decoder-equal Euler pairs bypass the blend; the fraction threshold is float0.0010000000474974513. Post-alignment requires a nondelta record; all39 selected owned records are delta.

DG binds four exact bodies/four PE windows/798 starts/21 anchors/five edges/five literals/15 controls. DH separately executes the three closed helper graphs as relocation-only code in an authored x86 process:14,816 bit-exact outputs, five relocations/1036 code bytes/64 literal bytes and14 corruption controls. Output aliases and a finite distance tie that differs from a dot-sign shortcut are tested. This establishes the finite isolated numerical contract under recorded controls; actual HL2 cache/child calls/local arrays/final rendering remain unobserved. Native attempts DE/DF stop before launch, with DF explicitly retaining the owner's existing cursor-confinement guard. No Rust edits/builds; first_map_finished:false.

## Client numerical boundary and automatic children (2026-10-29)

CY isolates the exact retail cycle instructions with three literals, mapped RX/RO in an authored x86 process. All 131,282 prepared cases also match an independent exact-rational reference. Under these controls, looping negative zero is preserved, a tiny negative cycle can round to 1.0, large values outside the conversion range are not ordinary remainder output, nonloop NaNs become zero and looping NaNs retain sign/payload with the quiet bit. These selected isolated results do not establish live client scheduling, networking or visual output.

CZ independently binds the client direct-pose zero-data return, accumulator continuation, 24-byte automatic-child edges, relative sequence mapping and independent child weights. The selected false direct-pose branch preserves nonlocal traversal. This agrees structurally with the separately pinned server route at the reviewed contracts; actual client metadata, cache association, numerical equivalence and final bones remain open.

DA adds full initial-identity replay to CW without altering the sealed capture. DB/DC validate the actual observer adapter and production recorder logic using a new authored model, retaining five closed calls across two threads and 415 exact raw joins. Modeled API/disk checks remain separate from Frida/native hook validation. No Rust implementation, final pose/AV/campaign parity or first-map completion is claimed.

## Passive loaded children and static client consumption (2026-10-29)

CW joins six accepted live graphs to owned selected parent/child metadata:36 masks,24 relative edges,36 full animation descriptors and36 sequence descriptors with flags/activity excluded. Three tick-crossed graphs remain excluded; raw flags/activity are retained without new semantics. Full replay binds898 rows/3,515 reads/235,476 bytes. This closes loaded metadata identity for the sampled graphs while leaving executed child requests, ANI cache association and final bones open. CV's two rejected mock preparations were stopped before native use.

CX's seven exact client bodies bind44-byte overlay ordering/positive-weight selection, optional inline blend ramps, looping-bit lookup, nonloop cycle clamp to0.9990000128746033 and forwarding to pose accumulation. The separate48-byte history route repairs selected sequence changes and dispatches interpolation; static thresholds are float0.001, loop difference0.5 and double0.01 event-cycle subtraction. These are exact static contracts, not observed client interpolation, network latency or visual fidelity. No Rust/campaign completion claim; first_map_finished:false.

## Child channel decoding and isolated numerical helpers (2026-10-29)

CS reads the selected owned apex/loop payloads in place and retains39 chains/48 nonnull RLE channels, raw packed ranges and all runs. Twelve exact retail bodies bind virtual group/bone routing, descriptor/block selection, shared position/rotation helpers and the opaque cache call. Two apex clips have44 frames; two packed loop clips have2. No AngleQuaternion/Slerp output, final skeleton or live cache association is inferred from those channels.

CT's authored x86 process maps only four byte-bound, relocation-only pure helper buffers and exact literals, with no Valve DLL/game attachment.71,306 outputs match their binary references exactly, including exhaustive65,536 half encodings,2,904 single/2,849 paired channel cases and17 packed quaternions. Canonical code/literals, RX/RO protection, unchanged mappings/source pins, explicit completion and fixture FP controls pass, with12 corruption controls. This is isolated instruction evidence under those controls, not gameplay/cache/pose or general ABI/performance proof. Retail half conversion saturates infinities, maps NaNs tozero and preserves signed zero. A generic CS negative-zero loss is retained; CU corrects that private helper and rechecks the exhaustive domain. Selected raw positions are unchanged; no Rust code was edited.

## Selected head parents retain automatic children (2026-10-29)

CR's owned metadata/retail-byte audit shows why zero-data parents cannot alone terminate authored child traversal. The two native-observed head parents have zero masks/ALLZEROS animation descriptors, with separate apex/loop delta children. The exact accumulator's false direct-pose branch still reaches the nonlocal walker, which resolves relative child sequence IDs and recurses with independent cycle/weight. Selected loop edges use a smooth ramp; selected apex edges have a hard end. Three older raw graphs admit18 parent/child virtual tuples, while actual child evaluation and loaded descriptor contents remain unobserved.

Static checks pass six exact bodies(five local/one external),1,374 PE starts/14 anchors/nine edges/four constants/10 controls; seven owned structural controls pass. Source child masks have48 nonzero entries, which does not prove animation on each bone. Conditional calculations from65 actual parent states produce119 child requests/117 positive weights; they are not native output or pose evidence. Preserve independent weights, source/loaded/executed distinctions and first_map_finished:false. Next investigate the four child animation payloads and their exact retail decoding route.

## Actual server flex filtering inputs (2026-10-29)

CP binds the event track-vector/count/selector through two exact retail bodies and reuses seven CD helpers for lookup-init, flags and raw local indices. CQ's fresh never-attached passive run observes gate1 throughout2,757 accepted samples, with133 loaded event rows and all11 authored track joins. Three head-event rows precede lookup;130 rows are initialized. The initialized four head tracks have the server flag and local44/45/46/51, while the seven eye/facial tracks lack that flag. Only those four server input slots vary in this run. This admits actual gate/track source-state and conditional eligibility; callback execution, causality and client facial evaluation remain separate.

Full replay retains all2,988 samples/231 exclusions/123,436 reads/6,560,799 bytes;15 collector-fixture and12 actual-record controls pass. Name-buffer rereads conservatively include trailing bytes, so their93 race exclusions are not evidence that controller names changed. Owned process/driver close0 with checked settings/modules/pins unchanged. CP/CQ are sealed privately; no Rust/final pose/campaign parity claim. The next selected animation investigation follows the actual head parent sequences' child dependencies rather than interpreting a zero-data parent as a finished pose result.

## Selected callback-time gesture calculation (2026-10-29)

Private CL verifies pre-CALL/stored-float probes and three-deep normal returns on240 authored x86 calls, matching independent native and uninstrumented oracles. CN then records65 genuine selected endline gesture calls/68 remap pairs/65 setter pairs with raw identity, ownership, clock, stack and layer witnesses. Replay passes593 records/18,293 reads/394,154 bytes and20 actual-transcript controls. CM's pre-attach null-scene assumption remains rejected. Owned processes exit0/settings unchanged; actual sources are pinned before launch and checked after cleanup.

CO admits all65 actual duration/progress/remap-argument/output/setter-cycle/access-clock comparisons. Loaded tags are stable across the recorded mapping; a real-arithmetic evaluator differs by at most1.2634e-7 cycle, without claiming exact native FP emulation. Three setup remaps are separately bound to the retained setup caller. Four setter calls have zero weight. All62 subsequent same-event comparisons are seven ticks apart with the pre-call cycle equal to the prior output. This scoped held-value observation does not retrospectively adjudicate every old passive mismatch or establish uninstrumented cadence/performance.

The native boolean return updates AL only; upper EAX bits are not normalized. Regular hooked CALLs return through instrumentation continuations whose bytes were not captured. Preserve rejected verifier assumptions and use ordered exact-site/input/output witnesses rather than inventing a full ABI/trampoline proof. Final ANI/blend/bone/eye/facial/AV evaluation, ordinary campaign completion and Rust parity remain untested. CL/CM/CN/CO are sealed; first_map_finished:false. Next observe CD's actual server flex gate and loaded flags/local indices.

## Loaded gesture tags, duration and server flex filtering (2026-10-29)

Private CK statically binds stored-float probe sites and the processor's reused stack slots with12 PE anchors/four call edges/three corruption controls. It adds no new decompiler body or runtime evidence. Original info/scene identities must survive separately from the stack slots later reused for scene time/duration; instruction-hook semantics remain fixture-unverified.

CF binds retail normalized event progress through two loaded absolute-tag lists: playback percentages select an interval and original percentages supply the mapped cycle, with linear endpoint flags or a normalized-X Catmull-Rom branch. CJ follows an actual captured event vtable pointer into the identity-matching PE, resolving slot0 to finite end-minus-start or zero for the end sentinel -1. The caller stores the duration as float32 before division. The live vtable slot/getter invocation and full native floating-point control remain unobserved.

Fresh CG/CH supplies stronger source-state evidence than CA: hashes of local collector code before launch/after cleanup, choreography/tag rereads and repeated selected source graphs within the native tick bracket. All102 accepted graphs bind direct root and cached male_gestures identity; selected 100-byte animation descriptors agree with owned metadata. Among145 loaded-tag observations, names/percentages agree with the authored arrays, while loop/end linear bits change before/after active layer association. That association is not callback causality; high flag bits remain uninterpreted. Ordinary pose, ANI decoding and blend evaluation remain untested.

CI retains unsuccessful timing hypotheses against142 matched layers. Sampled current scene time, a declared one-tick offset and previous observed time each leave substantial differences. The separate access-time hypothesis has worst absolute error about0.0213 cycle. Native setters statically update the layer access timestamp, but other accessors can also touch it; this correlation does not certify callback timing. No extra time shift is chosen to manufacture agreement.

CD proves retail FLEXANIMATION type10 and conditional server-only track filtering. Its exact name classifier admits four of the11 authored tracks, matching local head input indices44/45/46/51; the other seven do not classify as server-side. The live filter byte/loaded track flags, actual write execution and client facial consumption remain unobserved. Do not infer missing facial animation from unchanged server facial storage. Private roots CD/CF/CG/CH/CI/CJ retain proofs, failed diagnostics and controls; first_map_finished:false, Rust parity untested.

## Overlay, animation-source and facial-input audit (2026-10-29)

Private BX/BY/BZ bind the citizen's primary CBaseAnimatingOverlay/CBaseFlex ancestry, named overlay layout, gesture index/sequence routing, virtual animation lookup and named flex storage. Independent CB verifies 38 unique exact retail bodies across the three roots, preserving the shared-constructor overlap. The source metadata remains distinct from blend evaluation and final bones.

CA's retained passive run is revalidated by CC: 4,190 accepted samples out of 4,512, with every retained raw read replayed. Loaded source checks use checksum/name identity and independently ordered model metadata; 17 selected animation descriptors match all 100 owned bytes. Whole loaded headers and sequence descriptors differ from owned files at explicitly retained offsets. Root loaded48/owned44 is not proof of a converter invocation.

Three head-gesture intervals yield 191 matching event-record/layer-index/owner/sequence observations; two earlier records retain deferred index -2. Matching is not callback causality or nonzero visual contribution. Four named head-input storage slots change; local inputs do not establish final head/face/eye motion. Original CA report equality fails because JSON stringifies integer dictionary keys; CC's explicit JSON-domain comparison passes without changing CA. Single-read choreography time, earlier source graph and absent local code hashes at launch limit stronger claims. Private roots: actor-layer-passive-20261028ca, actor-static-audit-20261029cb, actor-layer-audit-20261029cc and actor-layer-integration-20261029ce. No Rust or ordinary campaign completion claim.

## Retail virtual sequence source witnesses (2026-10-28)

Exact retail bodies and independent PE bytes bind the selected citizen's base-animation header wrapper, virtual group/local-index lookup and cached-header descriptor access. A separate owned-file replay covers the root model and four includes, with1416 candidate entries and one retained duplicate-label decision. This offline replay remains a reference until corroborated by actual loaded state.

Fresh passive BW supplies three raw graphs with all1416 actual group/local pairs matching the candidate pattern. The nine IDs retained in BP agree; eight selected cached descriptors resolve to the expected idle, train-standing/exit, luggage idle/walk/drop, walking and break-room sequences. This run observes actual base402; it does not replay the other animations. ID0's group0/local0 tuple is observed, while its group header remains uncached. An independent direct-root descriptor reads `ragdoll`; BP's early initialization0 does not establish ragdoll playback. Group4 is also uncached, so agreement on tuple structure is not admission of every model/clip identity.

Actual loaded root version48 and owned version44 share checksum/name. No full-byte equivalence or converter execution is asserted. Capture verification replays ordered source reads through the actual collector, checks bracketed graph stability and rejects nine corruptions. One tick-crossing acquisition is excluded from actor-state timing. The screenshot shows the opening title card and supplies no actor-pose comparison.

BU's uncached-root assumption and BV's sorted-content/group-order confusion remain sealed failed diagnostics. BV's empty assertion message bypassed its failure break and produced12 rejected snapshots; none are promoted. BW instead collects content-independent raw data and joins identities offline. A fresh optional Ghidra import timed out; there is no new dossier/extent agreement. All owned runs close normally with checked settings unchanged. Native assets/code/tools remain private; no Rust edits/builds, overlay/flex/root/final-pose parity or ordinary campaign completion. First_map_finished:false.

## Retail LookAt registration and measured base state (2026-10-27)

The selected endline LookAt on an inactive authored channel reaches actual actor registration, not just callback lookup. Exact retail virtual targets and on-demand bodies bind event construction, conditional insertion, processing and player-directed attention-request storage. An instrumented run observes nonzero registration returns, scene-event count 5 -> 6 and 27 nested processing/request updates with raw stored values matching call arguments. Final post-tail state no longer contains the selected scene-event record. This is one observed event, not a universal rule for inactive actors/channels or a final gaze result.

A distinct never-attached control corroborates selected record/request state and captures named base sequence/cycle/playback-rate/24-pose-parameter values. Offset admission comes from retail descriptor construction, the actual citizen's primary base ancestry, and loaded descriptor/child/proxy checks. Pose parameters use a nested datatable. Neither a familiar SDK offset nor an unbound nearby ViewModel initializer was substituted. Passive request coincidence corroborates the instrumented chain; it does not supply callback causality.

Five stable native curve points use packed 10-byte records and default type257. Four values differ by one float step from the retained source journal's rounded byte/255 values; all five match a float32 reciprocal product. Keep that verified arithmetic match distinct from a directly observed restore operation. Native sequence numbers likewise remain separate from resolved included-model clip identity, overlay/flex/root motion and final bone/eye pose.

BR adds a separate exact static restore binding: the caller passes the event curve to a helper that zero-extends each compact value byte, converts it to float32 and multiplies by the float32 reciprocal of255. Its packed value/time/zero-flag stores agree with the passive representation. This statically explains all five values while leaving actual restore invocation and interpolation fidelity untraced. The first nearby constant-reference candidate handles distinct vectors/count widths and is explicitly rejected for this event ramp.

BN/BO/BP/BQ/BR are closed private evidence inventories. The Ghidra comparison agrees on six selected bodies' bytes and instruction starts/mnemonics; four pseudocode texts differ from pass14 and remain unpromoted. Rejected drafts stay retained. No Rust edits/builds or ordinary campaign completion claim; first_map_finished:false.

## File-backed opening events and authoring-flag boundary (2026-10-27)

Private BJ validates a bounded rotating file recorder beyond the old message cap, including complete raw binary ranges, call pairs, native deterministic fixture results and explicit finish witnesses. Binary storage improves this fixture's median cost roughly eightfold; no native HL2 overhead or solver optimization follows. BK's actual adapted observer passes the deterministic scope/generation harness before loading.

The guarded native fresh-map interval retains every authored type/start/end tuple for the 39-event G-Man opening and 11-event train endline, without tuple ambiguity. One endline LookAt is on an authored inactive channel but still reaches callback entry and actor lookup. The catalogue's actor/channel/event combined enabled field describes authoring metadata; this observation rejects treating it as sufficient evidence of callback absence. It does not establish actual LookAt application or a universal rule for inactive records.

BM supplies a fresh never-attached VM_READ control with raw clocks, controller identity and scene flags. Three native milestones fit its playing-transition brackets. Endline OnCompletion is observed at scene4.499999 with playing still1; the control remains playing at the same scene time and clears it later. Keep output completion, playback state and eventual ownership cleanup distinct. BK ends during that tail. BL's earlier passive guard failure stays rejected. Full audiovisual/animation/camera behavior and Rust parity remain open; first_map_finished:false.

## Native scene AV windows and motion-controller phases (2026-10-26)

Private BF retains a controlled normal-input train-to-storage route, three PID-specific audio segments and a native demo. No forced scene inputs, teleport or synthetic actor setup drove progression. The accepted fresh opening window binds G-Man OnStart/Trigger1/Trigger2/Completion and passenger endline OnStart. Later capped captures retain finite scene/event/output groups, including security03 Trigger3 and Completion, but do not establish a continuous scene timeline. REA6.8's cumulative Frida message cap is fixed at16MiB; both attempts hit it and the approach stopped. Raw failures and the pre-load observer-generation fix remain retained.

BH's exact table/controller binding shows held grab uses the instantaneous setter for its nonnull linear/null angular call: active linear is written and pending linear cleared. Separate pending-setter and gravity-consumer paths remain distinct. Conditional controller-to-integration flow is static evidence, not actual runtime order, full solver recovery or a performance benchmark. The new 73-file BH seal supplements unchanged historical roots. BF/BE/BI are inventoried, not sealed. Private checkpoint: research-followup-continuation-20261026bi.md. First_map_finished:false; full audiovisual/animation/camera/effects/transfer and Rust parity remain open.

## Pending-vector consumer and scheduler construction (2026-10-26)

Private BC binds an exact consumer through the environment stepping interface, scheduler constructor and default event callback. The 149-byte/27-instruction body adds pending angular/linear terms to the corresponding base terms, then clears six pending words. Four sums use x87 and two use SSE; floating-point control state, exceptional values and full getter equivalence remain unproved. Thirteen new exact baseline/original bodies, two reused exact bodies and 15 rooted byte graphs retain private provenance. The rooted graphs cover 5300 bytes/1575 starts under call-return assumptions; they are not complete indexed function extents.

Closeout independently checks the two reused bodies against immutable pass14 BLOBs, 23 selected constructor/dispatch byte anchors, and the saved REA 6.8/Ghidra dossier's range, starts/mnemonics and pseudocode. This establishes a constructor/default-path static binding, not a measured queue entry or invocation. Additional incoming consumer sites remain metadata-only in this root. Later controller dispatch therefore does not establish that newly produced increments must wait for the next scheduler event. That held-prop application phase is the next concrete feature question.

BC is sealed at 73 files and separately supplements the unchanged 27-root/5411-occurrence historical navigator. The tooling-validation root remains inventoried, not sealed. The restarted built-in connection reports aligned package/server 6.8.0, rea-6.8.0 path, 229 tools and skill 49; future inline full dossiers require `detail:"complete"`. Existing separate Ghidra/Frida fixture tests were reviewed, not repeated. No native game launch/attach, Rust changes or parity test occurred. AY/AU/AX caveats and the original first-map gaps remain; first_map_finished:false. Verify with `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-force-consumer-20261026bc/verify_seal.py`; private checkpoint: work/publishing/research-followup-continuation-20261026bd.md.

## Actual glass lookup and corrected interception scope (2026-10-24)

Private AX retains five corrected instrumented contact chains. The actual glass table, effective scale 1, lookup inputs, native selection index 0 and computed damage 0 are raw-bound; health stays 15. Inputs 334.4362, 143.1501, 594.3675, 4.9655 and 0.3967 match reconstruction and remain below 625. This binds the observed zero-result path for these contacts, not all impact behavior or an uninstrumented campaign. Native stack-slot reuse is separately byte-bound; the first verifier's assumption that the entry event-pointer slot stayed unchanged was rejected and preserved.

AW's x86 controls demonstrate saved-register corruption with an interior call listener and preservation with the documented function probe. AY audits 18 selected roots/five loaded scripts and finds four affected sites in AF/AR/X. Raw captures remain with a stronger caveat than timing perturbation. AU's failed diagnostic/dump is retained and rejected for damage validation. BA separately corroborates per-line reset versus cumulative same-line additions with corrected probes; no fixed wait units or button-phase guarantee follows.

AZ binds the normal velocity getter to base plus pending vectors and matches 18 recorded post vectors. The implicit getter is a separate method. BB joins five actual return addresses to PostCollision dispatch and its packet/entity layout. The game-data accessor's exact pass14 body is absent; four verified raw bytes remain separate from indexed decompilation. PreCollision invocation, complete serialization/lifetime, solver/ABI and Rust parity are unproven.

All native material remains private. Nine new seals retain 1370 file occurrences; the combined 27-root navigator checks 5411 occurrences/36 exact dependencies/19 query cases. AT's table-name wording erratum and AX's overwritten original full guard snapshot are explicit. Owned games/instrumentation are closed and checked settings unchanged. Original 16 gaps/four missing scene-index entries and first_map_finished:false remain. Current checkpoint: work/publishing/research-followup-continuation-20261024bb.md.

## Missing-entry raw-flow supplements and aligned-release limits (2026-10-23)

Private AO/AP retain distinct byte-flow supplements for the four known missing first-map entry addresses. The exact StopSchedule datamap target has a rooted196-byte graph corroborating the never-started guard, current actor reacquisition and grab-all loop. InputDisable is an8-byte direct forwarding/ret4 wrapper. BlendComplete's225-byte graph promotes the next mode, resets both clocks/current queued field and supplies null/context to the cancellation helper, with no direct queued-next store. SpeakerThink's364-byte graph resolves two deadline/owner pairs, waits via the greater deadline plus an unexpanded interface return, and continues scheduling/hold updates without testing response-dispatch success. All names, field offsets, target stores and bytes remain source-bound. Calls are unexpanded/assumed returning; no typed ABI, indexed body recovery, live callback/timing or full gap closure follows.

AN's330s timeout and subsequent no-procedure-entry result are sealed, without a third retry. AL's aligned held-pose gates still yield two health15 throws;517 samples retain release, thrown-flag change and rebound/drop, but no native impact result/cause. A masked summary hid south-button1024; the full raw field corrects the interpretation. The AM contextual sentence is corrected privately without editing its seal. AS binds selected physics accessors to stored object/core fields; mass slot74 reads core1c and inverse-mass slot78 reads core3c, independently of the older core40 coefficient. Sealed AR then observes one aligned force/torque application and four actual collision callbacks/computed damage0 results, with health15 unchanged. Fields/event packets are retained; a full equation or isolated cause is not proved. Hooks unloaded/detached and owned game closed/settings unchanged. All evidence remains private; no Rust changes/parity claim. Current checkpoint: research-followup-continuation-20261023ar.md.

## Fresh storage rejection, model instances and command nodes (2026-10-23)

Sealed private AI retains actual support and attached-crate identities through two normal frontal throws; health15 persists and the approach stops with no crossing attempt. AJ observes `barney` and `barneyroom_door_cop_1` matching their conditional model choices, with raw retail RTTI corroboration. Seven other literal candidate names are not observed at this late point. Neither scene actor bindings nor class-wide model defaults follow; G08 remains open.

AM expands exact engine entry0x10280bf0 from the existing parser call edge. Its 215-byte body stores the passed scalar, command offset and length+1 in a node, then selects between two unexpanded insertion helpers using byte+2048 and signed scalar<=current+2034. Capacity/copy/allocation helpers and execution order/clock units remain unexpanded. The excluded trailing padding CC and rejected collector are preserved. AI/AJ/AM seals retain 538/9/15 files respectively; no Rust changes/parity evidence. Current continuing milestone: private research-command-buffer-progress-20261023af.md.

## Active buffer and single-line delivery evidence (2026-10-23)

Private AF binds the observed parser return to exact engine caller 0x10190d40 and its buffer immediate. Nineteen entry/leave pairs and eight interior wait-site records show flag/default 1, separate-line accumulator reset and cumulative additions within one semicolon line. The instrumented control then shows server input phases; it is not a general scheduling-unit proof. Actual hook-prefix reads were not separately retained, so prefix equality is source/ready-attested rather than a complete raw preflight transcript.

Fresh never-attached-by-this-task AG observes jump/duck/release in all three controls. First-observed delays vary across identical counts (nine/five server ticks for wait12; three for wait6), with conservative acquisition bounds. AF/AG seals pass 99/93 files; each game closed with checked settings unchanged. Earlier lifecycle/ledger failures remain private. AI subsequently stopped after two ineffective throws and is preserved above; no new exit or first-map completion claim. No Rust changes/builds/parity evidence.

## Native input acknowledgement and raw wait anchor (2026-10-23)

Fresh private AC distinguishes separate-subprocess latency from requested 50 ms timing: first observed 25 ticks/0.375 game seconds, acquisition bounds 0.360..0.480. Two batches containing wait 4/wait 12 emit ordered markers but show no sampled server button phases. Acquisition gaps around submission remain below 17 ms; shorter transients and actual command-source routing are unresolved. The batching approach stops after two failures. AC seals 94 files/593 samples/5488 reads/five native captures; no Frida by this task, campaign replay or Rust changes.

AD follows the exact engine image's raw NUL-terminated wait reference to 0x102805b0 and one necessary comparison helper 0x10274d00. Full module/hash/address/baseline/original bindings and PE/dumpbin/REA checks cover 514 body bytes/216 instruction starts, excluding the helper's three-byte gap. It establishes conditional static wait handling through byte +0x2049 and additive scalar dataflow, not the active buffer flag, branch taken by AC, native timing units or a guarantee. The old literal-only text search remains a bounded non-result. AD seals 25 files; REA session closed. Fresh native process closed/settings unchanged. Current private handoff: research-input-ack-continuation-20261023ac.md. Original scene gaps, ordinary completion and Rust parity remain open.

## Interrupted input-harness preparation (2026-10-23)

Frozen native-exit navigator revalidation passes five roots/1868 files/22 query cases without changing original gaps. New private AB prepares button/tick tests. Owner-requested shutdown occurred during the natural introduction, before trials. No wait result/new exact body was obtained. AB is incomplete/unsealed; owned PID70548 closed with checked installed settings unchanged. Stop-related errors retained. Private continuation: research-input-ack-continuation-20261023ab.md. Timing, campaign completion and Rust parity remain untested.

## Native storage, window and authored transfer (2026-10-23)

The owner explicitly lifted the offline restriction. New private W/X/Y lanes preserve exact retail identities and failures outside Git. W binds the already selected VPhysics table slot through existing construction witnesses and three exact bodies, with at most two necessary helpers. Raw x87 return flow supports an arrival scalar despite void bridge prototypes; conversion/vector/solver helpers remain unexpanded.

X binds actual loaded window/profile and crate/controller/physics generations. Its sampled native trace checks 3197 main events/1543 pairs, 297 callback/Shadow groups and 293 double-error reset groups. Three throws retain detach/drop before application; particular collisions10/75 produce health 15->5->-70 and Break/Die/removal. Input-led window passage and the live player exit callback/output precede separately observed d1_trainstation_02 arrival. The 51 earlier door-pointer touches never reached the gate. 21 exact identities include two newly exported application bodies; counts overlap older evidence and must not be added as distinct global coverage.

Fresh non-Frida Y/Z corroborate carry/window removal but fail crossing/placement; both close with failures retained. Z's actual phase timing and initial lateral clearance do not isolate the intended timing change. Separate AA reuses six exact bodies and frozen X reads to validate 12 mass-related coefficient call intervals and rotational-damping 0->10->0 fields, without new execution or a typed getter/units/complete-law claim.

The private five-root navigator checks 1868 files/27 distinct body dependencies/33 per-root occurrences and 22 query cases. firstmap-runtime-exit-audit-20261023w.json preserves the original 16 gap statuses, adding bounded G12/G14 notes. Separate exact-engine metadata preparation binds 13824 completed exports but finds no candidate in two wait-text queries; no body is retrieved and no retail support/absence claim follows. All native material stays private . Full audiovisual/solver/timing/transfer fidelity, ordinary unassisted campaign and Rust parity remain open.

## Pickup/dispatch handoff receipt (2026-10-22)

Private research-pickup-dispatch-continuation-20261022j.md and next-research-prompt-20261022j.txt retain all13 sealed roots, provenance, failures, original native state/gaps, query commands and bounded next work. research-pickup-dispatch-closeout-20261022j.json records final publication/remote/tree/index/quota and artifact hashes after push. Historical D..H66/69/startup gaps and I remain separate from J..V57/63 inventory. No new native or Rust parity evidence was produced.

## Sealed callback writer and finite private navigator (2026-10-22)

V scene-grab-error-writer-20261022v uses the known pickup factory, raw constructor vptr and RTTI/slot0 to bind one new exact callback, plus four reused exact bodies. Its117 byte records include106 callback-window and11 rejected-preview records; only complete cited sites support claims. Two finite navigation operations/six pointer spans/21 externals and the retained RTTI-length verifier failure are checked; no solver helper or exact constructor body was added.

Private research-pickup-dispatch-index-20261022j.json and pickup_dispatch_query.py cover J..V:13 roots/57 distinct bodies/63 per-root identity occurrences/64 source paths/five navigation-only occurrences. Independent verification checks immutable DB identities, closed manifest sets, reused-source binding and paged/filter queries. Older D..H66/69/five missing startup identities and separate I evidence remain unchanged. No new missing exact lookup was resolved by nearby substitution.

## Sealed use-target and accumulated-error supplement (2026-10-22)

T scene-player-use-target-20261022t binds retail player slots658/65c to10121b90/102024f0, four local plus three reused exact bodies,1123 bounded records,21 externals and exactly two helper bodies. The rejected float32 cone decode is retained; its raw qword load establishes binary64 threshold0.8. Selected reach/caps/trace/ranking/occlusion are checked; trace backend and actual map selection are not expanded/tested.

U scene-grab-error-20261022u retains one new exact10416d80/two reused callers,94 bounded records/six constants/four edges/18 externals, with no extra helper expansion. Normal evaluation resets the accumulator, permitting a later zero result without motion. Missing physics returns sentinel9999 after delegated detach; a positive-time invalid handle reaches an unguarded low-address flags read, so no safe fallback is claimed. T/U closed-set counts32/21 and21/18; actual interleaving, units, carry and Rust parity untested.

## Sealed scale descriptors and grab update supplement (2026-10-22)

R scene-crate-scale-fields-20261022r binds24 class descriptors/two scale KEY fields/five authored crate spellings with ten retained exact bodies(seven selected/three navigation-only),two reused bodies,1004 bounded byte records and17 external hashes. Selected ASCII folding supports the spelling bridge; alternate locale internals and numeric grammar are not expanded. Earlier Q negative output remains unchanged.

S scene-grab-update-20261022s retains two new exact bodies/one reused caller,806 records/nine constants/eight false-result branches/five direct edges/16 externals. Pickup Use ignores UpdateObject's result. Target helper stores requests, re-resolves attachment and wakes physics or conditionally delegates detach; UpdateObject returns true after it. This is static control/data evidence, not actual carry/release/motion. Private roots are sealed53/17 and24/16; no native/Rust parity claim.

## Sealed input bridge, frame caller and owned PHY supplement (2026-10-22)

Private N scene-use-input-20261022n checks two local bodies plus a reused initializer,528 records/four metadata stores/13 externals. O scene-held-use-frame-20261022o checks four exact bodies/208 records/22 externals and binds the guarded natural held-use caller. P scene-crate-authored-physics-20261022p checks two selected PHY CRC/SHA members,two MDL header ranges,14 property byte spans,one full-tail and one prefix ordered comparison; whole carrier hash unavailable. Its damaged suffix differs between the strict helper and SourcePP, with all raw bytes/failure retained.

Q scene-crate-physics-spawn-20261022q checks three exact identities(two local/one externally reused),414 records/15 externals, tying the class spawn/create dispatch to existing SI-07 scale/override evidence. Key-field mapping remains separately investigated. Each source/body/member has bounded provenance; no current native physics/input/damage/exit or Rust parity is established. Earlier frozen artifacts/navigators and original scene gaps remain unchanged.

## Sealed prop list, damage dispatch and logical use research (2026-10-22)

Private K/L/M supplements independently bind the prop's singleton physics-list target, queue-to-damage forwarding/phase guards and logical-use-press clearing. K checks one exact body/25 bounded records/21 externals; L16 bodies/1428 records/41 externals, including six fresh and ten reused frozen bodies; M four retained exact bodies/264 records/18 externals, with two navigation-only bodies excluded from semantic claims. Historical six-button descriptor reconstruction labels pressed/released offsets without observing current input.

The two unrelated handle-only candidates in M remain retained and that approach stopped; exact diagnostic/vtable/call evidence binds the selected methods. A verifier codec typo and worker construction failures remain explicit. Earlier roots and the five-root navigator stay frozen. Actual dynamic physics, native damage/output execution, key/tick timing, window break/exit and Rust parity remain untested; original authored gaps preserved.

## Sealed AttachEntity saved-state supplement (2026-10-22)

The private scene-crate-attach-20261022j supplement checks two full-identity baseline/original bodies,646 byte-matched records and13 external identities. It resolves selected saved-mass/damping capture and temporary setter order, ordinary caller false flags, and numeric index correspondence with the earlier sealed detach lane. Actual values/dynamic physics/list stability remain unobserved. One retained body repeats earlier Init evidence; the Attach body is newly reviewed. Earlier frozen roots and their five-root navigator are unchanged.

The owner requested their running game remain undisturbed. This continuation is offline; no native execution, Rust implementation, first-map completion or parity claim follows. The existing private window-exit handoff remains the predecessor, with a newer continuation to be left at this run's closeout.

## Final offline storage-window continuation (2026-10-22)

Private `scene-crate-detach-20261022i` adds three exact identities outside the earlier five-root navigator: the detach helper and its two selected velocity helpers. Its seal passes20 retained files/12 external bindings/370 byte-matched records, including duplicate/padding/truncated-window records explicitly bounded in the guide. Saved-mass/damping setter requests precede the velocity branch and the parent's later mass query; false-clear can request a clamp. No actual restored state, physical units or native result is observed. The original five roots remain frozen and their66-body/69-occurrence navigator unchanged.

Newest private handoff `work/publishing/research-window-exit-offline-continuation-20261022d.md` contains provenance, six-root inventory, exact read-only commands, rejected drafts and a later idle-session observation plan. `next-research-prompt-20261022d.txt` and the companion closeout receipt provide the lean entry/publication state. The owner requested the running game remain undisturbed; zero native games were started this run. Retain the original16 authored gaps/four missing scene procedures/16h correction. First-map completion, live window interaction/exit and Rust parity remain untested.

## Sealed held-throw and window-impact bridge (2026-10-22)

Private `scene-crate-throw-20261022g` passes54 retained files/13 external identities,13 exact bodies/914 instruction records; `scene-window-impact-20261022h` passes25 files/nine identities,five bodies/463 records. The first binds Use/Shutdown/drop/application ordering and scalar/default sources without observing live settings or motion. The second binds the window collision virtual, default wrapper, callback forwarding and selected glass table bytes/lookup without executing collision damage or breaking glass. The owner's game remained undisturbed.

Private `work/publishing/research-window-exit-index-20261022d.json` and `window_exit_query.py` provide paged metadata over five sealed roots:66 distinct exact bodies,69 retained occurrences and five missing exact startup procedures retained raw-only. Missing stubs and navigation-only bodies do not close the original authored gaps or establish complete semantic coverage. An initial navigator undercounted mixed manifest formats/nested paths; that result is rejected and retained, and the corrected audit independently requires each root's10/23/18/13/5 body occurrences. First-map completion and Rust parity remain false/untested.

## Offline breakable and crate-use supplements (2026-10-22)

`scene-window-route-20261022e` is sealed at116 retained files/26 bindings:23 exact bodies,2,569 checked instruction records,13 selected metadata stores and fresh ordered owned-propdata parsing/source identities. It binds CBreakable's damage/health/output paths and the retail propdata24 -> Glass.Window mapping. Authored health17 and profile health15 remain separate evidence; the reviewed successful parser path predicts15 conditionally, without measuring live health or breaking a window. The rejected CRLF-normalizing verifier draft and missing exact startup stub0x10008400 remain retained.

`scene-crate-use-20261022f` is sealed at76 files/14 bindings:18 exact bodies/1,093 instruction records, five authored crate records and pickup edges. Raw reason/output branches match SDK after resolving omitted implicit output pointers; the suspected discrepancy is rejected. The +use reason2 route reaches OnPhysGunPickup/OnPlayerPickup, before full attachment. Secondary callback identity, eligibility branches and authored flags remain bounded static findings; actual pickup/carry/throw, native units and exit are untested. Missing startup stub0x1000d4f0 remains raw-only. Current continuation is offline under the owner's instruction to leave their running game undisturbed.

## Retail exit metadata binding (2026-10-22)

Private `scene-exit-registration-20261022d` closes the prior static class/callback naming gap with CChangeLevel RTTI, datamap, factory chain and named TouchChangeLevel registration. Ten exact baseline/original bodies and503 machine instruction records pass independent checks;53 retained files/seven external bindings are sealed. Spawn callback assignment, map/landmark array metadata, OnChangeLevel member and one ordinary Activate latch-reset path are retained. Registration stub0x1000f4d0 has no exact pass14 procedure and stays raw-only, without a neighboring substitute. No live trigger or exit execution is established. The owner requested an existing running game remain undisturbed; current window/crate continuation is offline only.

## Bounded exit-function preparation (2026-10-22)

Separately sealed private `scene-exit-plan-20261022c` retains two additional exact path/hash/address/baseline/original bodies and 280 checked PE instruction records. A specific diagnostic selects a touch candidate and its direct change-level gate callee; SDK-correlated names are separate from the still-unbound retail class/live trigger. The selected gate latches before later rejection branches and uses a different output member from scene OnStart. The supplement also binds 27 original-BSP entities, 47 ordered output edges preserving duplicates and five submodels. Thirteen files/eight external identities pass verify_seal.py. This prepares the next input-led crate/window/exit experiment; no game was launched and first-map exit/Rust parity remain untested.

## Sealed SECTION, loop and storage supplement (2026-10-22)

Private `../../work/hl2-decompiled/scene-section-route-20261022b` is sealed at 1,504 files/52 bindings. README.md and CLAUDE-START-HERE.md explain the evidence; query.py provides paged summary/resumes/starts/eta views. Acceptance checks 23 core plus eight distinct ETA baseline/original bodies and 1,310 instruction records. Selected V5 observation has 677 contiguous emitted events, 157 complete call pairs and five fresh-generation scoped OnStart outputs. Three automatic SECTION resumes are verified under PauseThink after successful completion checks. A separate fresh native VM_READ control retains 14,003 samples and all three pause/recovery windows. Its first watch also retains seven intro01b clock rewinds with unchanged controller generation/choreography pointer and playing state.

Normal input reaches storage, climbs and dismounts the authored ladder; security04 starts naturally. This is controlled native research with developer aiming/input settings, not a complete unassisted campaign playthrough. Dense V3 seq1376..1673 remains missing; copied frida_attached:false snapshot metadata is not attestation. The Barney ETA supplement is static only: runtime values/full ABI untested. Window escape, map exit, audiovisual/event replay fidelity, timing fidelity and Rust parity remain untested; first_map_finished:false. The original16 gaps/four missing procedures/16h closure correction remain authoritative. Next private checkpoint: `../../work/publishing/research-section-storage-continuation-20261022b.md`.

## Doorway SECTION and callback supplement (2026-10-22)

Private ../../work/hl2-decompiled/scene-section-route-20261022b retains23 exact path/hash/address/baseline/original bodies, PE/RTTI callback bindings and a genuine room route through security_01/02/03. Independent byte checks pass1,183 closed call pairs and12 fresh-generation scoped outputs across two declared windows. Native automatic resume is retained for the later intro SECTION and security03; seq1376..1673 is missing between windows and remains unpromoted. A post-reveal capture shows Barney's face, not complete audiovisual validation. The fresh control replay stopped at a measured queue brush candidate and is being corrected from authored geometry. The lane is unsealed and ongoing; first-map completion, fresh uninstrumented room comparison and Rust parity are not certified. Canonical16 gaps and missing exact procedures remain intact.

## Natural customs, pen and introduction supplement (2026-10-22)

Private ../../work/hl2-decompiled/scene-customs-route-20261022/CLAUDE-START-HERE.md joins25 observed choreography controllers to the sealed authored base.168 requests/166 accepted nested starts,2183 events/1005 pairs,164 original-BSP caller joins and raw controller/actor generations pass acceptance. A genuine route spawned Barney and reached security_intro_01/01b. Three stale-slot actor reads and three unscoped output records remain explicitly unpromoted;later binding never repairs an earlier timestamp. Selected pen inputs show a valid player activator with a null caller after the initial*49 trigger request. Full event-queue mechanics,scene playback and Rust parity remain untested. Raw/seal acceptance passes461 files/33 bindings;game closed and checked installed identities unchanged. Latest handoff: ../../work/publishing/research-customs-pen-continuation-20261022.md. Stay on the first map and preserve16 gaps.

## Measured first-map grate crossing (2026-10-22)

Private ../../work/hl2-decompiled/scene-doorway-route-20261022/README.md resolves the retained side boundary to world brush2040 and records a fresh no-Frida moveright/jump crossing. One exact server.dll baseline/original metadata initializer and six live/PE input-field bindings support617 raw motion samples across eight captures, preserving the rejected direct-button path. Both native collision bounds and brush planes independently decode from retained bytes. Verification/seal pass99 private files/seven external bindings. Full train-exit route, scene playback, first-map completion and Rust parity remain untested; customs/security research continues separately. Reviewed shared documentation is committed; raw research remains private.

## Player walking and genuine passenger trigger (2026-10-21)

Private ../../work/hl2-decompiled/scene-player-route-20261021/README.md establishes timed-console walking and a new native first-map start: trigger_lcs_trainride_sit -> lcs_trainride_sit_respond at114.180,policy0,actual player activator,genuine citizen_train_2/male_07,CheckActors1 and accepted playing state. Exact six-body baseline/original provenance,relocated entry checks,raw actor/player generations and512 events/253 call pairs remain retained. A fresh never-Frida-attached process corroborates walking and the same scene playing. Incoming player activator differs from scene OnStart's self/self/0 output identity. Trigger dispatch itself,full playback and Rust parity remain untested. Both games closed;checked installed identities unchanged. Train exit remains blocked/uncompleted. Latest handoff ../../work/publishing/research-player-route-continuation-20261021.md;stay on the first map and preserve16 gaps.

## First-map completion check and natural starts (2026-10-20)

Private research records eleven passing retained first-map checks plus genuine intro and arrival scene-start observations. Original relay callers request the G-Man policy0 scene and citizen_train_1 policy1 endline;actual actor/model lookups,acceptance,OnStart and playing state are retained with exact six-body provenance. A fresh process without Frida corroborates G-Man playback and subsequent cleared state. Controller serials,relay queue dispatch,ordinary full traversal and Rust parity are not established. The first map is not finished beyond its bounded authored-data handoff;owner requires remaining first-map work before second-map promotion. The original16 gaps and closure erratum remain intact. Latest handoff retained.

## Controlled scene-start observation (2026-10-20)

Private research connects a bounded static CheckActors trace to actual instrumented HL2 execution. Policy1 waited for an existing speech-containing scene;201 rejected checks over3.015game seconds became acceptance after owner cancellation, with OnStart and cleared pending state. Duplicate pending Start was ignored; policy0 accepted concurrently and skipped the speech-scene query. A separate fresh process without Frida corroborated output order. Six exact server.dll baseline/original bodies and independent PE/dumpbin checks retain provenance. The static graph is deliberately depth0/truncated, not complete interprocedural recovery. The literal Barney actor is a seeded citizen with gesture warnings; ordinary campaign, audibility, general ABI and Rust parity are not tested. Rejected captures and two raced optional clock samples remain private and unpromoted. Latest bounded handoff retained.

## Campaign-order NPC scenes (2026-10-16)

First-map consolidated research entry: one controller query now joins ordered data,actor candidates,events,resource closure and native-contract pointers for all66 controllers. The sealed animation,arrival and response lanes retain conditional/empty cases and current verifiers. This is a static handoff with an explicit gap ledger;ordinary/native/Rust campaign playback is not certified.


2026-10-18 continuation: private16j scene-scheduler, actor-eligibility and intro-camera contracts refine the first-map handoff; their parent verification reruns pass. DESIGN records actionable scheduler/dependency, actbusy release/acquisition and camera-input distinctions. First-map model-dependency finalization and response-context research continue separately. Keep the16h closure correction in STATUS/validation: unchanged original hashes do not erase the preserved11-file addition or restore the original child closed-set seal.


Owner direction: detailed research starts at `d1_trainstation_01` and advances to the campaign end, letting Claude implement alongside completed handoffs. Read DESIGN's campaign scene section, then private research notes. Canonical guide-v3 contains every inspected map's authored controllers/I/O/actor candidates, while first-map/dossier.json adds full first-map event timelines and progression dependencies. The private lanes retain exact module/hash/address/baseline/original bodies, PE witnesses, missing/rejected evidence and independent audits. All-map metadata is a roadmap; later maps are not yet behavioral handoffs. Runtime, ABI, campaign and Rust parity remain **not tested** by this research pass. The expected native `d2_coast_02` gap is excluded; the owner confirms progression 01 -> 03 and a native console-load error.

## Parallel REA reverse-engineering (from 2026-10-08)

The owner runs Codex agents in parallel that reverse-engineer the owned Half-Life 2 installation with [REA](https://github.com/morluto/rea). Their results go to the private `work/hl2-decompiled` workspace (for example `coverage-pass-20261008-15`), never into this checkout. Before starting a feature, check that workspace for new REA or coverage output on it and read its README. Other agents' folders are read-only for a session; each session records its own findings in `work/hl2-decompiled/<topic>-<date>/README.md`. The research order is unchanged: official SDK 2013 first, then retail evidence (pass14 index, REA output), then native comparisons. REA output is evidence, not automatic parity; distinguish inferred names/signatures from verified retail behavior as for the pass14 index.

## Third-party reference: LuckerParty specs (2026-10-08, queued)

[r0pi0x/LuckerParty](https://github.com/r0pi0x/LuckerParty) is a Counter-Strike: Source rewrite on Bevy 0.19.1 and avian3d, dual MIT/Apache-2.0, first pushed 2026-10-08. Reviewed at 507aba2 in a private clone (`work/references/luckerparty`, outside this checkout). Its `specs/` folder holds 30 behavior specs, all marked "draft". Each says it was written from the public Source SDK 2013 only (fall damage from server measurements). Its spec workflow also allows reading decompiled or leaked code, so this project treats the specs as **unverified secondary pointers**: every fact used here must be confirmed in our own SDK clone (b8cfb12), the pass14 retail index or native HDR captures, and cited to that evidence. No LuckerParty code is imported. Adapting a small piece (for example a WGSL shader) requires its MIT copyright notice and a MODLOG note.

Compared with this project:
- **Behind ours or equal:** sound distance gain (their curve is an unverified inverse-distance hypothesis; ours is the retail `GetDistGainFromSoundLevel`), soundscapes (same SDK rules as our 12d notes), movement, entity I/O, triggers, doors, brush overlays, LightmappedGeneric envmaps/self-illumination, HDR tone mapping.
- **Useful reading guides for remaining renderer work (owner item 5):**
  - `specs/cs_source/shaders.md` "Bumped lightmaps": bump basis vectors, the four-page order per style, weighting (LightmappedGeneric squares the clamped dot), upload encoding of bump pages and the 1-texel page borders (RenderDoc-observed in CS:S LDR). For Kleiner's rocky brick. Confirm in SDK lightmappedgeneric/vrad code and against native HDR (`mat_hdr_level 2`); their LDR notes may not transfer.
  - `specs/cs_source/ropes.md`: move_rope/keyframe_rope node counts by Type, 50 Hz Verlet with 3 constraint sweeps, settle pre-simulation, slack rule, Catmull-Rom subdivision, camera-facing strip and minimum pixel width. Their native CS:S measurement fit gravity 800 better than the SDK's 1500; measure HL2 cables against native before choosing.
  - `specs/cs_source/sprites_dust.md`: env_sprite size/orientation from `$spriteorientation`, render modes 3/5/9, glow occlusion and distance fade, renderamt applied more than once in glow modes; func_dustmotes. For the plaza gate's green light sprite and the small screen's glow.
  - `specs/cs_source/water.md`, `shadows_sky.md`: DX9 water passes and fog, render-to-texture shadows and shadow_control. Needed for later maps.
  - `specs/cs_source/overlays_decals.md`: overlay face lists include displacement faces built from listed sides (owner item 3); its decal-on-displacement question is open there too.
- **Not covered:** detail props (item 2), displacement overlay projection details, NPCs/choreography.

Order: after soundscapes (12d), when each renderer item starts, read the matching spec first, then verify in the SDK, record the verdict in the item's private README and DESIGN step, and compare with native HDR.

## Latest private checkpoint: pass14

The exact-byte retrieval index audits13 immutable source datasets:126inventory identities,42modules with exports,133,473distinct observed addresses with some pseudocode,133,556export variants,51,823candidate/control rows,268,939recorded calls and94,824string records. Saved122,721entries and10,752temporary discovery entries remain separate. Sixteen original errors/recoveries and39failed variants are preserved. Reviewed names/types, Rust implementation and native verification tables remain empty. All native code, binaries, tools and databases stay outside this repository.

Callback discovery adds8,992bodies and bounded disassembly62; rollback checks pass for all2,462disassembly targets. All2,333data units match private PE bytes, including2,074relocation words. Forty-four words reach unowned executable destinations behind indirect jumps. Ten known-function switch controls and34nearby-entry controls add variants on existing entries; one server control records76decompiler instruction addresses outside its listing body. Only one of46orphan dispatcher/seed cases matches a recovered switch relationship. Listing gaps, decompiler coverage and function identity are separate measures.

Sixteen x87 contexts form15matching normalized instruction shapes and one distinct FileSystem_Stdio/SSE case. The VPhysics double-width input pilot fails; original metadata and earlier recovery bytes remain intact. No corrected ABI was adopted. The callback C-only gamedb navigator indexes8,945/8,992bodies, with47omissions/48range mismatches; the62-body navigator has none. Mixed-file indexing produced929false rows and an incomplete-copy index was rejected. Exact path/hash/address/source/variant retrieval is authoritative and rejects ambiguous or existing outputs.

Full decompilation, runtime scope and native behavior remain unverified. Next trace raw branches, table bounds/words and shared tails for unresolved dispatchers, then review x87 helper storage and loader/middleware/tool/variant scope. Gestures remain queued. The private pass14 README and newest publishing/continuation.md contain precise commands/hashes. Frozen ledger scripts must be changed in a new version/class.

The requested references are [universal-modder](https://github.com/rehan-remade/universal-modder), [iw4L](https://github.com/vladtrc/iw4L), and [2010-rust-rewrite-mashup](https://github.com/chasmlol/2010-rust-rewrite-mashup). Their local checkouts informed the discovery/backups workflow, owned-asset loading, shared world representation and simulation/renderer boundaries. No crossover runtime was integrated.

| Reference | Checked-out commit |
| --- | --- |
| universal-modder | `15d6f9d5fbd32de9b1884f29ddec3be9133bd912` |
| iw4L | `bfe3c2aa700c06285c12c7cd659e3a5f42468f12` |
| 2010-rust-rewrite-mashup | `f608f85e407ff1b7689d54a9aafdd16e95711ac4` |

The asset readers use Valve's published [BSP](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/public/bspfile.h), [VTF](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/public/vtf/vtf.h) and [studio model](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/public/studio.h) definitions. Geometry decoding uses vmdl 0.2 with a Source-specific adapter; compressed animation decoding is implemented separately. Coordinates are Z-up, with Source yaw about Z.

Movement behavior was checked against [gamemovement.cpp](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/shared/gamemovement.cpp) and [hl_gamemovement.cpp](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/shared/hl2/hl_gamemovement.cpp). Door and logic rules use the published server definitions. Pistol/crowbar timing uses installed weapon scripts, skill settings and the published [pistol implementation](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/server/hl2/weapon_pistol.cpp) and [crowbar definitions](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/server/hl2/weapon_crowbar.h), with selected retail binary checks below. Published SDK behavior is a reference, not proof of equivalence to this retail build.

## Separate local native analysis

Installed base HL2 was Steam build `19307283`, patch `9912070`, with x86 binaries. Research lives in `../../work/hl2-decompiled`, outside this repository. That folder contains all decompiler/inspection scripts, private binary copies, hash inventory, Ghidra project, C pseudocode and indices. The Rust build never depends on them.

The earlier bounded server pass exported only ten selected functions. The replacement batch analyzed and exported identified functions across 22 first-party runtime modules: server/client/engine, VPhysics, StudioRender, MaterialSystem, DX9 shaders, filesystem/cache/scene/sound/input/UI libraries, tier0/vstdlib, launcher and hl2.exe.

Across that inventory, 87,793 identified functions were attempted and 87,783 exported. Ten exports failed with overlapping-varnode errors; generated C contains 20,132 warning comments. Server/client/engine exports account for 18,893 / 14,683 / 13,824 identified functions respectively. All copied binary hashes match the recorded inventory.

This is whole-module pseudocode export for the selected inventory. It is not restored original source, proven function-boundary coverage, or a complete decompilation of every installed binary. Tools, third-party middleware and other games/episodes remain outside this inventory. Most recovered functions are unnamed/untyped and have not been translated into Rust. See the private folder's README and coverage.json for exact coverage and failures.

The subsequent private coverage-pass-20261005-01 preserves that baseline and adds unicode.dll, video_services.dll and vaudio_speex.dll. Exact database bodies for engine `0x102287b0` and launcher `0x10002dd0` establish Unicode/video loader references. For Speex, engine `0x10170360` constructs codec-selection state; the separate `0x100b3020` -> `0x100b5310` chain passes the codec name into module/factory acquisition. Actual loading/conditional branches are not tested here. The three modules add 1,091 identified addresses and 1,090 original exports. All ten baseline failures and the additional Speex failure have supplemental bodies after removing conflicting analysis-inferred inputs in rolled-back read-only sessions. Original signatures were checked afterward. Return-type-only correction failed. These relaxed-metadata bodies do not establish original names, ABIs or native semantics.

A fresh inventory hashes 126 installed paths, with 126 distinct hashes and 632 static/delay dependency edges. All 22 baseline installed/private hashes match. Scope categories include tools, middleware, optional modules and other game variants; dynamic resolution and provisional exclusions still need review. The 22-module discovery audit records 1,459,199 executable bytes outside function bodies and 13,830 pointer-slot observations without a containing function. Uniform INT3/zero gaps account for 545,473 bytes; the remaining 913,726 are unclassified code/data/padding. Computed calls, shared tails and unlabelled tables prevent a complete discovery denominator. No new functions were automatically inferred from those observations.

The unchanged original 222-artifact catalogue passes fresh before/after audits. A separate path/hash/address SQLite supplement preserves 301 artifacts, 1,090 new export bodies and 11 recovery bodies with zero audit discrepancies. That first coverage pass has 25 selected modules and 88,884 identified addresses with some pseudocode; original 11 errors and rejected attempts remain queryable. Its gamedb extension indexes 827/1,090 bodies, omits 263 and has 36 range mismatches after declared newline normalization. An initial raw-newline audit was rejected and retained. Scoped CreateInterface retrieval matches its whole normalized export. Review/name/type, Rust implementation and native verification remain separate empty tables; indexing marks nothing implemented.

The continuation uses a private clone of the original analysis project. Raw PE relocation/table records, validated RTTI layouts, defined instructions, bounded flow and entry evidence support 9,850 additional candidate functions, all exported. The baseline project's files and catalogue remain unchanged. Executable bytes outside the clone's functions fall to 1,172,660, with 1,488 remaining unowned pointer-slot observations. These counts include uncertain data, padding and shared tails. The exact discovery ledger preserves 20,842 artifacts and 9,850 bodies with zero discrepancies; its supplemental navigator indexes all bodies but has one range mismatch.

Two passes using analysis-adjusted flow left direct JMP entries unresolved. A separate raw-prototype-flow pass produces 34 further temporary exports; bounded disassembly of 15 targets without defined instructions produces 11 more. Function/listing rollback is independently checked. Original addresses, rejected entry/shared-tail cases and uncertainty about ABIs are preserved, rather than silently changing the baseline.

Seventeen additional optional service/UI/input/renderer/audio-video modules add 23,987 identified entries, 23,982 original exports and five preserved failures with separate relaxed-input recovery bodies. Final saved-program entry sets match the export snapshots. Their exact catalogue audits 393 artifacts, 23,987 successful evidence rows and five original failures with zero discrepancies. The optional navigator indexes 21,438 original bodies, omits 2,544 and has 779 range mismatches. A Vulkan shader exception-handler analyzer error remains recorded; successful C exports do not resolve it. The saved scope now contains 42 modules/122,721 entries with some pseudocode; temporary discovery is additional evidence, not part of that denominator. Loader literals and copied caller bodies come from the databases, but dynamic activation, tool/middleware/variant exclusions, native types and behavior remain unverified. None of this changes Rust runtime behavior.

Selected facts verified against the hashed retail server binary:

| Anchor | Evidence |
| --- | --- |
| CreateInterface `0x10469c00` / factory `0x104698b0` | Interface-name list walk, creator dispatch and success/failure status. |
| CWeaponPistol primary vtable `0x105ce070`, slot 272 -> `0x104206c0` | PrimaryAttack identification corroborated with the published SDK. Referenced float32 values at `0x104a84ec` and `0x104a84f8` are 0.1 and 0.2. |
| CWeaponCrowbar vtable `0x105cbc78`; refire data `0x104a8500` | Refire constant is float32 0.4. RTTI/vtable anchors are recorded in the private index. |
| CAI_ScriptedSequence datamap | BeginSequence `0x10245d50`, CancelSequence `0x10245e60`, MoveToPosition `0x10245ec0`. Actor acquisition and busy-actor retry paths examined. Rust currently supports only a subset. |

Addresses refer to preferred image addresses in this exact binary, not reusable signatures. The implementation is manual behavior reconstruction from formats, scripts, SDK references and selected native evidence. More exported C does not automatically supply missing NPC AI, choreography, physics or campaign state. Those need individual implementation and original-game differential tests.

## Runtime boundary

Installed assets -> `source-assets` readers -> `modkit-core` world/animation/movement contracts -> Rust host, rendering and simulation. `modkit-core::ModPlugin` remains as a contract on that shared representation; the JSON sandbox that used it was removed with the former Macroquad host on 2026-10-07. Native game DLL loading, hooks and decompiled C compilation are absent.

The Windows input dependency is a vendored Rust miniquad crate, not recovered Valve code. Its virtual-key fallback follows [MapVirtualKeyW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-mapvirtualkeyw); attribution and patch notes are in third_party/README.md.

## Further HL2 milestones

1. Record original-game movement, weapon and door traces and compare tick-by-tick against Rust, including collision edge cases.
2. Decode PHY shapes/material/mass data, implement motion transfer/blocked doors, and add water/ladders and missing movement rules.
3. Implement NPC navigation/schedules/combat, all weapons/items and player damage/death.
4. Complete animation events/blending/IK/attachments and VCD scene/dialogue playback.
5. Implement save/load and full map-to-map campaign state, then validate campaign sequences end to end.
6. Improve Source material/lighting and spatial/audio-format support with matched scene comparisons.

Original saves/config were backed up before testing. No game binary was patched. No FAL calls were made.

## Translucent depth and shotgun secondary behavior

The vendored miniquad OpenGL backend coupled depth testing to `depth_write` and never applied `glDepthMask`. Runtime translucent/additive pipelines requested LessOrEqual comparison with writes disabled, so the backend rendered them without any depth test. The patch separates comparison and write state, enables writes temporarily during a depth clear, and restores the pipeline mask afterward. Matching blocked trainstation views reproduce and correct light-shaft, column and barrier bleed-through. This is a reviewed renderer dependency defect; no native game implementation was copied into the backend.

Shotgun secondary fire uses installed scripts and animation durations together with the pinned published [shotgun implementation](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/hl2/weapon_shotgun.cpp). Two shells discharge twelve pellets; a single remaining shell uses primary fire. Reload interruption waits for two shells for secondary input and retains the insertion deadline and delayed attack. The original engine's matched captures confirm six shells before and four after one alternate discharge, with reserve unchanged. Prediction seeds, recoil and pellet hull traces remain unverified.

The retail `+attack2`/`-attack2` registrations and callbacks in client.dll were reviewed: callbacks `0x101676d0`/`0x10167710`, kbutton storage `0x104cfaec`, and input aggregation `0x10167020` establish the secondary bit `0x800`. These anchors are private-analysis references, not runtime hooks. The original test used its built-in console forwarding after map load; stock configuration hashes remained unchanged.

## Retail movement ordering

Selected retail server methods establish `FullWalkMove` (`0x1018f080`) applying `StartGravity` (`0x10190b10`) before `CheckJumpButton` (`0x1018b400`). A standing jump adds 160 to the velocity after the first gravity half-step; a ducked jump assigns 160. The jump method applies another half-step before the sweep, and `FinishGravity` (`0x1018d880`) runs after categorizing the swept position. At a 15 ms tick with gravity 600, the reconstructed first standing jump moves 2.265 units and ends at 146.5 units/s; ducked values are 2.3325 and 151.

`CheckParameters` (`0x1018b820`) crops diagonal input before jump boost. `CheckJumpButton` permits a negative capped speed addition, including a neutral forward command. `CategorizePosition` (`0x1018af80`) resets surface friction to one and returns early above vertical speed 140; failed static-ground checks during slower ascent assign 0.25. `PlayerMove` (`0x101900d0`) preserves that result into the next tick's `AirAccelerate` (`0x1018a660`) in optimized WALK. Regression checks cover these arithmetic and ordering boundaries. Moving-ground checks, native ground quadrants, material modifiers, crouch transitions, suit/sprint gating, water and ladders remain incomplete; this is not full movement equivalence.

The address-keyed database review additionally verified HandleDuckingSpeedCrop (`0x1018f7f0`) and Duck (`0x1018cfe0`). Command components are scaled by one third only while ducked on ground; maximum speed is a separate value. A settled normal-speed duck jump therefore uses a cropped forward command of approximately 63.333 for its 0.1 boost, but retains maximum speed 190 and boost cap 209. Airborne duck commands are not cropped. The previous Rust code incorrectly used a 69.667 jump cap and reduced crouched air acceleration. Tests now cover these boundaries, signed backward overspeed and repeated released jumps without an extra ground-friction tick. Automatic hopping was not added; a held jump still needs release. These are selected native rules, not a complete original-engine movement trace.

## Retail HUD and primary-weapon comparison

The retail SMG1 and AR2 vtables (`0x105d0648` / `0x105c9760`) share `HandleFireOnEmpty` at `0x100fd2e0` and `ReloadOrSwitchWeapons` at `0x100fe880`. The first empty attempt sets the latch and emits a sound only after its separate deadline; the next attempts reload. The sound interval at `0x104a8504` is float32 0.5. Empty clicks do not choose a dry-fire animation or advance the primary deadline. The implementation uses separate per-weapon latch/sound state and the strictly elapsed primary deadline for idle reload, corroborated with the pinned [base-weapon reference](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/shared/basecombatweapon_shared.cpp). This pass has selected static native evidence and Rust regression checks, but no dynamic original-game empty-fire oracle. Next-best-weapon ranking, secondary deadlines and custom reload flags remain separate work.

This pass used the installed `ClientScheme.res`, `HudLayout.res`, `HudAnimations.txt`, weapon scripts, localization and fonts. The corresponding published singleplayer SDK reference was pinned to `b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474`. Reference methods include [weapon selection](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/hl2/hud_weaponselection.cpp), [numeric HUD rendering](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/hud_numericdisplay.cpp) and [animation interpolation](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/vgui2/vgui_controls/AnimationController.cpp).

Matching retail `client.dll` SHA256 is `96C5DD5E3D25CE8F8CC321D123B77DBFE8FA6AAEF39DF518786055F3CD507FA9`. Reviewed inferred methods: `CHudWeaponSelection::Paint` at `0x10226260`, `OnThink` at `0x10226170`, selection input at `0x101e85c0`, rounded panel drawing at `0x102ccd00`, and corner sizing at `0x102ceaf0`. The audit in the separate native folder records vtable/RTTI corroboration and resource overrides. These are manually reviewed anchors, not automatic translation of the entire exported client.

The retail timing constants establish the 0.5-second inactivity interval and 0.75-second additional hide delay. The attack-button mask is `0x801`: both primary and secondary attacks confirm and are consumed. Resource dimensions, colors, selected-column expansion and stock rounded corners replace the earlier invented selector design.

The owned original executable was launched with a private `gameinfo.txt` wrapper in `../../work/hl2-decompiled/original-oracle`. Its loaded engine/client/server paths were verified to be the installed stock DLLs. Configs, screenshots and generated node graphs target the separate oracle folder. Initial startup cfg captures ran before the asynchronous map load and are explicitly rejected as comparison evidence.

The original launcher's built-in `-hijack +command` forwarding was corroborated in `launcher.dll` at `0x10005160`/`0x10002ab0`, with the engine receiver at `0x10228dd0`. Forwarding commands after the client loaded, with `host_timescale 0.1`, produced the usable `oracle_pistol_localized.png` engine capture. The wrapper loads a private copy of the owned HL2 English localization under its own game-directory name. Original configuration hashes were rechecked after the oracle closed. No native DLL patch or custom input injection was used.

Windows font probes and the retail VGUI font loader establish positive character-cell heights, distinct from fontdue's EM size. Rust reads the font's OS/2 Windows ascent/descent metrics to convert them. Fonts with a `yres` range retain their specified pixel height; proportional alternatives scale with screen height. Fontdue coverage, hinting and generated blur/scanlines still differ from native GDI rasterization, so pixel-exact text is not claimed.

Retail primary attack checks corroborate SMG1 0.075-second cadence, AR2 0.1-second cadence and .357 0.75-second cooldown, plus their spread constants. Ammo/damage/slot/icon data comes from installed scripts. Shotgun reload and pump timing and .357/AR2 reload sound events come from installed model sequences. The source spread distribution is reproduced with a different deterministic generator; Source prediction seeds, recoil, projectiles/secondaries, tracers, shell effects and shotgun hull traces remain separate work.

Numeric HUD rules use the installed alpha/color/glow events and Source's Linear/Accel/Deaccel/Spline interpolation, including square-root Deaccel and delayed starting-value capture. HealthLow/HealthPulse/HealthLoop follow installed RunEvent delays with the controller's one-execution-per-event-per-frame guard. QuickInfo uses owned HL2crosshairs glyphs/qi_center, health/clip fractions, 25-health/quarter-clip thresholds, and one warning sound per latch transition. References: [QuickInfo](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/hl2/hud_quickinfo.cpp), [health](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/hl2/hud_health.cpp). Reviewed retail anchors include numeric Paint 0x1015f430, battery think 0x1021c830, QuickInfo Paint 0x10221b40 and Think 0x10221a10. HUD damage messages and several gates/panels remain absent.

Crowbar trace order follows [CBaseHLBludgeonWeapon](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/basebludgeonweapon.cpp): full 75-unit ray, +/-16 hull shortened by 1.732*16, target-origin dot >= 0.70721, then extended center/eight-corner ray refinement. Moving rigid-body origins take precedence over static map state. Collision shapes/masks/material response remain approximate; the sequencing is not proof of complete Source trace equivalence.

3D sky eligibility follows the published [sky view](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/viewrender.cpp) and [BSP leaf flags](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/public/bspfile.h). The containing leaf packs area:9/flags:7 at offset 6; LEAF_FLAGS_SKY indicates 3D sky in its PVS and LEAF_FLAGS_SKY2D is distinct. The runtime preserves the loaded BSP through transitions and gates its sky pass accordingly, failing closed with a diagnostic on malformed lookup. Installed-map checks and packaged hidden-sky captures corroborate the flag handling, not a universal through-wall fix.

## LDR sky geometry and player clip masks

The hashed retail engine's reviewed sky methods are MakeSkyVec at `0x1012ab80`, DrawSkyBox at `0x1012ad20` and LoadNamedSkys at `0x1012b060` (research aliases for unnamed exports). The coordinate table and draw-to-material mapping establish the six face orientations, rotated top/bottom, fixed 1/512 UV inset and camera-relative distance. The runtime applies the installed VMT transform after that inset, samples Linear/Clamp, and draws an unlit LDR background before 3D scenery and world geometry. For the station's half-height side textures the vertical transform is scale two; wrapping would repeat clouds below the horizon. HDR compressed reconstruction, exposure/color-space parity, fog and native sky polygon/face masks remain separate work.

The retail server movement vtable's PlayerSolidMask method at `0x10190440` returns `0x201400b` normally and `0x1400b` for brush-only queries, corroborated with the pinned [game movement reference](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/shared/gamemovement.cpp). Neither includes CONTENTS_MONSTERCLIP. The station has 24 monster-only world clip brushes, including oversized NPC blockers around its static benches. Player sweeps and stationary overlap queries now filter retained world brushes by the brush-only mask. Static bench model geometry remains available; native PHY shapes, model solid-mode equivalence and broad collision-mask fidelity are unfinished.

The owned original executable was also tested with three shotgun shells: the first secondary action changed the clip from three to one; a later secondary action fired the remaining shell as a single shot, leaving zero with reserve unchanged. This corroborates the reviewed ItemPostFrame dispatch to PrimaryAttack at clip one. It does not establish complete shotgun recoil, damage, sound or prediction equivalence.

## Database Method evaluation

The supplied workflow was evaluated with [gamedb](https://github.com/smileybaal/gamedb), pinned to `f75321b1f3dcd259fe80c9f62e296a74cc03d866`, built and tested in the separate private reference folder. All 88 existing C export files across the 22 inventoried modules were indexed. The unchanged parser represented 78,070 of 87,783 successful exports, omitting 9,713 functions; 2,810 indexed read ranges were incomplete or otherwise mismatched. Same-name functions at shared DLL image-base addresses also caused a false cross-DLL edge in a reviewed sky call graph. These measured failures prevent treating the parsed database as a complete translation inventory.

A separate private SQLite catalogue now preserves all 222 source/index/metadata artifacts byte-for-byte, all 87,783 successful export bodies, all ten explicit export failures, binary fingerprints and recorded native call/string references. Functions are keyed by module and native address. Whole-corpus hash/range audits pass, and an unchanged rebuild preserves the database bytes. The three reviewed sky exports retrieve completely by module/address. The supplemental gamedb navigator and exact-byte catalogue remain outside this Rust repository and are not build dependencies.

This improves provenance, focused lookup and omission tracking. It proves export accounting, not original-source recovery or native/Rust semantic parity. Approximate types/function boundaries, warning-bearing pseudocode, indirect calls and unrecovered structures still need review. Each implemented behavior needs a native/resource anchor, a Rust location, a meaningful regression and an original-engine comparison where practical; indexing never marks a behavior complete automatically.

## Air crouch, sliding and pause/console iteration

The exact-byte catalogue supplied reviewed retail server anchors FinishDuck `0x1018d540`, FinishUnDuck `0x1018d8f0`, CanUnduck `0x1018ab90`, Duck `0x1018cfe0` and TryPlayerMove `0x101914a0`. Ordinary air crouching raises the feet by 36 once and changes eye offset to 28, preserving head height and velocity. Air unducking checks the standing hull along the lowered-origin sweep. Sliding now distinguishes start-solid from all-solid, resets accumulated planes after positive progress, clips the segment's incoming velocity, follows the two-plane crease rule and verifies stationary clearance at an apparently clear endpoint. Native ground duck timers, special duck-jump eye states and stuck recovery remain incomplete.

Player sweeps use retained world brush planes and continuous separating-axis queries for cuboids/convex polyhedra, including edge bevel axes. Private before/after probes reproduce premature zero-time contacts near walls and convex props. Concave meshes, compounds and curved shapes still use the approximate query fallback. Weapon and rigid-body queries retain Rapier; this does not reconstruct Havok/VPhysics.

Private PHY research decoded four indoor and three outdoor bench convex pieces with matching MDL checksums. The indoor compound's stationary height is 36.17742157, matching the original-engine accepted 36.177422 measurement; render-derived collision stands about 0.418 units higher. The tested coordinate conversion is `(IVP.x, IVP.z, -IVP.y) / 0.0254`. Iteration11 integrates the bounded supported static-prop subset described below.

The bounded pause menu reads installed title/font/layout and localization resources. Its title metrics are calibrated to the owned 720p capture and temporary GDI measurements; other resolutions and exact rasterization remain unverified. Console command research reviewed retail getpos `client.dll/0x101cca50`, its position helper `0x101cb2b0`, setpos `server.dll/0x1013ec50` and setang `0x1013ccf0`. Implemented commands are listed in README; this is not the full Source console. Original dynamic air-duck trials failed to produce a trustworthy tick comparison and are rejected as parity evidence.

## Static PHY, door pose and secondary HUD

The Rust reader supports single-solid VPHY version 0x100/type 0 compact IVP data with matching MDL44 checksums and an identity root bone. Relative offsets are signed and bounded; tree cycles, invalid counts, nonfinite vertices and unsupported bone assignments/formats are rejected. Terminal convex pieces remain separate. The static-prop raw solid mode is retained; only supported mode 6 instances use this path. Unsupported data uses a reported render-derived fallback. Dynamic/animated PHY, physical mass/material metadata and other solid modes remain unfinished. Structural references were reviewed from [SourceIO](https://github.com/REDxEYE/SourceIO) and [Crowbar](https://github.com/ZeqMacaw/Crowbar); private installed-file probes corroborate coordinate conversion and bench height. No upstream decoder source or game-derived samples were copied into the public tests.

Station02 entrance entities 350/351 use a 90-degree initial idle pose in their door model. The old collider used unposed render vertices, producing an open-shaped blocker behind a visually closed panel. Collider construction now applies the same initial idle skin matrices as rendering before the entity's moving transform; an absent clip retains the same raw fallback as rendering. The packaged interaction test verifies blocking, opening and walking through. Native animated PHY and blocked-door behavior are separate work.

The exact-byte catalogue supplied retail client anchors for the default crosshair (0x10155380), opaque weapon-crosshair color (0x10155940), integer texture scaling (0x101557c0), secondary-ammo count events (0x1021bf90) and observation (0x1021c050). Installed weapon scripts and carry-limit cvars provide SMG1_Grenade and AR2AltFire reserves. Retail server 0x101fc7f0 confirms developer grants of three SMG grenades and five AR2 balls before carry-limit clamping; pickup methods 0x102f12c0/0x102f1270 grant one. This implements reserves and HUD state, not the projectile attacks.

The owned default sprite is 24x24. A later review corrected the screen accessor identification: retail texture scaling is integer height/1600 + 1, so 1080p retains its 24px quad. Accepted original 1280x720 and 1920x1080 captures show five single-pixel dots with a 22x22 footprint. Original selector/SMG setup captures did not reach their requested states and were rejected. Matching stock engine/client/server paths and unchanged configuration hashes were verified after the original process closed. Exact font hinting remains separate work; the final default-sprite sampling comparison is recorded in validation.

The attached gamedb CLI skill was read and used with the already-built private v1.0.0 CLI. Incremental indexing skipped all 88 unchanged files with zero failures; stats remain 78,070 functions and no implemented flags. It supplements the exact-byte module/address catalogue; these checks do not translate the full game.

First-level research identified 44 logic_choreographed_scene and 18 scripted_sequence entities. The owned compiled VSIF v2 scene cache contains 1,837 scenes and 7,333 strings. Private security-scene decoding identifies the real security03 OnTrigger3 door gate. The bounded choreography runtime described below now dispatches authored events, while actor movement, full dialogue and NPC scheduling remain incomplete.

## Default crosshair sampling correction

Reviewing the actual call chain corrected the earlier screen-width assumption. The texture-scaling method at client.dll 0x101557c0 calls 0x100fb160, then 0x101c56e0, which returns screen height; the neighboring accessor returns width. Reading the accessor rather than inferring its name explains the excessive white crosshair size at 1080p.

The original surface also remaps the HUD icon's already half-texel-inset coordinates through the full texture entry's UV range. Reviewed vguimatsurface.dll anchors are texture initialization 0x1004aa70, GetTextureCoords 0x1004a060 and DrawTexturedSubRect 0x10042250. The second mapping uses the actual texture width and height. Rust now follows that complete mapping and honors the owned VTF POINTSAMPLE flag, without changing individual dots or shifting the destination quad. A destination half-pixel experiment enlarged the bright dots and was rejected. Native and packaged captures, rather than this structural evidence alone, determine raster parity.

## Secondary projectile behavior

The exact-byte catalogue supplies selected retail server methods and independently read constants: SMG SecondaryAttack 0x10429520, Reload 0x10429430, grenade Spawn/Touch 0x102da850/0x102da7c0, AR2 SecondaryAttack 0x10410600, ItemPostFrame 0x10410420 and DelayedAttack 0x1040faa0. Reviewed AR2 CanHolster/Reload methods veto during windup. The private audit records matching body and binary hashes; these names are research aliases for manually reviewed behavior, not runtime hooks.

SMG launches a live contact grenade from current eye position/aim at speed 1000 with a +/-3 box and gravity 400. Owned skill settings supply damage 100 and radius 250. Secondary reserve consumption, primary +0.5s and secondary +1s are independent. Retail Spawn sets the grenade live immediately; an SDK comment about nearby-wall non-live bouncing does not establish the stock player launch state.

AR2 windup waits until strictly after +0.5s, then reads current eye position/aim and consumes one secondary reserve. Its weapon-launched Combine ball defaults to speed 1000, radius 10, mass 150 and lifetime 2s. Expiry has effects without radial blast damage. Current Rust sweeps, reflection, blast obstruction, impulses, relationship/damage policy and NPC removal are bounded approximations of VPhysics and the wider damage pipeline. Underwater rejection, Source prediction/RNG, recoil, full relationship/filter handling, dissolve animation and complete particle effects remain unfinished.

Free balls use camera-facing installed ar2_altfire1, combinemuzzle1 and eight ar2_altfire1b blur quads. Their radius oscillation, flicker ranges and rendered-displacement blur formulas were checked against the pinned [client Combine ball implementation](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/hl2/c_prop_combine_ball.cpp), with retail material initialization at 0x10204cc0 corroborating resources. The rendered body is distinct from the held-ball mesh. Bounce uses installed oriented flash/burn textures; sparks, beam rings and Source particle simulation remain open.

## Compiled choreography and scene-clock animation

The original Rust VSIF v2/BVCD v4 reader decodes the installed cache, including bounded relative offsets, strings, event data and Valve LZMA payloads. A private census parsed all 1,837 scenes and 15,114 events with zero failures. Public parser regressions use synthetic data; the installed cache is excluded from Git.

The runtime preloads each map's scenes and required MDL/ANI sequence names before ticking. Start/Pause/Resume/Cancel, SPEAK sound requests, authored FIRETRIGGER outputs and early STOPPOINT completion use actual event times. SECTION holds unresolved actor readiness rather than declaring movement complete. Unsupported LOOP/SubScene control holds with diagnostics. Missing actors and animation clips are reported. SEQUENCE uses scene time for the selected full-body clip and restores the previous animation; additive gestures, priority/weights/fades, movement, facial flexes and lip sync remain unfinished.

In security03, SECTION is at 6.8806338s, OnTrigger3 at 7.013968s, STOPPOINT completion at 9.5939703s and the tail ends at 11.1273012s. The reviewed DispatchStopPoint method at 0x1023c0e0 establishes early completion. The owned regression holds at SECTION, then an explicit Resume allows the actual output to unlock/open the storage door. This verifies controller dispatch, not automatic actor readiness or a completed first campaign level. Retail ProcessSequenceSceneEvent at 0x1011c510 corroborates sampling from the scene clock.

The bounded cheat-gated `ent_fire` console command uses normal named-target entity I/O. Its whole-second delay follows the pinned [CC_EntFire reference](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/baseentity.cpp). Full classname fallback and native argument parsing are not implemented.

## MP3 audio decoding

Installed MP3 cues now decode through Symphonia 0.5.5 into an in-memory PCM WAV for the current playback backend. Decoding validates rates/channels, limits encoded and decoded sizes, preserves interleaved samples and caches each path once. No game-derived conversion is written into the project. The owned trainstation music decodes to stereo 44.1kHz, 3,997,440 frames and approximately 90.645s. This addresses the previous unsupported music error; streaming, nonblocking first decode, spatial mixing, DSP and complete Source sound behavior remain open. Decoder behavior was checked against the [versioned Symphonia documentation](https://docs.rs/symphonia/0.5.5/symphonia/).

## G-Man actor capability and navigation data

The first map's G-Man is a `cycler_actor`, previously excluded from model loading and scene actor lookup. Retail factory registration, RTTI and the reviewed actor lookup establish `CFlextalkActor` with a `CBaseFlex` base. The exact named-actor method is server.dll `0x1023cd80`; `0x1023cd50` is the actor-index wrapper. Explicit class support now loads the owned model and resolves named and `!Target1` choreography references. It does not infer support for similarly prefixed classes. The isolated owned controller starts all 17 authored actor events through 18 seconds without missing-actor diagnostics; flexes, gestures, camera effects and the full intro remain unfinished.

The first map also supplies a PC AIN37 graph through its mounted content: BSP/graph revision 5366, 163 nodes and 341 links. The original bounded Rust decoder preserves all ten hull Z offsets and link movement masks, raw node type/info/zone and signed Hammer IDs. The layout was checked against retail load method `0x100af370` and the pinned [network reader/writer](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/ai_networkmanager.cpp). A 1,500-node limit comes from the native PC loader; the 16 MiB file and one-million-link caps are reader budgets. Revision mismatches are rejected instead of guessing the native shipped-map exceptions. Across 78 loadable installed maps, 72 graphs decode and six are reported as revision mismatches. The header has no platform marker; Xbox padded node records are unsupported. Uninterpreted trailing bytes are retained and reported. Decoding this graph does not reproduce pathfinding, motor planning, collision probing, door traversal or scene movement readiness.

## Authored locomotion records

The separate root-motion reader exposes activity names, raw flags/weights, blend indices/dimensions and every selected sequence's authored v48 movement track. It follows existing model-before-includes traversal; older v44–49 include containers are traversed without assuming their movement layout. Selected movement records require v48. Missing records and unsupported data return explicit errors. `Clip`/`Rig` and current skinning behavior are unchanged.

Retail position method `0x10131420` and interval method `0x10132ef0` corroborate the piecewise acceleration curve, cumulative positions/yaw, positive/negative loop accumulation and interval rotation by negative starting yaw. These were compared with the pinned [bone setup implementation](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/public/bone_setup.cpp). The owned Barney include supplies nine blends each for `walk_all` and `run_all`; central blend 4 covers 80 units/1s and 125.87412 units/0.6s respectively. These are recorded cycle distances, not guessed speed constants. Runtime pose weighting, motor acceleration/ETA, steering and collision-aware locomotion remain unfinished.

## Compressed WAV speech

Packaged intro testing exposed Microsoft ADPCM voice files that the PCM WAV validator rejected. The compressed path now decodes standard mono/stereo MS ADPCM through the locked Symphonia dependency into an in-memory PCM WAV. It validates the RIFF/block fields and standard seven-coefficient table before decoding, checks allocation budgets and trims output to the `fact` frame count. Nonstandard tables are rejected because the dependency decoder does not apply them. Encoded/decoded size limits and the existing PCM/MP3 paths remain in place. Backend playback requests do not establish exact native mixing, DSP, spatialization or spoken-animation synchronization.

## Barney movement and actor-dependent speech

Retail Barney SelectModel `0x10331370` supplies models/barney.mdl when the BSP has no model key. His ordinary companion spawn uses the normal human hull (-13,-13,0)..(13,13,72), verified through initializer `0x10002e50` and SetHullSizeNormal `0x1005cc30`. StepHeight `0x1005ec10` returns 18; default NodeViewOffset follows the owned MDL eye position (0,0,70) through `0x1005c690`/`0x100e14e0`. The runtime reads that field rather than borrowing player settings. Different factories, live/save state, scale and activity-specific transitions need separate evidence.

Dedicated NPC probes use masks 0x0202400b (execution) and 0x0002400b (brush-only planning), preserve entity/normal hits, exclude the actor itself and explicitly include the live player bounds. Ground support and 16-unit local substeps use the published [move probe](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/ai_moveprobe.cpp); this bounded implementation excludes give-way, standing on other actors, native collision-pair overrides and the full motor. The ground graph search preserves the reviewed retail initial heuristic, strict node-id tie ordering and reopening, but rejects unknown dynamic/hint state rather than guessing it.

Real security03 MOVETO targets are resolved from current entity state. Persistent goals use the owned forward central walk/run curves and continue while SECTION freezes the scene clock. Retail completion `0x10118be0` can accept a positive motor ETA within event preload; this implementation only accepts actual arrival and reports motor_eta as absent. Script/full-body ownership prevents pose overwrite and cancellation releases movement. The controlled fixture's explicit security02 target setup is not proof of normal campaign progression or exact native route/motor timing.

SoundEmitterSystem.dll registry loader `0x100048c0` and gender lookup `0x10003a10` identify actors by case-insensitive model basename in scripts/global_actors.txt. Script registration expands gendered waves into tagged male/female alternatives; selection `0x10003760` filters the registered gender and has an explicit all-wave fallback when none match. Server literal emission `0x1024fba0` bypasses script lookup; symbolic emission `0x1024fcf0` passes the actual speaker model. Rust SoundRequest now carries this model context through scene speech. The [published emission wrapper](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/shared/SoundEmitterSystem.cpp) corroborates the distinction. Unknown actors remain GENDER_NONE; their names are not used to guess gender. Native RNG, mixing and combined localized speech are separate gaps.

## Bounded eye projection reconstruction

Owned native SQLite string references for `$eyeorigin`, `$irisu` and `$irisv` identify StudioRender setter `0x1001a390`, called by eye mesh draw `0x10017090`. Model eye update `0x10014b60` calls basis/projection `0x1001b720` and separate eyelid calculation `0x1001bd80`. Private bodies and constants are retained outside this repository. The Rust adapter carries over the default bone-space origin/up, negative authored-forward fallback, divergence and planar iris scale/offset; it does not copy recovered C or implement the remaining glint/flex/lighting systems. Published [Eyes vertex shader](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/materialsystem/stdshaders/Eyes_vs20.fxc) and [pixel shader](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/materialsystem/stdshaders/eyes_ps2x.fxc) corroborate the separate planar iris texture and alpha composition. Exact RSQRT/gamma/lighting equivalence is not established.

Published [prop door behavior](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/server/props.cpp) supplies opener-relative forward/back selection and same-name/slavename linkage. [Actor gaze behavior](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/server/ai_baseactor.cpp) uses interest queues and head/facial blending; the nearest-visible fallback in Bevy is explicitly partial, not full Source NPC behavior.


## Actor attention follow-up

Selected retail send/receive registration bodies (server 0x10117f60, client 0x100ba5b0) identify DT_BaseFlex/m_viewtarget. The published [BaseFlex network and scene code](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/baseflex.cpp) exposes a per-actor transmitted view target and LOOKAT intensity processing. This supports shared actor attention rather than an independent target for every viewer; it does not yet verify the retail attention scheduler.

Published [actor attention](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/ai_baseactor.cpp) uses explicit, random and synthetic interests, tactical selection and head constraints. [Timed interest targets](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/AI_Interest_Target.cpp) preserve duration, ramp and importance. The current nearest-visible gaze remains a documented fallback. Authored compiled LOOKAT curve sampling and explicit queue lifetime/priority are now implemented as described below. Head controls and matched native traces remain unfinished; no native method names were inferred solely from generic decompiler labels.

An owned-cache census of five trainyard security scenes found 28 authored LOOKAT events, with player, actor, self and named monitor/door targets, overlapping times and different ramp samples. These records now drive shared explicit scene interests, with monitor/player/self execution checked in the security02 fixture. Full native actor attention remains unfinished. The detailed asset inspection stays outside the public repository.

## Authored LOOKAT and compiled ramps

The owned scenes.image supplies the event targets, timings and byte-quantized ramp samples. Five trainyard security scenes contain 28 LOOKAT events with player, self, named monitor/door marks and target aliases. The implementation uses pinned published [CBaseFlex scene processing](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/baseflex.cpp), [actor attention](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/ai_baseactor.cpp), [timed interests](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/AI_Interest_Target.cpp) and [compiled curve processing](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/shared/choreoevent.cpp) as behavioral references. A private C++ reference harness compiled the pinned curve/math functions with minimal compiled-format accessors; 2,974 owned ramp samples matched the Rust sampler within 0.000001, including irregular sample intervals. An authored sample at zero supersedes the implicit boundary.

The retail catalogue confirms the server/client BaseFlex view-target property registrations at server 0x10117f60 and client 0x100ba5b0; it does not yet identify the retail interest-processing methods. Public Rust code and synthetic fixtures contain no exported native C, database or owned scene data. Full head/facial animation, native random/tactical attention, scene/AI event ordering and original-game differential parity remain unresolved.


## Retail eye origins and owned gesture dependencies (2026-10-05)

The reviewed installed server DLL has SHA-256 `99f01211453b2c4a773ee81d73622b8b27d38b54483a4ae5ee48d33a38ec986b`. Its RTTI-associated primary tables for CAI_BaseActor (`0x104f8518`) and CNPC_Barney (`0x10579cdc`) share virtual slot 130, byte offset `0x208`, pointing to `0x1003aeb0`. That body calls `0x1003f270` and returns three floats at object offset `0xdf0`. The datamap names that vector `m_latchedEyeOrigin`; the called body passes the literal `eyes` to an attachment helper, with a base-eye/angle fallback. It also maintains separate head/eye latch bits and derives an eye direction from the view target when the animated-face capability is present. This corroborates the animated attachment path used by Bevy. Helper gates, invalidation/think/PVS timing and derived actor overrides have not been individually reconstructed. The adapter does not reproduce that complete latch lifecycle. Addresses are version-specific preferred-image anchors, not portable signatures or recovered source symbols.

A private read-only census of security_intro01 and security01 through security04 found 124 GESTURE event occurrences. Sixty-five have nonempty sequence names, all resolving in the owned Barney/Kleiner model includes; 59 have empty parameters and need separate native handling research. The 65 resolved parent sequences have all-zero bone-weight masks and reference 311 automatic child-layer records across occurrences. The inspected layer flags include spline, cross-fade and no-blend forms, with separate arm/spine and additive/post-delta tracks. These are occurrence counts, not unique sequence/layer totals. The current single central-track decoder does not compose those layers, so gesture playback remains explicitly unsupported.

Pinned [BaseFlex gesture processing](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/baseflex.cpp), [choreography timing](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/shared/choreoevent.cpp) and [studio sequence/layer definitions](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/public/studio.h) supply the next behavioral reference: preserve raw delta/post transforms and per-bone weights, expand bounded child dependencies, retime original/playback tags using the current model's Faceposer frame tags, and then apply event intensity/channel priority. Cached original tag percentages can differ from the installed animation's current frame fractions. A simple linear event-to-clip cycle or full-body blend would omit authored behavior. These observations establish implementation requirements, not completed gesture or native animation parity. Native bodies, model inspection data and tools remain outside the public repository.

## Explosion presentation evidence (2026-10-05)

Pinned SDK commit `b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474`: [base explosion](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/fx_explosion.cpp), [electric sparks](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/fx_sparks.cpp), [ring geometry](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/client/beamdraw.cpp) and [combine ball dispatch](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/hl2/prop_combine_ball.cpp).

Retail client anchors `1012b6b0` (explosion core) and `102585d0` (profiled electric spark), plus server `103ed820` (combine-ball explosion), corroborate the emitter structure and ring constants. The retail dust-material initializer `1022ded0` resolves the second dust handle to `particle/particle_noisesphere`. PE constant checks corroborate core force2, spread0.7, electric speed/gravity and two ring lifetimes0.2/0.5, endpoint diameter1024 and half-width64. Ring parameters are diameters despite their names; tracer widths are full widths. These are address/function-shape findings, not a claim of recovered original symbols or exhaustive decompilation. Original-engine effect screenshots did not capture the required states and were rejected. All native exports/database queries and SDK reference copies remain private; public code is independent Rust with owned assets loaded in place.

## Procedural monitor and empty-action anchors

At the same pinned published SDK revision `b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474`, point_camera, Func_Monitor, info_camera_link and DrawMonitors describe camera inputs, linked entity PVS and the shared target. The owned engine's101356e0 creates `_rt_Camera` at256x256 and `_rt_CameraHD` at1024x1024; client101aac50 resolves the shared camera texture. Private server1020f390 camera registration maps ChangeFOVThink1020fa50, ChangeFOV1020fbb0 and the exclusive-on input1020fcc0. Exact visibility-area and client creation order remain unverified.

Retail server10247a80 is anchored by the unknown-scripted-sequence warning and corroborates immediate completion when the action string is null and completeOnEmpty is true. Its10246e80 callee enters a nonempty post-idle before firing the end output, consistent with published [scripted.cpp](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/server/scripted.cpp). The owned station02 ss_breencast uses an omitted action and sitpose post-idle. The runtime fix covers that transition; it does not complete post-idle synchronization, actor ownership, script loops or broadcast choreography. Exports, original materials and databases remain private outside source checkouts.

## Sequence activities and implicit idle

Model metadata preserves requested sequence labels, activity names, signed weights and relative include traversal order. Published [activity/sequence lookup](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/game/shared/animation.cpp) and [mapping construction](https://github.com/ValveSoftware/source-sdk-2013/blob/b8cfb12c0e083a2ef5b2f9f9b50f3902fa034474/src/public/studio.cpp) guide label-first lookup and weighted candidates. Private exact retail server functions100e1b00 and100e1d20 corroborate label/activity dispatch, the negative-current guard and random weighted tuple selection; names/signatures are inferred. Native RNG and virtual-model index parity are not established.

Owned Kleiner ACT_IDLE resolves to idle_subtle; Police ACT_IDLE has batonidle1/batonidle2 with weights2/1. The already loaded idle_baton label remains preferred. Implicit NPC defaults only use activity fallback when their existing label has no clip, and explicit authored defaults remain explicit. Cohort metadata merges preserve relative candidate order. All-zero/overflowed random intervals and selected clips beyond bounded load budgets are rejected/reported. Activity modifiers, native idle scheduling/reselection and layered pose composition remain separate work.

## Muzzle-flash entity lights (2026-10-20, session 23)

Retail engine.dll (build 19307283, private binary analysis): IVEfx::CL_AllocElight keeps 64 dlight_t slots; each frame a live elight's radius shrinks by frametime * decay and is cleared after `die`. ComputeDynamicLighting copies a model's static light state and adds dlights, then elights: dlight -> dworldlight_t with intensity rgb * 2^exponent / 255, emit_point, constant and linear 0, quadratic 1 / (radius^2 * max(minlight, floor)); the light reaches a model when it is within its radius of the 32 x 32 x 128 light-cache cell; the ratio at the illumination point is the bare falloff without a visibility trace; dynamic lights always take a local slot (eviction threshold 100000) and the evicted light folds into the ambient cube. The floor is per map (CMapLoadHelper::Init): BSP version < 20 -> 0.078125, LUMP_MAP_FLAGS 0x100 -> 0.078125, 0x200 -> 0.01953125, else 1/256. Installed HL2 maps: 53 version-20 maps with 0x200, 22 with 0x203, 2 of version 19. Retail function names are inferred; the SDK supplies the client call sites (ProcessMuzzleFlashEvent, MuzzleFlash_Combine_NPC). A native 60 fps pistol recording in the d1_trainstation_02 hall shows no visible viewmodel glow, consistent with the 0.0195 floor (the light is 0.625 times its intensity at its radius).
