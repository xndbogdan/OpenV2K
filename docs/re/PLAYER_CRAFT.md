# V2000 Player Craft: Modes, Fan, Gun Aim (ground truth)

RE'd 2026-07-02 (multi-agent workflow, adversarially verified). Supersedes the
hover-mode rows of [CONTROLS.md](CONTROLS.md) (see Corrections at the bottom).
VAs are ImageBase 0x400000. "Controller" = the control struct reached via
`g_rng_state+0x27c` (resolver `FUN_00443af0`, game_logic.c:34314).

## 1. Mode state machine (TAB)

There is **no animated physics transition** — TAB is a discrete
**movement-style swap**. The old "+0x198 fan/morph sub-state" note was wrong.

| Field | Meaning |
|---|---|
| `+0x86` | **movement style**: 0=hover, 1=fly (body 0/2); 4=hover, 3=fly (body 3); 2=special/amphibious (body 1). Init 0 (game_logic.c:33724); copied from vehicle-descriptor byte 18 by the 99-dword copy in `FUN_00443560` (:34055-34060); a change raises `+0x20d=1` (:34187) |
| `+0x198` | **vehicle body/config selector 0-3** (discrete; descriptor offset 0x124; setter EXE `0x447c70` also raises `+0x20d`). NOT a morph counter — never incremented |
| `+0x20d` | mode-change request flag |
| `+0x88` | fuel (int 0..200000) |

Sequence on TAB (`FUN_004442B0` → sets `+0x20d=1`, or `+0x70=1` if linked to
another entity):

1. `FUN_00446640` consumes `+0x20d` (game_logic.c:35838-35847) and calls the
   current mode-record's **morph handler** (`record+4`).
2. Morph handlers map body→new style via jump tables:
   **A `0x00447970` (→fly)**: `{body 0→1, 1→2, 2→1, 3→3}`;
   **B `0x004479F0` (→hover)**: `{0→0, 1→2, 2→0, 3→4}`. Player = body 0, so
   **hover style 0 ↔ fly style 1**.
3. Handler calls `FUN_0040c6b0(entity, new_style)` (game_logic.c:3485-3490):
   selects mode record `0x4cd940 + style*0x48`, stores it at **`entity+0xb8`**
   (the per-entity behavior block), calls activation fn `record+0x40 = 0x4464f0`
   which rebuilds the behavior/render node. The swap is instant.
4. Integrator dispatch each frame (`FUN_00446640` :35785-35794) indexes the
   **static .data** table `0x004CD8D0` (`{reader, integrator}` pairs) by the
   mirrored style at `+0x28` of the record the first argument points to:
   styles 0/4 → hover `FUN_00444CF0`; 1/3 → fly `FUN_00445310`; 2 → `0x438050`.
   Reader is `FUN_004445E0` for all styles (bindings identical in both modes).
5. **Fuel empty in fly** → `FUN_00445310` presents positional global sound
   `0x31`, submits notification event `0x0B`, and sets `+0x20d=1`
   (game_logic.c:34986-34994) → auto-morph back to hover next consume. The
   earlier note that treated `0x0B` as the sound selector was wrong.

**The swap ends the visit, not the frame.** `FUN_00446640` takes `+0x20d`
at `0x446A42`, after the reader, the integrator of the style still installed
and the low-hull plume: it runs the style's hook and returns the static error
record `0x4C20C8` (code `0x9C02`) before the Targetter program's step
(`FUN_0044CF70`), the only later step a type-46 craft has. The task runner
`FUN_00401120` frees a `0x9C02` result and returns 0, so `FUN_00412DA0`
integrates the craft's position and the walk, the static programs, the eye,
the particles and the contacts all run. The retail lab logged the visit's
`0x4C20C8` beside a zero from `FUN_00412DA0`, `FUN_0044FFA0` and the frame
pump on the same pass. The port raises the same request for TAB and takes it
at the end of the craft's visit.

**A load from the frontend swaps on the first visit.** The world start
(`FUN_00451AF0`) builds the body in the controller's style (`FUN_004438A0`
reads `+0x86` and clears `+0x20d`) and then copies the saved profile in
(`FUN_00443560`), which raises `+0x20d` when the style changed. The frontend's
return (`FUN_0044FEB0`) had reset the controller to Hover, so a VTOL save
plays its first visit as Hover and swaps at its end: in the lab the body's
style record was `0x4CD940` on visit 1 and `0x4CD988` from visit 2. A campaign
warp keeps the controller's style, and Replay this World (`FUN_004561A0`)
copies its snapshot into the controller before the reload, so neither raises
the flag. Loading a VTOL save and pressing TAB twice, the port's position,
angles and velocity equal retail's on each of 200 ticks; a second VTOL save
equals retail on each too, once retail's heap starts zeroed. Left as the
process found it, the fresh body's `+0xB2` held 16000 on the first visit after
loading two of three saves (0 from the second visit), and that mass makes the
wind drag (`FUN_0044EC60`) round to nothing, so that one tick falls 29 units
where a zeroed body, and the port, falls 28.

`FUN_00443560` compares the saved style byte with the controller's, so any
byte but the built style's raises the flag, and the swap goes by the built
style, not by the byte: saves with style 2, 3 and 4 on body 0 ran event for
event as the style-1 save over 271 ticks in the lab. The port keeps the saved
byte until that first visit takes the request, and refuses a byte above 1
only with a body selector other than 0 or 2, whose styles it does not own.

**Empty-fuel Hover→VTOL is an immediate callback round trip, not a separate
input gate.** User observation correctly established that pressing TAB with an
empty fuel bar leaves the craft in skimmer. Disassembly now closes the
mechanism: `FUN_004442B0` unconditionally raises `+0x20d`; `0x00447970` commits
style 1; then the first `FUN_00445310` callback sees `+0x88 < 1`, plays
positional global sound `0x31`, submits deduplicated resource event `0x0B`, and
raises `+0x20d` for the return to Hover. `0x004CAD80[0x0B]` selects global
Section-2 string `0xEC`, authored as
`You cannot fly without any fuel`. Normal keyboard processing supplies one
callback request per TAB down edge. The port runs the same round trip: the
swap ends the TAB visit, the next visit flies one empty-tank tick, gives the
sound and the once-per-level notification and swaps back, and the visit after
is Hover again (lab: visits 52, 53 and 54 after a TAB; visits 1, 2 and 3
after loading a VTOL save with an empty tank). This path
is distinct from the throttled direct low-fuel string `0xE0`; direct string
`0xDE` belongs to a generic lethal-entity branch and is not a fuel message.

**Initial/refill lifecycle correction (user-verified 2026-07-16).** A new
player starts with controller fuel `+0x88 = 0`, so VTOL is unavailable until a
fuel powerup has been collected. Type `0x33` adds its authored raw value while
fuel is below 190001 and caps the tank at 200000. The Rust controller now starts
empty and exposes this exact acceptance/add/cap operation as a named pickup
stub; world contact/removal and refill are connected, as are the direct
positional pickup (`5`) and empty-VTOL (`0x31`) sounds. Accepted fuel pickups
now reproduce direct `(0xCD,0x114)` (`Extra Fuel`) plus deduplicated event
`0x0C` (`Try changing to flight mode now`); full tanks reproduce direct `0xDC`
without sound or removal. The strict 70-tick non-positional low-fuel warning is
wired with both global sound `0x31` and its replaceable direct text `0xE0`.
Fuel reaching zero during a powered callback does not switch immediately: the
following empty-fuel VTOL callback raises the return request, after which Hover
is selected, and each further VTOL attempt lasts one visit until another refill.

**Runtime topology confirmation (2026-07-16).** The keyed
`skimmer-heli-mode-gear` trace captured both TAB transitions. Style 0→1 changed
the behavior pointer `0x004CD940→0x004CD988`, component state `+0x28` 0→1, and
effective environment flags `0x10018→0x8` in the same 50 Hz sample; the reverse
transition was equally immediate. Across all 2,750 samples the player remained
entity type 46, active slot 0, root model 41 (`player4`), with the same four
model slots `[41,67,41,67]` and no child entity. Matching skimmer and fly entity
snapshots also contained the same 39-handle topology. Mode-specific hull and
landing-gear presentation therefore belongs to `player4`'s conditional
Section-8 hierarchy, not a model-slot swap or a separately spawned entity.

Slot 2 is the infected craft, slot 3 its wreck. A warp releases the old body,
and `FUN_004438A0` constructs the player at the controller snapshot's arrival,
so `104B0` selects slot 2 when that cell's terrain type has bit `0x10`, as
world 43's arrival does. Both live slots hold model 41, so the player's pair
walk resolves the infected craft as it does the clean one.

**Mode-joint recovery (2026-07-17).** Type 46's authored Sub-O bytes are exactly
`05 06 07 08`. `FUN_00409A80` resolves these through `FUN_0040A950` into the
zero-initialized per-entity joint array; `FUN_0040D320` is the model callback
that returns the global 50-Hz tick for index 0 and the live u16 joint word for
every nonzero index. The style callbacks then supply the two mode targets:

- `FUN_00444CF0` (style-0 Hover) writes `{1,1}` to Sub-O runtime target words
  `+0x10/+0x14`;
- `FUN_00445310` (style-1 VTOL) writes `{0,0}`;
- their shared tail `FUN_00444F60` calls `FUN_00420A50`, which advances callback
  words 5 and 6 independently as
  `current += ((target*0xFFFF-current)*(dt_us<<12)) >> 31`, with the final
  halfword add wrapping exactly like retail.

At the normal 20-ms step, deployment begins `0, 2499, 4903, ...` and stalls at
`65509` (`0xFFE5`) because the positive signed shift truncates before 0xFFFF.
Retraction begins `65509, 63010, 60606, ...` and reaches exact zero. The retained
words are not reset on TAB. Real `0X3XX.OVL` materialization proves the split:
word 5 deploys the hull's side/gear panels (68 vertices / 104 body triangles at
zero; 80 / 120 when deployed) and moves the two sidepods from raw
`[+100,-20,-100]` / `[-100,-20,-100]` to approximately
`[+138,-48,-100]` / `[-140,-48,-100]`; word 6 rotates the authored fan,
shutter, and pod mount bases from their VTOL pose to the Hover pose, including
the `pl4enginesurround` quarter-turn. The renderer must therefore pass both
words into the entire linked hierarchy and must not add a second game-side fan
rotation.

Callback word 4 is independent of vehicle mode. At zero, PLAYER4 instances two
global-51 `pl4gatgun` children; setting it to one selects global-49
`pl4cannon`. The former provisional port table changed word 4 on TAB and thus
silently changed the equipped guns as well as reversing the gear endpoint.

The callback-zero clock drives the equipped plasma guns' travelling colour
glows. Phase, colour variants and presentation ownership are in
[PLASMA_WEAPON_PRESENTATION.md](PLASMA_WEAPON_PRESENTATION.md).

**Shared fan drive and audio recovery (2026-07-18).** Both vehicle callbacks
reach `FUN_00420A50`, which passes the signed controller throttle at `+0x288`
unchanged to `FUN_00420920`. The latter tests only zero versus nonzero. Space
and right Shift therefore produce identical fan behavior, while pressing both
cancels the controller channel to zero and follows the idle/release path. The
same zero-initialized 0x4C-byte Sub-O state drives fan rotation and sound:
runtime dword `+0x20` is the RPM/rate state and `+0x24` is the gain envelope.
At the normal 20-ms tick, powered RPM rises by `5000` to an excess cap of
`0x8000` (about 140 ms); release falls by `2500` per tick (about 280 ms). Gain
jumps to `0x10000` under power, then falls by `2500` per tick above `0x4000`
and by `312` below it until the `0x2000` idle floor (about 880 ms total).

Retail continuously updates two positional looping voices rather than
retriggering one-shots. Global 47 (`sound_047.wav`, direct PCM) uses rate
`state20*3/2`, hence 1.5x idle through 2.25x powered. Its creation call receives
the full envelope; steady updates use `envelope/6`. Global 31
(`sound_031.wav`) stays at 0.5x and uses gain `envelope/2 + 0x2000` for both
creation and updates. `sound_038.wav` is unrelated. The DirectSound path
changes frequency, volume, and pan only; there is no recovered EQ/filter—the
perceived filtering is the two-layer pitch/gain blend. The visual fan joint
uses the prior-tick RPM excess plus `0x6000`, so animation and audio must share
one retained fan-drive state.

The successful 200-Hz acceptance capture
`runtime_re/captures/local/20260718-045345-fan-audio-envelope.jsonl` independently
confirmed one unbroken looping/non-auto-GC voice for each PCM after startup.
Global 47 remained at 1.5x idle and 2.25x powered; global 31 remained exactly
0.5x. Space and right Shift reached the same powered plateaus, while both keys
produced a zero controller throttle and the complete release envelope. At the
observed 8-ms retail delta, attack reached maximum RPM in about 130–135 ms,
release reached idle pitch in about 265–270 ms, and the gain tail reached its
idle floor in about 875 ms (each boundary is quantized to one sampled frame).
Both live voices shared positional attenuation and pan. The port now replays
this delta-scaled integer state and mutates generational physical voices without
resetting their playback cursors while audible. Static `FUN_0044C970` evidence
also preserves retail's separate culling rule: outside the positional radius
the logical records survive but their physical buffers stop; re-entry restarts
the samples with the current steady-state gains.

## 2. Input channels (reader `FUN_004445E0`, motion vector `S+0x280`)

Reader decompiled fresh via `tools/ghidra_decompile_gunpitch.py` (function is
absent from the committed bulk decompile).

