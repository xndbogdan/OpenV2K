# Hive controller, wreck suction and exit

This document owns the Type-67 live/wreck component, authored creature births,
player contact policy and descending-ring presentation. Damage admission and
the lethal transaction remain in
[ENTITY_DAMAGE_AND_DEATH.md](ENTITY_DAMAGE_AND_DEATH.md); campaign routing,
HUD messages and overlay 51 remain in
[LOADING_TRANSITIONS.md](LOADING_TRANSITIONS.md#level-completion-flow).
The original callback is `FUN_0041BEB0` in
`bulk_clean/game_logic.c`. The port's retained owner
is [`entity_emitters.rs`](../../crates/v2k-game/src/entity_emitters.rs), with
live admission and velocity publication in
[`entity.rs`](../../crates/v2k-game/src/entity.rs).

## Controller and retained components

`FUN_0041BEB0` controller word 0 has three states:

| State | Meaning | Class-5 spit |
|---:|---|---|
| 1 | Locked while the objective remains incomplete | Detailed callbacks only, strict authored interval |
| 2 | Vulnerable after the objective's two-second grace | Disabled; accumulator reset |
| 0 | Dead | Disabled; accumulator reset |

Unlock restores authored health and writes state 2. Lethal continuation writes
state 0 and zero health. This stops new class-5 spit; it does not erase particles
already allocated. Infection evolution has its own preceding objective and
interval gates and must not be conflated with particle emission.

### Shared live health prefix

`FUN_00415120` scans the live list for capability8, state `0x01000000`, and
no dying bit `0x4000`. It does not select hostile types, models, a world, or
an initial census. `FUN_0041BEB0` uses that result for every authenticated
live Hive. The earlier overlay13/four-Spider/three-ground-actor admission was
a capture-bounded port adapter, not a retail content rule; it is removed.
Multiple Hives retain independent controller/timer words and use their own
authored model slots and current Section12 `+0x14` health.

The source order is live Sub-K, infection, health/controller, class5 radial
emission, then the authored creature-birth walk below. State2 suppresses radial
emission and clears its accumulator on the same callback. The signed Sub-N
`+0x50` timer is also the word that
`FUN_0041CF90` writes to `-3_000_000` during alternate world-abort cleanup:

```text
if no_objective_hostile || timer <= 0:
    if timer < 2_000_000: timer = wrapping_i32(timer + elapsed_us)
else:
    timer = 0
if timer >= 2_000_000 || controller_state != 1:
    if controller_state == 1 || health > authored_health:
        controller_state = 2
        notify D2, resource E, and 456790; health = authored_health
else if health < 1_000_000_000:
    health = 1_000_000_000
    if detailed: notify resource A
```

Assembly `41BF9B..41C040` confirms signed comparisons and wrapping addition.
There is no second hostile check after the add: a single delta of at least
two seconds can cross the threshold even while the predicate is true.
State2 never heals ordinary damage; it only clamps excess health. Lock hints
depend on detailed callback mode (`param5==0`), including a first lock stamp;
the old exemption for previous health2000 was not a retail condition. Text
submission retains the caller's gameplay phase. `456790` changes a zero
completion timestamp to `-1` independently of that text phase, without
opening results or the map.

The port's live component requires the actual class46 live slot0, loader-owned
Sub-N and authored health. Its native Type15 creature-birth/ejection lane now
runs at that component's `13500 -> 12DA0` visit. Other birth types and missing
custody fail closed per record; the source forced-death/contact boundaries
below remain distinct.
The existing dying owner, abort transaction and wreck timer remain separate.
The guarded pair-impact lane below retains Sub-N `+0x44`; it does not turn
that latch into a synthetic damage packet or immediate dying-model switch.
The implementation is in [`hive_controller.rs`](../../crates/v2k-game/src/hive_controller.rs),
called between infection and radial in the retained component pass. Native
tests cover Peasant, Cistern, overridden later-world models, and multiple
Hives with independently paused timers.

The live class46 style `4C94C8` binds pair-contact slot `+0x18` to `4259F0`.
Its earlier opposite-capability `0x0C00` consume branch returns immediately;
only other actors with capability `0x2000` reach `1CE10` at `425ACA..425AD2`.
That consumer computes inward motion from wrapping signed position/velocity
words toward the authored Hive attachment. Strict `inward > 500` and
`i32(wrapping_u32(u16(other+0xB0) * inward)) > 75_000` write Sub-N
`+0x44 = 1` at `41CF7F`. There is no session-abort gate. `1CE90` is an
interior address of `1CE10`, not its entry or writer site. The
[impact policy](../../crates/v2k-game/src/hive_impact.rs) preserves wrapping
word deltas, signed low-word integer length, asymmetric `0x7FFF` saturation,
the wrapping dot product and both strict thresholds. The native pair adapter
keeps `0x0C00` consumption explicitly unsupported and admits no unowned
physical suffix. In the ordinary authored overlays13–48, the `0x2000`
counterparts are Type3/27 rolling boulders in overlays27/31/35, and the walk
admits both ([Rolling Boulder](ROLLING_BOULDER.md)): the impact only reads the
boulder. Corpus controls retain both boulder types, the consume boundary and a
null native gunner callback.

The following live `1BEB0` visit bypasses locked health when `+0x44` is
nonzero. The same death branch runs on any visit that finds a nonzero
controller word and health at or below zero: a Hive killed since its last
visit (a hit, a radial, or `42E440` killing a completed world's Hive at load).
`10C10`'s `425F60` installs the dying slot 0 and runs its own burst and
`0x004C9748` radial at the hit, taking the dying model within state bit
`0x2000` (model slot 0 to 1, slot 2 to 3, so a Hive with the bit clear, like
World 25's second, dies too), but leaves the controller word, so that visit
runs the branch a second time. The retail lab shows both: World 14, a kill
through `414E90`, then hint 3 at `41C090`, a burst at `41C177` and a radial at
`41C199` on the Hive's next visit, and the completion word stamped only then;
World 18 revisited after Complete All Worlds, the same pair at load and on
the first tick (2026-12-05). After infection, the branch conditionally calls
`4568B0(3) -> 0041D050(objective_hostile) -> 4567B0`: forced death while objective
actors remain skips this completion prefix. `0041D050` walks every
capability-`0x10` body: with no hostile it turns each controller word 1 into
2 (each such Hive announces its unlock on its next visit) and returns 0; with
one it returns 1 if any word is still 1. It runs before the branch clears
this Hive's word, so a Hive killed while still locked (the revisit) keeps the
world open while a hostile lives. It then writes controller0 and
health0, plays the authored Sub-N cue at the current entity position, emits
`40950` scatter and `4566E0` radial at the retained `+0x54` anchor using the
currently selected model extent, and arms marker-backed `+0x48=-6_000_000`.
The branch's radial template is built on the stack: channels `[1,4]`, amounts
`[10000,8000]`, where `0x004C9748` has `[1,3]`, `[8000,8000]`.
Spit resets and no state1 creature row is visited. `425EA0` ignores the
callback's health-zero return; this visit does not publish a dying model or
task. The next state-zero visit requests `10C10` only for a resolved entity
with nonzero state flags and clear `0x4000`, before its marker clock advances.
That later `25F60` initializer has its own current-position/dying-model burst.
The [component policy and controls](../../crates/v2k-game/src/hive_death/component.rs)
retain these two visits and the completion matrix. The billion-health lock
therefore does not establish immunity to every retail contact.

An open Hive (health 2,000, mass 1,000, fixed) also dies to a hard enough
ram. In the retail lab (World 13, the hostiles killed, the craft dived from
y 900 at vertical velocity -4,000) the pair's collision damage was 4,001: the
Hive ran `425F60`'s burst and radial, the craft took nothing from the pair
(channel-1 threshold 6,000) and went from 40,000 to 20,561 in that blast, and
the Hive's next visit ran the death branch. A hidden port probe's level hover
tops out near 3,000 and its falls reach about 7,155, so play reaches it. The
craft's pair runs in the port's player adapter, which hands every other
type's lethal `15040` to the pair walk.

Live `FUN_00425760` and dying `FUN_00425790` clear task slots 2 then 1 before
publishing slot 0. Both retain the component table. Live `FUN_00425EA0` writes
the Sub-K sine before `FUN_0041BEB0`; dying `FUN_004260F0` calls `FUN_0041BEB0`
first and then advances the bound Sub-K word only for a detailed callback.
The dying update first requires the existing unsigned word to be below
`0xD000`, adds `elapsed_us >> 8` with word wrapping, then caps values above
`0xD000`. An already-at/above-cap word is preserved. Type-67 Sub-K `[1, 0]`
binds this through `FUN_0040A950(entity, 1)` to `AnimVars.dynamic[1]`.

## Authored creature births and failed-world selection

`FUN_0041BEB0`'s `41C32D..41C546` walk is distinct from the class5 particle
plume. After health and radial work, it requires the **current** Sub-N state
to remain 1. Detailed/coarse callback mode does not gate creature births.
`FUN_00456CB0` reads the signed session-abort byte `+0x28F`: normal callbacks
select records whose flag bit `0x2` is clear; failed-world callbacks select
records whose bit is set. Casualty loss and Main Base loss share this byte
and the same `56960 -> 2F1A0 -> 170A0` entry; see
[Campaign Failure](CAMPAIGN_FAILURE.md). Failure preserves the Hive state.
An already-unlocked state2 Hive stays vulnerable and produces no creatures;
`1CF90` does not return it to state1. Its alternate callback writes the
live-health timer `+0x50 = -3_000_000` and clears the marker attributes when
present; it does not reset the creature timers, produced counts or child lists.

The canonical [Section-13 parser](../../crates/v2k-formats/src/levels.rs)
retains this per-spawn program as `EntityAnimation`: six raw header dwords,
then `0x1C`-byte records. `1BC20` copies the header to Sub-N `+0x1C..+0x30`,
allocates `count * 0x14` runtime bytes at `+0x18`, and initializes each runtime
record with the authored initial timer, produced count zero and an empty
intrusive child FIFO. The header's final dword is an on-disk Section-13 pointer,
not a gameplay count. The birth-record consumer gives these raw dwords their
meaning:

| Record offset | Consumer interpretation |
|---:|---|
| `+0x00` | Entity type for `FUN_00438080` |
| `+0x04` | Initial signed timer, microseconds |
| `+0x08` | Signed delay base, microseconds |
| `+0x0C` | Signed jitter operand |
| `+0x10` | Signed total-production cap; values at or below zero are unlimited |
| `+0x14` | Signed retained-child cap; admission requires count strictly below it |
| `+0x18` | Bit `0x2` selects failed world; bit `0x1` enters the objective constructor flag |

The [static corpus control](../../crates/v2k-game/tests/hive_failure_records.rs)
pins all four original Level-1 presentation tiers: spawn 24/Type67 has header
`[80_000, 5_000, 5, 5, 1, pointer]` and exactly one record,
`[15, 0, 2_000_000, 1_000_000, 3, 3, 3]`. There is no normal-world creature
record in this Hive. The failed-world row permits **three Type15 flyers in
total**, with at most three retained live children. Death does not refund
the total-production count. Other worlds consume their own authored rows;
these Level-1 values are evidence, not a type-wide replacement table.

Each eligible record uses signed `timer < elapsed_us`. Equality subtracts
the delta and leaves zero for a later visit. An expired timer first checks
the total cap; if permitted, `468D00` counts its FIFO. Only when that count is
nonzero and at least the retained-child cap does it prune nodes using
`16460` (missing allocation or dying bit `0x4000`). It then rechecks the cap.
A blocked cap leaves the expired timer unchanged and consumes no RNG; a
nonpositive retained-child cap therefore blocks births rather than meaning
unlimited. Ineligible rows freeze their timer. There is at most one attempt
per record per callback; overshoot does not produce a catch-up burst.

An admitted attempt zeroes the `0x4C` creation request, copies the Hive's
current position and record type, and passes record bit `0x1` to `38080`.
On success it re-resolves the child, writes the Hive handle to child `+0x60`
when present, appends the child to the record FIFO through `14930`, increments
the produced count, and calls `1C830`. This source field is distinct from the
attachment relation `+0x80`. `104B0` maps the supplied bit to child state
`0x01000000`; Type15 capability8 therefore satisfies `15120` while living,
including its temporary ejection interval with bit `0x8000` clear.
Constructor dispatch occurs before the delay draw. A returned constructor
error is dispatched and still resets the delay; the successful
child/list/count/ejection suffix does not run.

The record reaches the same family constructor as an authored spawn, as a
birth with no authored index: zero angles, no model override or damage buffer,
and the row's bit `0x1` as the parameter. The ground families
([Type76/77](TYPE76_RUNTIME.md), [Type18](TYPE18_RUNTIME.md),
[Type38/129](TYPE38_GROUND_SHOOTER.md) and the Type26 stag beetle,
[ACTOR_TASK_PROGRAMS.md](ACTOR_TASK_PROGRAMS.md)) take the body ordinal, then the process
Sub-D allocation, then Sub-A's word, the D4A0 anchor and their initial
selection over the current live list. The flyers Type15 (wasp), Type87
(deathwas) and Type108 share one native constructor and the flyer owner of
Intro2's authored pair, each with its own row (model 276, 270 or 1167, emitter
method 30, 20 or 24). The same constructor publishes the authored flyers of
ordinary worlds (world20's two wasps, world42's four Type108s) from their
authored record and the Sub-D the world loop allocated; their birth receipt
keeps the spawn index, and the level start adopts their owners as it does
Intro2's. Type108 alone authors a class-5 (`Move About Aimlessly`) choice
beside class 7 (weights 1 and 10) and its own common axis (filter word
`0x405`). A class-5 selection publishes `FUN_0040ACD0`: it clears slots 2 and
1, then `FUN_00402B10(entity, 0, 5000)` runs the Sub-G `06070` branch (one RNG
word) and installs the wander Primary alone, without copying the common axis.
Its style `0x004C7930` masks no `C8` bits and its three hit hooks are `C690`,
so the flyer owner visits that Primary as it does the class-7 wander and
reselects over both classes when it expires. Type57 (bat) takes its own
constructor ([INTRO2_TYPE57.md](INTRO2_TYPE57.md)): G's word, the process
Sub-D, the selection and B6C0's two words. Type5 and Type10 take their
family's 09A80 ([INTRO2_TYPE10.md](INTRO2_TYPE10.md)) in the same order, as
does Type13 ([ACTOR_TASK_PROGRAMS.md](ACTOR_TASK_PROGRAMS.md)).
The workers Type8/79/90/91/116 ([INTRO2_TYPE8.md](INTRO2_TYPE8.md)) take their
authored constructor the same way: the body ordinal, the process Sub-D,
Sub-A's word, the D4A0 anchor, then 25680's selection over the current live
list and the selected task's word. So does Type94
([INTRO2_TYPE94.md](INTRO2_TYPE94.md)), whose receipt carries its ordinary
allocation lease in place of a spawn index. Their rows are world25's Hive86
(Type8), world27's Hive40 (Type91), world28's Hive2 and Hive7 (Type90),
world29's Hive0 (Type79) and world41's Hive1 (Type116), all live-world rows
(flags 0), and world24's Hive30 (Type94, an objective row; retail's first
minute there births only Type14 and Type57).
Every newborn's task owner
joins the walk in its birth pass; other types keep the row's explicit block.

In retail (lab runs from each world's default arrival, the first minute with an
idle player) world18's Hive gives birth to a Type77 every 10 s from the arrival
and a Type14 at 20 s, then every 30 s; world26's to a Type77 every 10 s from
5 s; world36's to a Type18 a tick after the arrival; world42's to a Type38 two
ticks after it; world21's to a Type87 at ticks 151, 401 and 653; world20's to
a Type57 at tick 51; world42's to a Type13 at 153; world46's to a Type5 at 251
and world48's to a Type10 at 252. Type87 is the most common Hive birth, in
seven of the worlds the cheats reach.

Type14 rows take the same flyer constructor ([TYPE14_RUNTIME.md](TYPE14_RUNTIME.md)):
a B/D/G flyer with no emitter whose choices are Defecate Virus, Move About
Aimlessly and Flocking. World 18's first Type14 birth lands on retail's tick
1001, and the next follow every 1500 ticks.

Type39 rows take it too ([TYPE39_RUNTIME.md](TYPE39_RUNTIME.md)): a B/D/E/G/K
flyer that shoots through method 20, with Type108's two choices. The first
births land on ticks 1501 (world 19) and 1001 (world 38), a tick before
retail's 1502 and 1002.

Types 28, 31 and 30 take their placed constructors from the same record: A's
word (`20450`), `25680`'s word and the selected `06070` words, after which the
`104B0` wrapper builds the body matrix (Type30 and Type33 lacked that step in
the port, placed bodies included). World16's Type28 row first births 120 s
after the arrival and World38's Type31 row 100 s after it. World38's Type30
row has total cap 1 and retained-child cap 0, so retail never births it; its
newborn was checked in a tampered run with that cap raised to 1. Draws,
ejection and every visit's pose match retail up to the newborn's first
contact with another body (79 visits for Type28, 42 for Type31, 59 for
Type30). A newborn's first visit reads allocator residue in `+B2` (`0x2000`
in the Type28 and Type30 runs, which rounds that visit's air drag to
nothing). The port keeps its zero there and so can end that visit one
velocity unit away from retail.

