# Native Intro2 dragons

This document owns the Type10 actors at authored spawns 55 and 56: native
construction, Search and Attack, fire emission, and Tumble To Death. Ordinary
Type5, Type80/126, Type55, Type81 and Type29 rows, and the Hive-born Type11, share the same owner through a row
profile (see the last sections). Shared
task dispatch and component arithmetic remain in [ACTOR_RUNTIME.md](ACTOR_RUNTIME.md);
damage ownership remains in [ENTITY_DAMAGE_AND_DEATH.md](ENTITY_DAMAGE_AND_DEATH.md).
The factory's native damage and lifecycle are described in
[INTRO2_TYPE66.md](INTRO2_TYPE66.md).
Whole-scene validation belongs to objective 08.

## Authored data and construction

Both actors use model 351 in all four model slots, mass 100, capability 8,
health 32000, default flags 8, and the D/E/G/K/L topology. There is no
Sub-A/B/C/F/H/I/J/M/N/O allocation. Section12 supplies axis `[7680, 0xC85]`,
one Always choice of weight 1 for class7, and alternate class11. Every
constructor attachment, accepted-hit, generic-hit and death cue is null.

| Authored spawn | Raw XYZ | Heading/pitch/roll | Own Sub-D seed |
|---|---|---|---|
| 55 | `[0x7300, 0x0700, 0x0900]` | `[0xC000, 0, 0]` | `0x22` |
| 56 | `[0x5A00, 0x0600, 0x0800]` | `[0xC000, 0, 0]` | `0x23` |

`104B0 -> 09A80` allocates and clears the eleven-word animation bank, then
constructs G (`1B8C0`, one shared random word), D (`203D0`), K (`24450`),
L (`1BB80`), the common axis (`235A0`), and E (`24E30`, no random word).
The seven G pointers bind selectors `[1,2,3,4,5,8,9]`; K binds `[11,10]`
and L binds `[6,7]`. These are model351's actual bank bindings, independent
of Type13's allocation. G's randomized target starts at `700 + (word >> 8)`.
K/L allocations and their output words start at zero. E retains method10,
sound81, zero cadence, and null joint bindings. Descriptor E+12 is 44 and
is not a joint binding; E+18..1B are the binding bytes and are all zero.

`D4A0` does not ground either dragon: default bit0x20 is clear, so authored
Y and the full constructor Euler basis survive. The portable native birth
policy initializes the unwritten transient B2 mass word to zero exactly
once; later contributions survive behavior replacement.

`AC60 -> 425680` still consumes a selector word for the singleton list.
Class7 `B6C0` restores only common-axis +4, clears Tertiary, installs
Secondary `2050/2080`, then installs the 500-ms Primary `2B10/2BA0`.
Each successful `6030 -> 6070` suffix consumes one G word. Thus successful
birth consumes four words, while living C690 reselection consumes three.
Reselection preserves the allocated D/E/G/K/L state, target and auxiliary
context words, and the current axis radius; the new acquisition task uses
that retained radius.

Sub-D is `[48,1,0,512,256,0]`: signed steering divisor48, yaw-to-roll
coupling, no pitch steering, and classifier flags zero. `41F660` increments
the stagger byte and performs its periodic row clear, then jumps to
`41FC90` without reading cache origins. The own seeds follow the authored
prefix's successful D allocations; no Type13 first-query receipt or guessed
origin is used. The cache origin remains unresolved because this path never
consumes it.

## Living task and presentation chronology

The Section2 records enable both actors during 50000..50500 ms, select the
first dragon's camera during 61000..61500, the second during 65000..65500,
and the factory during 69000..69500. These are presentation-phase commands;
their state changes are consumed by the following actor visit. A native
owner never activates itself from elapsed time or moves along a presentation
spline.

The live owner retains `12DA0` timing, current task identities and behavior
context. Primary, Secondary, and Tertiary run in source slot order. C7D0/ADE0
replaces acquisition with Chase and Aim; the newborn Primary waits until
the next actor visit, while the current Tertiary is visited once in the
same pass. Invalid targets, strict lifetime expiration, state-bit suppression
and exact task-wrapper retirement retain their distinct source paths.
Committed partial callbacks remain pending and cannot replay their RNG or
task age on a later frame. The live GKL adapter retains explicit reached
writes on failure: target/L-direction prelude, D cache and angles, K/L
prewrites, and G animation/audio/attitude before a blocked B210 force.
It publishes no untouched component outputs or replacement body basis.

