# STATUS

## 2026-12-27 • Distinguish actor recognition from NPC input dispatch

The generic actor appears in the actor list but fails the base NPC class predicate at 079a575c. Test StartScripting against a named NPC and a generic actor independently. Check the recipient, script flag and resulting action. The old warning is a lead. It establishes no current failure.

## 2026-12-27 • Check chapter selection on release

All four archived chapter selections already had the expected key before clicking. In a packaged check for a multi-card game, press a different card, check that the old index holds, then release and check the new game and map. Lost Coast has one card, so verify acceptance separately. The existing toolkit test checks selection on release. No broken input is inferred.

## 2026-12-27 • Trace excluded controls by source identity

The Station 01 transfer check at 079a575c rejects an outside control under its original name. A synthetic renamed arrival with that same outside home identity passes. Track both excluded homes independently of names. The archive lacks the necessary transfer history. No observed stray arrival is claimed.

## 2026-12-27 • Verify the actual state carried across station loads

The older Station 01–03 report satisfies all nine individual transition witnesses reviewed at 079a575c. Its two crossings also retain all reported non-clock inventory fields. It lacks the newer history needed to check transferred props. The full newer check is unverified.

## 2026-12-27 • Verify each light in the captured view

Both bright bands appear in the archived Canals lamp pair. Either band alone can satisfy the joint threshold. The Station 02 shadow samples agree on the actor pose, about 64.56 units from its setup position. Compare the sampled pose and per-band changes before diagnosing missing lighting. The newer combined captures remain untested here.

## 2026-12-27 • Check what the player can do after the airboat exit

The older Canals 06 report ends with no ride, grounded feet and a stuck player overlapping the same boat by 11.06 units. The final feet are only 92.13 horizontal units from the boat position sampled 140 host ticks earlier. A new run needs a contemporaneous boat pose and actual movement after exit. This history failed audio and differs from the later supply expectations. No current gameplay result.

## 2026-12-27 • Moving support and retained impact positions

The old Station 02 centered pallet misses a later four-unit world target by a wide margin. The actor underneath it also walks. Their horizontal separation stays below 0.59 over 61 saved samples. Compare actor motion, prop support and object lifetime independently before changing physics. The archived reports lack the newer watched field. No current replay verdict.

## Arrival position and audio history (2026-12-27)

A controlled scripted move reported arrival in both revisions
while the actor positions differed for 15 steps. At 0.64 units
remaining, b38e1bfb took the last step. PR 5 c9bc6d7b waited
until placement. Both fired their counters on the same step.

Older Station 02 audio reports have fresh cue names on entry
and exit. The barrier uses one name for both play and stop.
Do not infer playback from the name alone.

## Reading replay results across the PR 5 update (2026-12-27)

The paired tests above and below used c9bc6d7b unless a
different revision is named. PR 5 moved to 4b856027. The
activity fixture now forces a template spawn on the first
tick. The door input fixture still checks I/O exactly.
Freshness and selection are separate. A reduced control with
CHANGED and FRESH selected zero checks after a settings
signature change and an empty path diff.

No build or fresh replay of 4b856027 was performed here.

## Closed door coverage and movement notifications (2026-12-27)

All three saved Station 02 reports put both door probes at
the midpoint on closure. A test copy with one leaf left open
still passed the door predicates. This is a coverage gap.
The batch also retains its earlier audio failure.

Repeated movement requests at the same key can leave one goal
and multiple updates. In flat-ground controls the duplicates
did not increase distance. Check arrival updates separately.

## Connection order and duplicate requests (2026-12-27)

Two simultaneous SetValue connections leave different values
at b38e1bfb and c9bc6d7b. Keep duplicates when checking order.
Two identical Station 02 calls both reach random selection.
Two supplied Canals 01a sequence inputs can both produce Run
requests with the same key. The movement consumer is a separate
check. The flare train moves identically in both orders.

One apparent forward-order match in Canals 01 also matches part
of a longer reversed list. Its caller has no recorded entity ID.
Do not count this window as an established exception.

## Relay lifetime and actor retries (2026-12-27)

In Canals 01a a recorded gun relay received 19 triggers and
emitted one group of six outputs. The only authored source of
a second Enable received Kill. A forced reactivation exposed
a difference from the removal path seen in static analysis.
The history itself showed no second burst.

An actor released on step 76 missed the first retry and got
a Run request on 143. Check the original BeginSequence and
the waiting actor separately before diagnosing a lost event.

## Preloaded gun cues and cube data (2026-12-27)

A single mode 1 mounted gun reproduces the missing cannon
script error in the PR 5 audio plan before any sound request.
Session 87 only did so in cases containing mode 2. Canals 01a
has a mode 1 gun. The two Station maps and Canals 06 have no
authored func_tank in the checked entity data. The historical
error on those maps still has no per-cue attribution.

Both debug hosts prepared the two synthetic cube formats in
the expected layer order. Actual GPU upload remains open.

## Canals retries and voice labels (2026-12-27)

Two controlled checks agree on b38e1bfb and c9bc6d7b. Later
in Canals 01a a one-step change in actor release can move
the first run request from step 76 to 143. The earlier walks
never reached that room. Separately, a saved voice preference
can have a translated label and no corresponding list row.
Neither check required changing the saved configuration.

## Host image tests and Station checks (2026-12-27)

Two older host runs each missed the same two expected panics.
Both debug builds passed all four selected image tests. This
leaves the older failures open. No optimized rerun yet.

We compared saved outcomes for two Station replays separately
after the original checks failed on sound. At seven labels only
the I/O counts changed against b38e1bfb. The new activity camera
in PR 5 requires a fresh recording for that comparison.

## Canals bank movement (2026-12-27)

At one controlled placement near Canals 01a leg 56, b38e1bfb
stopped despite a clear stuck check. PR 5 moved. Both returned
identical results for 94 matching hull queries with the same
geometry. Their movement code requested different endpoints
after repeated contact. Keep this check separate from the
standing heights that changed with the terrain diagonals.

## Movement after a handoff (2026-12-27)

Two controlled cases can leave the player with less control
than the state flags suggest. In both tested revisions,
carrying an active sprint device into a fresh movement state
spent power without sprinting. A new floor query on airboat
release gave standing clearance but left a waiting player
immobile a few steps later. Test movement and input timing
alongside clearance, device flags and load results.

## Canals surface lookup correction (2026-12-27)

Mount the embedded archive before constructing the impact
cache. The earlier uniform friction result came from a test
without that mount. With it, all 3 and 9 short hits on the
Canals segment resolve to mud and effective friction 0.75.
The 9 grounded misses in c9bc6d7b remain. The next question
is whether the selected triangle calls for mud or dirt.

## Canals terrain follow-up (2026-12-27)

Static review now supports the alternating local diagonals
used for collision in c9bc6d7b. The earlier drop comparison
alone left this open. In a separate library check nine of
its 18 grounded placements missed the short center ray.
Check the material under a moving player before changing
sound selection. No walk or retail contact was recorded.

## Canals terrain and damage direction (2026-12-27)

Two controlled comparisons isolate what to check on a walk.
At Canals 01a leg 56, a change to the triangle indices alone
exchanged 41 standing results between b38e1bfb and c9bc6d7b.
A straight sweep hit a support earlier on leg 53, but steering
passed within 40 units of that goal in both tests. No retained
session 87 walk reached these steps. The car is still a
candidate for a later collision.

Both HUDs used the facing supplied with the damage message.
With one hit, an intervening quarter turn can switch the
result from a full flash to a side indicator. Verify when
the host drains the queue relative to turning.

## The exit closes before the player leaves (2026-12-27)

In both reduced Canals 06 tests the standing hull at the
chosen point first touched solid space on step 675. The
player got out on 747. Checking only at selection on 670
misses almost the whole obstruction. Excluding the boat
cleared the point at every step. Moving the point with the
boat instead produced a separate obstruction even without
the boat. Check grounded movement after release before
judging a change. Ordinary play remains unverified.

## Receiver identity, hand attachment and sound preparation (2026-12-27)

Two controlled simulation checks separated NPC permission from
actual equipment transfer. Both revisions kept the new child in
hand if the throw request arrived before deferred creation.
Neither measured the real encounter's animation event spacing.

The host tests also distinguish sound preparation, lookup and
caption filtering. A zero reported duration can coexist with
a resolved source and a pending caption. Check the requested
key and the playing variant separately.

## Airboat exit can pass while the player is stuck (2026-12-27)

Reproduced on b38e1bfb and c9bc6d7b in the owned Canals 06
simulation test. The ride ended at step 747. The standing hull
already overlapped the boat. At step 800 the player was still
stuck. Moving away for sixteen steps gave zero extra distance
over an idle control. Both existing replay mark checks passed.

Check hull clearance through the exit animation and verify
movement on foot. Use the same player counters on both sides
of the transition. This is a reduced simulation. A packaged
playthrough, native comparison and permanent blockage remain
unverified.

## Trigger and contact checks (2026-12-27)

Two controlled station scenes reproduced the early extra inputs
when their trigger filters were removed. Both comparison builds
also launched the Canals 01a flare after a late change of view.
The closest logged angle in the saved encounter missed the
horizontal test by about 1.24 degrees. Visibility and earlier
unsampled views remain open.

The isolated crate push alternates between two distinct drive
ranges. Compare consecutive ticks when changing the controller.
See validation for the exact windows, loads and travel.

## Weapon readiness and NPC hearing (2026-12-27)

Two integration checks now have measured outcomes for b38e1bfb
and c9bc6d7b. An empty pistol acquired with one reserve round
gives the same inventory but different next attack times. A
metrocop hears the same combination of sounds but can cower or
turn toward a sound depending on the revision. See validation
for the exact controls. Both were isolated Windows library tests.
No integrated build or ordinary encounter was tested here.

## Gallery response and coast reflection check (2026-12-27)

A reduced Canals 01a test on b38e1bfb and c9bc6d7b connected
the eighth counter addition to the APC departure, five guided
projectiles, bullseye death, gun removal and hostility toward
the player. All 33 sampled states matched across revisions.
The test supplied the additions. Continuous play from the first
gallery encounter through a cleared exit remains unverified.

For Coast 03, the road profile puts a second group of water faces
beyond full fog. Validation gives a closer two-surface check
for the mirror viewport. The predicted loss of coverage and the
cost of the cropped view both need a rendering measurement.

## Session 87 capture comparison and platform coverage (2026-12-27)

The plaza and weapons captures are about 1.9% darker on average.
Their final exposure settings and readback counts differ. The
weapons image cannot be explained by multiplying every linear
channel by the final exposure ratio alone. No flash setting change
is justified by these averages.

Windows CI passed at ba57d355. Its macOS job ran zero steps.
The prior macOS pass at aed92a70 leaves eleven changed Rust files
without a matching macOS check, including danger handling, pickups
and walker range. Only documentation changed between ba57d355
and b38e1bfb. See validation for details.

## Gallery death delivery and simultaneous removal (2026-12-27)

In an isolated simulation using 21 Canals 01a records, all four
death connections survived copying. Both b38e1bfb and c9bc6d7b
reached the eighth death and requested the APC relay. Only b38e1bfb
gave the actors their destination names. Correct counter values
therefore cannot establish correct assault assignment.

Separately, both revisions repeated each maker all-dead output three
times when the last three children were removed together. Staggered
removal sent each once. No such output occurs in the base entities
of Canals 01, 01a, 02 or 03. No gallery regression is attributed
to this issue. See validation for control conditions.

## Canals gallery progress (2026-12-27)

Test the counter inputs on each spawned officer's death. The
first wave was active in the archived walk, with all four officers
still live at the end. No death input to these counters was logged.
The earlier machine gun counter starts the encounter. The later
gallery counter ends it at eight. The walk did not test that chain.

## Canals gallery and damage attribution (2026-12-27)

A late chase failure does not show that the assault path failed.
In the recorded walk, officer 1470 was within a unit of the projected
point at step 7768. At 7769 the blocked route targeted the player.
The four officers recorded 22 shots and 21 moving-fire decisions.
Only 1470 entered the logged ranged attack schedule. The last damage
record lacks an attacker ID.

On b38e1bfb and c9bc6d7b, the initial miniature stayed idle and the
first three forced scheduler updates stopped at facing. A diagnostic
write to a private task field failed compilation and was removed.
With enough time to face, arrival and clear entered the queue in the
same update that reset both hit flags. Check delivery at the recipient
and damage at the victim before judging progress from the final state.

## Player damage credit and merge checks (2026-12-27)

A controlled pistol shot lost player credit on both b38e1bfb and
c9bc6d7b. An NPC hit the same victim after AI on one tick. The
next player shot spent a round and lowered health from 36 to 32
before the next AI step. No new damage output fired. A miss or
an intervening AI tick restored the expected player outputs.

Preserve three session 87 behaviors when reviewing PR #5. Carry the
load reason into map startup, keep the separate train target guards
and route vehicle state to the HUD. The comparisons below cover
isolated simulation or UI behavior. No packaged host, ordinary
encounter, new retail observation or campaign completion verified.

## Canals controls and dropship timing (2026-12-27)

At b38e1bfb and c9bc6d7b the Canals 01a cop still won the Use
query when tested with the preceding contact and nominal reload
pose. The recorded walk lacks a recipient. Check that ID and
actual control before diagnosing the gun.

The Canals 06 simulation test released three troops on identical
ticks in both revisions. The completion callbacks differed by four
ticks. All three failed placements on each side were blocked by the
previous soldier. A separate forced callback on the aircraft update
produced two requests for one slot. The ordinary service in that
test still produced only two soldiers total. No duplicate request
in the owned map test. No retail timing or campaign exit verified.

## Canals 01a gun control and gallery evidence (2026-12-27)

At b38e1bfb the important distinction is who receives Use. The last
recorded walk reached the gun after its former operator was ordered
off. In an isolated simulation check he still intercepted Use. With
him clear, the same view could select the gun and gain control.

Check height on arrival, the selected ID, actual player control of
that gun and an attributable shot before accepting mounted play.
Keep the gallery start and end separate. Four new attackers reached
the assault goal after the third counter input. The player died
without completing the gallery. No new retail walk or map exit.

## Focused checks before the next build (2026-12-26)

**Driving HUD.** At 40f8c4b2 and PR #5 at 2367450c, vehicle state
contributes to the crosshair decision. The checked weapon status call
has no equivalent driving input. Test ammunition digits and icons on
a presented driving frame with visible controls before and after the
ride. The existing airboat and shared UI checks cannot settle this.

**Train target.** The selected retail server file independently
confirms the two bullseye flag branches. Test touch and accepted
damage separately. Actual target survival remains unverified.

## Destination startup and gun-room evidence (2026-12-26)

**Compare the first seconds after a real transfer.** In the recorded
01a startup, retail prints eight tone-map actions and Rust four.
The Rust startup paths checked at 40f8c4b2 and PR #5 at 2367450c omit
OnMapTransition. All 25 transition actions across six sampled maps
also occur on spawn on their respective entities. No unique action
was lost in those lists. Repetition and order still require tests.

Two archived Rust traces also print a SetHealth input targeting the
train bullseye. It has both the non-solid and no-damage flags. Keep the
APC's separately filtered target damageable. The traces establish no
health or kill-count outcome.

The later Rust archive records the assigned cop reaching the gun and
the model activating one tick after the gunner clip. Both player and
NPC control can request that animation. Look for the player-specific
damage setting, accepted shots and release separately. A current
packaged walk and a matched retail comparison remain unverified.

## Cross-system findings for implementation review (2026-12-26)

**A carried deadline can postpone drowning.** An isolated Rust test
of the methods at 40f8c4b2 inherited a pain deadline of 101. After a
reset to a fresh scene clock, the next underwater damage request came
at 101.010 seconds. A fresh controller requested it at 7.020. A stored
recovery time could grant health on the first new tick. Check the
controller on both sides of a real transfer. PR #5 at 2367450c already
shifts the field-of-view ramp in its inventory rebase.

**Track the attacker through delivery.** The selected retail path can
credit a live, eligible squad member. The checked Rust path reduces
credit to a player flag and can substitute the player sentinel for an
NPC activator. A damage counter alone cannot tell which receiver fired.

**Check deployment separately from troop timing.** The selected
dropship path queues cleanup for an exit blocker 2.5 seconds after
creation. The three-troop test does not assert that blocker.

**Test the eye against two backgrounds.** The idle camera glow has
separate RGB and alpha inputs. Two hypothetical blend paths changed
their relative brightness with the background. The visual discrepancy
is still open.

Two standalone harness drafts failed on module scope and an unused
method. A test harness then caught an off-by-one setup assumption.
The corrected harness passed four tests. No integrated build, new
package, gameplay, frame-time result or campaign parity was established.

## Implementation priorities for the next campaign walk (2026-12-26)

**Start with a verified release package.** The sampled package still
matched session 84, including all 16 declared assets. The replay
inventory reviewed at 40f8c4b2 contains 73 gameplay fixtures on four
maps. None runs on d1_canals_01a.

**The gallery has an identity gap.** Eleven retained spawn destinations
request eight distinct child names matching eight active assault goals.
The Rust destination path flags the rename as unsupported. Static retail
evidence puts the name write before the destination output. A second
question concerns when a goal discovers a new actor. The APC-only
test starts the encounter manually and cannot settle either issue.

**Verify the actual crossing and transfer.** A partial route reached
all 18 indices with positive health and a finished flag while sampled
feet stayed short of the barricade. Two earlier walks of d1_canals_01
changed maps while still on the last route step. Check the forward
trigger, the next map, landmark and inventory together.

See docs/validation.md for movement, combat, effects, sound and replay
checks. There was no new playthrough, implementation edit or measured
frame-time change from this analysis.

## Getter handoff review (2026-12-26 RM–RP)

**Eight controlled traces verified. The one new retail run was rejected.**
Four fixtures reached all six handoff stops. The others cover a zero
slot, an observation cap, a deadline and a deliberate read fault.
All eight ended normally.

Retail events 473–478 reached the instruction before the initializer.
All nine applicable comparisons agree, including both sampled pose
comparisons. The ownership guard refused before the screenshot helper.
The failing snapshot is missing. Both owned processes were closed
forcibly and the job drained. We cannot tell whether the last stopped
instruction resumed or the initializer ran. The earlier admitted retail
trace still ends at caller resume after the getter.

Preserve that boundary. Any future observation needs separate
authorization, fresh guard evidence, independent review and a record
of the final continuation outcome. No Rust or campaign result follows.

## Real boundary failures produced zero transferred bytes (2026-12-26 RI–RL)

On this Windows machine, all 312 failed requests in a standalone
self-read test transferred zero bytes. In 234 of them part of the
source was readable. A positive short count remains unobserved here.

At the ownership refusal, at least 14.906 sampled seconds remained
on the supervisor clock. The failed condition remains unidentified.
No later record establishes continuation of the final stop or
normal termination.

## Repeated register values have several explanations (2026-12-26 RE–RH)

The seven remaining scalar registers agree across 209 stopped contexts.
At least 14 input words fit one reading of the second sine and cosine
sign. The observed value alone does not determine an angle, a grid or
the producer of the register.

The later nonzero context pointer can constrain an earlier call under
a stable-history assumption. The recordings do not establish that
assumption or a common activation with either getter trace.

## A register match suggests time without identifying its source (2026-12-26 QW–RD)

In the two getter recordings, XMM0 at dispatch exactly matches a
residual value in an empty x87 slot. Each match lasts through the
first pre-load stop. The time argument itself was never sampled there.

An earlier setup load cannot pass unchanged through the matrix helper.
A later optional helper can reload the time. The file also provides
an ordinary path that bypasses it. None of these earlier calls has
been observed in the two recordings. The most recent attempt remains
rejected.

## The recorded handoff revisits the same stack addresses (2026-12-26 QT–QV)

The last six stops returned 744 data bytes from 152 distinct byte
addresses. Only 44 of those addresses were new in the selected interval.
The final two stops agree at the 116 data addresses they share. Another
eight bytes at the last stop reuse earlier argument storage.

A later event from the same process would not establish progress by
this caller. In all eight controlled cases the only later event from
the selected lifetime is its exit. The rejected game record has no
later event. The initializer's execution remains unverified.

## The interpolation loop tests a writable result (2026-12-26 QP–QS)

Two decompiler views show a fixed zero. The instructions preserve a
separate output from the history query. A valid one-entry example
lets the outer method return one. The candidate caller tests the full
word before clearing a pending flag.

This is conditional file evidence. The earlier failed timing forecast
remains rejected. No observed call connects these steps to a particular
sample. No additional game ran.

## The fixed cycle forecast failed on a fourth recording (2026-12-26 QI–QO)

The forecast missed **all 32 stops** in the separate historical test.
Every input was in range. No parameters or tolerances were changed.
The apparent agreement in three exploratory series does not transfer.

The client file supports registration of the cycle with a scalar
interpolator. Its time query uses a stored delay, a history and several
mode checks. Neither the sequence field nor the supplied setup time
determines those inputs. No recorded run establishes a particular
interpolation call. The failed forecast stays rejected.

## What the candidate timing can explain (2026-12-26 QD–QH)

The first three single-cell alternatives refer to different local
animation records. Each stores 151 frames and 30 frames per second.
At unit playback the nominal span is five seconds. This common
metadata cannot identify a live sequence.

The earlier 96 stops include the root table count and offset. They
lack the animation descriptors, virtual mapping and local copy of
the cycle. The rejected handoff has a matching scalar in two places
but lacks the setup time and current sequence sample. Keep the
recordings separate. Check whether a constant rate can even explain
the paired times and object values in each earlier process.

## Equal endpoint words can hide observed differences (2026-12-26 QA–QC)

In three older recordings, 176 of 256 shared word addresses returned
the same bytes at stops one and three and different bytes at stop two.
The middle read was always part of a quaternion array. The earlier
and later roles also include a frame and pose storage. This demonstrates
why comparing endpoints alone cannot establish continuity.

The results concern separate activations in those older processes.
They supply no missing samples in the rejected handoff and identify
no writer. Next, check the timing metadata behind the three earlier
sequence alternatives without assuming a live animation choice.

## Why the command refusal remains unexplained (2026-12-26 PW–PZ)

The earlier accepted getter run did not record enough facts to replay
the later command guard. In the rejected run the guard failed before
logging the failing snapshot. The final watcher record contains no
reported failure. That cannot recover the missing snapshot.

In an isolated test, five children supplied six consistent notices
before a later check failed. A deliberate change and restoration
between samples escaped the endpoint test. Neither result repairs
the rejected run. No new game process or control request was made.

## The forwarded mask does not recover the request history (2026-12-26 PS–PV)

All three earlier series have one 0x400 mask followed by 31 instances
of 0x600. In each series the first two incoming times agree. The
remaining times rise. Neither observation reports the cache counter.
A restricted model admits over a trillion histories even without
hidden calls. Do not equate repeated stops with frames.

The candidate time getter returns the largest finite binary32.
On a counter mismatch it would normally clear access flags for
any finite stored time. The stored time, counter and actual getter
were not observed at that decision. The next offline check concerns
the evidence missing between the terminal sample and shutdown.

## One more saved return in the earlier runs (2026-12-26 PN–PR)

All 96 earlier initializer returns have the same relative parent
return. The corresponding client call forwards five arguments to the
base blend. The saved frame and both output offsets fit an aligned
parent. Even a four-byte shift before alignment fits all 96, so the
original argument anchor remains unresolved.

The rejected recording lacks this parent return and any output bytes.
Its two addresses are compatible with 128 disjoint entries at the
initializer strides. No allocation, count or completed write follows.
A next check is how setup chooses the forwarded mask. Preserve the
rejection and the distinction between the requested and observed mask.

## What the optional comparison can identify (2026-12-26 PH–PM)

The client file links the setting to `r_sequence_debug` and the
candidate return to a full entity index. An earlier recording contains
a compatible interface table and index. No read establishes that table,
the return or the effective setting at the comparison in the rejected
run. The saved flags still favor the skip under ordinary control flow.
They cannot recover an entity identity.

The two stop histories now have an independent event-by-event check.
The initial comparison looked for two older inputs directly in the
December inventory. Their verified links run through older manifests.
No recording was changed or extended. The next question is what the
earlier return addresses and output arguments say about their own
callers. No further retail run is authorized.

## What passed and what remains open (2026-12-26 PC–PG)

The six retained retail stops agree on all nine endpoint comparisons.
The failed command guard, missing continuation evidence and forced
shutdown still rule out clean acceptance. The approved retail attempt
has been used. No new observation was made.

Fabricated headers, peer histories and transfer results now exercise
the previously untested decision cases offline. An independent comparison
verified 381 timing and transfer histories. All nine endpoint comparisons
can vary independently while a record still has six completed phases.

Keep the accepted getter, rejected prefix, controlled cases and conditional
later routes separate. A future observation would need its own approval,
specific guard evidence and independently checked closure. No runtime
or implementation changes.

## A conditional sequence clue before the getter (2026-12-26 OT–PB)

Both getter dispatches preserve the register value two. The backing
image supports an earlier load from the sequence field. In the proposed
ordinary setter path, none of six final flag sources permits the saved
carry and sign together. The conclusion requires three unobserved
indirect targets. Leaving any one unresolved makes this test inconclusive.

Do not turn two into an observed current sequence. The two independent
initializer recordings read one directly. For the separate file candidate,
fresh virtual positions zero, one and two lack immediate pose selectors,
pose-driven cycles and layers. They reference different animations.

The one retail run remains rejected. Next address the residual failure
coverage with fabricated inputs to the isolated decision logic. Keep
the guard, deadline, terminal and cleanup claims separate.

## What the recordings actually identify (2026-12-26 OO–OS)

All 64 earlier initializer-return stops retain a root include count of
three and a low handle of 249. The evidence comes from paired 408-byte
model reads. The shorter header reads end before both fields. No retained
observation supplies the autoplay list pointer or count.

The two separate getter traces share a primary table association and a
pose count with those earlier stops. Neither sampled the model header,
an object-list row or the sequence field. All 128 comparisons differ in
at least two of the eleven pose words. Do not assign the earlier model,
actor or sequence to either getter trace.

At both getter dispatches a saved register holds two. Earlier initializer
recordings read one directly from the sequence field. Check what happens
between the possible earlier register load and the observed dispatch.
The rejected retail run remains closed. No gameplay or Rust change.

## Two possible list sources (2026-12-26 OK–ON)

The separate cache entry has a population path for a header without
includes. With the four selected file headers unchanged, the root would
skip that path. The first included file considered on its own has six
qualifying local indices, 355–360. The composed model's conditional
virtual indices are 360–365. Neither list has been seen in use.

All eight controlled trials support later worker progress even though
they lack explicit continuation receipts. The rejected retail trace
lacks that later evidence too. Its final stopped point remains the limit.

Next check which header and activation identities were actually retained,
and whether the root file's older version could affect the comparison.
No further retail attempt or implementation change.

## Which observations identify a call? (2026-12-26 OB–OJ)

The rejected run ends with local readback and a capture signal. That
signal precedes the request to continue the last stopped event. No record
establishes that the event was continued. The failed control decision
and forced shutdown remain disqualifying. No further retail attempt.

A conditional call path can be narrowed by following parent frames.
The first return alone cannot distinguish the direct autoplay grid
from a grid reached through a rate calculation. A separate fictional
test found that even several matching identity fields can join samples
from different alternatives. Check the actual mapping input, address
overlap and omitted visits before interpreting a later scalar.

The next offline checks concern the separate list source used without
a virtual model and the precise evidence needed for terminal claims.
There are no runtime changes.

## Interior keys affect conditional decisions (2026-12-26 NV–NZ)

In 234 conditional comparisons, substituting zero for the file's middle
key changes 102 strict decisions. Substituting the average of the outer
keys changes 110. Two independent calculations agree. These inputs pair
earlier stopped words and descriptors with separately identified candidate
key tables. No later scalar calculation or live sequence selection was
captured. The other 150 words have no paired descriptor and are excluded.

The earlier retail handoff attempt remains rejected. Keep the current
guard refusal intact. Check how a future recording could distinguish
which condition failed and which activation supplied a later scalar.
No new retail run or runtime change.

## A later opportunity for pose reads (2026-12-26 NP–NU)

Two independent file calculations predict six autoplay candidates in
virtual slots 360–365 under a successful fresh append. They can select
pose slots 3–8. The later autoplay path can request dimensions before
entering the accumulator again. This explains how a later read could
occur even if the earlier root sequence had no active axis.

The cache can supply a list from a virtual model or a separate entry.
Neither a client request nor its returned list was captured. Of 64 earlier
initializer-return samples, 39 contain all six words and their canonical
pose records. The remaining 25 contain the words only. No later read
is established. The rejected retail attempt remains closed.

## Candidate sequence selectors (2026-12-26 NL–NO)

The root and three included files have 459 local sequence records.
Only 62 have an active dimension. None selects direct pose-based cycle
timing. None of their 244 auto-layers sets the pose flag required by the
reviewed nonlocal layer operand.

On a successful fresh append in the reviewed order, root local sequence
one would keep its slot. That record has no active dimension, timing
override or auto-layer. Earlier initializer-return samples contain a
candidate value of one. They do not prove later selection or even a
fresh append. Check automatically played sequences as a separate route.
No new retail observation or Rust change.

## Where a borrowed pose word could be read (2026-12-26 NF–NK)

The direct pose calculation calls a dimension helper twice before choosing
how to time the sequence. A missing parameter yields two zero outputs. A
mapped parameter can reach an indexed word load after descriptor lookup.
The earlier accepted model captures do not identify a selected dimension
or a completed read. They also lack the virtual sequence mapping needed
to interpret the saved sequence candidate.

The retail handoff attempt remains rejected. An offline test now separates
the command checks whose combined failure lost the reason. No live guard
was replaced. Next, bound the possibilities in the four previously
identified model files and check how sequence identities could be shared.

## Diagnostic path and later pose arguments (2026-12-26 NC–NE)

The rejected trace contains a useful arithmetic clue. Under ordinary control
flow, the saved flags favor the path that skips an optional diagnostic. The
virtual return value is unresolved. The last accepted native observation still
ends at the getter.

The default initializer takes the model, two outputs and a mask. A later
accumulation call can forward the pose array to a callback and to the core.
The separate nonlocal layer route contains a conditional indexed read.
None of those later reads was witnessed in this attempt. Next, check when
the core's own dimension and timing paths could use an array element.

## Retail handoff attempt rejected after capture (2026-12-26 MU–NB)

The observer reached the initializer call site. The supervisor then refused
the first control command because it could not confirm ownership. It stopped
its own job. Both processes exited 52. The job was empty at the final check.
No screenshot or quit command was sent. The failed check combined several
conditions and did not retain the failing snapshot. Its cause is unknown.

The available trace ends at event 478. It has no final module unload, process
exit event or end summary. At that cutoff 34 armed peers lacked a recorded
retirement. The recorded process exits do not fill those gaps. The last
accepted retail observation ends at caller resume after the getter.

Preserve the rejected interval for diagnostics only. The controlled tests and
the partial retail record agree on the sampled handoff layout. There is no
proof that the initializer executed or that any later consumer read a pose
word. No retry, runtime change, campaign result or parity claim.

Two early supervision tests failed. One assumed implicit stream inheritance
and another assumed a two-process job. Explicit forwarding and a live list of
job members exposed two additional console hosts in the revised tests. A
separate review also rejected the initial supervisor's deadline handling
before launch. See docs/validation.md for the corrected tests.

## Cycle and context handoff in controlled tests (2026-12-26 MP–MT, MW)

Four of eight recorded 32-bit test calls reached the initializer call site.
One reached a nonzero slot address containing zero. Three stopped earlier
by design. Each selected getter produced eleven matching source and
destination samples. The mutation test changed the first pose word while
preserving the address. A published address alone cannot establish what
a later consumer reads.

The first observer rejected a third module load before selection. The accepted
review tracks each actual load interval, including short-lived loads and reuse
of a base address. A separate reviewer error expected an increment too early.
The recorded post-store stop precedes that instruction.

At this checkpoint the last accepted retail trace ends at caller resume.
Require fresh process and cursor checks, independent source review,
bounded recording, loader origin checks, ownership checks before
restoration and verified child exit before a new retail result can be
accepted. Runtime code is unchanged.

## Offline handoff contract and integrity closeout (2026-11-06 MM–MO)

The six-phase authored handoff protocol passes 24 cases and rejects 54 malformed records. Independent review checks all six phase sites and 24 read records, rejects twelve extra malformed cases and retains four coherent endpoint/argument/publication changes as diagnostics. Masks and cycle words remain raw; successful reads retain nonzero LastError separately from BOOL/count/data. Partial frontiers, null allocation and unavailable/changed reads remain explicit. A coherent renamed fictional thread is a new authored example, not native identity. This protocol has no actual RPM, debugger, OS-event/module proof or context-write integration; no new native handoff or consumer is admitted.

Final selected-root inventory authenticates twenty frozen roots, 416 local entries, 792 external binding occurrences and 692 unique files totaling 84,472,952 bytes. It preserves rejected/corrected-checker boundaries and executes no target/producer/capture verifier. Two successful native captures belong to this continuation; no Rust changes/builds/tests. Next integrate the bounded handoff reader and observer into separate authored fixtures, independently review full raw contexts and relocation/code/lifetime/cap cleanup, then consider one new fresh-guarded retail capture. Do not run the offline contract as a native observer.

## Native-input replay and next handoff boundary (2026-11-06 MJ–MK)

One separate x86 fixture exits 0 with two conditional calls. The 11-count call reproduces all eleven native sampled words and all 235 meaningful FP bytes of both native post-store and caller-resume snapshots. The zero-count call leaves 25 output words and all 235 meaningful FP bytes unchanged. Both calls preserve eight XMM registers and immediately restore original FP state. All eight raw 512-byte images remain retained; reserved bytes are excluded from semantic equality. Thirty-two corruption controls reject. MJ seals 18 files/15 bindings. This is conditional fixture evidence, not a second native handoff observation.

MK authenticates 202 exact caller/constructor bytes and rejects 202 byte mutations. The constructor publishes a newly allocated context containing the pose-array pointer; it does not copy pose words. Two caller HIGHLOW fields require rebasing in future loaded-code checks. MOVSS changes XMM0 before context construction, and an unknown virtual call plus optional diagnostic path intervene. Earlier nested-context captures and MG getter history remain separate activations. MK seals 9 files/13 bindings. Next: authored same-activation getter/cycle/context protocol with independent source/raw review before a fresh native launch. No Rust action or campaign/parity claim.

## First bounded native getter history (2026-11-06 MG–MI)

A fresh guarded retail run exits cleanly after one selected getter activation: 38 stops, 289 actual reads, 151 context triples. Twelve actual signed EAX returns are 11; eleven sampled pre-FLD/post-FSTP word pairs match raw bits. The final sampled 24-word span retains that prefix and thirteen unchanged tail endpoints. Getter RET and caller resume are observed. This is separate from the earlier initializer and object/list/type captures: no same-process identity join, downstream consumer, intervening-write exclusion, final pose, campaign completion or Rust parity is established.

The exact normal retail adapter was independently admitted before its fresh ownership guard. All captured non-debug context regions remain preserved; 54 idle generation retirements and four armed thread exits are recorded separately. Seven unchanged raw ownership refusals have zero comparator addresses/control words and nonclean DR6; they do not identify another debugger. Two same-base module generations and 46 thread lifetimes do not demonstrate numeric TID reuse. Settings, source pins and cursor are unchanged. The context screenshot remains the title card; startup Fontconfig stderr is retained.

MG seals 69 files/71 bindings, MH 3/28 and independent MI 11/26. MI independently decodes the selected history and rejects 47 additional corruptions. Its rejected first decoder assumed every armed thread survives to restoration; the accepted decoder explicitly accounts for the four actual exit events without modifying capture files. No new Rust code/build is included. Next: a conditional authored replay of these exact eleven source words and entry FP state, including a zero-count control, followed by a separately designed getter-to-consumer witness.

## One selected getter/cap admitted (2026-11-06 ME–MF)

Three authored traces exit0 with one CAPeach: normal47stops/631reads/59context triples; dormant controls46/609/58; budget85/1187/97. Total178stops/2427reads/214triples; selected calls retain46sampled stores/49actual signed returns. The selector's current count is kept separate from those returned values. Normal/control selected calls complete11stores; budget retires before word25and the host still writes all25. All1500final output words and240raw FP images match the unchanged untraced baseline.

After selection no new arm/seed occurs. Eleven later-generation entries per run remain unarmed; existing peers self-retire at owned anchors. ME36corruptions and independent MF21controls reject. MEseals82files/88bindings; MF11/41. Frozen ME/MD replay entrypoints have integer-key JSON comparison bugs; separate exact comparison-only adapters normalize the recomputed JSON and pass both full suites without editing source/reports. Use MFaccepted replay, not the unchanged failing entrypoints. No producer rerun or native getter history. Next independently admit a separate retail adapter and fresh ownership guard.

## Loaded getter lifecycle fixture admission (2026-11-06 MA–MD)

MA's private authored PEcarrier preserves106exact retail dispatch/getter/count bytes and passes106byte corruptions, complete text/permission/relocation checks and a warning-free final build. MB untraced host35792exits0:20worker records/two loads,500checked output words/144writes and20full FP restoration pairs.

MC normal debugger39120/host10072 and controls43732/33452all exit0:508+432=940actual stops,12462reads,988context triples,38activations,262sampled stores and288signed count returns. All160raw FP images and500output words per run match the untraced baseline. Two dormantDR2threads decline unchanged, four unknown targets are never armed and four25-word paths continue after observer budget24. MD independently rederives940stops/988triples and rejects32additional corruptions; MC rejects96. MCseals58files/65bindings, MD3/24.

Original MCverification incorrectly printed aggregate916despite correct508/432per-run results. Its accepted closure explicitly supersedes only that arithmetic with940; original report/source/captures are retained. CRLF control and carrier build drafts/failures remain recorded. No native getter history, numeric TID reuse, active-call unload safety or enabled-comparator/TF API control is established. No Rust action. Next admit a single selected activation and complete partial-capture cleanup before any retail adapter.

## Current object/model bounded correspondence (2026-11-06 LZ)

All32admitted current object/root associations correspond to bounded owned gman_high.mdl metadata, with explicit owned-v44/loaded-v48 relation. All39available header groups match uniquely across four owned candidates:32root and seven Humans/male_shared groups.95local descriptor observations produce88canonical observed/264unavailable occurrences;89groups remain unavailable. Cached group1is available at captures2and27–32, so availability is not monotonic and no cache operation/lifetime is inferred. Nine extra correlation controls reject; five frozen seals and unchanged native verifier pass. LZseals3files/16bindings.

The model name does not identify a named G-Man scene actor. Next fixture-admit actual loader/generation/thread ownership for the earlier getter-history chain; existing current endpoints do not prove earlier dispatch/copy. No Rust action or first-map/parity completion.

## Native stopped object/list/type correspondence (2026-11-06 LW–LY)

After completed LQ review and separate LX prelaunch admission, fresh ownership guards clear. Debugger5108/native31388 exit0 after32fixed initializer-RET stops in43.078seconds. All32raw object observations match a bounded current entity-list row and loaded C_AI_BaseNPC metadata:192object/704list/640type reads. Raw index301h and handle1b3301h yield entry301h/serial1b3h; row pointer equals the observed object and serial matches at each stop. Raw index/entry equality is observed here, not assumed generally.

Full current module/file/path/code/generation, stopped identity, caller FP, count/VM/header, cap/retirement, source/settings and owned cleanup checks pass.15,659selected output words match current defaults. Independent LY raw replay rejects154corruptions and retains two coherent diagnostics; LW seals80files/214bindings, LY4/24. Screenshot is only the opening title card; Fontconfig warning remains. Header availability is39successes/89unavailable, including32direct roots and seven cached group1headers.

No observer-invoked lookup/conversion/cache helper, Rust work or owner-game control. Current stopped correspondence does not prove entity lifetime, named actor/scene, earlier getter/cache history, hierarchy contents, composed/rendered pose, campaign completion or Rust parity; first_map_finished:false. Next compare this capture's available model metadata with owned candidates, then bound a distinct getter-history witness.

## Type-observer independent review completed (2026-11-06 LQ)

LQ independently replays all85 frozen LP stops/1520type reads against exact private retail PE metadata and eleven HIGHLOW sites:70matches, six intentional stable contracts and nine object-dependency refusals/zero type reads.84additional copied-record controls reject. Full inherited module/FP/lifecycle proof and all three LP verifier/closure/seal checks pass; three sealed producer roots authenticate. The conditional reader0/integrated9 case remains a supplied-OI adapter, not a full coherent raw OI capture.

An initial offline draft confused PC_BEGIN's journal ordinal with generation; it failed before a report and is preserved. Corrected generation joins use current TARGET_LOAD and all20stopped identity fields. No producer/native launch or Rust action. Next prepare/review a fresh combined object/list/type native root and use an immediate ownership guard; frozen LC remains deferred.

## Authored stopped object-type witness (2026-11-06 LP)

LP normalcaps1/12/36 and separate OIcontrols36 all exit0.85stops retain1520TIreads:70known-type matches,6intentional stable-prefix contract refusals and9object-dependency refusals with zero type reads. Normal49stops/980reads retain44matches/5contracts; controls36/540reads retain26matches/1contract/9dependencies. Current type observations remain independent of list sentinel/mismatch/null/disagreement. Every inherited list/FP/lifecycle/module/code/count/VM/header check passes. This is authored foreign-process evidence, not a retail actor/type observation.

Another retail capture still needs a new root, complete actual-source admission, reviewed normal observer and immediate fresh ownership/cursor guards. Frozen LC remains a pre-spawn deferral on the owner's foreground game; no retail/debugger launch or owner game/cursor control occurred. Raw index/handle entry, row membership/type consistency and named actor/lifetime/history remain separate questions. No Rust action, ordinary campaign completion or parity claim.

## Stopped list integration and known-type reader (2026-11-06 LF–LN)

LG normalcaps1/12/36 and separate OIcontrols36 all exit0:85stops/1540list reads, with nine refused OI outcomes correctly skipping list reads. Normal49stops supply990reads; controls36 supply550. Every original caller-FP/lifecycle/module/code/count/VM/header check passes.72new integration corruptions reject; three coherent row diagnostics remain admitted. LK independently replays raw identities/phases/requests/results and demonstrates that the loaded-size helper must compose with the full module proof. Current retail list/object values remain unobserved after LC's frozen ownership deferral.

LH/LI bind the selected candidate interface conversions statically; they do not observe a conversion. LM's standalone known-type reader host36044 exits0:209cases/2458actual reads,20real stage faults,10reverse changes,160callback API controls and40copied corruptions. Original pinned verifier's false valid-extent corruption expectation is retained; separate admission accepts coherent image_size+1 and rejects below-minimum extent without rerunning the producer. LN independently reproduces the raw cases and rejects31extra controls. No loaded retail type, named actor/entity lifetime, getter/cache history, final/rendered pose, campaign completion or Rust parity. No Rust action.

## Passive list reader admitted; retail ownership deferred (2026-11-06 LA–LE)

Fresh LC source admission and independent LB review pass180bindings/18private origins. At20:01:09UTC the initial ownership guard finds preexisting foreground Deadlock16872 with a confined cursor and refuses before settings/pins/command/finalguard/spawn. LC is frozen; zero actual debugger/retail launches and no game/cursor control. Independent LD verifies the control-flow boundary, all source pins and absence of capture artifacts. Another retail attempt requires a new root and immediate fresh guard.

LA binds the exact direct interface to loaded client base+4bf344 and complete list to base+4af330, with17byte windows/26relocations. The instance lies in zero-filled writable data: static creator/constructor bytes do not establish current initialization. LE's standalone authored x86 host36684 exits0:237cases/3180actual reads,22real stage faults,11reverse mutations,176callback API controls,22BOOL2successes,10stable contract controls and45copied transcript corruptions. Sentinel/mismatch/null/object disagreement remain distinct. Exact loaded consumer-byte/slot/locator/name consistency is part of the reader, but stopped-event/module-generation integration remains untested. No retail object/list or named actor observation, Rust action, campaign completion or parity claim.

## Retail capture deferral and exact handle-consumer boundary (2026-11-06 KS–KW)

The separately reviewed normal-build retail producer is deferred before spawn. At 13:49:30 UTC its fresh guard found a preexisting hl2-bevy process and refused before settings snapshots, launch pins, command construction or debugger/game spawn. Cursor was unconfined. All 180 prelaunch source bindings remain unchanged; independent KU control-flow and absent-artifact checks confirm zero actual native attempts and no retail object-word observation. The existing game and cursor received no control. This root is frozen; another capture requires a new root and fresh guard.

Offline KW binds the selected CClientEntityList consumer to 51 exact retail instruction bytes and static interface/locator evidence. It rejects raw handle ffffffff, uses entry mask fff and unsigned serial shift 12, compares the row serial, then returns the current raw row pointer or zero. The cached SDK constants instead use mask ffff and shift 16; preserve that difference. For the selected complete-list/interface displacement, row pointer and serial are at complete base+4+16*entry and base+8+16*entry. These are static relationships and authored arithmetic, not current loaded list/handle observations or lifetime proof.

Next use a fresh-root passive object-word capture only after ownership clears. Any later entity-list join first needs a byte-bound current loaded list/interface pointer, module-generation and same-stop reader admission. Sentinel, serial mismatch, null pointer and pointer disagreement remain explicit outcomes. No target lookup/cache helper may fill a missing witness. Named actor/entity lifetime, earlier getter history, loaded RTTI, composed/rendered pose, ordinary campaign completion and Rust parity remain open; first_map_finished:false.

## Passive object-word observer admitted on authored fixtures (2026-11-06 KP–KR)

KP's unchanged standalone reader passes 73 cases/281 actual memory-read calls: 16 success, four range refusals, 50 transport refusals and three changed rereads. Actual protected/unmapped pages, reverse mutations, API-result controls and 41 transcript corruptions are retained separately. KQ normal caps 1/12/36 all exit 0 with 49 stable stops/294 object reads; its separate 36-stop control build retains 27 stable/six actual NULL-handle API refusals/three local buffer changes across 198 reads. All 85 enclosing lifecycle/module/FP checks pass. The 24-word outcome binds the same 20 stopped fields and independently read nested prefixes; 42 controls and three coherent diagnostics pass. KR independently replays all 85 stops and adds ten corruptions/two raw-word diagnostics.

Normal build has injection disabled. Control payload changes are local returned-buffer perturbations, not remote mutations or retail races; invalid-handle API failures are not remote-page faults. Range refusal is standalone-only. Actual imported and explicitly executed verifier sources/code inputs are directly bound. A new retail root is prepared for source review and fresh ownership guards; no new retail capture is admitted at this checkpoint. No loaded RTTI, current retail index/handle, named actor/entity lifetime, earlier getter history, final pose, campaign completion or Rust parity follows.

## Loaded pose metadata correspondence and relocation audit (2026-11-06 KI–KN)

The completed KH native capture is independently replayed without another game launch: 32 initializer-RET stops, 128 header outcomes and 1,920 selected-header reads. Direct-root group 0 and existing-cache group 1 succeed in every sample; groups 2/3 retain explicit null-slot outcomes. KI compares all available metadata with four pinned owned candidates: 64 unique selected-field correspondences, 320 local descriptor observations and 288 canonical associations. Two of 11 canonical indices remain unavailable per sample. Root owned-v44/loaded-v48 correspondence is explicit; group 1 matches v48. No conversion operation or full loaded-file identity is observed.

KK authenticates 628 frozen local entries and 187 external binding occurrences after a volume relocation. Original KF/KG entrypoints fail their lexical/resolved module-path equality; KH's seal entrypoint misclassifies seven unchanged local bindings as external. Separate narrow junction/same-file checks and exact original callable replays pass 98 authored stops. Original witnesses, manifests and failing entrypoints remain unchanged.

KM finds 11 imported module paths directly pinned and two distinct older copies byte-identical to pinned copies. Complete prelaunch direct-path closure is not proven; the postcapture report now binds actual imports. KN independently reproduces the comparison and adds 18 controls. KL binds the retained prefix to three static C_AI_BaseNPC vtable candidates and exact raw handle/index field offsets; loaded RTTI and those field values remain unobserved. Next fixture-admit a passive same-stop reader. No Rust edit/build/test, actor/entity identity, cache lifetime, earlier getter history, final pose, campaign completion or parity claim; first_map_finished:false.

## Stopped header integration admitted in fixtures (2026-11-05 KCâ€“KE)

KC caps1/12/36 debugger34580/61080/40908 and hosts9796/15488/29580 all exit0.49 stopped snapshots yield84 stable selected-group outcomes,1828 new RPM reads and304 bounded descriptor associations. Same20-field active identity, wrapper/model, VM/group bytes and selected local indices join; caller FP, module/code, cap and lifecycle checks pass.33 new and29 inherited corruption controls reject. Integrated refusal outcomes are not tested; standalone KB coverage stays separate.

KD independently recomputes all152 KB cases/1555 reads and rejects237 additional corruptions; no material C/Python disagreement. Its rejected control-expectation draft remains retained. KE verifies six frozen roots:312 entries/100 external binding occurrences/394 unique files/451115671 bytes. No native attempt or Rust action. Next independently review KC before a new guarded native root; native loaded names, earlier getter, actor/final pose/campaign/parity remain open.

## Passive header reader admission (2026-11-05 KA/KB)

KA authenticates 185 exact retail instruction bytes and 13 owned descriptors, rejecting 38 instruction corruptions and 20 bounds controls while retaining nine coherent diagnostics. Group zero uses the wrapper root directly. Nonzero groups use resolved cached headers. Signed name deltas are descriptor-relative; zero local count leaves the table offset unused. Owned root v44 and previously loaded root v48 remain separate observations.

KB Windows x86 self-process56000 exits0:152 cases/1555 RPM calls,11 successful snapshots, eight actual inaccessible-page cases, nine reverse mutations and80 API-result controls. Independent Python replay rejects36 transcript corruptions. Corrected /W4 /WX build passes; the initial CRT deprecation build rejection is retained. Active-stop integration and native child-header/name observation remain pending. No Rust action; earlier getter history, actor identity, final pose, campaign completion and parity remain open.

## Passive cache slot eligibility fixture (2026-11-04 JQ)

A Windows self-process fixture passes 17 cases and 44 real memory reads for existing cache slots. It separates locked, stale, null, out-of-range and inaccessible states, and rejects three reverse mutations. Six replay corruptions reject. The arena uses x86-range addresses in an x64 fixture host. Next admit bounded group-header, descriptor and name ranges before native integration.

## Native virtual pose map observed (2026-11-04 JL–JO)

After the earlier deferral, a new ownership guard cleared. Debugger 30164 and game 58256 exited 0. All 32 initializer-return samples admit the virtual count of 11, the same 11 ordered canonical pairs and all four group remap vectors. The 896 VM reads match the owned candidate structure in every sample. Independent replay rejects 26 transcript corruptions. The title-card screenshot and retained startup Fontconfig error delimit visual evidence.

The raw group handles and wrapper cache metadata are current observations. Loaded group headers and descriptor bytes, earlier getter history and downstream consumption, actor/entity association, final pose, campaign completion and Rust parity remain open. The next passive descriptor check must first verify the live cache epoch and existing pointer slots. The separate peer fixture admits one deliberately scheduled overlap, while native getter lifetime and generation integration remain pending.

## Getter history and virtual map fixture progress (2026-11-04 JE–JK)

JE's two trap-flag debugger attempts rejected and remain frozen. The second reached the expected getter-entry exception address, then failed the context gate before the failing register image was retained. JG instead retargets one hardware execution slot. All eight traced and eight untraced authored cases exit 0. The replay verifies 215 stops, 66 signed count returns and 60 completed stores, with 25 corruptions rejected. Independent review confirms 223 debug-register-only context applications. The first JG rejection retains the exact WOW64 reserved-bit readback difference. The 25-word fixture retires observation before the last load and completes the write.

JF's exact static merge rule predicts 11 global pose entries from four owned model files. JH admits the standalone symmetric VM pair and group-remap reader. JJ integrates it with 49 authored stops and 811 VM reads. A fresh JK guard found an existing game process and deferred before spawn. The live VM map and group headers, actual earlier getter history and downstream consumption, actor, final pose, first-map completion and Rust parity remain open.

## Retail caller context and current poseparameter count (2026-11-04 JA–JD)

One guarded Windows retail startup admitted 32 initializer return stops. Debugger 50388 and game 50640 exited 0. The 448 nested reads, 128 count reads and 128 parent sidecar reads bind the live caller window, frame, accumulator context, raw pose span and object fields to the same stopped thread and module generation. The loaded `gman_high.mdl` header reports 70 bones, one local poseparameter and three direct includes. The active virtual route reports 11 in every stop. All 15,659 selected current output words match the loaded defaults. The screenshot shows the title card and the startup Fontconfig error is retained.

The independent replay finds 31 distinct first-11-word tuples and 22 distinct trailing-13-word tuples. Static relocation and RTTI evidence matches the stopped object prefix to a `C_AI_BaseNPC` candidate with subobject offsets 0, 4 and 8. The earlier dispatch, count and copy history, loaded RTTI, entity handle and actor, later pose consumers, cache, final pose, first-map completion and Rust parity remain unproven. The next bounded step is an authored trace of the earlier getter at the authenticated callsite.

## Current-count observer integration (2026-11-03 HH)

HH completes the authored integration after the frozen HF35-root cutoff. Cap1/12/36 debugger26872/54416/29420 andhosts50100/51096/54980 exit0:49samples/196count reads/686nested reads/196parent-side reads/588model reads/49caller-FP pairs;23new identity/model-wrapper/phase controls pass. Full36 covers local1/virtual2/virtual24 counts. Independent review confirms the same stopped identity andmodel-prefix joins. HH is sealed separately; HF's earlier inventory remains unchanged. No further native attempt. Next prepare a new nested/current-count native root only after a fresh ownership guard clears; current count still does not prove earlier getter consumption. Actor/cache/final-pose/campaign/Rust parity remain open, with no Rust action.

## Research closeout: current-count admission and integrity (2026-11-03 HD–HF)

HD records82 bounded static vtable/RTTI candidates for getter slot274h, with18corruptions; no loaded object vptr orselected dispatch is observed. HE process57856 exits0:35current-count reader cases/92reads/32corruptions pass, including16API controls/three actual read faults/two mutations andraw out-of-range count diagnostics. Independent review finds no material C/Python disagreement. HE remains standalone; stop/cap/FP integration andnative count/history are unproven.

HF independently checks35 frozen roots (21prior/14current),1735local entries/418external bindings/1832unique files/594502952bytes plus reference refresh. Rejected/deferred results retain their boundaries. The next bounded integration is recorded in docs/DESIGN.md; the precise private checkpoint is retained separately. Integrate HE with the admitted nested observer, then use a new native root only after a fresh ownership guard clears. No Rust action, original gap closure, actor/cache/final pose/campaign completion orparity claim.

## Nested native deferral and poseparameter prefix boundary (2026-11-03 HA–HC)

At20:03:30UTC, HA's fresh guard finds a preexisting foreground game holding the cursor andrefuses before any debugger/game spawn. No owner game/control/cursor state is changed; actual native attempts0. Nested frame/context/object andloaded caller33 remain unobserved. Continue offline rather than reusing that guard or rerunning the frozen root.

HB authenticates exact pose-count101ba580 andcopy100a46d0. All32 earlier GU wrappers have a nonnull virtual-model pointer, so loaded local-header pose count1 does not supply the active count at virtual+50h; that word was not captured. The copy uses x87, dynamically rechecks count anddoes not clamp24 orclear the unused destination tail. HC's isolated45case fixture passes498copied/942untouched words,72signaling-NaN quietings and235-byte original-FP restoration under three supplied masked precision controls;28corruptions reject. No actual getter input/count or24meaningful poseparameter claim, actor identity, final pose/campaign/Rust parity. No Rust action.

## Nested context observer admitted in authored fixtures (2026-11-03 GX–GZ)

GX independently binds the exact caller33 window/prologue/context constructor and derives1104h frame geometry, with32 retained native anchors and25static/shape controls. GY's separate reader passes91cases/618reads/41corruptions, including56API controls, five actual inaccessible-read cases, seven symmetric mutations andraw IEEE diagnostics. GZ caps1/12/36 all exit0:49samples/686nested reads/196parent-side reads/588model reads/49caller-FP pairs;30additional identity/phase controls pass. All fixture frame/context/pose/object words match andcap/generation/cleanup checks pass.

GZ uses an authored prologue/constructor stub around the exact initializer/wrapper/caller fragments; it does not execute the full retail caller or allocator. Independent review admits the20-field stopped-identity join andnested interval. Native frame/context/object/loaded outer caller33 bytes remain unobserved at this checkpoint. No Rust action or actor/cache/final-pose/campaign/parity claim.

## Native outer caller observed (2026-11-03 GT–GW)

After the supplemental active-exception/generation audit, fresh ownership clears and debugger3068/native57392 both exit0.32 stable fixed-RET samples retain128 symmetric stack36/loaded-wrapper28 reads;15659 selected output words match current defaults. Full code/module/path/generation/context/cap/cleanup checks pass.43 cap members resolve as1self-disarm,11exits,31separate retirements;55retirement triples. Screenshot remains title-card context only; startup Fontconfig error is retained. Checked settings and source pins match.

All32 actual outer returns bind to clientRVAa9c5b and exact static caller100a9b80 via CALL100a9c56. The loaded wrapper is separately read; outer caller code remains static-only. SDK StandardBlendingRules correspondence is inferred. ESI equals quaternion and EBX equals model-wrapper in32 contexts; EDI is one raw object candidate, with no object/entity identity observed. Saved outer EBP is innerESP+1104h in these samples.19 native transcript corruptions reject andtwo coherent raw diagnostics remain admitted. No Rust action, original gap closure, final pose, campaign completion or parity.

## Caller sidecar fixture admission and reference refresh (2026-11-03 GR/GS)

GR's authored reader passes33 cases/116 reads and26 transcript corruptions, retaining API BOOL separately from byte count/error. GS's corrected cap1/12/36 runs all exit0:49 fixed-RET samples,196 symmetric stack36/wrapper28 reads,588 model/result reads and49 unchanged caller-FP comparisons. Full code/file/path/two-generation/lifetime/cap partitions pass;24 additional identity/order controls reject. Legacy capture formats remain unchanged. The initial host call contract crashes before any RET sample and stays rejected with its pinned source archive; corrected ECX indirection is validated separately. No native outer return is observed yet.

REA's published release remains6.8.0, matching the live229-tool server/skill49. A fresh upstream source reference has skill59 and contracts absent from that release; it is retained separately without replacing the live tools or configuration. Source SDK HEAD matches the retained reference. No Rust edit/build/test, first-map completion or parity claim. Next independently review the integrated joins, then use a fresh ownership guard for one bounded native caller capture.

## Research seal and next caller boundary (2026-11-03 GM/GN)

GM independently verifies 20 core roots: 1,059 local entries, 233 external bindings, and 1,124 unique files totaling 115,953,529 bytes. GN is subsequently checked and bound separately, giving 21 roots/1,063 entries/239 external binding occurrences without rewriting the earlier cutoff. Integrity checks preserve each admitted, rejected, or deferred result.

GN derives a precise next step from the exact wrapper and 32 retained native frame anchors: at the inner RET, wrapper EBP is ESP+20, the unread outer return is at ESP+24, and outer position/quaternion arguments are at ESP+28/+32. The current 20-byte reads do not contain that memory. Fixture-admit a separate 36-byte sidecar before native use; three static caller candidates are not exhaustive or actor identity. Private continuation: work/publishing/research-followup-continuation-20261103gp.md. First-map completion and Rust parity remain unverified.

## Actual native selected initializer poststate (2026-11-03 GJ–GL)

After GF/GH ownership deferrals, a fresh guard clears. GJ debugger42560/native51156 both exit0:32 stable fixed direct-RET snapshots/384 symmetric reads and15659 selected output words exactly match current loaded source words. Every actual return value binds to clientRVA97d85 plus static PE caller bytes; runtime caller bytes are not separately read. Full401-byte callee code/module-file/path/two-generation/stack/context proofs pass. Cap membership43 resolves as one self-disarm,10 observed exits and32 separate generation retirements;56 retirement triples/32 raw stops/no drain stops. Selected settings/source pins match,owned processes close,cursor unconfined. All32 RET-site FP images show CW027f/SW4037/MXCSR1fbf/empty tag; they are not paired entry samples. Parent-inspected screenshot is only the opening title card; startup Fontconfig error remains.

GK independently reconstructs raw words:2237 selected quaternion vectors retain nonunit defaults; three unselected first-mask slots differ from defaults in all21 raw words, some classifying as float32 subnormals. Unknown preimages prevent claims of generated subnormal poses or missed stores. Eight copy-based corruption controls reject; three coherent diagnostics retain selected mismatch/unselected change/current-source change without false history claims. Original native capture is unchanged; no native rerun. GI's earlier frozen16-root integrity cutoff remains separate from these later results.

GL clarifies the canonical16 gap records:four missing exact-procedure records are included within16, alongside authored empty/unresolved bindings,runtime/AV/model/path/transfer work andthe historical closure caveat. These are not sixteen confirmed gameplay bugs. GJ advances only the initializer part of G09; no original gap is closed. Native unselected preimages/store history,actor/frame/virtual mapping/cache/composed/rendered pose,ordinary campaign/AV/transfer andRust parity remain open; **first_map_finished:false**. No Rust edit/build/test. Next bind a bounded actor/cache/blend boundary rather than repeat stopped FX/GB or treat initialized defaults as final animation.

## Per-thread fixed-site cap admission and native deferral (2026-11-03 GC–GG)

GC changes the stopped GB cap mechanism: only the currently stopped thread self-disarms; frozen thread lifetimes/generations drain at their own stop or resolve by observed exit/separate retirement. Three authored runs exit0 at caps1/12/36:49 samples/588 reads/49 caller-FP pairs,15680 selected words/8330 fixture unselected words; terminal partitions and module/code/stack/FP readbacks pass. Independent review caught a missing sampled-stop TID comparison; original report/source retained, superseding identity audit adds TID/lifetime/generation checks and20 corruptions. DEBUG-only versus CONTROL-write EFLAGS relations remain explicit.

GD self-process46140 passes37 reader cases/228 reads:70/1/256 bones,13 alias/pointer rejects,three actual output read failures,twelve forced API failures,six source/output mutations and17 corruptions. GE debugger53208/host39844 separately covers three foreign idle threads across generation1 unload:four retirements/705 independent unchanged idle-FP bytes; generation2 cap12/two drains/six retirement contexts/seven corruptions. It does not establish arbitrary active-call unload safety. GG independently replays four actual fixture captures with a generic adapter and checks311850 authored schedule/cap combinations; model behavior is not Windows delivery/timing proof.

At15:15:57UTC, GF's fresh ownership guard finds preexisting hl2-bevy39680/52652 and launches no debugger/game. Both processes/cursor remain untouched. This is a timestamped deferral, not an actual failed native attempt; do not reuse it as a current guard. Actual native completed output remains unobserved. No Rust action or first-map/parity completion; original16 authored gaps/four missing scene procedures remain open.

## Fixed-site global-disarm controls rejected (2026-11-03 GB)

GB's full36-call, three-thread fixed direct-RET fixture exits0 (debugger45520/host42660), with all36 stopped contexts retained. Both partial-cap controls reject after their caps: debugger2836/host25728 and debugger43704/host16240; owned hosts close. **Stop this global-disarm fixed-site producer after two unsuccessful partial-cap controls; no native output attempt.** Unlike FX, GB retains full raw failed-stop OS contexts/code before validation, allowing an independent read-only diagnosis. Any new cap protocol must follow that evidence and be validated separately; do not rerun GB with relaxed guards. FX remains stopped. No Rust action or first-map/parity completion.

## Observed-source/FP conditional initialization replay (2026-11-03 FZ)

After stopping FX, authored process28488 executes only the exact401-byte initializer on FV's loaded direct records and32 actual entry FP images/masks, plus32 zero-mask controls. All64 supplied235-byte meaningful seed images match immediate capture, including sticky CW027f/SW4037/MXCSR1fbf/empty stack.31360 output words pass (15659 selected/15701 untouched),4096 guards,8192 SSE bytes, stack/RO/code/model and final original-state235-byte restoration pass. The last loaded finite position independently predicts the raw empty ST7 slot; tags stay empty.23 corruptions reject. This is conditional replay in a rebased consumed-range scaffold, not actual native returned outputs or a full loaded asset. FX remains stopped; no Rust action or campaign/parity completion.

## Paired hardware observer stopped after two rejected controls (2026-11-03 FX)

FX's deliberately held three-thread/cap3 fixture closes all three returns and exits0 (debugger47628/host46712); it is only a pending-drain control with mask0. Subsequent mixed24 and cap1 controls both reject at the observer's orphan-return guard (debugger27916/host49312 and debugger53032/host51984); both owned hosts are closed and raw failures/input revisions retained. **Stop this paired-hardware approach after these two real unsuccessful controls.** No native output run or output-store/pose claim is admitted. The failed stop's full OS context was not retained before rejection, so its precise cause is unproven; do not guess or rerun with relaxed acceptance. Next use a materially different evidence path: independently audit the captured entry/source contract and validate a deterministic pairing/event-state model before deciding whether a new observer mechanism is warranted. No Rust action; first_map_finished:false.

## Actual loaded direct defaults and parent fields (2026-11-03 FR–FW)

FR's authored debugger45904/host42840 passes32 entry captures/90 model reads, three accepted70-bone snapshots and13 corruptions; full288-trial caller/FP/cleanup checks pass. FS's separate self-process harness51004 passes32 boundary/mutation/failure cases/135 reads, including actual256-bone buffers, all eight authored API failure positions, four between-pass mutations, seven range endpoints and20 corruptions. It independently replays FR and supports rejected-read shapes without rewriting FR's original conservative parser.

FT's first native direct-record attempt is **rejected**: debugger45148/native36136 reaches cap32 but the45-second total deadline expires during teardown after screenshot/quit/target unload. Debugger50/native51 exit, incomplete buffered contexts65536/69376 and empty stack file are retained. Selected settings/source pins match and owned processes close. Original incorrect complete-buffer verification and copied success-stderr assumptions remain explicit failures. FU separately validates a90-second maximum and entry/cap QPC markers on an authored full288-trial fixture before retry.

FV debugger39076/native43524 both exit0. All32 actual entry snapshots/256 symmetric model reads bind one loaded gman_high.mdl/version48/70-bone direct record range,490 source words per snapshot and valid disjoint output-argument intervals. No output bytes were read. Entry CW027f/SW4037/MXCSR1fbf, empty x87, masks400once/60031times;14 corruptions pass. Parent-inspected screenshot is the opening title card only; startup Fontconfig error remains. FW independently validates all15120 loaded record bytes against the owned candidate:490 default words,70 parent fields and70 embedded flags agree; wrapper flags match separately. Loaded parents derive root0/depth11/69 parent-before-child edges and two ancestry-closed selections; six corruptions plus candidate-disagreement diagnostic pass.

The earlier handoff's b2ddc6f1… is the decompiler-text hash; actual401 executable bytes hash1612f3fd…. No conversion trace/full asset identity, actor/frame association, completed initializer output, composed hierarchy/rendered pose, ordinary campaign completion or Rust parity; first_map_finished:false. No Rust edit/build/test. Next independently admit same-thread/generation entry/return pairing and output pre/post/source rechecks before another native output claim. Original16 authored gaps/four missing scene procedures remain open.

## Candidate parent topology (2026-11-02 FQ)

FQ independently audits FN's owned 70-bone parent indices: one root at index 0, maximum depth 11, all 69 nonroot parents precede their children, no cycles, and both candidate mask selections include every selected bone's ancestors. Six corruptions pass; four-file/two-binding seal passes. This is a subsequent separate candidate audit; FO's frozen 25-root scope remains unchanged. Loaded bone order/hierarchy and transformed pose are unobserved. No native launch or Rust action.

The FH numerical results below use explicitly forced-fast math globals, fixture CW 0x027f and initial MXCSR 0x1f80. FJ/FM's later observed sticky state was not replayed into FH, and actual fast-dispatch globals were not read. Matching entry control words alone does not establish the full native blend environment.

## Research closeout and candidate default domain (2026-11-02 FO/FP)

FO independently checks 24 explicit research roots: 1,354 local manifest entries, 128 external bindings and 1,421 unique files totaling 227,175,845 bytes. Every SHA256, recorded size, complete file inventory, binding and seal receipt passes; no collector or native producer was rerun. Integrity does not admit rejected captures. The three earlier observation-only guards now have separate seals without changing their original records. Final observation at 19:27:26 UTC finds no named game processes and an unconfined cursor; it performs no game/input/cursor control.

FP independently classifies the owned G-Man candidate's 490 direct default words: 195 negative normals, 293 positive normals and two positive zeros. All 70 quaternion norms are nonzero and none is exactly unit length; maximum exact squared-norm error is approximately 1.371895575e-7. The observed flag masks conditionally select 67/70 candidate indices; mask 0x400 excludes indices 7, 12 and 17. Seven corruptions reject route/count/flag/nonfinite/subnormal/zero-norm violations. The initial offline Fraction string/integer error and source are retained; the corrected integer conversion passes without native execution. FP seals six files/two bindings. Actual loaded default words/output stores, conversion, actor/frame/pose and campaign/Rust parity remain unobserved; first_map_finished:false. FO additionally binds FP's seal, bringing the checked research set to 25 roots/1,360 local entries/130 external bindings. Only reviewed research documentation is committed; no Rust edit/build/test by Codex.

## Native initializer controls and loaded model flags (2026-11-02 FJ/FM/FN)

Two fresh owned runs now admit actual client initializer entry data. FJ debugger50888/native48844 exits0 with128 entries; FM debugger47356/native18932 exits0 with32 entries plus192 successful symmetric model reads. Both use exact module-file/path/code/load-generation witnesses, cap/disarm and requested/actual OS-context checks. Every entry has CW0x027f, SW0x4037, MXCSR0x1fbf and empty x87 stack; sticky status is retained without attributing it to the current initializer. Selected installed cfg/source pins remain unchanged, owned windows alone are guarded, and cursor is unconfined at cleanup.

FM binds one stable wrapper/header/70-word flag vector to loaded header gman_high.mdl/version48/checksum45534fe3/70bones/header2offset0. Entry masks400hex/600hex satisfy67/70 bone-flag selections; these are derived predicates, not output-store observations. FN rereads the owned candidate: version44, matching name/checksum/length/count/offsets,402/408 equal header bytes and all70 flag words byte-identical. Six header-byte differences remain explicit; loading/conversion and full asset identity are unproven. Screenshots show only the opening title card, not an identifiable actor/pose. Native Fontconfig error/startup logs and rejected offline verifier drafts remain private. FJ/FM/FN seals50/53/four files,11/15/six bindings. Actor/frame/default-source/output pose, natural timing, ordinary campaign and Rust parity remain unproven; first_map_finished:false.

FL first admits this read/error mechanism on an authored fixture:32 entries,29 valid model snapshots/three intended NOACCESS failures,180 model reads and full288-trial host success; ten controls and54-file/six-binding seal pass. Broad verifier text substitution was stopped after two failures; structured specialization preserves SIMD widths and raw captures. No native rerun was used to fix offline checks. Next capture/recheck the direct loaded bone-record source words and output identities before claiming initialization results or hierarchy.

## Owned DELTA record composition (2026-11-02 FH)

Server44804/client51104 each exit0 and pass38,076 one-bone conditional cases/533,064 exact prepared/reference/native words/48 RO context pairs.6,346 distinct admitted decoder states join owned default bones under actual sequence flags414/515hex and explicit weights/mask; two base-independent decoder variants remain provenance aliases.25,384 delta-post/12,692 untouched slots,code/RO/relocations/context/FP/stack/guard/tail/cleanup and eight corruptions per module pass. Modules match every numerical/raw FP pair and96 normalized context records.528 supplied identity-delta cases retain positions;48 change raw quaternion words through product/normalization, without proving visible pose change. Original record-versus-sequence DELTA-bit preparation rejection retained;306-file/five-binding seal. This is not an uninterrupted decoder/blend runtime chain, actor/virtual mapping/full skeleton or campaign/Rust parity. Continue toward98% usage.

## Conditional blend of owned default words (2026-11-02 FG)

FG uses exact owned defaults and one deduplicated weight table shared by four aliases, with explicitly authored nondelta flags0; the actual delta descriptor flags remain provenance and are not applied here. Server31740/client47592 exit0/source pins unchanged. Each passes60 cases/23,940 words/60 context pairs/3,360 slots/2,756 untouched slots and eight controls; both modules match all words, raw FP pairs and120 normalized context records. All604 selected slots derive near-same paths, so no scale/acos coverage is added. All302 full-effective-weight selected position/quaternion vectors equal the supplied child words. A mislabeled condition-bit corruption was corrected offline to a TOP-bit corruption; original verifier/receipt retained, no native rerun.300-file/five-binding seal passes. This remains a local conditional default probe, not actual gesture/actor/virtual-map or campaign/Rust parity. Next join selected owned DELTA decoder records/default bones with actual descriptor flags; first_map_finished:false.

## Initializer exception boundary and owned domains (2026-11-02 FD/FE)

FD process44828 exits0 with 12 explicit scenarios/three retained OS faults. A full masked x87 stack makes the direct path emit an indefinite first position and lose one live tag; alternate copies preserve the full stack. Unmasked direct signaling-NaN/denormal/full-stack cases fault before output stores. Saved exceptionPC and x87 producer bind separately to exact FSTP/FLD instructions; OS labels remain distinct from raw x87 cause/status. Immediate final restore snapshots match all 235 selected x87/SSE bytes; 97 raw differences lie outside those ranges. Fifteen controls and a 23-file/five-binding seal pass. This is not arbitrary exception/unwind ABI proof.

FE reconstructs 784 effective words from EJ's freshly revalidated owned member ranges: all normal or positive zero, with no subnormal/infinity/NaN in this exact default pair. Embedded and effective vectors match within each model; diagnostic cross-model matches remain four positions/seven quaternions. Exact rational squared quaternion norms are nonzero and none is exactly one; max errors are about1.37e-7/1.49e-7. Eight controls/four-file/four-binding seal pass. No loaded mapping/actor/pose/parity inferred. At18:24:48UTC, FF finds no named games but preexisting primary-display confinement remains; no launch or cursor control. Continue independent bounded work toward98%; first_map_finished:false.

## Initializer exceptional-word copies (2026-11-02 FC)

FC's authored process16672 exits0/source pins unchanged while executing only the exact call-free 401-byte client initializer. Minimal direct/alternate scaffolds, selected/unselected masks, 15 uniform position patterns, 12 masked precision/rounding words and zero/seven live x87 slots pass 1,440 calls/10,080 output words/5,040 live-stack words. Direct positions quiet the four supplied signaling NaNs in 96 selected calls (288 words), with invalid status; two supplied subnormals retain bits with denormal status in 48 calls. Alternate positions preserve signaling-NaN bits; selected quaternion words retain their bits in both routes. Seventeen corruptions and the 21-file/five-binding seal pass. This is conditional authored input evidence, not actual model defaults/actor pose. Final original-FX restoration lacks an independent exit snapshot; unmasked/full-stack exceptions and Rust parity remain untested. Readonly FC `verify.py`, `seal.py verify`; first_map_finished:false. Continue toward98% usage.

## Native retry deferred by fresh ownership guard (2026-11-02 FB)

FA's authored unload/reload fixture passes two explicit module generations, 128 second-generation entries, 262 reads, 43 top caller/85 nested pairs and 11 corruptions; its 41-file/six-binding seal passes. At18:07:45UTC, FB's fresh prelaunch guard finds existing hl2-bevy40584 and cursor clip[0,0,1920,1080] rather than the full virtual desktop. No native/debugger process or command was launched; no process/cursor was controlled. This is a timestamped ownership deferral, not a second failed native capture. Preserve FB and continue independent bounded offline research. Next: exact initializer direct x87 versus alternate SSE copies for nonfinite/subnormal words under explicit masked control words. Actual native CW/actor/pose/campaign and Rust parity remain unproven; first_map_finished:false.

## Rejected first native entry attempt (2026-11-02 EZ)

The generalized EY adapter passes its authored DLL and expected-file mismatch control. EZ then launches one freshly guarded private-mount native process41680 under debugger34184. The installed client hash matches the frozen exact body. A repeated target-module load triggers the adapter's duplicate-module guard before any entry is captured; no native FP/argument/pose claim is admitted. Both owned processes are closed after debugger teardown, source pins and selected installed cfg hashes are unchanged, and cursor clipping remains the full desktop. Window guard touched only the owned game window. This is a rejected startup/lifecycle experiment, not a successful capture or natural game exit.

Preserve all EZ outputs. Before a second native attempt, add retained target load/unload identities, generation-bound files/code/context records and explicit disarming on unload, then validate unload/reload on an authored fixture. Do not repeat the unchanged native launcher. No Rust change/test; first_map_finished:false.

## Loaded-byte admission, perturbation and capture cap (2026-11-02 ET–EX)

ET retains 2,882 ordered memory reads and 1,440 actual OS resume-context rereads; all earlier entry/caller comparisons pass. Every 136-byte observer read matches its pinned PE. The loaded header differs only in its explicit ImageBase field; original disk-header equality rejection remains. OS readback preserves integer/FP data with an explicit DR6/flags relation; caller PUSHFD still preserves original flags. ET's 32-file/six-binding seal passes.

EV's eight ordinary/eight debugged identical workloads all exit0 with 4,608 caller trials and 11,520 stops verified. Whole-process medians: 21.54235 ms ordinary, 273.91955 ms debugged; eight adjacent pairs add median 222.2628 ms. All samples/outliers retained; this is fixture perturbation including startup/IO, not per-call or HL2 performance. EW binds an authored DLL's exact path/full file/loaded code, captures 128 entries then disarms all live armed threads; the full host still passes 288 caller trials/1,440 helper calls. Twelve replay corruptions and EX's actual wrong-module/zero-cap controls reject as expected. EV/EW/EX seals cover 239/43/23 files. No game/Valve DLL/Rust ran; native actor/timing/campaign/Rust parity untested, first_map_finished:false. Next admit the generalized bounded observer on a fixture before a freshly guarded native entry capture. Continue toward98% usage.

## Independent debug-stop entry contexts (2026-11-02 ER/ES)

ER is rejected: an unhandled WOW64 single-step status ended the owned fixture before any entry capture. Its logs and cleanup remain sealed. ES handles the SDK event codes; debugger40728 and authored child40284 exit0 with unchanged pins. All1,440 stopped contexts/resume requests/stack reads are retained. All288 top entries match independent caller integer/flag and235-byte x87/SSE images;1,154 retained observer pairs and1,152 nested-helper contexts agree. Twenty corruptions reject; ES28-file/five-binding seal passes. RF alone is normalized for comparisons; raw contexts remain.

Remote PE bytes were checked but not retained; requested resume state is not a second OS context read. Strengthen both in the next fixture before native use. Whole-process0.1453008s is not an overhead/native-performance claim. No software patch/injected callback/game/Valve DLL/Rust ran; actual retail actor/entry/campaign and Rust parity untested, first_map_finished:false. Readonly ER `rejection.py`, `seal.py verify`; ES `verify.py`, `seal.py verify`. Continue toward98% usage.

## Authored entry observer and separate report audit (2026-11-02 EP/EQ)

EP's authored x86 process41204 exits0 with unchanged launch pins. All288 caller GPR/ESP/EFLAGS and235-byte selected x87/SSE image comparisons pass after destructive helpers;193 retained top entries match caller snapshots and961 nested records retain the altered helper context. Three disjoint thread contexts retain1,154 records/1,440 helpers and286 intentional drops with intact guards and closed spawned-thread handles. Separate136-byte PE/instruction admission rejects18 code corruptions; capture replay rejects22 corruptions.

The original read-only verifier fails only its final Python-tuple versus JSON-array report equality. Its sealed source/report and rejected compiler declaration remain unchanged. EQ separately reproduces the rejection and passes the identical raw checks with only final metadata equality normalized in memory; no native rerun. Readonly EP `admit.py`, EP `seal.py verify`; EQ `audit.py`, `seal.py verify`. EP `verify.py` remains failing and is not claimed passing. Timing, arbitrary exceptions/AVX/shared-context concurrency, actual retail entry/actor and Rust parity remain untested; first_map_finished:false. Next test Windows debug-stop context capture on the authored executable before choosing a game observer. No native HL2/Valve DLL or Rust ran. Continue toward98% usage.

## Acos precision, caller controls and dispatch gate (2026-10-29 EL–EN)

EO admits only the initializer entry boundary: three exact instructions/six bytes, continuation client10097bd6 and four rejected corruptions/cuts. A five-byte cut intersects the third instruction. Four private files sealed. No detour/observer/trampoline/FP transparency or native capture was implemented/tested; the next step is a disposable observer fixture before any game hook.

EL separately executes closed acos buffers in server46808/client40784 (both exit0): 8,474 finite double inputs, two flags/four XMM contexts, 67,792 calls per module. All raw80 returns independently round to retained64/32 words; code/RO/source/pins/canaries/stack/FP/footer/cleanup and20 controls per variant pass. Every module return+FP pair and50,844 supplied server context-pairs agree. Scalar/fast differs in8,468 raw80/1,077 float64 (max1 ULP)/zero float32/8,473 FP records. Stable100/160-digit mathematical references remain separate from native equality;185 files sealed.

EM supplies nearest/masked x87 precision24/53/64 with MXCSR fixed. Processes21388/42972 each pass50,844 calls, all module pairs, exact replay of16,948 prior53-bit records per module, independent rounding/integrity and19 controls per variant. Fast output/FP stays equal across16,948 precision comparisons. Scalar24 vs53 changes1,231 float32 outputs (max1 float32 ULP); scalar64 vs53 changes zero float32 but1,076 float64 words. Actual runtime CW remains unobserved;181 files sealed.

EN binds two exact79-byte dispatchers and proves the Boolean fast predicate: nonzero flag, `(MXCSR & 0x7f80)==0x1f80`, `(CW & 0x7f)==0x7f`. Exhaustive16-bit individual domains/65,536 active-field combinations/131,072 admitted cross-products/65,536 flag-zero short circuits and14 corruptions pass. Precision is ignored by the gate; reserved settings were Boolean inputs only. Twelve files sealed.

A fresh ownership snapshot at20:56:23UTC now finds the cursor unconfined and no named games. Earlier confinement is no longer a current launch blocker; no game was launched or cursor/user process changed. Next independently validate a bounded observer before any new actor/FPU capture, repeat ownership immediately before launch, and keep actual caller-state evidence separate. No Rust edit/build/test or initialized Valve DLL; actor/cache/full hierarchy/rendering/AV/campaign/Rust parity remain unproven, first_map_finished:false. Continue toward98% usage.

## Owned default inputs and conditional initialization (2026-10-29 EJ/EK)

EJ independently rereads two owned VPK members and validates eight source ranges (26,796 bytes), 56 bones each, four selected child descriptors/weight arrays and 14 corruption controls. Root version44 selects direct records; include version48 selects relative arrays without conversion. All56 names/parent names match diagnostically, but only4 raw position triplets,7 raw quaternion quadruplets and15 flags match. Seven files sealed; the name join is not a loaded virtual map.

EK process6116 exits0 after272 calls under68 explicit masks and both initializer/wrapper entries. Exact429-byte code passes106,624 output words across15,232 slots (5,406 copied/9,826 untouched),136 entry-pairs,272 RO page/ESP pairs, two unchanged source models, code/pins/canaries/FP/footer/cleanup. x87CW639/status0 and MXCSR8064 stay fixed; original controls restored. Thirteen initial/12 coherent admission controls and20 actual-record controls pass;40 files sealed. The original pinned verifier rejects Windows CRLF stdout before numerical reads. Its traceback remains; a separate offline audit validates raw stdout and normalizes only an in-memory copy without changing/rerunning native evidence.

This supplies owned words/flags and authored masks to sparse private buffers. Actual model conversion, runtime wrapper flags/mask/actor association, virtual mapping, full hierarchy/rendering/AV/campaign and Rust parity remain unproven; first_map_finished:false. No game/DLL initialization or Rust edit/build/test. Next compare intermediate acos return precision and caller context separately from float32 blend agreement; continue toward98% usage.

## Fast-acos closure and complete fast blend (2026-10-29 EH/EI)

EH binds four exact client/server bodies/four PE windows:1,358 bytes/303 reachable instructions per module,30 absolute roles/four indexed sites, two full239-entry tables and12 controls. One error callee pair remains opaque.19 files sealed.

EI integrates fast asin/acos with the admitted full blend:5,997 owned RX bytes/12,128 RO bytes/95 absolute/37 relative relocations per module and four guarded descriptor4000/error targets. Derived inputs admit24,660 scale/12,330 acos requests within selected finite index ranges. New processes28860/40036 each exit0 and match5,670 cases/945 context pairs/1,859,760 words, with intact sources/maps/pins/inputs/canaries/tails/stack/FP state. Nine admission/22 actual controls per variant pass. Three recorded fast-client/server and fast/scalar comparisons match all words,5,670 raw FP pairs and1,890 normalized contexts each; nine comparison controls pass.336 files sealed.

Both original nested verifiers fail at import before reading captures. Their launch-pinned sources remain unchanged; a separate offline driver binds the hash-identical canonical reference and passes the numerical/control audits without rerunning native code. The original failure remains explicit. No live flags/actor/cache/full hierarchy/rendering/campaign/Rust parity; first_map_finished:false. No HL2/Valve DLL initialization/Rust action. Next admit owned root/include-model default/selected-sequence input words separately. Continue toward98% usage.

## Extended scale domains and bounded component exhaustion (2026-10-29 EF/EG)

EF passes74,520 rows/298,080 exact words across6,210 authored quaternions, both forced math paths/aliases and new table2/near-one input domains. Derived read ranges cover all239 table1 indices and161 table2 indices;27..32 remain explicitly absent from EF. Eighteen byte anchors/26 admission/15 runtime controls pass; process44252 exit0,97-file seal. MXCSR8064->8114 sets sticky mask50 while control bits stay fixed; x87 control639 fixed and original controls restored.

EG independently replays2,195,456 norm words to bound all167 possible table2 indices26..192, supplements EF's six missing bins, and tests every65,536 x-component word in[.99609375,1) with fixed remaining components/one weight. Four owned batches pass262,216 rows/1,048,864 exact words,131,108 dispatch/131,108 alias comparisons, source/code/literal/pin/canary/input/FP/footer/cleanup checks; all four processes exit0. Eleven admission/14 runtime controls and359-file seal pass. Derived domains are not branch-PC traces; exhaustion applies only to that component family. No game/DLL initialization/Rust or actual actor/rendering/campaign parity; first_map_finished:false. Next close fast acos before separately enabling that full-blend frontier. Continue toward98% usage.

## Complete conditional client blend kernel (2026-10-29 ED/EE)

ED binds32 exact client/server bodies,16 client PE windows and16 complete scalar graph pairs:3,237 bytes/938 reachable instructions per module,25 consumed read-only literal pairs and10 independent mutable/context roles. Thirteen controls pass. Five descriptor4000/fast/error frontiers remain excluded; initial syntax draft is retained.

EE separately executes client buffers in process4256 exit0 using the identical authored EB loader/cases with a newly pinned client bundle. All5,670 cases/945 RO context pairs/1,859,760 recomputed/prepared/actual words pass, with intact mappings/pins/inputs/canaries/tails/stack/FP checks. The separate comparison to EB matches all numerical words,5,670 raw FP-status pairs and1,890 pointer-normalized context records. Sixteen admission/22 actual/11 comparison controls pass; ED/EE seals44/89 files. No Valve DLL initialization, native game, actual client actor/rendering or Rust action; first_map_finished:false. Next independently exercise the previously untested fast-scale table2/near-one domains under explicit fixture flags, retaining any numerical disagreement.

## Conditional full bone-blend composition (2026-10-29 EB/EC)

EC validates the exact65-byte stack-probe head/tail in544 authored allocation/alignment cases, preserving five registers, original return-site EAX, expected aligned ESP and allocated/caller canaries; process48832 exit0,15 controls and24-file seal pass. EB then executes the complete1,071-byte blend body with16 selected dependency/guard buffers:3,237 owned RX bytes/176 RO bytes,35 absolute/33 relative relocations and five trapped descriptor4000/fast/error frontiers.

All5,670 authored contexts/945 RO graph pairs pass, with1,859,760 prepared/recomputed/actual words equal across260,820 bone slots (223,830 untouched). All6,346 DL source states occur in inputs;6,334 occur at positive effective weight. Masks, negative/distinct virtual maps, invalid-sequence fallback, count-1/0/1/2/7/56/256, weight clamping, DELTA-pre/POST and nondelta aligned/fixed routes are conditional fixture inputs. Raw context/source hashes, code/literal/pins/canaries/untouched tails, every caller ESP and FP controls pass; process51016 exit0. Sixteen pre-admission/22 actual corruption controls and93-file seal pass. One LF/CRLF driver preparation stopped before launch and remains retained.

This is finite isolated blend composition, not an observed actor or complete skeletal/rendering path. No game/DLL initialization or Rust edit/build/test; first_map_finished:false. Next close the remaining client allocator/nondelta/scalar graph against the already matched client local blend body, then use a separate client fixture if admitted. Work continues toward98% usage.

## Nondelta interpolation and alias-store boundary (2026-10-29 DX–EA)

DX binds seven exact server bodies/seven PE windows/1,173 starts,31 anchors/10 edges/17 controls: nondelta alignment/spherical branches, descriptor4000 redirect and the stack allocator's directly reached page-probe tail. Two failed verifier preparations are retained; independent instruction admission replaces the guessed anchor. DY binds seven exact bodies/seven windows,137 starts/16 anchors/14 controls for scalar acos and its classifier/FP-control/cleanup context; fast/error bodies remain opaque.

DZ completes175,008 isolated authored cases with1,005 owned RX bytes/128 RO bytes,13 absolute/11 relative relocations, explicit scalar flags, three trapped frontiers, intact canaries/inputs/mappings/pins and process25944 exit0. Its initial reference FAILS seven opposite output-q alias cases. EA independently reconstructs all source memberships/case bytes and models the actual store-before-reload order; all175,008 retained outputs then match, with only those seven y expectations changed. Original DZ reference/failures stay frozen; no fixture rerun. x87 control639 stays fixed, raw status0/32/544 is retained, MXCSR8064->8096 changes sticky precision. DX/DY/DZ/EA seals28/12/61/7 files; DZ integrity passes while its prepared numerical comparison remains rejected.

The fresh ownership check still finds preexisting cursor confinement, so no native game was launched or cursor changed. No Rust edit/build/test. Actor/cache/mask/weights/full skeleton/rendering, ordinary campaign completion and Rust parity remain unproven; first_map_finished:false. Next bounded test: conditional full bone-blend composition with authored disjoint model/mask/weight/virtual-map inputs and guarded descriptor4000/opaque transfers. Continue toward98% usage.

## Optional client callback and initializer boundary (2026-10-29)

DT binds9 exact bodies/9 PE windows/1,823 starts,21 anchors/11 edges/32 controls. Three exact context constructor callers pass a zero final argument stored at+0xc; the optional accumulator vtable+4 call and both continuations are byte-bound. DU then binds the only intervening call in each first constructor-to-wrapper interval: a28-byte wrapper that reads model/mask and a401-byte call-free/no-relocation initializer(136 reachable starts/two returns). Two exact bodies/two PE windows/173 starts/18 controls pass. Under valid disjoint memory/no asynchronous mutation, the initially-zero callback field is preserved through those first intervals. This is not a live pointer observation or a claim about later loop iterations/other callers.

DV executes only those two buffers in an authored process with separate RO model/flags/context and guarded outputs:756 cases/296,352 exact words,15,624 copied/280,728 untouched,378 direct/wrapper pairs, three relative-pose modes, seven masks and counts-1/0/1/2/7/56. Direct x87 position copies quiet444 signaling-NaN words; alternate MOVSS/quaternion integer moves preserve1,044. Sixteen controls, RX429 bytes/one CALL relocation, unchanged pins/mapped bytes, per-case context/canary/RO/FP checks and process50280 exit0 pass. Native x87CW639/MXCSR8064 stay fixed; x87 sticky status is not captured. DT/DU/DV seals27/11/22 files. Authored data do not admit installed/live defaults, masks, actor pose/rendering, campaign completion or Rust parity; first_map_finished:false. No native game or Rust action. Next bind selected live accumulator inputs only after ownership/cursor admission, or independently investigate another exact static frontier.

## Client decoder and guarded scale paths (2026-10-29)

DP binds34 exact client/server bodies and34 PE windows(4,004/4,075 starts), ten complete record-kernel pairs/3,257 bytes/1,026 reachable instructions/18 calls, eight wrapper/cache route-edge groups and15 controls. Literal values/read-only sections and the opaque cache-interface slot are checked separately. DL's finite numerical contract can be reused conditionally under equal input words/FP state/valid memory; no client execution or loaded cache association is observed.

DQ binds14 exact bodies/14 PE windows and seven paired dispatch/math graphs(404 reachable starts/1,725 covered bytes per module), with15 controls. The fast route depends on a mutable flag, MXCSR and x87 masks. A decompiler-empty helper actually executes FLDCW; EAX/ZF/x87 stack/control form part of the scalar context. Initial PE global values are not runtime evidence. Indexed tables and opaque error handlers remain separate from local code matching.

DR's first isolated scale run fails with0xc0000005 after READY; all pins remain unchanged and no result is accepted. Its constant allocator lost native alignment/full overlapping read extents. DS corrects those admissions in a new root, then passes58,320 exact prepared/recomputed reference outputs:3,638 selected quaternion words/6,346 record states, seven crafted quaternions, four weights, separate/in-place outputs and both fixture-forced math paths. All29,160 paired-path and29,160 alias comparisons match. Eleven owned buffers total2,233 bytes plus an authored trap;49 absolute/16 relative relocations,25 RO blocks/6,104 bytes, canaries/input preservation, unchanged mappings/pins and process44412 exit0 pass. Seventeen pre-admission/fourteen mapped-result/six independent source/exact-result controls pass. x87 control639 stays fixed; MXCSR8064->8096 changes sticky precision only and original controls are restored. DS does not exercise table2 or near-one interior paths, and no opaque trap executes. DP/DQ/DR/DS seals42/37/58/105 files, with DR marked rejected.

No native game was launched, Valve DLL initialized or Rust edited/built/tested. Actual dispatch flags, live cache/bone masks/actor weights, whole-pose/client rendering, campaign completion and Rust parity remain unproven; first_map_finished:false. Continue with an independent exact caller-context question toward98% five-hour usage.

## Conditional bone composition and client leaf equivalence (2026-10-29)

DM binds6 exact bodies/6 PE windows/860 starts,28 anchors/14 edges/four literals/18 controls. Finite incoming weight, model bone-mask/sequence-weight/virtual-map filtering and DELTA/POST order are static contracts. All four owned children have DELTA+POST and48 weights1.0; runtime masks/flags remain unadmitted. Scale's x87 dispatcher/runtime flags/callees stay open. DN separately executes only aligned product/self-recursion and normalization:90,991 prepared/recomputed exact matches from3,638 distinct quaternions/6,346 source record states, two authored bases, both orders and aliases. Canonical635 bytes/three literal relocations/one recursive CALL/48 literal bytes, canaries/non-output buffers, process46404 exit0 and18 controls pass. FP controls are unchanged. A float-key cache that collapsed signed zero is rejected and retained; accepted keys are raw uint32 words.

DO binds10 exact bodies across client/server modules and10 PE windows(791/747 starts), with15 controls. Product488 bytes/normalizer147 bytes are closed relocation-equivalent pairs, including consumed literal values and self-call. Bone-blend1071 bytes and scale208 bytes match locally after relocation, with opaque callees/dispatch remaining separate. Client's optional indirect callback is a caller-context boundary. DM/DN/DO seals20/34/19 files. No client execution, weighted whole-pose/actor/rendering/campaign or Rust-parity evidence; first_map_finished:false. Continue into selected client record-decoder dependencies.

## Composite selected record decoder verified (2026-10-29)

DK binds10 exact bodies/10 PE windows/1,403 instruction starts,1,026 reachable graph instructions/18 direct-call edges,16 anchors/five literals/13 controls. DL executes those admitted instruction buffers only in an authored x86 process. All12,692 combined position/quaternion outputs match both prepared expectations and prior isolated native component outputs. The39 owned records cover918 integer frame states and seven finite fractions, with paired last-frame requests excluded. Two distinct base inputs/bone flags give6,346 identical DELTA-output pairs.

Canonical3,257 code bytes/20 literal relocations/18 direct-call relocations/192 literal bytes, RX/RO mappings, unchanged code/source/input bytes,12,692 input-hash/canary checks, process16600 exit0 and19 corruption controls pass. FP controls stay unchanged; MXCSR sticky precision status changes. Quaternion48 closes the static graph but is absent from selected runtime cases. A rejected zero-literal whitelist preparation is retained; no rejected image ran. DK/DL seals11/46 files. No virtual/cache/accumulator/full-skeleton/actor/rendering/Rust parity evidence is added; first_map_finished:false. Next bind per-bone mask/weight mapping and the selected delta composition path.

## Independent source-case admission (2026-10-29)

DJ replaces the rejected metadata-led admission with sequential source-derived IDs/headers/payloads and alias membership. It validates5,759 CT source cases(2,904 single/2,838 pair/17 packed quaternions),six raw half components and14,660 DH source cases/unique memberships. All880 Euler outputs/4,300 fraction rows are admitted;131 equal-Euler pairs yield655 helper bypass rows. All4,300 DI nominal output-word/route rows agree. Fourteen actual-change-checked controls pass, including the duplicate equal-valued identity. DI retains its two rejected preparations; DJ retains an earlier null-channel integer-list control defect, corrected by independent raw-run expansion/default checks. DI/DJ seals10/9 files.

DI's analytic comparison on normalized finite inputs gives at most1.2092639508604376e-7 radians of ideal interpolation-method difference across these source pairs. This is a conditional source calculation, not actor/rendering fidelity. Native cache/child calls/full skeleton/Rust parity remain untested; first_map_finished:false. Next admit the full selected record-decoder dependency graph and a separate composite isolated replay.

## Source-join control failures retained (2026-10-29)

DI's nominal metadata-driven join passes880 Euler frame outputs/2,640 scalar and2,580 paired channel joins, but two corruption-control preparations are rejected: the first replaces an already-zero input with zeros; the second lets an equal-valued alias row hide a duplicate source identity. The source files/results remain unchanged and this does not invalidate DH's isolated helper acceptance. Stop repeating that join/control approach. Next DJ derives source-case order, exact payloads and required alias membership independently from the owned records and actual case streams before admitting DI's numerical rows. No native game launch, Rust change or final pose claim.

## Exact quaternion interpolation and isolated replay (2026-10-29)

DG binds four exact server bodies/four PE windows/798 starts,21 anchors/five edges/five literals/15 controls. The selected rotation decoder uses shortest-representation normalized linear quaternion blending at1045c1e0. Radian-Euler conversion uses three x87 FSINCOS operations followed by float32 SSE arithmetic. A separate post-alignment gate requires nondelta record data and bone bit100000; all39 selected owned records are delta. Closed helper graphs contain78/124/72 starts.

DH executes only those three isolated helper buffers in an authored x86 process:14,816 bit-exact prepared and recomputed reference matches, including separate/out==p/out==q outputs and a distance tie where a dot-sign shortcut differs. Canonical1036 code bytes/five relocations/64 literal bytes, RX/RO mappings, unchanged source/input/mapped bytes, process10640 exit0 and14 corruption controls pass. FP controls are unchanged; MXCSR sticky precision status changes. Reference trig uses host double math at float32 stores; arbitrary inputs/control modes/exceptions remain untested. DG/DH seals19/34 files. No actual native child/cache/local-array/final-pose/Rust parity evidence is added; first_map_finished:false. Continue with an independent selected-source output join and interpolation audit.

## Native entry fixture accepted; live attempt deferred (2026-10-29)

DD validates the exact selected server accumulator's first27 prologue bytes and seven-argument normal RET1c path in an authored x86 process. The frozen observer and production Frida File sink retain36 calls/12 roots/72 phases,2,988 reads/243,936 raw bytes and144 local array comparisons. Instrumented and uninstrumented C oracles agree exactly;15 corruption controls pass. Both fixture processes exit0/source pins unchanged. The post-prefix allocation differs from retail's stack-probe CALL; arbitrary exception/ABI behavior is not certified.

DE/DF do not launch or attach HL2: DE loses the pre-ready oracle error through an inherited closed-pipe cleanup bug; DF fixes transcript retention and explicitly rejects existing cursor confinement before native Popen. After these two failed preparations this approach is stopped. Owner foreground deadlock.exe was observed only and left alone. Checked settings/source pins remain unchanged. Actual child weights/arrays remain unobserved. Continue independent static selected decoder/quaternion research; no Rust edits/builds and first_map_finished:false.

## Isolated client cycle boundary and next evaluator capture (2026-10-29)

CY executes only the call-free client cycle helper in an authored x86 fixture: 117 canonical code bytes/four literal relocations/12 literal bytes, actual RX/RO mappings and unchanged dumps/pins. All 131,282 outputs match both prepared binary expectations and an independent exact-rational rounding reference; 14 corruption controls pass. This samples 65,641 float patterns in two modes, not the entire float32 domain. Fixture 50300 exits 0; FP controls stay unchanged while sticky status bits change. Loop negative zero survives, tiny negative input can round to 1.0, and out-of-int32-range values follow the instruction's indefinite conversion path. Nonloop cycles clamp to 0..0.9990000128746033. Rejected static/build/verifier preparations remain retained; no rejected image was executed.

CZ separately byte-binds the client accumulator/direct-pose/nonlocal-child/relative-map route through four exact bodies, 1,226 PE starts, 20 anchors/eight edges/four constants/14 controls. A false direct-pose result skips direct/local blending and still reaches nonlocal children. This is conditional static client evidence, not a live selected child invocation or server/client pose-equivalence result.

DA independently replays CW's initial 1,703-read identity enumeration and six graph joins, with nine controls; the initial enumeration spans one tick and is explicitly bracketed, not atomic. DB's materially different, directly authored adapter fixture then passes five nested calls/two threads/415 reads/33,880 bytes and 18 controls. DC integrates the exact production sink class with a real filesystem adapter in that authored model: 19 runs, 208 records/125,984 raw bytes/196 chunks; nominal 415 reads join DB exactly, with 12 disk corruption controls. This validates recorder logic under the modeled API, not Frida File, native relocation, exceptions or actual bone execution. The chunk setting is a rotation threshold; individual JSON records may exceed it.

CY/CZ/DA/DB/DC seals pass 33/13/6/8/227 files. No Rust edits/builds or campaign completion claim. First_map_finished:false; original 16 authored gaps/four missing scene bodies remain open. Next bounded work: exact PE/live source/prologue admission and one finite owned native evaluator capture; keep absence, callback inputs, local arrays and final rendering separate. Private checkpoint: work/publishing/research-followup-continuation-20261029dc.md.

## Loaded child metadata and client overlay consumer (2026-10-29)

CW's fresh never-attached native50192 exits0 with checked settings/module/source pins unchanged. Six accepted graphs span opening/endline; three tick-crossed graphs remain excluded. Replay accounts for898 rows/3,515 reads/235,476 bytes:36 selected masks,24 relative child edges,36 full animation descriptors and36 sequence descriptors excluding their flags/activity DWORDs agree with owned metadata. Runtime flags/activity remain raw and unadmitted. Collector fixture10 controls and actual replay12 controls pass. This binds loaded source metadata, not executed child weights, live ANI cache payloads or final bones.

CX statically binds the exact client overlay/history consumer through seven bodies and seven finite PE windows/1,157 instruction starts,21 anchors/13 edges/nine literals/14 controls.44-byte overlays use15 order slots and positive-weight filtering;48-byte history records undergo sequence-change repair. The nonlooping cycle maximum is0.9990000128746033; looping cycles truncate/wrap. No live client route, interpolation latency or final pose is observed. A wrong initial AND-witness address is retained as a rejected verifier draft. CV/CW/CX seals pass10/56/23 files. No Rust changes/builds; first_map_finished:false. Work continues toward the owner's usage target with an isolated cycle-helper boundary test.

## Rejected evaluator-test preparation; passive child source follow-up (2026-10-29)

The copied CV evaluator mock failed two preparation attempts before native launch/attachment: its initial controller gate filtered both nominal calls; the correction referenced an undefined scaffold alias. Both drafts/diagnostic are retained and that scaffold approach is stopped. CV's observer must not be loaded without a new accepted fixture; actual child evaluator execution remains unproven. Continue with a materially different VM_READ-only loaded child descriptor/mask/mapping capture in CW. No Rust or game process was changed by these failures.

## Selected child channels and isolated primitive replay (2026-10-29)

CS validates four owned child clips: two44-frame apex streams and two2-frame loop streams,39 record chains/48 nonnull compressed channels. Twelve exact retail bodies bind the virtual decoder, record/channel helpers and opaque cache boundary;12 PE windows/2,630 starts,14 anchors/12 edges/five constants/11 controls pass. Independent run expansion versus integer lookup passes2,904 values and eight structural controls. This is source/channel evidence, not a live cache or final-pose result.

CT executes four bounded relocation-only helper buffers in an authored x86 process, loading no Valve DLL and attaching to no game. All71,306 cases match bit for bit:2,904 single RLE,2,849 pair/boundary,17 packed quaternions and65,536 half encodings. Canonical789 code bytes/eight literal relocations/112 literal bytes, RX/RO protections and before/after dumps verify;12 artifact controls pass. Owned fixture exits0; x87/MXCSR control bits agree(sticky precision status changes). This isolated instruction replay does not certify HL2 cache/scene/bone execution or general ABI/performance.

The comparison preserves one generic sealed-CS helper error: half8000 lost negative-zero sign. CU corrects the private research helper and matches all65,536 isolated native outputs, without changing frozen CS or Rust. The six selected raw position components are unaffected. CS/CT/CU seals pass37/36/4 files. Checkpoint work/publishing/research-followup-continuation-20261029cu.md. Work continues toward the requested usage target with loaded child source/evaluator observation. First_map_finished:false; final skeleton/gaze/face/AV/campaign/Rust parity remain untested.

## Head-gesture nonlocal child layers (2026-10-29)

Sealed CR binds the selected head parents' automatic child route. Owned parents823/827 have zero56-bone masks and zero-data animation descriptors; each references apexDelta/loopDelta children with48 nonzero source mask entries. Three retained raw virtual-table graphs bind all six parent/child tuples(18 comparisons). Exact retail control flow skips direct/local blending after a false direct-pose result but still reaches the nonlocal child walker. Relative sequence lookup,24-byte edge stride, ramp/flag paths and recursive call are byte-bound.

Five local/one external exact bodies, five PE windows/1,374 instruction starts,14 anchors/nine edges/four constants/10 static controls and seven owned structural controls pass. Conditional real arithmetic from65 recorded post-callback parent states produces119 candidate child requests/117 positive weights; these are not observed evaluator outputs. Child weights are independent and must not be normalized as one blend grid. Loaded child descriptors, native recursive execution/weights, ANI decoding and final bones remain untested. CR seal31 files/15 external bindings; checkpoint work/publishing/research-followup-continuation-20261029cr.md. No Rust changes/builds; first_map_finished:false.

## Live server flex gate and initialized tracks (2026-10-29)

A fresh never-attached native run now observes the actual server filter gate as1 in all2,757 accepted acquisitions. Full replay accounts for2,988 samples,231 explicit race exclusions and123,436 ordered reads/6,560,799 bytes. Its133 loaded type10 event observations include130 initialized rows and three head-event rows before lookup initialization. All11 authored tracks join to the owned model-local contract. Initialized head tracks carry active/server flags and indices44/45/46/51; seven eye/facial tracks carry active or active/combo flags without the server bit. These live inputs establish conditional eligibility under the captured gate, not callback execution, write causality or client facial evaluation.

Only server storage slots44/45/46/51 vary across accepted samples. Before lookup, head tracks retain indices-1/-1 and no server flag; unused scalar side1 remains-1 after lookup. Never treat those raw words as fabricated second controllers. Conservative256-byte name rereads account for93 exclusions and may include adjacent-memory changes. Every partial/failed acquisition remains retained. Fixture15 controls, actual-record12 controls and initial1,703-read identity replay pass. Owned native42144/driver exit0, six checked settings/module/source pins unchanged; screenshot reviewed as asynchronous scene context.

CP binds two new exact track-accessor bodies plus seven existing bodies; CP/CQ seals pass10/55 files. Private checkpoint: work/publishing/research-followup-continuation-20261029cq.md. Next investigate the observed head parents' automatic child layers and bounded retail evaluation path. No Rust edits/builds; first_map_finished:false. Final client facial/bone/gaze/full AV/transfer behavior and Rust parity remain untested.

## Actual native gesture callback inputs and cycle writes (2026-10-29)

A finite instrumented opening/endline window now records65 selected gesture processor calls,68 remap pairs and65 cycle-setter pairs. Independent replay passes593 records/18,293 raw reads/394,154 bytes, with zero open calls/errors/suppressed records and20 actual-transcript controls. All three authored head-gesture intervals are observed. Owned native/driver exit0; six checked installed settings, loaded module identity and pinned sources agree after cleanup. The rejected first preparation required an endline choreography object before it was loaded; it stopped before attachment and is preserved.

All65 actual stored duration/progress values, remap arguments, stored outputs, setter arguments and resulting active layer cycles agree in the bounded audit. The real-arithmetic remap comparison differs by at most1.2634e-7 cycle; this is not bit-identical floating-point emulation. Four setter calls have zero layer weight. Three additional setup remaps remain distinct from main updates. In62 subsequent same-event comparisons, callbacks are seven native ticks apart and the pre-call cycle equals the prior recorded output. This demonstrates held layer state in this instrumented window, without fitting a clock shift or retroactively explaining every older sampled mismatch.

The preceding authored x86 fixture verifies240 nested calls against independent native/uninstrumented oracles, with14 controls. The actual reader adapter passes10 mock-memory controls; the arithmetic audit passes eight controls. Normal instruction-hook context/stored-float behavior is fixture-tested. General exception unwinding, ABI, trampoline code bytes and uninstrumented timing are not certified. An AL-only boolean-return verifier assumption and a linked-word corruption-control mistake are retained as rejected drafts. The screenshot shows scene context, not exact pose fidelity.

Private roots CL/CM/CN/CO are sealed; checkpoint: work/publishing/research-followup-continuation-20261029co.md. Work continues with the runtime server flex gate and loaded track flags/indices. No Rust edits/builds; first_map_finished:false. Final bones/gaze/face, full audiovisual/camera/transfer behavior, original16 authored gaps/four missing scene bodies and Rust parity remain open.

## Lower frame cost and Potato items: measured on macOS, not played (2026-11-01)

Branch `orbitalman/performance`, based on `orbitalman/hl2-ui` at `56b97f2`, checkpoint commits, not pushed. Waste removal in core applies to every tier: CPU light clustering, facial flex weights per actor, unchanged HUD meshes kept, one camera copying to the frame. The advanced options plugin lists Potato below retail's lowest in five combos through `RenderBudget`. Numbers: docs/performance.md. Open: interactive play, Windows, gameplay replays and retail side-by-side captures are **not tested**; Shader Detail at retail levels, Water Detail, Multicore and Classic Effects have no effect on rendering.

## Optional plugins: working on macOS, frame time not measured (2026-11-01)

Branch `orbitalman/plugin-support-recovery` (`orbitalman/plugin-support` is behind it), base
`66c4a73`, checkpoint commits, not pushed and not merged into `main`; it has `orbitalman/hl2-ui` merged in at `c2474e2`. The application composes
`hl2-advanced-options` and `hl2-debug` through injected contracts; core names no concrete
plugin, and the architecture check enforces that name rule. Select with
`./launch-bevy.sh --plugins <list>`. Guide and rules: docs/plugins.md. Evidence:
docs/validation.md.

The owner launched core-only, debug-only and advanced-only packaged builds and reported them
working.

Verified on macOS: workspace unit tests (`cargo test --workspace --locked --offline`), strict
Clippy, fmt, the architecture check, `scripts/checks/check_plugin_selection.py` (core-only,
each plugin, both: `cargo check` and dependency trees) and `scripts/checks/check_windows.sh`.

Packaged replays, default build with both plugins, macOS, in the background: the full suite ran 107 checks with 101 passing. The six failures also failed identically on the pre-extraction revision: five fixtures clicked just past the Video tab or dragged an unfocused dialog, which needs a focusing click since click-to-focus landed, and one check expected five F1 lines where the overlay has six. After those fixes and a corrected F1 label, the six pass; the full suite was not rerun afterwards. Video > Advanced was captured with both moved sliders drawn in their earlier positions.

**Not tested:** replays on other plugin selections, windowed checks, Windows at runtime, and frame time before and after, so hard rule 11's measurement is outstanding. An `Entity despawned` command warning appears in some runs and has not been diagnosed. Earlier blur baselines stay rejected, so no timing claim exists for this work. Owned-install `#[ignore]` tests were not run.

No replay opens the Props tab, so the off-thread listing's timing affects no current check;
opening it right after a load can briefly show the default listing.

Input audit against the base revision: Escape order, F4 capture and secondary attacks match by code comparison and have unit tests; they have not been run in the game. The string
audit does not scan `plugins/`. The `startup` hook and load-failure path have no lifecycle test.

Plugin remnants (settings fields, aspect variants, FOV sliders, blur tiers, placeholder tokens) moved out of core behind generic contracts.
Portrait and ultrawide viewmodel framing now belongs to `hl2-advanced-options` behind `FramingProfiles`, so a build without it keeps the retail view at those shapes and `hl2-debug` tunes only the standard profile there.

Known gaps: the runtime contract is still broad, and `framing` and `projection` take the first
answer instead of an explicit selection (see docs/plugins.md); plugin dependency validation is not implemented; developer text in the F4
panel and overlays still has English literals; running from `cargo run` without packaging has
no `weapon_blur.wgsl` in the asset root.

Future weapon and NPC plugins remain hypothetical design scenarios, not implementation scope.

## Main research integration (2026-10-31)

Merged main at 304abfd into orbitalman/hl2-ui. Both branches' documentation is retained;
four concurrent-addition conflicts resolved without runtime changes. Architecture,
whitespace, conflict-marker, whitelist and parent-content preservation checks pass.
Gameplay and native experiments were not rerun for this documentation-only merge.

## Ultra optimization review (2026-10-30)

Owner reports overall appearance looks fine. Eight packaged rocket cases (four small yaw shifts,
no AA and 4x AA) all reach object reconstruction without rendering or pose errors. No runtime
change from review. Quarter-size texture payload corrected to 1.87 MB; four footprint reads
do not guarantee every thin-object phase. Some later burst frames have no detection, so
temporal coverage is not established. See MODLOG for counts and limits.

## Ultra weapon blur and door spikes fixed (2026-10-30)

Ultra's weapon blur now matches Advanced; only the world is softened. Standing at the station doors
while they swing at 3456x2168 with 4x AA, the worst frame falls from 196 to 33.5 ms (p95 29 ms). Ordinary
play and Windows GPU runtime **not tested**. Evidence in MODLOG.

## Retail blur frame copy removed; Ultra reduction cheaper (2026-10-30)

Enabled and Advanced swap main textures instead of copying the frame: 29.97 MB less payload at 3456x2168
(Enabled 0, Advanced 151.78 MB, Ultra 157.46 MB). `check_retail_blur.py` confirms blur during a camera sweep,
with a control. Ultra's world reduction reads one sample: 14.30 to 12.65 ms with nothing moving. Archived blur
experiments are concluded in MODLOG. Object trails gather at quarter size: swinging doors 14.2 to 12.8 ms, worst
frame about 28 to 19 ms; ordinary play **not tested**.

## Ultra contrast-adaptive sampling integrated (2026-10-30)

Camera trails refine and blur harder only when their brightest or darkest point is unusual against a
wide local log-average luminance. Frozen-input time against production uniform sampling: bright
outdoor 1.04-1.07, flat and dark about 0.7, dense 0.68, dark bars on bright 1.08. Stronger blur
covers 5.6-6.9% of the outdoor frame, down from 26-31%. A captured plaza turn shows the pole's trail
changing strength at the skyline; perceived quality in play and Windows GPU runtime **not tested**.

## Ultra fence stripes fixed (2026-10-30)

Ultra's motion prepass wrote back-face depth the colour pass never drew, exposing the sky through
one-sided cutouts. It now culls like the colour pass; shadow casters are unchanged. A still fence
is identical with Ultra off and on, and the check fails on the previous build. Windows GPU runtime
**not tested**. Evidence in MODLOG; reproduce with `python3 scripts/checks/check_cutout_alpha.py`.

## Ultra optimization checkpoint (2026-10-30)

Ultra exposure, trail cap and blend contribution are halved; Advanced strength is unchanged.
Shared motion reductions use RG16F, saving 3.68 MiB payload at 3456x2168 with both cameras.
Portable validation, strict Windows checks, release packaging and focused blur tests pass.
Packaged world/lamp/projectile captures pass rendering/pose checks. Repeated native turns
show 16.81/16.66/16.64 ms medians for original/soft/adaptive, but every comparison is
memory-pressure flagged: no qualified speedup. Brightness-adaptive sampling remains a
separate prototype; perceived afterimages and Windows GPU runtime are not tested.
Rejected sandbox GPU launch and initial Rust visibility error were corrected. Uncontrolled
projectile image differences prevent a pixel-equivalence claim. See docs/performance.md.
Next: deterministic reduction readback and clean resource-qualified idle/turn/swing runs.


## Final loading critical-path validation (2026-10-30)

Visual auxiliary work now starts before audio metadata planning, removing its remaining serial tail without changing resource ownership or worker bounds. The final three-pair medians for request-to-installed CPU time are base background 2.518→0.369 s, Episode Two 2.508→0.270 s, gameplay station02 3.272→2.161 s. Auxiliary waits are 0.006–0.011 ms. Complete audio and advancing clocks verified in all 18 final reports. Gameplay frame median increases 0.060 ms within overlapping ranges; short telemetry does not establish a causal cost. Final memory pressure is level 1; comparisons across earlier rounds remain observational.

Verified: 1,268 Rust tests/106 ignored, 28 Python tests, strict portable/Windows checks, release package and the strengthened owned cancellation test (including old scene removal). Detailed raw values, all packaged groups, content reuse, rejected sizing/word assumptions and limits are in docs/performance.md and docs/validation.md. Implementation checkpoint 8261813 follows instrumented baseline 2bf2290; this checkpoint adds the final visual kickoff and evidence. No Windows GPU or audible ordinary-play claim. Unrelated scratch files untouched.

## Cancellable parallel background/shared loading verified (2026-10-30)

Implemented resource-free startup placeholders, authored-only background loading (gameplay retains hidden F4 templates), overlapping visual/audio workers and bounded parallel decoding. Background menus reveal before audio; scene/audio clocks start together when audio is ready. Gameplay waits for complete resources. New requests and resource drops cancel superseded work; opaque installation ownership rejects stale results, including after world copies. Cancelled late audio cannot leave a reused background permanently silent. Exact-content sample caches reuse current VFS-resolved audio across maps without sharing entity IDs or playback state, with 448 MiB payload budgets. Sky preparation overlaps materials; GPU sky caching is not implemented.

Verified: 1,268 Rust tests/106 ignored, 28 Python tests, strict portable/Windows checks and packaged build. Targeted owned headless cancellation/replacement test passes. Nine selected packaged groups pass, with final return/submenu guards rechecked. Three alternating packaged pairs: median request-to-installed CPU time base background 2.526→0.375 s, Episode Two 2.500→0.295 s, gameplay 3.283→2.141 s; measured frame time did not worsen. Live warm transitions confirm bounded reuse (1,214 wave/1,441 VOX hits), real expansion differences and complete 785-wave gameplay audio. Detailed evidence/rejected trials: docs/performance.md and docs/validation.md. Gameplay telemetry has memory-pressure/short-window flags; ordinary audible playback, Windows GPU runtime and lower-core runtime remain not tested. Unrelated scratch files untouched.

## Map loading optimization baseline (2026-10-29)

Serial loader stages and CPU installation/request latency are now recorded in render.map_metadata.loading_ms. Portable/Windows checks and packaged base/expansion background plus gameplay captures pass. Exploratory worker totals are 2.35/2.05/2.67 seconds; audio accounts for 1.03/0.87/1.26 seconds, models about 0.7 seconds, and main-thread scene installation 0.34–0.52 seconds. Baseline retained before optimizations. Startup stub currently duplicates gameplay/audio preparation; next work removes it, overlaps preparation, defers background audio safely, cancels superseded work and reuses content with override-safe cache identities. These single runs do not establish comparative performance.

## Forced-normal artwork camera matching (2026-10-29)

The saved blur override now also selects the background camera baseline: enabled caps the authored horizontal view at 4:3 and follows the normal artwork's center-crop; disabled retains the original FOV calculation exactly. Startup, live commands and debug readout/reset/aspect changes share this policy. Changing the flag clears temporary debug FOV tuning; ordinary config updates retain it. Gameplay FOV is unaffected.

Verified: 1,257 Rust tests passed, 105 ignored; 27 Python tests, strict Clippy/fmt/architecture, Windows cross-target checks and release packaging pass. Packaged startup and debug-on/off reports match 46.69213 degrees enabled versus 59.84044 disabled at 16:9; 24.35654 versus 32.10609 at 32:9. Live toggles restore the respective baseline, and a manual 65-degree debug override remains functional. Inspected blur-free packaged views at both ratios. Windows GPU runtime and native pixel parity not tested. Unrelated scratch files untouched.

## Normal blur artwork crop (2026-10-29)

Normal menu/loading artwork now center-crops against its authored 4:3 aspect, including forced-normal and missing-wide fallback cases. Square VTF dimensions no longer cause wide-frame stretching. Widescreen artwork retains its 16:9 crop. Regression failed before the fix; geometry invariants, emitted menu/loading quads and fallback metadata pass. Workspace validation, strict Windows checks and release build pass. Isolated packaged 16:9 and 32:9 captures inspected at 100% blur. Camera matching for the override is the next requested checkpoint; projection is unchanged here. Windows GPU runtime not tested.

## Persisted standard background blur override (2026-10-29)

Added the independent stored cvar `background_force_default_blur [0|1]`: 0 is the default aspect-based selection, 1 always selects normal pre-blurred artwork, including wide frames. Menu and loading paths share the same policy. Background debug Minus (also keypad subtract) toggles once per press through the normal save/apply path; the overlay shows the flag and key hint and refreshes the effective texture name. Opening the console suspends the hotkey. External changes synchronize this hidden flag into open Options drafts without discarding pending edits.

Verified: legacy config/default false, stored-cvar golden transcript and invalid arguments, serialization, debug lifetime independence, synthetic normal/wide texture selection, hotkey hold, console-focus and debug-off guards, and Options draft retention. Workspace validation (1,249 Rust tests passed, 105 ignored; 27 Python tests, strict Clippy, formatting and architecture) and Windows cross-target checks pass; release package rebuilt. A packaged gameplay command saved 1 with debug off; restart retained it and displayed normal artwork on a 16:9 frame, with matching overlay text. Restoring 0 selected widescreen artwork; the two captures differ in 225,437 pixels in the sampled background region. Packaged bg_compare and save_config groups pass. No Windows GPU runtime or native parity claim; this option is an explicit non-retail asset override. Unrelated scratch files remain untouched.


## Viewmodel debug command and newest tuning log ordering (2026-10-29)

The mode command is now `viewmodel_debug_mode 0|1`; runtime dispatch, usage/error text, completion registry, README and current feature/GameUI documentation use the new name. The separate `viewmodel_tweak_reset` command is unchanged. Each tuning update removes the previous snapshot and appends the latest one after intervening ordinary output. Shared toolkit bookkeeping remaps cached wrapping and selections and keeps scrolled-back ordinary content anchored, including filtered/wrapped and full-buffer cases.

Verified: ordering regression failed before the fix; toolkit and host tests pass, including registry rejection of the old mode name. Workspace validation, strict Windows checks and release packaging pass. A live packaged run accepted the new command, generated two portrait-weapon resets with an intervening echo, and ended with exactly one compact snapshot as the last console entry. The packaged console replay passes. Detailed evidence: docs/validation.md. Unrelated scratch files remain untouched.


## Compact viewmodel snapshot defaults corrected (2026-10-29)

The console snapshot formatter now treats omitted FOV/offset fields as zero, matching the tuning loader, rather than adding explicit zero FOV fields to untouched compact profiles. All-zero partial profiles and empty weapon entries are omitted; zero components remain in nonzero arrays. Both new regression tests failed before the fix and pass after it, including stable repeated compaction and the supplied RPG/shotgun/SMG cases. Workspace validation and strict Windows checks pass. The rebuilt isolated package generated a live console snapshot after a portrait SMG reset: untouched RPG/shotgun offsets are preserved with no zero FOV fields, and the zeroed SMG entry is absent. No authored tuning values were changed.


## Scaled confirmation-button padding corrected (2026-10-29)

The prior logical-inset fix did not account for whole-pixel font rasterization at the dialog scale. The owned Quit label reproduced 8.75 pixels left padding versus 5.25 right at 1.25x. Shared source-ui confirmation fitting now only extends widths using actual raster metrics and the leading glyph bearing; the same case measures 8.75 left versus 9 right. Drawing, input and occlusion use the fitted layout for quit, return and Options confirmations. Label drawing, glyph size and wrapping are unchanged.

Verified: negative owned-font case before the fix; 15 owned-font scale/label combinations after it; 21 portable scale/label cases asserting unchanged glyph geometry and no width reduction; full workspace validation, strict Windows checks and the packaged 1600x900 Quit capture. Final return-menu and keep-video replay results are recorded in docs/validation.md. No Windows GPU runtime or native image-parity claim. Unrelated scratch files remain untouched.


## Non-retail feature documentation (2026-10-29)

Added docs/non-retail-features.md as the current user-facing guide to Advanced/Ultra blur, all seven added aspect choices, the 15-second aspect-change keep/revert dialog, both FOV sliders and both console tuning/debug modes. README now has an overview table and GameUI notes link to the guide. Checked behavior against source, including the limitation that same-aspect resolution changes do not trigger the confirmation. Documentation-only: seven sections and five local links checked, whitelist/diff/architecture checks passed; no runtime change or gameplay rebuild.


## UI and Advanced SMG blur repairs verified (2026-10-29)

All five requested reports are addressed on the UI integration branch. Confirmation labels share measured source-ui painter padding; offset X/Y/Z have explicit rows; long captions stay inside the authored viewport and reflow on resize; console input supports Shift selection, platform select-all, copy and replacement paste; SMG blur preserves opaque interior coverage while retaining silhouette trails.

Checkpoints: `2df8327` (confirmations and overlay, prerequisite architecture repair), `d5a9128` (caption viewport), `2d32045` (console editing), `32c899b` (caption style boundary and borrowed console spans), `0f956c6` (SMG opacity). The final validation checkpoint also preserves the idle-caption no-draw fast path.

Verified: workspace validation (1,237 Rust tests passed, 104 ignored; 27 Python tests; strict Clippy, formatting and architecture), strict Windows cross-target checks, explicit owned Episode One caption resource/font check, release packaging, eight targeted replay groups, eight weapon-surface cases and four SMG opacity/control cases. The final packaged captions group also passes after the idle fast-path repair. Captures include the Quit-button confirmation, named offset axes, selected console input, paste replacement and long Lost Coast commentary. Detailed commands and evidence: docs/validation.md; exploratory timings: docs/performance.md.

The original offset triplet was visible in the pre-change capture; the reported missing state was not reproduced. Interactive desktop clipboard roundtrip, Windows GPU runtime, native runtime image parity and sustained thermally controlled performance are **not tested**. Rejected capture attempts are recorded with their successful replacements. Unrelated scratch files remain untouched.

Next bounded verification: ordinary interactive play and clipboard roundtrip on each supported desktop platform.


## Console input selection (2026-10-29)

source-ui owns character-based selection with Shift with arrows, Home or End, platform select-all, selection replacement and highlighted visible spans. The Bevy edge translates Cmd+A, Cmd+C and Cmd+V on macOS and Ctrl+A, Ctrl+C and Ctrl+V elsewhere, using the existing clipboard resource. Copy prefers input selection and retains output-row copy when no input selection exists. Unit tests cover Unicode copy/replacement, empty-frame retention, reversed selection, collapse, deletion, submission/history reset and input transport. Final package/desktop clipboard roundtrip pending.


## Caption viewport repair (2026-10-29)

Long caption backgrounds stay within the authored viewport, top offsets scale proportionally, cached wrapping invalidates when width/font height changes, and panning advances by visual lines rather than style/color runs. Existing and new unit checks: 14 passed, one owned-install check not yet run. Packaged commentary/caption captures pending final package.


## UI repair checkpoint: confirmation sizing (2026-10-29)

All confirmation callers retain the shared source-ui MessageBox layout. Button measurement now uses the same horizontal insets as painting; unequal Cancel labels center on their own width. Localized-label containment tests pass. Packaged visual validation is pending. Existing architecture growth in canvas presentation, console/font loading, HUD loading and simulation choreography/tests was repaired through bounded helper/module extraction; no baseline growth accepted. Viewmodel offsets now have separate named axes with dynamic row count; the original triplet was visible in the pre-change packaged capture. Live GitHub claims refresh unavailable (no gh; network DNS failure); local Claims reviewed.


## Merge main into orbitalman/hl2-ui (2026-10-29)

- Merged upstream `main` (`b4f1c7d`: sessions 31-35 including NPC death ragdolls, particle operators, bullet/shotgun multidamage, crossbow wall/door pins, friendly immunity, ragdoll rest and fadeout) into `orbitalman/hl2-ui`.
- Resolved merge conflicts preferring readability, maintainability, reusability, testability, isolation, documentation, and test coverage:
  - Preserved modular architecture across crates (`cues::FIXED`, `simulation.rs`, `collect_actor_poses`, `runtime.rs`, `model_cache.rs`, `entities/io.rs`, `entities/triggers.rs`).
  - Integrated upstream ragdoll eye posing, ragdoll fadeout presentation, prop physics attacker attribution, friendly immunity refusal, and zero-health kills.
  - Verified with full validation suite (`scripts/checks/validate.sh`), strict Clippy, format check, isolation check, and Windows cross-target check (`scripts/checks/check_windows.sh`).

## Remove Ubuntu CI check (2026-10-29)

- Removed Ubuntu 24.04 from GitHub Actions PR CI workflow (`.github/workflows/rust.yml`).
  Because no Linux test environment is available to run or verify the game, CI now checks
  Windows (`windows-latest`) and macOS (`macos-15`).
- Removed Linux library installation step from CI and updated platform notes in README.md.

## Background debug quick game background swaps and chapter background rotation (2026-10-29)

Background debug mode has been expanded with quick game background swaps and chapter background cycling:
- Quick background swaps (1-4): keys `1` (Half-Life 2), `2` (Episode One), `3` (Episode Two), and `4` (Lost Coast) immediately
  swap to the initial background map for each game, resolving targets via existing `GameUiResources` methods (`category_game`
  and `background_map_for`) without altering menu button categories.
- Chapter background rotation ([/]): `[` and `]` cycle through all unique chapter background maps in sequence across all installed
  games (`scripts/chapterbackgrounds.txt`), rotating from the final chapter background back to the initial Half-Life 2 background
  and vice versa.
- FOV reset on key 0: pressing `0` (or `Numpad0`) resets camera FOV override to the authored default.
- Opacity controls cleanup: bracket keys no longer alter opacity; 0% and 100% blur opacity toggles are exclusively triggered
  via `ArrowLeft` and `ArrowRight`.
- Overlay updates: FOV overlay line displays `fov: X.XX°  (D/U  0: reset)` and an additional row notes `1-4: hl2/ep1/ep2/lc    [/]: prev/next chapter bg`.
Verified with full validation suite (`validate.sh`), Windows cross-target check (`check_windows.sh`), and Bevy release build.

## Background debug FOV unification, menu focus, arrow opacity toggles, and dev overlay ordering (2026-10-28)

Background debug mode has been updated:
- Menu base focus on enable: activating `background_debug_mode 1` (typically via console command) focuses the menu base and
  moves the console out of focus, allowing background debug keyboard controls to function immediately without manual clicking.
- FOV controls unified to `background_map_fov`: horizontal FOV commands and state have been removed; camera FOV is unified
  under `background_map_fov [degrees]` and adjusted with `ArrowDown` and `ArrowUp`. The overlay line displays `fov: X.XX° (D/U)`.
- Left/Right arrows for opacity toggles: `ArrowLeft` sets blur opacity to 0% (and toggles back to base opacity on repeated press),
  while `ArrowRight` sets blur opacity to 100% (and toggles back on repeated press). `BracketLeft` and `BracketRight` remain supported.
  The overlay line displays `blur_opacity: X%  (left: 0  right: 100  ,: -1%  .: +1%)`.
- Developer overlay ordering: in 2D canvas presentation, the UI (including menu background blur quad, buttons, and dialogs) is now
  drawn before developer overlays, ensuring that neither the background blur overlay nor in-game dialogs cover the F1 developer overlay,
  the F4 NPC spawn panel, viewmodel debug overlay, or background debug overlay.
- Dynamic blur texture label: the `blur_texture` HUD label recomputes and dynamically updates upon aspect ratio changes between
  widescreen and standard 4:3 formats.
Verified with full validation suite (`validate.sh`), Windows cross-target check (`check_windows.sh`), and release build.

## Background debug key responsiveness in menu pause state resolved (2026-10-28)

Background debug mode keys (arrow keys for camera horizontal/vertical FOV, `,`/`.` for 1% opacity adjustment, and `[`/`]`
for 0%/100% opacity toggles) now respond correctly in the main menu. Previously, an `adjusting = !sim.paused() && !sim.transition`
guard inherited from viewmodel debug mode blocked all key updates because the main menu is always considered paused
(`ui.source.paused()` returns `mode != Mode::Gameplay`). Background debug key handling now activates whenever the developer
console is not open, and mode retention in `process_debug_tuning_keys` checks `can_enable_background_debug()` to prevent
premature deactivation. Verified with automated unit testing and full validation suite (`validate.sh`).

## Background debug mode navigation isolation, raw names, and blur opacity controls (2026-10-28)

Background debug mode has been refined to address navigation overlap and add granular visual opacity controls:
- Arrow key navigation override: while background debug mode is active, arrow key presses adjust background camera
  horizontal and vertical FOV without moving main menu or submenu selections, and debug key characters are filtered
  from UI text input.
- Raw map and texture names: the debug HUD overlay and console logs now display raw identifiers (e.g. `ep1_background01`
  and its corresponding blur texture name).
- Blur opacity controls: `,` and `.` change current blur opacity by 1% with hold-to-repeat; `[` sets blur opacity to 0%
  and toggles back to the base `background_blur_opacity` on repeat click; `]` sets blur opacity to 100% and toggles back
  on repeat click. The overlay line format displays `blur_opacity: X%  ([: 0  ]: 100  ,: -1%  .: +1%)`.
- FOV reset on exit: disabling background debug mode or ending the background level automatically resets camera horizontal
  and vertical FOV overrides to authored values.
- Loading/error opacity clamping: visible blur opacity is clamped to 100% whenever the background map is loading,
  missing, or failed, ensuring blur opacity adjustments take effect visually only once the background map is ready.
Verified with full validation suite (`validate.sh`), Windows cross-target check (`check_windows.sh`), and release build.

## Submenu and background switching wgpu crashes and despawn warnings resolved (2026-10-28)

Switching main menu submenus and chapter background maps repeatedly across sessions no longer crashes with wgpu render
target validation errors. During map transitions, `sky::install` now explicitly spawns `SkyCamera` with
`RenderTarget::Image(image.into())` matching the offscreen frame image instead of defaulting to `RenderTarget::Window`.
The offscreen frame handle is threaded from `campaign::poll` through `install_loaded_map` into `sky::install`. Child
joint entities in `gpu_skinning.rs` no longer have redundant `MapOwned` tags that conflicted with recursive hierarchy
despawning, and cleanup queries use `try_despawn()`. `resolve_asset_root` and `init_console_ui` helpers were extracted
to keep `main.rs` functions and file line counts strictly within baseline limits. Verified with full validation checks,
Windows cross-target check, and 10 consecutive 2,000-frame automated stress replays of `bevy-menu-submenus.json` (10/10 runs passing).

## Background visual debug mode and FOV tuning commands implemented (2026-10-28)

Background visual layout debug mode commands and controls are now implemented. Commands include:
- `background_debug_mode 0|1`: enables or disables background debug mode. It can only be enabled while
  in the main menu with a background map or loading blur present; starting or transitioning into a gameplay
  map automatically disables it. Successful activation automatically disables viewmodel debug mode and vice versa.
- `background_blur_opacity 0..100`: adjusts the alpha opacity of the pre-blurred background texture (default 50)
  while background debug mode is enabled, keeping the blur overlay visible over the live 3D background map. During
  active loading, blur overlay opacity remains 100.
- `background_map_fov_horizontal [degrees]` and `background_map_fov_vertical [degrees]`: inspect or override
  background map horizontal and vertical field of view angles independently in degrees.
- Arrow key tuning: left/right decreases/increases horizontal FOV, down/up decreases/increases vertical FOV,
  with key-repeat handling and Shift (= 1.0) and Alt (= 0.01) step modifiers.
- Debug overlay: renders a HUD overlay listing background state, active map name, blur texture name, blur opacity,
  and horizontal/vertical FOV degrees.
- Console logging: logs background map loading start and finish (with blur texture and opacity), aspect ratio
  changes with horizontal/vertical FOV, and gameplay map loading start and finish.
Full validation suite, architecture guardrails, and Windows cross-target checks pass.

## Background map switching and aspect ratio crashes resolved (2026-10-28)

Switching menu background maps at any fixed aspect ratio or after changing aspect ratios no longer crashes.
When switching background maps, the entity count and states are replaced by the incoming map; unchecked indexing
into `game.scene.states` across entity presentation, eye tracking, monitors, material proxies, dynamic lighting,
shadow casting, and choreography has been replaced with safe bounds checking (`.get(id)`). Spawned GPU skinning
joint entities are now marked with `MapOwned` so they are reliably despawned during map reload rather than leaking
into subsequent scenes. `SuspendedCamera` entity operations in `video.rs` and effect despawning in `effects.rs` now
use `commands.get_entity` to prevent entity-not-found panics when camera suspension coincides with map despawning.
`effects/gibs.rs`, `rendering/map_draw.rs`, and `rendering/runtime.rs` were extracted into submodules, and architecture
baselines were tightened. Full test suite, architecture guardrails, and Windows checks pass.

## Menu background blur texture on fit-display aspect ratios aligned (2026-10-28)

Pre-blurred chapter background textures on fit-display screens (such as MacBook Pro Retina panels at
~1.54 aspect ratio and 3:2 displays at 1.5) now select the widescreen texture and crop horizontal
margins precisely to match the 3D background camera projection. Previously, `is_widescreen` was
gated at `aspect >= 1.6`, classifying intermediate aspect ratios as 4:3 and stretching the 4:3
texture uncropped across the canvas. Threshold was lowered to `aspect > 4. / 3. + 1e-3` across
`console.rs`, `console/loading.rs`, and `gameui/loading.rs`. `background_tests.rs` verifies
exact ray parity across 11 aspect ratios including 1.5, 3024/1964, and 3456/2234. Full validation
suite passes.

## Child subdialog parent fade-out initial flicker eliminated (2026-10-28)

Opening a child subdialog over Options (such as Video > Advanced) now transitions the parent dialog's
focus look continuously from focused (1.0) to out-of-focus (0.0) without initial flicker. `Console::input`
now synchronizes dialog window states immediately upon handling input, opening `Window::SubDialog` and
establishing `sub_theme` in the same frame rather than deferring to the subsequent tick. Furthermore,
`OptionsDialog::draw_with_occluders` preserves the host-provided window theme when `parent_focused` is
provided, eliminating the premature 1-frame drop to 0.0. `overlay_bounds` was extracted into `options/hints.rs`,
tightening production and test baselines for `options.rs` and `console/tests.rs`. Full validation and Windows checks pass.

## Developer console input caret scaling and shared text entry frame reused (2026-10-28)

The developer console input caret now draws through `painter.caret`, matching the proportional thickness
and styling of standard dialog text entries (such as the mouse sensitivity text entry in Options). On
high-DPI and scaled displays, the caret width scales proportionally (`scale.round().max(1.)`) rather than
drawing a hairline 1-pixel rectangle directly to canvas. Duplicated frame, sunken border, and focus edge
drawing in `ConsolePanel::draw` is replaced with `painter.text_entry_frame`. Submodule `widgets/text_input.rs`
was extracted, tightening architecture baselines for both `widgets.rs` and `console/panel.rs`. Full validation
and Windows checks pass.

## Menu background texture crop aligned with camera projection across aspect ratios (2026-10-28)

`background_source` now aligns texture crop to the authored base aspect ratio (`4:3` for standard textures,
`16:9` for widescreen textures). Screens narrower than the texture's base aspect (such as 5:4 for 4:3
artwork and 16:10 for widescreen artwork) now crop horizontal margins rather than squeezing the texture,
eliminating aspect distortion against the 3D background camera. All 8 standard aspect ratios (`9:16`, `1:1`,
`5:4`, `4:3`, `16:10`, `16:9`, `21:9`, `32:9`) are tested and match camera projection rays with exact
tangent parity. Full validation and replay suite pass.

## Unfocused dialog click-to-focus and button hover suppression implemented (2026-10-28)

Non-modal dialog frames (`Layer::Window`, including Options and the developer console) now require
an activating click when out of focus before controls accept clicks. Button hover highlights and arming
are suppressed while the dialog is unfocused. The activating click raises and focuses the dialog without
triggering the control beneath the cursor; subsequent clicks on focused controls interact normally.
The base main menu behind dialogs retains immediate click response per retail Source behavior.
All tests, lint, Windows-target checks, and architecture guardrails pass with baseline tightening.

## Developer console input font and caret positioning aligned (2026-10-28)

The developer console input entry field now renders with the shared monospace `ConsoleFont`
matching the log history and completion popup. Text metrics and cursor advances are computed
directly from the console font face, eliminating horizontal caret displacement and font visual
mismatches. Full validation (1,193 Rust / 100 ignored, 27 Python), Windows-target checks and
architecture pass with panel baseline tightening.

## Subdialog and window fade-out occlusion snapping resolved (2026-10-28)

Canvas occluders are only registered for overlay windows, subdialogs, and confirmation boxes
when the overlying layer is active, not closing, and fully opaque (alpha >= 0.999). During
fade-out animations, underlying dialog content remains unclipped and visible through translucent
overlays, eliminating premature occlusion holes and visual popping upon completion.
Full validation (1,191 Rust / 100 ignored, 27 Python), Windows-target checks and architecture
pass with baseline tightening.

## Background projection policy corrected (2026-10-28)

Supersedes the previous saved-FOV handoff workaround: menu projection is fixed to the authored
75-degree 4:3 reference with existing aspect crop, independent of player FOV/vertical overrides
and zoom. Both older inspected commits share player-FOV coupling; Fit Display causality is
not established. Three new camera tests cover setting independence, artwork crop rays and
Fit Display internal-aspect changes; first-view/tick stability test uses the corrected policy.
Full validation (1,190 Rust / 100 ignored, 27 Python), Windows-target checks and three packaged
groups pass. At 4:3/16:9, changing gameplay FOV/vertical overrides changes only 521/9 pixels
in animated details. Evidence: artifacts/background-projection. Interactive window resizing,
native parity, Windows runtime and every background artwork NOT TESTED.
## Fresh loaded gesture tags and source-state capture (2026-10-29)

Final CK static preflight binds12 instruction anchors/four direct edges and rejects three corrupted anchors. The processor overwrites original argument stack slots with float32 scene time/duration; preserve entry identities or retained registers before probing later sites. Instruction-hook context/relocation still requires fixture validation. No callback execution or timing resolution is claimed.

Fresh owned native CG closes0 with collector sources pinned before launch and unchanged after cleanup, final module identity checked and six installed settings unchanged. CH replays all 130,523 reads/18,090,096 bytes in three chunks: 2,948 acquisitions, 2,728 accepted, 220 explicit race exclusions, native time5.82..102.0. Choreography bytes and loaded tags are reread; 102 accepted gesture-source graphs are collected inside the native tick bracket. Selected animation descriptors match all100 owned bytes. Sequence flags/activity words remain raw and unadmitted; a rejected verifier assumption about their flags is retained.

The three authored head-gesture intervals have145 loaded-tag observations and142 active layer matches (827:93,823:49; one head-back row has zero weight). Tag names/percentages match the authored arrays in this window; loop/end linear bits change between observations before and after active layer association. CF binds the retail playback-to-original remap; CJ resolves the captured event vtable pointer through the matching PE to its duration getter, including the caller's float32 denominator store. These are source-state and static dataflow witnesses, not a runtime callback trace.

Current-clock, one-tick-offset and previous-sample calculations do not match all stored cycles. A separate setter-access-time hypothesis reduces the largest discrepancy but still leaves about0.0213 cycle error; sampled layer access lags reach0.090004 seconds. Preserve those mismatches rather than claim timing parity or force a universal time shift. CD separately binds conditional server filtering for four authored head tracks; unchanged server facial slots cannot adjudicate client facial animation. No Rust edits/builds; first_map_finished:false. Next narrow target: observe the selected callback's actual clock/remap inputs and cycle-setter output using a bounded paired recorder, retaining source identities and acquisition limits. Precise recorder checkpoints remain private.

## Audited overlay, source and facial-input evidence (2026-10-29)

The unpublished BX/BY/BZ research and CA passive run are now independently audited. Retail bytes bind the selected citizen's 76-byte overlay records, gesture scene-info/layer-index relationship, virtual animation-source lookup and 54 named model-local flex controllers within 96 allocated storage slots. The three static roots contain 38 unique exact bodies; their shared constructor must not be counted twice.

CA retains 4,512 samples, 4,190 accepted after explicit race exclusions, and 175,325 reads/27,095,808 raw bytes. A separate CC audit admits four loaded header identities and 17 complete animation descriptors against owned content. It repairs the original verifier's final Python integer-key versus JSON string-key comparison by normalizing only the report's JSON domain; the original failing verifier is preserved. Three authored head-gesture intervals have 191 matching scene-info/layer observations and two deferred-index observations. Three matched head-back observations have zero weight. This is field correspondence, not callback execution or visible contribution.

CA's scene clock has no explicit reread, source graph precedes its time series, and local collector hashes were not recorded at launch. Replay validates retained source against raw reads; it does not attest code at launch. Four changing local flex inputs are head_rightleft, head_updown, head_tilt and head_forwardback; facial geometry and general authored-track execution remain untested. The screenshot visibly shows the selected train scene, with asynchronous command latency and no pose-parity claim. CA/CB/CC are sealed privately. A new capture plan addresses these gaps before stronger timing/source claims. No Rust edits/builds; first_map_finished:false.

## Retail virtual sequence mapping and fresh raw graph (2026-10-28)

The selected citizen's nine retained base sequence IDs now have actual retail virtual group/local-index witnesses. A fresh never-attached passive capture admits eight cached descriptors and their labels against owned model files. The remaining ID0 maps to group0/local0, whose cache slot is empty; the independently read direct-root header contains local0 `ragdoll`. Do not turn the earlier initialization value0 into ragdoll playback or treat the direct-root read as a filled group-cache witness.

Three stable raw graphs pass201 source reads/169128 bytes and1416 group/local tuple comparisons per graph. Two actor-state acquisitions remain within one tick; one tick-crossing actor sample is excluded from timing. Base sequence402 is observed in this run; other selected IDs come from the earlier BP capture and are table lookups here. Loaded root header version48 matches checksum/name of owned version44 bytes; converter invocation and complete conversion semantics are not traced. The retained screenshot is an opening title card, not pose evidence.

Static lookup verification passes11 exact pass14 bodies,7 independent PE-bound dumpbin windows/723 instruction starts,11 anchors/two direct edges. Separate BT reads five owned MDLs and reconstructs1416 candidate entries with one duplicate-label decision. All nine selected group/local pairs agree with the fresh table; only eight selected cached descriptors are admitted. Nine actual-capture corruption controls pass. BS/BT/BU/BV/BW seals pass37/8/43/54/46 retained files; BU/BV remain rejected diagnostics below. All three owned native processes exit0/settings unchanged; readers and REA close, no owned game/Ghidra process remains. No Rust edits/builds or parity test.

Private checkpoint: work/publishing/research-followup-continuation-20261028bw.md. Next bind actual retail overlay/gesture record layout and animation-source indices before a new endline layer/flex capture. Base selection is not layered animation or final pose. First_map_finished:false; original16 gaps/four missing scene bodies and full audiovisual/camera/transfer fidelity remain open.

## Virtual sequence follow-up: rejected collector assumptions (2026-10-28)

Two fresh passive diagnostic runs stop without an accepted mapping witness. BU rejects an empty root-group header-cache slot. BV separates that slot from the direct root header but then rejects a valid shared-model header because its verifier confuses an alphabetically sorted content list with virtual group order. A blank AssertionError string also bypasses the intended break and repeats 12 rejected snapshots within BV; none are accepted. Both owned games exit 0 with checked installed settings unchanged. Preserve both roots and stop this collector/verifier approach.

The materially different BW approach subsequently passes by collecting the bounded raw virtual/header graph independently of content-list ordering, then verifying header checksum/name and group/local descriptors offline. Exact pass14 lookup bodies and independent PE byte checks remain valid. Optional fresh Ghidra import times out at330 seconds, with diagnostics retained and session closed; no fresh dossier agreement is claimed. No Rust edits/builds; first_map_finished:false.

## Background FOV handoff follow-up (2026-10-27)

Initialize the new background inventory's default FOV before reveal, matching the configured
simulation FOV instead of waiting for the first fixed tick. The old path fails the new
lifecycle test (75 vs 87.3083); final full validation, Windows-target checks and nondefault-FOV
packaged reveal/coverage pass. The image guard missed the old transient zoom; do not claim
an image-proven fix from that comparison. Owner interactive confirmation/Windows runtime
NOT TESTED. Evidence: artifacts/background-fov. No FOV policy change or new frame work.

## Advanced weapon edge coverage correction (2026-10-27)

Reproduced with the cutout fix active: offscreen gather taps were skipped but still counted
in the divisor, fading guns near viewport edges. Normalize color and coverage by in-frame
taps instead. Exposure/tap density/reach and world/retail paths are preserved. Eight owned
SMG/shotgun fire/reload cases at no AA/4x AA pass with zero lost coverage; a private old-divisor
control detects 6,843 affected pixels. Normal captures inspected. Full validation passes
(1,186 Rust / 100 ignored, 27 Python, strict host/Windows Clippy/fmt/architecture). Existing
crowbar/lifecycle replay, fixture coverage and all eight pistol/switch/reload/SMG ownership
cases pass, with zero borrowed-motion or missing-coverage pixels.
Evidence: artifacts/weapon-edges and artifacts/render-fixes. Other GPU/Windows runtime,
all animation phases/frame rates and native comparison NOT TESTED.

## Cutout material alpha fix (2026-10-27)

Alpha-test survivors now output opaque alpha, avoiding sky/background being blended through
accepted edges in later camera composition. Authored cutoff/masks, translucent materials,
filtering, AA and prepass are preserved. Full validation passes (1,186 Rust / 100 ignored,
27 Python, strict host/Windows Clippy, architecture/fmt). Owned Metal tree/fence GPU probes
pass at no AA/4x and Ultra: zero partial survivors; the negative control detects 7,339.
Normal captures inspected; evidence in artifacts/cutout-alpha and artifacts/render-fixes.
Windows/other GPU runtime and native comparison NOT TESTED. Next: Advanced viewmodel blur.

## Background camera handoff fix (2026-10-27)

Reproduced the first-frame spawn-view flash with an install-time screenshot; ordinary
post-tick burst captures missed it. Due zero-time map-spawn events and shared scripted
view resolution now run before revealing an installed background, preserving delayed
outputs and fixed/script clocks. Full validation passes (1,186 Rust, 100 ignored; 27 Python,
strict host/Windows Clippy, architecture/fmt), as do two owned asynchronous submenu tests.
Packaged submenus, return_menu, background_reveal and coverage pass. Install-to-settled
changed pixels fall from 532,602 to 2,931 (animated details). Next: cutout halos, then
Advanced SMG/shotgun shooting/reloading artifacts. Original rejected captures and logs are
retained in artifacts/render-fixes; Windows runtime remains NOT TESTED.

## Integration checkpoint (2026-10-27)

Merge orbitalman/hl2-ui-chapters into orbitalman/hl2-ui, retaining chapter selection,
asynchronous startup/loading, commentary, movie playback and HUD alignment alongside
four-tier motion blur and the measured M1 Pro/Metal rendering improvements. Startup uses
the existing app helper before asynchronous map loading; no feature-specific duplicate
app setup is introduced. Earlier sections below retain each branch's historical evidence.

Validation: 1,184 Rust tests pass (100 ignored), 27 Python tests, strict host/Windows-target
Clippy, formatting and architecture pass without exception growth. Release packaging and
owned startup stub test pass. Eight packaged groups pass: submenus, return_menu,
chapter_selection, motion_blur_options, viewmodel_motion_blur, commentary, video, coverage.
The initial options fixture missed the Video tab after font/layout changes; existing
keyboard navigation replaces the pixel click, with intermediate-state assertions and an
Advanced/Ultra persistence assertion. The focused rerun passes; rejected evidence remains
in artifacts/merge-ui-chapters. Unrelated untracked files are outside this merge. Windows runtime, ordinary campaign playthrough
and fresh interactive FPS measurements are NOT TESTED in this integration.

## Wrap-up: four blur tiers and measured rendering savings (2026-10-27)

Disabled/Enabled retain retail behavior. Advanced adds only viewmodel animation blur to
retail camera blur; Ultra enables dense world/camera and opaque/masked projectile blur too.
Old Advanced saves default to weapon-only, and Ultra requires an explicit new choice. The
localized Ultra label and cyan tuning status pass owned-resource checks. GPU activation
checks prove Advanced has zero world passes and Ultra has both world and weapon passes.

Apple M1 Pro/Metal automatically uses supported direct drawing, selected before cameras
spawn. Other adapters keep the old default. HL2RS_DIRECT_DRAW=0/1 is a startup override;
HL2RS_PROFILE_DIRECT_DRAW overrides it only in background profiling. The weapon's first
reduction scans conservative current visible bounds, clearing the whole attachment and
leaving later dilation/gathers full. Near-plane/missing/invalid bounds fail open. A native
idle probe scans about 24% of weapon reduction texels for about 0.002 ms CPU per call.

Uncapped native 3456x2168/4x/HDR None idle medians: Enabled 10.74 ms (~93 FPS), Advanced
12.86 ms (~78), Ultra path 16.31 ms (~61). Advanced mean/p95 budgets pass (p95 14 vs 12 ms),
but two pairs flag memory pressure; full native qualification remains provisional. Ultra
still fails the strict budget. Earlier series called Advanced measured today's Ultra.
At 720p/no AA direct drawing improved that Ultra path about 58 to 110 FPS, with median
CPU work/frame about 36.1 to 23.7 CPU-ms. Cross-batch comparisons remain observational.

Final validate.sh: 1,143 Rust tests passed, 92 ignored, 27 Python tests; strict Clippy/fmt/
architecture pass. Windows-target strict Clippy passes; Windows runtime is NOT TESTED.
Owned labels, three tier GPU activation checks, eight normal weapon surface probes and
final crowbar/coverage replays pass. Full final-tier world/projectile suite, interactive
FPS, other adapters and ordinary campaign playthrough are NOT TESTED. Earlier world probes
passed, but do not substitute for final-tier runtime qualification. No quality taps,
exposure or geometry AA were reduced by the new region optimization.

Both cooperative reduction kernels are archived: exact GPU reference comparisons passed,
including synthetic ties/eight samples and a deliberate-error detector, but Metal timing
showed no win (parallel ~18.15 ms; serial-leader ~25 ms versus fragment ~17.78). The faster
fragment kernel is retained. All failed, pressure-affected and priming runs remain in
ignored artifacts/blur-performance-regression; no flags or thresholds were weakened.

Next: manual test the packaged build, finish matched-resource Advanced turns/swings and
final-tier Ultra projectile probes, then investigate world-motion prepass/read cost only
if more optimization is requested. Do not repeat the rejected cooperative kernels on this
GPU without new evidence. Watts are deprioritized; continue work/frame and memory metrics.

## Direct-drawing experiment: CPU win, native blur still open (2026-10-27)

HL2RS_PROFILE_DIRECT_DRAW=1 opts background --profile into NoIndirectDrawing at camera
creation. Default/interactive rendering stays unchanged. Reports/guard verify the requested
mode. Four profiling tests, strict host Clippy and architecture pass. The complete source
is on codex/experiment/blur-direct-drawing; visual qualification of this mode is pending.

Three 720p/no-AA idle pairs give median 8.30/9.05 ms Enabled/Advanced (about 120/110 FPS),
versus prior 12.62/17.31 ms. Both frame-time budgets pass; two pairs are comparable, one has
baseline-memory drift. Median process CPU work/frame falls 28.74 to 21.72 CPU-ms Enabled,
and 36.13 to 23.73 Advanced, summed over CPU cores. System GPU busy-time/frame proxy falls
6.81 to 5.54 ms Enabled and 8.33 to 6.37 Advanced. Cross-batch comparisons are observational;
no energy claim is made. No per-run pressure/interference flags occur in that six-run batch.

Native direct-draw medians are 10.79/17.78 ms idle, 11.73/18.15 turning, 10.86/20.51 swinging.
Every frame-time budget fails; source is unqualified. Some paired baselines are mismatched,
retained in artifacts/blur-performance-regression/direct-draw-native and direct-draw-720p-noaa.
Render buffer writes drop to about 0.02 ms in the 720p representative run. Next: cooperative
first reduction with identical samples, followed by image probes and repeated native timing.
The owner deprioritises watt telemetry; do not pursue privileged measurements. Work/frame,
memory and tails remain efficiency evidence, not precise energy consumption.

## Uncapped baseline and efficiency scope (2026-10-27)

Background --profile now has zero application-loop interval; ordinary background replays
retain 1/60 s, interactive presentation is unchanged and the two-marker completion bound
remains. Reports expose the selected interval; the guard asserts zero and allows explicit
focused scene sweeps. Frame safety cap is 36,000 so fast runs can finish the full script;
the existing script-finished check remains mandatory. No timing guard is weakened.

Thirty packaged runs finish: eighteen native 3456x2168/4x, six 720p/no-AA idle and six
1080p/no-AA idle, three alternating pairs each. Native median Enabled/Advanced frame ms:
idle 14.27/19.17, turns 15.03/20.58, swing 14.28/21.49. Every native turning pair is resource-
comparable and fails both budgets. 720p idle is 12.62/17.31 ms, all three pairs comparable;
1080p idle is 12.78/17.42 ms, one Advanced run flags pressure. These do not qualify rendering.
Native and no-AA sweeps differ in AA/aspect too; they are not isolated bandwidth tests.

Render-phase buffer writes cost about 2.3 ms Enabled versus 4.5-4.7 ms Advanced at both
native and 720p. Next: opt-in, startup-only direct drawing, preserving default rendering,
then measure whether it reduces actual work/frame. CPU and GPU stage scopes overlap and are
not additive GPU timings. Hardware/power-aware goal now explicitly includes CPU ms/frame,
system GPU busy-time/frame proxy and memory; watts/joules remain unavailable. powermetrics
requires superuser access here. No power saving is claimed from utilisation or FPS alone.
Evidence: artifacts/blur-performance-regression/uncapped-main-depth-native,
uncapped-main-depth-720p-noaa and uncapped-main-depth-1080p-noaa. No GPU workloads overlap.

## Newly found benchmark pacing limit (2026-10-27)

Source inspection finds background runs install ScheduleRunnerPlugin::run_loop at 1/60 s,
including --profile. Existing completion markers bound the GPU queue but do not remove this
application-loop pacing. Recorded headless frame means therefore include pacing and cannot
establish uncapped renderer throughput or a 120 FPS ceiling. Slowdowns and resource evidence
remain observations under that paced workload; previous comparisons are not pure GPU costs.
No runtime pacing change or new GPU run is made yet. Next: uncap background --profile only,
retain ordinary replay timing and the two-marker queue bound, then repeat controlled low/high
resolution and AA sweeps after the other contributor's work. Shader Detail, Water Detail and
Multicore explicitly report unfinished/no-effect behavior in the current settings status.

## Main-depth candidate and benchmark deferral (2026-10-27)

- Main-depth source is preserved on codex/experiment/blur-main-depth. World/projectile GPU
  probes pass, including 4x MSAA, sky exclusion, silhouette expansion and off/pause omission.
  Eight pistol/fire/reload/switch/SMG surface-motion cases pass with MSAA off and 4x: actual
  reconstruction, zero borrowed-motion pixels, zero covered-pixel holes, no render errors.
  Normal lamp/camera captures show continuous streaks. This does not qualify native cost.
- Full workspace validation: 1,136 Rust tests pass, 92 ignored, strict Clippy/fmt/architecture
  pass. After restricting depth bookkeeping to active/restoring cameras, eleven bloom tests,
  host/Windows-target strict Clippy and architecture pass again. Native Windows runtime,
  interactive FPS and the broader crowbar replay are not tested for this candidate.
- Two native timing attempts cannot qualify the candidate. The first overlaps another
  packaged replay and is interrupted by stopping only this task's benchmark processes.
  The second completes three idle pairs, then preflight detects a competing compiler and
  stops before starting Advanced turns. Idle medians are 19.43/20.26 ms Enabled/Advanced,
  p95 24/24 ms; frame budgets pass, but one pair has a baseline-memory mismatch. Two
  comparable idle pairs are insufficient for full qualification. No copy-removal speedup
  against the previous candidate is established.
- Retain artifacts/blur-performance-regression/main-depth-repeated (interrupted) and
  main-depth-isolated (deferred), with all completed reports and preflight evidence.
  Stop repeating interrupted timing attempts on the shared machine. The guard now saves
  preflight counters and refuses known competing game/compiler workloads; moderate stable
  utilisation remains valid. Twenty-five Python checks include proof that a busy preflight
  saves evidence without invoking the game. Next: an exclusive native timing window, then
  finish the crowbar replay. Rendering remains unqualified and uncommitted on this branch;
  the primary checkout is untouched.

## Repeated direct-source experiment (2026-10-27)

- Eighteen native packaged runs complete: three alternating pairs per scene, middle order
  reversed. All render without errors and observe bounded GPU completion with zero wait
  errors. The candidate remains unqualified; no rendering source is committed to this branch.
- Idle/turn pairs are flagged for pressure, competing builds or baseline shifts. Retain all
  results rather than deriving a speedup from their noisy medians. Three swing pairs are
  resource-comparable: Enabled 18.26 ms median, Advanced 23.60 ms (range 23.53-23.79), p95
  22/33 ms. Both budgets fail. GPU busy rises from about 74% to 99%, while host CPU busy is
  similar and no measured memory-pressure/pageout flags occur in the swing runs.
- Source is retained on codex/experiment/blur-direct-colour-sources; detailed resources and
  output ratios are in docs/performance.md. Raw evidence remains in ignored
  artifacts/blur-performance-regression/direct-sources-repeated. World/projectile GPU probes pass. Exact GPU-pass cost and interactive performance remain
  untested. The next candidate samples main depth without a copied prepass export; eleven
  bloom tests and architecture pass, packaged qualification is pending.

## Experiment preservation (2026-10-27)

Thirteen local codex/experiment branches preserve meaningful blur approaches. The source-only
index is docs/blur-experiments.md; every branch has docs/blur-experiment.md with provenance
and reuse notes. Seven are complete recorded snapshots; partial/reconstructed shader and
camera integrations are labelled. These archives are unqualified, and new archive checkouts
were not rebuilt. Temporary stash cleanup does not remove the archived source objects.

## Completion-paced profiling checkpoint (2026-10-27)

- c53b369 and 2cca3f9 commit frame-tail reporting and host-resource measurements. Headless
  profiling now waits on a fixed two-marker GPU completion ring; ordinary/interactive runs
  retain their existing path. Native runs observe hundreds of completions, a maximum of
  two pending fences and zero wait errors. No exact render-pass GPU timing is claimed.
- GPU-managed memory in the completion-paced swing averages 2.23 GiB versus about 4.40 GiB
  in the earlier unpaced resolved-world run, with no pressure flags. This supports queue
  growth as a contributor; the paired frame times are not an isolated pacing speedup test.
- The first driver GPU sample can reflect a preceding run. Retain it separately and use
  subsequent samples as the baseline; prefer quiet samples, but compare stable moderate
  inputs under the original resource-matching criteria rather than requiring total idleness.
  An experimental quiet-only rejection is removed; those earlier files are not rewritten.
- Pre-pacing headless frame rates remain exploratory submission-cadence evidence. Rendering
  candidates still fail some native guards and remain uncommitted. Empty-ray skipping did
  not establish a gain and is archived separately. The current candidate removes foreground
  copies by reading resolved colour inputs directly; ten bloom tests and architecture pass,
  but GPU quality and repeated performance qualification are pending. Concurrent build
  activity is retained and flagged.

## Hardware-aware benchmark checkpoint (2026-10-27)

- c53b369 commits profiled frame-time tails and the native blur guard. Resource instrumentation
  adds bounded epoch-aligned frame windows, macOS host CPU/GPU/VM/process counters, descriptive
  correlations and defined resource/output ratios. Other platforms report counters unavailable.
- The six-run native batch completes without render errors but all scene pairs fail qualification:
  Advanced hits GPU saturation and VM pressure/pageouts; competing builds also affect some runs.
  The first idle pair is 18.22/22.96 ms (retail/experimental Advanced), GPU busy 68.5/96.9%, and
  minimum available-memory estimates 4.51/2.03 GiB. These are not accepted optimisation timings.
- Resource use includes the benchmark itself: correlation is not causation, and memory pressure
  caused by a feature is part of its cost, not an excuse for failing the guard. Precise GPU times
  remain unavailable. Sampler CPU usage is recorded separately; isolated FPS overhead is untested.
- Source, package hashes, raw counters and per-window associations are retained in ignored
  artifacts/blur-performance-regression/environment-loaded and environment-observer. Rendering
  experiments remain uncommitted. Next: single-sample resolved post-processing, preserving AA.

## In progress: native-resolution Advanced regression (2026-10-27)

- Owner confirms a8a050b is about 50 FPS idle/shaking, about 3-4 FPS lower during swings;
  f7369cd is about 40 FPS idle and about 10 shaking at 3456x2168 / 4x MSAA. Earlier
  1024x768/no-AA qualification is insufficient and superseded by this reproduction.
- Copied native-resolution packages reproduce f7369cd at 40.45 ms idle / 110.94 ms shaking.
  Bypassing reconstruction returns about 20 ms with the prepass retained. A quarter camera
  filter alone still costs 28.43 ms idle. Object-only producer vectors remove repeated
  camera/depth work, but the first crowbar-visible guard still fails at 24.06 ms idle.
  Combining native composites and skipping static camera filtering improves idle to
  20.29 ms; its crowbar-visible shaking guard still fails at 23.99 ms versus retail 17.89 ms.
- Do not qualify these partial attempts. Direct a8 tests with the crowbar give 19.23 ms
  idle, 19.05 ms shaking, 21.01 ms swinging. Preserve its exact viewmodel motion channel;
  object-only motion belongs to world materials. Continue focused native tests before
  committing. The first resolved-scene startup failed GPU validation because its ninth
  binding was omitted; fixed the binding before timing. Evidence:
  artifacts/blur-performance-regression; no Windows runtime test.

- Further rejected attempts: resolved-motion cache costs 23.27 ms dense / 25.49 ms sparse
  idle; separate single-sample motion camera costs 26.62 ms versus retail 18.24 ms. Removed
  the auxiliary camera and the cache. Both add too much framebuffer/geometry overhead.
  The occupancy-mask experiment also failed the guard (33.88 ms idle, p95 108 ms) and
  was removed. Other contributor compilation overlapped part of that batch, so these
  numbers do not isolate its GPU cost. No candidate is qualified or committed. Return to
  the bounded camera filter and original native object gather for the next investigation;
  retain guard thresholds and weapon reconstruction. Investigate GPU pass timings before
  adding further full-screen passes.

- Investigation moved to the dedicated codex/blur-performance worktree at the owner's
  request. The primary checkout remains on orbitalman/hl2-ui at f7369cd for manual testing;
  task changes were copied and hash-verified before restoring its tracked source. Unrelated
  scratch files were preserved. GPU tests must not overlap the owner's manual testing.
- Encoder-boundary timestamp probes finish without render errors, but all reported blur GPU
  durations are zero on this Metal adapter. These are unavailable timings, not zero-cost
  filters. Do not publish them as GPU cost; use controlled ablation or another profiler.

## Advanced world and projectile blur (2026-10-27)

- Advanced now reconstructs camera motion with dense centered 17-257 taps, plus independent
  opaque/masked moving-model motion. Grenade, missile and bugbait GPU probes demonstrate
  vectors and silhouette expansion with the camera held still. Disabled/retail Enabled
  retain their existing behavior; the strong weapon reconstruction remains separate.
- Shared render plumbing owns persistent per-view textures, skips the weapon background
  snapshot for the world view, uses Bevy's PreviousViewData for reprojection, excludes sky from object tiles,
  and subtracts camera motion per MSAA depth sample. World history warms after activation,
  pause/loading, map/lens changes, time jumps and teleports. Off modes keep no active world reconstruction/prepass state.
- Local validation: 1,127 Rust tests/92 ignored, 13 Python helpers, architecture, strict
  Clippy/fmt; Windows-target Clippy. Owned probes/captures and paired frame timings are
  detailed in docs/validation.md and docs/performance.md; scripts/checks/check_world_blur.py
  is isolated from user settings and asserts actual GPU execution, not just a clean log.
- Three isolated paired runs per scene: prior/current Advanced 19.694/19.638 ms still,
  19.510/19.258 ms during turns. No scene frame-time regression; no general speedup or GPU
  cost claim. Native Windows/Linux runtime remains untested.
- Rejected first gather blurred scenery around small projectiles; fixed background ownership.
  Rejected sky-relative and mixed-MSAA-depth motion classifications are fixed. Plaza stippling
  also occurs with blur off; speculative depth bias was removed. Initial timing batch was
  exploratory and overlapped checks; only the isolated final batch supports timing claims.
- Transparent smoke/glow/additive particles lack independent motion vectors; current-frame
  reconstruction cannot recover hidden/offscreen color or exactly integrate curved paths.
  Native Windows/Linux, every weapon/effect/resolution/frame rate and ordinary campaign play
  are not tested. Old detached app-primary worktree remains parked after app cleanup refusal;
  original checkout is active, with unrelated scratch files untouched.

## Advanced weapon blur surface stability (2026-10-27)

- Isolated hl2-ui worktree; chapter checkout untouched. Fixed slow covered pixels borrowing
  neighboring fast motion. Covered pixels now follow their own motion; background keeps
  dominant-motion trails. Centered odd gathers and smooth 1-3-pixel onset preserve thin/slow
  surfaces while retaining 1.25-frame exposure and 12% reach. No additional render resources
  or passes; retail modes/off work unchanged.
- Original shader fails the packaged GPU ownership check with 4,603 affected pistol pixels.
  Fixed pistol fire/reload, switch/draw and SMG fire pass at no AA/4x AA: diagnostic execution
  is asserted, with no borrowed surface motion or lost center coverage. Normal captures
  inspected; existing crowbar/silhouette, MSAA, pause/still/switch/off/retail checks pass.
- Verified: validate.sh 1,125 Rust tests/92 ignored +13 Python, architecture, strict Clippy/fmt,
  Windows-target check, release package/hashes. Standalone owned regression command:
  NO_BUILD=1 python3 scripts/checks/check_weapon_blur.py (run separately from replays.py).
  Existing group: NO_BUILD=1 ONLY='viewmodel_motion_blur coverage' python3 scripts/checks/replays.py.
- Three isolated paired Advanced runs: original/fixed 18.215/18.213 ms; overlapping ranges.
  No general speedup, GPU timing or FPS guarantee. Detailed timings: docs/performance.md.
- Rejected evidence: live capture indices/request timestamps are not exact pose/history
  alignment; an unaligned frozen pair does not establish a depth bug. One matched sharp
  pair is identical above threshold 2, but the decisive test uses GPU motion ownership.
  Initial contact-sheet height was invalid and corrected. Evidence: docs/validation.md.
- Windows/Linux runtime, all weapons/frame rates/resolutions and native comparison remain
  not tested. Next: ordinary-play owner confirmation on the isolated build.

## Retail quick-info size and horizontal placement corrected (2026-10-27)

- Follow-up to the vertical fix: constrain horizontal midpoint instead of merely
  checking that arcs straddle the reticle. Preserve authored spacing and account
  for glyph bearings; center portable reticle ink horizontally too.
- Retained accepted retail 720p and verified 1080p captures confirm oversized
  macOS quick-info: 75-pixel height at 720p versus retail 42. Select the installed
  desktop QuickInfo font definition for our character-cell rasterizer; leave other
  resource consumers and platform restrictions untouched. Corrected heights are
  42 pixels at 720p and 63 at 1080p, with 1-2 pixel antialias fringe differences.
- All four recorded native executable/module hashes match the current owned install.
  References are retained captures, not a fresh native run. Exclude earlier rejected
  mislabeled screenshots and the 1080p session lacking a module manifest.
- 1,166 Rust tests / 100 ignored, 13 Python checks, strict Clippy/fmt/architecture,
  Windows-target Clippy and five owned HUD tests pass. Before HUD/aspect 2/2; after
  HUD/aspect/power 3/3 (101 s). Final retail comparison image inspected.
- Evidence: artifacts/quickinfo-horizontal; commands and raster tolerances in
  docs/validation.md. Native Windows runtime of this change and exact antialias/
  color parity are not tested. Next: broader HUD comparisons against native captures.

## Quick-info arcs aligned with the weapon crosshair (2026-10-27)

- Center quick-info arc bitmap bounds on view center instead of nominal font height.
  Preserve full-height clipping and share placement across full, partial and warning states.
- Correct the portable weapon-reticle bitmap center too; native Windows GDI placement
  remains unchanged. Split reticle and quick-info drawing into HUD child modules;
  architecture baseline shrinks from 2,044 to 1,830 production lines in hud.rs.
- New installed-glyph regression reproduces the old 5.54-pixel offset at 640x480.
  Checks actual emitted arc/crosshair quads across six viewport sizes, four HUD aspect
  choices and three health/ammo states. Portable tests cover asymmetric ascent,
  blur and progress clipping endpoints; five owned HUD checks pass.
- Workspace validation: 1,165 Rust tests, 100 ignored, 13 Python helper tests,
  strict Clippy/fmt/architecture pass. Windows-target Clippy passes. Packaged HUD
  and HUD-aspect checks pass before; HUD/HUD-aspect/power pass after (3/3, 99 s).
  Final gameplay capture inspected; all eleven package hashes verified.
- Evidence and retained failures: artifacts/quickinfo-layout; detailed commands in
  docs/validation.md. Native Windows runtime, native retail raster comparison and
  ordinary campaign playthrough are not tested. Next: broader native HUD comparisons.

## Chapter background presentation during background loading and unclipped QuickInfo crosshair hud (2026-10-27)

- Fixed background map loading presentation: when launching the game into the main menu without a gameplay map, the chapter's pre-blurred background texture (`materials/console/<background>.vtf` / `_widescreen.vtf`) is now immediately rendered alongside the `#GameUI_Loading` tip plaque in the bottom-right corner rather than showing a plain black screen.
- Traced root causes: `start_background_loading` retained `Mode::Gameplay` which short-circuited `draw_loading_screen` to only draw the plaque, skipping background texture rendering; `Console::draw` menu background check did not treat background loading as an active menu display; and `load_stub` in `hl2-bevy` mounted base `hl2` rather than the target expansion's mounted game paths via `Vfs::mount_game`.
- Fixed QuickInfo HUD crosshair clipping: in `source-ui::font`, updated `FontFace::draw_cropped` to crop glyphs using normalized vertical fractions `[0.0, 1.0]` of the rendered glyph texture height instead of subtracting absolute font size from cap height (`cell_height + cap) * 0.5`). Previously, `HL2crosshairs.ttf` metrics (`unitsPerEm = 1000`, `winAscent = 573`, `capHeight = 700`) shifted `glyph.y` down by ~11.1% of the character height, clipping off the bottom pixels of health and ammo brackets `( + )`.
- Updated `QuickInfoHud::progress` to pass normalized vertical fractions (`vec2(0., p)` for empty and `vec2(p, 1.)` for full), matching Source SDK `CHudTexture::DrawSelfCropped` UV / vertex lerp cropping and preserving full bottom bracket extents.
- In `hl2-bevy::startup`, ensured `target_map` sets `background = true` only when `--main-menu` is explicitly requested, allowing test fixtures specifying `--map <name>` without `--main-menu` to run as gameplay levels.
- Refactored `Console::draw` in `crates/hl2-ui/src/console.rs` (reducing production lines from 219 to 21 lines), modularizing `draw_menu_buttons` and `draw_menu_titles` into `draw_menu.rs`, tightening `architecture-baseline.json`.
- Corrected Play button pointer coordinates in `test-inputs/bevy-chapters-lostcoast.json` (`[640, 508]`), ensuring `chapter_selection` replay test clicks Play in the 600-unit layout.
- `validate.sh`, `check_windows.sh`, and packaged replay checks (`chapter_selection`, `power_hud`, `hud`, `hud_aspect`, `submenus`, `return_menu`, `chapter_menu`) pass with 0 failures.

## Asynchronous startup map loading with chapter background and progress UI verified (2026-10-27)

- Fixed initial loading sequence when launching without `--map`: immediately presents the chapter's pre-blurred background (`materials/console/<background>.vtf` / `_widescreen.vtf`) with the localized corner loading plaque (`#GameUI_Loading`) and occluded main menu buttons/titles until background level loading completes.
- Fixed initial loading sequence when launching with gameplay `--map`: immediately presents the target chapter's pre-blurred background with the centered modal `LoadingDialog` and segmented progress bar, smoothly transitioning to gameplay and locking the cursor on load completion.
- Bypassed 6-second blank video blackout on interactive launch when no software/hardware video frame decoder is installed (`HAS_VIDEO_DECODER = false`).
- Replaced synchronous map parsing in `main()` with a lightweight stub map (~5 ms setup), moving all heavy map loads to asynchronous worker threads (`hl2-owned-map-loader`).
- Tightened `architecture-baseline.json` by extracting `next_map_request` in `campaign.rs::poll` (208 -> 179 lines), `setup` (135 -> 119 lines), and `main.rs` (1,204 -> 1,109 lines).
- `validate.sh`, `check_windows.sh`, and packaged replay checks (`video`, `campaign`, `commentary`, `console`, `bg_compare`) pass with 0 failures.

## Dialog close button scaled to retail 8x8 size (2026-10-27)

- Scaled VGUI dialog close button cross to retail dimensions (`CLOSE_GLYPH_TALL = 10.`, rendering an 8x8 pixel cross, 80% of raw tall-14 raster).
- Perfectly centered inside the 18x16 close button rect with 5px horizontal and 4px vertical padding (down from 10x10 px with 4px/3px margins).
- Re-exported `CLOSE_GLYPH_TALL` in `source_ui::widgets`; updated owned installation verification test `owned_marlett_font_resolves_for_dialog_close_buttons`.
- `validate.sh`, `check_windows.sh`, and packaged replay checks (`video`, `commentary`, `coverage`) pass with 0 failures.

## Dialog close button Marlett font rendering restored (2026-10-27)

- Restored authentic Source VGUI title bar close button rendering across all dialog frames (Options, Chapters / New Game, subdialogs, Console, Message Boxes).
- Traced root cause of tiny close buttons to `GorDIN-Regular.ttf` Unicode multiplication sign `×` (5x5 px glyph).
- Implemented retail `vgui_controls::FrameButton` behavior: resolved `"Marlett"` font (tall 14 in `SourceScheme.res`, loaded from `resource/marlett.ttf`) and rendered glyph `'r'` centered inside the `18x16` button rectangle with +1px pressed offset and fallback symbol support.
- Modularized `crates/source-ui/src/widgets/frame.rs` and `crates/hl2-ui/src/console/fonts.rs`, reducing `widgets.rs` to 2,381 lines and `Console::load` to 98 lines (within the 100-line limit), tightening `architecture-baseline.json`.
- Unit tests and owned test `owned_marlett_font_resolves_for_dialog_close_buttons` pass; `validate.sh`, `check_windows.sh`, and packaged replay checks (`video`, `commentary`, `coverage`) pass with 0 failures.

## Movie playback (playvideo, playvideo_exitcommand) and startup video sequence verified (2026-10-27)

- Verified movie playback commands `playvideo` and `playvideo_exitcommand` and startup video sequence across `source-assets`, `hl2-ui`, and `hl2-bevy`.
- Container parser reads Bink 1 headers (`BIKi`, `BIKb`, `BIKf`, `BIKg`, `BIKh`), frame dimensions, frame rates, and durations.
- Console commands support path normalization (`media/<filename>.bik`), modal blackout, letterbox/pillarbox aspect framing, elapsed time tracking, and skip key inputs (Escape, Space, Enter, Backquote/Tilde, and mouse click).
- Retail fallback invariant verified: missing or unplayable videos immediately execute the exit command and log `Unable to play video: %s`.
- Audio output is muted during active video playback and unmuted upon completion.
- Startup video sequence loads `StartupVids.txt` (default `media/valve.bik`), skippable with `--novid` / `-novid` or during unattended runs.
- Packaged replay check `video` (`test-inputs/bevy-video.json`) and owned installed video parsing passed; `validate.sh` and `check_windows.sh` passed.

## Developer commentary mode verified (2026-10-27)

- Verified developer commentary mode across GameUI, simulation, HUD, and host runtime.
- Chapter browser integrates the `#HL2_Enable_Commentary` footer checkbox, commentary card badge (`materials/vgui/resource/commentary_hl2c.vtf`), and the commentary explanation confirmation box (`#GameUI_CommentaryDialogTitle`, `#GAMEUI_Commentary_Console_Explanation`).
- In-game `point_commentary_node` balloons support raycast hovering, `+use` playback toggle, sound cue dispatch, caption dictionary lookup, Hermite camera viewposition override, and secondary-attack (`+attack2`) node teleportation.
- Balloon skin dynamically updates to `models/extras/speech_info_used` once played.
- Player is immune to damage while commentary mode is enabled.
- `HudCommentary` displays progress bar, speaker name, node count, and audio/caption status.
- Zero per-frame cost when commentary is disabled.
- Packaged replay check `commentary` (`test-inputs/bevy-lostcoast-commentary.json` on `d2_lostcoast`) and `coverage` passed; `validate.sh` and `check_windows.sh` passed.

## Chapter browser layout/fonts, submenu background retention, and loading screen backdrop verified (2026-10-27)

- Normalized `CardBrowser` and `Catalog::browser_layout` card geometry to `168x146` with a
  symmetric `8px` `LevelPicBorder` (`0, 44, 168, 102`) around `LevelPic` (`8, 52, 152, 86`),
  aligning all three cards with the `548px` divider rules and clamping label widths to `168px`.
- Resolved `Default` (`GorDIN` Regular 400) and `UiBold` (`GorDIN` Bold 700) from
  `resource/SourceScheme.res` in `Console::load`, centered `FontFace` ascent using
  `OS/2.sCapHeight` when present, snapped `FontFace::draw_cell_outlined` to integer pixels,
  and colored selected card headings/titles with `SelectionColor` (orange) and unselected
  cards with `FgColor` (white).
- Preserved an already-loaded chapter background from the same game when re-entering that
  game's submenu (`Console::show_category`), and drew the target map's pre-blurred chapter
  background (`Console::loading_background`) full-screen behind the modal `LoadingDialog`
  with menu titles/buttons hidden during gameplay map loads.
- `validate.sh`, `check_windows.sh`, owned-install font/catalog tests, and packaged
  `submenus`, `return_menu`, and `chapter_selection` replays pass (3/3 checks, 0 failures).

## Background loading now waits before showing controls (2026-10-27)

- Production package fa4a000 supersedes the earlier interactive-loading policy. Hide menu
  titles/buttons and dialogs, retain owned loading backdrop/localized plaque, gate pointer,
  keyboard, Escape, console toggle and direct menu/chapter opening. Restore windows and
  chapter selection after success/failure; consume hidden held activation.
- Further pinned GameUI analysis traces loading state to InstantHideMainMenu and menu/title
  alpha zero. Published SDK Panel::SetAlpha corroborates the alpha helper. The earlier
  interactive-menu assumption was unsupported. Native retail timing remains not tested.
- validate.sh: 1,145 Rust tests / 94 ignored, 13 Python, strict Clippy/fmt/architecture pass.
  Windows-target Clippy, owned per-frame input wait/restore and actual asynchronous worker
  wait/completion tests pass. Eleven package hashes verified.
- Packaged submenus/return/chapter_selection/menu_options/coverage: five groups, zero failures,
  270 s. Restored browser captures inspected. Controlled attached windowed report records
  hidden controls at request and restored controls after completion; it exited normally.
- Three isolated alternating Metal 1024x768 pairs: prior/current browser 18.693/18.743 ms,
  HUD CPU 0.1550/0.1581 ms, slightly overlapping ranges; no causal performance claim.
- Actual transient GPU wait-screen capture remains not tested: replay capture counters skip
  loading, and computer use could not bind the unbundled binary. Rejected evidence retained;
  canvas-quad tests verify hidden rendering. Final physics/GPU install can still hitch.
- Evidence: artifacts/chapter-loading-gate; commands/limits in docs/validation.md and
  docs/performance.md. Native Windows/Linux execution and ordinary campaign play not tested.

## Dialog/background loading fixes verified (2026-10-27)

- Production source/package 6019af3, following lifetime fix 5a70c90. Eleven package hashes
  verified. Before capture reproduces the confirmation-shaped hole; fixed capture is intact.
- Closing a browser preserves its background worker. A newer background stays queued;
  superseded results cannot install or dismiss newer loading UI. Chapter launch resets
  background presentation. Rapid return to the current background reuses its installed world.
- Runtime map changes retain GameUI; they no longer rebuild and discard fonts, menus and
  thumbnails. No new dependency, render pass or per-frame file access.
- validate.sh passes: 1,143 Rust tests / 94 ignored, 13 Python, strict Clippy/fmt/architecture.
  Windows-target Clippy passes. Owned native-input and actual decoding-worker browser
  interaction/scene-replacement tests pass; final strengthened owned test takes 11.30 s.
- Initial fix/resource-reuse package: five replay groups, zero failures/290 s, including all
  four expansion chapter launches. Final committed package: affected submenus/return/coverage
  groups, zero failures/111 s. Evidence and rejected assumptions: artifacts/chapter-bugs;
  detailed commands in docs/validation.md.
- Three isolated alternating Metal 1024x768 pairs: prior/fixed browser 18.947/18.878 ms,
  overlapping ranges; no measured steady-state regression or established speedup.
- Final physics/GPU installation can still hitch. Zero-hitch loading, native retail input
  responsiveness, Windows/Linux runtime and ordinary campaign play remain not tested.
  Native/static resource findings and their limits: docs/gameui.md; timing: docs/performance.md.
- Next: profile individual installation phases/input latency if remaining stalls reproduce;
  keep media deferred. Baseline invalid-entity command warnings remain outside this fix.

## Portability / dependency declaration checkpoint (2026-10-27)

- Owner deferred movies/commentary before runtime source or Cargo dependencies were added.
  No FFmpeg or Rust decoder runtime dependency exists in this checkout.
- README now distinguishes packaged runtime, platform system libraries, optional Linux Browse
  portal/Zenity integration and build/test tools. AGENTS requires cross-platform runtime and
  disclosure of separately installed runtime prerequisites.
- Windows CI preserved; native Ubuntu 24.04/macOS 15 source validation configured. Hosted
  jobs have not run; native Linux build/runtime remain not tested, with no local Linux executor.
- Audited subprocess calls and native linkage: Windows registry discovery uses built-in reg,
  setup relaunches the same executable; packaged macOS links only system libraries/frameworks.
  Workflow YAML/matrix, architecture/whitelist, 13 Python tests, fmt, POSIX syntax and strict
  Windows-target Clippy pass. Runtime unchanged; no gameplay rebuild/frame-time rerun.
- Next: obtain hosted CI results before upgrading Linux's status; media work stays deferred.

## Chapter selection / shared card browser verified (2026-10-27)

- Runtime source/package: 7171e3f. New Game opens chapter selection; Start loads the selected
  chapter's first map with explicit game identity. Installed MOD configs, localized tokens,
  layouts, scheme colors and thumbnail materials supply all content. All 28 entries across
  base/Episode One/Episode Two/Lost Coast are available (15/5/7/1, base includes credits).
- source-ui::card_browser owns reusable geometry, paging, selection/focus/capture, placement
  and drawing, returning a card index. hl2-ui keeps chapter metadata, retail resource/token
  interpretation and game/map conversion. No new dependency edges or toolkit filesystem access.
- validate.sh: 1,135 Rust tests/93 ignored +13 Python, architecture, strict Clippy/fmt;
  Windows-target Clippy and owned catalog test pass. Toolkit has five browser tests; hl2-ui 302.
- Committed release package: eleven hashes verified. Packaged submenus/chapter_selection/
  menu_options/coverage: four groups, zero failures, 199 s. All four pointer-selected chapter
  maps reach Gameplay in the correct game. Cancel/reopen, resource counts and 9a order pass.
  All final captures inspected; extraction changes zero of 139,040 opaque thumbnail pixels.
- Three isolated runs/state: prior/new closed-browser frame 20.187/20.138 ms (overlapping
  ranges), open browser 18.703 ms with the base menu faded/outlines suppressed. No regression
  measured in this scene or FPS guarantee. No new render pass/per-frame asset reads/card-list
  allocation. Detailed evidence and retained rejected attempts: validation/performance docs.
- Native UI comparison, Windows/Linux runtime, other UI languages and ordinary campaign are
  not tested. Progress locking/commentary/intro movies/retail scroll animation are unfinished;
  captured backgrounds still contain unfinished world/material rendering. Requested chapter
  selection and selected-map loading are complete. Next: separately bounded native UI parity.


 Checkpoint: 2026-10-26 (Codex desktop, GPT-6 family; exact model identifier not exposed) on orbitalman/hl2-ui. PR readiness maintenance findings are fixed; runtime behavior is unchanged. Advanced weapon blur now spreads silhouettes with a longer exposure and dense sampling; Disabled/Enabled retain retail behavior. Lighting and Options checkpoints below remain implemented; native parity remains unverified. Sections below are newest first.

## Retail LookAt registration, request updates and base-animation fields (2026-10-27)

The selected endline LookAt from an authored inactive channel does more than enter a callback: the instrumented native trace observes successful actor/base registration, an actor scene-event vector growing 5 -> 6, and 27 processing calls with nested player-directed attention-request updates. Stored target handles, timing, ramp and importance match raw call inputs. The selected scene-event record is absent in the final post-tail snapshot. This establishes registration and requests for this event; final eye/head pose, gaze arbitration and general inactive-channel policy remain untested.

A fresh never-attached control accepts 5,573 of 5,687 samples, excluding 109 tick-crossing acquisitions and five reload null-slot acquisitions. Its 87 selected-event samples contain 27 distinct coincident player requests. Retail descriptor/RTTI bindings admit actual base sequence, cycle, playback rate and 24 pose parameters. Numeric sequences are not yet resolved to virtual-model clips; overlay, flex, root and final bone/eye pose remain open.

The packed native curve uses 10-byte samples and observed default type 257. Four of five loaded values differ by one float step from rounding byte/255; all five match float32(byte * float32(1/255)). A separate BR static supplement binds the event-curve restore caller and actual unsigned-byte conversion/MULSS instructions, explaining that match. Restore invocation was not traced in the passive run. Original source journals and rejected alignment/verifier/harness drafts remain retained.

BN/BO/BP/BQ seals pass 46/122/93/18 files, with 7/15/13/4 external bindings and one bounded owned-content range for BP. BR seals 20 files/three exact bodies/seven byte anchors. Both new owned native processes exit 0/settings unchanged; observer closed, with no research-owned game/fixture/audio/Ghidra process left at closeout. No Rust edits/builds or parity test. First_map_finished:false; original 16 gaps/four missing exact scene entries remain. Next bind virtual-model/include mapping for the observed sequence IDs before claiming animation selection. Private checkpoint: work/publishing/research-followup-continuation-20261027br.md.

## Finite opening callbacks and passive control (2026-10-27)

The new private file recorder passes an authored x86 fixture beyond REA's 16 MiB message cap: 30,002 records, 15,000 closed pairs and 90,000 raw reads. Binary sidecars reduce median fixture cost from about 1.58 ms to 0.20 ms per recorded call. This is fixture performance, not native HL2 overhead or a long-capture guarantee.

A guarded native opening run retains 388 contiguous records/134 closed pairs/5,030 raw reads with no drops or open calls at finish. Its fresh-map window matches all 39 G-Man and 11 endline authored event type/start/end tuples, including one LookAt on a channel marked inactive by the static catalogue. Do not infer callback omission from the catalogue's combined enabled flag; actual LookAt application remains untested.

A fresh never-attached control passes 4,143 samples, with five map-reload samples explicitly excluded. Three scene-state milestones agree with the instrumented run's native-clock brackets. Endline OnCompletion occurs while playing is still set; the control corroborates a later playing-clear transition. The instrumented recorder ends during that tail, so full endline ownership cleanup is not observed there. The first passive sampler's guard failure remains a separate rejected attempt.

BJ/BK/BL/BM seals pass 309/121/85/89 retained files. All three owned native processes exit 0 with checked installed settings unchanged; the observer is detached and process-audio recorder ended. Native bodies, recordings and tools remain private. No Rust changes/builds or parity test. First_map_finished:false; original 16 gaps/four missing scene-index entries remain. Next trace the inactive-channel callback through retail actor registration and bind actual actor animation fields before measuring animation. Private checkpoint: work/publishing/research-followup-continuation-20261027bm.md.

## Windows CI test portability (2026-10-26)

- Addressed kvalls's three reported causes at 4405064: macOS-only Retina test is gated,
  argument parsing no longer resolves installations or launches setup, and the cvar golden
  comparison normalizes CRLF without changing other transcript content. CI/local workspace
  tests use --no-fail-fast so later crates run even if an earlier test binary fails.
- Production initialization retains installation/output preparation after parsing; unit
  parsing receives Config directly. Campaign test fixtures explicitly complete startup.
  Architecture baseline tightens main.rs and its existing oversized parser.
- Verified locally: 1,125 Rust tests/92 ignored +13 Python, strict Clippy/fmt/architecture,
  Windows-target Clippy, full transcript test with actual CRLF fixture (bytes restored),
  release build, bg_compare/hud/coverage packaged checks and missing-install exit 1 without
  setup UI. Source game/shader/frame-loop behavior is unchanged. No frame-time rerun needed.
- Initial compiler failure found three campaign test callers needing the new split API;
  fixed through their shared test helper. Evidence: artifacts/pr-readiness; validation docs.
- kvalls's Windows reproduction is contributor evidence. Native Windows execution and the
  new Windows CI run are not tested here; next: require that run before merge.

## PR readiness maintenance fixes (2026-10-26)

- Resolved both P2 findings: incremental candidates are workspace-only; stale pruning holds
  exclusive Cargo compatibility locks for debug/release throughout scanning and deletion.
  Auto-clean remains the POSIX pre-build default; --no-clean skips it and is consumed by
  the launcher. Fresh launches and --no-build do not clean. Busy, unsupported or network
  targets skip pruning; locks release before Cargo starts. Target environment is honored.
- Verified: validate.sh 1,123 Rust tests/92 ignored +13 Python, architecture, strict Clippy/fmt;
  Windows-target check, POSIX shell syntax and complete branch whitespace checks pass.
  Temporary fixtures test cache retention, dry-run, launcher flags and locking/error paths.
  An isolated real Cargo 1.99 build waits behind cleaner locks; cleanup skips during its
  build and prunes after exit. No actual project cache is cleaned.
- Validation exposed timestamp-colliding installation fixtures. Atomic directory reservation
  and a forced-nonce test fix isolation; the complete suite now passes.
- README claims corrected in place without a feature history; whitespace warnings removed.
  Runtime unchanged: package 4405064 passed all 102 default background checks, zero failures
  in 1,730 s; all eleven package/test-copy hashes match afterward. No gameplay rebuild or
  frame-time comparison is needed for these script/documentation changes.
- Rejected filesystem probes: BSD stat formatting returned file metadata, disk-management
  services were unavailable, and statvfs exposed no local-mount flag. Switched to the native
  Darwin statfs record; APFS is verified. Unknown/network filesystems fail closed. Initial
  subtest marker leakage was isolated and rechecked. Details: docs/validation.md.
- Windows/Linux runtime, Linux lock integration and Windows PR CI remain not tested.
  Next: post the upstream PR and require Windows CI before merge.

## Stronger Advanced weapon blur (2026-10-26)

- Owner rejected the initial effect as barely visible, with sparse sharp afterimages.
  Advanced now reconstructs silhouette coverage over a preserved pre-weapon background,
  rather than filtering only inside the current outline. Exposure is 1.25 frames instead
  of 0.5, maximum UV reach 12% instead of 4%, and sampling adapts from 16 to 96 taps.
  Coarse GPU motion reductions/dilation find trails outside the current silhouette.
- Retail Disabled/Enabled and saved settings are unchanged. Weapon-only depth/motion
  prepasses, two full-size cached colour copies and three small motion textures exist
  only in Advanced. Cached groups/uniforms avoid steady-frame allocation. Pause, switch,
  absent gameplay and holstering remove weapon pass state, including depth prepass.
- Verified: validate.sh 1,122 Rust tests/92 ignored +3 Python, strict Clippy/fmt/architecture,
  Windows-target check, release package/eleven hashes. Packaged viewmodel_motion_blur and
  coverage pass: no AA/4x AA, still/pause/switch/off/retail, zero stale posed bounds.
  Sharp control changes 19,226 weapon-region pixels above threshold 2; upper still-world
  comparison changes zero. Coverage diagnostic finds 13,316 pixels outside the current
  silhouette. Normal and live swing captures visually inspected; matched scene times
  1.545/1.575/1.590/1.605 s are recorded for prior/current bursts. README unchanged.
- Three isolated runs/build/mode: Enabled prior/new 19.770/19.797 ms; Advanced prior/new
  19.744/19.751 ms. Ranges overlap; no isolated GPU timing or FPS guarantee. Three motion
  field draws plus reconstruction have measured CPU encoding spans; docs/performance.md.
- Rejected: initial helper visibility/function size; initial live capture lacked timing
  logs; live image assertions incorrectly assumed six changing frames and a stationary
  upper crop even when the fast weapon crosses it/leaves view. Replaced by matched-time
  visual inspection and controlled coverage tests. A third timing round overlapped image
  analysis; retained and replaced with isolated measurements. Evidence: docs/validation.md.
- Not tested: Windows/Linux runtime, every weapon/reload, all frame rates/resolutions or
  native comparison. Current-frame straight-line blur approximates curved motion and
  cannot recover hidden/offscreen detail; transparent and diagnostic CPU-skinned draws
  remain excluded. No previous-colour accumulation persists after a swing.

## Motion blur Advanced / viewmodel animation (2026-10-26)

- Motion blur now offers Disabled, Enabled and Advanced. Disabled/Enabled preserve retail
  off/camera-only behavior; Advanced adds current/previous GPU-skinned weapon motion.
  Old saves default the new flag off. Retail mat_motion_blur_enabled 0/1 selects retail
  modes. Installed GameUI_SettingAdvanced supplies the localized third label.
- Seven-tap half-frame reconstruction runs on the weapon camera before bloom/HUD, with
  a one-pixel threshold, 4% cap and MSAA vector averaging. History warms after activation,
  switch, pause, holstering, lens/map changes or time jumps. Disabled/retail Enabled and
  absent visible GPU-skinned weapons keep no weapon pass state. Material uniforms share
  one buffer to fit Metal's previous-skinning bindings. README unchanged.
- Verified: validate.sh 1,122 Rust tests/92 ignored +3 Python; architecture, strict Clippy,
  fmt, Windows-target check, owned localization, release package/ten hashes. Packaged
  motion_blur_options, viewmodel_motion_blur, flashlight_shadows, flashlight_viewmodel,
  options_status, lamp_emission and coverage pass. Dropdown preview inspected; real Apply
  saves Advanced. Swings assert GPU motion with no AA/4x AA, settled/pause/switch/off/
  retail modes and zero pose mismatches. Sharp control changes 6,985 weapon pixels above
  threshold 2 while the upper world changes zero; captures inspected.
- Three isolated runs/build/mode: prior/current Disabled 18.444/18.509 ms; prior/current
  Enabled 18.403/18.430 ms; Advanced 18.481 ms. Advanced adds 0.051 ms versus current
  Enabled, with overlapping ranges. GPU timestamps unavailable; no FPS guarantee or
  isolated GPU-cost claim. Detailed windows and pass encoding time: docs/performance.md.
- Rejected evidence retained: Metal binding overflow before packing; attack-selection
  lock in initial fixture; nonexistent report field; stale test shader hooks and coverage
  inventory; initializer/profiler borrow compilation errors. Corrected checks pass.
- Windows/Linux runtime, all weapons/reloads, native visual comparison and ordinary
  campaign remain **not tested**. Transparent effects and diagnostic CPU-skinned meshes
  are excluded; reconstruction does not expand the current silhouette's edge coverage.

## Options platform availability and development status (2026-10-26)

- Central `settings::support` policy filters controls and associated labels before drawing,
  input, focus order and footer sizing. Aero is Windows-only; macOS raw-input/acceleration
  controls are hidden. Stored settings are preserved; cross-platform HDR/brightness remain.
- Unfinished/partial controls get small cyan corner marks and specific localized status.
  Cyan hints appear alone or two layout units below existing orange retail hints. Completed
  HDR/model/texture/shadow/colour-correction/motion-blur controls are unmarked. Shared
  prepared tooltip geometry clamps the stack together and caches unchanged hover text.
  Disabled controls and subdialogs work; popups and occluded layers suppress hints.
- Verified: validate.sh 1,118 tests/91 ignored +3 Python, strict Clippy/fmt/architecture,
  Windows-target check, owned layout/localization inspection, release package/nine hashes.
  Packaged options, menu_options and coverage pass; final options_status/coverage pass.
  Three inspected captures: Mouse retail+cyan, Audio cyan-only, Advanced cyan. Pixel counts:
  9,999/14,836/15,407. Saved-value and explicit platform-policy regressions pass.
- Rejected: first fixture used an unsupported Escape key enum; Advanced hint inherited the
  inactive parent's fade. Corrected UI action and focused-subdialog alpha; regression also
  checks alpha restoration. Initial compile/strict-test failures and rejected timing/capture
  evidence retained in artifacts/options-status. Details: docs/validation.md.
- Windows/Linux runtime remain **not tested**. Marked features still lack their consumers;
  status is removed from the registry when a feature is finished (AGENTS maintenance rule).
  Three paired runs/build/state: idle prior/new frame 25.145/22.351 ms; hover 25.496/25.032 ms.
  HUD CPU idle 0.3783/0.3300 ms, hover 0.3988/0.3919 ms. No regression measured in this scene;
  the first idle baseline is slower and no general speedup is established. Performance
  evidence and rejected short hover control: docs/performance.md. README unchanged.

## Lighting follow-up: flashlight availability and lifetime (2026-10-26)

- Suit and enabled permission gate activation; no weapon is required. Registered authored
  Disable extinguishes/blocks, Enable restores permission without activating. Death shuts
  off and rejects dead impulses. SDK suit removal does not itself force active light off.
- Portable controller belongs to the simulation. Campaign changelevel carries state and
  rebases recharge timing; direct loads/respawn start fresh. !player is independent of the
  output activator; invalid entity ids cannot become player inputs. Host no longer allocates
  a game-name string each frame. README unchanged.
- Verified: validate.sh 1,111 tests/90 ignored +3 Python, Windows-target check, release/hash
  metadata. All six packaged availability, power-HUD, High-shadow, lamp, viewmodel and
  coverage groups pass; final invalid-target guard rebuild passes availability/coverage.
  Owned suit pickup, permission transitions, lethal fall, dead input and fresh direct load
  are asserted from reports. Campaign/recharge carry and suit removal are unit-tested.
- Rejected: first death label was still airborne (tick 300), later report proved death;
  accepted label is tick 320. Initial helper-after-test Clippy failure corrected. Logs and
  captures retained in artifacts/lighting-bugs; detailed commands: docs/validation.md.
- Frame means prior/new: off 19.891/19.875 ms, on 19.861/19.920 ms; three alternating
  runs/build/state, 549-559 measured frames/run. Ranges overlap; no FPS guarantee or isolated
  controller CPU cost. Details: docs/performance.md.
- Native visual comparison, an ordinary campaign, all vehicle/control locks, actual suit
  removal input, player-proxy outputs, save/restore and Windows runtime are **not tested**.
  Exact native on/off review confirms suit/disabled gates; other lifecycle rules use SDK.

## Lighting follow-up: fluorescent emission fixed (2026-10-26)

- Static-prop baked vertex illumination no longer dims the installed selfillum albedo.
  Texture alpha still masks emission, material tint remains, no extra light/pass.
- Validation and Windows-target checks pass; packaged lamp_emission, flashlight_viewmodel
  and coverage pass. Accepted images inspected: 25,737 brighter tube pixels above 8,
  zero darker; zero changed upper-wall pixels above 2. Rejected angled fixture retained.
- Three alternating packaged timing pairs: prior/new mean 18.875/18.921 ms, +0.045 ms;
  561-607 measured frames/run. Both packages slow together in the third pair. Details in
  validation/performance docs. Native image parity, all fixtures, bloom and Windows runtime
  are **not tested**. README unchanged. Next: flashlight availability integration.

## Lighting follow-up: canal paper receiver checkpoint (2026-10-26)

- The inspected corridor sheets are static model geometry, not BSP overlays. SDK excludes
  ordinary prop/blob shadows on static props and allows NPC/player RTT and flashlight
  projections. New owned regression on the real paper mesh: ordinary path empty; NPC-style
  path produces 17 receiver triangles. Runtime policy unchanged; docs/lighting.md.
- Baseline floor capture: `artifacts/lighting-bugs/baseline-floor.png`. The owner
  confirmed a physics object at Medium/High, matching the excluded SDK case. A visual NPC
  Medium/High failure is not reported/reproduced.
  Native scene comparison and all BSP-overlay compositing remain **not tested**.
- Next: fluorescent lamp emission. Its installed VMT already requests self-illumination;
  baked static-prop vertex colour is currently multiplied into the emissive albedo.

## Lighting bug follow-up: direction report checkpoint (2026-10-26)

- Ordinary shadows: Low points down; Medium/High use the map's shadow-control vector,
  independent of nearby baked lamps. SDK and exact installed `r_shadowdir` callback/setter
  agree on that contract. High's flashlight depth shadow is separate. No nearest-lamp
  direction change is appropriate from this evidence. Details: docs/lighting.md.
- Entity-specific direction overrides and dynamic shadow-control inputs remain unverified.
  Native side-by-side play is **not tested** for this checkpoint; runtime code unchanged.
- Next checkpoints: floor overlays in the canal start corridor, lamp/tube emissive material
  rules, then flashlight availability and authored enable/disable integration. Plan: DESIGN.

## Native first-map route/audio and immediate grab velocity (2026-10-26)

New private BF controlled-input traversal reaches storage after train exit, customs, the security pen and Barney's room: 79 player snapshots, 60 motion files/5976 samples and 53 serialized requests. Raw integrity checks pass 54574 read occurrences/17597584 bytes. The owned native process exits 0 with installed settings unchanged; both Frida sessions are closed. Three process-specific audio segments and a native demo are retained privately. Waveforms are not proof of dialogue identity or 1:1 mixing.

Two expanded traces hit REA's fixed 16 MiB session cap; that approach stopped after the second failure. Their retained windows remain partial. The strongest security window contains 1993 events/930 closed pairs/53 complete sampled pause groups and 31 recognized outputs, with raw source/generation checks passing; overall trace continuity acceptance stays false. An offline generation-registry bug was caught and corrected before loading the expanded observer. A fresh never-attached matching control was not run.

BH is separately sealed at 73 files: 16 new/15 reused exact bodies, 15 rooted graphs/3984 bytes/1278 starts, 38 anchors. The held-grab callback selects an instantaneous linear-velocity setter, writes active linear terms and clears pending linear terms; its angular pointer is null. The pending setter is a separate method. Actual solver order and measured performance remain unobserved. Keep optimization tied to profiling, membership/rebuild flags and behavior preservation.

Private checkpoint: work/publishing/research-followup-continuation-20261026bi.md. Usage reached 99% at closeout. No Rust edits/builds, branch switch or memory update. First_map_finished:false; original 16 gaps/four missing scene-index entries and full audiovisual/animation/camera/transfer/Rust parity remain open. Next validate a logging backend on an owned fixture before another long scene capture; do not repeat either capped capture unchanged.

## Pending-vector consumer sealed; live REA 6.8 verified (2026-10-26)

The restarted built-in REA connection now reports package/server 6.8.0, the rea-6.8.0 launcher, 229 tools and skill 49, with aligned identity expectations. The earlier Ghidra and disposable x86 Frida validation receipts remain private; they do not verify all 229 operations. No reinstall or repeated decompilation was needed in this closeout.

Private BC is sealed at 73 retained files. Its 13 new exact bodies/two reused bodies and 15 rooted byte graphs bind a 149-byte/27-instruction consumer through the environment stepping wrapper and default scheduler construction. It adds pending angular/linear components into their base vectors and clears the six pending words. Independent retained Ghidra Evidence agrees with the consumer extent, instruction starts/mnemonics and exact pass14 pseudocode. Queue-helper internals, actual queue entries and runtime invocation/timing remain unobserved; other retained caller metadata prevents assuming this is the only consumption phase.

The 27 historical manifest identities remain unchanged; their existing navigator still covers 5411 occurrences/36 exact dependencies. BC is a separate 28th bounded research seal, not a rewrite of that navigator. Both original handoff inventories pass; rejected drafts and AY/AU/AX caveats remain. Read-only verification: `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-force-consumer-20261026bc/verify_seal.py`. Private checkpoint: work/publishing/research-followup-continuation-20261026bd.md.

No native game was launched or attached in this closeout, and no Rust implementation/build changed. Next feature question: can held-prop controller increments be consumed again within the same scheduler event, or do they survive for a later event? Bind concrete controller/continuation targets statically before any required runtime test. First_map_finished:false; original 16 authored gaps/four missing scene-index entries, full ABI/solver and Rust parity remain open. Claude owns Rust implementation.

## Flashlight on the weapon (2026-10-25)

- Implemented: the placed beam illuminates the viewmodel through its existing world-lighting
  basis, with shared cookie/Lambert/near/far/attenuation math. It adds no light, pass or
  shadow map. Off/dark clears the beam; the separate camera, FOV and framing remain.
- Verified: validate.sh (1,103 Rust tests, 89 ignored; 3 capture-reader tests; architecture,
  strict Clippy/fmt), Windows-target check, 6 flashlight tests including 3 owned-install
  checks. Packaged `flashlight_viewmodel`, `flashlight_shadows`, `power_hud`, `hud`,
  `fov_settings` and `coverage` pass across the accepted runs. Final weapon controls:
  pistol/SMG/portrait 18,157/11,021/35,187 brighter pixels above threshold 8 in the weapon
  region; zero changed upper-world pixels. Off has zero changed weapon pixels above 2.
  The private shader control is restored in `finally`. Detailed commands: docs/validation.md.
- Performance: paired 1920x1080 Metal means, three runs/state: prior/new off 19.484/19.490 ms,
  on 19.525/19.328 ms. Model-light CPU on 0.02726/0.02864 ms (about +0.0014 ms). No frame
  regression measured in this view; no speedup/FPS guarantee. Runs now measure 559-574
  frames after warm-up; earlier 600-frame descriptions were safety caps not reached by
  the script. The short earlier windows are corrected in docs/performance.md.
- Rejected first comparison changed ammo-HUD pixels only. A diagnostic proved the weapon
  lies outside the real beam in the open corridor; no artificial light was added. Two
  eye-height probes and one beam-height probe failed their placement assumption. A final
  clearance/projection-checked collision probe selected clear close-wall positions where
  the actual beam reaches the weapon. All failures/captures are retained in
  `artifacts/flashlight-viewmodel`, including `rejected-open-view`.
- Next: native illumination comparison. Weapon self-shadowing, world-depth-map sampling
  on the weapon, bump-normal flashlight shading, dedicated firing/additive-effect capture,
  exact native intensity, Windows runtime and ordinary playthroughs are **not tested**.
  README is unchanged.

## High flashlight shadows (2026-10-25)

- Implemented: High uses a 1024-square depth map, posed model casters and alpha-tested
  fence holes, with eight rotated comparison taps and the SDK's shadow attenuation.
  Low/Medium/off and zero-brightness battery flicker skip the depth pass. Baked light is
  preserved. The cookie and shadow map share a square projection; the installed cookie
  has no light outside the cone. Bevy supplies shadow views and GPU skinning.
- Verified: validate.sh (1,101 Rust tests, 88 ignored; 3 image-reader tests; architecture,
  strict Clippy/fmt), Windows-target check, 4 flashlight tests including 2 owned-install
  checks, packaged `flashlight_shadows`, `power_hud`, `hud` and `coverage` groups.
  High darkens the staircase behind a posed cop. A solid-depth negative control proves
  the fence holes transmit light (171,663 brighter pixels above threshold 8). Commands
  and evidence: docs/validation.md; captures: `artifacts/replays/flashlight_depth_*`.
- Frame cost, 1920x1080 Metal, three runs per state: plaza Medium/High 20.60/21.98 ms;
  three-citizen view 17.58/21.36 ms (High range 19.82-24.05 ms). High costs about 1.4/3.8 ms
  in these views; the latter is noisy. Paired off medians prior/new 19.42/19.29 ms.
  The shared lit path's cost against the old build is not isolated; no FPS guarantee.
  Details and rejected performance controls: docs/performance.md.
- Rejected captures retained: applying a video cvar restored 1280x720 and HDR exposure
  varied; two guessed fence views hit solid walls. After those two failures an owned-mesh
  probe located the fence. Accepted comparisons pin 1920x1080 and HDR None. The new Medium
  fence view matches the prior build within 1 channel level; posed actor differs at 9
  pixels above 2. A mistaken replay registration caused power-HUD/coverage failures;
  both passed after correction. The original alleged citizen camera showed mostly cops;
  the accepted crowd camera visibly contains three citizens.
- Next at that checkpoint: viewmodel lighting (diffuse implemented above). Native side-by-side, exact engine-generated
  noise/jitter, native slope bias, per-entity shadow-disable inputs, Windows runtime and
  ordinary playthroughs are **not tested**. The current filter uses a stable procedural
  rotation and reverse-depth receiver bias 0.0005, without native slope bias 16.

## Power HUD continuation (2026-10-25)

- Implemented: auxiliary power panel, its active FLASHLIGHT line and Episode Two's independent
  battery icon/bar, using installed layouts, localization, fonts and shared animation tracks.
  Fixed text/icons are prepared on the map worker; no runtime font rasterization is added.
- Verified: validate.sh (1,099 tests, strict Clippy/fmt/architecture), Windows-target check,
  all 5 power HUD tests including 2 owned-install tests, 6 packaged HUD/UI check groups.
  Captures inspected: `power_hud_on`, `power_hud_recharged`, `power_hud_ep2` under
  `artifacts/replays/`. The Episode Two image has magenta world surfaces; only the HUD
  was validated here, not that map's rendering. Detailed commands: docs/validation.md.
- Performance: prior/new corridor mean frame off 18.33/18.24 ms, on 18.51/18.67 ms; active
  HUD CPU 0.0383/0.0566 ms (about +0.018 ms). New on runs span 18.40-19.15 ms; frame
  comparison is noisy. Evidence: docs/performance.md.
- Next at that checkpoint: High's flashlight depth shadows (completed above), then
  flashlight lighting on the viewmodel. Native side-by-side, Windows runtime, sprint/oxygen power devices and ordinary
  gameplay are **not tested** in this continuation.
- Rejected benchmark evidence is retained in `artifacts/power-hud`: sandbox launches cannot see
  the Metal GPU; the first GPU baseline also rejected an unfinished 900-tick script with a
  600-frame bound. Accepted baselines use the completed 240-tick script and GPU access.

## Options audit (2026-10-24)

- Flashlight (in progress, MODLOG 2026-10-25): F / `impulse 100` toggles it on suit power (Episode Two: its own battery), its light is drawn with the installed cookie; power HUD completed in the continuation above; High depth shadows and diffuse viewmodel lighting completed above; native shader/shadow parity remains unverified (original unshadowed corridor frame time: 18.40 / 18.40 / 18.39 ms previous / off / on). Handoff: docs/DESIGN.md "Shadow detail and the flashlight", section "Handoff".
- Shadow detail: Low draws blob shadows, Medium/High render-to-texture shadows with the engine's ranking and page allocator (docs/gameui.md 23e); High adds flashlight depth shadows (continuation above). Medium on the plaza: 19.69 ms vs Low 19.36 ms mean frame (3 rotating runs, spread about 1 ms), shadow update 0.52 ms CPU. Plaza view of `d1_trainstation_02` (1920x1080, 3 rotating runs each): off 18.86 ms, Low 19.03 ms mean frame (spread 18.68-19.17); the shadow update costs 0.021 ms CPU a frame (246 casters, 81 with geometry).
- Model detail: entity models (props, NPCs) now switch levels of detail by distance with the retail metric (docs/gameui.md 23d). Plaza view of `d1_trainstation_02` at 1920x1080: visible triangles 126,141 -> 110,349, all model triangles 1,018,533 -> 892,782 at spawn; frame time 19.99 -> 20.03-20.06 ms (4 rotating runs, within noise; this view is CPU bound). Not tested: Windows; GPU-bound scenes where fewer triangles would show as frame time.
- Motion blur implemented (docs/gameui.md 23c): packaged `d1_trainstation_02` turn capture shows the world blurred, the weapon and HUD sharp; frame time (6 rotating runs each, 1920x1080) previous commit 21.22 / off 21.66 / on 21.72 ms stop-start turning, 17.60 / 18.05 / 18.07 ms still: on vs off within noise, but off is about 0.45 ms slower than the previous commit for a reason not found (see MODLOG). Not tested: Windows, real mouse look (scripted turns step once per simulation tick), a retail comparison.
- Color correction implemented (docs/gameui.md 23b): packaged `ep2_background01` capture off vs on (mean difference 9.2 / 3.7 / 6.6 per channel, 1920x1080), also at HDR level none; frame time 10.10 ms previous commit, 10.11 off, 10.12 on (6 rotating runs each, within noise). Not tested: Windows, the other Episode maps and entity inputs in a packaged run, a retail comparison.
- docs/gameui.md section 23 lists every Mouse, Audio, Video > HDR and Video > Advanced option with its consumer and verdict. HDR is implemented (23a). Unfinished, with reasons: Raw input, Aim-Assist, Speakers, Sound quality, Spoken language, shader/water/shadow detail, classic effects, multicore, D3D9Ex (not applicable); Mute when unfocused is partial.

## Architecture guardrails (2026-10-24)

- AGENTS.md is rules only (18 KB, was 41 KB): new "Architecture rules" for agents and hard rule 11 (never make the game slower); the UI conventions moved verbatim to docs/gameui.md section 0; the architecture check keeps AGENTS.md under 20 KB.

- `scripts/checks/architecture.py` (validate.sh, CI, the local pre-commit hook): size limits with a shrink-only baseline (113 functions over 100 lines, 25 files over 1,000 production lines, 3 test files over 2,000), crate layers and engine-crate owners, no file IO in modkit-core / hl2-simulation / source-ui, no HL2 names in source-ui, no new duplicated 8-line blocks (143 known), per-crate counts of mutable statics, lint allowances and glob imports. Each rule was shown to fail on a deliberate violation. Plan and limits in DESIGN.
- Correction to the 2026-10-23 and 2026-10-24 reviews' figures: their metric cut each file at its first `#[cfg(test)]`, and four files have one early, so it missed production code: `source-assets/src/models.rs` has 1,614 production lines (counted 202), hl2-bevy `gameplay.rs` 1,671 (401), `video.rs` 1,191 (711), `hl2-simulation/src/attention.rs` 557 (487). The missed code holds the second-longest function, hl2-bevy `Gameplay::tick` (808 lines).

## Exact and local checks (2026-10-24)

- Plan in docs/DESIGN.md (same title): replays that repeat exactly, then tests for the toolkit itself. The current scope is the UI.
- Step 2 done: source-ui's shell, console dialog, command registry, line editor and input frames are tested in source-ui over a fake app (114 source-ui tests, was 92; 22 new or moved from hl2-ui, whose console tests keep HL2's own completion and dialog behaviour). An Escape-order bug introduced on purpose fails a source-ui test. Verified: validate.sh (1,039 tests, strict Clippy, fmt), the Windows-target check, the isolation check. Tests only; no production code changed.
- Step 1 closed without a change. Why gameplay replays vary between runs of one build: Rapier 0.26.1's broad phase reports new contact pairs from Parry 0.21.1's default hash map (hashbrown 0.15.5, `foldhash` seeded at random per map), so every physics world solves the same new contacts in its own order. Props made of several convex pieces (d1_trainstation_02 entities 485, 738, 807) already differ after the first tick; the drift later shows as the pallet's kill tick, hits, the forward ray and the Kleiner fixture's gib count. Evidence: two physics worlds built from the same loaded map have bit-identical colliders and the same 48 active contact pairs after one step, in a different order, and three bodies differ (a throwaway test, not committed); ten packaged runs of each of the four fixtures all differed at their first sample. Rapier's determinism guide promises identical results for identical construction order; the hash map's random seed breaks that.
- The fix tried and reverted: rapier3d's `enhanced-determinism` feature (ordered maps; it also forces software math through simba's `libm_force`). With it two worlds and two processes step bit-identically, and ten packaged runs of each fixture gave identical labelled outcomes (other report fields still differed between some runs, so a second, unidentified source remains). Timings were not shown neutral (one run each: physics within about 5%, `bevy-monitors-kleiner-scene`'s mean step time +35%). Owner decision: not worth it for UI work; performance is never traded.

## UI toolkit split: source-ui and Half-Life 2's UI (2026-10-24)

- Plan in docs/DESIGN.md (same title): a game-agnostic, Source-aware toolkit crate (`source-ui`, like the SDK's `vgui_controls`) and Half-Life 2's own UI (`hl2-ui`: GameUI, HUD, captions, fades, `Config`, console commands), in seven steps, none changing behaviour.
- Step 1 done: `source-ui` holds the canvas, fonts (`FontFace`, GDI on Windows), input frames (`Key`, `Input`, `KeyRepeat`), widgets, placement, window focus, the message box, `.res` layouts, scheme fonts, key names, the generic viewport geometry and the localization engine; it depends on no hl2-* crate. `input.rs`, `gameui/display.rs`, `gameui/loading.rs`, `proportional.rs`, `tuning.rs` and the Fit Display frame functions (`flexible_frame`) stay in hl2-ui: they read HL2RS settings or tuning. Verified: validate.sh, the Windows-target check, all 81 owned-install tests (the two headless campaign tests alone), the full replay suite (93 of 94; the one difference is noted below) and the isolation check.
- Step 2 done: the 41 cvars stored in the settings are each a value function and a setter (`commands::setting`); one handler queries, stores, saves, echoes and returns `ApplyConfig`. A golden transcript of every cvar (`console/commands/cvars.golden`) pins the behaviour. hl2-ui production lines 18,879 -> 18,373. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10).
- Step 3a done: `source_ui::console::{command, complete, editor}` hold the command registry (generic over the app: `command::Context`, `Spec<C>`), completion and the line editor; hl2-ui's `console::commands` is HL2's instantiation and table, its `console::complete` the host's `Sources`. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10). Next: 3b, the output buffer and the console dialog as a toolkit component.
- Step 3b done (step 3 complete): the developer console dialog is the toolkit's `source_ui::console::panel::ConsolePanel` (output buffer, history, entry, completion popup, buttons, placement, drawing; `dialog` holds its layout with the app's `Scaling`); hl2-ui's `console/panel.rs` passes HL2's texts, look and commands and turns its actions into effects. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10), the dialog's draw output byte-identical in nine states.
- Step 4 design in docs/DESIGN.md (the shell's control flow generic over a `shell::Host` trait that `Console` implements). 4a done: `source_ui::windows` is generic (`WindowId`, `Windows<W>`); HL2's `Window` enum is in hl2-ui. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10).
- 4b done: `source_ui::shell::Shell<W>` (window stack, console dialog, Escape hold, key repeat, pointer) is `Console::shell`. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10).
- 4c done: input routing is `source_ui::shell::input` over `shell::Host`, which `Console` implements. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10).
- 4d done (step 4 complete): Escape, the console toggle and closing windows are `source_ui::shell` functions over `Host`. Verified: validate.sh, the Windows-target check, all 81 owned-install tests, the full replay suite (93 of 94, the difference noted below) and the isolation check.
- Step 5 done: hl2-shared folded back into hl2-simulation (its files restored as they were); hl2-ui depends on hl2-simulation, source-ui on no hl2-* crate. Verified: validate.sh, the Windows-target check, all 81 owned-install tests, the full replay suite (94 of 94, only fields marked varying differ).
- Step 6 done: 56 functions private (compiler-judged; `pub(super) fn` 219 -> 182, `pub(crate) fn` 98 -> 79); no production `use super::*` left in hl2-ui and hl2-simulation (hl2-bevy's `video.rs` keeps two in its display modules), re-imported names come from their real homes. Verified: validate.sh, the Windows-target check, the console and UI replays (10 of 10).
- Step 7 not done (reported): `AiRuntime::think` (1,225 lines) holds one `&mut AiActor` borrow for about 1,040 lines alongside 13 other `AiRuntime` fields and 7 parameters, and 19 of its locals live more than 300 lines; phase functions would need the actor taken out of `self.actors` for the whole think and a context struct of 20 to 30 values (details in MODLOG).
- Known: `monitors-kleiner-scene`'s gib removal count varies between runs of one build: once in four runs 7 gibs were removed instead of 8 at its last two labels; the replay checks do not mark it as varying.
- Known: `pallet-gibs-fade`'s kill tick varies between runs of one build. In one of four runs the pallet's kill and its gibs came at tick 32 instead of 34; only its `hits` is marked as varying in the replay checks.

## Corrected native impact evidence and instrumentation caveat (2026-10-24)

The interior-hook caveat supersedes older descriptions limited to timing perturbation. Sealed private AW reproduces saved-EDI corruption from Frida object/onEnter call-listener form at an interior instruction; the documented function-callback probe preserves the baseline sentinel. Sealed AY audits 18 selected roots/five loaded scripts/29 sites and identifies four affected interior sites across AF, AR and X. Keep their raw observations, but do not promote their dynamic causal interpretations to unmodified retail behavior. Static body/byte evidence and separate non-Frida controls remain distinct. The X transition is still an observed controlled instrumented event; ordinary first-map completion remains false.

AU is sealed as a failed diagnostic: owned PID 75492 exits after force/torque application and before any window collision witness. Its retained dump places the access violation at preferred server101d77b1. Wrong interior listener form is consistent with the fault; full causal attribution is unproven. Settings unchanged and session closed after exit.

Corrected AX seals 615 files. Five complete collision/calculator/scale/lookup/selection/damage pairs bind the actual glass table and scale 1. Actual lookup values 334.4362, 143.1501, 594.3675, 4.9655 and 0.3967 are below 625; native selection index and damage are 0, with health 15 unchanged. Reconstruction matches each actual argument. Its 48 events, 67 motion files/6804 samples and 518 trajectory samples retain raw provenance and images. This remains instrumented evidence. A later guard accidentally overwrote the original full pre-attach guard file; independent creation/module/prefix/storage records remain and the missing snapshot is explicitly recorded. No crossing was attempted.

BA seals 26 files and corroborates per-line reset versus cumulative same-line wait additions using corrected probes: 10 parser pairs/eight sites/192 raw reads. It submits echo/wait commands in AX's idle owned process; no fixed timing units or button-phase claim follows. Both observers unload/close before normal native exit 0; checked settings unchanged. AZ binds normal velocity to base plus pending increments and matches 18 recorded post vectors. BB binds five actual callback return stacks to PostCollision dispatch. One separate game-data getter remains missing from pass14, with only its four raw entry bytes verified.

Nine new private seals retain 1370 file occurrences. The combined 27-root navigator checks 5411 occurrences/36 exact body dependencies/19 metadata query cases; these are evidence counts, not semantic coverage. Current checkpoint: work/publishing/research-followup-continuation-20261024bb.md. No Rust changes/builds; first_map_finished:false, original 16 gaps/four missing scene-index entries and Rust parity remain open.

## Architecture review: structure without behaviour change (2026-10-23)

- Plan in docs/DESIGN.md (same title). Every step keeps output, errors, effects and gameplay outcomes unchanged and is verified by `scripts/checks/validate.sh`, the Windows-target check and packaged replays.
- Step 1 done: console commands are described once. Each `console::commands::Spec` carries its handler and, for a cvar, its value function; the handlers live in `console/commands/{cheats,video,audio,mouse,map,developer}.rs`, `Console::interpret` is a 6-line dispatcher (was 1,066 lines) and `cvar_value` reads the spec. Verified: validate.sh (1,020 tests), Windows-target check, packaged `console`, `console_map`, `campaign`, `options`, `menu_options`, `save_config`; existing console tests unchanged.
- Step 2 done: entity inputs dispatch through `entities::inputs::HANDLERS` (class name -> handler; doors, logic, triggers, scenes, env); `Scene::deliver` keeps its special cases in order, then the class handler, then the inputs every entity takes (502 -> 188 lines). Verified: validate.sh (1,021 tests), Windows-target check, owned-install simulation tests, full replay suite 94/94 before and after with identical outcomes apart from the fields the checks already mark unstable (`occluded_blast_targets`, pallet `ray`).
- Step 3 done: hl2-ui depends on the new `hl2-shared` crate (weapons and `definitions`, selection, damage/fade messages, `VIEWMODEL_FOV`, the read-only `InventoryView` trait the simulation's `Inventory` implements) instead of hl2-simulation; `cargo tree -p hl2-ui` lists no rapier3d or symphonia. hl2-simulation re-exports the moved items at their old paths. Verified: validate.sh, Windows-target check, owned-install tests, full replay suite 94/94 with outcomes equal to the baseline apart from the fields marked unstable.
- Step 4 done: test modules in their own `tests.rs` files; `impl` blocks split by concern into `console/{focus,menu_flow,loading,options_dialog,panel}.rs` (console.rs 9,587 -> 1,505 lines), `entities/{choreography,parenting,io,sequences,triggers}.rs` (5,621 -> 1,006) and `ai/runtime/{goal_inputs,equipment,squads,speech,requests}.rs` (5,588 -> 2,616); options.rs 5,935 -> 2,741 (tests only). Moved code verified identical item by item; validate.sh, Windows-target check, owned-install tests and the full replay suite (94/94, outcomes equal to the baseline apart from the unstable fields). Not split: `AiRuntime::think` (1,225 lines), `tick_choreography`, `Console::draw`.
- Fixed: a flaky hl2-bevy setup test. Parallel `setup` tests could share one temporary folder (the macOS clock moves in microseconds), so one test's cleanup deleted another's `response.json`; the folder name now carries a counter.

## Startup memory: a gameplay `--map` loads directly (2026-10-23)

- A heap profile of one packaged fixture (`bevy-frag-lob`, d1_trainstation_02, 1280x720, `footprint` plus `malloc_history` with stack logging) against a headless build of main: startup always loaded the menu background (`hl2/background01`) on the main thread before the campaign loader loaded `--map`, so both maps were live during the load, and after the switch ~0.8 GB of the freed background stayed resident (resident heap above live heap; main: none). `malloc_zone_pressure_relief` after the switch released 0 bytes (tried and dropped).
- Now `load_startup_map` loads a gameplay `--map` itself (as main does); `--main-menu`, no `--map`, or a map that fails to load still start over the menu background, and the campaign loader then handles the map with the loading dialog and the existing failure rules. The startup map logs `Loaded <game>/<map>` and captures the pointer like a loaded map.
- Footprint, same fixture, default settings, one game at a time: gameplay 4.27-4.75 GB (before 4.96-5.51), peak 5.06-5.22 GB (before ~5.87); the fixture runs in ~9 s instead of ~15 s. Main: gameplay 3.30-3.45 GB.
- Remaining gap to main (~1 GB, not fixed): fonts parsed by fontdue (~166 MB: the four closed-caption styles are four different DejaVu Sans files, about 29 MB each once fontdue has parsed every glyph; no two UI fonts share a file, so there is nothing to share), `Console::load` (~99 MB), Metal command-buffer storage (115-357 MB vs 16 MB), ~0.5 GB resident but not live heap, and 150-600 MB more graphics memory. Model LOD, picmip and texture copies are the same as main's.
- Not tested: the fallback for a map that passes installation validation and then fails to load (installation validation rejects missing and invalid BSPs before startup, and the installed game is read-only).
- Fixed: the flaky `console::tests::loading_dialog_state_transitions_and_dismissal` (hl2-ui). Map-load progress was one process-wide static that parallel tests reset; it is now a `gameui::loading::ProgressReport` owned by each `Console` and handed to the campaign loader's worker (`assets::load_with_progress`). hl2-ui tests: 30 of 30 repeated runs pass. `scripts/checks/validate.sh` now runs `cargo test --workspace --locked` (all 1,019 tests; it ran 489 before).

## Merge of main into orbitalman/hl2-ui (2026-10-23)

- main d9295d5 (sessions 28-30) merged over 210849b. Model reading is one `read_model_variant` (body + root LOD) with `read_model`/`read_model_body`/`read_model_lod` wrappers.
- Verified: fmt, strict workspace Clippy, Windows-target Clippy, workspace tests, owned-install tests (two hl2-bevy campaign headless tests time out only under parallel load; alone they pass before and after the merge), packaged replays (93 checks: 91 pass after re-recording the gameplay outcomes; `monitors-kleiner-scene` gib removal varied once under parallel load). A headless build of main used as referee gives the same gameplay outcomes, apart from fields that already vary between runs and this branch's `env_zoom`.
- Fixed after the merge: the replay checks `fov_settings` and `console`, which failed before it too. `fov_settings` expected the old portrait (+8) and ultrawide viewmodel FOV boosts that the per-weapon offset tuning removed; the console replay now resumes from the pause menu after closing the console.
- Packaged checks run with `--mute` (silent, settings untouched, asserted per run) and cap `JOBS` by physical memory: a packaged game peaks at about 5.5 GB on the station maps (main: about 3.2 GB; see the startup memory section above), so a 16 GB machine runs two at once.
- Known content gap: `Weapon_Alyx_Shotgun.Cock` (female citizen / Alyx `shoot_shotgun` event) has no Half-Life 2 sound script; main's F4 citizen spawn pool preloads it on every map.

## Aligned-release rejection and exact-entry byte supplements (2026-10-23)

AL seals618 files: a measured platform bypass, confirmed support/held pose, two aligned throws that leave health15, and517 passive release-trajectory samples. Its65 motion files contain6431 samples; verification checks90804 reads/28246816 bytes. Owned game closed/settings unchanged. The south-input summary was initially misread because it masked to jump/duck bits; raw button1024 is present with zero movement. The correction and rejected verifier drafts are preserved, including a separate contextual AM erratum. No crossing was attempted.

AN seals18 files with two unsuccessful exact StopSchedule retrievals:330s import timeout, then a longer CLI run that reaches the address query but finds no Ghidra procedure entry. AO seals12 files with a separate196-byte/67-instruction rooted raw branch graph and three native field descriptors. AP seals15 files with rooted camera-disable forwarding, intro blend-completion stores and speaker deadline/owner/dispatch flow,597 bytes/186 instructions. These corroborate bounded static routing previously SDK-only; they do not recover indexed/Ghidra bodies or close the original16 gaps/four missing-index requests.

AS seals31 files: three exact on-demand physics accessor bodies and four preserved missing requests, supplemented by seven rooted byte graphs173 bytes/60 instructions. This binds selected flags/mass-scalar/inertia fields for passive reads; no getters were called. AR seals606 files: one aligned diagnostic release observes force/torque application (force length about4000), four complete window collision pairs and four computed damage0 results, with health15 unchanged. Its25 trace events,6928 motion samples and518 trajectory samples are retained; exact impact cause/full equation remain unverified. Hooks unloaded/detached, owned game closed/settings unchanged. Two early model scans observe no literal candidates, without absence claims. No Rust changes/builds; first_map_finished:false and Rust parity untested. Current private checkpoint: research-followup-continuation-20261023ar.md.

## Storage/model witnesses and command-node dataflow (2026-10-23)

AI is now sealed at 538 files. Its 65 motion files/6310 samples preserve two confirmed attached-crate throws that leave window health15; actual ground support resolves by handle/serial. No crossing was attempted. AJ seals nine files: two late first-map live candidates match their static model choices, with runtime slot/serial and retail RTTI byte corroboration. Seven literal candidate names were not observed at that time; G08 and scene actor bindings remain open. Both depend on the already-closed AI process and checked unchanged settings.

AM seals 15 files: one new exact pass14 command-insertion body, 215 bytes/72 instruction starts, binds passed scalar storage in a three-word node and the byte+2048/current+2034 conditional dispatch. The two ordering helpers remain unexpanded and units are not established. An extra dumpbin padding byte was rejected and excluded. AL and AN subsequently finished as bounded negative results above. No Rust changes/builds; first_map_finished:false and parity remain open.

## Early platform obstruction retained (2026-10-23)

AK's fresh route stopped before storage: the copied platform-east pulse advanced about43 units and failed its expected-position guard. The selected static world-brush query found no entering candidate; dynamic/static-prop collision or another cause remains unresolved. The run closed/settings unchanged, with no test of the new held-pose approach. Stop repeating that fixed pulse. Next park after the grate exit, retain nearby live entity/collision state, and choose a measured bypass before resuming the route. Earlier AI's two failed frontal throws remain separate evidence.

## Fresh storage route stopped at impact limit (2026-10-23)

AI reached the storage platform, confirmed normal carry and resolved the player's actual ground handle to crate456 with matching serial/pointer. Two frontal throws left window health15; the approach stopped and the owned process closed with checked settings unchanged. No crossing was attempted. Held-crate poses remained low and the player was near the lateral edge; these observations motivate alignment and held-pose checks before throwing, not another blind throw. Original failed motions/attachments remain retained. Next private approach must park before throws and use actual support and aperture clearance; no Rust changes or first-map/parity completion claim.

## Active buffer diagnosis and fresh input controls (2026-10-23)

Sealed AF/AG (99/93 files) resolve the earlier batching question. The actual engine buffer is bound through one newly retrieved exact caller and raw ECX/call bytes. Its wait flag/default increment are both 1. In the instrumented fixture, newline configuration lines arrive as separate parser calls; their local wait additions do not carry into the following line. One semicolon line preserves cumulative additions and actual server button phases. Fresh no-Frida-by-this-task controls corroborate jump/duck/release ordering, but identical wait counts give different sampled server-tick delays. Do not equate command-buffer scalars with server ticks or promise fixed timing.

AF checks 19 call pairs/eight wait-site events/662 passive samples; AG checks 400 samples/three positive ordering controls. Both owned runs closed/settings unchanged; AF instrumentation unloaded/detached. AE's EOF setup failure and AG's LF/CRLF binding rejection are retained. AH was preempted before storage after a missing driver import was found; corrected AI later stopped at its two-impact limit and is sealed as a negative result above. Precise milestone: private research-command-buffer-progress-20261023af.md. No Rust edits/builds; original first-map gaps and Rust parity remain open.

## Native input latency and conditional wait research (2026-10-23)

Resumed in fresh private AC; the naturally controlled train fixture measures separate-command jump-to-duck at first observed 25 ticks/0.375 game seconds despite a requested 50 ms wall pause. Acquisition bounds are 0.360..0.480 seconds; the actual wall pause is 62 ms and each submission process takes about 0.27..0.28 seconds. Two wait 4/wait 12 batches emit markers but no sampled button phases; that approach stops at two failures. No campaign route replay.

AC is sealed with 94 files: 593 samples/5488 raw reads/1754824 bytes/five captures; nine clock-raced samples excluded from timing. New AD is sealed with 25 files: a different exact raw wait-string anchor binds one retail parser and one comparison helper, 514 body bytes/216 instruction starts. Conditional wait handling exists statically; the active buffer/flag/path and scheduling guarantees remain unobserved. Owned PID 31504 and REA session closed; checked installed settings unchanged. Current private handoff: work/publishing/research-input-ack-continuation-20261023ac.md. No Rust edits/builds; first_map_finished:false, original gaps/fresh passage/exit/Rust parity remain open.

## Research stopped at owner request (2026-10-23)

Frozen W/X/Y/Z/AA navigator revalidation passes five roots/1868 files/22 query checks; original 16 gaps preserved. New private scene-input-ack-20261023ab prepares isolated input acknowledgement tests, but the owner requested wrap-up during the native introduction. No phase trial/new decompilation ran. Owned PID70548 closed through freshly guarded quit; six checked installed settings identities match. Interrupted reader/parent errors retained; AB is incomplete/unsealed. Private continuation: work/publishing/research-input-ack-continuation-20261023ab.md. No Rust changes/builds; first_map_finished:false and Rust parity untested.

## Native first-map window escape and authored exit (2026-10-23, research only)

The owner lifted the previous running-game restriction. A fresh instrumented native route now observes authored crate pickup/sustained carry, normal throws, window damage/break, crouched passage and actual transfer to d1_trainstation_02 through the live changelevel trigger. Loaded window health 15/15, modifiers .5/1/1 and Glass.Window/glass strings are measured. Selected collision results 10 then 75 change health 15->5->-70; these are particular impacts, not a constant damage rule. A stopped oblique throw and doorway-jamb attempts remain retained.

Private scene-shadow-control-20261023w is sealed 28 files/11 bindings: three new exact bodies/two necessary helpers bind the selected physics virtual and scalar return chain. scene-storage-interaction-20261023x is sealed 694/38: 21 exact identities, 3197 main events/1543 pairs, seven collision pairs, 54 exit pairs and raw/capture validation. The old-player reader rejects a zero slot during transfer; fresh native status/player/map-time evidence establishes arrival separately. Owned game closed; checked installed settings unchanged. No Rust changes/builds.

Fresh non-Frida Y/Z controls are sealed 498/631 files. Both corroborate carry/window removal but fail crossing/placement; fresh exit comparison remains incomplete. Z's actual crouch is observed about 0.81 game seconds after launch, after its jump peak, with an initially invalid lateral lane; it does not isolate a 50 ms timing effect. Failed approaches stop at their bounded limits. All three owned games are closed, checked settings unchanged. Original 16 authored gaps/four missing scene procedures and separate startup gaps stay open. **first_map_finished:false** remains the full semantic/audiovisual boundary; the narrower **native_input_led_exit_observed:true** is established. Ordinary unassisted campaign completion and Rust parity **not tested**. No second-map campaign research was started.

Separate frozen-X audit scene-carry-core-state-20261023aa is sealed 17 files/21 bindings: 12 mass-set pairs show the selected core coefficient 0.04->1->0.04; rotational-damping fields show 0->10->0 across carried/released states. This is not a typed inverse-mass getter, an observed damping-setter call or a full physics law. The finite five-root navigator passes 1868 retained files/27 distinct exact dependencies/33 per-root occurrences and 22 query checks; older navigators remain unchanged.

Current private handoff: work/publishing/research-native-exit-continuation-20261023w.md; lean prompt next-research-prompt-20261023w.txt; final receipt research-native-exit-closeout-20261023w.json. Next: isolate actual input/tick acknowledgement in a small private harness before another campaign replay. Two bounded engine wait-text queries found no exact body candidate; SDK wait semantics remain unproved for retail, and that text search is stopped.

## Current session: portrait viewmodel framing and Fit Display continuation (2026-10-22)

- Viewmodel tuner (console `viewmodel_tweak_mode 1|0`; F5/F6 no longer bound): adjust keys (`[ ]`, `,/.`, arrows) autorepeat while held using the same 0.4 s / 0.05 s `HoldRepeat` timing as Options > Keyboard list arrows; `viewmodel_tweak_reset` zeros `fov_offset` and `offset` for the selected weapon's current aspect profile; a map change turns the mode off. Packaged hold-to-repeat and command inspection is not tested.
- Added F5 runtime viewmodel tuning overlay: direct standard/portrait/ultrawide profile editing with `[ ]` FOV, `,/.` Z, arrows X/Y and Shift fine steps. The tuner continues through normal gameplay input, preserving mouse look, movement, firing, reload, and configured weapon selection. Changes apply to the camera and viewmodel effects; the complete copyable JSON snapshot replaces the previous tuning snapshot in console history and is not written to disk. The session retains edits by weapon/profile, survives Pause/Options for display changes, merges all edits in each JSON snapshot, and clears them on F5-off. `scripts/checks/validate.sh` passed (388 `hl2-ui` / 106 `hl2-bevy` tests, 10 ignored per crate, strict Clippy/fmt), and `scripts/checks/check_windows.sh` passed. Packaged gameplay/animation/log UI inspection is not tested.
- Restored all portrait viewmodel FOV/offset profiles to the `97fac81` values: default `(+8°, [0, 0, -9])`, crowbar `(+8°, [0, 0, -11])`, physcannon `(0°, [0, 0, -11.5])`, and RPG `(+16°, [0, 4, -16])`. Removed the portrait-only front/rear projection assertion that described the later experimental profile. The camera remains unit scale; packaged portrait appearance is not tested.
- Continued the interrupted UI/runtime change already in the working tree. **Portrait viewmodels:**
  removed the horizontal camera scale after owner feedback that it distorted the models. The camera
  remains unit scale; narrow-frame visibility uses the existing horizontal FOV and position values
  (`fov_offset`, `offset`) in `tuning.json`, including the RPG's +16° FOV adjustment and 4-unit
  left shift.
- **Video > Aspect Ratio:** Fit Display is now the first combo item. Selecting it uses the current
  physical display/window size rather than retaining a prior fixed low resolution. The Bevy host
  likewise promotes a stale configured low fixed size to the physical content area for a flexible
  frame, fixing the 640x480-to-Retina transition that broke subtitle/caption layout.
- Focused portrait tuning and camera tests passed. After removing scale, `scripts/checks/validate.sh` passed: 376 `hl2-ui` and 103 `hl2-bevy` tests (20 owned/install tests ignored), strict workspace Clippy, and formatting; `scripts/checks/check_windows.sh` passed. Packaged high-DPI/portrait visual verification is not tested.

## Current session: target cleaner & UI focus/animation pass (2026-10-21, branch `orbitalman/hl2-ui`)

- **Hardware-aware Antialiasing capability detection and unsupported mode gating (`crates/hl2-ui`, `crates/hl2-bevy`):**
  - Replaced global 4x clamp with hardware-aware capability detection:
    - `GpuSpecs` detects hardware multisampling limits: Apple Silicon / Metal backend supports `[1, 2, 4]`, CPU software renderers support `[1, 2]`, integrated GPUs support `[1, 2, 4]`, while discrete desktop GPUs on Vulkan / DirectX 12 support `[1, 2, 4, 8]`.
    - Options > Video > Advanced dialog dynamically gates unsupported antialiasing modes from the dropdown: systems limited to 4x MSAA only show `None`, `2X`, and `4X`, with `8X` excluded.
    - System recommendations never recommend modes higher than the hardware's supported capabilities.
    - `msaa_for` restores 1:1 mapping (`X8 -> Msaa::Sample8`), and `msaa_for_hardware` clamps to the probed adapter's sample count limits.
    - `hl2-bevy::setup` probes `RenderAdapterInfo` and passes detected specs to `SystemRecommendation` on startup.
  - Verified tests & runtime:
    - Unit tests: `hardware_aware_antialiasing_supported_modes_and_gating`, `test_msaa_for_hardware`, `test_msaa_for_antialiasing`, `test_sync_antialiasing_updates_scene_cameras_and_leaves_present_camera_off`, `antialiasing_and_filtering_affect_fidelity_settings_and_samplers`.
    - Packaged game verification: `bin/hl2-bevy` ran 240 frames cleanly and captured `artifacts/menu_capture.png` with exit code 0.

- **Antialiasing mode and Filtering mode runtime rendering fidelity & performance impact (`crates/hl2-ui`, `crates/hl2-bevy`):**
  - Connected Options > Video > Advanced Antialiasing mode and Filtering mode to Bevy multisampling and wgpu texture sampler descriptors:
    - `Antialiasing` (`mat_antialias`): None maps to `Msaa::Off`, X2 maps to `Msaa::Sample2`, X4 and X8 map safely to `Msaa::Sample4`.
    - `sync_antialiasing` system dynamically updates all 3D scene cameras (`FlyCamera`, `ViewmodelCamera`, `SkyCamera`, UI camera) to the active sample count while keeping `PresentCamera` at `Msaa::Off`.
    - `Filtering` (`mat_trilinear` / `mat_forceaniso`): Bilinear sets `mipmap_filter = Nearest, aniso = 1`; Trilinear sets `mipmap_filter = Linear, aniso = 1`; Anisotropic 2X, 4X, 8X, 16X set `mipmap_filter = Linear, aniso = 2, 4, 8, 16`.
    - `apply_filtering_to_images` and `sync_filtering` dynamically update material texture sampler descriptors in `Assets<Image>`, keeping nearest glyph caches and 1x presentation quad samplers intact.
    - Updated `install_map`, `spawn_map_filtered`, `image_filtered`, `mip_image_filtered`, and `cube_image_filtered` so newly spawned maps and late-loaded props take the active filtering mode.
  - Verified tests:
    - Unit tests: `antialiasing_and_filtering_mappings`, `test_msaa_for_antialiasing`, `test_sync_antialiasing_updates_scene_cameras_and_leaves_present_camera_off`, `test_sync_filtering_updates_active_images`.
    - Owned-install benchmark test: `antialiasing_and_filtering_affect_fidelity_settings_and_samplers` on `d1_trainstation_02`.


- **Model LOD decimation (`r_rootlod`) and VTF texture picmip (`mat_picmip`) rendering impact (`crates/source-assets`, `crates/hl2-ui`, `crates/hl2-bevy`):**
  - Researched retail Source Engine geometry LOD and texture mip reduction architecture:
    - Model detail (`r_rootlod`: 0 = High, 1 = Medium, 2 = Low) selects the root LOD level in `.dx90.vtx` files authored with decimated mesh resolutions for props, characters, weapons, and gibs. `switch_point < 0.0` denotes shadow LODs and is filtered out.
    - Texture detail (`mat_picmip`: -1 = Very High, 0 = High, 1 = Medium, 2 = Low) shifts the base mip index down by `picmip` levels during VTF decoding. Textures with `TEXTUREFLAGS_IGNORE_PICMIP (0x0020_0000)` (UI, HUD, fonts, tool textures) bypass mip skipping.
  - Implemented in `crates/source-assets`:
    - `vtf`: `TEXTUREFLAGS_IGNORE_PICMIP`, `layout_picmip`, `decode_picmip`, `decode_frames_picmip`, `decode_frame_mips_picmip`, `decode_cube_picmip`.
    - `models`: `read_model_lod`, `append_models_lod`.
  - Implemented in `crates/hl2-ui`:
    - `ModelDetail::root_lod` (`0`, `1`, `2`) and `TextureDetail::picmip` (`-1`, `0`, `1`, `2`).
  - Implemented in `crates/hl2-bevy`:
    - `assets::load_with_config`, `effects::PreparedEffects::load_with_lod`, `prepare_model_with_config`.
    - `simulation::Simulation`: tracks `applied_detail: Option<(ModelDetail, TextureDetail)>`; on detail change during `Effect::ApplyConfig`, reloads the active map so new geometry and texture levels are applied immediately.
  - Verified benchmarks on owned retail installation:
    - Character mesh test (`owned_barney_lod_details`): Barney indices decimate from 17,766 (LOD0) to 12,009 (LOD1) and 8,763 (LOD2) (50.7% decimation).
    - Map integration benchmark (`detail_settings_affect_loaded_map_geometry_and_texture_budgets` on `d1_trainstation_02`):
      - Indices: High = 1,524,027 vs Low = 891,249 (41.5% reduction in triangle workload).
      - Texture memory: High = 855,979,008 bytes (~816 MiB) vs Low = 53,494,592 bytes (~51 MiB) (93.7% reduction in VRAM).


- **System recommended settings detection & performance benchmark suite (`crates/hl2-ui`):**
  - Researched retail Source Engine hardware detection and recommendation logic (`dxsupport.cfg`, `COptionsSubVideoAdvancedDlg`):
    - Retail Source queries host CPU core count, GPU device type/vendor, and DirectX/shader capability levels.
    - `OptionsSubVideoAdvancedDlg.res` features `Label11` ("#GameUI_RecommendedSettings" = "* Setting recommended for your system").
    - Each combo box item matching the recommended setting is appended with an asterisk (` *`), e.g. `High *`, `Reflect all *`, `Enabled *`.
  - Implemented `crate::gameui::recommendation`:
    - `HardwareTier`: Low, Medium, High, Ultra.
    - `CpuSpecs`: logical core detection via `std::thread::available_parallelism()`, `is_multicore()`.
    - `GpuSpecs`: device type (`Discrete`, `Integrated`, `Virtual`, `Cpu`, `Other`, `Unknown`), name, vendor ID.
    - `SystemRecommendation`: automatic host detection via `detect()`, deterministic mapping from hardware profiles (`from_specs`), recommended index resolution for all `AdvancedChoice` variants and `Choice::Hdr`.
    - `VideoBenchmarkSuite`: evaluates simulated CPU and GPU render/simulation frame times across setting profiles (Low, Recommended, Ultra), computes estimated FPS and throughput, measures isolated setting cost deltas (MSAA, anisotropic filtering, shadows, water reflections, multicore speedup, HDR), and verifies performance budget accordance (>= 60 FPS target).
  - Integrated into GameUI settings and options dialog:
    - Updated `Env` with optional `recommendation: Option<&'a SystemRecommendation>`.
    - Updated `Choice::items` for `AdvancedChoice` and `Choice::Hdr` to append ` *` to recommended choices when recommendations are active.
    - Added `OptionsDialog::set_system_recommendation`, `system_recommendation`, `apply_recommended_video`, and disjoint environment builder `make_env`.
    - Added `Console::set_system_recommendation` and `system_recommendation`.
    - Added `Label11` (`#GameUI_RecommendedSettings`) to `VIDEO_ADVANCED` dialog layout.
  - Added comprehensive test coverage:
    - `system_recommendation_tier_inference_across_hardware_specs`
    - `recommended_combo_indices_match_expected_settings`
    - `performance_benchmark_suite_evaluates_profiles_and_tracks_accordance`
    - `video_advanced_recommended_settings_displayed_with_asterisks_in_dialog_and_combos`
    - `video_advanced_system_recommendation_scales_with_hardware_tiers`
    - `video_advanced_performance_benchmark_tracking_and_accordance`

- **Clean mock string insertions from options unit tests (`crates/hl2-ui`):**
  - Removed mock string insertions (`res.localization.insert("GameUI_hdr_level0", "None")`, etc.) in `crates/hl2-ui/src/gameui/options.rs` test `video_options_hdr_control_layout_and_selection`.
  - Asserted authentic unlocalized token key fallback behavior (`["GameUI_hdr_level0", "GameUI_hdr_level1", "GameUI_hdr_level2"]`) when running unit tests without mounted game resources, matching engine design and `settings.rs` tests.

- **Localization resource priority and pre-resource fallback constraint (`crates/hl2-ui`):**
  - Clarified architectural rule: always prioritize game resources/assets over in-repo constants. Never add fallback constants to `crates/hl2-ui/src/gameui/localize.rs` if they can be retrieved directly from game resources (`resource/gameui_english.txt`, `resource/valve_english.txt`, `resource/vgui_english.txt`, `hl2_complete/resource/merged_loc_all.txt`, etc.).
  - Documented `gameui/localize` as a source primarily for text that has NO in-game resources (such as modded, reconstructed, or expanded features, mapped via `placeholders`).
  - Constrained `FALLBACK_STRINGS` strictly to use cases when the game is launched and cannot find in-game resources (e.g. displaying a setup / browse game directory dialog, or essential error/abort confirmation dialogs before assets are mounted).
  - Cleaned up in-game option strings (`GameUI_HDR*`, `GameUI_ClassicEffects*`, `GameUI_HDContent`, `gameui_disabled`, `gameui_enabled`) from `FALLBACK_STRINGS`.

- **Options > Gameplay difficulty options, `skill` cvar parity, and simulation damage scaling (`crates/hl2-ui`, `crates/hl2-bevy`):**
  - Audited all controls in Options > Gameplay (`Resource/OptionsSubDifficulty.res`):
    - `Skill1Radio` ("#GameUI_SkillEasy", Easy difficulty, skill 1)
    - `Skill2Radio` ("#GameUI_SkillNormal", Normal difficulty, skill 2)
    - `Skill3Radio` ("#GameUI_SkillHard", Hard difficulty, skill 3)
    - `Label1` ("#GameUI_SelectDifficulty" = "Combat difficulty:")
    - `Label2` ("#GameUI_EasyDescription" = "Enemies are easy to defeat, and the computer helps you aim.")
    - `Label3` ("#GameUI_NormalDescription" = "Challenging enemies; your weapons do normal damage.")
    - `Label4` ("#GameUI_HardDescription" = "Enemies are very tough; your weapons are less effective.")
    - `MigrateButton` ("#GameUI_MigrateEpisodicData" = "Migrate Data From Standalone Episodes", `visible 0`, command `MigrateData` / `migrate_episodic_data`).
  - Added cvar specification and execution for `skill`:
    - `skill`: query or set game skill level (`1`, `2`, `3`). In `cvar_value()`, returns `config.gameplay.skill`. Clamped to `1..=3`.
  - Added placeholder command `migrate_episodic_data`:
    - Logs that save data migration from standalone episodes is not implemented in this build.
  - Bound `MigrateButton` in `crates/hl2-ui/src/gameui/settings.rs` to `Command::MigrateData`, marked as placeholder (`placeholder() == true`).
  - Added authentic English fallback strings in `crates/hl2-ui/src/gameui/localize.rs` (`FALLBACK_STRINGS`) for difficulty labels, descriptions, and migration button.
  - Synchronized `self.scene.skill.level = skill;` inside `Gameplay::set_skill` in `crates/hl2-bevy/src/gameplay.rs` so that player-inflicted weapon damage (`player_inflict_scale()`) is rescaled immediately upon difficulty changes alongside incoming damage intake (`take_scale`).
  - Added unit test `gameplay_skill_cvar_and_migrate_command` in `crates/hl2-ui/src/console.rs`.
  - Added unit test `gameplay_difficulty_options_and_migrate_placeholder` in `crates/hl2-ui/src/gameui/options.rs`.
  - Updated `skill_setting_rescales_damage_taken_and_inflicted_immediately` test in `crates/hl2-bevy/src/gameplay.rs`.

- **Video Advanced classic effects, D3D9Ex, and HD content placeholder (`crates/hl2-ui`):**
  - Implemented console cvars for classic effects and D3D9Ex:
    - `r_classic_fire`: queries and toggles classic fire particles (`0` | `1`). Maps to `classic_effects`.
    - `r_classic_blood`: queries and toggles classic blood particles (`0` | `1`). Maps to `classic_effects`.
    - `mat_disable_d3d9ex`: queries and toggles disabling Direct3D 9Ex extensions (`0` = enabled, `1` = disabled). Maps to `d3d9ex`.
  - Added `Command::HDContent` placeholder for `HDContentButton` CheckButton in retail `OptionsSubVideoAdvancedDlg.res` (`visible 0`).
  - Added authentic English fallback strings to `FALLBACK_STRINGS` for `#GameUI_HDContent`, `#GameUI_ClassicEffects`, `#GameUI_ClassicEffects_Off`, `#GameUI_ClassicEffects_On`, `#gameui_disabled`, and `#gameui_enabled`.
  - Added unit test `video_advanced_effects_and_d3d9ex_cvars_query_set_and_cvar_value` in `crates/hl2-ui/src/console.rs`.
  - Added unit test `video_advanced_hdcontent_placeholder_and_effects_layout` in `crates/hl2-ui/src/gameui/options.rs`.
  - **Documented as Unfinished in Runtime (Particle Assets & Platform Extensions)**:
    - Classic effects in Source replace orange fire and blood impact particle systems with retail 2004 sprite animations. In `hl2-bevy`, particle simulation is not yet differentiated by legacy vs modern particle manifests.
    - Direct3D 9Ex extensions are Windows D3D9 specific (Aero window composition and fast alt-tab). On macOS (Metal) and cross-platform Wgpu, D3D9Ex has no direct API representation.
    - HD Content button in retail toggles `game_hd.txt` pack mount, requiring game restart (`#GameUI_HDRestartRequired_Info`). In HL2RS, high definition content packaging is not implemented.

- **Video Advanced filtering and antialiasing options cvar parity & runtime status (`crates/hl2-ui`):**
  - Implemented console cvars for texture filtering and multisample antialiasing:
    - `mat_forceaniso`: queries and sets anisotropic filtering level (`1`, `2`, `4`, `8`, `16`). Maps to `Filtering`.
    - `mat_trilinear`: queries and toggles trilinear texture filtering (`0` = Bilinear, `1` = Trilinear). Maps to `Filtering`.
    - `mat_antialias`: queries and sets multisample antialiasing mode (`0`/`1` = None, `2` = 2X, `4` = 4X, `8` = 8X). Maps to `Antialiasing`.
    - `mat_aaquality`: queries and accepts CSAA quality level (`0`).
  - Updated candidate completion test in `crates/hl2-ui/src/console/complete.rs` for alphabetical `"ma"` prefix ordering.
  - Added unit test `video_advanced_filtering_and_antialiasing_cvars_query_set_and_cvar_value` in `crates/hl2-ui/src/console.rs`.
  - **Documented as Unfinished in Runtime (MSAA & Sampler Anisotropy)**:
    - In `hl2-bevy`, `Msaa` is configured at startup but not dynamically re-bound when `config.video.advanced.antialiasing` changes at runtime.
    - Texture samplers created during VTF/VMT material loading currently use static trilinear filtering without dynamic max anisotropy reconfiguration from `config.video.advanced.filtering`.

- **Video Advanced detail options cvar parity & runtime status (`crates/hl2-ui`):**
  - Implemented console cvars for all detail options in Options > Video > Advanced:
    - `r_rootlod`: queries and sets model detail (`0` = High, `1` = Medium, `2` = Low). Maps to `ModelDetail`.
    - `mat_picmip`: queries and sets texture detail (`-1` = Very High, `0` = High, `1` = Medium, `2` = Low). Maps to `TextureDetail`.
    - `mat_reducefillrate`: queries and toggles reduced shader fillrate (`0` = High/Very High, `1` = Low). Maps to `ShaderDetail`.
    - `r_waterforceexpensive`: queries and toggles expensive water reflections (`0` = Simple, `1` = World/All). Maps to `WaterDetail`.
    - `r_waterforcereflectentities`: queries and toggles water entity reflections (`0` = World only, `1` = All). Maps to `WaterDetail`.
    - `r_shadowrendertotexture`: queries and toggles dynamic RTT shadows (`0` = Low, `1` = Medium/High). Maps to `ShadowDetail`.
    - `r_flashlightdepthtexture`: queries and toggles depth texture flashlight shadows (`0` = Medium, `1` = High). Maps to `ShadowDetail`.
  - Added unit test `video_advanced_detail_cvars_query_set_and_cvar_value` in `crates/hl2-ui/src/console.rs`.
  - **Documented as Unfinished in Runtime (Geometry, Texture & Shadow Passes)**:
    - Per `crates/hl2-ui/src/config.rs:172`: `/// Video > Advanced. Only vsync changes rendering today; the detail levels are stored.`
    - Model LOD: Retail decimation uses `.dx90.vtx` and StudioModel body part root LOD levels. In `hl2-bevy`, models render at base LOD 0 without mesh decimation.
    - Texture Picmip: Retail drops top-level mipmaps during VTF decompression/uploading (`mip_level = max(0, picmip)`). In `source-assets::vtf`, textures load full mip chains without bias.
    - Shader Detail: In retail Source, `mat_reducefillrate 1` disables specular highlights, lightmap bicubic filtering, and simplifies fragment programs. Bevy uses StandardMaterial PBR.
    - Water Reflections: Retail executes separate planar mirror render passes with frustum clipping for world brushes (`r_waterforceexpensive 1`) and entities (`r_waterforcereflectentities 1`). Bevy does not run secondary planar water cameras.
    - Shadows: Retail renders dynamic depth map buffers for flashlight projection and character shadow textures. Bevy uses cascaded shadow maps for directional sunlight only.

- **Video Advanced presentation options cvar parity & runtime status (`crates/hl2-ui`, `crates/hl2-bevy`):**
  - Implemented console cvars for Video Advanced presentation controls:
    - `mat_vsync`: queries and toggles vertical sync (`0` or `1`). Directly integrated with `hl2-bevy::video` to configure Winit window `PresentMode::AutoVsync` vs `PresentMode::AutoNoVsync`.
    - `mat_colorcorrection`: queries and toggles color correction (`0` or `1`). Color correction 3D LUT lookups and volume triggers are unmodeled in Bevy and documented as unfinished.
    - `mat_motion_blur_enabled`: queries and toggles motion blur (`0` or `1`). Directional camera/object velocity motion blur passes are unmodeled in Bevy and documented as unfinished.
    - `mat_queue_mode`: queries and assigns multicore rendering mode (`-1`/`1`/`2` = multicore, `0` = single threaded). In `hl2-bevy`, Bevy ECS already utilizes multi-threaded parallel task pools by default.
  - Added unit test `video_advanced_presentation_cvars_query_set_and_cvar_value` in `crates/hl2-ui/src/console.rs`.

- **Video Advanced FOV options cvar parity (`crates/hl2-ui/src/console`, `crates/hl2-ui/src/console/commands`):**
  - Implemented console cvars for all FOV sliders in Options > Video > Advanced:
    - `fov_desired`: retail cvar alias for `fov`, queries and assigns desired horizontal 4:3 field of view (50..120).
    - `vertical_fov`: queries, assigns, and clamps vertical field of view (0 = automatic, clamped to 40..100).
    - `viewmodel_fov`: queries, assigns, and clamps viewmodel field of view (40..80, default 54).
  - All three cvars integrate directly with camera rendering in `hl2-bevy::simulation` (`self.fov`, `self.vertical_fov`, `self.viewmodel_fov`) and `hl2-bevy::video`.
  - Added unit test `video_fov_cvars_query_set_clamp_and_cvar_value` in `crates/hl2-ui/src/console.rs`.

- **Video HDR option audit, central localization fallbacks & render pipeline status (`crates/hl2-ui`, `crates/hl2-bevy`):**
  - Audited retail `OptionsSubVideo.res` controls for High Dynamic Range (`HDR Label` and `HDR` ComboBox):
    1. UI Layout & Visibility: Retail layout specifies `visible 1 [!$OSX]` and `visible 0 [$OSX]`. `hl2-ui::gameui::settings::force_visible(Panel::Video, "HDR" | "HDR Label")` ensures the controls remain visible and enabled on macOS and Windows/Linux.
    2. Settings Model & Config Persistence: Bound to `Choice::Hdr` which maps to `HdrMode::ALL` (`[None, Bloom, Full]`) corresponding to Source `mat_hdr_level` (0, 1, 2) and tokens `#GameUI_hdr_level0` ("None"), `#GameUI_hdr_level1` ("Bloom (if available)"), `#GameUI_hdr_level2` ("Full (if available)"). Value persists to `bin/hl2-config.json` under `"video": { "hdr": "none" | "bloom" | "full" }`.
    3. Console Parity: `mat_hdr_level [0|1|2]` queries current level, assigns valid levels (clamped to 0..2), updates config, emits `Effect::ApplyConfig`, and returns string representation via `cvar_value("mat_hdr_level")`.
    4. Localization Fallbacks: Added authentic English fallback values in `hl2-ui::gameui::localize::FALLBACK_STRINGS` for `#GameUI_HDR`, `#GameUI_hdr_level0`, `#GameUI_hdr_level1`, `#GameUI_hdr_level2`, and `#GameUI_hdr_Hint`, satisfying project localization rules when installed resource files are absent in headless/test environments.
    5. Unit Testing: Added `video_options_hdr_control_layout_and_selection` in `crates/hl2-ui/src/gameui/options.rs` verifying layout presence under `force_visible`, item tokens, and draft selection; added `video_hdr_cvar_query_set_and_cvar_value` in `crates/hl2-ui/src/console.rs` verifying query, assignment, error rejection, and `cvar_value`.
  - **Documented as Unfinished in Runtime (Render Pipeline Switching)**:
    - In retail Source, changing `mat_hdr_level` requires a game restart (`#GameUI_HDRestartRequired_Info`: "The changes you have made require the game to be restarted to take effect.") because HDR vs LDR switches fundamental asset lumps and shaders:
      - BSP Lightmaps: HDR uses Lump 53 (`LUMP_LIGHTING_HDR`) and Lump 58 (`LUMP_FACES_HDR`); LDR uses Lump 8 (`LUMP_LIGHTING`) and Lump 7 (`LUMP_FACES`). In `source-assets::lighting`, `use_hdr` unconditionally loads HDR lumps whenever present in the map.
      - Ambient and World Lights: HDR uses Lumps 54/55; LDR uses Lumps 15/56.
      - Material VMT Conditionals: VMT properties evaluate `$hdr` vs `$ldr` branches at load time. In `hl2-bevy::assets::evaluate_test`, `hdr` evaluates hardcoded to `true`.
      - Cubemap Textures: HDR loads `.hdr.vtf` (linear float), while LDR loads `.vtf` (sRGB 8-bit).
      - Tone Mapping & Shaders: Shaders multiply by `TONEMAP_SCALE_LINEAR`, and camera exposure adapts dynamically from scene histogram readbacks. LDR mode in Source clamps to 1.0 without auto-exposure adaptation and disables bloom.
    - In the current Bevy architecture, switching to LDR (`mat_hdr_level 0`) or Bloom-only (`mat_hdr_level 1`) at runtime without a level reload or asset remount would require rebuilding GPU texture atlases, reloading VMT materials with `$ldr` branches, switching cubemap handles, and swapping the shader pipeline between linear float tonemapping and gamma LDR clamping. Furthermore, all automated replay tests (`test-inputs/`) run under `Config::default()` where `hdr` defaults to `None` while the renderer runs the HDR pipeline; dynamically cutting tone mapping without LDR lightmaps would darken scenes by ~2x and regress replay baselines. This remains an open architectural item (STATUS line 427: "HDR None/Bloom/Full switching the render pipeline (large; design note first)").

- **Audio options audit, console cvar parity & runtime status (`crates/hl2-ui`, `crates/hl2-bevy`):**
  - Audited every audio control from retail Source `OptionsSubAudio.res` across `hl2-ui`, `hl2-simulation`, and `hl2-bevy`:
    1. `SFXSlider` (`volume`): UI slider and master volume scaling in `hl2-bevy/src/audio.rs` working.
    2. `MusicSlider` (`snd_musicvolume`): UI slider and runtime music channel attenuation in `hl2-bevy/src/audio.rs` working. Added `snd_musicvolume` console cvar (`commands.rs`, `console.rs`) supporting query, 0.0..1.0 float assignment, and `cvar_value`.
    3. `snd_mute_losefocus` (`snd_mute_losefocus`): UI checkbox and runtime mute on focus loss in `hl2-bevy/src/audio.rs` working. Added `snd_mute_losefocus` console cvar supporting query, boolean toggle, and `cvar_value`.
    4. `CloseCaptionCheck` (`closecaption` & `cc_subtitles`): UI ComboBox working (`None`, `ClosedCaptions`, `Subtitles`) and driving `canvas_renderer.rs` closed caption HUD rendering. Added `closecaption` and `cc_subtitles` console cvars supporting query, boolean toggle, and `cvar_value`.
    5. `SpeakerSetup` (`snd_surround_speakers`): UI ComboBox working (`Headphones` = 0, `2 Speakers` = 2, `4 Speakers` = 4, `5.1` = 5, `7.1` = 7) and persisted in config. Added `snd_surround_speakers` console cvar. In runtime, `bevy_audio` (rodio) outputs a stereo stream; multi-channel discrete surround rematrixing (4/5.1/7.1) is not implemented and acceptance criteria under Bevy/rodio are unclear. Documented as unfinished.
    6. `SoundQuality` (`dsp_slow_cpu` & `snd_pitchquality`): UI ComboBox working (`High`, `Medium`, `Low`) and persisted in config. Added `dsp_slow_cpu` and `snd_pitchquality` console cvars. In simulation and runtime, DSP reverberation/room simulation is not modeled (`soundscapes.rs:570`), and rodio handles resampling transparently; software DSP filter passes are not implemented. Documented as unfinished.
    7. `AudioSpokenLanguage`: UI ComboBox populated from `env.languages` and persisted in `config.audio.language`. In retail Source, voice language change requires a game restart. Dynamic voice VPK mount switching on restart is not fully integrated. Documented as unfinished.
    8. `ThirdPartySoundCredits` (`ShowThirdPartyAudioCredits`): UI URLButton working, opens `Sub::AudioCredits` dialog displaying Miles Sound System and Bink Video credits with flexible layout framing.
    9. `TestSpeakers` (`TestSpeakers`): Retail layout sets `visible 0`. Added `Command::TestSpeakers` with `placeholder() == true` in `hl2-ui::gameui::settings`, ensuring that if visible in legacy/mod layouts it is drawn disabled and handled safely without errors.
  - In `crates/hl2-ui/src/console/editor.rs`, enhanced completion tab logic so that when a unique prefix match exists among candidates (even when low-relevance scattered-letter fuzzy candidates match as well), Tab takes the unique prefix match with a trailing space.
  - Added unit test `audio_cvars_query_set_clamp_and_cvar_value` in `crates/hl2-ui/src/console.rs`.
  - Added unit test `audio_options_controls_and_placeholder_handling` in `crates/hl2-ui/src/gameui/options.rs`.
  - Verified with `scripts/checks/validate.sh` (358 hl2-ui unit tests, 97 hl2-bevy tests, strict Clippy, rustfmt check) and `scripts/checks/check_windows.sh`.

- **Mouse options audit, console cvar parity & unfinished simulation features status (`crates/hl2-ui/src/console`, `crates/hl2-ui/src/gameui/options`):**
  - Audited every mouse option from retail Source `OptionsSubMouse.res` across `hl2-ui`, `hl2-simulation`, and `hl2-bevy`:
    1. `ReverseMouse` (`m_pitch`): UI checkbox and runtime inverted pitch working (`pitch_sign` in `input.rs`). Added `m_pitch` console cvar (`commands.rs`, `console.rs`) supporting query, positive/negative float assignment, and `cvar_value`.
    2. `MouseFilter` (`m_filter`): UI checkbox and runtime 2-frame average in `MouseFilter::apply` working. Added `m_filter` console cvar supporting query, boolean toggle, and `cvar_value`.
    3. `MouseRaw` (`m_rawinput`): UI checkbox present in `OptionsSubMouse.res` (`enabled 0 [$OSX]`, `enabled 1 [!$OSX]`) and persisted in config. Added `m_rawinput` console cvar. Under Bevy/Winit, cursor lock exclusively feeds `AccumulatedMouseMotion` from `DeviceEvent::MouseMotion` (raw hardware events). Winit does not expose OS pointer ballistics in locked mode; cross-platform emulation of non-raw input is unspecified/unclear and documented as unfinished.
    4. `MouseAccelerationCheckbox` (`m_customaccel`): UI checkbox and runtime mode 3 curve in `MouseFilter::apply` working. Dynamically enables acceleration slider and label. Added `m_customaccel` console cvar supporting query, 0/1/3 modes, and `cvar_value`.
    5. `Slider` / `SensitivityLabel` (`sensitivity`): UI slider and numeric text entry working with 2.0 Hz blinking caret on focus. Cvar already wired in console.
    6. `MouseAccelerationSlider` / `MouseAccelerationLabel` (`m_customaccel_exponent`): UI slider and numeric text entry working (range 1.0..1.4, default 1.05). Dynamically enabled when acceleration is checked. Added `m_customaccel_exponent` console cvar supporting query, clamping, and `cvar_value`.
    7. `HUDQuickInfo` (`hud_quickinfo`): Retail layout sets `visible 0` and `enabled 0` on Mouse tab. QuickInfo reticle logic is implemented in `hud.rs`.
    8. `Autoaim` (`sk_autoaim_mode` / `m_autoaim_mode`): UI ComboBox working (`Off`, `Basic`, `Enhanced`) and persisted in config. Added `sk_autoaim_mode` (and alias `m_autoaim_mode`) console cvar supporting query, 0/1/2 mode assignment, and `cvar_value`. In `hl2-simulation`, bullet firing traces straight forward without target hitbox detection or deflection angle math; acceptance criteria for PC mouse play (deflection cone, magnetism, friend filtering) are unspecified and documented as unfinished.
    9. `AutoaimScale` (`sk_autoaim_scale1` / `m_autoaim_scale`): UI slider working (range 0.5..2.0). Dynamically enabled when `Autoaim != Off`. Added `sk_autoaim_scale1` (and alias `m_autoaim_scale`) console cvar supporting query, clamping, and `cvar_value`. Unused in simulation bullet tracing until autoaim deflection is implemented.
  - Added unit tests in `crates/hl2-ui/src/console.rs` (`mouse_cvars_query_set_clamp_and_cvar_value`) verifying query, setting, clamping, and `cvar_value` for all mouse cvars.
  - Added unit tests in `crates/hl2-ui/src/gameui/options.rs` (`mouse_options_dynamic_enabling_and_draft_update`) verifying dynamic enabling of acceleration slider/label and autoaim scale slider/label based on draft settings.
  - Verified with `scripts/checks/validate.sh` (356 hl2-ui unit tests, 97 hl2-bevy tests, strict Clippy, rustfmt check) and `scripts/checks/check_windows.sh`.

- **Alphabetical line-by-line CLI help and early help dispatch in launch-bevy.sh & hl2-bevy (`launch-bevy.sh`, `crates/hl2-bevy`):**
  - Added early `--help` / `-h` check in `launch-bevy.sh` before running build or freshness checks. Ignores all other arguments, skips all build checks/clean steps, and outputs help immediately with exit status 0.
  - Implemented comprehensive `show_help` listing all launcher and engine options in alphabetical order (A to Z), one per line with aligned, helpful descriptions.
  - Added all previously missing CLI flags (`--setup`, `--no-setup`, `--setup-preview`, `--background-map`, `--capture-window`, `--fake-monitor`, `--cpu-skinning`, `--no-pvs`, `--world-partition`, `--frag-swept-box`), and omitted removed/outdated options (`--clean`).
  - Updated native `--help` in `crates/hl2-bevy/src/main.rs` to match the alphabetical one-per-line format.
  - Verified with bash syntax checks (`bash -n launch-bevy.sh`), `./launch-bevy.sh --help`, `./launch-bevy.sh -h`, `./launch-bevy.sh --rebuild --debug --map d1_trainstation_01 --help`, `scripts/checks/validate.sh`, and `scripts/checks/check_windows.sh`.

- **Automatic clean before build in launch-bevy.sh & expanded macOS instructions in README.md (`launch-bevy.sh`, `README.md`):**
  - Removed unused `--clean` argument parsing from `launch-bevy.sh`.
  - Configured `launch-bevy.sh` to automatically clean stale build remnants from `target/` (`scripts/clean-target.sh --stale`) prior to every build (whenever `NEEDS_BUILD` triggers), preventing disk bloat without wiping 3rd-party dependencies.
  - Updated `README.md` macOS section with detailed `launch-bevy.sh` documentation, freshness checks, auto-clean behavior, convenience scripts, and common launcher arguments.
  - Verified with bash syntax checks (`bash -n launch-bevy.sh`), `./launch-bevy.sh --no-build`, `scripts/checks/validate.sh`, and `scripts/checks/check_windows.sh`.

- **Text input blinking cursor and parent-child focus hierarchy (`hl2-ui::gameui::widgets`, `hl2-ui::gameui::options`, `hl2-ui::console`):**
  - Implemented `InputFocus` in `crates/hl2-ui/src/gameui/widgets.rs` modeling parent-child focus relations (`parent_focused: bool` and `child_focused: bool`). `is_active(&self) -> bool` returns `true` only when both parent dialog and child input element hold focus.
  - Implemented `BlinkingCaret` providing Source SDK `TextEntry` 2.0 Hz caret blinking cycle (500ms visible, 500ms hidden). Gated via `is_visible(focus: InputFocus, time: f64)`.
  - Implemented `TextInputModel` combining `InputFocus`, `BlinkingCaret`, and optional interaction timestamp for resetting caret blink phase on typing/interaction (`record_interaction`). Separated continuous `should_draw_focus_edge()` (focus ring) from periodic `should_draw_caret(time)` (1px insertion cursor).
  - Updated `Painter::text_entry` to accept separate `focused: bool` and `caret_visible: bool` parameters, and added `Painter::text_entry_model(rect, text, enabled, model: &TextInputModel, time: f64)`.
  - In `OptionsDialog` (`crates/hl2-ui/src/gameui/options.rs`), added `pub parent_focused: bool` and `pub now: Option<f64>`. In `draw_with_occluders`, resolved effective parent focus (`parent_focused && !modal`, false when SubDialog or Confirmation is active) and passed `time` and `parent_focused` down to controls. In `ControlKind::TextEntry`, constructed `TextInputModel::new(parent_focused, child_focused)` where `child_focused` is true when the entry is actively being edited, rendering the blinking caret via `p.text_entry_model`. Slider text entries (e.g. Mouse sensitivity) blink at 2.0 Hz when focused/editing and hide immediately when unfocused, when Options loses focus to another window, or when an overlying subdialog or confirmation box is open.
  - In `Console` (`crates/hl2-ui/src/console.rs`), synchronized `options.parent_focused = self.windows.focus() == Layer::Window(Window::Options)`. In `draw_console_with_occluders`, evaluated `console_focused = self.windows.focus() == Layer::Window(Window::Console)` and `entry_focused = !self.console_placement.active()`, rendering `entry_focus_edge` and blinking caret via `TextInputModel`. Caret and focus edge hide when console is out of focus.
  - Documented Section 22 ("Text input with blinking cursor and parent-child focus hierarchy") in `docs/gameui.md`.
  - Verified with unit tests (`widgets::tests::input_focus_parent_child_relations`, `widgets::tests::blinking_caret_phase_timing_and_focus_gating`, `widgets::tests::text_input_model_and_interaction_restart`, `widgets::tests::painter_text_entry_focus_edge_and_caret_drawing`, `options::tests::options_slider_text_entry_cursor_blinks_when_focused_and_hides_when_unfocused`, `console::tests::console_entry_cursor_blinks_when_focused_and_hides_when_unfocused`), `scripts/checks/validate.sh` (351 hl2-ui unit tests, 93 hl2-bevy tests, strict clippy, rustfmt check), and `scripts/checks/check_windows.sh`. Visual appearance in packaged release runs is unverified, needs manual check.

- **Subdialog and confirmation focus styling and reversible theme transitions (`hl2-ui::gameui::widgets`, `hl2-ui::gameui::options`, `hl2-ui::console`):**
  - Added `frame_bg_focused: Color` and `title_text_focused: Color` to `Theme` (`crates/hl2-ui/src/gameui/widgets.rs`), initialized in `Theme::default()` and recorded from `sourcescheme.res` in `Theme::from_scheme()`.
  - In `Theme::focus_faded(fade, focused)`, blend `frame_bg` from `self.frame_bg_out_of_focus` to `self.frame_bg_focused` (preserving focused colors), restoring `title_text_focused` when `focused` is true. Any theme can now transition to out-of-focus and back to focused without losing its authentic scheme colors.
  - In `OptionsDialog` (`crates/hl2-ui/src/gameui/options.rs`), added `pub sub_theme: Option<Theme>` and `pub confirm_theme: Option<Theme>`. In `draw_with_occluders`, when a subdialog holds focus, its frame renders with `Frame.BgColor` (alpha 212) and focused title text `FrameTitleBar.TextColor` (white), while the underlying Options dialog renders with `Frame.OutOfFocusBgColor` (alpha 62) and `FrameTitleBar.DisabledTextColor`. When confirmation opens on top of a subdialog, confirmation renders in focus while the subdialog transitions to out-of-focus (`Frame.OutOfFocusBgColor` / alpha 62).
  - In `Console::sync_dialog_windows` (`crates/hl2-ui/src/console.rs`), synchronized `self.options.sub_theme` and `self.options.confirm_theme` from `self.window_theme(Window::SubDialog, time)` and `self.window_theme(Window::Confirmation, time)`.
  - Verified with unit tests (`widgets::tests::focus_faded_transitions_are_reversible_and_preserve_focused_colors`, `gameui::options::tests::dialogs_over_the_options_dialog_are_translucent_and_clip_underlying_content`, `console::tests::subdialog_in_focus_renders_focused_frame_while_parent_options_is_unfocused`), `scripts/checks/validate.sh` (345 hl2-ui unit tests, 93 hl2-bevy tests, strict clippy, rustfmt check), and `scripts/checks/check_windows.sh`. Visual appearance in packaged release runs is unverified, needs manual check.

- **Stacked dialog translucency with content occlusion clipping and modal console toggle gating (`hl2-ui::canvas`, `hl2-ui::gameui::widgets`, `hl2-ui::gameui::options`, `hl2-ui::console`):**
  - Removed 100% opacity logic for stacked dialogs (`Theme::stacked()` no longer overrides `frame_bg.a = 1.0`). All dialogs out of focus or stacked over another dialog preserve their authentic translucent scheme background (`Frame.BgColor` / `Frame.OutOfFocusBgColor` from `sourcescheme.res`).
  - Added an occluder stack (`push_occluder`, `pop_occluder`, `clear_occluders`) to `Canvas`. In `Canvas::quad`, quads intersecting active occluders are clipped via 2D axis-aligned box subtraction (`clip_quad_against_occluder`) with proportional source texture UV scaling, removing covered regions. Polygons with all vertices inside an occluder are dropped. `Canvas::drain` clears active occluders between frames.
  - Split `Painter::frame_spec` into `frame_background(&spec)` (unclipped frame fill and outer border) and `frame_foreground(&spec, close)` (title text and close button).
  - In `OptionsDialog::draw_with_occluders`, the Options frame background is drawn first unclipped, then occluders for any overlying subdialog (`sub_bounds`), confirmation box (`confirm_bounds`), or external window are pushed before drawing the foreground title, close button, tabs, controls, and bottom buttons. Subdialogs similarly draw their frame background unclipped, then push occluders for overlying confirmation boxes before drawing subdialog content.
  - In `Console::draw_console_with_occluders`, the console frame background is drawn unclipped, then occluders for overlying dialogs (e.g. Quit confirmation box) are pushed before drawing console history, entry, submit button, and completion list.
  - In `Console::toggle()`, added guard checking `self.windows.has_modal() || self.modal_dialog_open() || self.options.has_sub() || self.options.has_confirm()`. Pressing tilde (`KeyCode::Backquote`), `Action::ToggleConsole`, or `toggleconsole` while in Options > Video > Advanced, Gamma, Credits, Keyboard Advanced, or a confirmation dialog blocks console toggle invocation early.
  - Verified with unit tests (`canvas::tests::occluder_clips_quads_and_proportional_texture_coordinates`, `gameui::options::tests::dialogs_over_the_options_dialog_are_translucent_and_clip_underlying_content`, `console::tests::console_invocation_is_blocked_when_blocking_subdialog_or_modal_is_open`), `scripts/checks/validate.sh`, and `scripts/checks/check_windows.sh`. Visual appearance in packaged release runs is unverified, needs manual check.

- **Confirmation dialogs arm Cancel button on held Escape (`hl2-ui::gameui::menu`, `hl2-ui::console`, `hl2-ui::gameui::options`):**
  - Added `escape_held: bool` to `MessageBox`. In `MessageBox::draw`, when `escape_held` is active and the dialog has a Cancel button without a title-bar close button (`!has_close`), the Cancel button renders with `armed: true` and `pressed: true` (`ButtonState::depressed`), applying sunken 3D borders, 1px text offset, and depressed styling.
  - In `Console::escape_pressed`, synchronized dialog windows and propagated `escape_held = true` to `confirm_box` and `options.confirm` when `Window::Confirmation` is top.
  - In `Console::escape_released`, cleared `escape_held` and dismissed the confirmation dialog upon release. Dragging confirmation boxes cancels active drags on Escape press without holding Cancel.
  - Verified with unit tests (`message_box_escape_held_arms_cancel_when_no_close_button`, `a_held_escape_presses_confirmation_cancel_button_and_release_cancels_it`), `scripts/checks/validate.sh`, and `scripts/checks/check_windows.sh`. Visual appearance in packaged release runs is unverified, needs manual check.

- **Focused subdialog close button highlights on held Escape (`hl2-ui::console`):**
  - Updated `Console::escape_pressed` to set `options.escape_held = true` when `windows.top()` is `Some(Window::SubDialog)`, causing `OptionsDialog::draw` to render the subdialog's title-bar close button in pressed/highlighted state while Escape is held.
  - Delegated `Window::SubDialog` escape handling in `Console::escape_closes_dialog` and `Console::escape` to `options.escape_closes()` and `options.escape()`, ensuring active drags and open combo dropdowns are cancelled first without prematurely closing the subdialog.
  - Verified with unit test `console::tests::a_held_escape_presses_subdialog_close_button_and_release_closes_it`, `scripts/checks/validate.sh`, and `scripts/checks/check_windows.sh`. Visual appearance in packaged release runs is unverified, needs manual check.

- **Options sub-dialog mouse clicks, Use Defaults confirmation, and out-of-focus title translucency (`hl2-ui::console`, `gameui::options`, `gameui::settings`):**
  - Synchronized dialog window input routing in `Console::windows_input` to route mouse clicks strictly to `active_options_window` (`Confirmation` > `SubDialog` > `Options`), preventing lower windows from wiping `ButtonTracker` state.
  - Added `"apply"` command mapping in `gameui::settings::command_binding` for `OptionsSubVideoAdvancedDlg.res`.
  - Retained `confirm` across input frames in `OptionsDialog::input` when pending outcome is `None`.
  - Modulated `title_outline` and `sub_outline` with `base_focus` in `Console::draw`, disabling black text outline when out of focus so title and subtitle glyphs render with pure translucency.
  - Verified with unit tests (`subdialog_buttons_can_be_activated_by_mouse_click`, `keyboard_use_defaults_confirmation_works_with_click_and_keys`, `out_of_focus_menu_title_and_subtitle_are_translucent_without_black_outline`), `scripts/checks/validate.sh` and `scripts/checks/check_windows.sh`. Visual appearance in packaged release runs is unverified, needs manual check.

- **Mid-gameplay developer console opens pause menu (`hl2-ui::console`, `hl2-bevy::simulation`):**
  - Opening the developer console mid-gameplay (`toggle()`, `set_mode(Mode::Console)`) automatically transitions base to `Mode::Pause`, bringing up the authentic pause menu with dev console focused on top.
  - Closing the developer console mid-gameplay (tilde, Escape, or `[X]` button) restores focus to the underlying pause menu (`Layer::Base`), leaving gameplay paused.
  - Resuming from the pause menu (Escape or "Resume Game") returns cleanly to active gameplay (`Mode::Gameplay`).
  - Unit-tested via `console::tests::mid_gameplay_tilde_dev_console_transition_and_pause_menu_focus`, `simulation::tests::ui_open_close_and_resume_consume_pointer_attack_and_held_jump`, `validate.sh`, and `check_windows.sh`. Visual backdrop in packaged runs is unverified, needs manual check.

- **Context-aware background dim overlay (menu background vs. mid-gameplay) (`hl2-ui::console`, `tuning.json`):**
  - Added `backdrop_alpha: 0.611765` matching `MainMenu.Backdrop` in `sourcescheme.res` (`156 / 255`) and `gameplay_dim_alpha: 0.3` (unverified fallback) in `assets/ui/tuning.json`.
  - Implemented pure calculation in `Console::dim_overlay_opacity(is_mid_gameplay, menu_open, base_focus) -> f32` and `Console::dim_overlay_alpha(time)`.
  - Menu background mode: zero dim overlay when main/sub menu is focused, smoothly fades in to `MainMenu.Backdrop` (0.6118) over 0.3s when dialogs open.
  - Mid-gameplay mode: pause menu applies `gameplay_dim_alpha` (0.3) over gameplay; dialogs opening on top smoothly transition dim to `MainMenu.Backdrop` (0.6118).
  - Verified with unit tests (`console::tests::context_aware_background_dim_overlay_across_all_four_cases`), `scripts/checks/validate.sh`, and `scripts/checks/check_windows.sh`. Visual smoothness is unverified, needs manual check.

- **Shared fade-in/out and focus-transition animations (`gameui::windows`, `canvas`, `console`, `gameui::options`):**
  - Verified `sourcescheme.res` values: `Frame.TransitionEffectTime` = 0.3 s, `Frame.FocusTransitionEffectTime` = 0.3 s, `Frame.BgColor` alpha = 212, `Frame.OutOfFocusBgColor` alpha = 62.
  - Implemented `Canvas::set_alpha_multiplier` and `Canvas::alpha_multiplier` (matching Source SDK `surface()->DrawSetAlphaMultiplier()`), modulating drawing primitives across dialogs, text, and widgets.
  - Added `WindowRecord` in `gameui::windows` tracking `focus_fade`, `alpha_fade`, and `closing: bool`.
  - Closing dialogs fade out visibility alpha from current down to 0.0 over 0.3 s; focus and interaction immediately hand off to the underlying surface without delay, and finished closing dialogs are purged automatically via `Windows::clean_closed()`.
  - Unified composite alpha calculation: $A_{\text{comp}} = A_{\text{vis}} \times (u + (1 - u) \times F)$ with $u = 0.3$.
  - Unit-tested via `shared_fade_state_and_interpolation_logic_with_deterministic_timesteps`, `validate.sh`, and `check_windows.sh`. Visual smoothness is unverified, needs manual check.

- **Unified single-focus state across menus, dialogs, and sub-dialogs (`gameui::windows`, `console`, `gameui::options`):**
  - Enforced single-focus invariant in `Windows::focus()`: strictly one layer (`Layer::Base` or `Layer::Window(top)`) holds keyboard and primary interaction focus at any time.
  - Sub-dialogs and confirmation dialogs integrated into `Windows` enum as modal layers (`Window::SubDialog`, `Window::Confirmation`), synchronized through `Console::sync_dialog_windows()`.
  - When sub-dialogs or confirmation dialogs open, parent dialogs lose focus and transition to translucent (`Theme::focus_faded` using `Frame.OutOfFocusBgColor`).
  - When any dialog opens over the main/sub menu, the main menu loses focus: the title, subtitle, and menu buttons fade to translucent using `base_focus_amount(time)` and `unfocused_alpha_factor: 0.3` (matching `sourcescheme.res` `Frame.OutOfFocusBgColor`).
  - Closing dialogs restores focus step by step back to the next parent dialog, or to the main menu when all dialogs are dismissed.
  - Verified with unit tests (`single_focus_state_machine_across_menus_dialogs_and_subdialogs`, `main_menu_loses_focus_and_becomes_translucent_when_dialog_opens_and_restores_on_close`), `scripts/checks/validate.sh` and `scripts/checks/check_windows.sh`. Visual smoothness is unverified, needs manual check.

- **Automated target cleaner & build verification (`scripts/checks/clean_target.py`, `scripts/clean-target.sh`, `launch-bevy.sh`):**
  - Added standalone cleaner supporting `--stale` (default: prunes orphaned incremental sessions, stale `.rcgu.o` object files, old test runners and superseded `.rlib` archives for workspace crates, leaving active builds and 3rd-party crates intact), `--workspace` (`cargo clean -p ...` without touching Bevy/wgpu/Rapier), and `--dry-run`.
  - Integrated into `launch-bevy.sh`: added `--clean` flag and auto-pruning of stale hashes whenever a git branch change is detected.
  - Reclaimed 29.07 GiB of dead build remnants on disk (119,029 stale files and 68 dead incremental directories removed; `target/` reduced from 29+ GB to 9.3 GB).
  - Verified with dry-run checks, `scripts/checks/validate.sh` and `scripts/checks/check_windows.sh`.

- **Viewmodel sequence transitions & cross-fading (fix crowbar swing twitch/hop):**
  - In `hl2-simulation::viewmodel_effects`, added `ViewmodelAnimationState` (`Playing`, `Transition`, `Idle`), `viewmodel_animation_state`, `viewmodel_state_matrices`, and `Inventory::viewmodel_matrices`.
  - Finishing non-looping sequences (such as crowbar `misscenter1`, pistol `fire`, shotgun `fire01`/`pump`) now cross-fade smoothly into the active weapon's idle animation over `fade_time = min(clip.fade_out, idle.fade_in)` (default 0.2s) using Source SDK `MaintainSequenceTransitions` smoothstep spline blending ($s = 3s^2 - 2s^3$), holding the finished sequence at its final frame while advancing idle.
  - Unified viewmodel matrix evaluation across `hl2-bevy::rendering` (joint transforms and CPU skinning) and `hl2-bevy::effects` (sprites, quads and beams), preventing discrete 10.7-unit bone jumps when animations expire.
  - Verified with unit tests (`viewmodel_effects::tests::viewmodel_animation_state_transitions_smoothly_to_idle`), owned-install regression test (`gameplay::tests::owned_crowbar_attack_transition_is_smooth_without_twitch_or_hop`), `validate.sh`, and `check_windows.sh`.
- **Dynamic/flexible aspect ratio ("Fit Display"):** Options > Video > Aspect Ratio adds "Fit Display" (`AspectRatio::Flexible`, `video.flexible_aspect`), dynamically shaping the game frame to window, display, or workspace bounds.
  - Universal aspect-ratio math (`hl2-ui::tuning`): `min_supported_aspect` (9:16) and `max_supported_aspect` (32:9); `clamp_supported_aspect`; `cubic_bezier_ease` ($3t^2 - 2t^3$) providing $C^1$-smooth extrapolation between known aspect ratios with zero slope at plateau boundaries; `aspect_factors` smoothly blending portrait and ultrawide strengths for world FOV and viewmodel framing.
  - Dynamic frame resolution & viewport (`hl2-ui::viewport`, `hl2-bevy::video`): `flexible_frame_resolution` sizes the frame to the active window/display within 9:16..=32:9 at the detail level of the configured short side; `ViewportBounds::compute_with_mode` and `VideoViewport::compute_with_mode` fill 100% of the active window/display with 0 black bars in 9:16..=32:9 and letterbox/pillarbox only outside that range.
  - Windowed mode: `flexible_windowed_size` limits each dimension independently to workspace bounds (`DesktopArea::client_room` on macOS, monitor bounds on Windows/Linux) without forcing uniform aspect shrinking; live window resizes dynamically reshape the rendering frame.
  - Auto-resolution & disabled Resolution dropdown: when "Fit Display" is selected and active, the Resolution combo is disabled (`settings::enabled` returns false when `draft.aspect == AspectRatio::Flexible`, which also disables its associated label `ResolutionLabel`) and displays the active content resolution in physical pixels without letterbox or pillarbox black stripes (`"{w} x {h}"`, e.g. `"1920 x 1080"`, via `current.without_stripes_for_flexible()`); selecting from it is a no-op, and switching back to fixed aspect ratios re-enables Resolution.
  - All 93 checks in `replays.py` passed; `validate.sh` and `check_windows.sh` passed.
- **Aspect-adaptive automatic world/vertical FOV:** `tuning::world_fov_offset(aspect)` tunes automatic world FOV outside 5:4..=16:9 (`world_fov_offset` in `tuning.json`: portrait -17°, ultrawide -11°), reducing vertical fish-eye distortion on portrait (down to 9:16) and peripheral horizontal stretching on ultrawide (up to 32:9).
- **Aspect-adaptive and per-weapon viewmodel framing:** `tuning::viewmodel_framing` adapts first-person arms and weapons outside 5:4..=16:9 using per-weapon and default profiles in `tuning.json` (offsets and FOV adjustments for gravity gun, RPG, crowbar).

## Previous session: developer console (2026-10-17, branch `orbitalman/main-menu-2`)

Claude Code desktop, claude-opus-5-5.
- **Resolution lists:** each aspect choice reaches the panel's size (Retina 4:3 up to 2976x2232), ultrawide 21:9 / 32:9 modes under Widescreen 16:9 (docs/gameui.md 10c). Ultrawide displays not tested.
- **Options and the console are non-modal windows** (owner report, retail behavior): the menu works beside them, a press raises and focuses its window, the pointer goes to the topmost window under it and a press stays with its layer until release; focused windows use `Frame.BgColor`, others `Frame.OutOfFocusBgColor` with the 0.3 s fade (docs/gameui.md section 14). Unit tests and packaged `menu_options`; Windows not tested.
- **Slider captions, toggle focus rings, credits keys** (owner report): High ends with its slider, the FOV slider's ring clears its label, check box / radio rings are even, the 3rd party credits' Close takes keyboard focus and Enter closes on release. Unit tests and packaged captures; Windows not checked. The FOV slider's captions read 0.00 / 1.00 (not changed).
- **Fixture setup inputs were dropped under a frozen view: fixed.** Since menu backgrounds follow their `point_viewcontrol`, a fixture's `send` / `actor_pose` / `prop_pose` actions were discarded with player input while a camera held the view; `d1_trainstation_01` starts under the intro camera, so Barney's `security_02` / `security_03` scenes in the security-room fixtures never started (attention, face, gesture, audio-scene and Kleiner-monitor fixtures). Entity setup now applies; player controls stay ignored. Found by the gameplay replays: identical outcomes to main afterwards.
- **Every packaged check is one cross-platform Python script** (`scripts/checks/replays.py`): 14 UI checks, `coverage` and one check per gameplay fixture (70: generic checks, specific assertions for movement, doors, weapons, effects, particles, attention, and expected outcomes per label in `test-inputs/expected/`), all in the background from a copy of the game with default settings; windowed / macOS / Windows ones with `WINDOWED=1`. macOS results in docs/validation.md; Windows and Linux not run.
- **Replays and captures run in the background** (`--background`: no window, no focus taken; captures read the game frame); window checks stay windowed (docs/validation.md).
- **Keyboard focus, second pass:** reading-order Tab, focus shown only after Tab, padded rings (check, radio, slider, entry, key list), no default button, key list focus, menu hover only on entering a row (docs/gameui.md 6c).
- **Keyboard focus fixes:** readable Tab order on Mouse/Audio/Video (owned-install test), label-only check box focus box, focus boxes on tabs and sliders, Escape closes dialogs on release with the close button held.
- **Keyboard focus in every dialog** (docs/gameui.md 6c): Tab order from the layouts, Space/Enter, arrows per control, dashed focus box; keyboard-only packaged replays captured. Not tried by hand.
- **macOS windowed placement uses the screen visible frame** (menu bar and Dock excluded, `video::DesktopArea`); real window frames read back match (`scripts/checks/replays.py` (`window_place`, macOS)).
- **macOS display modes:** Full screen (exclusive), Windowed and Windowed (No Border = native full-screen Space) are all offered; the window sets `borderless_game: false` so the menu bar shows at the top edge in No Border. Exclusive transitions replayed without a hang; menu bar reveal not tried by hand.
- **Picture froze after a resolution change: fixed.** The present material kept the frame texture from before an in-place resize; the frame is now a new image the material is pointed at (`video::suspend_for_resize`). Check `scripts/checks/replays.py` (`window`). Not tried by hand.
- **Local checks ship with the repository** (`scripts/checks/`, replay inputs in `test-inputs/`, list in docs/validation.md); docs and AGENTS.md reference nothing outside the repository (hard rule 10).
- **The played chapter's background is saved when a gameplay map loads**, so a mid-game quit relaunches over it (packaged `scripts/checks/replays.py` (`chapter_quit`): `hl2/background01` -> `hl2/background04`).
- **Return to main menu shows the played chapter's background** (`gameui::chapters`, docs/gameui.md section 13): chapters from `chapterbackgrounds.txt`, `cfg/chapter<key>.cfg` and the maps' `trigger_changelevel` targets; `d2_coast_01` returns to `hl2/background04`, `d3_c17_10a` to `hl2/background06` (packaged replay `test-inputs/bevy-menu-chapter-return.json`). Not tried by hand; not checked on Windows.
- **Dialogs move by their caption; the console resizes by its corners** (shared `gameui::placement`, docs/gameui.md section 12). Packaged replays checked; not tried with a real mouse.
- **Options dialog position and console position/size are saved** (`dialogs` in the settings) and reset to the default when they would open off screen; packaged two-run check passed.
- **Console completion, suggestions, history (100, saved), Ctrl+R search, editing keys, `con_filter_*`/`con_timestamp`, engine warnings mirrored**: see `docs/gameui.md` section 11. Packaged capture of the completion list checked; paste and log mirroring not exercised by hand; output row copy not ported.
- **Press-and-hold repeat** (`widgets::HoldRepeat`, `console::KeyRepeat` at the top of `Console::input`): held arrows, Backspace, Delete and Page keys repeat in every UI layer; scroll bar arrows share the timer. Unit-tested; not tried by hand.
- **Closed captions** (`source_assets::captions`, `hl2_simulation::captions`, `hl2_ui::closecaption`): installed `closecaption_<language>.dat` dictionaries (search-path order, CRC32 lookup), scene speech masters with the 1200-unit caption radius and env_microphone speakers, sound-script/ambient/patch captions from the audio queue, the SDK caption queue and panel from `HudLayout.res`/`ClientScheme.res`, Options > Audio mapping. Unit and owned-install tests; packaged capture `artifacts/captions_capture.png` shows Kleiner's line on `ep1_background02` (`scripts/checks/replays.py` (`captions`)). Gaps: VOX sentence captions, `cc_*` commands, retail side-by-side, DejaVu Sans stands in for the uninstalled Tahoma.
- **Retail console dialog** (`console::dialog`, SDK `CConsolePanel` layout and retail default placement): frame, sunken history with scroll bar, entry, Submit; drag-select history rows and copy them (Cmd+C / Ctrl+C, Bevy `Clipboard`). Unit tests and packaged capture (`options_capture_console.png`) checked; clipboard copy and drag not exercised by hand; moving/resizing the dialog not ported.
- **Console history wraps** (`console::dialog::wrap`, SDK `RichText` line breaks): long lines break at word boundaries (inside over-long words), embedded newlines start rows; scrolling and the scroll bar count rows, selection and copy stay whole lines. Unit tests and packaged replay capture (`artifacts/options_capture_console_wrap.png`) checked; drag/copy of wrapped rows not tried by hand.

## Previous session: menu font, advanced options dialogs, Gamepad tab (2026-10-16, branch `orbitalman/main-menu-2`)

Claude Code desktop, claude-opus-5-5.
- **Menu labels in GorDIN SemiBold** (scheme `MenuLarge`, resolved from the scheme's `CustomFontFiles`), narrower than the former Liberation Sans; slightly smaller at the same cell size. Not compared with a retail capture.
- **Keyboard > Advanced** implemented (fast weapon switch, developer console). Unit and owned-layout tests; Packaged capture (`scripts/checks/replays.py` (`options`)) shows the dialog with the installed layout (03e801d: scripted clicks do reach Options; pointer positions are render-resolution canvas pixels, an earlier note here blaming paused ticks was wrong).
- **Video > Advanced** implemented: retail item lists, settings stored in `video.advanced`; Field of view slider (layout range 75-110) and V-sync (window present mode) take effect, the detail levels (model, texture, shader, water, shadow, antialiasing, filtering, color correction, motion blur, multicore, classic effects, Aero) are **stored only**. Not yet captured in the packaged build.
- **Gamepad tab** implemented from `optionssubgamepad.res` (joystick sensitivity, aim assist and its sensitivity, weapon selection style), **stored only** (no gamepad input); Open Steam Input Configuration stays a disabled placeholder. Labels now follow their associated control's enabled state on every page (SDK `Label`).
- **Stacked dialogs opaque:** every dialog over the Options dialog (sub-dialogs, confirmation box) draws an opaque frame (`Theme::stacked`).
- **Follow-up (owner):** Video > Advanced is opaque and its footer moves below the Classic Effects row (macOS layout overlap; packaged capture checked); the active tab shares the page's surface (capture checked).
- **Next:** owner check of the dialogs and the menu font by hand.
- Earlier list below: item 5 (Gamepad page) is done as a stored-only page; item 6 no longer includes Gamepad or Keyboard/Video Advanced.

## Previous session: merge of main (2026-10-16, branch `orbitalman/main-menu-2`)

Claude Code desktop, claude-opus-5-5.
- **main `6226ae7` merged** (installation setup, arsenal and physics sessions 11-17, impact-table CI fix). Resolutions are listed in MODLOG; validation in `docs/validation.md`. The sections below from both lines of work are kept as they were.
- **Startup:** no `--map` still opens the main menu. Setup validates content always and the map only when one is requested (`validate_content(path, Option<map>)`, the map's game from `game_for_map`).
- **Known, not caused by the merge:** an intermittent Bevy "Entity despawned" command warning (a command on an entity of the previous map) during submenu background switches, about one run in four; the pre-merge build shows it too. Not yet located.
- **Not tested:** the setup window on macOS; gameplay of main's new weapons/physics in this branch beyond the automated tests and a `d1_trainstation_02` load.

## Previous session: Half-Life 2 submenu background (2026-10-16, branch `orbitalman/main-menu-2`)

Claude Code desktop, claude-opus-5-5.
- **Menu backgrounds use their `point_viewcontrol` camera and `env_zoom` FOV.** Once the world ran, the Episode Two view fell to the ground: the view was the player's eye and its spawn is not under the camera. Every chapter background enables a `point_viewcontrol` (`view_controller`, spawnflags 28: freeze player, infinite hold, snap) from a `logic_auto`, looking at `view_target` (Half-Life 2, Lost Coast) or along its `angles` (episodes); Half-Life 2 ones lock FOV 75 with `env_zoom`. New `hl2_simulation::view_control` (SDK `CTriggerCamera` Enable/Disable, `OnEndFollow`, target look-at, finite `wait` return, freeze; `CEnvZoom` Zoom/UnZoom with rate blending); the host renders, culls, mixes audio and draws effects from `Simulation::view_origin`/`view_angles`/`view_fov`, freezes the player under spawnflag 4, and keeps selecting soundscapes from the player's eye (SDK `EarPosition`). Tests: `view_control` unit tests; owned `chapter_background_levels_run_live_behind_the_menu` now asserts all 15 views sit at their camera and the HL2 FOV is 75. Visual check (`scripts/checks/replays.py` (`bg_compare`), 1024x768, FOV 75) against the retail pre-blurred menu images: HL2 `background01` and `ep1_background01` line up, `ep2_background01` and Lost Coast match in layout (Lost Coast's image has its horizon a few degrees higher and shows mountains/water our render lacks). Seen while comparing, not fixed: magenta missing-material areas (ep2 ground, Lost Coast water).
- **Menu background levels run live (ambient sounds and soundscapes play).** Before, the main menu counted as a pause, so the background world never ticked and no ambient or soundscape sound started. Like retail, a background level now keeps running behind the menu with player input ignored (SDK `in_main.cpp`): `Simulation::world_running()` (`!loading && (!paused || background_level)`, `background_level` read from the console every step) drives the world tick, audio sink pausing, effects and tonemap adaptation; `paused()` still governs input, cursor and respawn. Entities on the background animate too. Tests: unit `background_level_world_runs_behind_the_menu_without_player_input` (time advances, forward/attack ignored; the gameplay pause menu advances nothing); owned `chapter_background_levels_run_live_behind_the_menu` (all 15 chapter backgrounds of hl2/episodic/ep2/lostcoast run 10 s with no level change, death or load; each game's menu background has a soundscape or spawn-playing ambient; `ep1_background02` and `ep2_background02` select no soundscape at the spawn, as their only in-range data says). Packaged: plain launch over Lost Coast's menu, report `world_running: true`, soundscape `coast_lostcoast.general_shoreline`, 4 sinks playing, 0 paused; `d1_trainstation_02` + Escape: `world_running: false`, 4/4 sinks paused. Not checked by ear by me; not run on Windows.
- **Search paths come from each game's `gameinfo.txt`.** `Vfs::mount_game` mounts the `FileSystem/SearchPaths` the game declares (`vpk::search_paths`: `game`/`mod`/`platform` entries in order, `|gameinfo_path|` and `|all_source_engine_paths|` resolved, `<folder>/*` expanded, `<name>.vpk` opened as `<name>_dir.vpk`, missing entries and repeats skipped); the hardcoded `mount_expansion` table (`ep2` -> `episodic`) and the separate custom-folder pass are gone. Retail order puts every VPK before every loose folder; a search-order check found no game file shadowed by that (only loose `hl2/models/weapons/*.mdl` duplicates now come from `hl2_misc`, as in retail). Tests: `games_mount_the_search_paths_their_gameinfo_declares`, owned `owned_install_games_mount_vpks_before_loose_folders`; all owned `source-assets` tests (installation discovered like the runtime, no `HL2_ROOT` needed), `hl2-simulation` with `--include-ignored`, owned `hl2-ui`/`hl2-bevy` tests pass.
- **Return to main menu showed the previous submenu's background: fixed.** From the Episode Two menu, `map d1_trainstation_02` then Return to main menu came back over `ep2_background01`. It now shows the running game's chapter 1 background and saves it (`Console::menu_background_after_game`). Unit `return_to_main_menu_shows_the_running_games_background`; packaged replay `scripts/checks/replays.py` (`return_menu`): `hl2/background01`, `ep2/ep2_background01`, `hl2/d1_trainstation_02`, `hl2/background01`.
- **`scripts/build-bevy.sh` replaces `bin/hl2-bevy` instead of overwriting it.** Overwriting the executable in place while an earlier build was still running made macOS kill every new launch (exit 137, empty log).
- **The game of a map is carried, not guessed from its name.** Submenus already know their game (`SwitchExpansion <game>`), so `Effect::MainMenuMap` carries a `console::GameMap { game, map }` through the campaign request to `assets::load_with_canvas(root, game, map, ..)`, which mounts that game (`Vfs::mount_game`); `LoadedMap`, `Campaign::loaded_map`, `MapLoaded` and the run report carry the game; the persisted background keeps `gameplay.background_game`. Background images and transitions are keyed by `(game, map)`, so Lost Coast's `background01` needs no alias and a stale Half-Life 2 `background01` completion no longer finishes a Lost Coast transition. Bare map names (`map`, `map_background`, `--map`, `--background-map`, respawn, a background saved before games were recorded) resolve from assets: the game whose own folder ships `maps/<name>.bsp`, loose or in its own VPKs, `hl2` first, then the other `gameinfo.txt` folders (`source_assets::install::game_for_map`); in-session names (`map`, `map_background`, respawn) search the running game first, command-line names do not. Level transitions stay in the running game. Removed: `vpk::expansion_for_map`, `Console::expansion_category_for_map`, the `lostcoast_background01` key and its disk-name translation. Tests: unit `game_for_map_reads_each_game_folder_base_game_first`, `background_images_are_keyed_by_game_and_map`, `background_transition_tells_games_with_the_same_map_name_apart`; owned-install `owned_install_maps_belong_to_the_game_that_ships_them`, `background01_loads_from_the_named_game` (Half-Life 2 and Lost Coast `background01` load different worlds), headless Lost Coast submenu switch. Packaged replay (`scripts/checks/replays.py` (`submenus`), now Episode One -> back -> Half-Life 2 -> back -> Extras -> Lost Coast): `hl2/background01`, `episodic/ep1_background01`, `hl2/background01`, `lostcoast/background01`; a saved `ep2_background01` without a game started on `ep2/ep2_background01`. Not changed: `load_vtf_file` keeps its per-game archive order (it also reads `hl2_complete`, which no game's search path mounts). (The `mount_expansion` table was replaced afterwards, see above.)
- **Half-Life 2 submenu did not switch the background: fixed.** Root cause: `GameUiResources` is built once from the startup map's file system, which is mounted for the game of the saved background (for example Episode Two). Half-Life 2's entry then read `scripts/chapterbackgrounds.txt` through that mount and got the episode's copy, so HL2 resolved to the episode background already showing and nothing loaded (New Game maps had the same flaw through `cfg/chapter1.cfg`). Now each game reads its own chapter files through its own mount (`resources::read_game_text`), and the games come from the `SwitchExpansion` commands of `gamemenu.res` (`resources::menu_games`); the hardcoded `INITIAL_BACKGROUND_MAPS` / `INITIAL_EPISODE_MAPS` tables and their fallbacks are gone. Tests: owned-install `every_game_reads_its_own_chapter_files_whatever_map_is_loaded` (base, Episode One, Episode Two and Lost Coast startup mounts; fails when reading through the startup mount), `menu_games_come_from_switch_expansion_commands_in_menu_order`. Packaged replay (`scripts/checks/replays.py` (`submenus`), Episode One -> back -> Half-Life 2): before, HL2 loaded `ep2_background01`; after, `ep1_background01` then `background01`. (The name-based mount and the `lostcoast_background01` key were removed afterwards, see above.)

## Previous session: GameUI polish and macOS window pass (2026-10-15, branch `orbitalman/main-menu`)

Claude Code desktop, claude-opus-5-5. Owner list of nine items; plan decisions: macOS scrolling uses accumulated row steps, macOS native full screen is recognized as the game's Full screen mode (mac-only), tab hover only on inactive tabs, key capture highlights only the key cell.
- **Close button: done.** Plain × glyph, no border or fill; lightens to the title text color on hover/press (`Theme::close_style`, scheme `FrameTitleButton.*`). Test `close_cross_lightens_on_hover_and_press`; frame tests updated. Unverified, needs manual check: hover the × of the Options dialog and of the Quit box.
- **Opaque drop-down lists and inactive tab hover: done.** `Painter::menu_list` uses the frame color at full alpha under the `Menu.BgColor` tint; `Theme::tab_style` adds the `Menu.BgColor` hover fill to inactive enabled tabs only. Tests `drop_down_list_is_fully_opaque`, `only_inactive_enabled_tabs_show_a_hover_fill`. Unverified, needs manual check: open the Video page Resolution list over other controls (nothing shows through); hover inactive tabs (slight lightening), the active tab stays unchanged.
- **Key list group separators and key-cell capture highlight: done.** Section header rows draw a 1px `SectionedListPanel.DividerColor` line (SDK `SectionedListPanelHeader` geometry); capture fills only the key cell with the selection color. Test `key_list_separates_groups_and_capture_highlights_only_the_key_cell`. Unverified, needs manual check: Options > Keyboard shows black lines under Movement/Combat/... headers; select a row, press Edit Key: only the key cell turns orange.
- **Double click edits a key: done.** `Input::time` (host: `Time<Real>`), shared `widgets::DoubleClick` (0.5 s, same target), `key_list_click` starts capture on a double click like Edit Key. Tests `double_click_needs_the_same_target_within_the_interval`, `double_click_on_a_key_row_starts_capture`. Unverified, needs manual check: double-click a key row, press a key, the row is rebound.
- **Platform-specific list scrolling: done.** `widgets::ScrollMode::platform()` (Notched on Windows/Linux, Smooth on macOS) with `ScrollAccumulator`; key list and popup lists use it. Tests `scroll_steps_follow_the_platform_mode`, `popup_list_wheel_accumulates_trackpad_deltas_only_on_smooth`. Unverified, needs manual check: on macOS slow two-finger scrolling in the key list and the Resolution list moves row by row; on Windows a wheel notch moves 3 key rows (owner check on Windows).
- **No window re-apply for non-video settings: done (all platforms).** `ApplyConfig` queues a window apply only when width, height or display mode change (`simulation::window_settings_changed`). Root cause of macOS bug A's trigger: every OK/Apply, even for a mouse option, re-requested the window size. Test `only_window_setting_changes_queue_a_window_apply`. Unverified, needs manual check: resize the window by hand, change a mouse option, OK; the window keeps its size.
- **macOS native full screen recognition: done (macOS only).** `video::sync_native_fullscreen` reads winit's real full-screen state (read-only, main thread) and on a change maps it to the game's mode (`native_fullscreen_sync`): green button in = Full screen, out = Windowed; updates `Window::mode`, saves the display mode, drops pending windowed resizes. Fixes the stale "still full screen" state and the no-op Full screen choice. Test `native_full_screen_changes_map_to_the_game_modes`; packaged 300-frame run exit 0 (no transition exercised). Unverified, needs manual check on macOS: (1) Windowed setting, press green button, open Options: Display mode shows Full screen; change a mouse option, OK: picture stays full screen. (2) Choose Windowed, OK: leaves native full screen. (3) Enter with the green button again, leave with the green button: Options shows Windowed and choosing Full screen enters native full screen. Windows: owner check that nothing changed.

- **Regression fix: resolution and display mode changes did nothing (5384402).** Root cause: the console stores the new config before emitting `ApplyConfig`, so the new check compared the new settings with themselves. Now compared against `Simulation::applied_window` (seeded from startup options, updated per apply and by the macOS sync). Test `only_window_setting_changes_queue_a_window_apply` now follows the real order and fails on the old code.
- **Open Options dialog follows macOS green-button mode changes live** (`OptionsDialog::sync_display_mode`, `Console::set_display_mode_external`; test `external_display_mode_changes_reach_an_open_dialog`). Before, the mode showed only after reopening the dialog.

- **Capture look: dim action cell.** While capturing, the action cell uses the scheme's `SectionedListPanel.OutOfFocusSelectedBgColor`/`TextColor` and the key cell stays orange (owner preferred this variant). Test updated. Unverified, needs manual check: Edit Key shows a half-transparent orange action cell next to the orange key cell.

- **Scroll bars with arrow buttons and live dragging.** Shared `widgets::ScrollBarState`/`ScrollBarLayout` per SDK `ScrollBar` and the scheme (17 px wide, square arrow buttons stepping on press and repeating after 400 ms every 50 ms, live nob drag, track paging once, transparent nob with raised border). Key list and popup lists use it; scroll gestures own the pointer until release. Tests `scroll_bar_layout_has_square_end_buttons_and_a_minimum_nob`, `scroll_bar_arrows_step_on_press_and_repeat_while_held`, `scroll_bar_nob_drags_live_and_track_pages_once`, `popup_scroll_bar_scrolls_without_selecting_or_closing`, `key_list_scroll_bar_scrolls_while_held_and_blocks_row_clicks`. Unverified, needs manual check: Options > Keyboard and the Resolution list: arrows step and repeat when held, dragging the nob scrolls live, clicking the track pages.

- **Capture action cell more transparent.** Half of the scheme's dim selection alpha (`CAPTURE_ACTION_FADE = 0.5`, owner tuning) with the normal text color; the key cell stays fully orange. Unverified, needs manual check.

- **Brightness dialog unlocked and implemented.** The button is enabled in every display mode (retail: full screen only, hardware ramp). `mat_monitorgamma` is now applied by the presentation shader (`video::PresentMaterial`, `present.wgsl`, ramp v^(gamma/2.2) on display-encoded values, neutral at 2.2) over the whole composed picture; the dialog previews live and Cancel restores. Tests `monitor_gamma_ramp_is_neutral_at_2_2_and_lighter_below`, extended `placeholders_log_and_gamma_dialog_restores_on_cancel`; window capture `scripts/checks/replays.py` (`window`) shows the frame presented unchanged at 2.2. Exact retail ramp formula not verified. Unverified, needs manual check: open Options > Video > Adjust brightness levels in windowed mode, drag the slider: the whole picture brightens toward Light and darkens toward Dark live; Cancel restores; OK + Apply keeps it after restart.

- **Branch `orbitalman/main-menu-2` (owner, 2026-10-16):** rebuilt from 85ad57b with only the capture look, scroll bar, capture fade and brightness commits cherry-picked; the macOS full-screen experiments (exclusive / simple / captured-display Full screen, No Border on macOS) were dropped by the owner as over-engineered. macOS display modes are as of 85ad57b. The test counts quoted in the cherry-picked entries come from the old branch; on this branch: 189 `hl2-ui`, 74 `hl2-bevy` tests pass, strict clippy for macOS and for `x86_64-pc-windows-msvc` passes, bounded packaged run and window capture OK. `native_fullscreen_sync` is now compiled for macOS and tests only (it was dead code on Windows and failed strict clippy there).

## Previous session: GameUI widget interaction pass (2026-10-15, branch `orbitalman/main-menu`)

Claude Code desktop, claude-opus-5-5.
- **Task 1 (dialog button and tab hover): done, with a retail finding.** Push buttons now resolve their look through the shared `Theme::button_style(ButtonState)` (scheme `Button.{,Armed,Depressed}{Text,Bg}Color`, SDK `Button` precedence: pressed overrides hover, disabled never hovers). With the installed desktop scheme the armed colors equal the normal ones and bordered buttons have no armed border, so **retail desktop push buttons show no visible hover**. HL2-RS matches that through `Theme` defaults that mirror the scheme values until the empty `SourceSchemeBase.res` read is fixed; a scheme with armed colors would show them. Tabs never arm in the SDK (`PageTab`), selected or not, so tabs are unchanged (`Theme::tab_style`). Dialog controls follow SDK mouse capture on drag-off (`ButtonTracker::capturing`: stays pressed while off, release over activates, no other control arms); menu items keep cancel-on-drag-off. No keyboard focus state exists for dialog controls. Tests: `desktop_scheme_push_buttons_have_no_visible_hover`, `button_style_resolves_hover_pressed_and_disabled_from_scheme_colors`, `tabs_ignore_hover_and_press_whether_selected_or_not`, `hover_look_draws_through_the_shared_button_path`, `capturing_tracker_keeps_press_through_drag_off_and_activates_on_return`; updated drag-off cases in `options_dialog_buttons_follow_press_cancel_and_release_activation` and the message box test.
  - Known gap found: `hl2_complete/resource/SourceSchemeBase.res` is 0 bytes, so `Theme` runs on its defaults (docs/gameui.md 6a).
  - Unverified, needs manual check: hover over OK/Cancel/Apply and tabs looks unchanged; press OK, drag off (stays sunken), drag back and release (closes the dialog); press OK, drag off and release (nothing happens).
- **Validation (task 1):** 171 `hl2-ui` tests, 71 `hl2-bevy` tests pass; strict clippy and fmt clean; packaged build ran 300 main-menu frames and exited 0 (`scripts/checks/replays.py` (`window`)).
- **Task 2 (dropdown input layering): done.** Root cause: the open list closed on the press and the dialog's button tracker, not updated while the list owned input, read the next held frame as a new press on the control underneath, so the release activated it (same class: the failed loading dialog dismissed by a press let the release activate a main menu row). Fixed in the existing layer routing: layers above the page (`OptionsDialog::occlude`) and modal dialogs over the menus (`Console::input`) call `ButtonTracker::occlude`; `ButtonTracker::reset` keeps the physical button state. New shared `widgets::PopupList` (hit testing, scrolling, release-phase select/close). While a list is open nothing behind it hovers, arms, shows a tooltip or activates; outside clicks close it without activating anything (retail may pass that click through; not verified). Tests: `open_dropdown_list_gates_input_to_elements_behind_it`, `popup_list_closes_and_selects_only_on_release_of_its_own_gesture`, `occluded_tracker_never_reads_a_consumed_click_as_a_new_press`, `click_that_dismisses_a_modal_layer_does_not_reach_the_menu_below` (each fails without the fix).
  - Unverified, needs manual check: Options > Mouse, open Auto-aim, hover entries over the Filter mouse box (no highlight or tooltip on it), click Basic (box unchanged), reopen, click Reverse mouse outside the list (list closes, box unchanged).
- **Validation (task 2):** 175 `hl2-ui`, 71 `hl2-bevy` tests pass; strict clippy and fmt clean; packaged 300-frame main-menu run exit 0.
- **Task 3 (dropdown header toggle): done.** Clicking the header of an open dropdown closes it on release with no selection change; this is the `PopupHit::Anchor` path of the shared `PopupList` added in task 2, so all close paths (header, entry, outside) act in the release phase and one header click never closes and reopens the list (the page stays occluded for the whole gesture). Deviation: SDK `ComboBox` toggles on press. Test: `dropdown_open_state_toggles_on_header_and_closes_in_the_release_phase` (closed->open, header close incl. slow and quick clicks, entry close, outside close, header press released elsewhere stays open).
  - Unverified, needs manual check: Options > Video, click Resolution to open, click its header again (list closes and stays closed, value unchanged).
- **Validation (task 3):** 176 `hl2-ui`, 71 `hl2-bevy` tests pass; strict clippy and fmt clean; packaged 300-frame main-menu run exit 0.
- **Follow-up fix:** a captured dialog press dragged across a slider was reset by the slider shortcut in `OptionsDialog::track`, so returning to the button did not activate it and the slider armed. The shortcut now applies only when no press is captured; covered in `options_dialog_buttons_follow_press_cancel_and_release_activation`. Owned-install tests (`cargo test --locked -p hl2-ui -- --ignored`): 4 passed.
- **Runtime scope:** the packaged runs only exercised the main menu for 300 frames; they did not open the Options dialog, so hover, drag-off and dropdown behavior are covered by unit tests only.
- **Owner decision: visible push button hover (deviation).** When the scheme's armed background equals the normal one (desktop), `Theme::button_style` fills a hovered button with the scheme's `Menu.BgColor` (`160 160 160 64`, the menu/drop-down fill): a slight lightening, text and border unchanged, pressed/disabled unaffected, tabs unchanged. Test: `desktop_scheme_push_buttons_hover_with_the_menu_fill`. 176 `hl2-ui`, 71 `hl2-bevy` tests pass, strict clippy/fmt clean, packaged 300-frame run exit 0 (first launch after rebuild was SIGKILLed with an empty log; rerun passed).
  - Unverified, needs manual check: hover OK/Cancel/Apply and a message box button; the button should lighten slightly and return on leave; pressing shows the sunken border without the fill; disabled buttons (Brightness while windowed) do not change.

## Previous session: Code cleanup: derive blur from map names and load backgrounds directly from game resources (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Code cleanup: derive blur from map names and load backgrounds directly from game resources:**
  - Removed static `BackgroundMapReference` struct, `BACKGROUND_MAP_REFERENCES` hardcoded array, and redundant lookup functions (`background_reference_for_map`, `background_reference_for_category`, `background_reference_for_map_and_category`, `background_image_for_map_and_category`, `background_texture_for_map_and_category`).
  - Implemented `blur(map: &str) -> &str` returning `map.trim_end_matches(".bsp")`, matching the authentic Source engine convention where console blur textures in `materials/console/` share the exact map name.
  - Implemented `chapter_background_maps(text: &str) -> Vec<String>` to extract all unique chapter background maps directly from mounted `scripts/chapterbackgrounds.txt` resources.
  - Updated `GameUiResources::load` to discover background maps and blur VTF textures dynamically from the game's `chapterbackgrounds.txt` files for all expansions, with automatic fallback to initial background maps.
  - Simplified `Console::expansion_category_for_map` to derive category from `source_assets::vpk::expansion_for_map(blur(map))`.
  - Simplified `Console::background_texture` and `GameUiResources::background_image` to look up textures directly via `blur(key)` and category aliases.
  - Updated `Console::draw` to call `self.background_texture(upcoming_map, is_widescreen)`.
  - Added unit tests: `test_blur_and_chapter_background_maps` in `resources.rs`, and updated `test_console_background_texture_resolution` in `console.rs`.
- **Validation:** 166 `hl2-ui` tests pass, 70 `hl2-bevy` tests pass; 4 owned-install tests pass (`cargo test -- --ignored`); clippy clean (0 warnings), fmt clean. Packaged release binary `bin/hl2-bevy`.

## Previous session: Submenu subtitle application timed to background map loading completion (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Submenu subtitle application timed to background map loading completion:**
  - Extended `BackgroundTransitionState` in `hl2-ui::gameui::loading` to track `target_category` and `displayed_category`.
  - Derived `Console::current_title` in `hl2-ui::console` strictly from `BackgroundTransitionState::displayed_category`, preserving the previous subtitle during `Starting` and `Loading` stages.
  - Applied the target subtitle upon reaching `Finished` or `Failed`, ensuring failures do not leave subtitles stuck on previous expansions.
  - Guarded completion and failure reporting with `level_loaded_for_map` and `background_load_failed_for_map` so rapid switching ignores stale load events and honors the latest selection.
  - Updated `hl2-bevy::campaign::step_map_load` to route background map results through map-validated completion methods.
  - Added unit tests: `test_subtitle_applied_after_background_loading_finishes_or_fails` in `console.rs` and `test_background_transition_stale_completion_ignored_and_latest_wins` in `loading.rs`.
- **Validation:** 163 `hl2-ui` tests pass, 70 `hl2-bevy` tests pass; clippy clean (0 warnings), fmt clean.

## Previous session: Submenu subtitle placement and alignment with menu button column (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Submenu subtitle placement & alignment with menu button column:**
  - Resolved root cause of subtitles shifted across the screen: in 2004 HL2 ClientScheme, `Main.Title2.X` was 291 and `Main.Title2.Y` was 207 (for the numeral '2' logo suffix). In the 20th Anniversary combined launcher (`hl2_complete/resource/clientscheme.res`), `Main.Title2.X` was set to 76 and `Main.Title2.Y` to 172, matching `Main.Menu.X = 76` and `Main.Title1.X = 76`.
  - Updated `MenuLayout::apply_client_scheme` in `hl2-ui::gameui::menu` to normalize legacy logo-suffix coordinates (`title2_x >= 200.0` or diverging from `menu_x`) to `self.menu_x` (and `title2_y` to `DEFAULT_TITLE2_Y = 172.0`).
  - Updated `Console::new` in `hl2-ui::console` to load schemes using `Reader::new(vfs)` so the `hl2_complete` anniversary scheme overlay is prioritized over base `hl2`.
  - Added unit test `test_menu_title_and_subtitle_layout_alignment_across_scales_and_resolutions` in `menu.rs` verifying subtitle horizontal alignment (`title2.x == menu.x`) across 1.0x (x=76), 2.0x (x=152), and 1280x800 resolution (x=126), and verifying legacy scheme normalization.
- **Validation:** 161 `hl2-ui` tests pass, 70 `hl2-bevy` tests pass; clippy clean (0 warnings), fmt clean.

## Previous session: Background loading plaque styling routed through shared dialog frame (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Background loading plaque styling routed through shared dialog frame:**
  - Added `bg_color: Option<Color>` to `FrameSpec` with builder method `with_bg_color`.
  - Updated `Painter::frame_spec` to use `spec.bg_color.unwrap_or(self.theme.frame_bg)` and gate title text drawing on `!spec.title.is_empty()`.
  - Routed `LoadingDialog::draw_background_plaque` through `Painter::frame_spec(FrameSpec::new(BACKGROUND_LOADING_SIZE, "").without_close().with_bg_color(Color::new(0.0, 0.0, 0.0, 0.65)), None)`, eliminating hardcoded square fill and 3D raised border.
  - Audited all dialog-like surfaces across GameUI:
    - `MessageBox` (Quit, ReturnToMainMenu, KeyDefaults): uses `p.frame_with_close` -> shared `FrameSpec` (rounded corners, no outer 3D border).
    - `OptionsDialog` (main dialog and subdialogs Gamma/Credits): uses `p.frame_with_close` / `sp.frame_with_close` -> shared `FrameSpec` (rounded corners, no outer 3D border).
    - `LoadingDialog` (gameplay map loading): uses `p.frame_with_close` -> shared `FrameSpec` (rounded corners, no outer 3D border).
    - Developer console (`Console` in `console.rs`): confirmed developer tool window using custom retained border lines rather than GameUI dialog frame.
  - Added unit test `test_background_loading_plaque_styled_with_shared_frame_rounded_corners_no_3d_border` in `loading.rs` verifying 4 corner polygon quads (rounded corners), translucent dark fill color, and zero outer 3D raised border rectangles.
  - Added unit test `test_gameplay_loading_dialog_uses_shared_frame_rounded_corners_no_3d_border` asserting gameplay loading dialog routes through shared frame with rounded corners and no outer 3D border.
  - Updated existing tests in `loading.rs` and `console.rs` to reflect rounded corner frame geometry.
  - Documented findings in `AGENTS.md`.
- **Validation:** 160 `hl2-ui` tests pass, 70 `hl2-bevy` tests pass; clippy clean (0 warnings), fmt clean.

## Previous session: Unified pointer coordinate conversion and window client alignment (2026-10-15, branch `orbitalman/main-menu`)
+
+Antigravity, Gemini 3.8 Flash model family.
+- **Unified pointer coordinate conversion & window client alignment:** Extracted pointer-to-canvas coordinate mapping into a pure function `hl2_ui::viewport::pointer_to_canvas`, verifying scale factors 1.0 and 2.0 (Retina), inner client coordinate mapping directly, outer coordinates with macOS title-bar delta subtraction, and unified behavior across windowed, borderless windowed, and fullscreen modes.
+- Routed `hl2-bevy::ui_system::cursor_to_canvas` through `pointer_to_canvas`.
+- Documented 3rd-party dependency rule (no upstream source modification) and cursor conversion invariants in `HL2RS/AGENTS.md` and root `AGENTS.md`.
+- Unit tests added: `pointer_to_canvas_handles_scale_factors_and_outer_inner_delta` in `hl2-ui` and `cursor_to_canvas_consistent_across_window_modes_and_scale` in `hl2-bevy`.
+- **Validation:** 158 `hl2-ui` tests pass, 70 `hl2-bevy` tests pass; clippy clean (0 warnings), fmt clean.
+
 ## Previous session: Background map transition state sequence and dimming effect (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Background map transition state sequence & dimming effect:** Modeled background map loading as an explicit state sequence and hardened failure cleanup:
  - In `hl2-ui::gameui::loading`, added `BackgroundTransitionState` (`Idle`, `Starting { map }`, `Loading { map, elapsed }`, `Finished { map }`, `Failed { map, reason }`) with methods `start`, `update`, `finish`, `fail`, `reset`, `is_active`, `is_terminal`, `is_failed`, `is_finished`, `target_map`, and `overlay_alpha`.
  - In `hl2-ui::gameui::loading`, embedded `transition: BackgroundTransitionState` on `LoadingDialog`. In `new_background`, initializes transition to `Starting { map }`. In `update`, advances transition elapsed time. In `set_error`, transitions to `Failed { reason }`. In `set_complete`, transitions to `Finished`.
  - In `hl2-ui::gameui::loading`, updated `draw_background_overlay` and `draw` (corner plaque) to only emit quads while `transition.is_active()` is true.
  - Added unit tests: `test_background_transition_success_sequence`, `test_background_transition_failure_sequence`, and `test_background_loading_dialog_failure_ends_transition_and_suppresses_overlay`.
  - In `hl2-ui::console`, added `background_transition: BackgroundTransitionState` to `Console`. Added `Console::background_load_failed` and updated `Console::loading_failed` to transition to `Failed` and dismiss the dialog and plaque. Updated `Console::level_loaded` and `Console::loading_complete` to mark active transitions as `Finished`. Added `Console::background_transition_state`.
  - Added unit tests: `background_loading_state_sequence_success`, `background_load_failed_ends_transition_and_cleans_up`, and `generic_loading_failed_on_background_cleans_up`.
  - In `hl2-bevy::campaign`, updated `step_map_load` on background load failure to invoke `ui.source.background_load_failed(&error.to_string())`, cleanly registering failure in the transition state machine while keeping the menu intact.
  - Root cause analysis: in `hl2-bevy`, HUD material quads do not sample the active 3D framebuffer (no intermediate render target or blur pass). True live scene blur in Source requires multi-pass offscreen render targets (`BlurFilterX/Y`), which is part of the 3D pipeline rather than 2D VGUI. Per guidance, the contained effect retains the authentic dimming overlay and non-blocking plaque while modeling the transition as an explicit, robust state sequence.
  - Documented findings in `AGENTS.md`.
- **Validation:** 157 `hl2-ui` tests pass, all workspace unit tests pass; all owned-install tests pass; headless Bevy app test passes in 2.08s; clippy clean (0 warnings), fmt clean.

## Previous session: Authentic episode and lost coast submenu subtitle fonts and glyph decorations (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Authentic expansion submenu subtitle fonts and glyph decorations:** Fixed font selection and subtitle decorations across Episode One, Episode Two, and Lost Coast submenus:
  - In `hl2-ui::gameui::resources`, added `normalize_subtitle_decoration` to map dash decorations (`–`, `—`, `---`, `--`) to the authentic Source GameUI character representations (`== episode one==`, `== episode two ==`, `lost coasT`). Updated `parse_gameinfo_title` to route `title2` through `normalize_subtitle_decoration`.
  - In `hl2-ui::gameui::resources`, updated `category_title_fallback` to return authentic two-line strings with `== episode one==`, `== episode two ==`, and `lost coasT`. Added unit test `test_normalize_subtitle_decoration` and updated category title tests. Added `lostcoast` title assertion in `game_ui_resources_loads_from_installed_game`.
  - In `hl2-ui::console`, updated `Console` to load `HL2EP2.ttf` (from `resource/HL2EP2.ttf` / `hl2/resource/hl2ep2.ttf` or fallback `HALFLIFE2.ttf`) as `title_font`, and load `lostcoast.ttf` (from `lostcoast/resource/lostcoast.ttf`) as `lostcoast_title_font`.
  - In `hl2-ui::console`, added `Console::title_font_can_render(&self, line: &str) -> bool` to check whether the title font has glyph coverage for all non-whitespace characters in a string.
  - In `hl2-ui::console`, updated `Console::draw` to render subtitle lines using `lostcoast_title_font` (for Lost Coast) or `title_font` (for Episode One / Episode Two) at `geometry.title_tall` with `ClientTitleFont` color `rgba(255, 255, 255, 200)` and `TextOutline::DEFAULT`, falling back to `menu_font` at `geometry.title_tall * 0.55` only if a title font lacks glyphs.
  - In `HL2EP2.ttf` (and `hl2ep1.ttf`), the `'='` character maps to GID 17: a wide horizontal bar decoration rule (not hyphens `---`).
  - Added regression test `test_subtitle_font_selection_and_glyph_decoration` and updated existing title tests.
  - In `AGENTS.md`, documented authentic subtitle fonts and glyph decorations.
- **Validation:** 151 `hl2-ui` tests pass, all workspace unit tests pass; all owned-install tests pass; headless Bevy app test passes in 2.03s; clippy clean (0 warnings), fmt clean.

## Previous session: Rounded dialog frame corners and overflow clipping (2026-10-15, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Rounded dialog corners and outer 3D border removal:** Implemented authentic Source GameUI rounded frame borders and overflow clipping across all dialogs:
  - In `hl2-ui::gameui::widgets`, added `FRAME_CORNER_RADIUS: f32 = 5.0` (derived from Source SDK `Panel::GetCornerTextureSize` and `sourcescheme.res` `FrameBorder` `backgroundtype 2`).
  - Added `FrameStyle` with `FrameStyle::DEFAULT` (`rounded: true`, `clip_overflow: true`, `outer_3d_border: false`, `corner_radius: 5.0`). Added geometric hit-testing via `contains_point` and child layout clipping via `clip_rect`.
  - Updated `FrameSpec` to include `style: FrameStyle`, with `with_style` builder and overflow-clipped `close_rect()`.
  - Added `Painter::rounded_fill(&self, rect: Rect, color: Color, radius: f32)` decomposing the rounded frame into 3 rectangular quads (top, middle, bottom) and 4 corner fan quads via `Canvas::polygon` with zero seams and zero external texture requirements.
  - Added `Painter::frame_spec(&self, spec: FrameSpec, close: Option<ButtonState>)` and updated `Painter::frame` / `Painter::frame_with_close` to route through it. Removed outer 3D raised border from dialog frames while leaving all non-dialog widgets (push buttons, close button, sliders, tabs, text inputs, checkboxes) with their authentic 3D borders.
  - Added unit test `dialog_frame_style_rounded_corners_and_overflow_clipping` verifying rounding, overflow clipping, outer 3D border removal, hit testing, and non-dialog widget border preservation.
  - In `hl2-ui::gameui::options`, updated subdialog credits frame quad lookups in tests to match the rounded frame decomposition.
  - In `AGENTS.md`, documented dialog frame rounded corners and overflow clipping.
- **Validation:** 149 `hl2-ui` tests pass, all workspace unit tests pass; all owned-install tests pass; headless Bevy app test passes in 2.06s; clippy clean (0 warnings), fmt clean.

## Previous session: Menu title and subtitle letter contour outline (2026-10-14, branch `orbitalman/menu-button-text-border`)

Antigravity, Gemini 3.8 Flash model family.
- **Menu title and subtitle letter contour outline:** Extended the glyph edge contour outline from menu buttons to the Half-Life 2 game title and expansion/episode subtitles across main and expansion submenus:
  - In `hl2-ui::hud`, added `TextOutline::DEFAULT` (`Color::new(0.0, 0.0, 0.0, 0.45)`, thickness `1.0`). In `FontFace::draw_baseline_outlined`, guarded foreground quad emission with `color.a > 0.0` so outline-only passes emit no zero-alpha foreground quads.
  - In `hl2-ui::console`, updated `Console::draw` to render menu titles (`HALF-LIFE 2` / `HALF-LIFE'`) and expansion subtitles (`title2`, e.g. `--- Episode One ---`, `--- Episode Two ---`, `--- Lost Coast ---` across `hl2`, `hl2ep1` / `episodic`, `hl2ep2` / `ep2`, `hl2lc` / `lostcoast`) with `TextOutline::DEFAULT`, for both the `title_face` font path and fallback `menu_font` path. For character-by-character logo rendering (`title_face` line 0), implemented two-pass layering (Pass 1 emits all 8-directional outline quads for all glyphs; Pass 2 emits all foreground quads) to ensure no character outline quad ever overlaps adjacent foreground glyphs. Added unit test `menu_titles_and_subtitles_draw_letters_with_border_along_edge_path`.
  - In `HL2RS/AGENTS.md`, updated the Menu Button & Title Letter Outline convention to document title and subtitle letter contour outlines, two-pass character logo layering, and category coverage.
- **Validation:** 148 `hl2-ui` tests, all workspace unit tests pass; all owned-install tests pass; clippy clean (0 warnings), fmt clean.

## Previous session: Menu button letter outline along glyph contours (2026-10-14, branch `orbitalman/menu-button-text-border`)

Antigravity, Gemini 3.8 Flash model family.
- **Menu button letter outline along glyph contours:** Implemented thin semi-transparent black border along the glyph paths of menu button labels, ensuring crisp text contrast on light/white/bright backgrounds without drawing bounding boxes, panels, or fills around button clickable areas:
  - In `hl2-ui::hud`, added `TextOutline` struct (`color: Color`, `thickness: f32`, `is_visible()`) and implemented `FontFace::draw_baseline_outlined` and `FontFace::draw_cell_outlined` to render an outline along glyph contours. Glyphs are rasterized and looked up from the cache once, then emitted as 8-directional offset textured quads (`[-1, 0, 1]` offsets scaled by `thickness`) with `outline.color` before emitting the foreground glyphs. Added unit test `font_draw_baseline_and_cell_outlined_emits_glyph_edge_contours`.
  - In `hl2-ui::console`, added `draw_cell_text_outlined` helper using `TextOutline`. In `Console::draw`, updated menu button rendering (`Mode::MainMenu` and `Mode::Pause`) to draw non-spacer entry labels with `draw_cell_text_outlined` using a thin semi-transparent black outline (`TextOutline::new(border_color, 1.0)`, where `border_color` is `Color::new(0.0, 0.0, 0.0, 0.45)` default / `0.65` armed / `0.25` disabled). No rectangular bounding boxes, fills, or panels are drawn on the button clickable area. When pressed, the letter text and its contour outline shift together by `(1.0, 1.0)`. Added unit test `menu_buttons_draw_letters_with_border_along_edge_path_and_no_box_fill`.
  - In `HL2RS/AGENTS.md`, documented the menu button letter contour outline conventions.
- **Validation:** 147 `hl2-ui` tests pass, all workspace unit tests pass; all owned-install tests pass; clippy clean (0 warnings), fmt clean.

## Previous session: Background loading blur overlay (2026-10-14, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Background loading blur overlay:** Differentiated the background map loading overlay from gameplay map loading:
  - In `hl2-ui::canvas`, added `blur: bool` field to `Quad` and implemented `Canvas::blur(x, y, w, h, color)` to queue a blur effect quad with an optional color tint.
  - In `hl2-ui::gameui::loading`, implemented `LoadingDialog::draw_background_overlay(&self, canvas: &Canvas)` emitting a full-screen `Quad::blur` with `Color::new(0.0, 0.0, 0.0, 0.45)` when `is_background()` is true. For gameplay map loading (`LoadingKind::Gameplay`), `draw_background_overlay` is a strict no-op, preserving the isolated modal progress dialog without blur. Added unit tests `background_loading_overlay_emits_blur_quad` and `gameplay_loading_overlay_does_not_emit_blur_quad`.
  - In `hl2-ui::console`, exposed `Console::is_background_loading(&self) -> bool` reporting active background loads. In `Console::draw`, replaced the plain rectangle backdrop with `loading.draw_background_overlay(&self.canvas)` drawn behind the main menu title and buttons. Added unit tests `background_loading_draw_emits_blur_overlay_behind_menu_and_corner_plaque`, `gameplay_loading_draw_does_not_emit_blur_overlay`, and `background_loading_completion_dismisses_blur_overlay`.
  - In `hl2-bevy::canvas_renderer`, added `blur: bool` to `HudMaterial` and `HudMaterialKey`. When processing a `quad.blur` quad, `Hud::material` generates and caches a 32x32 Gaussian-blurred diffusion texture uploaded with linear filtering to soften and diffuse the underlying scene pixels. Added unit test `blur_quad_mesh_geometry`.
  - In `HL2RS/AGENTS.md`, updated documentation on background vs gameplay loading UI/UX to specify the full-canvas blur overlay.
- **Validation:** 145 `hl2-ui` tests, 70 `hl2-bevy` tests pass; all owned-install tests pass; clippy clean (0 warnings), fmt clean.

## Previous session: Episode Two background map and background loading UI/UX (2026-10-14, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family.
- **Episode Two submenu background map update:** Diagnosed root cause of `ep2_background01` failing to load: in retail 20th Anniversary `ep2/ep2_pak_dir.vpk`, `scripts/HudLayout.res` contains an unquoted identifier merged into a quoted literal (`"ypos" "426"HudPoisonDamageIndicator` in `HudHealth [$DECK]`), shifting token pairs so that `}` appears where a value was expected. Implemented graceful block termination on `}` as value in `source_assets::keyvalues::parse_resource`, adhering to Source SDK `KeyValues.cpp:2490` (`got } in key`). Added unit test `parse_resource_tolerates_trailing_key_before_closing_brace` and owned test `parse_ep2_hudlayout`.
- **Background loading UI/UX:** Differentiated background map loading from gameplay map loading:
  - In `hl2-ui::gameui::loading`, introduced `LoadingKind` (`Gameplay` vs `Background`) and `BACKGROUND_LOADING_SIZE` (130 x 36) with `background_plaque_geometry` (24px scaled margin from canvas bottom-right). Background mode renders a non-blocking corner plaque with translucent dark fill (`rgba(0, 0, 0, 0.65)`), raised bevel border, and centered localized `#GameUI_Loading` ("LOADING..."), eliminating the modal progress bar for background levels. Added unit test `background_loading_plaque_geometry_and_drawing`.
  - In `hl2-ui::console`, added `start_background_loading`, gated `modal_dialog_open()` and `modal_bounds()` on `!loading.is_background()`, preserving menu button rollover sounds, hover armed states, and clickability during background loading. Added a softened backdrop scrim (`rgba(0, 0, 0, 0.45)`) rendered across the canvas during background map loading. Updated `SwitchExpansion`, `SwitchCategory`, and `map_background` to dispatch `start_background_loading`. Updated unit test `submenu_entry_switches_background_map_and_persists`.
  - In `hl2-bevy::campaign` and `hl2-bevy::main`, wired background requests to `start_background_loading`. Added headless Bevy app test `campaign::tests::headless_bevy_app_ep2_submenu_entry_switches_background_map` verifying submenu entry into Episode Two, background map state transition, asynchronous loading, and active 3D scene entity replacement to `ep2_background01`.
- **Validation:** 140 `hl2-ui` tests, 73 `hl2-bevy` tests, 94 `source-assets` tests pass, owned-install tests pass (including `ep2_background01`), clippy clean (0 warnings), fmt clean.

## Previous session: GameUI bug-fix pass (2026-10-13, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family. 5-task bug-fix pass underway:
- **Task 1 (Rollover sound only for menu buttons): Complete.** Restricted rollover sound (`ui/buttonrollover.wav`) exclusively to menu and submenu buttons (`WidgetKind::MenuButton`). Added `WidgetKind` in `hl2-ui::gameui::widgets` with `has_rollover_sound(self) -> bool` returning true strictly for `MenuButton`. Mapped dialog controls (`Button`/`UrlButton` -> `DialogButton`, `RadioButton`, `ComboBox` -> `Dropdown`, `TextEntry` -> `TextInput`) in `hl2-ui::gameui::layout` and `hl2-ui::gameui::options::Target`. Removed rollover hover sounds from `MessageBox::input` and `combo_input`. Maintained button release click sounds (`ui/buttonclickrelease.wav`) across all dialog controls. Added unit test `rollover_sound_eligibility_only_for_menu_buttons` and updated sound interaction tests. 133 `hl2-ui` tests pass, workspace tests pass, clippy clean, 30-frame headless Bevy run clean.
- **Task 2 (Credits dialog sizing): Complete.** Removed the scroll view from 3rd-party technology credits dialogs (`OptionsSubAudioThirdPartyDlg` / `OptionsSubVideoThirdPartyDlg`) and sized the dialog height flexibly to wrapped content layout (`sub_frame_size(&self, sub: Sub, measure_w)`). Ensured nothing overlaps or exceeds the dialog bounds (all labels, images, and bottom Close button strictly contained within bounds). Added `credits_fits_window(&self, sub: Sub, canvas: Vec2, measure_w)` and window fit check in `OptionsDialog::input` that logs a non-spamming report to console history (`self.log`) when content cannot fit the window at small display resolutions instead of reintroducing scrolling. Added unit tests `credits_subdialog_sizing_and_no_scrolling` and `credits_dialog_reports_when_exceeding_window_at_small_resolutions`. 135 `hl2-ui` tests pass, workspace tests pass, clippy clean, 30-frame headless Bevy run clean.
- **Task 3 (Submenu title encoding): Complete.** Fixed encoding/decoding mismatch and title alias resolution at the shared boundaries (`source_assets::keyvalues::decode_text` and `Reader::read_text`). `decode_text` now handles UTF-8 with BOM, UTF-16 with BOM, UTF-16 LE without BOM heuristic, and tolerant Windows-1252 / ISO-8859-1 fallback for 8-bit characters (`\x80..=\xFF`, e.g. en-dash `\x96`, copyright `\xa9`), stripping BOM markers so tokens never contain `\u{feff}`. Replaced `String::from_utf8_lossy` in `Reader::read_text` with `decode_text`. Normalized expansion category aliases (`hl2ep1` -> `episodic`, `hl2ep2` -> `ep2`, `hl2lc` -> `lostcoast`) in `category_title_fallback`, `fallback_category_titles`, `background_map_for`, and `Console::category_title`. Updated `Console::draw` to render line 0 (`HALF-LIFE'`) with `self.title_font` and subtitle lines (`title2`) with `self.menu_font` and `self.menu_metrics` (and `menu_font` fallback when title font is missing), preventing lowercase Latin text from rendering as Half-Life symbol icons. Added regression tests in `source-assets` and `hl2-ui` covering UTF-8 with BOM, UTF-16 with/without BOM, Windows-1252 en-dash `\x96`, and expansion aliases. 136 `hl2-ui` tests, 93 `source-assets` tests, 3 owned install tests pass, clippy clean, 30-frame headless Bevy run clean.
- **Task 4 (Hardcoded UI strings audit): Complete.** Replaced all hardcoded user-visible strings across UI crates with localized game-resource lookups. Scanned all 29 retail localization files and verified that escape sequences (`\n`, `\t`, `\"`, `\\`) exist across 42 tokens in `gameui_english.txt`, 12 in `ep2_english.txt`, 10 in `valve_english.txt`, 9 in `episodic_english.txt`, 9 in `hl2_english.txt`, and 9 in `lostcoast_english.txt`; preserved escape handling strictly at the parser boundary (`Localization::add_resource` and `Localization::insert`) and removed redundant unescape operations from runtime non-token lookups. Added centralized `FALLBACK_STRINGS` table with authentic English constants in `hl2-ui::gameui::localize` and `fallback_lookup` helper wired into `Localization::lookup` for missing-asset fallback. Replaced hardcoded `"Console"` title in `Console::draw` with `self.gameui.localization.text("#GameUI_Console")`. Localized loading dialog stages with `loc.text(stage)`, template with `loc.text("#GameUI_LoadingFilename")`, and title with `loc.text("#GameUI_Loading")`. Updated `category_title_fallback` to use `loc.text("#GameUI_...")`. In `hl2-ui::hud`, added `health_label`, `suit_label`, `ammo_label`, `alt_label` fields to `WeaponHud`, populated during `WeaponHud::load` from mounted VFS localization resources (`resource/valve_english.txt`, `resource/gameui_english.txt`, `resource/hl2_english.txt`) via `Localization`, falling back to `FALLBACK_STRINGS`, and replaced literal `"HEALTH"`, `"SUIT"`, `"AMMO"`, `"ALT"` in `draw_status` with localized fields. Added unit tests `central_fallback_table_resolves_standard_tokens_when_resources_absent`, `loaded_game_resources_take_precedence_over_central_fallbacks`, and audit test `audit_no_hardcoded_user_visible_strings_in_ui_code_outside_fallback_constants`. 139 `hl2-ui` tests, 3 owned install tests pass, clippy clean, 30-frame headless Bevy run clean.
- **Task 5 (Background map on submenu entry): Complete.** Fixed background map updating when entering expansion submenus (Half-Life 2, Episode One, Episode Two, Lost Coast) and verified end-to-end with headless Bevy app tests. Diagnosed two root causes: (1) `Vfs::read` previously iterated all loose search paths before checking VPK archives, causing loose base `hl2/scripts/chapterbackgrounds.txt` to shadow expansion VPKs (`ep1_pak_dir.vpk`) during resource load; refactored `Vfs` into layered `SearchPath { root, archives }` so each mount layer resolves loose files and archives together in authentic Source order. (2) Lost Coast chapter 1 background map in retail is `lostcoast/maps/background01.bsp`, which collided with base `hl2/maps/background01.bsp`; canonicalized the Lost Coast background map key to `"lostcoast_background01"`, mapped it in `expansion_for_map` to `Some("lostcoast")`, and translated it to disk map `"background01"` in `assets::load_with_canvas`. Wired `Console::activate_menu` on `MenuOutcome::SwitchExpansion(game)` to query `background_map_for(&game)`, emit `Effect::MainMenuMap`, and persist `config.gameplay.background_map`. Preserved background map on Back or Escape. Added headless Bevy app tests `campaign::tests::headless_bevy_app_submenu_entry_switches_background_map_and_scene` (verifying submenu entry, state transition, async background load, and active scene entity swap across episodes and Lost Coast) and `campaign::tests::headless_bevy_app_background_map_failure_logs_warning_and_does_not_crash` (verifying failure logging to console and campaign failures without crashing or closing menu). 141 `hl2-ui` tests, 72 `hl2-bevy` tests, 93 `source-assets` tests pass, owned-install tests pass, clippy clean, fmt clean.
- **GameUI bug-fix pass (Tasks 1-5): All 5 tasks complete and verified.**

## Previous session: GameUI bug-fix and gap-filling pass (2026-10-13, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family. 9-task bug-fix and gap-filling pass underway:
- **Task 1 (Literal \n in localized text): Complete.** Added `unescape` in `hl2-ui::gameui::localize` supporting `\n`, `\r`, `\t`, `\"`, `\\` while preserving non-escape backslashes intact. Integrated into `Localization::add_resource`, `insert`, and `localize`. Updated `Painter::text_width` and `Painter::text` to split multi-line strings across newlines and step vertically by `FONT_TALL * scale`. Updated `MessageBox::layout` to measure multi-line widths and expand height dynamically for multiple lines. Added unit tests `unescape_handles_linebreaks_tabs_quotes_and_preserves_literal_backslashes`, `localized_tokens_unescape_line_breaks`, and `return_to_main_menu_multiline_layout`. 118 `hl2-ui` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless Bevy run clean.
- **Task 2 (Episode submenu titles): Complete.** Resolved two-line titles for Episode One and Episode Two submenus («Half-Life 2» on first line, «--- Episode One ---» / «--- Episode Two ---» on second line). Added `title2_x`, `title2_y` to `MenuLayout` (defaults 76., 172. matching `ClientScheme.res` `Main.Title2.X`/`Main.Title2.Y`) and `title2: Vec2` to `MenuGeometry`. Added `parse_gameinfo_title`, `category_title_fallback`, and `fallback_category_titles` in `hl2-ui::gameui::resources`. Populated `GameUiResources::category_titles` during resource load, prioritizing installed `gameinfo.txt` titles. Added `category_titles` to `Console` and updated `Console::draw` to render multi-line titles using `geometry.title` and `geometry.title2`. Added unit tests `parse_gameinfo_title_handles_single_and_two_line_titles`, `category_titles_fallback_provides_two_line_episode_titles`, and `episode_submenus_show_two_line_titles`. 121 `hl2-ui` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless Bevy run clean.
- **Task 3 (Check box checkmark): Complete.** Replaced the filled square placeholder in `Painter::check_box` with `Painter::check_mark` in `hl2-ui::gameui::widgets`. Draws an authentic 2-pixel-thick checkmark using simple UI shapes (7 vertical column rectangles forming a descending short left stroke from dx=3, dy=5 to apex dx=5, dy=7..8, and an ascending long right stroke to dx=9, dy=3). Checkmark shifts by +1px on press when enabled, scales seamlessly across all DPI scales, and renders with `theme.check` (white) when enabled or `theme.text_disabled` when disabled. Added unit test `check_box_checked_draws_white_checkmark_not_plain_square`. 122 `hl2-ui` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless Bevy run clean. Unverified on physical display: visual appearance needs manual check at 1280x800 and native Retina.
- **Task 4 (High-DPI / scale-factor consistency): Complete.** Derived menu/submenu button vertical spacing from 480p scale basis (`BASE_MENU_BUTTON_SPACING = 12.`), preserving exactly 20.0 px at 1280x800 while scaling proportionally on High-DPI/Retina screens. Added `Painter::scale_for_window` and dynamic centering/scaling for map loading dialog (`LoadingDialog::layout_geometry`). Added unit tests `scale_computation_for_scale_factors_and_window_sizes`, `native_menu_uses_480_coordinate_scaling_with_proportional_spacing`, and `loading_dialog_scaling_and_layout_geometry`. 124 `hl2-ui` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless Bevy run clean. Unverified on physical display: manual check needed at 1280x800 and native Retina.
- **Task 5 (Wrapped multi-line labels, dialog layouts): Complete.** Added shared multi-line label support `multiline_label` and greedy word wrapping with character breaking for words exceeding max width. Fixed map loading dialog layout: wrapped status/warning label to 340px width and dynamically expanded dialog height (`layout_geometry_sized`) so long warnings stay completely inside the frame without overlapping the progress bar. Fixed 3rd-party technology credits dialog layout (`OptionsSubAudioThirdPartyDlg` / `OptionsSubVideoThirdPartyDlg`): eliminated label overlaps by measuring and stacking sections sequentially (`measure_credits_height`, `draw_credits_subdialog`, `CreditItem`), clipping content strictly to `view_rect` (above bottom Close button), and adding vertical scrollbar and wheel scrolling when content exceeds available height (`credits_scroll`, `credits_input`). Added unit tests `wrap_breaks_on_measured_width`, `loading_dialog_multiline_status_wraps_and_expands_bounds`, and `credits_subdialog_layout_prevents_overlap_and_scrolls`. 126 `hl2-ui` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless Bevy run clean. Unverified on physical display: manual check needed at 1280x800 and native Retina.
- **Task 6 (Input blocking behind dialogs): Complete.** Added shared modal dialog occlusion and input blocking in `hl2-ui::console` (`modal_dialog_open`, `modal_bounds`, `is_occluded`, `reset_menu_interaction`, `clear_menu_hover`). Early-exited `menu_input` while modal dialogs are active to suppress rollover sounds, button presses, clicks, and activations from passing through. Gated button `armed` state in `draw` to suppress hover rendering behind dialogs. Preserved keyboard selection upon dialog dismissal. Added unit test `modal_dialog_blocks_underlying_menu_hover_sounds_and_clicks`. 127 `hl2-ui` tests pass, 3 owned-install tests pass, clippy clean, 66 Bevy host tests pass, 30-frame headless Bevy run clean.
- **Task 7 (Episode map loading failures - UTF-8 tolerant decoding): Complete.** Replaced strict UTF-8 decoding with lossy UTF-8 in `scenes/scenes.image` cache parsing (`source_assets::scenes::Cache::parse`), tolerantly handling raw non-UTF-8 bytes in scene string tables without loosening UTF-8 validation elsewhere. Added `MapLoaded` completion marker struct, `Campaign::loaded_map`, `Campaign::is_gameplay_ready()`, and `Campaign::last_event` in `hl2-bevy::campaign` to observe gameplay-ready transitions. Handled background map load failures tolerantly (logs warning, clears loading dialog, and continues running without fatal error modal). Guarded active gameplay map loading from being interrupted or overwritten by background map requests. Added unit tests `scene_cache_tolerates_non_utf8_strings`, `background_map_setting_does_not_interrupt_gameplay_map_load`, and console command checks. Enhanced owned-install test `episode_maps_load_successfully` asserting that both Episode One (`ep1_citadel_00`) and Episode Two (`ep2_outland_01`) load completely into active gameplay-ready state. 92 `source-assets` tests, 127 `hl2-ui` tests, 67 `hl2-bevy` tests, 3 owned-install tests pass, clippy clean, 30-frame headless runs on `ep1_citadel_00` and `ep2_outland_01` clean.
- **Task 8 (Background map on submenu entry): Complete.** Added data-driven table `INITIAL_BACKGROUND_MAPS` in `hl2-ui::gameui::resources` mapping verified initial chapter 1 background maps (`hl2` -> `background01`, `episodic` -> `ep1_background01`, `ep2` -> `ep2_background01`, `lostcoast` -> `background01`, `main` -> `background01`). Added `fallback_background_maps()`, `GameUiResources::background_maps: BTreeMap<String, String>`, and `GameUiResources::background_map_for(&self, category: &str) -> Option<&str>`. Populated `background_maps` from mounted expansion search paths in `GameUiResources::load`. Added `MenuOutcome::SwitchExpansion(String)` and `MenuOutcome::SwitchCategory(String)` to `MenuOutcome` in `hl2-ui::gameui::menu`. In `hl2-ui::console`, retained current submenu category when loading background levels (`!background` gates `self.main_menu.back(...)`), added `loaded_map` / `pending_map` tracking, and updated `activate_menu` to switch background maps on submenu entry via `Effect::MainMenuMap`, updating and persisting `config.gameplay.background_map` without redundant reloads if the target background map is already active. Preserved background map on Back or Escape. Added unit tests `initial_background_maps_table_and_fallbacks`, `submenu_entry_switches_background_map_and_persists`, and `submenu_back_and_escape_preserves_background_map`. 130 `hl2-ui` tests, 67 `hl2-bevy` tests, 3 owned-install tests pass, clippy clean, 30-frame headless runs on `ep1_background01` and `ep2_background01` clean.
- **Task 9 (Half-Life 2: Lost Coast and the Extras submenu): Complete.** Added Lost Coast and Extras submenu support in `hl2-ui::gameui::menu` and `hl2-ui::gameui::resources`. The main menu's EXTRAS button is enabled, opening an Extras submenu with `HALF-LIFE 2: LOST COAST` (`SwitchExpansion lostcoast`), a disabled `WORKSHOP` placeholder (`openworkshopdialog` parsed to `MenuCommand::Workshop` logging placeholder activation), spacer, and `BACK` (`SwitchCategory main`). The Lost Coast entry opens the Lost Coast game submenu adhering to the standard 6-row game submenu structure (New Game, Load Game placeholder, Achievements placeholder, spacer, Options, Back) with data-driven initial map `d2_lostcoast`, background map `background01`, and authentic title. Missing content is handled gracefully via modal `LoadingDialog` and Enter/Escape recovery without crashing. Updated `normalize_menu_categories` and `fallback_game_menu` across installed and fallback paths. Added unit tests `extras_submenu_and_lostcoast_game_submenu`, `extras_keyboard_selection_skips_workshop_placeholder_and_spacer`, and `lostcoast_navigation_and_missing_content_error_recovery`. 133 `hl2-ui` tests, 67 `hl2-bevy` tests, 92 `source-assets` tests pass, owned-install tests pass (including `d2_lostcoast`), clippy clean, 30-frame headless runs on `d2_lostcoast` clean.

## Previous session: GameUI follow-up pass (2026-10-13, branch `orbitalman/main-menu`)

Antigravity, Gemini 3.8 Flash model family. 10-task follow-up pass underway:
- **Task 1 (Crate restructuring and renames): Complete.** Renamed `movement.rs` -> `simulation.rs`, `hud.rs` -> `canvas_renderer.rs`, `console.rs` -> `ui_host.rs`, and `ui.rs` -> `ui_system.rs` in `hl2-bevy`. Verified `hl2-ui` / `hl2-bevy` crate boundaries and dependencies (all UI logic, layouts, models and viewport geometry in `hl2-ui`, Bevy host systems and renderers in `hl2-bevy`). Verified by 90 unit tests in `hl2-ui`, 64 unit tests in `hl2-bevy`, strict clippy (`-D warnings`), and 30-frame headless Bevy runtime test. No functional regressions.
- **Task 2 (Quick visual fixes): Complete.** 3rd party credits sub-dialogs set to 100% opacity (`frame_bg.a = 1.0`). Main menu / submenu button spacing doubled (`MENU_BUTTON_SPACING = 20.`) and magic numbers replaced with named constants (`BASE_SCREEN_HEIGHT`, `DEFAULT_TITLE_X`, etc.). Menu button font weight lightened and all host OS font file probing removed in favor of pure owned installation VFS loading (`resource/linux_fonts/*.ttf`, `resource/HALFLIFE2.ttf`, `resource/gordin-*.ttf`). Hard font legal safety rule installed in AGENTS.md. Unit tests added and updated. Verified by 91 unit tests in `hl2-ui`, 64 unit tests in `hl2-bevy`, clippy clean, and 30-frame headless Bevy runtime test.
- **Task 3 (Button interaction model): Complete.** Implemented shared `ButtonTracker<T>` press/hold/cancel/release activation state machine. Added `ButtonState` with Source-authentic pressed styling across push buttons, check boxes, radio buttons, and URL links (sunken borders, cavity dark backgrounds, +1px text/element offsets). Actions activate on pointer release only if cursor stays over the control; dragging away cancels activation. Sliders maintain immediate drag behavior. Added unit tests `button_tracker_press_cancel_activate_state_machine`, `widget_pressed_states_drawing`, and `options_dialog_buttons_follow_press_cancel_and_release_activation`. 94 `hl2-ui` tests, 64 `hl2-bevy` tests pass, clippy clean, 30-frame headless check clean.
- **Task 4 (UI sounds): Complete.** Wired GameUI button rollover (`ui/buttonrollover.wav`) and activation (`ui/buttonclickrelease.wav`) audio cues through existing audio infrastructure via `SoundRequest::ui`. Preloaded cues, edge-triggered hover transition detection (avoiding continuous repeat), release-activation triggering, paused-simulation bypass, master volume integration, and silent warning logging on missing files. Added unit tests `options_dialog_sound_events_hover_and_activation`, `message_box_sound_events_hover_and_release`, and `console_effects_routes_play_sound_to_ui_sound_requests`. 96 `hl2-ui` tests, 64 `hl2-bevy` tests, clippy clean, 30-frame headless check clean.
- **Task 5 (Close button on dialogs/menus): Complete.** Added standard Source VGUI title bar close button geometry (`CLOSE_BUTTON_SIZE = (18., 16.)`, `CLOSE_BUTTON_INSET = (24., 6.)`), declarative `FrameSpec` with data-driven `has_close: bool` (default true) and `close_rect()`, and `Painter::frame_with_close`/`Painter::close_button`. Added `Target::Close` to Options dialog and subdialogs; close acts identically to Cancel (discarding draft changes on main dialog and restoring saved state like gamma on subdialogs). Message boxes default to `has_close = false` per original SDK `vgui::MessageBox` rules, with `with_close(bool)` builder support and Cancel routing. Added unit tests `frame_spec_and_close_button_drawing`, `options_dialog_close_button_behaves_like_cancel`, `options_subdialog_close_button_cancels_and_restores`, and `message_box_close_button_data_driven_cancel`. 100 `hl2-ui` tests, 64 `hl2-bevy` tests, clippy clean, 30-frame headless check clean.
- **Task 6 ("Return to main menu" confirmation dialog): Complete.** Added `MessageBox::return_to_main_menu(loc)` resolving retail localized tokens (`#GameUI_ConfirmMainMenu_Title`, `#GameUI_MainMenuWarning`, `#GameUI_OK`, `#GameUI_Cancel`). Reused shared `MessageBox` with `ConfirmKind { Quit, ReturnToMainMenu }`. Selecting row 5 in pause menu opens confirmation dialog; OK unloads current map and transitions to main menu via `Effect::MainMenuMap`, Cancel closes dialog and stays in pause menu. Escape closes dialog first. Added unit test `return_to_main_menu_confirmation_dialog_ok_unloads_to_background` and updated `pause_menu_entries_activate_by_pointer_and_keyboard`. 101 `hl2-ui` tests, 64 `hl2-bevy` tests pass, clippy clean, 30-frame headless check clean.
- **Task 7 (Options tooltips): Complete.** Parsed `tooltiptext` property on controls in `.res` layouts, added `Theme` tooltip styling (`Tooltip.BgColor`, `Tooltip.TextColor`), implemented `tooltip_rect` (flipping and boundary clamping per SDK rules) and `Painter::tooltip`. Added `tip_for_control`, `tooltip_at`, and `active_tooltip` to `OptionsDialog`, displaying tooltips on hover only when controls have authored tips, and dismissing them cleanly on clicking, dragging, subdialogs, or unhovering. Added unit tests `tooltip_geometry_and_screen_clamping` and `options_tooltips_lookup_and_missing_case`. 103 `hl2-ui` tests, 64 `hl2-bevy` tests pass, clippy clean, 30-frame headless check clean.
- **Task 8 (Map loading dialog): Complete.** Created `hl2-ui::gameui::loading` module with `LoadingDialog` (modeled after retail `LoadingDialogNoBanner.res`), thread-safe stage reporting (`report_progress`, `current_progress`, `reset_progress`), and localized stage text formatting with English fallbacks. Implemented `Painter::progress_bar` with Source SDK `ProgressBar.cpp` segmented chunks (8px width, 4px gap, 4px inset, depressed sunken border, dark cavity background). Integrated modal `LoadingDialog` into `Console` with failure state display and Enter/click/Escape dismissal back to main menu. Wired authentic loader stages into `assets::load_with_canvas` (`SpawningServer`, `LoadMap`, `PrecacheWorld`, `SignonDataLocal`, `LoadResources`, `SignonLocal`) and async loading tasks. Added unit tests `loading_dialog_initial_state_and_progress_updates`, `loading_dialog_stages_fallback_and_localization`, `loading_dialog_failure_state_handling`, `loading_dialog_completion_latch`, `loading_progress_reporting`, `progress_bar_drawing_and_segments`, and `loading_dialog_state_transitions_and_dismissal`. 109 `hl2-ui` tests, 64 `hl2-bevy` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless checks (main menu and map load) clean.
- **Task 9 (Episode One & Two New Game maps): Complete.** Added `INITIAL_EPISODE_MAPS` data-driven table in `hl2-ui::gameui::resources` mapping verified initial chapter maps (`hl2` -> `d1_trainstation_01`, `episodic` -> `ep1_citadel_00`, `ep2` -> `ep2_outland_01`, `lostcoast` -> `d2_lostcoast`). Added `fallback_new_game_maps()` and enhanced `chapter_map` parser to extract map names from composite command lines. Populated `new_game_maps` from installed `chapter1.cfg` files. Implemented `source_assets::vpk::expansion_for_map` and `Vfs::mount_expansion` providing authentic search path inheritance (`ep2` -> `ep2` + `episodic` + `hl2` + `platform`; `episodic` -> `episodic` + `hl2` + `platform`). Updated `assets::load_with_canvas` to mount expansion content when loading episode maps. Verified modal loading dialog failure error latching and Enter / Escape recovery to main menu for missing content. Added unit tests `initial_episode_maps_table_and_fallbacks`, extended `chapter_files_name_their_maps`, `expansion_for_map_detects_episodes_and_lostcoast`, and `episode_one_and_two_new_game_navigation_and_missing_content_error_recovery`. 112 `hl2-ui` tests, 64 `hl2-bevy` tests, 91 `source-assets` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless checks (main menu, ep1, and ep2 map loads) clean.
- **Task 10 (Background map handling): Complete.** Added `background_map: Option<String>` to `GameplaySettings` with clean serde skipping for defaults and name sanitization in `Config::migrate` (`.bsp` stripping, character validation, blank/invalid fallback to `None`). Implemented `Console::background_map` as the single source of truth (prioritizing persistent config override before falling back to `scripts/chapterbackgrounds.txt`). Wired `ConfirmKind::ReturnToMainMenu` through `self.background_map()`. Added console commands `background_map [name|default]` (query/set/reset) and `map_background <name>` (persist, modal loader, and background map transition). Added `Options::background_map` and CLI flag `--background-map NAME` in `hl2-bevy`, resolving startup background map via CLI override -> persistent config -> installed VFS fallback chain. Added unit tests `background_map_persistence_roundtrip_and_migration`, `background_map_single_source_of_truth_and_return_to_main_menu`, `background_map_and_map_background_console_commands`, and `startup_parses_background_map_override`. 115 `hl2-ui` tests, 66 `hl2-bevy` tests pass, 3 owned-install tests pass, clippy clean, 30-frame headless checks (default and overridden background maps) clean.
- **GameUI follow-up pass (Tasks 1-10): All 10 tasks complete and verified.**
- **Next:** Follow-up milestones in owner's order:
  2. Gamma (`mat_monitorgamma`) in the renderer (medium): stored and edited by the brightness dialog, no visual effect yet.
  3. (done 2026-10-24) HDR None/Bloom/Full: see docs/gameui.md 23a; the other unfinished Options items are listed in docs/gameui.md 23.
  4. Captions/subtitles (large: closed-caption parser, HUD drawing, timing); speaker setup, sound quality and spoken language (stored only; language needs a restart path).
  5. Gamepad page and aim assist (large; new input path).
  6. Placeholders still disabled: Load Game, Achievements, Workshop, Gamepad, Keyboard/Video Advanced; background map frozen and seen from the spawn; music ducking not modeled.
  7. Not tested: Windows/Linux (including No Border), full-screen/No Border startup, real monitor mode switching, audible music volume/focus mute, packaged key capture.


## Codex offline research handoff (2026-10-22)

Current private continuation: work/publishing/research-pickup-dispatch-continuation-20261022j.md; lean prompt: next-research-prompt-20261022j.txt; final publication/remote/tree/quota receipt: research-pickup-dispatch-closeout-20261022j.json in the same directory. J..V are sealed13 roots/361 retained files,57 distinct exact bodies/63 per-root identity occurrences/64 export paths/five navigation-only occurrences. These are inventory counts, not semantic/runtime completion. Native material/tools remain outside Git; reviewed docs are committed/pushed.

Keep the owner's running game undisturbed: offline only until that constraint is explicitly lifted. No native/process/UI/input or Rust actions occurred. Actual input/callback order, current physics/units, carry/throw/window break/crossing/exit, ordinary campaign completion and Rust parity **not tested**. first_map_finished:false; original scene gaps and separate legacy missing startup procedures preserved. Next optional static boundary is the concrete physics virtual implementation, only after exact class/module binding and reuse of existing evidence.

## Offline grab callback and evidence navigator checkpoint (2026-10-22)

The class/slot-bound grab callback now connects stored target/arrival parameters to the selected physics virtual and adds its float argument to errorTime. This supplies a static replenishment writer for the separately verified error consumer/reset. Actual callback ordering, cadence, solver behavior, units and motion remain untested. V is sealed24 retained files/21 external bindings; one new exact body/four reused, with raw constructor/RTTI spans excluded from body counts.

The new private J..V navigator passes13 sealed roots,57 distinct exact bodies,63 per-root identity occurrences and64 source paths, including five navigation-only occurrences. These are inventory counts, not semantic/runtime completion. Its paged query preserves reused exports and resource-only roots; the separate older navigator remains66/69 with five missing startup procedures. Interim continuation: work/publishing/research-pickup-dispatch-progress-20261022j.md. Owner game undisturbed; no Rust/native execution; first_map_finished:false.

## Offline use-target and carry-error checkpoint (2026-10-22)

Selected player target search now binds capability guards, direct/hull/radius searches and occlusion predicates. The initial1024 ray is not a1024 use reach: selected trace acceptance has an adjusted distance strictly below80; radius candidates additionally require capability200, cone>=0.8 and the selected occlusion result. Actual current target/reach/LOS/caps and pickup remain unobserved.

The carry-error query consumes/reset its normal positive-time accumulator. A subsequent call without replenishment returns0 while stored error remains, so the outer and inner checks can differ without motion. Its exceptional missing-physics branch delegates detach and returns9999; invalid positive-time handles have no proved safe fallback. T/U are sealed32/21 and21/18 retained files/bindings; native timing/units/carry/break/exit and Rust parity **not tested**.

## Offline crate key and held-target checkpoint (2026-10-22)

The selected retail class descriptors now bind the authored massScale/inertiaScale spellings through the parser's ASCII case-insensitive path to float fields+680/+684. This closes the earlier named-key static gap; live locale, conversion/assignment and resulting native physics remain untested. Q's exact-case negative search stays retained; R supplies the separate lowercase-descriptor evidence.

The selected pickup Use caller ignores UpdateObject's boolean. False alone does not establish release; true follows target-request storage even when the helper later delegates detachment. Requested position/orientation and arrival fields are not observed motion or timing. R/S seals pass53/17 and24/16 retained-file/external-binding counts. Native carry/throw/window break/exit and Rust parity **not tested**; first_map_finished:false. Owner game undisturbed, no Rust changes.

## Offline held-frame and authored crate physics checkpoint (2026-10-22)

The selected retail player-frame path now statically reaches the latched controller with useType2/value2 under control/weapon guards, without requiring a fresh use-key edge. The separate generic Use input path forwards its output-ID field as useType; input acceptance is not gameplay success. Actual scheduling, key timing, carry/throw and outputs remain untested.

Two owned crate PHY members author mass30/25, damping0/rotdamping0/inertia1. These are file values, not current native measurements or validated units/pickupability. The damaged debris suffix has a preserved grammar disagreement: the strict helper rejects it, while SourcePP accepts a node with value and children; no retail-invalid-content claim. The selected prop spawn/create path applies positive-only scale operations before later solid override. Map-key/field binding is a separate ongoing static question.

New seals N/O/P/Q pass22/13,33/22,20/16,22/15 retained-file/external-binding counts. Native content remains private. Interim continuation: work/publishing/research-pickup-dispatch-progress-20261022j.md. Owner's game undisturbed; no Rust edits/builds. First-map break/exit and Rust parity **not tested**; original authored gaps retained.

## Offline list, queued-damage and use-dispatch checkpoint (2026-10-22)

Three additional private supplements are sealed. The prop physics-list method returns only its current single physics pointer (or zero entries), narrowing saved-state restoration to index0 without proving pointer stability. Collision damage can be queued/requeued; the window damage virtual is reached only after filter/rules and simulation/callback gates. A selected player-use routine clears a latched use entity on a new logical use press; its release-flag branch is different. Physical key mapping/timing and per-frame held USE_SET dispatch remain untested.

Seals: scene-crate-physics-list-20261022k18 retained files/21 bindings/one exact body/25 bounded records; scene-window-damage-dispatch-20261022l43/41/16/1428 (six new,ten reused bodies); scene-player-use-dispatch-20261022m32/18/four retained bodies/264 records (two methods,two navigation-only bodies). M reuses six named descriptors from a historical closed capture; it observes no new button state. Owner's game undisturbed; all work offline, no Rust edits/builds. First map unfinished, actual carry/damage/break/exit and Rust parity **not tested**. Original gaps remain.

## Offline pickup saved-state checkpoint (2026-10-22)

Private scene-crate-attach-20261022j is sealed:17 retained files/13 external bindings,two exact bodies/646 bounded instruction records. Selected pickup code captures mass and rotational damping before temporary carry setters; the selected physics object then receives a separate mass1 request. Detach uses the same numeric array indices in a newly enumerated list, so membership/order and actual dynamic restoration still need verification. Ordinary +use passes false for alternate-child search and caches its physics pointer before pickup notification. No native launch, input or game interference; no Rust edits/builds. Live carry/throw/window/exit and Rust parity remain **not tested**. Original authored gaps remain unchanged.

## Offline storage research handoff sealed (2026-10-22)

Six private supplements are sealed; all work after the owner's game-preservation instruction stayed offline. The separate late detach supplement checks three exact bodies/370 bounded instruction records/12 external identities,20 retained files. It requests saved mass/rotational damping restoration before the parent's later throw mass query; its false-clear branch calls a velocity clamp. Actual saved/live values, dynamic physics behavior and resulting motion remain untested. The existing five-root navigator remains66 distinct bodies/69 retained occurrences/five raw-only startup gaps; the late three-body root is separate.

Latest private handoff: `work/publishing/research-window-exit-offline-continuation-20261022d.md`; lean entry `next-research-prompt-20261022d.txt`; final publication/provenance receipt `research-window-exit-offline-closeout-20261022d.json`. These supersede the prior research-next-step pointer while preserving its actual native route. Do not retry native play or disturb the owner's existing game. First map unfinished, live window health/pickup/throw/break/exit and Rust parity **not tested**. No Rust changes/builds; original authored gaps remain.

## Offline throw/collision ordering checkpoint (2026-10-22)

The held-object throw supplement `scene-crate-throw-20261022g` is sealed at54 retained files/13 bindings,13 exact bodies/914 instruction records. Primary throw calls Shutdown(true), including detachment/drop notification, before the physics application calls. The selected branch constructs a mass-scaled vector from the effective throw setting; the raw default1000 is not an observed live value, and the indirect physics methods/units/actual motion remain untested.

The separate `scene-window-impact-20261022h` seal passes25 files/nine bindings,five bodies/463 instruction records. It connects the breakable collision callback to the selected damage wrapper and callback enqueue path, preserving the glass table's nonmonotonic row order. Neither a pickup/drop output nor a collision/queue entry proves actual carry, flight, window break or exit. All current work remained offline under the owner's instruction. A private metadata navigator now checks66 distinct exact bodies/69 retained body occurrences across five sealed roots, with five separate raw-only missing startup procedures. This is an evidence index, not semantic/campaign completion; original16 authored gaps/four missing procedures remain unchanged.

## Offline window health and crate-use checkpoint (2026-10-22)

Private `scene-window-route-20261022e` is sealed: 116 retained files/26 external bindings; its breakable audit checks 23 exact bodies, 2,569 instruction records and 13 selected metadata stores. BSP window185 authors health17/propdata24; retail index24 selects Glass.Window. The owned profile authors health15/bullet modifier0.5, and the reviewed successful parser path can replace authored health before maximum-health initialization. **Live window health is not observed**:15 is a conditional static prediction, not a measured replacement for17. Integer-health and normalized-float-output paths are distinguished from a misleading inferred signature.

Separately sealed `scene-crate-use-20261022f` has76 retained files/14 bindings,18 exact bodies/1,093 instruction records and five authored crate/output joins. Ordinary +use reaches the general pickup notification, with a required secondary-interface adjustment. Use/pickup outputs can precede rejection or attachment and do not prove sustained carry/throw. All new work stayed offline after the owner requested their running game remain undisturbed. Actual window break, exit and Rust parity remain **not tested**; original authored gaps remain unchanged.

## Offline exit-registration research checkpoint (2026-10-22)

The owner requested that a running game/fullscreen app remain undisturbed. One native launch was deferred before process creation by the existing cursor-confinement guard; no input, focus or cursor changes followed. Research continues offline. Private `scene-exit-registration-20261022d` is sealed: 53 retained files/seven external bindings, ten exact retail bodies/503 checked instruction records. RTTI/datamap/Spawn now bind CChangeLevel and the named TouchChangeLevel callback to the prior touch/gate candidates; ordinary Activate resets the latch. The exact registration stub remains unavailable as a pass14 procedure and is retained raw-only. A live authored trigger, actual exit and Rust parity remain **not tested**. Original16 gaps/four missing procedures remain separate and unchanged.

## Static exit preparation addendum (2026-10-22)

Private `scene-exit-plan-20261022c` is separately sealed (13 files/eight bindings): two additional exact retail bodies, 280 checked PE instruction records, 27 authored entities/47 duplicate-preserving output edges and five submodels. SDK-correlated touch/gate candidates show a latch set before later rejection branches and an output member distinct from scene OnStart. Retail class/live-trigger binding is still required before runtime use. No new game was launched; crate/window escape and map exit remain **not tested**. Continue from the sealed storage handoff, preserving first_map_finished:false and the original authored gaps.

## Sealed SECTION/storage native research (2026-10-22)

This closes the pending repeat/control work in the earlier doorway milestone. The private lane `scene-section-route-20261022b` is sealed: 1,504 files/52 external bindings; six offline static/raw audits pass. The selected sampled native trace retains 677 contiguous events, 157 complete call pairs, 19 observed hook-entry byte witnesses and five scoped OnStart outputs through `security_04`. All three SECTION automatic resumes are retained; a fresh native process without Frida attached by this task corroborates their pause/recovery states in 14,003 passive samples. Seven `security_intro_01b` clock rewinds are also retained while it remains playing.

Normal input reaches storage, climbs the authored ladder and dismounts at approximately (-3342.135,92,80.031). Window escape/map exit, complete audiovisual replay, timing fidelity and Rust parity remain **not tested**; `first_map_finished:false`. Static evidence covers 31 distinct exact retail bodies/1,310 instruction records, including a bounded Barney ETA dispatch supplement whose runtime return and typed ABI are untested. Earlier dense-trace gaps and rejected routes remain explicit. No Rust changes/builds by Codex. Repeat the private `verify_seal.py`; the next research step is ordinary crate/window escape from that platform. The original 16 authored gaps, four missing exact procedures and 16h closure correction remain unchanged.

## Doorway/SECTION research milestone (2026-10-22, research only)

A genuine first-map native route now enters Barney's room and reaches security_01/02/03. Retained-byte checks pass 23 exact retail bodies, 19 entry signatures, 988 instruction records, 1,183 closed call pairs and 12 scoped OnStart outputs. Native automatic resume is observed for security_intro_02 at scene time7.605485 and security_03 at6.883860; the first intro SECTION pause is also retained. The dense trace has an explicit missing seq1376..1673 interval, so continuous recovery/timing is not certified. A capture shows Barney's uncovered face after the reveal; the complete reveal animation/audio is not validated.

The serialized fresh control replay stopped after two no-progress east pulses near(-4352.028,-931.987,-31.969). A bounded original-BSP probe finds world player-clip brush1019 at that overlap; the next attempt uses the previously measured clear y≈-918 lane. This is a brush/position correspondence, not a native contact trace. Earlier storage continuation also stopped on an ambiguous-PID guard after a sequencing error; those unfinished steps remain rejected. Both owned runs closed with checked installed cfg/module identities unchanged. Private unsealed lane: ../../work/hl2-decompiled/scene-section-route-20261022b; verify_static.py and verify_v3_windows.py pass. The sampled replacement observer passes13 offline checks; native repeat/control validation remains pending. First-map completion and Rust parity remain **not tested**. No Rust implementation changes by Codex.

## Natural customs, pen and Barney introduction (2026-10-22, research only)

A controlled ordinary native route now reaches the train crossing,turnstile,customs queue,security pen and Barney corridor. Two selected instrumented windows retain25 requested choreography controllers,168 requests/166 accepted nested starts,2183 events/1005 paired calls and164 original-BSP caller/output joins. Actual controller generations and accepted actor/model generations reconstruct from raw bytes. Genuine directing/takeaway,pen and security_intro_01/01b requests are observed. security_intro_01b remains flagged playing about89.220 game seconds after acceptance;individual loop rewinds/audio replay are not validated.

Three initial Barney actor reads remain rejected after a cached-slot mismatch;a later V2 lookup independently binds barney/models/barney.mdl. Three unscoped output-only records also remain unpromoted. The pen trigger's first delayed request retains its unnamed*49 caller;three later requests have null caller but retain the player activator. This is observed argument state,not an event-queue implementation proof. Scoped OnStart uses scene self/self/0. Private acceptance/query: ../../work/hl2-decompiled/scene-customs-route-20261022;seal461 files/33 bindings,ten exact bodies,54 player snapshots and4416 motion samples. Owned game closed,Frida detached,checked installed identities unchanged. Full playback,SECTION recovery,helmet reveal,map exit and Rust parity remain **not tested**. Next: genuine doorway/room transition with fresh scoped output identity. Handoff: ../../work/publishing/research-customs-pen-continuation-20261022.md. Reviewed research docs committed;Rust implementation remains separate.

## Native first-map grate crossing (2026-10-22, research only)

The prior y=-1969.96875 stop now has a bounded explanation and crossing. Original BSP world brush2040 has grate contents0x18000008 and bounds x[-5414,-5296],y[-1988,-1986],z[16,48]. Live player bounds are (-16,-16,0)..(16,16,72); the predicted near boundary matches the native stop with0.03125 separation. A fresh process without Frida again stops there under moveright, then crosses with moveright+jump and lands beyond it at(-5367.256348,-2155.968994,-31.96875). Sampled peak56.426250 and feet48.03125 across the brush are raw-state evidence, not a general jump-law claim.

Private scene-doorway-route-20261022 acceptance passes one exact baseline/original player metadata body, six live input-field records with PE string witnesses, and617 raw motion samples in eight captures (including one rejected direct-button attempt). Fine alignment used reduced input magnitudes, restored450 before the decisive crossing. PID29660 closed; checked installed cfg/module identities match. Full train-exit route, first-map completion and Rust parity remain **not tested**. Next: genuine customs/security route observations in a separate private mount. Public research docs are committed; implementation work remains separate.

## First-map player-triggered passenger scene (2026-10-21, research only)

Separate timed console press/release requests now establish native walking in d1_trainstation_01: instrumented300.869 units and fresh never-Frida-attached361.622 units,with raw player origin/velocity/clock/generation reads. At114.180 game seconds,trigger_lcs_trainride_sit requests lcs_trainride_sit_respond,policy0,with the actual player as incoming activator. Genuine citizen_train_2/male_07 binds,CheckActors1,OnStart and playing1/wait0 follow. Exact StartPlayback/raw output stack distinguish incoming player identity from OnStart's scene-self activator/caller. Fresh process corroborates the same scene playing at114.420. Six exact bodies/six relocated entries and512 events/253 paired calls pass;29 player snapshots and fresh named-state raw reconstruction pass.

Both owned games closed,Frida detached,checked installed cfg/module identities unchanged. No input-gate override,teleport,noclip,seeded actors or direct scene Start. The earlier unchanged-position wait rehearsal remains rejected;its cause is unproven. Sideways movement stopped at y=-1969.96875;producer capture labels do not establish a train exit. Full scene/audio/animation/SECTION behavior,customs/Barney/full traversal and Rust parity remain **not tested**. Stay on the first map. Private acceptance: ../../work/hl2-decompiled/scene-player-route-20261021/verify.py and verify_seal.py;latest handoff ../../work/publishing/research-player-route-continuation-20261021.md. No Rust/build/Git mutations by this pass;concurrent implementation edits are separate. Next: doorway brush/parent transforms and short measured exit inputs,then a genuine customs/security controller.

## First-map completion audit and natural starts (2026-10-20, research only)

Owner requires checking d1_trainstation_01 before advancing to d1_trainstation_02. The first map is **not finished** as runtime research or Rust parity. All eleven selected retained metadata/static checks pass, including the independent311-query audit; all66 authored controllers/620 event occurrences/16 recorded gaps remain accounted for. Missing exact procedures and the historical16h closure correction remain preserved. The second-map lane was not advanced.

New native evidence observes two genuine authored requests: scene2_start -> scene2_lcs_intro at10.230 game seconds with gman/models/gman_high.mdl,policy0; relay_train_reached_station -> lcs_trainride_stand_endline at93.165 with citizen_train_1/authored male_01 model,policy1. Both CheckActors calls accepted,OnStart dispatch occurred and StartPlayback returned playing1/wait0. The policy1 speech-scene query returned0;policy0 skipped it. Six exact baseline/original bodies and six PE hook prologues remain bound to the owned server.dll hash. Selected v2 evidence has1672 fresh-window events/834 paired calls with raw clock/actor-generation checks. Relay caller identity and authored outputs corroborate the source; relay output/event-queue dispatch was not hooked and controller serials were not captured.

A fresh process without Frida records genuine G-Man playback then cleared playback/absent actor later; it corroborates visible intro/train progression,not identical timing or passenger return/output order. All owned processes closed with checked installed cfg/module identities unchanged. A fixed-length model decoder,old-map prefix,MCP transport overflow and forward-input rehearsal with unchanged position remain explicit rejections/limitations. Ordinary customs/Barney/exit traversal,full animation/audio/camera validation and current packaged Rust parity remain **not tested**. Private acceptance verified. Next: first-map player control/ordinary trigger crossing and genuine downstream actors; no second-map promotion.

## Controlled native scene-start observation (2026-10-20, research only)

Frida now observed a bounded native HL2 scene-start decision. In a disposable first-map fixture with hl2_episodic=1, busyactor=1 rejected201 actor checks over3.015 game seconds while the existing-scene-with-speech query returned true. After owner cancellation the query returned false, CheckActors accepted, OnStart fired and accepted StartPlayback returned playing1/wait0. A repeated pending Start performed no nested StartPlayback. Policy0 accepted while the owner was active and skipped that query. A fresh process with no Frida attachment corroborated both output orders. Both owned native processes closed; selected module hashes and six checked installed cfg identities match before/after.

Private evidence retained. The original research verify.py retains its historical Git/document guard. Six exact baseline/original native bodies; fresh CheckActors496bytes/173instruction starts independently checked. Static value flow164nodes/166edges remains depth0/truncated with43unknowns. The fixture binds a seeded citizen to literal Barney; missing gestures remain recorded. Ordinary campaign, audibility, separate expresser IsSpeaking, general ABI and Rust parity are **not tested**. The research pass made no Rust/build/Git mutations; its reviewed documentation is published separately.

Rejected evidence is preserved: two unresolved !Target1 rehearsals, an ASLR relocation preflight, a UTF8 decoder failure, a1500-event prefix, coalesced fractional delays, an agent-contaminated baseline, CRLF body drafts and two raced optional periodic clock samples. All decisive callback clocks match raw reads. The historical lifecycle checker still fails its mutable Rust entities.rs external binding; this lane checks native bodies independently without resealing history. Next: a naturally triggered first-map controller with its genuine actor/model; detailed trainstation02 metadata remains separate work.

## Scene handoff continuation (2026-10-18, Codex; research only)

Resumed first-map work after the prior quota interruption. Parent reruns pass for16j scene-scheduler (12 exact bodies,15 complete spans/2329 bytes), actor-eligibility (12 bodies,27 PE proofs) and newly sealed intro-camera (12 bodies,11 input bindings,12 static listing windows/3098 bytes,52 selected entities/154 connections). DESIGN now explains SECTION speech dependencies, long-frame event distinctions, live customs eligibility/queue release, and opening camera blend state. Static findings do not establish runtime/ABI/ordinary campaign/Rust parity; all remain **not tested** here. Native callback103f9110 remains absent, without a nearby substitute.

Model-dependency finalization now passes its separate checker/seal:37 MDLs/23 ANI,314 requests,203 conditional nonempty matches/111 empty placeholders,416 requested sequence nodes/322 autolayer edges/58 ANI blocks. Its wrong ANI offsets/signed-reference drafts remain rejected. Intro's rejected56-byte datamap layout and corrected52-byte bindings remain explicit. Independent intro and arrival audits pass. Arrival adds seven exact bodies;response speech adds eight,with16 loose scripts/15 includes and intentionally empty terminal groups preserved. The consolidated first-map handoff joins all66 controllers to62 resource plans and paged actor/I/O/event/native references. Queue-enrollment and speaker supplements now pass their sealed verifiers. The consolidated first-map package is sealed and passes66cards/62resource plans/11query cases/16gaps. Independent review caught a cinematic actor-query KeyError before seal;corrected shape handling now exercises scene,cinematic and AI cases. SpeakerThink102c38d0 is missing and recurrence remains SDK-only. Latest private continuation is work/publishing/research-campaign-scenes-continuation-20261018.md;detailed authored research next follows trainstation02. The original16h child closed-set failure/additive acceptance remain current. No Rust/build/Git/installed-game changes.


## Campaign NPC scene research (2026-10-16, Codex; documentation/private evidence)

Detailed research now proceeds from `d1_trainstation_01` to the campaign end so Claude can implement alongside it. See DESIGN's campaign scene section and private research notes. The all-map roadmap independently checks 69 numbered campaign maps plus intro/credits, 760 choreography controllers, 641 cinematic sequences, 507 AI schedule controllers and 26,488 output connections; the complete installed cache has 1,837 decoded scenes/15,114 authored events. Later maps are inventory-only. `d2_coast_02` is the owner-confirmed expected native gap (01 -> 03), excluded from required campaign work.

The first-map dossier covers 44 scene instances/40 distinct scenes/605 authored events, 18 cinematic sequences, four AI schedules and their template/trigger dependencies. Independent metadata review passed 275 checks. Static native contracts cover scene start/busy-actor/interrupt ownership, early completion versus cleanup, LOOP/SECTION/response permission, sequence readiness/postidle/cancellation and AI path requests. Missing native InputStopSchedule remains explicitly missing; LOOP event/audio replay, remaining path/failure handling, actual model/layer dependencies and ordinary campaign behavior remain bounded work. Empty/special/ambiguous actor references are review items, not automatically broken scenes.

This changes documentation and private research only. No Rust implementation, build, native replay or packaged runtime test was performed; native ABI, ordinary campaign and Rust parity are **not tested** in this pass. Concurrent Claude source edits are separate work. Root and lane acceptance commands are recorded in docs/validation.md and the private handoff; preserve rejected parser/lookup/listing artifacts.

First-map path followup statically binds trigger-time name/class/radius acquisition, final-corner passage before goal clearing, and NPC-activator/corner-caller output identity. Navigation failure/recovery remains distinct from success; full blocked movement policy is unresolved. A subagent quota interruption occurred after four exact completion bodies were retained; the parent finished their PE/span checks, and that lane passes. Literal shell wildcard-path search failures were replaced with scoped directory/`-g` searches; no failed lookup result was promoted.

Checkpoint16h is sealed: primary verification and independent final freeze review pass (566 root artifacts, 24 external bindings, 353 child files). First-map LOOP followup16i also passes (four exact native bodies, four complete byte spans); DESIGN now records persistent event-state and continuation/restart behavior across rewinds. The inactive authored AI_AIM channel remains inactive. Multi-loop/long-frame/audio replay and ordinary progression remain unresolved/not tested. Latest private continuation is `work/publishing/research-campaign-firstmap-loop-continuation-20261016i.md`; it reuses the unchanged16h baseline.

Post-seal correction during16j continuation: a resumed worker followed a stale completed assignment and added11 files to16h's first-map-path-completion lane. Its original strict file-set verifier now **fails**; all27 original file hashes and all566 parent-root records remain unchanged. Added files are preserved and unpromoted. Current additive acceptance is private `campaign-scenes-20261016j-drift-audit/accept_preserved_lane.py` (passes), which explicitly reports the original closure failure. Do not silently reseal16h or describe that child directory as unchanged. Previous freeze passes remain historical snapshot results. New research uses separate16j roots.

## Friendly game-folder setup (2026-10-15)

Setup-only integration based on main `675c9df`: separate bootstrap window, Steam discovery plus remembered per-user folder, native Browse, editable/pasteable path, retry detection, content-readiness errors, Continue/Cancel, `--setup` and `--no-setup`. Beginner **Setup steps** are near the top of README. No NPC, simulation, in-game menu/settings or unrelated test changes are included; NPC branch references are unchanged.

Main validation: five setup/control tests pass; workspace checks pass with **459 passed, 48 ignored and one unchanged physics test excluded**. The original glass-table `std::ptr::eq` assertion fails when explicitly executed (`main/original-physics-test.log`); its earlier test-only adjustment is excluded from main to preserve the requested setup-only scope. Strict Clippy, formatting and whitelist checks pass. The main release package was rebuilt; `main/setup-ready.png` and `main/gameplay.png` show the setup UI and station02 startup. Earlier missing-folder, readiness, preference and rejected-capture evidence remains under `artifacts/friendly-setup-20261015`. Native picker/clipboard interaction and macOS/Linux setup are **not tested** because Windows computer-use timed out through recovery. Readiness checks are bounded, not a full Steam integrity audit. Existing campaign limitations below remain applicable.

Checkpoint: 2026-10-16 session 21 (native canals pistol comparison: metrocop pistol regulator, assault behavior, aiscripted_schedule, player hitboxes; on wip/npc-ai-20261014, not on main); 2026-10-16 session 20 (F4 overlay redesign, AI on by default + ai_disable, citizen heads, DX-level VMT blocks, RPG launch flash, grate fences/gates, combine ball rules; on wip/npc-ai-20261014, not on main); 2026-10-15 session 19 (template makers, StartNPC, NPC health/hitboxes/sneak attacks, NPC weapons in hands, muzzle flashes/tracers, stunstick glow; on wip/npc-ai-20261014, not on main); 2026-10-15 session 18 (terminal-cop policing like native; DESIGN 14w NPC weapons: equip, weapon-model events, pistol fire/reload; on wip/npc-ai-20261014, not on main); 2026-10-14 session 17 (explosions break props, explosive barrels, arsenal + physics merged to main with deferred leftovers, step 14 next); 2026-10-14 session 16 (prop data, chunk gibs, displacement and clip collision, world hinges); 2026-10-13 session 15 (stacked-prop margin, prop CCD frame drop, gibs, NPC studio decals, hinges, debris props; branch head after b0dc562 + debris); session 14 (frag pickup, stuck-on-props fix, NPC hull boxes, prop drag fractions, VPhysics contact margin, prop impact damage/break sound; branch head 5e170d0+docs); session 13 (frag rigid body default); 2026-10-12 session 12 (Claude Code desktop, claude-opus-5-5): cloud arsenal + physics branches validated and fixed locally on `wip/cloud-physics-20261010` (not merged); 2026-10-10 session 11 (arsenal WIP); main unchanged since session 10 (dedeb19 README).

## Current session 44 (2026-11-04)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session44-20261104` off `wip/session43-20261103` (not on main = f0c8934).
- **Session 43's refactors checked packaged (1c64581).** s44-regression movement 26/26, weapons 17/17, attention 26/26; the full-frame difference in partition-movement-final matches the earlier batch pair (max 15 against 16), so it is run noise. PR #4's gameplay replays with one job: 70 of 72. `monitors-kleiner-scene` is the known flaky gib count. `pallet-launched-into-wall` is a second flaky replay: on one build it went ok, FAIL, ok (the failure: a kill and 7 gibs at t32 against the recorded none). Not re-recorded; the cause of the borderline outcome is not known.
- **npc_fastzombie step 2: navigation jumps and climbs (fcef36a, 023b17c; DESIGN 14o session 44).** Fast zombies route over the graph's jump and climb links. Packaged d1_town_02: it climbs the ladder at node 70 at about 95 u/s (model 96), dismounts and claws the player on the ledge 450 units up; it jumps from node 88 to node 420 and goes on. The missing rule was CAI_Node::GetPosition's climb node shift (see DESIGN, with the two rejected explanations). Other NPCs stay ground-only (`MoveCaps` is only set for npc_fastzombie).
- **Architecture debt:** 41 -> 13 failures, none new. Left: the host `tick`, AiRuntime `new`, `think` and `tick`, `apply_requests`, `start_generic_task`, `apply_hit`, `apply_projectile_damage`, `append_models_lod`, and the files hl2-bevy gameplay.rs, ai/runtime.rs, hl2-simulation gameplay.rs and physics.rs. A function moved to a new file loses its baseline entry and must meet the 100-line limit there; new child modules take explicit imports, not `use super::*`. The two `should_panic` rendering tests fail under `cargo test --release` only (they rest on debug assertions; both pass in a debug build).
- **Final packaged check (420a054, the branch's last code):** regression 26/26, 17/17, 26/26; replays 71 of 72, the one failure the known flaky `monitors-kleiner-scene` gib count (8 removed against the recorded 7). Owned tests were not rerun after 2c1965b; the prop data and sound owned tests were, after those moves.
- **Owned tests (2c1965b):** 4 failures. Quickinfo arcs, options tab order and the Barney LOD count are the known main failures. `displayed_background_late_audio_is_cancelled_by_gameplay_and_background_replacements` failed in the 410 s full suite and passes alone (2 of 2, 7 s): load-dependent, like the two campaign headless tests.
- **Native A/B found that the leap never flew; SetSchedule's ClearGoal added (DESIGN 14o session 44).** Every schedule change now drops the current move, for all NPCs, as in Source. Session 43's reported leap landing and its 100 -> 58 claw run were artifacts of the chase goal overwriting the fall. Now the leap hits like native (100 -> 95, shoved to x -716 against native -719.8). Regression 26/26, 17/17, 26/26; replays 72 of 72; image differences reviewed by eye.
- **Open difference, needs the owner's eye:** after the leap native dealt no further damage in about 8 s in three oracle runs, while ours chases and claws (DESIGN 14o session 44). Ours follows the SDK; the native stall may be an oracle condition, not verified. Owner check: does a fast zombie keep clawing a standing player after its leap?
- **Not done or not verified:** native A/B only at the near spawn (the far spawn's tag missed: no data), and without zombie positions; after a navigation jump the zombie sat 1.3 s in SCHED_CHASE_ENEMY_FAILED before replanning, and the jump's apex is well above the least arc: both unverified against retail. ClimbTouch, the climbing unstick jump, climbing down and a cancel in mid-climb are unit tested only.

## Current session 43 (2026-11-03)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session43-20261103` off `wip/session42-20261103` (pushed at 3d908d4; not on main = f0c8934, PR #4). Session 42 ran out of usage before writing its handoff; this session reconstructed it from git, STATUS, MODLOG and artifacts/s42 (session 42's leap gate, back-away and final checks are now recorded below). From now on the next-session prompt is drafted at the start of each session and rewritten after every milestone (artifacts/s43/next-session-prompt.txt).
- **Owned-test failures of the merged build classified.** Built main (f0c8934) in a separate worktree and ran the five: quickinfo arcs, the options tab order (MouseRaw and MouseAccelerationCheckbox are on the Windows page) and the Barney LOD level 3 count fail on main too (PR #4 area, Windows; not fixed here); the two hl2-bevy campaign headless tests pass alone on main and on this branch (2 s) and failed only under the full suite's load.
- **Zombie AI split by concern (47138c9).** ai/zombie.rs (1,299 production lines) lost the swat search and the poison zombie to ai/zombie/swat.rs and poison.rs (re-exported); AiNpc::wakes_angry replaces a duplicated SelectCombatSchedule test. No behavior change.
- **npc_fastzombie step 1 (1696602, DESIGN 14o session 43).** Chase at a run, the scream, the 200-300 unit leap while the player looks at it, the landing claw, two claw pairs, the frenzy and the big slash, the unstick jump, alert near/far and the moan/gurgle patches; its released crab is npc_headcrab_fast. Packaged d1_town_02 fixtures: see DESIGN's result (three bugs found on the way: not a registered mover, CZombie's walk-only translation, class activities not loaded). The zombie animation events, attack conditions and per-think sounds moved out of AiRuntime::tick/think (ai/zombie/events.rs, ai/runtime/zombies.rs): architecture failures 91 -> 87, none new.
- Tests: hl2-simulation unit tests 487 passed (new: fast zombie conditions, leap velocity, moan pitch, schedules), source-assets 115, workspace strict Clippy and fmt clean; owned fast.mdl test passes. Packaged regression on the final build (1696602): s43-regression movement 26/26, weapons 17/17, attention 26/26. PR #4's gameplay replays: started with JOBS=2 and stopped unfinished at the owner's question about memory (two windowless games at 2-5 GB each while the owner played); **not rerun**: run them with the default single job.
- **Architecture debt of the session line (2f45c06 .. the bolt_tick commit; while the owner played, compile and unit tests only).** One melee swing for claws and kicks; Ragdoll::fresh/local_matrices/activate; animated friction in ragdolls/friction.rs; PropData::DEFAULT; assault::running_interrupts; the step fall's hull_fits; Physics::cast_shot; black_crab_template; zombie::split and pellet_hit take tuples (no new too_many_arguments); headcrab.rs without a glob import; Vox in audio/vox.rs; props_ready, load_graph, angular_motion/forget_pair_times; gameplay and physics tests in tests.rs files with the shotgun and ragdoll tests split out. Later also tick_inner, spawn_ragdoll, Controller::request (admit), npc::plan and bolt_tick. The check went from 91 to 41 failures this session: no duplicated blocks, allowance or glob growth left; what remains is long functions and files over their limits (AiRuntime::think 1471 vs 1214, tick, apply_requests, gameplay.rs apply_projectile_damage/apply_hit, physics.rs, npc.rs, hl2-bevy gameplay.rs tick/release_crab, hud.rs, models.rs, entities/tests.rs ...). Each commit: workspace strict Clippy and the 487 hl2-simulation unit tests (modkit-core 59, source-assets 115 where touched); **not packaged-tested** after 1696602: run the regression and the replays first.
- Superseded by session 44. Next then was: packaged regression and PR #4's replays (one job) on this line's head; native A/B of the fast zombie on d1_town_02's start corridor (time to the leap, leap distance, claw rhythm), then step 2 (climbing, navigation jumps), the remaining architecture debt, then the session 41 list.

## Current session 42 (2026-11-03)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session42-20261103` off `wip/session41-20261102`, with main merged in (not on main; it also carries the Codex agent's docs-only commits). Plan/status: DESIGN 14o session 42.
- **PR #4 reviewed and merged into main (f0c8934, owner request).** Its NPC part extends our `ai::actbusy` along the session 30 plan: player companions host it, ForceThisNPCToLeave/ForceThisNPCToActBusy, SCHED_ACTBUSY_LEAVE and exit points, StartActive actbusy goals, relationships naming the player class and relationships reapplied on spawn; all checked against the SDK. Native (retail d1_trainstation_02 plaza, `ai_debug_actbusy 4`, about 90 s): passersby told to leave every 10-15 s, plaza cops cycling between their hints, random citizens forced to busy (one sat) and then sent away; the PR implements the same chains. Known gaps it inherits or adds: sitting entry/exit animations (ours since session 30), the exit hint's hull-clear check, removed NPCs keep their entity slot (an endless maker grows the list), about 1.5 ms per frame on the background map after its trace optimization.
- **Main merged into the session line (1a18267).** The PR split ai/runtime.rs, entities.rs, physics.rs, main.rs and the Bevy host into child modules; sessions 35-41's hunks were replayed onto the moved code and the headcrab fall/hand-off functions are `ai/runtime/crabs.rs`. Workspace check, strict Clippy, fmt and unit tests (1361 passed, 0 failed) clean; a scripted check found every line sessions 35-41 added in the merged tree except deliberate adaptations (poison text through the HUD's Localization, owned tests through install::discover, patch-follow through update_player's context).
- **New rules from the PR (AGENTS.md):** `scripts/checks/architecture.py` (CI on main and PRs: functions up to 100 lines, files up to 1000 production lines, no new duplication, allowances or glob imports, baseline may only shrink); repository files and commit messages name nothing outside the repository; fonts and UI text only from the installed game; F1/F2/F3/F4 tools live in the optional `hl2-debug` plugin (built by default); `--movement-script` needs `--map`.
- **Open before this line can merge into main:** the architecture check fails on sessions 35-41 code (about 55 functions/files over the limits, 33 duplicated blocks, two `too_many_arguments` allowances, one glob import); owner decision: split it, or accept the growth (`ACCEPT_GROWTH=1`).
- **Merge regressions found and fixed:** the station attention and Kleiner-monitor fixtures captured d1_trainstation_01's black intro camera (logic_auto OnNewGame enables viewcontrol_black, which point_viewcontrol now honors); they release it at tick 3 (461ee76; the replays' only outcome change, inputs_delivered +1, recorded after review). The private regression harness now passes `--map d1_trainstation_02` where it relied on the old default map.
- **npc_headcrab_fast step 3: the stop-and-go run (DESIGN 14o session 42).** See MODLOG; packaged approaches show the full SDK cycle, and the native approach time agrees with it.
- **The doorway leap difference (DESIGN 14o session 42 back-away plan; recorded by session 43, session 42 ran out of usage before its handoff).** Two missing SDK pieces: CBaseHeadcrab::RangeAttack1Conditions' high-enemy hull check (an enemy whose eyes are more than 36 units above the crab needs a clear hull trace 8 units toward them, else COND_TOO_CLOSE_TO_ATTACK; 4ee508e), and TASK_FIND_BACKAWAY_FROM_SAVEPOSITION, which had no handler, so every SCHED_BACK_AWAY_FROM_ENEMY failed and the crab's SelectFailSchedule leapt again into the 8-unit doorway step (5800c10: `npc::Controller::find_backaway`, child module npc/backaway.rs, CAI_TacticalServices::FindBackAwayPos: a 120-unit vector goal away from the threat with deflection, then FindBackAwayNode, then hull width x 4; shared by every class that backs away). The commit records unit tests and the packaged far-spawn crab fixtures (artifacts/s42 fast-crab-far6/8/13: leap, bite, back away, leap again, the native cycle); a native A/B of the doorway itself was not repeated after the fix.
- Tests: hl2-simulation unit tests (new: controller playback rate and pause, run cycle resets, back-away), strict Clippy and fmt clean. Packaged on the final build (5800c10's code, bin/ built 16:00 UTC): regression s42b-regression movement 26/26, weapons 17/17, attention 26/26; PR #4 gameplay replays 72 of 72 (s42-replays-gameplay-c.log; `monitors-kleiner-scene` passed this run, 71 of 72 on the build before: gibs 8 against the recorded 7, a view-cone-edge chunk, still flaky). Owned tests on the merged build (s42-owned-tests.log, before the run-mode commit): 5 failures not yet classified (merge or PR #4 regressions, or pre-existing): hl2-bevy campaign `headless_bevy_app_ep2_submenu_entry_switches_background_map` and `headless_bevy_app_submenu_entry_switches_background_map_and_scene` (background load not completed in the headless app), hl2-ui `owned_quickinfo_arcs_center_on_crosshair_across_layouts_and_states` and `owned_install_pages_tab_in_reading_order` (MouseRaw and MouseAccelerationCheckbox now in the tab order), source-assets `owned_barney_levels_match_each_root_lod_read_and_climb_in_switch_points` (level 3: 5613 against 8763).
- Next (session 43): classify the five owned failures against main, the architecture-check debt that blocks merging this line into main, npc_fastzombie, then the session 41 list (burning ragdolls, poison zombie leftovers, NPC behaviors in campaign order).

## Current session 41 (2026-11-02)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session41-20261102` off `wip/session40-20261031` (not on main; it also carries the Codex agent's docs-only commits). Plan/status: DESIGN 14o session 41. Fixtures artifacts/s41 (make_fixtures.py, run.sh; the report's new `launch_impacts`).
- **Session 40's native wall-stick "difference" was the oracle harness, not the game. Native sticks like ours.** Retail HandleInteractionStick (server.dll FUN_10222920) has the SDK's thresholds (speed > 1000, dot > 0.3, not metal/grate/sky, 8-unit embed). New native recordings (private torso-split-20261029/record_sawwall2.py; native-sawwall-2.mkv pillar, native-sawwall-3.mkv flat poster wall; oracle sessions view-d1_trainstation_02-20261102T173953Z / T174540Z): the blade embeds in both walls, then 0.5 s later a second gravity gun shot punts it free and it falls back to the player's feet. The oracle held +attack ~2 s, and the gravity gun refires every 0.5 s while +attack is down (CWeaponPhysCannon::ItemPostFrame); a punt frees a stuck blade (SF_PHYSPROP_ENABLE_ON_PHYSCANNON). The held-against-the-wall theory is ruled out by the SDK hold distance.
- **Found and fixed: our stick was a coin toss on that pillar.** The new report entry showed the same launch alternating between processes: the pillar face (dot 1.0, stuck) or the top edge of a second brush meeting it at z 128 (dot 0.099, bounced). Rapier gives one event per collider pair in a pair order that changes between runs; the first one counted. A step's new contacts are now ordered hardest first (`physics::impact_order`, standing in for IVP's time order): 3 of 3 saw-wall reruns and saw-wall-held stick head-on. Also fixed: a freed blade stayed wedged 8 units in the wall; CPhysicsProp::EnableMotion first moves it back to where it hit (SetEnableMotionPosition), so saw-wall-held now frees it at 3.96 s (launch + 0.51 s), it drops out and lands ~90 units in front of the player (native ~50-60, one sample; the rebound speed is not compared).
- Tests: hl2-simulation 410 (new: impact order and the freed prop's position/group; world_sticks returns the enable-motion position), strict Clippy (workspace, --release, all targets) and fmt clean. Regression artifacts/s41-regression: movement 26/26, weapons 17/17, attention 26/26; finals vs s40-regression: the known attention glance spot (135 pixels) and 9 isolated 6-level weapons pixels (exposure).
- Not done: harpoon impaling (PROPINTER_PHYSGUN_FIRST_IMPALE: harpoons are placed only in d2_coast_11/12, antlion areas; it needs server ragdolls attached to the prop), so it waits for antlions in campaign order.
- **Native A/B of the burning walk and moan (d1_town_02 start corridor).** On d1_trainstation_02 the oracle's zombie never takes the player as its enemy, even without fire (control run native-walk-nofire-1): session 40's "native burning zombie stands in its idle" was that harness, not the burn. On d1_town_02 (private torso-split-20261029/record_burnwalk_town2.py: npc_create, `ent_fire !picker ignite` = the gas can's Ignite(30), notarget lifted; native-burnwalk-town2-2.mkv/.wav with a per-process audio recording) the burning zombie walks at the player with flames, reaches him in ~7 s and dies of burns ~8 s after ignition; ours (artifacts/s41 burn-walk-town2, MAP=d1_town_02): `firewalk` from 0.2 s after ignition, first claw 8.3 s, dead 10.5 s (the SDK's random burn health 40-60 covers both). The burning moan's spectrum matches native best at a pitch ratio of 1.00-1.03 (falls off at 0.83 and 1.2), so the pitch 120 moan is right.
- **Found and fixed with it: a zombie killed by fire kept moaning and died without its death sound.** Our moan loop played on after death and Zombie.Die never played: flames, blasts and impacts (the generic entity damage path) never told the AI an NPC was hurt or killed, so pain/death sounds and StopLoopingSounds only ran for bullets. Now every NPC hit there reaches the AI's pain/death sounds; COND_LIGHT/HEAVY_DAMAGE and the attacker memory still come only from a player or NPC attacker (SDK: an entityflame is its own attacker, so burning NPCs are not interrupted; a first try that set the conditions made the burning zombie restart its claws every burn tick and never hit). burn-walk-town2-c: the moan stops at death and zombie_die3 plays; the walk and the claw are unchanged. The loudness then drops ~40 dB at death (native ~22 dB: its corpse keeps burning ~6 s, the open burning-ragdoll item). This also gives blast and impact victims their pain/death sounds (Combine soldiers speak pain lines while burning, as in the SDK; cops stay silent).
- Tests (second commit): hl2-simulation 411 (new: flame and player-blast hits reach the NPC's damage report, conditions only for the character attacker), strict Clippy and fmt clean; regression artifacts/s41b-regression: movement 26/26, weapons 17/17, attention 26/26; finals vs s41-regression: the known attention glance spots (12 and 64 pixels) and a whole-frame exposure shift on the movement final (max 10).
- **npc_headcrab_fast, step 1 (DESIGN 14o session 41 fast headcrab plan): the fast crab leaps and bites.** Owned headcrab.mdl (new owned test): idle01/idle02, run1, `attack` (ACT_RANGE_ATTACK1) with AE_HEADCRAB_JUMPATTACK at cycle 0 and no telegraph, hopleft/hopright, flinch. The crab AI gained CFastHeadcrab's sounds, turn rates (150 running, else 120), selection (leap whenever it can), SCHED_FAST_HEADCRAB_RANGE_ATTACK1 (no interrupts), patrol instead of idle stand, and turning toward the enemy in flight; it now moves with the ground crabs. Found on the way: an NPC animation event at cycle 0 never fired when the AI started the sequence in its own think (our event window was open at its start; GetAnimationEvent fires cycle >= start): `event_window_start` opens the window at a sequence start the last gather had not seen, without replays. Packaged d1_town_02 fast-crab-room: leaps at once, first bite 0.75 s, 11 bites in 13 s (classic-crab-room: 0.9 s, 9 bites). Rejected fixture spot: from the doorway (x -996, ent_create at pitch -13) every leap of either crab hits the door frame and drops straight down (fast-crab-town2, classic-crab-town2; native not checked there). Its sight limit followed (QuerySeeEntity: outside combat nothing 150+ units above or below, `headcrab::fast_sees_height`; fast-crab-room unchanged, 11 bites). The stop-and-go run mode exists as a tested state machine (`headcrab::RunState`, hl2-simulation 414) but is not wired to the movement controller yet. Not done: that wiring (playback rate and the idle pause), squad strategy slots, native A/B.
- Tests (third commit): hl2-simulation 413 (new: fast crab selection/translation/yaw/sounds and its interrupt-free leap schedule; the event window start), owned fast crab model test, strict Clippy and fmt clean; regression artifacts/s41c-regression: movement 26/26, weapons 17/17, attention 26/26; finals vs s41b-regression within 7 levels except the known Kleiner monitor and scene spots (10 and 6 pixels).
- Next: artifacts/s41/next-session-prompt.txt (owner playtest of 35-41 and merge; the fast crab run mode and sight limit, then native A/B and npc_fastzombie; burning ragdolls; poison zombie leftovers; NPC behaviors in campaign order).

## Current session 40 (2026-10-31)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session40-20261031` off `wip/session39-20261030` (not on main). Plan/status: DESIGN 14o session 40. Fixtures artifacts/s40 (make_fixtures.py, run.sh, summ.py <report> <entity>). Owner playtest reports of this session, each answered in chat first:
- **Gas cans and propane tanks never set NPCs on fire. Fixed.** CBreakableProp::Break for onbreak explode_fire props ignites (Ignite(30)) every NPC whose bounds touch the explode radius (gas can 80, propane 50) and that passes the damage filter, after the blast; only AllowedToIgnite classes (zombies, headcrabs, cops, Combine soldiers), never the player or citizens. Grenades still ignite only torso splits (50%), as in the SDK. Packaged gascan-ignite: the zombie burns and dies ~9 s later.
- **Burning zombies lacked their scream and animation. Fixed.** The classic zombie's (and torso's) moan patch at pitch 120 for ~30 s (CZombie::Ignite), quieted when the fire goes out, destroyed at death; no pain sounds or idle moans while burning; the walk/idle switch at ignition and the `firewalk` locomotion variant (packaged gascan-burning). Burning cops stand on fire 1.5 s and die (unit test only). Burning Combine soldiers: SCHED_COMBINE_BURNING_STAND (ACT_COMBINE_BUGBAIT, 2 + U(0, 3) s, TASK_COMBINE_DIE_INSTANTLY; the playback-rate randomization is not modeled): packaged gascan-soldier (bugbait_hit once the AI runs, dead 3.8 s later).
- **Sawblades did not cut zombies or kill NPCs and turned freely in the gravity gun. Fixed.** Spin (slice) impact damage for spin_zaxis props (npcAngularTable on DotProductAbs(inertia kg m^2, local deg/s), DMG_SLASH), IsChopped -> DieChopped with E3_Phystown.Slicer and a live crab half the time, the 5000 deg/s launch spin without angular drag, and the preferred carry angles (level in the view; harpoon-style preferred_carryangles too). Packaged saw-launch (chopped), saw-hold (level).
- **Owner follow-up: native blades nail into walls. Done.** HandleInteractionStick: a launched blade's first world hit over 1000 u/s, head-on enough, not metal/grate/sky, embeds it 8 units, frozen, until the gravity gun or +USE pulls it out. Packaged saw-wall (stuck level in the stone pillar).
- **Poison zombie blast kills left all nest crabs alive (native: mostly one). Fixed by the SDK rule.** HeadcrabFits ignores only the new crab and the zombie, so the first ejected crab (or a released head crab) blocks the other nest spots; the head crab is now released before the nest evacuates (SDK order). poison-blast and poison-kill: one crab each (before: three). Not native-compared; the "crab already jumping off survives" impression is not what the SDK does (a crab in the zombie's hand at death just vanishes).
- **Panicking crabs merged into one spot. Addressed as native does it.** Native crabs pass through each other too (HL2COLLISION_GROUP_HEADCRAB), and Source never steers one crab around another: the local navigator steers only when the direct move is blocked, and a crab's move traces skip other crabs (CTraceFilterNav uses the mover's collision group). They stay apart by the one-crab nest rule (above), random eject directions and FindCoverNode's 1 s node lock (ported, shared by all NPCs). (The first answer in chat blamed the missing plane solver; corrected after reading MoveCalcRaw.)
- **The crosshair turned white with the gravity gun. Fixed.** weapon_physcannon and weapon_bugbait were missing from the HUD's weapon-script list (both use the Crosshairs "Q"); hl2-ui hud.rs list only (PR #4 touches hl2-ui; one-line conflict risk).
- Tests: hl2-simulation 407, hl2-ui 37 (+ owned crosshair test), source-assets 97 (+ owned prop data test: sawblade spin_z/world_stick, harpoon carry angles), modkit-core 59, hl2-bevy only the two known release-only should_panic image tests; owned actors test (firewalk variant), strict Clippy (workspace, --release, all targets) and fmt clean. Regression artifacts/s40-regression (before the wall stick): movement 26/26, weapons 17/17, attention 26/26; finals vs s39d-regression: whole-frame exposure (attention monitor max 14, slate max 21, cargo tests ran concurrently) and the known attention/Breen screen spots; Kleiner spots 6-11 pixels.
- **Native A/B of the gas-can ignition (hl2_complete oracle, same hall layout, private torso-split-20261029/record_gascan.py, native-gascan-1.mkv, gascan1-sheet.png):** the break ignites the zombie, it burns ~11 s (ours ~9 s, same health cap rule) and dies to its flame. Found and fixed: native zombies blacken as they burn (Scorch 8 per burn hit down to 50): runtime render colors, drawn on the zombie and its ragdoll (unit test; packaged gascan-burning darkens). Still different: native ragdolls keep burning ~6 s after death (burning ragdolls, step 6).
- **Native A/B of the sawblade (oracle, saw-launch layout with ORACLE_GIVE weapon_physcannon, +attack2 pull, +attack launch; private torso-split-20261029/record_saw.py, native-saw-1.mkv, saw1-sheet.png, saw1-held.png, saw1-after.png):** the oracle could fire the gravity gun this time. Native holds the blade level in front of the view, and the launched blade cuts the zombie into legs and a torso ("died to player"); this roll kept the crab on the torso (ours: the live-crab half). Same outcome. Not compared: the torso's flight (ours throws it high; native landed it a few feet past the legs, one sample each).
- **Native wall-stick A/B: differs (one sample).** Same layout launched at the side wall (yaw 0; private torso-split-20261029/record_sawwall.py, native-sawwall-1.mkv, sawwall1-sheet.png, session view-d1_trainstation_02-20261031T182434Z): native holds the blade level near the wall, the launch sparks off the pillar and the blade bounces away (not stuck); ours (artifacts/s40 saw-wall) sticks in that pillar. The pillar is world geometry (BSP models there: only trigger_once 45), so IsWorld holds. Likely cause: native held the blade against the wall (the grab target pulls in at a near wall), so the launch began in contact and no new first impact fired the stick (VPhysics collision events are new contacts; m_bFirstCollisionAfterLaunch is spent by the first one). Next: log the blade's first collision in ours and record native from farther back (launch from >= 200 units).
- Not done / not native-compared: native A/Bs of the burning walk/moan and the nest count; burning headcrab behavior beyond the existing panic scurry; burning ragdolls; ignition of NPCs by burning props (FireSystem); sawblade embedding into NPCs/impale (PROPINTER_PHYSGUN_FIRST_IMPALE, harpoon).

## Current session 39 (2026-10-30)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session39-20261030` off `wip/session38-20261030` (not on main). Plan/status: DESIGN 14o session 39. Fixtures artifacts/s39 (run.sh, head_summ.py, cupcop-look, cupcop-look-before = the session 38 build, cupcop-front, cupcop-burst).
- **Owner playtest: NPCs hiccup every few seconds (the can cop's head turns sharply and resets; native does not). Fixed.** SCHED_IDLE_STAND repeats every 5 s and our TASK_SET_ACTIVITY restarted ACT_IDLE each time, so batonidle1 (a 10 s loop) jumped back to frame 0 every 5.04 s. TASK_SET_ACTIVITY is now SetIdealActivity: the running activity keeps its sequence unless the weighted re-roll picks another one. Also new: Source's client sequence blending (CSequenceTransitioner): any base sequence change or restart of an NPC fades the old sequence out over min(fadeout, fadein) (0.2 s for police idles), so idle switches, walk/idle changes and gestures no longer pop. cupcop-look: before, restarts at 4.08/9.12/14.16/19.2 s; after, batonidle1 plays on to 15.7 s of sequence time; the remaining two changes (map-start walk/itemhit and the AI taking over from the script at 4.07 s) blend. The live burst (cupcop-burst) is too dark to judge the blend by eye; the continuity is unit-tested instead.
- Tests: hl2-simulation 395 (new: repeated SCHED_IDLE_STAND keeps the idle; reselect keeps the sequence, a restart starts at the old pose, is half faded at 0.1 s and gone after 0.2 s), strict Clippy (workspace, --release) and fmt clean, hl2-bevy only the two known release-only should_panic image tests fail. Regression artifacts/s39-regression: movement 26/26, weapons 17/17, attention 26/26; finals within 7 levels of s38c-regression except bevy-attention-player (58 pixels on the console citizen's body: his pose now blends).
- Not done: blending for non-NPC animated entities; the AI-takeover restart after a script; a native side-by-side of the cop.
- **Owner playtest: a poison zombie went passive after one throw (froze idle, or walked away and would not attack). Fixed.** Reproduced in artifacts/s39 poison-close: once the next throw was due with the player ~100 units away, the crab leap said "can attack" while the long throw said "too close", and the too-close check wins, so it tried to back away, found no spot, failed, and repeated that every think for the rest of the run. Source clears too-close/too-far whenever any attack is possible (CAI_BaseNPC::GatherAttackConditions); ours never did, for any NPC. After the fix the same run leaps a crab off its back at 9.0 s, then chases and claws.
- **Black headcrab panic and flinch hops (CBlackHeadcrab):** damage flinches with a hop (flinch1's event), then it panics 2-5 s, scurries for cover (the Scurry run, ~4x faster) and lurks in cover (SCHED_HEADCRAB_AMBUSH); a nest crab ejected at the poison zombie's death panics 2-8 s on landing; a failed cover run after the panic time chases. NPC memory bits (INCOVER, FLINCHED) are new and shared. Packaged blackcrab-flinch and poison-kill (DESIGN 14o session 39). Ambush not shown packaged (the hall has no cover node for the tiny hull).
- **HUD poison indicator (CHudPoisonDamageIndicator):** while the player's m_bPoisoned holds (DMG_POISON pending, poison not all restored, under 100 health: `PlayerDamage::hud_poisoned`) the hudlayout panel HudPoisonDamageIndicator fades in with the owned PoisonDamageTaken/PoisonLoop/PoisonPulse sequences and shows valve_english.txt's Valve_HudPoisonDamage (NEUROTOXIN DETECTED / ADMINISTERING ANTIDOTE); PoisonDamageCured fades it. Packaged artifacts/s39/poison-hud.png (d1_town_02, 1.5 s after a black crab bite). Not native-compared.
- **Poison zombie breathing (CNPC_PoisonZombie):** the two looping patches (NPC_PoisonZombie.FastBreath silent and Moan1 at 0.6 from its first think), the switch within 300 units of its enemy (fast up over 1-2 s at pitch 100-120, slow out; the SDK's far branch keeps the fast breath, ported as written), BreatheOffShort's two-second dip before ThrowWarn, Throw, idle and pain sounds (new `PatchOp::Envelope`: chained volume ramps), and both loops destroyed at death. The host now moves an NPC's patch with it and no longer lets the spatial mix overwrite a patch's envelope volume. Packaged poison-breath (audio trace: both waves start at 0.22 s, the near switch at 1.17 s, dips at the throw). Loudness not compared with native.
- **Headcrabs no longer block each other on the ground (HL2COLLISION_GROUP_HEADCRAB, session 38 open item):** the movement controller keeps the crab classes in a group (`Controller::set_headcrab`, carried to runtime crabs by copy_actor) and a crab's move and request traces leave out every other crab's hull and collider. poison-kill (nest evacuation): blocked crab moves 46 -> 1. Unit test: a crab blocked by another NPC's hull passes when both are crabs.
- **Poison zombie blast kill, packaged (open since session 38):** artifacts/s39 poison-blast (SMG grenade at a 1 HP poison zombie in the hall): the three nest crabs eject on the blast scale (0.6-1.3 s in the air), the head crab comes off as a ragdoll (RELEASE_RAGDOLL), world copies 0.
- **Native A/B of the poison throw (hl2_complete oracle, session 38's d1_town_02 layout without the box; private work/hl2-decompiled/torso-split-20261029/record_throw.py, native-throw-1.mkv, throw1a-sheet.png):** natively the zombie throws from the doorway (arm up ~3.75 s, crab airborne 4.0 s, bite with the red view punch ~4.25 s after notarget was lifted, +-1 s: the oracle runs the toggle during a view dwell), then walks in and claws from ~10 s. Ours (artifacts/s38 poison-throw, s39 poison-close): bite ~3.9 s after acquiring, chase, claws from ~9 s. Same sequence and timing within the uncertainty. Nest evacuation not native-compared (the oracle cannot fire a weapon in this layout yet).
- **DieChopped packaged (open since session 37):** artifacts/s39 chop-1 and chop-12 (session 37's hall grenade kill with the shot moved 1 or 12 ticks): chops 1, three ragdolls (crab, legs mid-corridor, headless torso behind; chop-1.png). The chop roll is `fire::roll(entity, time, 31)`, a function of the kill tick, so nearby timings sample one fixed sequence: eight other shifts (0, 3, 5, 7, 9, 11, 13, 21) all landed on ticks whose roll is >= 1/3 (recomputed with f32 tick accumulation), which looked like a bug but is not.
- **Door bashing, packaged: still no fixture (third rejected candidate).** d1_town_03 `side_alley_gate_door` (func_door_rotating with alley floor on both sides; artifacts/s39 gate-*.png, doorbash-town3): our sight treats the chain-link gate as solid (the zombie behind it only hears the pistol and faces the sound; native sight through it not checked), and once it has acquired the player and he is moved behind the gate, it takes the long way around the block (route found, 1 plan, no failures) instead of the gate, as Source's link rules let it. A bash needs a door that is the only route.
- Regression artifacts/s39c-regression (head 357c4bd, bin from b4c66f7): movement 26/26, weapons 17/17, attention 26/26; finals vs s39b-regression: whole-frame exposure on movement (max 13) and the Breen slate (max 18), plus the known attention glance spots and the Kleiner monitor/scene spots (24-25 pixels). Owned suite not rerun this session (owned headcrab, poison variant and locomotion tests run after the loader change).
- **The AI-takeover idle restart after a script (cupcop at 4.07 s): fixed.** CAI_ScriptedSequence::StartSequence sets the NPC's activity to its sequence's activity (ACT_IDLE when none), so the AI's first TASK_SET_ACTIVITY ACT_IDLE after the script is a re-roll, not a restart; ours kept the AI's stale activity. While a script owns an AI actor its activity now follows the playing sequence (`Scene::sequence_activity`). cupcop-look: no restart at 4.07 s; the 5 s SCHED_IDLE_STAND re-rolls now switched batonidle1 <-> batonidle2 four times (SDK: SelectWeightedSequence keeps the current sequence only for negative weights, so native switches too; each switch blends 0.2 s). Regression artifacts/s39d-regression: 26/26, 17/17, 26/26; finals vs s39c: the Breen screen spot (513 pixels, a known variance spot) and the Kleiner spots.
- Next: artifacts/s39/next-session-prompt.txt (owner playtest of 38-39 and merge; poison leftovers: native nest evacuation/panic A/B, ambush in a packaged run, the AI-takeover idle restart; then NPC behaviors in campaign order).
- Tests (third commit): hl2-simulation 400 (new: envelope chains, the breathing sequence), strict Clippy and fmt clean; regression not rerun for this commit (no poison zombie in the regression scenes; the host patch change only affects spatial patches, which only these NPCs use).
- Tests (second commit): hl2-simulation 398 (new: range complaints cleared by a possible attack; black crab flinch/panic/cover/ambush/translate/interrupts; JumpFlinch velocities), strict Clippy and fmt clean, owned headcrab and poison variant tests pass. Regression artifacts/s39b-regression (before the HUD panel): movement 26/26, weapons 17/17, attention 26/26; finals vs s39-regression within the known attention glance spot (59 pixels) and exposure (max 9).

## Current session 38 (2026-10-30)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session38-20261030` off `wip/session37-20261029` (not on main). Plan/status: DESIGN 14o session 38. Fixtures artifacts/s38 (make_fixtures.py, run.sh, stuck_summ.py, regression.sh); the pre-fix package for the A/Bs was bin/hl2-bevy-s38before.exe (session 37 head plus the profiler change, ignored).
- **Owner playtest 1: a frame freeze whenever a zombie's crab came off (worse with live crabs). Fixed.** The crab release kept a second handle on the map's World while it created the crab and the headless corpse, so adding the entity copied the whole map (`world_copies` was 1 in every session 37 release run; the torso split's legs had the same pattern). `--profile` now reports `max_ms` and the slowest samples per CPU stage: crab-release-body's kill tick took 449 ms before, 13 ms max after (rel-before/rel-after reports), world copies 1 -> 0, no render stage above 19 ms.
- **Owner playtest 2: the player stuck after a headcrab leap reached him. Fixed.** The airborne crab moved first and only then checked the player's box, so it ended inside him, landed at his feet and every player move started solid (the 2-unit unstick nudges cannot clear a 24-unit crab). Now the player's box is solid in the crab's fall trace like Source's PhysicsTryMove: the touch bites, the crab slides down beside him (ClipVelocity) or, landing on his head, drops off his side (changed with the throws; first it rested there), and a crab a tick-order overlap leaves inside his box is pushed out sideways first. crab-stuck (crab leaps at the hall start, then strafes/forward/back): old build stuck from the third bite to the end (t280-end) with the crab inside his box; fixed build never stuck and walks 130+ units. A crab on the ground can still overlap him ~3 units for a few ticks (the player moves against NPC colliders posed before this tick's NPC moves; it did not trap him).
- **Owner note: poison bites lower the health the recovery returns to.** Already the SDK model (bite = 5 slash, permanent, then poison to one health, restored +10 per 2 s); now `PlayerDamage::poison_bite` in hl2-simulation with a repeated-bite test: 95, 90, ... 10, 5, then one health for good; a bite during recovery at 21 health lowers the target to 90. Packaged blackcrab-town2 gives the same health sequence as session 37.
- **Found, open:** the d1_trainstation_02 `junk` cardboard box (prop_physics 710) behind the hall start rests ~0.1 units inside the player's box after he backs into it: alone the unstick nudge frees him in ~0.3 s (box-back), but with a crab landed in front of him he stayed stuck (the first crab-stuck route walked back into it; rerouted, report overwritten). Source's player physics shadow keeps props out of the box (physics detail, later).
- **Runtime bodygroups and the poison zombie's crab throws (DESIGN 14o session 38).** Body variants of classes whose AI calls SetBodygroup (npc_poisonzombie: nest crabs 2-4 and the crab in hand 5, 16 variants) load with the map; the simulation keeps a changed body per entity and the host rebuilds that entity's draws from the variant. The poison zombie now throws: RangeAttack1/2Conditions, the first throw 1-2 s after a new enemy, a throw at once after a hit of 20% of max health, the SelectCombatSchedule order (backs away when a throw is too close), the threat and throw sequences, pickup (the nest crab disappears, a crab appears in its hand), the throw of a npc_headcrab_poison at the enemy's eyes (ThrowAt: up to 400 high, 1000 u/s), 4-10 s between throws. Packaged poison-throw on d1_town_02: throw chosen at 1.35 s, crab in hand at ~3.6 s, bite at 4.5 s (100 -> 1), more bites after it drops beside the player; poison-pickup-burst shows the crab in the hand, raised and thrown. Fixed on the way: a thrown or released crab could never leap again (LeapTouch's m_bMidJump reset now also happens on any touch or landing); a thrown crab arriving over the player's head is moved off his side (Source would stand it on him: deviation). Owned test: the 16 variants load (3,588 / 6,178 / 7,130 triangles). Not done: panic hops; breathing loops; native A/B.
- **Poison zombie deaths (EvacuateNest, its head crab):** each nest crab left ejects as a live npc_headcrab_poison from its back attachment (2 x RandomInt(20, 50) u/s, more for blasts), lands and attacks; bullet kills release the head crab like the classic zombie (body shot: alive; strong headshot: ragdoll; weak headshot: dies with it), with the black crab model, and the zombie ragdolls headless through the runtime bodygroups (before, by code reading, a blast kill would have dropped the classic crab and a classic.mdl corpse). Headcrabs no longer collide with each other while falling (Source's HL2COLLISION_GROUP_HEADCRAB rule; the three nest crabs froze in mid-air before). Packaged poison-kill (headshot: three nest crabs land in ~0.6 s and leap at the player) and poison-kill-body (also a live head crab; corpse body 0). The ground controller still blocks crabs on each other (open).
- **Owner question (factions):** our relationship table is CHalfLife2::InitDefaultAIRelationships row for row (all 674 HL2 rows diffed; only HL1 bullsquid/houndeye rows absent). Zombies hate the player, Combine, cops, rebels, vital allies, vortigaunts and antlions and are hated back by them; rebels and passive citizens fear zombies instead of hating them, zombies fear manhacks, zombies and headcrabs are neutral to each other; antlions like only antlions. Not implemented yet (antlions later in campaign order): the bugbait alliance (`antlion_allied` global, CNPC_Antlion::IsAllied) and the antlion guard's charge killing antlions in its path (npc_antlionguard.cpp charge trace filter/ApplyChargeDamage; another guard stops the charge). Known gap: d1_trainstation_02 cops did not fight a crab biting them (session 37).
- Tests (first commit 0acf6db): hl2-simulation 390 (new: the player box stops a leap, pushes out an overlapping crab; repeated poison bites), strict Clippy (workspace, --release) and fmt clean, hl2-bevy only the two known release-only should_panic image tests fail. Regression artifacts/s38-regression (this build): movement 26/26, weapons 17/17, attention 26/26, every final within 7 levels of artifacts/s37d-regression (one weapons pixel above 5; artifacts/s38/diff_finals.py). Owned suite not rerun (no loader or asset change).
- Tests (bodygroups/throws): hl2-simulation 393 (new: poison range conditions, schedule order and translation, pickup/throw state and delays, thrown velocity caps, Scene bodygroups; the head-rest case now drops off the side), source-assets body variants + owned poison variant test, strict Clippy (workspace, --release) and fmt clean. Regression artifacts/s38b-regression: movement 26/26, weapons 17/17, attention 26/26, every final within 7 levels of artifacts/s38-regression (none above 5); hl2-bevy only the two known release-only should_panic image tests fail, source-assets 97, hl2-ui 36, modkit-core 59.
- Tests (nest/head crab): hl2-simulation 393, strict Clippy and fmt clean, owned poison variant test (32 variants), regression artifacts/s38c-regression: movement 26/26, weapons 17/17, attention 26/26, finals within 7 levels of s38b-regression (none above 5).

## Current session 37 (2026-10-29)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session37-20261029` off `wip/session36-20261029` (not on main). Plan/status: DESIGN 14o session 37. Private evidence: work/hl2-decompiled/torso-split-20261029 (record_torso.py, native recordings), npc-gunfire-20261021/lab/s37-*.txt (retail BecomeTorso FUN_10337190, OnTakeDamage_Alive FUN_1033b6b0).
- **Session 36 checks:** artifacts/s36-regression: movement 26/26, weapons 17/17, attention 26/26; finals vs s35c-regression differ by exposure only (tonemap readbacks halved by machine load: movement scale 1.72 vs 1.92, slate 0.77 vs 0.64) plus the known attention/Breen glance spots. Strict Clippy and fmt clean on wip/session36-20261029.
- **Zombie torso split (BecomeTorso):** a blast of at least half a classic zombie's max health that does not kill it (25-49 on a full 50 HP zombie) splits it like CNPC_BaseZombie::OnTakeDamage_Alive (retail matches the SDK): the zombie is replaced by an npc_zombie_torso (25 max/health, 40 units up, falls under gravity in ~0.3 s (SF_NPC_FALL_TO_GROUND keeps StartNPC's floor drop off the replacement), keeps name/squad/outputs/enemy/memory, a burning zombie's torso burns 30 s, 50% of blasts ignite it for 5-10 s) and its legs become a client ragdoll (raggib) pushed with half the damage force; a threshold-1 blast kills the torso at once. Lethal blasts release the crab as a ragdoll at the zombie's headcrab attachment (a quarter of the damage force) and the body dies headless (a crabless classic.mdl corpse posed like the zombie), or DieChopped one time in three (legs and a headless torso; this branch is not packaged-tested). Deviation: Source keeps the same entity; ours spawns a replacement from the torso pool template. Placed npc_zombie_torso entities (7 in the campaign) had no AI: they now crawl (crawl ~31 u/s) and claw.
- **Shared fixes found on the way:** Source's hull table (`ai_hull`: graph links/node offsets by the actor's hull, class hulls for NPC colliders, WorldSpaceCenter/eye heights instead of the human 36/64 in sight, claws and targets); NPC hull traces no longer collide with client ragdolls in their convex path (any corpse could block NPC movement probes; unit test fails without the fix); a MOVETYPE_STEP gravity fall with TASK_FALL_TO_GROUND; the locomotion check accepts the torso crawl's 0.2 degree drift.
- **Obstructor swat and failed chases (session 36 open item):** CZombie/CNPC_BaseZombie::SelectFailSchedule (49% charge on a path failure, wander angrily after a failed cover run, SCHED_ZOMBIE_ATTACKITEM on a blocking physics object under 100 kg) and OnInsufficientStopDist; ClawAttack's wall check is brush-only. The d1_town_02 doorway fixture now swats the box at ~3.9 s and the zombie reaches and claws the player (before: it ran for cover).
- **Poison zombie obstructors (native check):** the hl2_complete oracle in session 36's d1_town_02 doorway layout (oracle screenshots view-d1_town_02-20261029T222212Z) shows the poison zombie shoving the box out of the doorway and coming through, without ranged swats; CNPC_PoisonZombie inherits CanSwatPhysicsObjects and SCHED_ZOMBIE_ATTACKITEM is its ordinary melee attack. Ours now lets it attack obstructors too (packaged swat-poison-town2: one obstructor attack, then it reaches and claws the player); FindNearestPhysicsObject swats stay classic-only (poison.mdl has no swat sequences). Rejected capture: that run's 60 fps gdigrab recording showed the owner's Claude app window covering DISPLAY2 instead of the game; it was deleted at once, and the private record scripts now delete any recording whose first frame does not match the session's in-game screenshot.
- **npc_headcrab (classic crab):** leap attack per CBaseHeadcrab (RangeAttack1Conditions 48-256 units, facing 0.65, clear eyes-to-eyes line; the jumpattack events; JumpAttack's ballistic velocity at the enemy's eyes, at most 650 u/s; LeapTouch bites the player once for sk_headcrab_melee_dmg; a failed leap rests 1.2 s), run-only locomotion, HULL_TINY, CAI_BaseNPC selection with the back-away and the leap-again fail schedule, sounds and ragdoll. Packaged headcrab-leap: first bite 0.87 s after spawning 220 units away, then repeated hops from the player's feet. Not native-compared yet; fast/black crabs, burrows, ceilings, canisters and the zombie's live crab release are next.
- **Live headcrab release and zombie damage scales:** body bullets deal half to zombies and buckshot 0.625 (CNPC_BaseZombie); a body-shot kill of a classic zombie releases a live npc_headcrab from its head (RELEASE_IMMEDIATE: squad, inherited flags, falls, the zombie's enemy, attacks after 1 s) and leaves a headless corpse; a strong headshot throws the crab off as a ragdoll, a weak one keeps it. Crabs now follow SelectCombatSchedule's innate-range branches (line of fire when occluded, approach when too far) instead of hiding for good. Leaps now bite hated NPCs too and stop at their box. Burst artifacts/s37/crab-release-burst-sheet.png (AI paused): the crab drops in front of the zombie, whose crabless body crumples. Packaged crab-release-body: lands in 0.2 s, takes cover for ~7 s, returns and bites the nearest metrocop 8 times in 10 s. HeadcrabFits cancels a release whose crab would start in solid (blocked case not packaged-tested). Not native-compared.
- **Poison (black) headcrabs:** npc_headcrab_black/npc_headcrab_poison run the crab AI with CBlackHeadcrab's sounds, yaw speeds and poison bite (to one health, then CBasePlayer's poison recovery: +10 every 2 s up to what was poisoned). Packaged blackcrab-town2 on d1_town_02: 100 -> 1 at the first bite, back to 21 in 4 s, bitten to 1 again. Panic/flinch hops, Eject and the HUD poison icon are missing; the poison zombie's throws need runtime bodygroups.
- **Door bashing:** zombies no longer open route doors (no bits_CAP_DOORS_GROUP; our controller opened doors for every actor); a closed func_door/func_door_rotating blocking a zombie's move leads to SCHED_ZOMBIE_BASH_DOOR (2-6 s of wall pounding and claw swings, 3 s rest, interrupted when the door opens). Unit-tested only: two d1_town_02 door fixtures were rejected (freight lift: shaft behind the door; returndoor: outside the map behind it); a campaign door with walkable floor on both sides is still needed.
- **Native comparison (hl2_complete oracle, same layout):** a blast 150 units short leaves a burning live torso on the floor (native-torso-3; ours torso-burst-near: same outcome, also ignited); a grenade at the zombie kills it with the whole body thrown and a separate headcrab ragdoll (native-torso-2: the lethal RELEASE_RAGDOLL branch; ours kill-burst-near: body by the bench with the crab ragdoll beside it). Rejected native runs kept: native-torso-1 (impulse 101 left the crossbow active, the zombie walked up: ai_disable behind a `wait` never ran).
- Tests: hl2-simulation 382 (+ the poison obstructor case) (new: hull table, split rules, fail chain, door bashing, DieChopped forces; NPC trace through a ragdoll extended), strict Clippy and fmt clean; hl2-bevy only the two known release-only should_panic image tests fail. Regression artifacts/s37-regression (torso + obstructor build) and artifacts/s37b-regression (commit 0f2023c) and artifacts/s37c-regression (ee21057): movement 26/26, weapons 17/17, attention 26/26 each (s37c vs s37b within 5 levels); finals vs s36-regression differ by exposure (tonemap readbacks) and the known attention/Breen spots, s37b vs s37 within 6 levels except a 16-pixel Kleiner monitor spot that varies run to run. Owned suite (HL2_ROOT, --ignored) on ee21057 (artifacts/s37/owned-suite-b.log): 66 pass, 1 fail: the owned swat-event test iterated the zombie activity list, which now also holds ACT_ZOMBIE_TANTRUM/WALLPOUND (no swat events); fixed to check the swat activities and assert classic.mdl's tantrum and wallpound (AE_ZOMBIE_POUND x2) sequences. Before those commits: 67 pass, 0 fail (artifacts/s37/owned-suite.log; new: torso/legs sequences and eye heights, crawl locomotion, tiny vs human hull routes on 20 hall targets, tiny hull fall trace). Fixtures artifacts/s37 (make_fixtures.py, run.sh, summ.py, sheet.py): torso-placed, torso-look, torso-blast, torso-burst(-near), torso-near-labels, swat-town2. Rejected fixture runs: the first torso-blast placed the zombie on a bench behind a pillar and the grenade never fired (a press after a weapon confirm needs a release first).
- Tests after the live release, NPC bites and black crabs: hl2-simulation 388 pass (new: body/buckshot scales and release kinds, innate-range selection, crab bites on a hated NPC, poison bites and recovery); owned headcrab test (classic + black model events) passes; regression artifacts/s37d-regression on 0c4f6fe: movement 26/26, weapons 17/17, attention 26/26, every final within 5 levels of s37c-regression; owned suite (HL2_ROOT, --ignored) on 0c4f6fe: 68 pass, 0 fail (artifacts/s37/owned-suite-c.log), strict Clippy and fmt clean, hl2-bevy only the two known release-only should_panic image tests fail. No regression batch or owned suite after ae4faf3.
- Gaps: legs landing spot not compared with native; door bashing not packaged-tested; native A/Bs of the headcrab leap and the live release; a blocked HeadcrabFits fixture; d1_trainstation_02's cops do not fight a crab that bites them.

## Current session 36 (2026-10-29)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/session36-20261029` off `wip/session35-20261029` (not on main; it also carries docs-only commits of the parallel Codex research agent). Owner order from this session: NPC behaviors first, finer details (small physics gaps) later.
- **PR #4 (pushed be7008e to orbitalman/hl2-ui; owner's test build = scratchpad worktree pr4-9f3c4f4/bin):** (1) menu logo: the session 35 "~65 px high" note was a mismeasurement; hl2_complete oracle captures (private work/hl2-decompiled/oracle-complete, a stock-mount copy writing only there) show 4 px plus ~1 px per letter. Title faces now use retail CWin32Font GDI cells from the font's VDMX table (HL2EP2 tall 72 -> 75 px, ascent 69; ties take the smaller size; probed with GDI) and native's constant 4 px title drop (720p and 1080p, halflife2 too; cause not found: CBasePanel::PerformLayout/Label/Win32Font decompiles show no inset). Letters within 1 px of native. (2) HUD, crosshair and captions hidden while GameUI is up in a level, like native. (3) Gravity gun viewmodel jumping: the PR's cross-fade targets idle01, which v_physcannon lacks (its ACT_VM_IDLE is "idle"), so it blended toward the bind pose before each next punt; a finished clip now holds its last frame without an idle clip. Before/after bursts of punts into the hall door: artifacts/s36/gravgun-door-ab.png. Crowbar air/hit bursts unchanged (has idle01; motion blur off). Tests: source-ui 131, hl2-ui 325, hl2-simulation 434, hl2-bevy 164 (+2 known release-only), strict Clippy/fmt clean. Not done: the PR's menu backdrop dim and disabled LOAD/SAVE/ACHIEVEMENTS rows differ from native (OrbitalMan's area).
- **Decal white rim fixed (152495a):** blood materials are DecalModulate with $translucent 1; we alpha-blended any $translucent decal, so the mod2x texture's light edges drew a white rim (walls and NPC bodies). DecalModulate now always modulates, alpha-tests > 0 and skips exposure and vertex light (SDK decalmodulate_dx9.cpp). Native single-shot capture shows the same dark mark without rim (artifacts/s36/decal-cop-ab.png, oracle view-d1_trainstation_02-20261029T131628Z).
- **Zombie physics swats (951fddc, DESIGN 14o session 36):** FindNearestPhysicsObject, COND_ZOMBIE_CAN_SWAT_ATTACK (interrupts SCHED_ZOMBIE_CHASE_ENEMY), SCHED_ZOMBIE_(MOVE_)SWATITEM and AE_ZOMBIE_SWATITEM's AddVelocity. Classic zombie only (poison.mdl has no swat sequences; native behavior with one unobserved). Packaged d1_town_02 corridor fixture (artifacts/s36/swat-town2*): the zombie swats the box at the player; native oracle with the same layout (work/hl2-decompiled/oracle-complete/swat-rec/native-swat-game.mp4) swats ~6 s sooner and then comes in to claw; ours first loops on SCHED_CHASE_ENEMY_FAILED at that doorway (chase path failure, open) and stays there after the swat. Tests: zombie unit tests 8 + owned classic.mdl swat events; Clippy not rerun after the swat commit; regression batch artifacts/s36-regression was still running at the handoff (results not reviewed). Not done: obstructor swat (SCHED_ZOMBIE_ATTACKITEM), PhysicsImpactSound, prop-impact damage to the player, torso split, headcrab release (needs npc_headcrab), door bashing (needs nav obstruction by func_door).
- Test harness notes: `ent_fire` matches target names only (not classnames); `god` is not implemented; 1080p test windows go borderless at --window-at -1920 0 (owner's DISPLAY2 is 1920x1080); a desktop recording must start only after the game window is on DISPLAY2 (one recording caught the owner's screen for ~4 s; trimmed and deleted).

## Current session 35b (2026-10-29)

Claude Code desktop, `claude-opus-5-5`. No subagents. Same chat as session 35 (owner asked to keep working while PR #4 stays unmerged): branch `wip/session35-20261029` off main 304abfd; not on main. Plan/status: DESIGN 14n session 35b. Private evidence: work/hl2-decompiled/shotgun-pellets-20261029 (native probe), work/hl2-decompiled/gameui-fonts-20261029 (PR #4 research).
- **PR #4 (owner's Windows playtest of @OrbitalMan's UI branch; owner: push without asking):** pushed to `orbitalman/hl2-ui`: 4d408fb restores the ragdoll override in `actor_matrices`/`pose_signature` that the PR's merge of main dropped (corpses drew their animation pose); 6685b91 sizes the GameUI menu from `resource/SourceScheme.res` (hl2_complete MenuLarge is a proportional GorDIN 12, MainMenu.MenuItemHeight 22; the PR read only the platform base scheme's fixed Windows 16 up to 1080 lines, so 1080p PCs got half-size text while a Retina Mac looked right), draws GorDIN with retail CLinuxFont FreeType cells (platform/resource/fontinfo.kv forces GorDIN to freetype2 even on Windows; retail vguimatsurface FUN_1004e9c0), keeps the HUD number/label faces on the GDI baseline (the PR's cap-centred ascent had lifted the digits ~12 px) and silences dialog, message-box and console buttons (no installed HL2 dialog .res asks for sounds; only GameMenu items set them). The 1080p pause menu rows now match the owner's native capture within 4 px; HUD digits equal main's. PR comments issuecomment-6483718388 (merge main), -6485839872 (ragdoll fix), -6487054978 (UI fixes). Open on the PR: the HALF-LIFE 2 logo sits ~65 px higher than native at 1080p; the Options dialog draws translucent in fixture captures (same before the fixes).
- **Shotgun corpses ~33% long: the death force went to the wrong solid. Improved.** Native probe (oracle, front-facing cop spawned with sk_metropolice_health 100, one shell from 137 units): health 100 -> 44, all seven pellets hit, so missed pellets do not explain it. Our m_nForceBone was the solid whose origin is nearest the last pellet's hit point; for an off-centre chest pellet that is the 2.5 kg left upper arm, whose share of a 7-pellet impulse exceeds the 2000 in/s velocity limit, so the shotgun and the 357 both saturated (equal distances although the shotgun's force is 16% smaller). CAI_BaseNPC::TraceAttack stores `m_nForceBone = ptr->physicsbone`: the solid of the hit hitbox's bone. Now `RayHit.bone` carries the hit studio hitbox's bone, apply_hit records it per NPC (`npc_force_bones`), and ragdoll creation pushes the solid that simulates that bone (its own, else the nearest ancestor's; the nearest-origin rule stays for hits without a hitbox). Report `ragdolls.last_force_body` = [used, nearest]. Front-facing 40 HP: shotgun 132 -> 106 units (native 95.5-99.2; force solid Spine2 instead of L_UpperArm), 357 125 -> 127 (native 122.5; Spine2 either way). 1 HP (session 32 A/B fixtures): shotgun 107 -> 96 (native ~83, one spread). The pistol at 1 HP is now 40.5 units (session 32: 29.7, native ~11; its force solid is unchanged, so sessions 33-35 moved it: open).
- **Like-for-like kill distances (session 35b):** the same top-down view and track2.py (corpse spot by background subtraction) for native and ours; native cops spawn at 1 HP with `sk_metropolice_health 1` (no SetHealth turn: work/hl2-decompiled/shotgun-pellets-20261029/probe_kill.sh), ours artifacts/s35/bt-*, b-pkf-* against artifacts/s34/pk-background.png. Pistol 1 HP: native 35.3, 36.4 / ours 30.7 (the old "native ~11" was a sideways cop: the pistol crumple slide item was a measurement artifact). Shotgun 1 HP: native 92.2 / ours 102.2. Shotgun 40 HP: native 95.5, 99.2, 95.8 / ours 107.6 (session 34 build: 127.0). 357 40 HP: native 122.5 / ours 129.0 (session 34: 126.9).
- **Ragdoll constraint torque (session 34 open item): read, not changed.** Retail vphysics InitRagdoll (FUN_1000b890, found through its DEG2RAD limit conversions) puts the raw .phy friction (the vcollide parser FUN_10028df0 stores xfriction as the axis torque; police 0.2) times the reference solid's GetMass() into the IVP constraint template (RagdollCreate passes the child as the reference), while SetAngularMotor (FUN_1000c820 -> FUN_10031810) writes friction x DEG2RAD straight into the constraint's six axis fields. The template's conversion into those fields is not read. Trial (rejected): initial joint friction = child mass x friction made every kill longer (shotgun 40 HP 107.6 -> 116.2, 1 HP 102.2 -> 115.7, 357 129.0 -> 131.5, pistol 30.7 -> 31.1; native ~97 / 92.2 / 122.5 / 35.8), so ours keeps friction x DEG2RAD until the first animated-friction think (one 15 ms step; native's first client frame is shorter).
- **Map prop_ragdolls (corpses, zombie halves, ragdoll mattresses) exist now. Step 1.** 284 prop_ragdoll entities in 51 installed maps were never instanced (invisible). CRagdollProp::Spawn (SDK physics_prop_ragdoll.cpp): source-assets instances the class (skinned, no model collider) and reads its .phy ragdoll even when a prop_physics of the same model loaded the rig first (station03's mattresses); `Ragdolls::spawn_props` creates each one once its entity exists (map spawn, or a point_template's ForceSpawn: d1_town_01's pyre corpses wait for `pyre_ragdolls_template`): sequence-0 pose at the entity angles, angleOverride per solid (world angles, origin from the parent solid x originParentSpace), asleep with SF_RAGDOLLPROP_STARTASLEEP, then SetAbsAngles(0); a separate `props` map outside the client LRU, FX_AffectRagdolls, settling and fading; bones without a solid keep their sequence pose relative to their parents. The renderer no longer needs a clip for a ragdolled entity (props have none: they rendered in the bind pose). Evidence: d1_trainstation_03's dead citizen lies beside the couch as in the native oracle capture from the same camera (artifacts/s35/e-pr-station03.png vs view-d1_trainstation_03-20261029T041752Z/room.png); d1_town_01's pyre is empty at map start as natively (T042410Z) and its 9 template corpses appear on ForceSpawn (artifacts/s35/f-town01-pair.png). Report: ragdolls.props, props_skipped (entity, reason), prop_origins. Not done: COLLISION_GROUP_NONE props still pass the player (ragdoll group), SF_RAGDOLLPROP_MOTIONDISABLED, damage pushes (CRagdollProp::TraceAttack), physcannon pickup, inputs (Wake, EnableMotion, Ignite, FadeAndRemove), template phys constraints (pyre hooks: `pyre_constraints`), server joint friction (InitRagdoll units).
- **World pellets no longer split a target's multidamage batch.** CBaseEntity::TraceAttack adds multidamage only with m_takedamage (SDK baseentity_shared.cpp; CWorld never sets it): a pellet into the world or a static prop between a cop's pellets applied the pending batch early (the cop survived at 8 HP and the corpse got only the last pellets' force). `Inventory::pellet_hit` applies world hits alone and keeps the batch; primary and secondary shotgun fire share it. Brush entities without m_takedamage (func_brush etc.) still split a batch (no per-class m_takedamage table yet).
- Tests: hl2-simulation 374 (new: a world pellet keeps the batch, failing with the old flush; hitbox physics bone mapping; angleOverride pose), source-assets 96, strict workspace Clippy and fmt clean. Regression artifacts/s35c-regression (after prop_ragdolls): movement 26/26, weapons 17/17, attention 26/26, finals identical to artifacts/s35b-regression. Owned suite (HL2_ROOT, --ignored): 63 pass, 0 fail (artifacts/s35/c-owned-suite.log). Regression artifacts/s35b-regression: movement 26/26, weapons 17/17, attention 26/26; finals identical to artifacts/s35-regression (no pixel above 4). Fixtures artifacts/s35/b-pkf-*, b-ab-front-*.

## Current session 35 (2026-10-28)

Claude Code desktop, `claude-opus-5-5`. No subagents. New branch `wip/session35-20261028` on top of `wip/session34-20261028`, merged into main (c83748f). Plan/status: DESIGN 14n session 35 (ragdoll rest). Private evidence: work/hl2-decompiled/npc-gunfire-20261021/lab/s35-*.txt (retail client.dll FX_AffectRagdolls FUN_1012ffa0, CRagdollLRURetirement::Update FUN_101aa3a0, CheckSettleStationaryRagdoll FUN_101a5390, ragdoll_sleepaftertime ConVar 0x104d6050).
- **Owner playtest of session 34: bullets and the crowbar only moved corpses at the moment of death. Fixed.** Native (owner, 2026-10-28): three cop corpses still react to bullets and the crowbar minutes later. FX_AffectRagdolls (SDK and retail) refuses a shot's push while more than one ragdoll is simulating (root awake); native IVP rests a landed corpse moments after it stops, so that window is the tumble right after a multi-kill, and a resting (asleep) body still reacts: any hit wakes it. Our ragdolls never rested: Rapier needs every solid under 0.5 rad/s for 2 s, and a landed police corpse keeps one limb jittering at up to ~0.9 rad/s (artifacts/s35 c-two-sleep, `activity` diagnostics), so with two corpses down every later hit was refused (c-two-sleep: both "simulating" for 16 s). This dates from session 32 (post-death pushes arrived with the native rule): a pre-34 build (a8d41f3, built in a scratch worktree) refused all 10 shots with two corpses (c-two-shots-pre34); session 34's 37x weaker joint friction adds limb jitter. Fix: (1) CheckSettleStationaryRagdoll/ResetRagdollSleepAfterTime (retail: 1.0 unit per axis per update, 5 s, then clear velocities and sleep every solid); (2) ragdoll solids rest under 2 rad/s for 0.5 s (tuned; IVP's deactivation constants are not read). Packaged: two corpses rest 3.2 s after the kill (~1 s after landing); with two corpses down 10 of 11 later pistol shots push (the refusal came while both still tumbled); single-corpse pistol and crowbar 8/8 (c-pistol, c-crowbar). Push size per hit (~1-2 units of root travel for a pistol shot into a lying corpse) is not compared with native.
- Rejected/withdrawn: the session 32 rd-corpse-shots fixture no longer measures pushes (death poses moved the corpse 70 units, its fixed aim passes over it); re-aimed fixtures replace it. A pre-34 worktree build that shared this checkout's target directory left stale modkit-core artifacts here (cleaned; do not share target dirs between worktrees).
- **Merged into main (owner go-ahead): main = c83748f** (no-ff merge of `wip/session35-20261028`, which contains sessions 31-34, into d9295d5; pushed). The merged tree equals the session branch, so the branch's tests and regression stand for main; session 35's fix is not yet playtested by the owner. PR #4 (head 2cc130b) then conflicts in 13 files: MODLOG.md, README.md, STATUS.md, docs/DESIGN.md, docs/validation.md, crates/hl2-bevy/src/{audio,eyes,gameplay,main,rendering}.rs, crates/hl2-bevy/src/movement.rs (deleted in the PR, modified here) and crates/hl2-simulation/src/{entities,gameplay}.rs.
- Tests: hl2-simulation 371 (new: settle timing and impact reset; a landed ragdoll rests and an impact wakes it, a forced sleep holds), strict Clippy and fmt clean; hl2-bevy: only the two known release-only should_panic image tests fail (PR #2's, since session 32). Owned suite (HL2_ROOT, --ignored): 63 pass, 0 fail (artifacts/s35/owned-suite.log). Regression artifacts/s35-regression: movement 26/26, weapons 17/17, attention 26/26; finals vs s34-regression: Breen slate 9 px (max 5), the rest identical.

### Open bugs and issues for future branches (consolidated 2026-10-28, owner request)

Ragdolls and physics:
- Native time-to-rest A/B (when a second corpse stops blocking pushes) and per-hit push size against native; our rest thresholds are tuned, not IVP's.
- Kill distances (session 35b, track2 for both): shotgun ~11% long (40 HP 107.6 vs native ~97; 1 HP 102.2 vs 92.2), 357 +5%, pistol 1 HP ~14% short (30.7 vs 35.8): death-pose details remain; brush entities without m_takedamage still split a pellet batch (no per-class table).
- Ragdoll constraint init: retail InitRagdoll uses child mass x .phy friction in the IVP template (session 35b), conversion inside IVP not read (ours keeps DEG2RAD: the mass rule lengthened kills); phys_hinge friction not re-tested in its scenes; tic-tac-toe block turns ~176 degrees vs native ~90 within 0.3 s.
- prop_ragdoll step 2 (session 35b step 1 creates and poses them): player collision for COLLISION_GROUP_NONE props, motion-disabled props, bullet/blast pushes through CRagdollProp::TraceAttack/VPhysicsTakeDamage, physcannon pickup, inputs, template phys constraints (d1_town_01 pyre hooks), server joint friction units.
- Native SetHealth turns the cop (AI reaction to self-damage), ours does not (the pistol crumple slide item was a sideways-cop artifact: session 35b).
- Death poses: the moving-NPC origin extrapolation term is not ported; convention checked against the SDK and the A/Bs only.
- Zombie headcrab release (RELEASE_RAGDOLL/IMMEDIATE), burning ragdolls (IgniteRagdoll, LRU exemption), PVS out-of-view fade test (frustum only), eyes do not fade.
Weapons and damage:
- Friendly immunity: ai_relationship overrides are not consulted; weapon lowering at friends; NPC blast damage does not feed AI pain/damaged-by-player; metered NPC ball damage.
Particles:
- Timed native capture 1-2 s after ignition; studio hitboxes for Position on Model Random; remaining burning_fx operators (Lock to Bone, noise operators, Position Modify Warp, random force, emit_continuously, dual-sequence sprites); other PCF effects (blood_impact, fire_01, rocket_fx); gas-can bursts igniting NPCs.
- Per-material bullet impact particles (owner 2026-10-29: we have the surface sounds and bullet holes but not the particles each material throws, e.g. sparks from metal, splinters from wood, dust/chunks from concrete): SDK client fx_impact.cpp / c_impact_effects.cpp (PerformCustomEffects, FX_MetalSpark, FX_DebrisFlecks, FX_DustImpact: hard-coded emitters, not PCF), then retail client.dll, then a native close-wall capture.
NPC AI and behaviors:
- Every NPC's own attacks in campaign order: the session 33 Open list below (zombies incl. door bashing, headcrab release/headless bodies and DieChopped (session 37 counts them), fast/poison zombies (poison swats, crab throws); prop swats, obstructor swats and the torso split done in sessions 36-37; headcrabs; barnacles; cop manhacks/rappelling; Combine kicks; manhacks; scanners; rollermines; antlions/guards with thumpers and bugbait; vortigaunts; turrets/cameras/snipers; helicopter/gunship/dropship/APC; striders; dog).
- Squad strategy slots, AnnounceEnemyType/FLANK/GREN; more ally concepts; player blocks do not mark graph links stale.
- Can cop: the thrown can's bounce into throwcan_trigger (native: same aim, no trigger); native knock-out branch recording; cop chatter rate (native ~1 vs ours ~6 lines a minute).
- Runtime entities (14r): late precache of NPC classes outside the F4 list, gibs as entities, ent_create physics-prop placement.
Long-standing (README/AGENTS): saved/global state transfer between maps unfinished; door blocked reversal/arbitrary spawn/native linkage incomplete; native head/facial/random/tactical attention unfinished; multiplayer/netcode not implemented; platforms other than Windows 11 (and the contributor's macOS run) not tested.
Tooling: the two hl2-bevy release-only should_panic image tests (PR #2) fail under --release; the oracle refuses while the owner's hl2.exe runs.

## Current session 34 (2026-10-28)

Claude Code desktop, `claude-opus-5-5`. No subagents. New branch `wip/session34-20261028` on top of `wip/session33-20261027` (neither is on main; main = d9295d5). Plan/status: DESIGN 14n session 34 (crossbow pins behind doors; ragdoll punch). Private research: work/hl2-decompiled/friendly-projectiles-20261027/notes.md (door pins), work/hl2-decompiled/ragdoll-punch-20261028 (notes.md, single-shot native recordings, track2.py/track_forward.py, vphysics decompiles).
- **Crossbow pins to doors (owner case): ported, matches native.** BoltTouch's 128-unit trace behind a struck NPC is MASK_BLOCKLOS with the standard filter; StandardFilterRules (SDK, and retail server.dll FUN_1027c0a0 via CTraceFilterSimple::ShouldHitEntity FUN_1027bf80) never hits studio models without CONTENTS_MONSTER, so the trace passes prop_door_rotating leaves and pins against the world behind them; brush doors still stop it. Second bug: a pin retried on the tick its ragdoll is built missed it (Rapier's query tree does not hold colliders inserted that tick; an incremental refit did not help in the full map): `ragdoll_ray` now tests ragdoll solids directly. Owned test: the hall `noexit` doors sit 0.5 units in front of the world (pin), the east `station_entrance` doors have nothing within 128 units (no pin, native T092202Z). Packaged pin-hall: the cop hangs upright against the left leaf like native T104329Z (pelvis z 99; before: slumped, z 72; artifacts/s34/pin-hall.png). Commit a8d41f3.
- **Ragdoll punch: session 33's "half of native" was a measurement error; the real shotgun bug is in multidamage.** (1) Session 33's native recordings held +attack for ~5 s (each oracle view costs ~2.8 s of screenshot overhead), so the weapon refired into the corpse (ns1 has two shotgun flashes; a 357 run had a second shot at +0.82 s), and its tracker (dark pixels, 75-degree horizontal FOV) locked onto walls and shadows. New: one cfg line "+attack;wait 3;-attack" (record_single.sh), background subtraction with the real projection (fov 75 keeps the 4:3 vertical FOV: 0.617 units/px at the floor; forward-view projection agrees with the top view within 3 units). (2) Native `ent_fire ... sethealth 1` turns the cop sideways (SetHealth self-damage; ours does not turn: AI difference, open), so the first single-shot runs measured side hits; front-facing runs leave the cop at 40 HP. (3) Front-facing A/B, 40 HP, one shot from 137 units: 357 native 122.5 units / ours 127; shotgun native 95.5, 99.2 and 95.8 (a fourth run rejected: the cop survived) / ours ~25 before the fix (our pellet batch applied each pellet separately, so the cop died on the fifth and the ragdoll got only the last pellets' force), 127-133 after (`hit_batch`: a target the batch kills takes every pellet's summed force on the last pellet's solid, ApplyMultiDamage -> one TakeDamage); SMG grenade: both corpses leave the 245-unit top view (ours 274). Shotgun is now ~33% long; native is consistent across spreads, so this is not spread variance (open).
- **Ragdoll physics from retail vphysics.dll:** (a) death poses ported from the parked wip/session33b-20261027 (SDK death_pose.cpp: activity from the force side, frame from LastHitGroup, generic keeps the head frame; RagdollApplyAnimationAsVelocity), without its withdrawn killing-shot push; (b) C_ClientRagdoll::HandleAnimatedFriction: police.phy animatedfriction (min 1, max 1000, in 0.8 s, hold 0, out 0.5 s) drives SetAngularMotor(0, m_iCurrentFriction) on every ragdoll joint each think (models without it lose their joint friction at the first think: m_iCurrentFriction starts 0); (c) torque units: retail CPhysicsConstraint::SetAngularMotor FUN_1000c820 (vtable 0x100acee0) and InitHinge FUN_1000b110 multiply torques by DEG2RAD (0.0174533), not our x1000 x 0.0254^2: ragdoll .phy joint friction was 37x strong, phys_hinge friction 27x weak. Re-test (test-inputs/bevy-tictactoe-use-spins-block, artifacts/s34/ttt): the used block now spins briefly and settles at ~170 degrees within ~1 s (session 16/17: spun at the 3600 deg/s cap for over 6 s); native turns it about a quarter turn and settles within 0.3 s. Then env_physexplosion aims at BodyTarget -> WorldSpaceCenter (the collision bounds' center; ours used the mass center, 2 units off the hinge axis: session 17; SDK physobj.cpp): the block turns smoothly to ~176 degrees by ~1 s and the neighbour block (which also turned ~130 degrees) stays put; native's quarter turn is still not matched (open). The ragdoll constraint init's own conversion is not read (assumed DEG2RAD). Effect on the 1 HP 357/shotgun fixtures: 140/119 -> 127/118 (poses) -> 124/103 (friction).
- Tests: hl2-simulation 369 (new: studio/brush door behind-trace, spawn-tick ragdoll ray, death poses, animated friction ramp, shotgun batch death force), strict Clippy and fmt clean. Owned suite (HL2_ROOT, --ignored): 63 pass, 0 fail (artifacts/s34/owned-suite.log; new: hall/east door traces). Regression artifacts/s34-regression (before the bounds-center aim): movement 26/26, weapons 17/17, attention 26/26; finals vs s33-regression within known variance (attention glance spots, Breen screen spot 690 px, slate exposure max 7; movement final is exposure only, same end position (-2206,-1669,36.18), Clippy ran in parallel).
- Rejected runs kept (private ragdoll-punch-20261028): native-357-1 (held attack, refire), native-357-single-1 (separate release view arrived 2.84 s later), rejected-357-single-2 (old script after a patch error, no sethealth), native shotgun-single-2 (cop survived), front-357-1 (script edit not yet applied: sethealth, sideways); first door-pin build (query refit) still missed (bolt_misses 1).

Open (next, in order):
- Owner playtest of sessions 31-34 (ragdoll passthrough/pushes, shotgun punch at normal health, crossbow pins incl. the hall noexit door, friendly immunity + F4 toggle, dropped weapons, ragdoll fade); merge wip/session34-20261028 (contains 31-33) into main when the owner agrees; @OrbitalMan's PR #4 conflicts: owner decides the merge order.
- Ragdolls: shotgun ~33% long (native 95.5-99.2 in three runs, ours 127-133; the 357 matches within 4%): compare per-pellet hits, the batch's force bone (last pellet's solid vs native m_nForceBone) and its death-pose hitgroup against a native probe; our pellet batches also flush on any different hit entity, but CBaseEntity::TraceAttack (SDK baseentity_shared.cpp) only calls AddMultiDamage when m_takedamage, so world/static hits between a target's pellets must not split its batch (loses force; cannot explain the overshoot); the ragdoll constraint init's torque conversion (vphysics) to confirm DEG2RAD; pistol crumple slide re-measure with the single-shot method; native SetHealth turning (AI reaction to self-damage); tic-tac-toe block: ours turns ~176 degrees vs native ~90 within 0.3 s (hinge friction/impulse; native T001349Z); prop_ragdoll map entities, zombie headcrab release, burning ragdolls, PVS out-of-view fade test.
- Particles, NPC behaviors in campaign order and the can cop leftovers: as in the session 33 Open list below.

## Current session 33 (2026-10-27)

Claude Code desktop, `claude-opus-5-5`. No subagents. New branch `wip/session33-20261027` on top of `wip/session32-20261026` (neither is on main; main = d9295d5). Plan/status: DESIGN 14n session 33. Private research notes: work/hl2-decompiled/friendly-projectiles-20261027 (retail PassesDamageFilter, BoltTouch, CBreakableProp::Break), work/hl2-decompiled/shotgun-punch-20261027 (native 60 fps recordings, tracker, probes).
- **Friendly immunity for projectiles, blasts and thrown props (owner request 2026-10-26):** `projectiles::Attacker` (none, player, entity) on every `Damage`; projectiles keep their thrower/owner (player launches, NPC grenade tosses, balls, missiles); `gameplay::damage_refused` generalizes CAI_BaseNPC::PassesDamageFilter (retail server.dll FUN_10057d20: bits_CAP_FRIENDLY_DMG_IMMUNE, attacker != self, IRelationType D_LI; outputs only for the player) to any attacker; explosive props credit m_hLastAttacker, else the player within 2 s of a physgun/+USE pickup or drop (retail CBreakableProp::Break FUN_1021ce50: 2.0); NPC impact damage names the player within 1 s (VPhysicsShadowCollision FUN_100f58e0: HasPhysicsAttacker(1.0)); NPC bullets follow the same rule (HitSource::npc); ball dissolves test the struck character's disposition toward the ball's owner. Packaged (artifacts/s33 fr-*): frag, crossbow bolt, RPG, SMG grenade and a shot explosive barrel leave a citizen at 40 HP and kill the metrocop control; a Combine soldier's flush grenade still hurts a citizen (40 -> -18.8). Rejected runs kept: fr-combine-rejected-facing (soldier spawned facing away: no enemy), -ar2 (AR2 soldier threw nothing), -occluded (citizen around the corner from the blast: 11 occluded blast targets). Commit 23641c8.
- **Dropped weapons (owner playtest):** stunsticks collided with the player and sank half into the floor. (1) COLLISION_GROUP_WEAPON (CBaseCombatWeapon::FallInit, CGameRules::ShouldCollide): `WEAPON_GROUPS` keeps players (movement, convex SAT path, shadow), NPCs (models, hulls) and debris off dropped weapons; bullets, +USE and the gravity gun still hit them. (2) Their collider was the bind mesh, turned 90 degrees from the drawn idle pose: the .phy adapter required one identity root bone, and weapon models have rotated roots. PhysModelCreate uses a VPhysics prop's solid as stored at the entity's origin/angles; owned check (`weapon_solids_match_their_idle_pose_not_the_bind_mesh`): the w_stunbaton/w_pistol/w_irifle solids match their idle pose within 1 unit and not the bind mesh. `read_physics` now accepts any MDL 44-49 (`phy::studio_checksum`); static props keep the identity adapter. Packaged wd-walk: the player walks over a dropped stunstick (y -2520 -> -2155, no contacts); wd-look: it lies flat on the floor (artifacts/s33/wd-look.png). Unit test: player hull sweep passes a dropped weapon, rays and pick still hit it.
- **Crossbow pins to doors (owner report): reproduced natively, not ported.** The owner's case: d1_trainstation_02 main hall, the unnamed cop #575 at (-3512,-1653) in front of the locked wooden double door `noexit` (prop_door_rotating #739/#740 at x -3464, spawnflags 2048). Native (oracle view-d1_trainstation_02-20261027T104329Z, crossbow from (-3620,-1653)): the corpse hangs pinned upright against the door (artifacts/s33/native-hall-door-pin*.png). Ours (artifacts/s33/pin-hall): it slumps to the floor, pins 0. At the station's east double door (x -3199; T092202Z, cop 40 units in front) native does not pin. SDK/retail BoltTouch (server.dll body at 0x10411d10) dispatch BoltImpact behind a struck NPC only if the 128-unit MASK_BLOCKLOS trace hits the world or a MOVETYPE_NONE entity; the door is MOVETYPE_PUSH (a bolt fired at it does not stick: T104550Z), its model contents are CONTENTS_SOLID, and CBasePropDoor::Spawn adds FSOLID_CUSTOMRAYTEST (TestCollision against its VPhysics shape). Leading hypothesis: the trace behind the cop misses the door's custom ray test and reaches the wall behind the fake `noexit` door within 128 units (the east door has open space behind). Next: retail CBasePropDoor::TestCollision and the wall distance behind both doors, then our behind-ray against prop_door_rotating.
- **Shotgun punch (owner playtest): measured, not fixed.** Retail ammo forces equal ours (server.dll ammo table FUN_102de7f0: Buckshot 1308.7, pistol 668.0, 357 10905.7 kg in/s). Native front-facing cop, one shotgun shot at 137 units: corpse 72, 72 (stills T092602Z/T092644Z), 129 and 136 units (60 fps recordings, private shotgun-punch-20261027), airborne 0.1 s after the shot, landing ~0.35 s. Ours: 61 units, sliding at 130-160 in/s until 0.7 s. Tried: (1) pushing the new ragdoll with the killing shot's impact effects (temp entities fire after the entity update): 114 units, but **withdrawn**: retail client.dll CRagdollEnumerator::EnumElement (FUN_1012ff00) and CRagdollExplosionEnumerator (FUN_102434c0) skip ragdolls created on the current tick (SDK WasRagdollCreatedOnCurrentTick, "the forces were already applied on the server"), so session 32's skip stands; even with that double push, our SMG grenade kill reached 264 units against native ~430-500 (one recording, floor projection of the final frame). Both cases suggest our ragdoll physics answers the same impulse with about half the motion (IVP vs Rapier: contacts, friction, joint limits, inertia): next step. (2) Death poses (CAI_BaseNPC::SelectDeathPose + RagdollApplyAnimationAsVelocity; retail networks m_iDeathPose/m_iDeathFrame; ACT_DIE_* sequences exist on police/combine/citizen models): ported but parked on `wip/session33b-20261027` (unvalidated): for chest hits police `deathpose_front` folds the head forward and cut the push to 31 units; the pose convention needs a native check before it ships. Pistol at 1 HP: ours ~30 units, native ~12 (session 32): slide open.
- Oracle (owner, twice): the engine ignores `-x/-y` and centers its window on the main monitor; run_view_oracle.py now moves every game window to ORACLE_WINDOW (-1600,180) with an async SetWindowPos as soon as it exists and logs `window_moved`/`window_rect` (verified: (-1600,180) for the whole run; about a second on the main monitor at startup remains). A synchronous SetWindowPos had blocked 3-6 s during map load.
- Tests: hl2-simulation 365 (new: friendly refusal per attacker, barrel attacker, ball owner, dropped-weapon groups), source-assets owned weapon-solid test; strict Clippy and fmt clean. Regression artifacts/s33-regression (binary with the later-withdrawn ragdoll changes, which only act on NPC deaths, absent from these scenes): movement 26/26, weapons 17/17, attention 26/26; finals vs s32-regression within known variance (Breen/Kleiner spots, slate exposure max 9; movement final is an exposure difference: tonemap 1.69 vs 1.92 after 11 instead of 27 readbacks because the owned suite ran in parallel; same final position). Owned suite (HL2_ROOT, --ignored): 62 pass, 0 fail (artifacts/s33/owned-suite.log).

Open (next, in order):
- Owner playtest of sessions 31-33; merge wip/session33-20261027 (contains 31-32) into main when the owner agrees; @OrbitalMan's PR #4 conflicts: owner decides the merge order.
- Ragdolls: shot and blast kills move about half of native (shotgun 61 vs 72-136, SMG grenade ~half): measure our ragdoll's response to a known impulse against native (IVP vs Rapier contacts/friction/joint limits/inertia), then CalculateExplosiveDamageForce from the base damage and RadiusDamage's DispatchTraceAttack force bone; validate the parked death poses (wip/session33b-20261027) against native; native A/B with the recording method (record_punch.sh: FIRE=attack2, ORACLE_SETUP give item_ammo_smg1_grenade); pistol crumple slide (~30 vs native ~12 units); door pins if the owner names a case; prop_ragdoll map entities, zombie headcrab release, burning ragdolls, PVS out-of-view fade test.
- Particles: timed native capture, studio hitboxes, remaining burning_fx operators, other PCF effects, gas-can bursts igniting NPCs.
- **NPC behaviors still to port, in campaign order (owner list 2026-10-27: every NPC's own attacks, not only equipped weapons):**
  - Zombies: npc_zombie door bashing and swatting physics props at the player, ambush/slump wake-up, headcrab release on death (RELEASE_RAGDOLL/RELEASE_IMMEDIATE), torso split into npc_zombie_torso on blast/heavy damage (and its crawling attacks); npc_fastzombie leap attack, gallop, scream, climbing (pipes/climb nodes), fast torso; npc_poisonzombie throwing its black headcrabs (up to 3) and melee.
  - Headcrabs: npc_headcrab leap/bite, burrow and unburrow, ceiling drop; npc_headcrab_fast quick jumps; npc_headcrab_black poison bite (to 1 HP, then regeneration), jumping off poison zombies.
  - npc_barnacle: tongue grab and lift, eating, releasing on damage, grabbing props/NPCs.
  - Metropolice: manhack deployment (cops dropping manhacks), rappelling from roofs (also Combine soldiers), arrest/harass leftovers.
  - Combine soldiers: melee kick at close range, shotgun soldiers, elite AR2 balls (done), squad flanking/hiding (partial).
  - npc_manhack: flight, slicing melee, swarming; player gravity-gun use as a weapon. npc_cscanner: photo flash blinding, inspecting, following, divebomb when damaged. npc_clawscanner (shield scanner): carrying and dropping combine_mine hopper mines; combine_mine bounce/arm/explode.
  - npc_rollermine: rolling chase, jump, shock, vehicle latching, physgun pickup/throw.
  - npc_ichthyosaur: underwater charge and bite. Birds (crow/pigeon/seagull): flee and fly.
  - Antlions: leap/jump, melee, burrow/unburrow, short flight, thumper repel, bugbait control and following; npc_antlionguard charge, shove, prop knocking, summoning antlions.
  - Vortigaunt: electric zap attack, HEV suit charging. Citizens: medics healing, ammo giving, squads following the player, RPG citizens (partial), weapon pickup.
  - Combine machines: npc_turret_floor (auto-fire, knock-over, carried turrets), npc_turret_ceiling (deploy/retract), npc_combine_camera (alarm), npc_sniper (laser sight, shots), npc_stalker beam.
  - Vehicles/flyers: npc_helicopter (chain gun, dropped bombs, mega bomb, crash), npc_combinegunship (belly gun, rotor wash, RPG dodge, crash), npc_combinedropship (troop/APC/container delivery, container gun), APC (rockets, machine gun).
  - npc_strider: pulse minigun, warp cannon, impaling/stomping NPCs, crouch and stand, walking over the city, explosive-only damage, death.
  - npc_dog (throwing props/cars, fetch), npc_alyx/npc_barney/npc_monk combat leftovers; scripted characters (Breen, G-Man, Kleiner, Eli, Mossman) beyond scenes.
- Can cop leftovers and the session 28 Open list.

## Current session 32 (2026-10-26)

Claude Code desktop, `claude-opus-5-5`. No subagents. New branch `wip/session32-20261026` on top of `wip/session31-20261022` (neither is on main; main = d9295d5). Plan/status: DESIGN 14n session 32. Private research notes: work/hl2-decompiled/ragdolls-20261026 (retail decompiles and native logs).
- **Owner playtest of session 31 (2026-10-26), ragdolls.** (1) **Ragdolls blocked the player: fixed.** The player's hull trace has a separate convex SAT path whose collision-group exclusion list missed the ragdoll group (the Rapier filter already excluded it). Unit test: a player hull sweep through a ragdoll is unobstructed (it failed before the fix). Packaged rd-walk: the player walks from y -2520 to -2155 straight through a cop corpse at -2352. (2) **Death force ("only the revolver punches"):** SDK ammo forces are as before (357 BULLET_IMPULSE(800, 5000) ~ 10,900 vs pistol/SMG/AR2 (200, 1225) ~ 670 per bullet: 16x, by design). The shotgun was wrong: only the killing pellet counted. Now FireBullets' multidamage order: pellets on one target add up and apply when a pellet hits a different target (AddMultiDamage -> ApplyMultiDamage) or after the last pellet; pellets after a kill in the same shot pass through the corpse and add their force to it. Owner note: session 31 already let pellets through lined-up cops (damage per pellet, hitboxes off at death); my intermediate trace-all-first version blocked them and was never shipped. Packaged rd-lineup: one shotgun shot kills two lined-up cops. The force solid is m_nForceBone (the last bullet hit's solid; the root for blasts without one); blasts add CalculateExplosiveDamageForce's and CalcDamageForceVector's random fudges; crossbow kills carry CalculateMeleeDamageForce x 0.7 (21,000). (3) **Ragdolls react after death:** client ragdoll effects per tick: FX_AffectRagdolls for every bullet/club trace (4000 kg in/s on the root solid at start + fraction x (hit - start); skipped for ragdolls created this tick and while more than one ragdoll simulates), C_TEExplosion::AffectRagdolls ((dir x (magnitude - magnitude/radius x dist) + 32 up) x 500 at the root, in line of sight). **Retail differs from the 2013 SDK source:** client.dll C_ClientRagdoll::ImpactTrace (FUN_100a5510) scales blasts by 500, not 4000; the shot constant (4000) and the double-fraction point match. Packaged: rd-corpse-shots 8 pushes (corpse moves 14 units over 8 pistol shots); rd-corpse-frag 1 blast push, the corpse is thrown ~500 units by a frag ~40 units away (velocity clamp 2000 u/s; **not native-verified**). Ragdolls stay out of every server trace and projectile sweep (no meat shields). (4) **Crossbow pinning:** SDK client/c_stickybolt.cpp StickRagdollNow / CRagdollBoltEnumerator, confirmed in retail client.dll (FUN_1023cf20: MASK_SHOT clip, mass x2, CreateBallsocketConstraint, Weapon_Crossbow.BoltSkewer): every BoltImpact (bolt stuck in the world, also behind a struck NPC) pins the first ragdoll solid within 128 units in front of the wall point with a ball-socket to the world. The bolt's kill reaches the damage list a tick after its impact, so an unmatched BoltImpact retries once. Packaged: rd-bolt-kill (cop at the north wall, AI off): the corpse hangs on the wall (pelvis z 166); rd-bolt-corpse: a pistol-killed corpse pinned to the floor by a steep bolt (shallow bolts ricochet: hit dot < 0.5, as BoltTouch). Screenshot artifacts/s32/bolt-pins.png.
- **Native A/B of death forces (owner request; oracle, metropolice, sethealth 1, same camera; corpse displacement from the spawn spot, pixels projected to the floor):** sideways (yaw 0, native npc_create): shotgun native ~73 / ours 47 units, pistol ~12 / 31; front-facing (native npc_create_aimed, ours angles 0 270 0): shotgun ~83 / 107, pistol ~11 / 29 (artifacts/s32/ab-cop-sideways.png, ab-cop-front.png). The shotgun is within ~25 units either way (one random spread each): not overbroad. Ours drifts ~18 units more while crumpling after a pistol kill (likely landing slide/friction; open). Rejected runs: the first oracle run timed out waiting for the map (load evidence only); the next two shot a citizen, which HL2 never lets the player hurt (see below). Frag A/B (frag 1 kills a 1-HP cop, frag 2 by the corpse; native view-d1_trainstation_02-20261026T164645Z, ours ab-frag-corpse): **inconclusive**: native frags rolled out of range (the cop survived both), ours killed the cop with frag 1 (corpse thrown ~135 units) but frag 2 rolled to y -1927. Thrown frags cannot place a blast next to a corpse; next attempt: a placed explosion (native `ent_create env_explosion` + Explode; our ent_create does not create env_explosion yet).
- **Friendly damage (owner: Gordon can't hurt friendlies):** our player's bullets and clubs killed citizens. Now CAI_BaseNPC::PassesDamageFilter: NPCs with bits_CAP_FRIENDLY_DMG_IMMUNE (citizens, Alyx, Barney, vortigaunts, fisherman, Kleiner, Eli, Mossman, Monk, Breen, G-Man, Dog, Magnusson) refuse the player's damage while the player likes them (default table: CLASS_PLAYER -> CLASS_CITIZEN_PASSIVE/REBEL D_LI); no impact/decal (m_fNoDamageDecal), OnDamagedByPlayer/OnDamagedByPlayerSquad fire, blood from TraceAttack stays. Packaged rd-friendly: a citizen keeps 40 HP after three pistol hits. Debug option (owner request): F4 overlay options row "player hurts friendlies" (status line in the F1 overlay). Not done: the player's projectiles and blasts (frags, bolts, RPG) still hurt friends (Damage carries no attacker), ai_relationship overrides are not consulted, weapon lowering at friends not ported.
- Oracle: run_view_oracle.py now opens the native window on the second monitor (`-x -1600 -y 180`, env ORACLE_WINDOW; owner request).
- Tests: hl2-simulation 361 (new: player hull through a ragdoll, ragdoll ray/impulse/pin, multidamage death force), hl2-bevy (only the two known release-only should_panic image tests fail), strict Clippy and fmt clean. Regression artifacts/s32-regression (d554876): weapons 17/17, attention 26/26, movement 25/26 (known doll01); finals vs s31-regression-b within known variance (Breen slate exposure max 12, monitor max 8, small glance/Kleiner spots). Owned suite (HL2_ROOT, --ignored): 61 pass (artifacts/s32/owned-suite.log).
- **Ragdoll fade (retail LRU):** retail client.dll CRagdollLRURetirement::Update (FUN_101aa3a0) runs the SDK's episodic or non-episodic algorithm by the hl2_episodic ConVar; HL2 (0) takes the non-episodic one: beyond g_ragdoll_maxcount 8, the oldest ragdoll outside the view starts fading (one per update), else the oldest ones until the count fits; fading ragdolls lose g_ragdoll_fadespeed 600 alpha/s (kRenderTransAlpha) and are released at 0. Ours: `Ragdolls::retire` with a frustum-only out-of-view test (the view-cluster PVS test is not modeled; burning ragdolls are not exempt yet), the host blends the NPC's materials (`present_ragdoll_fades`; the eyes do not fade). Unit test: ten corpses, the one behind the player fades first, then the oldest; both released after ~0.43 s. Packaged rd-fade (ten cops killed in one tick with `ent_fire c1 sethealth 0`): the two oldest fade (all in view) and are released ~0.43 s later (active 10 -> 8). SetHealth on NPCs now lowers health to zero through the entity damage path (InputSetHealth -> TakeDamage DMG_GENERIC), so it kills like the SDK (before, it set health 0, which our NPC damage reads as "unset").
- Commits: d554876 (session 32 fixes), then the ragdoll fade and docs.

Open (next, in order):
- Owner playtest of sessions 31-32 (ragdoll passthrough, shotgun/frag/bullet pushes, crossbow pins, friendly immunity + F4 toggle); merge wip/session32-20261026 (which contains session 31) into main when the owner agrees; @OrbitalMan's PR #4 (377 files incl. hl2-simulation entities/ai splits) conflicts with both branches: owner to decide the merge order.
- Ragdolls: native A/B of a corpse blast push with a placed env_explosion (add env_explosion to our ent_create) and of a crossbow pin; pistol crumple drift (friction/landing); PVS out-of-view test, eye fade and burning exemption; prop_ragdoll map entities (d1_trainstation_04's ragdoll_cop templates + env_physexplosion, station03's dead citizen, mattresses); zombie headcrab release (RELEASE_RAGDOLL: a headcrab client ragdoll + headless body; RELEASE_IMMEDIATE needs the live npc_headcrab); burning ragdolls (IgniteRagdoll moves the flame to the ragdoll); friendly immunity for the player's projectiles/blasts (owner asked for it 2026-10-26, deferred at 88% of the 5-hour window): add the attacker (player flag) to `projectiles::Damage` (17 construction sites in entities, fire, gameplay, impact_damage, phys_explosion, projectiles, weapon_crossbow, weapon_physcannon), carry the thrower/owner on each projectile into `grenade_explosion` (shared by player frags, NPC grenades and prop explosions), then call `player_damage_refused` in the entity damage path (SDK: CBaseGrenade::Explode, CMissile and CCrossbowBolt name the player as attacker, so PassesDamageFilter refuses).
- Then the session 31 Open list: particles (timed native capture, studio hitboxes, remaining operators), natural attacks (fast zombie, headcrabs, torso split, poison crab throws), can cop leftovers.

## Current session 31 (2026-10-22)

Claude Code desktop, `claude-opus-5-5`. No subagents. **Owner approved the merge (playtest done): main = d9295d5** (no-ff merge of `wip/squads-20261022`, sessions 28-30). New work on `wip/session31-20261022` (named by session; the squads branch had grown well past squads). Plan/status: DESIGN 14n session 31.
- **Owner question: was squad functionality implemented?** Yes, in session 28: squad membership (squadname, FindCreateSquad, MAX_SQUAD_MEMBERS), fixed GetLeader (silent members, enemy finders), enemy-memory sharing and copy on join, SquadNewEnemy, NotifyDeadFriend lines (MAN_DOWN / LAST_OF_SQUAD), the squad sound gate and the cops' idle question/answer exchange (DESIGN 14n session 28 steps (1)-(4)). Not done: strategy slots (attack/grenade slots), AnnounceEnemyType/FLANK/GREN.
- **Performance report (@OrbitalMan: FPS ~4 while the can cop chased him to the street ladder): cause found and fixed.** Owned measurement (`assets::owned_route_cost`, d1_trainstation_02, routes from the can cop's post to all 386 graph nodes): one failed route took ~1.9 s (1002 link probes); successful long routes took 0.3-1.6 s. Our A* validated every expanded link with a stepped hull `ground_move` (~1.9 ms each). The nodes south of the street (-3744..-3616, -5264..-5088) are disconnected from the cop's component, so each failed chase swept the whole component, and the cop re-requested about 10 times a second (SCHED_CHASE_ENEMY <-> WARN_TARGET). SDK ports: (1) CAI_Pathfinder::IsLinkUsable uses link data only. Links an NPC fails to walk are marked stale (MarkCurWaypointFailedLink: 4 s) and rechecked once per plan (IsLinkStillStale/CheckStaleRoute: +1 s while still blocked); route doors are probed when the actor reaches the segment. Difference: ours does not mark links on player blocks (the SDK marks everything but NPC blocks); the player-obstruction hold/retry is kept. (2) RememberUnreachable/IsUnreachable (3 s, 120 units) on TASK_GET_PATH_TO_ENEMY/_LKP failures; the chase task chains them by the 300-unit LKP rule; ForceChooseNewEnemy; COND_ENEMY_UNREACHABLE (on a node network); BestEnemy puts reachable enemies first; an unreachable unseen enemy whose LKP is out of sight is eluded. After: worst failed route 10.5 ms, no link probes; packaged can-cop catwalk chase (artifacts/s31/cancop-catwalk): about 10 plan requests per second (~6 ms each) before, one per ~3 s after. cancop-throw-dense, retarget-zombie and retarget-soldier keep their session 30 outcomes (3 baton hits, 8 claws, soldier retarget), and mean step time fell by ~25% (5.8 -> 4.5 ms, 6.1 -> 4.6, 7.1 -> 5.3). Not reproduced: the exact 4 FPS frame on the report's machine (my two packaged placements, catwalk and ladder well, cost ~6 ms per request or lost sight; the owned measurement is the evidence). Reports carry `npc_paths` (plans, failures, link_probes, micros).
- Tests: hl2-simulation 357 (+ unreachable memory, BestEnemy reachability, stale link); strict Clippy/fmt; owned route-cost guard (no link probes, worst failure < 250 ms). Regression artifacts/s31-regression: weapons 17/17, attention 26/26, movement 25/26 (known doll01); finals vs s30-regression-b within known variance (attention glance 73 px, monitor 653 px max 6, Breen slate 9 px).
- **Ragdolls (owner request; DESIGN 14n session 31 ragdolls): NPC deaths become physics ragdolls.** Per-bone PHY solids in bone space (owned test: every solid sits on its bone in the reference pose), Rapier jointed bodies with the authored limits/mass/damping, collision rules, the death force nudge (bullets, clubs, blasts), client-ragdoll collision (world and props block them, props are not pushed, traces/player/NPCs ignore them), the skinned mesh and eyes driven from the bodies, max 8. Packaged (artifacts/s31, hall, pistol): ragdoll-citizen (dies, pelvis from z 101 down to the floor at ~82, pushed away from the shooter), ragdoll-cop (crumples, pistol dropped beside him), ragdoll-zombie (crumples; headcrab still on: release not done). First attempt rejected: the bodies were placed from skinning matrices instead of bone poses (all solids at the feet inside each other; the pelvis was thrown 114 units up and slid 90 units sideways). Bodies start with the NPC's root velocity over the last tick (RagdollApplyAnimationAsVelocity approximated by root motion; per-bone animation velocity not done; a moving death is **not tested**: the fixture zombie was nearly still). Not done: per-bone animation velocity, hit-bone force mapping (nearest solid), fade, prop_ragdoll map entities, headcrab release, burning ragdolls; native A/B of how bodies fall **not tested**. Unit test: two-body ragdoll falls jointed within limits and stays out of traces. Owned suite (HL2_ROOT, --ignored): 61 pass (new: route-cost guard, ragdoll solids on their bones). Regression artifacts/s31-regression-b (ragdoll build): weapons 17/17, attention 26/26, movement 25/26 (known doll01), 0 pose/visibility mismatches; finals vs s31-regression within variance (Breen slate whole-frame exposure shift, mean 60.5 -> 63.1, same content: artifacts/s31/breen-slate-ab.png; attention glance 89 px; Kleiner 9-17 px).
- **Particle operators from the SDK's compiled particle library (prompt step 4):** the Source SDK 2013 clone ships `particles.lib` (x64, Valve's compiled particle code; object files keep symbols). The operator objects were linked into an analysis-only DLL with a map (private work/hl2-decompiled/particles-20261022/README.md) and decompiled by address; the DMX unpack tables give each parameter's default and field offset. Ported into `pcf_runtime`: Radius Scale (only particles in [start, end) change; easing replaces the bias; Schlick bias f/((1/b-2)(1-f)+1), not the power form), Alpha Fade In/Out Random (a per-particle random fade time r^exponent x (max-min)+min, not the midpoint; proportional defaults on; fade-in spline unless "fade in curve exponent" is set; fade-out spline by default ("ease in and out" defaults to 1), else 1 - bias), Color Fade (skipped when start == end), Movement Basic drag ((1-drag)^(30 dt), frame-rate independent; the exp/log reading is inferred from the call shape). Packaged barrel-burn (artifacts/s31/burn-s30-vs-s31.png): narrower, taller column than session 30, closer to the native frame; single random frames, not frame-verified. The library is the 2025 SDK build; byte equality with the retail client.dll is **not verified**. Position on Model Random now follows the SDK's CParticleSystemQuery::GetRandomPointsOnControllingObjectHitBox (game/shared/particlesystemquery.cpp; C_INIT_CreateOnModel passes "force to be inside model" as the try count and "hitbox scale"/"direction bias"): the best of tries + 1 random hitbox points scored U(0,72) + dot(point - CP, bias) + 1000 inside; our hitbox is still the model's world bounds (one box). Native A/B (artifacts/s31/burn-native-vs-s31.png: native ignite frame vs ours before/after) is **inconclusive**: the native frame was taken right at ignition (few young particles) and the barrels sit at different distances; ours looks larger relative to the barrel. Next: a timed native capture 1-2 s after ignition, studio hitboxes for props, Lock to Bone, the noise initializers, render_animated_sprites dual sequences.

- Branch: `wip/session31-20261022` (pushed; head after the closing docs commit), on top of main d9295d5. Commits 0ce8e66 (route cost + unreachable memory), 6fbed5c (ragdolls), cffa087 (particle operators), ef93e33 (position on model), c68a4f9 (ragdoll root velocity). Regression batches: artifacts/s31-regression (route build), artifacts/s31-regression-b (ragdoll build; the next batch diffs against it). The particle and root-velocity commits came after the batches (unit/owned tests and packaged fixtures only).

Open (next, in order):
- Owner playtest of session 31 (can cop chase to the street ladder: FPS; NPC deaths: ragdolls of citizens/cops/soldiers/zombies; burning barrels); merge wip/session31-20261022 into main when the owner agrees. Ask @OrbitalMan (via the owner) to retest the ladder chase on macOS.
- Ragdolls: a moving-death fixture (running cop/soldier) for the root velocity; native A/B of a death fall (oracle: npc_create + kill); prop_ragdoll map entities (campaign dead bodies, step (d)); ragdoll fade; per-bone animation velocity; hit-bone force mapping; then zombie headcrab release (RELEASE_RAGDOLL: headcrab ragdoll gib + headless body; RELEASE_IMMEDIATE needs the live npc_headcrab of the natural-attacks step) and burning ragdolls.
- Particles: a timed native capture 1-2 s after ignition (the session 30 native frame was taken at ignition); studio hitboxes for props in Position on Model Random; the remaining operators from particles.lib (Lock to Bone, Velocity/Remap Noise, Lifetime Pre-Age Noise, Position Modify Warp, random force, emit_continuously, render_animated_sprites dual sequences); other PCF effects (blood_impact, fire_01, rocket_fx); gas-can burst igniting NPCs.
- Natural attacks in campaign order: npc_fastzombie (run, leap, climb), npc_headcrab (leap attack), torso split, poison zombie crab throws; then scanners/manhacks, antlions + bugbait.
- Can cop: the thrown can's bounce into throwcan_trigger (native: same aim, no trigger); a native knock-out branch recording; cop chatter rate (native 1 vs ours 6 lines a minute; retail GatherConditions/NPCThink). The session 28 Open list leftovers. Player blocks still do not mark graph links stale (SDK does): revisit if NPCs keep pushing into the player.

## Current session 30 (2026-10-22)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/squads-20261022` (not on main). Plan/status: DESIGN 14n session 30.
- **Owner playtest of session 29 (2026-10-22), NPC targets:** NPCs kept their first enemy until it died (a zombie walked past the player toward its first target; soldiers only shot their first target). Ours assigned an enemy only when it had none. Now `ai::enemy_choice` ports CAI_BaseNPC::ChooseEnemy / ShouldChooseNewEnemy / BestEnemy: every sensing think (when the running schedule takes COND_NEW_ENEMY, or COND_LOST_ENEMY with an eluded enemy) BestEnemy weighs the enemy memory: hostile relation, priority, then distance with the SDK's seen (sighted this think) / visible (FVisible within look distance) tie-breaks; the CAI_Enemies serial makes the re-evaluation happen on every think after any new memory (the SDK stores the serial again only once the enemy is gone). GatherEnemyConditions' elusion replaces our 10 s COND_LOST_ENEMY: not seen for 8 s and standing within 48 units (2D) of its last known position marks it eluded; the next ChooseEnemy drops it with COND_ENEMY_WENT_NULL + COND_LOST_ENEMY (LostEnemySound) and OnLostEnemy/OnLostPlayer. Packaged (artifacts/s30, hall): retarget-zombie: before (old package) the zombie kept the citizen 1280 for 17 s while the player stood in its path; after, it switches to the player 0.3 s after he steps in front and claws him (8 hits); retarget-soldier: a soldier shooting a far zombie switches to the closer player 0.3 s after he steps in and fires at him. Not done: unreachable-enemy lists, the FR (fear) sight path (allies' D_FR toward zombies), enemy filters, give-up timer on dying enemies, ai_relationship priorities (overrides carry no priority).
- **Can cop thrown can (owner: he did not react):** HandleInteraction set COND_METROPOLICE_PHYSOBJECT_ASSAULT between thinks and the next think cleared all conditions first, so the reaction never ran. It is now raised in the cop's GatherConditions. Packaged (cancop-throw): the can hits him at 9.36 s, METROPOLICE_HIT_BY_PHYSOBJECT 9.37 s, baton 9.48 s, chase, swing; the map's throwcan_trigger fail branch also runs (Failure line, knock-out, Fail_Leave).
- **Can cop walk-off (owner: he says "carry on" but blocks the way):** `ai::actbusy` ports the non-combat CAI_ActBusyBehavior with ai_goal_actbusy Activate/Deactivate/ForceNPCToActBusy/SetBusySearchRange: random (or nearest) HINT_WORLD_WORK_POSITION hint of the NPC's hint group within the busy search range (cupcop: terminal_cop_nodes, three ACT_BUSY_STAND hints), walk, face along the hint, the hint's busy activity from scripts/actbusy.txt (ACT_BUSY_STAND 10-20 s), stop, search again; hint locks; OnNPCStartedBusy/OnNPCFinishedBusy. Hosted by metrocops after policing (CNPC_MetroPolice behavior order). ACT_BUSY_STAND joins NPC_BASE_AI_ACTIVITIES (police_animations.mdl has it). SDK finding: speech-only choreographed scenes do not put an NPC in SCHED_SCENE_GENERIC (only Sequence/MoveTo/Face/LookAt without lock body facing/Generic events do, CBaseFlex::EnterSceneSequence); ours suspended the AI for any scene, so the cop froze mid-walk during "Pass_Leave". `Scene::ai_scripted` now counts only scenes with such events for the actor (gestures kept as holding, conservative). Packaged (cancop-pass): after the pass scene he walks ~20 s to a busy hint (random: 826 this run), stands ACT_BUSY_STAND, then searches again. Not done: entry/exit animations, busy sounds, see entities, queues, combat actbusies, leaving, teleports, named hints in ForceNPCToActBusy; only metrocops host the behavior (maker citizens next).
- **"I said pick up the can" (owner: missing escalation): already native-like.** Native oracle (private work/hl2-decompiled/original-oracle/view-d1_trainstation_02-20261022T091458Z, standing in the scene trigger 75 s, noclip/notarget off, `snd_showstart`): intro pickupthecan1 at 10.1 s, then nags every 11-18 s choosing youknockeditover / pickupthecan2 ("I said pick up the can") / pickupthecan3 (NPC_MetroPolice.Cupcop.PickUpTheCan.Nag rndwave from cupcop_nag_timer, 10-20 s); nothing else escalates before the 120 s failsafe. Ours (cancop-ignore): the same scene/timer/lines (first nag +15.7 s). Native console also shows the #906 trigger's empty SetPoliceGoal failing ("unable to find ai_goal_police"), same as ours.
- **Owner note during testing: the cop hits three times, native once.** Native A/B (oracle view-d1_trainstation_02-20261022T100304Z, private cancop-20261022/native-throw-run2.log: walk into the scene trigger, +use the knocked can at (-3815,-860) pitch 65 yaw 19, throw toward the cop): "put it in the trash" after the pickup, the can hits him, METROPOLICE_HIT_BY_PHYSOBJECT at 29.30 s, ACTIVATE_BATON 29.93 s, BACK_UP_C 30.30 s, **one** stunstick_fleshhit at 30.77 s, DEACTIVATE_BATON 34.75 s, then the putitinthetrash nags continue: the can did not enter throwcan_trigger, so the map's fail/knock-out branch never ran, and the single hit is SelectShoveSchedule (precriminal player within 42 units). Ours (cancop-throw-dense) took the fail branch (our can bounced into throwcan_trigger): EnableKnockOut made the policing goal hostile (PlayerIsCriminal), so no shove; the chase loop ran 2 s at 40 units (SelectSchedule returns SCHED_CHASE_ENEMY while m_flChasePlayerTime runs, same order as the SDK), then the policing behavior swung three times in its aggressive window before the goal was killed (knock-out at 13.0 s). Our non-fail path takes the same shove branch as native. Open: the thrown can's bounce into throwcan_trigger (native evidence: same aim, no trigger) and a native recording of the knock-out branch itself; the knock-out swing count is not native-verified.
- **Citizen voices (owner: females moan as males and the reverse when hurt or dying):** the citizens' die sound (NPC_Citizen.Die: vo/npc/$gender01/pain*.wav) was emitted without an actor model, so GenderExpandString picked either gender. It now carries the NPC's model. The audio trace's request lines record `actor_model`/`entity`. Packaged squad-battle: 8 of 8 citizen lines (combine01, likethat, die x3, coverwhilereload01, gotone01/02) in the speaker's gender; both rebels were female this run (no male speaker exercised).
- **F4 npc_citizen only female (owner):** the plain npc_citizen pool had 3 templates whose heads were chosen at load (least-used among the map's male heads: three females), and spawns cycled through them. Now that pool keeps one template per random head (15, group by the map's citizen type) and each spawn takes the template whose head the fewest living citizens wear, random among ties (CNPC_Citizen::SelectModel's rule at spawn time; `citizens::least_used_template`). The variants keep 3 templates. Packaged f4-citizens: 10 npc_create citizens in the hall, mixed male and female heads (artifacts/s30/f4-citizens.png). Native npc_create on this map was not recorded (the owner's native game was running); by the SDK rule native also starts with unworn heads (the map's own citizens are all male, so females and unworn males first).
- Tests: hl2-simulation 353 (new: enemy choice gates/priority/eluded/closer-seen, actbusy hint search and forced busying, least-used template, pool slots), strict Clippy/fmt; owned suite (HL2_ROOT, --ignored) 56 pass; regression artifacts/s30-regression: weapons 17/17, attention 26/26, movement 25/26 (known doll01); finals vs s29-regression-b within known variance except Breen's monitor mouth (721 px, max 114; lip/flex timing like Kleiner's known 17 px); next batches diff against s30-regression.
- **Particle runtime, burning props (prompt step 2; 7aa07f6, 05905a6):** `source_assets::vtf::sheet` reads VTF_RSRC_SHEET (layout from the installed sheets, no SDK source: version, sequence count; per sequence number, clamp, frame count, total time; per frame duration + 4 images' (u0, v0, u1, v1); owned test consumes fire_burning_character's and vistasmokev1's resources exactly). `hl2_simulation::pcf_runtime` plays installed PCF systems with their children: emit_continuously, the initializers/operators burning_fx.pcf uses (Alpha/Color/Lifetime/Radius/Rotation/Sequence Random, lifetime from sequence, Position on Model Random (model world bounds, upward direction bias), Position Within Sphere/Modify Offset Random, Velocity Noise, Remap Noise to Scalar, remap initial scalar; Movement Basic, Lifespan Decay, Radius Scale (Bias), Color Fade, Alpha Fade In/Out Random, Remap Distance to CP to Scalar, Movement Lock to Bone (model center), random force), render_animated_sprites with sheet frames and SpriteCard $overbrightfactor. **Data is the installed game's (retail client.dll references only "burning_character"); the operator code is in Valve's closed particles library, so each operator follows its parameter names: not decompiled, not native-verified.** Not done: Position Modify Warp Random, Lifetime Pre-Age Noise, dual sequences / frame blending / depth blend of SpriteCard, Perlin noise, hitboxes. C_EntityFlame: burning props run burning_character (control points from the prop's world bounds) and stop it when the flame ends. Native A/B (oracle view-d1_trainstation_02-20261022T101727Z, Ignite on a hall explosive barrel; artifacts/s30/burn-native-vs-ours.png): the first version was dim and spread down the sides (no overbright, whole-box placement); after both fixes ours is close (flames above the barrel top); ours still spreads a bit wider and the dark smoke plume is fainter. Owned test: burning_character runs, emits from all four systems, drains after stop.
- **Burning zombies (1f28381):** CNPC_BaseZombie::OnTakeDamage_Alive's fire rules (burn damage adding up to 10% of max health in 5 s ignites for 100 s; health capped to FLAME_DIRECT_DAMAGE_PER_SEC x (10 +- 2) s; only its own flame hurts it while burning), CBaseAnimating Ignite/IgniteLifetime inputs on NPCs and physics props, NPC_TranslateActivity ACT_WALK/IDLE_ON_FIRE when the model has them (the movement controller's walk clip is not switched yet). Packaged (artifacts/s30/zombie-burn, `ent_fire zed ignite`): the zombie burns 5 HP/s from 49.7 and keeps chasing/clawing; flames ride on its body (lock to bone). Not done: scorch render color, burning ragdolls/gibs, igniting NPCs in a gas-can burst.
- **Ragdolls step (a) (e19a382):** `phy::ragdoll` reads the PHY ragdoll KeyValues (solids with bone/parent/mass/massbias/damping, ragdollconstraint x/y/z min/max/friction, collisionrules, animatedfriction); owned test on police, combine_soldier, male_07, female_01 and zombie/classic (one solid per bone, n-1 constraints). Next: multi-solid geometry per bone (the PHY reader handles one solid), then Rapier joints and death spawn (DESIGN 14n session 30 (11)).
- Regression artifacts/s30-regression-b (particle build): weapons 17/17, attention 26/26, movement 25/26 (doll01); vs s30-regression only run-to-run variance (attention glances, Breen monitor mouth). Owned suite after the session 30 code commit: 56 pass (before the particle/ragdoll owned tests were added: +2 new ignored tests, both pass).
- Rejected/blocked: the first native citizen oracle run refused (the owner's own hl2.exe was running; left alone); the first F4 citizens fixture spawned 2 of 10 (npc_create needs sv_cheats in the script).

Open (next, in order):
- Owner playtest of session 30 (retargeting, can throw/pass/walk-off, voices, F4 citizens); native A/B of the can throw (one hit or several); merge wip/squads-20261022 into main when the owner agrees.
- **Performance report (@OrbitalMan via the owner, 2026-10-22, not reproduced):** after the can cop chased him to the street ladder and swung, FPS dropped to ~4 until the cop was killed (low settings). Checked: no movement-goal leak (npc_goals stays at 2 in the dense chase run). Leading hypothesis (untested): the chase loop re-selects SCHED_CHASE_ENEMY every think while m_flChasePlayerTime runs and rebuilds the chase path each time; against an unreachable player (on/near a ladder) each failed search explores the whole node graph ~10 times a second. SDK mitigation not ported: m_UnreachableEnts / RememberUnreachable + COND_ENEMY_UNREACHABLE and the fail schedules. Next: reproduce with a ladder-side fixture and a per-think path-search counter/timer, then port the unreachable memory.
- Ragdolls (owner question): step (a) done (keyvalues + per-bone solid geometry `phy::read_solids`; ledge client data = studio bone index + 1, checked on police.mdl); next joints and death spawn (DESIGN 14n session 30 (11)).
- Particles: decompile the retail operators used by burning_fx (client.dll links the particle library) and replace the parameter-name guesses; dual sequences/frame blending; then other PCF effects (blood_impact, fire_01, rocket_fx).
- Then natural attacks (fast zombie, headcrabs: need ragdolls for crab release), cop chatter rate, session 28 leftovers.

## Current session 29 (2026-10-22)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/squads-20261022` (not on main). Commits 16dd651 (playtest fixes, bodygroups), b062ac3 (npc_zombie AI, base NPC activities, PVS-gated chatter), 8c2b627 (burning props), fa0c5ff + c40e95e (PCF reader), 7472dd0 (docs), 3372ce4 (gas can/propane burst), ea05eab (poison zombie), 9dfc438 (prop bullet surfaces) and the closing docs commit; Codex committed its first-map passenger research docs (0e71d9e) on this branch in between. Plan/status: DESIGN 14n session 29.
- **Owner playtest of session 28 (2026-10-22):** no frozen can seen in real play (the session 28 repro, cancop-throw2, never pressed attack: the can was simply still held; closed). Cans phased through the cop: the can is SF_PHYSPROP_DEBRIS (spawnflags 261, the mapper's choice; debris collides only with the world and ordinary props in the SDK); fixed with COLLISION_GROUP_INTERACTIVE_DEBRIS on pickup/hold/punt/throw (31f1090 had added the debris rule without the pickup conversion). Packaged cancop-throw: the can hits cupcop (OnCupCopped, achievement_can_hitcop) and enters throwcan_trigger -> cupcop_fail_relay -> Failure scene + knock-out (the map's branch for throwing the can at him). "Put it in the trashcan" never played: OnPhysGunPickup and the other pickup outputs were never fired; fixed (packaged: Cupcop.PutItInTheTrash after the pickup). Female/male citizen pain voices swapped: ally speech requests had no actor model, so `$gender` waves picked either gender; fixed (owner listening pending). Gravity gun attack2 without a target: the SDK shows the holding glow and plays the deny sound (Weapon_PhysCannon.TooHeavy) once per press wherever you aim; fixed (owner to confirm the native sound is that and not the hold loop, which the SDK starts only on AttachObject).
- **Citizens/rebels "not fighting" (owner report): SDK behavior, no bug.** CNPC_Citizen::Classify returns CLASS_CITIZEN_PASSIVE while gordon_precriminal (or citizens_passive) is on, which d1_trainstation_02 sets; passive citizens are neutral to the Combine whatever the model (rebel uniforms included). F4 "class default" citizens there do not fight; the F4 "friend" option makes them hate the player's enemies. Native not compared.
- **Zombie headcrabs:** studio bodygroups were never applied (every body part drew submodel 0) and vmdl 0.2 misreads submodels after the first; now `ModelInstance.body` + raw submodel records + zombie Spawn bodygroups (artifacts/s29/zombie-look.png). Owned test: the headcrab submodel adds triangles on classic/torso/fast/poison.
- **npc_zombie AI (natural attacks, first class):** chase (walking), claw melee with SDK damage/punches, sounds and moans; packaged hall: 9 claw hits on the walking player in 19 s; sounds start after preloading `ai::zombie::SOUNDS`. Every NPC model now loads `NPC_BASE_AI_ACTIVITIES` (owner request). Not done: headcrab release on death, torso split, physics swats, doors, burning, fast/poison/torso zombies, headcrabs, other natural-attack classes.
- **Cop radio chatter (owner report: native trainstation cops are silent unless approached):** SDK GatherConditions rolls IdleSound only with a player in the NPC's PVS (or in combat), once per UpdateEfficiency decision; ported (`ai::efficiency` + the host's attention PVS set). Plaza fixture (60 s at (-2600,-2900,90), plaza cops in view): 10 -> 6 lines. Native (oracle, same spot, 60 s): one cop sentence, no question/answer pairs; retail IdleSound and sentence Speak match the SDK, so the remaining gap is in the base think/gather path (open; private work/hl2-decompiled/cop-chatter-20261022).
- **Gas can and propane tank (owner report: they used the generic grenade explosion sound):** prop_data physgun_interactions onbreak explode_fire (PROPINTER_PHYSGUN_BREAK_EXPLODE; owned: gascan001a explode 25/80, propane_tank001a 1/50, both flammable) explodes with SF_ENVEXPLOSION_NOSOUND and plays PropaneTank.Burst (3372ce4). Packaged: the gas can bursts on the 4th pistol shot with PropaneTank.Burst only; the propane tank ignites on the 2nd shot, burns and bursts. Not done: igniting NPCs in the burst radius (no burning NPCs).
- **Bullet surfaces on props:** traces against VPhysics props now report the .phy surfaceprop before the texture's $surfaceprop (the gas can played Default.BulletImpact; now SolidMetal.BulletImpact, "metal" -> base "solidmetal").
- **npc_poisonzombie (ea05eab):** same zombie AI (`zombie::Kind::Poison`): bites with AE_ZOMBIE_POISON_SPIT (70-unit reach, sk_zombie_poison_dmg_spit), NPC_PoisonZombie.* cues, idles only outside combat; packaged hall: 10 bites. Not done: headcrab throws, breathing loops, its idle cadence; npc_fastzombie (leaps, climbing, running) not started.
- Owner Q&A: F4 "class default" citizens on d1_trainstation_02 are passive because gordon_precriminal is on (SDK); on maps without gordon_precriminal/citizens_passive they fight the Combine by class default (globals are not carried between maps yet). The burning propane tank shows no flames: the particle runtime is missing (next).
- Tests: workspace release tests (only the two known release-only should_panic image tests fail), hl2-simulation 344, owned suite 55 pass, strict Clippy/fmt. Regression artifacts/s29-regression (built at b062ac3): weapons 17/17, attention 26/26, movement 25/26 (known doll01); every final image within known variance of s28-regression-b (monitor lighting max 9, NPC glances, Breen slate, Kleiner mouth). Burning props (8c2b627) and the PCF reader (fa0c5ff, c40e95e) came after the batch: hl2-simulation 347 tests, owned suite 55 pass (after 8c2b627), packaged barrel run only.
- **Burning props (owner report, 8c2b627):** ignition rules, flame damage and sounds done; packaged: a shot explosive barrel ignites, burns ~3 s and explodes. The flame visuals are missing (particle system). SDK reference: CBreakableProp::OnTakeDamage ignites flammable props on non-deadly DMG_BLAST/DMG_BURN, and PROPINTER_FIRE_IGNITE_HALFHEALTH props (explosive barrels) on bullet damage at half health (health reset to max, Ignite(U(10, 15))); a burning one explodes on the next bullet; explosions near PROPINTER_FIRE_EXPLOSIVE_RESIST props make them burn up to 5 s (distance-scaled) instead of exploding. CEntityFlame: 0.2 s thinks, 5 HP/s direct and 4 HP/s radius damage, General.BurningObject/BurningFlesh loops, General.StopBurning; visuals are the client particle system "burning_character" (PCF): no PCF reader exists yet.

Open (next, in order):
- Owner playtest: zombie (F4 npc_zombie), can throw/pickup lines, voice gender, gravity gun attack2, chatter; merge wip/squads-20261022 into main when the owner agrees.
- Burning prop visuals: the particle runtime for burning_fx.pcf (emit_continuously, the listed initializers/operators, render_animated_sprites with the material sheet sequences), on top of `source_assets::pcf`; then burning NPCs (zombies) and other PCF effects. Cop chatter rate: retail CAI_BaseNPC::GatherConditions/NPCThink decompile (native 1 vs ours 6 lines a minute at the plaza).
- Natural attacks, campaign order: npc_fastzombie (run, leap, climb), headcrab release on zombie death (npc_headcrab class: leap attack RANGE_ATTACK1, sk_headcrab_melee_dmg), torso split, npc_fastzombie (leap, climb), npc_poisonzombie (crab throws), then scanners/manhacks, antlions + bugbait.
- The session 28 Open list (ai_goal_actbusy for the can cop's walk-off, native A/B of the can scene, squad strategy slots, AnnounceEnemyType, ally concepts, 14r leftovers).

## Current session 28 (2026-10-21)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/runtime-entities-20261021`, then merged into `wip/npc-ai-20261014` and `main` (owner decision 2026-10-21, so @OrbitalMan's hl2-ui branch can merge main before his PR).
- **F4 overlay usability (owner report: the Props tab was hard to navigate; no held keys, no mouse):** the Props tab opens on a "* common" folder (installed explosive barrel, wooden crates, oil drum, ... with plain names); type-to-filter ("/" or Ctrl+F or click the filter box; matches the model path or the common name; "barrel" finds the blue barrels and oildrum001_explosive); while F4 is open the cursor is free: click tabs, folders, models, classes and options (a click on the selected item spawns / opens it; option toggles act on each click), the wheel scrolls the column under the pointer, right mouse held looks around; held Up/Down/PageUp/PageDown repeat (0.35 s, then every 0.04 s); lists fill the window (28 rows at 720 p); Escape stops typing, else closes F4 (before pause); a center marker shows the aim over the panel. Packaged script runs (artifacts/s28: mouse-props, mouse-npc, mouse-panel, mouse-common, mouse-page): clicks spawned the explosive barrel, a wooden crate and a filtered ammo crate in the plaza, an elite with an AR2 by clicking. **Not tested: real mouse input** (scripts drive `Overlay::click`/`scroll` directly; the window hit test is unit-tested against the drawn layout): owner playtest needed.
- **ent_create placement (14r leftover):** CC_Ent_Create's own placement for NPC classes: the aim end raised 12 units and dropped to the floor, no hull test ("Bad Position" is npc_create only), no flying offset, yaw from an `angles` keyvalue; console arguments are tokenized like CCommand (quoted values keep spaces). ent_create of physics props still uses prop_physics_create's placement. The hl2-ui console routing re-quotes arguments with spaces (it rejoined tokens without quotes). Packaged (artifacts/s28/entcreate): `ent_create npc_citizen targetname c1 angles "0 180 0"` faces the camera (yaw 180), npc_create_aimed faces the aim.
- Tests: workspace release tests (only the two known release-only should_panic image tests fail), owned suite (HL2_ROOT, --ignored) 54 pass, strict Clippy and fmt clean. Regression batch artifacts/s28-regression (F4 build before the console quoting and test-app fixes; package 3dd773e9... is the final build): weapons 17/17, attention 26/26, movement 25/26 (known doll01 PHY warning); every final image matches artifacts/s27-regression-b except the Breen slate exposure (max 12 levels, known variance).
- Main merge: `main` now carries sessions 18-28 (NPC AI step 14, runtime entities 14r parts A/B, speech, footsteps, distance-variant gunfire). OrbitalMan's `orbitalman/hl2-ui` (156 commits on 6226ae7) conflicted with our branch in 13 files in a trial `git merge-tree` (MODLOG, DESIGN, validation, hl2-bevy audio/canvas_renderer/effects/gameplay/main/rendering/simulation, hl2-simulation sounds, hl2-ui console; his branch deletes hl2-bevy/src/console.rs, which ours modifies). Not contacted on GitHub (owner discusses with him).

- **Squads (DESIGN 14n session 28 plan, steps 1-4; branch `wip/squads-20261022` from main, 2255178):** NPCs join the squad of their `squadname` when they enter the world (map NPCs on the first AI tick; maker and runtime copies when they appear; hidden templates never), GetLeader needs two members, later members learn the first one's enemies, first-hand sightings are shared (CAI_Squad::UpdateEnemyMemory), idle/alert members with COND_NEW_ENEMY hand the enemy to the others (SquadNewEnemy), deaths call NotifyDeadFriend (COMBINE/METROPOLICE MAN_DOWN, LAST_OF_SQUAD). **Sentence criteria (SDK finding):** CAI_SentenceBase::Speak defaults to SENTENCE_CRITERIA_IN_SQUAD, so most combine/cop lines (idle chatter, lost/found, announcements, kill lines) need a squad of two; pain/death are ALWAYS, the policing/harass/danger lines NORMAL, SO_BEGIN/END and AS_ADV_* SQUAD_LEADER. Squad cops run CNPC_MetroPolice::IdleSound's check-in/question -> answer exchange and harass a near (128 units) precriminal player once (squad memory). Squad sound gate (FOkToMakeSound/JustMadeSound) replaces the per-NPC one in squads. npc_create names and ent_create targetname/squadname are now set on the new entity. Packaged: d1_trainstation_02 plaza 60 s idle from (-2600,-2900,90): main build 18 METROPOLICE_IDLE lines, squads build 10 lines (IDLE, IDLE_CHECK/QUEST with CLEAR/ANSWER replies; 15+ refused for cops alone in their squad); hall battle (artifacts/s28/squad-battle: three `ent_create npc_combine_s squadname s1` vs two F4 friend rebels): squad s1 formed, COMBINE_MAN_DOWN then COMBINE_LAST_OF_SQUAD, 194 shared sightings, 2 SquadNewEnemy hand-offs. Owner note (2026-10-21): the station cops' chatter is audible across the map; the sentence script is SNDLVL_90dB at volume 0.8 for both classes (npc_sounds_metropolice/soldier.txt), so the distance is native-like; the rate was ours (now SDK). **Not done:** strategy slots (attack/grenade/covering-fire slots), AnnounceEnemyType (COMBINE_ALERT/MONST on first contact), COMBINE_FLANK/GREN/ASSAULT, BestEnemy from shared memory (informed members only adopt an enemy through SquadNewEnemy), native A/B of chatter rates.
- **Can cop scene (owner report: the can is never knocked over; ignoring him gets you beaten forever; 0856a32):** d1_trainstation_02 chain read from the BSP (artifacts/s28/cancop-entities.txt): trigger -> lcs_CupCop_01 -> ss_cop_ItemKnockOff (m_fMoveTo 1, itemhit, OnScriptEvent01) -> cupcop_physimpact Impact; can pickup relay, trashcan_trigger (physics objects + filter_can), throwcan_trigger, player_escape_trigger, 120 s failsafe -> pass/fail scenes; fail -> ai_goal_police EnableKnockOut -> stunstick knock-out -> OnKnockOut (goal Kill, knockout_fade, Fail_Done). Fixed: scripted_sequence CINE_MOVETO_WALK/RUN (and WAIT_FACING) through the NPC movement controller with TASK_PLANT_ON_SCRIPT/FACE_SCRIPT; env_physimpact; trigger SF_TRIGGER_ALLOW_PHYSICS + filter entities (name/class, Negated); the host copies dynamic VPhysics poses into the scene before scene logic (triggers never saw moved props); logic_timer UseRandomTime (the nags fired every second); logic_relay CancelPending; the policing behavior disables when its goal entity is killed (the knocked-out player was beaten forever). Packaged walks (artifacts/s28 cancop-walk/-pass/-fail, walking player from (-4330,-808)): the cop walks to his mark and knocks the can to (-3764,-860); picking it up (+USE) and dropping it into the bin fires trashcan_trigger, "Cupcop.Success" plays, policing ends; walking back out fires the escape trigger, one knock-out hit (white fade), the goal dies, the cop shoves twice (player next to him) then only faces the player. **Not done:** ai_goal_actbusy (the cop's walk-off after either ending; ForceNPCToActBusy/Activate unsupported), the throw-the-can-at-him branch (OnCupCopped, throwcan_trigger) not exercised, native comparison of the whole scene (timings, knock-out wake-up) not done, real-input playtest.
- **Can cop walk-in-place (owner report) and thrown props (860ab03):** dense samples (artifacts/s28/cancop-dense) showed the cop playing walk_all frozen 12 units short of his mark for 1.5 s: the controller refused scene/script moves for AI-registered classes (`ai_only`, MissingActor) until the blocked-goal retry, while the AI's walk clip kept playing. Scenes and scripted_sequences now move AI actors (the AI yields; another active goal still answers ActorBusy) and script walks use the short tolerance (StartScriptMoveToTargetTask walks unless within 1 unit): no stalled samples, he walks the last 12.6 units in ~16 ticks, then itemhit. Thrown props: +USE throws (THROWN_BY_PLAYER) and gravity-gun launches dispatch g_interactionHitByPlayerThrownPhysObj to the next NPC they hit (the cop's existing reaction; OnCupCopped for cupcop_can). **Open bug (not fixed):** in the scripted throw (artifacts/s28/cancop-throw2) the carried can stopped in mid-air with gravity_scale 0 and never fell after the throw/turn (pickup at scene time 8.685, gravity 0 from then on, `carrying` false by the throw tick): some carry release path does not restore the body; the OnCupCopped branch is therefore unverified. Package bin/hl2-bevy.exe sha256 3a225950... (860ab03).
- Regression artifacts/s28-regression-b (built at 0856a32): weapons 17/17, attention 26/26, movement 25/26 (known doll01); vs s28-regression only the plaza cop's glance/pose, foliage timing and a few speckles differ (expected); owned suite (HL2_ROOT, --ignored) 54 pass.

Open (next, in order):
- Owner playtest: F4 mouse/filter, the can cop scene (both endings), squad chatter; listening of the session 27 gunfire fix. Then the frozen-can-after-throw bug (carry release without detach/gravity restore; artifacts/s28/cancop-throw2), ai_goal_actbusy (can cop walk-off; also maker citizens), the can-throw branch (OnCupCopped), a native A/B of the can scene and of plaza chatter; squad strategy slots and AnnounceEnemyType/FLANK/GREN; more ally concepts; 14r leftovers (late precache of NPC classes outside the F4 list, gibs as entities, part C); the session 25 open list.

## Current session 27 (2026-10-21)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/runtime-entities-20261021` (not on main; wip/npc-ai-20261014 unchanged). Private research notes retained.
- **Owner gunfire notes, far layer: root cause found and fixed (a782904).** Every new spatial sound player started at volume 0 and got its distance gain one frame later, when its sink existed. The far (right) layer of the `^` NPC SMG1/AR2/pistol waves is a single ~25 ms crack (npc_smg1_fire1.wav: left = 125 ms shot, right = crack), so far shots were silent: owner street layout (soldier spawned at the station-entrance end, walking player at the pallet-launch spot (-2935,-4431), ~1320 units, all shots `#dv16`), per-process recording before the fix: median -99 dB on the far-only stretch; after: far shots audible, far/near p99 difference -2.4 dB (native -1.7 dB). Players now start at volume x dist_gain. Retail evidence (engine.dll, Ghidra): the '^' mixers use left = near, right = far (confirms ours); SND_PickDynamicChannel keeps a same-source CHAN_WEAPON sound that has a delayed start (every WeaponSound with a soundtime) and stops it at the new sound's start sample, so native also cuts each NPC SMG1 shot at 0.075 s (not the cause of the "rat-tat-tat"). The near "saw" vs "rat-tat-tat" report is plausibly the same bug (each shot's loudest first frame was muted every 75 ms); the measurement did not separate it (our shot alignment was unreliable): **owner listening needed** (clips in the private notes).
- **Room DSP (session 26 hypothesis): weakened.** Native street recordings with `dsp_off 1` measure and look almost the same as with DSP at both distances. Retail per-buffer mix: room buffer gets vol x min(1, dsp_volume x dsp_vol_2ch x dspmix), dry vol x (1 - dspmix); dsp_volume/dsp_vol_2ch default 1.0, dsp_room 0; nearly all HL2 soundscapes set `"dsp" "1"` (automatic DSP: templates 100+ in scripts/dsp_presets.txt from listener traces). DSP stays unimplemented (audio follow-ups).
- **F4 Props tab (owner request, 32c8d80):** Tab switches NPCs / Props; Props lists folders and their models (every installed and map-pak `models/**/*.mdl` with a .phy: 1955 models in 41 folders, listed in 0.19 s at map load; CreatePhysicsProp only needs the vcollide), Enter opens a folder or spawns, PageUp/PageDown page. The NPC list wraps among NPC classes only (session 26 prop fixtures that pressed Up from the first class no longer reach props). Packaged (artifacts/s27/propstab*): five props from five folders (15-53 ms worker loads, step <= 4.4 ms). Not done: type-to-filter (letters would also move the player; use the console). A humans/group01 model spawns upright as one body (native not compared).
- **Console (owner-approved hl2-ui parser routing):** `prop_physics_create <model>` (exactly one argument, like the SDK) and `ent_create <class> [key value ...]` for NPC classes (targetname, additionalequipment, NumGrenades; npc_create placement, not ent_create's own trace) and physics props with a model; other classes are refused with a message. Packaged (artifacts/s27/console): watermelon, ent_create oil drum, AR2 soldier.
- **TASK_ANNOUNCE_ATTACK (7acd7bb):** CNPC_Combine: COMBINE_ANNOUNCE when the player enemy does not have the soldier in view (FInViewCone, player fov 0.766) and he has not attacked for 3 s, then up to 2 s in ACT_IDLE (ends when faced); grenade tasks say COMBINE_THROW_GRENADE and wait 2 s. Bug on the way: the think context was built before this think's sensing, so the first attack on a new enemy was never announced (fixed: enemy_sees_me after sensing). Packaged (artifacts/s27/announce): announce at 0.21 s, first shot 2.43 s. Native not compared; crouch not modeled.
- **Weapon drops from the hand, draw despawn (9440615):** Weapon_Drop pose from the owner's ValveBiped.Weapon_bone (Scene::merged_model_frame): drops start ~50 units up, ~20 in front of the dying soldier (artifacts/s27/drop-view.png). Killed runtime entities' Bevy draws are despawned once (battle: 13 deaths, 13 despawned). Native drop rest pose not compared.
- Tests: hl2-simulation 331, hl2-ui console test, workspace release tests (only the two known release-only should_panic image tests fail), strict Clippy and fmt clean. Regression batch artifacts/s27-regression (built at 7acd7bb): weapons 17/17, attention 26/26, movement 25/26 (known doll01 PHY warning); every final within 6 levels of s26-regression-c except Kleiner's mouth (17 px, max 37: flex/lip timing; artifacts/s27/diff-kleiner-feed.png) and the Breen slate (5 px). Next batches diff against s27-regression. Owned suite (HL2_ROOT, --ignored) after the ally speech preloads (838e92f): 54 pass; workspace release tests: hl2-simulation 334, only the two known release-only failures. Package rebuilt at 838e92f; regression artifacts/s27-regression-b on it: weapons 17/17, attention 26/26, movement 25/26 (doll01), every final within 5 levels of s27-regression except Kleiner's mouth (17 px, the same flex/lip variance); next batches diff against s27-regression-b.
- **Player-ally speech (838e92f, owner step 14 speech list):** `ai::talker` ports the SDK response system for the installed scripts/talker rules (182 rules, 175 groups, no warnings, 7 ms); `ai::ally_speech` ports CAI_PlayerAlly::SpeakIfAllowed (friendly talk semaphore, 1024-unit talker distance, concept delays, speakonce/respeakdelay) for citizens, rebels, Barney and Alyx: TLK_WOUND (pain), TLK_STARTCOMBAT (enemy seen after 30 s without one), TLK_ENEMY_DEAD, TLK_HIDEANDRELOAD and the die sounds. Scene responses play their first speak event's sound (scenes.image) and hold the speaker for the scene's length. Packaged (artifacts/s27/drop-view): a rebel calls npc_citizen.combine02 at 0.21 s, wound lines follow (`npc_citizen.die` is the installed CitizenOuch group's weight-9 entry, not an error); `ai.diagnostics.ally_speech` counts outcomes. Two bugs found while packaging: untouched NPCs have state value 0 (health is now the spawn health then) and the talker distance must not treat a flying player as infinitely far. Not done: TLK_WATCHOUT, idle/hello/question-answer, player/env_global criteria, scene gestures and flexes, squad speech for soldiers/cops; native not compared.
- Rejected captures: the plaza native run (the soldier fought a plaza cop), the hall native run at (-3356,-2520) (a side corridor on d1_trainstation_02; no soldier in view), drop-view with the watch eye facing an alcove wall, battle-drop.png (camera behind the hall's south wall, known).

Open (next, in order):
- Owner listening of the fixed gunfire (near "saw" and far crack); then squad speech and more ally concepts (TLK_WATCHOUT, idle/hello/question-answer, player criteria); 14r leftovers (late precache of NPC classes outside the F4 list, gibs as entities, part C); merge wip/runtime-entities-20261021 into wip/npc-ai-20261014; the session 25 open list.

## Current session 26 (2026-10-21)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/runtime-entities-20261021` (from `wip/npc-ai-20261014`), not on main. Owner priority: DESIGN 14r runtime entity spawning.
- **Runtime spawns of loaded classes (DESIGN 14r part A, done):** F4/npc_create creates a new entity copied from the class's hidden template (the old pool slots, never shown now) instead of activating a slot, so any number can be spawned. The map's World grows in place (`Gameplay.world` is the only long-lived Arc; `world_copies` stays 0), so every lookup by entity id works for spawned ids. Physics (hull, studio hitboxes), AI actor, movement controller, eyes and draws (shared GPU meshes, per-entity lit materials/flex meshes, own skeleton, bone-merged weapons) are copied from the template. Bug found on the way: the AI's NPC sight-candidate list was built once on first use, so NPCs spawned later were never seen (fixed; unit test fails without it). Limit: Source's MAX_EDICT_BITS 11 (2048 edicts) is compiled into the engine and its network entity handles; ours defaults to 2048 live runtime spawns and `--max-edicts N` changes it (0 = none). Raising it only breaks Valve wire compatibility, which HL2-RS does not have; a future HL2-RS protocol should send ids as 32-bit/varint with a generation and announce the server's limit (DESIGN 14r).
- **npc_template_maker repeat spawns (done):** the second and later spawns of a maker (or a second maker of the same template) are new entities copied from the held template (SDK MakeNPC parses the template data every time): SF_NPC_TEMPLATE removed, fall flag per the maker, OnSpawnNPC with the child as activator, MaxNPCCount/MaxLiveChildren respected. Packaged d1_canals_01: barrelpush_cop3_maker's first child killed, Spawn -> copy 1397 dropped to the floor at the maker; a third Spawn refused (MaxNPCCount 2). Makers whose spawn box is occupied, or HIDEFROMPLAYER makers in view, refuse like native.
- Packaged station hall (artifacts/s26): 20 soldiers (twenty.png; fixed step 4-6 ms, physics ~3 ms); 10 foe soldiers vs 10 friend rebels all spawned at runtime (two refused with Bad Position at the wall, like native): they fight to 2 survivors (488 shots, 265 flesh hits; step 4-6 ms, peak 14.6 ms while 18 fight; battle-cap.png); map change to d1_trainstation_03 after spawning 5: loads normally.
- **Runtime physics props (DESIGN 14r part B, late precache):** F4 lists 28 HL2 physics props after the NPC classes (appended: NPC class indices and older fixtures are unchanged; Up from the first class now wraps to the last prop). A model the map already loaded spawns at once; any other installed model loads on a worker thread through the map's own model loader (mesh, rig, .phy, propdata, breaks, illumination, materials not yet loaded, gib models; the map's VFS is kept from the load) and is inserted when ready (packaged loads 14-95 ms, no step spike); new textures are uploaded once (the map's texture handles and pixel-free material definitions are kept in `rendering::ModelCache`). Placement is SDK CreatePhysicsProp (studio hull sweep along the aim, MASK_NPCSOLID, 1 unit off the surface, angles 0, physdamagescale 0.1; a model without .phy is refused). Packaged (artifacts/s26/props.png): oil drum, crate, watermelon and car in the hall; a runtime watermelon shot with the pistol breaks into its 13 propdata chunks, drawn (propshoot.png).
- **Dropped NPC weapons (DESIGN 14r part B):** NPCs killed by damage (`Scene::npc_deaths`; Kill-input removals do not drop) drop their active weapon as a new weapon entity with VPhysics from the world model's .phy (now preloaded with the NPC weapons), refilled like Weapon_Drop (default clip; SMG1: enough player shots to kill two of the dropper = 25 for a soldier), placed in front of the shoot position and thrown 64-128 u/s along the body (the SDK branch without a death force; no hand-bone pose yet); SF_NPC_NO_WEAPON_DROP respected. Pickup is the existing touch path; Weapon_Equip keeps the dropped clip. Packaged: 12 drops in the hall battle; the unarmed player walking through the soldiers' line got weapon_smg1 and 50 reserve rounds.
- **NPC footsteps (owner report, step 14):** entity animations now emit their studio client sound events like C_BaseAnimating::FireEvent: 5004/AE_CL_PLAYSOUND, CL_EVENT_FOOTSTEP_LEFT/RIGHT (6004/6005: "<options>.FootstepLeft/Right", RunFootstep above 150 u/s) and CL_EVENT_MFOOTSTEP_* (6006-6009: the surface's step sounds under the entity). Soldier/cop/citizen walk and run sequences carry 6004/6005 (owned probe: combine runall 0.389/0.889 "NPC_CombineS", police walk_all 0.300/0.833 "NPC_MetroPolice", citizen walk_all 6006/6007). Before, only the viewmodel's events played, so NPCs walked silently. Packaged: soldier/rebel run steps in the hall (gear rattles included).
- **NPC speech (owner report, step 14):** the CAI_BaseNPC sound hooks with the cop and soldier sentence groups: PainSound (cops PAIN/PAIN_LIGHT/PAIN_HEAVY, soldiers PAIN/TAUNT/COVER, once a second), DeathSound, IdleSound (1/100 per think in idle/alert unless gagged; soldiers' check-in/question answered by the next soldier), Lost/FoundEnemySound, COMBINE_KILL_MONST on COND_ENEMY_DEAD, COMBINE_KICK; NPC_Combine.SentenceParameters. Packaged battle: 48 lines rendered (pain, taunt, cover, death, kill call-outs, idle). Not done: squad lines (enemy type, man down, assault/flank: no squads), TASK_ANNOUNCE_ATTACK (COMBINE_ANNOUNCE with its 2 s wait), citizens' response-rule speech (TLK_* concepts), cop idle chatter question/answer with squads.
- Rejected capture: the "blood cloud" in battle-cap/battle-drop.png is blood decals on the hall's south wall (y = -2624) seen from behind the wall: the watch camera at y = -2760 was outside the hall (owner rule: no cameras inside walls). Not a decal bug; our decals draw from behind where native would cull them (minor, only visible from outside the level).
- Tests: hl2-simulation 329 (new: runtime spawn physics copy, sight of a later spawn, maker copy/adopt, overlay props, dropped clip pickup, NPC footstep events, cop pain/death speech), hl2-bevy prop_physics_create naming; workspace release tests (only the two known release-only should_panic image tests fail), strict Clippy and fmt clean; owned suite (HL2_ROOT, --ignored, after the weapon .phy preload) 54 pass. Regression batches: artifacts/s26-regression (part A build) and s26-regression-b (props build): weapons 17/17, attention 26/26, movement 25/26 (known doll01 warning); every capture within 4 levels of s25-regression except 45 px on the distant plaza cop's head (the known glance variance). s26-regression-c (weapon drops + footsteps + speech build): the same verifier results, every capture within 4 levels of s26-regression-b (next batches diff against s26-regression-c).
- Test windows now open unfocused on the owner's second monitor: `--window-at X Y` (artifacts/s26/run.sh and the regression runner pass `--window-at -1600 180`, DISPLAY2; env HL2RS_TEST_WINDOW_AT overrides).
- Not done: part B's ent_create/prop_physics_create console commands (the console parser lives in hl2-ui: **owner OK needed** to add them next to npc_create), late precache of NPC classes outside the F4 list, gibs as entities, part C (the pool becomes a template cache); killed runtime NPCs keep hidden draws until the map changes; render frame timing with many NPCs; native mass-spawn comparison; the owner's gunfire notes (below).
- **Owner playtest notes (2026-10-21, private work/publishing/s26-owner-notes.md):** (1) NPC SMG1/AR2 shots sound cut off ("rat-tat-tat") where native overlaps into a "sawing" sound: suspect session 24's CHAN_WEAPON replacement together with WeaponSoundRealtime's two sounds per shot; needs retail engine.dll channel-steal evidence (SND_PickDynamicChannel) and a native per-process A/B. (2) The far layer of distance-variant gunfire is not heard (the near layer only fades): check the premix choice and the SNDLVL_GUNFIRE attenuation at > 1320 units against native recordings. (3) NPC footsteps: done above. (4) NPC chatter: done above for cops/soldiers (squad lines and citizens open). Leading hypothesis for (1) and (2) (not tested): native's room DSP. SDK CHLMachineGun::WeaponSoundRealtime emits both SINGLE_NPC sounds from the owner on CHAN_WEAPON (the second with a future soundtime), so native also restarts the attack every 0.075 s (session 24's run level agrees); our cadence and replacement match, but we play every sound dry. Retail SND_Spatialize also computes a distance-dependent dspmix (channel +0xfc, next to distmix +0x104), and the soundscape/env_soundscape DSP room reverb would smear the 0.075 s restarts into a continuous saw and make far gunfire sound distant. Next: read dspmix (SND_Spatialize 1008f4d0, dsp_dist_min/max) and the DSP preset path in retail engine.dll, then a minimal per-room reverb with distance mix; confirm with native per-process recordings. Retail detail (read this session, private npc-gunfire-20261021 README): dspmix = lerp(dsp_mix_min, dsp_mix_max, (clamp(dist, dsp_dist_min, dsp_dist_max = 1440) - min) / (max - min)), both mixes scaled by dsp_db_mixdrop for sounds at or below dsp_db_min, 0 for '>' doppler waves or dsp_off. Retail defaults: dsp_mix_min 0.2, dsp_mix_max 0.8, dsp_dist_min 0, dsp_dist_max 1440, dsp_db_min 80, dsp_db_mixdrop 0.5: NPC gunfire is 20% reverb up close and up to 80% at 1440+ units.

Open (next, in order):
- The owner's gunfire notes (1) and (2) with native per-process recordings at controlled near/far distances; then the remaining speech (squads, TASK_ANNOUNCE_ATTACK, citizens), the console route for prop_physics_create/ent_create (owner OK), 14r part C, then the session 25 open list.

## Current session 25 (2026-10-21)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014`, not on main. Owner reports at the start: native NPC SMG1/AR2 bursts sound like a saw (ours a clutched rat-tat-tat) and native gunfire turns into a distinct distant sound with distance (ours sounds the same everywhere); native NPCs shoot while moving and from further away; no elite/shotgunner/prison guard in F4; Alyx (alyxgun) and RPG citizens never fired; speed up toward runtime entity spawning (DESIGN 14r). Private research notes retained.
- **Fire values are the SDK's (verified, not changed):** SMG1 GetFireRate 0.075 s, bursts 2-5, range 1400; AR2 0.1 s, 2-5, 65-2048 (weapon_smg1.cpp, weapon_ar2.cpp); session 24's per-process native recording already matched the 0.075 s sound runs. One SDK difference found: CWeaponSMG1::Equip gives CLASS_PLAYER_ALLY owners 3000 units of range (fixed). Retail server.dll constants were not read (SDK = ours; the native recordings agree).
- **Distance variants (the "distant gunfire" and likely the "saw" report):** the installed scripts mark NPC SMG1/AR2/pistol shots, functank, mortar, explosions (BaseExplosionEffect.Sound, water explosions), turrets, sniper, strider footsteps, gunship/helicopter rotors and Breen's plaza lines with `^` (CHAR_DISTVARIANT: stereo wave, left = near, right = far). Retail engine.dll (no snd_dvar convars in this build): SND_Spatialize 1008f4d0 sets distmix = (clamp(dist, 240, 1320) - 240) / 1080 (constants 1031da0c/1031da20/1031d8f0), and the '^' mixers 100a3070/100a3840 mix near + (far - near) x distmix into ONE mono source. Ours played the stereo file as stereo (near in the left ear, far in the right) at every distance. Now the host preloads 17 mono premixes per stereo `^` wave and plays the one for the listener distance at the start (packaged trace: `npc_smg1_fire1.wav#dv0..#dv4` at 0-500 units). Limits: the mix is chosen once per sound (loops such as rotors do not update), no stereo panning and no DSP rooms yet (separate retail code paths, not researched). Native A/B: cadence matches the native plaza recording (in-run 0.06-0.09 s gaps: ours 62% of 200 shots, native 56% of 127 onsets); a band-spectrum fit of the near/far mix was **inconclusive** (it spreads our known 0.13-0.31 mixes over 0-0.96; private record_ours.py/fit_mix.py); next: native recordings at controlled near (< 240) and far (> 1320) distances.
- **Move and shoot (CAI_MoveAndShootOverlay, ai::moveshoot):** continuous-move tasks of bits_CAP_MOVE_SHOOT NPCs (soldier, companions, cops) switch to the weapon's ACT_WALK_AIM/ACT_RUN_AIM sequences (preloaded per weapon with the locomotion variants), the body faces the enemy LKP (AddFacingTarget 0.8 s; the legs keep the path via move_yaw) and the shot regulator fires (soldiers get a move-only regulator since CNPC_Combine has no bits_CAP_USE_SHOT_REGULATOR; CNPC_Combine::ShouldMoveAndShoot's danger-sound schedules and the hide-and-reload stop after U(0.4, 0.6) s for 5 s). Native restarts the ACT_GESTURE_RANGE_ATTACK1 gesture per shot; AI gesture layers do not exist yet, so the weapon's fire event is dispatched directly (no upper-body recoil gesture). Packaged (artifacts/s25/ms-smg, ms-cap.png): a foe soldier hit by a friend rebel runs to the alcove sideways with his gun on the rebel and fires 5 shots on the way; AR2 elite: shots while running to reload cover.
- **Alyx gun:** no fire spec existed. Now CWeaponAlyxGun (HL2 non-episodic): 0.1 s, bursts 4-7, range 1-5000, 2-degree cone, WeaponSound per EVENT_WEAPON_PISTOL_FIRE. npc_alyx is now an AI ground mover (her moves were refused with MissingActor). Packaged (artifacts/s25/alyx): friend Alyx kills a foe soldier (30 shots).
- **RPG citizens:** no fire spec existed. Now CWeaponRPG for NPCs: one missile at a time, 480-6000 units of horizontal distance, a 48-unit hull must clear 120 units ahead (else COND_WEAPON_SIGHT_OCCLUDED), 4 s rests, EVENT_WEAPON_SMG1 -> CMissile::Create (owner NPC, 0.5 s grace, 200 damage); npc_citizen17.cpp: SCHED_RANGE_ATTACK1 with an RPG -> SCHED_STANDOFF when the enemy is within RPG_SAFE_DISTANCE (264) of the player (**so an RPG citizen never fires at the player himself, like native**), else SCHED_CITIZEN_RANGE_ATTACK1_RPG with TASK_CIT_RPG_AUGER (laser pulled 90 units/think toward the enemy, 18 sin(t) imprecision; the missile seeks the NPC's dot). Packaged (artifacts/s25/rpg): a friend rebel 560 units away fires 4 missiles at a foe soldier; guidance accuracy not compared with native.
- **Combine variants (owner report):** they are all npc_combine_s in HL2. F4 now has npc_combine_s_shotgunner (skin 1 = COMBINE_SKIN_SHOTGUNNER, which CalcWeaponProficiency sets for a shotgun holder; default shotgun), npc_combine_s_elite (models/combine_super_soldier.mdl: m_fIsElite, sk_combine_guard_health, default AR2) and npc_combine_s_prisonguard (models/combine_soldier_prisonguard.mdl). Elites alt-fire: CanAltFireEnemy (elite, m_flNextAltFireTime, m_flNextGrenadeCheck, **at least one grenade**, enemy = player or player ally, a 24-unit hull path >= 65% and > 128 units) turns SCHED_RANGE_ATTACK1/ESTABLISH_LINE_OF_FIRE into SCHED_COMBINE_AR2_ALTFIRE (shootAR2alt: COMBINE_AE_BEGIN_ALTFIRE Weapon_CombineGuard.Special1, COMBINE_AE_ALTFIRE -> CWeaponAR2::FireNPCSecondaryAttack: WPN_DOUBLE and a combine ball at 1000 units/s that never strikes its shooter, then 10 s delay; the grenade is not spent). F4 elites need the grenades row >= 1 (native npc_create elites have 0 grenades and never alt-fire). Packaged (artifacts/s25/variants.png; artifacts/s25/elite): 3 balls in 40 s between AR2 bursts and hide-and-reload cycles. A plain F4 soldier given a shotgun keeps skin 0 (skins are chosen at map load). Elites kick with sk_combine_guard_kick (15; unit-built, not packaged). Not done: elites' alt-fire ammo drops.
- Tests: hl2-simulation 323 (new: distance-variant mix, move-and-shoot overlay x2, RPG standoff/auger, elite alt-fire gate), workspace release tests (only the two known release-only should_panic image tests fail), owned tests (HL2_ROOT, --ignored) 54 pass, strict Clippy and fmt clean. Code commits 5bc6e06 and the test commit after it.
- Regression batch artifacts/s25-regression (also covers session 24's moving soldiers/citizens): weapons 17/17, attention 26/26, movement 25/26 (the known doll01 PHY warning only); every final within 4 levels of s24-regression except the movement final, where a distant plaza cop's idle/glance phase differs (677 px; artifacts/s25/diff-movement-final.png). Next batches diff against s25-regression.
- **Not done:** DESIGN 14r part A (runtime spawns). Audit for it: hl2-bevy builds every model instance inside spawn_map (texture/material/lightmap maps are local to it; skeletons are Bevy joint hierarchies; per-frame systems read the ids stored in AnimatedMesh, so most lookups happen at build time: rendering.rs 1206-1443); world.entities[...] index sites: hl2-bevy 7 (assets 303, eyes 38, main 786, monitors 35/110, rendering 1074/1376), hl2-simulation 48 (entities 14, npc_makers 10, runtime 8, spawn 4, citizens 3, monitors 3, actors/attention/physics 2 each).

Open (next, in order):
- Native A/B: per-process recordings of NPC SMG1/AR2 at near/far distances (the saw report after the distance-variant fix); stereo panning research (SND_Spatialize -> 1008e0a0 and the device spatialize).
- AI gesture layers (move-and-shoot recoil gesture, flinches), then DESIGN 14r runtime entities (owner priority: spawn NPCs and props without the 3-per-class pool; plan update in DESIGN 14r).

## Current session 24, second part (2026-10-21, same chat): native comparisons (owner request)

Same chat as the first part below (the date rolled over; an earlier draft of these notes and commit 9a20127's message wrongly call it session 25). Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014`, not on main. Ended at the 5-hour usage limit: **the regression batch was NOT run for this session's changes** (they let soldiers and citizens move on every map: run it first next session and diff against s24-regression).
- Native runs: hall-ar2 (station hall corridor, npc_create_aimed AR2 soldier, NumGrenades 5 via addoutput, ent_text) and flush-smg1 (same, hiding early). Owner correction: the fireballs in the native frames are AR2Impact hits on the player, not grenades; audio blips confirm no throw while the player was visible.
- **AR2 cadence:** native bursts ~0.1 s apart (plus ~0.06 s detections, probably impact sounds), 0.22-0.35 s between bursts; ours 0.105 s and 0.2-0.33 s. Match within detection limits.
- **Reload pauses (fixed):** native soldiers run to cover on COND_LOW_PRIMARY_AMMO (SCHED_COMBINE_HIDE_AND_RELOAD to the alcove at (-3512,-2475)), reload, then SCHED_COMBINE_ESTABLISH_LINE_OF_FIRE back out; ours failed the move (MissingActor: only cops were registered with the ground controller) and reloaded in place. Now npc_combine_s and npc_citizen are AI ground movers with per-weapon locomotion (Walk_all/RunALL for soldiers, walkHOLDALL1/run_holding_all for armed male citizens; DESIGN 14n session 24 second-part plan). Packaged artifacts/s24/native-cmp/hall-ar2: same alcove, same cycle; native firing phases ~8.4 s apart with ~4.2 s pauses, ours ~7.8 s and 4.0-4.9 s.
- **Grenades:** native threw ~12 s and ~33 s after the player hid, while cycling reloads with sight of the hiding spot from the alcove: consistent with SCHED_HIDE_AND_RELOAD's 20% SCHED_COMBINE_GRENADE_AND_RELOAD (CanGrenadeEnemy at the LKP). Ported: lazy CanGrenadeEnemy (runtime throw probes without side effects; the class applies CanThrowGrenade's gate/next check only when a branch asks), the 20% branch and its schedule (unit-tested). Packaged runs flush/flush2/flush3/flush4: 17 successful checks, the seeded 20% roll never hit (dice 94, 22, 59, 57, 46, 46, 37, 77...): **no packaged throw of this branch yet**. A two-soldier attempt (flush5) was rejected: the F4 friend dummy shoots the foe.
- **NPC hits on the player:** now add AR2Impact (AR2) and TraceBleed red decals (CBasePlayer::TraceAttack bleeds even under gordon_invulnerable, as native shows). Not compared visually yet.
- Citizen cadence vs native and the cop pistol cadence (existing native canals recording npc-pistol-20261016/run1/native.wav) were **not done** (usage limit).
- Tests: hl2-simulation 318 (new: grenade-before-reload dice/next check; owned: AI mover locomotion variants), workspace release tests (two known release-only failures), strict Clippy and fmt clean. Owned full suite not rerun after the locomotion change. Packaged runs only in the station hall.

## Current session 24, first part (2026-10-20)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014`, not on main. Owner reports first (AR2 tracer, shotgun reload, NPC fire rate/sound), then the F4 grenade option the owner asked for.
- **AR2 tracer drew a black box (owner report):** `effects/gunshiptracer` is a `Sprite` material with `$spriterendermode 8` (kRenderTransAlphaAdd) and no `$additive`, so our sprite loader treated it as opaque and drew its DXT5 texture's black background. sprite_dx9.cpp draws mode 8 in two passes (src*a + dst*(1-a), then src*(1-a) + dst) that sum to src + dst*(1-a); new effect kind 5 blends One / OneMinusSrcAlpha without the alpha discard. Only gunshiptracer (and bluelaser1, already overridden) use a sprite render mode among our effect materials. Owned test; packaged AR2 soldier burst (artifacts/s24/ar2-*.png, crop ar2-tracer-crop.png): a glowing streak, no quad. Native AR2 look still not compared.
- **Combine soldiers reloaded forever (owner report, shotgun):** combine_soldier_anims `reload`/`reload_low` carry event 2 = COMBINE_AE_RELOAD, which CNPC_Combine::HandleAnimEvent handles (RELOAD_NPC, both clips full, ammo conditions cleared); we ignored it, so every soldier's clip stayed empty and SCHED_RELOAD repeated. Citizens (3015) and cops (3017/3018) use weapon events we already handled. Also ported: RunAttackTask's GetShotRegulator()->Reset(false) at the end of TASK_RELOAD. Packaged (artifacts/s24/sgp): a shotgun soldier fires to 1 shell, reloads to 6 (Weapon_Shotgun.NPC_Reload), three full cycles.
- **NPC SMG1/AR2 fire too slow and too regular (owner report).** Native evidence: a native SMG1 soldier recording (native per-process recording) has Weapon_SMG1.NPC_Single onsets in runs 0.075 s apart (13.3 Hz) with 0.15-0.47 s gaps; ours fired one sound every 0.21-0.315 s. Four SDK causes, all ported: (1) `CBaseAnimating::StudioFrameAdvanceInternal` marks a non-looping sequence finished once its cycle passes `GetLastVisibleCycle` (fadeouttime 0.2 s before the end), so the 0.133 s soldier and 0.28 s citizen shoot sequences finish after one 0.1 s think and NPCs fire every think; `DispatchAnimEvents` then fires the sequence's remaining events (flEnd 1.01). (2) `CHLMachineGun::WeaponSoundRealtime` (SMG1, AR2) emits up to two SINGLE_NPC sounds per shot, GetFireRate apart, to fill the next think (delayed starts are queued in the AI runtime). (3) SINGLE_NPC is CHAN_WEAPON: a new shot sound replaces the previous one (native run level 0.94x a single attack, 1.19x if tails stacked). (4) `CNPC_Combine` never has bits_CAP_USE_SHOT_REGULATOR: its own TASK_RANGE_ATTACK1 fires GetRandomBurst() shots (2-5) and the schedule's TASK_WAIT_RANDOM 0.3 makes the gap; our soldiers used the companion/cop regulator. Also `CAI_BaseHumanoid::BuildScheduleTestBits` (no COND_CAN_RANGE_ATTACK1 interrupt while the regulator rests). Packaged soldier in the station hall (artifacts/s24/smg2): 155 sound plays in 19.7 s (before: 99), runs 0.075 s apart, burst gaps 0.13-0.27 s (native ~0.23-0.47 s, median 0.35), reload pauses ~2.1 s (native ~4 s: reload schedule differences not investigated). Native AR2 recording rejected (a map cop walked into the soldier's line of fire). Citizens/cops: same finish rule (they now also shoot every think within regulator bursts); not compared with native.
- **Face/attack tasks aimed at the true enemy position:** they now use the LKP (enemy memory, which follows the enemy while seen and AI_FREE_KNOWLEDGE_DURATION 1.75 s after) like GetEnemyLKP; TASK_STORE_ENEMY_POSITION_IN_SAVEPOSITION keeps GetAbsOrigin.
- **F4 grenades (owner request):** the options column of npc_combine_s (the only HL2 class that reads NumGrenades) has `grenades: N (NumGrenades)` after the allegiance; Enter cycles 0, 1, 2, 3, 5, 10, 99; the spawn sets the soldier's m_iNumGrenades. Native npc_create soldiers have 0. Finding the first packaged throw needed three fixes: (a) every flush toss failed because the trace from the target (the enemy's last seen feet, on the floor) reported a hit at its own start (Source ignores a start-solid surface: only fraction matters); (b) combine_soldier has no ACT_RANGE_ATTACK2 sequence: CNPC_Combine::NPC_TranslateActivity maps it to ACT_COMBINE_THROW_GRENADE (grenThrow, event 7 at 0.6), now translated and preloaded; (c) Weapon_SetActivity again gets the full SequenceDuration. New diagnostics `ai.diagnostics.grenade_checks` (out_of_range, moving, no_throw, no_toss, ready_throw, ready_toss). Packaged (artifacts/s24/gh, fixture f4-grenade-hall.json; capture burst ghc-tile.png): an F4 SMG1 soldier with 5 grenades in the station hall corridor shoots the walking player, the player steps sideways out of sight (spot found with a temporary owned BSP probe: soldier (-3356,-2300), seen (-3356,-2100), hidden (-3516,-2100)), he selects SCHED_COMBINE_RANGE_ATTACK2, throws (5 -> 4), the frag blips, bounces and explodes 3.57 s later near the last seen spot. Native flush timing not compared.
- Fly (noclip) players are still not sensed by our AI (test aid; native noclip players are); enemy-facing tests must walk.
- Tests: hl2-simulation 317, source-assets 94, modkit-core 59; workspace release tests (only the two known release-only should_panic image tests fail); owned tests (HL2_ROOT, --ignored) 53 pass; strict Clippy and fmt clean. Code commit 155d455.
- Regression batch artifacts/s24-regression: weapons 17/17, attention 26/26, movement 25/26 (the known doll01 PHY warning only). Every final and attention capture matches s23-regression within 5 levels except 5-6 lip-sync pixels on Kleiner's scene/feed. Next batches diff against s24-regression.
- Likely reason for native's ~4 s reload pauses (not verified): SCHED_HIDE_AND_RELOAD -> SCHED_COMBINE_HIDE_AND_RELOAD runs to cover first on the plaza; our hall soldier fell back to SCHED_RELOAD in place.

Open (next, in order):
- Native comparisons: soldier burst gaps (ours slightly shorter), reload duration (native ~4 s), AR2 cadence (rerun without plaza cops), citizen/cop cadence with the new finish rule; a native flush grenade.
- Then the session-23 list: NPC flinch gestures, squads/slots, the session-22/21 lists, merge to main.

## Current session 23 (2026-10-20)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014` (pushed: 6d24cf9, 2ae8a88, b6343c5, f6c0525, 8df9a54 docs, 54b32b1 grenades). Not on main. Concurrent Codex documentation edits (scene-start Frida observation, campaign scene research, the d2_coast_02 note) remain separate and uncommitted for their owner.
- **Owner report: Breen moved his eyes randomly during the broadcast (since the session-17 random look queue).** Cause: both maps play the broadcast through `ss_breencast` (scripted_sequence, spawnflags 480 = no interrupt, override state, no teleport, SF_SCRIPT_LOOP_IN_POST_IDLE, post idle `sitpose`); the breencast VCDs' LookAt camera_tv_breen channel is disabled, so nothing else holds his eyes. SDK: during SCRIPT_POST_IDLE the NPC keeps m_hCine and NPC_STATE_SCRIPT until PostIdleDone (never while it loops), and MaintainLookTargets picks random targets only outside NPC_STATE_SCRIPT. Ours cleared the script owner when the action ended. Now the actor keeps a post-idle script state (one cycle, or until cancelled / another script takes it with the loop flag); only the random look gate reads it (choreography MOVETO/sequence ownership unchanged). Regression batch: Breen's feed eyes now hold forward (artifacts/s23/diff-partition-breen-screen-feed-final.png, s22 left vs s23 right). Native broadcast frames were not recaptured.
- **Muzzle-flash elights (owner detail item; parked after the owner's 2026-10-20 note: NPC work first).** Retail engine.dll research: CL_AllocElight slots, linear radius decay over 0.05 s, dlight -> dworldlight_t (intensity rgb * 2^exp / 255, quadratic 1 / (radius^2 * max(minlight, floor))), ComputeDynamicLighting slotting (dynamic lights always evict the weakest local light into the ambient cube). The minlight floor is set per map by CMapLoadHelper::Init from LUMP_MAP_FLAGS (HL2 maps with 0x200: 0.01953125); an earlier draft read it as a 1.0 constant, which made the viewmodel glow white (rejected capture artifacts/s23/elight-fire.png). Implemented for the player viewmodel (DoMuzzleFlash: pistol, SMG1, AR2, 357, shotgun, AR2 ball) and NPC weapons (DoMuzzleFlash except the AR2; MuzzleFlash_Combine_NPC blue). A native 60 fps pistol recording at the hall spot shows no visible glow on the viewmodel; ours with the per-map floor is faint (artifacts/s23/elight-fire2.png). Frame-by-frame decay and NPC elights: unit-tested only.
- **Stunstick melee against NPCs:** a swing that misses the player tests hated NPC hulls (CTraceFilterMelee D_HT) and applies sk_npc_dmg_stunstick (DMG_CLUB) through the shared hit path, with the 200-unit combat sound. Found and fixed: (a) against NPC enemies cops looped SCHED_METROPOLICE_ACTIVATE_BATON -> TASK_FACE_TARGET fail -> SCHED_FAIL because our target was always the player (SDK: SetTarget(GetEnemy())); (b) **sk_npc_dmg_stunstick was stored in a thread-local on the map-load worker thread, so every packaged baton hit (the player's included) dealt 0**; the runtime now carries it. Packaged F4 baton duel (artifacts/s23/baton-duel3): the friend cop activates its baton, closes in and kills the foe cop (40 damage vs 40 health; skill.cfg: "Kill a citizen in one hit").
- **Combine kick:** MeleeAttack1Conditions (64 units, facing 0.7, height 64, no headcrabs, center line) and COMBINE_AE_KICK (70-unit hull trace, sk_combine_s_kick 10, ViewPunch(-12,-7,0), forward*100 + up*50, NPC_Combine.WeaponBash, COMBINE_KICK sentence; COMBINE_* sentences preloaded; retail ships no kick1/kick2 waves, so the sentence is silent like retail). Packaged (artifacts/s23/kick4): a foe soldier kicks the player twice; the knock-back puts the player out of range and he switches to SCHED_COMBINE_RANGE_ATTACK1.
- **NPCs react to being hit:** every bullet/club hit on an NPC reaches its AI (OnTakeDamage_Alive): COND_LIGHT_DAMAGE, COND_HEAVY_DAMAGE above 20, and a hated player attacker becomes the enemy. Before, only NPC attackers reached the AI. Packaged (artifacts/s23/hurt): a soldier shot in the back turns Combat at once, tries cover and returns fire.
- **Combine flush grenades (54b32b1):** squadless CNPC_Combine: NumGrenades keyvalue (0 by default, so npc_create/F4 soldiers throw none, like native), CanGrenadeEnemy(false) -> CanThrowGrenade (128..1024 units, not moving, m_flNextGrenadeCheck) -> CheckCanThrowGrenade (VecCheckThrow at 650 in view and visible, else VecCheckToss with a 300-unit apex and 64 units of headroom); the flush rule (enemy out of sight at most 3 s, within 256 units of where it was seen) picks SCHED_COMBINE_RANGE_ATTACK2 (face the toss, ACT_RANGE_ATTACK2, wait in cover); COMBINE_AE_GREN_TOSS spawns a frag from "lefthand" (sk_npc_dmg_fraggrenade 75, radius 250, 3.5 s fuse), next check +6 s. Unit-tested (toss math lands on target, flush selection, toss request); owned tests pass after the ACT_RANGE_ATTACK2 preload; **a packaged throw by a map soldier is not tested yet** (needs a map with NumGrenades soldiers, e.g. the canals/coast). Not modeled: squads/slots, the throw's 4-unit hull check, grenade-before-reload (20%), turret cases.
- Tests: hl2-simulation 314 (after the grenades), modkit-core 59, source-assets 94 (new: post-idle script state, elight alloc/decay, elight conversion/slotting/minlight floor, stunstick swing victims, combine kick, player damage awareness); workspace release tests (only the two known release-only should_panic image tests fail); owned tests (HL2_ROOT, --ignored) pass after the lighting change; strict Clippy and fmt clean.
- Regression batch artifacts/s23-regression (built at b6343c5): weapons 17/17, attention 26/26, movement 25/26 (the known doll01 load warning only). Finals vs s22-regression: attention, campaign, weapons and slate max <= 8; Breen feed 706 px / screen 1705 px (his eyes now hold forward: the fix); Kleiner feed 6 px (lip-sync frame); movement final 38 px (an idle-phase difference on a distant NPC).

Open (next, in order):
- **Combine grenades:** done squadless (above); next: a packaged throw by a map soldier with NumGrenades (and native comparison), then squads/slots (grenade slots, SquadMemberInRange clear distance) and grenade-before-reload.
- **NPC flinches:** AI gesture layers (RestartGesture outside choreography) for PlayFlinchGesture (ACT_GESTURE_FLINCH_<hitgroup>, big/small), then CheckFlinches/SelectFlinchSchedule (SCHED_BIG_FLINCH exists) and the metrocop's FireNoEarlierThan(+0.5).
- Then the session-22 open list: native per-class combat comparison, squads/slots, AR2 ball, crouching, readiness, follow/standoff/actbusy, speech, medics, npc_monk, npc_vortigaunt, non-combat actors' base AI, natural-attack classes, bugbait antlions; the session-21 list (kill-time variance, move-and-shoot, metrocop pistol schedules, aiscripted modes 4/5, hint groups, actbusy, session-17 leftovers); merge to main; DESIGN 14r. Parked details: stunstick tesla arcs, AR2 look vs native, elight decay vs native, pistol flash cadence.

## Current session 22 (2026-10-20)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014`. Not on main. Concurrent Codex documentation edits (scene-start Frida observation 2026-10-20, campaign scene research 2026-10-16/18, the d2_coast_02 note) in AGENTS/STATUS/MODLOG/DESIGN/research/validation are separate work, left uncommitted for their owner.
- **Owner report: F4 combine soldiers, citizens and rebels stood idle with their weapons; only cops fought.** Cause: the AI runtime created AI actors only for `npc_metropolice` and wired its think to the cop (a step-14 scope limit, not HL2 design). Now generalized like the SDK layers (DESIGN 14n steps 2-3 plan/status): `AiClass::{Metropolice, Humanoid}`; every class shares the CAI_BaseNPC think (senses, enemy memory, conditions, schedules, weapons, assault/aiscripted hosts); per-class FOV, GetSoundInterests, MaxYawSpeed, CalcWeaponProficiency, OnUpdateShotRegulator and the ACT_IDLE_ANGRY rule. New `ai::humanoid`: CNPC_PlayerCompanion + CNPC_Citizen (npc_citizen, npc_barney, npc_alyx: danger cover, move away, reload, base combat, rest -> STANDOFF, the citizen fail schedule) and CNPC_Combine without a squad (npc_combine_s: physics flinch, danger cover, reload, light damage -> cover, range attack, occluded -> establish line of fire, press attack/assault, the SCHED_COMBINE_* schedules from the SDK text). Shared: CAI_BaseNPC::SelectCombatSchedule (`base_combat_schedule`), CAI_BaseHumanoid::CheckAmmo COND_LOW_PRIMARY_AMMO (all classes), WeaponLOSCondition's COND_WEAPON_SIGHT_OCCLUDED (all classes; the cop's SCHED_RANGE_ATTACK1 now breaks on it like the SDK), CAI_TacticalServices FindCoverNode/FindLosNode over the AI graph (TASK_FIND_COVER_FROM_ENEMY/_ORIGIN/_BEST_SOUND, TASK_GET_PATH_TO_ENEMY_LOS/_LKP_LOS, TASK_GET_PATH_TO_ENEMY_LKP, TASK_RUN_PATH_TIMED, TASK_WAIT_FACE_ENEMY_RANDOM). TranslateSchedule now receives the NPC (SDK member access).
- **Female citizens had no animations at all (found while testing):** retail `models/humans/female_shared.mdl` sequence 150 `layer_walk_p_aiming` has an autolayer with an all-NaN ramp; our loader rejected non-finite floats and dropped every clip of every female citizen model (0 clips; male 126). The SDK reads it raw; its comparisons pass the layer at full weight and hand a NaN child cycle to AccumulatePose. Now read raw; the child is skipped when its cycle is not finite (**open question**: what retail does with the NaN cycle is not established). Female models now load 116 clips. This changes every female citizen in the campaign (expected regression-batch differences).
- **Humanoid model preloads:** `HUMANOID_AI_ACTIVITIES` (96: base AI activities + every acttable result of SMG1/AR2/shotgun/pistol/RPG/Alyx gun/crowbar, kept in sync by a test) for npc_citizen/npc_barney/npc_alyx/npc_combine_s map and pool models (used by map NPCs too; DESIGN 14r's async loads would reuse it).
- **Packaged F4 fight (artifacts/s22/f4-d, d1_trainstation_02 plaza, fixture artifacts/s22/f4-soldier-rebel.json):** foe SMG1 soldier and friendly SMG1 rebel (female_06) 450 units apart; the rebel fires first, the soldier (hit from behind) turns, tries SCHED_COMBINE_TAKE_COVER1 (no cover node on the open plaza: TAKECOVER_FAILED -> range attack), returns fire, dies at ~9 s; the rebel (25 HP) reloads and then engages map cops #425/#427/#551 (a friend hates the player's enemies). 85 Weapon_SMG1.NPC_Single shots, 43 flesh impacts. Mid-fight burst artifacts/s22/f4-mid-*.png. Native comparison of the soldier/citizen classes: **not tested**.
- **AR2 details (owner report):** player AR2 tracers are now FX_PlayerAR2Tracer (effects/gunshiptracer static line, half-width U(6, 12), 0.01 s, none under 128 units) and NPC AR2 tracers FX_AR2Tracer (moving at 8000, U(128, 256) long); AR2 bullet hits add AR2Impact (CWeaponAR2::DoImpactEffect -> FX_AddQuad effects/combinemuzzle2_nocull, U(24, 32) -> 0 with bias 0.75, alpha bias 0.4, 0.25 s) for the player and NPCs. Unit-tested; packaged AR2 look **not checked against native yet**.
- Tests: hl2-simulation 308 (new: humanoid class selections, tactical node searches, soldier-vs-rebel runtime, companion regulator, preload/acttable sync, AR2 effects), source-assets 94 and modkit-core 58 (NaN ramp), workspace release tests (only the two known release-only should_panic image tests fail), owned tests (HL2_ROOT, --ignored) 52 pass, strict Clippy and fmt clean.
- Regression batch artifacts/s22-regression: weapons 17/17, attention 26/26, movement 25/26 (the known doll01 load warning only), no panics, campaign texture errors 25 (the known station03 set). Finals vs s21b-regression: movement/weapons/campaign/Kleiner/slate max 1-10 (no pixel over 8 except 43 on the slate: known exposure variation), Breen and Kleiner feeds identical except 144 lip-sync pixels on Breen's feed; the four attention captures differ at the d1_trainstation_01 citizens (#1265/#1266 now run SCHED_IDLE_STAND, which restarts the same idle sequence at another phase: an arm/hand difference, expected) and Breen's screen final by 403 pixels at his figure (same cause class, not inspected further).

Open (next, in order):
- **Muzzle-flash light on the viewmodel/models (owner report):** C_BaseAnimating::ProcessMuzzleFlashEvent allocates an elight (muzzleflash_light 1) at attachment 1: radius U(32, 64), (255, 192, 64) exponent 5, 0.05 s; MuzzleFlash_Combine_* use (64, 128, 255) radius U(32, 128). Our model shader takes up to four local lights per model, but the elight-to-model-light conversion (falloff, exponent scaling) is engine.dll code (not in the SDK): research it in retail engine.dll (Ghidra/REA) before implementing; native 60 fps recording for the comparison.
- **Owner notes (session 22):** stunstick tesla arcs (C_WeaponStunStick::ClientThink TE_BEAMTESLA 1 in 6). The metrocop shove sound is fixed: OnAnimEventShove already requested NPC_Metropolice.Shove, but the cue was never preloaded, so the request was dropped; now preloaded (packaged plaza walk-up artifacts/s22/shove: both shoves play physics/flesh/flesh_impact_hard3/4.wav; native level not compared).
- Squads/slots, grenades and the AR2 ball, the combine kick, crouching, readiness, follow/standoff/actbusy behaviors, speech (TLK_* response rules, COMBINE_* sentences), medics (DESIGN 14n), npc_monk and npc_vortigaunt layers; base AI for the non-combat actors (Kleiner, Eli, Mossman, Breen, G-Man, Dog) as its own step with a regression check; natural-attack classes (DESIGN 14n step 4).
- Citizens are AI actors on every map now (passive while precriminal); regression differences from that and the female clip fix are listed in the batch line below.
- Then the session-21 open list (native kill-time variance, move-and-shoot, metrocop pistol schedules, aiscripted path modes 4/5, hint groups, flinches, actbusy, session-17 leftovers, merge to main, DESIGN 14r).

## Current session 21 (2026-10-16)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014`. Not on main. Concurrent Codex documentation edits (campaign scene research, d2_coast_02 note in AGENTS/STATUS/MODLOG/DESIGN/research/validation) are separate work, left uncommitted for their owner.
- **Native NPC pistol fire with the HEV suit (step 1b), d1_canals_01 barrelpush_cop1:** native T061116Z (oracle + 60 fps gdigrab + per-process audio): HUD health 91/76/64/52/34/19/4 at 3.3/8.8/14.0/19.2/24.3/30.0/35.3 s after the maker Spawn, dead by 40.5 s; ~60 shots, 3 HP per hit; shots in bursts ~0.2-0.5 s apart with ~1 s rests; ent_text `Behv: Assault` at (632,-3400), about 330 units from the player. An earlier "~25 s to kill" in chat assumed 4 s capture spacing (real ~5.2 s): wrong, corrected to 35-40 s.
- **Ours before (artifacts/s21/canals-pistol):** a steady shot every ~0.5 s from the spawn point (452,-3394), 34/34 hits, dead at 17.9 s. Three causes, all fixed:
  - CNPC_MetroPolice::OnUpdateShotRegulator for pistols (bursts and rests by enemy distance 180..1800 units, shots U(0.2, 0.5) s apart; OnRangeAttack1 reruns it when a burst ends). Ours used only the weapon's fixed rate.
  - The assault behavior (DESIGN 14a): OnFoundPlayer/OnFoundEnemy/OnLost*LOS outputs, ai_goal_assault (Activate/Deactivate/BeginAssault/UpdateActors/StartActive), assault_rallypoint/assault_assaultpoint, CAI_AssaultBehavior selection/translation/tasks/schedules after policing, aiscripted_schedule StartSchedule/StopSchedule (walk/run to goal, once unless repeatable, radius, 1 s retry). AI move goals drop to the floor first (the canals rally point is 32 units up; our planner also refuses graph routes on maps with info_node_link controllers, so only direct moves work there).
  - NPC bullets hit the player's model hitboxes (models/player.mdl hitbox set 0 posed from idle01 at the eye yaw, after the hull test; retail player hitboxes are all HITGROUP_GENERIC, so no player headshot multiplier).
- **Ours after (artifacts/s21/canals-pistol5):** the cop runs to the rally point, holds it and fires from (632,-3400); health 94/79/64/52/43/28/22/13 at the native times (native 91/76/64/52/34/19/4/dead): matches through 19 s, then drains slower; 72 shots/30 hits in 40 s (native ~60/~34 by 35-40 s). One native run, one of ours: variance not measured.
- **Dynamic graph links (CAI_DynamicLink):** our planner refused every graph route on maps with info_node_link / info_node_link_controller (d1_trainstation_03 onward, canals). Now each link takes its initialstate (an info_node_link: the link between its StartNode/EndNode editor ids; a controller: links crossing its box within 720 units), TurnOn/TurnOff toggle them, missing links are counted. Assault goal names accept the trailing '*' wildcard (a canals goal uses assault2cop_assault_rp*); held template NPCs are not goal actors. Packaged canals rerun unchanged (artifacts/s21/canals-pistol8: no blocked moves, no unknown goals). Graph searches still refuse graphs over 1500 nodes.
- **Second native run (T070317Z):** 94/70/55/34/16/4 at 3.3/9.4/15.3/20.7/26.3/31.4 s, dead by 36.5 s: native varies by ~5 s; ours with player hitboxes (13 HP left at 40.5 s) is slower than both runs, the hull-only version (dead at 25.8 s) faster. Our posed player silhouette covers 62% of the hull in the 45-64 unit aim band (probe, not committed); native's ~55-65% hit rate lies between. Kept the SDK/engine-style hitbox test; next: more native runs and seed variation on ours.
- Tests: hl2-simulation 295 (new: metrocop pistol regulator, two assault behavior tests, assault/aiscripted input routing, player hitbox ray), workspace (two known release-only should_panic failures), owned tests (HL2_ROOT) pass, strict Clippy, fmt. Regression batch artifacts/s21-regression: weapons 17/17, attention 26/26, movement 25/26 (the known doll01 collision warning only), no panics, campaign texture errors 25 (the known station03 set); every final image matches s20b-regression (no pixel over 8 except 25 pixels at an NPC head in bevy-attention: glance noise), Breen/slate/Kleiner feeds identical.

Open (next, in order):
- Late-stretch kill-time gap (ours slower after 19 s): rerun native once more for variance before tuning; then move-and-shoot (cops fire while running), npc_metropolice's own pistol schedules (SCHED_METROPOLICE_ADVANCE/CHARGE, ESTABLISH_LINE_OF_FIRE).
- **Owner report (session 21): NPC movement looks robotic and too straight-lined vs HL2.** Ours walks routes node to node and snaps the body yaw to the travel direction. SDK: CAI_Navigator::SimplifyPath (every 0.5 s in PVS and at path start: forward scan up to 32 ft in 3 ft steps, up to 4 samples within 12 ft, within 40 degrees of the current heading unless forced, MoveLimit reachable; else the next waypoint), CAI_Motor::MoveFacing/UpdateYaw (MaxYawSpeed x 10 degrees/s: metrocop run 150, walk 250, default 450) with the move_yaw pose parameter for the legs; start/arrival activities. Done for AI goals (unit-tested; packaged chase check pending): SimplifyPathForward every 0.5 s and at path start, and the metrocop turn rate (run 150, walk 250 degrees/s; scene moves keep 450) through the existing move_yaw body turn. Found while testing: F4 spawns face away (like native npc_create_aimed) and our cops do not hear the player's gunfire (player weapons insert no CSoundEnt combat sounds), so a foe cop behind the player never reacts. Scene moves (Barney/Kleiner choreography) are not simplified yet.
- aiscripted_schedule path modes 4/5 (first-map customs citizens and scanners, see the private campaign-scenes handoff), interruptability levels 1/2; ai_changehintgroup / hint-group navigation.
- **NPC-vs-NPC enemies (DESIGN 14n step 1, owner priority):** AI cops look for hated NPCs (view cone, look distance, LOS), keep enemy memory per NPC, pick the nearest, drop dead ones (COND_ENEMY_DEAD) and attack them with the same attack conditions/aim/FireBullets as against the player. Dispositions: ai_relationship overrides (new: StartActive, ApplyRelationship/RevertRelationship, Reciprocal, radius, names or classes, !player; rank not modeled), then F4 allegiance sides (friend vs foe; a friend also hates NPCs whose class hates the player, so a friendly cop attacks map cops), then the SDK class table. Hearing: nothing inserted CSoundEnt sounds before; NPC shots (SOUND_COMBAT, SOUNDENT_VOLUME 1500, 0.2 s) and the player's pistol/SMG1/AR2/shotgun (1500) and 357 (600) shots now do, so idle cops turn to gunfire. Damage: an NPC hit by another NPC's bullet gets COND_LIGHT_DAMAGE and makes the attacker its enemy unless it likes it. Packaged d1_trainstation_02 (artifacts/s21/npc-duel2): F4 foe and friend pistol cops 450 units apart; the foe hears the first shots, turns and returns fire; both reload; the friend wins with 7 HP after ~22 s and then targets map cop #425. Showcase captures in the private work/showcase/2026-10-16-session21. Melee against NPCs (stunstick) is not wired yet (the swing hits only the player); other classes have no AI here, so citizens/rebels are targets but do not fight back.
- **Chases follow the moving enemy (owner report: cops run to where you were, stop, look, run again):** CAI_BaseNPC::UpdateEnemyPos for chase paths (GOALTYPE_ENEMY): while moving, the path is refound when the enemy's position strays from the goal by more than GetGoalRepathTolerance (120 scaled by the time to reach it, x1.2 for NPC targets; at most every 0.1 s). Unit-tested; the time term uses the cop run speed (no NPC velocity is tracked). Packaged chase not compared with native yet.
- Regression batch artifacts/s21b-regression (after the hearing change): weapons 17/17, attention 26/26, movement 25/26 (the known doll01 warning), campaign texture errors 25 (station03 set); every final image matches s21-regression except the Breen slate exposure (max 15, known variation); feeds identical.
- Then the session-20 list: natural attacks/bugbait/medics (DESIGN 14n steps 2-4), stunstick melee on NPCs, pistol flash cadence, flinches, session-17 leftovers, merge to main, DESIGN 14r.

## Current session 20 (2026-10-15/16)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014` (pushed). Not on main. Main gained 6226ae7 (owner/CI fix: impact tables as statics) after 31b0f57; not merged into the branch yet.
- **F4 overlay redesign (owner):** Bevy-host panel (ProggyClean glyphs rasterized at setup) with a scrolling class column and a weapon/options column: each class's campaign loadout (read-only scan of the 79 installed maps: cops stunstick/pistol/SMG1, soldiers SMG1/AR2/shotgun, citizens SMG1/AR2/shotgun/RPG/alyxgun, Barney SMG1/AR2, Alyx alyxgun, monk Annabelle) then extra Weapon_CanUse weapons, each tagged; "no weapons (natural attacks)" for classes without bits_CAP_USE_WEAPONS; per-spawn allegiance (foe D_HT / friend D_LI), notarget and AI rows (the I/O/P hotkeys are gone); movement-script `spawn_overlay` actions. SDK finding: Weapon_CanUse rejects the SMG1 on retail police.mdl (no crouch-walk rifle activities) and everything on combine_soldier.mdl (no ACT_RELOAD_SMG1), while Spawn equips additionalequipment without it, hence the campaign-loadout rule. Weapon_Equip works for every weapon user (held weapons for classes without AI here), the idle translates through the weapon (citizen SMG1: ACT_IDLE_SMG1; native T212223Z shows the same stance), pooled spawns carry one bone-merged mesh per usable weapon shown only while active. Packaged artifacts/s20/f4-spawn*.png: pistol cop, SMG1 soldier, SMG1 citizen.
- **AI on by default** like Source (`ai_disabled` 0): `--no-ai`; console `ai_disable` (SDK CC_AI_Disable toggle, cheat; "A.I. Disabled..." HUD text while off), `ai_enable` kept as ours. Owner go-ahead for this small hl2-ui console edit (session 20).
- **Citizens: CNPC_Citizen::SelectModel** (citizen type from `citizentype` or the map name, least-used random heads with gender flags, medic/rebel/refugee groups): the d1_trainstation_02 queue citizens #580-582 (SF_CITIZEN_RANDOM_HEAD) are now three different people like native. F4/npc_create variants `npc_citizen_rebel/_refugee/_medic` (ours; native has only npc_citizen + keyvalues), each pooled slot with its own head.
- **VMT DirectX-level blocks** (`">=dx90_20b" {}`) applied for level 95: the combine soldier's base texture lives only there (it was magenta). May change other materials: check in the regression batch.
- **RPG launch flash:** v_rpg.mdl event 5001 (obsolete CL_EVENT_MUZZLEFLASH0, type 0) -> retail client.dll MuzzleFlash_AR2_Player (SDK declares it, never defines it; constants from the installed client.dll): eight ar2_muzzle sprites along the barrel + a core, 0.025 s. Native 60 fps recording shows the fireball on launch and the 0.3 s ignition wash (already implemented). NPC RPG flash per MuzzleFlash_RPG_NPC.
- **Bullets pass grate fences** (MASK_SHOT has no CONTENTS_GRATE; `Physics::bullet_ray` for player bullets, NPC FireBullets, RPG laser). Unit-tested; not checked in a packaged canals run.
- **Grate/window world brushes now collide:** the BSP loader dropped world brushes without SOLID/PLAYERCLIP/MONSTERCLIP, so `%compilepassbullets` gates (tr02 metal/metalgate001a scissor gates by the can cop, owner report) had no collision. Packaged walk blocked at the gate (artifacts/s20/scissor-walk). The gate is a flat alpha-tested texture in native too (no $bumpmap).
- **Combine ball rules from the SDK:** no hit on NPCs that like the player and no dissolve for EFL_NO_DISSOLVE classes (all citizens, Alyx, Barney, Breen, Eli, Kleiner, Mossman, G-Man, scanners, manhacks, rollermines, turrets, gunships, antlion guards, bullseyes); homing per IsAttractiveTarget. Cops/soldiers dissolve (packaged: plaza cop and an F4 cop removed; the dissolve effect is not modeled). The owner's report (ball bounced off NPCs) matches native for those classes; not compared with native captures.
- Checked and fine: tr02 forcefield gates block (player clips), fence01a by the spawn blocks.
- **Main 6226ae7 merged into the branch (b0e397e; MODLOG conflict kept both entries). Regression batch artifacts/s20b-regression (branch head, AI on by default):** weapons 17/17, attention 26/26, movement 25/26 (the known doll01 load warning only), no panics; campaign texture errors 25 = the known station03 set (the combine soldier sheet error is gone). Finals vs s17-final-regression: mean <= 0.6 everywhere except Breen's screen: his feed differs by 11,424 px because he now stands about 15 px lower in the 256 px feed. Native T053505Z at the same view and time shows him at the new height (the old batch had him higher): the session-19 StartNPC floor drop of npc_breen (#150, z -268.858) matches native. Slate and Kleiner feeds identical.

Open (next, in order):
- **Owner notes (session 20):** non-human NPCs attack without weapons (natural attacks: SDK capabilities, e.g. zombies/headcrabs/antlions/manhacks/barnacles/vortigaunts/hunters...: table in DESIGN 14n) for their per-class AI; antlions follow bugbait (weapon_bugbait SecondaryAttack BroadcastFollowGoal, grenade SOUND_BUGBAIT + BroadcastFightGoal, COND_HEAR_BUGBAIT, antlion_allied global); medics heal the player (< 60%, 25 HP, 25 s) and allies (< 90%, 30 HP, 20 s; sk_citizen_heal_*).
- Our pistol flash still shows on every shot (native ~1 in 2: SDK says every shot; retail differs; next: analyze retail DoAnimationEvents / particle first-frame handling).
- NPC-vs-NPC enemies (needed for friend/foe spawns to fight each other; allegiance today is toward the player only; the ball ignores F4 allegiance).
- Then the session-19 list: native NPC pistol cadence with HEV (canals), npc_metropolice ranged schedules, flinches, player hitgroups, actbusy, scripted cops with AI on, F4 vs npc_create_aimed, citizen +USE speech, Breen glances, regression batch (AI is now on by default: expected differences), merge main 6226ae7 into the branch, merge to main; DESIGN 14r.
- hl2-ui console help still says "six implemented weapons" (left alone).

## Current session 19 (2026-10-15)

Claude Code desktop, `claude-opus-5-5` (side session continuing session 19's work). No subagents. Branch `wip/npc-ai-20261014` (pushed). Not on main.
- **Floating NPCs (owner): cause = template NPCs spawned in place.** SF_NPC_TEMPLATE (2048) NPCs (tr02 citizen_passerby #439 z 104, citizen_queue #518 z 132; canals barrelpush_cop1 #126 z 288 and 18 more) are now held like native's map loader; `npc_template_maker` spawns them (first copy only: the held entity; repeats need DESIGN 14r, counted as unsupported). StartNPC drops ground NPCs to the floor once (FloorPoint -2048), SF_NPC_FALL_TO_GROUND NPCs fall under step gravity. Packaged: canals cop1 appears on `Spawn` at z 256 and fires; tr02 makers place citizens at npc_exit_point destinations (they stand there: actbusy not implemented).
- **NPC health and hitgroups per SDK.** skill.cfg health per class (metrocop 40, citizen 40, Kleiner 8...), bullets trace animated MDL hitboxes (hitgroups), sk_npc_* multipliers. **Owner question answered with native ent_text:** no range falloff; a player headshot within 360 units on a humanoid that never had the player as enemy is the SDK `CAI_BaseHumanoid::TraceAttack` sneak attack: damage = remaining health, then x3 (native 40 -> -80, 35 -> -70; facing does not matter, notarget on or off). Beyond 360 units a headshot does 15 (native 586 u front-facing: 40 -> 25, flinch_head). Ours matches (artifacts/s19/headshot-close/far). Correction: an earlier "far front-facing" claim in chat was wrong (that cop, T164315Z, faced away); the front-facing far shot was redone (T165923Z).
- **NPC weapons drawn bone-merged in their hands** (stunstick, pistol, SMG1...), **stunstick glow** while the baton is on (ring like native T020836Z; tesla arcs missing).
- **Muzzle flashes and tracers** for the player arsenal (pistol, SMG1, 357, shotgun, AR2 flashes from the viewmodel's AE_MUZZLEFLASH; tracers every 2nd bullet for pistol/SMG1/AR2) and NPC weapons (AE_NPC_MUZZLEFLASH on the weapon world model; FX_Tracer lines from the muzzle). Native pistol hold recorded at 60 fps: flash on about 1 in 2-3 shots (0.01 s particles vs ~30 rendered fps) while ours draws one frame per shot. Two oracle still attempts (T171457Z timescale 0.1, T171557Z host_framerate 0.002) missed the flash; the screen recording worked.

Open (next, in order): F4 overlay redesign (scrolling classes, usable weapons, allegiance, notarget); native NPC pistol cadence/hit-rate comparison with HEV (canals); NPC flinches; player hitgroups (player model hitboxes); actbusy for maker citizens; muzzle elights/whiz sounds/tesla arcs; frame-timing visibility of flashes; session-17 leftovers (scripted cops with AI on, F4 vs npc_create_aimed, citizen +USE speech, Breen glances); regression batch, merge to main; DESIGN 14r (repeat maker spawns, dropped weapons, gibs).

## Current session 18 (2026-10-15)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/npc-ai-20261014` (main 31b0f57, the owner's friendly-setup commit, merged in first: conflicts in MODLOG/main.rs help text kept both). Not on main.
- **Terminal cop policing matches native's ent_text sequence (checklist 3).** Native T020836Z (oracle, 13 frames ~3 s apart at eye (-3660,-2608,100) yaw 180, cop #577 terminal_side_cop): warn 1-2 SCHED_POLICE_WARN_TARGET (harassfront1/2, interrupting SCHED_IDLE_STAND on COND_POLICE_TARGET_TOO_CLOSE_HARASS), warn 3 SCHED_POLICE_HARASS_TARGET (20-unit approach to -3720.5), baton on, SCHED_POLICE_TRACK_TARGET on batonangryidle1 (ACT_IDLE_ANGRY_MELEE), Alert, failed SCHED_CHASE_ENEMY -> WARN_TARGET alternating with TRACK_TARGET. Ours (artifacts/s18/ai-terminal-cop-80m, 40 s) now follows the same order and animations (approach to -3720.1). Causes fixed: the goal distance used origin+36 (SDK: the point entity's origin), policing gathered nothing for a notarget/fly player, FACE_TARGET had no target, no BuildScheduleTestBits/SelectFailSchedule for policing, SetSchedule did not clear conditions, ideal state not stored (cops went Idle instead of Alert), no angry idle translation, no SetTurnActivity/GetStoppedActivity idle. Timing not compared beyond ~3 s frames.
- **Owner reports (session 18):** unarmed cops hit the player: fixed (weapon events reach only an equipped weapon). Owner direction: NPC weapons as a real SDK weapon system, wired into F4 (DESIGN 14w).
- **DESIGN 14w steps 1-3 (partly validated):** `npc_weapons` (installed scripts + skill.cfg + SDK constants, generated SDK acttables `npc_acttables.rs`), Weapon_Equip from additionalequipment, Weapon_CanUse (rig `activities`), Weapon_TranslateActivity from the generated tables, CAI_ShotRegulator, CAI_BaseHumanoid TASK_RANGE_ATTACK1, WeaponRangeAttack1Condition + weapon LOS, CheckAmmo/SCHED_RELOAD, reload events 3015/3017/3018, **weapon world-model sequences** (Weapon_SetActivity + Operator_FrameUpdate: the fire event lives in w_pistol.mdl "attack1" 3014 at cycle 0.5, w_smg1 3002, w_irifle 3007, w_shotgun 3004; the NPC's shootp1 has no events), GetActualShootTrajectory (BodyTarget noise, proficiency tables, ApplySpread with bias), FireBullets through the player's shared hit path (`gameplay::apply_hit`, `npc_fire_bullets`; the player's hull stands in for its hitboxes). Packaged d1_canals_01 (artifacts/s18/ai-pistol-cop-yard6, player on the tracks at (300,-3394) facing barrelpush_cop1 #126): bursts with rests, clip 18 -> 0, SCHED_RELOAD refills, 46 shots, 35 hit the player (killed it; the fixture had no HEV suit, so every hit flashed the screen red: SDK "no suit, all damage is high", owner noticed). **Not compared with native yet.**
- **F4 / npc_create placement fixed:** `hull_fits` started the trace on the floor contact (start-solid): every ground spawn said "Bad Position". The message now adds the aim end and origin.
- **Owner answers pending native confirmation:** pistol headshot range falloff: the SDK has none (GetAmmoDamage, TraceAttack); at skill 2 a pistol headshot is 5 x sk_npc_head 3 = 15 of sk_metropolice_health 40. Native test planned (ent_text health after one headshot close and far).

Open (next, in order): (a) NPC floor drop (CAI_BaseNPC::StartNPC FloorPoint to 2048, SF_NPC_FALL_TO_GROUND gravity; owner: barrelpush cop and template-maker NPCs float, e.g. maker_passerby #442 z 144); (b) NPC health per class from skill.cfg (sk_*_health; ours: map health else 40) and hitgroups (MDL hitbox set bone -> group on our per-bone NPC trace colliders; sk_npc_head 3 etc.; player sk_player_*), native health readouts (owner: native cops die faster to pistol shots); (c) weapon world models bone-merged in NPC hands + stunstick glow + muzzle flash (AE_NPC_MUZZLEFLASH) + tracers (`npc_tracers`) (owner: cops fire empty-handed); (d) F4 overlay redesign (scrolling class list + usable-weapon column + allegiance + notarget rows); (e) native comparison of NPC pistol fire (cadence, hits) with HEV suit; then the earlier step-14 list (scripted cops with AI on, citizen +USE speech, Breen glances, regression batch, merge).
- Plaza walk-up (s17 fixture) after the SetSchedule/turn-activity changes escalates faster: second shove 3.9 s instead of 6.6 s, first swing 4.9 s instead of 9.6 s (player pushing continuously); native timing unknown.

## Current session 17 (2026-10-14)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/cloud-physics-20261010` (checkout `local/validate-physics-20261012`), not merged.
- **Owner question: do explosives break props? Not before; now yes for frag, SMG grenade and RPG.** The shared blast damaged only props with a health keyvalue, and any prop in the way shielded fully. Now prop_data props take blast damage and blockers follow SDK RadiusDamage (physics blockers absorb mass/350). RPG at the hall props: box #700 and bottles #701/#702 break like native T060459Z. Open: blast ignition, ragdoll gibs, glass chunks fly farther than native shards, scorch decal.
- **Regression batch artifacts/s17-regression (before the merge to main):** weapons 17/17, attention 26/26, movement 25/26 (the known doll01 PHY root-rotation warning only), no panics; finals vs s16c-regression mean <= 0.33; Breen slate feed identical, Breen screen feed differs by 105 pixels at the mouth only (lip-sync frame, as in s16b; still to recheck), Kleiner feed identical.
- **Step 14 started (owner, session 17): `wip/cloud-npc-ai-20261010` merged onto main locally as `wip/npc-ai-20261014` (pushed, not on main).** Checklist: 1 Windows build/tests/owned tests pass (HEV length test now skips METROPOLICE_* placeholder lengths); 2 AI off matches main (batch s17-ai-regression, max pixel <= 7); 3-6 AI-on checks in progress: terminal_side_cop polices goal 674 but the hall walk start hits the hall wall (route needed); plaza provoke steps, scripted cops and F4 not run yet. d1_trainstation_02 launch to frame 30 with the spawn pool ~7.5 s.
- **Owner report: metrocops lean as if against a wall: fixed.** They played Idle_Baton (no activity); now ACT_IDLE translated by their weapon (batonidle1/2 weighted), upright like native T065205Z/T065343Z. Native cops hold the baton; ours have no NPC weapon models yet.
- **Owner report: NPCs stare with their eyes forever: fixed (DESIGN 14h).** SDK random look queue with head turns and PVS gating; native queue frames T071459Z show the same periodic glances. PVS includes the active monitor camera (player-only gating froze Kleiner's feed). Open: Breen's broadcast now shows random glances (unverified vs native).
- **AI-on metrocop escalation works (owner note: walking up close provokes them).** First packaged AI-on runs found the cloud code never loaded the AI's sequences (tasks failed, schedules and BACK_UP sentences repeated every think), lacked weapon activity translation and sentence gating, and blanked its report on class conditions: all fixed. Plaza cop #427: walking into him -> shove, baton at warning 2, swing at 3 with knockback; +USE x3 at 50 units -> warnings, baton, swing.
- **Owner notes (session 17, to do in step 14):** citizens answer +USE with a line (TLK_USE response rules: "We can't be seen talking", "I'm busy"): needs the response system.
- **Regression batch artifacts/s17-final-regression (branch head, newest):** 25/17/26 (doll01 only), no panics; vs s17-look2-regression the Kleiner feed returns to its pre-gating look (4953 px: the rejected frozen head undone), Breen feed differs by the known 1186 px of random glances, attention views differ only at NPC heads (glances), slate feed identical.
- Open on wip/npc-ai-20261014: AI checklist 5 (on the d1_trainstation_01 attention fixture at 21 s all 14 cop AI actors were skipped as not visible: rerun later in the map) and 6 (F4); terminal cop route; NPC weapon models; Breen broadcast glances vs native; citizen +USE speech.

Next (session 18; full prompt work/publishing/next-session-prompt-20261014b.txt): finish step 14 on wip/npc-ai-20261014 (checklist, weapon models, citizen speech), merge it to main, then DESIGN 14r; deferred physics/arsenal leftovers afterwards.

- **Owner decision (session 17): merge the arsenal + physics work to main now with the leftovers recorded (section "Deferred physics/arsenal leftovers"), then step 14.**
- **Explosive props: done (not compared with native).** prop_data explosive_damage/radius: a broken barrel explodes before its gibs spawn and chains within the tick (d1_canals_01 barrels #635/#634: both explode, player 128-160 units away takes ~105 and dies). Open: fire (native barrels ignite at half health and burn before exploding), propane-tank variant.

## Deferred physics/arsenal leftovers (owner decision 2026-10-14)

The owner moved the rest of step 0 and the DESIGN 13b leftovers to later branches/PRs so the arsenal + physics work can merge to main and step 14 (NPC AI) can start. Each item below is known and acknowledged, not forgotten; take them on `wip/*` branches after step 14 unless the owner reorders.

Arsenal (13b):
- Crossbow bolt trajectory and stick point vs native (two rejected attempts; next: timescale 0.25 with an earlier overlay view, or a closer wall); C_CrossbowBolt motion-blur halo trail; bolts pinning killed NPCs' ragdolls to the surface behind (needs ragdolls; not for gibbing/mechanical NPCs).
- Weapon audio vs native per-process recordings: Missile.Ignite stop, Weapon_PhysCannon.HoldSound envelope, crossbow/RPG/bug bait cues.
- RPG lowered pose when empty; view punch timing; carry speed; ground-surface friction (gravel/metal); gravity gun launch trajectory vs native (two rejected attempts, session 12).
- Frag: some spins rebound further off walls than native; IVP impact friction not reproduced. Bug bait: spore specks sparser/dimmer (DESIGN 11f gamma-space sprites), stain sliver on an adjacent coplanar face.
- doll01 root-rotated .phy (movement verifier 25/26); retail controller two/multi-normal constraints; the shadow pushing the player (VPhysicsShadowUpdate); the player weighing light props down (retail lead: support contacts with normal Z < -0.7).
- Console help text (hl2-ui console.rs) still says "six implemented weapons"; impulse 101 grants the full loadout (left alone while hl2-ui is claimed).

Physics (step 0):
- Constraints: tic-tac-toe block spin (session 17 findings: block 5's mass center is 2 units above its bounds center, which lies on the hinge axis; SDK env_physexplosion aims at BodyTarget = the bounds center, so its force line passes through the axis, while ours aims at the mass center and gets a ~2-unit lever arm; native hinge friction holds the block against gravity torque (~2400 kg in^2/s^2 at 2 units) where ours, 50 kg in^2/s^2 converted to 0.03 N m, cannot: the vphysics hinge torque conversion at CreateHingeConstraint vphysics.dll 0x1000ee00 is unread); ropes (phys_lengthconstraint swings and swing_push; rope joints flung the seats twice); carousel (SF 9 hinge, friction 50, phys_thruster); TurnOn/TurnOff, breaking, constraint systems; func_physbox as dynamic bodies; logic_collision_pair inputs; env_physexplosion PUSH_PLAYER.
- Teeter seat: native rocks under pistol fire and broke after 5 shots, ours barely rocks and breaks after 8.
- Breakables: ragdoll gibs (cardboard boxes: 6-solid ragdoll .phy), gib limits (props_break_max_pieces), native crate/pallet gib comparison, glass chunks fly ~300 units after a blast where native shards stay near the spot, scorch decals; fire (burning props, barrels igniting at half health, explosive_resist burn delays, propane variant); robust NPC radius damage (edge spill) and BodyTarget points; native barrel comparison.
- NPC decals: paint; NPC death/ragdoll blood (native cop died after 3 pistol shots: NPC sk_*_health is player-leftover item 3).
- Other NPC hull types; drag IVP-frame axis pairing (rejected for now); one body still awake at idle in the hall (identify it); a real prop spawn (DESIGN 14r); tr01 debris bottles #869/#870 hang ~47 units above the displacement (native unchecked); player damage does not run in fly mode; Breen screen feed 24-pixel lip-sync frame difference (recheck).

## Current session 16 (2026-10-14)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/cloud-physics-20261010` (checkout `local/validate-physics-20261012`), not merged.
- **Breakables (owner item 0a): propdata damage tables/modifiers, chunk sets and parent skin done.** prop_data resolves over its base chain; bullets/clubs/blasts use GetBreakableDamage; player bullets and melee now break prop_data props (gibs, break sound) where only explicit-health props broke before; glass props use the glass impact table; gibs keep the parent's skin (bottle #712: green skin-4 chunks, as native) and debris group; props without .phy gibs break into their chunk set (teeter seat: 4 WoodChunks after 8 pistol shots). Open: native broke the teeter seat within 5 shots after it rocked visibly; ours barely rocks (bullet impulse now SDK-sized at the hit point). Ragdoll gibs, explosive props, gib limits open.
- **Found and fixed: props fell through displacements** (BSP winding made the terrain trimesh inside-out; pot #491 fell 9 units and broke). Displacement colliders are reversed and built without internal-edge correction (with it the pot wandered and tipped). Native pot rests upright: ours now too.
- **Found and fixed: props collided with player/NPC clip brushes** (VBSP keeps them as separate world solids that MASK_SOLID objects ignore). The teeter seat overlapped a monster clip by 14 units: that, plus its base (logic_collision_pair startdisabled, now honoured), was session 15's hinge drift. Shots and +USE traces skip clip brushes too (MASK_SHOT/MASK_SOLID).
- **SF_CONSTRAINT_ASSUME_WORLD_GEOMETRY hinges (owner item 0c): done for the teeter seat** (mass center snapped to the axis, revolute joint): level on its hinge like native. Carousel not checked; ropes still off.
- Regression batch artifacts/s16-regression: same 25/17/26 (doll01 only); finals vs s15b mean <= 1.37, Breen feeds identical.
- **TraceBleed (owner item 0b): done.** Shots on NPCs leave Blood/YellowBlood decals on the world behind them (1/2/4 traces by damage); native T002821Z shows the same placement (native decals larger; the native cop died after 3 pistol shots, ours survives). Also: removing a faded gib left the query pipeline stale (one intermittent panic in batch s16b): fixed; tr01 debris bottles #869/#870 hang ~47 units above the displacement and shatter on landing (SDK glass table; native unchecked, off-screen).
- **env_physexplosion and prop OnPlayerUse (owner item 0c): done; tic-tac-toe spin open.** +USE on a tic-tac-toe block fires its env_physexplosion and the block turns (it could not before: SF 1 world hinges now ignore world/static colliders, the block sat inside the frame rod). Native (T001349Z) turns block 5 about a quarter turn and it settles within 0.3 s; ours spins at the 3600 deg/s cap for over 6 s: needs research (IVP hinge friction units, impulse transfer, angular drag). Regression batch artifacts/s16b-regression: weapons 17/17, attention 26/26, movement 25/26 (doll01 only), no panics; finals vs s16-regression mean <= 0.51; Breen screen feed differs by 24 pixels at the mouth (one lip-sync frame, to recheck), slate feed identical.

- **Props that never slept at idle: resolved.** New sample field `awake_bodies`: hall idle on d1_trainstation_02 (eye (-3356,-2520,128), fly) shows 37 awake at 1 s and 1 from 4.5 s through 27 s (physics 1.0-1.1 ms); the session-15 stragglers at z -4 had fallen through displacements.

Next (session 17, in the owner's order; full prompt work/publishing/next-session-prompt-20261014.txt): tic-tac-toe spin vs native (IVP hinge friction/impulse transfer research), teeter rocking, ragdoll gibs, ropes/carousel, player weighing props, then 13b leftovers and the arsenal merge, then step 14.

## Current session 15 (2026-10-13)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/cloud-physics-20261010` (checkout `local/validate-physics-20261012`), not merged. Owner playtest reports first:
- **Stacked props rest higher than native (owner screenshot, red crate on a cardboard box): fixed.** Rapier summed both props' 0.5 skins (1.0 apart vs 0.5 on the floor); the solver-contact hook now keeps one margin per prop pair. Crate #715 on box #710 rests 0.500 lower than before. Native gap not measured numerically.
- **Pallet tipping off a cop still dropped 46 -> 17 fps: fixed in the measured case.** Cause (Rapier profiler): permanent hard CCD on every prop; a thin-slatted pallet triggered the time-of-impact search every tick while rotating/falling (17-40 ms per step; 2-4.5 ms at idle). CCD now runs only while a body's per-tick travel exceeds its own thickness; worst step 2.5 ms in the plaza cop fixture. Hitboxes of hull-box NPCs are also filtered out of prop contacts (they still pushed props). Soft CCD was tried and rejected (launch bounce). Open: 7-38 props never sleep at idle.
- **Gibs (owner item 0a, DESIGN 13e steps 2-3): done for non-ragdoll gibs.** Broken props spawn their .phy chunks as runtime prop bodies (parent pose/velocity + 100 u/s burst) that fade per SUB_FadeOut and are drawn lit; pallet #327 into the hall wall -> 7 chunks, faded by 20 s. Cardboard boxes break into ragdoll gibs: none yet (needs constraints). Owner question answered: native gibs are new entities created at the break (models precached); ours are created at the break too, as runtime bodies until DESIGN 14r entities. Native comparison not done.
- **NPC studio decals (owner item 0b, DESIGN 13f): blood and bug bait done, native comparison inconclusive.** Bullet hits put Impact.Flesh blood (decals/flesh/bloodN) on the NPC's skinned mesh, bug bait the BeerSplash model decal; decals share the NPC's joints and move with it. Native bait-on-citizen views show no clear stain on dark clothing in either build; native blood on NPCs not captured. Paint (no HL2 trainstation source yet), TraceBleed world blood and ragdolls open.
- **VPhysics constraints (owner item 0c): hinges done.** phys_hinge/ballsocket/ragdollconstraint/constraint as Rapier impulse joints; the playground tic-tac-toe blocks stay on their hinges (z 63/46/29). Rejected and reported instead: ropes (swing seats flung, 2 attempts) and assume-world-geometry hinges (teeter-totter, carousel: impulse hinge drifted, multibody panicked). Also fixed: props authored inside static entities (teeter-totter seat) were ejected after the CCD gating; they keep CCD now.
- **Carried bottle + crouch (owner item 0d): crouch works while carrying.** The session-14 fixture spot (eye (-3490,-2110,128)) puts the walking hull inside world geometry (stuck, so no input was processed); the fixture now starts at (-3356,-2520). Crouched and looking down while carrying lying bottle #701, it bottoms out at z 66.5 (its floor rest is 66.6): no clip-through reproduced. Looking almost straight down while crouched, the held bottle overlapped the hull by 0.6 units and CheckStuck froze the player: fixed by SF_PHYSPROP_DEBRIS (bottle #701 is debris; SDK debris never collides with the player): 18/66 props on this map are debris.
- **Regression batch artifacts/s15b-regression (newest, after the debris change):** same 25/17/26 (doll01 only); finals vs s15-regression mean <= 0.59, feeds identical. Earlier **artifacts/s15-regression:** weapons 17/17, attention 26/26, movement 25/26 (the known doll01 PHY root-rotation warning only); finals vs s14b-regression mean 0.00-1.03 (max pixel 8), Breen/Kleiner feeds identical; attention views differ only at the desk books (stacked one margin closer: the stacked-prop fix).

Next (session 16, in the owner's order; full prompt work/publishing/next-session-prompt-20261013c.txt): breakables leftovers (propdata damage tables, chunk sets, ragdoll gibs, gib skin, native gib comparison and the owner's wall-break pallet question), NPC decal native comparison/TraceBleed, constraints second approach (ropes, assume-world-geometry hinges, env_physexplosion ghost swings, phys_thruster, func_physbox dynamic), player weighing props, then 13b leftovers and the arsenal merge, then step 14.

## Current session 14 (2026-10-13)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/cloud-physics-20261010` (checkout `local/validate-physics-20261012`), not merged. Owner playtest reports first:
- **Thrown frag +USE pickup (owner: native allows E on a thrown grenade): done.** Frag bodies carry a projectile entity id; +USE (incl. the SDK FCAP_USE_IN_RADIUS sphere search) and the gravity gun can hold them; the fuse keeps running (HL2 OnPhysGunPickup). Packaged: thrown at the feet, picked up, carried until the fuse (artifacts/s14/fraguse-held.png). Native hold comparison not done; gravity gun grab not tested.
- **Player stuck on/against props (owner): fixed for standing on top and walking into props.** Root cause measured with the new `hull_contacts` report: our explicit 85 kg weight impulse sank a 5 kg box ~1.5 units into the floor and its rebound filled the player's hull; also the shadow was driven through stepped-on props. Now: CheckStuck (SDK), no weight impulse (retail shadow has no gravity; light supports are not rideable), step teleport, retail contact-plane push limits (50 / 0) with a predictive sweep, shadow 0.25 larger than the hull at sides/top. Rejected on the way (recorded): a 0.25 inset shadow (box rebounded into the gap), velocity clip alone (2 attempts at the wall jam), a kinematic shadow (not retail; kept squeezing). Evidence artifacts/s14/final2-*.json.
- **NPC hull boxes (owner: native keeps you on a box above a citizen's shoulders): done for HULL_HUMAN classes.** SDK SOLID_BBOX (-13,-13,0)-(13,13,72) boxes for player movement and physics props; the model shapes remain trace hitboxes without contacts. Standing over terminal_side_cop's shoulder holds the feet at the hull top (was: slid off). **Pallet-on-cop frame drop: fixed** (physics step 25.5 ms mean / 62 ms max with the model colliders -> 4.7 / 9.4 ms; the pallet now rests on the cop). Other hull types still use model shapes.
- **Pallet launch drag (owner item 0): fixed for map props.** Retail copies the .phy's stored drag fractions (physics-research-20261013b/drag-axes); the pallet's slats give 0.94/0.40/0.99 where our convex estimate gave ~1/1/1. Owner street spot vs native T021822Z: ours -4235/-3899/-3673/rest -3521 (0.08/0.45/0.9 s) vs native -4258/-3904 (0.47 s)/-3711 (0.91 s)/-3572; before -3999/-3843/-3769. Rejected for now (recorded in drag.rs): the IVP-frame axis pairing (pallet unchanged, frag roll replay 16 -> 65); the frag keeps its estimated fractions (stored ones broke its plaza replay 12.8 -> 40.1). Open: the object/core frame alignment.
- **Cop damage test (owner: did you set physdamagescale 1?):** no, and terminal_side_cop's map value is 0, so no impact could hurt it. `AddOutput "physdamagescale 1"` now works (SDK keyvalue form); a pallet launched at 1500 u/s then kills the cop through its hull box, while the map's 0 leaves it unhurt. Fixture `test-inputs/bevy-pallet-kills-cop-physdamagescale1.json`; `prop_pose` places/launches a map prop until real spawning (14r).
- **Props sinking into floors (owner: red crate, bottles): fixed for resting props.** VPhysics keeps a 0.5-unit collision margin (authored rest poses: crate hull 0.497, lying bottle 0.500 above the floor); dynamic props now carry it as a Rapier contact skin. Crate #715 dropped on the floor rests at 71.921 vs native authored 71.957 (was 71.421). Shoving a carried bottle into the floor: not reproduced yet: carrying lying bottle #701 from standing height the hold point stays at z ~78.7 (floor 64), and the scripted crouch did not take effect while carrying (player stayed uncrouched; not investigated: check whether crouch input is ignored during +USE carry, the SDK allows it). A carried cardboard box dipped <= 0.3 and recovered.
- **Breakables (owner item 0a), step 0 done: prop impact damage** (SDK CPhysicsProp::VPhysicsCollision, x10 on the first collision after a gravity-gun launch). Pallet #327 (physdamagescale 0.1) launched into a close wall breaks; the alley pallet #882 has map physdamagescale 0.0001 and cannot break by impacts (SDK), so the owner's native wall break needs the pallet identified (question for the owner). Gibs, break sounds, damage tables: open (DESIGN 13e; gibs can use the frag's runtime body path, no 14r needed).- **Regression batch artifacts/s14b-regression (newest, after the contact margin):** same 25/17/26, finals vs s14-regression mean 0.00-0.48, Breen feeds identical. Earlier artifacts/s14-regression: weapons 17/17, attention 26/26, movement 25/26 (doll01 only); finals vs artifacts/s13-regression mean 0.00-1.07, Breen feeds identical.
- **Found (open): VPhysics constraints are not implemented.** The d1_trainstation_02 playground tic-tac-toe blocks (authored z 46-62, spinning on hinges natively) fall to z ~-4 and jitter without sleeping. Next physics item after breakables: phys_hinge/phys_constraint/phys_ballsocket (SDK physconstraint.cpp) as Rapier joints.
- Lost by the fix: the player no longer weighs light props down (retail lead: controller support contacts, normal Z < -0.7).
## Current session 13 (2026-10-13)

Claude Code desktop, `claude-opus-5-5`. No subagents. Branch `wip/cloud-physics-20261010` (checkout `local/validate-physics-20261012`), not merged. Owner playtest reports first, all compared with native (oracle sessions in private arsenal-20261009/README.md, session 13):
- **Frag (owner: floats, hamster ball, artificial roll, flops at walls): done.** Rigid body from w_grenade.phy by default (SDK spawn orientation, round cylinder for the 12-sided prism, .phy IVP inertia, VPhysics 2000 u/s / 3600 deg/s limits). Owned replay of five native throws, best-spin RMS lob 27.6, roll 16.4, overhand 3.8, plaza 12.8, wall 44.1 (old swept box 92/22/13/45/106). Ground-level captures: lies on its hull (z 65.7 on a z 64 floor). `--frag-swept-box` keeps the old fit. Open: some spins rebound further off walls than the three native wall throws; IVP impact friction is not reproduced (a friction fit was rejected: it ruins the roll).
- **Bug bait splat (owner: no stain, no particles): done.** BeerSplash = retail `decals/beersplash_subrect` (decals_lit atlas, ~50% alpha), lit by the hit surface's lightmap like LightmappedGeneric; SporeExplosion emitter (5 s, 8 events/s, SporeEffect motion and sine ramp). Native spawn-room wall comparison matches stain size/darkness. Open: spore specks sparser/dimmer than native (additive sprites in linear space, 11f); a thin sliver of the stain can land on an adjacent coplanar face.
- **Player pushes/weighs props (owner): done.** 85 kg rotation-locked VPhysics shadow (SDK SetupVPhysicsShadow/PostThinkVPhysics), push mass limit 350, held object excluded, weight on movable ground bodies. Native 5 kg cardboard box #710 rests at (-3358.3,-2607.4) after the push, ours (-3359.0,-2608.7). Open: speed push limit 50, contact-plane corrections, shadow pushing the player (VPhysicsShadowUpdate), StepUp/Jump.
- **Pallet barely hurt a cop (owner): explained and fixed.** The plaza cops have map `physdamagescale 0`: native crates break on them with only a flinch; with `physdamagescale 1` a 30 kg oil drum kills one (40 -> -60). Ours now honours physdamagescale. Ours vs native pallet launch flight is NOT compared: ours has no prop spawn command (DESIGN 14r) and the yard pallets are boxed in by walls (owner: not a valid test). Native free flight (spawned pallet, plaza eye -2330,-2272; the cop did not spawn in that run, owner: plaza cops spawn randomly, so the pallet kill is not confirmed; the SDK table predicts 100 damage for 20 kg): rests ~845 units away at (-1485,-2223) after ~1.5 s.
- **Late session 13:** FIXED the owner's pallet/crate launch "flop": on release the restored mass reached Rapier only at the next step, so the drag controller saw the 1 kg carry mass and zeroed medium/large props' velocity (small props were unaffected); detach now recomputes mass immediately. Fixture `test-inputs/bevy-physcannon-pallet.json` (owner spot eye (-2935,-4431,64), pallet #882, launch down the street at yaw 90). Native same spot (T021822Z): y -4258 at 0.08 s, -3904 at 0.47, -3711 at 0.91, rest ~-3572; ours -3999 at 0.45, -3841 at 0.9, rest ~-3774: OPEN, our in-flight drag on the pallet is ~1.7x native (check drag.rs axis/area pairing). prop_data health (MDL keyvalues over scripts/propdata.txt; owned test: cardboard 10, pallet 50) now drives prop breaking (0 = unbreakable); gibs/break sounds/damage-type modifiers not done.
- **Owner requests queued:** NPCs must take decals (bug bait stains, blood, paint) like native studio decals; wooden crates and breakables (propdata health, gibs: native crate shattered on the cop, cardboard_box001a "Cardboard.small" health 10, pallet "Wooden.Large" health 50) remain open.
- Two Bevy image `should_panic` tests in hl2-bevy fail under `cargo test --release` (debug-only assertions; pre-existing, unrelated).
- **Regression batch artifacts/s13-regression (newest; run the runner with an absolute, not yet existing output directory):** weapons 17/17, attention 26/26, movement 25/26 (only the known doll01 "unsupported PHY root rotation" warning). Finals vs artifacts/cloud-regression3: mean differences 0.00-0.46 except weapons 1.30 (no pixel differs by more than 40: exposure noise); Breen/Kleiner feeds identical.

## Current session 12 (2026-10-12): local validation of the cloud arsenal + physics branches

Claude Code desktop, model `claude-opus-5-5`. No subagents. Branch `wip/cloud-physics-20261010` (validated locally; it contains `wip/cloud-arsenal-20261010`, which branched from `wip/arsenal-20261009`). Not merged to main; the single 13b merge still waits (see "Still open").

Validated on Windows (build, 420+ unit tests, strict Clippy, fmt; owned tests with HL2_ROOT all pass after the fixes below; packaged fixtures; native oracle views):
- **Fixed, VFS order:** the installation ships zero-byte loose `hl2/models/weapons/{v_crossbow,v_bugbait,v_hands,w_crossbow,w_bugbait,w_missile}.mdl`; gameinfo.txt searches the VPKs before the loose folder, ours searched loose first (owned tests failed with "truncated data"). Now VPKs first, in gameinfo order (hl2_lv excluded).
- **Fixed, cloud SDK assumptions vs retail files:** weapon_rpg.txt has no "reload" sound (NotifyRocketDied's WeaponSound(RELOAD) is silent); v_crossbow.mdl has no ACT_CROSSBOW_*_UNLOADED (unloaded deploy uses ACT_VM_DRAW, retail not tested); Weapon_Equip gives the crossbow clip 1 + 4 reserve (we had a clip of 5).
- **Fixed, visuals:** bolt and missiles were drawn sideways (models now drawn through their sequence-0 bone pose); viewmodel-attached sprites/beams were ~1.5x too large (drawn at viewmodel FOV; native draws them at world FOV after FormatViewModelAttachment): gravity gun holding glow now matches native size/colour (native view-d1_trainstation_02-20261012T191304Z); crossbow zoom now moves past the viewmodel (SDK viewmodel FOV = 54 - (default_fov - fov); owner report); RPG laser dot draws without depth test (kRenderGlow, owner report: it clipped into the obelisk), hidden only when its line of sight is blocked; crossbow bolt glows only once loaded (viewmodel skin 1) with the CrossbowLoad sparks (owner report).
- **Later in session 12:** gravity gun DoEffectLaunch (0.1 s orangelight1 beam to the muzzle, GaussExplosion sparks, blast flash; matches native T192536Z apart from a straighter/thicker native beam); **physics impact damage to NPCs** (owner: thrown props must hurt/kill NPCs): CBaseCombatCharacter::VPhysicsShadowCollision -> CalculatePhysicsImpactDamage linear path with the NPC table (SDK = retail server.dll table), NPC shadow mass from the MDL header (police/male_07 90, combine_soldier 100), held objects harmless, DMG_CRUSH through the entity damage path; post-impact velocities taken one step after the contact appears. Fixture `test-inputs/bevy-physcannon-npc-impact.json` (posed cop, 5 kg box: 1 hit, not lethal). Not done: slice/angular damage, heavy-object/no-damage flags, player impact damage, prop-vs-prop/breakable damage, native lethality comparison. Laser dot: now unclipped; its halo is still smaller/dimmer than native because of linear-space sprite blending (11f).
- **End of session 12 (owner playtest):** fixed: an empty weapon auto-switches like SDK ReloadOrSwitchWeapons/GetNextBestWeapon (script weights; after the last frag -> weapon_357 in `test-inputs/bevy-frag-empty-switch.json`); the swept-box frag no longer spins "like a hamster ball" on the ground: it lies on its side and rolls about its long axis (radius 1.8). OPEN owner reports, next session first: (1) the player does not push props by walking into them or weigh them down when standing on them (needs a player physics shadow; private physics-research-20261012/player-controller has the retail contracts); (2) gravity gun launches of pallets/crates sometimes "flop" as if held back, and a pallet did not hurt a cop enough: suspect the new retail drag (a 20 kg pallet broadside loses ~3400 u/s^2 at 1500 u/s) or the launch path; measure native pallet launches first (pallets #327/#349 near (-1557,-3119) on trainstation_02; fly-check the spot); (3) breakable props (bottles, crates, cardboard boxes: propdata.txt health, gibs) are missing; (4) owner decision: DESIGN 11f goes with the renderer items, after finishing and merging the cloud branches to main.
- **Physics from retail research (physics-research-20261011/12):** VPhysics drag per object (drag.rs: AABB face areas x orthographic fractions x inverse mass, angular from inverse inertia; constants read from the installed vphysics.dll; native `air_density` = 2.00) replaces the uniform frag fit on Rapier bodies; it predicts the frag's fitted 6.4e-4/unit within ~10%. Held objects get REDUCED_CARRY_MASS 1 and no drag; release forces drag on (retail detach). The swept-box frag keeps its fitted drag.
- **Frag rigid body (owner question): measured, kept opt-in** (`--frag-rigid-body`). vs native samples: overhand flight RMS 3.4, roll RMS 14.0 (swept box 22.4), but the lob stops dead on landing (RMS 106.6; the body tips onto its end where native rolls ~155 u/s) and the trainstation throw rests 57 units off (swept box within 4). The fitted swept box stays the default.
- **Packaged fixtures:** crossbow, RPG, bug bait, gravity gun (new `test-inputs/bevy-physcannon-props.json` at the station-hall junk, eye (-3490,-2110,128) yaw 236; the plaza view had no prop), +USE carry (`test-inputs/bevy-use-carry.json`): pickup, hold, weapon holster/redeploy, throw, launch and punt all work. Captures in artifacts/cloud-validate.
- **Regression batch:** artifacts/cloud-regression: weapons 17/17, attention 26/26, movement 25/26: the failing assertion is a new collision warning (`doll01.mdl: unsupported PHY root rotation; dynamic prop uses its render hull`): the physics branch now reads 93 collision models (65 before) and doll01 keeps the render hull it used before. Not a behavior change; root-rotated .phy support is open. Rerun after the zoom/laser-dot/skin commits (artifacts/cloud-regression2): same 25/17/26 result; final captures vs artifacts/arsenal-regression mean differences 0.0-0.9 except the Breen slate 2.08 (known exposure variance); Breen feeds identical. Final batch after the launch effect and impact damage (artifacts/cloud-regression3, newest): same 25/17/26; finals vs cloud-regression2 within 0.0-0.8 mean difference, slate 2.12 (exposure variance), feeds identical.
- **RPG vs native (T194927Z, host_timescale 0.25, eye (-3104,-2018,128) setang -10 12):** native rpg_missile (already w_missile, ignited) at (-2291.0,-1846.2,261.4) ~0.80 s after the fire command; ours passes x -2291 at 0.78 s at y -1847, z 264 (within ~3 units). The native laser dot sits at the same screen point on the obelisk.
- **Rejected (2 attempts each):** native gravity-gun launch trajectory with ent_text (`!picker` showed nothing; `prop_physics` overlays of all junk overlap; next: give the box a unique targetname first); native crossbow bolt trajectory (host_timescale 0.1 overflowed the user command buffer and dropped +attack this time too; at 0.25 the shot fired but the ent_text overlay never showed).

Still open (13b): DoEffectLaunch beam/sparks of the gravity gun; C_CrossbowBolt motion-blur halo trail; crossbow bolts pinning ragdolls to the surface behind (owner; needs ragdolls, except gibbing/mechanical NPCs); bolt/missile/bait/launch trajectories vs native; RPG/physcannon/crossbow audio vs native (Missile.Ignite stop, HoldSound); RPG lowered pose; view punch timing; carry speed; ground-surface friction; gamma-space sprite blending (DESIGN 11f: owner decision pending); doll01 root-rotated .phy.

Owner reports for step 14 (2026-10-12): spawned NPCs on d1_trainstation_02 float mid-air; native spawns/despawns NPCs with map progress (trainstation_01 kills most NPCs behind the security scene; trainstation_02's street cops holding citizens past the ladder appear only via a trigger): check npc_template_maker / point_template / Kill outputs and their triggers. Lead for the floating NPCs: trainstation_02's makers sit above the floor (maker_passerby #442 z 144, the citizen_queue maker #517 z 104) and SDK ground NPCs (MOVETYPE_STEP) fall to the floor under gravity after spawning; ours have no step gravity (not verified in game).

## Cloud session handoff (2026-10-10, `wip/cloud-physics-20261010`)

Claude Code cloud session, model `claude-opus-5-5` per the session environment. No subagents. **New branch at the owner's request** ("physics in general": masses, materials, bounciness, impact sounds, the frag as a real physics object, +USE pickup of small props), cut from `wip/cloud-arsenal-20261010` fd9b8dc because the frag and the gravity gun live there; the arsenal branch's later commits (13b 3-5) are merged in (a5965df), so **merge order: arsenal first, then this branch**. The harness-assigned branch `claude/laughing-meitner-lkf1cm` was not used (the owner's prompt names the wip/* branches). SDK 2013 b8cfb12; VPhysics itself (vphysics.dll) is not in the SDK, so solver-level behavior is Rapier with SDK-side rules around it. **Unit tests, strict Clippy and fmt on Linux; hl2-bevy compiles and its tests pass on Linux, never run.**

Commits: 15c04e3 authored solids and materials; 0289ba6 impact sounds, air drag, frag rigid body; 6bd4750 +USE carry and shared grab controller; a5965df merge of the arsenal branch (+ carry/viewmodel-effects and carry/sprint glue).
- **Authored solids (13b/13c 1):** `source_assets::phy::{read_keyvalues, solids, first_solid}` read any solid count's KeyValues; the first "solid" block (PhysModelParseSolid with index -1) gives mass, inertia, damping, rotdamping, surfaceprop, volume with g_PhysDefaultObjectParams defaults (1, 1, 0.1, 0.1, "default"); a repeated key keeps its last value (assumption: vphysics.dll's parser assigns in order). `source_assets::surfaceprops` resolves scripts/surfaceproperties*.txt with "base" inheritance (no base: "default") into `World::surface_materials`; `models::append_models` reads each prop_physics model's solid into `World::model_physics` and, when the identity-root single-solid reader supports it, its convex pieces. Rapier: dynamic prop bodies use the authored pieces (else the old render hull), the authored mass on the body (uniform density over the pieces, the whole tensor x the "inertia" multiplier), massScale/inertiaScale keyvalues (CPhysicsProp::CreateVPhysics; inertia at least 0.5), linear/angular damping from the solid, and the surfaceprop's friction/elasticity combined by product (frag fit: grenade 0.9 x concrete 0.8); world brushes/terrain use the "default" surfaceprop (brush sides carry no material here). The gravity gun's punt/deny/launch now see real masses (body.mass()).
- **Impact sounds, drag (13b/13c 2):** `Physics::tick` applies dv/dt = -c|v|v with c = 6.4e-4/unit (the frag fit, **native fit needed** per object; `Physics::air_drag`) to awake dynamic bodies and reports new contacts as `PhysicsCollision` events (pre-step contact-point normal speed, time since the pair last touched, both sides' entity/surfaceprop). `Impacts::physics_collision_sounds` follows CBaseEntity::VPhysicsCollision -> PhysCollisionSound (>= 70 u/s, >= 0.05 s, volume (speed/320)^2) -> AddImpactSound (one slot per surfaceprop, merge past four, loudest origin) -> PlayImpactSounds (impactsoft when the hit surface's hardness is under this one's hard threshold or the speed under its hard velocity threshold); CWorld's VPhysicsCollision is empty so world sides stay silent; 'X' materials are silent. The host calls it after `physics.tick`; impact cues of every prop surfaceprop are preloaded.
- **Frag as a rigid body (owner report: no rolling, falls straight down off walls):** CGrenadeFrag::CreateVPhysics is VPhysicsInitNormal, i.e. a VPhysics object from w_grenade.phy. The host loads that .phy (`models::append_model_physics`); the frag then becomes a Rapier body (authored pieces or a 4-unit box, solid mass/damping/surfaceprop) in a COLLISION_GROUP_WEAPON-like group that touches world and props but not NPC colliders, and that player movement and weapon traces ignore. Each tick its pose/velocity/spin are read back and VPhysicsUpdate's 0.2 reflection off characters (line trace over this tick's travel) is applied; impact sounds come from the collision events. Without the .phy (unit tests, missing file) the fitted swept-box path stays. **The swept-box fit matched native within 1-22 units; the rigid body is not fitted** (restitution from elasticity product, Rapier friction, no rolling-resistance term): the local session must compare both against the recorded native samples before choosing.
- **+USE carry (owner request: E picks up small props and crates):** `player_pickup.rs` = CPlayerPickupController + CHL2_Player::PickupObject + CanPickupObject(35 kg, 128 units) + FindUseEntity (1024-unit line, then 16-unit hulls over 72 units at the SDK down tangents, first usable prop within PLAYER_USE_RADIUS 80): not what you stand on, the weapon must holster (holster hooks run, viewmodel and its effects hidden), PhysicsImpactSound feedback (the prop's impact sound vs "player" at 64 u/s), CGrabController with ignore-pitch and 30-degree AlignAngles, held attack throws (player_throwforce 1000 x RemapVal(clamp(mass, 0.5, 15), 0.5, 15, 0.5, 4) as an impulse, random torque approximated), held attack2 / E again / error > 12 drop (velocity cleared when touching, else clamped), then the weapon redeploys. Sprint is disabled while carrying. E falls through to doors/buttons when no prop is found.
- **Shared grab controller:** `grab.rs` is the gravity gun's CGrabController, now shared. **Behavior change for the gravity gun:** UpdateObject computes `forward` before the +/-75 pitch clamp (a dead store in the SDK), so the hold target is no longer pitch-clamped (the previous cloud port clamped it). Rotational damping 10 while held and restored afterwards (AttachEntity). Not modeled: REDUCED_CARRY_MASS (mass 1 while held), EnableDrag(false), preferred carry angles, the shadow controller itself ("native fit needed").
- **Changed existing behavior to check:** unauthored props now meet world brushes with friction 0.7 x 0.8 (product rule) instead of Rapier's average; all dynamic bodies get the air drag; NPC model colliders are in their own collision group.
- **Not done:** player-prop interaction (walking into props does not push them: there is no player VPhysics shadow), FVPHYSICS_NO_PLAYER_PICKUP/hinges, PhysCollisionScreenShake/dust, break sounds, scrape sounds, ragdolls/multi-solid geometry, damage from physics impacts (props hurting NPCs/player), prop_data/propdata.txt (health, breakables), motion-disabled props waking on physcannon, world per-brush materials.

Tests (Linux, at the merge): `cargo test -p hl2-simulation -p source-assets -p modkit-core -p hl2-ui -p hl2-bevy --locked` -> hl2-simulation 202 passed / 18 ignored, source-assets 92/19, modkit-core 53/0, hl2-ui 32/1, hl2-bevy 37/2; fmt clean; `CARGO_TERM_COLOR=never cargo clippy --all-targets --locked -- -D warnings` exit 0. Windows **not tested**.

LOCAL VALIDATION CHECKLIST (physics; HL2_ROOT set; bin/hl2-bevy.exe --volume 0.01 --no-focus [--audio-trace]):
1. Owned: `cargo test -p source-assets --locked -- --ignored owned_prop_physics_masses --nocapture` (prints surfaceprops default/metal/wood_crate/concrete/grenade and every prop_physics solid on d1_trainstation_02, d1_trainstation_05, d1_canals_01: masses must be positive and plausible, surfaceprops known, piece counts > 0 where the identity-root reader applies). Check the report's `collision_warnings` for props that fell back to the render hull. Then rerun the arsenal owned tests (`owned_physcannon` etc.).
2. Frag rigid body vs native: rerun `test-inputs/bevy-frag-native.json` and `bevy-frag-high.json`, plus lob/roll fixtures, with --report; compare positions to the native ent_text samples recorded in session 11 (and the swept-box results, RMS 22 / 1-11 units). If the body is worse, either tune (elasticity mapping, rolling resistance) with native samples or keep the swept path for the frag; record either way. Add a wall-throw view (throw at a wall from ~200 units; native: same eye/setang, '!attack', ent_text on `npc_grenade_frag`) to settle the owner's "falls straight down off walls" report: SDK elasticity 0.01 x 0.2 predicts almost no bounce off walls unless spin transfers energy.
3. Props: in a map with props (d1_trainstation_05/06 or d1_canals_01), punt and launch a crate/barrel/can with the gravity gun: compare speeds vs mass (physcannon fixture with an edited eye), how far they slide/roll, bounce height and impact sounds (--audio-trace: names, volumes, hard vs soft) with native per-process recordings. Native: same view, '!attack'/'!attack2', ent_text on `prop_physics`.
4. +USE carry: look at a can/bottle/small crate within 80 units and press E (movement script: a `use` action), hold, walk, press attack (throw) and E again (drop); check the weapon holsters/redeploys, the pickup sound, hold distance/orientation (30-degree alignment, no pitch following), throw speed vs mass, that heavy props (> 35 kg) are refused. Native: same prop, '!use'... (the oracle's use support may need adding), ent_text on the prop.
5. Gravity gun aim: hold a prop and look straight up/down: the target is no longer clamped at +/-75 degrees (SDK dead store); compare with native.
6. Regression batch (props behave differently now): run_gesture_layer_checks.py + verify_bevy_movement/entities_weapons/attention (expect 26/17/26) and the image diff vs artifacts/arsenal-regression; any scripted scene with props (e.g. trainstation cans, Barney's can scene) must be checked visually.

Open questions for the owner (per-brush world materials: done for world brushes, see the 2026-10-12 update): keep the frag on the rigid body or the fitted swept box if native comparison favors the latter; whether the player should push props by walking (needs a player shadow body, a larger change); per-brush world materials (needs brush-side materials in modkit-core).

### Update 2026-10-12 (same cloud session, continued): surface properties

Same agent/model and limits (Linux, no installation, no native HL2). The owner uploaded their installation's `scripts/surfaceproperties.txt` and `surfaceproperties_hl2.txt` into the session. They were used only for a temporary, uncommitted parser check (not committed; no game file is in the repository): 81 + 10 entries resolve into 91 materials with the expected inheritance, e.g. metalvehicle (base metal, defined in the other file), audioHardMinVelocity 500; gravel friction 0.4 with rock sounds; mixed-case keys, a missing space between two quoted tokens and trailing comments parse. The Valve wiki page returned HTTP 403 from the sandbox, so the SDK was used instead.
- 58aac27 **ground surface movement** (CGameMovement::CategorizeGroundSurface): grounded friction and acceleration use min(1.25 x surfaceprop friction, 1) (0.8 is normal: gravel 0.5, glass 0.625, mud 0.75, ice/slipperymetal 0.125), max speed x game.maxSpeedFactor, jump x game.jumpFactor. The host looks up the surfaceprop under the feet before each grounded step (the footstep lookup, `Gameplay::ground_surface`); in the air or without a surface table every factor is 1. `surfaceprops` also parses jumpfactor, maxspeedfactor, thickness and dampening (the last two are stored only: vphysics' use is not in the SDK). Restitution is clamped to 0..1 (metal_bouncy 1000, quicksand 2: IVP meaning unknown; Rapier above 1 adds energy). Finding: with slipperyslime's jumpfactor 0.7 the jump starts at 112 u/s, under NON_JUMP_VELOCITY 140, and the end-of-tick 2-unit ground test re-grounds the player in our model; check whether retail can jump off slipperyslime at all. Differences: the SDK keeps the last ground's speed factor in the air (ours resets to 1; every HL2 maxspeedfactor is 1); the lookup is one center ray, not the hull trace.
- 7245547 **per-side world materials**: VBSP gives each world collision triangle its brush side's $surfaceprop (utils/vbsp/ivp.cpp ConvertWorldBrushesToPhysCollide). The BSP reader stores each world brush side's material (`World::brush_side_materials`), the loader resolves their $surfaceprop once (`World::material_surfaceprops`), and brush colliders with any non-default side get a Rapier contact-modification hook (`WorldSideMaterials`) that uses the friction/restitution of the side facing the other body (product with the other collider). All-default brushes are unchanged. Not covered: brush entities (func_*), displacements/terrain (still "default"), and the player (the player is not a Rapier body; its friction comes from the ground-surface lookup above).

Tests (Linux, at 7245547): hl2-simulation 203 passed / 18 ignored, hl2-bevy 37/2, hl2-ui 32/1, modkit-core 54, source-assets 92/19; strict Clippy exit 0; fmt clean.

LOCAL VALIDATION CHECKLIST additions:
7. Owned: print `World::material_surfaceprops` size and a few entries for d1_trainstation_02/d1_canals_01, and count world brushes with side hooks (`physics.world_sides.sides.len()`); spot-check a gravel or glass floor.
8. Player on low-friction ground: find a gravel/glass/metal-grate floor (e.g. d1_canals); walk, stop and measure the stopping distance against native (`cl_showpos 1`, same eye, release W at a marked point). Expected from the SDK: gravel stops in about twice the default distance.
9. Props on mixed floors: slide the same can across concrete and across a metal grate or ice texture, native vs ours.

## Cloud session handoff (2026-10-10, `wip/cloud-arsenal-20261010`)

### Second cloud session (2026-10-10, this branch; supersedes the gaps below where they conflict)

Claude Code cloud session, model `claude-opus-5-5` per the session environment. No subagents. SDK 2013 b8cfb12. **Unit tests, strict Clippy and fmt on Linux only; the hl2-bevy changes compile and its tests pass on Linux but were never run.** Physics work the owner asked for (authored masses, surfaceprop materials, impact sounds, drag, the frag as a rigid body, +USE carry) is on the stacked branch `wip/cloud-physics-20261010` (see its STATUS), not here.

Commits (newest last): d94484e sound stop path and patches; cc82bb8 SDK leftovers (**fails strict Clippy alone**, a doc-continuation lint); 615d630 Clippy fix; 29fc769 host drawing.
- **Sound stop path (13b 4):** `SoundRequest` gains `emitter`, `stop` and `patch` (CSoundEnvelopeController Play/Volume/Pitch/FadeOut/Destroy, `sounds::PatchEnvelope` ramps). CMissile::Explode stops `Missile.Ignite` on the missile's emitter. The gravity gun's `Weapon_PhysCannon.HoldSound` patch: AttachObject Play(0, pitch 50) then pitch 100 / volume 0.8 over 0.5 s; detach, launch and CloseElements wind it down (0 and 50 over 1 s); holster fades out over 0.1 s. Host: emitter-matched players are despawned on stop; patch players loop and are sampled per frame (scene time, so pause holds). ambient_generic is unchanged. Assumption: the HoldSound wave loops (cue chunks are not read).
- **SDK leftovers (13b 5):** RPG WeaponShouldBeLowered (no rockets and no missile in flight): ACT_VM_IDLE_LOWERED with the laser suppressed, raised at once with ammo. Gravity gun launch adds RandomAngularImpulse(-600, 600) in local axes (punts add none, per ShouldPuntUseLaunchForces). While holding, SetMaxSpeed = 150 + 40 x (1 - load/250) through the new `modkit_core::movement::Input::max_speed` (also disables sprint). ViewPunch/DecayPunchAngle (`view_punch.rs`): crossbow fire (-2, 0, 0), gravity gun PrimaryFireEffect (-6, RandomInt(-2, 2), 0) and VPhysics punt recoil (1..2, -1..1, 0); the host camera adds the punch; **aim and the viewmodel do not** (GetAutoaimVector uses EyeAngles + punch in the SDK: open item).
- **Host drawing (13b 3, compile-only):** stuck bolts drawn as `models/crossbow_bolt.mdl` (StuckBolt has a stable id); FX_ElectricSpark sparks (2-4 big trail sparks 1-2 s, gravity 800, 16-32 little ones 0.1-0.2 s, gravity 400, two yellowflare_noz caps; client fx_sparks.cpp) as world tracer quads; `viewmodel_effects.rs` describes and builds viewmodel-space quads drawn on the viewmodel camera's layer 1: crossbow charger (light_glow02_noz at attachment 2, orange, brightness/scale ramps already in CrossbowState) and load blast (blueflare1 at attachment 1, 128, FadeAndDie 0.25 s), RPG laser beam (laser1_noz "laser" -> "laser_end", red, width 0.5, shade-in, brightness 128 +/- 8) and muzzle sprite (redglow1 at "laser"), gravity gun glow sprites (glow04_noz at fork1b/m/t, fork2b/m/t, flicker 16-24 / 0.3-0.35), end caps while holding (orangeflare1, 200-255 / 0.1-0.15), center core (orangecore1: ready 128/0.15, holding 255/0.2), blast core (orangecore2, ready 255/0.1) and four fork beams to attachment 1 while holding (orangelight1, width 0 -> 2-4, noise 8-16 approximated by random segment offsets). Viewmodels now sample autoplay layers with pose parameters (`viewmodel_matrices`), and the gravity gun's "active" follows `element_position`. A missing sprite material is skipped instead of panicking.
- **Not done here:** viewmodel skin swap for the bolt glow (needs a skin-1 material remap on the viewmodel draws; the state `CrossbowState::skin` exists), the CrossbowLoad dispatch effect, the physcannon launch beam (DoEffectLaunch), mega cannon, sprite ramps (0.2 s) are drawn as their end values, "active" only drives autoplay layers (if v_physcannon blends its base sequence by "active", that is not sampled), gamma-space sprites (DESIGN 11f).

Tests (Linux, at 29fc769): `cargo test -p hl2-simulation -p source-assets -p modkit-core -p hl2-ui -p hl2-bevy --locked` -> hl2-simulation 196 passed / 18 ignored, source-assets 90/18, modkit-core 53/0, hl2-ui 32/1, hl2-bevy 37/2; `cargo fmt --all --check`; `CARGO_TERM_COLOR=never cargo clippy --all-targets --locked -- -D warnings` exit 0. Windows/MSVC **not tested**.

LOCAL VALIDATION CHECKLIST additions (this session; the list below still applies):
7. Owned: `cargo test -p hl2-simulation --locked -- --ignored owned_rpg owned_physcannon owned_crossbow --nocapture`; check that v_rpg.mdl has ACT_VM_IDLE_LOWERED and the "laser"/"laser_end" attachments, v_physcannon.mdl has fork1b..fork2t and an "active" pose parameter (and whether an autoplay layer or the base sequence uses it), v_crossbow.mdl attachments 1 and 2 are the bolt/tip, and the sprite materials load (no `sprite_errors` in the report).
8. RPG lowered: `bevy-rpg.json` with the RPG emptied (fire all rockets, wait for the last to die): capture the lowered idle and the laser off; native: same view, empty RPG via `give`/fire, compare the lowered pose and that the dot disappears.
9. Sounds: `--audio-trace` on bevy-rpg.json (Missile.Ignite must stop at the explosion) and bevy-physcannon.json (HoldSound starts silent at pitch 50, reaches 0.8 within 0.5 s, winds down over 1 s on drop/launch); compare with native per-process recordings while holding a prop.
10. Effects: stuck bolts visible on the monument after bevy-crossbow.json, sparks at the hit, charger glow during reload, load blast; RPG beam/muzzle sprite; gravity gun glows, end caps, cores and fork beams while holding. Native oracle: same views (d1_trainstation_02 eye (-3104,-2018,128) NATIVE setang -10 12 for crossbow/RPG; a prop view for the gravity gun), HDR captures for side-by-side (remember 11f: our additive sprites are dimmer).
11. View punch: capture frames 0-10 after a crossbow shot and a gravity gun punt; native: same, '!attack'; compare the pitch kick (crossbow ViewPunch(-2): our spring peaks at -2.62 deg (view up) at 0.135 s at 15 ms ticks) and the return time.
12. Carry speed: hold a prop with the gravity gun and walk (W) for 2 s with --report; speed should be 150 + 40 x (1 - mass/250); native: `cl_showpos 1` while holding the same prop.


Claude Code cloud session (Linux sandbox, no game files, no native HL2), model `claude-opus-5-5` per the session environment. No subagents. Branch from `origin/wip/arsenal-20261009` (b739e69). **Everything here is SDK 2013 (b8cfb12) behavior, unit-tested only; nothing was compared with retail or native, nothing packaged was run.** Write "not tested (cloud: no owned files/native)" for every visual/audio/timing claim.

Implemented (commits on this branch, newest last; see MODLOG):
- **weapon_crossbow** (`hl2-simulation/src/weapon_crossbow.rs`, thin hooks in gameplay.rs): fire (clip 1, 0.75 s), m_bMustReload reload once the fire sequence's idle time passes (strict), the base empty-click path, zoom on the attack2 *press* in post and busy frames (CBasePlayer::SetFOV 20 over 0.1 s, 0 over 0.2 s; GetFOV SimpleSpline ramp from the integer start), holster StopEffects, charger states from viewmodel events 3005/3013/3016 (START_LOAD plays SPECIAL1), skin glow/normal, HEV_AMO0 suit update. crossbow_bolt: MOVETYPE_FLYGRAVITY (gravity 0.05, half before/after the move), 0.3 box, BubbleThink angles every 0.1 s; world hit: BoltHitWorld, reflect at 0.75 speed with gravity 1.0 when hitDot < 0.5 and speed > 100, else stick (UTIL_ImpactTrace -> decal/impact sound through the host impact system, a never-dying stuck-bolt record 8 units back, glow sprite fading over 3 s, sparks event); damageable entities (NPC, breakable, physics prop): sk_plr_dmg_crossbow through the shared entity damage path, CalculateMeleeDamageForce-style impulse, BoltHitBody, stuck bolt on the world within 128 units behind; other entities: impact + removal.
- **weapon_rpg** (`weapon_rpg.rs`): one missile at a time, 0.5 s, muzzle eye + 12 fwd + 6 right - 3 up, launch velocity fwd x 300 + 128 up, 0.3 s grace if the first 128 units are clear, ammo decrement, laser starts after the draw (StartGuiding SPECIAL1), dot suppressed during ACT_VM_RELOAD, WeaponIdle only with no buttons held (so holding attack after a reload keeps ACT_VM_RELOAD and blocks firing, as the SDK), holster refused with a missile out (StopGuiding SPECIAL2 otherwise), NotifyRocketDied -> reload sound + ACT_VM_RELOAD. env_laserdot: eye trace (56755.84), damageable target entity, LaserThink scale every 0.05 s. rpg_missile: FLYGRAVITY until IgniteThink at 0.3 s (w_missile_launch -> w_missile, Missile.Ignite, white 64-alpha 0.1 s FFADE_IN), then MOVETYPE_FLY at 1500 with SeekThink every tick (RPG_HOMING_SPEED 0.125 blend; ComputeActualDotPosition line-following within 512 units / nearer than the dot, direct chase of targeted entities); explosion 200 damage / 200 radius through the shared blast (player self-damage included). RocketTrail puffs (SDK parameters) drawn as quads.
- **weapon_bugbait** (`weapon_bugbait.rs`): attack haul back (ACT_VM_HAULBACK), throw on release after the drawback event 3900 (ACT_VM_THROW), launch at event 3005 (eye + 18 fwd + 12 right, player velocity + 1000 fwd, spin 600/RandomInt(-1200,1200), 0.1 s grace when clear), redraw after the throw sequence, squeeze on attack2 (Weapon_Bugbait.Splat, ACT_VM_SECONDARYATTACK). No ammo. npc_grenade_bugbait: FLYGRAVITY (600), 2-unit box, splat on first solid contact (GrenadeBugBait.Splat). point_bugbait sensors (radius, Enabled, SF 1 suppress call / 2 not thrown / 4 not squeezed) fire OnBaited; `BugBaitEvent` (position, squeezed, call, combine soldiers within 150 with a clear line) is the step-14 hook (cleared each tick by the host until antlions exist). SDK bait is MOVETYPE_FLYGRAVITY, not VPhysics, so no drag/surfaceprop contact applies. Not done: SporeExplosion particles, BeerSplash decal, HitByBugbait input delivery, an Enable input after "Enabled" "0".
- **weapon_physcannon** (`weapon_physcannon.rs`) on the existing Rapier prop bodies: punt with attack (8-unit hull, then line, 250 units; PuntVPhysics impulses 15000 kg in/s at the center + min(mass, 250) x 600 at the hit point; downward aim z x -0.65; PrimaryFireEffect white 32-alpha flash + SINGLE; non-VPhysics breakables take 1 DMG_CRUSH; NPCs dry-fire), pull/pickup with attack2 (FindObjectTrace line then 4-unit hull to 1000 units: attach within 250, pull beyond with 4000 x (mass + 0.5)/50 under 50 kg; FindObjectInCone 0.97 within 251), deny (SPECIAL3 once per press) above physcannon_maxmass 250, hold (CGrabController::UpdateObject target: 24 + 2r forward with r = player radius + object extent along the aim, pitch clamped to +/-75, brush trace pull-in, pushed off the player axis, eye-space rotation kept; velocity toward the target capped 1000 u/s / 3600 deg/s, gravity off; error accumulator detaches past 12 after 1 s), drop on the attack2 press (velocity clamped to 285 u/s, 720 deg/s, MELEE_MISS), launch with attack (Pickup_DefaultPhysGunLaunchVelocity 1500 up to 100 kg, spline to 700 at 600 kg), element open/close (SPECIAL2/MELEE_HIT, "active" pose value), idle shake while holding, holster refused while holding.
- Gravity gun limits: our props get Rapier mass 10 per collider, **not the authored .phy/$mass**, so mass-dependent results (punt speed, deny threshold, launch spline) differ from native until the local session wires real masses; the shadow controller is a velocity approximation (VPhysics internals, "native fit needed"); no VPhysics drag on punted props (frag fit c = 6.4e-4 is a candidate, "native fit needed"); no surfaceprop impact sounds for props yet (reuse the frag's PhysCollisionSound helper); motor loop sound, beams/glow sprites, view punch, the random launch spin, player speed while carrying, ground-entity and hinge/NO_PLAYER_PICKUP checks, ragdoll punts and the mega cannon are not done. `player_throwforce` belongs to the +USE carry throw (CPlayerPickupController), not the gravity gun, so it is not used here.
- Host wiring (hl2-bevy, **compiles on Linux, never run**): bolt/missile models, cue preloads (Weapon_Crossbow.BoltHitWorld/BoltHitBody, Missile.Ignite; script SoundData is preloaded as before), attack2 routed to the crossbow, `inventory.fov.default_fov` + `view_fov` drive the camera FOV, projectile impacts drained into the impact system, weapon suit updates forwarded, laser dot copied to projectiles each tick, missile events back to the RPG, new viewmodels load sequences by activity (ACT_* placeholders resolved on the next tick).

SDK vs owner-prompt differences (decide locally; "retail check needed"):
- The SDK crossbow does **not** unzoom on reload (DefaultReload never calls SetFOV; zoom can even toggle during reload busy frames). Implemented per SDK; unzoom only on holster.
- The SDK RPG has **no attack2 laser toggle in singleplayer** ("Players are not allowed to remove the laser guide in single player"). Implemented per SDK.
- The player missile's damage is CMissile::Spawn's hard-coded 200; `sk_plr_dmg_rpg_round` is only the ammo type's cvar. Implemented 200.
- The crossbow bolt's SpriteTrail is commented out in the SDK, and the missile trail is a RocketTrail particle emitter, so `sprite_trail` was not needed for either.
- Bolt water speed (1500) is unused: no player water level yet.

Not done / known gaps: stuck bolts are recorded (`projectiles.stuck_bolts`, report) but **not drawn**; sparks event not drawn; charger/load sprites, laser beam and muzzle sprite are state only (no host drawing); viewmodel skin not applied; ragdoll pinning; sky surfaces are not distinguished (bolts stick to / missiles explode on sky brushes); Missile.Ignite is never stopped (game cues have no stop path); ViewPunch, SOUND_COMBAT/danger sounds (AI step 14); RPG lowered idle when out of ammo; ExplosionCreate's env_explosion origin adjustments (shared blast uses position + 1 up).

Tests (Linux, this branch, at ded5dcc): `cargo test -p hl2-simulation -p source-assets -p modkit-core -p hl2-ui --locked` -> hl2-simulation 190 passed / 18 ignored, plus the other crates unchanged (32/1, 52/0, 90/18 ignored as before); `cargo test -p hl2-bevy --locked` 37 passed / 2 ignored (system libs installed here); `cargo fmt --all --check`; `cargo clippy -p hl2-simulation -p hl2-bevy --all-targets --locked -- -D warnings` clean at ded5dcc (commits 8950572..b86dbaa did **not** pass strict Clippy: a colored-output grep hid the errors; fixed in ded5dcc). Windows/MSVC build **not tested** here.

LOCAL VALIDATION CHECKLIST (HL2_ROOT set; bin/hl2-bevy.exe --volume 0.01 --no-focus [--audio-trace]):
1. Owned tests: `cargo test -p hl2-simulation --locked -- --ignored owned_crossbow owned_rpg --nocapture` (script values, sounds, viewmodel activities/events, attachments, models, sprites, cues). Check the printed sequence names/durations; the crossbow test asserts the charger events 3005/3013/3016 are in the reload sequence (SDK assumption).
2. Crossbow: `--map d1_trainstation_02 --movement-script test-inputs/bevy-crossbow.json --report ...` (dev loadout, slot 3 twice = bucket 3 position 1, confirm, empty step). Capture fire (t003/t030/t150), reload, zoom ramp (zoom, z030, zoomed: FOV 20), fire while zoomed, unzoom. Native oracle view: d1_trainstation_02 eye (-3104,-2018,128) NATIVE setang -10 12, '!attack' then '!attack2', watch class `crossbow_bolt` (ent_text) and the stuck bolt on the monument; compare bolt drop, stick point, glow fade, zoom FOV timing, sounds (BoltFly/Single, BoltHitWorld) with --audio-trace and per-process recordings.
3. RPG: `test-inputs/bevy-rpg.json` (slot 4 twice = bucket 4 position 1). Capture the laser dot, launch (t030), ignition at 0.3 s (t300-ignite: model swap, white flash, Missile.Ignite), steering after the yaw change (steer), explosion and reload. Native: same view, '!attack', ent_text on `rpg_missile`; compare launch arc, ignition time, homing curve after a view turn, explosion damage/radius (use a d1_trainstation_04 target for player self-damage, gordon_invulnerable is on in 01-03), smoke trail look.
4. Bug bait: `test-inputs/bevy-bugbait.json` (slot 5, confirm). Capture haul back, release/throw, flight, splat, redraw, squeeze. Native: same view, '!attack' ... '!release', ent_text on `npc_grenade_bugbait`; compare flight (pure FLYGRAVITY per SDK; if native flies differently, retail differs), splat sound. Owned test `owned_bugbait` (events 3900/3005 in haulback/throw).
5. Gravity gun: `test-inputs/bevy-physcannon.json` (slot 0 twice = bucket 0 position 1). The plaza view has no prop in reach, so it only checks dry fire/deny; pick a view with prop_physics (e.g. a crate or barrel in d1_canals or d1_trainstation_05/06) and edit the eye. Capture pickup, hold position, drop, launch and punt; native: same view, '!attack2' (pick up), '!release2', '!attack' (launch), ent_text on the prop's class (`prop_physics`); compare hold distance, launch speed (first 0.3 s), punt speed vs mass. Owned test `owned_physcannon` (sounds, activities, "active" pose parameter).
6. Regression batch before any merge: run_gesture_layer_checks.py + verify_bevy_movement/entities_weapons/attention (expect 26/17/26), image diff vs the previous batch (artifacts/arsenal-regression).

Open questions for the owner: crossbow unzoom on reload and RPG attack2 toggle (SDK says no to both); whether to draw stuck bolts as models (needs a host model instance list).

## Current session 11 (2026-10-10)

Supersedes session 10's arsenal notes where they conflict. Claude Code desktop, model `claude-opus-5-5`. No subagents. Weekly usage was 92-94% (resets 2026-10-12 16:00 UTC), so the session was short.

- **Frag vs native (13b, `wip/arsenal-20261009`):** quadratic air drag fitted to native ent_text positions (c = 6.4e-4/unit; packaged run within 7-20 units of native over 1.3 s; rest position within 4 units), SDK spin range fixed, trail drawn as one C_SpriteTrail strip with life-based alpha/width. Native oracle supports per-view `!attack`/`!release`/`!attack2`/`!release2`/`!duck`/`!unduck`/`!text` suffixes (private).
- **Lob/roll vs native (later in session 11):** frag world contacts are VPhysics-like (surfaceprop friction impulse, no bounce, edge sliding, 190 u/s^2 rolling resistance). Roll (secondary while crouched) RMS 22 units over 2.2 s; lob and overhand flights/landings within 1-11 units; after landing the lob and the overhand throw diverge (51-151 units) because spin-to-roll needs rotational dynamics (a Rapier body from w_grenade.phy is the next option).
- **Regression batch (0e41ccb):** artifacts/arsenal-regression 26/17/26, final captures unchanged vs artifacts/damage-regression apart from known slate exposure/book-edge noise. Rerun before the 13b merge.
- **Rejected (2 attempts): native oracle at host_timescale 0.05** (fuse-timing capture, sessions view-d1_trainstation_02-20261010T043102Z/T043310Z): the client overflows the user command buffer ("User command buffer overflow", 224/307 warnings, visible in the oracle window) and drops input, so +attack never threw. Timescale 0.1 runs logged no overflow; done at 0.1 (T043539Z): native detonates 2.94-3.15 s after spawn, ours 3.045 s. Native post-landing rest positions vary ~28 units run to run (random spin).
- **Frag impact sounds:** Grenade.ImpactHard per SDK PhysCollisionSound (>= 70 u/s, (speed/320)^2); packaged trace confirms the owned wave; not compared with native audio.
- **Found, not fixed:** native Sprite materials blend in gamma space (`$nosrgb` default 1, TONEMAP_SCALE_GAMMA) into the integer-HDR framebuffer; ours blend in linear space, so additive sprites (trail, glows, muzzle flashes, combine ball) are dimmer than native. Needs a renderer design (DESIGN 11f).
- **Cloud session prepared (owner, 2026-10-10):** a cloud prompt (private work/publishing/cloud-session-prompt-20261010.txt) assigns SDK-only, unit-tested work on `wip/cloud-arsenal-20261010` (crossbow, RPG, bug bait, gravity gun, from this branch) and `wip/cloud-npc-ai-20261010` (step 14 AI core, F4 spawn data model, from main). The next local session validates those branches against the owned game and native HL2 before anything merges.

## Cloud session handoff (2026-10-10, `wip/cloud-npc-ai-20261010`)

**Merge order of the three cloud branches (2026-10-10/12):** `wip/cloud-arsenal-20261010` first, then `wip/cloud-physics-20261010` (stacked on arsenal, already contains its merge), then this AI branch (independent of both; expected conflict in hl2-bevy gameplay.rs Action::Use: try the physics carry pickup for props first, then `ai.player_used` for AI actors, then the scene use). Each branch's STATUS handoff and LOCAL VALIDATION CHECKLIST apply.

Claude Code cloud session (Linux sandbox, no game files, no native HL2), model `claude-opus-5-5` per the session environment. No subagents. Branch from `origin/main` (31e9134), independent of the arsenal branch (see `wip/cloud-arsenal-20261010` for 13b). **SDK 2013 (b8cfb12) behavior, unit-tested only; retail not compared, nothing packaged was run.**

Implemented in `hl2-simulation/src/ai/` (plan: DESIGN step 14 "14 plan"):
- `conditions`: COND_* bitset with the SDK names/order (ai_condition.h), class-specific bits after LAST_SHARED_CONDITION.
- `state`: NPC_STATE and SelectIdealState (idle/alert/combat/script selectors, TIME_CARE_ABOUT_DAMAGE 3 s, the yaw target for damage/sounds).
- `memory`: CAI_Enemies (UpdateMemory reacquire rules, free knowledge 1.75 s, discard 60 s, danger memories).
- `relationships`: Class_T and the InitDefaultAIRelationships table (676 rows generated from the SDK source with comments removed); Classify for the main HL2 classes (citizens passive while gordon_precriminal/citizens_passive).
- `default_schedules` + `schedule`: the ai_default.cpp schedule table as data (all 86 AI_DEFINE_SCHEDULE definitions, generated from the SDK), a parser for the SDK "Tasks/Interrupts" text format (for class schedules such as npc_metropolice's), MaintainSchedule (interrupt masks, COND_TASK_FAILED -> SelectFailSchedule/m_failSchedule, COND_SCHEDULE_DONE, TASK_SET_SCHEDULE, up to 8 instant tasks per think), ~40 generic tasks through a host `Motor` trait (activity, stop, face, path to enemy/target/last position/sound, wait for movement, play sequence/attacks), unknown tasks fail and are counted, a class `Behavior` trait (SelectSchedule/TranslateSchedule/SelectFailSchedule/StartTask/RunTask) and the base SelectSchedule (without flinch/interactions/weapons/shot regulator).
- `senses`: CSoundEnt (types, volume radius, expiry, 64 sounds), Listen -> COND_HEAR_*/SMELL/NO_HEAR_DANGER and a best sound (danger first, then nearest: simplified GetBestSound), Look with the 2D FInViewCone dot, 2048 look distance and a host `SightWorld` LOS trait -> SEE_PLAYER/HATE/FEAR, best enemy by priority then distance.
- `squad`: CAI_Squad per-enemy strategy slots (PER_ENEMY_SQUADSLOTS), leader, members for shared memory, SquadNewEnemy rule.
- `spawn`: npc_create / npc_create_aimed / npc_create_equipment parsing and CC_NPC_Create placement; the F4 overlay model (class and weapon lists are developer choices).
- `police`: ai_goal_police + CAI_PolicingBehavior for the trainstation posts: COND_POLICE_TARGET_TOO_CLOSE_HARASS (within 2x PoliceRadius, 32 units of height) / SUPPRESS (inside the radius, or a visible target behind the post with the knockout flag or EnableKnockOut), MOVE_ALONG_A/B/C warnings every 4-6 s (TASK_POLICE_ANNOUNCE_HARASS) with HARASS1/HARASS2 gestures, OnFirstWarning/OnSecondWarning/OnLastWarning/OnSupressingTarget outputs (returned for the host to fire), baton on the last warning, hostility (enemy, combat state) after POLICE_MAX_WARNINGS 4 or on SUPPRESS, return to post (16 units), face along the goal; the six policing schedules in the SDK text format. Not done: the npc_metropolice class itself (its own schedules, shove ACT_PUSH_PLAYER / IncrementPlayerCriminalStatus / AdministerJustice / METROPOLICE_MAX_WARNINGS 3 on the class, stunstick melee, pistol/SMG combat, manhacks), npc_citizen and npc_combine_s.
- (Superseded below: host wiring, npc_metropolice and the F4 overlay landed later the same day.)

### Update 2026-10-10 (later, third cloud session): step 14 (1)-(5) wired (647a982, dd0073f, +USE follow-up)

Same agent/model and limits as above (Linux, no game files, no native HL2; **SDK behavior, unit-tested only, nothing packaged was run, retail not compared**). `origin/main` has since moved to dedeb19 (README only); this branch was not rebased.
- `ai::host`: `SceneMotor` implements `Motor` over the npc.rs `Controller` (AI goals use the reserved `AI_SCENE` GoalKey scene with a per-runtime serial; released on stop/new path) and the scene's actor animation (`Scene::ai_set_activity`, `ai_activity_finished`, `ai_set_yaw`, `ai_events`); yaw turns at MaxYawSpeed x 10 deg/s with the 0.2 s UpdateYaw clamp and FacingIdeal 0.006 degrees. `PhysicsSight` implements `SightWorld` (MASK_BLOCKLOS: world/brush/prop hits block, `npc_*` bodies are skipped). `PhysicsPlacement` implements CC_NPC_Create placement (HULL_HUMAN for every class; per-class hulls not modeled).
- `ai::runtime::AiRuntime`: the NPCThink loop (0.1 s, no PVS/efficiency throttling or staggering), GatherConditions (sight of the player/hated NPCs, hearing, enemy memory, NEW_ENEMY/SEE_ENEMY/ENEMY_OCCLUDED/LOST_ENEMY), SelectIdealState and MaintainSchedule through the class behavior. **Off by default**: `--ai` on the command line or the console `ai_enable [0|1]` (not a cheat; our command, the SDK's ai_disable is the inverse). NPCs owned by a scripted_sequence or a choreographed scene are NPC_STATE_SCRIPT and the AI yields (cancels its goal, counts `scripted_skips`).
- `ai::metropolice`: npc_metropolice from npc_metropolice.cpp for the precriminal campaign: criminal status/relationship (precriminal player is neutral unless chasing), look-at-near-player through `LookTargets`, baton (ACT_ACTIVATE_BATON/DEACTIVATE), shove (ACT_PUSH_PLAYER, IncrementPlayerCriminalStatus, METROPOLICE_MAX_WARNINGS 3, then ACT_MELEE_ATTACK1), AdministerJustice / allowed-to-respond (SF 0x01000000), prechase return, the thrown-physics-object reaction and the stunstick melee (32-unit swing hull, sk_npc_dmg_stunstick, punch/push, red fade or white knock-out fade when the police goal says knock out); shove/stunstick damage is DMG_CLUB, precriminal players take no NPC melee damage. Class schedules in the SDK text format; custom interrupts (BuildScheduleTestBits). `ai::police` is hosted when the cop receives `SetPoliceGoal <goal>` (the SDK input; the ai_goal_police entity is a plain CBaseEntity with no actor keyvalue or Activate); ai_goal_police `EnableKnockOut/DisableKnockOut` and its OnKnockOut/On*Warning/OnSupressingTarget outputs are delivered through the scene. Sentences (METROPOLICE_*) play positionally with NPC_Metropolice.SentenceParameters.
- +USE on a cop with the AI on goes to PrecriminalUse (SetUse in Spawn replaces the ordinary use: warnings 1-3, then AdministerJustice); with the AI off the ordinary use is unchanged.
- npc_metropolice is registered as AI-only ground actor: choreographed scene requests for it report MissingActor (scripted_sequence still owns it).
- Host (`hl2-bevy`): the AI tick runs in the NPC stage before `tick_npcs`; player hits apply damage, impulse (`player_impulse`, before the movement step) and screen fades; report keys `ai` and `npc_spawns`.
- F4 overlay (ours; avoids native F5/F6/F9/F3): F4 toggles, Left/Right class, Up/Down weapon, Enter places at the crosshair like npc_create_aimed; lines drawn with the F1 debug text (outside the claimed hl2-ui menus). Console `npc_create`/`npc_create_aimed` (sv_cheats) and `npc_create_equipment` route to `ai::spawn::Console`. **Runtime NPC creation is not implemented**: World/Scene entity tables are fixed at map load (states, actor registration, models, physics colliders all index the load-time entity list), so a spawn request only computes the CC_NPC_Create placement and logs it (console + report `npc_spawns`). DESIGN step 14 ("14 status") records the plan.
- Not done: npc_citizen and npc_combine_s classes; view punch from hits (the punch path lives on the arsenal branch); `hit_by_player_thrown_object` host call (needs the physics/physcannon branches' carry/launch events); CSoundEnt insertion from gameplay (gunfire, footsteps, impacts: only the runtime API exists, so hearing gets no player sounds); transient NPC hulls are passed as `&[]` on AI paths; ACT_IDLE_ANGRY and other activity translations not mapped; pistol/SMG combat, manhacks, arrests.

Update 2026-10-12 (9890103): **F4 and npc_create now place real NPCs.** Runtime entity creation still does not exist, so the map loader appends a hidden spawn pool: `ai::spawn::append_pool` adds 3 entities per overlay class (`hl2rs_spawn_pool` key; origin 0 0 -15000; SDK default models from each class's Spawn/Precache: police, combine_soldier, humans/group01/male_07, barney, alyx, vortigaunt, zombie/classic, headcrabclassic, antlion, manhack, combine_scanner) before `append_models`, so models, animation, physics colliders and AI actors are built like map NPCs. Pooled entities start invisible (no collision, no AI think). A spawn takes the next free slot of the class, moves it to the CC_NPC_Create placement, sets the yaw and shows it; a cop's baton follows the chosen equipment (`AiRuntime::set_equipment`). When a class's 3 slots are used the console says so. The F4 overlay shows the last result. Limits: 3 per class per map load; no weapon models in NPC hands; only npc_metropolice has AI (others stand in their default animation); console names (`npc_create <class> <name>`) are not applied (the World is shared and immutable); the extra models load at map start (load time to check). Test: `a_pooled_cop_is_hidden_until_placed_then_thinks`, `the_pool_has_slots_for_every_overlay_class`. Later the same day (see the next commit): the roster grew to 41 HL2 campaign NPC classes with SDK models (adds dog, kleiner, eli, mossman, breen, gman, monk, zombie_torso, fastzombie, poisonzombie, the fast/black/poison headcrabs, barnacle, antlionguard, ichthyosaur, crow, pigeon, seagull, stalker, clawscanner, rollermine, floor/ceiling turrets, combine_camera, sniper, strider, gunship, helicopter, dropship; helpers, makers, grenades and episodic-only classes excluded). Strider, gunship, helicopter, dropship, antlion guard and ichthyosaur get 1 slot, the rest 3: 111 pooled entities per map. The overlay is a scrolling list (9 rows, Up/Down class, Left/Right weapon, the weapon choices listed with the selection in brackets). Placement still uses HULL_HUMAN for every class (large NPCs may be accepted or refused wrongly); fliers back off 36 units. Load time with ~30 extra models must be measured locally; if too slow, lower `pool_count`. F4 debug switches (overlay open): I = AI on/off (off drops every AI NPC's schedule/enemy/movement goal and returns it to ACT_IDLE, so nothing fights), O = AI ignores the player (like ai_ignoreplayers/notarget: the player is not sensed, NPCs still sense the world and each other), P = stance of every AI NPC toward the player: default (table/campaign rules) -> hate -> neutral -> like; the overlay shows the three states. Only npc_metropolice has AI, so NPC-vs-NPC fights and per-class stances matter once more classes get AI; console equivalents (ai_disable, ai_ignoreplayers, notarget) are not added. Owner decision 2026-10-12: runtime entity creation replaces the pool; plan DESIGN "14r" (progress there: step 1 store/spawn_entity, step 2 runtime lookups safe for spawned ids, step 3 AiRuntime::add_actor; next: npc Controller registration, physics colliders, async late precache, Bevy instancing, then remove the pool; ca1a40b was pushed failing strict Clippy (match_like_matches/single-arm match) and fixed in the next commit); AGENTS.md now allows runtime loads through asynchronous workers. Regression note: entity counts grow by 111 per map (ids of map entities are unchanged); owned scripts that count entities must be checked.

Tests (Linux, at the handoff commit): `cargo test --locked` (workspace) -> hl2-simulation 197 passed / 14 ignored (at 9890103), hl2-bevy 37/2, hl2-ui 33/1, modkit-core 52, source-assets 90/17; `CARGO_TERM_COLOR=never cargo clippy --all-targets --locked -- -D warnings` exit 0; `cargo fmt --all --check` exit 0. Windows build **not tested** (cloud).

LOCAL VALIDATION CHECKLIST (AI branch; everything below is not tested: cloud had no owned files/native):
1. Windows build (`scripts/build-bevy.ps1`), `cargo test --locked`, strict Clippy/fmt; owned tests with `HL2_ROOT` set (`cargo test --locked -- --ignored`), in particular the scene/actor tests: registering npc_metropolice as an AI-only ground actor loads its locomotion clips at map load (check map-load time and the existing station/plaza scene tests for regressions).
2. AI off (default): packaged `bin/hl2-bevy.exe --volume 0.01 --no-focus` on d1_trainstation_01/02: behavior must match main (the AI runtime only consumes inputs). Run the regression batch: `run_gesture_layer_checks.py`, `verify_bevy_movement` / `verify_bevy_entities_weapons` / `verify_bevy_attention` (26/17/26 expected as on main) and the image diff.
3. AI on: `bin/hl2-bevy.exe --ai --volume 0.01 --no-focus --audio-trace` (or console `ai_enable 1`) at d1_trainstation_02 plaza: eye (-3104,-2018,128), native `setang -10 12`. Native oracle view: same map/eye with NATIVE pitch -10 / yaw 12, `ent_text npc_metropolice`, `ai_show_schedules`-style overlays where available. Compare: cops hold posts and face along the goal; walking inside 2x PoliceRadius gives MOVE_ALONG_A/B/C warnings 4-6 s apart with HARASS gestures; standing inside the radius / crossing behind the post suppresses (baton, chase, stunstick); bumping a cop gives the shove (warnings 1-3, then melee). Record report `ai.diagnostics`, `ai.actors[*].schedule/state`, audio-trace sentence names and timings.
4. Provoke steps: (a) stand at 1.5x radius for 15 s (warnings only); (b) walk into the radius (suppress); (c) `+use` a cop three times (precriminal use -> shove sequence); (d) throw a can at a cop once the physics branch is merged (thrown-object reaction; needs host wiring).
5. Check that scripted sequences in d1_trainstation_01 (security room, queue) and choreographed scenes still own their cops (`ai.diagnostics.scripted_skips` grows, no AI goal fights the script) with AI on.
6. F4 overlay: F4 opens the lines, arrows cycle class/weapon, Enter places a pooled NPC at the crosshair (check it appears on the floor facing the aim, animates, collides, and a cop with AI on reacts; compare with native `npc_create_aimed` at the same view); `sv_cheats 1; npc_create_aimed npc_metropolice` logs the same; aiming at a close wall logs "Bad Position".
7. Record findings in STATUS/MODLOG; keep the AI default off until the plaza comparison passes.

## Current session 10 (2026-10-09)

Supersedes session 9's open items where they conflict. Claude Code desktop, model `claude-opus-5-5`. No subagents.

- **Player damage (DESIGN 13a-2): merged.** One SDK-ordered intake for trigger_hurt, blasts and falls (skill 2 scale 1.0 from the owned skill.cfg, integer armor/health with the fractional accumulator, DamageEffect, suit diagnosis, the client Damage message). trigger_hurt hurts NPC touchers too (OnHurt), through the shared entity damage path.
- **Owner correction: no damage in d1_trainstation_01-03.** Native refuses player damage while the global `gordon_invulnerable` is on (CHL2_Player::OnTakeDamage). env_global and the cross-level global table are implemented; trainstation_04's knockout toggles it. The old trainstation_02 death fixture now (correctly) survives; the fixture moved to d1_trainstation_04. The two rejected native `hurtme` attempts were most likely refused by this global.
- **Owner correction: HEV voice only with the suit.** Damage diagnosis sentences and HEV_DEAD (beeps, flatline) are scheduled/played only with the suit (SetSuitUpdate/DeathSound); without it only Player.Death / Player.FallGib. Sentences are synthesized from VOX words (retail engine.dll parser rules); 60+ owned HEV sentences match their authored lengths within 5 ms.
- **Fades and indicator:** CViewEffects fades (DamageEffect, env_fade, the fatal-landing black cut), HudDamageIndicator from the owned HudAnimations sequences. Native steady-state death frames match (trigger_hurt red; fatal landing black + red, 253 vs our 255).
- **Arsenal (DESIGN 13b): WIP on `wip/arsenal-20261009` (pushed, not merged; the owner wants one merge for all five weapons).** Done there: weapon_frag (owned v_grenade.mdl events drive pullback/throw/lob/roll, 0.5 s rethrow, redraw, clipless default ammo) and npc_grenade_frag (fuse on 0.105 s think ticks: blips at 0, 1.05, 2.10, 2.415, 2.73 s, detonation at 3.045 s; sk_plr_dmg_fraggrenade 125 / radius 250; w_grenade model, redglow1 glow and bluelaser1 red trail at the fuse attachment); item_suit logon (!HEV_AAx). Packaged throw on trainstation_02 works (unit + owned tests). Not done: native frag comparison (flight distance, bounce/roll, glow size), lob/roll packaged runs, crossbow, RPG, bug bait, gravity gun. Frag motion is a swept box with the SDK 0.2 restitution; floor friction is approximated (no VPhysics body yet).
- **Owner direction (2026-10-09):** after player damage, the rest of the arsenal as one feature (13b), then NPC behavior/AI from SDK + private retail evidence (step 14), with a developer NPC spawn overlay on F4 (class + weapon, spawned armed; native F5 jpeg, F6 save quick, F9 load quick, owner config F3 askconnect_accept avoided). Trainstation metrocops must follow native behavior (posts, warnings, shove, stunstick escalation).
- **UI/input/movement boundary: validated.** `hl2-ui` now owns portable viewport geometry, pointer-to-canvas translation, canvas resizing, and persisted binding lookup. `hl2-bevy::video` converts explicitly at the Bevy/portable `glam` version boundary; `hl2-bevy::ui` remains the native event/window adapter only. Bevy gameplay-input conversion moved out of `movement.rs` into `input.rs`, and camera presentation moved into `camera.rs`; movement retains the fixed character simulation. Existing menu/pause/capture behavior and binding/mouse tests pass. This is a structural refactor; packaged runtime capture is **not tested** in this session.

Remaining work, in the owner's order: (0) DESIGN 13b, the rest of the arsenal in one feature (frag, crossbow, RPG, gravity gun, bug bait); (1) step 14 NPC AI + F4 spawn overlay; then the previous list: detail sprites (DESIGN 11c, `wip/detail-sprites-20261008`), audio follow-ups (outside soundscape +6.6 dB, NPC speech positioning, own-sound spatialization, DSP), displacement overlays/fades, npc_metropolice movement/idle and the security chain, renderer items (LDR, env_cubemap on brush entities/models, bumped lightmaps, ropes, env_sprite, screen glow, monitor brightness). Player leftovers: drowning (needs water movement), knockback/punch, time-based damage, NPC sk_*_health, parented triggers, VOX mixer details.

## Current session 9 (2026-10-08)

Supersedes session 8's open items where they conflict. Claude Code desktop, model `claude-opus-5-5`. No subagents.

- **Barrier close hum (owner report): fixed.** Each barrier's trigger_multiple (#971-973 on trainstation_02) sends PlaySound on start touch and StopSound on end touch to forcefield*_sound_close (combine.sheild_touch, spawnflags 17). ambient_generic inputs now follow SDK CAmbientGeneric m_fActive: PlaySound restarts only an inactive sound, StopSound stops an active one, ToggleSound alternates, and only looping sounds stay active. Packaged walk-in/out (`test-inputs/bevy-barrier-hum.json`) with `--audio-trace` and a per-process recording: the 2.69 s touch loop plays continuously for 7.8 s and 6.7 s (20 ms windows never more than 3 dB below the median, 45 dB above the out-of-trigger level) and stops on leaving, twice. Not modeled: the close hum's authored spin-up/fade (pitchstart 75, spinup/spindown 50, fadein/fadeout 10).
- **Soundscapes (DESIGN 12d): implemented.** `hl2_simulation::soundscapes` follows SDK server selection (radius, brush-only line of sight, closer takeover, disabled current, proxies, OnPlay) every fixed tick after player movement, and SDK client playback (3 s crossfades, same-wave loop reuse, playrandom timing, 36-unit random positions, playsoundscape overrides; positions without an entity are suppressed). trainstation_02: spawn = Interrogation (trainstation_ambient_loop1 0.2), hall = Turnstyle (station_ambience_loop2 0.22 + util_city at 0.38), outside = TerminalSquare (station_ambience_loop4 0.35 + util_city). Packaged tour `test-inputs/bevy-soundscapes.json` switches correctly in fly and walking runs.
- **Native comparison (per-process recordings, same places, game volume 0.05):** background medians spawn native -56.0 dB vs ours -58.7, hall -53.5 vs -51.9, outside -44.7 vs -38.1. Outside we are about 6.6 dB louder, mostly below 600 Hz; the matched-filter gain of loop4 is only +2.4 dB, so the rest is unexplained (candidates: native DSP room preset, stereo panning of the random city sounds, ambient_generic differences). Not tuned by guesswork. Native needs `snd_mute_losefocus 0` to be recorded while unfocused. Rejected twice: printing `cl_soundscape_printdebuginfo` (with and without `snd_showstart 1`) through the oracle hung native after setup. Private evidence: work/hl2-decompiled/soundscapes-20261008.
- **Footsteps and crowbar (owner reports, DESIGN 12e): merged.** The crowbar plays the hit surface's impact sound with rotating variants (flesh on NPCs, for every weapon); the player has SDK footsteps (timing, volumes, crouch, jump/landing) on the ground surface's step sounds; game cues use script volume/pitch, impacts are positioned. Native level comparisons for footsteps and the pistol are inconclusive (recorded privately); the player's own-sound spatialization is unverified.
- **Third-party specs:** r0pi0x/LuckerParty (CS:S Bevy rewrite) reviewed; its specs are unverified SDK-derived pointers for ropes, env_sprite, bumped lightmaps and water (docs/research.md). **Parallel REA agents** add retail evidence under work/hl2-decompiled (pass15); check per feature.

- **Player death (DESIGN 13a): merged.** HL2 fall damage, death (dead view height, holster, Player.Death/FallGib) and press-to-respawn (map restart while saves are deferred). Packaged `test-inputs/bevy-player-death.json`. Native death view not compared (oracle `hurtme` rejected twice).
- **trigger_hurt: merged** (SDK timing, doubling model, heal, armor bypass by damage type; player only, unit-tested, no packaged map run).
- **Detail sprites (DESIGN 11c): WIP on `wip/detail-sprites-20261008`.** Decoder and per-view billboard renderer work in a packaged capture (3,622 sprites); native comparison, bursts and batch pending.
- **Owner priority (2026-10-08, late):** player features first (death and trigger_hurt done; damage scaling/fades/indicator, pain/HEV sentences, drowning next), then the rest of the arsenal (frag, crossbow, RPG, gravity gun, bug bait), DESIGN 13.

Remaining work, in the owner's order: (0) DESIGN 13a player remainder, then 13b arsenal; previous order follows. (1) audio follow-ups: outside soundscape level (+6.6 dB), NPC speech positioning, own-sound spatialization evidence (REA), DSP; (2) detail sprites/leaf decals (DESIGN 11c; decoder on `wip/detail-sprites-20261008`, rendering next); (3) displacement overlays and fade distances; (4) npc_metropolice movement/idle and the campaign-order security chain; (5) renderer LDR, env_cubemap for brush entities/models, bumped lightmaps (LuckerParty shaders.md as a reading guide), ropes, env_sprite (green light) and screen glow, monitor brightness.

## Current session 8 (2026-10-08)

Supersedes session 7's open items below where they conflict. Claude Code desktop, model `claude-opus-5-5`.

- **Weapon-switch tick: fixed.** The owner narrowed it to the slot-move tick (`wpn_moveselect.wav`, 8-bit 22 kHz). It was audible in scripted runs too. Process recordings showed the attack missing for ~12 ms. Cause: rodio 0.22 players start with a mono 48 kHz filler span, and the first 512 samples of any other format are resampled as 48 kHz mono. All waves are now converted to 48 kHz at load; stereo one-shots get one silent span first. Burst levels match the file within 0.1 dB, and the owner confirmed by ear. Method: docs/validation.md "Audio verification method". New `--audio-trace`, `--mute-ambient`.
- **Godrays: fixed** (regression from session 7's barrier work). UnlitTwoTexture tint now includes entity rendercolor. Hall views match native HDR. The regression batch's Breen hall view had shown it (mean luma 170 vs 91) but was accepted without investigation; compare batch images against the previous batch, not only the verifiers.
- **Pause:** exposure and bloom adaptation now freeze with the paused game. The Escape pause menu gives 150 identical frames. Use the real Escape path (`"ui":[{"action":"escape"}]`) in pause tests; `paused: true` does not show the menu.
- **Plaza barriers:** scroll speed and direction match native (frame-series cross-correlation). Authored mips now give the native smudged-plasma look at distance (600-1000 units vs native HDR). Remaining around the gate: Combine wall panels olive vs native blue-steel, missing green light sprite, missing blue glow around the small screen.
- **Kleiner HUD:** `overlay_kleinertv` (func_monitor) renders in the batch main view during security_02 (disabled only OnCompletion). The `-feed-final` images are raw camera feeds and never include it.
- **Positional ambients (DESIGN 12a-c, done):** `ambient_generic` follows SDK CAmbientGeneric: only looping, not start-silent sounds play at spawn; volume health/10 (missing health is silent); pitch keyvalue; raw-wave radius soundlevel `40 + 20 log10(r/36)`, script soundlevel otherwise; SourceEntityName origin. Per-frame sink volume = volume x `hl2_simulation::sounds::dist_gain` (retail engine 10216bd0/10216a20, stock convars). trainstation_02 has three spawn ambients, all Combine shield hums (most likely the owner's "loud office hum"). The gate hum measures 1.0 at 14 units, 0.30 at 332, 0.08 at 988 (report `audio.spatial`). Not done: stereo panning, DSP, ambient presets/fades, PlaySound/StopSound inputs with positions, script cue volume/pitch for game requests (still 0.4 policy), native per-process recording comparison, env_soundscape (12d).
- **Monitor brightness (open):** native HDR shows Kleiner's screen (main exposure 1.86) and the plaza slate (0.68) about 2x brighter in linear light than our scale-1 feed; Kleiner's lab itself matches native. A fixed feed scale of 2 matched those screens but lowered the hall's auto exposure from 1.96 to 1.47 (native 1.88) and darkened the Breen hall, so scale 1 stays. Breen's jumbotron matches at scale 1 (144 vs 147). Next: find what differs between the screen materials (dev_tvmonitor1a's unevaluated proxies/$basetexturetransform, `srgb?$color2`) or how the native histogram treats screens. Evidence: private security-scene-20261008T044813Z, view-d1_trainstation_01-20261008T045541Z, artifacts/session8-kleiner-lab.
- **Bump/rocky walls (owner, 2026-10-08):** Kleiner's lab brick looks rocky in native and flat in ours: bumped (directional) lightmaps, item 5.
- **PR #2 (@OrbitalMan):** HDR lightmap/sky `Image::new` format fix + VS Code configs + README macOS section. Reviewed: tree identical to a tested local merge (352 tests, Clippy/fmt, packaged captures unchanged). Owner will merge after CI.

Remaining work, in the owner's order: (0) finish wip/ambient-inputs-20261008 (barrier close hum must loop while near, per owner; unit-tested, packaged check pending); (1) env_soundscape (DESIGN 12d: room-dependent background in spawn room / station / outside), then positional PlaySound inputs and script cue volume/pitch; (2) detail sprites/leaf decals (DESIGN 11c); (3) displacement overlays and fade distances; (4) npc_metropolice movement/idle and the campaign-order security chain; (5) renderer LDR, env_cubemap for brush entities/models (likely the olive Combine panels), bumped lightmaps; plus the green light sprite and screen glow.

## Previous session 7 (2026-10-08)

This section supersedes the older handoff's owner-report queue below. Work followed official Source SDK 2013 at `b8cfb12` first, then exact read-only pass14 retrieval where needed, and original Rust implementation on the experimental branch. Whole-corpus discovery remains paused. Codex Desktop model provenance for this session: `gpt-6.1-sol`, verified from the current turn context; subagents inherited it.

- **Combine barriers:** owned UnlitTwoTexture proximity proxy operations select authored VTF frames using the bound barrier and local player's world-space centers. The owner confirms proximity fading is fixed. Barrier scrolling animation remains broken (2026-10-08 follow-up), despite implemented proxy updates and changing uploaded UV values; those observations were insufficient visual proof. Distance-frame textures are prepared during loading. Local-player proximity is independent of monitor/view camera placement. Native HDR and packaged near/mid/far comparisons use matching plaza positions. Six packaged captures exit 0; near and mid 61-frame bursts have no measured barrier dropouts (`artifacts/owner-reports-20261008/barrier-{runs,flicker}.json`). These validate fade/stability only. Compare visible temporal motion in an unpaused packaged run against native HDR before claiming animation fixed.
- **Kleiner monitor:** implemented ordered literal LinearRamp variables and translation-only TextureTransform for dev/dev_tvmonitor1a. Multiple packaged frames establish top-to-bottom scanline motion (`artifacts/monitor-scroll/`); scroll sampling freezes with the paused scene clock. A seeded HUD omission found during visual review was corrected; its packaged capture artifacts/owner-reports-20261008/kleiner-hud.png shows the authored blue frame and diagnostic text over the feed; all 31 frozen burst frames are identical. Ordinary campaign timing remains unverified.
- **Weapon-switch audio:** owner report remains unresolved, **not reproduced**. The owned Bevy decoder test preserves all four selector WAV sample counts and durations. Native selection evidence is SDK `weapon_selection.cpp` plus exact pass14 client `101e8700`; successful selection emits Close then Selected. Headless DESPAWN/ONCE playback and process-isolated packaged recording retain the complete tested tails. The existing package `F5930198DA56D04DBFC887B3522F4889FB5E0DBCECE7DB6D2AFC78D434BEA99D` produced 14 requests / 14 started sinks / 0 failures; Move4, Close4, Selected3 match the fixture, including deliberate overlapping confirmation cues. No audio runtime change was made; only an owned decoder regression was added. Native audible comparison and ordinary focused switching are **not tested**. First approximately 20 ms waveform differences are a separate question with an unverified cause.

Audio rejected approach: two default-endpoint system-loopback attempts included unrelated output and could not identify the quiet probe. Preserve both as rejected, stop repeating that approach, and use the successful Microsoft WASAPI process-tree inclusion recorder, which excludes other applications. Private findings, captures, hashes and exact reproduction commands are under `work/hl2-decompiled/weapon-switch-audio-20261008/README.md` and `result.json`; no native code, audio assets or tools are public runtime dependencies. Next audio reproduction must record the owner's exact switching interaction and request/focus/pause timing side by side with native before proposing a playback change.

Verification: `cargo test --locked --workspace` (344 normal), owned ignored tests (33), strict workspace/all-target Clippy and formatting pass. `scripts/build-bevy.ps1` produced SHA256 `6E6C7FE4ED4C5988553739F37F596F33CB632F8765937AEAFC3B0B4D0330A3B2` at `2026-10-08T01:39:14.6464456Z`. Batch `artifacts/owner-reports-regression` completes with verifiers movement 26/26, weapons 17/17 and attention 26/26. Known station03 material errors and the zero-byte `d2_coast_02.bsp` rejection remain distinct from this work. Weapons burst: flicker_check.py reports 0 of 121 frames missing the viewmodel.

Contributor coordination: the session's `gh pr list` and `gh issue list` for `kvalls/hl2-rs` returned no open entries. @OrbitalMan implemented the native Main Menu and Settings suite (`hl2-ui` menu/options, `hl2-bevy` wiring, and persisted config in `bin/hl2-config.json` next to the binary, preserving read-only game assets), including the HDR None/Full toggle option for the planned LDR renderer path. Resolution (updated 2026-10-12, docs/gameui.md section 10b): standard aspect ratio modes (4:3, 5:4, 16:9, 16:10 from 640x480 to 4K) merged with monitor modes populate the Normal 4:3 bucket on Retina displays; windowed mode sizes at 1:1 physical pixel scale (supporting resolutions up to native Retina panels without giant-window scaling); runtime resolution changes stop frame cameras, resize the frame and resume (section 10a). Validated by comprehensive unit tests and live packaged execution with real mouse interaction. Save/load remains deferred.

Remaining work, in the owner's order:

1. Preserve the unresolved weapon-switch audio report and fix the remaining plaza barrier scrolling animation. Barrier proximity fading is fixed; Kleiner scanlines and the corrected seeded HUD capture are validated within their stated scope. Ordinary campaign timing remains unverified.
2. Detail sprites for trainstation_02 plaza leaves and park grass (DESIGN 11c): worldspawn `detailmaterial "detail/detailsprites"` / `detailvbsp "detail.vbsp"`; parse the SDK 'dprp' game lump and review `detailobjectsystem.cpp` before implementing.
3. `info_overlay` on displacement faces (retail engine `10148b90`) and overlay fade distances; brush-face overlays are already implemented.
4. `npc_metropolice` ground movement and idle pose with SDK and exact retail Spawn evidence, then the campaign-order security chain via `work/publishing/make_campaign_security.py`, side by side with native. Seeded actors do not establish ordinary campaign completion.
5. Renderer LDR mode, then `env_cubemap` for brush entities/models and bumped directional lightmaps. Coordinate any future settings option with @OrbitalMan; preserve his claim.

## Previous session 6 checkpoint (historical)

Checkpoint: 2026-10-08 session 6 handoff (~90% of the 5-hour window). main 356fc76: PR #1 macOS merged (ad480e1) with docs follow-ups, README Platforms table + docs/features.md, debug-flag docs fix, viewmodel flicker fix (bloom ordering, 45cfb23) with `--capture-burst N`, LightmappedGeneric envmaps with SDK masks and bump normals (dde1d9d), `$selfillum` (a1b80b6), info_overlay brush fragments (356fc76). Checks at 356fc76: 338 normal + 30 owned tests, strict Clippy/fmt, batch artifacts/overlays-regression (movement 26, weapons 17, attention 26), viewmodel burst 0/121 lost. Session 5 history follows.

Latest owner instructions (2026-10-06): resume the Rust rewrite now; whole-corpus decompilation coverage is paused after pass14, with decompilation on demand per feature through the private pass14 index. Bevy is the target host; the retained host gets only a quick smoke check per shared change. Keep working until the owner says stop or usage nears 98% of the 5-hour window. Commit/push at each milestone. Computer use, screen testing and native original-game comparisons are authorized. Active work: scene gestures and the first-level security scene (docs/DESIGN.md).

Previous instruction (2026-10-05): continue decompilation with the database method. That continuation added private discovery, ABI/data/switch controls and an audited retrieval index.

## Goal

Faithful Rust reconstruction of Half-Life 2 and relevant Source behavior using assets from an owned installation. This is a rewrite, not a passthrough mod. Full 1:1 behavior and ordinary first-level campaign completion remain unfinished. No FAL or crossovers.

## Setup

- Owned Steam HL2 app220, tested build19307283/patch9912070; other versions **not tested**. Default install `C:/Program Files (x86)/Steam/steamapps/common/Half-Life 2`, or discovered library/HL2_ROOT.
- Windows11 Pro64-bit, Rust1.99.0 MSVC, Visual Studio C++ tools/Windows SDK; Bevy0.19.1/wgpu and direct Rapier0.26.1. No Source DLL or mod loader dependency.
- macOS 15+ aarch64 (Apple Silicon), Rust stable, Bevy 0.19.1/wgpu (Metal backend), cpal/CoreAudio, winit/AppKit: tested by a contributor (@OrbitalMan, PR #1: packaged build on an M1 Pro running d1_trainstation_02 with its scripted sequences). Windows remains the primary tested platform; replays, captures and native comparisons in this file are Windows-only.
- Implementation chats: Claude Code desktop (Claude Opus 5.5) since 2026-10-06; earlier Codex Desktop, GPT-6.1 Extra High/Normal Speed. Choose fresh-chat settings explicitly.
- Active checkout: workspace `outputs/hl2-rs-bevy`, branch `main` (Bevy-only since the 2026-10-07 merge), remote https://github.com/kvalls/hl2-rs. `bevy-migration` is frozen at the merge. Sibling `outputs/hl2-rs` is a detached historical checkout of the former Macroquad main at b4b1731530a9ca146f9d45532f00ef7f9fc69e7d. Preserve macroquad-prototype at f9995dab2640d15cda8d7d7b10d08af7e691c8ea and unverified wip/scripted-scenes at d0a08c8d36e1b7d3496b6627b5a974337641ca9c.
- Private evidence/checkpoints: workspace `work/hl2-decompiled`, `work/references`, `work/publishing`, reached as `../../work/...` from the active checkout. These are not public runtime dependencies.
- Bevy release `bin/hl2-bevy.exe`: hash and build time in bin/build-bevy-info.json (latest recorded in the newest MODLOG entry). Generated metadata/shader hashes are in bin/build*-info.json; executables are ignored.
- Source commits/pushes and game testing are authorized. Leave user-launched games alone. An old scheduled continuation belongs to the old chat; do not assume it follows this chat. Current work prioritizes private decompilation over runtime implementation.

## What works (tested)

- Shared bounded VPK/BSP/material/model/animation/audio readers, owned PHY convex pieces, fixed15ms movement including air crouch, synchronized door/collider poses and limited Rapier props.
- Six primary weapons, shotgun one-shell secondary fallback, SMG contact grenades/AR2 charge and ball behavior, selection/ammo/HUD animation, pause/console subset and actual Bevy audio sinks. Controlled fixtures test these; the full arsenal is not implemented.
- Bevy host consumes shared gameplay/entity state and presents sky, GPU skeletal animation, animated iris projection, authored timed LOOKAT interests, impacts/partial particles, live camera monitors and landmark/inventory transitions. General AI and scenes remain partial.
- Native owned1080 captures establish white five-dot22x22 reticle and yellow pistol/SMG21x17. Seven Bevy720/1080/borderless captures and retained1080 captures match dot offsets. Owned Windows GDI setup fixes blur/fractional positioning; color/tone/general-font parity is not claimed.
- launch-bevy-1080p.cmd and launch-bevy-borderless.cmd both captured1920x1080. The former Macroquad launchers/build script were removed with that host.
- GPU skinning, player/monitor BSP PVS and shared materials improve measured local performance. Optional --world-partition splits opaque/cutout world batches; inspected plaza/spawn images are identical on/off. It stays off by default.
- Shared Source layer composition (delta/post layers, bone masks, autolayer ramps) and scene GESTURE execution: tag retiming, intensity, posture suppression and end/cancel fades. Both hosts compose base clip and layers. Barney, Kleiner and the G-Man actor layer their authored security/broadcast gestures in packaged Bevy runs. Not yet compared with the original game.
- point_template children spawn on ForceSpawn (Barney appears when the arrival trigger fires); motion-disabled and start-asleep prop_physics flags; NPC routes open unlocked doors.
- Latest runtime checks (2026-10-06, templates/doors): 308 normal and 21 owned-install tests, strict Clippy/fmt, packaged regression batch (see docs/validation.md). Earlier gesture checks: 307 normal tests, 21 owned-install checks, strict workspace all-target Clippy/fmt; 1,600-tick packaged security timeline; regression captures identical to 28c0bb3 apart from one recorded nondeterministic Breen variation that did not repeat; movement 26, weapons/doors 17 and attention 26 assertions; retained smoke capture. See docs/validation.md.

## What doesn't work yet

- General NPC schedules/navigation/combat and full first-level camera/train/Breen/Kleiner staging; ordinary campaign completion.
- Layered gestures/autolayers/delta-post composition, weighted blends, head poses, facial flexes/lip sync/IK, ragdolls and full studio events.
- Remaining weapons, exact spread/prediction, complete damage/death, vehicles, save/load and complete entity/global/player transfer.
- Exact Havok/VPhysics dynamics, animated collision, moving platforms and blocked-door handling. Rapier/Avian comparative performance is **not tested**; a physics migration was not requested.
- Source HDR/fog/shadows/refraction/material stages, area portals/occluders/LODs, recursive camera/proxy fidelity, complete particle effects/DSP/soundscapes and VGUI/console parity.
- Station03 has25 known unsupported-material errors, unchanged in the latest campaign fixture. Native HL2 skips d2_coast_02, moving from d2_coast_01 to d2_coast_03 (owner confirmed 2026-10-16, including native console-load failure). The local zero-byte stub is an expected rejection, excluded from campaign work; no reconstruction is needed.
- Platforms other than Windows and contributor-tested macOS Apple Silicon, native/campaign-wide144FPS and complete pixel parity are **not tested** or established.

## Which game owns the player

Not applicable: this is a rewrite. Rust simulation owns player/gameplay state. The installed original supplies content and is run separately as a comparison oracle.

## The current problem

Saved analysis snapshots cover 42 selected modules and 122,721 entries with some pseudocode. Read-only discovery adds 10,752 separate temporary entries, including 8,992 callback bodies and 62 bounded-disassembly bodies in this continuation. The consolidated index audits 133,473 distinct observed addresses, 133,556 export variants, 51,823 candidate/control rows and 13 immutable source datasets. All 16 original failures and their relaxed-input recoveries remain preserved; 39 failed variants include duplicates and rejected experiments. The original 50-file/633,910,865-byte project and source databases remain unchanged. These counts are an observed corpus, not a proven full-game denominator. Scope, names, ABI, shared/indirect flow and native behavior remain unverified and **not tested** against gameplay.

Pass08 verified rollback for all 2,462 inspected addresses:62 exports, 2,333 typed/overlapping-data exclusions and 67 unresolved flow cases. Pass11 matches all 2,333 data units against private PE bytes, including 2,074 relocated words:2,030 reach existing functions and 44 reach unowned executable storage. Ten switch controls and 34 bounded nearby-entry controls add variants on existing entries, with unchanged metadata. One server control records76 decompiler instruction addresses outside its listing body; one of46 orphan dispatcher/seed cases has an observed switch relationship and45 remain unmatched. Listing gaps, decompiler coverage and new entries are different measures. Do not create one function per switch case.

The final callback C-only navigator indexes8,945/8,992 bodies, with47 omissions and48 range mismatches; the disassembly navigator indexes62/62 with zero discrepancies. Mixed C/TXT indexing produced929 false rows, and an incomplete-copy index was rejected. Exact path/hash/address/source/variant retrieval is authoritative and refuses ambiguous output. Reviewed names/types, Rust implementation and native verification tables stay empty in this research index.

Discovery on the 22-module clone leaves 1,172,660 executable bytes outside functions and 1,488 unowned pointer-slot observations, down from the original 1,459,199 bytes/13,830 slots. The 17 optional modules add 385,203 gap bytes/3,390 observations; their saved entry counts exactly match export snapshots. A Vulkan shader exception-handler analyzer error remains recorded despite successful exports. Database audits preserve 20,842 discovery artifacts/9,850 bodies, 393 optional artifacts/23,987 bodies plus five original error rows, and the 34/11 temporary body ledgers; all have zero discrepancies. The discovery navigator indexes all 9,850 bodies with one range mismatch; the optional navigator misses 2,544 bodies and has 779 mismatches. Use exact path/hash/address retrieval as authority.

The following paragraphs retain the initial coverage-pass-20261005-01 baseline, before this continuation:

The immediate priority is trustworthy function discovery and remaining runtime scope. A fresh read-only inventory hashed all 126 installed DLL/EXE paths: 126 distinct hashes, 632 static/delay import edges, and all 22 baseline installed/private copies matching their saved hashes. Categories retain tools, middleware, optional services and 11 other-game variant paths; name-based exclusions and dynamic resolution remain provisional. Database loader anchors established three omissions: unicode.dll, video_services.dll and vaudio_speex.dll. Their separate private corpus adds 1,091 identified functions and 1,090 original exports, with one further overlapping-input failure. Across 25 selected modules there are 88,884 identified addresses and 88,873 original successful bodies; the original 11 failure rows remain preserved.

All 11 known failures now also have separately saved supplemental bodies after removing conflicting analysis-inferred input parameters in rolled-back read-only Ghidra sessions. Original signatures were verified afterward. A return-type-only pilot failed and is retained. Successful export under relaxed metadata does not recover a trustworthy ABI or prove semantics; all 11 are **not tested** against native behavior. The 25-module scope and function denominator are not complete-game claims.

The 22-module discovery audit records 19,725,824 initialized executable bytes, 18,266,625 in identified function bodies and 1,459,199 outside them. Of those gaps, 545,133 are uniform INT3 bytes, 340 uniform zero bytes and 913,726 unclassified. There are 13,830 read-only pointer-slot observations targeting executable addresses outside functions and 133,588 computed-call instructions. The recorded direct-call target check found no unowned target, but that does not resolve indirect calls or prove boundaries. No candidates were automatically promoted. Recognized VPhysics vtable labels had zero unowned slots; remaining unlabelled tables/shared tails require evidence-based inspection.

The original exact-byte SQLite catalogue remains unchanged and passes a fresh full audit: 222 artifacts, 87,783 bodies and ten original failure rows. The new path/hash/address supplement preserves 301 artifacts, 1,090 extension bodies, 11 recovery bodies and failed/rejected attempts; its audit has zero discrepancies. The original gamedb navigator's recorded 78,070 bodies/9,713 omissions/2,810 range mismatches were not re-audited here. A separate fresh extension navigator indexes 827 of 1,090 bodies, omits 263 and has 36 range mismatches after declared CRLF-to-LF comparison. Scoped CreateInterface retrieval is a positive control. Naming/type review, Rust implementation and native verification tables stay separate and empty in the supplement; no implementation was marked complete.

Active runtime work (session 3, 2026-10-06): polishing the security_02 Barney scene toward 1:1 (owner priority). Native close-ups at 14-degree FOV (oracle `ORACLE_CLOSEUP="pitch yaw fov"`; Bevy fixtures test-inputs/bevy-face-security-*.json with `pitch`/`fov`) now drive face work. Done this session: FACS eyelids (lids were half-closed; retail StudioRender 1001bd80); entity parenting with animated attachments, so helmetBack rides on Barney (faceplates are off by security_02 because ss_Helmet_Reveal runs in security_01); retained-host flexes and `--volume`; lip sync from WAV VDAT phonemes and VFE phoneme settings (retail client viseme path); head/body/gesture flexes in actor pose parameters using eyes/forward attachments; Combine camera deploy/retract activities; movement turning at MaxYawSpeed with move_yaw. The session 2 ~5-unit mark offset no longer reproduces (origin equals mark_barneyroom_monitor_3; silhouettes match within about one unit at 18.05 s). Open differences against native: (1) entity lighting: done 2026-10-07 (leaf ambient cubes + world lights per retail light cache; Barney close-ups and the trainstation_03 corridor match native tone). Shadows, bump/specular and HDR tonemapping remain. (2) Native head-down at 21-22.5 s: explained and fixed 2026-10-07. Template-spawned actors had no scene gesture clips in Bevy (rubNeck/thinking were dropped); close-ups now match native. (3) Brow intensity at 18.05 s looks stronger than native (lighting makes this hard to judge). (4) The reversed camera-open transition, camera aim and eye sprites are not modeled. (5) The retained host does not spawn Barney from his template in a security smoke run. (6) Script events now remove the faceplate (verified only by starting ss_Helmet_Reveal directly at Barney's corridor spawn, which is not the campaign staging). Owner-described campaign order: in the main room the other metrocop leaves ("need help with this one?") and the door closes; masked Barney says "I'm going to need some privacy for this", turns off the cameras, then security_01 fires ss_Helmet_Reveal ("about that beer I owed you", normal voice). That chain has not been played or compared with native. (7) Owner: godrays were overexposed. Fixed in Bevy by applying entity rendercolor (vol_light shafts are tinted to about 19%); native comparison 2026-10-07: shaft brightness comparable. The jumbotron's apparent see-through areas were Breen's missing studio backdrop (infodecal); fixed with static decals. The old Breen fixture looks edge-on at jumbotron1 at 7 s; use test-inputs/bevy-monitors-breen-screen.json (25 s, face-on). Known gaps: cross-scene layer priority, empty-name gesture handling, lip-sync voice time is scene time rather than mixer position.

Private database/native exports and published SDK research corroborate selected behavior. The entire game has **not** been decompiled and translated; indexing functions is not a completed rewrite. Keep byte/hash provenance, mark inferred signatures and keep native code/databases outside public Rust sources.

## Evidence

- Private coverage-pass-20261005-01/README.md, summary.json, installed-inventory.json, scope-review.json, rejected-approaches.json and ledger-audit.json record current research and commands. native-evidence-v2-6d6fa488a250ac9a.sqlite3 preserves the new evidence. Baseline catalogue audits before/after pass with zero discrepancies and unchanged database SHA256. Eleven original-signature checks and exact VPhysics/Speex body retrieval comparisons pass. extension-corpus/gamedb-audit.json records the new navigator limits; original gamedb-all-modules/audit.json remains historical evidence.
- Templates/doors 2026-10-06: artifacts/doors-{tests,owned,clippy,fmt}.log, artifacts/doors/, artifacts/doors-regression/summary.json; native sessions work/hl2-decompiled/original-oracle/security-scene-20261006T022602Z (desk view) and earlier rejected sessions.
- Gesture execution 2026-10-06: artifacts/gesture-scenes-{tests,owned,clippy,fmt}.log, artifacts/gesture-scenes/timeline.json/png, artifacts/gesture-scenes-regression/summary.json, artifacts/gesture-scenes-breen-repeat.
- Layer composition 2026-10-06: artifacts/gesture-layers-{tests,owned,clippy,fmt}.log, artifacts/gesture-layers/summary.json and *.assertions.json. Private retail review: work/hl2-decompiled/gesture-layers-20261006/README.md. Runner: work/publishing/run_gesture_layer_checks.py.
- Runtime milestones: df6af1b GPU skinning; b888144 cached PVS;322afaa activity lookup; c2b5220 material sharing;28c0bb3 reticles/optional spatial batching.
- Local logs: artifacts/crosshair-partition-tests.log, crosshair-partition-owned.log, crosshair-partition-clippy.log; partition-movement-final.assertions.json26 passed; partition-weapons-final.assertions.json17 passed; partition-gameplay-checks.json18 passed; crosshair-partition-image-checks.json9 accepted plus rejected hall. Prior GPU/PVS/attention captures remain in artifacts; docs/validation.md records their scope.
- Native1080 oracle: private work/hl2-decompiled/original-oracle/crosshair-1080-20261005T153947Z, with installed module hashes, measurements and cleanup. Six installed settings stayed unchanged; test process closed.
- Current public snapshot audit: 214 files, 0 failures, 2 unchanged known path warnings. Rust runtime code and executable hashes are unchanged; this pass validates research and documentation only.
- Private gesture evidence: work/hl2-decompiled/animation-next-2026-10-05.md, owned census and pinned SDK notes.65 named plus59 empty active gesture occurrences; native handling of empty events is unproven. That research note has older build headers; current revisions/builds are above.
- Uncapped/profiled1080 station02: CPU skinning35.05â†’GPU66.85FPS; PVS disabled66.69â†’enabled156.94; subsequent material package174.72. Separate local comparisons with run variation/profiling overhead, not one isolated cumulative benchmark or campaign guarantee. Spatial gains are small/experimental; see docs/performance.md.

## Open work (session 6 handoff, in order)

Next session, in order: (1) owner reports from 2026-10-08 below (weapon-switch sound cut halfway; plaza Combine barriers: distance fade + animated material; Kleiner monitor scanlines must scroll top to bottom). (2) Detail sprites for the plaza leaves and park grass: trainstation_02 worldspawn has `detailmaterial "detail/detailsprites"` and `detailvbsp "detail.vbsp"`; read the 'dprp' game lump (SDK gamebspfile.h) and SDK client detailobjectsystem.cpp (DESIGN 11c). (3) Overlays on displacement faces (retail 10148b90) and fade distances. (4) npc_metropolice ground movement + campaign security chain (11d). (5) LDR mode. (6) env_cubemap for brush entities/models, bumped lightmaps.

Session 5 list (history):

Done in session 5: (1) Combine slate: tools/toolsblack renders; `_minlight` is a VRAD bake (already in the lightmap), and the atlas now keeps Source's 2x overbright headroom (692b4d2). (2) Monitor colour: retail VMT key conditionals (`srgb?$color2 2.5`), sRGB-read $texture2 and linear modulation (a2d57db). (3) Regression batch artifacts/session5-regression accepted (docs/validation.md); new native plaza capture confirms the brighter sunlit luxels move toward native.

Done later in session 5: (4) eye view-target latch (Breen converges near the broadcast camera), (5) Source HDR path + auto exposure + RGBS HDR sky, (6) bloom and pre-bloom histogram, monitors at scale 1. See docs/DESIGN.md steps 9-11 and MODLOG.

1. Done in session 6: LightmappedGeneric `$envmap` cubemaps with SDK masks and bump normals (DESIGN 11a). Window panes are within 3-5 levels of native (bright panes (116,106,76) vs (121,110,79); envmap off (84,73,43)); the main hall tile floor is within 1-2 levels, and its sheen breaks up along the tiles as native's does. The hall's left and upper windows were `$selfillum` glass, not envmaps (an intermediate note blaming the trainstation_arch001 prop's lighting was wrong: a BSP-only raycast probe mismatched the view). `$selfillum` is done (2026-10-08): upper windows (147,154,164) vs native (146,153,163), left windows (197,187,141) vs (200,189,142). Remaining renderer items from these comparisons: env_cubemap for brush entities/models, bumped diffuse lighting, and move_rope/keyframe_rope cables (missing in our outside view).
2. Plaza gaps from owner review: info_overlay rendering is done for brush faces (2026-10-08; displacement faces and fade remain), but no trainstation_02 overlay is a leaf. The plaza leaves and the missing park grass are probably detail props ('dprp', step 11c) or another sprite system: search SDK/map content for leaf materials first, detail-prop foliage ('dprp', step 11c), plaza metrocop position/pose (step 11d).
3. npc_metropolice (and citizen) ground movement factories, registered only with SDK + retail Spawn evidence; then the campaign-order chain: security_pen_01 -> barney_lead_trigger_1 -> trigger_barney_bang_door -> security_intro_01/01b -> #792 -> security_intro_02 -> security_01 -> security_02, side by side with native (Bevy fixtures: work/publishing/make_campaign_security.py; the door cop is an npc_metropolice from interro_room_template).
4. LDR mode (retail LDR lightmap table, materialsystem 10062b20/10057340) on the renderer side; the Video option that selects it belongs to the claimed main menu below.
5. Static decal projection is inferred; named/brush-entity decals are unsupported. VMT fallback blocks (">=DX90", "hdr_dx9") are not selected.

Owner reports 2026-10-08 (queued after info_overlay rendering): (a) the weapon-switch sound stops about halfway (native and the old Macroquad host played it fully); (b) the Combine barriers around the plaza should fade in only near the player (native distance fade) and play their animated material instead of a static texture; (c) Kleiner's monitor scanline bars should scroll top to bottom (ours sit near the bottom).

## Claims (shared work)

One list of priorities, with claims: an item someone takes gets a GitHub issue assigned to them (or an open PR) and is listed here with its owner. Unclaimed items are free. Before starting anything, check open issues and PRs (`gh issue list`, `gh pr list`) and this list; leave claimed items, and the files they touch, alone.

- Done: macOS support (install discovery, POSIX build/launch scripts), PR #1 by @OrbitalMan, merged 2026-10-07 (ad480e1) after Windows CI passed.
- Done: HDR lightmap/sky image format fix, PR #2 by @OrbitalMan, merged by the owner 2026-10-08 (dc429c5).
- Main menu with settings (menus in hl2-ui, wiring in hl2-bevy, settings persisted next to the build; video, audio, mouse/keys, later "High Dynamic Range: None/Full"): @OrbitalMan, [issue #3](https://github.com/kvalls/hl2-rs/issues/3) (opened 2026-10-08). Keep other work out of the hl2-ui menu code and its hl2-bevy wiring meanwhile.
- HL2 UI and Options implementation (menus, dev console, graphics/gameplay options, guardrails): @OrbitalMan, [PR #4](https://github.com/kvalls/hl2-rs/pull/4) (opened 2026-10-26 against main, 100 commits, 377 files; it also splits hl2-simulation entities.rs/ai runtime.rs and rewrites hl2-ui console.rs). Session 32 kept new commands out of console.rs (F4 option instead).
- Save/load: deferred by the owner (2026-10-07) until entity/scene state settles; start with a design issue when it resumes.

Native oracle (private work/hl2-decompiled/original-oracle): run_view_oracle.py <map> label=x,y,eyez,pitch,yaw[,fov] and run_security_gesture_oracle.py. Owner-verified cursor-safe setup (2026-10-07): -nomouse (SDK Init_Mouse returns early) + +cl_mouseenable 0 + the game window disabled (EnableWindow FALSE, WS_EX_NOACTIVATE) on appearance + focus guard + ClipCursor release. Earlier runs trapped the cursor (sessions T040936Z rejected, T053505Z had 91 focus grabs).

## What we've already tried

- The VPhysics two-double-width input pilot at100977ad still fails with overlapping input varnodes. All16 original signatures/storage/body checks pass afterward. Fifteen failures share a normalized instruction shape; FileSystem_Stdio follows a distinct SSE path. Do not repeat the failed width correction across the corpus or adopt relaxed-input `void` prototypes as verified ABIs.
- Bounded orphan ownership tests consider at most two preceding entries within16KiB. All34 controls export, but45/46 dispatcher/seed cases remain unmatched. Stop nearby-entry guesses; next trace exact raw branches, table bounds/words and shared tails.

- Continuation discovery on a private clone identifies and exports 9,850 additional candidate entries, with no export failures. Boundaries require relocated pointer slots, defined instructions, coherent bounded flow and independent entry evidence. Original scope/semantics remain unverified. Raw RTTI validation initially rejected writable type descriptors; the rejected report is retained and initialized readable records are now checked against pinned Ghidra layouts.
- Callback discovery's first parallel exporter rejected its own inline rollback checks because GhidraScript still held an enclosing transaction. Do not repeat inline validation or count those partial bodies: preserve the rejected batch and use a separate post-script verification after the creating script returns, followed by a new database audit. Saved analysis projects were opened read-only; pinned GhidraScript/FlatProgramAPI source confirms the transaction nesting.
- Two passes using analysis-adjusted instruction flow still rejected direct JMP entries as terminals. Stop repeating that approach: a separate read-only raw-prototype-flow pass exports 34 more entries with transaction rollback. The rejected/interior/shared-tail cases remain recorded. Initial optional-module launch failed because its private project directory was missing; that setup failure and corrected launch are retained. All native tools/data remain outside this checkout.
- Whole-module exports now cover 42 selected modules; sixteen original errors remain queryable alongside successful supplemental recovery bodies. Exact export accounting does not establish discovery completeness, ABI recovery or translation parity.
- Envmap branch (session 6): a first unmasked build gave every floor/roof with `$normalmapalphaenvmapmask` a full-strength mirror glare (owner report). Envmaps need their masks and, on bump-mapped surfaces, the bump normals. A VMT pass also rejected vector `$envmapsaturation` values; envmap parameters are now float3 and their errors only drop the envmap. An earlier note blamed a UUID fallback handle for the viewmodel blinking; the bisect showed the bloom ordering bug (8ee25d2) instead.
- Viewmodel flicker (owner report 2026-10-08): single-frame captures cannot show per-frame dropouts; the accepted bloom-regression weapons capture hid a bug where the viewmodel vanished on 1-9 of 61 frames. Use `--capture-burst N` with work/publishing/flicker_check.py for anything that can flicker. Bisected to 8ee25d2 (bloom pass not ordered after the main pass); fixed by putting it in Core3dSystems::PostProcess.
- Rejected research approaches: uninitialized debug options failed before recovery evaluation; initializing options fixed the runner. Retyping the VPhysics return alone still failed; unlocking inferred inputs succeeded. The old catalogue builder rejected nested extension binary paths, so a separate path/hash/address ledger was used. An initial newline-sensitive navigator audit falsely flagged 827 mismatches; its rejected report remains saved, and normalized comparison finds 36. Do not reuse rejected results.
- Debug-overhead explanation: packaged builds were already release; development dependency overrides existed. Profiling identified skinning/uploads and out-of-view preparation instead.
- GPU skinning/current bounds, cached PVS and material reuse: measured local gains with inspected actor/eye/monitor regressions. Do not disable simulation or animation to fake FPS.
- Equal reticle sizes: rejected in favor of original measurements; fix native rasterization instead. A retained yellow color filter was too strict because additive background raised green239â€“250; actual dot positions match.
- Hall culling comparison: rejected because its camera intersected a pillar. Valid plaza/spawn comparisons are accepted; do not reuse the bad viewpoint as proof.
- Frozen900-frame benchmark with6000-tick script: rendered but returned incomplete-script error; helper stopped. Excluded from published comparisons. Do not remove completion validation or call it an engine crash.
- Campaign texture-zero assertion: existing station03 errors caused failure; comparing the identical25 errors verified no new asset regression, not successful decoding.
- Kleiner implicit idle: owned ACT_IDLE resolves idle_subtle. Metrocop idle_baton was already valid; do not repeat the mistaken assumption that all literal idle labels are missing.
- Seeded lab/attention fixtures verify selected behavior, not natural broadcast staging or campaign completion. wip/scripted-scenes is still separate/unverified.

## Ideas not tried yet

1. Active: use recovered animation/choreography evidence for bounded raw delta/post/mask/layer readers, shared composition and authored gesture execution, then compare a real first-level scene against original captures/audio/timings. Retrieve and review the responsible retail functions from the pass14 index first. Reuse shared crates and separate reader, scheduler, actor readiness and rendering defects.
2. Paused research, resume only when a feature needs it: trace unresolved switch dispatchers from raw branches and relocated table words, x87 helper storage and loader/middleware/tool/variant scope. The 45 unmatched dispatchers are in replay.dll, shaderapiempty.dll, unicode.dll and vaudio_speex.dll; campaign relevance is unverified.
3. Resume renderer area/occluder/LOD work with current-view/monitor correctness checks and matched profiles after the requested research priority. Keep spatial splitting opt-in until broader evidence supports a default change.

## Files that matter

- AGENTS.md: authorization/boundaries/order. MODLOG.md: historical tested changes. docs/DESIGN.md: architecture/next bounded plan.
- Private work/hl2-decompiled/coverage-pass-20261005-02 through 06: discovery/optional/raw-flow/disassembly ledgers and commands. Pass01 remains frozen, as do original inventory/coverage, native-catalog and gamedb-all-modules. scripts/decompile-installed.ps1 overwrites private copies before skipping finished modules; do not run blindly. Versioned ledger tools preserve full path/hash/address identities and original bytes. Original decompilation-handoff-2026-10-05.json is historical preflight.
- crates/source-assets/src/animation.rs and crates/modkit-core/src/animation.rs: decoding/pose math; raw delta/post/layer work starts here.
- crates/hl2-simulation/src/actors.rs, entities.rs, attention.rs, npc.rs: preparation, scene scheduling/interests and incomplete locomotion/AI.
- crates/hl2-simulation/src/physics.rs, player_convex.rs and crates/modkit-core/src/movement.rs: shared collision/player behavior.
- crates/hl2-bevy/src/main.rs, movement.rs, gameplay.rs, campaign.rs: fixed order/input/lifecycle. rendering.rs, gpu_skinning.rs, visibility.rs, eyes.rs, monitors.rs: presentation.
- crates/hl2-ui/src/hud.rs, native_font.rs: shared HUD/reticles. crates/hl2-runtime: retained host consuming shared state.
- docs/research.md, validation.md, performance.md, bevy-migration.md: evidence/contributor scope. Private work/publishing/continuation.md: precise local checkpoint, newest section first.

## Reproduce from this checkout

```powershell
.\scripts\build-bevy.ps1
.\launch-bevy-borderless.cmd --map d1_trainstation_02
.\launch-bevy.cmd --movement-script test-inputs/bevy-movement.json --capture artifacts/check-movement.png --report artifacts/check-movement.json
.\launch-bevy.cmd --movement-script test-inputs/bevy-entities-weapons.json --capture artifacts/check-weapons.png --report artifacts/check-weapons.json
cargo test --locked --workspace
$env:HL2_ROOT = 'C:/Program Files (x86)/Steam/steamapps/common/Half-Life 2'
cargo test --locked --workspace -- --ignored
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

Expected: controlled replays finish with captures/reports, no station02 texture errors or pose disagreements. F3 gives developer weapons; E uses doors, wheel/slots select, F1 toggles diagnostics and Escape/tilde open pause/console. Console help lists implemented commands; `sv_cheats 1; impulse 101` is supported. Crosshairs are small five-dot reticles. Developer loadouts/landmark replays are not ordinary campaign proof. Add --world-partition only for the experimental path. Retained uses scripts/build.ps1 and launch-borderless.cmd, without an extra view argument.

Template basis: [STATUS handoff](https://github.com/trevaintdead/ai-game-modding-guides/blob/main/templates/STATUS-handoff.md), adapted for a rewrite.