The reset consumes one shared RNG word and is exactly:

```text
timer = wrapping_i32(base + (wrapping_i32(low16(random) * jitter) >> 16))
```

PE `41C517/41C51E/41C521` uses low-dword `IMUL`, signed `SAR 16`, then `ADD`.
The Level-1 operand `1_000_000` consequently gives a signed high-word offset
around the two-second base, bounded by `-32_768..32_767` microseconds; it is
not a mathematical two-to-three-second interval.

`1C830` uses two retained temporary ejection slots. An already-recorded child
returns; if both slots resolve, it returns without a new launch. A free or
missing slot records the child and `500_000` microseconds, clears child state
`0x8000`, and copies the retained Sub-N anchor. It advances Z by the selected
Hive model's unsigned extent plus 100, then consumes three RNG words in order:
side/X displacement modulo that nonzero extent; signed X launch speed from
the next low 8 bits with yaw 0 or `0x8000`; and positive Z speed from the last
low 8 bits. Y is bilinear signed terrain height plus 400, vertical velocity is
850 raw units, and pitch/roll are zero. These are signed position/velocity
words, not world floats. Ejection's draws precede the record-delay reset draw.

The callback's final `1CA90` runs after the creature and contact walks, in
both callback modes. It subtracts the same delta from active ejection timers;
at equality or overshoot it restores bit `0x8000` if the child still resolves
and clears the slot. A missing child also clears the slot. Thus a newly
launched child's half-second timer already ages on its birth visit.