| Channel | Written by | Notes |
|---|---|---|
| `+0` turn | LEFT(−)/RIGHT(+), joystick X, mouse X (`+200` per Sensitivity-scaled mickey, [CONTROLS](CONTROLS.md#mouse-joystick-and-pointer)) | default Joystick **Relative** mode writes the duty-cycle-scaled keys and the joystick term directly; `FUN_00444B90` is only the Joystick Absolute-mode target-bearing helper. Mouse X is added in both modes |
| `+2` pitch | UP(+)/DOWN(−) authored amplitude **0xD80**, passed through the default Relative sensitivity/duty quantizer; S(+)/X(−) scale **0x900**, clamp ±0x900; S/X suppress only SPACE's separate powered coupling; joystick Y (forward +); mouse Y (`-200` per Sensitivity-scaled mickey towards the player) | one shared channel — in Hover positive depresses the gun; in VTOL it pitches nose-down. At default sensitivity 10 and 20 ms, a held arrow is ±2303 (`0x08FF`), confirmed live on 2026-07-16 |
| `+4` vertical | console pads only, ±0xA00 | no PC device binds it |
| `+8` throttle | SPACE / left mouse / joystick button 2 (+), RSHIFT(−), clamp 0x10000 | the three positive sources share both SPACE descriptors |
| `+C` fire | Enter / right mouse / joystick button 1 | foreground retail capture; all feed one held trigger |

[CONTROLS.md](CONTROLS.md#mouse-joystick-and-pointer) records the mouse and
joystick bindings, the reader's order and the Absolute-mode arithmetic.

The powered pitch coupling lives in the fly integrator: it is gated on the
dedicated positive-thrust binding, no manual S/X this frame, and the
auto-stabilize option `S+0x20C > 1`; cap 0x600, gain body-pitch/6. The two July
16 acceleration traces recorded self-righting value 10, while the accepted
July 30 submerged-launch traces recorded value 9 and the executable's pristine
frontend default is 1. These settings are not interchangeable calibration
evidence: at the captured 8 ms/default-sensitivity cadence, sustained Up+Space
settles at pitch 10469 in mode 10 but 9995 in mode 9 (about 2.6 degrees
shallower). Mode 1 is a different regime again: the `> 1` gate suppresses
SPACE's opposing-sixth term, so sustained Up+Space can pass pitch `0x4000`,
turn body-up Y negative, and project powered lift downward. Terrain impact and
death after that inversion are therefore compatible with retail C, not
evidence for a missing global pitch clamp. A 2026-08-09 retail replay with Self
Righting 0 reproduced the reported sustained Up+Space inversion and ground
crash, closing the apparent regression as a settings-root mismatch. Always
match the retail and port Self Righting values before diagnosing vertical-lift
feel. The former port `config.json` settings-root mismatch remains the
cause of that observation. Current [settings persistence](SAVE_AND_SETTINGS.md#port-storage-and-migration)
imports those preferences and separates the native DWORDs from modern display
options; always compare the effective Self Righting value. The demo provides
an independent control: its input reader, `DEMO_0041A650` recurrence,
`DEMO_00444D00` player caller, `DEMO_0041AFE0` lift/ceiling path, pristine mode-1
default, terrain response, and collision-damage chain are instruction-matched
to their retail counterparts apart from relocated addresses and controller
layout. It supplies no alternate clamp or impact protection.

## 3. What each integrator does with the channels

Angles are 16-bit, full circle = 0x10000.

### HOVER `FUN_00444CF0` (skimmer)

- **pitch channel → GUN BARREL joint only** (`gunpitch_decomp.c:481-489`):
  `*barrel -= channel/2`, clamp **[−0x800, +0x3000]** (−11.25°..+67.5°).
  The step is applied once per callback and is not scaled by the frame delta
  (`0x00444D73`: truncating division, signed word addition, then the clamp),
  so a mouse aims by the same angle at any frame rate. The port used to scale
  it by the 50 Hz tick and now matches retail.
  UP/S are positive channel inputs and therefore **depress** the gun; DOWN/X
  are negative and **elevate** it. `FUN_00424650` reduces to
  `projectile_y = sin(barrel)` at level attitude, so this is projectile aim as
  well as joint animation. The key labels are counterintuitive but conclusive
  from binding records `0x4C2CC8/0x4C2CF0`, slot map `0x4CDBD8/0x4CDBE0`, and
  reader instructions `0x4446AC..0x444760`.
  The barrel pointer `weapon_state+8` is initialised (game_logic.c:2848-2853)
  via `FUN_0040A950` (:3335-3344) to an entry of the entity's **sub-model joint
  array** `*(*(model_state+0x4c)+8) + (idx−1)*2` — a genuinely separate
  variable from body pitch `+0xA4`. The body does **not** pitch and does
  **not** translate from this channel in hover.
- **throttle channel → forward propulsion** (`FUN_0041e9e0`, motion slot +8)
  — SPACE is what propels the skimmer. Altitude is held by the hover-height
  controller `FUN_0041F1C0` (slot 0x10; reads pos/height + terrain lookups —
  it is the altitude PD, **not** a forward-thrust source).
- Spin node: hover writes `[[ctrl+8]+4] = motion[0]*0x34 / physics[0x14]`
  (EXE 0x444d18-3c) — **turn-channel-proportional** node rotation (steering
  vane/prop yaw). Fly writes the identical +8 node (game_logic.c:34968-34970).

#### Hover steering and planar drive (resolved 2026-07-13)

The static defaults are Joystick mode **Relative** (`settings+0x08=1`),
Absolute Mode **Half** (`+0x28=0`), sensitivity 10 (`+0x2C`). A fully held
left/right or up/down binding writes
`floor(floor(sensitivity*dt_us/15)*0xD80/dt_us)`: 2303 (`0x08FF`) at
20,000 us and the default sensitivity 10. The 2026-07-16 keyed capture measured
stable pitch values of exactly +2303/-2303; the port previously bypassed this
quantizer for arrows and therefore aimed/tilted about 50% too quickly.
Type 46's Sub-D divisor is 28, giving the exact wrapping yaw path:

```text
turn_rate = trunc_zero(motion.turn * 52 / 28)
yaw_step  = i16((turn_rate * (dt_us >> 2)) >> 15)
heading   = wrapping_i16(heading - yaw_step)
```

At 20 ms, RIGHT changes heading by -652 and LEFT by +653 raw angle units. The
one-unit asymmetry is the x86 arithmetic right shift. `FUN_00444B90` instead
builds a target bearing from two analogue axes and is not entered by the
default Relative keyboard path. The port implements it for the Joystick
Absolute setting, where it also takes the arrow keys.

**Renderer-basis correction (2026-07-14):** `FUN_00413F70` stores contiguous
lateral/up/forward vectors. Transposing that legacy layout into the port's
row-major `world = M·local` convention gives `Ry(PI/2-heading)`, not the old
camera-era `Ry(heading+PI)` compensation. Thus the captured first-world heading
`0x4000` is identity/forward +Z; LEFT's increasing heading turns the nose toward
world/screen −X and RIGHT's decreasing heading toward +X. Draw, hover force,
primary muzzle, cargo placement, and model collision now share this one basis.

Type 46's identical A/B/D payloads in all four `?X3XX.OVL` variants are
Sub-A `i16 {1400,-300,3000}`, Sub-B `i32 {0,500}`, and Sub-D
`1C0000000100000000000000`. `FUN_00420450` persists a per-spawn forward target
of `3000..3298` raw. `FUN_0041EB50` removes only velocity projected onto the
body-right basis (9 raw units at 20 ms). While SPACE/RSHIFT is held,
`FUN_0041E9E0` uses only the throttle sign, accelerates toward the signed target
with coefficient 1400, and uses -300 after overspeeding. Releasing throttle
does not call propulsion: the skimmer coasts without a Sub-F or the generic
`FUN_004236D0` drag/cap path.

That absence does not disable common environment physics. The 2026-07-14
`skimmer-start-stop-turn` live trace recovered effective environment flags
`0x10018`; bit 3 makes `FUN_0040E100` call `FUN_0044EC60`. In the captured first
world its runtime wind mode/vector are zero, Section-13 drag strength is 3, and
player self-mass is 100. The no-wind fallback applies, per signed-i16 velocity
axis, `v -= (((dt_us * drag_strength) / (mass << 3)) * v) >> 15)`. At 20 ms the
factor is 75; the observed release sample matches that fixed-point damping.

#### Authored wind and calm water

The first-world zero-wind sample is not a player rule. Both Hover
(`0x10018`) and VTOL (`0x8`) enter the same `44EC60` owner. `44EB40` copies
Section-13 `+9C/+A0/+A4` into signed-word authored/current wind vectors,
`+94` into drag strength, `+98` into the signed height cap, `+90` into mode,
and `+80 != 0` into the sea-side selector. A zero vector forces mode and
height cap to zero. Nonzero mode uses the current vector; mode 2 alone
updates it through `0044EBD0`.

`0044EBD0` adds the active frame delta to wrapping process-global
`0x004D04C8`, then scales each authored signed word by
`retail_sine_q15(phase >> 7) >> 15`. It runs once before world actor
callbacks, never once per actor. `44EB40` does not reset this phase on a
level change. The executable initializes this .data word to `0x12345678`
(retail PE file offset `0xCECC8`, bytes `78 56 34 12`); starting at zero
would shift every mode-2 world relative to retail. The port retains it beside the process RNG in `WorldFx`,
preserves it through effect teardown and transactional forks, and installs
the current vector in the manager before player/actor updates. Mode 0/1,
pause, and menu frames do not advance the gust phase; wind consumes no RNG.

For nonzero wind, `44EC60` compares `(static_sea_y < entity_y)` with `+80`.
On the other side it retains the ordinary subtraction drag. On the selected
side it probes bilinear terrain half and one wind-vector upstream, subtracts
the higher probe from entity Y, and caps that clearance at `+98`. A negative
clearance returns before all wind/drag writes. Otherwise each relative-wind
word is `(vector * (clearance * 32) >> 15) - velocity`, narrowed with retail
wrapping arithmetic. Its projections through the freshly rebuilt F70
lateral/forward basis add signed roll/pitch deltas with coefficients
`-0x4000`/`0x1000`; linear velocity receives the factor-scaled relative wind.
The angle words change without a second basis rebuild in that frame. The
player returns those words to `PlayerCraft`, retaining the original F70
basis through solid/static/actor collision, camera, vector effects, weapon
submission, and rendering. The following mode callback's force packet also
reads that retained prior matrix; it must not reconstruct it from EC60's
newer Euler words. The next F70 boundary publishes those words normally.
The weapon launch is the exception: `FUN_00424650` builds its own matrix
from the Euler words (see [free-fire direction](#free-fire-direction)).

Normal-tier authored controls include steady wind in worlds 22
`[1000,0,0]`, 32 `[-300,0,-300]`, 45 `[0,0,32000]`, and 46
`[1000,1000,1000]`; worlds 33 `[0,0,20000]` and 47 `[2000,0,0]` use
mode 2. Native-player regressions exercise both styles against these actual
descriptors, with controlled terrain to separate wind from terrain forces,
plus the 33→46→47 retained-phase sequence.

Section-13 `+84` is the distinct wave-animation gate, not the presence of a
rendered sea plane or Sub-C's water-target flag. `41F470` (Hover lift),
`45920` (VTOL/terrain-attitude probes), and `129B0` (whole-body contact)
retain the static sea when the gate is zero; ride/attitude probes still take
the greater of terrain and sea. Cistern/world 30 authors `+84=0` and raw
sea Y 3768. The player therefore has static-water lift and classification
there, while retaining the independent Sub-C cargo and buoyancy policies.
The canonical Cistern regression verifies both movement styles are
independent of the wave clock and that entry occurs at the static sea.

The 2026-07-16 `skimmer-controls-keyed` capture closes the remaining apparent
forward/reverse friction mystery. Held SPACE accelerated by +26 raw velocity
units per 20 ms tick while held RSHIFT accelerated by -27. The common signed
right-shift drag also removes one extra raw unit on one sign at particular
velocities (for example -1923→-1918 exactly matches the formula above). Turning
preserved most planar momentum, so the visible sliding and slightly icier
reverse coast are authentic consequences of retail fixed-point arithmetic,
not evidence for a missing second friction coefficient. The port keeps that
signed asymmetry deliberately.

The live order is heading → lift → lateral correction → propulsion, all using
the previous frame's Q31 body basis; `FUN_00413F70` rebuilds the basis only
after the behavior callback. Common gravity and the bit-gated environment
wind/drag callback follow, then `FUN_00412DA0` integrates signed 8.8 position words with
`pos += ((dt_us >> 5) * velocity) >> 15`, wrapping as `i16`.
`FUN_0044FE20` caps the behavior delta at 125,000 us before these operations.
This is the specialized player `FUN_00444CF0` path: direct disassembly calls
Sub-C at `0x444DE0`, Sub-B at `0x444EF1`, and Sub-A at `0x444F30`. Generic
entity callbacks do call A before B, but they are not the player's Hover path.
Between C and B, while the craft is active, it calls the surface emitter
`FUN_00440E80` (`0x444EAE`) with the body's position, velocity and basis as
Sub-C left them: on the pass the lift stops a fall, the class-19 probe is
born with the fall already cancelled. Fly (`FUN_00445310`) calls it
(`0x4455F2`) before its lift (`FUN_004185C0`, `FUN_0041A690`).

#### Submerged VTOL-to-Hover launch ordering (resolved 2026-07-30)

The matched guided captures
`20260730-182504-submerged-mode-launch-up.jsonl` and
`20260730-182610-submerged-mode-launch-down.jsonl` close the apparent
underwater "launch impulse." There is no transition-only force. TAB changes
the live behavior pointer from VTOL `0x004CD988` to Hover `0x004CD940` and
effective environment flags from `0x00000008` to `0x00010018`, while retaining
the entity pose and the same component root/table. The first Hover C/B/A force
pass therefore consumes the extreme VTOL body basis once and produces the
launch in the corresponding direction.

The following common owner phase runs `FUN_0040E640` /
`FUN_0041EC70` through the freshly rebuilt current basis. Its effective
`0x10000` bit clamps pitch and roll to +/-`0x1800`: the UP capture records
pitch `19220 -> 6144` (roll `0 -> -16`), while DOWN records
`-17166 -> -6144` (roll `0 -> 33`) on the next 8-ms update. Later values track
the sampled wave/terrain gradient rather than easing geometrically toward zero.
The port therefore keeps TAB as a pure style swap, applies the first Hover
force through the retained basis, then shares the exact common
terrain-attitude planner before the next force frame. VTOL remains unrestricted
by this Hover-only effective flag.

The port implements the fully-held Relative keyboard path for turn and pitch,
including live sensitivity, the mouse and joystick terms, the Joystick
Absolute-mode mapping, and the exact local `Random_Next` recurrence.
Event-timestamped partial-frame key duty cycles remain a bounded input
fidelity gap.

Player SubA allocation now consumes `20450` from the same process RNG as actor
construction, after the player's SubD allocation and before33BD0 terrain gate
helpers and Section13 actors. Native save and campaign loads follow this order;
world teardown does not reseed the stream. The retained SubA target is passed
to PlayerCraft without a second draw. The portable compatibility load explicitly
constructs its player component after its separate preview reconstruction;
it is not a native constructor-order claim.

Native force, collision and presentation consumers retain the exact F70 Q31
basis. EC60 changes Euler words after that rebuild; it does not rebuild again.
The updated words feed the next frame while the current frame retains the
matrix. Authored calm-water surface selection and the integer wave helper now
share this policy rather than depending on the renderer's water toggle.

#### Hover lift, waves, cargo mass, and common buoyancy (resolved 2026-07-16)

The persistent player is type 46, cumulative Section-12 entry 44. Its exact
Sub-C controller bytes are
`96 00 7D 00 00 00 90 00 64 00 C8 00 01 01 00 00`: base clearance 150,
lift range 125, strength `0x00900000`, near-boost range 100, damping range
200, wave flag 1, body-offset flag 1. All distance values are signed-8.8 raw
units (divide by 256 for port world units).

`FUN_0041F1C0` computes the gap above its sampled surface after subtracting
the base clearance. Below the lift range it adds a range-scaled, near-surface
boosted impulse (capped at 200) along the craft's body-up axis. Within the
damping range it removes velocity directed into the surface, but preserves
upward velocity. On the wave path, only penetration of the underlying static
terrain is position-corrected. The hull therefore lags moving water and can
glide visibly above a falling crest; a live gap such as 228 is not a constant.

`FUN_004185C0` sums attached entities' `u16 +0xB0` mass. Sub-C samples waves
only while attached mass is at most 99; above that it targets terrain/seabed.
Type 68 `weight` has mass 200. Common environment callback `FUN_0040E100`
also changes underwater buoyancy at total mass 151: player mass 100 receives
depth-proportional lift, while player plus weight mass 300 sinks. This proves
both halves of the weight mechanic independently of visual inference.

The common branch is now ported after both player movement styles. Hover first
runs its type-specific C/B/A controller; VTOL first runs the recovered
specialized lift callback and the normal type-46 attitude callback. Both then enter `FUN_0040E100`, followed by
bit-gated `FUN_0044EC60` drag and `FUN_00412DA0` signed-word integration.
Environment flag value 4 disables both gravity and the underwater branch.
Otherwise it first applies `vy -= (dt_us * 0x300000) >> 31`. Its surface is not
the animated wave or the bilinear hover probe: it reads the signed
terrain-height byte at the entity's integer X/Z cell, multiplies it by 32, and
takes the greater of that and the static Section-10 sea word. Sub-C byte 12
must be nonzero and the strict signed depth `entity_y - surface_y` must be below
`-100` raw units.

Total mass is the wrapping `u32` sum of the entity's `u16 +0xB0` mass and its
Sub-J attachments, then compared as signed. For total mass below 151 and
post-gravity `vy < 0x600`, depth lift is
`vy -= ((dt_us << 13) * (4 * depth)) >> 31`; the negative depth therefore
produces upward force proportional to immersion. Mass 151 or greater receives
only `vy += ((dt_us << 13) * 300) >> 31`. At 20 ms that restores 22 raw units
after gravity removed 29, so a stationary weighted craft still accelerates
downward. Both regimes then damp every signed velocity word with
`v -= ((dt_us << 10) * v) >> 31`; the arithmetic right shift intentionally
rounds negative components differently. VTOL no longer duplicates this with
the port's old float gravity, 0.97 planar friction, vertical damping/speed cap,
or float position integration. Its authored Sub-G manual lift, height assist,
fuel burn, attenuation, and previous-basis projection are now ported as a
separate fixed-point phase. The normal player's pitch, yaw, and bank recurrence
is exact; the alternate terrain-target attitude branch remains provisional.
The temporary post-integration terrain/wave floor has been removed because
retail force response deliberately permits brief water
penetration after a high drop.

#### Beam attachment and weight interaction (resolved 2026-07-13)

The beam controls are plain **C** (collect) and **D** (drop) while LShift is
up. Raw binding records put C/D in `FUN_00471DE0`'s required-down bytes and
LShift in its required-up bytes; the former `C+LShift` interpretation had the
polarity backwards. The callbacks operate on the player's signed byte `+0x20E`:
an idle C edge stores +80 and an idle D edge stores -80, repeating the same
direction does not refresh the timer, and the opposite direction cancels it.
`FUN_00446640` consumes whole milliseconds (`dt_us / 1000`) and dispatches only
when a step strictly crosses the remaining magnitude (`0x4466EE`/`0x446720`:
`cmp remaining, step; jle` keeps counting down). Exact equality subtracts to
zero without firing. This is retail's high-frame-rate C/D failure: its frame
pump (`FUN_00494070`) runs whole-millisecond frames of at least 8 ms, so a fast
machine runs exactly 8-ms frames, `80,72,...,8,0` lands on zero and every beam
command is lost. Slower, irregular cadences ordinarily cross the endpoint.

The port keeps the 80-ms signed timer and the whole-ms countdown. The port fix
`beam_commands` ([launcher Options](../../LAUNCHER.md#options-and-command-line-operation),
`--beam-commands`) is on by default and also fires when a step lands exactly on
zero; turning it off restores retail's strict crossing.

Collection first requires carrier capability bit 1. The player's Section-12
`id_field` at `+0x08` is 5, and its Sub-J payload authors five attachment slots.
That count is the maximum, not the fresh-game capacity. `FUN_00443560` copies
the profile block into controller `+0x74`; controller byte `+0x199` therefore
comes from executable data byte `0x004D0C55`, whose initial value is exactly 1.
`FUN_00418620` exposes `min(Sub-J maximum, +0x199)` slots, and the type-`0x3A`
"Larger Cargo Capacity" pickup in `FUN_00445A90` can raise `+0x199` later.
`FUN_00446C80` accepts candidates whose corresponding `id_field` bit `0x1000`
was copied to runtime `+0x64`, excluding already attached entities. Type 68 has
`id_field=0x1040`. It compares independently quantized, wrapping signed-8.8
deltas with strict limits `|dx|,|dz| < 0x400` and `|dy| < 0x800`, then chooses
the smallest `dx²+dz²` in entity-list order. Distance zero doubles as the
"nothing selected" sentinel, so a later eligible candidate may replace an
exact-overlap candidate. A successful attach enters the ordered Sub-J list,
hides the entity from independent world presentation/collision, and contributes
its live unsigned `+0xB0` mass to `FUN_004185C0`'s wrapping 32-bit sum. Drop is
LIFO.

The distance envelope belongs only to collection. `FUN_00446D30` passes the
player's Sub-J to `FUN_00418500`, which pops its last row and invokes the
`FUN_00443D30` callback installed by `FUN_00443B50`. None of those drop-path
consumers checks the collection distances. The former observation-based drop
gate was incorrect and is removed. [NoCD03](ACTOR_RUNTIME.md#nocd03-deep-water-cargo)
confirms a successful seabed drop and underwater Materialiser attachment;
its vertical delta is only 1221 raw units, so the absence of the `0x800` drop
limit follows from the complete static callback chain, not that sample alone.

The port implements that data-driven collection, timing, capacity,
visibility/collision exclusion, mass sum, LIFO removal, and the wave-to-seabed
hover switch. Its current partial drop presentation follows
`FUN_00443D30`'s target and timing. The
landing point starts at `carrier - body_up_xz*200`; when the carrier is less
than 400 raw units above that terrain sample, it additionally subtracts
`body_forward_xz*400`. Every multiply uses the signed Q31 basis, horizontal
word arithmetic wraps, and Y comes from the retail signed-byte integer
bilinear terrain sampler. Retail spawns a real type-93 entity there with
identity orientation. If the subsequent release callback returns zero,
`FUN_00408F00` copies the cargo's selected model into proxy slots 0/2, attaches
and hides the real cargo, then raises the proxy by exactly one signed-8.8 Y
unit. Positional global sound 8 then plays at the unraised target. A nonzero
callback return exits before both attachment and sound.
The corresponding `FUN_00416700`/`FUN_00416750` relation-membership bit
`0x1000` is now projected at collection, campaign restore, proxy transfer, and
stable release. This keeps carried cargo on Main Base abort's callback-free
route without treating the host backlink as a universal source of retail
state. Ordinary fresh Level-1 Type-9 cargo also owns the actual carrying-style
attach, None task, and both release/reselection callbacks described in
[Actor Runtime](ACTOR_RUNTIME.md#ordinary-type-9-cargo-callbacks). The player
cargo phase runs those synchronously before actor ticking; settling updates
the peasant's retained movement anchor, and the selected live owner continues
without adopting a forged fresh-birth receipt.
Static retail/demo comparison also proves that the borrowed model comes from
the cargo's live `0x2000/0x4000` selector bits. Rust now uses that selector and
refuses an unresolved slot without popping cargo or allocating a proxy, rather
than trusting the stale `model_index` compatibility view.

The player Type68 release is statically closed and uses its shared native
class0 owner. DC50 passes the behavior context as the second callback argument;
the packaged parent is the third. D1C0 reads context[0], terrain-aligns the
weight and reselects through the TypeDefault list, consuming one living
singleton RNG word and replacing Primary. The null attach hook preserves that
timer. Normal Type93 settlement copies release XYZ to both current+96 and
anchor+90 before the second release/reselection. The exact stack proof and
task-custody boundaries are in [Class0 Runtime](CLASS0_RUNTIME.md#type68-attach-and-release).

Type 93 is the Section-12 Materialiser behavior (L3 local 91/global 93,
material index 30). Its component stores the pre-raise position and a 32-bit
movement counter. `FUN_004091B0` runs after entity age is incremented but before
the terrain clamp. On a changed position, an even counter increments and emits
particle class `0x33`; it resets age only while the new counter is below 16. An
odd counter increments and zeroes velocity only when age is strictly greater
than 100,000 microseconds. The common tail releases only at age strictly
greater than 500,000 microseconds. Consequently the initial one-unit raise
emits one class-`0x33` particle, the same update clamps the proxy back to the
terrain, and a normal stationary drop hands the cargo back after the later
strict half-second crossing. Release copies the proxy position into both cargo
position histories, restores independent visibility, detaches it, and removes
the proxy in the same simulation pass, so no frame renders both. Class `0x33`
uses seven Section-3 frames `794,795,796,797,796,795,794`, lifetime 31,
animation rate `0x10`, radius 20, and draw scale `0x0800`. Successful collection
uses the same particle and global sound 8 at the cargo position. Type 68 then
emits deduplicated resource event `0x15`; executable table `0x004CAD80` maps
it to global Section-2 string `0xF5`, whose authored text is `This should make
your ship heavier`. A full currently unlocked attachment list follows the
separate failure branch:
positional global sound 2, replaceable direct-text slot `0xDA` (`Your cargo bay
is full`), and once-per-level resource event `0x11` -> global string `0xF1`
(`There is only limited space in your cargo hold`). `FUN_00452CB0` draws the
direct slot first and resource slot second. Both use the yellow Section-4 font
and their authored three-second/30-ms type-on prefixes; layouts 4 and 1 resolve
to percentage triples `(x=25, baseline=78, width=60)` and `(25,87,50)`. Only
the resource slot adds the 200-ms blinking `" _"` cursor. Their type-on sound
shares `0x004F72E8`'s strict three-tick throttle and physical global
Section-11 slot 0 (`*0x004FE64C`; `0x2D` in the routine is a layout
baseline). The port now implements this complete feedback contract without
conflating either HUD resource event with the independent positional sounds.

While the child remains attached, native Type93 also runs `FUN_00418640`:
its one zero-offset Sub-J row copies the clamped proxy position to the live
child and clears velocity. The [NoCD03 writer oracle](ACTOR_RUNTIME.md#nocd03-deep-water-cargo)
proves this occurs after the earlier child callback. Player beam commands run
early, but their tail-appended Materialisers now advance in the existing
post-actor phase, including pose publication and eventual release.

`FUN_004292B0` presents the selected weapon before the orb layers. Selector 1
uses spinning global model 115 (`hudweap`) with sprite 518 as its fallback and
the infinite-ammunition 504/505 status panels. The Level-1 selector-2 record
has no HUD model: it uses sprite 519, finite ammunition, and three leading-zero
decimal digits from sprites 508..517. `FUN_0042A6F0` computes the model depth
from the selected overlay tier's logical 320/640/800/1024 width, not the final
host viewport or the port's Native/Stretched/4:3 output transform. Variant 1
therefore takes the width-640 branch and raw depth 3000 at zero carousel offset;
passing a 1920-pixel host viewport here was the cause of the port's tiny-weapon
regression.

The selected resource is one entry in a compact occupied-descriptor carousel.
When its compact index changes, `FUN_004292B0` seeds `0x004DB1BC` from level-3
point 13's signed vertical spacing, with explicit one-step shortcuts for
last-to-zero and zero-to-last wraparound. Each accepted HUD draw then moves that
offset toward zero by `1 + abs(offset)/4`. While it is nonzero, retail submits
the adjacent entry first at `offset +/- spacing`, then the selected entry at
`offset`. The corresponding fourth arguments to `FUN_0042A570` are
`min(abs(offset)*3,100)` and its complement; nonzero values resize a fallback
sprite around its center, while zero is the full-size bypass. The Section-8
model branch ignores this size argument. The port now preserves that asymmetry
and the neighbor-before-selected ordering.

`FUN_004292B0` also presents the attachment list itself below the left orb.
For each currently unlocked slot it draws global sprite 533 (6x6, flags
`0x05`, masked at flat palette row 28). Variant-zero point 14 `(37,72)` is the
row origin relative to base `(7,165)` and point 15 `(10,0)` is its spacing. For
slot `i` of `n`, the model anchor is
`base + origin + (spacing.x*i - spacing.x*n/2, 0)` and the marker top-left is
`anchor - (sprite.width/2, sprite.height)`. An occupied entry reads the attached
entity's type at runtime `+0x58`, then bypasses live/Section-13 model overrides
and resolves that type record's primary Section-12 model at `+0x0C`. The model
uses raw depth 4000. Rigid 3D cargo uses
`FUN_0042A2E0(cargo_spin,0,0)`, where the independent
`0x004DB1A8` accumulator advances by
`(min(dt,125000)*20000)>>20`. The C loop supplies that common matrix for every
occupied entry, but user-verified retail presentation disproves the earlier
inference that planar people visibly spin: their stream's `0x0F`, `0x10` keeps
them face-on while retaining callback `0x42A520`'s four-phase
walk/mirror animation. The marker/model row is submitted before the selected
weapon and orb layers. The port implements this full empty/occupied presentation
and the separate one-unlocked/five-authored capacity state.
Live play now dispatches retail type `0x3A` through the bounded type-61 contact
transaction. The raw controller byte at `+0x199` remains separate from the
Sub-J-clamped live capacity, so later authored comparisons retain the original
truncation behavior.

### FLY `FUN_00445310` (VTOL/heli)
Moved verbatim to [VTOL_FLIGHT.md](VTOL_FLIGHT.md) during the cohesion split.

### Fire (both modes)

The player controller owns 32 fixed 24-byte descriptors at `+0x2A8`.
`FUN_00445A90` accepts weapon selectors below `0x32`, scans
`0x004CDC08`..`0x004CDE48` for the matching 24-byte master, takes the first
slot that is empty or already holds that selector, copies that master when
empty, and stores `max(previous,incoming)` under the routine's signed
comparisons. `FUN_00448420` returns the slot holding a given selector, or
null after all 32. Level-1 factory payload `0x0001F412` is selector `0x12` with stored
amount 500 (table record 20). Its descriptor grants infinite ammunition: 500
controls acquisition/auto-selection, not a finite shot budget. It auto-selects only when the incoming amount is strictly greater
than the previous amount. A valid duplicate is nevertheless accepted and its
Power Up consumed even when the amount does not increase. Manual next/previous
`FUN_004440D0` uses `441D0`/`44260` to walk occupied slots but skips a finite
zero count (`444129..444145`); the infinite flag accepts a stored zero count.
Neither this path nor exhaustion clears the descriptor selector. It remains
available for same-slot reacquisition and native save/restore. The HUD snapshot
`FUN_00443260` copies contiguous selector/count pairs, including zero counts;
`4292B0` draws the selected weapon and temporary carousel neighbor. An exhausted
weapon therefore leaves the selected HUD through the automatic switch and
cannot return through manual cycling, while its outgoing transition may finish.

Automatic post-shot exhaustion instead follows `FUN_00445290`'s selector graph
at executable VA `0x004CDE48`: `0x12→0x01, 0x0E→0x12, 0x0D→0x0E,
0x0C→0x0D, 0x0A→0x16, 0x13→0x0A, 0x1D→0x07, 0x1C→0x08`, with an unlisted
selector defaulting to `0x0C`. Missing and empty finite candidates are skipped
until an owned nonzero-finite or infinite slot is found. Selector 2 therefore
normally returns through `0x02→0x0C→0x0D→0x0E→0x12→0x01` to the infinite
default gun.

`motion+0xC` → `FUN_00444F60` → weapon handler `FUN_00444FA0` (:34755) →
shot creation `FUN_00424650` (:18187) with the craft as shooter. These shots
in the particle family are **not ordinary 0xCC entities and have no Section-8
projectile model**. Selectors 3/4/5 take the separate modeled entity branch
described below.
`FUN_004147A0` allocates a transient 0x2C intrusive record on the shooter's
`+0x38/+0x3C/+0x40` list; `FUN_00411400` submits it through
`FUN_00414870` → `FUN_0044E770` and frees it in the same update. This is why a
retail main-entity lifecycle capture shows no spawn or despawn when firing.

The default descriptor is weapon id 1 (`0x004CDC08`, record 0). Its cadence
byte is 8, giving an exact **8 × 20 ms = 160 ms** repeat interval, and its
sound word is global id **88**. A controlled retail capture confirmed both
Enter and right mouse invoke this same primary: a tap fires once immediately;
a hold repeats at exactly ticks `N, N+8, N+16, ...` (6.25 events/s); release
does not create another event. Every event resolves global sound 88 to physical
blob 7 (`sec11_3XX_000`, 48,944 PCM bytes) at fixed multiplier `0x19999`
(1.6× / 35,279 Hz). The descriptor's auxiliary-command flag causes one normal
class-1 record followed by a distinct class-15 record with zero direction/time
fields; it carries the shot's emitter index, so the draw stamps the same muzzle
into it and it leaves from the shot's own point (from the centre while
unstamped), with no speed of its own. The sound is played once for the whole event. Projectile
class 15 uses raw speed 1 and particle class 32, not the bullet's class-1
particle.

`FUN_00444FA0` copies the selected descriptor dword into weapon-component
`+0x10`. `FUN_0044EA60` classifies that selector: `5`, `0xC`, `0xD`, `0xE`,
`0xF`, `0x11`, `0x15`, and `0x1F` are straight-ray; every other selector is
ballistic. Targetter consumes that switch plus `0x004D02C0` speed. Firing
emits recovered `FUN_0043F590`, `FUN_0043F6E0`, `FUN_0043F780`, and
`FUN_0043F7C0` `0x004D02C0` rows, including factory selector `0x12`
and Antidote selector7.

The factory machine gun's master at `0x004CDDE8` contains callback 15,
cadence 2 ticks (**40 ms / 25 shots per second**), decay 5, flags `0x07`,
sound 88 and HUD model 116. `0x004D02C0 + 0x12 * 16` (`0x004D03E0`)
is `[0,4000,2,0]`: ballistic speed 4000 and particle class 2. Its descriptor
at `0x004CC1A0` matches class 1 except for draw scale `0x400` instead of
`0x300`. It therefore shares `FUN_0043EF30` flight/underwater damping,
`FUN_0043DEB0` surface response, `FUN_0043F590` entity damage, packet
`0x004CBF70`, and `FUN_0043F800` static damage. The port now admits that
whole path. `FUN_00424650` emits one alternating shot per cadence event,
not a simultaneous volley or player-aim random spread. Its class-15 auxiliary
is unchanged. Sound is submitted once after the callback's catch-up loop,
even when several shots are due in one update; the port submits the same batch.

The retained 2026-07-20 pickup/fire trace closes the other Level-1 primary
without generalizing beyond it. Selector 2 installs descriptor
`02000000C800000004020F0504003C000000070204010000`: callback selector 4,
finite count 200, cadence byte 15 (**300 ms**), sound 60, and HUD sprite 519
with no 3-D HUD model. It emits particle/projectile class 3 (sprite 704, raw
speed 2000, lifetime 255) followed by the same class-15 companion. Selector 1
and selector 2 share one persistent A/B side-gun phase across weapon changes,
including visits to an unfireable selected slot.
The port commits one finite round only for an emitted selector-2 event; zero
rounds suppress the projectile, audio, and phase advance while the held cadence
continues. The event consuming the last round is still emitted, then the port
applies the recovered successor graph and rebinds the player weapon component
to the selected usable descriptor. A restored selected finite-zero descriptor
rejects firing without invoking this post-shot path; manual cycling skips it.
Selectors `1/0x12/0x1B` author the infinite flag, independently of their stored
acquisition count. A separate `444FA0` branch relocates a newly selected
descriptor to the occupied tail only for positive signed trigger-duration
`motion+0xC` and absent resolved pending replacement (`controller+0x6C`), when
the selected slot differs from `controller+0x5A8`. `445310`/`444F60` pass that
trigger word separately from frame elapsed; elapsed alone does not enable the
relocation. The firing visit seeds the infinite working count with 888, then
writes the post-`24650` count back: 888 with no shot, 887 after one emission.
Those ordering/count writes are not yet owned
by the port. `46640` additionally regenerates retained selector `0x1A` by
`elapsed_micros >> 11`, capped at 999, under state bit `0x200000`; that distinct
controller branch remains open. Removing zero-count descriptors would lose
these native reacquisition, persistence and regeneration semantics.

Retail observation closes selector 2's underwater presentation boundary.
`FUN_00424650` has no underwater firing guard: it attempts the selected class-3
record and class-15 companion first, commits the finite-ammunition counters
after both allocation calls, and submits sound 60 after the firing loop. At or
below the sea plane the player therefore still loses one round and hears the
firing cue, but no flare or muzzle particle survives visibly. The port condenses
that immediate class-3 underwater lifecycle to no queued particle without
suppressing the firing event, ammunition commit, or sound. This is
selector-2-specific; the class-1 machine-gun projectile retains its independently
recovered underwater flight.

PLAYER4 callback word 4 is also part of that descriptor contract. Selector 1
stores callback value 0 and materializes the two `pl4gatgun` children; selector
2 stores callback value 4 and materializes two `pl4tubegun` children instead.
Their authored +Z tips are raw `[+148,24,180]` and `[-148,24,180]` relative to
the hull. The port resolves the alternating A/B presentation against the active
pair, so changing to the Level-1 flare/tube gun no longer collapses its visible
stream back to the entity center. Factory selector `0x12` stores callback 15
and selects two `pl4biggatgun` children (global model 65 in `1X3XX.OVL`),
whose raw hull-relative tips are `[+136,20,140]` and `[-136,20,140]`.
Plasma selectors `0x0E/0x0D/0x0C` store callbacks 6/7/8 and instance two
`pl4plasmared` / `pl4plasmagreen` / `pl4plasmablue` children at
`[+140,24,0]` / `[-140,24,0]`. Their +Z tips resolve to
`[+140,24,120]` / `[-140,24,120]`. Each plasma mesh keeps the same type-14
A/B muzzle callbacks as `pl4gatgun` (operands 0/1). Descriptor `+0x14` is
nonzero (`0xFE/0xFD/0xFC`) and `FUN_00424650`'s extra-volley branch is only
selectors 10/22/26, so plasma alternates once per event like the machine guns.
All six pairs receive the shared barrel-elevation transform. Other
callback-word-4 branches remain unresolved gun-mount policies;
their meshes alone do not prove alternating rather than simultaneous discharge.
Player shots whose `0x004D02C0` class uses `FUN_0043F590`, `FUN_0043F6E0`,
`FUN_0043F780`, or `FUN_0043F7C0` now fire from the live descriptor plus that
table. Selector 8 emits class 5 (speed
2000, cadence 80 ms, sound 64). `FUN_0043F780` entity hits skip F610, skip
`FUN_00411250` when `+0x1D` bit 0 is set, and otherwise deliver packet
`0x004CBFD0` (`[6,0] / [2000,0]`) then set state bit `0x2000`. `FUN_00425590`
ignores channel 6 so `FUN_00411030` sees zero. Type-46 now applies that
zero-impact `FUN_00411030` before `FUN_00415040` (three RNG samples and
angular `-0x0400`; bit `0x80000000` fail-closes). Then `FUN_00415040` uses the
existing type-47/Base/Factory owners plus type-46 empty-link
`FUN_004484A0` (channel 6 filters to 4000) and Type-9's matching
channel-6 4000 against 1500 health, which is lethal `FUN_00410C10`
class 14. Types 6/8/17/47/66/67 author channel-6 multiplier 0. Nonempty cargo/type-63 links
stay fail-closed. Type `+0x82` plays through
`FUN_0044F450` at entity `+0x96` with scale `0x10000` when dying bit
`0x4000` was clear and the authored word is nonzero (first-world type 17
is 92; types 6/9/46/47/66/67 are zero). Retained native actor owners dispatch
vtable `+0x18` / `FUN_0040DA00` through their audited style `+0x20` words;
unowned target callbacks stay fail-closed. Mode 3 then runs `FUN_0043FF10` and `FUN_0043F920`: `+0x1D`
bit 0 skips the write, otherwise `FUN_00427DE0` is `FUN_00433720` of the
`FUN_00427410` tile-center 8.8 words at probe `+0x1c/+0x20` with flag 1.
The extra cdecl `0x7D0` / `g_default_param` arguments are unused. F920 does
not call F610; `FUN_0043FF10` still recycles the parent.
Selector7's terrain-clearing binding is now statically established by the
locally retained `V2000-nocd.exe` and the exact `0x004D02C0`/particle tables:
selector7 selects class6, whose surface slot is `FUN_0043E1A0`, entity slot
is `FUN_0043F7C0`, and static slot is `FUN_0043F950`. `43E1A8` pushes zero
into shared `FUN_0043E1C0`; `43F972` calls `FUN_00427E00`, which forwards
the refined tile-center words to `FUN_00433720(x,z,0)`. This proves the
clear-bit policy without asserting retail firing acceptance. `43F7EC` calls
`FUN_00411320` with static packet `0x004CBFE8` (`[2,0]/[1000,0]`, both
provenance dwords zero). That wrapper clears entity state `0x2000`, submits
type `+0x84` sound unconditionally when nonzero, invokes vtable `+0x1C`
(common `FUN_0040DA60`, current style `+0x24`), then runs `FUN_00411030` and
`FUN_00415040` for a nonnull packet. Production selector7 now emits class6
at its authored speed2000/80-ms cadence, finite inventory and sound64, with
no auxiliary command. Entity and static hits never emit F610; suppression
skips11320/the clear write but still consumes the particle. Native actor
owners retain separate cure dispatch: Run Away+24 invokesC690, attached
Capture People4C8080/80C8/8110/8158 invokesD040 (infection+20 is null), and
audited completion/death leaves have null hooks. Cure preserves the primary
timestamp and skips10EB0's accepted-hit sound/class5 suffix; its channel2
packet still passes each target's authored damage filter. Unsupported target
allocations/styles and unowned D040 continuations report explicit boundaries.
The local player uses the common type vtable: `FUN_00410090` installs
`0x004C8A30`, and `FUN_00438080` copies it to `0x004DC6E0` for types46/51,
overriding only update slot+20 with421590. Its +18/+1C remain DA00/DA60.
All seven Player Control frames `4CD940 + 0x48*n` have null +20/+24 hooks;
the local hit wrapper therefore owns model selection, the optional +82/+84
cue,11030, and direct15040 with the actual hull and empty484A0 attachment
list. The null hooks themselves change no controller, gun, inventory, or HUD fields;
a lethal checked tail separately enters the native dying constructor below.
`4CDAA0` is style4's +40 activation word, while447AF0 appears at style5
`4CDAB8/4CDABC` (+10/+14 contact). It validates the controller, tests the
signed Q12 normal/velocity dot product, requests haptics and a throttled wreck
burst, and writes Y velocity1000; it is not an infected/cured callback.
Normal-tier Type46 authors model slots `[41,67,41,67]`, so changing2000 still
selects the authored slot even though both living slots display model41.
Unresolved styles, remote impact/damage, nonempty controller links, and
filtered-zero source46 selector23/DB feedback remain explicit preflight boundaries. Class19 meteor
cure delivery remains unowned and does not fall through to generic damage.
A normal-tier optimized production
smoke grants selector7 through inventory and fires its actual gun callback:
nine shots reach class6 sprite submission on27 frames, including a captured
Level1 frame. The full frontend/Intro2/Level1 run retains19 captures and1024
Playing frames with no runtime issues. This does not establish matched retail
firing acceptance. Selector29 retains its existing F6E0/class78 firing profile;
its41850 callback body remains a separate boundary.


`FUN_0043F6E0` copies the integrated endpoint, calls F610, always
dispatches `FUN_00410EB0` (no `+0x1D` bit-0 skip) with packet `0x004CBFA0`
(`[2,0] / [10000,0]`) when that dword is present, then plays sound 90 through
`FUN_0044F450` / `FUN_004575A0` with scale `(rng16 >> 3) + 0x10000`. Null
`+0x20` rows skip `FUN_00410EB0` instead of following retail's null deref.
Solid-static `FUN_0043FF10` writes the refined probe, then `FUN_0043F890`
runs F610. Classes 4 and 54 then run `FUN_00441850`: sound 90, then
`FUN_004566E0` with the shell's source type and owner in the template's last
words (class 4 `0x004CD818`: radii 255/1023, impulse 1000,
`[3,2]/[2000,4000]`; class 54 `0x004CD7F8`: the same with `[3,0]/[8000,0]`).
Class 4 then runs `FUN_00441A50` (class-1 debris, count
`(0x13880 >> 10) * scale >> 16` min 1, velocity table X / `abs(Y >> 1)` / Z,
no allocator abort); class 54 runs `FUN_004410B0` class `0x27`
`0x004F72CC >> 12` times whatever `+0x1D` says (zero takes one; packed
table dword `* 2` plus independent `Z * 2`; at or below sea, class `0x2E` and
Y-100). F890 ends with sound 62. Class-77/78 `FUN_00456710` stays
fail-closed.
`FUN_004292B0` uses the descriptor `+0x10` high word as the HUD fallback
sprite without a 518/519 whitelist.

The 2026-07-14 high-frequency fire capture also recovered the descriptor's
side-gun selector. Fifteen stable events alternate variants
`0,1,0,1,...` once per actual 160-ms shot. The phase survives trigger release
and re-press and an Enter→right-mouse handoff; it is weapon state, not
per-input state. Variant 0 pulses one runtime weapon joint to 65535 and variant
1 the other, then stores the opposite selector for the next event. The authored
`player4` hierarchy supplies the corresponding visible geometry: two direct
`pl4gatgun` children at raw attachment positions `[+120,24,0]` and
`[-120,24,0]`. Their model-local +Z extreme-centroid is raw `[16,2,140]`, so
the level-pose visible tips resolve through the authored mirrored transforms to
`[+136,22,140]` and `[-136,22,140]` relative to the hull. These are presentation
origins only; they must not replace the center-origin transient records below.

The complete pointer map closes those pulse words as PLAYER4 callback words
**3 and 2**, respectively. Weapon runtime `+0x04` points at component
`root+0x34` (joint/callback 3), so selector variant 0 / port channel A pulses
word 3. Runtime `+0x00` points at `root+0x32` (joint/callback 2), so variant 1 /
channel B pulses word 2. `FUN_00424E70` subtracts
`descriptor[0x0B] * (elapsed_us >> 4)` from both words with a zero floor. Both
proven descriptors store rate 5; the observed 160-ms gap therefore leaves the
previous side at `65535 - 50000 = 15535` when the other side is pulsed. The
port retains and publishes this exact state after successful shots only; an
empty-ammunition cadence attempt neither pulses a joint nor advances A/B.

Projectile class 1 (`0x004D02C0`, 0x10-byte stride) supplies raw speed 4000,
particle class 1, and ordinary entity type 0. Particle class 1 is record 1 in
the exact 96 × 0x34-byte array at `0x004CC138` (ending at `0x004CD4B8`) and
renders global sprite **705**: a 5×5
indexed/shaded yellow-orange luminous dot, scale `0x0300`, lifetime 200 retail
ticks, update/collision mode 3, flags 5, radius 40. It belongs in the
lightweight particle/projectile path, never `EntityManager`.

<a id="free-fire-direction"></a>
Free-fire direction = **body Euler** `+0xA2/+0xA4/+0xA6` via basis
`FUN_00413D40` (:18393-18396), combined with the live barrel joint `g` as
`direction = body_up*sin(g) + body_forward*cos(g)`. `FUN_00413D40` is not
`FUN_00413F70`: its sines are the table word in both halves (Q31) and every
product keeps bits 31 up of the 64-bit result, so its rows can differ from
the entity's retained matrix in the low bits. The player fires from
`FUN_00444F60`, the last call of the Hover and VTOL controllers
(`FUN_00444CF0`, `FUN_00445310`), so the words it reads are the heading the
controller has just turned and the pitch and roll the environment phase has
not yet changed. `FUN_0044E770` then multiplies the direction by the row's
speed, again keeping bits 31 up (Q31 1.0 is `0x7FFFFFFF`, so 4000 straight
ahead is 3999), and adds the shooter's velocity words for a leading-zero row;
a row whose leading dword is set (selectors 10, 12, 13, 14, 22) adds the
positive closing speed to its speed instead and leaves the shooter's
velocity out. The class-15 record has no direction, so its class-32 effect
takes the shooter's velocity words alone. Thus the hover barrel does
deflect the projectile; it is not visual-only, and both visible `pl4gatgun`
children share that same elevation. Both class-1 and class-15 simulation
records start at the shooter's exact entity center (`+0x96/+0x98/+0x9A`)—the
dispatch has no model mount/muzzle-vertex offset. (A 2026-11-04 lab run saw both records
at the craft's draw-stamped emitter point instead; see the Virus Bomb's
"not the same yet".) The presentation layer may
retain the selected authored gun-tip displacement while collision follows the
center-origin trajectory. Class 1 adds the full shooter velocity to its raw
4000 forward velocity. Class 15 resolves to particle class 32: nine frames
`843,844,845,846,847,848,870,871,872`, scale `0x0300`, lifetime 18 ticks,
with a +35 raw Y offset. It is the orange flash → grey smoke effect, emitted
only while the shooter center is strictly above the water plane; its velocity
is refreshed from the shooter after each generic integration step. The
auto-aim branch (`weapon_state[9]==0`) still uses target lead.

#### Class-1 collision and impact dispatch (retail)

After `FUN_00440120` integrates a particle and runs its class update callback,
class 1's collision mode 3 follows a strict, short-circuiting order:

1. swept entity/model collision (`FUN_0043F980`);
2. swept solid tile-model collision (`FUN_0043FF10`);
3. water-state transition callback; then
4. endpoint terrain-height callback.

A hit/deleting callback stops the remaining stages. The entity sweep probes
the displacement midpoint with radius `max(segment_length/2, 40)`. Candidate
entities use their active Section-8 model's unsigned 8.8 collision radius at
header `+0x0A`; zero excludes that model. The shooter is excluded only through
projectile age 50, so an older shot may hit its owner. Candidates retain active
list order and the first authored collision-program hit wins, rather than the
nearest analytic contact. The `extra_count * 4` bytes after each model header
form that collision program; they are separate from the visible face stream.
The sweep repeatedly halves the successful interval, tests the earlier half
before the later half, and stops at the projectile's raw radius 40. If neither
refined half reproduces a coarse hit, retail cancels it. The target may change
between successful probes, but effects and damage still use the integrated
endpoint.
The class-1 callback applies damage type 2, amount 2000, at the integrated
endpoint. `FUN_0043F610` then uses the strict split `sea_y < impact_y`:

For a kind-0 static target, amount 2000 exactly equals the channel-2 threshold
and therefore filters to zero under retail's strict-greater comparison. The
port revalidates the deferred mutable cell before submitting that proven no-op;
ordinary primary bullets do not ignite trees and consume no shared RNG there.

| Region | Class | Sprite sequence | Rate / draw scale | Life / radius | Initial raw velocity |
|--------|------:|-----------------|--------------------|---------------|----------------------|
| Strictly above sea | 34 | 23-entry sequence using 895..905 | `0x20` / `0x0400` | 80 / 20 | `[0,80,0]` |
| At or below sea | 42 | 787 | `0x10` / `0x0100` | 64 / 80 | `[0,400,0]` |

Class 42 rises with underwater drag and remains a bubble only while fully
submerged. Its callback `FUN_0043EFD0` (shared by classes 43 and 44) works in
the i16 velocity words: Y gains `dt >> 10`, X and Z each lose
`v * (dt >> 2) >> 15`, an arithmetic shift that rounds toward minus infinity.
A float drag rounds differently and moves the frees by a pass, which shifts
the particle pool's slots. Class 34 uses the same recovered 23-frame sprite sequence as the
meteor trail but has its own lifetime, scale, and callback.

Surface response selectors are level data, not hard-coded terrain colors.
`FUN_0042EA30` copies Section-13 dwords `+0xA8..+0xC4` into the eight-entry
ground selector map and repeats `+0xA8` across the water map; unless authored
ground selector 0 is 7, it replaces that entry with `+0xAC`. At collision,
the low three material bits from the nearest terrain cell
(`(u16(coord)+0x80)>>8`, X-major) index the appropriate map.
`FUN_0043DEB0` resolves the first-world selector subset as follows; every class
in this table has lifetime 30 and radius 20:

| Selector | Particle class | Sprite frames | Rate / draw scale | Projectile result |
|---------:|---------------:|---------------|--------------------|-------------------|
| 0 | 7 | 716..723 | `0x10` / `0x0200` | four-particle burst; delete |
| 1 | 8 | 706..715 | `0x20` / `0x0200` | four-particle burst; delete |
| 2 | 9 | 945..952 | `0x20` / `0x0200` | four-particle burst; delete |
| 3 | 10 | 887..894 | `0x20` / `0x0200` | four-particle burst; delete |
| 4 | 7 | 716..723 | `0x10` / `0x0200` | four-particle burst; delete |
| 5 | 11 | 724..731 | `0x20` / `0x0200` | four-particle burst; delete |
| 6 | 13 | 732..741 | `0x10` / `0x0300` | one stationary particle; continue |
| 7 | 12 | 824..833 | `0x40` / `0x0C00` | one stationary particle; delete |

The table at executable address `0x004CD718` does not stop there. Later authored
worlds use the same ordinary four-particle/delete path with these additional
selector mappings:

| Selector | Particle class |
|---------:|---------------:|
| 8 | 59 |
| 9 | 10 |
| 10 | 71 |
| 11 | 70 |
| 12 | 72 |

Selectors 0..5 and 8..12 play positional global sound 83 at full volume and rate
`0xE000 + ((rng & 0xFFFF) >> 2)` (`0xE000..0x11FFF`) at the projectile
endpoint. Selectors 6 and 7 first call `FUN_0043E060` at that endpoint: RNG bit
`0x1000` chooses sound 26 when set or 27 when clear, again at full volume, with
rate `0xC000 + ((rng & 0xFFFF) >> 2)` (`0xC000..0xFFFF`). Their stationary
particle uses the supplied surface Y.

The port now preserves and interprets the first-world collision-program subset
(`0x88/0x8E/0x8F/0x95/0x05`) and target convex plane groups (`0x89..0x8D`),
and performs the signed-8.8 midpoint/refinement
sweep for live player 41, weight 81, Main Base 286, and lifter factory 227
(including child 179). Supported-program misses fall through; malformed or
later unsupported programs deliberately retain the conservative header-sphere
fallback. Remaining fidelity work is the axial/transform opcode set,
bit-exact Q31 transforms and animated fixed-point slot generators, retail live
eligibility flags/active model-slot changes, and saturated-pool allocation
ordering.

The separate static tile-model test (`FUN_0043FF10` / `FUN_004276D0`) is also
ported. It performs the initial midpoint test before water and heightfield
handling, then scans a phase-anchored lattice whose signed offsets start at
exactly `-radius`, advance by `0x100`, and visit X outside Z. Thus the normal
class-1 radius 44 (40 plus the scanner's fixed 4) visits one candidate cell,
not an aligned 2x2 neighborhood. Each candidate uses the unsigned high bytes
of the wrapped X/Z probe, rejects Section-10 attribute zero, resolves that
attribute through the active Section-9 table, selects model slot
`(terrain_type >> 3) & 3`, and rejects a zero model collision radius. Its model
center is `((cell << 8) | 0x7F)` in X/Z and the truncating signed average of the
four wrapped corner heights in Y. The exact Section-8 collision program runs
in the identity basis with only the live masked 50-Hz tick exposed on animation
channel zero.

Static refinement retains retail's unusual branches: an earlier-half miss
keeps that earlier probe and continues, an earlier hit followed by a later miss
cancels the whole coarse collision, and two hits retain the later probe and
descriptor. Segment length is narrowed to signed 16-bit before the signed
half/max operation, including its overflow behavior. A successful callback
writes the refined position into the projectile, emits the same above/below-sea
class-34/42 burst used for entity hits, dispatches the global damage template
at `0x004CBF70`, and deletes the projectile. Its filter view is channels
`[2,0]`, amounts `[2000,0]`; the following provenance words are the source
entity type and owner handle. `FUN_00427950` resolves the current live static
kind from the collision record's cell-centre X/Z. The port mirrors the inline
F800 boundary: after F610 it re-reads suppression, resolves the current cell
through mutations committed by earlier physical slots, submits the exact
packet, and only then frees the parent; no stale collision-snapshot equality
gate is retained. Primary classes 1 and 3 use identical-value records
`0x004CBF70` and `0x004CBF88`, both `[2,0] / [2000,0]`. All ten admitted
static kinds may receive them. Only unburned kind 9 (severity 2000) and kind 27
(severity 3000) are positive, and both are deterministic. The seven admitted
ballistic classes use `0x004CC000`, `[1,0] / [2500,0]`, and filter to zero for
all ten kinds. Thus none of these exact packets consumes RNG or reaches kind
10's immediate mutation. Retrospective impact arrays are never replayed; class
87 retains its separate static no-op, and unsupported descriptor families do
not gain generic admission.

<a id="grenades-depth-charges-and-rockets-retained-source-and-local-adapter"></a>

### Grenades, depth charges and rockets: native entity owners

The accepted Alpine faststart recordings establish Type42 rocket kills in
faststart02 and a Type59 grenade explosion in faststart01. The bounded reverse
launch receipt proves selector3 Grenades and descriptor callback4 for that shot;
the shared Type59 body also serves selector4 Depth Charges. The accepted
evidence, forward replay coverage and remaining target actor
custody are owned by [ALPINE_INSECTS.md](ALPINE_INSECTS.md).

The weapon master descriptors and `0x004D02C0` settle the usable loadouts:

| Selector | Callback | Body/model | Launch speed raw | Cadence | Firing alias → PCM |
|---:|---:|---|---:|---|---|
| 3 Grenades | 4 | Type59 / 128 | 2000 | 50 ticks / 1 s | 61 → 7, rate32768, variance6553 |
| 4 Depth Charges | 9 | Type59 / 128 | 1000 | 50 ticks / 1 s | 88 → 7, rate104857, variance0 |
| 5 Rockets | 5 | Type42 / 240 | 1 | 50 ticks / 1 s | 79 → 19, rate65536, variance6553 |

Thus the rocket firing PCM is **sound_019**. Submit alias79 rather than direct
PCM19 so the authored rate variation survives. All three descriptors are finite
ammo and retain auxiliary flag4. `424650` requests the descriptor cue once after
the catch-up loop, and emits each separate class15 companion. The shared weapon
scheduler and inventory own cadence, alternate joint pulses and last-round
selection; body delivery is explicit rather than interpreting particle class0
as a hidden behavioral mode.

`44E770` narrows grenade/depth-charge velocity to signed words after
`q31(direction,speed)+shooter_velocity`. Rockets use speed1 plus the nonnegative
forward projection of shooter velocity, with no additive source vector. The
targetter preview's1024 override is not the real launch speed. Callback9 aims
`forward*sin(barrel)-up*cos(barrel)`; neutral depth charges therefore point down.
The trigonometric lookup duplicates the positive quarter-table word into both
dword halves before quadrant negation. Source state bit31 rejects remote births;
the sea-plane early gate belongs to selector31, so these three may launch below
water. 14870 copies the transient position and the shooter's current Euler words;
barrel direction affects velocity separately. Source relation+60 retains the
current shooter handle. Ordinary entity velocity and position remain signed
raw words through the common `(dt_us>>5)*velocity>>15` integration, with the125ms frame clamp.

The launch origin belongs to the reached model draw callback. Type46 has no
SubH; PLAYER4's op5C Parent16/48 already rotates axis0 with operand129 dynamic1.
The native barrel value is published to that authored variable rather than
adding a float gun rotation. Standalone SubE executes the reached op14 mounted
plain slots18/20 with their actual `NativeModelFrame` and stamps the selected
A1/B0 callback. If no callback is requested, flag1 keeps the source-center
fallback observed for the accepted rocket receipt. A reached unowned frame or
generated slot suppresses that birth and logs the boundary.

Catch-up retains411400's signed `timeOffset>>5` source-velocity rewind followed
by the table-speed direction advance; zero offset preserves the exact draw
position. The body consumes current Euler and velocity after that draw. Births
publish at the player's intrusive draw seat, and the refreshed successor admits
new tail actors to their later draw with age0. The fan rotation remains a
presentation-only hook and does not authorize launch transforms.

Queued transients also drain if the source starts dying in that frame while
its allocation remains linked.14870/44E770 test source bit31 for remote ownership;
the dying bit4000 adds no launch gate. After the current draw, the drain reads
the linked source's current Euler and velocity.

**Free camera currently suppresses native weapon births:** it supplies no
`NativeWorldViewport`, so the draw-origin owner is unadmitted and queued births
are skipped with a logged boundary. The no-callback source-center fallback
requires an admitted native draw; it cannot replace the missing viewport.

Successful Type42 construction consumes four shared words in order: SubA
constructor, singleton weighted behavior selector, `401F80` SubA reset, then
`403840` final reset. `004069E0` installs the trail without another reset. The
initial×3/2 target write is overwritten; final target is randomized from authored
base10000. Type59 consumes its one singleton selector word. Class22 retains
C→A→B force order, Type42 SubA4000/-4000, SubB100000/100000 and SubC clearance75,
range75, gain3145728, near100, damping200, terrain/center sampling. Type42 flags12
skip gravity; Type59 flags8 apply gravity (`q31(dt_us,0x300000)`) and class35 X/Z
friction `dt_us>>13`. Mode-zero authored wind drag uses the existing common
environment helper and mass10. Both primary constructors supply2000ms; the
strict timeout is elapsed whole milliseconds>2000, and mine stillness is>10
unchanged XYZ callback visits.

Type42's radial template is inner512/outer1024; Type59 is512/2048. Both retain
impulse2000 and packet channels[2,3], amounts[14000,12000]. The source relation
fills trailing source-type/owner words; damage goes through the existing static
and playing dynamic radial owners. `410C10` first emits authored+90 cue62 at
fixed rate, then `40BAF0` emits its randomized62 after scatter. Neither has Sub-F,
H, N or G (Type42 has A, B and C) and both have capability40, so each uses
sixteen alternating94/95 attempts, as the retail lab counts. Both use the current model extent and shared
density/allocation policy. Rocket alternate class1 has no ring; Type59 alternate
class49 normally constructs Type60 after the radial blast.

Production constructs actual entities through
[104B0/D720](../../crates/v2k-game/src/entity/entity_weapon_construction.rs)
and retains the allocation and exact three task slots in
[the native weapon owner](../../crates/v2k-game/src/native_entity_weapons/mod.rs).
It publishes all known absent optional components, the source relation, raw
motion/Euler words and authored model/health/collision data. Class22 prepares
acquisition, trail and flight in native order; class35 clears the other slots
before publishing its rolling Primary. An actor ID, model or type alone cannot
admit damage or contacts.

The [native visit](../../crates/v2k-game/src/native_entity_weapons/production.rs)
runs at its actual position in the intrusive 13500 pass. It preserves callback
elapsed/RNG prefixes, fresh later-slot reads and wrapper unwind ordering.
Class22 acquisition calls CEF0 synchronously inside the callback; class35's
stillness tag and both strict timeouts dispatch after the wrapper unwinds. The
shared basis rebuild, authored gravity/wind/underwater motion and full master
motion follow the tasks. Neither Type42 nor Type59 has a nonzero E370 surface
selector, so this path does not enter that independent timer/bubble/cue suffix.
Rocket trail406A70 runs only for detailed reason0, requires the signed wrapping
velocity square sum to exceed `700*700`, and attempts at least one allocation.
Each attempt
consumes its three displacement words after allocation, including rejected and
final attempts; each displaced point independently selects class31 or42 from
the sea word. Trail attribution is the rocket allocation, distinct from the
explosion's logical owner.

[Native terrain, whole-water and static contacts](../../crates/v2k-game/src/native_entity_weapons/contact.rs)
and the shared active pair host use authored collision programs and the current
retained physical matrix. They preserve the opposite actor's callbacks,
component hooks and post-terminal physical suffix. Solid class22 contact calls
CEF0; class35 has no style terrain/water hook and retains the shared solid-normal
and water response. Dynamic source grace is the strict750ms recent-relation
window; particle owner grace remains its independent50tick window.

[Particle hits](../../crates/v2k-game/src/native_entity_weapons/impact.rs)
authenticate completed live task custody, or a completed class1/49 continuation
for a later particle before deferred removal. The current style has null
primary/infected/cured hooks; each wrapper retains its own timestamp/model-bit,
cue and impulse order.11180 remains distinct: it queues the living accepted-hit
cue before checked damage and uses eight times the11030 impulse. The checked
hit and chain blast run actual Playing hull damage and synchronous class1/49
with the retained scheduler/static world. Type60 is a real constructor-issued
ring owner; newly appended rings receive their later visit in the same pass.
A blocked committed hit or terminal remains parked, so its effects and RNG
cannot replay as a fresh callback.

One approximation remains explicit: **native allocation residue policy** starts
entity+B2's transient mass contribution at zero for these births.104B0 calls a
nonzeroing allocator, and these templates/D720 do not write B2 before the first
callback; a captured zero does not establish a constructor invariant. The
four accepted motion-input receipts
observe B2 zero for the grenade and first rocket, but Curly retains`0xF71E`
and Louse`0x035F` from publication through first mover entry. Their first task
entries already have unsigned callback masses`0xF728` and`0x0369`, matching
`4130F6`'s wrapping authored-mass10 plus B2 write. Both completed first visits
retain B2 zero; their next callbacks restore mass10. These observations prove
the nonzero word reaches its mass consumer. The accepted Curly write watch
finds`0xF71E` already present at CRT malloc return, with no B2 writes before
the first mass read and one executed`413157` clear afterward. The live type
definition requests212 bytes; snapshots retain the208-byte common prefix.
This proves untouched returned storage for that actor, without identifying its
earlier heap occupant or establishing a portable allocation policy. The same
explicit host allocation policy is used for fresh native Type9; native
animation/task writers and13500's clear own subsequent contributions.
Follow-up owner: this section's replaceable allocation policy; broader retail
heap behavior remains unowned. A
[compiled native arithmetic control](../../crates/v2k-game/src/native_entity_weapons/recorded_motion_tests.rs)
matches all39 recorded motion visits from these retained inputs;
it excludes RNG target choice, trail/candidate completeness and this allocation
policy. The policy keeps an immediate callback defined and does **not** count
as retail acceptance.

These implementations and focused corpus-backed tests close the former local
sweep/fuse/body adapter. Matched audiovisual acceptance remains separate.
Attached bit1000 bodies and multiplayer dispatch need
their own owners. [Alpine insect custody](ALPINE_INSECTS.md) owns the separate
Type30/40/56 constructors, task graphs and synchronous hit/death paths; the
weapon's arithmetic controls do not establish their complete retail scene
acceptance.

### Player contact damage and death (retail traces, 2026-07-17)

The two controlled 100-Hz collision captures close the player hull/death
lifecycle without inferring it from the bar animation:

- `20260717-042514-collision-health.jsonl` records a single lethal tree impact.
  At **14800.425 ms / entity tick 696**, hull health changes `40000 -> 0`, the
  dying bit `0x4000` is set, and the active type-46 model changes from slot 0,
  global model 41 (`player4`), to slot 1, global model 67 (`play4ded`), in the
  same stable sample. The player disappears at **17810.270 ms**, 3009.846 ms
  later at this sampling rate.
- `20260717-042601-collision-health.jsonl` records repeated destructive tree
  contacts. The authoritative entity-health sequence is
  `40000 -> 36772 -> 28954 -> 25130 -> 21389 -> 9145 -> 4188 -> 4176 -> 4104
  -> 0`, at elapsed times `15050.035, 18330.337, 21080.397, 23130.418,
  26390.167, 38980.120, 40230.396, 45580.297, 61620.509 ms`. The lethal sample
  again switches directly to model 67; the entity disappears at
  **64630.125 ms**, 3009.616 ms later. Both observations agree with the
  authored `0xBB8`-ms `"Dying bounce:"` control state and the strict
  `elapsed > 3000` expiry already used by the port.

The successful persistent local craft constructor publishes class24 for fresh,
native level and campaign entries through the same owned controller/component
boundary. Source4438A0 passes the actual Type46 type+118 choice override through
438080/4381F0 to0AC60; publication authenticates the authored primary model-slot
agreement and audited player pair interface. Missing/mismatched metadata or a
foreign selected descriptor retains its unresolved context rather than acquiring
Player Control from model identity alone.

The world start's body draws three words before the world's first authored
body (the lab's Level 1 load after Intro2, pass 854): `FUN_00409A80` reaches
Sub-G's `FUN_0041B8C0` (`0041B903`) before Sub-A's `FUN_00420450`
(`00420475`), then the type constructor's `FUN_004381F0` -> `FUN_0040AC60` ->
`FUN_00425680` (`004256CF`) draws one over type 46's single Always choice,
Player Control. `FUN_004438A0` has two callers, the world start
(`FUN_00451AF0`) and the style rebuild (`FUN_00447C20`). The extra-life
respawn draws the same three after the pass's particle traversal (the lab's
Level 1 craft killed at pass 1119 respawns at 1269), and the port draws them
at both. `FUN_00451AF0` draws them before a network entry's two arrival words
(`00451B44` X, `00451B4D` Z), as the port's re-entry does. The port's first
network entry still draws the arrival first and only Sub-A's: retail builds
that body at the pose the controller was made with (`FUN_00443110` copies the
session's), which the lab cannot reach without the network frontend.
Its craft flight does not read Sub-G, whose record stays pending: `+0x41` is
the controller's Self Righting byte, written after the constructor.

The local production death entry authenticates Type46's rule1/class25 alternate,
its current Player Control context, clean/infected dying model slot1/3, empty
cargo, null logical sound `+8C`, and the independently retained null pending
replacement handle at controller `+6C`. PE `447280` then calls `475F0`
synchronously, publishes direct text `CA` when `+194` has extra lives or sticky
`D9` otherwise, seeds signed contact latch `+208` with `rng16>>13 + tick`, clears
task slots2 then1, zeroes control7, and replaces slot0 with the `BB8`/`4476F0`
wrapper. The host's `PlayerDeathLifecycle` owns that wrapper and begins charging
elapsed time on the following controlled visit, before common physics. Its
primary-weapon reset is local adapter cleanup. Dying style masks `+34/+38` are
zero, so living controls and Sub-O fan retunes stop; `00447280` has no fan-loop stop
call. With slots 2 and 1 cleared, `FUN_00446640` (hull warning, low-hull plume,
fuel) no longer runs from the death to the game over (lab `g120-death`: its last
visit at pass 1328, the death at 1329). Terrain/water `00447AF0` owns strict signed latch comparison, contact burst
and `rng16>>11 + tick` reseed; static `00447C90` has no burst/latch/Y1000 suffix.
Pending replacement `00446D70`, non-null logical attachment release, nonempty cargo,
and the capability20 post-death objective continuation report named preflight
blocks. The retained wreck observations and source cadence are distinguished in
[the existing wreck-effect note](#player-wreck-bursts-and-sample-timing-retail-trace-2026-07-22).

The native player contact phase now preserves `11AD0`'s entry model, scan gates
and animation inputs across terrain, water and static suffixes. A lethal
`448280` material packet enters `447280` before the retained `141D0` physical
tail; lethal physical damage finishes the same constructor before water/static
look up the current style. `447AF0` performs feedback, strict signed `+208`
comparison, synchronous `475F0`, `rng16>>11 + tick` reseed and finally live
`VY=1000`. The physical tail measures its velocity delta after that write.
`129B0` authors water normal Y `0x7fff`; `447AF0` still consumes the exact
short words with its `>>12` dot product. Its `475F0` extent is half the fresh
active model's unsigned `+08` radius. Water type `+88` sound precedes the hook,
including selector7's later common-response suppression. Static type `+8A`
sound and pickup precede `00447C90`; kind9 enters existing `427B20 ->28720`
destruction before `11760`, with no wreck burst, RNG or `VY=1000` write. The
callback matrix is Player Control frames0..4 `448280/NULL/00447C90`, frame5
`447AF0/447AF0/00447C90`, and frame6 all NULL; alternate class25 authenticates
exactly frame5. Each reached feedback command submits its exact strength to
the pad driver ([console vibration](CONTROLS.md#console-vibration)). Native Level1
controls exercise real player-model terrain geometry, material death ordering,
water throttle/response ordering and both living/dying static kind9 contacts.

`FUN_00443440` mirrors entity `+0x30` to controller `+0x8C`. On the lethal
sample the mirror still contains the preceding health, then becomes zero by
the next 10-ms sample. The independently stored visible bar value at
`0x004DB1C8` follows the recovered `/6`, minimum-800 trailing step while the
player is alive, including a one-step undershoot followed by an upward snap.
It does **not** animate to zero during the dying dwell: it remains at the last
pre-death value (`40000` in the one-shot capture, `4104` in the repeated-hit
capture). This freeze is retail behavior, not missing samples.

The repeated-contact capture also crosses the independently recovered warning
threshold at entity tick 1929 (`9145 -> 4188`). `FUN_00446640` snapshots health
at controller-callback entry, requires it to be strictly below `0x1389`, and
repeats only when the absolute shared-tick distance from process-global
`0x004DE858` is strictly greater than `0x3C`. The port retains that cadence
across level/player resets and submits direct text `0xDF` plus physical global
sound slot `0xB4 / 4 = 45` at centered Q16 gain `0x8000` (one half). Because
solid contact occurs later in the world update, a newly low hull becomes
eligible on the following controller tick.
The warning branch does not test the dying bit. Samples 6162/6163 and 6223 of
the repeated-contact trace retain the matching controller binding at dying
ticks 3061 and 3091, so cadence-eligible warnings continue during the wreck
dwell until the player allocation is removed.

The adjacent low-hull plume is **not** part of that warning cadence. After the
same two controlled callbacks succeed, type-flag bit 0 is present, and the
entry-snapshotted health is below `0x1389`, every callback consumes two global
RNG words and attempts one particle allocation. Its signed-8.8 origin is
`entity position + [jitter_x, 0x14, jitter_z] - body_forward * 0x5A`, where
each jitter is `((rand16 >> 9) & 0x7F) - 0x40` and body-forward is the exact
Q31 basis. Strictly above the sea plane it emits class 20 with input velocity
`[0,0x50,0]`: sprite frames beginning at 0x37F, 23 frames, rate 8, draw scale
`0x0200`, radius `0x14`, and lifetime `0xAA` ticks. At or below the plane,
`FUN_00441670` consumes a third RNG word for another X jitter and substitutes
class 42 with input velocity `[0,0x190,0]`; its descriptor contributes another
`+0x190` Y bias, sprite 0x313, draw scale `0x0100`, radius `0x50`, and lifetime
`0x40` ticks. The source handle is retained and the allocator's success is
ignored. Retail then ORs entity `+0x84` bit 3; the generic bit-31 consumer is a
separate inactive player path, so this latch must not manufacture a second
emitter. The Rust port now reproduces this recurring plume synchronously before
the later solid-contact pass, including RNG consumption when its 200-slot pool
is already full.

The generic solid-contact call graph also rules out several tempting invented
effects. `FUN_00411760` constructs a channel-1 self-damage packet and calls
`FUN_00415040`; positive filtered damage reaches `FUN_00414E90`, and lethal
damage reaches `FUN_00410C10`. Type 46's exact Section-12 header has zero in
all three sound fields used by this chain (`+0x8A` collision, `+0x98` damage,
`+0x90` death), so this player-side path plays no authored sound. The captured
player's type flags are 5, so neither the filtered-zero collision branch
requiring byte `+0x64 & 8` (event `0x17`, text `0xDB`) nor the generic death
branch requiring `+0x64 & 0x20` (text `0xDE`) applies. Its runtime flags also
lack `0x01000000`, excluding the source-type-46 death event 4. Tree-side burn,
destruction, and audio remain a separate static-object response.

A particle that a hit leaves attached to the player (`FUN_004425D0`) adds its
mass, `(256 - age) / 4`, to the player's `+B2` on each update and deals its
damage through the attached-particle packet. `FUN_00412DA0` zeroes `+B2` after
every controlled-player callback, as for any scheduled actor, so retail's
player reads 63, 62, 61 while one particle ages and zero otherwise. These are
the repeated hits of kind -5 that follow a Type76, Type87, Type108, Type122
or Type38 shot on an idle player: 255 hits a particle, of 22 points each in
worlds 24, 31, 42 and 46 and of 10 in world 21.
The port's player starts with `+B2` zero and the controlled-player tick zeroes
it after the craft's callback; before, the unresolved word retired every
particle attached to the player.

Static-route particles (classes 52, 68 and 85, `FUN_00442950`) reach the
player through `FUN_00411180`, not `FUN_00410EB0`. It stamps `+34`, requests
type 46's accepted-hit cue (`+80`) while the player is alive and before
damage, calls the type's `+14` trampoline (`FUN_0040DAC0`, whose style `+28`
hook is null in every Player Control frame), strikes `FUN_00411030` with eight
times the packet's impact sum, then runs checked damage `FUN_00415040`. A
Type122 or Type57 class68 shot therefore deals 5800 to the player
(`[2,6]/[2000,2000]` against type 46's profile), and the class84 particle that
`FUN_00442950` then attaches adds the 255 kind -5 ticks above. Retail's idle
player in world 24 takes its first such hit 510 ticks after the arrival. The
port used to hand these hits to the shared actor owners, which reject the
player, so none of them landed.

<a id="delayed-player-wreck-burst-retail-trace-2026-07-22"></a>

### Player-wreck bursts and sample timing (retail trace, 2026-07-22)

`runtime_re/captures/local/20260722-022105-player-wreck-effects.jsonl` and its
protocol sidecar retain the 19.152-second run: 9,576 main samples, 25,734
particle events and 3,799 audio events. Entity context is sampled at 100 Hz,
while the 200 Hz particle sampler retains distinct stable pool states. The last
sampled living entity is 14640.5527 ms / tick 1979; the first sampled dead entity is
14650.5026 ms / tick 1980 (`health=0`, bit `0x4000`, model 41→67). That timestamp
is an observation bound, not the exact health write or initializer time.

The retained age-zero player-owned groups are:

| Elapsed ms / retail tick | Class 16 / class 18 | Observed allocation |
|---|---|---|
| 14644.0648 / 1980 | 10 / 1 | Eleven recycled slots, before the first sampled dead entity |
| 14764.458 / 1986 | 10 / 1 | Eleven recycled slots, about 114 ms after that entity sample |
| 16654.083 / 2080 | 10 / 1 | Eleven births into an empty pool |

The earlier analysis omitted both recycled groups and inferred a universal
2000-ms timer from the last group. The retained events disprove that inference.
PE `FUN_00447280` calls `FUN_004475F0` at `0044743C` during local Dying-bounce
initialization, then seeds controller+208 with `(rand16>>13)+tick` and publishes
the 3000-ms `0xBB8` dwell. `FUN_004476F0` advances saturated control 7 by `dt/40`;
it has no 2000-ms burst test. Terrain/water `FUN_00447AF0` calls `FUN_004475F0`
on contact only while controller+208 is
strictly below the current signed retail tick, reseeds with `(rand16>>11)+tick`,
and sets signed 8.8 VY=1000. Passive particle groups do not identify the exact
caller; source establishes the initializer and contact policies. Their timing
must never become captured constants in the port.

Reproduce the bounded event census from the repository root:

```powershell
python runtime_re/scripts/summarize-player-wreck-effects.py `
  runtime_re/captures/local/20260722-022105-player-wreck-effects.jsonl `
  --output .tmp/player-wreck-effects-summary.json
```

Static `FUN_004475F0` and the trace agree exactly. The helper reads the active
wreck model's `+0x08` radius (2200 raw in this run), halves it to 1100, and
calls `FUN_00440950`. That function pre-increments the shared 100-vector cursor
for each of at most ten class-16 attempts and stops that loop on the first
allocator rejection. The last captured group uses cursor indices 9 through 18; it
is session state, not a player-specific constant. The normalized position
offsets preserve `FUN_004407D0`'s visible bug: normalized Y is stored into both
Y and Z, while velocity still uses the independent Z direction. The independent
surface tail then attempts class 18 with raw velocity `[0,500,0]` strictly
above sea, or classes 45 then 46 at/below sea. Every accepted record retains
the player handle. The last group's empty pool accepted all eleven; later class-31
births are class 16's ordinary ballistic-trail callback and must not be spawned
as another authored burst.

After particle allocation, `FUN_00440950` consumes one shared RNG word and
submits positional global sound 62 at wrapper rate
`0x10000 + (random16 >> 3)`. `FUN_004475F0` immediately submits the same sound
again at fixed rate `0x10000`. The latter two observed groups each have two
PCM-correlated starts at the same sample; effective mixer rates include resource
and 3D processing. PCM matching alone does not identify a caller or establish
that every start was observed. Type 46's zero Section-12 death-sound field remains
correct: these two source submissions belong to `FUN_004475F0`, separately from
generic damage. The eight-class-9 burst at 14444.590 ms is a separate earlier collision
response. `WorldFx` retains shared cursor/RNG, allocator, surface and duplicate
audio order; the player lifecycle must use source initialization/contact owners
rather than the superseded automatic 2000-ms effect.

## 4. Player model = runtime-assembled hierarchy (0X3XX.OVL Section 8)

- **Hull `player4`** entry #28: 66 verts (type_flags {0:51, 5:4, **8:5**,
  13:6}), 1137 cmd words. The stream contains **45 op-0x0E inline instances,
  26 op-0x5C mount-frame ops, 45 op-0xE6 state ops, and 19 op-0x2B/0x2C
  conditional jumps** keyed on dynamic animation variables (operandA
  0x84/0x85 = callback idx **4/5**; compare constants
  {0,1,2,6,7,8,0xa,0xb, packed 0x400a/0x800a/0xc00a}). Word 4 selects the
  weapon/loadout branches; word 5 selects and morphs the mode-specific hull
  panels. Word 6 separately supplies the authored rotating mount bases.
- The **5 tf-8 lerp verts** (a=0x85 → idx5, effective `t = value/0x10000`) are the
  hover↔VTOL geometry morph in the hull.
- Siblings in the same OVL: `pl4engine` #30 (19v, static), `pl4enginesurround`
  #29 (28v, own 0x5C + 0x0E of `pl4tubegun`), weapon meshes `pl4cannon`/
  `pl4gatgun`/`pl4fmissile`/`pl4gunbarrel`…, `shipgyro` #231 (2v, one textured
  billboard op 0xB8, sprite id 595, **static** size 0x800F/angle 0xA000),
  `shipaura` #232 (26v, 16 tf-8 verts on register #0 — animated glow),
  `play4ded` #54 (wreck, tf-8 idx7).

### Sub-model machinery (new Section 8 semantics)

- **op 0x0E = inline instance** — `FUN_00467410` (game_logic.c:46660):
  snapshots parent render ctx into a child ctx, builds child orientation via
  `FUN_004676c0` (:46761), recursively renders (`FUN_00464e60` :46724),
  saves/restores the transform globals around the child (:46717-46731).
  Orientation code (`code&7`):
  - `== 6` → **copy full 3×3 mount basis from `ctx+0xC4`** (:46768-46778);
  - else → `FUN_00467730` (:46791-46856): **axis permutation** (low 3 bits) +
    per-axis **negation** (bits 0x08/0x10/0x20) of the parent matrix — the
    octahedral 90°-step reorientation set. player4 uses codes 6, 0x10, 0x30…
- **op 0x3C = vertex mount frame** — `FUN_00466cd0` (:46394): resolves 3
  parent vertex slots, builds an orthonormal basis (normalized edge + cross
  products) and writes it to **`ctx+0xC4`** (dword 0x31; :46445-46458) — the
  same slot code-6 instances read. If the mount triangle uses tf-8 morph
  verts, mounted parts physically swing with the morph.
- **op 0x5C = oriented mount frame** — `FUN_00466f80` first calls
  `FUN_00467730` to permute/negate the parent basis using operand 0, then
  optionally calls `FUN_004671f0` with operand 1 as the axis and operand 2 as
  a packed/dynamic angle. Klaus uses this form for its 180° root turn and its
  mirrored/animated wings; its operands are not vertex slots.
- **Dynamic operands** — `FUN_00470700` (:51009) / `FUN_00470840`
  (fgdk_engine.c:1194): operand bits 7+6 → **register file `ctx+0x94`**
  (64×u16 per-entity animation variables, e.g. shipaura reg #0); bit 7 only →
  **callback `(*ctx+0x58)(ctx+0x60, ctx, idx)`**. `FUN_004138F0` obtains the
  per-entity callback pair from the active type record at `+0x78`: pair dword
  0 is copied into draw-request dword 15 and pair dword 1 into dword 16.
  `FUN_00465870` then propagates those values to render context `+0x58/+0x5C`
  (with the separate external-attachment pair at `+0x60/+0x64`). The old
  claim that `0x004FEC90/0x004FEC94/0x004FEC98` supplied this callback was wrong: those are
  the signed global render-direction values consumed by `FUN_00433BD0` and
  copied to render/model state `+0x3C/+0x40/+0x44` by `FUN_00433FA0`. The
  concrete callback idx→value map remains runtime evidence; do not infer
  idx4/idx5 or idx7 meanings merely from the model stream's use of them.
- Entity orientation → matrix: `FUN_00464f90` (:45354-45434) concatenates the
  model 3×3 with the frame matrix into `ctx+0x18`, wires `ctx+0x58/0x60`;
  `FUN_00464e60` (:45286) loads it into the transform globals; `FUN_00465390`
  (:45456) is the top-level entity draw (translation = entity − camera).
- **Fan spin**: no stream-level dynamic billboard angle on the player
  (shipgyro's operands are static); the integrators write per-frame node
  rotations (hover/fly `+8` node ∝ turn; fly rotor node ∝ throttle, see §3).
  Exact node→sub-model routing is runtime-installed; the port should drive a
  spin angle ∝ throttle (both modes; user-visible behavior) and calibrate.

### Doc corrections

- The old "0x081/0x082/0x084 = sub-object begin/end" claim is **wrong** —
  those were 9-bit face-command bases from the superseded 2026-03 pass. In the
  validated 8-bit opcode set, 0x84 is a QUAD face op (mirror 0x88), 0x86 a
  1-word state op; 0x81/0x82 never occur.
- CONTROLS.md hover-mode corrections: UP/DOWN in hover aim the **gun barrel**
  (not fwd/rev thrust — that reading is only true in fly, via tilt); hover
  forward propulsion is the **SPACE throttle** channel. "Guns locked in heli"
  is TRUE for aim (barrel forced to 0), false only for the trigger.
- `+0x194..+0x19c` are pickup/inventory fields (not morph state): +0x194
  reward accumulator, +0x196 active sub-model/weapon slot, +0x197 capability
  bits (bit0 Targetter, bit1 turbo → 1.5× + blur), +0x199 attached-entity count,
  +0x19c attachment refs.
  The port retains both acquired bits across ordinary campaign world
  replacement and clears them at the frontend session reset. Targetter's first
  pickup installs its recovered scan/overlay program. Turbo's first pickup
  drives the exact VTOL force/height policy; its model-side blur presentation
  remains unresolved.

## 5. Port implementation notes

Player = body 0: style 0 (hover) ↔ 1 (fly). Sequence: input → channels
(scales above) → per-mode integrator (§3) → anim state → draw.

Needed pieces (see workstream breakdown in the session log):
1. `models.rs`: parameterize interpretation with live anim variables
   (register file + callback values) so op-0x2B/0x2C jumps, tf-8 lerps, and
   billboards evaluate per frame; with all-zero vars output must stay
   byte-identical (validate_sec8 harness). Implement op-0x3C vertex mount
   basis, op-0x5C oriented mount basis, and op-0x0E child orientation codes
   (permute/negate table + code-6 basis).
2. Renderer: matrix-capable draw (pitch/roll, per-child 3×3), recursive
   instance draw.
3. `v2k-game`: type-46 Hover now decodes A/B/C/D and runs the recovered
   fixed-point steering, lateral correction, propulsion, and lift. Both modes
   share the recovered gravity/underwater, environment-drag, and signed-word
   position tail. VTOL now also runs recovered fixed-point manual lift,
   height-assist, fuel, ceiling attenuation, previous-basis projection, and
    normal type-46 pitch/yaw/bank recurrence. Its oriented authored-sphere
    solid-terrain/seabed response is now wired; the alternate terrain-target
    attitude state and exact contact-presentation callback remain provisional.
    Feed idx4/idx5
   + morph t (the port currently ramps idx5
   0↔0x8000, i.e. t 0↔0.5, on mode change); the read-only
   `capture-hover-model-callback.ps1` trace follows the type-record `+0x78`
   pair so retail callback values and branch-state coupling can be calibrated
   without invoking unknown game code.

## 6. Controller, death and mind-control routines (STATIC)

The controller is the player's `0x5AC`-byte record (`+68` its body, `+74` the
99-dword profile block, `+22C` the Targetter program).

### The controller

| Routine | Does |
| --- | --- |
| `FUN_00442ED0` | creates the local player's controller (0x5AC bytes, from `FUN_0044FA30`): zeroed, no body yet, the Self Righting byte `+20C` = 15 and `+200` the tick; adds its reference-counted records from the tables at `004CDB58` (`FUN_00471510`, some also linked with `FUN_004715E0`) and `004CDBA0` (`FUN_00471280`), restores the profile block (`FUN_00443560`) and links it at the tail of the controller list (`004DE850`); a failure releases what it made, frees it and raises the error |
| `FUN_00443110` | creates a remote player's controller: the same record without the reference-counted records, restored from a profile block (`FUN_00443560`) and linked at the list's tail; the network birth of a Type51 craft (`FUN_00438080`) passes a zeroed profile |
| `FUN_004431C0` | frees a controller: unlinks it, stages its live body (`+68`) for deferred destruction (`FUN_00410B70`) and runs `FUN_0044CF00` on `+22C`, drops each record of both tables, then frees it |
| `FUN_00443AC0` | returns a controller's body handle (`+68`) when that body is live, else error `0x8801` |
| `FUN_00444330` | sets (argument 0) or clears (nonzero) checked-damage admission `0x8000` on the controller's body, and through `FUN_0040EAB0` on each live attached entity of its list `+220` that lacks `0x4000` |
| `FUN_004382E0` | removes a body (from the frontend init `FUN_0042B230`): a Type51 craft first frees its controller (`+88`, `FUN_004431C0`), then the body is flagged for the deferred sweep (`FUN_0040D750`) |
| `FUN_00446530` | installs the Player Control task (from the style initializer `FUN_004464F0`): without a controller (error `0x8802`) does nothing; otherwise stores the movement style in controller `+86`, builds the task around the per-frame update `FUN_00446640` (`FUN_00401020`, `FUN_0040A7A0`), and on a craft whose description has `+20` set stores 1 in its first record's `+42` (`FUN_0041B9B0`) |
| `FUN_00447F70` | applies the controller's staged start to a newly created player body (from `FUN_00451AF0`): empties the list `+220`, then by the flags at `+290` copies the position (bit 2, `+294` to `+96`), velocity (bit 4, `+29A` to `+9C`) and heading, pitch and roll (bit 8, `+2A0` to `+A2`), sets full health 40000 (bit 1), and rebuilds the basis (`FUN_00413F70`) |
| `FUN_00446BD0` | the beam-in collection: walks the live entity list, letting `FUN_00446C80` keep the nearest eligible candidate (an error from it ends the walk), then attaches the chosen one to the player (`FUN_00443B50`) |
| `FUN_00421590` | the player craft's draw callback: the default draw `FUN_004138F0`; in a network game, a remote craft gets its name tag from the slot table `004FE7A0` drawn above it (`FUN_00470A70`, queued through `FUN_00421840`/`FUN_004218A0`); then the lock reticle `FUN_00421230` while a lock runs |
| `FUN_00424480` | the Targetter's launch preview (from `FUN_0044D0F0`): builds the player's launch request for its emitter (the method class from `FUN_0044EA60`, pitched by the weapon's elevation word unless method 5) and passes it to `FUN_0044E770`; error `0xA200` without an emitter |

### Passive Player

| Routine | Does |
| --- | --- |
| `FUN_00446F30` | installs the Passive Player (class 66) task around its per-frame update `FUN_00446FC0` (`FUN_00401020`, `FUN_0040A7A0`) |
| `FUN_00446FC0` | the Passive Player's per-frame update, a craft with no controls: spins the model's two fan channels toward full when its description's `+44` is set; applies lift with the cargo mass (`FUN_004185C0`, `FUN_0041F1C0`) and, on a detailed body, its effect draw (`FUN_00440E80`); applies drag (`FUN_0041EB50`); and below 20000 health on a detailed body emits smoke behind it at random (`FUN_00441670`, a 1-in-max(2, health >> 13) chance), setting `+84` bit 8 |

### Death

| Routine | Does |
| --- | --- |
| `FUN_004478E0` | Player Death's second style initializer: without a controller (error `0x8802`) only stages the body for deferred destruction; otherwise releases its task slots (`FUN_0040A860`), runs the death of each entity on the controller's list `+220` (`FUN_00410C10`), empties the list (`FUN_00414AA0`) and stages the body (`FUN_00410B70`) |
| `FUN_00447590` | drops all of a dying player's cargo: pops the body's Sub-J rows one by one (`FUN_00418500`) until none is left |
| `FUN_00447750` | places one of a dying network player's Type61 power-ups (operation and amount in `+20`) at a random point around the body (x and z within 0x200, y up to 0x1FF above), kept between 0x80 above the ground and 0x800 above the higher of ground and sea, and creates it through the network birth (`FUN_00438080`) |
| `FUN_00450980` | the player's death, from the gameplay frame (`FUN_0044FFA0`) once the body is gone: clears the message queue (`FUN_00437F30`), takes the dying controller's snapshot (`FUN_00443260`), restores the checkpoint state into the session (`FUN_00448E50`, in an error scope) and the world's control words (`FUN_0042ECC0`, then bit 4 with `FUN_0042EEE0`), keeps and re-applies the cheats (`+1C4`, `FUN_0044F830`), sets health 40000 (`+50`), carries one life fewer (`+158`, not below zero) and the snapshot's other fields over (all 64 dwords at `+54` in single play, two in network play), and refills the cargo list `+160` from the snapshot without types 7-9, 78, 79, 86, 90, 91, 95 and 116, zeroing every second slot after them up to the capacity `+15D` |

The port runs `FUN_00447590` for the craft's hold inside the death, before the
burst: each row takes the drop key's `FUN_00443D30` path (a Type93, the
release, the link, sound 8) from the craft's matrix. A craft whose controller
drives a possessed body drops nothing (`FUN_00443AF0` fails first).

The respawned body is built (`FUN_004438A0`) at the controller's stored pose:
at `0x450286`, after every tick, `FUN_00443260` -> `FUN_00443440` copies the
craft's position, velocity, attitude and hull into controller `+0x74`..`+0x8C`,
the wreck's too, until the expiry tick's sweep frees it (the lab's Level 1
craft killed at pass 1119 respawns at 1269 from its pass-1268 pose,
(19708, -646, 14383)); the record carries that pose's velocity and attitude
too, which `FUN_004104B0` copies before the constructor. `FUN_00443560` then
gives the body the checkpoint's pose, the craft's pose as the world was
entered, before the arrival lift (Level 1: (19712, -500, 14848) at rest; world
18 reached by Skip to World: (19708, -604, 13935) moving at (2, 10, -129),
pitch 251, roll -12). It is not the session's own
`+0x38`, which `0x451800` saves after the lift. `FUN_00451C00` then clears and
recomputes both surface bits there (`0x451C4C`, `0x451CC3`) and lifts the body
0x200 above the ground. What the constructor took from the stored cell stays:
its terrain type's infected-model bit (`0x2000`). A network re-entry draws its
arrival (`0x451B44` X, `0x451B4D` Z) after the body's construction words and
replaces only the checkpoint's position (the same lab with the network flag
`004F741C` forced for the respawn tick). The port keeps both poses and does
the same, and gives the craft's own pitch and roll words the new body's.

A world's load builds its player the same way, before `FUN_0042E570` swaps
the map slot (`FUN_004438A0` -> `FUN_00438080` -> `FUN_0040D720` ->
`FUN_004104B0`). The constructor therefore reads the outgoing world's map, with
that world's wave flag, at the controller's pose, and an empty slot after the
frontend, which frees the map and copies the boot record back over the
controller. Lab `g128-newgame-skip18` and `g128-skip18-zone`: New Game builds
Level 1's player on Intro2's map (slot 37) at (19712, -500, 14848); Skip to
world 18 builds it on Level 1's map (slot 0, sea -847, cell floor -896) at
(19708, -604, 13935); a Load from the frontend, cold or after a demo
(`g128-load-cold`, `g128-load-after-demo`), finds slot 0 empty. `FUN_00451C00`
classifies the surface again on the new map (world 18: fully below), so what
the outgoing map decides is the cell's terrain-type bit. The port keeps the
outgoing map until the player is built.

The new body is at the tail of the live list, so its terrain, water and
static phases (`FUN_00411AD0`) come at its place there. A retail lab respawn
on world 18 (an Extra Life from the Repairs cheat, Skip to World, then
LSHIFT+D) re-enters at (19708, -210, 13935) moving at (2, 10, -129), pitch 251,
roll -12, and its first tick sets the above-surface bit (`0x400000`). A death
landing before the craft's visit in its frame (LSHIFT+D's does, from the key
callbacks) has retail's visit (`FUN_0040E870`) charge the 150-tick wreck clock
in that same frame; the port's visit does the same, and a port run matches the
lab's respawn tick for tick for 520 ticks (position, velocity, pitch and roll).

`FUN_00451C00` runs whole there, as at a world's load. Its hold is the
controller's last packing: `FUN_00443260` packs only while a body exists, and
the death has dropped the hold, so it is normally empty. A world-style-6 world
builds and attaches a fresh ballast (Type 68) when the attached mass is under
200: the lab's world-22 craft, killed carrying its ballast, respawns with a new
one (one random word, from `0x4256CF`), and the dropped one stays where it
fell. The owned-object list is empty (`FUN_00450980` clears `+184`). The port
keeps the last packing after every tick and runs the same step.

### Mind control

| Routine | Does |
| --- | --- |
| `FUN_00421800` | starts the lock search (mode 1), with zero mode time and angle, when idle or more than 1 s into the current mode; reached from the projectile launch `FUN_0044E770`, which drains the craft's queued shots at its draw |
| `FUN_00420C60` | advances the player's mind-control lock, from `FUN_00420A50` at the end of the mode controller and only outside network play (`004F741C`): adds the frame's microseconds to the mode time and sets the reticle word `+44` to `((time >> 10) * 0x600) / 0x5B8`, at most `0x600`; a dying or dead shooter ends it; searching (mode 1) turns the angle `+48` by `((dt >> 6) * 0x600) / 0x5B8D` and below 1.5 s of mode time runs `FUN_00420E00`, whose find zeroes the locked time and locks (mode 2), and at 1.5 s ends; locked turns the angle by `((dt >> 6) * -0x600) / 0xB71B`, falls back to searching (keeping the mode time) when `FUN_00421070` fails, and otherwise adds the frame to the locked time `+40` and past 1 s ends the lock and takes control of the target through `FUN_004480E0`; the angle is folded into `0..=0x80`, and only an end zeroes the mode time |
| `FUN_00420E00` | the lock's search over the live list: a body with capability bit 3, not the shooter, neither dying nor dead, without a recent relation with the shooter (`FUN_00411A20`), admitted (`0x8000`) and solid (no `0x8000000`), whose octagonal distance (`FUN_00425370`) is below 4/3 of the reticle word; its offset on the shooter's matrix rows must have a forward part over `0x100` and each lateral part under half of it; the lowest forward plus twice the lateral parts wins (the first in list order on a tie) and is stored in `+3C` |
| `FUN_00421070` | keeps a lock while the target lives, lies within four reticle words, and stays ahead (forward part over `0x80` with neither lateral part larger) |
| `FUN_00421230` | draws the lock reticle: instances of global model 76 every `0x80` from the angle `+48`, with the frame callback `FUN_00421570` (selector 0 the world clock, 1 the instance's size word); searching, along the craft's forward row out to the reticle word, size `0x14` and 0 for the instance whose next step passes the end; locked, along the normalized line to the target with a matrix built on it, out to the distance (stored in `+44`) plus the target model's radius (`+08`), size `0x14` up to the sphere and then `sqrt(r^2 - t^2) * 0xFFFF / 1024`, `t` the next step past the distance. Each instance takes the root test (`FUN_00465840` at `0x421545`, skipping a rejected one); the port gates each with the wrapped origin plus model 76's radius |
| `FUN_004480E0` | the mind-control takeover (from `FUN_00420C60`): gives the target Type46's behavior source (`+D0`) and the controller (`+88`), gives the old body Type88's, points the controller at the target (`+68`, the old body at `+6C`), reinstalls both behaviors (`FUN_0040AC60`), clears the old body's Sub-G attitude flag and weapon fire-enable word (`FUN_0041B9B0`, `FUN_00424F10`, by the old body's type description `+20` and `+18`), records the target in the session (`FUN_00456770`), and holds controller `+70` at 60000 (500 when the install failed) |

| `FUN_00446D70` | ends a takeover (controller `+70` reaching zero in `FUN_00446640`, or its old body dying): the old body (`+6C`) gets Type46's behavior source and the controller back, the target loses both, and the two handles swap back; when both behaviors reinstall, a released Type98 only moves the session's view to the craft, any other target leaves a Type98 MindBall at it (`FUN_00409950`) that flies to the craft and hands the view back when it ends (`FUN_00409420`); a failed reinstall swaps the handles back and retries in 500 ms. The target's reinstall has no source (`FUN_0040AC60` with null): a living body's weighted choice of its own behaviors, a dying one's alternate (`FUN_00425660`, no selector word) |
| `FUN_00448760` | a Hive swallowing the possessed body sets controller `+70` to 1 when it is nonzero, so control returns on the next Player Control frame; its only caller is a dying Hive's mouth walk in `FUN_0041BEB0` (see [the Hive's mouth](HIVE_WRECK.md#the-mouth-walk)) |
| `FUN_004442B0` | TAB from the reader: while the craft waits at controller `+6C` (a possessed body), `+70` becomes 1 and the next Player Control visit releases the body; otherwise `+20D` asks for the style's TAB style. The reader runs after the visit's `+70` test, so the release comes one visit after the key |
| `FUN_00447280` | the Player Control styles' dying alternate (class 25), installed when a body with Type46's behavior source dies (`FUN_00410C10` -> `FUN_0040DB80`, whose Player Control styles have no `+2C` cleanup): drops every row of the body's hold (`FUN_00447590`), bursts it (`FUN_004475F0`), then, when controller `+6C` holds a live body (the craft of a possessed body), releases it (`FUN_00446D70`) and returns; otherwise the craft's own death (text `CA`/`D9`, the `+208` latch seed and the 3000 ms Dying bounce wreck) |
| `FUN_004475F0` | the wreck burst at a body: `FUN_00440950` with kind 10, its source extent half the radius of the model the state selects (`+A8..+AE` by `0x2000`/`0x4000`), and sound `0x3E` |
| `FUN_00446F30` | installs Passive Player (`FUN_00446FC0`), the Passive mode style (`0x4CD8F8`): no TAB style, the Hovering style's environment mask `0x10010`, pair hook `FUN_00447D70` and static hook `FUN_00447C90` |
| `FUN_00409950` | a released body leaves a MindBall: the network birth (`FUN_00438080`) of a Type98 at the body with no velocity or angles, whose `+88` words are the body and the craft; the ball's type draw becomes `FUN_004097A0`, `+60` the craft |
| `FUN_00409320`, `FUN_004093B0` | the MindBall task and its 0x24-byte record, copied from the birth's words (body, craft, then the birth frame's unwritten stack, with the phase `+14` at -1) |
| `FUN_00409460` | the MindBall's flight: a craft gone ends it (`FUN_00410C10`); phase 0 (500 ms) holds it on the body, phase 1 (500 ms) raises it `t >> 4` from where it was, phase 2 (the octagonal distance times 256 plus 250000 us) brings it from that offset to the craft, `t >> 5` high, never under the bilinear ground, phase 3 (500 ms) holds it `0x800 - (t >> 5)` over the craft, then it dies; `t` is the phase's elapsed time times 64 over its length `>> 10`, at most `0xFFFF`, and `+20` the fade (`t / 2`, `(t + 0x10000) / 2`, none, `0xFFFF - t`) |
| `FUN_00409420` | the MindBall's end: the session follows the craft (`+04`) again and the record is freed |
| `FUN_004097A0` | the MindBall's draw: the process-global spin `0x004DAEDC` grows by the frame's microseconds over 32; eight instances of global model 243 with the frame callback `FUN_00421570`, each turning the ball's matrix once more by the spin about its lateral axis (`FUN_00457A90`) and twice it about its forward axis (`FUN_00457DD0`), the first four of size `0xFFFF - fade`, the next four `0xFFFF - (fade >> 3)`. The spin advances at entry; each ring of four takes the root test (`FUN_00465840` at `0x4098D7`/`0x409929`, a reject ending the whole draw); all eight share the ball's wrapped origin, so the port advances the spin then gates the draw once with model 243's radius (this census-missing function starts at `0x4097A0`, inside the `0x409775-0x409950` gap) |

The Possession Ray is weapon selector `0x1B` (Cheats -> Weapons code
`0x3E71B`): infinite, 400 ms cadence, no sound, no auxiliary command. Its
`0x004D02C0` row `{0, 1000, 0, 0}` names neither a particle nor a body, so
`FUN_0044E770` only starts the lock (`FUN_00421800`) on the shooter. The lock
record is the shooter body's component `+0x38`: mode `+34`, mode time `+38`,
target `+3C`, locked time `+40`, reticle size `+44` and angle `+48`.

**Port status: the takeover, control, release, MindBall, the body's loss,
TAB, the cargo keys, Passive Player's smoke, the Hive's swallow and the shots
and blasts that reach the possessed body, its pairs with bodies other
than the craft, and the craft's pairs with bodies other than weapons,
sharks and `0xC00` carriers, are ported for Types 2, 12, 16, 17, 18, 26, 28,
30, 31, 32, 33, 38, 40, 47, 53, 58, 71, 73, 76, 77, 94, 109, 119, 122, 127, 128
and 129, empty-handed or carrying the body they captured; other targets and the craft's
pairs with weapons, sharks and `0xC00` carriers are held.** Selector `0x1B` fires on its 400 ms cadence with no sound
(`FUN_00424650` skips a zero sound) and the A/B gun phase of any weapon; each
launch, drained at the craft's draw, starts the lock. The lock's advance,
search, hold test and reticle run as retail's: the retail lab's Level 1 lock
(the craft placed 1200 behind a Type17 at 20 ms passes, the ray fired once)
is reproduced pass for pass, from the 1.04 s search through the 1 s lock to
the takeover. The event log's `player` line carries the record while it runs
(`mind_control_lock`: mode, mode time, target id, locked time, reticle,
angle).

The lock advances at the tail of the craft's visit (`FUN_00446640`), which
runs at the craft's place in `FUN_00413500`'s walk, after the integrator,
the surface bursts (`FUN_00440E80`) and before the fire (`FUN_00444FA0`): it
reads the craft's new matrix, the bodies before the craft after their visits
and those after it before theirs. A takeover replaces the target's behavior;
a target further on has its first Player Control visit at its own place in the
same walk, one the walk already passed has it on the next frame.

The visit ends with the integrator (the hover lift's own ground clamp is
part of it) and `FUN_00412DA0`'s cargo pose. The craft's terrain
(`FUN_00412870`), water (`FUN_004129B0`) and static-object phases run later,
in `FUN_00411A80`'s contact walk at the craft's place, before its pairs: the
retail lab's Level 1 flight (189 ticks) had every craft terrain and water
phase inside that walk's visit of the craft and none inside its
`FUN_00446640`. The static damage programs, the eye and the particles of
that frame therefore see the craft before its contacts move it, and a ground
impact that kills the craft comes after that frame's lock and fire.

The takeover (`FUN_004480E0`) draws one word for each behavior source it
installs (`FUN_00425680`: the target's, then the craft's), installs Player
Control's context on the target (`FUN_0040ABB0` reuses it for the Hovering
style from Type46's list, keeping its target and auxiliary words), clears
the target's three task slots in the Hovering style initializer's order
(`FUN_004464F0`) and holds the 60000 ms countdown. The task scheduler then
owns the possessed body: the controller words, whether its own owner was the
native one, and its own context, which the release puts back before its
reinstall (retail clears the body's `+D0` to its type's list there). A possessed Type17 runs
Player Control in the craft's phase of the frame: the Hovering style's turn
word turns it by `turn * 0x34 / 64` (Sub-D, `FUN_00420360`, writing its rate
and step), the `FUN_0040E640` attitude runs from its previous matrix, then
Sub-C lift, Sub-B and, with the throttle held, Sub-A (whose direction word
takes the throttle's sign) through that matrix, its Sub-H steps, and the
common tail runs with the style's environment mask `0x10010` over the type's
`0x39`: basis rebuild, gravity, drag and motion. The retail lab's possession
(the throttle held a second, then a left turn) is matched by a retail-backed
test: from retail's entry state, each of 301 Player Control visits lands on
retail's next entry except where a contact moves the body (one pass of the
later contact walk, and the static contacts, whose responses depend on the
legs' Sub-H frames the capture does not hold). That walk resolves a possessed
body in `FUN_00411AD0`'s order: ground and water first (state bit `0x10000`),
then buildings and objects (`FUN_00412CF0`), then pairs. The craft runs Passive Player:
no reader, lock, weapon or warnings; its fan channels ease toward full and it
keeps the Hover tail without Sub-A; under 20000 health at its entry one
shared word gives a 1-in-`health >> 13` chance (at least 2) of Player
Control's plume behind it (`FUN_00441670`). The session's followed body is
the possessed body, so the chase camera follows it.

**A craft left behind.** When the possessed body goes without a death and the
player has a spare craft, `FUN_00450980` builds the new craft at the entry and
ends nothing on the old one: it keeps its Passive Player task and the
controller's `+6C` still names it (`+68` is the new craft). The lab (Level 1,
the body removed at pass 2100) shows the old craft losing its detail bits on
its next visit and running on from there: `FUN_00412DA0`'s random gate (`+6C`,
span 125000) skips most ticks and hands the time it saved to the next visit,
where Passive Player's lift, lateral step and the Hover tail run with that
longer step; between visits the craft does not move. `FUN_00411A80` walks it
every tick, and its ground, water and static phases run on the ticks where
its scan gate (`+70`) is zero. Nothing of the controller reaches it:
`FUN_00443AF0` fails for a body that is not the controller's `+68`, so the
static hook `FUN_00447C90` and the pickups of `FUN_00427E20` (`FUN_004464B0`'s
operations) do nothing for it. The port runs the same update on the craft
left behind, with its own fan channels, attitude words and hull, and puts the
controller's craft behind the same gate (which passes every tick while the
craft is in view).

**TAB after such a respawn.** `FUN_004442B0` finds the old craft alive at
`+6C` and sets `+70` to 1 instead of asking for the mode change. The new
craft's next Player Control visit (`FUN_00446640`) counts it down and returns
through `FUN_00446D70`, before its forces: the old craft takes Type46's
source and the controller back, the new craft loses both, each reinstalls
(one selector word each, the old craft's first), `+68` is the old craft and
`+6C` is empty, and a MindBall is born at the new craft for the old one
(`FUN_00409950`), which the session follows. The new craft keeps Player
Control, whose entry lookup now fails: from that visit on it runs only the
Hover tail (the lab's craft falls 28 a tick with its attitude words
unchanged). The old craft is the player's again and runs Player Control at
the gate's pace until the view reaches it. With no live craft at `+6C` TAB
is the mode change as before.

The lab's 587 single steps of each run (the port's craft set to the lab's
state and visit schedule every tick) match in position, velocity and
attitude once the port's terrain has the lab's cell (152,159): there the
possessed body had run into a kind-9 object at pass 2092 and
`FUN_00427B20` had swapped it for its wrecked model (cell flag bit 3), which
has no collision. The static scan itself (`FUN_00411AD0`'s tile box,
`FUN_00427100`) agrees.

**Damage, death and end of a craft the controller left.** A hit reaches it
as any craft's: `FUN_00415040` filters the packet through Type46's table (the
lab's primary shot takes 1800), and the craft's modifier `FUN_004484A0` fails
`FUN_00443AF0` and skips its feedback and its walk of the hold, leaving only
its hull cue. `FUN_00414E90` lowers the craft's own health (`+30`), and at
zero `FUN_00410C10` sets the dying bit and wreck model (`0x4000`) and calls
the death constructor `FUN_00447280`, which fails the same lookup (`0x8802`)
and skips everything of the controller's: no drop of the hold
(`FUN_00447590`), no burst (`FUN_004475F0`), no sound, no burst clock
(`+208`). It only clears task words 2 and 1 and installs the 3000 ms Dying
task. A later hit on the wreck does nothing. The wreck keeps its attitude
words and bounces at the gate's pace (`FUN_00447AF0` writes its upward speed
with no burst), the Dying task takes the time of each visit, and at the first
visit past 3000 ms the "Dead:" initializer (`FUN_004478E0`) fails the lookup
too and only stages the body: no life is lost and `FUN_00450980` does not
run. The lab's wreck (killed at pass 2210) ends at pass 2360.

**TAB to a wreck.** `FUN_004442B0` and `FUN_00446640` read the craft's
record, not its health, so the release runs. `FUN_0040AC60` on a body with the
dying bit (`FUN_00416460`) installs the style's Dying entry instead of picking
one (`FUN_00425660`, no selector word), which runs `FUN_00447280` again, now
with the controller: the hold's drop, the burst and its sound, the death
sound, the burst clock and a new 3000 ms. The craft the controller leaves
still picks its style (one word) and the MindBall is born. When the wreck
ends (150 passes after the release in the lab) the player dies with it:
`FUN_00450980` builds the next craft, the MindBall dies on the next pass and
the craft the controller left stays in the world. A wreck that ended earlier
in the very pass of the release is only staged, so the release runs the same
way and `FUN_00450980` follows in that pass.

**Its pairs.** `FUN_00447D70` on a craft that is not the controller's
returns `0x4C20C0` against a body without `0xC00`, as for the craft that
waits during a possession: as the subject it skips the other body's hook, the
response and the collision damage run, and its pair pass ends. The lab's
contact with the player's new craft pushes both apart (68 units each on the
first pass) with no damage.

The port keeps a craft's hull in the body's own words, gives each craft left
behind its own wreck timer, and runs the death constructor with or without
the controller as above. The lab's single steps match the port's: 248 for
the shots, the death and the end, 188 for TAB to a wreck up to the player's
death, and 489 for each craft of the contact.

State bits `0x20` and `0x40` on a craft are the peer builder's dirty bits
(`FUN_00412DA0`'s motion sets `0x20` when it moves a body, `FUN_00420A50`
sets `0x40` while the throttle word is set, and `FUN_00417240` reads both);
the port keeps neither in the state word.

A static-model contact runs `FUN_00412CF0` in its order: the type's contact
sound (`+8A`, none for a Type17), the style's `+1C` hook `FUN_00447C90` (the
controller's force feedback for an inward speed over `0x200`, and
`FUN_00427B20`'s destruction of a touched kind-9 object), `FUN_00411760`'s
response, then its collision packet to the touched object's cell and to the
body (`FUN_00415040`).

The reader's keys act through the controller on the possessed body: C and D
set the `+20E` countdown, which then runs on the body's Player Control visit
(a collect does nothing for a body without capability bit 0; a drop pops the
body's hold, `FUN_00446D30`), E turns the body's hold (`FUN_004442E0`), the
weapon keys need a callback word in its Sub-E (`FUN_00444180`; no armed type
binds one, so they do nothing), and TAB releases the body on the following
visit (`FUN_004442B0`).

**A possessed armed body fires.** `FUN_00446640` puts its Sub-E in direct mode
(`FUN_00424F10`) and `FUN_00444CF0` ends in `FUN_00444FA0`, after Sub-A: the
controller's slot 0 (the infinite default gun, whatever the craft had
selected) gives the repeat interval and the 888-shot budget, the reader's
held-fire time accumulates, and `FUN_00424650` queues one shot of the body's
own method per interval along its forward axis, with its own Sub-E sound. The
armed types bind no barrel or gun joint words, so the aim does not elevate.
The drain launches them like its own shots. The slot reads back 888 less the
visit's shots. Nothing clears direct mode at the release (`FUN_00424F10`'s
clearing call is the takeover's, on the craft), so by the code a released body
never fires again: its Aim task reaches `FUN_00424650` with no held time. The
retail lab flew Types 16 (world 18), 18 (16), 58 (14), 76 and 77 (26), 94 and
122 (24) with the fire key, thrust and both turns. A retail-backed test matches
327 visits of each and the velocity of all 17 shots of each exactly (but for
one visit each of Types 94 and 122, after which retail's later damage moved the
body). Their spawn points are within 8 raw units: retail stamps a drawn body's
muzzle through the camera view.

The possessed body's pairs take Player Control's pair hook, `FUN_00447D70`
(every Player Control style's `+18`). A Type17 lacks capability bit 0, so
the hook's pickup branch is the one it reaches, and against a body it cannot
pick up (no capability `0xC00`, dying, a zero state word, or a full hold) it
returns null: the pair takes the walk's general visit, in either seat, with
both task chains (Player Control's task, built by `FUN_00446530`, has a
null contact hook), the mass-weighted response and the collision damage,
whose lethal hit runs the body's death and so its release inside the walk.
The body walks its successors after its Player Control visit, where its
static response already ran. A possessed captor's pairs leave the captor
lane, whose Capture People hook it no longer has. A retail-backed test runs
this on world 14's captor against its gunner.

A native captor possessed while it carries keeps the captured body in its
row: `FUN_0040AC60` installs Player Control through `FUN_00438340` and
`FUN_0040C6B0`, which run no callback of the old style, so Capture People's
`FUN_0040D040` is not reached. Player Control's lift and the common tail's
gravity read the hold's mass (`FUN_004185C0`), and the common tail hangs the
body at the row's slot (`FUN_00418640`, from the pre-integration origin and
the rebuilt basis). The drop key's `FUN_00446D30` and the death's
`FUN_00447590` pop the row through `FUN_00418500`, whose first row callback
for a captured body is CAD0 (`FUN_0040CAD0`: `FUN_00416750` with the
captor), so the body is set down where it hangs; no Capture root follows.
The death drops the hold before its burst and release. Retail-backed tests
run this on world 14's captor and its captured Type9.

Shots and blasts reach the possessed body through that owner, and none
runs a behavior hook: every Player Control style has null `+20`, `+24` and
`+28` words, so the common vtable's `FUN_0040DAC0`, `FUN_0040DA00` and
`FUN_0040DA60` only pass on. A particle takes `FUN_00410EB0` (the last-hit
tick `+34`) or `FUN_00411250`/`FUN_00411320` (the infect or cure model
switch and cue), then `FUN_00411030`'s impulse and `FUN_00415040`'s checked
damage, then the primary hit's suffix (the accepted-hit sound unless dying,
and capability bit 3's class 5 particle at the model's front). A blast
(`FUN_00414AE0`) admits it, adds its impulse and delivers through
`FUN_00415040` or `FUN_00414E10` as for any body. A lethal one runs the
body's death inside the damage call, which releases it as below; the
session's MindBall flight then starts at the next possession visit.

`FUN_00411AD0` never rereads the body between its phases. A flyer or swimmer
killed by the ground hit (or by `FUN_00448280`'s lava packet) is released
inside that damage call, and the walk goes on with it under the style its
release installed, with the entry model and entry flags: the water phase (only
a class11 tumble holds a `+14` hook, which explodes it), the building contact
(`FUN_00412CF0`; the tumble's `+1C` explodes it, the other dying styles hold
null, so there is no force feedback and no `FUN_00427B20`) and then its pairs.
A body killed by the building contact itself takes its pairs too. The retail
lab drove a possessed Type55 (world 19), Type126 (25) and Type41 (22) into the
ground beside a building with one health left, and a retail-backed test lands
on retail's positions; the Type41 takes the building contact while dying.

The body's loss takes retail's two paths, both seen in the retail lab (the
Level 1 possession above):

- Its death (a lethal `FUN_00414E90` at pass 2100): `FUN_00410C10` gives the
  body health 0, the dying bit and its death sound, and `FUN_0040DB80`
  installs its Type46 source while dying, whose alternate initializer
  `FUN_00447280` bursts the body (`FUN_004475F0`) and releases it: the craft
  takes its controller and a selector word, the body its own dying alternate
  (a Type17's class 12), and a MindBall is born at it, all inside the damage
  call. The player plays on. A retail-backed test runs this death on a world
  13 Type17.
- Its removal without a death (the lab's direct `FUN_00410B70` at pass
  2100): the controller has no body at the frame's end, and `FUN_0044FFA0`
  runs `FUN_00450980`, the player's death, at the next tick, as at the end of
  the craft's own Dying bounce: the cheats sound again, then a spare craft
  respawns, else the frontend. `FUN_00443440` keeps the possessed body's last
  pose at `+74`. With two spare craft (lab `g119-vanish-lives2`) the lives
  byte falls to 1 and a new craft (`04950001`) stands at the world's entry
  pose, (19712, -256, 14848) at rest, then -257 and -259 as it settles;
  session `+2A8` follows it. The craft that waited at `+6C` stays in the world
  (`04BE0001` still resolves at pass 2390) and `+6C` keeps naming it, `+70`
  zero. The same pass rebuilds the view for the new craft as a world's load
  does (`FUN_00451710`: `FUN_0040F390`, then `FUN_0040ED10` with no stick
  words), so the focus spring `0x004DAF18` reads (19712, -223, 14841) at rest
  at pass 2101 and that pass's draw gives the new craft both detail bits
  (state `0x06478805`): `FUN_00412DA0` does not gate its first visit. The port
  respawns the same way, rebuilds the view before that tick's draw and keeps
  the old craft, which runs on as a craft its controller left; the new
  craft's words match the lab on all 598 passes from 2101.

At zero, or after TAB, the release (`FUN_00446D70`) draws the craft's
behavior word, gives the Type17 its own behavior again (the native owner's
`FUN_0040C690` path in any world, the fresh Level 1 owner's choice among
Follow Beacons, Capture People and Run Away there), and leaves a Type98
MindBall at the body, born with its behavior word and its Sub-A word. The
ball flies to the craft as `FUN_00409460` says; a retail-backed record of the
lab's 140 visits is matched pass for pass, position and record. Its draw is
`FUN_004097A0`'s eight rings of model 243. The session follows it until its
end, then the craft.

A body that still carries at the release keeps its row: `FUN_0040AC60` is the
plain weighted choice and never looks at the hold, and `FUN_00418640` poses
the row in every component pass of the carrier, whatever its style. Only
Capture People's variants 2-5 drop on death (`FUN_0040D040`); any other style
keeps the row through dying, so the corpse still holds the captive, and the
sweep's component free (`FUN_0040A620` to `FUN_004183D0`) runs the row's
second callback, `FUN_00443D10`: the captive is released and destroyed with
it. A retail-backed test runs this on world 14's captor.

A dying Hive's mouth releases a possessed body that falls into it
(`FUN_00448760`) and swallows any other body: see
[the Hive's mouth](HIVE_WRECK.md#the-mouth-walk).

**Types 26, 28, 53 and 73.** These bodies take the same Player Control as a
Type17's; only the type's own words and parts differ (Sub-D turns them by
their own divisor; Type26 has no hold, Type73 neither a hold nor Sub-H legs).
The retail lab flew world 21's Type28, world 14's Type53 and world 18's
Type26 and Type73 through the throttle, both turns and the throttle with a
turn, and retail-backed tests match them visit for visit (397, 219, 397 and
398 visits; the Type53 then runs into another body). Types 26 and 28 hold
`0x400` in `+C0`, which the Hovering style keeps, so `FUN_0040D920` still
crushes what they touch (`FUN_0040D9B0`: 40000 to the cell) ahead of
`FUN_00447C90`: the captured Type26 loses the object it walked into after 25
visits. The release gives each its own weighted choice and its native owner
back. A lethal hit gives Types 26, 28 and 53 their class-12 death; a Type73
keeps its `416820` damage modifier while possessed, so it splits first and
then takes its class-2 quiet death (`FUN_0040C470`).

**Swimmers (Types 19, 20, 21, 25, 37 and 117).** A swimmer has Sub-D and
Sub-F, some also Sub-B, Sub-E or Sub-K, and neither Sub-C nor Sub-I. Its first
possessed visit is the hover integrator, which turns it, runs Sub-B and any
fire, finds no lift and asks for the TAB hook (`+20D`, `FUN_00447970`):
`FUN_0040C6B0` installs Player Control's second style (`0x4CD988`) and the
swim step does not run. Every later visit is `FUN_00445310`: Sub-D turns
heading and roll together, Sub-F leaves nothing else to run (no lift, no
Sub-B, no drive, so the throttle does nothing), and the fire tail follows.
Player Control then eases Sub-F's turn word (`+= (step - word) >> 4`) and
Sub-K's (`>> 2`) toward Sub-D's step, poses Sub-K and runs the swim step
(`FUN_004236D0`), which propels and poses the body on its own record. The
second style has no environment masks and clears `0x10010`, so the flight has
no terrain attitude, and the reader's Absolute joystick steers as for a flyer
(controller `+86`). Gravity stays off (`+C0` bit 2) and Types 20, 21, 25 and
37 take the wind drag (bit 3). Types 19 and 117 fire method 20 (sound 70, and
silent on 117), Type21 method 24; 20, 25 and 37 are unarmed. The takeover
keeps the swim record the fish's own task had running. The retail lab flew
each (world 22, Type117 in world 23) with fire, thrust and both turns, and a
retail-backed test matches every visit's pose, velocity, angles, swim record
and shots (about 470 visits each). The release gives the fish its own
weighted choice and its owner back. Types 19 and 20 die by class 1 and Type117
by class 63; Types 21, 25 and 37 take their class-12 flip under the fish
owner.

**Flyers (Types 5, 10, 11, 13, 14, 15, 29, 39, 41, 55, 57, 80, 81, 87, 108
and 126).** A flyer has Sub-D and Sub-G and no Sub-C. Its first possessed visit is
the hover integrator (`FUN_00444CF0`), which switches to the flight style as a
swimmer's does. Every later visit is `FUN_00445310`: Sub-D turns heading and
roll together; with fuel left the lift is the altitude assist plus the
throttle's share, the craft's fuel burns (`FUN_00445A40`), Sub-G takes the lift
in `+34` and runs (`FUN_0041A690`), and the low-fuel warning follows; dry,
sound `0x31` and the fuel-empty message send the body back to the hover style.
The fire tail follows (`FUN_00444F60`). Every Player Control install sets
Sub-G byte `+0x42`, which turns its terrain attitude off and which no release
clears. A shot appended by a body with capability bit 3 and state bit
`0x04000000` sets Sub-G `+30` to `0x3000`, a wing pulse (`FUN_004147A0`, which
also raises hint event 9 for an infected body). Every infected unit's own
fire goes through the same append, so the AI flyers that bind `+30` to a model
word (Types 5, 10, 13, 29, 55, 57, 80, 81 and 126) pulse as they shoot, and
any infected unit drawn in full detail raises the hint. The lift samples the
water at the level clock (`0x004FED60`).

A flyer keeps state bit `0x10000`, as a swimmer does, so a possessed one has
terrain and water contact: `FUN_00411AD0` runs the type's contact response and
the Player Control style's `+10` hook `FUN_00448280`, whose lava response
delivers the 15000 packet on channel 3. Retail and the port run terrain,
water, then static models; the port queues no player feedback for a terrain
collision's damage.

The retail lab flew Types 5 and 108 in world 42, 13 and 29 in world 24, 14,
15, 57 and 87 in world 20, 41 in world 22, 55 in world 19, 126 in world 25, 39
in world 31, 81 in world 38, 80 and 10 in world 39 and a Hive-born 11 in
world 17, each with fire, thrust,
both turns and TAB, and Type5 also with no fuel. Retail-backed tests match
every compared visit's position, velocity, angles, Sub-G, Sub-K and Sub-L
words and shots (about 470 visits each; Types 14 and 41 are unarmed). Not
compared: visits that retail's later damage or a pair moves. A queued shot
leaves after the pass's contacts (`FUN_00414870` reads the shooter's velocity
at launch), so a flyer sliding on the ground fires with the velocity the
contact left.

The release gives each its own behavior and native owner back. A lethal hit
gives Types 5, 10, 11, 29 and 55 their class-11 tumble, as Type57 its own; Types
80, 81 and 126 the class-63 radial death; Types 13, 14 and 39 their class-1
death; Type41 its class-12 death; and Types 15, 87 and 108 the class-2 quiet
death. These deaths are run by port tests, not captured in the retail lab.

Nothing shipped creates a Type44, so none is possessed. None of the 160 level
descriptors in the retail and demo overlays names it in a placement (6,170 of
them), a placement's argument words or config block, or any of the 452
animation rows (the Hives' births among them); the splitting deaths birth Types
3, 4, 56, 105 or the parent's own type; and no weapon method row births it.

**Type43.** It has Sub-E alone, so neither style holds it: the hover visit
finds no lift and asks for the flight style, and the flight visit, with no
Sub-G or Sub-F, takes the dry tank's path whatever the fuel (sound `0x31`, the
fuel-empty message and the way back). The two alternate for as long as it is
possessed, firing in both. It never turns, and `FUN_0040DF70` keeps it on the
ground. The retail lab flew one in world 42 and a retail-backed test matches
its 470 visits and 50 shots. The release gives it its class-7 search back; a
lethal hit explodes it (class 1), run by a port test only.

Held, each with one logged stop a run:

- A Type44 in custody (nothing creates one), and any of the types above
  holding something else than its captured body; the lock ends there as
  before. Every
  lockable type (capability bit 3) whose body can lose state bit `0x8000000`
  is a target in retail: types 2, 5, 10-21, 25, 26, 28-33, 37-41, 43, 44, 47,
  53, 55-58, 71, 73, 76, 77, 80, 81, 87, 94, 105, 108, 109, 117, 119, 122 and
  126-129.
- The craft's pairs while a body is possessed. Passive Player's
  `FUN_00447D70` (capability bit 0) fails `FUN_00443AF0`, the controller's
  `+68` being the body, and returns `0x4C20C0` (code `0x8802`, not `0xA300`)
  against a body without `0xC00`. `FUN_00411AD0` keeps that return: with
  the craft as subject the other body's hook is skipped (as candidate, the
  subject's hook has already run), the A900 chains, response and collision
  damage run, and the walk returns it, which ends `FUN_00411A80`'s whole
  pair pass for the tick. The lab (Level 1, the craft against the possessed
  Type17 at passes 2020 and 2174) shows it: the hook returns `0x4C20C0`, the
  collision damage (469, then 141, callers `004124AB`/`004124EC`) reaches
  both bodies, and those ticks run 3 pair walks (the two bodies born after
  the craft, then the craft's) instead of about 40. The three 1800 hits that
  later killed that body were particle hits (caller `00410F3D`), not pairs.
  The port runs this visit for ordinary pairs: the craft's hook takes the
  null branch, the candidate's is skipped after a subject craft's while a
  subject's own runs before a candidate craft's (through the general
  preflight), both A900 chains run, the mass-weighted response moves both
  bodies (the craft through the general visit, exempt from the body-custody
  gate as the possessed body is), the collision damage runs in both
  directions (to the craft through the player path, to the possessed body
  through its release path), and the pass ends after the pair. The port's
  split-off pair passes after its walk (the Main Base conversion and factory
  arrivals) still run on such a tick.

  Weapons and sharks are bodies without `0xC00` and take the same rule. A
  shark's bite is an A900 hook, so the parked craft is still bitten. A weapon
  born after the craft follows it in the live list, so the craft is the
  subject and the weapon's `+18` hook does not run from this pair.

  Against a body with `0xC00` (a person) `447D70` returns null: an ordinary
  pair, both behaviour hooks, and the pass goes on. The retail lab shows
  both rules with a body moved onto the parked craft: a Type25 and a Type20
  in world 22 (`0x4C20C0`, collision damage to both, 3 walks on the tick)
  and a Type9 on Level 1 (the hook returns 0, collision damage to both, the
  usual 39 or 40 walks).

  Retail-backed tests run the spider and two people on world 14, a shark on
  world 22 and a grenade; the lab did not move a weapon onto the craft.

  A Power-Up gives the parked craft nothing: `FUN_00425AF0`'s pickup
  (`FUN_00445A90`) fails `FUN_00443AF0` and returns zero, and the hook still
  returns its `0xA300`. The Power-Up behind the craft in the live list gets
  the rule above (its hook is skipped; it neither moves nor takes damage, so
  the craft bounces off it). A Power-Up ahead of the craft runs its hook
  first, then the craft's: `FUN_00411AD0` drops the response, goes to the
  next body without testing the `0x4C20C0`, and the pass goes on. The lab
  (Level 1, Power-Up `04750001`) shows both, the second after relinking the
  Power-Up ahead of the craft in the live list (`4DB090`), an order no
  single-player load makes: births go to the tail and a death reloads the
  world. A peer's dying craft ends the walk the same way and can follow a
  dropped Power-Up. The port's own pickup pass takes none while possessed.

**Types 2, 12, 30, 32, 33, 38, 119, 127 and 129.** These armed bodies also
run the two steps that follow Sub-H on a possessed visit: Sub-L
(`FUN_0041BA00`) and Sub-K (`FUN_004243B0`), each writing two model bank words
from the visit's turn (a Type2 has only Sub-K). The words move only the model, and with it the muzzles.
Their shots leave as their own family's Sub-E queues them. The retail lab flew
each (Types 30 in world 17, 127 in 27, 12 in 31, 32 in 32, 129 in 41, 33 and
38 in 42, 119 in 46, 2 in 47) for about 470 visits with the fire key, thrust
and both turns, then TAB. Retail-backed tests match position, velocity, angles,
bank words, shot count and shot velocity on every compared visit, and shot
origins within 8 raw units (12 for Types 12, 30, 119 and 127). Not compared:
one visit each of Types 12, 32 and 119, which later damage or static contacts
move, one shot of Type32, and seven visits of Type38 with a contact. In the
windy worlds 32 and 47 the wind turns the angle words after the body matrix is
built, so those tests seed the matrix from retail's. A Type119 walked in world
46 crushes the building at cell (18, 88). Its first visits graze that building
by about one unit; they match since contact points became retail's integers
([the format notes](FORMAT_DOCUMENTATION.md)).

A lethal hit runs each body's own death while possessed: the release and the
MindBall, with a Type30 or 33 taking its class-12 death, a Type2, 12, 32, 38 or
119 its class-1 death and a Type127 or 129 its class-63 radial death. A
Type32's damage multipliers are all zero, so no hit kills it; a Type119 takes
damage from one channel only. The release gives each its own behavior and
native owner back. These deaths are run by port tests, not captured in the
retail lab.

**Types 47, 71 and 128.** Type128 is Type16's row with a silent emitter. Types
47 and 71 are the gunners: a possessed one queues into their own Sub-E FIFO
(methods 30 and 24, sounds 70 and 105) in the same direct mode, and their
release is the type's own weighted choice (Guard Location or Wander). The
retail lab flew Types 128 and 71 in world 28 and Type47 in world 14 for 469
visits each with the fire key, thrust and both turns, then TAB; retail-backed
tests match position, velocity, angles and all 25 shot velocities, but for
three Type128 visits that a later pair moves. A lethal hit gives Type47 its
class-12 death, and Types 71 and 128 their class-63 radial death with its
Type61; these deaths are run by port tests, not captured in the retail lab.

**Types 31, 40 and 109.** A possessed one fires its own Sub-E in the same
direct mode: Type40 method 1 (silent), Type31 method 30 at speed 1500 (sound
105), Type109 method 16 (class 50, sound 64). Neither a Type31 nor a Type109
has an Aim task, so only a possessed one fires. The release gives each its own
weighted choice and native owner back. The retail lab flew a Type40 in world
17, a Type31 in world 16 and a Type109 in world 26 for about 470 visits each
as above; retail-backed tests match position, velocity, angles and all 25 shot
velocities, but for one Type109 visit that damage moves. A lethal hit splits a
Type40 into eight Type56s and a Type31 into eight Type105s (class 18, which a
possessed body already dying takes at its release); a Type109 splits first and
then takes its quiet death, as a Type73 does. These deaths are run by port
tests, not captured in the retail lab. The other world-17 Type40 walks against
a building: the port takes exactly retail's static contacts, and shots born
there leave with retail's velocity (`static_graze_replay_tests`).

**Types 56 and 105.** Only a split births them: a Type40's death its eight
Type56s, a Type31's its eight Type105s. A possessed one walks as its parent
does and fires method 30 (the Type56 with sound 70 at the table's speed, the
Type105 with sound 105 at speed 1500). The release gives each its own weighted
choice and native owner back, and a lethal hit its class-2 quiet death. In the
retail lab a Type40 (world 17) and a Type31 (world 16) were killed by a direct
`FUN_00410C10` call and one child of each was taken over, then flown as above;
retail-backed tests match position, velocity, angles and all 25 shot velocities
of 470 and 469 visits, but for one pair visit of the Type105. The releases and
deaths are run by port tests, not captured in the retail lab.

The other children's virus gas (class 5) reaches the possessed one in nine
visits of each flight; its own method-30 shots and gas never do. `FUN_0043F780`
delivers packet `0x004CBFD0` (channel 6, which these types ignore), turns all
three angle words by -0x400 after the body matrix is built and sets state bit
`0x2000`. The tests give each of retail's gas particles to the port's sweep and
particle visit and compare those visits too.

**The possessed body's pickup.** `FUN_00447D70` on a body without
capability bit 0 picks up a live body with a nonzero state word, without the
dying bit and with capability `0xC00`, when `FUN_00418410` finds room in its
hold. `FUN_00443B50` pushes the row with the player's row callbacks
`FUN_00443D30`/`FUN_00443D10` into the body's hold, then `FUN_00416700`, the
collected hints and the child's `0x40000` clear, and the hook returns the
`0xA300` tag `0x4C20D0`, so the pair has no physical response (retail lab,
Level 1, a person moved onto the possessed Type17 at pass 2100). The drop key
and the death pop that row through `FUN_00443D30`: a Type93 at the drop point
from the body's up and forward axes, the release (`FUN_00416750`), the link
(`FUN_00408F00`) and sound 8 (in the lab the body died with the person in its
hold and did exactly this before the release and its MindBall). At 20 ms
steps the drop key never drops: its `+20E` countdown of -80 reaches exactly
zero, which `FUN_00446640` takes as no expiry. The port runs this on a native
captor's row. Held: the drop of a peer's body, whose `FUN_00443D30` message
is not built for a possessed parent.

Two things retail does not allow, so nothing is held for them:

- The Hive (type 67) and the Queen (type 110) are never locked. Their type
  `+C0` carries bit `0x20000`, which `FUN_0040D3C0` turns into state bit
  `0x8000000` at construction; no style of theirs clears it (only classes 6
  and 7 carry `+38` bit `0x20000`), and the search (`FUN_00420E00`) skips a
  body with it. The retail lab's Level 1 Hive held it in all 4,700 samples.
  Type43 is lockable: its class 7 style clears the bit.
- A possessed Type17 has no terrain or water contact. The Hovering style's
  install (`FUN_0040EA10`) decodes its `+34` (`0x10010`) and `+38` (0)
  through `FUN_0040D440`, which maps neither bit 0x10 nor 0x10000, so the
  state word keeps the type's bits; the terrain response and the style's
  `+10` hook `FUN_00448280` (force feedback, and the 15000 packet on a lava
  cell) need state bit `0x10000` (`FUN_00411AD0`), which a Type17's type
  `+C0` bit 1 clears at construction. In the retail lab the possessed Type17
  kept its state word through its 3000 passes and `FUN_00448280` never ran.
  The port matches: it keeps the body's own state word. Those hooks reach
  only a possessed body whose own state word holds `0x10000`.

The possessed body's visit is scheduled as any body's (`FUN_00412DA0`): the
time it saved up while off screen is added, capped at 125 ms with the rest
carried, and a body still off screen can be left out of a tick. The drawn
frame publishes its detail bits like every live body's (`FUN_00411720`), so a
body on screen runs each frame's own time. The lab's takeovers called
`FUN_004480E0` on bodies out of view, and their first visits ran 40 to
120 ms.

The port runs the possessed body in the craft's phase of the frame, after
the actor pass, as it runs the craft; retail visits it at its own place in
the live list. In the lab, the release came 3000 passes after the takeover
and the MindBall's flight took 140.

### Special weapons

What each of the remaining Cheats -> Weapons rows is, from the master
descriptors, `0x004D02C0`, the Section-12 types and their behavior
programs ([class table](ACTOR_TASK_PROGRAMS.md#task-programs-of-the-other-classes-static)).
A row's code is the power-up word: operation in the low byte, amount above.

| Weapon | Row | Firing | Body and program | Port |
| --- | --- | --- | --- | --- |
| Possession Ray | `0x3E71B` | selector `0x1B`, infinite, 400 ms; row `{0, 1000, 0, 0}` | no body: `FUN_0044E770` starts the [lock](#mind-control) | ported for Types 2, 12, 16, 17, 18, 19, 20, 21, 25, 26, 28, 30, 31, 32, 33, 37, 38, 40, 47, 53, 58, 71, 73, 76, 77, 94, 109, 117, 119, 122, 127, 128 and 129; other targets held |
| Guided Missiles | `0x3E711` | selector `0x11`, 999, 1 s, sound 79; row `{1, 1, 0, 45}` | Type45 (model 240), class 28 | ported |
| Proximity Mines | `0xA09` (10) | selector 9, 1 s, sound 60; row `{0, 1000, 0, 48}`; `FUN_00424650` aims selectors 4 and 9 alike, so a mine is dropped as a depth charge is | Type48 (model 241), class 34, death class 49 | ported |
| Virus Bomb, Antidote Bomb | `0x3E71C`, `0x3E71D` | selectors `0x1C`/`0x1D`, 400 ms; particles 77/78 at 2000 | no body; see below | ported |
| Megablast | `0x539` | operation `0x39`; deployed by A and `/` held together | Type65 (model 243), class 55 | ported |
| Defender Ball | `0x3F38` | operation `0x38`: a Type63 born at the player into the hold | Type63 (model 244), class 50 | ported |
| Autobot | `0x4038` | operation `0x38` with Type64 | Type64 (model 248), class 53 Defender Drone, death class 11 | ported |

**Proximity Mines.** Class 34's first style (`0x4C8548`, initializer
`FUN_0040B080`: Secondary, then Tertiary cleared, then `FUN_00406B00`'s
lifetime-0 Primary, which also zeroes Sub-K variable 2) runs the falling
Primary (`FUN_00406BA0`): the heading turns by the elapsed microseconds over
16, the pitch becomes (3 × pitch + q31(elapsed << 11, `0x1000` − pitch)) / 4,
Sub-K variable 1 grows by the elapsed time over 4 and variable 2 is cleared;
once the mine is
within 300 of the higher of its cell's ground and the sea (the clearance at
most 299) it returns tag
`0x9C00`, whose style slot `+04` (`FUN_0040C750`) switches to the second
style (`0x4C8590`). Its initializer `FUN_0040B0B0` arms the mine: Secondary
becomes the shared target search (`FUN_00401F80(entity, 1, 0, 0)`, one visit
in four, the type's 0x300 range and capability mask 8 from its `+C8`, never
the mine's shooter) and
Primary the landed program (`FUN_00406F20`: the same pitch step toward 0,
variable 1 by the elapsed time over 16, variable 2 (read unsigned) plus
q31(elapsed << 11, `0x4000` − variable 2), then the type's Sub-C lift with
no attached mass, on the waved sea since its surface byte is 1, and Sub-B
drag). The task loop rereads each slot, so the new search runs in the same
pass as the arming. Neither initializer draws a random word: Type48 has no
Sub-A for `FUN_00406070` to reset. A
found target runs the style's slot `+04`, `FUN_0040CEF0`, the mine's death,
as any pair contact (`+18`) or static contact (`+1C`) does in either style;
`+10`, `+14`, `+28` and `+2C` are null in both, so ground and water take
the shared response a grenade's do. The class-49 death scatters sixteen
particles of classes 94 and 95: `FUN_0040BAF0` tests the F, H, N and G
blocks (component block words 0, 1, `+34` and `+18`, from type `+E4`,
`+EC`, `+108` and `+E8`), Type48 has only B, C and K, and its capability
word has bit `0x40`. Model variables 1 and 2 are the two Sub-K words.

The port runs these as the native weapon owner's `ProximityMine` kind
(`native_entity_weapons::mine`): the falling and armed Primaries, the arming
style switch, the search, the class-49 death and the two model variables.
Retail lab (Level 1, master code, F9, fifteen B presses, one mine at tick
959 over the sea): the mine sinks 20 units in its first tick, then 1 a
tick on the lift, and its pair contact with the player kills it at tick 997,
the first tick past the 750-ms shooter grace, through `FUN_0040BD20` with a
Type60 ring. The port, started from retail's player state 270 ticks before
the shot with the same keys, drops its mine at frame 269: it sinks 19, then 1
a tick, and dies on the player 38 ticks after its birth with a Type60 ring,
as retail's does (the two players' idle drift differs by a few units a
tick, so the positions are not identical).

**Guided Missiles.** Row `0x11` is `{1, 1, 0, 45}`, the rocket's shape:
speed 1 plus the shooter's closing speed along the barrel. Class 28's
initializer `FUN_0040D160` clears Secondary, publishes the rocket's class-31
trail in Tertiary (`FUN_004069E0(entity, 2, 0x1F)`) and the lifetime-0
Primary `FUN_00407F20`, whose record `FUN_00408610` holds the target, the
flight time and the speed (the `FUN_00457730` length of the birth velocity,
narrowed to a word); `FUN_004086A0` frees it with the task. Neither draws a
random word. Style `0x4C81E8`'s `+34` sets `0x4000`, so the common update
never rebuilds the matrix from the Euler words: the tick steers the matrix
itself. Its `+10`, `+18` and `+1C` are `FUN_0040CEF0`, the rest null, and the
alternate is class 1. Each visit of `FUN_00407FB0`:

- once the shooter relation's age (`+68`) passes 15 s, runs `FUN_00410C10`
  and stops;
- rolls the matrix by the elapsed microseconds over 8 (`FUN_00457DD0`,
  lateral and up rows);
- without a live target clears the flight time and searches
  (`FUN_004083F0`): among live bodies with capability `0x9`, state
  `0x8000` without `0x4000`, not itself, under 4,500 by `FUN_00425370`'s
  distance and with no recent relation either way (`FUN_00411A20`), those
  more than `0x200` ahead with lateral and vertical offsets each smaller than
  that; the lowest forward distance plus twice both offsets wins;
- with one, adds the elapsed time to the flight time, aims 500 above it when
  it is farther than the speed, and takes the inverse-sine angles of the
  lateral and vertical offsets over the distance (a target behind gives
  ±`0x2000` past them), each capped at the elapsed time over 32; the larger
  turn is whole and the other halved, pitch through `FUN_00457A90` (up and
  forward rows), yaw through `FUN_00457C30` (lateral and forward);
- below a quarter of Sub-A's base speed adds q31(Sub-A word 0, elapsed << 11)
  to the speed, capped there; the velocity is the speed along the forward
  row, plus an eighth of it along the up row while untargeted or farther than
  half the speed.

Sub-B and Sub-D are never called. The port runs these as the native weapon
owner's `GuidedMissile` kind (`native_entity_weapons::guided`). Retail lab
(Level 1, master code, F9, ten B presses, one missile at tick 929): it
flies 19, 54, 90, 125, 160, 195 and 226 units along Z in successive
five-tick spans, then 230, wobbling with the roll, and dies at tick 983
through `FUN_0040BAC0`. The port from retail's player state with the same
keys fires at frame 239: 24, 59, 94, 130, 166, 201, 228, then 230. Its
player had drifted to the opposite pitch (306 against retail's −295), so
its missile sinks where retail's rises and meets the ground 13 ticks
sooner.

**Virus Bomb and Antidote Bomb.** Classes 77 and 78 hold `FUN_00441850` in
their descriptor's `+2C`, which the particle free `FUN_00442B40` calls for
every record it frees: at the end of the bomb's 50-tick life, and after a
ground, entity or static hit. A solid static hit (`FUN_0043FF10`) runs it
twice: its `+24` callback `FUN_0043F890` calls `+2C` itself after the F610
burst, then plays sound 62, and the free that follows calls it again. The
bulk reset `FUN_00441B10` calls no callback. The bombs' case of
`FUN_00441850` plays sound 90 (one random word for its rate), runs
`FUN_00456710` at the particle with radius 500, infecting (77) or curing
(78), then the debris (`FUN_00441A50`, class 5 or 6, 40000, the null owner
`0x004DCA00` and the particle's `+1D` bit 0).

`FUN_00456710` is `FUN_00437630` then `FUN_00414C50`:

- `FUN_00437630` (nothing without a terrain table) steps X outer and Z inner
  from −500 by 256 up to 500 (offsets −500, −244, 12 and 268, so −500 never
  fits), wrapping the words, and calls `FUN_00433720` at a sample point when
  its horizontal offset squared is below 500² and that plus the square of
  the height above the cell's ground (the signed height byte << 5) is too.
  Each write runs the infection listeners at that moment (the radar's
  redraw, the static object's carriers), as every infection write does.
- `FUN_00414C50` walks the live list and, for each body whose state masked
  by `0xB800` is `0x8800` (clean, Virus) or `0xA800` (infected, Antidote)
  and whose position is within 500 by the wrapped word differences, calls
  the infect (`FUN_00411250`) or cure (`FUN_00411320`) wrapper with no
  packet, the body's position `+96` and velocity `+9C`; it reads the next
  body after the call. With no packet the wrapper sets or clears bit
  `0x2000`, plays the type's `+0x82`/`+0x84` cue (infect only while not
  dying) and runs the type's `+0x18`/`+0x1C` hook (the current style's
  `+20`/`+24`) with a zero packet sum, but skips `FUN_00411030` and
  `FUN_00415040`.

Retail lab (Level 1, master code, F9, 21 weapon presses, the Virus Bomb
held for 60 ticks from tick 663): three bombs ran the tail from the free,
two at the end of their life (ticks 715 and 735) and one at tick 739. Each
drew its sound word, then wrote 7, 8 and 9 cells (the radar drew once for
each changed cell: 7, 3 and 9; the second bomb's other five were the
first's), then left its class-5 debris; no body was in range. The port's
retail test computes the same 24 writes in the same order from the three
origins over world 13 and changes the same cells.

The port runs it whole. The particle pool keeps each shell or bomb record it frees
during a traversal slot, and the slot's end runs the tail for each (the
static hit runs it first itself, then sound 62, then the free's). The
Playing host runs `FUN_00456710`: the cells through the infection write and
its listeners, then the live list, each eligible body as a no-packet hit
(`ParticleEntityImpact::no_packet_hit`, the body's own position and
velocity) through the owner a class-5 or class-6 hit takes: the cleansing
vehicle, the player's model switch (Player Control's style hooks are null),
or the shared actor owners. Each owner sets or clears the bit, plays the
cue and runs its style hook as its packet hit does, then returns before
the impact reaction and the checked damage. A body in range whose state is
unresolved, a peer's body, a body without a port owner or an owner's
logged stop ends the walk with a "Bomb infection radial blocked" line; the
cells and bodies before it stay done and the debris follows. A host
without the radial (Intro2) logs "Bomb tail held" and still plays the
sounds and the debris.

**Flight.** A bomb leaves as any particle weapon does: `FUN_00424650`
aims the body's up and forward rows by the barrel angle, and
`FUN_0044E770` gives it the row's speed (2000) along that direction plus
the craft's velocity. `FUN_00440A60` then adds the class's `+0x2A`
vertical bias, +50 for classes 4, 54, 77 and 78. The particle is mode 3:
`FUN_00440120` integrates its words, `FUN_0043F260` takes the gravity word
(29 a tick at 20 ms, half while fully submerged), the entity sweep and the
static sweep run, then the water entry and the terrain test each call
`+0x18`, `FUN_0043E300`, with the material's selector and the surface word
(the wave, or the ground: `FUN_0043DB60`'s bilinear height while the record's
`+1D` bit `0x10` says it is on screen, else the cell's). `FUN_0043E300`
bursts the class `0x004CD788[selector]` (`FUN_00440DC0`, scale 10000, the
null owner), plays sound 90 and, while both horizontal velocity words are
below `0x4B1`, returns one so the record is freed (and its `+2C` runs);
otherwise it puts Y on the surface and halves and reverses the vertical
word. A bomb or shell moving faster than that skips along the sea and
slides over the ground until its life ends.

The `FUN_00441A50` debris of the bombs and of class 4 takes the null owner,
and its record's source-type byte is never written: it is the stack residue
under the call, the third byte of the particle's address plus 8 (`0x4D`)
after class 4's `FUN_004566E0`, and the third byte of the class (0) that
`FUN_00456710` saved.

Retail lab (Level 1, master code, F9, the Virus Bomb fired at tick 664):
the launch record holds direction (0, −0.140, 0.990), the craft's velocity
(0, −1, −218) and speed 2000; the bomb is born with (0, −232, 1762), falls
29 a tick, meets the sea after 17 ticks and bounces (362), settles at 9 or
10 a tick, rides the beach up and ends its life at (19850, −303, 16072),
where the tail runs. A port retail test from the same birth over world 13
matches every tick's vertical word, Y and Z, and the tail's origin. The
class-4 and class-54 shells share this flight and `FUN_0043E300`, and run
`FUN_00441850` at every free as the bombs do (twice at a static hit).

A second lab run moved the player to (20480, −596, 13710) before the shot,
so the first bomb's life ended at (20615, −768, 15664) beside Level 1's
Type6 at (20480, −768, 15360) (state `0x0EC2C805`): `FUN_00414C50` infected
that body alone through `FUN_00411250` with no packet. The radial drew nine
random words, one radar redraw for each of its nine changed cells, and the
body none. The port's retail test runs the radial from that origin over
world 13 and infects the same body alone, changes nine cells and leaves the
random stream where retail's was.

The port computes the launch direction and velocity exactly as above
([free-fire direction](#free-fire-direction)).

Retail lab (Level 1, master code, F9, each weapon fired for a second while
turning, aiming the barrel up and down and throttling): 64 `FUN_00413D40`
matrices equal the port's from their angle words; every launch's direction
(66 records over selectors 1, 10, 12, 13, 14, 18 and 22, pitch −2174 to 650,
roll −2079 to 2734, barrel −2048 to 12288) equals the port's from those words
and the barrel, and every velocity handed to `FUN_004410B0` equals the
port's, including the plasmas' closing speed (6000 became 6414). The words
were the next update's heading with this update's entry pitch and roll in
all 64 launches. The port's retail test checks 25 of these launches and the
Virus Bomb's.

The launch origin is the draw's, as for every queued shot
([shot origins](GAME_MECHANICS.md#shot-origins-for-undrawn-actors)).
`FUN_00424650` puts each shot and its class-15 record on the craft's list
with the emitter index; the craft's draw stamps the gun's world point into
both (`FUN_00424F20`); `FUN_00411400` then launches them through
`FUN_00414870` and `FUN_0044E770` from the stamp, the shot caught up along its
direction by the record's time at the record's speed (`+0x28`, else the
row's), each with the craft's velocity words at that moment. So the particle
is born in presentation, drawn that frame, and first moved by the next tick's
particle pass. The port defers every player shot to the craft's draw
(particles, class-15 records and modeled bodies alike) and plays the
descriptor's cue as the shot is fired, where `FUN_00424650` plays it. A shot
whose stamp the port cannot own (the free-fly camera) is suppressed with a
logged line.

Retail lab (the same run; a lab hook logged the craft's position and Euler
words at its draw): each launch record held the stamped muzzle, about 200
from the centre (for example (19813, −555, 14808) with the craft at
(19712, −554, 14634)): 130 to 150 to either side, −11 to 145 up and 50 to 165
forward in the craft's frame, by gun, barrel and recoil. The port, started
from retail's state 180 ticks before the first shot with the same keys,
launched from its own draw's stamps; paired by weapon and order, 60 of 72
shots (selectors 1, 2, 12, 13, 14, 18 and 22) agree with retail's in the
craft's frame within 3.4 units, the two runs' drift in pitch, roll and
recoil; the other 12 were fired at different barrel words.

The Targetter's ray is `FUN_00424480`'s preview of a shot, run through
`FUN_0044E770` with the preview word set, so nothing is launched: it starts
at the craft's centre; its direction is the craft's own matrix (`+0C`, not
`FUN_00413D40`'s) with the barrel turned out of the up and forward rows
(`FUN_00457A90` by minus the barrel word, except for selector 5), the forward
row; its speed is the emitter's `+0C` override, else the row's (a speed-1
rocket previews at 1024); and `FUN_0044E770` returns the floored velocity
words as for a shot, with the craft's velocity or closing speed. A row with
neither particle nor body, selectors `0x11`, 4 and 9, and row `0x1F` at or
above the sea return no words, and `FUN_0044D0F0` then ends with the result
bits cleared, keeping the target and the terrain search as they were. The
port computes the same words (`targetter_preview_velocity_raw`). Retail lab
(Level 1, master code, Cheats -> Repairs -> Targetter, every weapon cycled
while turning, aiming the barrel and throttling): all 1,068 previews over 23
selectors, the refused ones included, equal it in direction and velocity.

Row `0x1F` fires only with the craft fully below the surface (state bit
`0x200000`). Otherwise `FUN_00424650`, on a held-fire visit with time
accumulated, counts each due shot off the accumulator with sound `0x1C` at the
craft (`FUN_0044F480`) and returns: no round is spent, the guns do not
alternate, no joint pulses and the descriptor's cue does not play. The port
counts the due shots on its fire clock the same way (`update_refused`). Retail
lab (Level 1, master code, F9, every weapon held 1.2 s): the five held visits
of row `0x1F` above water launch nothing, where every other row launches on
each.

**Megablast.** Operation `0x39` adds its amount to controller `+195` (at most
4) and births one Type65 in mode 0 at the player, owned by it (`+60`).
`FUN_004443B0`, the held-fire descriptor's callback, runs `FUN_00444400`
while A and `/` are held together: with a count, it takes one, plays sound 79
at a random rate up to an eighth higher, and births three Type65 in mode 1
(the birth record's word `+20`; the pickup's is 0) at the player's position,
velocity and attitude, the
second and third with pitch `+0x4000`, the third also roll `+0x4000`, then
queues text `0xC9`. Class 55's initializer `FUN_0040B140` clears Secondary
and Tertiary and builds `FUN_00407800`'s Primary with the body's owner and `+88` word:
Sub-K variable 2 holds that mode, variable 1 starts at `0xFFFF` in mode 1 and 0 in mode 0. Each visit of
`FUN_004078C0` puts the ball on its owner with zero velocity, turns pitch by
the elapsed microseconds over 64 and roll over 32, and sets state `0xA0`.
Any mode but 1 charges variable 1 by the elapsed time over 8 and dies (tag
`0x9C00`, `FUN_0040CEF0`) once it would pass `0xFFFF`. Mode 1 drains it by
(elapsed >> 12) × clamp(variable 1, `0x5000`, `0xD000`) >> 7, and while
draining requests the one-frame terrain flash (`FUN_00456740`, session
`+293`) when a random word falls below a quarter of (`0xFFFF` less variable
1). When it would go below zero the ball takes its owner and the owner's
attached bodies out of checked damage (`FUN_00444330` for the player,
`FUN_0040EAB0` otherwise), runs the radial `FUN_004566E0` at itself with
radii `0x800`/`0x1000`, impulse 2000 and packet `[4,3]/[25000,25000]` over
the owner's type and handle, flashes the screen (`FUN_00456750`), restores
the admission and dies. Retail lab (Level 1, every cheat, F9 then A and `/`
at tick 1010): three Type65 births that tick and three radials from
`00407AE6` at tick 1080.

The port runs it whole. Type65 is a row of the class0 constructor (model
243, mass 1, capability `0x40`, health 1, `+C0` `0x21084`, Sub-K `[1, 2]`
with two model words, alternate class2), so its visits take the shared
scheduler prefix and its model reads the charge in selector 1 and the mode
in selector 2. Controller `+195` is saved at state `+145`. A pickup's
count is raised in the contact pass and its Type65, sound 5 and text follow
the contact's own feedback; a press of A and `/` (or the pad's chord) runs
the deploy before the cheat keys, as the craft callbacks do. The blast's
radial is the playing world's (static cells, then the live list), between
the shield and its restore; the shield covers the player and its hold
(`+220`). The pod's death is `FUN_00410C10` into class2 (sound 62, tasks
cleared, removal staged). The terrain flash adds `0x10` to every cell of
the next presented frame's light window, after its clear and anchor, as
`FUN_00453410` does. With a test deploy the three pods blast 70 visits after
their birth frame, as in the lab. A blast whose owner is not the player
(retail would read a null record) stops the pod's visit with a logged
block.

**Defender Ball and Autobot.** Operation `0x38` is ported (see
[CHEATS](CHEATS.md#port-status)). Neither type has capability `0x1000`, so
both join the controller's `+220` list. Both are ported. What their owners do:

- Type63 (model 244, health 1, no components, alternate class 2): class 50's
  initializer `FUN_0040B0F0` clears Tertiary then Secondary and builds the
  Primary (`FUN_00407070`, tick `FUN_00407150`), then draws one shared random
  word into the pitch. Each visit puts the ball on its owner (`+60`) with zero
  velocity, adds the elapsed microseconds >> 7 to the pitch and
  (>> 5) + (>> 4) to the roll. Its pair hook `FUN_0040C800` gives any touching
  body but another Type63 a checked channel-1, 40,000 packet attributed to the
  ball.
- Type64 (model 248, health 3000, Sub-D and Sub-E, alternate class 11): class
  53's `FUN_0040B200` clears Tertiary then Secondary and builds `FUN_00407280`.
  Each visit zeroes the velocity; with a target from `FUN_00422CD0` (the
  closest admitted body other than itself by the class record's range and
  capability mask) its goal is the owner's position less 300 times the unit
  vector from the target, its pitch decays by a quarter, and it steers through
  Sub-D (`FUN_0041F660`) and fires its emitter (`FUN_00424650`) at the target;
  without one it eases each Euler word a quarter of the way to the owner's and
  takes as its goal the owner's position plus 150 and 350 times words of
  the owner's basis rows (`+0C..+20`). It then
  closes on the goal by q31(elapsed << 13, goal − position) per axis and damps
  its roll by (elapsed >> 10) × roll >> 8.
- The player's damage modifier `FUN_004484A0` walks the `+220` list after its
  feedback: the first live (nonzero state, not dying) Type63 takes the whole
  packet (`FUN_00415040` with no ratio) and the craft takes none (its
  `FUN_00414E90` runs with 0); otherwise every live body in the list takes the
  packet too, with state bit `0x8000` set for the call and cleared after it
  when it was clear before and the body still lives, and the craft takes it as
  well. A dead or dying body is skipped. Player death (`FUN_00447280`) never
  reads the list; only the controller's destructor `FUN_004478E0` kills its
  bodies. Retail lab (Level 1, F9, firing every weapon): at tick 1668 the
  player's own blast reaches the craft first in the live list; the ball takes
  19,516 and dies, the craft takes 0, and the dying ball's own radial visit
  then only meets its buffer. At tick 1787 the Autobot takes the walk's packet
  through its own filter before the craft takes its own.

The port runs the Defender Ball whole on the class0 constructor (model 244,
mass 10, capability `0x40`, health 1, initializer state `0x404`, axis
`{0, 8}`, alternate class2, death cue 62): class50's Primary, the pitch draw,
the visit, and the class2 death (`FUN_00410C10`: health 0, dying, cue 62,
tasks cleared, removal staged) from the hold walk, a particle hit, a radial
or a pair's collision damage (a spider walking into it).
The walk runs in every player hit that goes through the checked-damage owner
(shots, particles, radials) and in a collision on the craft. Without a live
ball, each live Autobot in the list takes the packet under a temporary
`0x8000`, and the craft then takes its own hit in full; a live hold body
without a port owner stops the craft's hit with a logged block naming its
type.

The port builds the Autobot on the class0 constructor too (model 248, mass
10, capability `0x40`, health 3000, initializer state `0x84`, axis
`{3072, 0x18}`, alternate class11, death cue 62), with the two components
`FUN_00409A80` gives it: Sub-D (`FUN_004203D0`, which spends one process
stagger seed; divisor 16, yaw coupled into roll, pitch steering on, no
terrain classes) and Sub-E (method 1, 200 ms, spread 1, aim threshold 3000,
axis tolerance 1536, sound 88, the method-15 auxiliary command). Neither
component, the selector nor class53's initializer reads another random
word. The search is the class-7 selector (`FUN_00422CD0`) over the live list
with the component table's `+28` pair, a copy of the type's range 3072 and
capability mask `0x18`; it reads no random word and writes nothing, so the
port runs it ahead of the visit. The no-target visit is whole: the velocity
cleared, each Euler word `(3 × own + owner's) / 4` (truncating), the goal
(each product truncated to a word before the sum), the per-axis close and the
roll damping, which also runs when the owner does not resolve. Retail lab
(Level 1, master code, F9 at tick 810, `wpn4-hold`): the Autobot is born at
the player and holds formation until tick 1787 with nothing in range; the
port's formation step reproduces its position at ticks 812 to 817, 1700,
1701, 1786 and 1787 exactly from the player's logged position and Euler
words (the player's matrix is `FUN_00413F70` of them).

The target branch is whole too. The goal is the owner's position less 300
times `FUN_00457960`'s unit vector from the target to the Autobot (the
difference of the two position words taken as integers, not wrapped), each
product truncated to a word. The pitch eases a quarter toward level, then
Sub-D (`FUN_0041F660`) runs without terrain classes: its stagger byte, then
`FUN_0041E700` on the Autobot's own matrix (the one the class0 host's
`FUN_00413F70` built from its Euler words after the previous visit), the
yaw rate (`FUN_00420260`) from the lateral projection and the pitch rate
(`FUN_004202E0`: damped as the yaw rate is, then the vertical projection
over the divisor added, twice when it opposes the rate, clamped to
±`0x20000` over the divisor) from the vertical one, both by the visit's
elapsed time. `FUN_00420360` turns them into steps by the frame's elapsed
time (`0x004D04E4`): the yaw step comes off the heading and, coupled,
the roll, the pitch step off the pitch. Sub-E then fires straight from the
visit (`FUN_00424650(self, owner, target, null, ...)`, the emitter every
Aim and Fire task calls): its runtime is `FUN_00424E30`'s zeroed record
with method 1 and sound 88, built at birth with no random word; one
cadence draw a visit admits a shot one time in ten (200 ms over the 20-ms
visit), the axis tolerance 1536 and the aim threshold 3000 gate it, and
each shot is a method-1 command followed by the method-15 auxiliary. The
command's `+24` owner word is the owner, so `FUN_00414870` launches each
shot owned by the player under the Autobot's type byte: class 1 at
method 1's 4000 plus the Autobot's velocity, and the auxiliary's class 32
(dropped at or below the sea), from the selector's muzzle stamp (the
transform-only pass) or the centre. A nonzero return from the append
would end the visit early in retail; the port's append always succeeds.

Retail lab (world 20 by Skip to World, F9 at tick 955, the actor walk read
with the Euler words and matrix): the Autobot holds formation until tick
1079, when the search finds a Type15 about 6,000 away, and leaves
formation to sit about 300 from the player toward it. From its logged
pose, matrix and target, the port's turn reproduces the Euler words of all
17 visits from tick 1079 to 1095 exactly, chaining the Sub-D rates from
zero, and each logged matrix is `FUN_00413F70` of the visit's Euler words;
its close reproduces every position from the owner's position (not
logged at the visit: the Defender Ball's next position, which copies it,
or the player's next, one of which matches at every tick). Every visit
makes the cadence draw (`00424711`) and none fires: the target is beyond
the axis tolerance. A port probe of the same keys (world 20 from retail's
arrival pose, F9 at frame 162) leaves formation 68 frames after F9 (retail
124 ticks: the Type15 flyers' paths differ, the port's random words not
being in lockstep) and then keeps about 300 from the player toward its
target with no stop.

**The Autobot's death.** A living Autobot's state lacks `0x8000`, so only
the player's walk (above) reaches it, unless a Megablast's restore has set
the bit (its class53 policy lacks `0x80`); then particles, radials and pairs
do too, as does the Main Base abort's `FUN_00410C10`. Every lethal entry
takes `FUN_00410C10`: health 0, dying, sound 62, then its alternate class11
(`FUN_0040C660`): Secondary then Tertiary cleared and `FUN_00404360`'s
Primary (tick `FUN_00404460`, no timeout). Type10's class11 also resets its
Sub-G with a random word; the Autobot has no Sub-A, G or H for
`FUN_00406070` to reset, so its death reads no random word. Class11's
policy sets `0x8000` and `0x10000` and clears the rest of the type's `0x84`,
so its effective flags are 0.

The class0 host keeps visiting it. A detailed visit spins it
(`FUN_00404460`: the multiplier is 3 less the task's elapsed seconds, at
least 1; roll by it times `dt >> 7`, heading by it times `dt >> 8`, pitch
by it times their sum); `FUN_004018A0` finds none of its components. With
effective flags 0, `FUN_0040E100` applies gravity, `q31(dt, 0x300000)` off
the vertical velocity (29 a tick at 20 ms), and nothing damps it. Its
contacts are Type10's class11 ones, shared: `FUN_00411AD0`'s terrain,
water and static phases, each through class11's `FUN_0040C750` into the
completion style (`FUN_0040BAC0`): the `FUN_0040BAF0` burst (no F, H, N or G
block and capability `0x40`: sixteen particles of classes 94 and 95), the
type's radial (inner `0x200`, outer `0x400`, impulse 2000, `{[1,3],
[4000,4000]}`, attributed to itself), the tasks cleared and the removal
staged, then the contact's own response. Its static gates read capability
bit 1 (`FUN_00427E20`) and effective `0x400` (`FUN_0040D920`); the Autobot
has neither.

Retail lab (Level 1, master code, F9, `wpn4-hold`): at tick 1787 (world
clock 1435) a radial reaches the craft with `{[2,3], [3025,2593]}`; the walk
hands the Autobot that packet, which its profile filters to 7211, and it
dies into class11 before the craft takes its own 8011. It starts its fall
moving at `(1561, 631, 402)`. From its pose at its first tumble
visit (tick 1788), the port's class0 host reproduces its position, velocity
and Euler words at every visit to tick 1846; that tick's contact pass enters
the sea (world clock 1494), runs the terminal, and the hard entry leaves
its vertical velocity at -540, as retail's tick 1847 shows, with a Type60
ring.

A second lab run (the same keys to F9, then `FUN_00410C10` called on the
Autobot at tick 897) shows the falling body in the pair walk: at tick 914
it passes the Defender Ball, whose hook gives it a checked `{1, 40000}`
(34000 after its filter, harmless to a dying body) and whose contact
response stops its fall; it ends in the sea at tick 942, a soft entry that
leaves its velocity. The port's pair walk admits it (the ball's hook needs
its class0 owner, which holds the tumble); that pass was not compared tick
by tick. A port probe of `wpn4-hold`'s keys (Level 1 from retail's player
state, the keys 400 frames after the arrival) loses the ball at frame
1380, then the Autobot at 1442, which tumbles to the sea and is removed 37
frames later with no stop (the two worlds' blasts differ: their random
words are not in lockstep).

A body that has finished its terminal keeps its allocation until the
removal sweep; a particle hit on it in that window stops with a logged
block ("completed actor custody").

The ball's pair hook `FUN_0040C800` runs in the late pair walk (see
[ACTOR_RUNTIME](ACTOR_RUNTIME.md#the-ports-walk)): another Type63 returns
`0x004BE320`'s A300, which cancels the response; any other touching body
takes a checked `{1, 40000}` attributed to the ball (its type and handle),
then the visit goes on. A Main Base (Type6) takes it through its own
`FUN_00415040` entry, whose lethal hit is its `FUN_00410C10` revival; a
Level 1 run had logged that pair as held ("Active pair Type6 x Type63
stopped before its visit"), and a test now walks it with no stop. A Hive, a
Power-Up, both boulders and the turrets take it too; a turret the hit has just
killed still takes that visit's collision damage on its finished class1 or
class49 style. The ball never meets the craft it sits on: retail's
pair probe finds no overlap at their shared centre, and a retail lab run
(Level 1, F9: the ball lived ticks 811 to 1669 on the player) logs no
`FUN_00415040` from the hook; the port's probe agrees. A collision on the
craft while a live ball is in the hold runs the modifier inside the craft's
pair hit: the ball takes the collision packet (its source the other body)
and the craft none, the ball's death preceding the craft's hit sound. A
second craft collision in the same pass after the ball's hit stays
unresolved (a typed block of the pass). `FUN_004484A0`'s closing cue is ported for
every hit it modifies: with no shield buffer (`+50`) and the craft's health
(`+30`) less the modifier's returned damage (zero when a ball took it) in
5,001..30,000, and the clock more than 120 ticks from the last cue (its own
process-global latch `0x004DE85C`, from zero), it plays sample `0x2D`
through `FUN_004958C0` at half gain, apart from `FUN_00446640`'s warning and
its latch.

**Power-ups carrying operation `0x38`.** Worlds 20 and 24 each author a
Defender Ball (`0x3F38`) and an Autobot (`0x4038`) power-up, the only `0x38`
payloads in worlds 13 to 49. `FUN_00445A90` takes the power-up (returns 1)
with no cue or text, unless the `+220` list refuses the body (a second live
Type64, or 15 live bodies): then it still builds the body, removes it
(`FUN_00410B70`) and leaves the power-up. The port decides that at the
contact, staging the pass's own births, and builds the bodies after the pass
in contact order, the refused ones too. A type with no port constructor at
the player, or one with capability `0x1000` (the cargo branch, which no
power-up carries), leaves the power-up with a logged stop; both of these
worlds' payloads now have one.

**Seedpods.** Selector `0x10` (world 20's power-up `0x6410`, or the master
descriptor's callback 11, as the bombs) fires `0x004D02C0` row
`{0, 2000, 50, 0}`: the class50 carrier at speed 2000, cadence and sound 88
from its master descriptor. Its contacts (`FUN_00441EA0` surface,
`FUN_00441FA0` entity, `FUN_00442070` static) burst into class5 virus
particles; no body is built (Type65 is the Megablast's pod). The port fires
it through the particle path its virus carrier already runs.

**Lightning Shield.** No Section-12 type selects class 52, as a behavior or as
its alternate, so `FUN_0040B1B0`, `FUN_004076E0` and `FUN_00407770` never run.

The port fires nothing for a selector without a firing profile and logs one
stop per selector and run while its trigger is held: "Weapon selector ...
held".

### Wind on trail particles

| Routine | Does |
| --- | --- |
| `FUN_0044F0C0` | the wind owner's particle form, for class-31 trails (`FUN_0043F290` passes mass 5): on the selected side of the sea, pulls the velocity toward the current wind vector scaled by the capped clearance above the upstream terrain, as `FUN_0044EC60` does, then applies the subtraction drag |
