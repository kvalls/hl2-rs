# Local validation — 2026-10-05

## Two installed regressions on earlier revisions (2027-01-01)

Windows 11, Ryzen 7 3700X and RTX 3070, locked debug test profile, one test thread.
Run the cases together to collect both results even if one fails. This command
reproduces the standard tests. The additional diagnostic switches were local only.

```text
cargo test --workspace --locked --lib --no-fail-fast -- --ignored --exact --test-threads=1 --nocapture ai::runtime::apcs::tests::owned_apc_shoots_up_the_gun_room_of_the_canals simulation::swimming::canals_swim
```

| Revision | Supported boat ticks of 150 | First failed swim stage | Distinct guided IDs | APC target |
|---|---:|---|---:|---|
| `183f02cf` | 73 | Pallet, zero supported ticks | 4 | Down at 15.450 s |
| `63906c3a` | 66 | All stages passed | 4 | Down at 15.450 s |
| `4b61bc36` | 52 | Boat | 4 | Down at 15.450 s |
| `8b948959` | 52 | Boat | 4 | Down at 15.450 s |
| `43712442` with diagnostics | 48 | Boat | 3 | Alive at 45 s |
| `34d1355d` | 48 | Boat | 3 | Alive at 45 s |

At `63906c3a` the pallet and crate also passed with 60 and 66 ticks. Its direct child
`4b61bc36` lost 14 supported boat ticks. The minimum supporting height of −129.91151
passed. The support summary and player state printed on failure matched `8b948959`.
The change includes both player overlap handling and the treatment of sleeping
bodies. Compare the boat pose before boarding to distinguish these possibilities.

The test requires at least 61 supported ticks on the boat in total. Runs that stopped
there did not reach the pallet. All these revisions share the two fixture sources and
lockfile. The diagnostic build added observations and reversible switches, preserving
the input sequence and assertions. Its default run matched the failing `34d1355d`
observations and a repeat matched all 1,038 sampled and diagnostic lines.

In that build all 48 credited ticks were on the selected boat. The player
jumped at index 55, regained support at 82 and was never stuck. All five collider poses
matched the selected body throughout the drop. Restoring only the earlier first-impact
speed threshold changed the starting pose before the drop and raised support to 52.
Neither run failed the separate minimum height check.

The APC last saw the target at 8.100 s. World geometry blocked the ray from 8.205 s.
The first decision with expired sight memory was at 12.195 s. The launcher's early
readiness check passed at 12.300 s and its cooldown ended at 12.330 s. Three orders
produced three guided IDs and three damage events on the target. For each row
below, running with either first-impact threshold gave the same APC observations.

| Model material lookup | Free rotation | Guided IDs | APC target |
|---|---|---:|---|
| New | New | 3 | Alive at 45 s |
| Earlier | New | 5 | Down at 15.435 s |
| New | Earlier | 5 | Down at 15.450 s |
| Earlier | Earlier | 4 | Down at 15.450 s |

The fifth projectile in each five-ID run was still in flight when the target fell.
The first sampled vehicle differences appeared at 2.745 s for the material change
alone and 3.585 s for rotation alone. The tests show sensitivity to both. Which
contact response matches the installed game remains **not tested**.

## Release controls at a7cebb6a (2026-12-31)

Windows 11, Ryzen 7 3700X and RTX 3070. The installed subset passed 89 of 91 checks.
Sixteen simulation cases and five loading tests passed first. A wider selection added
51 passes out of 52 simulation tests, seven out of eight host tests and ten out of ten
model tests. Run these two controls with a discovered installation, serially.

- `cargo test --locked -p hl2-simulation --lib -- --ignored --exact --nocapture ai::runtime::apcs::tests::owned_apc_shoots_up_the_gun_room_of_the_canals`
  observed three distinct guided projectile IDs in 45 simulated seconds. The target stayed
  alive, so the subsequent checks for the gun, barrier and relationship did not run.
- `cargo test --locked -p hl2-bevy --lib -- --ignored --exact --nocapture simulation::swimming::canals_swim`
  observed 48 support ticks out of 150 on `boat001b.mdl`. The requirement is more than 60.
  The minimum supporting height of −129.8233 passed the −135 threshold. Later cases in
  the same test were **not tested** after this failure.

Both controls failed with the same observations on the prior main revision `34d1355d`.
Earlier Windows logs at `fbffb28c` record both passing, without the intermediate values.
These data do not isolate the first failing change.

All 60 gameplay outcome fixtures passed the existing comparisons. For the frozen final
turn in `bevy-effect-ball`, the sight returned to the earlier bounds of x 1020–1047
and y 628–655. The intermediate release had x 798–850 and y 541–623. The two compared
images of the restored view differed by 0.977 RGB levels on average, with no luminance
difference above 40. At tick 20, `bevy-player-hurt` differed from the earlier deliberately
settled control by 0.855 RGB levels on average.

The `airboat` release group produced a red wash at tick 800 and a separate run of the
same build showed a gray-white wash. Both reported 90 HP, 30 armor, the same damage
state and 31 rendered frames. The first reported 75 HUD quads, the second 79. In a
paired rerun the previous package and the new one differed by 0.533 RGB levels on
average with no pixels above 40 luminance levels. The cause of the variation is open.

With the third image blocked, the new package reported three requests, two saved, one
failure and exit code 1. With the third of 45 images blocked, it stopped after four
requests, kept the fourth image already in flight and reported three saves and one failure.
The first resize measurement stopped on an empty client area and was rejected. A second
run recorded 269 nonempty window observations on the secondary display. The client changed
from 1024 × 768 to 1280 × 720 by console and to 800 × 600 in a separate keyboard run.
Both saved settings and PNG sizes agreed. The 384 empty client observations were retained
separately. Sampling at 25 ms does not establish placement between observations.

## Interaction timing, preview and capture errors (2026-12-31)

Run from the checkout with locked dependencies. All setup and menu tests here are headless.

- `cargo test --locked -p hl2-simulation --lib -- physics::tests::runtime_spawns physics::convert::tests`
  compares impact and pickup rays immediately after the conversion order with the next
  ordinary query update. Both solid pieces must be visible and the gap empty at both times.
  A neighbor's pending animation update must remain queued.
- `cargo test --locked -p hl2-bevy --lib -- setup_preview cancelling_setup buffered_map repeated_rejected_maps`
  checks the preview response, cancellation and commands arriving during a held background.
  The dispatch control uses a synthetic map header and cancels its worker before presenting
  any result. Only the installed loading tests exercise complete maps.
- `cargo test --locked -p hl2-bevy --lib -- readback burst_ generated_images final_images_and_report`
  covers the primary image and the monitor, a delayed or missing callback, a failed write
  ahead of earlier callbacks and the names of generated burst and installation images.

For the release check, use a fresh directory for each run. Request a main PNG and three
extra frames with `--capture still.png --capture-burst 3 --frames 60 --report report.json`
on a loadable map. Check that the primary and three numbered images decode and that
`render.capture_burst` reports three scheduled, three saved and zero failed. Make
`still-3.png` a directory in a second fresh location. Expect a nonzero exit, a logged
write error, two saved extra images and one failure. Repeat with a longer burst to check
that a reported failure stops new requests and allows earlier writes to complete.
Path comparisons use absolute names and fold ASCII case on Windows. The check cannot
rule out filesystem aliases or a collision with a named script image or timelapse.

## Converted props, damage logs and final turns (2026-12-31)

- `cargo test --locked -p hl2-simulation --lib -- physics::convert::tests physics::tests::runtime_spawns retiring_an_actor grab::tests player_pickup::tests weapon_physcannon::tests`
  checks the rotation and gap between pieces before the first physics step, rejected creation
  and retry, actor shadows, per-handle cleanup, unrelated shared instances and pickup mass.
- `cargo test --locked -p hl2-simulation --lib -- --ignored --test-threads=1 --nocapture owned_converted_props_fall`
  checks four inputs on three installed maps. In this run seven fixed objects became seven
  bodies with 21 pieces. This sample includes the ordinary query refresh and one physics step.
  The old handles and their contents and material records were retired.
  No target in those maps used bone followers. The synthetic tests exercise that case.
- `cargo test --locked -p hl2-bevy --lib -- play_log:: final_still_holds_the_turn readback final_images_and_report cancelling_setup only_a_primary_capture`
  checks repeated ticks, clock resets, frozen turns and independent capture destinations.
  Compare the last turn in `bevy-effect-ball` with its earlier travel image and check
  `bevy-player-hurt` at tick 20 for the HUD and foreground.

The mass regression used a 245 kg override. The fallback added a second 10 kg of mass and
made the object too heavy to grab. Check both fallback and authored shapes before pickup
and after release, including the center of mass and angular response per kg. Installed
object registrations alone do not test pickup or throwing. The setup test injects a ready
selection and either Escape or a window close. The response file must stay empty. It does
not exercise the OS file chooser.

With `--play-log` the first advanced tick and later changes include `damage_counters`.
The existing `hp` field is rounded on every advanced tick. A change to this value, armor
or one of the counters writes a snapshot. Each new record reports absolute armor,
AI hits, projectile damage requests and detonations. Requests may target others. The blast
count includes exploding props. Compare contacts to health and armor on the same tick.
After a map change or clock rewind, start a new baseline. A transition at the final tick
can commit after the last row, so check the report's level history. No counter identifies
a killer. Older logs have no such field.

## Projectile and actor lifetime checks (2026-12-31)

Run these commands from the repository root with the locked dependencies.

- `cargo test --locked -p hl2-simulation --lib -- projectiles:: weapon_rpg:: combine_balls:: weapon_bugbait:: missile_leaving_the_world`
  checks the physics body created on first contact, independently surviving bodies, water entry,
  contact versus timed removal, loop start and stop requests, and overlapping weapon input.
- `cargo test --locked -p hl2-simulation --lib -- ai::runtime:: ai::strider:: damage_outputs`
  checks stale targets, retained corpses, blocked melee, visible candidates in either order,
  interrupted paths and the handoff of a recorded drop across a zero-duration tick.
- `cargo test --locked -p hl2-simulation --lib -- --ignored --test-threads=1 --nocapture ai::runtime::helicopters::`
  uses installed models and maps. The reservoir test advances projectiles and physics after each
  AI tick. It accounts for every release and checks that every live bomb has its own body.
  After 90 s it stops the AI and runs physics and existing projectiles for up to 15 s.
  The remaining six of 53 drops retired within 5.355 s. The test accounted for 53 blast
  effects, balanced loop requests, restored body counts and 14 player damage events.
  The observer stays in one place. Damage is collected by the projectile system and discarded
  by the test. The round counter includes all AI shooters. No route, health or victory condition
  is exercised by this test.
- `cargo test --locked -p hl2-ui --lib game_ui_tests` and
  `cargo test --locked -p hl2-bevy --lib gameplay_reveal_preserves` check a broken initial
  background, a failed direct start, a retry, and delayed requests during gameplay warmup.
- `cargo test --locked -p hl2-simulation --lib -- cached_studio_attachment busy_player_sight a_shared_model_keeps`
  checks the sampled origin, two opposite visibility cases, missing and stale samples, and
  separate collider types for two instances with the same model key. The synthetic activity
  has no animation clip. Its explicit skin matrix controls the test pose.
- `cargo test --locked -p hl2-bevy --lib -- flight simultaneous_blasts` checks that hits and
  physical pushes do not accumulate in free flight. Keep explicit health changes and healing
  in order when walking resumes.
- `cargo test --locked -p hl2-bevy --lib -- monitor::tests simulation::shots::` checks the
  frozen final picture, uninterrupted immediate modes and a bounded wait for stalled pipelines.

Sound assertions check the emitter and queued operations. Listening, native comparison, hostile
encounters during ordinary play and the prison sequence are **not tested** by these checks.

The replay runner prints `PART` for a known unfinished walk when all its applicable checks pass.
That line counts in the total checks. It does not count as a live exit. A missing trace, a wrong
tick or any other failed check still prints `FAIL` and makes the batch fail.

## Sight lines and the first visible menu frame (2026-12-31)

Run `cargo test --locked -p hl2-simulation --lib owned_standing_offsets -- --ignored` with the game installed.
It reads 76 headers through the VFS, including all 15 heads in each of four citizen groups. The ordinary tests
exercise a standing sight line that just clears a wall, the crouched case that hits it, a target switch,
an updated last known position, loss of a target and the difference between the spotlight and camera heights.

Run `ONLY=background_reveal JOBS=1 python3 scripts/checks/replays.py` on a packaged build. Compare
the first exposed frame and frame 30 at 1024 × 768. Each must show both sky and street, with less than 10%
near-black pixels in each band. Fewer than 5% of the street pixels may change by more than 35 levels.
The old check ignored black pixels on the installation frame, so two empty images could pass. The synthetic
tests reject a blank or partial image on either side, accept a single changed row and reject a camera jump.

## Impacts of physics objects (2026-12-30)

- Without the game's files: `cargo test --locked -p hl2-simulation --lib physics::impacts`. The three recorded hits of the
  television started from their recorded state, landings with several corners at the same height, a corner that turns
  into a wall, limits of speed and spin.
- With an owned installation, the same command without its last word, then `-- --ignored` and one of these names:
  `owned_props_that_land_upright` (a can, a barrel and a crate beside their recorded landings), `owned_frag_` (the five
  recorded throws, 61 trials each), `owned_apartment_tv` (the throws in `d1_trainstation_03`),
  `owned_props_move_ahead_of_the_player` (a barrel and a crate pushed on foot, the median of five starts).
- Four grenade tests vary spin. The roll varies the starting position by up to five units with
  zero spin. Each gate uses the seventh-smallest RMS trajectory error out of 61 trials.
- A thrown, pushed or dropped object never lands twice in the same way when anything changes a little. Compare
  distributions over several starts or spins, never one throw. Drop props away from walls: a barrel that tips over
  against one stands up again.

## Checks for the next canals comparison (RY–SI)

1. **Build and regression coverage.** Record the release process result,
   source revision, package and shader hashes. With the reviewed registry,
   the shared groups comprise 75 gameplay checks including two inventory
   and scheduling checks, and 35 UI checks. Require the exact names,
   completed summaries and actual return codes. Keep owned-file tests
   separate. A filtered repeat can select zero checks.
2. **Weapons and effects.** Four stored outcomes have positive projectile
   damage counts. Start with effect-grenade and entities-weapons. Compare the first changed label
   before attributing a change to an effect. The RPG fixture has a
   detonation and missile without a recorded grenade spawn. Counters
   alone do not identify a thrown weapon.
3. **Movement.** Check actual crossing near the rubble, the tunnel,
   ladder dismount, hop height and crouch clearance. One planned hop
   lies 30 units from the previous goal, within the 40-unit passing
   radius. A same-tick advance may bypass the input. The older partial
   walk had 100 health and finished all 18 indices, yet its maximum
   sampled y was 5498.84 before the near edge at 5504.
4. **Gallery.** Log the chosen destination, child ID and name, active
   goal, squad and enemy. Confirm actual player control of the gun,
   firing and release. Separate the gallery count and natural driver
   start from the direct vehicle fixture. Check the target's death,
   barrier, controls and subsequent player targeting individually.
5. **Water and visibility.** At the shaft, compare the same camera
   with cropped and full reflection targets. A synthetic numerical
   counterexample shows that the maximum product at individual texels
   need not bound a product after filtering. Check the visible edge,
   mirror activity and cost together. No on-screen error is confirmed.
6. **Sound.** Match requests and sink observations within one clock
   segment, using the queued frame and event order. In two older
   isolated traces, using the next request time displaced 16 starts by
   735–765 ms. In an earlier walk, that rule assigned two starts to
   the next map. Zero recorded output volume alongside positive spatial
   gain cannot demonstrate audible playback. Preserve ambiguous matches.
7. **Transfer.** Confirm the forward edge from d1_canals_01a to
   d1_canals_02 and the canals_trans_01a02 landmark. Exclude direct loads
   and spawn fallback. Compare player state, weapons and reserves.
   The two earlier walks into 01a retained step 173 with zero movement
   keys and fixed rounded feet for 8,484 and 5,484 complete destination
   rows. Both recordings end mid-record. Test old timeouts and combat
   state across the reset without assuming a cause or clean termination.

## Comparing three-cell scalar choices (RT–RW)

The isolated Windows x64 test used the unchanged scalar methods and
cell picker from Rust revision 40f8c4b2. The grid was supplied directly.
The six candidate key tables came from file evidence. Each of 39
complete prior stops supplied six normalized inputs and their canonical
descriptors. The 150 missing pairs were excluded.

| Result | Rust first interval | Rust second interval |
| --- | ---: | ---: |
| Stored-key comparison stays in first interval | 117 | 39 |
| Stored-key comparison advances | 71 | 7 |

The 110 differences include 96 in the first series and 14 in the
second. Both methods advance 14 times in the second series, on
different samples. Aggregates alone hide those differences. None
of the 110 differing Rust rows collapsed to one cell. The 78 rows
that picked the middle cell alone were separate agreeing cases.
There were no midpoint ties. The comparison is conditional on the
file mapping and later use of the recorded values. It cannot count
visible errors, retail lookups or independent frames.

A second numerical test used 50 rows over six candidate and four
invented axes. Three of the six candidates mixed neighboring cells
at physical zero and at the stored middle key. The first verifier
incorrectly expected positive zero at every start. Preserving the
directed quotient reproduced negative zero at all six descending
starts, including two controls. No integrated build or frame-time
comparison was run.

## Continuation and guard evidence (RQ–RS)

The earlier retail trace has 94 events after the getter caller-resume
stop. The next two are debug-string notifications on the same thread
lifetime. Under the checked observer loop the next event implies that
continuation returned success. No subsequent selected instruction
sample identifies what the caller did. In the rejected trace the last
pre-call has no later event and even the attempt remains unknown.

The failed ownership predicate ran before the window and final identity
checks. A separate data-only test found eleven individual changes
distinguishing the narrower final list and child comparison from a full
repeat of the earlier checks. Those later checks did not run in the
rejected observation. A future review should require a fresh full sample
and retain both evaluated and skipped terms on refusal.

## Rechecking handoff identity and scope (RM–RP)

An inventory through RL checked 128 evidence sets with 1,440 local
entries and 4,808 external references. Resolving repeated paths gave
2,139 distinct files. This is an integrity check. Semantic review
remains separate.

For the eight authored traces, 332 of 340 stops are selected. Across
36 phases, 139 calls returned 3,904 bytes in total, including one
deliberate zero-byte failure. Forty-one of 43 applicable comparisons
agree. The two expected differences are the changed pose samples at
publication and before the initializer. The nine later events per
fixture include a worker exit. There is no direct sample of the next
selected instruction.

The retail comparison separately checked both copies of 13 samples
against their events, addresses, read kinds, sizes, results and bytes.
All 26 calls succeeded and returned 744 bytes in total. The nine
shared comparisons and the separate thirteen prefix checks use
different lists. The replay refused 1,232 changes to rows and diagnostic
lists. The retained retail interval still fails process acceptance.

Replacing one case in one of six fixture reports while holding the
others fixed failed all 336 checks. Coordinated replacement was not
tested. Full worker-file comparisons covered 49,152 byte positions.
Of the 25,632 additional positions beyond previous checks, 25,408
were zero. Unused and reserved bytes do not establish register semantics.

A separate replay of 22 fictional startup histories distinguished the
adapter from the stricter address check in the independent review.
Two histories with a fresh reuse of a retired, unclassified address
would fail that stricter check. Neither occurred in the recording.
Eighty altered records were refused. No new retail trial was made.

## Self-read boundaries, ceilings and the two clocks (2026-12-26)

The Windows test made 5,062 calls. Of the 4,750 exact successes,
2,297 retained a deliberately supplied nonzero error word. The 312
failures comprise 78 with no readable prefix and 234 with some readable
bytes. No failed request returned a positive transferred count. These
observations are specific to the self-read test.

Both legs of all 13 paired fields were tested. Another 39 cases
changed the last byte between two successful reads. The clock inputs
were synthetic. The 369 cases produced 1,536 phase rows. Six on-time
completions and 117 on-time refusals were preserved. The other 246
reached or exceeded the deadline. They include 234 underlying failures,
ten intermediate states and two otherwise complete results.

Separate accounting of the recording code bounds the selected streams
at 849 stops, 1,617 context triples and 16,336 read rows under its
lifetime and generation rules. Each bounded stream fits below 16 MiB.
After the actual last record, 34 outstanding owners and four possible
reloads constrain how many further records could have appeared.
None was observed. External stream peaks remain unknown.

At least 14.906 sampled seconds remained on the supervisor clock
when the ownership check refused. A 2.532-second upper bound from
the final phase to refusal would require the same clock origin and
rate across the two sources. Those conditions are unverified.

## Comparing scalar calculations with a register residue (2026-12-26)

The signed 16-bit turn grid produced two matching sine words. Only
step −16,019 also met the cosine sign constraint. Neither corresponding
unsigned step matched. Each rounded result was one binary32 step away.
The integer-degree sweep had no matches. Four smaller neighborhoods
gave 14 distinct inputs satisfying both conditions across the study.
The input ranges were selected after inspecting the value.

The independent calculator used binary32 scaling, the processor's
paired trigonometric operation and binary32 result stores. A separate
check verified 201,808 results using bounded integer arithmetic. It
bounded each series through degree 85, including truncation and the
remainder. Every nonzero-input interval lay strictly inside the
rounding cell for its recorded output. Zero was checked exactly.
All 544 altered fields in the sensitivity checks were rejected.

These are scalar tests on one Windows machine. No recorded instruction
establishes that these inputs were used. The result cannot determine
a unique angle or identify an entity.

## Register comparisons at different points in the call path (2026-12-26)

The two getter records show agreement of the legacy and extended
copies of the residual through the first four stages. Each run then
has eleven post-store residuals matching the copied scalar. Nine
payloads changed in each run. Repeated inputs explain why observing
a change is insufficient for counting these transfers.

The earlier initializer-return sample set covers four runs of 32.
In all 128 contexts, XMM0's low word equals the sampled cycle.
No other lane equals that cycle. None of the 4,096 lane comparisons
matches the sampled time. All 1,024 x87 tags are empty. No decoded
finite residual matches either scalar. Three unsupported encodings
remain uninterpreted.

The static setup graph has 35 two-way branch points. Removing each
eligible vertex individually confirmed which calls must occur on
paths to the dispatch. The optional helper has 71 instructions and
one ordinary return. A check of all paths to that return confirms
the order of matrix call, fourth-argument reload and scalar store.
Ninety-six predicate combinations cover eight trails for context
reuse, creation and bypass. The combinations are structural tests.
They do not estimate how often a path runs.

The header study checked 128 complete root prefixes and 39 cached
first-include prefixes. Their chain counts agree but table offsets
differ. The alleged setup state and the pointed-to context were
outside the recorded samples.

## Address and worker accounting (2026-12-26)

Before the six phases, 45 data transfers covered 172 byte addresses.
During the phases 26 transfers covered 152, including 108 seen earlier.
The union contains 216 data addresses. A further 308 code addresses
give 524 in the selected interval. These are virtual addresses within
one process and generation. No physical mapping or uninterrupted
stability follows.

Each of the eight fixture notifications has nine later events. In
each case the first is the selected worker's exit. The remaining
eight involve other lifetimes. A later worker even reports a nonzero
publication in the run where the selected slot is null. No suffix
contains a direct sample of the next selected instruction.

Across the earlier cycle recordings 71 of the 96 fitting samples
match exactly. The other 25 pass the curve tolerance selected after
exploration. The separate 32-stop test still has zero successes.
Rereading the recorded values confirmed that equal cycle words occur
under different stored ordinals. Matching them supplied no time for
the rejected run.

## Verifying the disputed return and the time comparisons (2026-12-26)

A fresh import exceeded its 330-second startup limit. The second import
completed with a temporary 900-second allowance. The saved results include
the timeout, provider health, 15 decoded instructions and three procedure
views. Original settings were restored after export and closure.

Both renderings omit the stack arguments at one call and display zero
at return. The instruction check follows the fourth argument back to
the caller and distinguishes the two frame pointers. Five cases under
each of two extrapolation settings cover no history, the zero sentinel,
an older sample, equality and a newer sample. The static check rejected
92 altered bytes and 40 altered or omitted records. Separate inspection
of maintenance found no nested calls and no possible history truncation
in the one-entry case. No target code was run for these checks.

Of 128 historical observations, 124 pairs of absolute setup time and
stored ordinal are distinct. Only stops 1 and 2 repeat within each
series, with equal cycle words. No two series share an exact absolute
time word. The closest same-ordinal comparisons are 333 and 2,154
binary32 steps apart. One series declines on six consecutive intervals
while time increases. The other three rise across their own observed
samples in that interval.

The failed forecast rejects one proposed rule. These inputs provide
no identical absolute-time pair with conflicting measurements across
runs. They cannot rule out every possible rule.

## A timing hypothesis that failed outside its fitting set (2026-12-26)

A constant unwrapped slope fails in each of the three exploratory
series even when both sampled coordinates have independent binary32
rounding uncertainty. Allowing whole turns still excludes slopes up
to 279 in magnitude per supplied time unit. With unrestricted slopes
and rounding uncertainty in time, a mathematical alias exists. The
bounded test cannot rule out every wrapped model.

After inspecting the series, the review selected a level, a short
rise and a cubic ending. In a local search of 432 combinations per
series, the weighted rise matched all rising words. The fitted curve
had errors up to 53 representable steps. The formula, acceptance
rules and choice of fourth recording were fixed before this test.
Individual predictions used that recording's sampled inputs. The
recording had been used for other research. The level and rise required
exact words. The curve allowed absolute error up to 0.000002. All
32 test points were supported.

| Segment | Exact in fitting series | Met rule in separate series | Largest test error |
|---|---:|---:|---:|
| Level | 23 of 23 | 0 of 8 | 0.02100001 |
| Rise | 40 of 40 | 0 of 4 | 0.01894820 |
| Curve | 8 of 33 | 0 of 20 | 0.00861922 |

Errors in the final column are rounded upward. Even the closest
curve prediction missed by over 45 times the tolerance. A separate
rational calculation reproduced all 32 predictions. There was no
refit or replacement test. Selection of the earlier series, parameter
choices and tolerance were exploratory. A separate process does not
guarantee independent experimental conditions. No retail run was added.

## Frame arithmetic and timing coverage (2026-12-26)

All 96 earlier records contain the root count of 14 and the offset
of the local animation table. No same-stop sample reaches a candidate
cell, frame count or rate field. In the two runs with stored sequence
one, the initial cycle stays constant through seven and eight stops
respectively. In the run with stored sequence zero it is unchanged
through stop eight, rises to stop 26 and then decreases six times as
the supplied time increases.

Six static windows covering 1,338 bytes supported the descriptor and
frame paths. The review rejected 176 altered instructions, constants
or relocation records. A separate 32-bit calculator tested numeric
inputs alone. Exact rational predictions agreed with the calculated
words and masked status in all 723 cases on Windows.

| Inputs | Cases | Result |
|---|---:|---|
| Earlier cycle words with 150 hypothetical intervals | 96 | No changed integer from product rounding |
| Internal boundaries and their binary32 neighbors | 447 | 79 integers differed from truncating the exact product |
| Other counts, rates and scales | 180 | Five reciprocal results differed from rounding the exact span directly |

For example, the binary32 word 0x3ca3d70a lies just below 0.02.
Multiplication by 150 rounds to exactly three before truncation.
Truncating the unrounded product would instead give two. These cases
do not establish that the calculator's inputs were used together
by the client.

## Three observations per virtual address (2026-12-26)

The comparison covers only the first three initializer returns from
each of three earlier processes. Each key retains its own process,
thread lifetime, generation, instruction and stop number. The word
reader used one leg of each pair. A separate byte map used the other.

| Role at the outside stops | Equal outside, different middle | Three distinct words |
|---|---:|---:|
| Frame | 12 | 9 |
| Pose prefix | 24 | 9 |
| Unclassified tail | 1 | 38 |
| Quaternion | 139 | 24 |
| Total | 176 | 80 |

All middle words were quaternion samples. Of the 1,024 byte positions,
732 had equal outside values only, 256 had three distinct values,
24 had three equal values, seven differed only at the end and five
only at the start. In the frame and pose portion, 731 of 744 adjacent
byte comparisons differed. A fourth, separate output check is excluded
from this table.

On the first return, the mask left three bone indices unselected.
Eight of those quaternion word addresses also appear at the second
return under different indices. On the third return, all 21 formerly
unselected output words differ from their first values. The other
469 agree across the outside pair. Output equality does not supply
a missing preimage or prove that any specific instruction wrote it.

## Isolated receipt and closure cases (2026-12-26)

Each of 33 toy children used only invented numbers and private files.
The reader sampled each announced fact, then checked the final file
inventory, diagnostics and the real child exit. A separate decoder
compared 186 notices and 185 files with the expected case matrix.

| Evidence that looked sufficient in isolation | Histories still rejected |
|---|---:|
| Six valid leading notices and samples | 5 |
| Expected final inventory | 8 |
| Zero child exit code | 29 |

These sets overlap. After six valid notices, a trailing line, nonzero
exit, error message, changed file and unexpected file each caused
one refusal. A notice preceding its file also failed even though
the final inventory was complete. A transient change restored before
the last sample matched at both endpoints. The recorded values cannot
prove uninterrupted contents or the truth of the invented facts.

The test observed one process ID reused across separate children and
ties in sample timestamps. Joining by case and ordinal preserved their
separation. The reader rejected 192 coherent single-byte changes and
six shortened histories in memory. An independent review rejected 12
altered records. Windows only. No desktop, game or debugger integration.

## Repeated masks and conditional cache histories (2026-12-26)

Three separate 32-stop series agreed on the mask pattern. Each had
31 distinct incoming times. A standalone 32-bit test crossed 28 numeric
words with each other at three masked x87 precision settings, then
compared the maximum finite word with the 96 incoming samples at all
three settings. All 2,640 comparisons matched integer predictions for
load status, final status and arithmetic flags. The historical words
served as examples. No stored setup time was recovered. Unmasked
exceptions and other platforms were not tested.

For a separate counting test, start with empty previous, accumulated
and readable masks. Allow effective requests 0x200, 0x400 and 0x600.
Between calls either retain state or move accumulated to previous and
clear accumulated and readable. Accumulate the new request. Require
each observed blend to miss on a requested bit and publish the union
of readable, previous and requested bits. Exclude hidden calls,
independent clears and a redundant change before the first call.

| Decision before call two | Compatible histories per series |
|---|---:|
| Retain state | 734,592,086,398 |
| Rotate and clear | 627,013,566,048 |
| Total | 1,361,605,652,446 |

After publishing 0x600 every allowed request would hit. The restricted
model therefore needs rotation before calls 3 through 32. Independent
clears can remove this requirement and hidden hits can change the
accumulated mask. These are counts of possibilities, without
probabilities or an assertion that the recorded calls were consecutive.

## Aligned frame test and a false match across stops (2026-12-26)

For each of three earlier processes, 32 initializer returns have the
same relative parent return. The positions pointer is always 0x800
above the quaternion pointer. The lower pointer's offset from the
base blend frame varies.

| Predicted offset | Recorded stops |
|---|---:|
| 0x11c | 31 |
| 0x120 | 31 |
| 0x124 | 34 |
| 0x128 | 0 |

Only 31 pairs are 16-byte aligned. The second stop in each process
reads a quaternion range that overlaps the other 31 stops' frame
addresses. Using addresses without the stop key would suggest 93
additional matches. No same-stop sample contains that next link.

The setup graph contains 471 reachable instructions. Of those, 336
can reach the virtual call. Under the assumed cleanup at 33 earlier
call sites, the paths yield one stack height. All 39 nonnegative
single-word variations broke a join or the expected final height.
This checks consistency. A four-byte shift before parent alignment
still explains all 96 output pairs. The first operand parser missed
a typed memory source by splitting its spaces. Retaining the operand
as a unit resolved the failed destination check.

Separately, 32 earlier list records pair one full index with its
serial and handle. Even restricting a hypothetical return to 12 bits
leaves 1,920 of 4,096 possibilities under the saved arithmetic flags.
No live entry constraint follows. All checks ran on Windows.

## Independent stop counts and missing comparison inputs (2026-12-26)

| Selected interval | Stops | Read calls | Bytes | Code checks included |
|---|---:|---:|---:|---:|
| Accepted getter through caller resume | 38 | 275 | 8,640 | 228 |
| Rejected interval through initializer pre-call | 43 | 501 | 27,624 | 430 |

These are selected-event counts. They exclude earlier image checks.
The 26 handoff data reads and 744 bytes are part of the second row.
A separate view matched the independent table at all 81 stops.
Ten browser checks covered navigation, switching histories and word
comparison. Direct file navigation was refused in the test browser.
The identical document was checked in a temporary local preview.

The 90 occurrences of the setting-cell address in the rejected record
were instruction operands. None was an addressed read of the cell.
The adjusted receiver's table, slot and full index were also unobserved.
An earlier process recorded the three compatible table values and
index 0x301 at all 32 stops. It did not supply the dispatch slot.
For an assumed left input of zero, both 0x301 and its separate handle
0x1b3301 produce the observed arithmetic bits 0x95. The equality of
flags cannot transfer the earlier object's identity.

Seven selected exports, six file windows covering 427 bytes and
22 relocation links supported the candidate return and gate. All
56 directed changes to the links and selected instructions were
rejected. Windows only. No new native observation.

## Deliberate failure cases with no live target (2026-12-26)

The header review interpreted the archived predicates on 9,482 invented
inputs. An independent calculation agreed on both the decision and the
ordered byte accesses. An offset of 428 fits the last required field
exactly in a 512-byte input. Offset 429 refuses before the signature
read. Another 126 range checks passed.

In 20 of 38 fictional peer histories the newer ownership check stops
before retiring a conflicting peer. The earlier rules would have reached
the end in 19 and stopped later in one. Earlier peers could already be
retired. Four hidden changes were indistinguishable from unchanged
ownership at the sample points. This test cannot detect activity between
observations.

A standalone 32-bit test exercised the isolated handoff decisions with
fixed values and a synthetic clock. Its preparation initially expected
twelve textual macro occurrences. There were eleven including the
definition. Three sites serve two phases, giving thirteen logical pairs.
The independent comparison checked 5,218 sample rows and 1,587 phase
records across 381 cases.

| Completion time | Histories | Outcomes |
|---|---:|---|
| One tick before the limit | 127 | Six completions, one null, 120 pair failures |
| Exactly at the limit | 127 | All late |
| One tick beyond the limit | 127 | All late |

The 120 on-time pair failures comprised three invalid ranges, 52 first
leg failures, 52 second leg failures and thirteen mismatches. Underlying
outcomes remained visible when late. This tests the decision in isolation.
It does not measure a real clock, operating-system transfer or shutdown.

The record comparison rejected 26 changes affecting only one leg.
Archive checks preserved both failed and successful evidence. All of
these tests were run on Windows. Other platforms were not tested.

## Conditions behind the return-path comparison (2026-12-26)

In both getter dispatch records, the stopped image and the image before
the context request agree. At both dispatches and at the rejected run's
later constructor pre-call, the six arithmetic bits survive the request
and readback. The latter clears a reserved bit outside that mask. These
are correlated copies of a stop. The test rejected 72 single-bit edits.

The arithmetic review examined all 64 subsets of the six bits. For the
getter, 16 subsets separate the recorded value from all listed setter
returns. They all contain carry and sign. For the later constructor,
60 subsets distinguish the proposed diagnostic cleanup. Carry, parity,
auxiliary carry or sign would each suffice for that recorded stack.
The two tests concern different segments of the trace.

A second review traced the last writers of carry and sign backwards
through 145 instruction starts and 153 edges. Six suffixes remain under
the selected dispatch assumptions. Ten earlier calls can have arbitrary
flag effects without changing this result. A different target at any
of the three critical calls restores an unconstrained path. The review
rejected 157 changes. This test cannot establish which route ran.

A separate direct-path review found no independent discriminator in
the retained registers or stack. The expected earlier register state
was not sampled. The stored argument now occupies a position used by
an earlier return. The file-based three-position comparison rejected
30 changed cases. No execution of the analyzed code was required.

## Completeness of the header comparison (2026-12-26)

The read-coverage review checked 8,836 same-stop intervals in the two
earlier runs and 812 intervals in the two getter observations. There
were 128 full root observations in 64 pairs. The 308-byte reads stop
28 bytes before the include count. Missing cached children stayed
unavailable at 25 stops. No getter read reached its root header.
The sampled virtual pose count of eleven is distinct from the missing
autoplay list size.

The header comparison rejected an edit to each byte of either distinct
observed span and either corresponding file span, 1,432 changes. It also
rejected 14 truncated, misplaced or incorrectly equal comparisons.
An edit just beyond each sampled span was intentionally invisible to
that comparison. Complete archive regions are verified separately.

The version study checked 249 instruction starts and seven relocations.
It rejected 396 changed instruction bytes and 109 changed file assumptions.
Twenty-eight changes in the gap between two stores did not affect the
tested conditions. These are conditional paths through static evidence.
They do not demonstrate execution. Independent coverage, SDK and
activation checks rejected 52, 47 and 51 altered cases respectively.

## What an event record can prove (2026-12-26)

In all eight authored runs the last selected stop was followed by the
same worker's exit and a matching post-call receiver result. Together
these support later progress. Only four reached the final pre-call
stop. The checked loop and ending support continuation of the process
exit event by inference. No explicit return record exists for either
continuation. The rejected retail trace lacks the later worker and
ending evidence. Its final readback leaves later execution unknown.

A fictional decision table separated selected continuation, subsequent
progress, peer retirement, process-exit continuation and normal closure.
It rejected 112 altered cases. A separate replay rejected 13 changes
to retained evidence. An armed thread exit ends a lifetime without
demonstrating restoration of its debug state.

The stricter fictional sample test checked all distinct addresses,
overlapping bytes at each instant, the selector and mapping explanation,
and earlier visits. It rejected 14,480 changes, including 448 selector
swaps and 2,016 omitted visits. It allowed 864 address reuses across
different instants. The additional evidence was authored from the same
examples. Replacing it coherently could reproduce all 448 projected
outcomes. Independent provenance is still needed.

The list check verified ten instruction records and three direct reference
queries against the image. A computed jump lacked direct destinations in
the decoder. The relocated six-entry table supplied the dispatch evidence.
A second comparison covered 119 instruction starts and 24 table bytes.
It rejected 262 changed bytes and 28 altered analysis records. A separate
condition review rejected 130 changes. One missing indexed initializer
was checked directly against the image.

## Separating guard evidence from shutdown (2026-12-26)

A review of eleven obligations rejected 106 altered checks. It compared
source safeguards with authored trials and the retained retail prefix.
Malformed loaded headers, ordinary read failures, late completion and
changed ownership at unload lack live coverage. The capture signal
follows terminal readback but comes before continuation of the last
event. Neither the signal nor eventual process removal certifies that
continuation. No later experiment recovers the missing refusal reason.

The first file-only journal trial refused 33 of 34 synthetic decisions.
The remaining result still required further checks. An independent
review found that a late case also moved time backwards and that an
initial file collision obscured the checks for later positions.

A second trial used a monotonic clock with 15.625 ms nominal resolution.
It tested an existing file at each of four positions and expiry after
each of four writes. All eight refused, including expiry after a terminal
record already existed. Two concurrent writers competed for one record.
One completed it. These tests establish neither durable recovery from
power loss nor a bound on live supervision delay. No control request
was issued.

The standalone scalar test covered 16 input bit patterns, two initial
low words, three upper patterns and three control words. It rejected
4,896 altered fields. An initial fictional test expected 31 address
pairs. The corrected count of 32 includes both setup words. The later
independent substitution test exposed why this count is insufficient
without checking each distinct address and its time.

## Numerical controls for the candidate interval (2026-12-26)

All 64 earlier initializer-return stops have MXCSR 0x1fbf. The rounding
mode is nearest with ties to even. Exceptions are masked, gradual underflow
is enabled and subnormal inputs are preserved. All six sticky flags are
set. Their origin is unknown. A matching mode at a later calculation was
not observed. No later scalar-site sample appeared in 112 retirement
records.

A standalone 32-bit test started each operation with the same control
bits and clear status flags. The 724 distinct inputs comprised 177 adds,
189 subtractions, 181 multiplications and 177 divisions. Exact rational
rounding agreed with the output bits and flags for 361 exact and 363
inexact results. The reviewer rejected 3,620 altered fields. An independent
calculation agreed on every strict decision for the stored, zero and
midpoint cases. In the zero substitution, 60 exact ratios below one
rounded to equality. The strict comparison did not change for them.

A separate set of 102 synthetic inputs tested the nearest representable
boundary and eight neighbors on each side per axis. Four rounded ratios
equaled one. None equaled one in exact arithmetic. No strict outcome
changed in this limited set. The test does not bound arbitrary inputs
or reproduce any observed native scalar calculation.

The SDK comparison rejected 34 perturbations. The branch review rejected
1,020 and the saved-context review rejected 32. The scope of these checks
is independent of the earlier retail failure.

## Comparing autoplay predictions with retained inputs (2026-12-26)

The client review checked the callback boundaries, list and descriptor
gates, stack origins, grid call and later return route. The cache update
review checked 210 instructions, 13 calls and 19 branches against five
procedure records. The provider review checked four more records, five
static table slots and 15 relocated operands or table entries across
three images. Its argument review used the tail transfer itself. These
are Windows static checks with no evidence of loaded interface identity.

An independent rank calculation agreed on all six candidate slots.
All 24 choices of owner for repeated labels leave those particular
dimension conclusions unchanged. Flags and layer counts can differ.
The rank review rejected 79 changes. The selected key checks rejected
84, the list update checks 258 and the provider review 114.

In one earlier run all 32 initializer-return stops had the six paired
parameter records. In the other, only stops 2 and 27–32 did. The first
two stops of the latter run had identical eleven-word domains and the
same recorded cache generation value. Only the second had the first
child's records. Equality cannot recover a missing sample.

The availability check rejected 28 changes and covered 8,836 same-stop
read intervals. None reached either the virtual sequence vector header
or the virtual autoplay vector header. The separate fallback list was
not established. No records from independent processes were joined to
manufacture a live call.

## Checking bounded sequence candidates (2026-12-26)

The client count and lookup review matched 345 instructions in 1,124 bytes
and rejected 1,884 changes. A separate cache review matched 14 procedure
records and 1,446 instructions in 4,267 bytes. It rejected 73 changes.
Both use static images. Neither establishes that a cache was constructed.

For each of four identified model members verify the directory identity,
archive stamp, offset, length, checksum and digest. Require each signed
back reference to resolve to its own header. Check both grid dimensions
and the span of their product. In these files each axis larger than one
has an in-range selector. The check rejected 1,421 malformed variants.
All 459 separate timing-bit changes failed the region hash. Eight examples
also show why structural plausibility alone cannot authenticate a member.

Of the 459 records, 159 contain auto-layers. Across 244 layers, 27 are
local. Among the others, 92 have equal endpoints and 125 use the alternate
comparison path if the comparison completes. One pair is unordered.
No layer sets the pose-selection flag. A zero numeric selector without
that flag cannot establish a read of slot zero. Eighteen alterations
and thirteen classification cases were checked. No loaded layer was
identified by these file tests.

## Checking alternative consumers and missing table coverage (2026-12-26)

| Windows check | Coverage | Rejected alterations |
|---|---|---:|
| Direct path, dimension and mapper | 333 instruction starts in 1,065 bytes, 132 operand checks, 17 calls | 846 |
| Optional rate route | 353 starts in 1,071 bytes, 20 calls and 18 selected branches | 445 |
| Descriptor resolution | Five exact procedure records and 376 instructions | 15 |
| SDK field and call comparison | Twelve spans per revision, three revisions | 42 |
| Existing metadata review | Two sets of 32 stops from different processes | 29 |

These scopes overlap. No instruction or control totals are combined.
The bounded direct graph checks eight alternatives after setup, two
dimension outcomes up to a load or early return, and three mapper returns.
It assumes ordinary returns from calls. The SDK layout check uses desktop
fields, a 212-byte sequence and a 20-byte pose descriptor.

Of 8,836 saved read records, none intersected an available sequence
descriptor table, the virtual sequence vector header or the group
sequence remap headers in its own sample. Only the root and some first
child headers were available. Missing cache slots do not mean an absent
sequence or a skipped read.

### Recording a refused control decision

A synthetic data test separated twelve prerequisites and checks. Of 4,096
Boolean combinations only the all-positive case with a matching receipt
advanced to further checks. Another 204 input variations and 105 recording
or replay failures were refused. Two different synthetic failures produce
the same old error. This cannot identify the original failure. The test
has no action interface and exercises neither live providers nor durable
storage.

## Testing conditional branch evidence (2026-12-26)

Compare the carry, parity, auxiliary carry, zero, sign and overflow flags
for addition and comparison. Exclude auxiliary carry for a zero test
because its value is undefined. Check the recorded request and readback
with the same masks. The retained pre-call sample has masked value 0x95.
The stack adjustment would give zero. The sampled return flags agree
with the zero test for each recorded publication, including a controlled
null result.

A standalone 32-bit arithmetic test agreed on 4,055 pairs and rejected
20,275 altered outputs. Thirty changes to return flags were detected.
A separate review across 42 stops rejected 256 changes. In the controlled
runs the diagnostic and three skip cases had identical pre-call arithmetic
flags despite different diagnostic counters. A compatible sample alone
does not identify the path taken.

The argument review covered 688 listing rows in eight bounded spans,
28 calls, 20 control transfers, 14 argument layouts and 33 selected SDK
spans across three revisions. It rejected 86 perturbations. It relied on
earlier authenticated listings. These are Windows file checks. No target
process was running as part of either replay.

## Replaying a rejected retail handoff (2026-12-26)

Two prelaunch checks were clear. The control check after capture failed.
A valid earlier foreground or cursor observation cannot substitute for the
missing command-time snapshot. The supervisor recorded an ownership error
and forced cleanup. Both exit codes were 52. The elapsed reading after
cleanup was 55.094 seconds. The individual exit times are unknown. The
70-second watchdog did not fire. Six selected setting entries and cursor
bounds matched. There were no remaining job members. The evidence cannot
identify a specific competing program or prove clean application shutdown.

| Recorded boundary | Evidence |
|---|---|
| Startup | Two first-chance breaks inside the expected executable loader mappings |
| Client loads | Two intervals at one base, only the first with a recorded unload |
| Event prefix | 478 events, 46 thread lifetimes and 125 context triples |
| Debug ownership | 59 acquisitions, 23 idle restorations, one selected restoration, one armed exit and 34 outstanding at cutoff |
| Read results | 523 complete transfers totaling 29,880 bytes, including 450 code reads |
| Selected interval | Events 436–478, with 13 pairs totaling 744 bytes at the six handoff stops |
| Missing conclusion | No final continuation witness, process-exit event, end summary or visual check |

Replay only the original records and stop at the last event. Keep the
selected lifetime and generation fixed. Check frame and activation
against each stage. The first dispatch stop and reads 23 through 32
precede activation assignment. Reads 33 through 42 already carry it.
The getter's inner frame pointer is 0x10f0 below the caller frame at
the count and copy stops. Event 472 samples a 12-byte stack tuple at
the return instruction. The 96-byte span is sampled at caller resume
in event 473.

Keep thread exits separate from restorations. Independently join
each pointer, count, byte length, result and recorded payload.
Compare both representations of the floating-point registers.
All six phase rows share a tick. The elapsed time within that tick
cannot be resolved.

The chronology review rejected 209 altered inputs, the endpoint review
rejected 502 and the closure review rejected 51. These checks reproduce a
rejected run. They do not restore the missing observations.

### Preflight controls

An empty 32-bit test program provided two live loader observations.
Its observer separately ran 44 in-memory predicate checks. The revised
supervisor tests required explicit stream forwarding,
verified process handles and an empty final job. Both ordinary exit and
forced termination passed. A review caught a path that could accept command
completion after the deadline. The corrected supervisor applied the time
remaining to the launch, commands and wait. Nine boundary cases and a
quarter-second timeout test passed before the retail attempt.

Future command checks should record the decision before invoking a helper,
including each failed or skipped condition. Preserve the refusal if any
ownership check fails.

## Controlled animation handoff replay (2026-12-26)

The Windows test recorded 570 events, 340 stops, 402 context triples and
10,789 reads. Of the stops, 332 belong to the eight selected calls. The
remaining eight are earlier filtered calls. All twelve signed count returns
in each selected call were 11. Each call copied eleven sampled words.

| Test | Last recorded point | Calls |
|---|---|---:|
| Ordinary, same base, changed data, diagnostics | Initializer call site | 4 |
| Null allocation | Constructor return | 1 |
| Early cap | Cycle store | 1 |
| Deadline and deliberate failed probe | Cycle load | 2 |

The 36 recorded phases contain 138 successful paired-read members totaling
3,904 bytes. Each retained a nonzero last-error value. A separate deliberate
probe failed with zero bytes transferred. It did not test failure of an
ordinary endpoint read. Each complete call had 13 pairs totaling 744 bytes.

All eight load stops show the expected cycle in the low word of XMM0 and
zero in the upper 96 bits. Six store stops show the same register and matching
stack samples. In the diagnostic test, the payload of an empty x87 register
changed before construction. Its tag remained empty.

To check the result, replay the events in order, identify each thread by
creation and each module by its load interval, then join each stop and
read to its activation. Compare both relocated caller operands and all
sampled windows. Check the two members of each pair independently before
comparing values. Compare seeded and final floating-point images to the
corresponding unobserved control. The endpoint replay rejected 363 altered
records. A separate event review rejected 468 changes. An independent
endpoint review rejected 860 changes. These suites overlap.

The first launch stopped at event 20 before selection. Eight later runs
recorded 23 load intervals across 16 logical loads. Seven extra intervals
ended before selection. All 39 ownership acquisitions had matching
retirements. No retail run or other platform was tested in this experiment.

## Playtest queue views (2026-12-25)

44 pairs with a native reference run: a recompiled Linux build, **not Windows retail**, drawing
through Direct3D 9 on macOS (a prebuilt library). HL2-RS: release build with `--plugins none`,
Metal. Apple M1 Pro. Both read the same installed game folder, at 1920x1080, `--mute` or a dummy audio driver, `god`, `noclip`,
`notarget`, HUD off, `ai_disable` except in the shield and Combine wall views (NPCs hold their lights), 4 s after each move for exposure.

A check passed all 44 pairs: both saved images 1920x1080, eye and angles read back with `getpos`
in each game within 0.1 unit and 0.1 degree, and every setting read back and equal: FOV 75, weapon
FOV 54, `r_rootlod` 0, `mat_picmip` -1, `mat_reducefillrate` 0, forced expensive water and entity
reflections, `r_shadowrendertotexture` 1, `r_flashlightdepthtexture` 1, color correction, MSAA 4
(`mat_aaquality` 0), anisotropy 16, trilinear, HDR 2, motion blur 1, gamma 2.2. HL2-RS has no
weapon FOV or gamma command without plugins: the first is read from the run report's camera, the
second from the settings file in use. Vsync does not change the picture and is not compared.

| Row | Eyes and angles (yaw/replay pitch, positive looks up) | Seen in the stills at normal size |
|---|---|---|
| Canals water, pistol | (703, -600, -38) 70, 90, 110/-14; (704, -600, -30) 90/-20 | Water looks close. A square buttress on the left wall in the reference is not drawn by HL2-RS; floating props differ |
| Coast, .357 | (0, -5888, Z) 180: Z 48/-14, 8/-5, -36/14, -36 yaw 160/14, 48/-14 | Under water the reference is dark murky water with fish, HL2-RS a bright sky and a flat teal island. Above water HL2-RS has a white band of trees on the horizon and a greyer sky |
| Shield | (-1856, -800, 60) 80, 90, 100, 110/0 | Close, green light included. Distortion needs motion |
| Door glass | (-5088.68, -4635.38, 64.03) plus (-48,-12), (-24,-6), (0,0), (24,6); 283.95/-1.65 | Close; reference panes a little brighter |
| Drum, crowbar | (704, -5876, 540) 270 to (748, -5892, 540) 225, four steps, -5 | Shading looks close, but the drum stands closer in HL2-RS, a wall graffiti shows only there and a fence post differs |
| Plaza, pistol | (-3125, -2048, 128) 150, 165, 180, 215/0; (-3125, -2024, 128) 198/0 | Door wood visibly glossier in HL2-RS |
| Combine wall, pistol | (-1856, -800, 60) 80, 100/0 | Close, green light included |

Four poses (Canals yaw 90, coast 36 below the surface, shield yaw 90, glass at its middle step)
also have four frames 0.5 s apart. Judging motion in play, frame cost and Windows are
**not tested**. No row is marked as matching: the owner judges.

## Studio tangents and reflections (2026-12-18)

`cargo test --locked -p hl2-bevy --lib -- station_studio_lighting_references studio_tangent weapon_draw_positions level_switches_and_template static_prop_cubemaps owned_station_static_props_bind_nearest_cubemap --include-ignored --test-threads=1`

Seven tests passed on macOS. The two installed doors exercise mesh-local VVD
indices and the absence of tangents on the plain control. A rotated bone test
checks handedness after a triangle reorder. The other checks cover draw-space
rotation, LOD data and static cubemap selection.

Repeat [both Canals angles](#canals-studio-normals-2026-12-14) and the
[Station doors](#station-02-studio-lighting-references-2026-12-14). Also use
the first 40 ticks of `test-inputs/bevy-studio-decal-cop.json` on
`d1_trainstation_02` and hold until tick 75. A separate diagnostic shader
marked nonzero interpolated tangent signs by material variant. It confirmed
the diffuse path on the drum and gloves and the reflective path on the
double door and pistol. The officer's uniform did not exercise this path.
Merged static props retain the derivative fallback.

A second diagnostic rendered the normalized cubemap direction as RGB.
With the same loadout, turn from yaw 90 to 180 at tick 60 and capture at
tick 125. The pistol's direction colors changed with the view. These two
endpoints check the direction change only. Weapon pose and exposure vary.

The green Station sprite `sprite_lights` at (-5248, -4265, 117) sits by
a similarly tinted BSP spot. Views from (-5028, -4265, 95) and
(-5248, -4500, 88) expose interior geometry. Reject these as evidence for
the exterior plaza door. The light's identity remains open.
Continuous native seam, brightness and cubemap comparisons are **not tested**.

## Companion goals (2026-12-17)

Apple M1 Pro CPU/GPU, macOS Metal, release from `0424e8dd` plus this change.
Use the default packaged plugins and an owned installation.

```sh
cargo test --locked -p hl2-simulation runtime::tests::escort -- --include-ignored
bash scripts/checks/validate.sh
bash scripts/checks/check_windows.sh
bash scripts/build-bevy.sh --no-clean
NO_BUILD=1 ONLY='escort campaign_squad campaign_transfer campaign coverage' python3 -u scripts/checks/replays.py
```

Workspace validation passed 2,675 Rust tests (213 ignored), 169 Python
tests, all four plugin selections, strict Clippy, formatting and architecture.
Windows cross-target Clippy and all five packaged checks passed.
Seven focused checks passed, including a ground sweep on `d3_c17_10b`.
The isolated test uses the installed self-targeting `barney_lead_exit` and
relay with a synthetic actor placed at the route end. One arrival and four
relay connections fire, including the Deactivate that clears movement.
The initial assertion counted only two outputs and missed three relay branches.

The `escort` replay on `d3_c17_09` cancels the opening sequence and places
Barney once at (7904, 7168, 1). Compare the idle control at tick 87 to the
follow run at 140 and stop at 240 near x=8082, about 158 units from the
player. Cancellation returns him to idle at 260. After lead activation he
moves back toward (7808, 7232.46, 36) and stands within 64 horizontal units
by 540. Manual success and explicit follow activation restore follow at 575.
The replay moves the player in steps and suppresses enemy targeting.

Rejected setups left Barney scripted, put the player outside at x=8360,
started the gate scene at x=7840 or blocked the NPC hull near (7920, 7232).
A ground sweep gave a clear start at y=7168. Ordinary play, native retail
timing, full formation slots, speech, line-of-sight recovery and Windows
runtime are **not tested**. No speech is queued, so OnArrivalDone fires with OnArrival.
The packaged log still reports unrelated `point_hurt.Hurt`,
`prop_dynamic.animation:idle_open` and `npc_sniper.EnableSniper` gaps
and Bevy resource and audio probe warnings.

## Campaign entity transfer (2026-12-17)

Apple M1 Pro CPU/GPU, macOS Metal, release build from `c3382375` plus this change.
Reproduce with the default packaged plugins and an owned installation.

```sh
cargo test --locked -p hl2-simulation campaign::
bash scripts/checks/validate.sh
bash scripts/checks/check_windows.sh
bash scripts/build-bevy.sh --no-clean
NO_BUILD=1 ONLY='campaign_squad campaign_transfer campaign console_map coverage spawn_at' python3 -u scripts/checks/replays.py
```

Workspace validation passed 2,669 Rust tests (212 ignored), 169 Python tests,
all four plugin selections, strict Clippy, formatting and architecture. Windows
cross-target Clippy passed. The six campaign unit tests include matching brush
union, unavailable visibility, missing landmarks, exclusion of dead actors,
global matching, separate template children and a same-name prop round trip
with damage, rotation, velocity, spin and disabled motion.

All six selected checks passed. Read `render.presentation.campaign.history`
for the installed entities and the labelled samples for subsequent AI state.

- Station 01 to 02 at tick 100 moved the player and entities by (-1152, 0, 0).
  The ordinary scripted route carried 38 authored props. None followed through
  the distant station 03 exit. Direct console loads had no arrivals.
  The controlled run added a citizen at (-3156, 4, -55) and a crate at
  (-3080, 12, -40). They settled and arrived near (-4308, 4, -64) and
  (-4232, 12, -44). The citizen retained 17 health and 45 SMG rounds through
  tick 160. Both outside controls spawned and stayed behind. The final image
  shows the armed citizen and crate.
- City 17 used the map's own new-game template. At tick 54 the player entered
  the exit at eye (-4192, 6788, 65) on `d3_c17_10a`. The squad moved from slots
  258–260 to 1280–1282 on `d3_c17_09`. Barney moved from 849 to 74.
  Crossing back at (9232, 7108, 65) on tick 82 restored the original slots.
  At tick 140 the squad still had three members. Citizen 1 retained 19 health
  and Barney 29. The image shows the three-member follow panel.

Rejected evidence included a blurred station capture, two invalid spawn
coordinates and an unsupported squad option that prevented the citizen spawn.
The first City exit at tick 12 preceded the map's 0.2 s startup logic. Delaying
it revealed all four actors stayed dormant on return until template release was
fixed. The final fixtures allow startup and camera settling. Existing startup
resource and unsupported animation and `point_hurt.Hurt` warnings remain.

These were muted, scripted Rust runs. Native retail, interactive campaign play,
Windows runtime, audible continuity and O49 performance measures **not tested**.
The installed macOS retail launcher is 32-bit. Static server evidence and Source
SDK `game/server/triggers.cpp` informed selection. Special outside-volume
companion routing, parent graphs, arbitrary AI schedules and persistent changes
to entities left behind are outside this implementation.

## NPC scripting and review follow-up (2026-12-17)

On Apple M1 Pro CPU/GPU, macOS Metal, release package from `f01198b5`
with the follow-up changes. Reproduce with

```sh
bash scripts/checks/validate.sh
bash scripts/checks/check_windows.sh
cargo test --locked -p hl2-simulation --lib -- runtime::tests::scripting squad_recall launchers::tests physics::tests::hitboxes
cargo test --locked -p hl2-ui squad -- --include-ignored
cargo test --locked -p hl2-bevy --lib -- --ignored --test-threads=1 owned_canals05_canisters_open_and_release owned_canals06_crate_maker_spawns_its_template owned_trainstation_phong_materials_parse owned_late_phong_materials_parse owned_set_piece_cues_are_in_the_map_audio_plan
bash scripts/build-bevy.sh --no-clean
NO_BUILD=1 ONLY='console_map campaign hud test_manhacks supply_physics spawn_at lamp_emission flashlight_viewmodel' python3 -u scripts/checks/replays.py
```

Workspace validation passed 2,664 Rust tests (212 ignored), 169 Python
tests including 17 replay evidence controls, all four plugin selections,
strict Clippy, formatting and architecture. The first sandboxed Python run
could not bind loopback sockets. All five affected tests passed with local
sockets available. Windows cross-target Clippy, 27 focused simulation tests,
three squad HUD tests including the owned layout, five owned Bevy checks
and eight packaged checks passed. Windows runtime **not tested**.

Repeat the two [scripts below](#squad-recall-and-launcher-impacts-2026-12-17)
with `--profile --io-trace <path>`. For a third run on `d1_eli_02`, use
only labels at ticks 1, 45 and 400, without camera or console actions.
The player remained at feet (-534.88, 1110.28, -2688) for six seconds.
Both lab traces show the map firing at 0.21 s and delivering
`alyx.StartScripting` at 0.42 s. The launcher replay went from one
unsupported input on `6e084555` to zero. It still showed one missile at
tick 95 and one detonation by tick 480 through 1050. The flight camera
looks outside the playable space. The normal spawn faces a closed door.
Neither image demonstrates ally speech or a completed encounter.

At tick 620 of the squad replay the leader remained at (-4271.4, 6896,
0.09). At tick 1470 the three distances were 153.4, 158.7 and 158.6 units
in both packages. The final image shows the lower-right follow panel
with three members including one medic. The missing LOOKAT target persists.

All three new scripting tests failed before implementation. They exercise
sleep, wake and the response-rule gate with synthetic actors. A blocked
walk initially failed a test expecting the order to survive. Squad review
extends grace first, then `Follow::note_failure` releases the failed order
on the same tick. The test checks both outcomes. A commanded walk is
synthetic because current selection prefers running for command goals.
An earlier draft fired a capacity failure output. The integrated template
test verifies a silent rejection per Source SDK `game/server/env_entity_maker.cpp`.
Live combat, audible speech and native runtime comparison **not tested**.

## Squad recall and launcher impacts (2026-12-17)

On macOS, Apple M1 Pro CPU/GPU, Metal, from `e0306f8e` with the follow-up fixes

```sh
cargo test --locked -p hl2-simulation --lib -- launchers::tests squad_recall
bash scripts/build-bevy.sh --no-clean
NO_BUILD=1 ONLY='supply_physics spawn_at campaign hud' python3 -u scripts/checks/replays.py
```

All 15 focused tests and four shared replays passed. Four recall tests
initially failed, as did the new high-speed contact and firing cadence
tests. The thin-wall test measured x=136 for a sphere sweep and x=140
for a point ray through the generated convex hull. A direct trace against
the original brush planes reached the entrance at x=130 within 0.1 unit.
The player behind it received no damage.

Two additional muted background runs used `bin/hl2-bevy --no-setup
--background --mute --width 1024 --height 768` with `--map`,
`--movement-script`, `--capture` and `--report`. Inputs and reports are
local artifacts. For reproduction use these script steps.

- `d3_c17_10a` starts at eye (-4352, 6896, 64), yaw 0 and pitch -35 with
  `loadout` at tick 1. Toggle the console at ticks 60 and 62 and issue
  `impulse 50` at 61. At tick 1230 move the eye to (-4560, 6896, 64).
  At tick 1470 the three distances to the player changed from
  288.6 / 157.2 / 157.1 to 153.4 / 158.7 / 158.6 units, all inside the
  168-unit follow tolerance. Actor 258 was still at the command point
  near (-4271, 6896, 0) at tick 620 in both runs.
- `d1_eli_02` starts in flight at eye (-1500, 0, -800), yaw -62 and
  pitch -13. Open and close the console at ticks 30 and 32. At tick 31
  issue `sv_cheats 1; ent_fire rocketlauncher_A_1 FireOnce`. The report
  shows one path missile in flight at tick 95 near (-697, -2091, -1200),
  one detonation by tick 480 and no duplicate through tick 1050.

These are scripted checks. Direct hits on a standing player, crouching,
noclip, target selection and combat recall were checked in simulation.
Retail timing comparisons, ordinary gameplay and Windows are **not tested**.

## Review of 5d3a24a4 through 4b806ceb (2026-12-17)

Run `bash scripts/checks/validate.sh` for the architecture, placement,
Python and plugin checks, locked workspace tests, strict Clippy and formatting.
The 12 replay evidence tests include ten negative controls. They reject
absent terminal fields and inventory, two absent player snapshots and
a rejected load that moves the player. The console script grants the
loadout one tick before changing maps so inventory reset is observable.

Additional checks for an owned installation on macOS (Apple M1 Pro, Metal)

```sh
cargo test --locked -p hl2-bevy --lib -- --ignored --test-threads=1 owned_canals05_canisters_open_and_release owned_canals06_crate_maker_spawns_its_template owned_trainstation_phong_materials_parse owned_late_phong_materials_parse owned_set_piece_cues_are_in_the_map_audio_plan
cargo test --locked -p hl2-ui squad -- --include-ignored
bash scripts/build-bevy.sh --no-clean
NO_BUILD=1 python3 scripts/checks/check_cutout_alpha.py
NO_BUILD=1 python3 scripts/checks/check_weapon_edges.py
NO_BUILD=1 ONLY='console_map campaign hud test_manhacks supply_physics spawn_at lamp_emission flashlight_viewmodel' python3 -u scripts/checks/replays.py
```

The workspace run passed 2,644 Rust and 164 Python tests, with 212 Rust
tests ignored by default. All eight selected packaged replays passed.
The five Bevy tests and two squad HUD tests (one owned) passed.
The cutout control produced 7,201 partial-alpha pixels. The corrected
tree views (no AA and 4x) and fence (4x) had zero. The old divisor lost
coverage at 6,195 pixels. All eight SMG and shotgun fire/reload cases
(no AA and 4x) exercised the edge diagnostic with zero lost coverage.
These counts test a shader invariant. They do not establish a visible
difference in ordinary play.

For the squad check, launch the muted background package at 1280×720
on `d3_c17_10a` with a movement script granting `loadout` at tick 1 and
ending at tick 60. At the default start near (-3936, 6801, 0), the capture
showed three icons including a medic and localized following text at
lower right. This checks installed layout and rendering only. Native
comparison, ordinary playthrough and Windows are **not tested**.

## Running the checks

- `python3 scripts/checks/brief.py <command>` runs any of these and prints only what failed, or one line with the totals; the whole output goes to `artifacts/logs/`.
- `scripts/checks/all.sh` runs every local check.
- `scripts/checks/validate.sh`: architecture check, tests, strict Clippy, fmt.
- `scripts/checks/check_windows.sh`: strict Clippy for the Windows target from macOS/Linux.
- `python3 .agents/skills/hl2-map-ext/scripts/map_test.py <steps>`: loads map extension files live in a hidden game, presses Use, runs commands, and checks brightness and console text. Tests of features are in `plugins/hl2-map-extensions/game-tests/<name>/steps.txt`, each with a small map file of its own, which lights in about a second.
- `scripts/checks/replays.py`: packaged checks (muted, each check from its own settings; `ONLY=`, `JOBS=`, `WINDOWED=1`; `PART=` plays one part of a check whose parts share a launch, such as `ONLY=options PART=drag`).
- The replay checks remember their passes: one whose executable, assets, code, fixtures and installed game are unchanged is not run again, and the last line says how many were not run. `FRESH=1` runs all of them; `CHANGED=1` runs only those the changes since the last complete pass can affect. A check named FLAKY passed and failed with the same inputs: fix it.
- What to run when (owner's question, 2026-12-27). For each commit: the unit tests of the crates it changes and, with `ONLY=`, the replays that assert the changed behavior. For each push, which may hold several commits: `scripts/checks/validate.sh` and the full replay suite, once. After a push CI runs the lints and unit tests again, not the replays, because it has no installed game. Frame-time benchmarks belong to performance work and are never part of a commit's checks.
- **What a map asks for in vain fails a run.** The game prints `Unimplemented entity input: <class>.<input> (<map>)` once for everything a map asks for and does not get. Every replay and walk reads these lines; one that `test-inputs/expected/gaps/<map>.json` (or `every-map.json`) does not name fails the check. The lists give the reason beside each entry, `jumps` holds the lines only replays show that put the player into the middle of the story, and an entry that no run names any more is reported: take it out. `missing-template` (a maker that makes nobody) can never be listed. An entry is written by hand, after the installed game was looked at or the Source SDK read; never to make a run pass.
- **Walks.** Run `GROUP=walks JOBS=1 python3 scripts/checks/replays.py` before merging. For a single
  route use `ONLY=walk_d1_trainstation_05`. These scripts try the routes in `test-inputs/routes/`
  at sixteen times normal speed. Ordinary routes require a live player and a nondirect level
  change from the starting map. Check the actual destination and landmark separately.
  An entry in `scripts/checks/walks.py` under `UNFINISHED` accepts death or a missing transition
  as `PART`. It fails if the player changes level alive while the exception remains. Check the
  observed death, transition, tick and last sample in the output and `timings.json` before
  comparing partial runs. Routes still fail for missing traces and assets, or a stuck actor
  walking or running eight seconds without getting more than 16 units away (`walks.treading`).
  Synthetic coverage is in `scripts/checks/test_gaps.py`.
- `PACKAGE=<folder>` checks a packaged build in that folder instead of building one, for example an older build, to see that a check would have found a fault.
- `--ticks N` ends a run after N 15 ms ticks of the loaded map; prefer it to `--frames`, which gives a slower machine less game time.
- A movement script can take pictures on the way (`shot`) and edit a loaded shader for a control picture (`shader`): docs/DESIGN.md "Faster checks and replays without less coverage".
- Final stills of a frozen script wait for six consecutive clear pipeline frames. Pending
  work restarts this count. A wait beyond 3,000 frames fails the capture. The last simulation
  tick stays fixed. Live, burst, interval, menu, window and explicit frame or tick captures
  keep their own schedules. Replays require a successful write and a PNG of the reported size.
  A named shot must have been written by the current launch and still have the same timestamp.
  The PNG check reads the chunk boundaries and requires image data and the final chunk.
  It does not decode every pixel. Launches whose names share a prefix keep separate files.
- Run replays before and after merging main. A changed outcome is a regression to fix, or an intended change via `UPDATE_EXPECTED=1` after review.
- New replays go into `test-inputs/` with assertions on the report and in-bounds positions (`replay_coords.py`).

## Canister skybox flight phase (2026-12-16)

Expected retail behavior: a canister whose flight doesn't fit inside
`FlightTime` first streaks through the 3D skybox in miniature
(`InitInSkybox`), converts to the world course at the entry point, and
impacts at `FlightTime`; canisters authored inside the skybox fly the
whole miniature parabola and refire on a count.

Evidence on Apple M1 Pro (Metal):

- Synthetic tests: phase engages only when the entry trace stops near
  (SDK gate), miniature pose + skybox model swap at launch, conversion +
  world model swap at the enter time, landing at `FlightTime`; skybox-only
  refire count and stop.
- Owned (`owned_canals05_canisters_open_and_release`, `--ignored`):
  `cannister_shanty_1` reports `skybox_launches=1`,
  `skybox_conversions=1` and still lands, opens and releases crabs; the
  skybox model rig/surfaces are precached.
- Packaged: muted release run on `d1_canals_05` firing
  `cannister_shanty_1` from a sky vantage shows the miniature canister
  streaking in the clouds during the segment
  (`artifacts/canister_skybox4.png`; report diagnostics
  `launched=1, skybox_launches=1, skybox_conversions=0` at capture).

Remaining unknowns: smoke trails/landed smoke, player impulse, parented
crawl-out, detonation effects, parabola orientation basis; Windows
**not tested**.

## Canister broken-model swap and hatch animation (2026-12-16)

Expected retail behavior: `Landed()` swaps the canister to
`headcrabcannister01b` (SDK `SetLanded`), then `OpenCanister` plays that
model's `open` sequence to `idle_open`. The unbroken `01a` model has only
an `idle` sequence, so the swap is required for the hatch to move.

Evidence on Apple M1 Pro (Metal):

- Owned (`owned_canals05_canisters_open_and_release`, `--ignored`): the
  precached 01b rig carries `open` and `idle_open` clips; both the
  pre-landed `cannister_shanty_3` and the flown `cannister_shanty_1`
  queue the model swap to 01b.
- Packaged: muted release run on `d1_canals_05` (`ent_fire
  cannister_shanty_3 SpawnHeadcrabs`) shows the opened hatch fins on the
  broken model in the shanty (`artifacts/canister_swap2.png`).
- Canister darkness check (owner report): fin pixels in the shanty
  measure (5,5,3); the base texture's mean albedo is 26/255 sRGB and the
  ambient cube at `cannister_shanty_3` averages 0.058, so faces turned
  from every light are near-black in the same math retail uses. The same
  canister in direct sun measures (66–133) with panel detail visible, so
  the lighting/material path is intact; no code change followed from this
  check.

Remaining unknowns: skybox phase/refires, trails and landed smoke,
landed static collision, player impulse, parented crawl-out, detonation
effects; Windows **not tested**.

## Flashlight specular on $phong materials (2026-12-16)

Expected retail behavior: the skin shader's flashlight pass
(`DoSpecularFlashlight`, Source SDK `common_flashlight_fxc.h`) adds
`diffuseLighting · pow(saturate(R·L), exponent)` to the specular term,
scaled by the same spec mask, fresnel ranges and boost as the direct
lights, so `$phong` surfaces sheen in the HEV beam.

Evidence on Apple M1 Pro (Metal): matched muted release captures on
`d1_trainstation_02` (eye `[-3104,-2018,128]`, yaw 180, pitch −8, SMG1
raised, `impulse 100`, 150 ticks) before/after by shader stash cycle. The
amplified diff localizes the new specular to the viewmodel (rail, sight
and receiver highlights); the remaining frame diff is flashlight shadow
jitter between runs. `frame_total` mean 44.78 → 44.45 ms, p95 50.33 →
50.68 ms (32–33 samples), unchanged within noise. Workspace validation
passes. Native side-by-side comparison and Windows **not tested**;
`$phongwarptexture`, `$rimlight` and `$lightwarptexture` remain
unimplemented (no installed base material sets them).

## env_headcrabcanister flights, landings and crab release (2026-12-16)

Expected retail behavior (Source SDK `game/server/hl2/
env_headcrabcanister.cpp` + shared flight): FireCanister places the
canister at the world-entry point and flies the parametric course to the
traced impact in FlightTime (spin 90°/s, incoming whistle inside one
second, swept entity strikes), detonates (`OnImpacted`, blast damage with
the 0.25 inner-radius falloff, physics force, shake), lands (broken
model, static, smoke), plays `open` to `idle_open` (`OnOpened`), and
releases headcrabs from the `headcrab` attachment after 3 s, then every
1–2 s. START_IMPACTED canisters are already landed; WAIT_FOR_INPUT flags
gate opening and crab release behind map inputs.

Evidence on Apple M1 Pro (Metal):

- Unit tests (`headcrab_canisters`, 2/2): FlightTime-1 s flight from z 800
  lands on the traced ground impact with OnImpacted counted, opens after
  the sequence-length fallback, and releases both crabs (class
  npc_headcrab); the START_IMPACTED | WAIT_FOR_INPUT_TO_SPAWN test holds
  its crab until the input.
- Owned (`owned_canals05_canisters_open_and_release`, `--ignored`):
  `d1_canals_05` loads 14 canisters, all with the world model instance;
  pre-landed `cannister_shanty_3` is visible and releases a crab on
  SpawnHeadcrabs; `cannister_shanty_1` completes
  FireCanister→land→Open→SpawnHeadcrabs with launched/detonated counted.
- Packaged: muted release runs on `d1_canals_05` from eye
  `[5068,900,-200]`, yaw 90, pitch −20, with and without
  `sv_cheats 1; ent_fire cannister_shanty_3 SpawnHeadcrabs` (220 ticks):
  the ent_fire run queues and creates both crabs (diagnostics crabs=2,
  runtime ids allocated) and the landed canister is visible in the shanty;
  `frame_total` mean 20.61 → 20.57 ms, p95 25.50 → 25.17 ms on 17–19
  samples (inconclusive beyond no large regression).

Remaining unknowns: the skybox flight phase and skybox-only refires are
not implemented (canisters pop in at the entry point); smoke trails and
landed smoke, the broken-model swap (the `open` sequences live on
`headcrabcannister01b.mdl`, so the hatch animation is not yet shown —
opening still runs on the timing fallback), landed static collision, the
player velocity impulse, the parented CrawlFromCanister (crabs spawn at
the attachment instead), and detonation effects; native side-by-side and
Windows **not tested**.

## env_entity_maker template spawns (2026-12-16)

Expected retail behavior (Source SDK `game/server/env_entity_maker.cpp`):
`ForceSpawn` creates the named `point_template`'s entities at the maker's
pose (template `CreateInstance` transform), gated by CHECK_FOR_SPACE
(0x8, hull trace with the first instance's relative bounds; an unmoved
current instance blocks) and CHECK_PLAYER_LOOKING (0x10), firing
`OnEntitySpawned`/`OnEntityFailedSpawn`; `ForceSpawnAtEntityOrigin` spawns
at a named entity's pose ungated; AUTOSPAWN (0x1) additionally respawns
every 0.5 s when the instance is gone or moved and the player is not
looking (IGNORE_FACING 0x4 overrides); a maker with no `EntityTemplate`
removes itself at Activate.

Evidence on Apple M1 Pro (Metal):

- Unit tests (`entities::entity_maker`, 6/6): two-child transform (offsets
  and yaw sums), looking gate with the failed output counted at a
  `math_counter`, at-entity-origin ignoring the gate, post-spawn velocity
  (100 u/s along +X bare, +Y with inherit-angles at maker yaw 90),
  autospace respawn after killing the adopted instance while the unmoved
  instance blocks, and template-less removal.
- Owned (`owned_canals06_crate_maker_spawns_its_template`, `--ignored`):
  the real `eem_crate` maker in `d1_canals_06` queues the `pt_crate` copy
  at the independently recomputed transform.
- Packaged: muted release runs on `d1_canals_06` from eye
  `[-235,3592,231]`, yaw 0, pitch −32, with and without
  `sv_cheats 1; ent_fire eem_crate ForceSpawn` at tick 1 (150 ticks). The
  ent_fire run creates 16 runtime entities against the control's 15 (both
  camera pairs), and the spawned supply crate rests on the steel frame
  below the maker in the final capture (`artifacts/maker_after2.png`).
  `frame_total` mean 8.62 → 8.62 ms, p95 9.74 → 9.56 ms (113/118 samples).
- The `d1_trainstation_05` physgun maker's template exists only in
  `d3_breen_01`, so it is inert in retail and here (diagnosed, not a gap).

Remaining unknowns: CHECK_FOR_SPACE's trace-negative path is not staged
(the blocker shortcut and the trace reuse are unit-covered; the five
installed check-space makers are Citadel elevator soldiers); template
internal I/O between copies is not remapped (copy targetnames are cleared
unless the template preserves names, where retail assigns unique names);
the VScript spawn functions have no campaign user; Windows **not tested**.

## Phong specular on lit models (2026-12-16)

Expected retail behavior: a VertexLitGeneric material with `$phong 1` adds
per-light specular (Source SDK `skin_ps20b.fxc` via
`vertexlitgeneric_dx9_helper.cpp`): `pow(saturate(R·L), exponent) ·
saturate(N·L) · lightColor · atten` summed over the local lights, scaled by
the spec mask (bump alpha, or base alpha with `$basemapalphaphongmask` or no
bump map), the `$phongfresnelranges` ramp, `$phongboost` and the resolved
`$phongtint` (albedo-tinted through the exponent texture's green channel when
`$phongalbedotint` is set). The exponent comes from `$phongexponent`, else
`1 + 149·r` (or `1 + factor·r`) of `$phongexponenttexture`, and the texture is
ignored on the no-bump fast path.

Evidence on Apple M1 Pro (Metal), muted release captures on
`d1_trainstation_02` from eye `[-3104,-2018,128]` with the dev loadout's SMG1
raised (`v_smg1_sheet`: exponent 45, boost 2; `v_hand_sheet`: exponent 25):

- Sun-facing door view (yaw 200, pitch −5): before/after amplified diff
  (256,690 of 6,836,928 pixels differ by more than 2, the rest temporal noise)
  concentrates the change on the SMG viewmodel — rail, sight, receiver edges
  and the hand gain the specular highlight; the door and walls are unchanged
  apart from grain.
- Plaza view (yaw 12, pitch 10): the same viewmodel edges change, but the
  frame diff is dominated by the sky's scroll between the two runs, so it is
  not used as pixel evidence.
- Owned census (`owned_trainstation_phong_materials_parse`, `--ignored`):
  Station 02 loads exactly four `$phong` materials with the constants above;
  `striderdecalsheet` (exponent −1, boost 5) decodes its exponent texture.
- Unit tests: `assets::phong` 3/3 (helper sentinels and defaults),
  `phong_uniforms_and_exponent_binding_follow_the_definition` 1/1; workspace
  validation, isolation and `bg_compare` + `hud` replays pass.

Remaining unknowns: native side-by-side comparison **not tested** (no native
macOS build); flashlight specular, `$phongwarptexture`, `$rimlight` and
`$lightwarptexture` are unimplemented (no base-war materials set the last
three); exponent-textured character sheets in motion have no capture.

## HEV suit pickup lighting in darkness (2026-12-15)

Owner report (card 17, `god`): the suit at the `d1_canals_01` spawn looks
bright in a dark corridor, unlike other props, and `give item_suit` looks
non-idempotent. Investigation on Apple M1 Pro (Metal), muted packaged
captures from fly eye `(1050,-8382,170)`, yaw 117, pitch -45
(`artifacts/suit_final.png`, `artifacts/battery_view2.png`):

- `give item_suit` is idempotent in HL2-RS as in retail. Retail special-cases
  it to `EquipSuit(false)` (Source SDK `game/server/client.cpp`); HL2-RS only
  sets the suit flag through `Inventory::take_item`, which returns
  `Some(false)` when already suited (`take_item_follows_the_touch_rules`
  covers the second call). No entity is spawned. The plan now keeps only its
  plan-level give; the 17 per-card repeats are removed (the plan-level line
  reruns on respawn/reload, and `trigger_weapon_strip` preserves the suit).
  The visible suit is the map-authored pickup: with the suit equipped at
  spawn, touch refuses it, exactly like retail `CItemSuit::MyTouch`.
- The suit's diffuse lighting is dark where it should be: the illumination
  point `(1003,-8291,41)` has up-facing vertex light ≈0.00005, and the new
  owned test `owned_canals_item_suit_draw_gets_dark_lighting` asserts the
  presented ambient mean <0.05 (measured 0.0007) through the real
  `present_lighting` path. Both map and `ent_create` suits present dark.
- Remaining visibility is retail self-illumination: `hevsuit_sheet` is
  VertexLitGeneric with `$selfillum 1` and no mask texture, so the SDK mask
  is the base alpha (`vertexlit_and_unlit_generic_ps2x.fxc`:
  `lerp(diffuse, tint*albedo, baseAlpha)`). Installed alpha over 512x512:
  buckets `[0-63, 64-127, 128-191, 192-255]` = `[228189, 15816, 6940, 11199]`,
  mean 25/255 — a faint lift overall, full albedo only on sparse armor
  highlights. A temporary mask-debug capture confirmed the sampled mask
  follows that alpha. An `item_battery` control in the same corridor renders
  dim (no self-illum), as expected.
- The recompiled retail build's textureless dark suit is broken-materials
  evidence and was not used as a reference. Native side-by-side comparison
  and Windows **not tested**.

## Baked static-prop vertex lighting (2026-12-15)

Reference: Source SDK `utils/vrad/vradstaticprops.cpp` writes one VHV record
per VTX strip group, in body part -> submodel -> LOD -> mesh -> strip group
order, with colours indexed by the strip-group vertex. The geometry reader
now records that ordinal and index for every emitted vertex; the loader reads
`sp_<n>.vhv` from the pak and applies its gamma-space RGB bytes.

Association was checked before rendering: `owned_vhv_ordinals_match_installed_vhv_records`
walks every VTX strip group of six `ep1_background01` props and asserts the
computed ordinal equals the file order and that the VHV record count matches.
`owned_background_static_prop_baked_colors_reach_batch_vertices` recomputes
each emitted vertex's expected colour from the VHV and asserts the batch
vertices carry exactly those colours. All three owned VHV tests pass (3/3).

Packaged evidence on Apple M1 Pro Metal, `ep1_background01` menu background,
1024x768, FOV 75, 307 frames, muted, one build per side with matched settings:
`ONLY="bg_compare" python3 scripts/checks/replays.py` passed before and after.
Captures are in `artifacts/baked_prop_before.png` and `artifacts/baked_prop_after.png`.
`pixel_changes(threshold=8)` reports 90,439 of 786,432 pixels changed
(78,620 darker, 11,820 brighter, maximum channel delta 100), spread over the
Citadel prop and sky geometry; the menu text and HUD stayed legible. The
change is a visible, mostly darkening shift on the static-prop surfaces, which
is the expected effect of baked vertex lighting on this map.

Map-load timing from the same two reports: `model_props` 14.30 -> 10.91 ms,
`install_draws` 61.95 -> 63.31 ms, `world` 7.01 -> 6.20 ms, `total`
154.62 -> 212.56 ms. The increase is a +50.48 ms `materials` outlier in the
after run, which VHV does not touch; the VHV-bearing stage did not regress.
There is no per-frame VHV work: reads, parsing and colour lookup happen at
map load. One run per build, so repeated-load variance is **not measured**.
Native side-by-side comparison and Windows **not tested**.

## Canals studio normals (2026-12-14)

Fidelity pilot 1 of 3. The sunlit yard drum in `d1_canals_01` uses
`models/props_c17/Oil_Drum001c` with a normal map and no envmap or Phong.
With native specular disabled, switching mat_bumpmap from 1 to 0 changed
the shading of dents and the light across the cylinder. This isolates a
diffuse contribution better than the dim Station 02 monitor housing or
the obscured drum near (120, -3528, 265). The switch affects the whole scene.

Use the [Station 02 settings](#station-02-door-comparison-2026-12-14).
Run `bash scripts/build-bevy.sh --no-clean`, then the packaged executable
with `--map d1_canals_01 --background --mute --no-setup --profile --width 1280 --height 720`,
a separate settings file, `--movement-script`, `--report` and `--capture`.
Set fly, eye, yaw and pitch at tick 1 and label tick 240. For the Natif
OpenGL reference use noclip, setpos 64 below each eye and verify getpos.

| View | Eye | Yaw | Replay pitch | Native pitch |
|---|---|---|---|---|
| Front | 704, -5876, 540 | 270 | -5 | 5 |
| Offset | 748, -5892, 540 | 225 | -5 | 5 |

Rejected the first replay pitch (+5) because the framing pointed up.
Rejected the initial shared tangent frame because the highlight across
the lower dent faced the wrong way. The final shader derives increasing
U and checks V orientation. At both angles the new shading follows the
surface relief. The offset face is still brighter than native. Object
placement, shadows and viewmodel visibility differ. The plain Station 02
skin 7 control retained its appearance. No global lighting adjustment.
See [timing limits](performance.md#canals-studio-normals-2026-12-14).

On macOS, `cargo test --locked -p hl2-bevy --lib -- assets::blend::tests rendering::material::tests rendering::mesh_build::envmap_tests rendering::model_cache::tests --include-ignored`
passed 27/27. `cargo clippy --locked -p hl2-bevy --all-targets -- -D warnings`,
`cargo fmt --all -- --check` and `python3 scripts/checks/architecture.py` passed.
Animated seams, mirrored UV fixtures, continuous motion, full replays and
Windows **not tested**. Derivatives approximate authored tangent frames.

## Station 02 hardware and glow (2026-12-14)

Rebuild with `bash scripts/build-bevy.sh --no-clean`. On macOS, M1 Pro, Metal,
release SHA-256 prefix `2636e5ca635b` (98fe4f17 with the loader change),
repeat the [four views](#station-02-door-comparison-2026-12-14) at tick 100.
All four reported eyes matched. Both entrance leaves now show outward levers
as in the Natif reference. The skin 7 control stays handle-free.

Repeat both lamp views with a tick 30 UI command
`sv_cheats 1; ent_fire env_sprite HideSprite`. Each report went from 15 sprite
draws to zero. The white core and halo disappeared, revealing the cage.
The bright patch on the door persisted. Hiding all sprites is a diagnostic
only. It also removes their contribution to bloom.

The BSP places a mode 9 light_glow03 sprite at (-4557, -124, 54) with scale
0.55, render amount 180, proxy size 2 and HDRColorScale 0.7. Source SDK
game/client/c_sprite.cpp forwards the scale when the material supports it.
Our env_sprite path ignores it. Check the actual material and native
modulation, then isolate scale and proxy visibility independently before
changing exposure. Study the door's model lighting separately.

- `cargo test --locked -p source-assets --lib bodygroups -- --include-ignored` passed 3/3, including the installed model with hardware 1, 0 and out of range.
- `cargo test --locked -p hl2-bevy --lib assets::blend::tests -- --include-ignored` passed 7/7.
- `cargo clippy --locked -p source-assets --all-targets -- -D warnings` and `cargo fmt --all -- --check` passed.
- Door motion, ordinary play, other maps and Windows **not tested**.

## Station 02 door comparison (2026-12-14)

Release `5bb1a95f` (SHA-256 prefix `a60f2edad688`, Metal) against owned
retail content running through Natif (OpenGL) on macOS, Apple M1 Pro.
Use [the original two eyes](#station-02-studio-lighting-references-2026-12-14)
and two additional settled views, entrance (-3125, -2024, 128) yaw 198° and
lamp (-4497, -52, 38) yaw 259°. All pitch 0°. Use 1280×720, FOV 75°, full
HDR, gamma 2.2, color correction, 4× MSAA, 16× anisotropic filtering and
picmip -1. These are requested settings. Driver sampling equivalence is unknown.

Build with `bash scripts/build-bevy.sh --no-clean`. Use a separate settings
profile and a muted background capture per eye. Set fly, eye, yaw and pitch
at tick 1 and sample at tick 100. Check the report's map, unpaused state and
feet plus eye height. On the reference side, wait for the map to load, enable
noclip, place the player 64 units below each eye and verify with `getpos`.
The initial startup script captured loading blur and was rejected. The first
rewrite run used different filtering and AA defaults and was superseded.
Native JPEG quality 100 with HUD hidden and rewrite PNG with crosshair are
suitable for visual review. Ignore the crosshair. Compare each camera to its
counterpart, since the two skins have different lighting.

- The two entrance leaves show metal lever handles in the reference at both
  angles. Only the backing plates appear in the rewrite. The owned BSP has
  `hardware 1` on both leaves at x -3199 and `hardware 0` at the lamp door.
- The reference keeps the cage visible over the lamp. The rewrite has a much
  brighter white center that obscures the cage. The control door also appears
  brighter even though it lacks a normal map. Exposure, glow and lighting
  contributions have not been separated.
- On the entrance, compare native defaults to `mat_specular 0`, then compare
  that result to `mat_specular 0` with `mat_bumpmap 0`. Both settings were
  queried after the change. The wood differences are subtle at normal size.
  These global switches do not establish an isolated studio diffuse effect.
  Use a more strongly side-lit material before judging that feature.

Two fixed viewpoints per door establish spatial differences. Continuous motion,
Windows retail, exact shader equivalence and frame cost **not tested**.

## Station 02 studio lighting references (2026-12-14)

Run `cargo test --locked -p hl2-bevy --lib station_studio_lighting_references -- --ignored`.
The owned map test binds each hinge to a nonempty mesh on the same model,
checks the installed VertexLitGeneric definitions and decodes the positive
case's normal map. The test now also checks emitted tangent attributes.

Muted package framing check on macOS Metal, Apple M1 Pro, 1280×720, release
metadata `394ebe92`, executable SHA-256 prefix `4892b1d735e0`. On
`d1_trainstation_02` set fly mode, eye and yaw at tick 1 with pitch 0, then
sample at tick 100. Both reports confirmed the requested eye positions.

| Case | Eye | Yaw | Visible reference |
|---|---|---|---|
| Normal map | (-3125, -2048, 128) | 180° | Paired entrance doors, door01a_skin3 |
| Control | (-4513, -52, 38) | 270° | Single door by the lamp, door01a_skin8 |

Rejected (-4465, -212, 38), yaw 90°. The courtyard view obscures the control.
Compare each view to itself across builds. Lighting and detail textures differ
between skins. The entrance normal alpha also masks reflections, so moving
highlights alone cannot establish diffuse relief. Check diffuse shading during
a lateral camera move with matched retail settings and verify the control
stays unchanged. Current-build rendering, native comparison, motion and Windows
**not tested**. These stills establish framing only.

## Canals 01 swimming contacts (2026-12-13)

Run `cargo test --locked -p hl2-bevy --lib canals_swim -- --ignored --nocapture` with installed HL2. The fixed-step test settles the scene for 109 ticks, then checks the named moving colliders below the grounded player. Each approach must get at least five supported ticks. The macOS run counted 60 on wood_pallet001a, 25 on wood_crate001a and 9 on boat001b. A separate deep-water section sinks from eye (610, 90, −178), leaves the bottom at feet Z −256, moves under an obstruction and sinks again on release.

Muted 1280×800 release, d1_canals_01. Fly at (650, 0, −50) from tick 1, then place the walking player at each eye with pitch zero. Hold Forward from the start for the indicated ticks and hold Jump on relative ticks 55–109. Read at relative tick 145.

| Start tick | Eye | Yaw | Forward ticks | Original feet Z | Updated feet Z |
| ---: | --- | ---: | ---: | ---: | ---: |
| 110 | 870, −272, −85 | 180 | 100 | −75 airborne | −89 grounded |
| 260 | 608, −436, −85 | 0 | 125 | −149 submerged | −58 grounded |
| 410 | 655, 200, −85 | 0 | 100 | −84 grounded | −67 grounded |
| 560 | 608, −436, −80 | 180 | 0 | −150 ungrounded | −150 grounded |

The fourth placement holds Jump on relative ticks 55–104. None of 61 updated samples reported a stuck player. The original boat approach already landed. These are controlled approaches, not a guarantee for arbitrary approach angles or prolonged riding. Initial placements at (440, −864, −85) and (788, −700, −178) started inside solids and were rejected. Unit tests cover a submerged step, a wall overlap and blocked headroom.

A separate script placed the eye at (608, −436, −80) on tick 110 with pitch −75°. Feet settled at Z −150. Holding Forward and Jump from tick 155 yielded vertical speed 95 and feet Z −128 by tick 170. Unit tests check the downward-input stroke in both water and slime.

## Water and moving depth (2026-12-13)

On macOS run `cargo test --locked -q -p hl2-bevy -p hl2-simulation -p modkit-core -p source-assets --lib -- env_lightglow env_sun sprite_modes sun_depth surface_index studio_decals proxy_area water_jump water_volume underwater_fog drowning breather --include-ignored` with the installed game. All 28 passed. The synthetic mesh test translates a weighted triangle out of the ray. The mask test combines scrolling, frame changes and backface rejection. Also run `cargo test --locked -q -p source-assets -p modkit-core -p hl2-bevy -p hl2-simulation` for boundary cues, stroke timing and ordinary regressions. The four crates passed 1,727 tests with 159 ignored. Formatting and strict all-target Clippy passed.

Muted release checks used 1280×800 with a tick 1 eye placement and tick 115 capture. In d1_canals_03 at (−946, −800, −1176), yaw 0°, pitch 0°, the far grate fades into brown fog while the close floor stays visible. Without flight or a suit, a separate 1,600 tick script recorded ten damage per hit, 100 drowning damage and zero health. The first air deadline was 7.015 seconds. At (−768, 2961, −580), pitch 89°, one glow was visible through the grate. Station 02 at yaw −15°, pitch 25° recorded 7/16 samples blocked at (−3100, −2500, 100) and 16/16 miniature samples blocked at (−1175, −900, 100). The miniature diagnostic viewpoint shows disconnected scenery and is unsuitable for judging normal play.

The initial architecture check flagged oversized movement, presentation and install functions. Shared hull bounds and smaller helpers resolved these. Initial compile checks caught a private scene type and a missing fog test field. Windows, native visual matching, audible transitions, live moving actor crossings, powered swimming in a packaged campaign and held-object ledge exclusion were **not tested**.

## Sun mesh visibility and light glow response (2026-12-13)

Use the macOS release with `--map d1_trainstation_02 --no-setup --no-hud --background --mute --width 1280 --height 800 --uncapped --profile`. Fly at tick 1 with yaw −15° and pitch 25°. End at tick 115. All scripts finished. Counts refer to 16 samples per layer.

| Eye | Expected report and interpretation |
| --- | --- |
| −2133.5334 −2874.5076 769.28046 | A non-solid rooftop antenna blocks 4 samples. Visibility 0.75 → 0.50 from 205683a0. An initial eye at −2233 −2860 727 missed the antenna. |
| −3100 −2500 100 | Tree foliage blocks 7. Visibility 1 → 0.5625. The installed test also checks a transparent leaf texel at y = −2575. |
| −2473 −1256 218 | Solid pole blocks all 16, zero sun quads. |
| −1175 −900 100 | World blockers 0, miniature blockers 16. The old path credited all 16 to collisions. Outside the playable plaza, diagnostic only. |
| −3100 −2850 550 | Neither sky flag is set. Rejected the first implementation which drew two sun quads in this diagnostic view. The final package submits zero. |

For `d1_canals_03` use eye (−768, 2961, −580), yaw 0°, pitch 89°. The first light glow reaches visibility 1 and its entity sets HDR scale 0.5. Unit tests check a 2.5 multiplier and partial fade between ticks. Native brightness **not tested**.

```sh
cargo test --locked -q -p hl2-bevy -p hl2-simulation -p modkit-core --lib -- env_lightglow env_sun sprite_modes sun_depth surface_index studio_decals proxy_area --include-ignored
cargo test --locked -q -p modkit-core -p hl2-bevy -p hl2-simulation
cargo clippy --locked -q -p modkit-core -p hl2-bevy -p hl2-simulation --all-targets -- -D warnings
cargo fmt --all --check
python3 scripts/checks/architecture.py
NO_BUILD=1 ONLY='coverage glass movement use-deny flashlight_shadows' python3 -u scripts/checks/replays.py
```

Expected 22 focused passes including the installed checks, 1,562 regular tests, clean lint, formatting and architecture checks, and five passing replays.

## Sun obstruction and linear HDR (2026-12-13)

Release `d1_trainstation_02`, macOS Metal, 1280×800, `--background --no-setup --mute --no-hud --uncapped --profile`. Fly with yaw −15°, pitch 25°. Start at the plaza eye (−2900, −2050, 660) at tick 1 and move to the listed eye at tick 65. Inspect the report at tick 95. All movement scripts finished.

| Eye | Blocked sight samples after sky test | Visibility | Sun quads |
| --- | ---: | ---: | ---: |
| −2473 −1256 218 | 16 | 0 | 0 |
| −2473 −1250 218 | 10 | 0.375 | 2 |
| −2473 −1226 218 | 4 | 0.75 | 2 |
| −4304 −224 1 | 0 (roof rejects sky) | 0 | 0 |

The crossarm still partly covers the third eye. At −2473 −1292 218 all 16 are clear. From there move behind the pole at tick 65, then back at tick 97. Separate captures ending at ticks 67 and 99 reported 0.271 and 0.764 respectively. These intermediate values depend on render timing. Check the direction of the change, with the exact 0.0625 s ramp covered by the unit test.

The installed sun uses `sprites/light_glow02_add_noz` (UnlitGeneric), with scale 0.7 on Station 02 and 0.5 on Coast 01. Source SDK `materialsystem/stdshaders/vertexlitgeneric_dx9_helper.cpp` uses a linear scale for this material family. Tests cover zero through 3.5 including a shared non-sun material. Native radiometric comparison **not tested**.

```sh
cargo test --locked -q -p hl2-bevy -p hl2-simulation -p modkit-core --lib -- env_sun env_lightglow sprite_modes lighting proxy_area sun_sight --include-ignored
cargo test --locked -q -p modkit-core -p hl2-bevy -p hl2-simulation
cargo clippy --locked -q -p modkit-core -p hl2-bevy -p hl2-simulation --all-targets -- -D warnings
cargo fmt --all --check
python3 scripts/checks/architecture.py
NO_BUILD=1 ONLY='coverage glass movement use-deny flashlight_shadows' python3 -u scripts/checks/replays.py
```

Expect 45 focused passes including installed checks, 1,559 regular passes, clean lint and formatting checks and five packaged passes.

## Sun, sprite axes and terrain overlays (2026-12-13)

Use a muted macOS release with `--no-setup --no-hud --background --width 1280 --height 800 --uncapped --profile`. Fly at tick 1. Coordinates are eye position, yaw and pitch.

| Map | Eye | Angles | Expected |
| --- | --- | --- | --- |
| d1_trainstation_02 | -2900 -2050 660 | -15 25 | Disc and glare submitted against bright clouds at tick 125 |
| d1_trainstation_02 | -4304 -224 1 | -15 25 | Roof blocks both layers |
| d2_coast_01 | -7440 520 1185 | 0 -40 | Dirt tracks follow the slope at tick 130. The merged baseline shows bare dirt. |

Run the focused checks with installed content. The first three commands passed 39, 1 and 12 tests respectively. The last two suites exercise the merged telemetry and trace helpers (19 and 23 passed).

```sh
cargo test --locked -q -p hl2-bevy -p hl2-simulation -p modkit-core --lib -- env_sun env_sprite env_lightglow owned_map_sprites lighting --include-ignored
cargo test --locked -q -p hl2-bevy --lib owned_sprite_orientations -- --ignored
cargo test --locked -q -p source-assets --lib -- overlay displacement --include-ignored
python3 -m unittest discover -s scripts/checks -p 'test_bench*.py'
python3 -m unittest discover -s scripts/checks -p 'test_hl2_performance_trace.py'
```

The synthetic slope checks projected height and baked UV separately. Installed Coast 01 checks valid atlas pages, finite UVs and over 32 units of height variation in the track geometry. Bright clouds limit visual assessment of glare intensity. Native comparisons and Windows **not tested**.

## Dust, loudspeakers, glow proxies and terrain (2026-12-13)

Use the installed game on macOS and a release package at 1280×800 with `--mute --background --no-setup --uncapped --profile`. Fly to each eye at tick 1. Angles below give yaw then pitch in degrees.

| Map | Eye and angles | Check |
| --- | --- | --- |
| d3_c17_08 | -1150 -1580 20, 0 0 | At tick 245 the effects report counts visible dust quads. |
| d2_prison_08 | 1064 520 1048, 90 0 | Run `ent_fire teleport_assault_door_L_smoke TurnOn` with cheats at tick 1. Check the cloud at tick 245. |
| d1_trainstation_02 | -3753 -2290 469, -90 0 | Run `ent_fire lcs_tv_breencast Start` with cheats. At tick 275 check two speaker plays under preset 50 and three distances for the same speech wave. |
| d1_trainstation_05 | -6350 -1606 50, 180 -5 | Inspect the suit sprite at tick 150. Unit tests cover the partial edge fractions. |
| ep2_outland_06 | 2112 2982 -191, 90 -46 | Use `--no-hud` and `sv_cheats 1; impulse 101; impulse 100`. Inspect the sand and seaweed transition at tick 135. |

Run `cargo test --locked -p hl2-bevy -p hl2-simulation --lib -- --include-ignored owned_terrain_normal_pairs owned_outland_terrain owned_canal_displacement owned_speaker_chains`. Expect active texture pairs to resolve, the Canal and Outland map workers to load both bumps, preset 50 to pass through, 56 to filter and 57 to include delay.

## Message and Use sounds (2026-12-12)

On macOS, `cargo test --locked -p hl2-simulation -p hl2-bevy` passed 1,054 and 379 tests. `cargo test --locked -p hl2-bevy message_wave_is_prepared -- --ignored` verified an installed wave in a synthetic env_message plan. Simulation tests cover default volume, attenuation levels 50/66/75/0, once removal, output delivery, held Use and death.

After a release build, `NO_BUILD=1 ONLY='coverage use-deny use-carry glass crossbow door-swing door-inputs player-hurt pistol-level movement' python3 scripts/checks/replays.py` passed all ten checks. At Station 04 spawn looking up, the cumulative denial counts at ticks 10, 22, 32 and 46 were 0, 1, 1, 2. The carry and door-swing controls requested no denial. Muted runs verify requests and loading. Listening, multiplayer and Windows are **not tested**.

## Glass edges and falling panes (2026-12-12)

Use the four camera setups below. In Canals, substitute `give weapon_crossbow` for the .357, then fire at tick 100. At tick 125 the muted report recorded BoltFly, Glass.Break, two Breakable.MatGlass requests and BoltHitWorld. The window lost 2/70 panes. The .357 control lost 3/70. Ravenholm showed jagged remnants along the cleared attic frame. City 17 lost 150 panes across 15 windows.

On macOS `cargo test --locked -p hl2-simulation breakable_surf -- --include-ignored` passed 18 checks. `cargo test --locked -p hl2-simulation bolt_opens_glass` checked continuation with a simulated collider refresh. `cargo test --locked -p hl2-bevy glass_edges -- --include-ignored` verified all twelve installed alpha masks. Floor impact is a synthetic sweep test. Audible sound and Windows are **not tested**.

## Progressive glass (2026-12-12)

On macOS, `cargo test --locked -p hl2-simulation` passed 1,050 tests with 47 ignored. `cargo test --locked -p hl2-simulation breakable_surf -- --include-ignored` passed 16 including grid checks on 32 installed windows. Strict Clippy passed for hl2-simulation and hl2-bevy with all targets. After a release build, `NO_BUILD=1 ONLY='glass coverage crossbow player-hurt pistol-level' python3 scripts/checks/replays.py` passed all five checks. The first glass run failed on missing preload of glass_cup_break1/2. The fix prepares both damage and Break sounds at load.

Muted 1280×800 captures used fixed flying eyes, pitch 0, notarget, an action at tick 100 and a final label at tick 125. Shatter values are normalized centre (0.5, 0.5) and radius.

| Map | Eye and yaw | Action | Result |
|---|---|---|---|
| d1_trainstation_04 | −3584 −3820 670, −90° | scanner_window Shatter 14 | 4/32 panes gone, intact control 0 |
| d1_canals_01 | 327 −2641 447, 0° | .357 shot | 3/70 gone |
| d1_town_01a | −2 −316 −3210, 180° | attic_window Shatter 12 | 10/10 gone |
| d3_c17_10a | −2496 6688 580, 0° | firstmortar1_window_glass Shatter 1000 | 15 of 21 windows cracked |

The City 17 control and changed build both reported unrelated Alyx shotgun and vehicle sound errors. No glass cue errors remained. Player walk-through and grenade damage were covered only by simulation touch and blast tests. Crossbow replay checks existing behavior only. Audible playback, native visual comparison, Windows and ordinary campaign play are **not tested**.

Pending UI, input, timing, plugin, tooling, and Rust/Bevy inspection items are tracked in [qa-backlog.md](qa-backlog.md).

## Replay positions in bounds (2026-11-28)

Replay fixtures place the player (a step's `eye`, a `setpos` command) where the test needs it, and those positions must be playable: the eye inside the sealed map (BSP cluster ≥ 0), the 32×32×72 player hull clear of brushes and displacements (within 1 unit), and ground within 64 units below a walking player. A flying camera keeps its 1-unit near-plane box clear. `scripts/checks/replay_coords.py` checks this outside the game. It reads each map with the game's own `source-assets` BSP and visibility code, through the owned-install test `crates/source-assets/tests/replay_coords.rs`; no game code changed. Positions already judged are listed in `scripts/checks/replay-coords.json`, so the maps are read only for new or changed coordinates. Without coordinate changes the check needs no installation (CI). `RECHECK=1` judges every position again. A failure prints the nearest valid standing eye when one is within 64 units. Placements that leave the playable space on purpose go into its `OUT_OF_BOUNDS` with the reason. For now that is the fatal falls in `bevy-player-death` and `bevy-flashlight-availability`, the bench drop in `bevy-movement` and the drop onto an NPC in `bevy-player-on-npc-hull`. Fixtures run by UI checks need their start map in `UI_MAPS`, and trigger-driven level changes need an entry in `MAP_CHANGES`. Static props are not judged.

The first full run flagged 15 fixtures (125 positions). They were moved by the smallest amount that clears the geometry while keeping each fixture's intent:

- The gravity-gun and use fixtures stood 16 units inside a wall at (-3490, -2110). They moved to -3506 and were re-aimed at the same prop: `use-carry` yaw 247 / pitch -43, `physcannon-props` and `physcannon-npc-impact` yaw 245 / pitch -37.
- `crate-on-box-stack` now watches the stack from the north (-3356, -2520, yaw 270) instead of from inside the wall.
- The campaign's station 01 exit is now (-3104, -130, 1), still inside its changelevel trigger.
- The others were small lifts or slides out of floors and walls, or flying cameras moved from outside the map to the nearest open space: `spawn_at`, `debug_objectives` and its smoke plan's marker, `activity-idle`, `crate-drop-rest`, `studio-decal-bugbait-cop`, `trace-bleed-cop-wall`, `player-hurt`.

Before the move, players inside walls stayed stuck there (`grounded: false`). The affected fixtures with expected reports now record standing players. Their other outcomes are unchanged, apart from the first-tick aim ray of the two gravity-gun pickups, which still grab entity 700. The affected replays passed: 14 checks, 0 failed.

## Runtime collider registration and synchronized wakes (2026-11-25)

Use the everyday release package with `advanced-options,debug-tools`.
`cargo test --release --locked -p hl2-simulation physics::tests::` checks
new runtime pickup pieces and NPC studio-slot reuse before and after query
publication. Run `NO_BUILD=1 ONLY='spawn_at supply_physics campaign
physcannon-props pallet-on-npc-hull coverage' python3 scripts/checks/replays.py`
for positioned spawns, carry and collection, contacts, and map lifecycle.

For the O45 sweep, obtain the O44 reference first with
`python3 scripts/checks/prop_scaling.py --rounds 1 --out artifacts/o45/reference`.
Then run `python3 scripts/checks/prop_scaling.py --wake-reference
artifacts/o45/reference --out artifacts/o45/run`. For an A/B comparison,
use the same reference for both builds and alternate the two packages with
`--package` and `--case` across the seven populations. A run verifies body
count, identity, wake height and rest, and reports contacts and phase timings.
See [O45 results](performance.md#o45--publish-runtime-collider-handles-on-insertion-2026-11-25).

## Station 02 placed spawns and workload locality (2026-11-25)

Build the packaged release with `advanced-options,debug-tools` enabled. Run
`NO_BUILD=1 ONLY='spawn_at supply_physics coverage' python3 scripts/checks/replays.py`.
The `spawn_at` replay checks cheats, exact spawn positions for a rebel, a battery and
a physics crate, NPC equipment and both loose rigid bodies. The helper tests run with
`python3 -m unittest discover -s scripts/checks -p test_sector_locality.py`.

Run `python3 scripts/checks/sector_locality.py --out artifacts/sector-locality/run`
for two rounds of all four cases. Each run verifies all coordinates and records the
same six observation windows. Add `--require-local` to check that each isolated
crowd makes fewer decisions per actor-second in the room window than when visited.
The fight fixture also verifies engagements in all three sectors. Body rest is
recorded separately. Use `--package` for an alternate packaged repository root.
The `hl2-simulation` runtime tests exercise idle cadence, promotion on approach
and damage, authored PVS sleep and wake, auto-PVS after first sight, wake radius,
and the `Wake` input.
See [O47 measurements](performance.md#o47--separated-workloads-in-station-02-2026-11-25).

## GPU shadow silhouette experiment (2026-11-15)

Run the adapter test with
`cargo test --locked -p hl2-bevy --lib gpu_shadow_atlas_matches_cpu_on_motion_alpha_and_cell_reuse -- --ignored --nocapture`.
It reads back a real R8 attachment after four partial updates. It compares opaque and
texture-alpha triangles in both windings, negative and repeating UVs, changed positions,
and byte-exact preservation of the neighbouring cell. For the active cell the test allows
one R8 rounding step in the interior. A larger difference must lie within 1/128 texel of
the triangle outline. It also reports what sixteen overlapping sub-LSB alpha layers produce.

The packaged camera fixture is `test-inputs/performance-research/shadow-plaza.json`.
Use `--background --no-setup --mute --map d1_trainstation_02 --width 1280 --height 720
--tonemap-scale 1.0 --frames 2400` with `--movement-script`, `--capture` and `--report`.
Compare High shadows from the CPU path (`HL2RS_GPU_SILHOUETTES=0`) and the default GPU path, a second CPU High
capture and a CPU Low (blob) control. Repeat with the actor's Y changed from -2180 to -2132.
Require a paused, completed script at tick 440 and GPU cell submissions in the candidate.
See [the performance research report](performance-research.md#gpu-shadow-silhouettes-on-station02)
for the pixel counts and paired timings. Fixed camera and scripted gameplay on Metal were tested.
Windows rendering, other graphics backends and an ordinary campaign playthrough are **not tested**.
Workspace tests, strict Clippy, formatting, architecture, repository isolation, all plugin
selections and the Windows cross-target strict Clippy check passed.
With the GPU path enabled, all 107 shared packaged checks passed on macOS in 1,436 seconds,
including flashlight shadows, the viewmodel and the campaign gameplay fixtures. Reproduce
with `NO_BUILD=1 JOBS=2 python3 scripts/checks/replays.py` (GPU silhouettes are the default) after
building the package. The final build resolves the same embedded shader relative to the
crate root. Its machine instructions and shader bytes match the timed and replayed package.
Of the Mach-O sections only the constant data differed, at three source line numbers.

## Exact brush candidate rejection (2026-11-11)

`cargo test --locked -p modkit-core brush_set` passes six synthetic exactness tests.
`cargo test --locked -p source-assets owned_campaign_brush_set_matches_ordered_full_scan -- --ignored --nocapture`
passes 18,000 installed-map comparisons across station02, canals01 and coast01. Fraction and
normal compare by floating-point bits; both solid flags compare exactly. See
[performance-research.md](performance-research.md) for candidate counts and fallback coverage.
The owned-file test belongs to the asset crate, keeping core independent of file-system access.

Full validation passes on both the fresh upstream merge and the candidate: architecture,
55 Python helper tests, all four plugin selections, workspace tests, strict Clippy, formatting
and repository isolation. Candidate Windows cross-target strict Clippy passes. Windows runtime
and matched native performance are **not tested**. Packaged benchmark and replay results follow
in the performance report.

## Effect geometry/glow implementation validation (2026-11-11)

Four effect-pool tests verify exact positions/UV/color/index/normal/UV1 output, storage reuse,
invalid-storage fallback, material-handle remapping and pool bounds/layers/show-hide behavior.
Three glow tests compare ordered current attachment output with the old first-model lookup,
including duplicates, missing records/rigs/attachments, scaled animated poses and hidden/killed/
corpse/stunned/AI-disabled cases. The 24-case isolated glow timing asserts equivalent output;
small-case overhead remains reported. `scripts/checks/validate.sh` passes architecture, existing
Python checks, plugin combinations, crate tests, strict Clippy and fmt.
`scripts/checks/check_windows.sh` passes cross-target strict Clippy; Windows runtime is not tested.

All 30 paired packaged launches finish host 600 with intended workloads and no GPU/texture/sprite/
model/pose/missing-particle/capacity errors. All 15 paired full inventory/AI/projectile digests and
reduced outcomes match. Quiet/frozen/active/crowd/retina cases check actual frames and completed
scripts. All 6 original particle replays pass assertions, as do 3 baseline-repeat controls and 6
fixed-exposure controls. Ordinary HDR images are not byte-stable (including same-baseline
repeats) and report different exposure; failures are retained. Fixed `--tonemap-scale 1.0`
with 400 host-tick prewarm yields identical fire/smoke images; ball differs 61 pixels / max 1 RGB in
[1257,841,1286,854]. Exact ball pixel parity and full-campaign/all-camera equivalence remain
unproven; no tolerance/extra flags promote the failure. Original timing settings are unchanged.

The source-only measurement driver and 11 authored tests cover workload rejection, actual internal
resolution, weighted complete windows, config restoration/path confinement, config symlink
rejection and full paired gameplay-state mismatch. Fixture whitelist admits only five JSON
sources. Root-level final helper/document checks are recorded with the checkpoint; runtime
binaries/assets and generated reports remain ignored, not distributed.

Separate current-only 1800-tick diagnostic runs finish (crowd 30 Combat, frozen 142 sprites); built-in
sampled stacks and conservation parser are attribution evidence, not a throughput comparison.
An overlapping keyword union is not a frame budget; waits/unresolved states are explicit.
No new third-party patch or runtime prerequisite is introduced. Rejected initial authored test
setups, invalid-Low config, empty-grenade pilot and failed NPC placement are retained in
`artifacts/performance-implementation-2026-11-11/rejections.md` and original logs.

Methods/source/package identity/trials/tails/visual limits and reproduction:
[performance-research.md](performance-research.md). Candidate release SHA256
51002f989e04e2f8d72dc96bfa0fc55d1ce1c38ce17b7f776b7939f310cd07ab; a22f6a0 plus pinned runtime
source edits, not an unchanged a22f6a0 build. No end-to-end FPS gain is established.

## Offline protocol and final frozen inventory checks (2026-11-06 MM–MO)

MM: 24 authored cases, 54 malformed-record rejections. MN: independent six-phase/24-read geometry, twelve extra rejections, four retained changed-endpoint diagnostics and three additional positive authored examples; complete original suite replays read-only. Actual ReadProcessMemory, debug events, loaded code and hardware-context integration are not tested by this protocol. MM seals 4 files/5 bindings; MN 3/6.

MO authenticates twenty selected frozen roots: 416 local entries, 792 external binding occurrences, 692 unique files and 84,472,952 bytes. All inventories, sizes and hashes match. It checks both native captures' debugger/child exit and closure fields without executing producers or capture verifiers. MC's aggregate correction, ME/MD comparison-only JSON adapters, MI's rejected armed-exit assumption and prior no-spawn deferrals remain explicit. Documentation-only publication uses an isolated index, exact five-document allowlist, whitespace/whitelist checks and remote-ref verification; no gameplay rebuild is required. No Rust parity or ordinary campaign completion is claimed.

## Conditional getter replay and handoff contract checks (2026-11-06 MJ–MK)

Windows x86 fixture: one process exits 0 in 0.078 seconds; two calls, 50 output words, eight raw FP images. Eleven expected native words reproduce; zero count preserves all 25 sentinel words. Both seeds and immediate original-state restorations match 235 meaningful bytes, all eight XMM registers remain unchanged, and the positive post-state matches both extracted native post-store and caller-resume states. Thirty-two corruptions reject. Sealed carrier/input dependencies and source/executable pins agree before/after. No retail target rerun. The first strict build rejects implicit alignment padding; its source/log remain retained and explicit padding passes the strict build before execution.

MK independently binds caller122/constructor80 with 202 byte-corruption controls and two HIGHLOW relocation fields. Three rebase examples remain conditional static evidence. A missing optional Python disassembler causes a preparation-only failure; the accepted route uses the already installed disassembler without installing dependencies. No current native observation spans getter return through context construction; other platforms, no-intervening-writes, named actor, rendered pose, ordinary campaign completion and Rust parity are not tested.

## Guarded native getter capture and independent review (2026-11-06 MG–MI)

Windows 11: debugger and owned native process both exit 0 in 30.625 seconds. Fresh prelaunch admission precedes immediate clear guards. One selected activation yields 38 raw stops, 289 reads and 151 context triples over 46 thread lifetimes and two same-base module generations. Eleven raw word pairs match with twelve signed count returns of 11; final sampled 24-word prefix/tail endpoints agree. No new ownership is acquired after selection. Fifty-four idle retirements restore saved state; four armed thread exits end ownership without a restoration claim. Seven refusals preserve unchanged raw 716-byte context pairs.

Primary verification, visual receipt and seals pass. Independent MI decoders agree and 47 additional copied corruptions reject; no target is rerun by review. Source/settings/cursor snapshots remain unchanged. The title-card image supplies context only; retained Fontconfig stderr is not hidden. Other platforms, enabled-comparator/TF conflicts, arbitrary active-call unload, numeric TID reuse, unstable native counts, downstream pose consumer, ordinary campaign completion and Rust parity are not tested.

## Single-capture and cleanup checks (2026-11-06 ME–MF)

Normal/controls/budget traces total178raw stops,2427actual reads and214context triples. Exactly three selected histories retain46sampled stores and49signed returns; selector/filter snapshots are not substituted for returned EAX. All60worker records preserve the1500final output words and240raw FP images from the untraced baseline. No new debug ownership is acquired after selection; all later-generation entries remain unarmed. One actual dormant-state control declines unchanged.

ME36copied corruptions and MF21independent selected-context controls reject. MFstrictly replays the complete ME/MD suites through a comparison-only JSON normalization adapter; unchanged original entrypoints fail that representation comparison and remain preserved. No C target producer is rerun. Windows11 tested; other platforms, unstable selector inputs, enabled-comparator/TF conflicts, numeric TID reuse, active-call unload and native getter history not tested.

## Getter carrier and multithread lifecycle validation (2026-11-06 MA–MD)

MA: exact106retail bytes,106single-byte controls, full authored text layout, RX/R/RW-NX/discardable section permissions, one data HIGHLOW and zero final compiler/linker warnings. Build failures and rejected audit drafts are preserved; no failed carrier build was executed. MB: one untraced20worker/two-generation host exits0,500output words checked and all20original FP states restored.

MC: two successful traced hosts,940stops/12462actual reads/988full context triples. Normal20activations/142stores/156signed returns and controls18activations/120stores/132returns. All160raw512-byte FP images match baseline; all40traced workers preserve their own originals. Terminal cases distinguish completed, alternate, budget, unsafe-target and idle-module retirement. Actual dormantDR2state remains unchanged on two refused lifetimes.96copied corruptions reject; reserved bit1 normalization remains a coherent diagnostic. Recorder files stay below16MiB without truncation.

MD independently binds every active exception and context to creation/module intervals, saved ownership and exact code targets;32extra controls reject. Same numerical base does not substitute for generation. Original aggregate916is explicitly superseded by940, with no producer rerun. Windows11 x64 debugger/x86 host tested; other platforms, dynamic-count races, numeric TID reuse, enabled-comparator/TF conflicts, active-call unload and retail history not tested.

## Current model metadata comparison (2026-11-06 LZ)

The admitted KI protocol rereads the four exact owned VPK regions in place and retains its22structural controls/19coherent diagnostics. LZ consumes frozen LW header/VM/object/list indices only after full native verification and five seal checks.39available groups yield39unique bounded matches, zero ambiguous/unmatched records;89unavailable groups stay unavailable. Pair/remap topology matches32/32; root44/loaded48 is explicit, not conversion execution or full-file identity. Nine current-object/root correlation controls reject. No native producer rerun, Rust build or ordinary campaign test.

## Combined native capture validation (2026-11-06 LW–LY)

LX verifies200prelaunch source bindings/38private origins and independently executes the actual combined verifier joins on49normal authored stops:980type/990list/196count reads. Four foreign/unknown phase controls reject; the native OI gate additionally refuses the fixture injection stream. That adapter does not replace native module or cleanup proof.

Fresh guards21:07:52.471189UTC and21:07:53.157638UTC clear. Native debugger5108/process31388 exit0 with32stable stops,43.078seconds, unchanged selected settings/source pins and unconfined cursor.43terminal members partition into1self-disarm/10exits/32generation retirements;56retirement contexts. All32FPimages retain CW027f/SW4037/MXCSR1fbf/empty tag.70source code/stack reads and both loaded module generations pass.15,659selected default words match; no complete pose claim.

Independent LY replay authenticates the complete native seal and rederives32row/object/type relations;154corruptions reject. Header outcomes remain32root successes/seven group1successes/89unavailable,1220reads/88descriptor associations. Screenshot1280x720 shows the title card only; startup Fontconfig error retained. Windows11 tested; other platforms, ordinary campaign, actor lifetime/history and Rust parity not tested. No producer rerun was used to repair verification.

## Independent stopped-type replay (2026-11-06 LQ)

The separate raw interpreter does not call the type parser/join under review. It validates the exact private retail PE, eleven HIGHLOW sites, forward/reverse request order and payloads, active TI phases, stopped20-field identity, loaded generation/extent, dependency refusal and promoted output words. It composes with the unchanged enclosing full module/FP/lifecycle verifier. Caps1/12/36 and controls36 total85stops/1520reads;84extra corruptions reject. All frozen LP/LM/LN local inventories and external bindings authenticate.

Original LP verify, closure and seal checks pass. Review launched no process and modified no producer. Windows11 tested; other platforms not tested. A rejected PC ordinal draft is retained. Conditional outcome9 admission does not prove a complete coherent raw OI/nested capture; current retail RTTI, named actor/lifetime/history, final/rendered pose, campaign completion and Rust parity remain unobserved.

## Authored type observer validation (2026-11-06 LP)

Normalcaps1/12/36 and separate OIcontrols36 exit0:85stops/1520typeRPM. Status partition70type matches/6intentional stable-prefix contracts/9object dependencies; all dependencies have zero reads and zero promoted type words. Normal49stops supply980reads, controls36 supply540. Type and list outcomes remain independently classified. Existing caller-FP, cap/drain/retirement, complete module/code/file, output/count/VM/header and list checks all pass. Fixture prefixes and metadata are authored; seeded identity bytes are never executed. Other platforms and retail loaded type/actor identity not tested. Independent review and final integrity receipts are recorded separately; no producer is rerun to repair offline controls.

## Authored stopped-list and known-type validation (2026-11-06 LG–LN)

LG normal partial1/partial12/full36 and separate OIcontrols36 all exit0.85stops/1540LIreads; nine OI refusals correctly skip all list reads. Original lifecycle/cap/drain/retirement, loaded module/file/code, current output/count/VM/header and caller-FP checks pass.72new LI corruptions reject. LK independently agrees with all raw phases/identities/requests/results, adds22controls and demonstrates full module-proof rejection of a nongeometry header change that the size-only helper accepts. PE section flags are RW/nonexecuting; actual hardware page protection was not separately queried.

LM strict MSVC /W4 /WX build and sole x86 host36044 pass209cases/2458actualRPM:21stable,6range,162API,10changed,10contract.20real fault stages and two exact-boundary unmapped requests;160callback API controls (140refused/20BOOL2),10reverse mutations and40copied corruptions. Original final image-extent control fails as documented; separate correction admits the valid extent diagnostic and rejects below-minimum extent without source/capture edits or producer rerun. LN's independent PE-based interpreter agrees all209cases and rejects31extra controls. Windows tested; other platforms not tested. No retail capture, gameplay build/replay, campaign completion or Rust parity test.

## Passive list reader validation (2026-11-06 LA–LE)

Windows authored x86 self-process host36684 exits0 after237cases/3180actual ReadProcessMemory calls. Strict MSVC /W4 /WX build passes. Status distribution:31nonnull serial matches,4range,177transport,11changed,10contract,1sentinel,2serial mismatches and1equal-serial null.22stage-specific PAGE_NOACCESS faults plus the exact32bit-end unmapped request are actual OS reads.176callback API controls perform RPM first, then inject reported BOOL/count/error fields;154refuse and22BOOL2cases succeed.11reverse mutations change fixture memory.45copied journal/metadata corruptions reject, including coherent case-block relocation with repaired global ordinals. All launch pins remain unchanged; owned fixture closed; no game/cursor control. Other platforms not tested.

LA independently checks17exact windows/334bytes,334one-byte controls,26HIGHLOW sites,40authored endpoints,12288address trials and3range refusals. Authored arithmetic is not native execution or loader validation. LC is a pre-spawn ownership deferral, independently reviewed by LB/LD, not a failed retail read. Frozen LC has no capture/cleanup/success artifacts. No gameplay build/test/replay was run for this research documentation.

## Retail capture deferral and exact handle-consumer boundary (2026-11-06 KS–KW)

The separately reviewed normal-build retail producer is deferred before spawn. At 13:49:30 UTC its fresh guard found a preexisting hl2-bevy process and refused before settings snapshots, launch pins, command construction or debugger/game spawn. Cursor was unconfined. All 180 prelaunch source bindings remain unchanged; independent KU control-flow and absent-artifact checks confirm zero actual native attempts and no retail object-word observation. The existing game and cursor received no control. This root is frozen; another capture requires a new root and fresh guard.

Offline KW binds the selected CClientEntityList consumer to 51 exact retail instruction bytes and static interface/locator evidence. It rejects raw handle ffffffff, uses entry mask fff and unsigned serial shift 12, compares the row serial, then returns the current raw row pointer or zero. The cached SDK constants instead use mask ffff and shift 16; preserve that difference. For the selected complete-list/interface displacement, row pointer and serial are at complete base+4+16*entry and base+8+16*entry. These are static relationships and authored arithmetic, not current loaded list/handle observations or lifetime proof.

Next use a fresh-root passive object-word capture only after ownership clears. Any later entity-list join first needs a byte-bound current loaded list/interface pointer, module-generation and same-stop reader admission. Sentinel, serial mismatch, null pointer and pointer disagreement remain explicit outcomes. No target lookup/cache helper may fill a missing witness. Named actor/entity lifetime, earlier getter history, loaded RTTI, composed/rendered pose, ordinary campaign completion and Rust parity remain open; first_map_finished:false.

## Stopped object-word fixture checks (2026-11-06)

Standalone KP: one authored x86 host exits0; 73 cases/281 actual RPM calls, 16 successes/four range/50 transport/three changed outcomes. Six protected-page and two unmapped faults, three reverse mutations, 42 forced API-refusal controls, six noncanonical TRUE successes and 41 corruptions pass. Strict standalone compile passes.

KQ normal debug/host pairs50088/46772,52564/60948,61592/51792 exit0 at caps1/12/36, with49 stable stops/294 object reads. Separate fixture-control pair31580/53108 exits0 at cap36, with27 stable/six actual NULL-handle API refusals/three postcallback local changes across198 reads. All85 enclosing code/path/generation/lifecycle/output/nested/count/VM/header/caller-FP checks pass. Forty-two object controls cover24 identity/outcome words, ten transport-header words, phase relocation/omission, extra/truncated data and forbidden control mode; three coherent raw diagnostics are retained. KR independently replays85 stops/492 reads with ten more corruptions and two coherent diagnostics. Source closure explicitly includes dynamically loaded and executed prefixes/code inputs. KP18/KQ403/KR7 local seal entries and respective2/65/70 binding occurrences pass.

Range refusals are standalone-only. Actual remote-page failures belong to KP; KQ's API controls intentionally substitute NULL at the Win32 call. Buffer-change controls affect only returned local bytes after successful RPM. No retail object word or Rust test/build is admitted by these authored fixtures; other platforms not tested.

## Passive metadata replay and comparison checks (2026-11-06)

Windows Python research checks pass for the new KK/KM/KN reviews, completed KI comparison and KL static contract. No Rust test, build, packaged rewrite replay or new native game capture was performed. Other platforms are not tested.

KK checks exact recorded local inventories and external binding hashes for KF/KC/KG/KH: 628 local entries and 187 binding occurrences. The single recorded junction, target, mount-point tag, same-file identity and complete captured module bytes are required; replacement resolved-path witnesses, another existing file, an outside path and corrupted module bytes reject. Original lifecycle/module/FP/count/VM/header callables replay 98 authored stops; phase relocation, root-prefix disagreement and all 31 identity/input/result field corruptions per observer reject. Original KF/KG default entrypoints still fail path equality. KH's original seal entrypoint still fails seven local/external classifications; all original 69 local entries and 112 external bindings pass the separate inventory audit.

KH's unchanged raw verifier passes 32 stopped samples, 128 header intervals and 32 independent root-prefix pairs. KI authenticates the original capture seal entries, reruns that raw verifier and compares 128 outcomes against all four owned candidates. Results: 64 available/64 unavailable groups, 64 unique matches, 320 local descriptor observations, 288 observed/64 unavailable canonical occurrences, and all 32 pair/remap topologies matching the retained candidate. KN independently reconstructs correspondence without the comparator and adds 18 controls. KI's original protocol retains its 22 structural rejections and 19 coherent diagnostic cases; unavailable data is never promoted.

KM retains its rejected expected-origin draft and verifies 119 launch pins, 111 admission binding occurrences, 11 directly pinned import paths and two distinct older imported copies with equal pinned bytes. The new report binds all actual imports; three pin corruptions reject. This is current postcapture equivalence, not complete prelaunch direct-path closure. KL binds 32 current prefixes to static relocation/locator and exact instruction evidence with ten controls. Loaded RTTI, handle/index values, named entity identity, earlier getter history, final/rendered pose, ordinary campaign and Rust parity remain untested.

## KC–KE stopped header and integrity validation (2026-11-05)

KC debugger/host pairs34580/9796,61080/15488,40908/29580 exit0 at caps1/12/36.49 stopped contexts retain84 stable groups/1828 header reads/304 bounded associations and49 caller-FP comparisons. Same20-field identity, wrapper/model/VM/group joins, code/module generations, cap partition and cleanup checks pass;33 new corruption controls plus29 inherited VM controls reject. No integrated refusal cases ran. KD independently recomputes152 cases/1555 standalone reads and rejects237 controls. KE checks312 local entries/100 external-binding occurrences/394 unique files/451115671 bytes over six roots; replay and seals pass. No native game attempt, gameplay rebuild, performance test, macOS/Linux test or Rust-parity test occurred.

## KA/KB passive header reader checks (2026-11-05)

KA:185 authenticated static bytes,38 instruction corruptions,13 owned descriptors,20 bounds refusals and nine coherent diagnostics. KB: Windows x86 self-process56000 exits0 with152 cases/1555 RPM calls,11 accepted snapshots, eight actual inaccessible paths, nine reverse mutations,80 authored API controls and36 rejected transcript corruptions. API BOOL, actual byte count and error are checked independently. Zero-count unused offsets, negative names, last-byte NUL, unsupported v44 and raw unusual names/IEEE values are covered. Initial CRT deprecation compile rejection is retained; corrected /W4 /WX build passes before the sole producer run. Read-only replay and source/external-binding seals pass. Native capture, integrated cap/FP behavior, performance, macOS/Linux and Rust parity were not tested by these roots.

## Passive group header slot fixture (2026-11-04)

The Windows x64 self-process uses x86-range authored addresses. All 17 cases and 44 real reads pass, including three actual inaccessible pages and three mutations between forward and reverse reads. The replay rejects six corrupted addresses. Native cache slot or header reads **not tested**.

## Retail VM map and peer schedule evidence (2026-11-04)

The second guarded retail run binds 896 VM reads, 128 independent count reads, 448 nested reads and 128 parent sidecar reads to 32 current initializer-return contexts. It passes the loaded module/path/two-generation and caller-window proofs. The 44 cap members partition into one self-disarm, 10 observed exits and 33 generation retirements. The 57 retirement triples pass and no drain stop occurs. Both processes exit 0 and the selected installed settings and source pins agree. The screenshot matches the earlier title card and the startup Fontconfig error remains in stderr.

Independent replay joins all 20 stopped identity fields and confirms 32 exact pair/remap comparisons against the owned candidate. It rejects 26 mutations. The peer fixture separately passes its selected thread and unarmed peer schedule with 10 corruption controls. The peer test uses a debugger-authored suspend/resume schedule and preserves each run's own FP state. Native getter history, campaign completion and Rust parity **not tested**.

## Getter and virtual-map fixtures (2026-11-04)

JE's first attempt rejected the WOW64 single-step exception variant. Its second attempt recorded the expected getter-entry address before the step-context gate rejected. The failing context was absent from that transcript. JG's different one-slot observer retains a first reserved-EFlags readback rejection. The corrected route admits 215 hardware stops and 286 reads across eight cases, with 66 count returns, 60 stores, identical authored FP images against untraced runs and 25 corruption controls. The separate JI review confirms the stopped thread and phase geometry. Native multi-thread and module-generation integration **not tested**.

JH independently passes 75 transport cases and 506 real Windows reads, including actual inaccessible reads, injected API outcomes, symmetric mutations and 24 rejection controls. JJ's integrated caps 1, 12 and 36 all exit 0. The 49 stopped identities join 811 VM reads and 196 separate count reads. There are 34 stable maps including two raw diagnostic samples, 12 no-VM skips and three bounded count refusals. All 49 caller-FP pairs pass. JK deferred before launch because a preexisting game process was present.

## Native nested and current-count evidence (2026-11-04)

One Windows retail attempt admitted 32 stopped records after fresh process and cursor checks. Both owned processes exited 0. Two module generations, exact loaded code and path, active exception and thread lifetime, cap retirement and selected settings/source pins passed. At the cap, 43 members resolve to one self-disarm, 10 observed exits and 32 generation retirements. The 57 retirement-context comparisons pass. No drain stop was needed. The current FP observations all show x87 control word `0x027f`, status `0x4037`, empty tag and MXCSR `0x1fbf` at the return site.

The count journal passed exact event-phase and independent model-prefix joins. An independent raw replay checked all 32 samples, rejected five altered records and admitted a symmetric trailing NaN diagnostic. Two preflight attempts initially failed because raw Windows line endings reached an older exact-line parser. Universal-newline input and the bounded replay now pass. The title-card screenshot supports startup context only. The native stderr contains the startup Fontconfig error. Campaign completion and Rust parity **not tested**.


## Integrated current-count observer (2026-11-03 HH)

Caps1/12/36:debugger26872/54416/29420 andhosts50100/51096/54980 exit0.49samples/196count reads/686nested reads/196parent-side reads/588model reads/49caller-FP pairs and23new controls pass. Full36 covers local1/virtual2/virtual24 routes. Same stopped identity, model-wrapper prefix, code/file/path/two-generation/cap/cleanup checks pass. Independent review finds no material issue. HH is checked separately from the frozen HF35-root inventory. Native nested/current count/getter history andRust parity **not tested**; no additional native launch orgameplay rebuild.

## Current-count reader and expanded integrity closeout (2026-11-03 HD–HF)

HD read-only audit/manifest:82bounded static candidates/18corruptions pass; actual loaded vptr/dispatch unobserved. HE process57856 exits0:35cases/92reads/32corruptions,16API controls/three actual inaccessible reads/two symmetric mutations; virtual precedence/null zero/endpoints andraw out-of-nominal diagnostics pass. HE stop/cap/FP integration is **not tested**. HF independent streaming inventory/hash/receipt check passes35roots/1735local entries/418external occurrences/1832unique files/594502952bytes plus selected refreshed-reference bindings; it reruns no producer anddoes not promote rejected captures. Documentation-only publication uses whitespace/selected-file/ignore checks; Rust/gameplay tests are **not run** for this research closeout.

## Deferred native nested run and exact pose-copy fixture (2026-11-03 HA–HC)

HA deferral/manifest checks pass:20:03:30UTC preexisting foreground game/cursor clip, no debugger/game spawn, actual attempts0. HB exact static27/64-byte functions/full module/index/body identities,16corruptions/eight loop-shape assertions andfour owned descriptor sets pass; loaded virtual count remains unknown. HC process57420 exits0:45cases withCW007f/027f/037f andnull/direct/virtual counts;498copied/942untouched words,72signaling-NaN quietings, masked exception bits/CW/MXCSR/XMM, source/code/stack/guards andimmediate235-byte original-FP restoration pass;28corruptions reject. Safe oversized counts25/32 are conditional authored controls. The initial build/prelaunch syntax failure is retained; no executable ran then. Actual native nested bytes/getter input/count/history, actor/cache/final pose/campaign/Rust parity **not tested**.

## Nested frame/context/object fixture admission (2026-11-03 GX–GZ)

GX static audit:exact33-byte caller window/no relocation intersections, authenticated prologue/probe/context constructor,32saved-frame anchors and25rejected controls. GY process32892 exits0:91cases/618reads,56forced API controls/five actual inaccessible cases/seven symmetric mutations/41transcript corruptions; raw unusual IEEE words anduninterpreted next-frame/return diagnostics remain admitted. GZ debugger54456/55492/60512 andhosts44008/54916/58460 exit0 atcaps1/12/36:49samples/686nested reads/196parent-side reads/588model reads/49caller-FP pairs/30additional controls. Selected15680words match;8330fixture unselected words preserve sentinels. Loaded code/file/path/two-generation/cap/cleanup andexplicit fixture words pass. All three manifests recheck. Authored prologue/constructor stub, private generated image andretained build warnings are distinct from full retail execution. Native nested observation andRust parity **not tested** at this checkpoint.

## Native outer-frame witness and independent checks (2026-11-03 GT–GW)

GT read-only audit passes49frozen fixture samples/six corrupted schedules. Its first import-order draft was caught by a new control and retained; corrected supplement explicitly requires the current exception event and active module generation. GU native debugger3068/host57392 exit0:32stable fixedRET samples,128sidecar reads,15659selected words/zero mismatches, exact loadedwrapper28 and full callee/file/path/two-generation/context proofs.43members resolve1self/11exits/31retirements,55retirement triples/32raw stops/no drains. Selected settings/pins/cursor/owned cleanup pass; title-card image inspected,936-byte stderr/Fontconfig error retained. GV independently rechecks exact caller/body/static CALL and32actual outer returns; two byte corruptions reject andunknown return stays unresolved. GW19corruptions/two coherent diagnostics pass with original native bytes unchanged. No new Rust build/test; actor/entity/cache/frame/full pose and campaign parity **not tested**.

## Outer caller reader and exact-wrapper fixture (2026-11-03 GR/GS)

GR independent replay:33cases/116reads/26corrupted transcripts pass, including all four read sites, false BOOL with full count/error0, actual inaccessible/partial reads, pair mutations, range/frame/argument/code/prefix rejection and coherent unknown-return/saved-EBP diagnostics. GS corrected cap1/12/36:debuggers39816/41616/50996 and authored hosts52036/30484/46168 all exit0;49samples/196sidecar reads/588model reads/49caller-FP pairs/24additional controls pass. Selected15680words match and8330fixture unselected words preserve sentinels. Full callee/module/path/two-generation and per-thread cap partitions pass; observed drain counts1/2/0 are not fixed expectations. Rejected initial debugger53060/host55024 exits53/access-violation before any RET; its pinned inputs and zero-sample journals remain. Build warnings are retained. Read-only verifier, rejection and manifest checks pass; native outer caller and Rust parity **not tested**. These are private research checks; documentation-only publication needs no gameplay rebuild.

## Final integrity and next-frame contract (2026-11-03 GM/GN)

GM `audit.py` and `seal.py verify` pass the expanded 20-root inventory plus the separately checked GN contract (combined 21 roots/1,063 local entries/239 external bindings). GN `audit.py` and `seal.py verify` pass exact wrapper bytes, 32 existing EBP/ESP anchors, three selected static call sites and four corruptions. Outer-return memory is not captured; no new native run is implied. From the checkout, focused read-only reproduction commands include:

```powershell
& python -B the private research notes
& python -B the private research notes
& python -B the private research notes
& python -B the private research notes verify
```

All should report passing within their stated evidence boundaries. No Rust test/build or gameplay rebuild is required for these documentation changes.

## Native fixed-RET poststate and independent audit (2026-11-03 GJ–GL)

GJ `verify.py`, `review_stderr.py`, `visual.py`, `seal.py verify`:debugger42560/native51156 exit0,32 stable snapshots/384 reads/15659 selected words/zero selected mismatch;43-member terminal partition/56 retirement triples/full code-file-path-generation-stack/context/source/settings/owned cleanup pass. FP samples are at RET; image is title-card context only. GK `domain.py`, `verify_controls.py`, `seal.py verify`:independent raw reconstruction,2237 nonunit selected quaternions,three unselected slots,32 empty-tag ST7 residue matches; eight corrupted-copy rejects/three preserved diagnostics,original bytes unchanged. Do not rerun create-once GK controls.py. GL `audit.py`/`seal.py verify`:canonical16 records include four missing exact procedures; zero closures. GI `audit.py`/`seal.py verify` covers its earlier16-root cutoff only (975 entries/158 bindings/1014 unique files). Use `python -B`; no Rust rebuild. Native preimages/store trace/actor/frame/full pose,campaign/AV/transfer andRust parity **not tested**.

## Fixed-site per-thread cap and reader controls (2026-11-03 GA–GG)

GA `audit.py`/`seal.py verify`:static RET frame contract/four controls. GB `verify.py`, `module_audit.py`, `seal.py verify`:full36 authored sample/432 reads/36 caller-FP pairs/nine controls; both partial caps **rejected**, global-disarm producer stopped. GC `verify.py`/`seal.py verify` uses superseding verification-identity.json:cap1/12/36 all exit0,49 samples/588 reads/20 controls; original18-control report does not supersede the corrected identity audit. GD same commands:37cases/228reads/17controls. GE same commands:foreign idle-thread retirement,705 independent FP bytes/seven controls; initial strict foreign EFLAGS assumption retained as rejected offline source. GF `rejection.py`/`seal.py verify`:preexisting processes defer launch, zero native attempts. GG `audit.py`, `schedule_model.py`, `seal.py verify`:four actual fixture replays/four caller-policy controls/311850 abstract schedule-cap cases/four protocol controls. Use `python -B`; no Rust rebuild. Actual native output/actor/frame/campaign/Rust parity **not tested** here.

## Stopped paired observer and conditional FP replay (2026-11-03 FX/FZ)

FX `verify.py`/`seal.py verify` admits only drain3c debugger47628/host46712:three deliberately held mask0 pairs/six source snapshots/48 reads/12 output reads/six caller-FP pairs/1470 untouched words/15 corruptions. Broader mixed24/cap1 reject; no selected output slots or native capture admitted, approach stopped. Rejected argument/build/handle revisions and every launch input remain archived. FZ `verify.py`/`seal.py verify` passes process28488,64 calls/64 exact235-byte observed FP seeds/31360 output words/4096 guards/8192 unchanged SSE bytes/235 immediate restored-state bytes/23 corruptions; actual native outputs **not observed**. Run through `python -B`; no Rust test/build. Native actor/frame/composed/rendered pose, campaign completion and parity **not tested**.

## Loaded direct-source admission (2026-11-03 FR–FW)

Private FR `verify.py`/`seal.py verify`:32 entries/90 reads/three stable70-bone snapshots/13 corruptions, full288-trial host. FS same commands:32 cases/135 reads, accepted1/70/256/70/70 bone counts, four source mutations/eight forced API failures/seven range endpoints/20 corruptions plus FR replay. FT `rejection.py`/`seal.py verify` passes the **rejected** native deadline/incomplete-buffer result; FT's copied success verifier/stderr checker are not passing commands. FU `verify.py`/`seal.py verify`:32 entries/full288-trial host/32 entry QPC and one cap QPC marker/90-second maximum. FV `verify.py`, `qpc_audit.py`, `review_stderr.py`, `visual.py`, `seal.py verify`:debugger39076/native43524 exit0,32 actual stable direct-source snapshots/256 reads/490 words each/14 corruptions; source/settings/owned cleanup pass. FW `analyze.py`/`seal.py verify`:all15120 loaded record bytes/490 defaults/70 parent fields match candidate, loaded root0/depth11, six corruptions and diagnostic candidate mismatch. Run through `python -B`; no gameplay rebuild. Output stores/paired returns, actor/frame/conversion/composed pose, ordinary campaign and Rust parity **not tested**.

## Candidate topology and math-context scope (2026-11-02 FQ)

FQ `analyze.py` and `seal.py verify`, through `python -B`, pass 70 candidate parent records, root 0, depth 11, 69 parent-before-child edges, two ancestry-closed selections and six corruptions; four files/two bindings. This later audit is outside FO's frozen scope. No loaded hierarchy or native run. FH's receipt explicitly records forced-fast globals, CW 639 (0x027f), initial MXCSR 8064 (0x1f80), output MXCSR 8064/8096; it is not a replay of FJ/FM's observed sticky entry state or actual dispatch globals.

## Research closeout checks (2026-11-02 FO/FP)

Read-only `python -B` commands: FO `audit.py` passes 24 roots/1,354 local entries/128 external bindings/1,421 unique files/227,175,845 bytes; FP `analyze.py` passes 490 words and seven corruptions, then FP and FO `seal.py verify` pass. FP has six files/two bindings; FO has seven files/50 bindings to the 25 research manifests/receipts. Combined research entries total 1,360 local/130 external, excluding FO itself. Original rejected drafts remain sealed. Final FO `ownership-guard.json` is a single observation at 19:27:26 UTC: no named games, cursor equals virtual desktop, no native launch or input/process/cursor control. Do not rerun frozen `guard.py`, `create`, prepare, build or run producers. No Rust/gameplay tests were run by Codex for these documentation/research-only changes.

## Actual entry/header data and owned DELTA composition (2026-11-02 FH–FN)

FH server44804/client51104 exit0:38,076 cases/533,064 words each,48 context pairs/25,384 delta-post slots/12,692 untouched,all byte/RO/relocation/source/context/stack/FP/guard/tail checks and eight controls each; exact module numerical/FP pairs/96 normalized contexts;306-file/five-binding seal. FJ debugger50888/native48844 exit0:128 actual entries/262 reads/two module generations/15 controls;50-file/11-binding seal. FL authored debugger48880/host35052 exit0:32 entries/29 stable model snapshots/three real NOACCESS failures/180 model reads/70 legacy reads,full288-trial host,ten controls;54-file/six-binding seal. FM debugger47356/native18932 exit0:32 actual entries/192 successful symmetric model reads/70 legacy reads,11 controls;53-file/15-binding seal. All actual entries show CW027f/SW4037/MXCSR1fbf and empty stacks. Native source/selected installed settings/cursor/window/owned cleanup pass; Fontconfig error/raw startup logs retained. FN one exact candidate reread gives402/408 header byte matches and70/70 flag-word matches,three controls;four-file/six-binding seal. Readonly accepted roots' `verify.py` (FN `analyze.py`), appropriate `review_stderr.py`/`visual.py`, and `seal.py verify`, via `python -B`. Rejected verifier/preparation drafts are not passing commands. No actor/frame/default-source/output pose, conversion trace, natural timing, campaign or Rust parity admitted; first_map_finished:false.

## Owned-default conditional full blend (2026-11-02 FG)

Server31740/client47592 exit0/source pins unchanged;60 cases each,23,940 prepared/reference/native words,60 RO context pairs,3,360 bone slots/2,756 untouched,all code/45 literal blocks/95 absolute+37 relative relocations/source/input/context/canary/tail/stack/FP checks and eight controls per module pass. Modules match numerical/raw FP pairs and120 normalized context records.302 selected full-weight vectors equal supplied child positions/quaternions.604 selected slots derive near-same inputs; no derived scale/acos request. Source delta flags are retained but authored sequence flags0 are used. Original mislabeled C0/TOP corruption verifier retained; corrected offline mask, no native rerun.300-file/five-binding seal. Readonly FG `admit.py`, `verify.py`, `seal.py verify` via `python -B`. No actor/gesture/virtual-map/timing/campaign/Rust parity; first_map_finished:false.

## Explicit exception and owned-domain audits (2026-11-02 FD/FE)

FD process44828 exit0/source pins unchanged;12 scenarios/84 output words/three retained exception records and OS contexts. Direct full masked stack emits first negative indefinite/status0x41/tag loss; alternate full stack preserves values/tags. Three unmasked direct cases retain untouched outputs, exceptionPC copied-body+0x140 and x87 producer+0x13d, exact FSTP/FLD anchors plus callee stack relation. OS0xc0000090 is retained for both signaling-NaN and denormal cases with distinct raw status/tag; full-stack fault is0xc0000092. Immediate restored235-byte state matches;97 raw reserved differences retained. Fifteen controls;23-file/five-binding seal. FE independently reconstructs784 effective owned words after EJ's readonly reread passes: normal/positive zero only;56/56 within-model embedded/effective vector matches, cross-model four/seven diagnostic matches, nonzero exact rational norms with none exactly unit. Eight controls;four-file/four-binding seal. Readonly FD `verify.py`, FE `analyze.py`, both `seal.py verify`, via `python -B`. Actual native actor/pose/caller FP, arbitrary exception ABI and campaign/Rust parity remain untested; first_map_finished:false.

## Generations, guarded deferral and exceptional-word copies (2026-11-02 EY–FC)

EY's generalized authored adapter passes 128 stops and expected-module mismatch rejection before arming (41 files/five bindings). EZ native debugger34184/process41680 closes after a duplicate-module guard with zero entries; source/selected installed settings unchanged and cursor unconfined afterward (25 files/11 bindings, rejected). FA debugger3988/host34296 passes two explicit load generations/128 generation2 stops/262 reads, 43 top/85 nested pairs and 11 corruptions; full 288-trial host completes (41 files/six bindings). FB at18:07:45UTC records hl2-bevy40584 and preexisting confinement; no native/debugger launch or cursor/process control (eight files/11 bindings, deferred). FC process16672 exits0: exact401-byte initializer, 1,440 calls/10,080 words/5,040 live x87 words, 288 position words quieted across 96 direct selected signaling-NaN calls and 48 direct subnormal-status calls; all outputs/control/status/stack/code/source/guards and17 corruptions pass (21 files/five bindings). Final original-FX restore is not independently captured. Readonly accepted roots' `verify.py`, rejected EZ `rejection.py`, deferred FB `rejection.py`, and all `seal.py verify`, via `python -B`; never rerun producers. No actual native entry/pose/campaign or Rust parity admitted; first_map_finished:false.

## Loaded-code, OS reread and perturbation fixtures (2026-11-02 ET–EX)

ET: 1,440 actual OS rereads/2,882 ordered raw memory reads; all 288 top caller/1,154 observer pairs agree, with explicit DR6/flag readback and ImageBase-only header relations. Seventeen new corruptions reject; 32-file/six-binding seal. Original disk-header-equality verifier retained as rejected, no native rerun. EV: 16 sequential ABBA runs, all exit0/source pins unchanged; 4,608 caller trials/11,520 stops; six timing controls reject; 239-file/four-binding seal. Ordinary whole-process min/median/max 19.4393/21.54235/83.8742 ms; debugged 206.6857/273.91955/354.5725 ms; paired median added 222.2628 ms. This includes startup/IO and is not per-call or native performance. EW: owned DLL file/path/code admission, 128 actual rereads, 43 top/85 nested contexts, 260 reads, full 288-trial host completion after disarming, 12 corruptions; 43-file/four-binding seal. EX: actual wrong-path rejection with zero stops/full host success, zero-cap rejection before launch; 23-file/five-binding seal. Readonly each root's `verify.py` and `seal.py verify`, via `python -B`; never rerun producers. No native game/DLL/Rust or campaign/parity test; first_map_finished:false.

## Independent hardware-breakpoint fixture (2026-11-02 ER/ES)

ER records an unhandled WOW64 single-step0x4000001e and zero admitted entries; its20-file/four-binding seal preserves rejection/cleanup. ES explicitly handles the SDK WOW64 statuses. Debugger40728/child40284 both exit0/source pins unchanged;1,440 stopped716-byte contexts/requested resume contexts/paired20-byte stack reads,288 top caller pairs,1,154 observer pairs,1,152 nested helper images and288 caller restorations pass. Four debug thread-creation events contain three observer-entering contexts. Twenty corruption controls and28-file/five-binding seal pass. Readonly ES `verify.py`, `seal.py verify`; ER `rejection.py`, `seal.py verify`, all via `python -B`. Remote PE bytes were not retained; resume records are requested writes, not fresh OS reads. The0.1453008s whole-process interval is not an overhead estimate. No game/DLL/Rust or retail actor/parity test; first_map_finished:false.

## Authored observer checkpoint (2026-11-02 EP/EQ)

Private `pose-observer-fixture-20261102ep`: process41204 exit0/source pins unchanged;288 caller pre/post GPR/ESP/EFLAGS and235 selected FXSAVE-byte comparisons,288 seed/entry pairs,193 retained top-entry pairs and961 nested records pass. Three distinct worker IDs/disjoint buffers,1,440 helpers/1,154 retained records/286 intentional drops,lower/upper/unused guards,footer and two closed spawned-thread handles checked. Eighteen PE/instruction and22 capture corruptions reject. Twenty-seven files/two external bindings sealed.

Original EP `verify.py` recomputes all checks but rejects its final tuple-versus-JSON-array metadata comparison. It remains unchanged/failing. `pose-observer-audit-20261102eq/audit.py` reproduces that failure and passes with only final equality normalized in memory; no native rerun. Use `python -B` with EP `admit.py`, EP `seal.py verify`, EQ `audit.py`, EQ `seal.py verify`. Do not rerun frozen producers. Compiler-forward-declaration rejection retained separately. Not tested: timing/perturbation, arbitrary exceptions/AVX/shared-context concurrency, retail patching/entry/actor/rendering/campaign or Rust parity. first_map_finished:false.

## Acos wider returns and finite caller controls (2026-10-29 EL–EN)

EO: exact client10097bd0 identity/source body/PE prefix558bec83ec14, three instructions/six bytes, continuation10097bd6, four rejected cuts/corruptions; four files/four external bindings sealed. Read-only `python -B` checks in private `pose-observer-preflight-20261029eo/{entry_admission.py,seal.py verify}`. No observer/trampoline/FP-state transparency or native capture tested; never rerun create.

EL: nine buffers/1,694 owned RX bytes/6,072 RO bytes/37 absolute/11 relative relocations per module, separated dispatch/mode inputs, three trapped errors.8,474 finite inputs cover all239 derived table1 bins and114 table2 bins; no PC trace. Processes46808/40784 each pass67,792 raw80 returns and independent integer round64/32 checks, all source/code/RO/input/pin/canary/ESP/FP/footer/cleanup checks,10 coherent admission/20 actual controls.67,792 module pairs/50,844 server context-pairs agree. Path differences:8,468 raw80/1,077 float64/max1 ULP/zero float32/8,473 FP; five comparison controls. mpmath1.3.0 reference stable at100/160 digits/eight tie-subnormal controls: scalar64 differs1,076 times,fast64 eleven, max1 ULP; both float32 paths agree with all reference words.185 files/11 external bindings sealed.

EM: same bundles/inputs, three recorded loader adaptations, explicit CW0x007f/0x027f/0x037f, zero supplied XMM context and MXCSR0x1f80. Processes21388/42972 each pass50,844 returns/independent round64+32/integrity and19 controls. Eight new admission controls plus inherited ten; exact16,948 prior53-bit records per module/all50,844 module pairs/all16,948 fast precision pairs agree. Scalar comparison to the stable reference:

| Caller precision | Float64 mismatches | Float32 mismatches | Maximum float32 distance |
| --- | ---: | ---: | ---: |
| 24 bits | 8,455 | 1,231 | 1 ULP |
| 53 bits | 1,076 | 0 | 0 ULP |
| 64 bits | 2 | 0 | 0 ULP |

Fast retains eleven float64/max1 ULP andzero float32 differences at all three precisions. Native CW restored per call and original controls at exit; five comparison controls.181 files/nine external bindings sealed. These are finite numerical observations, not formal arbitrary-input correct-rounding proofs or actual caller-state observations.

EN: exact module/hash/address/baseline/original server1046fd70/client1032aa90 bodies/two79-byte PE windows; full normalized opcode/transfer pairing. Fast Boolean predicate checks nonzero flag,MXCSR&0x7f80==0x1f80,CW&0x7f==0x7f.65,536 CW/65,536 low16-MXCSR words admit512/256 settings,131,072 admitted cross-products and65,536 active-field/65,536 flag-zero cases pass;14 code/set corruptions. Reserved/unsupported values are enumerated Boolean inputs only. Twelve files/six external bindings sealed. Read-only ownership at20:56:23UTC finds cursorclip==virtual desktop[-1920,0,3280,1080] and no named game, superseding the earlier confinement condition. No game/cursor/user-process action.

Read-only `python -B` checks in private `acos-return-fixture-20261029el/{admit.py,verify.py,compare.py,reference.py,seal.py verify}`, `acos-precision-fixture-20261029em/{admit.py,verify.py,compare.py,seal.py verify}` and `acos-dispatch-gate-20261029en/{verify.py,seal.py verify}`. Never rerun producer/build/run/guard/create into sealed roots. No actual runtime CW/dispatch/actor/whole hierarchy/rendering/AV/campaign/Rust parity; first_map_finished:false. Rust builds/tests not applicable.

## Owned source admission and initializer fixture (2026-10-29 EJ/EK)

EJ: two exact owned VPK members independently reread with directory/member hash, CRC, member-range and archive-stamp admission. Eight retained ranges/26,796 bytes,56 bones each,four selected child descriptors/weights and14 corruptions pass.56 name/parent matches,4 raw position/7 raw quaternion/15 flag matches; versions44/48 and conditional routes retained. Seven files/eight external bindings sealed.

EK:429 exact native bytes/one wrapper CALL relocation,two sparse source buffers/602,112 bytes,68 explicit masks/272 calls/106,624 exact words.15,232 bone slots:5,406 copied/9,826 untouched;136 direct/wrapper comparisons,272 full page/ESP pairs,two model pairs/code/pins/canaries/FP/footer/cleanup pass. Process6116 exit0; x87CW639/status0,MXCSR8064 fixed and originals restored. Thirteen initial digest/12 coherent outer-digest-recomputed admission controls and20 actual-record corruptions pass;40 files/eight external bindings sealed.

Original pinned `verify.py create` fails before numerical reads because stdout is CRLF; `verification-rejection.json` retains the traceback. Separate `audit_capture.py` validates raw stdout, normalizes only an in-memory metadata copy and adds x87 reserved-status admission; no original source/capture edit or native rerun. Read-only `python -B` checks in private `owned-pose-inputs-20261029ej/{verify.py,seal.py verify}` and `owned-pose-init-fixture-20261029ek/{admit.py,admission_controls.py,audit_capture.py,seal.py verify}`. Never rerun producer/build/run/create or use the rejected original verifier as a passing check. Actual loader/actor/mask/virtual-map/hierarchy/rendering/AV/campaign/Rust parity remain unproven; first_map_finished:false. Documentation checks only; Rust build/test not applicable.

## Fast-acos closure and full fast composition (2026-10-29 EH/EI)

EH:4 exact bodies/4 PE windows,1,358 bytes/303 instructions per module,30 absolute pairs/4 indexed sites, full3,824-byte angle/1,912-byte factor tables and12 controls pass;19 files sealed. Opaque error handler/arbitrary domain ABI remain open.

EI:21 buffers per module,5,997 owned RX bytes/45 RO blocks/12,128 bytes,95 absolute/37 relative relocations, four trapped descriptor4000/error targets and9 admission controls. Derived finite inputs:24,660 scale (5,976 table1/15,874 polynomial/2,810 tiny) and12,330 acos (8,288 table1/4,042 table2); no PC trace. Processes28860/40036 each exit0 with5,670 cases/945 context pairs/1,859,760 exact words, all source/maps/pins/inputs/canaries/tails/stack/FP checks and22 actual controls. Three fast/scalar/module comparisons each match1,859,760 words/5,670 FP pairs/1,890 normalized contexts, with9 controls.336 files sealed.

Original nested `verify.py` imports remain rejected; use separate `audit_capture.py`/`audit_controls.py`, which bind the hash-identical canonical reference without editing or rerunning native evidence. Read-only `python -B` checks in private `fast-acos-closure-20261029eh/{verify.py,seal.py verify}` and `bone-blend-fast-fixture-20261029ei/{admit_inputs.py,admit.py,audit_capture.py,audit_controls.py,compare_modes.py,seal.py verify}`. Never rerun producers/build/run/create. No live actor/rendering/campaign/Rust parity, HL2/DLL initialization or Rust build/test; first_map_finished:false.

## Extended scale and bounded exhaustive family (2026-10-29 EF/EG)

EF:74,520 native rows/298,080 exact reference words,37,260 dispatch/37,260 alias comparisons,6,210 authored inputs,18 index/address anchors,26 admission/15 runtime controls. Derived domains:21 tiny/142 polynomial/2,746 table1/1,234 table2/2,060 near-one/7 unit. All239 table1 indices and161 table2 indices26..192 are represented;27..32 remain absent in EF. Process44252 exit0, unchanged code/literals/pins/canaries/inputs and97-file seal. x87 control639 fixed; MXCSR8064->8114 retains controls, sticky mask50; originals restored. x87 sticky status is not recorded.

EG:2,195,456 scalar-replayed norm words establish167 possible derived table2 indices26..192.18 supplemental sources fill EF's six gaps; every65,536 near-one x word is tested at fixed y/z/w/weight. Four batches80,000/80,000/80,000/22,216 rows, PIDs43072/51428/28300/44848, all exit0.262,216 rows/1,048,864 exact words,131,108 dispatch/131,108 alias comparisons, independent source/code/literal/pin/canary/input/FP/footer/cleanup checks,11 admission/14 runtime controls and359-file seal pass. MXCSR8064->8096 sticky precision; original controls restored. No fixture-time/native-performance inference.

Read-only `python -B` checks in private `scale-domain-fixture-20261029ef/{admit.py,verify.py,seal.py verify}` and `scale-near-one-fixture-20261029eg/{admit.py,verify.py,seal.py verify}`. Never rerun sealed producers/batches/create. Domains are derived, not PC-traced; bounded exhaustion is not all-quaternion/runtime/actor/rendering/campaign/Rust parity. No game/DLL initialization/Rust build/test; first_map_finished:false.

## Client scalar kernel and paired-process comparison (2026-10-29 ED/EE)

ED:32 exact body bindings/16 client PE windows/16 complete graph pairs,3,237 bytes/938 instructions per module,35 absolute roles (25 consumed literals/10 mutable-context inputs) and13 controls pass. Runtime global values and five guarded frontiers remain unadmitted; rejected syntax source retained.44 files sealed.

EE:process4256 exit0;5,670 cases/945 RO context pairs,1,859,760 exact prepared/recomputed/actual words,260,820 bone slots/223,830 untouched.3,237 RX bytes/176 RO bytes/35 absolute/33 relative relocations, five trapped frontiers, intact pins/inputs/maps/canaries/tails/stack/FP controls,16 admission/22 result controls pass. Server comparison matches every numerical word,5,670 raw FP pairs and1,890 normalized contexts with11 controls.89 files sealed. Exact EB loader/source/cases were reused without rebuilding; client bundle and capture are new.

Read-only `python -B` checks: private `client-blend-closure-20261029ed/{verify.py,seal.py verify}` and `client-blend-fixture-20261029ee/{admit.py,verify.py,check_controls.py,compare_server.py,seal.py verify}`. Never rerun sealed producers/create/run. No native game, initialized Valve DLL, actual actor/full skeleton/rendering/campaign or Rust parity; first_map_finished:false.

## Full blend and stack-probe fixtures (2026-10-29 EB/EC)

EC:544 finite allocations across34 sizes/16 caller offsets,65 owned RX bytes/one JMP relocation, five preserved registers, actual return-site EAX, aligned pre/post ESP, first/last allocated-byte accesses and caller canaries pass. Fifteen controls, process48832 exit0 and24-file seal pass. Overflow/underflow, stack exhaustion and exception/unwind ABI are not tested.

EB:5,670 cases/945 raw context pairs,1,859,760 exact prepared/recomputed/actual words,260,820 bone slots/223,830 untouched. All6,346 source states appear;6,334 have positive effective-weight use. Routes:12,330 DELTA-pre/12,330 POST/9,792 nondelta-fixed/2,538 aligned.3,237 owned RX bytes/176 RO bytes/35 absolute/33 relative relocations, five trapped frontiers, intact contexts/source hashes/code/pins/canaries/tails and5,670 stack/FP checks pass. Sixteen admission/22 result corruption controls, process51016 exit0 and93-file seal pass. x87 control639 is fixed; status0/32/544 and MXCSR8064/8096 retained; original controls restored. One LF/CRLF preparation stopped before launch, with unchanged compiled C bytes and a separate raw/normalized digest audit.

Read-only commands use `python -B` with private `stack-probe-fixture-20261029ec/{verify.py,seal.py verify}` and `bone-blend-composition-20261029eb/{admit.py,verify.py,check_controls.py,seal.py verify}`. Never rerun sealed producers/build/run/create. This is authored isolated composition, not actual actor/full skeleton/client rendering, campaign completion or Rust parity; first_map_finished:false. No native game or Rust build/test.

## Nondelta finite scalar and alias audit (2026-10-29 DX–EA)

Private DX/DY checks bind seven exact bodies each,31/16 anchors and17/14 controls; DX also admits the allocator's directly reached probe tail and retains two rejected verifier drafts. DZ admits1,005 owned instruction bytes/128 literal bytes,13 absolute/11 relative relocations and three trapped frontiers. Authored process25944 exits0 after175,008 cases with intact RX/RO mappings, code/literal/input bytes, pins, canaries and FP controls. Nine pre-admission/nine result-framing controls pass. Raw x87 status0/32/544 and MXCSR8064/8096 are retained; x87 control stays639 and original controls are restored.

DZ's prepared numerical comparison is deliberately FAILING:175,001 matches/seven opposite output-q alias mismatches. EA independently reconstructs3,638 DL quaternions/6,346 source states and8,400,397 input bytes; its store-order reference matches all175,008 retained outputs. Six exact PE anchors/18 controls pass; only seven y expectations differ from the frozen DZ oracle. Seals DX28/DY12/DZ61/EA7 files pass integrity; DZ is not relabeled as a passing prepared comparison. No fixture rerun, game launch, DLL initialization or Rust build/test occurred.

Read-only checks use `python -B` with private roots `pose-blend-frontiers-20261029dx/{admit_anchors.py,verify.py,seal.py verify}`, `nondelta-acos-contract-20261029dy/{verify.py,seal.py verify}`, `nondelta-slerp-fixture-20261029dz/{admit.py,verify.py,seal.py verify}` and `nondelta-alias-audit-20261029ea/{audit.py,seal.py verify}`. Never rerun producers/create/build/run into sealed roots. Finite scalar instruction behavior does not establish arbitrary transcendental/error/alias ABI, native actor/cache/full pose/rendering, campaign completion or Rust parity; first_map_finished:false.

## Callback context and closed initializer replay (2026-10-29)

DT at the private research notes `python -B verify.py` and `seal.py verify` pass9 exact bodies/9 PE windows/1,823 starts,21 anchors/11 direct edges/32 controls and three constructor zero-argument sites. SDK naming is reference-only;27 files sealed.

DU at client-pose-init-context-20261029du: `verify.py` and `seal.py verify` pass2 exact bodies/2 PE windows/173 starts,401-byte closed call-free/no-absolute-relocation initializer/136 reachable starts/two returns,28-byte wrapper/one call, three first constructor-to-wrapper intervals and18 controls;11 files sealed. Memory-write/context conclusions require valid disjoint buffers and no asynchronous mutation, not actual live pointer observation.

DV at client-pose-init-fixture-20261029dv: `verify.py` and `seal.py verify` pass756 authored cases/296,352 exact output words(15,624 selected/280,728 untouched),378 direct/wrapper pairs and16 controls. Counts-1/0/1/2/7/56, direct/alternate/missing-alternate-inner modes, seven masks and finite/signed-zero/subnormal/NaN patterns are admitted. Direct x87 position copies quiet444 signaling-NaN words; alternate MOVSS/quaternion integer moves preserve1,044, and a raw-copy signaling-NaN oracle is rejected. RX429 bytes/one CALL relocation/zero absolute relocations, separate RO model/flags/context/holder, output canaries/context bytes/FP controls and unchanged pins/mappings pass; process50280 exits0, x87CW639/MXCSR8064 unchanged. X87 sticky status is not captured. Twenty-two files sealed. No installed/live model/actor/default data, final skeleton/client rendering/campaign/Rust parity claim; first_map_finished:false. No native game or Rust action.

## Client record kernel and guarded scale paths (2026-10-29)

DP at the private research notes `python -B verify.py` and `seal.py verify` pass34 exact bodies/34 PE windows(4,004server/4,075client starts), ten closed kernel comparisons/3,257 code bytes/1,026 reachable instructions/18 calls, eight wrapper/cache edge groups, three additional DO read-only literal slots and15 controls. Forty-two files sealed. No client execution; cache slot60 remains opaque.

DQ at scale-dispatch-contract-20261029dq: `verify.py` and `seal.py verify` pass14 exact bodies/14 PE windows(509server/508client starts), seven paired local graphs/404 reachable starts/1,725 covered bytes per module and15 controls;37 files sealed. Mutable flags/context are address bindings only. Decompiler-empty control helper FLDCW and classifier EAX/ZF are byte-bound. A slow verifier preparation and two stopped overlapping read-only checks are retained; neither produced a result or executed native code.

DR at scale-finite-paths-20261029dr is rejected: process45808 returns0xc0000005 after READY, no accepted output/FINISH, launch pins unchanged. Misaligned/short overlapping literal admission is retained with the full inputs/layout; `seal.py verify` proves integrity only, not execution success. Fifty-eight files sealed. Do not rerun this root.

DS at scale-finite-paths-20261029ds: `admit.py`, `source_admission.py`, `verify.py` and `seal.py verify` pass17+6+14 corruption controls and58,320 exact prepared/recomputed quaternion outputs. All29,160 paired dispatch/29,160 alias rows match;3,638 selected source quaternions/6,346 unique record memberships, seven crafted quaternions and weights0/.25/.5/1. Twelve RX buffers comprise11 owned buffers/2,233 bytes plus one authored INT3 guard;49 absolute/16 relative relocations,25 RO blocks/6,104 bytes, full extents/native alignments and all before/after dumps/pins/canaries pass. Three opaque transfers target the guard and none executes. Process44412 exits0; raw x87CW639 is unchanged, MXCSR8064->8096 differs only in sticky precision, original controls restored. One hundred five files sealed. Finite inputs exercise tiny3/polynomial2626/table1:1013/one3, table indices0..46. Table2/near-one interiors and arbitrary-domain/error/exception ABI remain untested. Host-double transcendental reference agreement is finite evidence; no live actor/client execution, final pose/rendering/campaign/Rust parity is added; first_map_finished:false.

## Bone DELTA leaves and client relocation comparison (2026-10-29)

DM at the private research notes `python -B verify.py` and `seal.py verify` pass6 exact bodies/6 PE windows/860 starts/28 anchors/14 edges/four literals/18 controls and6 owned flag/weight profiles;20 files sealed. Product graph131 instructions/one self-call/two returns; normalizer38 instructions/no calls/one return. Scale dispatch1046fec0/runtime flags and other main-function callees remain frontiers.

DN at child-product-fixture-20261029dn: `verify.py`, `check_controls.py`, `seal.py verify` pass90,991 exact prepared/recomputed outputs(43,674 raw products/43,674 normalized products/3,643 normalizations), aliases29,116/32,759/29,116 and18 controls. All canaries/non-output buffers, canonical635 code bytes/three literal relocations/one recursive CALL/48 literal bytes, RX/RO mappings/pins and process46404 exit0 pass. x87 control589855 unchanged; MXCSR8064->8096 only sticky precision. The rejected float-tuple memoization draft collapses signed zero at case90988; accepted exact-word keys match the unchanged native/prepared outputs.34 files sealed.

DO at client-bone-blend-contract-20261029do: `verify.py`, `seal.py verify` pass10 exact client/server bodies/10 PE windows(791server/747client starts),15 corruption controls and19 sealed files. Closed product/normalizer spans488/147 bytes match after complete literal/self-call relocation accounting and consumed-value checks. Local bone-blend1071/scale208 bytes also match, with their callee frontiers left unproven. No client code executes in DO. No native game action/Rust tests/builds, weighted whole pose, actual actor/cache/full skeleton/rendering/campaign or Rust parity; first_map_finished:false.

## Source-case admission and composite record decoder (2026-10-29)

DI at the private research notes retains nominal rows and two rejected controls. `python -B audit.py` and `seal.py verify` pass at their stated diagnostic/integrity scopes; check_controls.py is rejected and must not be reported as passing. DJ at child-source-case-admission-20261029dj: `admit.py`, `check_controls.py` and `seal.py verify` pass5,759 primitive source cases/14,660 exact source-alias memberships,17 packed quaternion records/six raw half components,880 Euler/4,300 fraction rows and14 actual-change controls. All4,300 DI nominal words/routes agree. Null-channel integer defaults are independently checked after one retained failed control preparation. DI/DJ seals10/9 files.

DK at child-record-decoder-contract-20261029dk: `verify.py` and `seal.py verify` pass10 exact bodies/10 PE windows/1,403 starts/1,026 reachable instructions/18 call edges,16 anchors/five constants/13 controls;11 files sealed. No foreign or indirect call is admitted. Quaternion48 is statically included for closure and absent from selected execution cases.

DL at child-record-decoder-fixture-20261029dl: `verify.py`, `check_controls.py` and `seal.py verify` pass12,692 combined bit-exact prepared/prior-native-component matches over39 records and seven fractions,6,346 distinct-base invariance pairs and12,692 input-hash/canary checks. Canonical3,257 code bytes/20 literal relocations/18 direct-call relocations/192 literal bytes, actual RX/RO maps, unchanged dumps/pins, process16600 exit0 and19 corruption controls pass;46 files sealed. x87 control589855 remains fixed; MXCSR8064->8096 changes sticky precision status only. Rejected initial zero-literal whitelist preparation is retained. No native game launch or Rust tests/builds; actual virtual/cache/accumulator/actor/full-skeleton/rendering/campaign and Rust parity remain untested. First_map_finished:false.

## Native entry and selected quaternion helpers (2026-10-29)

Private DD: from the private research notes, run `python -B verify.py`, `check_controls.py` and `seal.py verify`:36 calls/12 roots/72 phases,144 local-array comparisons,2,988 reads/243,936 bytes and15 corruption controls. Instrumented/uninstrumented C oracles agree, sources remain pinned and both fixtures exit0. The exact retail first27 bytes and RET1c are tested; post-prefix stack allocation differs from retail's probe CALL and arbitrary exceptions remain untested. DD seal42 files.

DE/DF retain two rejected pre-ready preparations. DE's cleanup loses the underlying oracle error; DF streams stderr before queue delivery and explicitly records `Existing cursor confinement; native launch deferred` before Popen. Neither starts or attaches HL2. Checked installed settings and pinned sources remain unchanged. From use, `python -B the private checkpoint verify` passes19/19 files. Stop this capture approach until external state changes; do not release the owner's cursor or close their game.

DG: from the private research notes, run `python -B verify.py` and `seal.py verify`: four exact bodies/four PE windows/798 starts/21 anchors/five edges/five constants/15 controls and19 sealed files. The selected interpolator is a normalized linear blend with representation alignment. Three helper graphs are closed and call-free.

DH: from the private research notes, run `python -B verify.py`, `check_controls.py` and `seal.py verify`:14,816 prepared/recomputed exact matches:1772 angle conversions/13026 blends/18 alignments; alias modes5234 separate/5234 out==p/input/4348 out==q. Canonical1036 code bytes/five relocations/64 literal bytes, RX/RO protection, unchanged mappings/pins, process10640 exit0 and14 corruption controls pass;34 files sealed. x87 control589855 stays fixed; MXCSR8064->8096 changes only sticky precision status. Finite trig reference uses host double math then float32 stores. Native cache/child execution/local arrays, arbitrary FP/exception behavior, final rendering/campaign and Rust parity remain untested; first_map_finished:false. No Rust tests/builds were run.

## Cycle primitive, client child route and recorder preparation (2026-10-29)

Under the private research notes, run python -B verify.py, check_controls.py and seal.py verify. All 131,282 outputs match both references; 14 artifact controls pass. Canonical 117 bytes/four relocations/12 literal bytes, RX/RO maps, raw argument pushes, one x87 float store, before/after dumps, source/image/input pins and process exit 0 are checked. The sampled float domain and recorded FP controls are explicit; general ABI, arbitrary modes and native gameplay are not tested. Rejected relocation-count, inline-assembler and caller-witness drafts remain preserved.

client-child-route-20261029cz/verify.py and seal.py verify pass three local/one external exact bodies, three local/one external windows/1,226 PE starts, 20 anchors/eight edges/four constants/14 controls; 13 sealed files. loaded-child-admission-audit-20261029da/verify.py, check_controls.py and seal.py verify pass 1,703 identity reads/six accepted-graph joins/nine controls; six sealed files. Initial identity collection spans tick 440->441 and is not atomic.

child-observer-adapter-fixture-20261029db: node check.cjs plus Python verify_retained.py/seal.py verify pass five closed pairs/two threads/415 reads/33,880 bytes/18 controls; eight sealed files. child-recorder-integration-20261029dc: Python verify.py/check_controls.py/seal.py verify pass 19 actual disk fixtures/208 records/196 chunks and 12 disk corruption controls; 227 sealed files. Nominal disk capture has 12 JSON/10 raw chunks and 415 raw joins to DB. Production class text is newline-normalized for its text digest; exact file bytes are separately sealed, with the initial rejected comparison preserved. The inherited DB scope sentence remains identified in the separate disk audit.

These are private isolated/fixture/static checks. No Rust tests/builds, real child/client invocation, native hook exception/ABI certification, final bone/AV/campaign/parity test; first_map_finished:false.

## Loaded child metadata and client overlay validation (2026-10-29)

Under the private research notes, python -B check_fixture.py, verify.py and check_capture.py pass193 fixture reads/22,600 bytes/10 controls and898 actual rows/3,515 reads/235,476 bytes/12 controls. Six graphs accepted/three tick-crossed graphs excluded;36 mask/24 edge/36 animation-descriptor/36 sequence-descriptor comparisons pass, the latter excluding raw flags/activity. Native50192/driver exits0; module/source pins and six checked settings unchanged. Screenshot reviewed as asynchronous scene context only. No Frida/native helper calls or final-pose assertion.

client-overlay-route-20261029cx/verify.py passes seven exact bodies/seven finite PE windows/1,157 starts/21 anchors/13 edges/nine literals/14 controls. Adjacent window bytes do not certify function extent or ABI. CV's rejected two mock preparations and CX's rejected initial witness offset remain preserved. publishing/seal-loaded-client-20261029.py verify CV CW CX passes10/56/23 files, with CV explicitly rejected and never loaded. No Rust tests/builds, actual child/client execution, network/interpolation latency, final pose/AV/campaign/Rust parity; first_map_finished:false.

## Selected channel source and isolated primitive validation (2026-10-29)

Under the private research notes, python -B verify.py/decode.py/check_decode.py/seal.py verify pass12 exact bodies/12 finite PE windows/2,630 starts,14 anchors/12 edges/five constants/11 controls;39 selected record chains/48 nonnull channels;2,904 independent integer lookups/eight structural controls;37 sealed files. Four pure-helper CFGs have no calls/foreign branches. Source/channel results are separate from live cache and pose execution.

CT actor-animation-primitive-fixture-20261029ct/verify.py and check_controls.py pass71,306 exact outputs(2,904 single RLE/2,849 pair-boundary/17 Quaternion64/65,536 half),789 canonical code bytes/eight relocations/112 literal bytes, actual RX/RO protections and unchanged before/after mappings. Authored process32336 exits0; source/input/image pins and completion agree;12 artifact controls reject. x87 control589855 remains unchanged; MXCSR8064->8096 changes only sticky precision status. No Valve DLL/game launch/attachment or general ABI/native performance claim. compare_cs.py retains half8000 signed-zero discrepancy; CU/verify.py fixes only the private research helper and matches all65,536 outputs, with three policy/sign controls. Two selected packed position records/six source half components remain unchanged. seal-primitives-20261029.py verify CT CU passes36/4 files. No Rust tests/builds, final bone/face/AV/campaign parity; first_map_finished:false.

## Head-parent automatic child source/byte contract (2026-10-29)

Under the private research notes, run python -B with verify.py, owned.py, join_graph.py, calculate.py, check_owned.py and seal.py verify. Static checks pass five local/one external exact bodies,five finite PE windows/1,374 starts,14 anchors/nine edges/four constants/10 controls. Owned selected-source checks reject seven structural mutations; three older raw graphs bind18 group/local tuples. The seal covers31 files/15 external bindings. Initial self-declaration-only navigation is not caller evidence; the separate exact incoming chain is retained. Finite windows do not certify full extents/ABI.

Owned parent masks are zero across56 bones; four child masks have48 nonzero entries each. Conditional real arithmetic from65 post-callback parent states yields119 candidate child requests/117 positive weights, with no observed child evaluator/FP-output/ANI/final-bone claim. The selected retail false-direct-pose branch still reaches nonlocal children; independent child weights remain unnormalized. Loaded child descriptors, native child execution and full pose/AV/campaign/Rust parity remain not tested; first_map_finished:false.

## Passive live flex gate and loaded tracks (2026-10-29)

Run python -B with actor-flex-live-contract-20261029cp/verify.py: two local/seven external exact bodies, two PE windows/16 instruction starts/seven anchors/five controls. Under actor-flex-passive-20261029cq, verify.py replays2,988 acquisitions/2,757 accepted/231 exclusions,123,436 ordered reads/6,560,799 bytes/one chunk; verify_admission.py replays1,703 initial identity reads; check_fixture.py passes94 reads/9,732 bytes/15 controls; check_actual.py rejects12 actual-record corruptions. All private paths are in the private research notes.

The live gate is1 in all accepted samples.133 loaded event observations join11 authored tracks;130 are initialized and three retain pre-lookup head indices-1/-1. Initialized head raw indices44/45/46/51 and server flag agree with CD's static classifier. Seven active eye/facial tracks lack the server bit; only those four server storage slots vary. These are gate/source/conditional-eligibility witnesses, not callback/client/final-face evidence. Conservative name-range rereads account for93 exclusions; all failed partial reads remain replayed. Native42144/driver exit0, six installed settings and source/module identities agree after cleanup; screenshot visually reviewed with asynchronous timing limits. seal-flex-runtime-20261029.py verify CP CQ passes10/55 files. No Rust build/test, ordinary playthrough, final pose or parity; first_map_finished:false.

## Actual gesture callback, fixture and arithmetic audit (2026-10-29)

From the checkout, run python -B with the private research notes and its seal.py verify:240 native/uninstrumented-oracle-equal fixture calls,2,162 records,9,360 reads/236,160 bytes,14 corruption controls,71 sealed files. Normal nested instruction-hook behavior is verified; this is not native-HL2 performance or general exception/ABI certification.

CN actor-gesture-callback-20261029cn/replay.py and check_controls.py pass65 selected processor calls,68 nested remap pairs,65 setter pairs,593 records,18,293 ordered reads/394,154 raw bytes and20 actual-transcript controls. Its actual reader adapter separately passes10 authored controls. Raw initial entity/model/name snapshot, exact relocated probe bytes, live generation/membership/event ownership, per-phase clocks, local source pins and final loaded modules are checked. Owned native30564/driver exit0 with six installed settings unchanged; Frida closes. CM owned34016 stopped before attach on an unloaded-scene assumption and closes0/settings unchanged. Preserve both CM and CN's rejected verifier drafts.

CO actor-gesture-input-audit-20261029co/analyze.py, timing.py, verify_setup.py and check_controls.py pass65 duration/progress/output/setter/access-clock comparisons,65 stable loaded-tag pairs,three separately bound setup remaps and eight arithmetic controls. Real-arithmetic remap error is at most1.263368920589869e-7 cycle(64 Catmull-Rom/one linear). Four writes have zero layer weight. All62 subsequent same-event comparisons have seven-tick gaps and held prior outputs; this is scoped instrumented timing, not a fitted shift, global scheduler contract or closure of every older CG discrepancy. Regular hooked CALL continuation bytes were not captured; no native return-PC/full trampoline claim. PE anchors establish the processor's AL-only boolean stores.

the private checkpoint verify CM CN CO passes40/70/11 retained files. Screenshot visually confirms selected train-scene context; asynchronous capture timing prevents a pose comparison. No Rust tests/builds are relevant to these research-documentation-only changes. Final bones/gaze/face/full AV/transfer, ordinary completion and Rust parity remain not tested; first_map_finished:false.

## Optional plugins (2026-11-01)

On macOS: `cargo test --workspace --locked --offline` (1,301 passed, 0 failed, 107 ignored
at `ef5ec6d`), strict Clippy, fmt, `scripts/checks/architecture.py`,
`scripts/checks/check_plugin_selection.py` (compile and dependency trees only) and
`scripts/checks/check_windows.sh`. `scripts/checks/test_launch_plugins.py` covers the
launcher's selection with a stand-in build.

`python3 scripts/checks/replays.py`, default build, background: 107 checks, 101 passed at
`f9886df`. The six failures failed identically on the pre-extraction revision `66c4a73`:
fixtures clicking just past the Video tab or dragging an unfocused dialog, and an F1 line count.
After fixing those, `ONLY='menu_options options video_8k resolution_stress dev_overlay
options_status'` passes all six; the full suite was not rerun afterwards. A Video > Advanced
capture shows the moved sliders in their earlier positions.

Weapon crosshair: `cargo test -p hl2-ui --lib owned_weapon_crosshairs -- --ignored` checks
the native dots (-11,0), (-1,0), (9,0), (-1,-8), (-1,8) for five weapons at 720p, 1080p and
1281x721. A packaged 1080p gravity gun capture matches the native 1080p pistol capture
recorded on 2026-10-05; the owner confirmed retail's reticle is not square.

The owner launched core-only, debug-only and advanced-only packaged builds and reported them
working; that is an ordinary launch, not a replay suite. **Not tested:** replays on those
selections, windowed checks, Windows at runtime and frame time before and after.

## Blur presence and door stress (2026-10-30)

`python3 scripts/checks/check_retail_blur.py` captures at a frame count while the camera sweeps around one
heading, because a finished script's capture lands after the camera stops, when retail blur is zero by design.
It expects blurred Enabled and Advanced at no AA and 4x, and a plain-read control that must not count as blurred.
`check_cutout_alpha.py` checks accepted fragments on trees and a fence. `check_weapon_blur.py` compares Ultra's
weapon blur with Advanced's. `BLUR_SCENES=door python3 scripts/checks/check_blur_performance.py` keeps the station
doors swinging in view. Windows GPU runtime **not tested**.

## Parallel loading, late audio and reuse (2026-10-30)

Routine validation: 1,268 Rust tests passed, 106 ignored; 28 Python tests. Strict
Clippy, formatting, architecture and Windows cross-target checks pass; release
packaging is rebuilt. No dependencies added. The architecture baseline shrinks to
110 long functions/19 large files, with no growth accepted.

```sh
scripts/checks/all.sh   # every local check: package build, then validation and the Windows check beside the replays

scripts/checks/validate.sh
scripts/checks/check_windows.sh
scripts/build-bevy.sh
cargo test -p hl2-bevy displayed_background_late_audio --locked -- --ignored
```

The explicit owned-content headless test passes both replacement types. It holds
an old audio task in a background-state fixture, verifies it is cancelled as soon
as gameplay or another background is requested, then verifies asynchronous loading,
old map-owned entity removal and real new scene installation. No GPU/audio device
is needed for that lifecycle test. The ordinary suite covers cancellation/drop,
late-success rejection, panic/disconnection failure reporting, map-owner tokens
independent of world copies, ordered buffered requests, script clock gating,
exact-byte cache identity and LRU eviction. A generated alternate-wave fixture
checks expansion overrides and shared immutable sample allocations. Rapid return
cannot reuse an incomplete/cancelled audio background.

Packaged muted Metal groups pass:

```sh
NO_BUILD=1 ONLY='background_reveal background_fov return_menu submenus chapter_selection save_config' python3 scripts/checks/replays.py
NO_BUILD=1 ONLY='captions background_reveal background_fov campaign console_map' python3 scripts/checks/replays.py
```

Return/menu groups were rerun after the final silent-reuse guard. The final visual-first
worker launch order also passes the portable/Windows suite and strengthened owned
replacement test; all 18 repeated final timing reports have complete audio and
advancing world clocks. Initial reveal
retains the authored camera; gameplay FOV controls do not change it. Captions and
campaign/map transitions pass with background scene/audio start synchronization.
A live four-background sequence retains correct game/map identities and yields
1,214 wave/1,441 VOX hits with no eviction. A subsequent background→gameplay case
retains the complete 785-wave set and reuses all 482 VOX words. Inspected gameplay
and Lost Coast captures; the latter's unsupported water material also appears in
the retained baseline, so it is not a new loading regression.

Three alternating paired packaged runs per scene measure request-to-installed CPU
latency and steady frame cost with environment samples. These are local process-
cold/OS-cache-warm observations; background visual readiness differs from audio
readiness. Raw arrays, rejected attempts, source/package identities, cache sizing
and resource-pressure limitations are detailed in docs/performance.md. Gameplay
memory pressure and short aligned windows limit hardware conclusions. Windows GPU
runtime, audible ordinary play, lower-core runtime and native parity are not tested.

## Forced-normal artwork camera projection (2026-10-29)

The forced-normal camera caps the authored horizontal view at 4:3 and matches the cropped artwork ray extents across eleven tested aspects. Disabled mode is exactly equal to the prior formula. Unit tests also cover config toggles, gameplay invariance, debug arrows, unrelated config retention, forced resize baseline and overlay readout. `scripts/checks/validate.sh`: 1,257 Rust tests passed, 105 ignored, 27 Python tests; strict Clippy, formatting and architecture pass. Windows cross-target checks and release packaging pass.

Muted isolated packaged runs set the flag in saved configuration before startup, sample the actual camera before enabling debug, then turn debug on with blur at 0%. At 1280x720, enabled/disabled camera FOV is 46.69213/59.84044 degrees; at 2560x720 it is 24.35654/32.10609. Each value matches the expected authored projection within 0.001 degrees with debug off and on. A separate packaged run toggles both ways with debug off and on, including an intervening explicit 65-degree debug FOV. Both toggles restore their baseline; manual FOV adjustment works. Inspected 16:9 and 32:9 blur-free captures; reports and captures remain in ignored artifacts. Windows GPU runtime and native pixel parity not tested.

## Normal artwork center-crop (2026-10-29)

The normal-artwork 16:9 negative control failed with a full 512x512 source instead of the centered 512x384 span. Shared crop tests now cover both authored variants at portrait, square, 5:4, 4:3, 16:10, 16:9, 21:9 and 32:9, independent of encoded bitmap dimensions; assertions check equal margins, bounds and aspect-preserving ray extents. Emitted menu/loading quads fill the canvas using the cropped source. Texture selection retains normal metadata when forced or when wide is missing. `scripts/checks/validate.sh`, `scripts/checks/check_windows.sh` and `scripts/build-bevy.sh` pass. Isolated muted packaged captures at 1280x720 and 2560x720 show forced normal artwork at full opacity; wide artwork captured as control. Reports/captures remain in ignored artifacts. Camera projection is unchanged in this checkpoint; matching it to the override is requested next. Windows GPU runtime not tested.

## Saved normal-background-blur override (2026-10-29)

`background_force_default_blur` defaults to 0 in new and legacy configs, uses the
stored-cvar save/apply path and does not require debug mode. Tests cover query/set
validation, serialization, debug lifetime independence, standard/wide lookup and
missing-standard behavior, synchronized diagnostic names, single-press Minus with
hold, console-focus and debug-off guards, and preservation of pending Options edits. The cvar
golden transcript contains only the new query, set and error cases. Workspace validation
and strict Windows checks pass; the package is rebuilt.

A muted isolated packaged run sets 1 in gameplay with debug mode off and saves it.
A new process queries 1 and shows normal background01 artwork on a 1280x720 frame.
Debug mode retains the stored flag and its overlay shows `background01`, value 1
and the Minus hint. Setting 0 restores `background01_widescreen`, value 0 and saved
false. Inspected both captures; 225,437 background pixels differ in the sampled
600x420 region. The `bg_compare` and `save_config` packaged groups pass. Reports,
settings and captures remain in ignored artifacts. Physical-key behavior is unit
verified; the packaged run invokes the same saved cvar path. Windows GPU runtime
and native image parity are not tested. Camera and crop policy are unchanged.


## Viewmodel debug rename and snapshot log order (2026-10-29)

`viewmodel_debug_mode` is registered and dispatches to the host; the former mode
name is absent from the registry. The reset command remains `viewmodel_tweak_reset`.
The snapshot-order negative control originally produced `a, tuning 2, b` instead
of `a, b, tuning 2`. Shared toolkit and HL2 wiring tests now pass, including cached
row reindexing, selections spanning or targeting the removed snapshot, filtered and
wrapped scroll anchors, full-buffer replacement and ordinary eviction.

Workspace validation, strict Windows checks and release packaging pass. A live
isolated packaged run enables the renamed mode, resets the portrait SMG, prints an
echo marker, selects the pistol and resets again. Its report contains exactly one
snapshot after that marker, at the final console entry, with both session edits
accumulated and zero-default omission preserved. The standard packaged `console`
replay also passes. Reports and emitted JSON remain in ignored artifacts.
Interactive desktop scrolling and Windows GPU runtime were not retested.


## Compact viewmodel snapshots (2026-10-29)

Two new formatter regressions fail before the repair and pass afterward. They cover
missing versus explicit zero fields, zero-only partial profiles, nonzero FOV-only
profiles, unchanged offset components, stable repeated compaction and the complete
session snapshot with a standard `[0.0, 0.0, 0.2]` edit. Workspace validation and
strict Windows checks pass. A rebuilt isolated headless package enabled tweak mode
for the portrait SMG and reset it, exercising live console snapshot emission. The
output retains the authored RPG and shotgun offsets without adding zero FOV fields;
the reset SMG entry is absent. Snapshot and report remain under ignored artifacts.
This checks the actual emission path; interactive keyboard tuning was not retested.


## Raster-scale confirmation padding (2026-10-29)

Owned-font negative control: at 1.25x, Quit had 8.75 pixels of left padding and 5.25
right. The extended button has 8.75 left and 9 right. The button fits actual raster
metrics while retaining its old minimum width; label glyph drawing is unchanged.
The owned-font regression covers three labels at five scales. A portable test covers
three labels at seven scales and compares all glyph destination rectangles before
and after fitting, proving no shrink, position change within the button or wrapping.
Both pass, as do workspace validation, strict Windows checks and release packaging.
The 1600x900 packaged capture confirms the visible spacing. No font file or generated
capture is committed.

`NO_BUILD=1 ONLY='return_menu video_keep' python3 scripts/checks/replays.py`
passes both groups (including keep, timeout and Escape paths), zero failures.


## Confirmation, console and SMG repairs (2026-10-29)

- Confirmation labels use the same measured text insets as the source-ui push-button painter. Quit, return-to-menu and keep-video already share MessageBox; unequal German and Japanese label tests with synthetic metrics cover fit and button containment. The packaged Quit capture shows the full label, and return-menu plus all three keep-video paths pass.
- The viewmodel triplet was visible in the original 1024x768 packaged capture. X, Y and Z now have explicit rows; the panel uses the actual row count. The new 1280x720 capture includes every axis and the tuning footer. The reported missing-value state itself was not reproduced.
- Console selection is Unicode character based. Toolkit tests cover reversed selection, collapsing, empty input frames, copy transport, paste replacement, deletion and history/submission resets; the host modifier test covers platform select-all, copy and paste intents. Packaged captures show the highlight and replacement of `echo café 日本` with `echo λ; help`. Interactive desktop clipboard roundtrip is **not tested**.
- SMG reconstruction now retains foreground coverage when rejecting another weapon surface's motion/color. An isolated original-shader diagnostic found 32,629 interior translucent pixels at no AA and 25,216 at 4x AA in the first frame; fixed nine-frame bursts have zero at both AA settings, with positive opaque controls. The durable `check_weapon_opacity.py` restores the coverage rejection in its private negative control and requires that it fail; it only tests fully covered footprints so legitimate silhouette fading remains allowed.

Completed checks: `scripts/checks/validate.sh`, `scripts/checks/check_windows.sh`, release packaging,
the owned Episode One caption resource/font test, and
`NO_BUILD=1 ONLY='console captions commentary return_menu video_keep motion_blur_options viewmodel_motion_blur coverage' python3 scripts/checks/replays.py`
(8 groups, zero failures). `NO_BUILD=1 python3 scripts/checks/check_weapon_blur.py` passes
pistol, switch, reload and SMG cases at no AA and 4x AA. `NO_BUILD=1 python3 scripts/checks/check_weapon_opacity.py` also passes all four candidate/control cases. It detects no borrowed motion or
missing gathered coverage. The existing silhouette test still observes trails outside the
current weapon outline; disabled, retail, paused, still and switch states retain their gates.

All captures/probes use isolated muted headless copies of the package on Metal. The sandboxed
GPU launch was rejected by device discovery; the authorized GPU-enabled run succeeded. The
first private capture also used an input filename colliding with its report and was rejected;
these are capture failures, not accepted evidence. The console `quit` command exits immediately
and did not finish its capture script; a subsequent actual menu-button capture verifies the
confirmation. Reports, captures and rejected-attempt summaries remain under ignored artifacts. Windows runtime and
native runtime image parity are **not tested**. Short exploratory timing pairs are documented
in performance.md; no sustained speed or FPS claim follows.

## Caption viewport repair (2026-10-29)

`cargo test -p hl2-ui closecaption --locked`: 16 passed, one owned-install test ignored; the owned Episode One resource/font check also passed when run explicitly. Long styled streams stay within the authored panel at 1x, 1.5x and 2x; resizing reflows cached work and style boundaries do not increase the panning step count. The style-boundary negative control failed before the fix: the first bold glyph began at x=24 with width=7 in a 24-pixel line. It now wraps before that glyph. Packaged Lost Coast commentary at 1280x720 shows the paragraph contained in its background; an idle-queue regression verifies that fully faded captions emit no background geometry.


## Background projection independence and Fit Display (2026-10-28)

The previous follow-up initialized the saved player FOV, stabilizing an incorrect dependency.
Background projection now ignores gameplay FOV, vertical overrides and zoom, using the authored
75-degree 4:3 reference with the existing aspect adaptation. Gameplay remains adjustable.
The inspected a7f071e3/be113848 paths also consume player FOV; no Fit Display regression date
is established. The prior inventory workaround is removed.

New host tests cover FOV/zoom independence at portrait, square, 5:4, 4:3, 16:10, 16:9,
21:9 and 32:9; projection-ray equivalence with artwork crops at portrait/square/4:3/16:9/
ultrawide; and actual Fit Display frame.size_for/aspect changes across landscape, portrait,
ultrawide and 4:3 windows. The first-view/tick lifecycle test asserts the menu invariant.
These are geometry/component tests, not interactive window-drag or native-image comparisons.

validate.sh passes (1,190 Rust / 100 ignored, 27 Python, strict Clippy/fmt/architecture), as
does check_windows.sh and release packaging. NO_BUILD=1 ONLY='background_fov background_reveal
coverage' python3 scripts/checks/replays.py passes all three groups. Paired 75/110 player FOV
and 0/90 vertical overrides change only 521 pixels at 4:3 and 9 at 16:9, in animated details.
Logs/captures remain in artifacts/background-projection and artifacts/replays. Windows runtime,
interactive Fit Display resizing, every background artwork and native visual parity NOT TESTED.
## Fresh loaded-tag/source observation and timing limits (2026-10-29)

CK actor-gesture-probe-preflight-20261029ck/verify.py passes12 PE anchors/four direct edges/three corrupted-anchor controls. This verifies selected static stored-float/argument-reuse sites only; no hook/context/relocation fixture or native invocation was tested.

The private Python verification runs below were recorded with bytecode generation disabled. CD verify.py/source_contract.py/seal.py verify pass23 retained exact bodies (21 accepted/two rejected navigation),14 windows/1,174 PE-bound starts,15 anchors/14 edges/seven controls, and11 authored track joins. CF verify.py/check_controls.py/seal.py verify pass14 exact bodies (11 local/three external),11 windows/2,566 starts,21 anchors/eight edges/eight controls. CJ verify.py/seal.py verify pass two bodies (one local/one external),23 local starts,12 getter/caller anchors and six corruption controls. Finite windows are not full function extents, fresh disassembler agreement or verified ABI.

CG check_combined_fixture.py passes173 actual collector reads and17 controls with deliberately independent group/inventory order. CH verify.py passes2,948 acquisitions/2,728 accepted,130,523 ordered reads/18,090,096 bytes/three chunks, reproducing all220 exclusions. Its102 per-sample source graphs admit selected headers and complete animation descriptors; sequence flags/activity remain explicitly unadmitted. Four coherent source corruptions and five combined collector corruptions are rejected; CH check_actual_tags.py separately rejects six actual-capture tag corruptions. All collector sources pinned at launch remain unchanged after cleanup. Owned PID44780 and driver exit0; checked settings and final module identity agree. No Frida attached, Rust edits/tests/builds or ordinary playthrough occurred.

CI independently replays145 loaded-tag snapshots/9,362 selected clock/scene/layer/tag reads and compares142 active associations with authored intervals and native-remap calculations. Two exact setter bodies/144 PE-bound starts/six anchors bind access-time stores; four actual-capture corruption controls pass. The first current-clock hypothesis reaches about0.1425 cycle absolute error; the separately grounded access-time hypothesis still reaches about0.0213. Held-layer access lags range about0.015..0.090004 seconds. Denominator/input default-float32 casts are included in the later analysis, but instruction-by-instruction native FP control is not emulated. Earlier reports and every failed hypothesis remain retained. The selected train screenshot is visually reviewed; asynchronous command latency prevents an exact pose comparison. Original16 gaps/four missing scene bodies, final pose/gaze/face/full AV/transfer and Rust parity remain open; first_map_finished:false.

## Independent audit of unpublished layer/source/flex evidence (2026-10-29)

The private Python verification runs below used bytecode generation disabled; research tools and data remain outside the source checkout. BX verify.py/check_controls.py/seal.py verify pass 24 exact bodies, 22 PE-bound windows/1,882 instruction starts, 29 anchors/eight direct edges and seven controls. BY verify_static.py/verify_count.py/verify_sources.py/seal.py verify pass six bodies/467 starts/18 anchors, five owned MDLs, 11 selected sequence candidates/27 grid cells/18 candidate animation descriptors, three ANI members and eight controls plus reversed-inventory acceptance. BZ verify.py/inspect_owned.py verify/check_controls.py verify/seal.py verify pass nine bodies/717 starts/27 anchors, 54 controllers and 11 controls. There are 38 unique bodies across these roots.

CC verify_source.py admits four loaded header identities and 17 full animation descriptors with eight actual-capture corruption controls and reversed-inventory acceptance. CC verify_replay.py replays 4,512 CA samples/175,325 reads/27,095,808 bytes, accepting 4,190 samples and preserving every exclusion. The original CA verify.py fails at its final report equality because Python integer map keys differ from saved JSON string keys; CC compares the computed report after explicit JSON normalization and the gesture list directly. CA remains unchanged. Its final fixture verifier passes five controls; never rerun the file-producing check_fixture.py in a sealed root.

CE verify_observations.py joins three authored gesture intervals to 193 recorded rows: 191 layer matches and two deferred indices. Matched layers have active bit1, but three head-back rows have weight0. Source metadata, stored flex inputs and visible pose remain distinct. CA's choreography time lacks a byte reread; source graph is earlier than the sample series; local collector code is not pinned at launch. Owned PID90228 exited0 with six checked settings unchanged. No new native launch, Rust tests or build was needed for this audit. Seals CA/CB/CC pass 63/2/6 retained files. The screenshot was visually reviewed as the selected train scene, with no exact-time pose claim. First_map_finished:false; final pose/AV/Rust parity remain untested.

## Virtual sequence lookup and raw loaded mapping (2026-10-28)

From this checkout, `C:/Python310/python.exe -B ../../work/hl2-decompiled/actor-virtual-sequences-20261028bs/verify_static.py` passes11 exact unchanged pass14 identities,7 dumpbin windows/723 instruction starts checked against PE bytes,11 selected anchors and2 direct edges. Windows do not establish complete function extents. The optional fresh Ghidra import times out at330 seconds; its diagnostics and zero-record export remain retained. REA closes with open:false/cleanup_pending:false; the temporary recovery setting is reset.

`C:/Python310/python.exe -B ../../work/hl2-decompiled/actor-sequence-content-20261028bt/verify.py` independently verifies5 owned MDLs/1392592 member bytes,1416 offline candidate entries,9 selected descriptors and9 rejection controls. Source directory/archive ranges, CRC/member hashes, includes and duplicate decision remain private. This alone is not a retail-loaded mapping.

`C:/Python310/python.exe -B ../../work/hl2-decompiled/actor-virtual-raw-20261028bw/verify.py` replays3 accepted raw graph samples/201 reads/169128 bytes through the actual collector, compares1416 group/local tuples per sample and admits9 selected tuples/8 cached descriptors against owned checksum/name/label sources. It rejects9 in-memory corruptions, including coherent-hash metadata changes, truncated table, forged output and an empty error key. Two actor acquisitions remain in one tick; the third is excluded from actor-state timing. Root group0 stays uncached; direct-root local0 `ragdoll` is separately read. Root owned44/loaded48 is observed, not a converter trace.

`C:/Python310/python.exe -B ../../work/publishing/seal-research-sequences-20261028.py verify BS BU BV BW` passes37/43/54/46 files and2/9/15/9 external bindings. `C:/Python310/python.exe -B ../../work/hl2-decompiled/actor-sequence-content-20261028bt/seal.py verify` passes8 files/7 external bindings/5 owned member ranges. BU/BV acceptance means intact rejected diagnostic inventories, not successful mapping:1/12 rejected snapshots respectively. All three native games exit0 with six checked installed settings unchanged. The raw title-card screenshot is visually inspected; no actor pose comparison. No Frida attachment, Rust tests/builds or parity test. Document diff, source-whitelist and exact staged-set checks apply. First_map_finished:false; original16 gaps/four missing bodies remain.

## Nondefault background FOV at reveal (2026-10-27)

Background preparation now copies configured FOV into inventory before the initial camera
presentation. A 75/87.3083/90-degree lifecycle test asserts the initial and ordinary fixed-tick
values agree without advancing clocks. Removing the assignment rejects the old 75-degree
initialization at configured 87.3083. Both old/new screenshot guards pass, so they are not
decisive evidence for this short transition; logs are retained in artifacts/background-fov.
validate.sh passes (1,187 Rust, 100 ignored; 27 Python; strict Clippy/fmt/architecture), as does
check_windows.sh and release packaging. NO_BUILD=1 ONLY='background_reveal coverage' python3
scripts/checks/replays.py passes at FOV 90. Interactive owner confirmation and Windows runtime
NOT TESTED. No frame-cost claim; the assignment runs only during background installation.

## Advanced weapon blur at viewport edges (2026-10-27)

All captures retain the cutout-alpha correction. Normal SMG/shotgun fire/reload captures
still show fading when their gather footprints leave the viewport. The shader skipped
outside taps but normalized both color and coverage by the requested count. It now counts
in-frame taps and uses that divisor for both; in-frame background is still included. No
exposure, reach cap, tap density, ownership rule, world/retail path or texture fetch changes.
Normal fixed SMG fire/shotgun reload bursts were inspected alongside the earlier output.

NO_BUILD=1 python3 scripts/checks/check_weapon_edges.py uses real animated geometry and
13-frame bursts. A private old-divisor control detects 6,843 pixels losing coverage. All
corrected cases report zero loss, with these peak counts proving real edge execution:

| Case | No AA | 4x AA |
| --- | ---: | ---: |
| SMG fire | 5,098 | 5,078 |
| SMG reload | 1,200 | 644 |
| Shotgun fire | 9,933 | 10,426 |
| Shotgun reload | 2,309 | 1,277 |

The private shader is restored on failure/success. Evidence: artifacts/weapon-edges and
artifacts/render-fixes. scripts/checks/validate.sh passes (1,186 Rust / 100 ignored,
27 Python, strict Clippy/fmt/architecture), as does scripts/checks/check_windows.sh;
release package rebuilt. NO_BUILD=1 ONLY='viewmodel_motion_blur coverage' python3
scripts/checks/replays.py passes both groups. NO_BUILD=1 python3 scripts/checks/check_weapon_blur.py passes all eight pistol/switch/
reload/SMG ownership cases at no AA/4x, with zero borrowed-motion and missing-coverage
pixels. Strong crowbar reconstruction and pause/still/switch/off states remain verified. No new pass/resource or CPU work; only a scalar
GPU tap count is added. Fresh FPS, Windows/other GPU runtime, every animation phase and
native comparison are NOT TESTED. Current-frame reconstruction cannot recover hidden or
offscreen source geometry/colors.

## Cutout alpha and sky-dependent fringes (2026-10-27)

The accepted Source alpha-test output retained fractional texture alpha. Setting surviving
masked fragments to opaque alpha removes background/sky bleed during later camera composition.
Flat-black probes ruled out uninitialized white MSAA samples. An isolated opaque-alpha color
comparison darkens 4,203 tree-edge pixels at 4x AA and 4,296 without AA, with no brightened
pixels. Ultra/4x shows the same static correction. The sample/cutoff/mip/filtering rules and
prepass are unchanged; original texture alpha still controls material masks.

Run NO_BUILD=1 python3 scripts/checks/check_cutout_alpha.py after release packaging. On M1 Pro/
Metal at 1024x768 its private shader probe reports 7,339 partial-alpha survivors when the
correction is removed. Corrected trees: no AA 111,920 opaque/0 partial; 4x and Ultra/4x
108,103 opaque/0 partial. Corridor fence/4x: 57,334 opaque/0 partial. Real diagnostic execution
and clean GPU logs are asserted; normal tree/fence captures are retained for visual review.
The private copy's shader is restored even on failure. Evidence: artifacts/cutout-alpha and
artifacts/render-fixes/cutout-*. No installation content or user settings are modified.

scripts/checks/validate.sh passes (1,186 Rust / 100 ignored; 27 Python; strict Clippy/fmt/
architecture), as does scripts/checks/check_windows.sh. Other GPU runtime, Windows runtime,
all resolutions/maps, native visual parity and new FPS measurements are NOT TESTED.

## Background camera handoff regression (2026-10-27)

The old install frame exposed the player spawn view; the next fixed tick enabled the
logic_auto-authored menu camera. A temporary install-time capture reproduced a 532,602-pixel
change at threshold 35 versus the settled 1024x768 frame. Ordinary post-tick bursts missed
this frame. The production diagnostic capture now saves -installed.png whenever --capture
is requested, with no extra capture work in ordinary play.

Due zero-time background map-spawn I/O and the shared scripted-view resolver now run before
loading is dismissed. Unit tests prove immediate camera setup, unchanged clocks and preserved
nonzero output delays. Packaged background_reveal measures 2,931 changed pixels (0.37%,
animated details), below its conservative 5% guard; inspect both captures alongside assertions.
The old captured output fails that guard (67.7%). Evidence: artifacts/render-fixes and
artifacts/replays/background_reveal*.png.

scripts/checks/validate.sh passes (1,186 Rust, 100 ignored; 27 Python; strict Clippy/fmt/
architecture), as does scripts/checks/check_windows.sh. Both owned campaign submenu tests
pass. NO_BUILD=1 ONLY='background_reveal submenus return_menu coverage' python3
scripts/checks/replays.py passes all four groups. Release package rebuilt. Initial test
compilation rejected mixed Bevy/portable vector assertions; corrected to coordinate arrays
and all final checks pass. Windows runtime, native comparison and full campaign NOT TESTED.

## Chapter/rendering branch integration (2026-10-27)

Merged chapter UI/loading, commentary/movie playback and HUD alignment with the four-tier
blur and M1 Pro/Metal rendering policy. scripts/checks/validate.sh passes: 1,184 Rust tests,
100 ignored; 27 Python tests; strict host Clippy, formatting and architecture. The Windows
target check, release packaging and owned startup stub test also pass.

Packaged command: NO_BUILD=1 ONLY='chapter_selection return_menu submenus commentary video
motion_blur_options viewmodel_motion_blur coverage' python3 scripts/checks/replays.py.
Seven groups pass initially; motion_blur_options fails because its stale Video-tab pixel
lands outside the tab after incoming font/layout changes. Replace that click with existing
Tab/Right navigation and assert Video, VideoAdvanced and Advanced-without-Ultra states.
The focused NO_BUILD=1 ONLY='motion_blur_options' rerun passes, completing all eight groups.
Retain the failed report/capture and run logs under artifacts/merge-ui-chapters. No runtime
behavior was changed to satisfy the fixture. Inspect the chapter dialog capture alongside
report assertions; captures do not prove transient loading frames or native parity.

Windows runtime, fresh interactive FPS, other GPU performance and ordinary full-campaign
playthrough are NOT TESTED in this integration. Prior performance figures remain historical;
this merge adds no measured performance claim.

Repeated native qualification defaults to three Enabled/Advanced pairs per scene, with
order reversed in the middle pair. Report every iteration, paired cost ratios and median/
minimum/maximum frame means and p95/p99 values. Medians smooth ordinary noise; known
interference remains flagged rather than averaged away. The raw evidence is never hidden.

## Wrap-up validation and tier split (2026-10-27)

validate.sh passes 1,143 Rust tests (92 ignored), 27 Python tests, strict Clippy, formatting
and architecture. check_windows.sh passes strict cross-target Clippy; Windows runtime is
not tested. Owned blur labels resolve. GPU counters verify Enabled has no reconstruction,
Advanced has weapon-only reconstruction and Ultra has both. Existing saves and console
master resets are tested. Eight normal weapon surface cases before the label split (same weapon algorithm) and final
ONLY="viewmodel_motion_blur coverage" replays pass. No user-launched app is closed.

Native idle frame budgets pass for new Advanced, but pressure flags leave qualification
provisional. Ultra still fails the strict budget. Priming, cold/failed and every measured
run are retained; no threshold is loosened. Historical full-blur Advanced series are now
Ultra. Final-tier Ultra projectile/world suite and interactive FPS remain untested.
The cooperative archive holds the GPU serial comparator/canary; both kernels were rejected
for Metal cost and are not active in the preferred build. The normal fragment path remains.

## Known-workload preflight and main-depth probes (2026-10-27)

The native guard saves each .preflight.json before launch. Known other games or compiler
processes in the current baseline abort the batch before invoking a game; moderate CPU/GPU
utilisation alone does not. Unknown counters do not establish idleness and still fail later
resource qualification. A workload beginning during a run remains flagged in its retained
samples. No automatic retry, data removal or threshold change is introduced. Twenty-five
Python tests include a busy-baseline case proving saved evidence and no game launch.

The main-depth candidate passes check_world_blur.py and all eight check_weapon_blur.py
cases (no AA/4x). Normal camera/lamp images were inspected. Full validate.sh passes 1,136
Rust tests (92 ignored), 23 Python tests at that point, strict Clippy, fmt and architecture;
the later harness checks raise the Python total to 25. The active-camera bookkeeping
refinement passes eleven bloom tests and host/Windows-target strict Clippy. These are
packaged Metal image and cross-compilation checks, not Windows runtime validation.

Native attempts main-depth-repeated and main-depth-isolated are retained separately. The
former overlaps another replay; only this task's harness/children are stopped. The latter
passes idle budgets with two comparable pairs and one memory-mismatched pair, then refuses
a compiler-contended preflight. Three pairs across all scenes, the broader crowbar replay
and interactive FPS are not qualified. After two interrupted attempts, further timing waits
for an exclusive window instead of launching more known-contended batches.

## Repeated direct-colour candidate (2026-10-27)

NO_BUILD=1 BLUR_LABEL=direct-sources-repeated BLUR_RUNS=3 python3
scripts/checks/check_blur_performance.py completes eighteen runs. All have valid GPU
completion bounds and zero rendering/wait errors; the overall performance guard fails.
Three swing pairs are resource-comparable and consistently fail both budgets; idle/turn
pairs retain their interference flags. All iterations remain in the named ignored evidence
directory, with source/package identities and resource-report.md. The direct-colour world
GPU probe passes; no interactive or Windows runtime qualification is claimed. Source is
preserved on codex/experiment/blur-direct-colour-sources. The main-depth follow-up is a
separate archived candidate, not implicitly qualified by these earlier captures.

## Headless GPU completion and settled baselines (2026-10-27)

Headless --profile runs use a two-marker ring in the host render graph. Completion markers
follow render submission; the oldest marker is awaited before reuse, bounding GPU render
submission without serialising every CPU frame. Reports expose submitted/observed-completed
frames, maximum pending fences, wait time and errors. The native guard requires a limit of
two, at least 100 observed completions and zero errors. No marker or wait is installed for
ordinary or interactive runs. Empty submissions add no render pass or callback allocation.

A native six-run batch exercises the limiter. Swing driver-managed memory averages about
2.23 GiB versus 4.40 GiB in the earlier unpaced resolved-world run; these are aggregate
counters. Marked waits are GPU backpressure, not render-pass timing. Pre-pacing headless
FPS reports measure produced-frame cadence and cannot alone establish GPU throughput.
The limiter retains CPU/GPU overlap; isolated overhead and native Windows/Linux are untested.

The sampler's first reading is retained as a primer, excluded from baseline means. It can
contain the previous game's GPU load while CPU counters have no initial delta. Subsequent
samples prefer a quiet baseline for up to five seconds; all baseline history is saved.
Resource comparison remains the committed matched-input protocol: stable moderate load is
comparable, while hardware differences, material shifts and known interference/pressure
remain flagged. A short-lived experimental requirement for total quietness is removed;
earlier files keep their original flags. No frame-time threshold is loosened.

## Hardware-aware benchmark evidence (2026-10-27)

The native blur guard writes per-run `.environment.json`, `resource-report.md`, package hashes
and source identity. `BLUR_LABEL` selects a simple directory label under the ignored evidence
root; `BLUR_TELEMETRY_INTERVAL` defaults to one second. Frame windows are epoch-aligned after
warm-up, retain 128 completed windows plus the partial tail, and report dropped windows.
The helper asserts aligned frame counts when no windows were dropped. Resource/output ratios
use that same retained window. No per-frame allocation or file access is added to the game.

Live host sampling is currently macOS-only: aggregate CPU ticks, process CPU time/RSS,
IOAccelerator utilisation and GPU-managed system-memory counters, VM pages and pressure.
CPU idle and driver GPU headroom are occupancy proxies, not available FLOPS. RAM availability
is free+inactive+speculative pages; purgeable pages are not added again. Apple Silicon uses
one unified pool, so dedicated VRAM availability is null. GPU counters are system-wide;
multiple ambiguous accelerators and unsupported platforms leave metrics unavailable.
Thermal limits are recorded where the OS supplies them; missing clocks/limits are unknown.

Qualification retains the existing mean/p95 thresholds. It also flags builds/other games,
pressure/pageout/swapout changes, unavailable samples, hardware mismatches, material baseline
memory differences and baseline CPU/GPU changes over 10 percentage points. These criteria
are declared before measuring; resource pressure caused by Advanced remains a regression
cost, not a reason to excuse the rendering. All cases are collected even when one fails.
Within-run Pearson correlations require six aligned windows; constant/insufficient inputs
produce null. No significance test, causal claim or cross-GPU compute-efficiency claim is
made. Sampler CPU accounting includes its child commands; a sample containing a game exit
is excluded from that accounting. Actual isolated FPS overhead is not tested.

The first six-run native batch and the sampler-accounting run complete without render errors,
but all scene pairs fail qualification. Evidence is in artifacts/blur-performance-regression/
environment-loaded and environment-observer. The latter detects competing builds instead of
silently treating a later retail slowdown as renderer cost. See docs/performance.md.

## Native-resolution blur performance guard (2026-10-27)

`NO_BUILD=1 python3 scripts/checks/check_blur_performance.py` uses a copied muted package,
owned d1_trainstation_02 content, 3456x2168 / 4x MSAA / HDR None / VSync off. It never edits
the user's package settings. Idle, continuous yaw turns and repeated crowbar swings are
paired between retail Enabled and Advanced. Each report must show the requested internal
viewport and at least 100 post-warm-up measured frames. Defaults can be changed with
BLUR_WIDTH, BLUR_HEIGHT, BLUR_AA and BLUR_RUNS; altered workloads do not qualify the owner's
native-resolution case. Do not overlap GPU runs with other games, builds or image analysis.

Acceptance thresholds remain mean <= retail * 1.20 + 0.25 ms and p95 <= retail * 1.25 +
1 ms. These are regression guards, not FPS guarantees; the current renderer fails them.
A failing crate does not prevent these opt-in owned checks from being run separately.

The --profile frame histogram starts after 120 warm-up frames. Percentiles are conservative
1 ms bin upper bounds; the overflow bin returns the exact maximum, retaining hitches above
255 ms. Maximum is exact. Ordinary-play percentile/max fields are null and collection is
skipped. Unit tests cover these boundaries and the ordinary-play/warm-up gates.

Encoder-boundary GPU timestamp experiments on Metal return zero durations for every blur
span. Those values are unavailable measurements, not evidence of zero GPU cost. The
experiment was removed; existing CPU command-encoding spans must not be called GPU timings.
The separate single-sample camera and resolved-motion cache experiments also failed the
native idle budget and were removed. Full investigation evidence remains in ignored
artifacts/blur-performance-regression and STATUS.md.

## Advanced world/projectile reconstruction (2026-10-27)

Baseline a8a050b uses camera-only retail world blur even in Advanced; a still camera gives
projectile models no independent blur. The new world path shares cached reconstruction
plumbing with the weapon path. Relative object motion comes from depth reprojection;
camera gathers use odd 17-257 densely spaced samples, and dynamic gathers extend moving
opaque/masked silhouettes while rejecting objects behind a nearer stationary surface.
Transparent smoke/glow/additive sprites do not supply independent motion vectors.

The owned isolated/muted GPU probe is `NO_BUILD=1 python3 scripts/checks/check_world_blur.py`.
Generated fixtures reuse existing grenade/RPG/bugbait inputs and recorded lamp coordinates.
It asserts live projectile state, current poses, no render errors, actual camera/object
motion at no AA/4x AA, expanded silhouettes, and absence of the Advanced world path in
Disabled/retail Enabled. Projectile error-color counts are restricted to the projected
projectile neighborhood, avoiding unrelated moving actors. Normal and diagnostic bursts
are retained in artifacts/advanced-world-blur/runs. Shader probes restore the copied shader
in finally; the owned installation and user config are untouched.

Initial probes find 1,431/1,492 moving grenade pixels, 17/13 missile pixels and 563/591
bugbait pixels at no AA/4x AA. Silhouette probes find 4,936/46/214 surrounding pixels for
grenade/missile/bugbait. These are GPU-path evidence, not native-image fidelity or proof
of every projectile/frame rate. Normal captures were inspected qualitatively; different
live bursts are not exact pose/history-aligned before/after pixel comparisons.

Rejected first composite: averaging static background along an object's ray smeared a
neighborhood of scenery. Static background now keeps its own color except for actual
foreground coverage; only moving center surfaces estimate hidden background from samples.
Rejected world-prepass depth hypothesis: plaza stippling also exists with blur/prepasses
off, so a speculative depth-bias experiment was removed. Initial Clippy type-complexity
failure was fixed with the shared view-query alias. A later turn probe found sky pixels
classified as relative object motion; zero-depth pixels now use camera-only motion and are
excluded from object tiles. MSAA samples subtract their own depth-dependent camera motion
before averaging; using the nearest sample depth for all samples falsely marked static
edges as object motion. The superseded probe batch was stopped before completion.
Reprojection now consumes the same PreviousViewData as Bevy's prepass. Persistent per-view
textures are owned directly: Bevy's one-frame texture pool cannot safely reserve retained
textures for independently activated cameras. No third-party changes were made.

Existing `viewmodel_motion_blur coverage` and standalone weapon-surface probes preserve
crowbar trails and slow pistol/switch ownership. Final local validation passes (1,127 Rust
tests, 92 ignored, 13 Python helpers,
architecture, strict Clippy/fmt), as does Windows-target Clippy. The full owned world batch
passes; the final affected MSAA, pause and normal lamp/turn cases are rerun separately
(final-extra.log), with at most 254 relative-motion pixels in the camera-only MSAA case
instead of the earlier sky-sized classification. The standalone weapon-surface suite passes
all eight animation/AA combinations with zero borrowed-motion or lost-center pixels.
Normal lamp and projectile captures inspected. Final package executable and all ten shader
hashes match metadata and the tested copies. Native Windows/Linux execution, native visual
comparison, all frame rates/resolutions, arbitrary transparent effects and ordinary campaign play are **not tested**.
Performance evidence is in docs/performance.md. The old detached worktree remains parked:
archival was rejected because the app identifies it as this chat's primary checkout;
attaching the original checkout was rejected because it is not app-managed. Work continued
in the original hl2-ui checkout without changing unrelated scratch files.

## Advanced weapon blur surface stability (2026-10-27)

The owner reports blinking/twitching on pistol and weapon-change animations in Advanced.
The original gather assigns dominant neighboring motion to covered pixels moving below one
pixel. An actual GPU diagnostic on the original shader finds up to 4,603 fully covered
pistol pixels borrowing unrelated motion. Only the postprocess diagnostic in a copied
package is changed; animation/model poses remain the owned ones. The fix always uses local
motion on covered pixels, includes the center via odd 17-97 taps, and fades reconstruction
from one to three pixels of motion. The fast trail footprint/exposure remains unchanged.

`NO_BUILD=1 python3 scripts/checks/check_weapon_blur.py` passes four animations (pistol fire,
pistol reload, switch-to-pistol draw, SMG fire) at no AA and 4x AA. Each nine-image live burst
asserts the selected weapon/animation, zero pose-bound mismatches, no rendering errors,
positive GPU diagnostic execution, zero borrowed-motion pixels and zero covered pixels
with no gathered coverage. The positive control prevents a missing/failed pass from passing
only because it drew no error color. Generated variations reuse the registered viewmodel
fixture and standard isolated/muted/background runner; no chapter runner/UI files changed.

O24 recheck (2026-11-24, M1 Pro / Metal): the default 4x replay speed reached the pistol
fire label with zero pose mismatches but all nine screenshots contained zero reconstructed
pixels. Running these bursts at normal speed restored the positive control at both AA settings.
The separate Advanced/Ultra swing at tick 107 had bloom values 0.778 and 0.664, and 39,065
pixels exceeded the RGB threshold. Delaying the attack by 400 fixed ticks at normal speed
gave bloom 0.400 in both runs and zero pixels above the original threshold of 16 in the
comparison region. Windows runtime and interactive comparisons are **not tested**.

Run this check separately from replays.py because both stage their own test package.

`NO_BUILD=1 ONLY='viewmodel_motion_blur coverage' python3 -u scripts/checks/replays.py`
passes both checks. The existing crowbar test still asserts real GPU motion at no AA/4x AA,
blur outside the current silhouette, unchanged upper world, and correct still/pause/switch/
Disabled/retail behavior. Its copied shader hooks are restored afterward.

`scripts/checks/validate.sh` passes (1,125 Rust tests, 92 ignored, 13 Python helpers,
architecture, strict Clippy/fmt); `scripts/checks/check_windows.sh` passes. Release builds
use scripts/build-bevy.sh and executable/shader hashes are checked against metadata and the
tested copy. No new runtime dependency, pass, texture or CPU animation history is introduced.
Performance evidence: docs/performance.md.

Normal live bursts/contact sheets were inspected qualitatively. Initial frame-index pixel
comparisons are rejected because request scene times differ. Matching request times also
does not fix the preceding-pose history, so these images are not exact visual-parity or
pixel-improvement measurements. One matched sharp prepass/retail sample differs by zero
pixels above threshold 2 (maximum 1); a separate unaligned frozen pair differs by 5,007 and
cannot establish/exclude a depth-prepass bug. The accepted regression instead examines the
GPU's own per-fragment motion choice. Initial contact-sheet output had a two-row header;
a correctly sized replacement supersedes it. Failure qualifications and original/fixed
captures/logs live under artifacts/advanced-blur-flicker and artifacts/replays.

Windows/Linux runtime, every weapon/animation, all frame rates/resolutions, ordinary campaign
play and native visual comparison are not tested. Advanced remains a screen-space animation
blur approximation and excludes transparent/diagnostic CPU-skinned draws.

## Retail quick-info size and horizontal alignment follow-up (2026-10-27)

The earlier vertical alignment checks did not constrain the horizontal midpoint
or native size. A new midpoint assertion fails on the previous revision: x319.274
instead of x320 at 640x480. Center the pair's bitmap bounds while preserving the
installed glyph spacing, and center the portable weapon glyph by ink width.

Retained accepted retail captures at 720p and 1080p were inspected beside the
packaged output. The 1080p capture's recorded hl2.exe, engine.dll, client.dll and
server.dll hashes all match the current owned installation. Its session closed
normally with settings unchanged. The first 1080p session had an empty module
manifest; use the second verified session for provenance. Rejected SMG-labelled
captures are excluded (they actually showed a pistol). The accepted 720p pistol
reference and verified 1080p pistol reference contain the same reticle type as
our SMG layout fixture; compare layout, not the captured weapon label.

Retail arcs are about 55x42 pixels at 720p and 85x63 at 1080p. The previous macOS
package drew 75-pixel-tall arcs at 720p: ClientScheme's macOS QuickInfo tall=50
was interpreted using Windows character-cell metrics. The local QuickInfo font
resolver now selects the installed desktop tall=28 for that raster contract.
No global platform condition or stored option is changed. The corrected emitted
bitmap bounds are approximately 57x42 and 86x63, with at most two pixels of fontdue
antialias fringe versus the visible native footprint. Tests constrain those sizes,
both axes, partial/warning geometry and all existing viewport/aspect cases.
A parser test verifies a consumer override cannot alter normal host conditions.

Reproduction uses the same commands in the section below. Workspace validation
passes (1,166 Rust tests, 100 ignored, 13 Python helper tests, strict Clippy/fmt/
architecture); Windows-target Clippy and five owned HUD tests pass. Packaged
HUD/aspect checks pass before (2/2); HUD/aspect/power pass after (3/3, 101 s).
Evidence, native module hashes, retained
failed midpoint assertion and the nearest-neighbor comparison image are in
artifacts/quickinfo-horizontal. The comparison uses retained retail captures;
no fresh native game run or exact cross-platform antialias/color equivalence is claimed.

## Quick-info and crosshair layout (2026-10-27)

The installed-resource regression fails on the prior geometry: at 640x480 the arc
bitmap center is y245.541 instead of y240. Portable SMG crosshair pixels were also
above view center; both symbol paths now center bitmap bounds independently of
text ascent. Native Windows GDI reticle placement is preserved.

```sh
scripts/checks/validate.sh
scripts/checks/check_windows.sh
cargo test -p hl2-ui hud:: -- --ignored --nocapture
NO_BUILD=1 ONLY='hud hud_aspect power_hud' python3 scripts/checks/replays.py
```

Workspace validation passes: 1,165 Rust tests, 100 ignored, 13 Python helper tests,
strict Clippy/fmt/architecture. Windows-target Clippy passes. Five owned HUD tests
pass, including health/ammo panel framing and power HUD behavior. The new layout
test checks actual emitted arc and weapon-crosshair quads across 640x480, 1280x720,
1920x1080, 1281x721, 3440x1440 and 720x1280 with all four HUD aspect settings.
Full, half-filled and warning arcs must center within pixel-rounding tolerance;
both progress pieces must meet without gaps/overlap, and both arcs stay additive.
Packaged HUD/aspect checks pass before the change (2 groups); HUD/aspect/power
checks pass afterward (3 groups, zero failures, 99 seconds). The 720p gameplay
capture was inspected: both arcs and the SMG reticle share view center. All eleven
executable/shader hashes match package metadata.
A portable font test deliberately changes ascent and checks full/split symbol
bounds at three sizes, with and without blur, including progress endpoints.

Initial failed alignment evidence is retained. The warning test initially sampled
the zero-time blink-off phase; it now uses a visible pulse phase. An unused import
after extraction was caught and fixed by strict Clippy. Evidence lives in
artifacts/quickinfo-layout. Native Windows execution, retail raster equivalence
and an ordinary campaign playthrough are not tested by these checks.

## Background-loading wait presentation (2026-10-27)

Production package `fa4a000` supersedes the interactive-during-background-load policy.
The owner still observed lag; earlier acceptance/completion tests were insufficient
latency evidence. On-demand native dispatch review now establishes menu hiding
(`InstantHideMainMenu`, menu/title alpha zero); details in gameui.md. Ordinary native
retail playback/input timing remains not tested.

`scripts/checks/validate.sh` passes: 1,145 Rust tests / 94 ignored, 13 Python helpers,
architecture, strict Clippy and fmt. `scripts/checks/check_windows.sh` passes.
Owned checks pass:

```sh
cargo test -p hl2-bevy --bin hl2-bevy native_menu_wait -- --ignored --nocapture
cargo test -p hl2-bevy --bin hl2-bevy headless_bevy_app_submenu_entry_switches_background_map_and_scene -- --ignored --nocapture
```

The native input-system check blocks arrows/Enter/Escape during the wait, then allows
opening, selecting and starting a chapter after completion. The actual asynchronous
worker test attempts chapter opening while a worker owns its consumed request and
asserts the menu is hidden, input is gated, the load remains alive, and scene replacement
completes (10.59 s). Unit tests cover success and failure restoring access, direct
activation, Escape, hidden-window canvas rendering, preserved chapter selection, and
shared card-browser occlusion cancelling held activation. Background request safeguards
remain independently tested. No English UI literal or new dependency was introduced.

Build with scripts/build-bevy.sh. Eleven executable/shader hashes match package metadata
for fa4a000. Packaged checks use a private copy and default config:

```sh
NO_BUILD=1 ONLY='return_menu submenus chapter_selection menu_options coverage' python3 scripts/checks/replays.py
```

Transient capture limitations are retained rather than counted as passing evidence.
The burst capture experiment skipped the loading interval because diagnostics/capture
counters stop while simulation is loading. It recorded the loading-request label with
menu.visible=false and subsequent restored controls, but its images are not screenshots
of the wait state. The controlled attached windowed launch loads an owned map through
map_background; its report also records false at request and true after completion.
Computer use could not bind the unbundled binary as an app (Invalid app; absent from
inventory), so no native wait-screen screenshot was obtained. No further capture retry
was made. Headless canvas-quad comparisons verify hidden rendering; packaged restored
browser captures provide visual restoration evidence. Final physics/GPU installation
can still hitch. Native Windows/Linux execution and end-to-end retail UI latency are
not tested here.

Evidence in artifacts/chapter-loading-gate: validate.log, windows.log, ui-tests-final.log,
toolkit-tests.log, native-wait.log, owned-wait.log, build.log, package-hashes.json,
replays.log, wait-burst-report.json and retained burst PNGs/log, window-wait-report.json
and log. Initial compile/test assumptions and their corrections are retained in ui-tests.log.
All five groups pass, zero failures, 270 s. Restored return-menu and Episode Two
browser captures were inspected and copied alongside their reports; both report
menu.visible=true and NewGame after loading. The burst and controlled windowed
reports record menu.visible=false at the request and true after successful completion.

Three isolated alternating prior/current browser pairs compare package 6019af3 with
fa4a000: 18.693/18.743 ms mean frame, HUD CPU 0.1550/0.1581 ms. Run ranges overlap
slightly; a 0.051 ms difference is not isolated causal evidence. No added render pass
or frame asset access. Details and reproduction in performance.md.

## Dialog occlusion and background loading (2026-10-27)

Runtime checkpoints: `5a70c90` (dialog/request lifetime), `6019af3` (resource reuse
and rapid switch back). Full `scripts/checks/validate.sh` passes: 1,143 Rust tests,
94 ignored, 13 Python helper tests, strict Clippy/fmt and architecture. The
architecture baseline shrinks for the asset loader/file and campaign poll.
`scripts/checks/check_windows.sh` passes against final source; native Windows/Linux
execution is not tested here.

Owned-content checks:

```sh
cargo test -p hl2-bevy --bin hl2-bevy native_chapter_input -- --ignored --nocapture
cargo test -p hl2-bevy --bin hl2-bevy headless_bevy_app_submenu_entry_switches_background_map_and_scene -- --ignored --nocapture
```

Both pass. The first drives the actual per-frame Bevy keyboard input system while
simulation is marked loading: arrow selection responds, Escape waits for release,
closing preserves background work, reopening and Enter release submit a chapter
with foreground loading. This is a controlled headless input-system check, not
an OS event-latency measurement. The second decodes and installs actual Episode
One/Lost Coast background worlds asynchronously and checks scene replacement.
It now opens chapter selection after the actual worker consumes the pending flag,
changes selection, closes on Escape release, verifies the load remains active, and
then checks successful completion and scene replacement. This strengthened test
passes in 11.30 s; final local/Windows strict Clippy and fmt also pass.
Unit regressions cover the return confirmation's lifetime, queued/active load
kinds, background result supersession/coalescing, foreground presentation, stale
failure and rapid return to the already installed background without reloading.

The old packaged build reproduces the reported rectangular hole after gameplay,
return confirmation, background completion and reopening chapter selection.
The revised return-menu fixture includes that sequence and asserts the final
browser/game identity and absence of an active confirmation. Captures and reports
are under artifacts/chapter-bugs: return-before and return-after (with suffixes).
The first baseline attempt selected no keyboard row and is retained as
return-before-rejected-no-selection; it is not visual evidence of the fix.
Initial native-input test failures incorrectly used press activation and expected
selection to survive reopening; corrected to release activation and reset-on-open.

The final release package is built with scripts/build-bevy.sh; executable and ten
shader hashes match build-bevy-info metadata for `6019af3`. Initial fix/resource-reuse
package: `NO_BUILD=1 ONLY='return_menu chapter_selection submenus menu_options coverage'
python3 scripts/checks/replays.py` passes five groups, zero failures, 290 s. This
includes all four campaign chapter previews/selected-map launches. After the final
rapid-switch reuse helper, committed package `6019af3` passes
`NO_BUILD=1 ONLY='return_menu submenus coverage' python3 scripts/checks/replays.py`:
three affected groups, zero failures, 111 s. Return capture is intact and inspected;
no dialog rectangle is cut out. Performance evidence is in performance.md.

Evidence: artifacts/chapter-bugs contains validate-resource-reuse.log,
windows-test-final.log, clippy-test-final.log, fmt-final.log, native-input-resource-reuse.log,
owned-browser-during-worker.log, replays.log, replays-final.log, package-hashes.json,
return-before/return-after captures/reports/logs and timing outputs. Retail findings
and verification limits are in gameui.md; static exports do not prove native loading
input responsiveness or establish zero-hitch loading in either implementation.

## Chapter selection (2026-10-27)

Source implementation: `56717d2`; single-chapter containment fix: `da289c2`;
reusable toolkit extraction: `7171e3f`.
Research/design: `7db0bbf`; findings and limitations: [chapter-selection.md](chapter-selection.md).

Commands (no installed files are changed):

```sh
scripts/checks/validate.sh
scripts/checks/check_windows.sh
cargo test --locked -p hl2-ui owned_chapter_catalogs -- --ignored
scripts/build-bevy.sh
NO_BUILD=1 ONLY='chapter_selection coverage menu_options submenus' python3 scripts/checks/replays.py
```

The final local run passes 1,135 Rust tests with 93 ignored, 13 Python tests,
architecture, strict Clippy and formatting. Strict Windows-target Clippy passes;
Windows native execution is **not tested**. The explicit owned-install test passes:
15/5/7/1 selectable entries for base/Episode One/Episode Two/Lost Coast, complete
localized titles and thumbnail coverage, correct first/last map and installed
Play controls. VFS fixtures verify own loose/custom/archive enumeration, exclusion
of inherited/embedded configs, and MOD-scoped reads even with embedded collisions.

Input/model tests cover numeric/suffix sorting, malformed/missing-map configs,
Episode Two recap syntax, pointer press/drag-off/back/release selection, release
activation with game identity, arrow paging/clamping, focus/Cancel, portrait frame
fit, Escape-on-release, preserved menu/background and input during background
loading. Canvas regressions assert native-size thumbnail sampling and containment
of the single-card layout. The toolkit owns five browser tests (121 total); hl2-ui has 302 passing tests/15 ignored.

The first packaged round passed submenus, chapter-return backgrounds, chapter
selection and non-modal Options (4 checks/305 s). All four selected chapters loaded,
but its stretched-thumbnail captures were rejected. SDK ImagePanel confirmed
native-size clipping; corrected images were inspected. A second round passed
base/Episode One/Episode Two pointer/cancel/load checks and coverage, but Lost
Coast's fixture clicked Cancel using wide-dialog coordinates. The failure and
images were retained, the pointer coordinates corrected to its own layout, and
visual inspection additionally found overwide decorative separators. The fix
centers a single card and sizes those rules using the authored frame inset.

Final committed package (`7171e3f`) passes submenus, chapter_selection, menu_options
and coverage: 4 check groups, zero failures, 199 s. The chapter group runs four
browser previews plus four actual chapter loads. It asserts opening does not start
gameplay; Cancel/reopen preserves the background; all titles/thumbnails are available;
9a sorts correctly; pointer selection and Start use the correct chapter and game;
load completion reaches Gameplay with no loader failures:

| Game | Selected chapter | Verified loaded map |
| --- | --- | --- |
| Half-Life 2 | 2 | d1_trainstation_05 |
| Episode One | 2 | ep1_citadel_03 |
| Episode Two | 2 | ep2_outland_02 |
| Lost Coast | 1 | d2_lostcoast |

All four final browser captures were inspected after the resource/containment fixes;
post-extraction comparison changes zero of 139,040 opaque thumbnail pixels across
ten sampled image interiors (all four games). Geometry/input behavior is covered
by the toolkit tests; transparent/background pixels are excluded from that comparison. Captures still
show unfinished world/material rendering; UI validation does not establish complete
background-map fidelity. Eleven package executable/shader hashes match the build
metadata. Replays use a muted/background copy with default settings, leaving the
normal package's settings and owned content untouched.

Retained rejected evidence: artifacts/chapter-menu/rejected-stretched,
rejected-pointer-coordinates and rejected-single-chapter. Final check logs:
validate-toolkit.log, windows-toolkit.log, owned-toolkit.log, replays-toolkit.log
package-hashes-toolkit.json and toolkit-thumbnail-comparison.json under artifacts/chapter-menu. Final performance
evidence: [performance.md](performance.md). Native desktop comparison, Windows/Linux
runtime, other UI languages and an ordinary campaign playthrough remain **not tested**.

## Selected LookAt registration, passive requests and animation fields (2026-10-27)

From this checkout, `C:/Python310/python.exe -B ../../work/publishing/seal-research-lookat-20261027.py verify BN BO BP BQ` passes closed inventories of46/122/93/18 files,7/15/13/4 external bindings and one bounded installed-content range for BP. It verifies only retained files/ranges; it does not rerun collectors. Historical BJ/BK/BL/BM seals still pass, including the failed BL diagnostic.

`C:/Python310/python.exe -B ../../work/publishing/verify-selected-lookat-static-20261027.py` checks14 BN +8 BQ exact baseline/original bodies against unchanged pass14/retail identities, six Ghidra body ranges totaling2480bytes/818 instruction starts,17 field anchors and21 actual-citizen ancestry entries. Six additional curve anchors verify member offsets and packed10-byte indexing. Two Ghidra pseudocode texts match after whitespace normalization; four do not. This is bounded static verification, not native execution or semantic parity.

Within private BO, `C:/Python310/python.exe -B verify.py` passes505 contiguous records/198 complete pairs/7483 raw reads/1750776 raw bytes, two JSON/two binary chunks, no probe errors/drops/open calls,26 observed prefixes and a closed finish witness. Fresh epoch begins at seq17. Selected callback seq289 registers the genuine citizen with low8 returns1 and count5 ->6;27 ProcessLookAt/AddLookTarget/request-helper chains update the player handle with duration float32(0.1), ramp0 and importance0.000181373..1. Eighty-five raw vector snapshots pass; the selected scene record is absent at the final snapshot. The actual observer source passes24 deterministic controls before native load. An earlier summary-variable shadow printed5 ->1 despite correctly checking5 ->6; its draft/report remain explicitly rejected.

Within private BP, `C:/Python310/python.exe -B verify.py` accepts5573/5687 samples, checks124721 raw-read occurrences/20272960 bytes and retains109 tick-crossing/five reload exclusions. Maximum measured acquisition gap0.5251283s; normal180-second deadline ends sampling. Actual loaded descriptor admission checks sequence/cycle/rate,24 nested pose floats and parent proxy. Eighty-seven rows retain the selected event;27 distinct coincident player requests corroborate duration/ramp/importance. Five packed curve points and default257 remain identical; all five loaded values match float32 reciprocal multiplication, with four one-step differences from rounded division. This is not a restore-instruction trace. `C:/Python310/python.exe -B check_controls.py` passes its positive control and rejects11 in-memory corruptions without changing retained files.

Private BR adds read-only `C:/Python310/python.exe -B verify.py verify`: 20 retained files/three external bindings, three exact bodies, seven byte anchors and direct PE checks of531 dumpbin instruction starts. The byte-bound reciprocal constant, event+curve caller, unsigned-byte conversion and MULSS explain all five BP values, including four one-step rounded-division differences. A no-match literal query and rejected first reference remain retained. Python310 lacked the proposed Capstone decoder; its pre-seal failure is preserved and no second-decoder agreement is claimed. This is static evidence, not an observed loader invocation.

Actor/controller generation, clocks and vector contents are bracketed/rechecked; single target-entry reads do not establish globally atomic target lifetimes. Source flags, callbacks, requests, numeric animation fields and final pose remain separate evidence levels. Both new owned native processes exit0/settings unchanged; Frida/Ghidra sessions close and owned process inventory is empty. Final gaze, included-model clip mapping, overlay/flex/root/final pose, audiovisual fidelity, ordinary first-map completion and Rust parity are not tested. No Rust tests/builds apply to this documentation-only milestone.

## File recorder, opening tuples and passive timing control (2026-10-27)

`C:/Python310/python.exe -B ../../work/publishing/seal-research-recorder-20261027.py verify BJ BK BL BM` passes four closed inventories:309/121/85/89 files and0/19/1/3 external bindings. BL is a sealed failed diagnostic, not a successful control. BJ's verify.py/verify_variants.py/check_controls.py check30,002 records,15,000 native fixture pairs,90,000 raw reads and16 negative controls. Fixture medians: baseline0.01036us, empty hook0.518us, hex recorder1579.996us, binary recorder198.167us per call; these are not native HL2 performance measurements.

BK/verify_trace.py checks388 records/134 pairs/5,030 raw reads/1,397,556 bytes, whole-file envelopes and a closed finish witness with no drops/open calls. Starting at seq83 checks the disclosed fresh-map epoch:306 records/108 pairs/4,017 reads/1,102,760 bytes. compare_authored.py matches39+11 exact event tuples, including the combined-disabled LookAt; check_controls.py rejects10 corruptions. Actual observer source passes19 offline scope/generation checks before native load. No callbacks or missing prefixes are manufactured from a provider summary.

BM/verify.py accepts4,138 of4,143 samples, checks62,710 reads/15,072,408 bytes and preserves five null-slot reload exclusions. Maximum measured acquisition gap0.348107s. G-Man playing rises within[10.2299995,10.2600002] and clears[70.4249954,70.4550018]; endline rises[93.1650009,93.1949997] and clears[98.3549957,98.3849945]. Three instrumented callback/state milestones fit those brackets. Endline output completion occurs while playing1; BK ends before that run clears playing. These are non-atomic raw-state observations, not a full timing-fidelity or hook-overhead result.

All three owned native processes close with exit0 and unchanged checked installed settings; the Frida session closes and process-specific audio finishes. BK's finalized129.97s stereo44100Hz waveform is nonzero; no dialogue listening/identity/mix fidelity was tested. No Rust tests/builds apply to this documentation milestone. Original16 gaps/four missing scene procedures and first_map_finished:false remain.

## Windows unit-test portability (2026-10-26)

Contributor kvalls reports three failures on Windows 11 at 4405064 using
`cargo test --workspace --locked --no-fail-fast`. The fixes gate the macOS-specific Retina
assertion, defer installation/setup/output effects until after flag parsing, and normalize
CRLF in the cvar golden comparison. Local validation and CI now use --no-fail-fast.

`scripts/checks/validate.sh` passes: 1,125 Rust tests, 92 ignored, 13 Python tests,
architecture, strict Clippy and fmt. `scripts/checks/check_windows.sh` passes. Parser tests
supply Config directly and assert unresolved installation requests, background override,
setup conflict validation and noninteractive flags. The initial compiler run exposed three
campaign test callers of the old API; they now share an explicit fixture-startup helper.

The actual cvars.golden was changed temporarily to 626 CRLF lines, then
`cargo test -p hl2-ui --locked every_cvar_matches_its_golden_transcript -- --nocapture`
passed. A finally block restored the original file bytes and verified its SHA-256; the
fixture has no source diff. Evidence: windows-crlf-golden.log/windows-crlf-fixture.json.

`scripts/build-bevy.sh` rebuilds the release package. Muted, background
`NO_BUILD=1 ONLY='bg_compare hud coverage' python3 -u scripts/checks/replays.py` passes:
default/menu startup across the four installed games and direct-map HUD startup. An explicit
missing installation with --no-setup --background --frames 30 exits 1 with an installation
error and no setup-window launch. Eleven executable/shader package hashes are verified.
Logs/reports are under artifacts/pr-readiness and artifacts/replays. The startup split adds
no per-frame work or render pass; no new frame-time comparison is needed.

Windows execution and the new Windows CI run are not tested locally. Cross-target Clippy,
macOS unit execution and CRLF simulation are distinct evidence and are not a Windows pass.

## PR readiness and automatic target maintenance (2026-10-26)

Runtime baseline 4405064: `NO_BUILD=1 JOBS=2 python3 -u scripts/checks/replays.py`
passes all 102 default background/muted checks (30 UI/rendering, 72 gameplay/coverage),
zero failures in 1,730 seconds on macOS/Metal. All eleven original-package and tested-copy
executable/shader hashes match afterward. Portrait Options and orange/cyan stacked tooltip
captures were inspected without clipping or incorrect panel spacing. An earlier interrupted
run stopped after two passing checks and is not counted as a full-suite pass.

`python3 -m unittest discover -s scripts/checks -p 'test_*.py'` passes 13 checks: three image
helpers, four cache/launcher cases and six locking cases. Cache fixtures cover workspace-only
incremental/dependency deletion, profile retention and dry-run bytes. Stubbed POSIX launches
cover default cleanup, --no-clean, rebuild/debug and --no-build, including game arguments.
The original regression fixture reproduced missing dependency-cache bytes; its initial
launcher marker leaked between subtests and was corrected before accepting results.

An isolated real Cargo 1.99 project proves both directions of exclusion. Cargo reports
waiting for a file lock while cleanup holds profile locks. After release its build script
signals readiness and waits for a test gate; stale cleanup skips without deleting candidate
bytes while Cargo holds its lock. After Cargo exits, cleanup removes only the old workspace
fixture. Other tests cover shared debug/release lock contention, partial-lock release,
exceptions during pruning, missing locking support and network/unknown filesystems.
No actual project Cargo cache is pruned. The POSIX-specific cases are skipped on Windows.

The lock contract was checked against [Cargo's profile layout](https://doc.rust-lang.org/stable/nightly-rustc/cargo/compiler/layout/index.html)
and [its compatibility-lock implementation](https://doc.rust-lang.org/stable/nightly-rustc/src/cargo/compiler/layout.rs.html).
Exclusive .cargo-lock guards coordinate with the installed Cargo build. Cargo can omit
locks on network mounts, so pruning is restricted to recognized local filesystems.
Rejected probes: BSD stat format strings returned file metadata; disk-management services
were unavailable; Python statvfs exposed no local-mount flag. Native Darwin statfs, using
its verified 64-bit record, identifies the tested filesystem as APFS without those services.
The first filesystem guard rejected APFS and failed four tests; the corrected native probe
passes the complete suite. Linux uses its filesystem-type probe but lock integration there
is not tested in this session.

The first full validation attempt failed `installed_maps_list_every_games_loose_maps_once`:
an unexpected `test` map from another fixture appeared. Timestamp-only directory names can
collide between parallel tests. Installation fixtures now reserve paths with exclusive
create_dir and retry suffixes. A deterministic identical-nonce test checks independent bytes
and drop lifetimes. This changes only test code; production asset loading is untouched.
The subsequent full suite passes; the failed log is retained alongside the final run.

`scripts/checks/validate.sh` passes: 1,123 Rust tests, 92 ignored, 13 Python helper tests,
architecture, strict Clippy and formatting. `scripts/checks/check_windows.sh` passes.
`bash -n launch-bevy.sh scripts/clean-target.sh scripts/checks/validate.sh` and
`git diff --check upstream/main` pass. CI runs the Python helper suite as well.
README describes default auto-clean, --no-clean and safe skipping; other capability claims
were corrected in place without a feature history. No game/shader payload changed, so no
additional gameplay rebuild/replay or frame-time comparison was run. Windows PR CI remains
a merge gate. Evidence: artifacts/pr-readiness (helper/validation/Windows logs, full runtime
replay log and pre/post package hashes).

## Stronger Advanced weapon blur (2026-10-26)

`scripts/checks/validate.sh`: 1,122 Rust tests pass, 92 ignored; three Python image-reader
checks, strict Clippy, formatting and architecture pass. `scripts/checks/check_windows.sh`
passes. `scripts/build-bevy.sh` refreshes the package; eleven executable/shader hashes are
verified. The gameplay-resource cleanup regression now also asserts depth prepass removal.

`NO_BUILD=1 ONLY='viewmodel_motion_blur coverage' python3 scripts/checks/replays.py` passes.
The updated sharp control bypasses only reconstruction. Accepted comparison: 19,226 changed
weapon-region pixels above threshold 2, zero upper-world changes. A new GPU diagnostic,
using actual weapon depth and nonzero integrated coverage, colours only blurred pixels
outside the current silhouette: 13,316 pixels. This prevents an interior-only filter from
passing. No-AA/4x-AA motion, settled/pause/switch/Disabled/retail Enabled and zero pose
mismatch assertions pass. Copied-package shader hooks are restored in finally blocks.

Prior cbe521b and current packages also run the same live fixture ending at tick 102 with
`--capture-live --capture-burst 12`. Their first four burst scene times match exactly:
1.545, 1.575, 1.590, 1.605 seconds. Captures show a continuous streak rather than a sharp
outline during the fast section, and clear as the weapon leaves view/settles. These are
controlled authored inputs, not an ordinary playthrough or native comparison.

Evidence: artifacts/viewmodel-blur-strength/live.py, live.input.json, live-times.json,
prior/current live PNGs/logs/reports, retained normal/sharp/coverage captures and timing data.
The first live burst had no info-level timestamp logs; timestamped reruns supersede it.
Two rejected image-analysis assumptions expected a stationary upper crop and at least six
changing weapon frames. The fast weapon can cross that crop and leave the view after four
visible transitions; those assumptions are invalid. Matched-time visual inspection and
controlled same-pose coverage diagnostics provide the accepted evidence instead. Details
are retained in rejected-live-assumptions.json. A timing round that overlapped that image
analysis is rejected and replaced; see docs/performance.md.

Initial private helper visibility and a 104-line function failed checks; the helper scope
and pipeline factory were corrected before validation. Windows/Linux runtime, every weapon/
reload, all frame rates/resolutions, native visual comparison, transparent effects and
diagnostic CPU-skinned blur remain **not tested**. Straight-line current-frame reconstruction
approximates curved movement and cannot reconstruct hidden/offscreen geometry.

## Motion blur Advanced / viewmodel animation (2026-10-26)

`scripts/checks/validate.sh`: 1,122 Rust tests pass, 92 ignored; three Python image-reader
checks, architecture, strict Clippy and formatting pass. `scripts/checks/check_windows.sh`
passes. Owning tests exercise history warming/reset, three dropdown states, invalid picks,
old boolean saves, Advanced round trips and retail console-command behavior. A minimal
Bevy app regression verifies existing blur/prepass components are removed when gameplay
resources disappear. The owned
`cargo test -p hl2-ui owned_motion_blur_advanced_token --locked -- --ignored --nocapture`
verifies installed Disabled/Enabled/Advanced text. The initial token search found that
GameUI_Advanced means Lock; the implementation uses verified GameUI_SettingAdvanced.

Packaged, muted checks: `NO_BUILD=1 ONLY='motion_blur_options viewmodel_motion_blur
flashlight_shadows flashlight_viewmodel options_status lamp_emission coverage' python3
scripts/checks/replays.py`. Checks run separately against copies of the release package;
see recorded checkpoint results. The dropdown is selected through real pointer/keyboard
input, visually inspected, applied and read back from saved settings. Its preview is
`artifacts/replays/motion_blur_selected.png`.

The crowbar fixture releases the selection lock before attacking, asserts a miss animation
and a fixed player view, then captures the swing and four following frames. A shader control
bypasses only weapon reconstruction; moving-weapon pixels change while the upper still
world is identical. A separate diagnostic colour after the one-pixel velocity threshold
proves actual GPU-skinned movement at no MSAA and 4x MSAA, restricted to the lower weapon
region. Settled poses, pause, switching, Disabled and retail Enabled have no stale vectors.
Diagnostic edits affect only the copied package and are restored in finally blocks.

Rejected evidence is retained under artifacts/viewmodel-motion-blur: separate material
uniforms exceeded Metal vertex bindings with previous-pose skinning; a single shared
buffer fixes it without third-party changes. The initial attack fixture retained the
selection lock; an initial report assertion used a nonexistent player.eye field. A
coverage run overlapped addition of a new registered fixture. Packing renamed two test
shader hooks; corrected hooks are asserted against the actual shader before rerunning.
An early recommendation initializer and profiling-span borrow also failed compilation;
subsequent complete checks pass. These are not accepted captures or measurements.

Windows/Linux runtime, every weapon/reload, native visual parity and transparent/diagnostic
CPU-skinned weapon blur are **not tested**. Screen-space reconstruction does not expand
silhouette coverage. Advanced is an owner-requested extension; SDK viewrender.cpp applies
retail camera blur before DrawViewModels.

## Options platform visibility and development hints (2026-10-26)

Owning checks: `cargo test -p hl2-ui --locked`, `cargo test -p source-ui --locked` and
`cargo test -p hl2-ui owned_options_support_resources --locked -- --ignored --nocapture`.
The owned-resource check inspects actual layout visibility, disabled controls, associations
and help tokens, and searches installed localization resources for development-report text.
No matching installed development text was found; new text uses HL2RS_ placeholders.

`scripts/checks/validate.sh`: 1,118 Rust tests passed, 91 ignored; 3 Python capture-reader
tests, architecture, strict Clippy/fmt pass. `scripts/checks/check_windows.sh` passes.
`scripts/build-bevy.sh` refreshes the release executable, shaders and metadata; all nine
package hashes match. Source-ui tests cover panel order/spacing and screen-edge clamping;
HL2 tests cover cyan-only, retail-only and stacked hints, cached hover text, disabled
subdialog controls, popups, tab changes and preservation of hidden stored values. Pure
platform tests explicitly exercise Windows/macOS/Linux/Other, independent of the host.

Packaged `NO_BUILD=1 ONLY='options_status options menu_options coverage' python3
scripts/checks/replays.py`: existing Options and menu/popup occlusion groups pass. The new
three captures assert unfinished status, completed controls unmarked, Mac-only hiding,
Aero hiding outside Windows and popup/click dismissal. Cyan pixel checks prevent a status
report alone from masquerading as visible rendering. Accepted final results: STATUS.

Rejected evidence under `artifacts/options-status`: initial fixture used unsupported
input-key `escape` (corrected to the UI Escape action); Advanced status then inherited the
inactive parent's fade. The latter capture/report is retained as `rejected-parent-alpha.*`.
The tooltip now takes the focused subdialog's alpha and restores the parent multiplier;
a regression checks both. Early compilation/test adaptation and strict iterator warnings
are retained with the subsequent passing checks. Native colour matching is not applicable
to this owner-requested development overlay; Windows/Linux runtime remain **not tested**.

## Flashlight availability and lifetime (2026-10-26)

`scripts/checks/validate.sh`: 1,111 Rust tests pass, 90 ignored; 3 Python capture-reader
tests, architecture, strict Clippy and fmt pass. `scripts/checks/check_windows.sh` passes.
An initial strict check rejected a helper below a test module; it was moved before tests
and the complete validation passes. Logs retained under `artifacts/lighting-bugs`.
`cargo test -p hl2-simulation flashlight --locked`: 11 pass. Registered player target test
and campaign state-carry test pass separately. The architecture ratchet shrinks two long
functions; existing idle/player-carry logic is factored without changing its behavior.

Release package: `scripts/build-bevy.sh`. Availability fixture begins away from the canal
suit, attempts impulse 100 without it, picks up the installed suit normally, then tests
activation and authored disable/enable. No cheat loadout is used. A lethal fall tests
death shutdown/dead impulses; a subsequent direct load tests fresh permission/power state.
The first death assertion was too early (still airborne at tick 300; dead by tick 320),
so labels were corrected from the recorded trajectory. Rejected evidence remains in
`artifacts/lighting-bugs/rejected-fall-availability.*`. This was a fixture timing failure,
not proof of a death-shutdown defect. All six packaged groups pass (`flashlight_availability`, `power_hud`, `flashlight_shadows`,
`lamp_emission`, `flashlight_viewmodel`, `coverage`). After final review tightened invalid
entity-id rejection, the rebuilt final package passes availability/coverage again. Its
executable and eight shader hashes match build metadata. Results are recorded in STATUS.

Campaign carry/rebased recharge and suit removal are unit-tested; an ordinary campaign,
actual suit-removal input, save/restore, all vehicle/control locks, player-proxy outputs,
Windows runtime and native image comparison are **not tested**. Exact installed on/off
bodies were reviewed privately; the additional Enable/Disable/death/impulse routing comes
from the SDK. The installed on body checks suit/disabled flags without a weapon gate.

## Fluorescent self-illumination (2026-10-26)

`scripts/checks/validate.sh` and `scripts/checks/check_windows.sh` pass. Package built with
`scripts/build-bevy.sh`. `NO_BUILD=1 ONLY='lamp_emission flashlight_viewmodel coverage'
python3 scripts/checks/replays.py`: all three groups pass. The new fixture uses installed
canal model/material data and fixed 1920x1080 HDR None. It requires over 10,000 brighter
tube pixels above threshold 8 versus the old emissive expression, fewer than 10 darker,
and fewer than 10 changed upper-wall pixels above threshold 2. The control runs in the
disposable package and restores its shader in `finally`. Both accepted captures inspected.
Rejected angled lamp capture retained in `artifacts/lighting-bugs/baseline-lamp.png`;
accepted front-on probe and packaged images are retained. Native comparison and Windows
runtime are **not tested**. Performance evidence: docs/performance.md.

## Canal paper receivers (2026-10-26)

`cargo test -p hl2-bevy canal_papers --locked -- --ignored --nocapture`: owned-map test passes.
The actual corridor paper model is static, and its baked world triangles keep that identity.
With ordinary reception disabled the isolated paper receives no triangles; NPC-style RTT
reception produces 17. This tests geometry/policy, not native image parity. Baseline floor
capture inspected at eye 765,-8180,-64, yaw151.4/pitch-25. Initial material diagnostic compile
failure and corrected output are retained. Full local and Windows-target checks pass for
the checkpoint. Native visual and packaged NPC-over-paper comparison are **not tested**.

## Lighting follow-up: direction report (2026-10-26)

`cargo test -p hl2-simulation shadows --locked`: all 15 pass. Exact installed-client
registrar/callback/setter reviewed with hash-checked provenance against SDK; the command
selects a fixed downward vector or stored global direction according to RTT mode.
The owned canal map's authored control is recorded in docs/lighting.md. Architecture and
repository isolation checks pass for the documentation checkpoint. Native visual play,
per-entity overrides and live control inputs are **not tested**; no runtime rebuild needed.

## Controlled first-map route and partial capture audits (2026-10-26)

`C:/Python310/python.exe -B ../../work/hl2-decompiled/firstmap-natural-progression-20261026bf/verify.py` passes 79 player snapshots,60 motion files/5976 samples,54574 raw reads/17597584 bytes,53 serialized requests, storage threshold(-3360.154,-29.031,-31.969), finalized demo/audio headers and native exit0/settings unchanged. It explicitly returns frida_trace_complete:false, fresh_never_attached_control:false, first_map_finished:false and rust_parity_tested:false. This validates bounded raw/route/cleanup integrity, not entire-map fidelity.

Independent BI checks the finite security suffix seq2558..4550:1993 events/930 closed pairs/53 complete sampled PauseThink groups,19 observed entry prefixes,28877 raw reads and2350 generation checks. Overall acceptance remains false for provider truncation/missing prefix. Two excluded boundary events and the failed broader captures remain unchanged. Three actual audio files are599.98/179.98/179.99s,stereo44100Hz; the third has one full-scale left sample. No dialogue identification, listening comparison or mix-fidelity claim follows. Demo806.8s/39542 gameframes is recording metadata, not an FPS guarantee.

`C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-controller-consumption-20261026bh/verify_seal.py` passes73files/16new+15reused exact bodies/38anchors. `C:/Python310/python.exe -B ../../work/hl2-decompiled/firstmap-trace-audit-20261026bi/verify_inventory.py` passes23files/15dependencies without promoting partial traces. No Rust tests/build apply to these research documentation changes; document diff/whitelist/staged-set checks apply.

## Flashlight on the weapon (2026-10-25, macOS Apple Silicon)

Local checks: `scripts/checks/validate.sh` (1,103 Rust tests passed, 89 ignored; 3 Python
capture-reader tests; architecture, strict Clippy and formatting), and
`scripts/checks/check_windows.sh`. The new numerical tests cover translated/rotated
beam projection, narrower low-power FOV, near/far/attenuation and clearing off/dark data;
the weapon lighting basis preserves positions and normal lengths through view rotation.
The owned obstruction test rejects embedded camera positions and locates actual beam
placement that includes a weapon point. Owned checks:
`cargo test -p hl2-bevy flashlight --locked -- --include-ignored` (6 passed, 3 owned-install).

Reproduce packaged captures after `scripts/build-bevy.sh`:

```sh
NO_BUILD=1 ONLY='flashlight_viewmodel flashlight_shadows power_hud hud fov_settings coverage' python3 scripts/checks/replays.py
```

The weapon check compares normal pistol/SMG and portrait images with a disposable shader
control that suppresses only the viewmodel's flashlight contribution. It restores the
shader in `finally`. Comparisons exclude animated HUD pixels, require over 500 brighter
weapon pixels above threshold 8, and check the upper world region remains unchanged.
Off is compared with its control above the HUD. Final results: 18,157/11,021/35,187
brighter weapon pixels for pistol/SMG/portrait, zero changed upper-world pixels, zero off
weapon pixels above threshold 2. A separate capture of the preceding `cdaf4be` package
also matches the new world region exactly (1920x650, zero RGB difference), recorded in
`artifacts/flashlight-viewmodel/world-baseline-comparison.json`. Captures pin dimensions and HDR None;
reports assert selection, script completion and current posed bounds. Shader controls do
not modify the installation or package in `bin/`.

Rejected first comparison: changed pixels were in the ammo HUD, not on the weapon. A
coordinate diagnostic proved the open-corridor weapon was outside the actual cone. No
artificial brightness or altered beam was added. Two eye-height collision probes failed
their pull-back assertion: the beam starts lower and misses the bar the eye ray hit. A
beam-height probe then found a camera inside geometry and was also rejected. The final
probe checks camera clearance and actual projection before selecting the fixtures:
pistol eye -4324 -224 64, yaw 180/pitch 0; SMG eye -4304 -172 64, yaw 90/pitch 0.
Failures and the diagnostic image remain in `artifacts/flashlight-viewmodel`; the original
captures are retained under `rejected-open-view` instead of overwritten as successes.
Early compilation caught the new uniform missing from the sky material; the architecture
check rejected a new glob import. Both were fixed (explicit default/imports); failed
compilation remains in `tests-initial.log`, followed by passing `tests-fixed.log`.

Accepted groups: `flashlight_viewmodel`, `flashlight_shadows`, `power_hud`, `hud`,
`fov_settings` and `coverage`. The initial combined run failed the weapon proof; corrected
and final runs pass. Logs: `replays-initial.log`, `replays-corrected.log`, `replays-final.log`,
`validate-final.log`, `windows-final.log`, `owned-final.log` in `artifacts/flashlight-viewmodel`.
The final weapon run includes the world-region assertions and the shader with additive/unlit
exclusion guards; a dedicated firing/additive-effect capture was not performed.

Evidence: `artifacts/replays/flashlight_vm_*`, `artifacts/flashlight-viewmodel` logs and
reports. Native shader parity, weapon self-shadowing, world-depth-map sampling on the
weapon, Windows runtime and ordinary playthroughs are **not tested**. The exact installed
viewmodel draw wrapper was reviewed alongside Source SDK `game/client/viewrender.cpp`;
its projection/depth/list flow does not establish native illumination parity. Timing
windows and the correction to earlier 600-frame wording are in docs/performance.md.

## High flashlight shadows (2026-10-25, macOS Apple Silicon)

Passed: `scripts/checks/validate.sh` (1,101 Rust tests, 88 ignored; 3 Python image-reader
unit tests; architecture, strict Clippy and formatting), `scripts/checks/check_windows.sh`,
and `cargo test -p hl2-bevy flashlight --locked -- --include-ignored` (4 passed, including
2 owned-install checks). The owned cookie is black outside the cone; the map has real
cutouts with both transparent and opaque texels. Projection tests cover the narrowed
flicker frustum and pulled-back near plane; a dark battery-flicker sample skips the depth pass. Windows runtime rendering is **not tested**.

Packaged groups `hud`, `power_hud`, `flashlight_shadows` and `coverage` passed. Reproduce
with `NO_BUILD=1 ONLY='flashlight_shadows power_hud hud coverage' python3 scripts/checks/replays.py`
after `scripts/build-bevy.sh`; expected: all 4 groups pass. The shadow check pins 1920x1080
and HDR None, asserts High/on gating, checks Low/Medium/off, confirms current posed bounds,
and compares real captures with a dependency-free PNG decoder. That decoder is tested on
all five PNG filters and RGB/RGBA captures; it also matched an independent decoder byte
for byte on a game capture.

- High vs Medium darkens over 1,000 pixels above threshold 8 in both the posed-cop and
  fence views. Baked light is retained: the new shadow affects the added flashlight term.
- Negative control: the disposable copy's depth shader temporarily makes all cutouts solid;
  its colour shader stays unchanged. The normal shader lets light through the fence holes
  that the control blocks (171,663 brighter pixels above threshold 8 in the first accepted
  run). The depth shader is restored in `finally` before any following check.
- Final constant-tap shader: the fence capture has identical decoded RGB pixels to the accepted image;
  the posed-cop capture differs by at most one channel level (zero pixels above threshold 2).
- Source comparison at fixed exposure: the previous build's Medium fence view and the new
  Medium view differ by at most one level. The seeded cop comparison had 9 pixels above 2;
  no broad image-equivalence claim is made for animated/physics scenes.

Evidence: `artifacts/replays/flashlight_depth_*` and
`artifacts/flashlight-shadows/constant-tap-pixel-comparison.json`. The posed-cop fixture
seeds an actor for this test; it does not establish ordinary campaign playback. Native
side-by-side, exact generated noise/jitter, native slope bias, per-entity shadow-disable
inputs and viewmodel lighting are **not tested** here.

Rejected evidence is retained in `artifacts/flashlight-shadows`: initial captures restored
1280x720 settings when a video cvar was applied and had varying HDR exposure; two attempted
fence views hit solid walls. After those two attempts, an owned-mesh data check located
the real fence triangles before the next capture. The first combined replay invocation
also caught a fixture-registration edit accidentally added as call arguments (power HUD
TypeError and missing coverage); both affected checks passed after correction. Two Clippy
warnings in the new owned-data test were fixed with array chunks. The final shadow checks
were rerun after the shader change. Logs: `replays.log`, `replays-fixed.log`,
`replays-constant-taps.log`, `replays-complete.log`, `validate-complete.log`,
`windows-complete.log` and `owned-complete.log`. Frame-time evidence
and its limits are in `docs/performance.md`.

## Flashlight power HUD (2026-10-25, macOS Apple Silicon)

- `scripts/checks/validate.sh`: passes (1,099 tests passed, 87 owned-install/other ignored
  tests not run by this command), strict Clippy, formatting and the architecture check.
- `scripts/checks/check_windows.sh`: passes strict Windows-target Clippy; a Windows
  executable and Windows runtime are **not tested**.
- `cargo test -p hl2-ui hud::power --locked -- --include-ignored`: 5 passed, including
  2 owned-install tests discovered with `source_assets::install::discover()`. Coverage:
  chunk rounding, once-per-transition events, shared animation colour/fade/geometry,
  suit/death hiding, portrait resizing and Episode Two's battery separation.
- `NO_BUILD=1 ONLY='power_hud hud hud_aspect console options coverage' python3 scripts/checks/replays.py`:
  6 check groups passed, zero failed. The new `power_hud` check runs 3 packaged captures:
  legacy on (charge/device/colour and one-device geometry), off/recharged (100 percent,
  no device and fully faded), and Episode Two (battery in use, suit power still 100).
- Inspected `artifacts/replays/power_hud_on.png`, `power_hud_recharged.png` and
  `power_hud_ep2.png`: the localized auxiliary label, bar and device line appear above
  health, disappear after recharging, and Episode Two instead has the flashlight icon
  and its own bar. The Episode Two image validates the HUD only; magenta world surfaces
  are visible and their cause/regression status was not investigated in this step.
- The release package was built with `scripts/build-bevy.sh`. All games ran in the
  background and muted from copies with separate settings. No ordinary playthrough,
  native side-by-side or High flashlight depth shadow validation was performed.

Rejected performance launches remain in `artifacts/power-hud`: sandbox runs could not
find the Metal GPU; the first GPU baseline rejected an unfinished 900-tick script at its
600-frame bound. Accepted timing runs use a completed 240-tick script and GPU access.
Timings: `docs/performance.md` and MODLOG.

## Corrected probes and retained failures (2026-10-24)

Read-only verify_seal.py passes new private AT24, AU581, AV27, AW46, AX615, AY9, AZ24, BA26 and BB18 retained-file sets. AU acceptance means intact failed-diagnostic evidence: an owned crash before a window collision, two retained failed reader occurrences, unchanged settings and session closed after exit. It is not damage validation. AW checks a compiled x86 prefix, three sentinel controls and two instrumentation lifecycles. AY checks five loaded-script receipts/29 sites across 18 roots and identifies four incorrect interior call listeners; old roots remain unchanged.

AX checks 48 events/five actual calculator/lookup/selection/damage chains, 67 motion files/6804 samples, 518 trajectory samples, 90744 raw-read occurrences/27431410 bytes and native images. The 1769 legacy named-snapshot reads without per-read hashes remain file/seal-hash protected. Actual table/scale/lookup inputs match reconstruction and health stays 15. The original guard-snapshot overwrite is explicit; independent creation/module/prefix/storage identities remain. Both corrected observers unload/close before native/child exit 0 and unchanged settings.

BA checks 30 events/10 parser pairs/eight sites/192 raw reads/3400 bytes and ordered echo output. Its base-entity snapshots prove unchanged position but omit buttons. AZ checks three exact BLOBs/535 rooted bytes/137 instruction starts and 18 post-vector expression matches. BB checks two reused BLOBs/880 rooted server bytes/273 starts, one missing getter retained as four raw bytes, five caller-site witnesses and 10 entity joins. No full solver, complete ABI, ordinary campaign or Rust parity follows.

Private verify-research-index-20261024bb.py checks 27 roots/5411 file occurrences, 36 exact dependencies against immutable pass14 BLOBs and 19 metadata query cases, including wrong identities and missing-body/no-nearby fallbacks. The first-map audit preserves 16 gap statuses/four missing scene-index entries and first_map_finished:false. Documentation/whitelist checks apply; no Rust build, gameplay rebuild or Rust tests were run. Current checkpoint: work/publishing/research-followup-continuation-20261024bb.md.

## Aligned release and raw-entry acceptance (2026-10-23)

Read-only verify_seal.py passes private AL618, AN18, AO12, AP15 and AS31 retained-file sets. AL checks65 motion files/6431 samples plus517 trajectory samples,90804 reads/28246816 bytes, observed held/support identities, two unchanged-health throws, images and owned closure/settings. Rejected masked-summary/read-selection drafts remain retained; raw capture bytes are unchanged. AN verifies two retrieval failures, exact target prefix and owned worker closure. AO/AP independently traverse793 exact bytes/253 instruction starts rooted at the four missing entry targets, recheck descriptor/string/pointer stores and eight reused exact body occurrences; no indexed/Ghidra body recovery is asserted. AS compares three exact BLOBs, four missing identities, selected slots and seven rooted accessor graphs173 bytes/60 instructions.

AR verify_seal.py passes606 retained files:25 trace events/four collision pairs/four computed damage0 results/two application pairs,65 motion files/6928 samples and518 trajectory samples. Selected verification scope checks96258 raw-read occurrences/28424876 bytes, including repeated observations in receipts;1769 legacy named-snapshot reads lack per-read hashes and remain file/seal-hash protected. Actual preflight prefix reads, event/core fields, force vector, native images, script unload/detach and owned closure/settings are checked. No fresh crossing/exit, full damage equation, ordinary first-map completion, typed ABI or Rust parity is established. No Rust tests/builds apply. Private checkpoint: research-followup-continuation-20261023ar.md.

## Storage negative result, live models and queue-node acceptance (2026-10-23)

Read-only `python -B ../../work/hl2-decompiled/scene-storage-control-20261023ai/verify_seal.py`, `python -B ../../work/hl2-decompiled/scene-firstmap-live-models-20261023aj/verify_seal.py` and `python -B ../../work/hl2-decompiled/scene-command-queue-20261023am/verify_seal.py` pass closed file sets538/9/15. AI checks 6310 motion samples/71804 reads/22688712 bytes, ground and attached-handle generations, two preserved health15 impacts, native image identities and owned closure/settings. It accepts intact evidence of failure, not a successful crossing.

AJ checks 1721 raw reads/136020 bytes and independently maps two live RTTI/model witnesses to retail PE bytes; seven literal names are not observed and full scene/model gap closure is false. AM compares one exact pass14 BLOB, complete215-byte body and72 instruction starts against private PE bytes, retaining the rejected padding overrun. No runtime queue execution or fixed timing guarantee. AL/AN subsequently completed as bounded negative results above; no Rust build/tests or parity validation.

## Per-line reset and fresh ordering controls (2026-10-23)

Read-only python -B ../../work/hl2-decompiled/scene-command-buffer-20261023af/verify_seal.py and python -B ../../work/hl2-decompiled/scene-command-buffer-control-20261023ag/verify_seal.py pass closed file sets 99/93. AF independently checks 48 events/19 complete call pairs/eight wait sites, raw buffer/frame/clock/source fields, one exact 106-byte caller and its static global-buffer binding. Its 662 passive samples/6409 reads exclude 15 clock races. Prefix equality is attested by hashed observer source plus successful ready, with the missing separate prefix-read transcript explicitly limited.

AG checks 400 samples/4151 reads/1200920 source bytes/five captures; 12 clock-raced samples excluded. All three fresh controls show 0->2->6->0 buttons. First-observed tick deltas are 9/3/5 for wait12/wait6/wait12, bounded 7..10/2..4/4..7. This corroborates ordering, not fixed wait units. Both games closed/settings unchanged; AF script unloaded/session detached. Setup and ledger failures remain retained. Fresh route AI is not yet an accepted exit; no Rust tests/builds or Rust parity validation.

## Input acknowledgement and conditional wait acceptance (2026-10-23)

Run python -B ../../work/hl2-decompiled/scene-input-ack-20261023ac/verify_seal.py and python -B ../../work/hl2-decompiled/scene-command-wait-20261023ad/verify_seal.py. Both pass closed file sets of 94/25 files. AC independently checks raw descriptor m_nButtons/type5/+a80, 593 samples/5488 reads/1754824 bytes, process/module/entity-generation/clock brackets, inputs/markers, five PNG/TGA pixel identities and cleanup. Nine raced samples are excluded. Separate requested 50 ms input yields first observed 25 ticks/0.375 seconds; bounds 0.360..0.480. Two batches fail to expose ordered phases despite ordered markers and selected maximum acquisition gaps below 17 ms. Acceptance validates the evidence, not successful batching.

AD verifies one exact retail parser plus one comparison helper against immutable pass14 BLOBs and exact PE bytes: 514 body bytes/216 instruction starts/219 retained byte records. Helper padding is excluded; static wait recognition/flag/scalar dataflow is established. Runtime instance/flag/path, units/defaults and ABI remain unverified. Owned PID 31504 closed with six checked installed settings identities unchanged; REA session closed. No campaign route replay, Rust builds/tests or Rust parity evidence. AB remains stopped/unsealed and unchanged. Current continuation is private research-input-ack-continuation-20261023ac.md.

## Owner-requested research stop (2026-10-23)

python -B ../../work/publishing/verify-native-exit-index-20261023w.py passes five roots/1868 retained files/22 query checks with original 16 gaps preserved. Private AB experiment.py passes AST parsing only; phase trials did not run. session-d1_trainstation_01-20261023T105448Z/owner-stop.json binds PID70548 and creation/module identities; cleanup.json confirms closure and unchanged checked installed settings. driver-close.json records interrupted child exit1 at request6 with zero pulses. Stop-related reader/acknowledgement errors retained; AB is unsealed. No Rust tests/builds or Rust parity validation performed.

## Native interaction and exit acceptance (2026-10-23)

Private python -B scene-shadow-control-20261023w/verify_seal.py passes 28 files/11 external bindings, three new/three reused identities and selected return/call/table byte checks . scene-storage-interaction-20261023x/verify_seal.py passes 694 files/38 bindings, 21 exact identities, 20 hook entries/one interior site, 3197 main events/1543 closed pairs, seven collision pairs and 54 exit pairs.371 storage samples/5889 motion samples retain source transcripts; these bracketed reads are not atomic frames or a timing-fidelity proof.

Accepted native observations: window 15/15/profile strings, same-generation pickup/carry, three throws, computed damage10/75, health 15->5->-70, Break/Die/removal, crouched crossing and actual destination status/player/map-time identity. The failed first impact, intermediate nonthrow shutdown, stopped jamb approaches, watcher parent timeout and fixed-player transition rejection remain retained. The large watcher file independently parses120 complete samples despite its parent's failed status. Both installed module identities and checked configuration identities remain bounded to the recorded build/settings.

Fresh non-Frida Y acceptance passes 498 files, 58 motion captures/5142 samples, 11 storage captures and 62563 source reads. Z passes 631 files, 68 motion captures/6047 samples, 17 storage captures and 79294 source reads; sampled launch-to-crouch delay is0.80999755859375 game seconds, after the peak, with invalid initial lateral clearance. Both validate partial carry/window-removal evidence, **not** passage/transfer. Failed staged/placement approaches remain explicit. All owned games closed/settings matched.

AA seal passes 17 files/21 bindings, six reused exact identities, 126 byte records/four slots, 12 mass-set pairs and five damping phases. The five-root navigator/audit passes 1868 files/27 distinct exact dependencies/33 per-root occurrences and 22 CLI cases, preserving all 16 original gap statuses. Separate metadata verification confirms the exact engine identity/13824 completed exports/two negative patterns without retrieving a body or proving retail wait semantics. No Rust implementation/build/test/parity result follows; first-map full semantic/audiovisual completion remains false. Current private handoff and final publication receipt are research-native-exit-continuation-20261023w.md and research-native-exit-closeout-20261023w.json.

## Local check scripts (2026-10-17)

`scripts/checks/architecture.py` (2026-10-24; Python 3, standard library, about 4 s) enforces the
architecture guardrails described in AGENTS.md: function, file and test-file size limits with
`scripts/checks/architecture-baseline.json` holding the existing offenders (they may only shrink),
the crate layers and engine-crate owners, no file IO in modkit-core / hl2-simulation / source-ui,
no HL2 names in source-ui, no new duplicated 8-line blocks, and per-crate counts of mutable
statics, `too_many_arguments` and `dead_code` allowances and glob imports. validate.sh, CI and the
local pre-commit hook run it first.

`scripts/checks/validate.sh` (the architecture check, `cargo test --workspace --locked`, strict clippy
`--workspace --all-targets --locked -D warnings` as CI, `cargo fmt --check`) and
`scripts/checks/check_windows.sh` (strict clippy of hl2-ui/hl2-bevy for `x86_64-pc-windows-msvc`
without linking, from macOS/Linux) are bash.

The packaged checks are one cross-platform Python script, `scripts/checks/replays.py` (Python
3.9+, standard library only; `python3 scripts/checks/replays.py`, or `py` / `python` on Windows).
It builds once (`scripts/build-bevy.sh`, `scripts/build-bevy.ps1` on Windows), copies the packaged
game to `artifacts/replays/game/`, runs each check as bounded launches of that copy with their own
`--report`, and asserts on what the reports record. One ok/FAIL line per check; logs, reports and
captures in `artifacts/replays/` (unfiltered, uncompressed RGB PNGs from `source_assets::png`, which the
suite reads row by row). Each check gets its own settings file (`HL2RS_SETTINGS`, started from `profiles/test.json`), so
UI and gameplay checks run side by side and `bin/hl2-config.json` (and a game running from `bin/`)
is never touched. `JOBS` checks run at once, longest first by the previous run's durations
(`artifacts/replays/durations.json`); checks that edit the staged game's shaders each run their own copy of it. Gameplay replays run
with `--timescale` (`TIMESCALE`, default 16) at up to 16 times real time with the same 15 ms ticks.
`test_manhacks` defaults to 8 because objective commands cross frame boundaries. Its log shows
the effective speed. Set `TIMESCALE=16 ONLY=test_manhacks JOBS=1` to reproduce the faster check.
Other launches run `--uncapped --max-fps 240 --timescale 4` (`UI_TIMESCALE`, default 4): frames about
four times as fast, each covering the game time of a 60 fps frame, capped so a fast game never
starves the one beside it. Checks marked `real_time` (countdowns, frame-timed blur, sway and HUD
sampling) never fast-forward; mark a new check that measures real time the same way.
The line `Times:` before the last gives the launches, the seconds they took together and the dearest
checks; `artifacts/replays/timings.json` keeps every launch of the last ten runs. `validate.sh` ends
with the seconds of each stage in the same way, and `brief.py` shows both.
Environment instead of arguments: `ONLY="console movement"` runs those checks, `GROUP=ui` or
`GROUP=gameplay` one group, `JOBS=4` four checks at once (without `JOBS`: one game per 3 CPU cores
and per 4 GB of memory beyond 4 GB for the system, three on a 10-core 16 GB Mac, where all checks
took 444 s with three games and 491 s with four on one build (2026-11-20; two games took 696 s on
an earlier one; letting only one game load a map at a time queued every launch); the
`parallel_jobs` check covers the rule),
`WINDOWED=1` adds the windowed ones of this platform, `NO_BUILD=1` keeps `bin/` as it is,
`UPDATE_EXPECTED=1` records the gameplay outcomes (below).

UI group: the labelled UI states (console mode and output, the Options dialog's tab / focused
control / pending changes / sub-dialog), loaded maps, saved settings and captures.

Gameplay group: every other `test-inputs/*.json` fixture, one check per fixture (named after it
without `bevy-`), on its map (`d1_trainstation_01` for the security-room scenes,
`d1_trainstation_04` for player death and hurt, `d1_trainstation_02` otherwise), 1280x720, in
three layers:

1. Every fixture: every label sampled at its authored tick, the capture written at the reported
   size, drawn entities and effects agree with the simulation, entity I/O within its budget, every
   fixture action found its entity, models, collision models, effect sprites and sounds load. Known
   installation gaps are listed in the script: sounds `d1_trainstation_01` references that the
   installation lacks, collision models the loader does not support yet, and a body impact sound
   variant that is not preloaded (three pallet fixtures; main shows it too).
2. Specific assertions: `movement` (bench jumps, air duck, pause, held jump), `entities-weapons`
   (doors block and open, E use, pistol / SMG grenade / AR2 ball ammo), `door-inputs` (both
   leaves swing away from the opener, by `OpenAwayFrom` and by hand), the five `effect-*`
   (grenade, ball, decal, explosion, decal on a door), the three `particles-*` (emitter counts and
   lifetimes) and `attention` (Barney's LOOKAT interests through scene pause, UI pause, overlap,
   cancel and tail).
3. Expected outcomes: each labelled sample's I/O counters, inventory, active scenes, gesture and
   look targets, projectile, gib and impact counters, the player's feet (within 1 unit), state and
   clock, console mode and forward ray, compared with `test-inputs/expected/<fixture>.json`. What
   everything on the map shifts together is compared loosely (`same_outcome`): the four `MAP_WIDE` I/O
   counters within two events or a fifth, gesture layers only as some or none, except in the
   fixtures about them (`EXACT`). Fields
   that vary between runs of the same build are left out for three pallet fixtures, and
   `occluded_blast_targets` everywhere; `field.counter` leaves out one counter (`gibs.removed` in
   `pallet-gibs-fade` and `monitors-kleiner-scene`: tick-exact gib removal shifts with frame
   timing under load). Gib rules hold instead: in every replay gib counters only grow and never
   more gibs go than came; `pallet-gibs-fade` checks the debris design (one stable set of 7 gibs,
   none vanishes while in view or before its fade delay, all gone by the end). A difference is either a regression or an intended change;
   after reviewing it, `UPDATE_EXPECTED=1` records the new outcomes (review the diff of the expected
   files). The outcomes were recorded on macOS. Where another processor's rounding takes a thrown or
   pushed body elsewhere, a platform has a file of its own that is used there instead:
   `test-inputs/expected/windows/<fixture>.json` (`airboat`, `frag-wall`, `player-walk-into-boxes`).

`coverage` fails when a fixture is neither used by a UI check nor listed with its map, so a new
fixture is never silently left out.

| Check | Category | What it asserts |
| --- | --- | --- |
| `submenus` | shared | `test-inputs/bevy-menu-submenus.json`: Episode One, back, Half-Life 2, back, Extras > Lost Coast load `hl2/background01`, `episodic/ep1_background01`, `hl2/background01`, `lostcoast/background01`, ending in the main menu |
| `return_menu` | shared | `bevy-menu-return.json`: Episode Two menu, `map d1_trainstation_02`, Return to main menu: back over `hl2/background01`, which is saved |
| `chapter_menu` | shared | `bevy-menu-chapter-return.json`: `d2_coast_01` returns to `hl2/background04`, `d3_c17_10a` to `hl2/background06` |
| `menu_options` | shared | `bevy-menu-options-nonmodal.json`: with Options open, a click on a menu row beside it runs the row (Episode One) and focuses the menu while Options stays open; Options dragged over the menu column; NEW GAME clicked under it does not start a game, Options keeps the focus (report `console.windows`); `bevy-menu-options-list.json`: with the Video > Resolution list open, a click on the menu only closes the list |
| `video_8k` | shared | `bevy-menu-video-8k.json` with `--fake-monitor 7680x4320,3840x2160,2560x1440,1920x1080,1280x720`: Options > Video lists the 16:9 resolutions of an 8K panel from 7680 x 4320 down (report `console.options.resolutions`); the capture shows the Resolution list open |
| `video_portrait` | shared | `bevy-menu-video-portrait.json` with `--fake-monitor 1080x1920` at 1080 x 1920: by keyboard (Tab, Right, Alt+Down) Video > Aspect Ratio opens with Portrait 9:16 selected; the Resolution choices are the 9:16 modes up to the panel; frame and capture are 1080 x 1920. | The Options dialog lies inside the frame (report `options.frame`).
| `video_keep` | shared | `bevy-menu-video-keep-{timeout,ok,escape}.json` with `--fake-monitor 1920x1080`: Normal (4:3) picked and applied by keyboard renders 1440 x 1080 at once and opens the keep box (report `console.confirm.kind` = `keep_video`); the timeout and Escape put back 1280 x 720 (rendered and saved); OK keeps 1440 x 1080 past the timeout |
| `narrow_layout` | shared | `bevy-console-open.json` at 1080 x 1920, 1080 x 1080 and 1920 x 1080 (report `console.menu`, `console.console_frame`): menu rows fit the width; on the narrow sizes the text is not shrunk with the width and the console spans the width inside the design area; on 1920 x 1080 the console frame is the retail one (half the screen wide, origin `(w/2 - 16, 64)` units) | It also runs 3440 x 1440 and 5120 x 1440: the menu grows relative to the height and its row stack stays inside the screen, the console is the retail one, and on every size (menu backgrounds) the world camera keeps the 4:3 vertical view (59.84 degrees at FOV 75).
| `fov_settings` | shared | `bevy-hud.json` on `d1_trainstation_02` with the settings file preset (report sample `camera`): default 1920 x 1080 gives 59.84 degrees vertical for the world and 41.83 for the viewmodel; `vertical_fov` 90 and `viewmodel_fov` 70 give 90 and 55.41; at 1080 x 1920 the automatic world view is 89.16 (aspect-tuned Vert+) and viewmodel 84.34 (its 4:3 width kept; the portrait profiles move it, `fov_offset` 0); at 5120 x 1440 the automatic world view is 50.22 (116.19 horizontal) and viewmodel 41.83 (vertical view kept) |
| `hud_aspect` | shared | `bevy-hud.json` on `d1_trainstation_02` at 3440 x 1440 with each `video.hud_aspect` (report `hud.frame`, `hud.panels`): Fit spans the screen (health near the left edge, ammo near the right); Centered 4:3, 16:9 and 16:10 give a centered frame of that aspect with the panels inside it at their frame-relative distances; at 1920 x 1080 Centered 16:9 equals Fit (frame, panels, quad count) | Captures `hud_aspect_*.png` inspected by eye; panel rectangles are the layout at rest, not the sliding ammo animation. |
| `resolution_stress` | shared | `bevy-menu-resolution-stress.json` with the faked 8K monitor: Options > Video picks 7680 x 4320 from the list and Apply renders it; `mat_setvideomode` to the smallest (320 x 240) and largest (8192 x 8192) sizes the console accepts, and four changes on consecutive ticks mixing full screen and windowed (the last, 1280 x 720, wins); each labelled sample's `frame` (size of the frame image being rendered) is checked, host ticks keep advancing, the saved settings and the capture end at 1024 x 768 |
| `chapter_quit` | shared | `--map d2_coast_01` quit mid-game: the saved background goes from `hl2/background01` to `hl2/background04` |
| `options` | shared | every `bevy-options-capture*.json`: Keyboard / Video Advanced sub-dialogs open, the dialog drags, the console states; the `-keyboard-*` replays reach their control by keyboard only (focused control, tab and drawn focus from the report; the text entry edits; the FOV slider in Video > Advanced; the 3rd party credits' Close holds the focus and Enter closes them on release) |
| `placement` | shared | a dragged Options dialog is saved and kept when it reopens in a second launch |
| `captions` | shared | `episodic/ep1_background02`: closed captions on process speech, off process none |
| `bg_compare` | shared | each game's chapter 1 background loads (FOV 75, 1024x768 captures for comparison with the installed pre-blurred `materials/console/*.vtf`) |
| `save_config` | shared | `bevy-save-config.json`: `volume`, `sensitivity`, `fov`, `mat_hdr_level` from the console are saved |
| `console` | shared | `bevy-console.json`: cheats refused then granted, quoted `;` kept, the console freezes the scene, `setpos` / queued `ent_fire`, Unicode input and editing, closing the console returns to the pause menu and Escape resumes, weapon selection cancelled by Escape before pausing, pause menu, outside click, console over the pause menu and back, unknown commands rejected, sounds pause and resume with the UI; the same replay at 1920x1080 (viewport and capture size) |
| `console_map` | shared | `bevy-console-map.json`: two `map` loads, a missing map reported once without losing the player or scene, console state kept across loads |
| `campaign` | shared | `bevy-campaign.json`: `d1_trainstation_01` > 02 > 03 through their triggers, inventory kept, the clock restarts per map |
| `dev_overlay` | shared | `bevy-dev-overlay.json`: F1 overlay visible with its five lines and live statistics |
| `coverage` | shared, gameplay | every `test-inputs` fixture is run by a check |
| one per gameplay fixture | shared, gameplay | the three layers above |
| `window` | windowed | `bevy-menu-resolution-change.json`: a console resolution change resizes the frame and Options still opens (window captured, `--capture-window`); `bevy-options-keyboard-apply-resolution.json`: Video > Resolution changed and Apply pressed by keyboard only changes the saved resolution and the window; `bevy-menu-resolution-stress-windowed.json`: windowed-only changes on a real window (1920 x 1080, 320 x 240, four on consecutive ticks, 8192 x 8192, 1024 x 768) each reach the rendered frame and the game keeps running (no exclusive full screen, so the display mode of the desktop is never changed) |
| `window_place` | macOS | windowed at 2560x1600 and 1024x768: sized and centred in the screen's visible frame, below the menu bar and above the Dock |
| `no_border` | Windows | `--borderless`: "Windowed (No Border)" is a borderless window over the monitor (on macOS the same mode is the native full-screen Space, which a replay cannot drive). Not run on this machine |

Writing replays: Escape clears the main menu selection, so Down then selects row 0; keyboard Down
skips spacers; scripted `pointer` positions are UI canvas pixels of the render resolution (pin
`--width 1024 --height 768`: Keyboard tab (389, 215), Advanced... (464, 537)); script ticks keep
running while Options is open; end a replay with a settle step so the capture follows a presented
frame. `bevy-console.json` checks that tilde closes the console and resumes the
scene and that Escape hides the menu with the console, then restores the
console when the menu reopens. The scene clock confirms that gameplay
advances after each shortcut.

Shared checks run in the background (`--background`: no window, nothing takes focus, captures
read the game frame); windowed ones open a window and take focus. On macOS a windowed run becomes
the frontmost app at launch (winit activates the app; Bevy offers no switch); on Windows `--no-focus`
shows the window without activating it (winit `SW_SHOWNOACTIVATE`; not run here).
Every check runs with `--mute` (since 2026-10-23, replacing `--volume 0.01`, which a settings
change such as the console `volume` reset to the saved value): sounds start and are reported, but
every sink stays at zero volume, whatever the Audio settings say, and nothing is saved. Each run's
report must show `audio.muted` true and `audio.peak_output` 0 (the loudest volume given to any
sink), or the check fails.

Verified 2026-10-17 on macOS (Apple Silicon): all 85 checks ok (14 UI, `coverage`, 70 gameplay
fixtures) in 616 s with `JOBS=4`; the outcomes were recorded with `JOBS=4` and reproduced by a
serial run (1227 s; one forward-ray difference on a tipping pallet, now left out) and a second
parallel run. `window` and `window_place` ok earlier the same day (not rerun after this change).
Not run on Windows or Linux.

## Closed captions (2026-10-17, macOS Apple Silicon)

`scripts/checks/validate.sh` (hl2-ui 233 passed / 7 ignored, hl2-bevy 86 / 8, strict clippy `--workspace --all-targets -D warnings`, fmt) and `scripts/checks/check_windows.sh` (strict clippy of hl2-ui/hl2-bevy for `x86_64-pc-windows-msvc`) pass; `cargo test --locked -p source-assets -p hl2-simulation`: 103 / 30 and 241 / 18. Owned-install tests (`--include-ignored`, installation discovery): the Episode One dictionaries load in search order (episodic 3153, hl2 3970 entries), every `kleinercast01..13.vcd` line resolves its caption, and the Episode One `HudCloseCaption` layout, `Panel.BgColor` and four caption faces load (DejaVu Sans substitutes for the uninstalled Tahoma). A dictionary check found every installed `.txt` token hashed in its `.dat` (ep2: 15 differing values). Packaged release (`scripts/checks/replays.py` (`captions`): `episodic/ep1_background02`, closed captions, 1024x768 windowed, 420 frames) exits 0; `artifacts/captions_capture.png` shows `ep_01.kl_fellowcitizens06` in Kleiner's `255,255,200` italics over the translucent rounded box behind the main menu; report `hud.captions`: dictionaries [3153, 3970], 1 processed, nothing missing, no attenuated scene captions. The same run with captions off (`captions_off.png`) shows no panel and 0 processed captions. Not compared with a retail capture; Subtitles mode, captions during gameplay and Windows **not tested** in a packaged run.

## Merge of main into the menu branch (2026-10-16, macOS Apple Silicon)

`cargo test --locked --workspace`: hl2-bevy 83 passed / 8 ignored, hl2-simulation 236 / 18, hl2-ui 193 / 5, modkit-core 58, source-assets 99 / 28 (including main's impact-table test). Owned installation (`--release -- --ignored`): hl2-bevy 8, hl2-simulation 18, hl2-ui 5 with installation discovery; source-assets 28 with `HL2_ROOT`. `cargo clippy --workspace --all-targets --locked -- -D warnings` (also for `x86_64-pc-windows-msvc`, hl2-ui/hl2-bevy) and `cargo fmt --check` clean. Packaged release: a bounded 300-frame windowed main-menu run exits 0; submenu replay (Episode One, back, Half-Life 2, back, Extras, Lost Coast) loads hl2/background01, episodic/ep1_background01, hl2/background01, lostcoast/background01 with no failures; Return to main menu from `d1_trainstation_02` comes back over hl2/background01. An intermittent Bevy "Entity despawned" command warning during the submenu replay (about one run in four) also occurs on the pre-merge build. The setup window was not opened.

## GameUI settings used by the game (2026-10-11, macOS Apple Silicon)

`cargo test --locked -p hl2-ui -p hl2-bevy -p hl2-simulation -p source-assets` (hl2-ui 85 passed / 3 ignored, hl2-bevy 61 / 2, hl2-simulation 169 / 14, source-assets 90 / 17), including binding parsing for every storable name and default, mouse/wheel/unbound bindings, mouse filter and acceleration, migration of missing defaults, skill rescaling, dry-mix music detection and the startup display mode. `cargo test --locked -p hl2-ui -- --ignored`: 3 owned-install tests pass. Strict Clippy (hl2-ui, hl2-bevy, source-assets, hl2-simulation) and `cargo fmt --all --check` clean. Packaged release: Keyboard-page capture (`artifacts/gameui/m6-options-keyboard.png`) with a config saved before the attack defaults shows MOUSE1/MOUSE2 added by migration and the stored Duck = CTRL kept; `--map d1_trainstation_01 --frames 120 --capture` starts windowed and completes. Live keyboard/mouse play in the packaged build (movement scripts bypass device input), audible music/mute checks, full-screen/No Border startup and Windows/Linux **not tested**. Details: [gameui.md](gameui.md) section 8.

## GameUI Options dialog (2026-10-11, macOS Apple Silicon)

`cargo test --locked -p hl2-ui -p hl2-bevy` (hl2-ui 83 passed / 3 ignored, hl2-bevy 56 passed / 2 ignored); `cargo test --locked -p hl2-ui -- --ignored` passes all 3 owned-install tests (the installation is discovered like the runtime does; the older HUD test no longer requires `HL2_ROOT`), including `gameui::options::tests::owned_install_pages_bind_every_expected_control`. Strict Clippy for hl2-ui, hl2-bevy and source-assets and `cargo fmt --all --check` clean. Packaged release with `--map background01 --main-menu --width 1280 --height 720 --no-focus --movement-script artifacts/gameui/options-<page>.json`: Gameplay, Keyboard (sections from `kb_act.lst`, MOUSE1/MOUSE2 on the attack rows with a fresh config), Mouse, Audio and Video (open display-mode list: Full screen / Windowed on macOS) captured and visually checked. Brightness dialog: unit tests only (its button is disabled in the windowed capture, as in retail). Windows/Linux, fullscreen switching and packaged key capture **not tested**. Details: [gameui.md](gameui.md) section 6.

## GameUI startup flow and main menu (2026-10-11, macOS Apple Silicon)

`cargo test --locked -p hl2-ui -p hl2-bevy` (hl2-ui 69 passed / 2 ignored, hl2-bevy 54 passed / 2 ignored); strict Clippy for hl2-ui, hl2-bevy and source-assets and `cargo fmt --all --check` clean. Packaged release (`scripts/build-bevy.sh`): no `--map` -> background01 + main menu (report mode MainMenu, background_level true); `--map no_such_map` -> failure message then the menu; `--map d1_trainstation_01` -> gameplay; `--fly --position 0 0 0` and `--map no_such_map --fly` -> exit status 1 with an error; scripted input on `--map background01 --main-menu` captured the QUIT GAME box and the HALF-LIFE 2 category. Captures are in ignored `artifacts/gameui/`. Windows/Linux **not tested**. Details: [gameui.md](gameui.md) section 5.

## Offline research final publication boundary (2026-10-22)

Final private closeout checks scoped documentation-only commits, unchanged whitelist, published HEAD against the actual branch remote, empty staged index/clean tree and private handoff/navigator/seal hashes. See research-pickup-dispatch-closeout-20261022j.json. Root and navigator acceptance commands above establish static provenance; publication checks establish Git hygiene only. No Rust tests/builds, native launches/captures, actual motion/break/exit or Rust parity were tested.

## Callback writer and navigator acceptance (2026-10-22)

Run private python -B scene-grab-error-writer-20261022v/verify_seal.py for24 retained files/21 externals, one new/four reused exact bodies,117 byte records and selected class/registration/field spans. Run publishing/verify-pickup-dispatch-index-20261022j.py for13 roots/57 distinct bodies/63 per-root identity occurrences/64 source paths/five navigation-only occurrences. Builder gated every selected root's seal; independent navigator acceptance rechecks closed sets, exact DB BLOBs, source hashes, full pagination, reused/resource-only filters and rejected arguments. Do not rerun producers into frozen roots.

These static/publication checks do not establish actual callback/input ordering, trace results, physics law/units, carry/throw, window break/exit, ordinary campaign completion or Rust parity. No game/process/Frida/UI/input actions or Rust builds/tests occurred. The owner's running game remained undisturbed.

## Target search and error-consumer static acceptance (2026-10-22)

Run private python -B verify_seal.py under scene-player-use-target-20261022t and scene-grab-error-20261022u. Expected32/21 and21/18 retained-file/external-binding counts. T rechecks selected slots/caps,1123 byte records, seven constants plus inline geometry, qword cone threshold, argument/occlusion sites, exact bodies and predecessor seals. U rechecks94 records, six constants, formula/reset/sentinel/null-path opcodes, both caller spans, exact bodies and source/provenance. All failures/rejected interpretations remain private with the successes.

These checks establish static paths and state mutation, not runtime call ordering, actual target/LOS/pickup, measured error/motion, validated units/ABI, ordinary play, break/exit or Rust parity. No gameplay build/tests/captures were run. Source-only documentation publication checks apply.

## Scale-key and grab-target static acceptance (2026-10-22)

Run private python -B verify_seal.py under scene-crate-scale-fields-20261022r and scene-grab-update-20261022s. Expected53/17 and24/16 retained-file/external-binding counts. R independently checks descriptor bytes, key flag/type dispatch/name comparison/float destination, exact immutable DB bodies, owned BSP spellings and source references. S checks806 records, result handling, target-field stores, branch/call edges, constants and full exact-body identities. Historical unsealed acceptance labels describe pre-parent review; the enclosing closed-set seal is authoritative for freeze status.

Actual native assignment/locale/conversion, both error readings, target movement/attachment, timing/units, carry/release/throw, window break/exit and Rust parity are **not tested**. No gameplay rebuild is needed for these research/documentation changes. Reviewed five-doc scope/whitelist checks and commit/push verification apply.

## Input/frame/resource/spawn acceptance (2026-10-22)

Run private verify_seal.py under scene-use-input-20261022n, scene-held-use-frame-20261022o, scene-crate-authored-physics-20261022p and scene-crate-physics-spawn-20261022q with C:/Python310/python.exe -B. Expected retained-file/binding counts22/13,33/22,20/16,22/15. Native raw checks retain selected slots, calls, arguments, constants, full DB identities and pinned references. Resource acceptance independently compares exact selected VPK/member/header ranges, CRC/SHA, ordered prefix/full-tail data and14 property witnesses. Whole carrier identity and full damaged-tail grammar agreement are explicitly unavailable.

Current native mass/settings/units, successful physics creation, input/frame cadence, actual attachment/motion/damage/break/exit and Rust parity are **not tested**. Zero authored drag-named fields does not mean zero drag. No gameplay rebuild or Rust tests for these offline/documentation changes; source-only scope and publication checks apply.

## List/damage/use static acceptance (2026-10-22)

Run each private verify_seal.py under scene-crate-physics-list-20261022k, scene-window-damage-dispatch-20261022l and scene-player-use-dispatch-20261022m with C:/Python310/python.exe -B. Expected retained-file/binding counts:18/21,43/41,32/18. Their independent checks retain full DB identities/body hashes, exact PE instructions/slots/call edges and pinned source/external hashes; M separately reconstructs six historical raw descriptors and distinguishes two selected methods from two navigation-only bodies.

Instruction counts25/1428/264 include bounded padding/neighbors and do not establish whole CFG/ABI coverage. Worker pre-seal reports remain historical; only closed-set seals attest current integrity. M's first verifier stopped on an invalid codec spelling and passed after correction without relaxed checks. No native launch/inspection/input/Frida or Rust tests/builds occurred. Actual list stability, damage/break/output execution, physical key/tick behavior, exit and Rust parity are **not tested**.

## Saved-state capture acceptance (2026-10-22)

Run C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-crate-attach-20261022j/verify_seal.py. Expected passed:true,17 retained files/13 bindings,two exact bodies/646 bounded records. The verifier checks immutable complete identities/bodies, caller flags and callback-before-attach order, exact mass/damping accesses/setters, count-factor constants, pinned SDK excerpts and matching detach offsets; the seal checks closed files and receipt. Windows can include padding/neighbors and do not establish full ABI/CFG coverage.

A failed predecessor .c read is retained; its exact caller JSON was freshly retrieved. Saved live values, native list contract/stability, dynamic mass/damping effects/units, carry/throw/window/exit and Rust parity are **not tested**. Documentation/whitelist checks are appropriate; no gameplay build or Rust tests for this research-only milestone.

## Offline handoff and detach acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-crate-detach-20261022i/verify_seal.py`: expected passed:true,20 retained files/12 bindings/three exact bodies/370 bounded instruction records. It checks immutable full-identity DB bodies, file-backed selected calls/branches/constants, pinned source excerpts and the closed file set/receipt. The original five root seals were also checked again, and `../../work/publishing/verify-window-exit-index-20261022d.py` still checks66 distinct bodies/69 occurrences/five missing startup stubs. The late detach root is separate from that inventory.

These are offline provenance/static checks. The initial short clear-helper listing ends inside an instruction and remains retained beside an extended loop/return window; only complete cited sites are promoted. No runtime game, gameplay rebuild, Rust tests or ordinary exit test occurred. The final private closeout checks reviewed documentation commit scope, actual remote identity and worktree/index state; any concurrent contributor changes must remain untouched and be reported accurately. Native live restoration/velocity/health/collision/break/exit and Rust parity are **not tested**.

## Throw/impact and continuation-index acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-crate-throw-20261022g/verify_seal.py`, the sibling `scene-window-impact-20261022h/verify_seal.py`, and `C:/Python310/python.exe -B ../../work/publishing/verify-window-exit-index-20261022d.py`. Expected seals:54 files/13 bindings/13 bodies/914 records;25 files/nine bindings/five bodies/463 records. The index checks five pinned manifests/receipts, exact source identities and all66 distinct pass14 body hashes/69 occurrences, plus five absent exact startup procedures and paged queries. It is metadata/identity acceptance, not a native execution or full semantic test.

Raw checks retain branch precedence, Shutdown/drop-before-application ordering, canonical/interface identity, file-backed scalar/default sources, collision-wrapper floating-result use and original glass table order. The first index/verifier draft's five-body undercount was rejected; normalization now handles both manifest schemas and root-relative nested paths, with independent expected per-root counts. Effective live throw settings, physics implementations/units, actual release/throw/collision/window break, exit and Rust parity are **not tested**. No game launch or Rust build/tests occurred for these offline/documentation changes.

## Window/crate offline acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-window-route-20261022e/verify_seal.py` and the sibling `scene-crate-use-20261022f/verify_seal.py`. Expected passed:true: window116 retained files/26 bindings,23 bodies/2,569 instruction records/13 selected dynamic metadata stores; crate76 files/14 bindings,18 bodies/1,093 records/five authored crates/five pickup edges. These independently verify exact immutable identities, PE bytes, owned BSP/propdata and closed file sets. The window query supports health/fields/bodies with bounded paging.

The owned propdata parser agrees with pinned SourcePP on ordered content and preserves stable source/read-lock identities. The three declared packs lack that member; the loose file is bound, without asserting all possible live mounts. Window health17 is authored and profile health15 is conditional successful-parser evidence; live health/max/modifiers remain unobserved. The crate route's outputs precede attachment and cannot prove actual carry/throw. No native game started in this continuation, no input/focus/cursor action followed the owner's deferral, and no Rust build/tests were required for the shared documentation. First-map exit and Rust parity remain false/untested.

## Exit-registration static acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-exit-registration-20261022d/verify_seal.py`. It checks53 retained files (55 including manifest/receipt), seven external identities, exact immutable pass14 bodies and503 PE instruction records, RTTI/datamap/callback/factory bindings and preserved missing registration stub. A draft assertion at the conditional branch was rejected and corrected to the actual callback-store instruction; the rejected draft remains retained. Expected live_trigger_instance_bound/native_execution_tested/runtime_exit_tested/first_map_finished/rust_parity_tested:false. One separate guarded native launch was deferred before Popen because of existing cursor confinement; no runtime result is claimed and the owner's game remains undisturbed. No Rust build/test required for these documentation-only changes.

## Static exit-plan acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-exit-plan-20261022c/verify_seal.py`. Expected passed:true, sealed_files:13, external_bindings:8; acceptance exact_bodies:2, instruction_records:280, authored_entities:27, duplicate_preserving_edges:47, models:5. It verifies immutable exact body identities, PE instruction bytes, original-BSP entity/brush/model bytes and repeated output rows. Retail class registration/live trigger binding, runtime exit and Rust parity remain false/untested. No native game was launched for this static addendum; no gameplay build or Rust tests were required.

## Final SECTION/storage acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-section-route-20261022b/verify_seal.py` offline. Expected passed:true, sealed_files:1504, external_bindings:52, distinct_exact_native_bodies:31 and native_first_map_finished/rust_parity_tested:false. It checks the exact file set and external identities, repeats verify_static.py, verify_v3_windows.py, eta/verify.py, verify_control.py, verify_v5.py and verify_loop.py, and checks bounded queries/observer receipts. No gameplay rebuild is required for this documentation-only publication.

Selected V5:677 contiguous emitted events,157 complete call pairs,19 independently relocated observed hook signatures,5 scoped outputs and3 automatic resume groups. Three SECTION scene times are1.680023909,7.605195522,6.884835720. Fourteen sampled pause groups retain the complete transitions;155 unchanged frames were intentionally suppressed, with dropped-events0. Raw callback/readiness/registered-event arguments and fresh controller/actor generations are checked. Movement acceptance includes63 player snapshots and45 captures/4663 samples, with raw modes0/2/9 permitted only in the named ladder climb/dismount captures and9 only in the named on-ladder snapshot; other walking requires2. Final dismount(-3342.134521,92,80.03125), plus a capture, does not establish a window or exit crossing.

The fresh control has14,003 passive samples,63 player snapshots and47 motion captures/5158 samples; three paused scene-clock plateaus recover near1.6800264,7.6052876,6.8849359 while global time advances. Its first6734-sample watch retains7 clock rewinds while intro01b remains playing with unchanged identity. This is bracketed VM_READ observation, not atomic reads or method-order/timing-fidelity proof. Native research processes closed with checked installed settings/module identities unchanged. The original dense-trace gap and rejected routes remain preserved. Complete animation/audio/event replay, runtime ETA values/typed ABI, crate/window escape, map exit and Rust parity are **not tested**.

## Bounded doorway/SECTION acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-section-route-20261022b/verify_static.py` and `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-section-route-20261022b/verify_v3_windows.py`. Both pass:23 exact bodies,19 entry signatures,15 instruction windows/988 records;1,183 closed call pairs,12 scoped OnStart outputs,43 raw player snapshots and39 motion captures/4,252 samples. Closed native call trees verify PauseThink -> successful CheckEventCompletion -> ResumePlayback at intro scene7.605485 and security03 scene6.883860. The dense windows retain seq1..1375 and1674..3852; the gap and orphan boundary records remain explicit. This is not a continuous native trace or timing-fidelity proof.

The sampled replacement passes13 offline API/memory checks, including suppressed unchanged pause groups and forced complete transition groups. Native sampling/control comparison is pending. Copied named snapshots' frida_attached:false metadata is not instrumentation attestation; actual attach/detach records define the process context. The serialized control route stopped after two blocked pulses; brush1019 is an authored overlap candidate, not a native contact trace. Settings/module cleanup checks pass for the closed research runs. Full scene audio/animation, map exit and Rust parity remain untested. No Rust build/tests were run for these documentation-only changes.

## Natural customs/pen/Barney route acceptance (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-customs-route-20261022/verify.py` and `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-customs-route-20261022/verify_seal.py`. Expected passed:true,25 controller names,2183 selected events/1005 pairs,168 requests/166 accepted nested starts,164 authored caller joins,54 player snapshots and46 motion captures/4416 samples. Ten exact path/hash/address/baseline/original bodies and six relocated hook entries per script pass. Seal461 files/33 external bindings and the preceding doorway seal pass. Five paged-query cases passed;the query marks unpromoted output identity.

Three stale Barney actor reads and three output-only records are excluded from promoted identities. One additional empty guard capture is rejected;blocked/backtracking pulses remain among the46 raw captures. Native pen arguments distinguish the still-valid first*49 caller from three later null callers. Later fresh Barney binding is not backdated. Source clocks,raw entity/model generations and scoped scene-self output context are independently reconstructed. Large MCP replies were exported;record order is canonical,not chronological. The native game closed with selected installed cfg/module identities unchanged. No fresh uninstrumented customs replay,full camera/audio/animation/SECTION/helmet/exit validation or packaged Rust comparison was performed. No Rust builds/tests/Clippy were run for this documentation-only change.

## Native grate crossing and player input checks (2026-10-22)

Run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-doorway-route-20261022/verify.py` and `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-doorway-route-20261022/verify_seal.py`. Expected passed:true,native_grate_crossing_verified:true,617 motion samples,eight captures,one exact native body,six live input records; seal99 files/seven external bindings. Acceptance reconstructs raw movement/input/clock/generation reads, independently compares live field-name strings to PE bytes, and checks BSP brush/side/plane ranges. It rejects the stationary direct-button attempt as input evidence. Native walk stops at the predicted boundary; jump crosses with feet>=48 over the grate and lands beyond it. Settled getpos corroborates raw feet+64 eye coordinates.

PID29660 was never Frida-attached and closed with checked installed cfg/module identities unchanged. Fine alignment altered requested input magnitudes35 and restored450 before walk/jump. Pulse delays are not exact game durations. This is controlled native route evidence, not full map traversal or a packaged Rust test. No Cargo/build/Clippy/gameplay checks were run for these documentation changes; first_map_finished and rust_parity_tested remain false. The prior player-route seal remains unchanged.

## Session 29 owner playtest fixes, zombies, fire (2026-10-22)

- Packaged runs (artifacts/s29, `run.sh <fixture> <frames>`): cancop-throw (pickup -> NPC_MetroPolice.Cupcop.PutItInTheTrash; thrown can: thrown_object_hits 1, logic_achievement.FireEvent 1, throwcan_trigger -> Cupcop.Failure), zombie-look (classic/fast/poison zombies with headcrab bodygroups, capture), zombie-hall (`ent_create npc_zombie` 190 units ahead of the walking player: chase, 9 claw hits in 19 s, zombie cues started after the preload), idle-plaza (60 s at (-2600,-2900,90): 6 METROPOLICE lines, 10 before), barrel-burn (`prop_physics_create props_c17/oildrum001_explosive.mdl`, two pistol shots: General.BurningObject at 2.85 s, explosion at 5.89 s).
- Native: oracle plaza dwell with `developer 1; snd_showstart 1` (snd_showstart prints nothing without developer 1): one !METROPOLICE_IDLE0 in 60 s.
- Regression artifacts/s29-regression: weapons 17/17, attention 26/26, movement 25/26 (doll01); owned suite 55 pass; hl2-simulation 347; workspace release tests fail only the two known release-only should_panic image tests.

## First-map player-triggered scene checks (2026-10-21)

From checkout run `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-player-route-20261021/verify.py` and `C:/Python310/python.exe -B ../../work/hl2-decompiled/scene-player-route-20261021/verify_seal.py`. Expected passed:true,512 events/253 paired calls,six exact baseline/original bodies/six relocated hook entries,and fresh_never_attached_playing_snapshot:true. Independent retained-byte checks reconstruct29 player snapshots plus fresh named scene/actor state,source clocks and entity generations,request input pointers and output self/self/0 identity. Instrumented actual player movement triggers the genuine policy0 passenger scene at114.180;fresh control observes it playing at114.420. Console positions corroborate settled raw feet+64 eye positions;in-motion timestamps are asynchronous.

Both owned native processes closed;selected installed cfg/four-module identities match before/after. Frida changes executable memory and may perturb timing. Earlier wait90 unchanged-position rehearsal,SDK-only input-gate hypothesis,rejected output-activator checker and unresolved strafe boundary remain explicit. Capture labels train-exit/platform are not accepted exits. first_map_finished,ordinary_full_traversal_tested,train_exit_completed and rust_parity_tested remain false. No Rust edits/build/gameplay tests by this research pass;source implementation changes are concurrent work. Parent20261020 evidence/seal remains unchanged;historical16h closure correction and missing exact procedures persist.

## F4 overlay, ent_create and the main merge (session 28, 2026-10-21)

- Unit tests: `ai::spawn` overlay clicks/scroll/filter/escape/common folder, ent_create placement and quoting; `spawn_panel` drawn-row hit test at 720 p; hl2-ui console routing keeps quoted values. Workspace release tests pass except the two known release-only should_panic image tests; owned suite (HL2_ROOT, `--ignored`) 54 pass; strict Clippy and fmt clean.
- Packaged script runs (artifacts/s28, `run.sh`, `mkfix.py`): mouse-props (clicks spawn oildrum001_explosive, wood_crate001a and the filtered items/ammocrate_grenade in the d1_trainstation_02 plaza), mouse-npc (npc_combine_s_elite with weapon_ar2 by clicks), mouse-panel/mouse-common/mouse-page (filter "barrel", common folder with names, wheel + PageDown with 28 rows), entcreate (angles yaw 180). Real mouse input not tested.
- Regression batch artifacts/s28-regression vs s27-regression-b: weapons 17/17, attention 26/26, movement 25/26 (known doll01 PHY root rotation warning); only the Breen slate exposure differs (max 12 levels).
- Final package `bin/hl2-bevy.exe` SHA-256 `3DD773E9607A1B3A324CDB97FFDEB8213290BC4BB20A89DAF93AAAC7FDCCB38F`.

## First-map completion audit and natural starts (2026-10-20)

Verification confirmed `passed:true`, two natural_starts, `first_map_finished:false`, `ordinary_full_traversal_tested:false`, `rust_parity_tested:false`. The new lane reran eleven retained checks,including consolidated seal,independent311-query integration and explicit16h drift acceptance. It rechecks six exact native bodies against immutable path/hash/address/baseline/original rows,six relocated hook prologues,1672 selected events/834 call pairs,raw callback clocks,actor/model generation,input pointers and OnStart output identity. Thirty-two pre-window events remain excluded. Complete exported Evidence is authoritative where MCP transport responses exceeded10MiB.

Native scene2_lcs_intro accepted at10.230 game seconds with genuine gman_high,policy0;train endline accepted at93.165 with genuine citizen_train_1/male_01,policy1 and speech-scene query0. Independent review reconstructed raw input stacks,actors,callers,output addresses and both fresh-control snapshots;these checks are now in acceptance. Relay dispatch/controller serials were not instrumented. Fresh PID53968 without Frida shows G-Man playing at25.860..25.875,then cleared/absent at107.955..107.985;it did not catch endline playback. All three owned launches closed with checked cfg/module identities unchanged. Retained failures include an EOF rehearsal,fixed-length model decoding,old-map prefix,transport overflow,a verifier string-guard/JSON-shape correction,and forward input with identical measured position. No full route,scene completion/audio/camera/animation equivalence or current packaged Rust replay/build/tests were performed. First map remains incomplete;the second-map lane was not advanced.

## Controlled scene-start native observation (2026-10-20)

Documentation validation: expected `passed:true`. It checks the sealed149-file research set without rewriting its manifest, runs verify_static.py and verify_runtime.py from scene-start-frida-20261020, rechecks consolidated first-map metadata, and checks the current documentation diff/whitelist. The original research verify.py also pins its research-time Git revision and document snapshot; that guard is historical and can fail after unrelated implementation commits. Do not reseal or weaken it to accommodate a later checkout.

The native components verify six exact immutable database bodies,496 native body bytes/173 independent instruction starts, bounded static164nodes/166edges, complete selected function-call captures, actor index/serial/raw-field/clock consistency, policy1/query transitions and policy0 control, fresh native output ordering and cleanup/settings identities. Two optional timer samples raced their clock reads and are rejected; decisive function callbacks match raw bytes. The original lifecycle full checker fails its changed Rust-source external binding, which remains a historical source snapshot rather than a native identity failure. Consolidated first-map metadata verification still passes. No Rust rebuild/tests or parity replay was rerun for documentation publication. Private README retains failed/partial probes and limitations.

## First-map scene successor checks (2026-10-18)

Additional parent reruns pass: `campaign-scenes-20261016j-animation-dependencies/verify.py verify`, `campaign-scenes-20261016k-responses/verify.py`, `campaign-scenes-20261018a-arrival/verify.py`, and the separate intro/arrival audit checkers. Animation validation independently reparses stock VPK/MDL/ANI references without producer imports (same research agent,not a separate-agent semantic audit). Arrival's separate audit rederives27 datamap rows,seven exact bodies/seven byte windows and115 selected entities/215 connections. First-map handoff `verify.py --check` checks all66 joins,62 resource plans,620 event occurrences across44 scene instances,seven groups and11 read-only query cases;605 events remain the count across40 distinct first-map resources. Its final package seal now passes with16 explicit gaps and finalized queue/response/speaker references. A separate preseal audit exposed cinematic actor-query KeyError1264;scene808,cinematic1264 and AI321 are now exercised separately. The consolidated package check passes. Queue/speaker verifiers also pass;the latter preserves missing exact SpeakerThink102c38d0 and labels recurring scheduling SDK-only. No runtime/ABI/Rust parity is implied.


Documentation/private evidence only. Scheduler, actor-eligibility, and intro-camera checks all pass. They check exact frozen identities, retained body bytes, private PE witnesses and authored metadata; scheduler additionally checks15 complete spans/2329 bytes. Intro's12 listing windows include padding/neighbors and must not be called complete function coverage. Its absent exact callback103f9110 and rejected56-byte datamap interpretation remain retained.

The scene-scheduler has62 manifest files/20 bindings; actor eligibility85/13. Intro checks12 exact bodies,11 input bindings,33 datamap records,1044 listing records/3098 bytes and52 selected intro entities/154 connections. Runtime audio/camera/movement, ABI, ordinary traversal and Rust parity are **not tested**. Model-dependency finalization and separate intro/arrival audits now pass; rejected intermediate model/datamap drafts remain unpromoted. Queue/speaker and consolidated package checks now pass;native runtime/ABI/Rust parity remain untested.


## Campaign NPC scene research checks (2026-10-16)

Documentation/private research only; no Rust implementation or packaged/native runtime tests were run. Verification checks the finalized root manifest, current installed entity-lump/cache bytes and sealed research bindings; expected `passed:true`. Per-lane verifiers are listed in the private handoff. The independently coded `inventory-audit/audit.py` and `verify_guide.py` reports bind complete installed map/cache identities and canonical guide-v3 derivations; their retained results passed with zero mismatches. The separate first-map audit passed 275 metadata checks. Do not rerun authoring producers or audits that write over finalized output.

The inventory establishes 69 numbered campaign maps plus intro/credits, 77,628 entity records, 1,837 fully decoded cache entries/15,114 events, 760 scene-controller instances, 641 cinematic sequences, 507 AI schedules and 26,488 output connections. Root verification rechecks installed file identities/entity-lump bytes and cache hashes; the independent inventory audit supplies full map SHA verification. The first-map dossier checks authored float timings, event order/enabled state, actor/target candidates and exact output relationships. These are static data/native-evidence checks, not gameplay, ABI, animation/rendering/audio, ordinary campaign or Rust parity. Owner-confirmed native gap `d2_coast_02` remains an expected rejected zero-byte stub, not missing campaign content.

Public acceptance: `git diff --check -- AGENTS.md STATUS.md MODLOG.md docs/DESIGN.md docs/research.md docs/validation.md`, source-only whitelist/path audit and review of those documentation changes. No gameplay rebuild is required for documentation-only changes. Concurrent source edits belong to Claude and were not staged or changed by this research.

Final checkpoint16h: primary seal and read-only rerun pass. Separate-agent final integrity review checks 566 root artifacts, 24 external bindings and 353 lane files against recorded hashes, with the exact root file set matching the declared lane exclusions. Private `research-campaign-scenes-finalization-20261016h.json` retains results; `campaign-scenes-20261016h-final-audit/REPORT.md` records the independent check. These are integrity results, not new gameplay verification.

First-map LOOP successor16i passes, including the parent read-only rerun: 29 manifest files, 15 external bindings, four exact native bodies, four selected complete spans/238 instruction records/673 PE bytes and a four-case disposition table. Actual loop/audio/frame-boundary behavior remains **not tested**. The metadata distinguishes inactive AI_AIM from enabled FACE/LOOKAT; no display/effect was inferred from an inactive authored channel.

Post-seal16j audit: first-map-path-completion's original exact file-set check now fails after11 stale-worker additions. No original file changed or disappeared; the27 original lane hashes and566 parent hashes match. Validation expected `passed:true` and `original_closed_set_checker_passes:false`. It verifies original database/PE checks plus an explicit combined file set and preserved byte copies of additions. Added material is not adopted as semantic evidence. Neither prior seal was rewritten; the original closure failure is preserved.

## Installation setup on main (2026-10-15)

Codex Desktop, GPT-6 family (exact model identifier unavailable). Integration base main `675c9df`; only setup source, dependencies and documentation are included. NPC branches and NPC/simulation source are unchanged. Windows 11, Rust 1.99.0, owned app220 content. This verifies bootstrap behavior, not campaign/native parity.

- `cargo test --locked --workspace -- --skip impact_damage::tests::glass_table_breaks_bottles_on_light_drops_and_keeps_its_row_order`: **459 passed, 48 ignored, one excluded**, doc tests pass (`artifacts/friendly-setup-20261015/main/setup-only-workspace-tests.log`). All five setup/control tests pass.
- The original physics test was explicitly run with `cargo test --locked -p hl2-simulation impact_damage::tests::glass_table_breaks_bottles_on_light_drops_and_keeps_its_row_order -- --exact` and failed at its `std::ptr::eq` assertion (`main/original-physics-test.log`). Its two test-only behavior assertions from the earlier NPC-based feature branch are deliberately excluded from main. The earlier 498-pass feature-branch result and 460-pass main run with that temporary test adjustment are superseded for this setup-only integration. No physics or NPC runtime/test edits are published.
- `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all --check` and source diff/whitelist checks pass. The new Rust module requires no asset whitelist exceptions.
- `scripts/build-bevy.ps1` rebuilt the release package on main. `--setup-preview artifacts/friendly-setup-20261015/main/setup-ready.png` exited 0 and its screenshot was visually inspected: editable path, all four controls, status and Steam instructions are readable. `--no-focus --volume 0.01 --frames 60 --capture artifacts/friendly-setup-20261015/main/gameplay.png --report artifacts/friendly-setup-20261015/main/gameplay.json` finds the owned installation, saves the test preference and captures station02. Test preferences use `HL2_RS_CONFIG_DIR` under ignored artifacts. Startup remains unfocused/paused as requested; this is not a playthrough.
- Main release executable SHA-256: `E3E0E92CC727AF433C2934A98FE1637B517438E19E3A287FA5F7EFEE620EAA56`. Executable/shader hashes are recorded in `bin/build-bevy-info.json`.
- Earlier source-assets checks in `artifacts/friendly-setup-20261015`: install fixtures **4 passed, one owned test ignored by default**, and the owned readiness test explicitly passed. Reproduce with `cargo test --locked -p source-assets install::tests::owned_install_passes_launch_readiness_check -- --ignored --exact`. Cases include secondary libraries/custom installdir, root/subfolder normalization, missing/zero-byte maps, missing core resources, override precedence, stale preferences, Unicode preference paths, corrupt/replaced JSON and Continue/Cancel/validation-response paths. Invalid noninteractive roots exit 1 without a window.
- Earlier `setup-found.png` and `setup-missing.png` were blank and **rejected**. Layout diagnostics showed valid geometry; capture now waits for visible layout, renderer pipeline readiness and a startup interval. Accepted ready/missing views are `setup-ready.png` and `setup-recovery.png`; the additional main setup capture also shows the complete screen.
- Windows computer-use `list_apps` timed out initially, on retry, and after reset/reinitialization. No native input was sent. **Native picker/clipboard interaction, title-bar cancellation and the complete interactive Continue-to-game transition are not tested**; the control/error/response paths have programmatic tests. **macOS/Linux bootstrap is not tested.**

Readiness checks the selected map's leading BSP header and representative required VFS resources; it does not audit all archives/chunks, CRCs, versions or campaign support. Original game files are only read. Screenshots, logs, test settings and rejected evidence stay in ignored artifacts.

## Breakables, displacement/clip collision, teeter hinge (session 16, 2026-10-14)

Packaged d1_trainstation_02, `--volume 0.01 --no-focus --fly`, artifacts/s16; native views in private original-oracle (HDR Full, skill 2).
- **Pistol at bottle #712** (`bevy-pistol-breaks-bottle-skin4.json`, eye (-3300,-2500,128), Bevy pitch -34.4 yaw 4.34): one shot breaks it into 3 garbage_glassbottle003a chunks drawn in the parent's skin 4 (green; bottle-after1.png). Native T232957Z at the same view: one bottle breaks into green chunks too, but native's bullet struck the plastic crate first and pushed it back; ours hit the bottle directly.
- **Pistol at the teeter-totter seat** (`bevy-pistol-breaks-teeter-seat-chunks.json`, eye (-4851,-3611,80), pitch -26.6 yaw 90): seat (Wooden.Medium 30, bullets 0.75, pistol 5) breaks on shot 8 into 4 WoodChunks (no .phy gibs) spread along the board, debris, on the ground at z 1-2 (teeter-broken.png). Native T235049Z: level at rest (same as ours), visibly rocking after 2 shots and broken by shot 5; ours rocks ~5 degrees over 7 shots even with the SDK bullet impulse at the hit point. Open.
- **Terracotta pot #491** (playground, eye (-4205,-3596,40) pitch 25 yaw 180): before, it fell through the displacement 9 units onto the brush below and broke under the glass table (pot-ours.png); after the terrain winding fix it rests upright at z 0.39 (base 0.45 above the gravel, 0.5 margin) like native T231808Z (pot-ours3.png vs native pot.png). With Rapier's internal-edge correction still on, the resting pot jittered, wandered 2.5 units and tipped over within 5 s (rejected).
- **Teeter seat at rest:** before, it overlapped a DETAIL|MONSTERCLIP brush by ~14 units and was flung at up to 1600 u/s (contacts at -13.8 units with the clip brush); now clip-only brushes have no contacts with physics objects, the seat-base pair is disabled (logic_collision_pair) and the SF 8 hinge holds the seat level at (-4851.36,-3491.65,19.78) for 400 ticks.
- Native pot probes T231934Z/T232019Z (ent_dump/ent_text via !picker): rejected twice, the picker named nothing.
- **Idle sleep:** `awake_bodies` in the hall (eye (-3356,-2520,128), fly, no input): 37 at tick 60, 1 at ticks 300/600/1200/1800 (physics_ms 1.04-1.11). Session 15 counted 7-38 bodies that never slept.
- **Regression batch artifacts/s16-regression:** weapons 17/17, attention 26/26, movement 25/26 (the known doll01 PHY root-rotation warning only); finals vs s15b-regression mean 0.00-1.37 (Breen slate exposure; max pixel 8), Breen feeds identical, Kleiner feed 336 pixels at the mouth (lipsync timing), attention 0.05-0.58.

## Stacked props and prop CCD cost (session 15, 2026-10-13)

Constraints (`bevy-playground-constraints.json`): tic-tac-toe blocks at hinge heights z 63/46/29 (play1.png); teeter seat (-4848,-3488,19); swing seats and carousel at z -10 as before. Carried bottle (`bevy-carry-bottle-shove.json`, now from (-3356,-2520)): crouch works while carrying; bottle minimum z 66.5 (floor rest 66.6); held bottle overlapping the crouched hull by 0.6 froze the player via CheckStuck until debris props (SF 4) stopped colliding with the player (now 0 stuck samples). Regression batches artifacts/s15-regression and s15b-regression: 25/17/26 (doll01 only), finals vs previous mean <= 1.03 / 0.59, feeds identical.

Studio decals: `bevy-studio-decal-cop.json` (posed terminal_side_cop, 3 pistol shots): 2 blood decals built (sdecal3-zoom.png), 1 grazing hit empty (1/3 built before re-shooting along the shot onto the skin). `bevy-studio-decal-bugbait-cop.json` (200 units): 1 BeerSplash model decal over 1788 triangles, tint 0.08 (alley light). Native oracle T160814Z (bait at the queue citizen's back from (-3800,-2248)) shows no clear stain on dark clothing; ours at the same views (`bevy-studio-decal-bugbait-citizen.json`) neither; the queue state differs. Inconclusive.

Gibs: pallet #327 launched into the hall wall (`bevy-pallet-launched-into-wall.json`) spawns 7 wood_pallet001a chunks (gibcap.png mid-break; the intact pallet at the same spot, intact.png, has the same cool lighting); `bevy-pallet-gibs-fade.json` (look away at tick 100): alpha falls after each chunk's fadetime (2 s / 10 s) and all 7 are removed by 20.4 s. Native not compared.

Packaged d1_trainstation_02, `--volume 0.01 --no-focus`, artifacts/s15; `step_ms` = whole fixed host step.
- **Pallet off-center onto plaza cop #427** (`bevy-pallet-tips-off-plaza-cop.json`, eye (-1978.8,-2267.4,64) yaw 180, pallet #882 posed at (-2048,-2272,130) roll 10): before, physics 20-40 ms per step for ~0.7 s while it tipped off (the 15 ms tick falls behind: owner 46 -> 17 fps) and 3-7 ms idle; a temporary Rapier `profiler` build attributed it to the CCD time-of-impact search (17-26 ms; broad+narrow+solver ~2 ms) with 38 awake bodies at idle. After CCD gating: worst 2.5 ms, idle 1.1-2 ms. The posed terminal cop (`bevy-pallet-tips-off-npc-hull.json`) was already cheap (the pallet fell off flat).
- **Crate on box** (`bevy-crate-on-box-stack.json`, crate #715 dropped onto box #710): crate-box origin offset 20.404 with summed skins, 19.904 now (box z 76.392 both). Native not measured numerically.
- **Pallet launch** (`bevy-physcannon-pallet.json`): y -4235/-4012/-3849 at f305/f320/f335 as in session 14, rest -3479 (session 14 -3495; native -3572; tumbling diverges). Soft CCD variant rejected (first-bounce z 75, rest -3467).

## Player/prop contacts, NPC hulls, prop drag fractions (session 14, 2026-10-13)

All packaged runs on d1_trainstation_02 with `--volume 0.01 --no-focus`, reports in artifacts/s14 (`hull_contacts`, `shadow`, `physics_ms`, `carrying` sample fields).
- **Stuck on props** (`test-inputs/bevy-player-on-box.json`, `bevy-player-walk-into-boxes.json`, `bevy-player-push.json`): before, landing on cardboard box #710 sank it ~1.5 units into the floor (the explicit 85 kg weight impulse) and its rebound overlapped the hull 0.7-1.5 units (stuck); walking diagonally stuck the player on #711 for 230 ticks. After: 0/28 and 0/42 stuck samples; the wall push leaves only <0.01-unit momentary contacts; box rest (-3360.0,-2607.9) vs native (-3358.3,-2607.4). Rejected on the way: a 0.25-unit inset shadow (a box rebounded off the wall into the gap), a velocity clip alone and a "blocked" rule alone at the wall jam, a kinematic shadow (not retail).
- **Frag +USE** (`bevy-frag-use-pickup.json`): thrown at the feet, picked up via the FCAP_USE_IN_RADIUS sphere search, carried until the fuse (capture fraguse-held.png). Native not compared.
- **NPC hull** (`bevy-player-on-npc-hull.json`): feet stay at 137.0 (posed cop origin z 65 + 72) while moving 21 units over the shoulder; the pre-change build slid off. SDK-derived; native not captured.
- **Pallet on cop** (`bevy-pallet-on-npc-hull.json`, pallet placed 110 units up over the posed cop): physics step mean/max 25.5/62.2 ms with model colliders vs 4.7/9.4 ms with the hull; the pallet rests at z 76.9 on the hull.
- **Pallet launch vs native T021822Z** (`bevy-physcannon-pallet.json`): y at 0.08/0.45/0.9 s and rest: ours -4235/-3899/-3673/-3521, native -4258/-3904 (0.47 s)/-3711 (0.91 s)/-3572. Counterfactuals: old -4246/-3999/-3843/-3769; stored fractions only -4235/-3911/-3679/-3539; plus IVP axis pairing -4235/-3894/-3690/-3529; axis pairing only -4248/-3990/-3835/-3775. Frag replay (owned, best RMS lob/roll/high/plaza): stored fractions 31.7/16.3/3.4/40.1, both 21.2/65.0/-/-, kept estimate 27.6/16.4/3.8/12.8.
- **Cop impact kill** (`bevy-pallet-kills-cop-physdamagescale1.json`): terminal_side_cop has map physdamagescale 0; with `AddOutput physdamagescale 1` a 20 kg pallet at 1500 u/s kills it on contact with the hull; without, it is unhurt.
- **Contact margin and prop damage (late session 14):** crate #715 drop (`bevy-crate-drop-rest.json`) rests at 71.921 (native authored 71.957; 71.421 without the margin); pallet #327 into the hall wall (`bevy-pallet-launched-into-wall.json`) breaks with the launch flag, survives without; pallet #882 street launch rests at y -3495 (native -3572) unbroken (map physdamagescale 0.0001).

## Bug bait, player shadow and plaza cop vs native (session 13, 2026-10-13)

Bug bait (eye (-4200,-224,1) setang 0 180 in the d1_trainstation_02 spawn room; native T012846Z, ours `test-inputs/bevy-bugbait-wall.json`): native leaves a dark reddish stain right of the crosshair; ours with the retail subrect decal lit by the wall lightmap gives a similar stain (artifacts/frag-s13/bait-wall-crop.png). The standalone decals/beersplash texture (10% mean alpha) was nearly invisible: rejected. Earlier floor/outdoor comparisons were invalid (the "splash" was a floor texture stain in both).
Player push (eye (-3356,-2520,128) yaw 270 into cardboard_box001a #710, 5 kg): native 0.5 s y -2605.7, rest (-3358.3,-2607.4) (T012535Z); ours 0.45 s -2603.2, rest (-3359.0,-2608.7).
Plaza cop #427 (physdamagescale 0): native wood_crate001a launch shatters the crate, cop health stays 40 (ACT_FLINCH_PHYSICS); with `ent_fire metropolice_plaza addoutput "physdamagescale 1"` a 30 kg oildrum001 brings him to -60. Native spawned pallet launched from (-2330,-2272,60) setang 4 0 rests ~845 units away near (-1485,-2223) (T020048Z; no cop in that run: the plaza cops spawn randomly, so the pallet kill is unconfirmed).

## Frag rigid body (session 13, 2026-10-13)

Owned replay (`cargo test --release -p hl2-bevy owned_frag -- --ignored --nocapture`, HL2 installed): SDK launch math from the native eye/angles, seven spins per case, compared by time since the release command minus the native spawn delay. Best/mean RMS: lob 27.6/77.9, roll 16.4/16.5, overhand (setang -30 -20) 3.8/7.8, plaza (-10 12) 12.8/40.4, wall 44.1/81.5. Swept box: 92.1/22.3/13.1/44.7/105.8 (best). Bounds asserted: 35/30/8/25/55.
Native wall throws (oracle, eye (-3000,-1998,128) setang 0 180, timescale 0.25, `ent_text npc_grenade_frag`): T000533Z 0.661 s (-3157.6,-2002.0,163.5), 1.639 (-3134.0,-1999.3,66.2), 2.085 (-3123.3,-1992.8,66.1); T002157Z 0.707 (~-3145,-2044,~66), 1.217 (-3144.3,-2064.4,66.1), 1.673 (~-3192,-2069,66.1), 2.061 (~-3169,-2077,66.1); T002243Z 1.498 (-3192.1,-2092.2,69.7), 2.087 (~-3192,-2092,66.2). Native stays within ~18-60 units of the wall, sometimes pops up (z 163 at 0.66 s), drops and rolls along it (once into the door recess). Ours (packaged `test-inputs/bevy-frag-wall.json`, spin -0.5): pops up to z 156, lands ~90 units out: larger rebound than native for that spin.
Rest height: native frags at rest z 66.1-66.2 on the z 64 platform; ours 65.7 (hull radius 1.808). Ground-level captures artifacts/frag-s13/box-close-nw.png and top-se.png.

## Cloud arsenal/physics validation (session 12, 2026-10-12)

Frag rigid body (`--frag-rigid-body`, Rapier body from w_grenade.phy) vs the session-11 native samples, packaged, compared by time since spawn: overhand flight RMS 3.4 (max 5.4); roll RMS 14.0 (swept box 22.4); lob RMS 106.6, end 169.8 (stops on landing, body upright, native rolls on); trainstation throw RMS 42.6, end 56.7 (swept box rest within 4). Default stays the swept box.

Drag: retail law (drag.rs) with native `air_density` 2.00 gives the frag hull a tumbling-average 5-7e-4/unit vs the native fit 6.4e-4 (unit test). Gravity gun: native hold view T191304Z (eye -3490,-2110,128, setang 35 236): after the world-FOV size factor our holding glow matches the native size and colour (artifacts/cloud-validate/hold-compare2.png); claws open while holding in both. Launch: native draws a beam and sparks (ours none). Rejected twice each: native launch trajectory (ent_text overlays) and native bolt trajectory (command buffer overflow at host_timescale 0.1; no overlay at 0.25).

RPG: native T194927Z (timescale 0.25) rpg_missile at (-2291.0,-1846.2,261.4) ~0.80 s after +attack; ours at that x after 0.78 s: y -1847, z 264 (packaged bevy-rpg.json report).

Regression batch artifacts/cloud-regression: weapons 17/17, attention 26/26, movement 25/26 (doll01 "unsupported PHY root rotation" warning: new reporting from the physics branch's wider .phy reading; the prop keeps its render hull as before).

## Frag grenade vs native (session 11, 2026-10-10)

Native (oracle, HDR Full, skill 2, `ORACLE_GIVE=weapon_frag`, d1_trainstation_02 eye (-3104,-2018,128)): positions from `ent_text npc_grenade_frag` with `developer 1` (SDK DrawAllDebugOverlays draws entity overlays only with developer), times from the oracle command log at host_timescale 0.25/0.1 (latency uncertainty ~0.05 s game time). Throw A (setang -30 -20): 8 in-flight samples 0.20-1.34 s after release, e.g. (-2954.4,-2080.9,231.4) at 0.199 s and (-2210.7,-2351.5,373.4) at 1.335 s. Throw B (setang -10 12): (-2287.2,-1852.6,143.0) at 0.96 s, bounce off the monument, rest (-2098.9,-1747.5,18.1), gone (exploded) between 2.9 and 3.4 s.
Model fit (SDK launch: eye + 18 forward + 8 right, (forward + 0.1 z) x 1200, sv_gravity 600): no drag RMS 195.6 units, linear drag 10.3, quadratic drag c = 6.4e-4/unit 3.7 (spawn 0.045 s after the release command). Throw B predicted (-2288.6,-1852.9,140.4) vs native (-2287.2,-1852.6,143.0). Packaged Bevy after the change (`test-inputs/bevy-frag-high.json`): 19.7, 11.8, 10.4, 12.7, 15.0, 14.2, 7.1, 9.0 units from the native samples (consistent ~1 tick lag inside the timing uncertainty); before the change the model error reached ~370 units. Throw B in Bevy (`bevy-frag-native.json`) rests at (-2102.6,-1747.6,20.0).
Lob/roll (secondary standing / crouched; native sessions view-d1_trainstation_02-20261010T040222Z and T040313Z, release view setang 25 -20, timescale 0.1, positions by ent_text): native lob lands on the sidewalk (z ~68) ~0.27 s after spawn, rolls at ~155 u/s along +x to the curb and drops to the street (z 2.1) at ~1.4 s; native roll goes ~570 u/s on the sidewalk, drops off the curb (~530 -> 335 u/s), and slows to ~76 u/s by 2.2 s while curving. Surfaceprops (installed scripts/surfaceproperties.txt): grenade friction 0.9 elasticity 0.01 (base metalpanel), concrete 0.8/0.2, tile 0.8/0.3, default 0.8/0.25. Packaged after the contact model (`bevy-frag-lob.json`, `bevy-frag-roll.json`, compared by time since spawn): roll RMS 22.4, end 21.2 units; lob 4.7 / 0.5 units through the landing, then 11-151 units (ours keeps its heading at ~120 u/s; native rolls along its own axis); overhand monument throw 10.9 / 8.3 units in flight, then ours stops on the ledge where native rolls ~45 u/s for 1.4 s (end 69.5). Constant vs speed-proportional rolling resistance was swept (a 0-190 u/s^2, k 0-1.4/s): only the constant 190 fits the roll; neither fixes lob/overhand post-landing.
Fuse (native session view-d1_trainstation_02-20261010T043539Z, timescale 0.1, overhand setang -10 12): grenade present 2.99 s after the release command, explosion fireball at 3.20 s, smoke only at 3.32 s; with the 0.045 s spawn delay native detonates 2.94-3.15 s after spawn (ours 3.045 s, SDK think ticks). The same throw came to rest at (-2100.8,-1775.4,17.3), 28 units from the earlier native run (-2098.9,-1747.5,18.1): random spin makes native post-landing positions vary run to run.
Audio (per-process recordings, private arsenal-20261009/audio, native volume 0.05 vs ours --volume 0.05 --mute-ambient, lob at the plaza): native Grenade.Blip onsets found by cross-correlation with our clean blip at 0, 1.057, 2.102, 2.415, 2.740 s after the spawn blip (SDK think ticks 0, 1.05, 2.10, 2.415, 2.73; ours identical); blip window levels -44.4 dB native (ambient-subtracted, noisy) vs -45.7 dB ours. Second recording with `stopsound` in the pull view (ambient was back at -44.6 dB by the throw): native blip peak -38.4 dB vs ours -37.3 dB (match within ~1 dB); tentative native impact transient -45.7 dB (about -47.7 dB after ambient subtraction) 0.31 s after spawn vs ours -50.6 dB at 0.24 s, so ours may be ~3 dB quieter. Two attempts at isolating the impact in the plaza; next try a quiet map area instead.
Trail (owner report: wonky/less smooth): replaced per-segment quads by one strip; native vs ours at 0.21 s after release (artifacts/arsenal-s11/trail-compare.png: native, before, after). Shape and fade now match; the native core is ~2x brighter (red excess ~100 vs ~50, half-max width 4-5 px vs 3 px) because Sprite materials blend in gamma space natively (DESIGN 11f). Regression batch on the branch at 0e41ccb (artifacts/arsenal-regression): movement 26/26, weapons 17/17, attention 26/26; final captures vs artifacts/damage-regression: mean absolute differences 0.00-0.83 except the Breen slate 2.68 (known 0.64-0.68 exposure variance) and attention book-edge pixels (physics noise); no Breen feed change. The *-difference.png masks compare against old historical baselines and are not identity evidence. The batch has no frag fixture; rerun before the single 13b merge.

## Player damage, fades, damage indicator, HEV voice (session 10, 2026-10-09)

Packaged on d1_trainstation_04 (`--map d1_trainstation_04`, no globals when loaded directly): `test-inputs/bevy-player-death.json` (fatal landing at (-4584,-4163) from eye z 1400; Player.FallDamage + Player.FallGib, no HEV, respawn with 100 health) and `test-inputs/bevy-player-hurt.json` (suit; trigger_hurt *32 DMG_FALL at (-5608,-4783): !HEV_DMG5 at 0.15 s, death at 0.54 s with Player.FallGib and HEV_DEAD1). trainstation_02 drops keep health 100 (gordon_invulnerable on). Native oracle with `ORACLE_SETUP="noclip;cl_drawhud 1"` (the setup's own noclip toggled off, HUD shown), 6 s after death: trigger_hurt death native (255,64,50) / ours (255,60,47) mean RGB, red saturated everywhere in both; fatal landing native (253,0,0) / ours (255,0,0) uniform (black fade under HudPlayerDeath). Owned test: HEV sentences render within 5 ms of their authored {Len} (HEV_MED0 stale). Batch artifacts/damage-regression 26/17/26. Not compared: ramp timing (the oracle captures after a dwell) and HEV audio levels. Private notes: work/hl2-decompiled/player-damage-20261009/README.md.

## Soundscapes and barrier hum (session 9, 2026-10-08)

Barrier: packaged `test-inputs/bevy-barrier-hum.json` with `--audio-trace` and a per-process recording; the touch loop (2.69 s) stays continuous for 7.8 s and 6.7 s inside the trigger and stops on leaving. Soundscapes: packaged `test-inputs/bevy-soundscapes.json` (spawn, hall at (-4304,-722) eye 128, outside at (-3104,-2018) eye 128, 12 s each) and native oracle views at the same places with `ORACLE_SETUP="volume 0.05;snd_mute_losefocus 0"`, both recorded per process. Background medians (dB): spawn -56.0 native / -58.7 ours, hall -53.5 / -51.9, outside -44.7 / -38.1 (open). Native stays silent while unfocused unless `snd_mute_losefocus 0`. Batches artifacts/ambient-inputs-regression and artifacts/soundscapes-regression: 26/17/26.

## Audio verification method (session 8, 2026-10-08)
Session 27 (2026-10-21): for short distance-dependent sounds compare a far-only stretch of a per-process recording (trace: every play at the same premix, e.g. `#dv16`) against native at the same layout; check the trace's `started` volume too. Our far NPC gunfire measured -99 dB there because spatial players started at volume 0 for a frame (fixed a782904); the 25 ms far crack vanished while the 125 ms near layer survived, so level-only checks at mid range had missed it. Native layout observed via per-process recordings.


Use this method for any "sound is cut / sounds different" report. Sink lifetimes and sample counts alone missed a real defect.

1. **Lifecycle:** run the packaged game with `--audio-trace <file.jsonl>`. Each line records a request (cue, frame, scene time, paused), a sink start, and a removal with `last_position` vs `duration`. A sound removed early shows `remaining` well above the ~10 ms position granularity.
2. **Decoder values:** the owned ignored test `installed_weapon_selection_backend_preserves_full_duration` compares the backend decoder's samples with the WAV's PCM, from the first sample.
3. **What actually reaches Windows:** record only the game's process tree with the private Microsoft ApplicationLoopback build. Arguments: `<pid> includetree <out.wav> <dwell ms>`. The tool prints "10 seconds" but honours the dwell; the session 8 files are 40 s long. Do not use whole-endpoint loopback, which picks up other apps. Use `--mute-ambient` so the non-positional map ambients do not mask cues.
4. **Measure, don't eyeball:** align each occurrence to the source WAV by cross-correlation, using later parts of the sound so an altered onset cannot bias the alignment. Then compare the energy of each authored segment relative to the first (dB), and per-window correlation and gain over the first 30 ms. Avoid fixed-window envelopes normalised to their maximum: window alignment with a sharp attack biases them. Avoid high-pass cutoffs inside the sound's own band.
5. Reference recordings: the original file, and when useful a local one-off recording of another player (e.g. the historical Macroquad host). Native HL2 per-process recording is the parity reference when available.

Known backend behaviour: rodio 0.22 misreads the first 512 samples of any sound not in its mono 48 kHz filler format, so all waves are converted to 48 kHz at load (`hl2-bevy/src/audio.rs`).

## Owner report milestone (2026-10-08, Codex gpt-6.1-sol)

Owner follow-up correction: only plaza barrier proximity fading is fixed; scrolling animation remains broken. Earlier changing-UV observations did not prove visible motion. Frozen bursts establish rendering stability only. Revalidate temporal animation in an unpaused packaged run beside native HDR before marking it fixed. This correction changes documentation only; runtime tests/builds were **not rerun**.

344 normal and 33 owned workspace tests passed; strict `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` and diff checks passed. Packaged SHA256 `6E6C7FE4ED4C5988553739F37F596F33CB632F8765937AEAFC3B0B4D0330A3B2`.

Run `C:/Python310/python.exe ../../work/publishing/run_gesture_layer_checks.py <new-outdir>` then verify_bevy_movement.py `<outdir>/partition-movement-final.json --capture <outdir>/partition-movement-final.png`, verify_bevy_entities_weapons.py `<outdir>/partition-weapons-final.json` and verify_bevy_attention.py `<outdir>`: 26/17/26 passed in artifacts/owner-reports-regression. Captures completed with zero pose/visibility mismatches; station03 retained its 25 known material errors. Historical pixel baselines differ; no image-identity claim.

Weapons `--capture-burst 120` with volume0.01/no-focus and flicker_check.py: 0/121 lost. Barrier positions (-1856,-650/-800/-1200,eyeZ60), yaw90/pitch0, exposure2, times1.50/1.95 select near frame0, middle24/25 (close layer2), far30 black. 61-frame bursts have no shield-region disappearance; small unrelated pixel variations remain. Four monitor times10.65/10.8/10.95/11.1 show Y translations -9.6915/-9.828/-9.9645/-10.101; frozen 31-frame bursts are identical and only establish rendering stability. Corrected seeded HUD fixture renders the separate owned additive brush. Native HDR references are private oracle T012742Z (shield; module-hash helper failed) and T014407Z (monitor; actual loaded hashes verified). These are controlled views, not a campaign playthrough or complete pixel parity.

Audio: exact decoded sample counts and isolated full-tail correlations passed on the prior F5930198 package. Two contaminated system-loopback captures were rejected. Owner cutoff not reproduced; focused manual/native audible switching **not tested**. The one 640x360 window was this scoped audio run; future audio runs use1280x720. New runtime captures use normal1280x720.

Viewmodel flicker fix (2026-10-08): weapons fixture with `--capture-burst 120`, two runs, 0 of 121 frames without the viewmodel; before the fix 1-9 of 61 frames per run lost it (bisect 0dc8291/1028388/6a7455d clean, 8ee25d2/1640df0/994df99 affected; captures in artifacts/flicker). Batch artifacts/bloomfix-regression: captures within 9 levels of artifacts/bloom-regression, movement 26/26, weapons 17/17, attention 26/26.

## Session 5 HDR path vs native HDR (2026-10-07)

Native reference: owner's real game runs mat_hdr_level 2; the oracle now passes +mat_hdr_level 2 +skill 2 (console confirms). Earlier native captures in this file were LDR (mat_hdr_level 0 in the oracle's Steam-Cloud-mirrored config). Settled native session view-d1_trainstation_02-20261007T164900Z (ORACLE_DWELL 15): mat_hdr_tonemapscale plaza 1.998, hall 1.880. Bevy (wip/hdr-path at merge) plaza scale 1.80-1.98: street (132,120,87) vs native (162,144,100), sky (93,92,93) vs (102,101,102). Hall during the broadcast (tick 1660) scale 1.92: wall (143,127,93) vs (159,139,100), screen (184,158,123) vs (181,153,121), left windows (68,58,37) vs (159,150,118) (envmap absent). Slate (native T165556Z scale 0.65): Bevy 0.69, cyan screen with white glyphs as native; native brighter while its exposure was still adapting. Regression batch artifacts/hdr-regression: complete, 0 mismatches, movement 26/26, weapons 17/17, attention 26/26; images change everywhere (exposure); baselines archived to artifacts/baseline-archive-20261007-hdr and replaced.

## Session 5 jumbotron, lightmap headroom and regression batch (2026-10-07)

Slate (pre-broadcast, tick 230, test-inputs/bevy-monitors-breen-slate.json) vs native view-d1_trainstation_02-20261007T054643Z/slate.png: the toolsblack frame now hides Breen around the slate as in native; screen mean RGB went (76,97,82) -> (80,118,100) after the 2x lightmap headroom -> (78,122,114) after linear UnlitTwoTexture modulation and `srgb?$color2`; native (76,156,154). Glyphs (165,199,199) vs native (175,214,218). The slate luxels are linear 128 in both lightmap lumps; native's HDR path saturates G and B further. A rejected 16x cap gave (105,229,230).

Plaza (d1_trainstation_02, eye -2206 -1669 100.18, yaw 90): new native capture view-d1_trainstation_02-20261007T152043Z/plaza.png. Mean RGB native/old/new: sunlit street (136,121,80)/(94,90,74)/(114,103,74), yellow building (93,78,48)/(73,63,41)/(75,64,42), hotel (87,79,58)/(72,66,49)/(73,66,49). Every sampled region moves toward native; the remaining gap is consistent with the unimplemented HDR path.

Batch artifacts/session5-regression (run_gesture_layer_checks.py): all cases exit 0, captures complete, 0 pose/visibility mismatches; movement 26/26, weapons 17/17, attention 26/26. Pixel changes are expected: brighter sunlit luxels (movement, campaign), static decals (Kleiner scene notes, Breen backdrop) and the monitor colour path. The Breen broadcast now matches native session T053505Z (backdrop panels, logo, scanlines, colour); Breen's framing still differs. Weapons and the Kleiner feed are unchanged within 3 levels. Old baselines: artifacts/baseline-archive-20261007-s5; the batch images are accepted, plus new partition-breen-slate baselines.

## Native trainstation_02 jumbotron comparison (2026-10-07)

Native view session view-d1_trainstation_02-20261007T053505Z (run_view_oracle.py, eye -3753 -2290 469, yaw -90, about 24 s after load) vs Bevy partition-breen-screen-final. Breen's broadcast, framing and hall lighting match. Correction (owner review): the yellow shape behind Breen is not see-through. It is his studio backdrop, the infodecal decals/decal_posterbreentv (Combine panels and logo), which Bevy did not render. Static infodecals are now projected (see the static-decal entry); the feed then matches native, apart from a slightly cooler native tint. Native colors are slightly more saturated. Shaft brightness after the rendercolor fix is comparable; no exact luminance match is claimed.

## Kleiner movement and new regression views (2026-10-07)

npc_kleiner uses the shared human ground controller (SDK and retail spawn agree). Batch artifacts/kleiner-regression (run_gesture_layer_checks.py, now 11 cases including partition-breen-screen-final and partition-kleiner-scene-final): all complete, 0 pose/visibility mismatches, attention 26/26. The previous partition baselines are archived in artifacts/baseline-archive-20261007, and the batch's images are accepted as new baselines (lighting, godray fix, new views).

## Source model lighting (2026-10-07)

328 normal and 25 owned tests, strict Clippy/fmt. Native close-ups (oracle session security-scene-20261006T204141Z) vs packaged Bevy test-inputs/bevy-face-security-1805/2245.json in artifacts/lighting: skin RGB is 95/66/45 vs 93/64/42 at 18.05 s, and helmet/hair tones match at 22.45 s. Native corridor view-d1_trainstation_03-20261007T041303Z vs the campaign fixture (artifacts/lighting/compare-corridor.png): door and pistol lighting match. The earlier corridor session T040936Z is rejected (cursor captured). Regression batch artifacts/lighting-regression: all cases complete, 0 pose/visibility mismatches, and station03 keeps its known 25 texture errors. Pixel changes are model relighting; the Breen baseline predates the godray fix. Retained smoke artifacts/lighting/retained-smoke.png.

## Facial flexes render in Bevy (2026-10-06)

Bevy loads each NPC model's flex data at setup (`LoadedMap::flexes` -> `rendering::FlexModels`; load failures go to texture_errors). Batches carry each vertex's (bodypart, mesh, mesh-local vertex). Each frame, when an actor's flex controller values change, controllers are mapped by name into model order, flex rules run, and the retail weights produce bind-space position deltas. These are written into AnimatedMesh bind positions; GPU-skinned meshes get the deformed positions patched in place, and the CPU path is forced to resample. Normals are placeholders in this renderer (lightmapped), so normal deltas are not applied. The retained host does not apply flexes yet (**not implemented**). Packaged security_02 captures: Barney's face visibly changes at 18.05 s (lowered lids, brow and mouth shape) against the earlier no-flex capture, and only subtly at 22.45 s (profile; diff box around the head). Attention 26/26; strict Clippy/fmt; 315 normal tests. Not compared with native facial frames yet; delayed-weight smoothing, eyelid/iris interaction and lip sync are missing. Bevy package `CFDBD76D928084EE2B0863E2D7F488DD319FB87E649D276BA59E5F902E060530`. Evidence: artifacts/flex-render/face-compare.png.

## Scene flex tracks drive controller values (2026-10-06)

Compiled-scene flex tracks evaluate like SDK CFlexAnimationTrack::GetIntensity. Samples are bounded by virtual zero samples at 0 and the event duration, and the zero value is the default edge zero position (binary scenes carry no edge overrides). Per-sample curve types cover hold, linear, ease in/out/in-out and the default normalized-X Catmull-Rom; B-spline, Kochanek-Bartels, simple cubic and exponential decay fall back to the default. Values clamp to 0..1 and remap to the track range, and stereo tracks use the balance samples for `right_`/`left_` controllers. CBaseFlex::AddFlexAnimation blending is applied per tick (orig x (1 - w) + value x w, with w = event intensity; the CSceneEventInfo weight ramp is approximated as one), after ProcessSceneEvents' 0.95-per-think decay scaled to the fixed step. Owned security_02 run: Barney's controllers include smile, left/right cheek raisers, corner pullers, inner/outer raisers, lid tighteners, lowerers and upper raisers, plus head_rightleft/updown/tilt (which in the SDK also feed head control; not yet connected). Tests: 315 normal tests, strict Clippy/fmt. Rendering of the vertex deltas is the next step. Model surfaces now record their studio bodypart/model/mesh and each vertex's mesh-local index (`Surface::flex_source`); the owned test confirms every flexed Barney/Kleiner mesh has a surface covering at least 90% of its flex vertices.

## Facial flex data reader (2026-10-06)

`source-assets::flexes` reads flex descriptors, controllers (type, name, range), flex rules (RPN ops) and per-mesh flexes. It traverses every model of every bodypart, decodes the four-point target ramp, flexpair and vertex animations (float16 position/normal deltas; wrinkle stride 18), and rejects pre-converted fixed-point files. Rule evaluation follows SDK CStudioHdr::RunFlexRules, including 2-way, n-way, combo, dominate and DME eyelid ops; invalid ops are skipped. Vertex weighting follows the retail StudioRender R_StudioFlexVerts (client 1001c0b0, private static review): target ramp per descriptor and pair, side blend, and speed blend between current and delayed weights (delayed = current here). Owned check: Barney has 73 descriptors, 54 controllers, 63 rules, 4 flexed meshes and 11,329 vertex deltas; Kleiner 71/54/63/7/12,575. Driving `jaw_drop` to its maximum activates mesh flexes on both. Not yet connected to scene tracks or rendering.

## Native comparison with matched campaign state (2026-10-06)

The native oracle (`security-scene-20261006T163254Z`, 1% volume, no focus steals logged) now folds the room cameras and removes the faceplates before security_02. At 18.05 s, both the original and Bevy Barney turn their heads toward the player; at 22.45 s both face the consoles. Remaining visible differences: the original still wears the separate `helmetBack` prop, his face animates (flexes, not implemented), and our Barney renders about 5 units beside his mark although the simulation reports his feet exactly on `mark_barneyroom_monitor_3` (by projection the original stands on it), so a root offset in his idle pose is suspected and not yet diagnosed. Comparison image: artifacts/head-security/native-vs-bevy.png.

## Pose-parameter blends, autoplay sequences and head control (2026-10-06)

Owned census: the shared human model `models/humans/male_shared.mdl` defines pose parameters move_yaw, aim_yaw/pitch, body_yaw, spine_yaw, neck_trans and head_yaw/pitch/roll. Its hidden sequences body_rot_z, spine_rot_z, neck_trans_x and head_rot_z/y/x are DELTA|POST|AUTOPLAY three-way blends, one per parameter, with reversed authored ranges. Barney's gesture sub-sequences are 3x3 blends on gesture_height/width. Rigs now keep model pose parameters merged by name, every blend animation of a sequence (`BlendGrid`) and the autoplay list; autoplay sequences always load. Sampling follows SDK Studio_LocalPoseParameter (local range, loop wrap, group index estimate) and BlendBones (QuaternionBlend, position lerp, bones with sequence weight). Selections whose animations are all zeros skip SlerpBones like CalcPoseSingle returning false, which also stops all-zero non-delta sequences pulling bones toward bind. Composition order follows C_BaseAnimating::StandardBlendingRules: base, gesture layers, then autoplay (cycle = time x Studio_CPS, weight one); sequence transitions, IK and bone controllers are not implemented.

Head control follows CAI_BaseActor::MaintainLookTargets/UpdateHeadControl, scaled from the 0.1 s think to the 15 ms step. Each tick's look interests blend by interest into one head direction, and the goal decays by 0.8 per think. With scene_clamplookat it eases by debounce 0.3 at up to 30 degrees yaw and 10 degrees pitch per think, then clamps to the pose-parameter range. Approximations: the eye is the origin plus 64 units and the "forward" attachment is the body yaw. Chest-bias edge limits, head roll and random/synthetic interests are not implemented. The Bevy pose cache keys on the combined gesture/head signature.

Tests: 312 normal and 21 owned-install tests, strict Clippy/fmt. Synthetic: reversed-range blend mapping and interpolation, all-zero skips, and head think rates and relaxation. Owned: Kleiner's rig lists the six autoplay sequences; head_rot_z is a three-blend grid on head_yaw; default values are neutral and turning head_yaw moves bones. The first expected value for the reversed-range test was wrong (blend 0 belongs to paramstart); the code matches the SDK. **Attention: 26 of 26 again.** Barney's body faces the monitor while his head turns over his shoulder toward the player (artifacts/head-attention/bevy-attention-player.png). Regression batch: attention 26, movement 26 and weapons/doors 17 assertions pass. Weapons, Kleiner and campaign captures are pixel-identical to 28c0bb3. Movement (751 pixels) and Breen (3,383 pixels, feed 6,654) differ deterministically, the same as the autoplay-only batch: small changes on NPCs and in animated monitor/screen content from applying the autoplay sequences, which inspected crops show as no visible regression. An earlier batch with autoplay alone (default pose values) showed small pixel changes only around NPCs, monitor feeds and animated screens, with no visible pose regression.

The native oracle setup now also fires `logic_disable_cameras`; by security_02 the campaign has folded the room cameras (owner observation), so the folded Bevy camera is correct for this point.

## Scene FACE, MOVETO arrival distance and the Combine camera model (2026-10-06)

FACE events follow SDK ProcessFacingSceneEvent for standing NPCs. The yaw at first process is latched (and re-latched when the moving state changes); the ideal yaw is `initial + AngleDiff(goal, initial) * intensity`, and the motor turns toward it at MaxYawSpeed 45 per 0.1 s (450 degrees/s; CAI_BaseNPC default, no override in npc_barney, npc_playercompanion or ai_playerally at the pinned SDK commit). Facing while moving (AddFacingTarget) is not implemented. MOVETO keeps the hull half-width tolerance (13) only for the "already there" decision. While moving, the NPC walks until within the event's arrival distance (SetArrivalDistance), measured horizontally, and a blocked step within tolerance counts as arrival. The first version measured in 3D and ended at the mark as NoRoute because the target is 8 units above the floor; a unit test caught it. `npc_combine_camera` now uses `models/combine_camera/combine_camera.mdl`, confirmed beside the class name in retail server.dll strings; its open/closed activities are not driven, so it renders folded.

Tests: 309 normal tests (new FACE test), strict Clippy/fmt; earlier in this round 21 owned tests passed. Packaged security fixtures: Barney arrives exactly on his mark (-3337 -318) and turns to face the monitor, as in the original. Movement 26 assertions pass. **Attention: 24 of 26** ("player two eyes use authored target" and "player current camera eye" fail). In that fixture FACE 1.47-8.71 s now turns Barney's body toward the security monitor while LOOKAT `!player` (6.07-8.74 s) asks for the player. The original turns his head toward the player with head pose parameters; we have no head pose control yet, so the player falls outside the eye cone of the body-facing head. The fixture passed before only because Barney never turned. Head pose control is the next task. A quiet regression batch on the FACE build was otherwise unchanged (the weapons difference is AR2 particle variation; the intermittent Breen 168-pixel difference recurred).

Unattended testing: Bevy `--volume 0.01 --no-focus`; the native oracle passes `+volume 0.01`, starts its window with SW_SHOWNOACTIVATE and returns the foreground to the owner's last window if the game takes it (no synthesized input; one return was logged in the first test).

## NPC door lookahead and Barney's security walk (2026-10-06)

The `trigger_cop_close_door_1` brush (model *80: ±8 by ±48 units around -3576 -512) crosses the corridor about 56 units before the doorway node. It unlocks `barney_door_2` for one second. Opening on contact came about 1.05 s later, after it relocked. Routes now record the door blocking each segment, and the NPC requests the open while walking that segment or within 96 units of its start. In packaged security_02 fixtures Barney walks from his corridor spawn through `introom_door_1` and `barney_door_2` and arrives at the desk (-3346 -315), layering posture05/gesture06np/bg_accentfwd at 18.05 s and posture01/gesture08 at 22.45 s. The native/Bevy side-by-side now shows both Barneys at the consoles. Remaining differences: native Barney stands nearer the console and faces it, because scene FACE events are unimplemented; the native frames predate the faceplate fix (mask still on); the wall Combine camera is missing; and the desk-top material looks lighter. Tests: 308 normal tests, strict Clippy/fmt, packaged movement 26 and attention 26 assertions. The full regression batch was not rerun for this change. Bevy `C7345632D8802BF07B5EC3BCF68E461A87A9C8F4F7D084ECF8637FC31FF9BC94`, retained `3C13760B1364DBC840811DDCCA20D71D494A38914870C71FFFC882C32D3AC08E`. Evidence: artifacts/lookahead/, artifacts/lookahead-attention/.

## Trigger toucher filters (2026-10-06)

`trigger_once`/`trigger_multiple` now follow CBaseTrigger toucher flags: clients (1), NPCs (2) and everything (0x40). A visible, live NPC whose feet are inside the brush activates NPC triggers and becomes the activator. Previously the player activated every trigger, including NPC-only ones. Other trigger classes keep player-only touch. The security fixtures now also enable `trigger_cop_close_door_1`: the campaign's security_intro_02 enables it before security_02, and the fixtures skip that scene. Barney still stops at `barney_door_2`: the trigger's 1-second unlock/relock window does not yet line up with his door request, or his feet are outside its brush when he reaches the door. Not diagnosed yet. Tests: 308 normal tests, strict Clippy/fmt. Packaged movement (26 assertions) and campaign captures are pixel-identical to the 28c0bb3 baseline; campaign keeps its 25 known material errors. There is no dedicated unit test for NPC touch yet, and the full regression batch was not rerun for this change. Bevy `DAFBB8E32B1E7107ECDE9929A2F676CD7D265BAE18372456B3CB14174D599BC6`, retained `656591DA7E8A77BD09B30A79E085F1223C33F0EDE55EE9531598BC6F608569AE`.

## Native security-scene oracle, templates, prop flags and NPC doors (2026-10-06)

Native oracle: private wrapper `original-oracle/run_security_gesture_oracle.py`. It refuses to run while any hl2 process exists, writes only to the private game folder, uses the official `-hijack` command route, and records loaded module hashes and stock cfg hashes. Every session closed its own process with settings unchanged. The setup lets the G-Man intro finish at host_timescale 4; deactivating script_intro and the view cameras was rejected because its relays re-enable them. It then force-spawns `gordon_cop_template`, turns off the half-mask faceplates (by security_02 the campaign has run ss_Helmet_Reveal), disables triggers, and starts security_02 at timescale 0.25 with pause/capture/resume at measured scene times 13.56, 18.05 and 22.45 s.

Rejected oracle attempts, all recorded: intro camera still active; `ent_keyvalue origin` does not move a live NPC; Barney absent before ForceSpawn; `ent_teleport` through the forwarded command moved him out of view instead of to the aim point; cfg names containing the scene time (`start-7.65`) were treated as having an extension and never executed; restarting the scene per capture repeated the MOVETO. Native Barney walks from his corridor spawn through two doors to the desk.

Findings against Bevy (same camera): (1) Barney stayed at spawn: his MOVETO was `NoRoute`. Diagnosis found a valid 8-node graph route rejected at two prop_door_rotating links and at a link blocked by a `prop_physics` desk. (2) That desk has spawnflag 8 (motion disabled), but Rapier simulated it and lifted it 27 units out of initial overlap. Start-asleep props (flag 1) also settled at load. (3) The wall Combine camera is not rendered. (4) The mask difference was an oracle setup error, now fixed: Bevy's unmasked Barney is correct for this point in the campaign.

Changes: point_template children (without spawnflag 1) start dormant and are created by ForceSpawn, which fires OnEntitySpawned once. Repeat spawns are reported unsupported. Barney now appears only when `trigger_once` 358 or a fixture force-spawns `gordon_cop_template`; all Barney fixtures send it at tick 1, and `actor_pose` moved to tick 2. Motion-disabled prop_physics are fixed colliders and start-asleep bodies start asleep. NPC routes accept graph links whose only blocker is a door entity, with a 128-unit cost. On contact, the NPC opens an unlocked door away from itself through the shared door-use path. Barney now opens `introom_door_1` and reaches `barney_door_2`. That door starts locked; the campaign unlocks it with the NPC-only, start-disabled `trigger_cop_close_door_1`. Our triggers do not respond to NPC touch yet, so Barney stops there.

Tests: 308 normal and 21 owned-install tests, strict Clippy and fmt. New synthetic template test. The owned security tests now force-spawn Barney like the campaign; the first owned run failed because security03 expected Barney at map start. The first-map speech census force-spawns templates before resolving speakers; its first run listed Barney and templated `!Target` speakers as unresolved. A first attention rerun failed (monitor eye target `None`): `actor_pose` ran in the same tick as the queued ForceSpawn, while Barney was still dormant. Packaged Bevy `535C7027613E9EF07D9C68D12203F08468BF9B2A35B7C91634E048063E0EA433`, retained `26542ECE056B97804F5177FFECDF9944FA682D7F2DB3ED8D3E5253F7077CA4C4`. Regression batch: movement 26, weapons/doors 17 and attention 26 assertions pass. Movement, weapons, Kleiner and campaign captures are pixel-identical to 28c0bb3. Campaign keeps the 25 known station03 material errors. Breen again differs by the same 168 bright-area pixels (box 1081,552-1280,671) with no gesture layers; that difference has now appeared in 2 of 4 runs, so it is an intermittent, unexplained presentation variation, not a gesture effect. One earlier weapons run differed inside the AR2 explosion flash and this run is identical (particle variation).

## Scene gesture layers (2026-10-06)

Choreography GESTURE events now drive layered poses in both hosts. Each fixed tick, a started gesture inside its event window updates a per-actor layer. The playback fraction is `(scene time - start) / duration`. The weight is event intensity times the SDK posture spline: gestures use one, postures lose 0.2 per tick while the actor has a scene movement animation. After the event ends, the layer fades with RemoveLayer's 0.1 s rate, or 0.5 s when the scene is canceled. The model cycle comes from the SDK playback-to-original tag retiming: Faceposer loop tags are linear, and ORIGINAL tags are repositioned from model tag frames (`numframes - 2` divisor, 0.05 threshold). `Scene::actor_matrices` composes the base clip, then layers by channel and start order. Bevy rendering, Bevy eyes, impact decals and the retained viewer all use it. The Bevy pose cache key now includes a layer signature. MDL Faceposer keyvalues are parsed into clip metadata. The per-rig load budget is now 1,024 clips plus about 4 Mi sampled poses, replacing the 64-clip cap. Skipped clips are named in warnings.

Tests: 307 normal and 21 owned-install tests, strict Clippy and fmt pass. Synthetic tests cover SDK tag retiming (linear loop segments, eased edge segments, mismatched or missing tags), layer start/update/fade rates, posture suppression, Faceposer tag repositioning and composition. The owned test plays security_02 on d1_trainstation_01 with Barney's model. Layers appear, playback and weight stay within 0..1, composed bones move, and a cancel drops every layer within 0.5 s. Its first run was rejected: the parsed test world has no model instances, so no clips loaded. The second run showed a real gap: 27 requested gestures plus their children exceeded the old 64-clip budget and `gesture13` was dropped. The budget change fixed it, and that rig now loads 73 clips without warnings.

Packaged Bevy `D07357BA57F95EA37CB747CD9E1297EDC402AA08D1EA7ECE045457A260B33A96`, retained `266A678F385627BCB006B166CA7BB2C05AB189B39B367941529D6B7B1F18C5AA`. A 1,600-tick security_02 timeline (test-inputs/bevy-gestures-timeline.json) reports gesture layers for Barney (gesture13, gesture07, bg_accentup, posture02, gesture01np...), Kleiner and the G-Man actor, with no load warnings; the final close-up renders without distortion. The 28c0bb3 movement, weapons, Kleiner and campaign captures stay pixel-identical. One Breen capture differed in 168 pixels (at most 4 levels) with no gesture layers active; an immediate repeat was pixel-identical to the baseline. See the later entry: the variation is intermittent. Movement 26, weapons/doors 17 and attention 26 assertions pass. A retained station01 smoke capture completed. Native original-game pose comparison is **not tested** yet.

## Shared animation layer composition (2026-10-06)

Source sequence composition is now shared in modkit-core: Source QuaternionScale/aligned QuaternionMult, delta pre-multiplication (QuaternionSM), STUDIO_POST post-multiplication (QuaternionMA), per-bone sequence weights and non-local autolayer ramps (spline, cross-fade, no-blend). `Rig::accumulate_pose` follows the SDK AccumulatePose order without IK, local-context, world-space or pose-parameter layers; those return errors or are skipped as the SDK does. source-assets now keeps raw delta offsets instead of converting them against the bind pose, treats all-zero animations as identity/base frames, preserves sequence flags, fade times, bone weights and named autolayers, and loads autolayer children as dependencies of requested sequences. Standalone delta clips are composed onto the bind pose by `Rig::matrices`.

Retail evidence (private, static): the `anim_3wayblend` ConVar leads through raw initializer bytes to one client.dll function each in client/server; its caller client 10092230 has the SDK AccumulatePose structure. Its callees 10092b50 (AddSequenceLayers) and 10098720 (SlerpBones) agree with the SDK branch by branch, including the scale-then-multiply order for delta and post layers; float constants were read from PE bytes. Names are inferred. This is a decompiler/SDK comparison, not a native runtime trace. Two earlier constant-pattern scans found nothing and are recorded as rejected.

Tests: 302 normal and 20 owned-install tests (`cargo test --locked --workspace`, then `-- --ignored` with HL2_ROOT), strict workspace all-target Clippy and fmt pass. New synthetic tests cover quaternion scaling/alignment, delta versus post order, bone masks, every autolayer ramp case, recursion/local/missing-child errors and standalone delta playback. The owned test loads Barney `g_pointRight`: six loaded children, an all-zero parent bone mask, delta children with finite frames and composed poses that move bones away from bind. The first strict Clippy run rejected a tuple return type; a named struct replaced it.

Packaged checks: Bevy `65565B2FF438513DE88780BF8B311EC657C0B713A56A83E92AE2BD498E3B5380` and retained `981E0EFEDE024A4F5073CF90A084785FD266CA4D0FEF4366BE9B9C5B467313D7`, shaders unchanged. The five 28c0bb3 partition fixtures (movement, weapons, Breen, Kleiner, campaign) were repeated with identical arguments; all captures and both monitor feeds are pixel-identical to the accepted images. Movement 26, weapons/doors 17 and attention 26 assertions pass; campaign keeps the known 25 station03 material errors. A retained station01 smoke capture rendered actors normally. The first replay batch failed to start because cmd does not search the working directory in this shell; the corrected runner uses an absolute launcher path. Scene gestures are not executed yet, so no gesture is visible in game.

## Continued private discovery and optional scope (2026-10-05)

The final continuation through pass14 supersedes these earlier counts. Its audits check13source datasets and every normalized row:133,556export variants,133,473observed addresses,51,823candidate/control rows,268,939recorded calls and94,824strings. All source database hashes match; original project50files/633,910,865bytes are unchanged. Module/dataset identity and real/synthetic exact retrieval/refusal controls pass. Thirty-nine failed variants are retained; no type/implementation/native-verification flags were adopted.

Pass07 audits36,509artifacts/8,992bodies and8,992independent rollbacks. Pass08 audits436artifacts/62bodies and rollback for all2,462targets. Pass10 checks16x87 contexts/recovery bytes/original metadata; the two-double-width pilot fails. Pass11 checks2,333data units/2,074relocation words. Pass12/13 export10/34existing-function controls with unchanged metadata;45/46orphan dispatcher/seed cases remain unmatched. Navigator omissions/range errors and rejected mixed/incomplete indexes are preserved. These checks do not establish a complete native denominator, ABI or gameplay parity.

Recorded command from the active checkout:

```powershell
C:/Python310/python.exe ../../work/hl2-decompiled/scripts/extended_native_index.py audit --root ../../work/hl2-decompiled/coverage-pass-20261005-14 --db ../../work/hl2-decompiled/coverage-pass-20261005-14/native-index-v5-23cee333e05b5f7c.sqlite3
```

Result: passed,13datasets,126identities,42modules with exports,133,473observed addresses and zero adopted completion flags. Reports are fresh-write only; repeat with `reaudit_native_index.py` using the same root/database and `--out` pointing to a fresh private directory. Final repeat reports are under pass14/reaudit-final-20261005.

Public checks passed: `git diff --check`, private publishing/validate_decompilation_handoff.py and audit_public_snapshot.py against this checkout. Six documentation files changed; all 214 tracked whitelist files, local links, ignored native/generated examples and unchanged package hashes passed their checks. The publication snapshot had zero failures and two existing absolute-path warnings. The 2026-10-06 commit cleanup repeats these checks with validate_decompilation_handoff_20261006.py and a fresh publication snapshot. Runtime tests, Clippy/builds, owned parsers, gameplay/captures and native comparisons were **not rerun** for documentation-only changes. Earlier runtime results retain their original revision/scope.

The original project/catalogue remains unchanged. On a private clone, 9,850 additional candidate entries export with zero failures; before/after executable-gap and pointer accounting is recorded. The discovery ledger audits 20,842 artifacts, 30,275 candidate attempt records, 47,512 table slots, 9,850 bodies, 13,266 recorded calls and 7,001 strings with zero discrepancies. The discovery navigator indexes all 9,850 bodies but has one range mismatch. Exact VPhysics/client retrieval and a scoped navigator control pass. An initially chosen client control lacked defined instructions and was correctly absent; later bounded disassembly provides its separately catalogued body.

Raw-prototype-flow and bounded-disassembly passes audit 34 and 11 temporary exports respectively. Independent read-only checks verify rollback for all 34 entries and restoration of function/instruction absence for all 15 disassembly targets. Ambiguous entry/shared-tail cases remain unresolved.

The 17 optional modules contain 23,987 saved entries: 23,982 original bodies, five original errors and five separate recovery bodies. All five original signatures remain unchanged; final saved entry sets equal the export snapshots. Their ledger audits 393 artifacts, 23,992 export/attempt rows, 51,968 recorded calls and 17,222 strings with zero discrepancies. Its navigator omits 2,544 original bodies and has 779 range mismatches. Exact Vulkan failure/recovery and Bink factory retrieval pass. The initial missing project-directory failure and Vulkan exception-handler analyzer error remain in private logs. Recovered ABIs, exception coverage and actual optional-loader activation are **not tested** against original-game behavior.

From private `work/hl2-decompiled`, executed integrity/retrieval commands include:

```powershell
C:\Python310\python.exe scripts/discovery_ledger.py audit --db coverage-pass-20261005-02/native-discovery-v3-208cb39c195a81df.sqlite3
C:\Python310\python.exe scripts/discovery_ledger.py query --db coverage-pass-20261005-02/native-discovery-v3-208cb39c195a81df.sqlite3 --module bin/vphysics.dll --address 0x10001000
C:\Python310\python.exe scripts/optional_evidence_ledger.py audit --root coverage-pass-20261005-03 --db coverage-pass-20261005-03/native-evidence-v4-bc332d20089c50b1.sqlite3
C:\Python310\python.exe scripts/optional_evidence_ledger.py query --db coverage-pass-20261005-03/native-evidence-v4-bc332d20089c50b1.sqlite3 --module bin/shaderapivk.dll --address 0x1006ae3d
C:\Python310\python.exe scripts/module_evidence_ledger.py audit --root coverage-pass-20261005-04 --db coverage-pass-20261005-04/native-evidence-v4-1d7e205973063ce0.sqlite3
C:\Python310\python.exe scripts/module_evidence_ledger.py audit --root coverage-pass-20261005-05 --db coverage-pass-20261005-05/native-evidence-v4-552c8d9f7686b145.sqlite3
```

Expected and recorded results: audit status passed/zero discrepancies; exact path/hash/address queries preserve original failures and identify successful body SHA256s. Naming/types, Rust implementation and native verification tables remain empty. Native tools, databases, binaries and recovered C stay outside public source checkouts. Runtime source/packages are unchanged; gameplay rebuild/tests/Clippy/performance are **not tested** again for these documentation edits.

## Private decompilation database pass (2026-10-05)

This pass validates private research integrity, not gameplay. It hashes 126 installed DLL/EXE paths and records 632 static/delay import edges; all 22 baseline private and installed hashes match. Read-only Ghidra discovery counts equal the original 87,793 identified functions. The three separate loader-referenced module exports contain 1,091 identified functions/1,090 successes/one failure. Eleven baseline/extension failures have supplemental bodies after unlocking inferred input metadata, with eleven original-signature rollback proofs. Recovered ABIs and native semantics are **not tested**.

From private `work/hl2-decompiled`, the executed catalogue commands were:

```powershell
C:\Python310\python.exe scripts/native_catalog.py audit --db native-catalog/hl2-native-v1-f37c8da5d5e019b1.sqlite3
C:\Python310\python.exe scripts/audit_extension_gamedb.py
C:\Python310\python.exe scripts/coverage_ledger.py build
C:\Python310\python.exe scripts/coverage_ledger.py audit --db coverage-pass-20261005-01/native-evidence-v2-6d6fa488a250ac9a.sqlite3
C:\Python310\python.exe scripts/coverage_ledger.py query --db coverage-pass-20261005-01/native-evidence-v2-6d6fa488a250ac9a.sqlite3 --module bin/vphysics.dll --address 0x100977ad
```

Recorded results: original catalogue passes before/after with unchanged SHA256 and zero discrepancies. Supplement audit passes 301 exact artifacts, 1,124 evidence rows, 1,090 extension bodies and 11 recovery bodies; naming/types, Rust implementation and native verification tables have zero rows. Exact recovered VPhysics/Speex retrieval files match their saved bodies; scoped gamedb CreateInterface read matches its whole normalized export. The fresh navigator indexes 827 bodies, misses 263 and has 36 range mismatches. Its original 22-module omissions/range report was not re-audited. Build/audit scripts create exclusive versioned outputs; use the existing reports for this completed pass rather than overwriting them.

Discovery is incomplete: 1,459,199 initialized executable bytes lie outside identified baseline function bodies; 13,830 unresolved pointer-slot observations and 133,588 computed calls remain. Uniform bytes and shared tails cannot be counted as missing functions. No candidates were promoted. Rejected debug setup, return-type-only recovery, basename-path catalogue build and raw-newline range audit remain in private logs/reports. Runtime code, packaged executables and build metadata are unchanged; gameplay/build/Clippy/performance were not rerun for public documentation edits.

## Native crosshairs, launchers and optional spatial batches (2026-10-05)

All294 normal workspace tests and19 owned-install checks pass, with strict workspace all-target Clippy and formatting. New tests cover monochrome bitmap row padding/bounds, native pistol/SMG offsets at720p/1080p and an odd viewport, exact partition triangle payloads/winding/spanning bounds, malformed indices/attributes and chunk-budget fallback.

The actual owned original game was run at1920x1080 using its installed engine/client/server modules. Native white has five single-pixel dots over22x22 pixels; pistol and SMG have five over21x17. All seven packaged Bevy white/pistol/SMG captures at720p,1080p and borderless match those offsets. Both new Bevy launchers produce1920x1080 captures on this desktop. Windows crosshair setup uses the owned font through a private in-memory GDI registration, releases handles before gameplay and draws nearest-sampled monochrome bitmaps at integer positions. Other HUD fonts, glow, colors/tone mapping, non-Windows platforms and untested native reticles remain outside this pixel claim. The native test process closed and six installed settings remained byte-identical.

Spatial splitting is opt-in. Packaged movement26 and weapon/door17 assertions pass; another18 checks preserve selected Breen/Kleiner feeds, both active view clusters, camera cleanup, two authored landmark/inventory transfers and pose agreement. Station03's25 unsupported-material errors exactly match the prior campaign fixture; they are not newly missing textures from splitting. Plaza on/off images are pixel-identical. An initial hall camera inside a pillar is rejected as visibility evidence. Broadcast staging, complete choreography/AI and ordinary campaign completion remain unfinished.

Bevy release SHA256 `78348779124CD24019E41969A6EBC33D61EE2852C96CA4673C02DA9736FA9D9D`. Captures/reports stay in ignored artifacts/crosshair-*-final and partition-*-final; original-game captures/module hashes and research helpers remain outside the checkout. No owned font or game files are distributed. See [performance scope](performance.md).

## Model activity lookup and NPC idle (2026-10-05)

All291 normal tests and18 owned-content checks pass, with strict workspace all-target Clippy, formatting and diff checks. New tests validate sequence-relative activity names and signed weights, label priority, weighted ticket intervals, negative-current retention for explicit activity selection, cohort merge order, invalid random intervals and actual scripted/post-idle deadlines. Owned Kleiner/Police activity candidates decode to finite poses and expected model-authored names/weights.

The packaged station01 lab-room capture shows Kleiner playing idle_subtle instead of an unloaded idle/bind pose. Seven checks verify implicit selection, ACT_IDLE input resolution/restart, clock advancement, capture completion, textures and pose agreement. The14 existing station02 idle_baton metrocop reports remain loaded; that is a valid label and was not replaced. Packaged movement26 and weapon/door17 assertions still pass. The rebuilt retained host reports Kleiner's selected clip. Its lab-room captures show occluding geometry even after correcting a feet/eye coordinate mistake, so they are rejected as actor-image evidence. The accepted actor capture is from Bevy.

The profiled1080p station02 spawn averages154.96 FPS over780 frames after120 warm-up frames, preserving the PVS improvement. This remains a room-specific measurement. Bevy SHA256 `BF4D9D568EAC552375CEF3653263760D8DA7953F48699092B85172C8535A9B98`; retained `6E379B5184F1D1F41A2D091F4C3D9BC33D7CDEC2C37FDCB8E45A19F794BD820C`. Evidence is in ignored artifacts/activity-* and performance-activity.json.

This adds label/activity resolution and repairs unsupported implicit idle labels while preserving explicit defaults and existing loaded poses. Native RNG/prediction streams, activity modifiers/AI translation, idle reselection, complete virtual sequence IDs, blends, gesture layers, facial animation and campaign staging remain unfinished. No ordinary first-level completion or complete NPC AI is claimed.

## BSP PVS and packaged culling (2026-10-05)

All288 normal workspace tests and17 owned-install tests pass. Cached/raw queries agree on1,200 bounds across the first three station maps. Synthetic tests cover active player/monitor view union, current moved bounds, coplanar bounds, unchanged-result caching, script-hidden entities and missing-cluster fail-open behavior. Strict workspace all-target Clippy, formatting and diff checks pass; the final cache change repeats the affected visibility/animation tests.

Packaged movement26, weapon/door17 and visibility/monitor/campaign/retained20 assertions pass. Player and off-map monitor view clusters both participate in culling; Breen and Kleiner feeds remain visible and were inspected. Breen's slate and unstaged Kleiner scene remain known limitations. Barney's inspected actor region is pixel-identical to the previous GPU reference, and eye projections agree. The spawn PVS-on/off images are pixel-identical;824 of886 tagged draws are rejected. Two controlled trigger transitions preserve landmarks and pistol17→16 inventory, recreate the PVS resource for station03 and retain six host cameras with no pose/visibility disagreement. This is not an ordinary campaign completion test. The retained projectile replay also completes after shared-parser changes.

Matched-package profiled1080p spawn runs average66.69 FPS with --no-pvs and156.94 FPS with PVS after120 warm-up frames. Rendering preparation falls5.86→1.52ms; graph CPU wall interval falls7.39→3.32ms. Other positions and sustained144 FPS remain unverified; see [performance scope](performance.md). Geometry bounds, player/monitor PVS and frusta are implemented; area portals, occluders, native LODs and spatial batch splitting remain incomplete.

Bevy package SHA256 `D18C13D43B018FA12B28FA96BEEAAD2BB8277CB7F4E09798A0448DD12D994438`; rebuilt retained package `2387434FB15580F4E05E19A7E330F365C624D65109123058E0C0CF6161D32C23`. Evidence stays in ignored artifacts/pvs-* and performance-pvs-*-final.json; private validation helpers/native research stay outside the checkout.

## GPU skinning and release performance (2026-10-05)

All 287 normal workspace tests pass, including normalized influence/basis parity and production joint/bounds checks through translated, rotated and scaled poses. The joint bounds enclose the CPU-skinned vertices without mutating bind positions, and linked joint entities are removed with their root. Strict Bevy all-target Clippy, formatting and diff checks pass. Shared parsers/simulation are unchanged from the 16 passing owned-install checks at the preceding milestone.

Packaged station01 close-ups compare CPU and GPU paths for Barney's monitor and player LOOKAT targets. Both eye projections/targets agree exactly in reports; the inspected actor region differs by less than 0.006 mean RGB channel values on the 0-255 scale. Dynamic props outside that region differ between runs, so whole-image identity is not claimed. Station01 uses 436 GPU-skinned surfaces, no CPU fallback surfaces and 2,769 joints; station02 uses 186 surfaces and 2,077 joints. The packaged door/weapon fixture passes all 17 existing assertions with no rendered/simulated pose disagreement.

Matched-package uncapped 1920x1080 station02 runs use 900 frames, a 120-frame warm-up and `--profile`. Over the remaining 780 frames, CPU skinning averages 35.05 FPS (28.53 ms), while GPU skinning averages 66.85 FPS (14.96 ms). Mean animation cost falls from 4.65 to 0.26 ms and asset preparation from 11.63 to 0.59 ms. These are RTX 3070/Vulkan local measurements with unchanged texture quality. Render preparation and graph/presentation still cost about 5.8 and 7.4 ms; 144 FPS and matched native performance remain unverified. Profiling adds diagnostic queries/timing fences. See [performance](performance.md).

Bevy package SHA256 `C9AFFB5B3058BF139C35F8A1EA6D948FBE6939E2BB6CC5C6A54311853BE0B0DD`. The retained executable is unchanged at `0A6AC5F3C4966ACD9C10AA239056C16399E69EACC49909C3CB79183CC4C9F987`. Private evidence is in ignored artifacts/skin-* and performance-skin-*-final.json. An initial attention capture was run on station02, where the station01 actor IDs do not apply; it was rejected as actor evidence and replaced with the correctly mapped close-ups above. Complete Source animation layers, visibility/areaportal/occluder behavior and campaign fidelity remain unfinished.

## Live monitor feeds and CPU performance work (2026-10-05)

All **285 normal workspace tests and 16 owned-install tests** pass, with strict all-target Clippy, formatting and diff checks. Incremental collision queries match 400 independent sweeps against full rebuilds across moves, rotations and enable changes. Packaged movement (26 assertions) and weapon/door (17 assertions) regressions pass. A further 22 checks verify live monitor captures, camera selection/state, zero missing textures, pose agreement, two landmark/inventory transitions and the retained projectile replay. Captures were inspected locally.

Bevy now renders the owned Breen and Kleiner camera rooms into a shared 256x256 target, with authored scanline overlays and a supported subset of material proxies. The Breen capture still has the map's Combine slate over the portrait, and the Kleiner scene is not staged correctly. These controlled feeds do not prove the normal broadcast or security scene works. Camera sky/fog, area connectivity, client camera ordering, recursive feedback and remaining TV noise proxies are incomplete. The retained host shares camera/entity state but has no live render-target adapter.

The performance regression remains material. Default-VSync 1080p measured about 30 FPS both before and after CPU improvements. Mean fixed simulation fell from 4.02 to 2.61 ms per tick; diagnostics fell from 1.39 to 0.022 ms per frame. A subsequent constant-pose upload fix plus no-VSync measured about 35 FPS; this is not an isolated comparison for that fix. GPU/render-thread cost and 144 FPS are unverified. See [measurements and reproduction](performance.md).

Final Bevy package SHA256 `443618608F260D49BF504FA457CD318104EF8F4833B56DBA137B329CA7CC8E16`; retained package `0A6AC5F3C4966ACD9C10AA239056C16399E69EACC49909C3CB79183CC4C9F987`. Evidence is in ignored artifacts/bevy-monitors*, retained-monitors-physics and performance*. Native decompiler evidence, databases, reference tools and captures remain outside the public source snapshot.

## Owned explosion emitters and developer overlay (2026-10-05)

The shared emitter adds distinct grenade smoke/fire/embers/debris, electric bounce/expiry sparks and two expanding AR2 shock rings. Five emitter tests cover emission/lifetime ranges, ring diameter/continuous geometry, pause-safe dispatch, delayed catch-up and bounded/reset state. All **278 normal tests and16 owned-install tests** pass, with strict all-target Clippy and formatting checks. Owned tests decode the nine particle materials with their intended blend modes.

Packaged Bevy captures `bevy-particles-fire`, `bevy-particles-smoke`, `bevy-particles-ball` and `bevy-dev-overlay` pass **26 checks**: actual weapon dispatch/ammo use, distinct combustion/smoke lifetimes, unique effect IDs, two live final rings, sparks, no missing effect assets, frozen clocks and visible live developer statistics. The retained host also completed `secondary-projectiles.json`, including both projectile types. F1 preserves the prototype's compact four-row header, amber control hints and bottom status bar using its MIT-licensed ProggyClean font. Packaged 720p/1080p captures were inspected, and real Windows F1 presses independently verified toggling on and off; the frame rate is a rolling real-time measurement, including paused frames, not a benchmark against Source. Screenshots were inspected locally.

Bevy package SHA256 `8B1F83391676239D2A0BFF31F396519390B6544555ADD7E0069F2FD0B70EFA50`; retained package `9A1FF807EBC705E1BD5408B2EB0AD2DDF8C2E3FBB80B67E256D5DBD9868AB5B6`. Native comparison attempts preserved stock configuration fingerprints but missed the requested explosion states; their captures are rejected as fidelity evidence. Emission constants are corroborated by private retail binary anchors and the pinned published SDK, rather than those unsuccessful captures. Ambient smoke tint, RNG, cached particle collision planes/random bounce damping, no-Z glow pixel visibility, exact beam tessellation/scrolling, soft-depth shading and particle-manager scheduling remain incomplete. The new effects are a verified implementation increment, not a 1:1 rendering claim.

## Retail animation research checkpoint (2026-10-05)

Private read-only evidence identifies the inherited retail actor eye-position entry through RTTI-associated tables, the m_latchedEyeOrigin datamap field and the literal eyes attachment path. The station gesture census resolves 65 nonempty event occurrences and their 311 automatic child-layer references, with 59 empty-parameter events recorded separately. This research changes no runtime behavior and does not count as a gesture playback test. See [research notes](research.md) for anchors, scope and remaining work. The latest code tests, captures and executable fingerprints remain those of the attachment milestone below; the subsequent documentation update requires no rebuild.

## Animated gaze attachments (2026-10-05)

273 normal workspace tests and 15 owned installed-game tests passed, with strict all-target Clippy, formatting and diff checks. The reader validates attachment tables, names, bone indices, supported flags, finite nonsingular transforms and view offsets. Owned Barney, Kleiner, human, G-Man and metrocop models decode attachment bases that match their loaded skeletons.

The rebuilt Bevy package repeated all 26 authored-attention assertions. Thirteen additional checks verify active animated attachments, finite unit forward vectors, pose-cache coverage and self targeting exactly 100 units along attachment forward. Monitor/player/self/final images were inspected. The new presentation used 30 actor pose samples for 40 eye draws and 29 attached NPC origins in this controlled scene; this is instrumentation of the eye pass, not an FPS comparison. A rebuilt retained-host scene/pause/cancel capture completed and was inspected. It continues sharing scene interests without the Bevy iris adapter.

Bevy package SHA-256 7F058DDC849FA4FBB4C7888D911F0AA57B1DD9C72CA49D049B5D7331D7762B37; retained 9845C39907430C898E0B772D57D6AEC37185A6AAA918DB05BB5041B5B6F151A3. Latest evidence is in ignored artifacts/bevy-attachments*. Published SDK attachment behavior and the subsequent reviewed retail attachment path support this adapter; complete native PVS/think-time latching and derived actor eye overrides remain unverified. Dynamic monitor textures remain unsupported and explicitly reported as absent procedural _rt_camera content. Head poses, layered gestures, flexes and ordinary first-level campaign completion remain unfinished.


## Authored LOOKAT attention (2026-10-05)

272 normal release workspace tests and 14 installed-game ignored tests passed, with strict all-target Clippy and formatting. The added owned security02 test checks named marks, monitor/player overlap, authored intensity, held scene time with continued interest refresh, cancellation tail expiry and target deletion. Synthetic tests check start-time binding, target aliases, missing-target diagnostics, non-NPC no-op, queue priority and zero-time ramp boundaries.

The packaged Bevy security02 fixture passed 26 assertions across monitor/player/self/end captures: both eye meshes consume the same authored world target, iris bases change, scene pause refreshes interests, UI pause freezes both clocks, overlapping events retain queue order independently of importance, and cancellation expires the tail. Captures were visually inspected. Barney's pose is explicitly seeded and unrelated entry triggers disabled before room entry; no ordinary campaign or native differential behavior is inferred. The retained packaged fixture verifies shared queue execution/pause/expiry, while its iris presentation remains unchanged. The combined packaged weapon regression passed 17 assertions.

Private pinned-SDK C++ curve reference comparison passed all 2,974 sampled points from 28 owned LOOKAT events; maximum absolute error was 0.000000476. This validates compiled default-curve math against the SDK, not the installed retail AI implementation. The retail catalogue supplies view-target network registration anchors only. Head poses, gestures, facial/eyelid flexes, lipsync, previous-target retention, random/tactical/synthetic interests, PVS gating and exact actor scheduling remain unfinished.

Bevy package SHA-256 627A5C0B7ACE97175771FD5D9655536A8C4DC6CD71589A92B6157F81AFB86014; retained package C4441464244EDBE0D170704E1D14A3A24DB33CDBC6F649B824D406643D018DC9. Evidence remains in ignored artifacts/bevy-attention*, with reference sources/harness/data kept outside public checkouts.


## Bevy shared pause/console and campaign host (2026-10-05)

All 267 normal workspace release tests and thirteen owned-install ignored tests pass, with strict all-target workspace Clippy, formatting and diff checks passing. Portable extraction preserves the parser/history command bodies; added regressions cover Unicode editing/completion, menu selection, input-transition consumption, setpos/getpos semantics, landmark placement, weapon deadline rebasing and input-only changelevel behavior. The first synthetic trigger test lacked collision brush planes; its fixture was corrected before the final passing run.

The packaged console/campaign fixtures pass 45 checks: cheat gating, quoted separators, Unicode input/deletion, queued entity input, frozen scene clocks, selection-before-pause cancellation, returning from Console to Pause, outside clicks, held-attack consumption and release, actual paused/resumed audio sinks, 720p/borderless1920x1080 captures, two real station exit transitions and failed/direct map loads. Station01-to02 arrival is (-4256,-152,64), and station02-to03 is (-5176,-4486,64), matching the owned landmarks. Consumed pistol ammunition carries 17 then16 rounds and the reset scene clock permits firing. A preliminary run exposed repeated station03 reloads from a no-touch changelevel brush; the final run has exactly two transitions. Source's published SF_CHANGELEVEL_NOTOUCH0x2 contract is the reference for this repair, not complete retail transition equivalence.

Successful loads remove old map draws/audio and replace resources; the final direct-map return to station02 observes233 entity mesh draws, zero pose/visibility mismatches, five cameras,972 live mesh assets and336 image assets. Those are bounded fixture counts, not total memory/performance measurements. Missing-map failure preserves player/scene state; console history/cheat state survives successful loads. Captures of the menu, console, direct map and final station03 view were inspected.

Bevy package SHA256 `2451FA2168C164D773A0D0E4F65DA5EF25AE963B070E041E7D2D8A1E9CDA8411`, built `2026-10-05T04:19:51.8087859Z`; shaders are unchanged from the prior effects milestone. The same package passes all17 combined door/weapon and26 bench movement assertions. Retained package SHA256 `F5783625C947D08DA441BF59A2F60C04781029ADE0CD662F4C55D900FFC6FDDA`, built `2026-10-05T04:21:58.6495258Z`, completed its existing timed pause/console replay with cheats/unknown/missing-map handling, zero unintended shots and inspected captures. The initial direct invocation omitted the retained CLI's `view` subcommand and was corrected before this successful run. Local evidence is artifacts/bevy-console-*, bevy-campaign* and bevy-console-regression-*.

Resume, Console and Quit are the implemented menu subset; save/load/options and the full Source registry remain missing. Input/layout migration and controlled teleported trigger progression do not establish ordinary campaign completion, native font/render parity or complete transition behavior. Saved entity/AI/global state, full player motion/crouch transfer, scripted attention/facial animation and first-level gameplay remain unfinished.

## Bevy projectile and impact presentation (2026-10-05)

All 260 normal workspace release tests and thirteen owned-install ignored tests pass, with strict all-target workspace Clippy, formatting and diff checks passing. The ignored checks require HL2_ROOT for the HUD fixture; the initial unset-variable run was corrected and the complete suite rerun. Added coverage includes bounded receiver projection, 256-mark retention, preload-only impact dispatch and a real trainstation door collision hit against its posed render mesh. No original-engine particle/studio-decal equivalence is claimed.

Five packaged effect fixtures pass 40 assertions: real observed grenade/decal draws, pose agreement, paused simulation, secondary-ammo consumption, delayed ball launch, contact explosion, bullet-mark raster changes and marked-door opening. Captures were inspected. Their functional package was `8FAB2598F1C4E9C0CAF1A8F1F512169F5FA2BDE9FED8B094905765F0203BB2B1`; the final report-wording-only rebuild is `E01AF842D27665F861A8892A981A3B3C78F5238D9F1E865B544182BEC2DA0DE0`, built `2026-10-05T03:45:24.7691506Z`, and passes the combined 17-assertion door/weapon fixture. The effects shader hash is `1A2755078D438BC13A90C558D873F75102343FCA3283B6C4BCEEFD15C665673C`. The retained host was rebuilt to `A858A78F2D4D11E6DFD82CA10976873489EC2C00F2AF293E4CEA841135565E42` and its bounded smoke capture inspected. Local evidence is under artifacts/bevy-effect-final-*, bevy-effects-final-* and bevy-effects-retained-*.

Five unused sand/shot base textures are absent in the tested owned installation and remain named preload errors. Sprite/model loads and emitted playback requests succeed in the fixtures. Marks follow current entity/rigid transforms, but later skeletal deformation is unfinished. Native particles, dynamic lights, sparks/rings and exact gamma/shader behavior remain incomplete. The door projection repair fixes a retained-host gap as well: raw bind vertices and an approximately one-unit collision/render separation prevented marks on this leaf.

## Deferred door opener inputs (2026-10-05)

The shared OpenAwayFrom input now resolves a named entity, player, caller or activator at delivery time and chooses the prop-door swing using its current origin. Missing names retain the default forward swing. Locks and explicit opendir override the target; repeated Open/OpenAwayFrom inputs do not retarget an already opening/open prop door. The published props.cpp handler corroborates this contract; native linkage/blocker handling remains incomplete.

All 258 normal workspace release tests and strict all-target Clippy pass. The prior eleven owned-reader checks remain valid: no asset reader changed in this increment. The packaged 330-tick test-inputs/bevy-door-inputs.json fixture passes eleven assertions for both opener sides, both leaves, closed collision, input support, capture completion and pose agreement. Its screenshot was inspected. Final Bevy package SHA256 `0CB871816976CDDC867AD2D2C8CF26E14C93270BE14AF275E6D53657C39E47AF`, built `2026-10-05T00:33:28.3574059Z`; shader hashes are unchanged. The retained package was rebuilt to `EA9182C7EFE35EED59574166ED8239AD4F31E7695F7BF51619BB596ACB811AF5`. A final packaged combined weapon/door rerun also passed all 17 assertions after the repeated-open guard. Evidence stays local in artifacts/bevy-door-input*.

## Bevy sky, eyes and paired-door milestone (2026-10-05)

All 256 normal workspace release tests and eleven explicit owned-install ignored tests pass, including bounded MDL eyeball parsing/projection and real Barney, citizen, G-Man and Vortigaunt metadata. Strict all-target workspace Clippy passes with the same two vendored warnings; formatting and diff checks pass. Logs are local under artifacts/bevy-sky-eyes-doors-{final-tests,owned-tests,clippy}.log.

Packaged Bevy executable SHA256 `3080C3F9478AE0F4895DF50D7F820AD829A04DF8EE1A7956B07F4C3F92D29823`, built `2026-10-05T00:19:33.2396796Z`. Source shader SHA256 `B8142E26AEB52878C7A93BAA8C43C734946FBFE347B67FB0D0F55B0CC70781E4`; HUD shader remains unchanged. Retained-host package `59637DF46F3E736DA2325BCFEAD4CB223BB39C8D4DFCD44B2F58E320898FC80A` was rebuilt after the shared door/sky changes and completed a bounded packaged smoke capture. The separate main checkout was not modified.

The packaged weapon/door fixture passes all 17 assertions, with paired use now completing both entrance leaves. The new 330-tick door-swing fixture plus two eye captures pass 14 checks: both leaves swing away from inside and outside openers, return to their authored closed poses, block the closed-door ray, and keep visible/collider poses aligned. Both Barney eyes select the player from either side and change their projection rows; other actors select visible NPC targets. The final door, two close eye views and outdoor/blocked sky captures were inspected. Evidence stays local under artifacts/bevy-door-swing.*, bevy-eyes-final-{left,right}.*, bevy-sky-final-{outside,blocked}.* and bevy-doors-eyes-assertions.json. Clouds and miniature Citadel scenery render behind the station; opaque closed doors and entrance pillars occlude them.

Eyes use owned sclera/iris textures and bounded animated-bone projection, corroborated with selected retail StudioRender methods and published shader references. Four Vortigaunt materials now use their explicit authored Eyes_dx8 fallback; the first-map material errors are the three unsupported dynamic monitors. Full EyeRefract, glints, eyelid/facial flexes, native attention queues and VCD LOOKAT remain unfinished. The nearest visible player/NPC policy is an explicit approximation. Sky rendering is LDR with leaf eligibility and independent world depth, without native polygon sky masks, HDR or fog. Paired door use respects fixed opendir overrides, but blocked-door reversal, native master/slave ownership and arbitrary initial positions remain unfinished. These controlled checks do not establish a complete campaign or native parity.

## Bevy shared audio milestone (2026-10-05 local)

Commit 4c443658 shares the retained symbolic sound resolver, actor-gender alternatives, WAV/MS ADPCM/MP3 decoder and viewmodel sound-event cursor. Bevy preloads referenced alternatives before App.run, emits owned PCM through monitored audio sinks, and pauses/resumes pending and active players. The recorded milestone passed 252 normal tests, ten owned-install tests and strict Clippy. Its packaged 625-tick weapon fixture passed 17 checks with 23 actual sinks started and no playback errors. The controlled first-map scene fixture started seven sinks including Barney speech, exercised two pauses and one resume, and ended with all five remaining sinks paused. All 155 registered wave references decoded; three unused named references were missing, with no emitted request failures. Logs/reports stay in artifacts/bevy-audio-*.

Audio milestone package hashes are superseded by the sky/eye/door packages above. Streaming, spatial mixing, Source DSP/soundscapes, channel semantics, native random selection and lip sync remain incomplete. Linux audio linking is unverified; Windows is the tested platform.

## Bevy shared HUD migration (2026-10-05 local)

The retained Source-resource HUD now lives in engine-independent `hl2-ui`. Both hosts consume its explicit CPU draw canvas; Bevy uses a separate 2D overlay camera with pooled meshes and normal/additive materials. Parsing/layout, font-cell metrics, glyph blur/scanlines, numeric animations, secondary-panel geometry, bucket selection and white-default remapping remain shared. File reads happen before the app runs. All 250 normal workspace release tests and ten owned-install ignored tests pass; strict all-target workspace Clippy, formatting and diff checks pass with the same two vendored warnings. Logs: artifacts/bevy-hud-final-{tests,owned-tests,clippy,build}.log.

Final Bevy package SHA256 `692041E2AFE8D6A6838960B136427CF76C419D8CBACF92193C9736DD77C667C0`, built `2026-10-04T23:18:16.0187428Z`. HUD shader SHA256 `AB587C5AB3A5022D24F0FDAA6872FC7561827C085C2F7705DB5AAB12CC54EE38`; Source shader remains unchanged. The final packaged crosshair captures at 1280x720 and borderless 1920x1080 each have exactly five single pixels at the accepted retail offsets, spanning 22x22. The final 345-tick HUD fixture retains pistol ammo while SMG is pending, changes to SMG, fires one grenade and ends with shotgun pending while SMG remains active. The inspected final image contains selection plus primary/ALT ammo; render diagnostics report 114 quads, 115 pooled meshes and 66 owned textures. These counts do not prove performance gains.

Start/intermediate/end secondary-panel captures were inspected on the preceding 4FE789 package with the same UI adapter and animation logic. Its door/weapon fixture passed 17 assertions and bench fixture passed 26; final source additionally calls the same draw_status observation before receiving the suit, updates CLI/report wording and adds the HUD fixture. Retained host package `F0603FA01C67FD4EB49CD2E6C5FD32DD83A4F3BD4CAB08B9F2AAF14B5EF05C06` passed the white-crosshair raster measurement and nine-capture hud-slide fixture, with no audio/texture errors; the SMG endpoint image was inspected. Evidence is local under artifacts/bevy-hud-* and hud-slide-*.

Native GDI font output, full hide gates/animation commands and exact linear-versus-gamma blending remain incomplete. Pause menu/console, audio, projectile/impact visuals and campaign host transitions still need migration. Underlying scene/AI/physics and Source-rendering limits remain; this is not a completed campaign or full original-engine parity.


## Bevy entity/gameplay migration (2026-10-04)

The shared simulation now retains entities, weapons, projectiles, selection, NPC locomotion and actor preparation; both hosts use the same implementation. The five moved full modules were compared byte-for-byte after newline normalization, with only scene_sound_request visibility widened to preserve a retained host test. All 249 workspace release tests and nine explicit owned-install tests pass; strict workspace/all-target Clippy passes with the same two vendored warnings. Logs: artifacts/bevy-gameplay-tests.log, bevy-gameplay-owned-tests.log and bevy-gameplay-clippy.log.

Packaged executable SHA256 `604244930786CD48B5C16FDB0F1C82C476FDB3572B7FA5DA60E628AC0DCD7238`, built `2026-10-04T22:47:33.7451967Z`. The shader remains unchanged. The packaged bench fixture passed all 26 existing movement assertions with rigid bodies enabled. The packaged station doorway/weapon fixture passed 17 assertions: closed/open/reclosed walking and ray behavior, E use, selection retaining the active weapon until confirmation, pistol consuming one round, SMG spawning one grenade/consuming one secondary round, and AR2 charging before launching/consuming one round. Final 233 owned entity mesh draws have zero transform/visibility mismatches. Private validators and captures stay outside public source. Closed/open doorway and AR2 viewmodel captures were visually inspected.

This validates host integration, not original-engine parity. Retained AI, choreography and physics limitations persist. HUD/audio, impact/projectile effects and campaign host transitions remain unmigrated; audio cues are explicitly reported as unplayed. Missing clips remain bind poses, dynamic monitors remain unsupported, and sky/Source shaders remain incomplete. No FPS improvement or playable first-level campaign is claimed.


## Bevy player/collision migration

The walking preview package is SHA256 `3167DB5CAA551628CC0CF07CC9588F5425907BCD8834E33FC58A1D32B57C448A`, built 2026-10-04T21:45:47Z. Its packaged shader remains `DF39B6090638EC5238CAE9F93A1F29198D15EDE2B45295348E66E2463A3CF249`. `bin/build-bevy-info.json` is authoritative after rebuilding. The static-only package below is superseded.

The collision adapter, private convex implementation and NPC probes moved unchanged into `hl2-simulation`; both hosts import the same modules. Their 25 tests are preserved. The workspace suite passed 243 tests; a final Bevy rerun passed 11, including an additional input-capture regression (244 unique normal tests across the final source). Strict all-target workspace Clippy passes. The Bevy adapter uses an explicit 15 ms fixed timestep, samples look/input before the fixed loop and publishes the eye position afterward. Capture/resume discards transition-frame pointer motion and suppresses held jump until release.

The packaged station02 movement fixture completed all 280 host ticks and passed 26 report assertions. It settled on the bench at feet Z 36.17742157; ordinary and airborne-crouched jumps retain the same eye height and velocity while crouching raises feet by 36 once. Clear air uncrouching restores the matching trajectory. Paused samples preserve the complete player state and tick count; held jump cannot jump again on landing until released. The final 1280×720 capture was visually inspected. This is a controlled shared-player/collision replay, not an original-engine differential replay or campaign proof. Two named dynamic monitor materials remain unsupported; there are no model-load, texture-budget or capture-write failures.

Evidence stays local: `artifacts/bevy-movement.{json,png}`, `bevy-movement.assertions.json`, `bevy-movement-tests.log`, `bevy-movement-final-bevy-tests.log` and `bevy-movement-final-clippy.log`. Rendering still uses initial entity poses/bind poses. Rigid-body dynamics remain frozen to avoid moving colliders without their visible meshes. Weapons/HUD, interactive pause UI/console, NPC animation/AI, scene/entity I/O, audio and campaign progression have not migrated. See [migration instructions](bevy-migration.md).

## Bevy migration preview

The separate `bevy-migration` branch packages a static owned-map renderer, not the retained gameplay runtime. Final `bin/hl2-bevy.exe` SHA256 is `CD497A0BE933FEB94083C709A0CFC15E67C4877876C81A4EE9FAC902BA1ADD09`, built 2026-10-04T21:17:54Z. Packaged `source.wgsl` SHA256 is `DF39B6090638EC5238CAE9F93A1F29198D15EDE2B45295348E66E2463A3CF249`; `bin/build-bevy-info.json` is authoritative after rebuilding. See [build instructions and limits](bevy-migration.md).

The final source passes all 241 normal workspace tests (eight Bevy, 141 retained runtime, 34 core, 58 asset readers), all nine explicitly invoked owned-install checks, formatting and strict all-target workspace Clippy. Existing vendored miniquad warnings remain. New tests cover coordinate handedness/pitch, BSP-only winding normalization, material properties, visible-material selection and shared texture caching under an allocation budget. Existing gameplay tests validate the retained runtime; they do not establish gameplay in Bevy.

Both final packaged runs used `launch-bevy.cmd`, completed GPU capture at 188 frames, exited successfully and were visually inspected. Installed Steam build 19307283, patch 9912070, NVIDIA RTX 3070/Vulkan:

| Map and capture | Result |
| --- | --- |
| `d1_trainstation_01`, borderless 1920×1080, Source camera (-4690, -1186, 32.03125), yaw 165 | 314 shared base textures, 273,979,396 decoded bytes (about 261 MiB). Model clock front restored after correcting the different BSP/model winding. Seven named unsupported texture cases remain: three dynamic monitors and four Vortigaunt eye materials. |
| `d1_trainstation_02`, 1280×720, Source camera (-4304, -224, 1) | 233 shared base textures, 201,117,696 decoded bytes (about 192 MiB). Stairs, fences, props and walls render; two named dynamic monitor textures remain unsupported. |

Neither final report has texture-budget failures, model-load failures or capture-write failures. The 512 MiB cap is the adapter's decoded-base-texture budget, not a Bevy limit or a total memory measurement. An earlier preview failed that budget by decoding aliases separately and loading unused textures; it is retained as rejected evidence. A subsequent preview exposed wrongly culled model fronts and is also superseded. Bevy currently selects texture mips up to 2048 pixels versus the retained viewer's 512, so these are not equivalent performance comparisons.

Local captures/reports are `artifacts/bevy-station01-1080-winding.*` and `artifacts/bevy-station02-winding.*`. Static bind poses and initial door transforms are visible limitations. No movement/collision, weapons/HUD, NPC animation/AI, scene playback, audio or campaign progression is running in Bevy yet. Sky passes, Source material proxies, eyes, dynamic lighting, PVS/areaportals and accurate HDR/gamma remain missing. These captures do not prove Source rendering parity or improved performance.

## Retained runtime validation

This remains a partial Rust reconstruction. Iteration14's final release package is SHA256 07561D4CC09310D7C8837B95D44201C1F6B1871AEDCC6C016BD676669D74DCAD, built 2026-10-04T11:01:23.1984992Z and tested through launch.cmd. bin/build-info.json is authoritative after a later rebuild. The 1D9193BB preview below used the same behavior before the final test-source/format rebuild.

## Iteration14: actor speech and collision-checked scene movement

233 workspace tests passed (141 runtime, 34 core, 58 asset readers), as did all nine explicitly invoked owned-install checks, formatting and strict all-target Clippy. New tests cover dedicated NPC masks/self-exclusion, player/NPC blockers, doors, support/steps/drop limits, ground graph ordering, scene ownership, authored motion, cancellation and arrival-only gates. The ordinary Barney model and MDL eye-offset check catches the missing factory default found in the first packaged preview. The two pre-existing vendored compiler warnings remain.

The corrected 25-second Barney fixture passed 33/33 report assertions. It explicitly seeds the actor at the authored security02 monitor target; it does not reproduce or record the whole preceding retail campaign state. The owned run clip moves Barney, a live player blocks him, UI pause freezes actor/game/scene clocks, and SECTION holds the authored 6.8806338-second clock while the game clock continues. Moving the player away allows both real goals to arrive within their 3D tolerances and the actual scene output unlocks/opens the door. A second run verifies cancellation restores loaded idle and retains a fixed position. No scene Resume command bypasses this gate. Captures of movement and the opened door were inspected; audio/model/texture errors and simulation budget exhaustions are zero. Artifacts are local: iteration14-barney-grounded-report.json and its assertions. The earlier BF65 preview failed with MissingActor because Barney had no loaded default model; it is superseded.

The first-map speech census now resolves all 72 SPEAK actors across 44 scene references/40 unique scenes and 67 cues. All 75 registered wave files decode (71 PCM WAV, four MS ADPCM), with zero failures; 74 are eligible for those actual actors. Symbolic npc_citizen.pain04 now resolves the installed male actor's wave while preserving the female alternative. Literal WAV/MP3 emission does not implicitly expand gender templates. Native RNG equivalence, spatial mixing, non-English combined speech and lip sync remain unverified.

The final package repeated the Barney fixture (33/33 assertions) and G-Man actor/speech fixture (12/12). Its initial projectile rerun passed 19/20: the charge-veto capture at playback time8.0 occurred after the recorded charge deadline7.9849998, so it correctly observed a launched ball instead of a pending charge. AR2 stayed selected, clip27/reserve60 were unchanged, and the other19 checks passed. The fixture's capture now occurs at7.91, after its7.9 confirmation and before release; the failed report is retained. The earlier 1D9193BB preview passed20/20 and the compiled scene/sequence control33/33. Those runs had no audio/model/texture errors. The older scene control still uses manual Resume; the new Barney fixture is the movement-gate evidence. A final20-frame borderless 1920x1080 capture retains the verified default crosshair's five single pixels and22x22 footprint. The three older weapon/HUD fixtures remain historical iteration12 checks and were not rerun in this batch.

The corrected final-package projectile fixture passed20/20. Its charge-veto snapshot records simulation time7.9049998 against deadline7.9999998, with AR2 selected and clip27/reserve60 unchanged. Runtime weapon logic was unchanged; this corrects a capture scheduled exactly at the release boundary. Evidence: iteration14-final-package-secondary-timing-report.json and its assertions; the preceding19/20 report remains available.

Only ordinary Barney is registered for movement in this increment. The packaged room route is direct; graph routing has synthetic validation, not a matched retail route trace. Central forward gait steering, arrival-only SECTION resolution and conservative blocked retry do not reproduce native motor acceleration, turning, positive ETA preload, give-way, triangulation, dynamic links or hint locks. Weighted animation blends, eyes/facial shaders, gestures, attachments and the rest of the first campaign level remain unfinished. Barney's visible eye materials currently show the renderer's shader fallback.

## Historical iteration13 checks

| Earlier check | Result |
| --- | --- |
| Workspace unit tests | 210 passed: 122 runtime, 34 core and 54 asset-reader tests. |
| Explicit owned-install checks | All six passed: MP3, compressed G-Man speech, security03, G-Man actor events/model and authored walk/run records. These are ignored in the normal suite. |
| Formatting and all-target strict Clippy | Passed; the vendored miniquad dependency retains two existing compiler warnings. |
| Existing weapon/shotgun/selection fixtures | All 27 assertions passed on the preceding iteration12 package; their implementation is unchanged in this batch. |
| Packaged SMG/AR2 projectile fixture | All 20 assertions passed, including partial-clip AR2 charge-time reload/holster veto. |
| Compiled choreography | All 1,837 installed scenes and 15,114 events parsed privately with zero failures. The first map loaded all 44 referenced scenes in the packaged run. |
| First-map scene fixture | 33 authored-controller and sequence-sampling checks passed; explicit Resume bypasses missing movement readiness. |
| Packaged G-Man intro actor fixture | All 12 checks passed: owned model/rig, 17 actor events, two ADPCM voice decodes and navigation reports. Captures use a debug camera, not the original intro view. |
| PC navigation graph reader | Seven synthetic parser regressions pass. Owned first map: AIN37, revision 5366, 163 nodes/341 links/zero tail. |
| Authored locomotion data | Six new synthetic reader/sampler regressions pass. Owned forward walk is 80 units/1s; run is 125.87412 units/0.6s. No runtime locomotion or weighted blending yet. |

The latest G-Man fixture renders the previously excluded `cycler_actor` model and resolves all 17 authored actor events through 18 seconds. Both compressed voice files successfully request backend playback with zero audio errors: mono 22.05kHz, 146,740 frames (6.654875s) for riseshine and 461,823 frames (20.944354s) for gman_02. Output is trimmed to each original `fact` count. Synthetic mono/stereo controls compare independent signed sample values and reject malformed blocks, custom coefficient tables and excessive allocations. Complete blocks and an explicit `fact` count are required; other WAV codecs remain unsupported. These checks do not prove native mixing or that facial/gesture animation accompanies speech. The inspected capture is an idle G-Man in the map's offstage area; intro cameras, fades, compositing, flexes and gestures remain unfinished.

A wider iteration13 private speech diagnostic explicitly failed on the unexpanded `vo/npc/$gender01/pain04.wav`. That result remains historical evidence; iteration14's actor-aware registry and complete first-map wave census above supersede the template-resolution gap.

The navigation census on the earlier preview package, with identical graph-reader/report code, decoded 72 installed graphs and reported six BSP revision mismatches. It loaded 78/79 maps; the known zero-byte d2_coast_02 remains rejected. Reports treat missing/rejected navigation as optional data diagnostics instead of aborting world display. Graph decoding and movement curves are groundwork for NPC movement; they do not establish a working first level.

The crosshair fix corrects the screen accessor from width to height and follows the native surface's second UV inset. Fresh 1280x720 and borderless 1920x1080 captures from the latest 4BBA946E package each match the original's five single-pixel positions and 22x22 footprint, with zero audio/model/texture errors. A preceding 1281x721 capture checks integer-center rounding without claiming an original odd-size comparison. Tests cover the owned VTF POINTSAMPLE flag and non-square coordinates. Earlier E0A62CB0 controls used identical HUD code. A destination half-pixel experiment enlarged the dots and was rejected. RGB/tone mapping and native font rasterization are not claimed equal.

The current projectile fixture records three contact grenades and two energy balls, three grenade detonations, ball bounces and two expirations. Secondary reserves are consumed independently of magazine rounds. AR2 reserve stays unchanged during windup; attempted reload/switch cannot interrupt it, and expiry does not inflict radial damage. Grenade flight/explosion and ball flight captures were inspected. The run reports zero audio, texture, projectile-model or visual errors and no capacity/collision-budget failures. Rapier contact behavior, guidance, damage relationships/filters, underwater gates, dissolve animation and complete particles remain approximate or missing.

Accepted original-engine controls corroborate SMG held-trigger reserve progression from three to zero with primary ammo unchanged, its magazine-reload interruption, and AR2 delayed reserve consumption plus charge-time reload/holster veto. Native AR2 convars report radius10, mass150 and duration2. Captures/logs show one ball after release and none later; exact native trajectory, damage and expiry timing were not measured. Unfocused startup, forwarded wait commands and surplus ammo pickups contaminated earlier attempts; those captures were rejected. The original process closed and all six freshly hashed stock configuration entries matched. Three automatic stock metadata writes were recorded separately; this is not a claim that the entire installation was unchanged.

The scene fixture uses actual security03 SECTION6.8806338, Trigger3 7.013968, early STOPPOINT9.5939703 and tail11.1273012. It verifies scene-clock pause/resume, the locked door before its real trigger, opening to90degrees, early completion, tail completion and cancellation. A customs officer's installed motionright SEQUENCE verifies scene-owned sampling, pause freezing, resume and baseline restoration. The first NPC camera intersected a wall and was rejected; the fixture was corrected using owned BSP geometry. Gesture layers, actor movement/readiness, facial flexes, lip sync, camera/train intro and full AI remain unfinished. Unsupported behavior is diagnosed; the run has zero audio/model/texture errors.

Installed MP3 playback now decodes the trainstation cue to stereo44.1kHz, 3,997,440 frames (90.6449s) and successfully requests backend playback. The earlier door-music failure is resolved. Whole-file first decode can block; streaming, spatial mixing, soundscapes, DSP and paused audio remain open.

Current package evidence is under ignored artifacts/iteration13-*; iteration12-* retains the preceding HUD/native-comparison controls. Private native comparisons, cache census and validators stay in ../../work/hl2-decompiled and ../../work/publishing. No installed game data, native code or research database is a build dependency.

## Historical validation — 2026-10-03

This validates a partial Rust reconstruction, not a completed Source translation or playable campaign. The current packaged executable was tested through launch.cmd. Its SHA256 is B8B94759463E387362E6935174DE7CE07608E8218AAAB1956F243E2373622F31, built at 2026-10-03T09:26:51.6771832Z. bin/build-info.json is authoritative after a later rebuild.

## Automated checks

| Check | Result |
| --- | --- |
| cargo test --workspace --locked | 118 tests passed: 62 runtime, 21 common simulation/animation, 35 asset-reader tests. |
| cargo clippy --workspace --all-targets --locked -- -D warnings | Passed; two existing compiler warnings remain inside the vendored miniquad dependency. |
| cargo fmt --all --check and git diff --check | Passed. |
| Release packaging | scripts/build.ps1 compiled/copied bin/hl2-rs.exe used by launch.cmd and recorded its fingerprint. |
| Installed maps | 78/79 parsed. Installed d2_coast_02.bsp is zero bytes and is correctly rejected. artifacts/verification-iteration9.json records the result. Parsing does not validate campaign gameplay. |

Regression tests cover Source resource conditions and localization, font alternatives, numeric HUD interpolation/health pulses/cancellation, QuickInfo thresholds/audio latches, wheel/slot order, reload transfer/interruption, primary cadence/spread, shotgun primary/secondary pellets/pump/deadlines/delayed input, health/battery pickup gates and sounds, bounded MDL sound events and melee ray/hull/facing refinement. The melee geometry remains Rapier-derived, not Source collision equivalence.

The SMG1/AR2 tests additionally cover first-empty-click versus next-attempt reload, unchanged animation/primary deadline, strict elapsed idle-reload deadline and independent half-second sound throttles across release/switches. These use reviewed static native and published SDK evidence; no original-engine dynamic empty-fire oracle was run in this pass. Next-best-weapon ranking and secondary deadlines are still missing.

The first published GitHub Actions run passed formatting, strict workspace Clippy and unit tests on a clean Windows runner: [run 37095841557](https://github.com/kvalls/hl2-rs/actions/runs/37095841557), public commit 002dbde. That run covers the initial 97-test source; later commits receive their own runs. A separate fresh public clone also passed all-target workspace cargo check without private research files.

## Packaged weapon/HUD regression

launch.cmd --input-script test-inputs/weapons-hud.json completed 1,369 frames and approximately 41 simulation seconds on the BC12E81B package. artifacts/iteration8-weapons-report.json and iteration8-weapons-assertions.json are local evidence. Earlier matching checks are recorded under iteration6 and iteration7.

- 64 attacks, 82 traced bullet/melee impacts, 82 receiver-clipped marks and zero unclippable impacts. Three crowbar floor hits played two distinct crowbar impact WAV variants as well as the swing sound.
- Six installed model sound events: four .357 reload events and AR2 rotate/push events. The AR2's distinct engine reload sound also played. 200 audio requests and no decode/playback errors; one low-ammo warning WAV played as the SMG crossed its warning threshold, and one installed empty-click WAV played before its automatic reload.
- All six supported primary weapons were selected, fired and reloaded where applicable. Shotgun shell insertion/interruption/pump and SMG empty-clip automatic reload were exercised. SMG reserve transfer and final clip count appear in the report.
- Primary and secondary attack actions confirmed the pending weapon without increasing attacks. Holding primary attack for over one second after confirmation caused no firing before release. Cancellation retained the current weapon; expiry cleared the menu without switching.
- Stock resources determine the five small boxes/expanded column, colors, rounded corners, labels and icon fonts. Numeric armor at zero fades out. QuickInfo brackets are present during selection; the center crosshair is a separate HUD element. F1 development banners remain hidden by default.

The shipped test input is runtime testing data; no native decompiler scripts or game-derived assets are in the source tree. The starting map still lacks normal campaign weapon acquisition; F3/test loadout does not demonstrate campaign progression. The first pistol and revolver scripted clicks occurred before their draw animations ended and were correctly blocked.

## Packaged shotgun secondary regression

launch.cmd --input-script test-inputs/shotgun-secondary.json completed nine simulation seconds on the BC12E81B package: 277 rendered frames, six attacks, 52 traced impacts/receiver-clipped marks and 73 audio requests with no audio errors. It played two double-shot WAVs, four single-shot WAVs, four pump sounds and all three installed reload variants. Evidence: artifacts/iteration8-shotgun-report.json and iteration8-shotgun-assertions.json.

Held secondary confirmation left six shells and zero attacks until release. Double fire consumed two shells; a second request during cooldown was blocked. With one shell, secondary fire used primary attack. Holding secondary during a one-shell reload left reloading active. At two shells it interrupted reload, and the retained shot fired after release when the insertion deadline elapsed. The last case consumed two shells and twelve pellets. This does not validate Source prediction seeds, recoil or pellet hull traces.

## Physical wheel/click checks

The current package also completed test-inputs/selection-held.json: 203 frames, four attacks and 37 audio requests with no audio errors. Slot selection while secondary was already held confirmed pistol and shotgun immediately without shooting. A new primary click fired while the consumed secondary remained held. Secondary release/repress in one poll fired the shotgun double shot; wheel selection while primary was held confirmed crowbar, retained suppression, then a new click after release and draw completion fired. The first fixture attempt clicked before the crowbar draw deadline and was revised rather than counted as successful release verification. Evidence: artifacts/iteration8-selection-report.json and iteration8-selection-assertions.json.

The preceding package (B941BF020B6B08192AE10AA3EEDB8F76CA0B8E6750B6CEC56D19739BD65D6C18) was launched with --time-scale 0.1 to keep the native-duration selector open long enough for separate Computer Use actions. This run used actual window input, with no input script. The current package additionally checks held secondary confirmation through the normal handlers in its input fixture.

Wheel selected pistol, left click confirmed it, wheel selected revolver, right click confirmed it, Q returned to pistol, and Escape canceled a pending SMG selection. The final report records zero attacks, pistol clip 18 and revolver clip 6. Both confirmation clicks were consumed. F12 saved the capture; F10 wrote the report and closed the game.

Evidence: artifacts/iteration5-manual-report.json, iteration5-manual-input.log and iteration5-manual-pistol.png. Slow simulation was a testing aid; normal launch defaults to time scale 1. A covered-window capture initially showed the foreground app and was rejected; the targeted game was activated and recaptured before input.

Earlier packaged mouse tests established that a 90-pixel upward move increases pitch by 0.103680 radians, and a rightward move decreases Source yaw by 0.103680 radians. The input conversion code remains in place; this iteration's physical check targeted selection rather than remeasuring mouse deltas.

## Original-game comparison and sky checks

The owned original engine was run through the separate work/hl2-decompiled/original-oracle write-path wrapper. Loaded engine/client/server DLL paths were confirmed to be installed stock modules. Post-load commands used the original launcher's built-in -hijack forwarding. The usable localized engine capture is oracle_pistol_localized.png in that private folder. Startup captures made before asynchronous map load are rejected.

The Rust and native captures establish the menu's bucket geometry, weapon labels/icons, font-cell sizing and QuickInfo placement. Fontdue coverage/hinting/glow is not identical to native GDI, and the world/viewmodel shading still differs visibly. This comparison does not prove pixel-equivalent UI or rendering.

The original shotgun was drawn at normal time, then tested at host_timescale 0.1. Separate post-load cfg invocations pressed/released +attack2/-attack2 through the original console. Engine captures oracle_shotgun_ready.png and oracle_shotgun_after.png show six shells before and four after one discharge, with reserve unchanged at 30. Retail button registrations/callbacks and IN_ATTACK2 aggregation were reviewed separately. The earlier baseline showed a crossbow and was rejected; shotgun selection was repeated and visually verified before firing. Computer Use could not activate this original-game window on two attempts (foreground process-id error), so no further UI inputs were issued; the engine's own command forwarding/capture route completed the check.

3D sky uses the camera leaf's packed LEAF_FLAGS_SKY, separately from LEAF_FLAGS_SKY2D. At trainstation spawn that flag is true, as expected. At camera (-4494, 96, 22), a 60-frame run of the preceding package recorded false visibility, zero sky frames and no lookup error; its capture shows an opaque wall with no distant scenery. Evidence: artifacts/iteration5-hidden-sky-report.json and iteration5-hidden-sky.png. The ordinary stairwell/floor captures also show opaque occlusion.

The background pass already cleared depth before the world pass. Sky visibility gating is a verified missing rule that is now implemented; these checks do not reproduce the user's exact through-wall viewpoint and do not establish a universal fix. 2D sky textures, fog and general PVS/areaportal culling remain missing.

## Translucent depth comparisons

The preceding 4056 package reproduced bright window/light-shaft patches, hidden entrance columns and cyan barrier effects drawing over opaque map walls. The reviewed backend disabled depth testing whenever a material disabled depth writes. Depth comparison and the write mask now apply independently, and clears temporarily enable writes then restore the current mask.

The AD3ABF2A package repeated 60-frame captures at camera (-4494,96,22), yaw zero, and (-4100,-2000,150), yaw zero, on d1_trainstation_02 in flight. Matching before/after images show the hidden effects and columns removed while the visible hall geometry remains. A front-side capture at (-2700,-2000,150), yaw180, still shows the entrance columns. No texture/model load errors were reported. Evidence: artifacts/iteration7-depth-before.png, iteration7-depth-after.png, iteration7-hall-before.png, iteration7-hall-after.png, iteration7-entry-visible.png and the corresponding reports. The later package changes automatic empty-fire behavior and retains the same rendering code. These views establish correction of the reproduced depth defect, not full Source shader equivalence or exhaustive visibility coverage.

## Movement checks

Native-method-backed tests cover the first standing/duck jump tick, held-jump release, ledge departure, diagonal command cropping before boost, signed overspeed correction and next-tick air friction across the 140 threshold and ascent/descent transition. See docs/research.md for the exact anchors and arithmetic. These tests use controlled collision worlds; they do not validate full retail movement over installed campaign geometry. Surface properties, moving-ground handling, ground quadrants, suit/sprint gating and crouch transitions remain separate work.

The README showcase was captured with the AD3ABF2A package through launch.cmd at the tested hall viewpoint, using a slow simulation and developer pistol loadout. Computer Use activated the exact Rust window, toggled F1 diagnostics, requested F12 capture, then closed the run with F10. An initial screenshot covered by Discord was rejected before game input. docs/images/hl2-rs-trainstation.png is the deliberately selected public preview; other captures/reports and native analysis remain local. It does not establish campaign completion or serve as a redistributable game asset.

All six stock configuration manifest entries remained unchanged after original-game testing. No installed executable/DLL was patched. Test game processes were closed.

## Native research coverage and limits

The separate native batch covered 22 inventoried runtime modules: 87,793 identified functions attempted, 87,783 exported, 10 individual failures and 20,132 warning comments. coverage.json and hashes stay in work/hl2-decompiled. These are approximate pseudocode exports; most methods remain untranslated, and the inventory is not every installed tool/library/episode.

Source reconstruction is manual: installed formats/resources, published SDK references, selected retail binary methods and original-engine tests support the implemented behavior. Export completion is not exact source recovery or automatic Rust translation.

## Public source audit

A source-only snapshot of the 112 intended public files passed universal-modder `publish check` against the owned installation: zero failures, one warning. The warning is the upstream miniquad Metal debug-capture path `/Users/fedor/wtf1.gputrace`, behind a disabled capture flag; it is not a local user's path or a game file. The vendored crate retains its MIT/Apache licenses. Cargo metadata resolves the workspace from the snapshot without native research. The public main branch starts from the reviewed current source tree; older private development history is retained locally because it once included a research-only Java inspection helper.

## Remaining gaps

NPC navigation/schedules/combat, player damage/death, remaining weapons and other secondary/projectile attacks, recoil/muzzle effects, VCD choreography/dialogue, HEV sentence scheduling, animation blends/IK/attachments, vehicles, save/load and complete campaign state remain missing. Rapier shapes/mass, movement, door blocking, scripted movement and shaders remain partial. Numeric damage-message dispatch and several HUD panels/gates/animation commands are incomplete. The README lists the current boundaries.

Trainstation still reports unsupported inputs including SetPoliceGoal, SetParentAttachment, act-busy queues, tone-map controls, template NPC spawning and logic_choreographed_scene.Start. These prevent faithful campaign progression even though the map loads, renders and the test weapons function. No FAL or crossover was used.


## Earlier LDR sky loader foundation

Eight synthetic tests verify all six actual LDR material/texture references, transforms, bounded patch includes, missing/malformed assets and static 2D VTF limits. The earlier D6E5D582 package contained this loader without rendering integration and completed a 20-frame smoke run. The current iteration integrates it as described below.

## LDR sky and bench iteration

The A598E2C8 sky package completed nine 30-frame camera runs: four cardinal views, up/down, a translated up view, the previous hidden-wall viewpoint and the hall. It loaded all six actual LDR material/texture references with no sky asset, visibility, texture or model errors. Eight sky-visible views recorded 30 background frames each; the hidden-wall view recorded zero 2D and 3D frames. Captures remain in artifacts/iteration9-sky-*. Cloud orientation was visually compared against original-engine captures at matched cardinal viewpoints; the near-vertical views differ slightly in pitch because Rust clamps below 89 degrees. Full native shaders/fog/polygon masking are not reproduced.

The final B8B94759 package repeated the sky preview and all three weapon/HUD fixtures. All 27 private report assertions passed, including confirmation/held-input suppression, reload/secondary behavior, clipped impacts and audio-error checks. Evidence: artifacts/iteration9-{weapons,shotgun,selection}-report.json and corresponding assertions. Prior iteration8 results above remain historical evidence.

An actual packaged drop onto the station bench at x=-2206,y=-1669 previously settled at feet z=64.03125 on its oversized NPC-only blocker. The corrected player filter settles at z=36.59562 on the retained model geometry. The private installed-map sweep independently found z=36.60043, and a bench-gap overlap changed from blocked to clear. Both policies retain the clip brushes/colliders; synthetic tests ensure SOLID, PLAYERCLIP and mixed solid/monster-clip still block players. Evidence: artifacts/iteration9-bench-{before,after}-report.json and private bench-runtime-trace.json. Render-derived model collision remains approximate; native PHY equivalence is unfinished.

Three new movement tests cover crouched jump boost using independent maximum speed, full airborne crouch acceleration, signed backward overspeed and three released chain hops with gravity/landing-friction ordering. These tests use controlled worlds and reviewed retail methods. No complete original-game movement trace over campaign geometry was recorded.

The owned original game confirmed the reported three-shell secondary sequence as 3→1→0, with reserve unchanged: a double shot followed by a one-shell primary fallback. Accepted screenshots and rejected setup trials are documented in the separate original-oracle/three-shell-check.md. All six stock configuration entries still matched afterward, and the original process was closed.

The private Database Method audit and exact-byte catalogue are documented in research.md. Full export accounting passes; native/Rust semantic parity is not inferred from it. No database, pseudocode, decompiler tool or game-derived asset was added to this repository.

## Iteration10: air crouch, contacts and console

139 workspace tests passed (74 runtime, 30 core, 35 asset readers), along with strict all-target Clippy, formatting and diff checks. New regressions exercise the one-time air crouch lift, blocked unducking, a 40-unit ledge, sequential/corner plane clipping, overlap escape, rotated convex bevels and translated collider-cache invalidation. Controlled wall-jump probes now retain the unobstructed apex instead of stopping on false contacts; these are not complete original-engine movement traces.

The E11C2795 package repeated all three weapon fixtures with all 27 report assertions passing, and completed pause/console and bench movement fixtures with 20 additional assertions passing. Captures show crouched apex feet approximately 36 units above an ordinary jump while head height stays nearly equal; both jumps land back on the bench. Console/menu freeze simulation, reject disabled cheats and unknown commands, grant six supported weapons, prevent focused/held-resume firing and return to gameplay. A separate direct-map fixture loaded d1_trainstation_01 and retained it after a missing-map request. Captures/reports remain in ignored artifacts/iteration10-final-*. The final packaged fingerprint is recorded in bin/build-info.json.

The owned pause-menu capture guided title/font/spacing corrections. This remains a partial working menu: Resume, Console and Quit. Ambient audio does not pause; save/load/options and the complete command registry are missing. Original bench-height evidence corroborates private PHY decoding, not public integration. Latest playtest reports of double-door pose/collision disagreement and missing SMG/AR2 secondary-ammo HUD remain open and are next priorities.

## Iteration11: static PHY, entrance doors and secondary HUD

154 workspace tests passed (83 runtime, 30 core, 41 asset readers), strict all-target Clippy and formatting passed. New tests cover bounded PHY offsets/checksums/coordinates/tree cycles, root-bone guards, separate convex pieces, solid-mode/cache separation, door idle-pose collision, secondary-ammo reserves and selection eligibility. Public reader tests use synthetic data. The later HUD geometry and window-mode checks are recorded separately below.

The BD11C68D package, built 2026-10-03T21:05:21Z, ran all three existing weapon fixtures with all 27 report assertions passing. Separate HUD, door and bench movement fixtures passed 21 assertions. Captures/reports remain in ignored artifacts/iteration11-*. Station02 loaded 65 model/skin collision assets with 327 pieces and instantiated 1,312 static convex colliders, with zero native-hull fallbacks or collision warnings. A private census also decoded all 60 unique solid static model names in this map; other maps/formats are not implied supported.

The station bench now settles at feet z=36.17742157, matching the accepted original 36.177422 float-height measurement within 0.0001. Ordinary and crouched jumps land on that height; crouching raises the feet approximately 36 while retaining nearly equal head height. This does not verify complete Havok, prediction or ground-duck timing.

The closed entrance door stops the player at x=-3216.0393. Scripted E changes entity350's rotation from 180 to 270 degrees without moving the player; subsequent forward movement reaches x=-3032.3394 beyond the door plane. Captures show the closed panel and the exterior after passage. The door run reports one existing audio gap: music/HL2_song26_trainstation1.mp3 cannot decode because only PCM WAV is supported. The validator explicitly expects and records this known failure; other model/texture/audio errors are absent. Weapon, HUD and movement runs have no audio errors.

The HUD fixture verifies unarmed/no-suit state, real secondary grants, active pistol ammo retained during pending selection, SMG and AR2 secondary reserves, and return to pistol. Actual captures were inspected; an initial AR2 capture still had SMG selected and was rejected, then the corrected fixture selected AR2. Secondary attack requests currently retain ammo because the grenade/energy-ball attacks remain unsupported; no placeholder projectile is counted as implemented.

Accepted original-engine captures verify static unarmed white and armed yellow pistol reticles at 1280x720. Original selector/SMG captures failed setup and are rejected as dynamic comparison evidence. All six fresh stock configuration entries were unchanged after testing, and the stock process was closed. No native DLL patch, game-derived fixture, scene cache, database or pseudocode was added to the public repository.

The installed HUD Position/Size rules now move the primary ammo panel to make room for ALT ammo: 0.5-second Deaccel outward and 0.4-second return. StopAnimation interrupts an in-progress geometry track. Added intermediate/endpoint/reversal and 1920x1080 geometry regressions; the combined suite passed 156 tests before the final deferred-animation regression was added. The owned 24px crosshair sprite remains unchanged; accepted original/Rust 720p crops differ by one pixel in footprint, so exact raster parity is not claimed. New borderless mode uses the primary desktop's current resolution; explicit width/height provides a 1920x1080 window.

The final packaged SHA256 is 5602BC4857ACFC280FFB734A50ECED212BC506A42D7C360EAD13BA873B1CA695, release built 2026-10-03T21:16:51Z. launch-1080p.cmd completed the nine-capture hud-slide fixture with the requested active weapons and no model/texture/audio errors; start, intermediate and endpoint captures were inspected. Windows fitted that titled window to 1920x1061. launch-borderless.cmd then produced a confirmed 1920x1080 capture. The source-only 125-file publication audit reported zero failures and two warnings for the upstream Metal debug path and its documentation mention.

SetDefaultAnimation now preserves active playback/start time/completion while storing the deferred name, as confirmed by retail callback server.dll 0x10223100. Its targeted regression passed; choosing the default clip after completion remains separate work.

## Bevy shared audio migration (2026-10-05 Canary)

Release workspace tests passed (252), all ten owned ignored tests passed with HL2_ROOT set, and strict all-target Clippy passed. The packaged entity/weapon fixture retained all 17 assertions and started 23 real audio sinks with zero pending/failed requests or preload errors, including MP3 music, pistol, AR2 charge/release, SMG explosion and HUD cues. The controlled first-map security-room fixture started seven sinks including Barney speech, paused twice/resumed once and ended with all five remaining sinks paused. Its 155 decoded references include PCM, MS ADPCM and MP3; three unused installed references remain named absent-asset/script diagnostics (Intro.zoomout, ambience/particle_suck1.wav, ambience/steamburst1.wav), with no failed emitted request. Both packaged captures were inspected. A retained-host packaged smoke run also completed after decoder/event-cursor extraction.

This validates request selection, decoder compatibility, sink startup and host pause integration. It is not a captured-audio comparison against native mixing or an ordinary campaign playthrough. Spatialization, Source DSP/soundscapes, voice-channel replacement and lipsync are unfinished. The original ALSA resolver conflict was addressed by a tiny Rust re-export shim; its 27 used API names exist in the upstream bindings, but Linux compilation/playback has not been tested.

Audio package SHA-256 `389E440B8D3AB58FB22070682EE30E5F4C8BCD1DA295FA8E0725A250607A42CB`; final packaged scene rerun also passed sink/pause assertions. Retained package SHA-256 `254E4C50278CC33AA48A8F40AE7CBE8DFB6BF94A8BFCDC1F62F29EA926CC49D1`.

## Bevy shared-material validation - 2026-10-05

The packaged release executable SHA256 is973558A4A9E0D3C2C8B2AEEC28B01A737DE68F67D65719181E4A1F1D6999CF43. The retained executable remains6E379B5184F1D1F41A2D091F4C3D9BC33D7CDEC2C37FDCB8E45A19F794BD820C. All23 affected Bevy tests and strict all-target Bevy Clippy pass; workspace formatting and diff checks pass. Shared code is unchanged from the preceding291 normal/18 owned-install test milestone; those full suites were not repeated for this adapter-only change.

Packaged movement26, weapon/door17 and material/monitor15 assertions pass. Inspected captures retain Barney's player-interest body/eyes and both live camera feeds. Spawn and Breen feed comparisons are pixel-identical; Barney's matching actor crop is exact and his per-actor eye diagnostics agree. An initial comparison against the monitor-interest fixture used a different tick/attention target and was rejected, then replaced with the matching player-interest fixture. Kleiner's feed still shows the unstaged lab wall; broadcast/choreography completion is not inferred from it. Evidence remains in ignored artifacts/material-cache-*, with performance-material-cache.json and material-cache-validation.assertions.json. See performance.md for measured scope and limits.


## Loose supply and world-weapon physics (2026-11-25)

`NO_BUILD=1 ONLY="supply_physics coverage" python3 scripts/checks/replays.py` runs
the station plaza pickup fixture in the packaged game. It checks four classes
(battery, healthkit, AR2 ammo and AR2), verifies positive body masses and a
downward displacement after spawn, carries and releases the healthkit with E,
then collects the battery. The battery gives 15 suit power, is hidden and has
its collision body disabled. The release replay suite passed 110/110 on Apple
Silicon / Metal. Windows-target Clippy passed. Native and Windows runtime
comparisons are **not tested**. See docs/performance.md for the 21 prop scale runs.