The health-before-birth order limits the conclusion about failed-world
invulnerability. For a still-locked Hive's first failure, an ordinary 20-ms
next callback keeps state1 and attempts the row's initially-zero timer; its
objective child can then keep the health gate locked. As a local arithmetic
control, a single delta of at least five seconds can instead cross directly
from `-3_000_000` to `2_000_000`, select state2, and suppress births before
the row is visited. Three total births and their later deaths also do not
establish a permanent lock. Killing the Hive after failure cannot save that
world: `567B0` requires session `+0x28F == 0` before its completion timestamp
and `2EE70` campaign-bit write.

The [record owner](../../crates/v2k-game/src/hive_birth.rs) and
[manager host](../../crates/v2k-game/src/entity/hive_birth_host.rs) now retain
this source order for native Type15 children. The
[native append](../../crates/v2k-game/src/entity/hive_child.rs) admits the
canonical Type15 metadata before body/process-counter/RNG mutation, constructs
the actual parent-position zero-instance body, and publishes the complete
class7 Search task graph through the
[flyer birth phase](../../crates/v2k-game/src/intro2_flyers_live/birth.rs).
The receipt binds allocation generation/id, with no synthetic authored index
or captured Sub-D seed. Native first Sub-D query retains the existing named
`NativeFirstQueryReset` policy, and fresh callback-mass `+0xB2` is explicitly
initialized to zero because retail leaves that heap word unwritten. These
replaceable native-birth policies preserve later writers but do not establish
retail allocator residue or count as capture acceptance. `10090`'s common
type-vtable `4C8A30+30` is null for
Type15; `438080`'s special type67/46/51 patches do not change it. Primary,
infected and cured hits reuse the complete current-style flyer owner, including
source46's actual selector4 notification after lethal objective damage.