Type10's `01430` binds the shared G/K/L frame to its own descriptors and
runtime. Detailed mode dispatches G, K and L; restricted mode dispatches G
while retaining K/L outputs. D applies divisor48 rather than Type13's 64.
Force and target projections read the retained incoming Q31 basis. The
outer `DCA0/E870` tail later rebuilds the complete Euler basis with `13F70`,
applies `E100`, then commits master integration once. E370's selectors and
lifetime are zero; only its existing timer decay remains.

Chase's post-mover proximity gate at `40354E` reads type+C8+24, namely
the Sub-H descriptor at type+EC. It does not test Sub-G. The dragons have
no H and therefore skip this extra Sub-A speed/direction controller even
though they have G.

Model351's long dark wing quads came from a separate presentation dependency,
also reproduced in static default-animation controls. Models352 -> 353 -> 354
import parent type-13 endpoints through type11; previously these stayed at wing
height while adjacent local corners projected onto the surface. World callbacks
now run before linked exports, carrying projected coordinates, semantic clipping
and surface provenance into each child. The existing GL depth adapter follows
that provenance. Real wing-quad tests retain intrinsic controls and verify both
projected and rejected endpoints; the exact contract belongs to
[world alias dependencies](RENDER_PIPELINE.md#world-alias-dependencies).
The normal-tier production GL run confirms the dark strips are gone at the
60/65-second dragon shots, with turret rings and the factory wreck smoke still
visible. Combat health/model transitions match the prior fixed-40ms run.

## Fire and factory damage

Type10 uses the existing descriptor-driven Aim transaction with its own
allocation and graph authentication. E supplies method10, random interval
300000 us, spread128, aim threshold12000, speed override1500, target-axis
tolerance3840 and sound81. Cadence lives in the native E allocation and
survives behavior changes; the queued-shot owner retains delivery order.
Restricted Aim ages its wrapper without executing detailed emission. The
live source traversal drains method10 into class38, preserving the shared
stream, sound, and sea-boundary particle substitution. 40120 now runs that
descriptor's F350/F590/441B70 contract, including the 410B0 sea-boundary
class46 substitution whose +0x28 bias cancels the -100 input displacement.
Method10 adds no source velocity to the shot; its separate closing-speed
boost still applies.

The factory can be destroyed through native Type66 health/death processing;
there is no elapsed-time destruction proxy. Its authored constructor health is
preserved, followed by the source's separate post-load current-health1 write
documented in [the factory authority](INTRO2_TYPE66.md).
A controlled class38 sweep against the original factory model already applies
the filtered 12300 hit. Matched whole-scene turret/factory removal remains
the production-scene gate in
[Intro2 combat projectiles](INTRO2_COMBAT_PROJECTILES.md).
The [Type102 defensive turrets](INTRO2_TYPE102.md) have native targeting,
firing and death owners. The shared
[post-load activation rule](INTRO2_ACTIVATION.md) also gates the dragons until
their authored release.

## Living terrain and water contact

The late11AD0 walk now runs the shared solid/water phase for living native
Search dragons. Their style+10/+14 hooks are null, but D7F0/D860 still execute
generic141D0. The previous class11-only adapter returned Ineligible and left
living model penetration uncorrected. Both actual model351 allocations now
exercise flat/sloped ground and16.7/40/125ms downward-displacement controls,
with wet-terrain dives and resurfacing kept free of a sea-height clamp.
Ground damage uses the existing native standard-death/Tumble publication;
subsequent same-walk water contact rereads the changed C750 hook. Actors already
in Tumble retain their existing terminal resolver. Source gates, shared kernel,
custody and ordinary-birth/static-contact boundaries are in
[Flying actor terrain and water contact](FLYING_SURFACE_CONTACT.md).

## Death and remaining boundaries

Type10's alternate is class11, not the common class12 corpse. `10C10`
enters `C660/00404360`: clear Secondary/Tertiary, consume the generic G
constructor suffix, set G+3F to 1 with `1B970`, and publish the zero-lifetime
Tumble Primary. `00404460` owns its accumulated-age rotation. Its detailed
path calls `018A0` directly, with no target prelude or Sub-D step.

G's tumble path is exact: `41A6AA -> 41A9CB -> 41AA36` clears dwords
+20/+24 and calls B210 with both forces zero. It skips wing oscillation,
sound, terrain attitude, self-righting, and velocity projection. Existing
animation words remain visible; K/L still execute in the detailed direct
component pass using their retained state and basis. Other G override modes
remain explicit evidence boundaries.

Contact selects class11's C750/BAC0 terminal variant; elapsed time alone
does not invent that transition. Terminal particle/radial/deferred-removal
custody belongs to the native death owner and the ordered late contact
phase. Full Intro2 terrain/water/static/active-pair coverage remains a shared
world-walk requirement; class11 support does not close unrelated live
actors' contact callbacks. Attached or remote-controlled dragons and other
G controller modes are outside this native authored profile.

Constructor, shared steering, retained component, live-mode, Aim and death
tests accompany the implementation. Actual OpenGL walkthroughs exercise New
Game, the full story, final card and first-world handoff. The former Type13
Aim rejection of Type102 targets was an invented target-type restriction;
the source handle/state checks are retained in the corrected adapter.

Controlled lethal radial hits followed by production motion and terrain
contact exercise terminal self-radial damage, physical response and one-use
deferred removal, with one sound62 per impact. This validates the terminal
lifecycle independently of natural combat and exact explosion particle counts.
Reentrant turret blasts admit only sealed terminal receipts on the active
call stack; matching an old blast's origin/template cannot replay its prefix.

## Ordinary Type5 on the Type10 owner

The six authored Type5 records (worlds 42, 46 and 47) have Type10's
Section-12 shape: D/E/G/K/L, one Always class-7 choice, alternate class11,
method-10 fire with sound81, mass100, health32000, capability8, default flags
8, and the same K/L bindings and damage multipliers. They differ per row, so
`Type10Profile` carries each value and every reader authenticates the
allocation's own row:

| Field | Type10 | Type5 |
|---|---|---|
| Model | 351 | 1122 |
| Damage thresholds (channels 1/2) | 9000/2200 | 2000/1800 |
| Sub-D steering divisor | 48 | 64 (`FLYER_SUB_D`) |
| Sub-G +0E / +20 | 63 / 750 | 69 / 1500 |
| Emitter spread / aim threshold / speed override / axis tolerance / +12 | 128 / 12000 / 1500 / 3840 / 44 | 512 / 40000 / 0 / 5120 / 48 |
| Common axis | `[7680, 0xC85]` | `[6400, 7]` |

B6C0's 06070 randomized-target base is G+0C (700 for both rows), now read
from the row's payload. Each row's emitter is its own ballistic-aim source
profile; Type5 fires method 10 at the table speed.

An ordinary birth runs the same 09A80/AC60/B6C0 transaction at its authored
pose: G `1B8C0` (one word), the process Sub-D allocation (flags 0, so its
cache is never read), K/L zeroed by their constructors, E, the 425680 word,
and B6C0's two 06070 words. The receipt carries the manager's allocation
lease; Intro2's spawns 55/56 still use their own seeds and carry none. The
generic death, contact, hit and C750 terminal paths read the dying row's own
type record and attribute its blast and self-collision damage to that row.

A Hive child (Type5 in worlds 42, 46 and 47, Type10 in 39 and 48) runs the
same 09A80 from the zeroed record: no authored index, zero angles and D4A0's
placement, then G's word before the process Sub-D allocation, as the flyers'
births do ([HIVE_WRECK.md](HIVE_WRECK.md)). Its receipt carries the allocation
lease and no spawn index.

E100 keeps drag bit 8, so worlds 46 (mode 1) and 47 (mode 2) take EC60's
current-wind branch through the shared effective-8 flyer environment (gravity,
then EC60 with the post-F70 basis); world 46's wind acts only below its sea.

In Playing, the late contact walk runs Intro2's own order for these rows: the
13/10/57 surface kernel, then the retained-model static suffix for a living
body, or the Tumble's own terrain/water/static walk once class11 is published.
The walk lends its player hull and lives, so C750's terminal finishes through
Playing's static and dynamic radial. Playing particle hits enter the Type10
hit wrapper, the radial routes the receipt natively, and the Main Base
abort's 10C10 publishes the Tumble (worlds 46/47 now stop at Type43 in the
abort matrix). Player pair identity stays unresolved, as for the other
ordinary flyers.

[Tests](../../crates/v2k-game/src/intro2_type10/ordinary_tests.rs) cover the six
births, five-second cohorts in all three worlds, world 47's wind, and a lethal
Playing hit whose Tumble lands and explodes through Playing's radial.
[Abort tests](../../crates/v2k-game/src/main_base_abort_production/native/type5_tests.rs)
cover the class11 publication once per body.

## Ordinary Type80/126 power-up carriers

The three Type80 rows (world 39) and four Type126 rows (world 25) are Type10's
row with three exceptions: G `+20` is 1500 (as for Type5), the emitter is wider,
and the alternate is class63 Auto Pilot instead of class11 Tumble. Model 351,
health, damage thresholds, Sub-D, K/L, E's interval/spread/speed and the class-7
choice are Type10's.

| Field | Type10 | Type80 | Type126 |
|---|---|---|---|
| G `+20` | 750 | 1500 | 1500 |
| Emitter aim threshold / axis tolerance | 12000 / 3840 | 24000 / 5120 | 24000 / 5120 |
| Emitter sound | 81 | 81 | 82 |
| Common axis `+04` | `0xC85` | `0xC85` | 1 |
| Alternate | 11 | 63 | 63 |

`Type10Profile` carries the two rows, each with its own ballistic-aim source
profile (Type10's 1500 launch override). Births use the same ordinary
09A80/AC60/B6C0 transaction and receipt as Type5. Their spawn `+1C` dword is
retained as `auto_pilot_payload_packed`.

Death never publishes Tumble for these rows. `10C10 -> DB80 -> AC60` selects
class63 directly, so every lethal entry enters the shared BAF0/BC90 terminal
([class63 drops](TYPE61_POWER_UP.md#class63-carrier-drops)). The Type10 death
entry itself rejects them as `AutoPilotCarrier`.

- **Playing particle hits** lend the static world and player through a
  dedicated entry; the shared frame holds the lethal hit.
- **Radial deaths** route through the class49 source profile.
- **Contact deaths** run inside the late walk with the lent player.
- **Main Base abort** takes the class49 dispatch; its Type10-family class11
  route admits only alternate-11 rows.

BC90 keeps the Search tasks. Until `14990`, `11AD0`'s phases therefore still
reach the corpse:

- **Solid/water:** class63's style hooks are null, like completed class1's.
- **Static contact:** `A8B0` calls each retained task's `+20` with no style or
  dying test, so the retained Primary (Search retarget or Chase) takes its
  WanderPrivate write. D920 then uses the row defaults, because class63's
  `+34/+38` policy words are zero.
- **Particle re-hits:** class63's `+28` is null, and the finished receipt
  replaces task custody.

[Carrier tests](../../crates/v2k-game/src/intro2_type10/carrier_tests.rs) cover:

- the seven births and their profiles, payloads and class63 source profiles;
- five-second cohorts in both worlds under the scheduler and late contacts;
- a lethal Playing hit that keeps the Primary, drops the authored Type61 and
  takes a re-hit before the sweep;
- the shared frame's hold;
- a lethal crash inside the contact walk whose corpse passes a second walk.

The [abort test](../../crates/v2k-game/src/main_base_abort_production/native/carrier_tests.rs)
checks class63 in place of Tumble in both worlds.

## Ordinary Type55 guards and Type81 carriers

Type55 (one row in world 19, five in 29, three in 32) and Type81 (three in
world 38) fly model 1028 with Type5's Sub-D and G words and Type10's K/L. Their
lists weigh UnderAttack Search beside Always class32 Guard Location:

| Field | Type55 | Type81 |
|---|---|---|
| Health | 10000 | 32000 |
| Damage thresholds | `[0, 8000, 2500, 0, 200, 0, 0]` | `[0, 2000, 200, 2000, 200, 0, 0]` |
| Multipliers (Q8) | `[0, 256, 256, 512, 128, 0, 0]` | `[0, 256, 256, 128, 128, 0, 0]` |
| Accepted-hit / death sound | none | 82 / 87 |
| Axis / `+04` | 5120 / `0xC05` | 5120 / 1 |
| Emitter | method 10, 600000 µs, spread 256, threshold 24000, table speed, tolerance 5120, sound 81, `+12` 46 | Type55's, tolerance 7680, silent |
| Choices | UnderAttack ×1 class7, Always ×1 class32 | UnderAttack ×4 class7, Always ×1 class32 |
| Alternate | class11 Tumble | class63 Auto Pilot |

- **Birth.** Rule 2 holds when `tick - +34 < 250` once the clock has passed
  249. A newborn's `+34` is zero, so the window cannot hold: `25680` draws
  its word and takes Guard Location.
- **Guard Location.** `FUN_0040B5A0` has `B6C0`'s shape. It copies the type's
  axis `+04`, clears slot 2, then builds slot 1's `FUN_00401F80` search and
  slot 0's 5000-ms `FUN_00402E20` wander, each through `06070` and its one
  Sub-G word. `02E20` installs `02B10`'s hooks (`02DA0` pair, `02CA0` static),
  so the Primary takes the shared contact redirects.
- **Wander.** `FUN_00402EB0` draws one word and, one time in 64, two more for
  a target within ±1024 on X and Z of the immutable `+90` anchor, keeping its
  Y. `104B0` copies `+96` into `+90`, and these rows' default flags (8) skip
  `D4A0`'s grounding branch, so the anchor is the authored or Hive-birth
  position.
- **Acquisition.** `FUN_00401FB0` draws one word. On its one-in-four gate,
  `22C10` takes the first eligible live candidate inside the strict cube under
  the axis filter. `C7D0` stores it at context `+08`, and `C6B0` publishes
  style `4C7C00`, whose `+34/+38` are zero. `ADE0` then installs Search's
  Chase and Aim, so pursuit runs Search's own tasks.
- **Hooks.** Both Guard styles hold `C690` at `+20/+24/+28` and null contact,
  water and death hooks.
- **Reselection.** `C690` reselects over both classes and reads rule 2 from
  `+34`. A hit stamps `+34` first, so it can tip a guard into Search.
- **Death.** Type55's lethal entries publish Tumble. Type81's run class63:
  `BC90` keeps the guard's tasks and drops the authored Type61.
- **Hive births.** World 32's Hive authors a normal-session Type81 row (30 s,
  then 20 s with 10 s jitter, four at most) beside a failed-world Type39 row.
  `1BEB0`'s zeroed record leaves `+20` zero, so a Hive-born Type81 drops a
  zero payload.

[Guard tests](../../crates/v2k-game/src/intro2_type10/guard_tests.rs) cover:

- the twelve births and their selection, anchor and source profiles;
- twenty-second cohorts in all four worlds under the scheduler and late
  contacts, with every anchor retarget inside ±1024;
- rule 2's window;
- a Type81 taking the player into Chase and Aim;
- Tumble and class63 deaths.

The [abort tests](../../crates/v2k-game/src/main_base_abort_production/native/type5_tests.rs)
add Type55's Tumble and Type81's class63. A
[Hive test](../../crates/v2k-game/src/specialized_actor_task_production/hive/tests.rs)
checks world 32's Type81 birth.

Retail lab runs (`compare.py`, idle player after Skip to World):

- **World 38.** The three Type81s leave their anchors as retail's do until
  their random targets part (82 ticks). Retail's guards later take terrain
  contacts (`004141D0`) the port's paths do not reach.
- **World 32.** Retail loses the world at tick 1091, before the Type81 row
  matures, and its Hive then births failed-world Type39s. The port, whose
  Type32 and Type82 rows are not native yet, does not lose it, so its Type81
  births at 30 s have no retail counterpart in this run. Before the loss, both
  sides' Type55s take terrain, pair and Type99 turret hits.

## Ordinary Type29 mobbers

Type29 (two rows in world 20, three in world 24, and world 48's Hive row)
flies model 258 on this owner. Its row has no K component: the mover runs D,
E, G and L, `09A80` binds only L's selectors 6 and 7 and G's seven words, and
the Tumble's direct `018A0` skips K.

| Field | Type29 |
|---|---|
| Health / damage thresholds | 8000 / `[0, 8000, 2500, 0, 200, 0, 0]` |
| Multipliers (Q8) | `[0, 256, 256, 512, 128, 0, 0]` |
| Sub-D | divisor 32, yaw-into-roll, probes 512/256, classifier flags 0 |
| Sub-G | Type5's words with `+04` = 125 (`+0C` 700, `+18` 300) |
| Sub-L | `[6, 7, 0x40, 0x1F, 0xA0, 0x0F]` |
| Emitter | method 24, 300000 µs, spread 200, threshold 8000, table speed, tolerance 3840, sound 70, `+12` 44 |
| Axis / `+04` | 6400 / 7 |
| Choices | Always ×1 class21, UnderAttack ×9 class10, Always ×4 class7 |
| Rule reference / alternate | 3 / class11 Tumble |
| Sounds `+9A`/`+9C`/`+9E`, periods `+A8`/`+AC` | none |

A newborn is never under attack, so `25680`'s word takes Mobbing Target one
time in five and Search otherwise. `C690` later weighs Run Away ×9 within 250
ticks of a hit.

**Mobbing Target (class21, descriptor `4C8910`).**

- **Searching, style `4C7C48`.** `FUN_0040B460` is `FUN_0040B5A0`'s shape: the
  axis `+04` copy, slot 2 cleared, slot 1's `FUN_00401F80` search, then slot
  0's 5000-ms `FUN_00402B10` retarget (not `02E20`'s anchor wander), each
  through `06070`'s Sub-G word. `FUN_00401FB0`'s one-in-four gate hands its
  first eligible candidate to `C7D0`, which stores it and selects style 1.
- **Approach, style `4C7C90`.** `FUN_0040B2C0` clears slots 1 and 2 and, since
  the row has a G, installs `FUN_00403900`'s lifetime-0 task on the context
  target: Chase's `01350` record and its `02DA0`/`02CA0` hooks, then `06030`.
  `FUN_00403A00` runs `01430` first. A zero mover (`4BE0F8`), a missing,
  dying or zero-state target (`4BE100`) or `FUN_00423030`'s axis cube failing
  (`4BE110`) returns `9C01`, so `C690` reselects. Within 0x200 in X and Z,
  more than 300 above the target, with `FUN_0041E930`'s forward half-space
  holding the record's route point, it returns `4BE108` (`9C00`): `C770`
  selects the dive. Otherwise `FUN_0041B940` sets G `+38` to the target's Y
  + 500; a zero sum would draw a word for `+0C` instead.
- **Dive, style `4C7CD8`.** `FUN_0040B340` plays type `+9A` (none here),
  clears slots 1 and 2 and installs `FUN_00404BE0`'s lifetime-0 dive: `06030`,
  then `FUN_0041B980(G, 1)`, which writes `+40` = 1, `+24` = 0 and `+20` =
  descriptor `+08` (zero). `FUN_00404D50` returns `4BE178` if the target's
  allocation is gone (a dying target is kept), and `4BE180` when the body's
  underside (Y minus the model's `+08`) is within 200 of the surface (the
  bilinear ground, or the waved sea under `DAT_004FECE4`), or below the
  target's Y. Otherwise it runs `01430`, ignores its result, and returns
  `4BE188` once the target is more than 0x300 away in X or Z. All three are
  `9C00`: `C750` returns to the approach. The record's `+1C` cue is type
  `+9C`, zero for Type29, so the period gate never draws.
- **G's dive branch.** `FUN_0041A690` takes `41A9CB`'s branch whenever `+40`
  is nonzero: `+34` climbs by 10 a frame to descriptor `+18`,
  `FUN_0041AA60` publishes and phases the animation at that rate, the pitch
  loses `q31((dt << 13) * (pitch + 0x3000))`, vertical speed is held at -1000
  or above, and `FUN_0041B210` runs with both forces zero, so it writes
  nothing. Gravity alone pulls the body down. The Tumble's `06030` resets
  `+40`, so a body killed mid-dive tumbles normally.
- **Hooks.** All three styles hold `C690` at `+20/+24/+28`. Both later styles
  hold `FUN_0040CF00` at `+18`: a touched body with capability bit 0 takes a
  checked `{1, 6000}` packet of kind 29 through `15040`. It has no player
  test: the retail lab's attract row 7 (logical world 12) has an approaching
  Type29 hit the attract craft the same way (caller `0040CF7B`). The craft's
  channel-1 threshold is 6000, so the filter leaves its hull untouched. The
  dive holds `C750` at `+10`, `+14` and `+1C`, so terrain, water and static
  contacts return it to the approach before their responses. The port's
  scheduler then takes the approach's new task, as after its own switch.

**Run Away (class10).** Style `4C7618` runs Search's `B6C0` with a zero
`+44`. `02080`'s target reaches `C7D0`, and style `4C7660`'s `FUN_0040B3F0`
installs `03E20`'s 2000-ms flee. With no A or H component, `06030`'s only
write is `06070`'s G branch and its word. Both styles hold `C690` at
`+20/+24` and nothing at `+28`.

The native pair lane owns every player–Type29 pair, as it does a shark's: the
player's `447D70` gives relative-speed feedback against capability 8, and
`CF00` runs from the approach and dive styles. A Hive child takes the same
`09A80` from the zeroed record.

[Mobbing tests](../../crates/v2k-game/src/intro2_type10/mobbing_tests.rs) cover:

- the row and the five births with their AC60 selection;
- twenty-second cohorts in worlds 20 and 24 under the scheduler and late
  contacts;
- an approach on the player that dives and returns;
- the `CF00` hit through the player's pair lane, filtered at the craft's
  threshold and delivered below it;
- rule 2 tipping a Type29 into Run Away from the player;
- a lethal hit mid-dive publishing Tumble with `+40` cleared.

The [abort coverage](../../crates/v2k-game/tests/campaign_abort_coverage.rs)
now completes worlds 20 and 24, and a
[Hive test](../../crates/v2k-game/src/specialized_actor_task_production/hive/tests.rs)
checks world 48's Type29 birth.

Retail lab runs (`compare.py`, idle player after Skip to World):

- **World 48.** The Hive's Type29 births 750 ticks after its Type10, as the
  port's does (ticks 1001 and 251 in the Hive test).
- **Worlds 20 and 24.** The tracks part within the first ten ticks, where
  the port's AC60 word is not retail's. Retail's mobbers then take terrain
  contacts the port's do not reproduce: one in world 20 (clock 25, Y -8) and
  one in world 24 (clock 706, Y -2138) take a solid response that wraps Y
  past 32767, fall for some 400 ticks and crash (checked terrain damage,
  source -2), the second fall killing them. The port's mobbers reach Y -2231
  in world 24 without that response. This is the shared flyer surface lane,
  not Mobbing's code, and stays open.

## Hive-born Type11 flyers

No level places a Type11. Two Hives author one: world 17's Alpine Hive
(spawn 18) in the normal session (120 s, one at most, flags 1), and world
19's Hive (spawn 6) in the row that runs after a Main Base abort. The row
flies model 1028 with Type5's Sub-D and G words and Type10's K/L, as Type55
does:

| Field | Type11 |
|---|---|
| Health | 32000 |
| Damage thresholds | `[0, 2000, 200, 0, 0, 200, 0]` |
| Multipliers (Q8) | `[0, 256, 256, 750, 0, 64, 0]` |
| Accepted-hit / death sound | none |
| Axis / `+04` | 5120 / 3 |
| Emitter | Type55's, tolerance 7680 (method 10, sound 81) |
| Choices | Always ×1, UnderAttack ×10 and PeopleNearby ×5, each class7 Search |
| Alternate | class11 Tumble |

- **Birth.** The child takes `09A80` from the Hive's zeroed record, as the
  family's other Hive children do. `25680` weighs its three rules and draws
  one word; every choice is Search, so the newborn always searches.
- **Rule 10.** `FUN_00416590` is `164D0` with the people mask `0xC00` within
  the live axis's strict limit, the body's `+60` relation as its attached
  handle. Only Type11's list holds it on this owner, so the port reads it
  only for a row that weighs it. `C690`'s reselections and a hit's
  reselection weigh it again.
- **Fire, death and possession** are the family's: method-10 Aim, the
  class11 Tumble, and the flyer's Player Control
  ([PLAYER_CRAFT.md](PLAYER_CRAFT.md)).

A [Hive test](../../crates/v2k-game/src/specialized_actor_task_production/hive/tests.rs)
checks world 17's birth, its row and its Search style, and the
[possession tests](../../crates/v2k-game/src/possession/tests.rs) fly the
retail lab's possessed Type11.

Retail lab run (`compare.py`, idle player 7000 passes after Skip to World 17):

- **Birth.** Retail's Hive births its Type11 on its 6001st visit after the
  arrival (clock 6019), and so does the port's.
- **Rule 10.** A hook on `00416590` read 0 for the Type11 at its birth and at
  its twelve later reselections; the port reads false at the birth.
- **Flight.** Both wander at about 29 units a tick. The tracks part with the
  `25680` and wander words, as for the other ordinary flyers, so later
  contacts are not compared.

World 19's abort row is not lab-run.