Successful birth writes `+0x60`, FIFO/count and ejection before the delay draw;
`1CA90` ages the new launch in the same visit. The scheduler reads the live
successor after the callback, so a newly appended tail receives its first task
visit during that pass. Constructor physical basis survives `1C830`'s raw
Euler/velocity writes because that callback does not rebuild it. Unsupported
type/resources reject before a birth attempt. A defensive failure after
constructor entry retains the committed process/RNG prefix and parks the row,
rather than fabricating a native allocation-error return or replaying it.

Corpus-backed controls execute the actual `1CF90` alternate-cleanup prefix
against live Section10, then isolate the reached row/task lane. They cover
ordinary versus failed selection, native same-pass birth, three total children
with varied preceding RNG and 20-ms/large callback deltas, state2 and five-second
unlock suppression, half-second pair-bit restoration, primary hit and quiet
death. The production OpenGL aftermath checks in
[campaign failure](CAMPAIGN_FAILURE.md#level1-failed-world-aftermath) additionally
run both actual Level1 failure triggers through the exact `56960` sweep,
later Hive unlock, projectile death and current-level retry. They do not
establish an accepted Level1 casualty recording. Other creature constructors,
unowned active-pair/static-route callbacks and native allocation failure remain
explicit feature boundaries. No new capture is needed to establish the static
source/data laws above.

## Marker origin and timer

`FUN_0041BC20` initializes Sub-N `+0x54/+0x56/+0x58` from the entity position
plus authored X/Z attachment offsets; Y remains the entity origin. It searches
the surrounding 3-by-3 cells for static kinds 22 through 26. The first match
sets Sub-N `+0x4C` and snaps only X/Z to that cell's centre. Wreck contact uses
this retained origin, not the entity centre or a guessed model-hole position.
An absent marker does not enable the wreck's suction/contact walk. Sub-N does
not store the marker subtype or destination; normal routes use the actual
static-model contact stamp described below.

The death branch writes marker-backed Sub-N `+0x48` (controller word `0x12`)
to `-6_000_000` after its radial. Each admitted state-zero callback adds its elapsed microseconds before
walking potential contacts, even if no eligible player exists. The signed
dword addition wraps; if the result is strictly greater than `600_000_000`,
one subtraction of `600_000_000` follows. Suction and the abort-only interior request require the result
to be strictly positive. Detailed/coarse mode does not gate this timer or
suction. Disabling the component callback freezes its timer and contact work.

## Player suction and interior contact

`FUN_0041BEB0` walks the live intrusive entity list. A suction candidate needs
entity state bit `0x8000`, capability byte `+0x64` bit 0, a dead/missing hive
allocation, and the positive marker timer. `FUN_00425370` computes signed,
wrapping position-word deltas `dx/dy/dz` from the Sub-N origin and requires
`max(abs(delta)) + ((other_abs_1 + other_abs_2) >> 1) < 8000`.

Let `r2 = dx*dx + dz*dz`. The pull envelope is strictly `r2 < 0x190000`
and `dy < 3000`; there is no symmetric lower-Y envelope. Arithmetic operates
on the entity's raw signed position and velocity words, not world floats.
Define the callback's word delta as:

```text
delta(dt, shift, value) = i16((i64(i32(dt << shift)) * i64(value)) >> 31)
```

The shift occurs in a signed 32-bit value before the signed wide multiply.
The arithmetic right shift preserves retail's negative rounding.

- Inside `r2 < 0x10000`, vertical velocity approaches `-1000` by
  `delta(dt, 11, 1500)`. Velocity below `-999` adds that step; other velocity
  subtracts it. The signed word result is clamped against crossing `-1000`.
- If `r2 > 0x40000`, replace X/Z displacement with signed integer
  `(displacement << 18) / r2`, truncating toward zero and storing each word.
  At or below that threshold retain the original displacement.
- For each horizontal axis, subtract `delta(dt, 12, displacement)` when
  `velocity * displacement < 1`; otherwise subtract
  `delta(dt, 14, displacement)`. Outward motion therefore receives four times
  the braking coefficient used for resting or already inward motion. Do not
  reverse these branches or enforce artificial sign symmetry after rounding.

At `dt=20_000`, `dx=100`, and zero velocity, the result is `vx=-3`; initial
outward `vx=100` becomes `85`, while inward `vx=-100` becomes `-103`.
At `dx=-100`, resting `vx` becomes `4`, reflecting signed Q31 rounding.

The direct interior request additionally requires `r2 < 0x10000` and
`dy < -0x80`, but it is **shared world abort only**. At `41C7DC` the callback calls
`456CB0`; the `TEST`/`JE` at `41C7E1/41C7E3` skips `456D10` when that query is
zero. `456CB9` reads signed byte `session+0x28F`, shared by Main Base and
casualty loss.
The three-axis `< 8000` outer gate and wrapping signed-word Y difference
remain exact for that branch. The earlier interpretation as a normal campaign
exit predicate is withdrawn; normal mode must not manufacture a route from
wreck proximity or assume subtype1.

`56D10` stages the session's retained arrival and raises controller `+0x1F4`.
With abort already active, selector0's `42DE20..42DE43` branch returns the
current world `+0xC4` when that flag is set, before scanning authored records.
The port's distinct `FailedWorldRetry` carries that current world and retained
session XYZ to the existing map/loading owner, with heading4000 and no physical
marker, pair-link or exit-bit mutation. The selector handles it before authored
records only when the abort flag and interior request are both set; an aborted
world without that request still visits normal marker records. Completion time
and the saved-world transaction are both suppressed on failed Hive death.
Retained arrival, checkpoint and same-world reconstruction belong to
[loading](LOADING_TRANSITIONS.md#campaign-exit-routes-runtime-validated-2026-07-22);
matched warp animation/presentation remains a separate acceptance boundary.

Normal routing uses `427E20 -> 004464B0` on the player's real static-model
contact, followed by `42DD10 -> 0042E300 -> 00446440`. This applies to kinds22..26
without a model343 check. Authored Hive dying slot3 varies by world (for
example model585 in OVL16 and1188 in Cistern). Cistern's Hive is beside a
subtype3 marker, whereas its subtype1 marker is elsewhere. Neither Hive death
nor a positive suction timer creates a normal route; the contacted marker's
subtype and terrain state select the authored campaign record.

A live Hive's mouth ([below](#the-mouth-walk)) throws bodies out through the
same `FUN_0041C830` ejection and `FUN_0041CA90` restoration as the births
above; neither replaces the wreck's suction law.

## The mouth walk

The same live-list walk first tests each body against the Hive's mouth, on
every Hive whose Sub-N `+4C` marker gate is set (a Hive born beside a kind
22..26 object, alive or dead): an admitted (`0x8000`) body within the
three-axis `< 8000` bound whose signed word offset from the mouth (Sub-N
`+54`) has `dy < -0x20` and `dx*dx + dz*dz < 0x24000`.

- On a dying Hive, a body without capability bit 0 and without the carried
  bit `0x1000` is swallowed: the controller's own body (`FUN_00443AF0`), other
  than a Type98, is released (`FUN_00448760` sets `+70` to 1 while it is
  nonzero, and the next Player Control visit releases it), and any other body
  is staged for the deferred sweep (`FUN_00410B70`). A staged body leaves
  its owner's custody.
- On a live Hive, a body without capability bit 3 dies (`FUN_00410C10`, which
  does nothing to a remote or already dying body), and then every body in the
  mouth, bit 3 or not, is thrown back out by the births' ejection
  (`FUN_0041C830`): recorded in a free slot for 500 000 us with `0x8000`
  clear (so the walk skips it until `FUN_0041CA90` restores it), set beside
  the mouth on the terrain and launched at 850 upward. With both slots held
  it stays where it is. The craft is such a body (capability 5): it dies
  where it falls in, is thrown out, and the player's death follows 3 s
  later, as for any lethal hit. A possessed body always has bit 3, so it is
  only thrown out.

The retail lab confirmed the dying branch on world 13 (`0x04A30001`, mouth
`(BB80, FF00, 8180)`, its `+4C` set from birth): with the Hive killed
(`FUN_00410C10` at pass 2100) and two bodies moved `0x80` below the mouth at
pass 2301, the next Hive visit (tick 1800) staged the free one and called
`FUN_00448760` for the possessed Type17 (`+70` 53040 -> 1); at tick 1801 its
Player Control visit released it (the MindBall born at it) and the same
tick's walk staged it, now without a controller. A retail-backed test
replays the gate on the port's world 13 Hive.

The lab confirmed the live branch on the same Hive, alive (pass 1900 and
2199, the walk on visits of 60 000 us):

| Body moved `0x80` below the mouth | `FUN_00410C10` | Thrown out to | Velocity |
| --- | --- | --- | --- |
| Type9 (no bit 3), at `+0x40` | yes, one word | `(BB32, 00B0, 8364)`, yaw `0x8000` | `(-237, 850, 173)` |
| Type17 (bit 3), the next body in the walk | no, health kept | `(BAFA, 00AF, 8364)`, yaw `0x8000` | `(-97, 850, 135)` |
| The craft (Type46), alone | yes, two words (burst, death seed) | `(BBFF, 00B0, 8364)`, yaw 0 | `(149, 850, 181)` |

Each X is the mouth's `BB80` less or plus the side word modulo the Hive
model's extent `0x180`, Z is `8180 + 0x180 + 100`, and Y the terrain plus
400. The same visit's `FUN_0041CA90` aged each slot to 440 000; the dying
craft then fell under gravity (Y speed down 30 a tick) and the player's death
(`FUN_00450980`) came 151 ticks after the kill. The craft written there on a
tick without a Hive visit instead touched the Hive's marker (its static
contact) and left the world first. Two retail-backed tests replay both
visits on the port's world 13 from retail's process words and reach the same
positions, speeds, deaths, slots and final word; a port run that starts the
craft in the mouth kills and throws it out on its first frame, and its world
ends 151 ticks later.

The walk is the tail of the Hive's own visit: `FUN_0041BEB0` runs it after
the creature rows and before its final `FUN_0041CA90`, at the Hive's place in
`FUN_00413500`'s live-list walk. Bodies earlier in the list have had their
visit this tick, later ones not; its draws fall at that place in the shared
stream, and the visit's `FUN_0041CA90` ages a new launch with the others (and
restores an expired slot's body only after the walk has skipped it). The port
runs it there too: the Hive's visit in the actor pass lends the scheduler's
owners to the walk, as it does for the death branch. The wreck's pull on the
craft (below) is part of the same per-body walk; it reaches only a body with
capability bit 0, which neither branch above takes (a live Hive's state word
fails the pull's dead-or-null gate), so the port runs it after the in-mouth
steps of the same walk. Until the craft's own visit takes its list slot, the
port's craft has not yet moved this tick when the walk tests it.

## Player and hive update order

`FUN_00413500` walks the intrusive list and calls `FUN_00412DA0` per entity.
That function runs the admitted type/component callback and integrates the
same entity's position before the walk advances. The later `FUN_00411A80`
contact pass does not own that position integration.

The accepted Level-1-to-Level-2 capture listed in the
retail ledger
retains player Type-46 handle `0x04BE0001` at intrusive index 2. Hive Type-67
handle `0x04A30001` begins at index 28 and remains after the player through
death (index 23) and wreck contact (indices 22/21). In that capture's
`world-behavior.jsonl`, baseline line 11 and death line 144355 establish the
identities and ordering. Thus player integration precedes the hive suction
write for this proven scene. Preserve that relative order; do not infer a
global task-before-all-integration ordering from the separate contact pass.
The port's suction now runs in the Hive's visit, so this order holds once
the craft's visit sits at its list slot; until then the craft integrates
after the pull of the same frame.

## Wreck ring presentation

The ring has a separate presentation owner. Its recovered draw program and
renderer submission contract belong here; model-mouth Sub-K animation and
the suction force above do not substitute for that render path.
The pure submission program is
[`hive_wreck_presentation.rs`](../../crates/v2k-game/src/hive_wreck_presentation.rs),
from retail `LAB_0041CB10` (`0x0041CB10..0x0041CE0F`).

`FUN_00438080` special-cases type 67 after successful construction: it copies
the nineteen-dword shared type vtable to `DAT_004DC690`, changes presentation
slot `+0x20` to `LAB_0041CB10`, then installs the copied table on the type.
The ordinary loader's null presentation callback is therefore superseded.
The previous port drew the selected hive mesh but omitted this suffix, so
opening the four `dh1flap` petals could not create the descending rings.

The callback first draws the ordinary body through `FUN_004138F0`. After a
successful return, it requires controller state zero and Sub-N `+0x4C != 0`.
It submits global model **243**, with its own `FUN_00421570` callback: selector
zero returns the global tick, selector one returns the ring's private shrink
word, and other selectors return zero. Body Sub-K words and body terrain shade
adjustments do not carry into these draws. Geometry remains the original
model asset; no particle or type-111 entity is allocated.

Ten sample indices `n = 0..9` are considered in order. Each uses signed
`time_us = SubN[+0x48] + n * 600000`; nonpositive values skip only that sample.
The phase is integer `(time_us / 1000) % 6000`. Consequently the first ring
appears strictly **after 600 ms** of the six-second death delay; nine rings
are admitted at timer zero and all ten at the first positive timer value.
Do not gate presentation on suction being active.

At the Sub-N anchor X/Z, the callback bilinearly samples the four signed
Section-10 height bytes with the two arithmetic-shift interpolation stages,
then adds 200 raw units. This is the ring's base Y; Sub-N anchor Y and the sea
surface are not used. Each ring takes the model-root test (`FUN_00465840`
at `0x41CDD9`, skipping a rejected ring) with the ring's wrapped raw
position and model 243's radius, as the port does. For phase `p` in milliseconds, the height above that
base and the private model output are:

| Phase | Height above base, raw | Model callback output 1 |
|---|---|---|
| `p < 3000` | `3000 - (p / 3)^2 / 1000` | `65535 - max(64, (3000 - p) * 65535 / 3000)` |
| `p >= 3000` | `2000 - (p - 3000) / 2` | `65471` |

All divisions truncate before subsequent operations. Ring rotation applies
`FUN_00457C30` to a Q31 identity: odd samples use `(p*p) >> 8`, even samples
use `(-p*p) >> 8`. The even branch negates **before** the arithmetic shift;
negating the already shifted odd result loses a bit for nonmultiples of 256.
Only the low angle word enters the original sine table. Native consecutive
vectors are local axes, so transpose the Q31 basis once when submitting the
renderer's world-from-model rows; local +X at a quarter turn points along +Z.
Position words wrap before camera-relative unwrapping, and each ring retains ordinary model fog
and near/far clipping. Sampling and drawing consume no RNG and change no
simulation clock.

## Acceptance boundaries

Focused component tests cover controller state, timer admission and strict
bounds, signed suction branches, vertical clamping, toroidal deltas and Sub-K
publication. Corpus-backed tests retain the real Level-13 Sub-N marker and
verify player/render admission and that global model 243 consumes the private
morph word to contract its authored vertices.

The hidden OpenGL check uses normal-tier Level 13, an explicitly cleared
objective flag and the checked lethal transaction to create model 343. It runs
the production component and gameplay draw through nine seconds, inspecting
above and oblique views: rings build up and descend into the mouth, with no new
class-5 emissions. The unchanged above-view fixture is byte-identical to the
pre-ring renderer through 600 ms and first differs at 620 ms; submission counts
are zero at 600 ms, one at 620 ms, nine at six seconds and ten at 6.02 seconds.
The positive suction boundary is also visited. The oblique view must remain
inside the authored entity scan; an outside view omits the body and its suffix.

This controlled check holds the player position fixed to isolate callback
velocity writes and omits the initial death burst. It establishes production
ring visibility and timing, not a matched retail replay or full player physics.
Matched ring appearance and interactive pull remain comparison conditions.
Native OVL13/16/30 tests exercise their actual dying model, retained Sub-N,
player/static-model collision and correct campaign subtype without an invented
interior-route fallback. No new retail capture is needed to establish these
source-backed laws.
