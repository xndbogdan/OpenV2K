# V2000 In-Game Control Scheme (ground truth)

Reverse-engineered from `V2000.EXE` + `decompiled/bulk/game_logic.c` (multi-agent
workflow, 2026-07-01). Every gameplay key resolves through a **static data-driven
binding table**, not per-scancode `if` branches. VAs are ImageBase 0x400000.

> **2026-07-02 correction** (see [PLAYER_CRAFT.md](PLAYER_CRAFT.md) for the full
> RE): the hover column below originally over-generalized the fly-mode reading.
> In HOVER, the pitch channel (UP/DOWN + S/X) drives a **separate gun-barrel
> elevation joint** (`weapon_state+8`, clamp −0x800..+0x3000) — the body does
> not pitch or translate from it; forward propulsion is the **SPACE throttle**
> channel. In FLY the barrel is decayed to 0 every frame (**aim locked**, trigger
> still works) and the pitch channel becomes body-pitch rate → tilt-to-fly.
> The keymap table below has been fixed accordingly.

## Pipeline

DirectInput poll `0x004AC6D0` (GetDeviceState `0x004AC869`) → 256-byte DIK buffer
`0x004FED80` → callback `FUN_00472560` builds key-down bitmask `0x004FBD78`
(LEVEL-only, no edge logic) → binding evaluator `FUN_00471DE0` (`game_logic.c:52193`)
walks the table and writes channel values/hold-times into the control struct `S` →
reader **`FUN_004445E0`** (all modes) collapses channels into the motion vector at
`S+0x280` → per-frame update **`FUN_00446640`** (`:35658`) applies it via the
mode-selected integrator (`0x004CD8D0[style]`).

**Binding table @ `0x004C2B38`** (29 × 20-byte records). `FUN_00471DE0`
interprets bytes `+4..+7` as keys that must be down and bytes `+0x0C..+0x0F`
as keys that must be up; the latter field was previously mislabeled as a
modifier. Descriptors @ `0x4CD838` (8-byte `{callback, flag}`; `flag==6 &
callback==NULL` = analog/held axis, `callback!=NULL` = discrete press). Slot map @
`0x004CDBA0`.

**Bindings are IDENTICAL in both modes** — hover vs VTOL differ only in the
integrator that interprets the same motion vector, not in the keys.

## Keymap — KEY → HOVERCRAFT | VTOL/HELI

| Key (DIK) | Type | Hovercraft | VTOL/Heli |
|---|---|---|---|
| **SPACE** 0x39 | held | throttle → **forward propulsion** (fan spin-up; no fuel) | powered **ascent** (burns fuel) |
| **RSHIFT** 0x36 | held | throttle **down** / brake (same-direction fan spin-up) | descend (same-direction fan spin-up) |
| **UP** 0xC8 | held | **gun depression** (aim down; body unaffected) | body nose-down → **forward** |
| **DOWN** 0xD0 | held | **gun elevation** (aim up) | body nose-up → back |
| **LEFT** 0xCB / `,` | held | **steer/yaw left** (direct) | bank-turn left (yaw+roll) |
| **RIGHT** 0xCD / `.` | held | **steer/yaw right** (direct) | bank-turn right (yaw+roll) |
| **S** 0x1F | held | gun depression, finer 0x900 scale | body nose-down; suppresses SPACE's separate powered-pitch coupling, not Self Righting |
| **X** 0x2D | held | gun elevation, finer 0x900 scale | body nose-up; suppresses SPACE's separate powered-pitch coupling, not Self Righting |
| **ENTER / right mouse / joystick button 1** | held\* | **fire primary weapon** | fire (**NOT locked**) |
| **/** 0x35 (A up), **A** 0x1E (/ and LSHIFT up) | held | fire, as ENTER | same |
| **A + /** together | press | special-weapon deploy (cap 4; cb 0x00444400) | same |
| **E** 0x12 | press | rotate the hold: its first row moves to the end, so the next D drops it | same |
| **B/PgDn/LShift/L** | press | next weapon | same |
| **V/PgUp/CapsLock/K** | press | previous weapon | same |
| **D** (LShift up) | press | beam-out / drop (`entity+0x20E=−80`) | same |
| **C** (LShift up) | press | beam-in / collect (`entity+0x20E=+80`) | same |
| **TAB** 0x0F | press | **Hover↔VTOL toggle** (cb 0x004442B0) | toggle back |
| **Mouse X / joystick X** | analog | steer (see [mouse and joystick](#mouse-joystick-and-pointer)) | bank-turn |
| **Mouse Y / joystick Y** | analog | gun aim: pulling back elevates | body pitch: pushing forward drops the nose |
| **Left mouse / joystick button 2** | held | same as SPACE | same as SPACE |
| **Mouse wheel** | per frame | towards you: next weapon; away: previous | same |
| (none) | held | VTOL vertical ±0xA00: descriptors `0x4CD8B0`/`0x4CD8B8`, which no table binds, the console ones included | same |

SPACE and RSHIFT contribute `+0x10000` and `-0x10000` to one signed throttle
channel, but fan speed uses that channel's magnitude. Either key therefore
accelerates the fan in the same rotational direction; holding both cancels to
the idle fan rate.

The weapon/target labels above were corrected from accepted retail evidence on
2026-07-20. Callback `0x00444180` walks controller descriptor slots forward;
`0x00444210` walks them backward. Their binding groups are respectively
B/PageDown/Left Shift/L and V/PageUp/Caps Lock/K. Callback `0x004442E0`, bound
to E, instead rotates the player's hold (its Sub-J rows, 12 bytes each)
through `FUN_00418980`: the first row moves to the end, where the next drop
takes it. The port binds it. A 1-kHz pickup/fire capture independently observed four
Left-Shift weapon changes as active-slot transitions followed by complete
descriptor swaps. The older action-name interpretation had these families
reversed even though its raw key grouping was correct.

The craft descriptors with callbacks: `0x4CD850` held fire (the PC's),
`0x4CD858` the special-weapon deploy `FUN_00444400`, `0x4CD860` D,
`0x4CD868` C, `0x4CD870`/`0x4CD878` the weapon walks, `0x4CD8C0` TAB
(`FUN_004442B0`) and `0x4CD8C8` E (`FUN_004442E0`).

| Routine | Does |
| --- | --- |
| `FUN_004443B0` | the PC's held-fire descriptor callback (`0x4CD850`): while the key is down, reads the controller's record `+44` (`FUN_004715E0`) and, when it is nonzero, runs the special-weapon deploy (`FUN_00444400`) |
| `FUN_00444070` | the craft set's D callback (descriptor `0x4CD860`): on a press, starts a beam-out (`+20E` = -80) when the beam is idle and cancels a beam-in in progress |
| `FUN_004440A0` | the craft set's C callback (descriptor `0x4CD868`): on a press, cancels a beam-out in progress and starts a beam-in (`+20E` = +80) when the beam is idle |

\* A foreground retail capture observes Enter and right mouse feeding the same
held trigger. This supersedes the earlier Ctrl inference from the isolated
input-reader decompile; Ctrl does not fire in the captured retail configuration.
The table's Ctrl records name descriptor `0x4FE6A0`, an empty descriptor
whose slot-map entry (`0x004CDBA0`) is the controller's `+0x44`: Ctrl alone
does nothing, but `FUN_004443B0`, the fire descriptor's callback, deploys the
special weapon (`FUN_00444400`) when fire is pressed while Ctrl is held. The
press is the fire descriptor's shared counter rising, so any fire source
counts (a key, the right mouse button, joystick button 1).

Fire has three keyboard records, each excluding a chord: ENTER requires LALT
up (LALT+ENTER is the Full Screen toggle, bound by the screen sets below), `/`
requires A up, and A requires `/` and LSHIFT up. Record `0x004C2BB0` then binds
A and `/` held together to the special-weapon callback `0x00444400`. The older
table read A alone as the special deploy and LALT+ENTER as a confirm. These
rows are static readings that no capture has exercised yet. The port binds
them as the table does: `/` and A fire with their exclusions, Return fires
with LAlt up, and a fire press while Ctrl is held deploys as the chord
does.

The beam bindings deliberately **exclude** LShift. Their raw records require
DIK D (`0x20`) or C (`0x2E`) at `+4` and place DIK LShift (`0x2A`) in the
must-be-up field at `+0x0C`. A discrete edge therefore occurs when C/D is
pressed while LShift is up, or when LShift is released while C/D remains held;
holding LShift suppresses the binding. The older `C+LShift` / `D+LShift`
reading inverted this field's meaning. Each edge starts an 80-ms countdown
that retail loses at its 125-fps cap; the port's default
[`beam_commands` fix](PLAYER_CRAFT.md#beam-attachment-and-weight-interaction-resolved-2026-07-13)
keeps it.

**Motion vector `S+0x280`:** +0x00 turn/heading; +0x02 pitch channel (UP/DOWN
scale 0xD80 and S/X scale 0x900 sum here) — routed per mode:
hover → gun-barrel joint, fly → body-pitch rate; +0x04 vertical (VTOL); +0x08
throttle (hover forward propulsion / fly ascent); +0x0C fire. VTOL's bounded
SPACE coupling and subsequent Self Righting recurrence are separate fly phases.

**Retail VTOL attitude observation (2026-07-17):** SPACE supplies lift but does
not level the body. In the captured Self Righting mode 10, the normal-player
`FUN_0041A690` recurrence seeks raw pitch 6028/6029 with no thrust. SPACE's
bounded `-pitch/6` coupling balances that seek at about 1854 (10.2° nose-down),
so the craft eventually drifts forward; sustained UP balances near 10469
(57.5° nose-down), while sustained DOWN balances near -7572 (41.6° nose-up).
Holding an approximately level attitude therefore requires brief UP/DOWN
corrections chosen by eye, not a fixed programmable cadence. After backward
travel, releasing pitch while SPACE remains held returns toward the 10.2°
forward equilibrium. Modes are materially different: 0 disables pitch
correction and 1 damps toward level, while 2..15 seek progressively steeper
nose-down targets. Runtime traces retain key edges and the full body basis so operator
corrections can be separated from lift/ceiling response.

LEFT/RIGHT use the same type-46 Sub-D signed-word step in both modes. VTOL also
subtracts that step from roll before its near-surface force correction, after
which `FUN_0041A690` applies one `roll -= ((dt>>10)*roll)>>8` damping pass. The
trimmed July 17 trace replays all 53 clean sustained steering transitions
exactly; short partial-key frames remain a duty-cycle sampling limitation.
Retail weighs each of the reader's ten held keys by its time held within
the frame (`FUN_00471400`: the value record's on-time since the frame
pump's stamp), clamped to the frame's duration `dt`: the arrows give
`(sensitivity × held / 15) × 0xD80 / dt`, S and X `held × 0x900 / dt`.
Space and Right Shift give `(held << 14) / (dt >> 2)` in Q16 (one once
held all frame), the powered VTOL coupling's limit is `held × 0x600 / dt`
(at most `0x600`), and fire is on for any on-time.

The on-time (`FUN_004715F0`, `FUN_00471400`): each frame's drain restamps
the records that are on with the previous drain's time and zeroes their
on-time, then applies the queued key events in order, a record turning off
adding the time since its stamp and one turning on taking the event's time
as its stamp; the read adds the time from the stamp to this drain. Event
times are `timeGetTime` milliseconds (`FUN_00495FF0`), taken when the
input is queued (`FUN_004717C0`). A record with exclusions (fire's `/`
with A up) turns on and off as its keys match. The port does the same over
each frame's key events with SDL's millisecond event timestamps, placed
between the previous poll and this one; the mouse and joystick, sampled
once a frame, hold their records all frame, as do scripted
(`--input-replay`) and fixed-step frames' events, which count from the
frame's start.

The pitch-channel signs are statically conclusive: binding records `0x4C2CC8`
(UP) and `0x4C2CF0` (DOWN) map through slots `+0x50/+0x54`; the reader adds UP
and subtracts DOWN. Hover then performs `barrel -= channel/2`. Consequently
UP/S depress the gun and DOWN/X elevate it. Positive barrel angles are world-up;
the asymmetric clamp allows only 11.25° depression but 67.5° elevation.

**NOT bound in the 29-row craft table (definitive):** keys 1–6 (the menu set
binds them to force a deathmatch world, below); zoom; HUD toggle; self-right
keypress (it's an options auto-stabilize setting → `S+0x20C`); boost; horn;
secondary-fire.

**Fullscreen map is bound separately:** gameplay also registers UI descriptor
`0x004C2AD8`, whose keyboard row at `0x004C26D0` binds DIK **M** (`0x32`) to
`FUN_00456610`. A press with `session+0x296 > 4` and `0x004F741C == 0`
switches to map descriptor `0x004D0A68`. The map's own table at `0x004C4610`
binds M (along with its cancel/action aliases) to `FUN_00456650`, returning to
gameplay descriptor `0x004D0950`. No arrow, keypad plus/minus, pan, or zoom
binding exists in the map keyboard or joystick tables.

## Mouse, joystick and pointer

FGDK gives each input device a type, and the type selects that device's row
in the active binding set. `FUN_004292A0` always returns 0 on the PC, so play
uses craft set `0x004C4120`: slot 0 is the keyboard table above, slot 1 the
mouse and slot 2 the joystick. Slots 6 and 7 hold console-pad tables that no
PC device uses. Menu sets bind only the keyboard and those console slots, so
the mouse and joystick do nothing outside the craft.

**Sensitivity scales every analog axis.** Each device axis passes its
adapter bias, then the axis scale 2 (a 32-bit product), then a Q31 gain
(`FUN_004721F0`): `axis = ((raw + bias) × 2 × gain) >> 31`. The gain is
`(Sensitivity << 27) + 0x7FFFFFF`, roughly `(s + 1) / 16`: `0x57FFFFFF` at
the default 10, `0x7FFFFFFF` at 15, `0x07FFFFFF` at 0 ("Off"). The game
module's open (`FUN_0044E1F0`) sets it from the loaded settings and the
Sensitivity row (`FUN_0043B8C0`) whenever it changes; both go through
`FUN_00428EA0`. The executable's static `0x40000000` (unit gain) is never
the live value. The figures below are at the default Sensitivity.

**Mouse.** A DirectInput `GUID_SysMouse` device with relative axes, read in
the background (the game never sets a cooperative level). Binding table
`0x004C2DE0`:

| Input | Reader effect | Hovercraft | VTOL |
|---|---|---|---|
| X | turn `+= 200·axis(Δx)` (mickeys, right positive; 1 mickey → 1, 3 → 4) | steer | bank-turn |
| Y | pitch `+= -200·axis(Δy)` (towards the player positive) | pull back: elevate gun; push: depress | push: nose down, forward; pull: nose up |
| Wheel | one weapon step per reader call when the total changed | towards the player: B's step (`0x004441D0`); away: V's (`0x00444260`) | same |
| Button 1 (left) | both SPACE descriptors (`0x4CD838` throttle, `0x4CD848` positive-thrust gate) | thrust | ascent and powered-pitch gate |
| Button 2 (right) | fire descriptor `0x4CD850`, shared with Enter | fire | fire |

The analog binding scales each axis by -400 and Q31 one half. The mouse
thread (`FUN_004AC430`) adds every DirectInput sample's movement to a running
total (`004FC628`) and calls the callback, which scales the *total* and stores
it in the axis' value record. The reader adds `previous - current` of X and
`current - previous` of Y as signed words, so one fast frame can wrap: 164
mickeys exceed `0x7FFF`. Because the total is scaled, a fraction of a
device-scaled mickey carries into the next frame (at Sensitivity 10, one
mickey a frame for three frames reads 1 + 1 + 2, not 1 + 1 + 1); the port
scales each motion event the same way (`MouseReader`). The wheel consumer holds
the negated `lZ` total. The reader steps forward when it rose and backward
when it fell, never more than once per call.

**Joystick.** WinMM: `FUN_004AC110` probes up to 16 devices with
`joyGetPosEx`/`joyGetDevCapsA`, and `FUN_004AC2A0` polls them every 20 ms with
`JOY_RETURNALL | JOY_RETURNCENTERED`. The type-2 adapter row of `0x004CA448`
subtracts `0x8000` from each axis. Binding table `0x004C2E90`:

| Input | Value | Effect |
|---|---|---|
| X | `axis(x) >> 3`, then the dead zone | turn, right positive |
| Y | `-axis(y) >> 3`, then the dead zone | pitch, forward positive: depress gun or nose down |
| Button 1 | fire descriptor | fire |
| Button 2 | both SPACE descriptors | thrust |

The reader's dead zone (`0x0044463F..0x00444663`) maps `v < -2000` to
`v + 2000`, `-2000 <= v < 2000` to 0 and larger values to `v - 2000`. Full
deflection is therefore about ±3632 words at Sensitivity 10 (a held arrow is
2303), ±6192 at 15, and at 0 the stick never leaves the dead zone. Z, R,
U, V, the POV hat and buttons 3 onward are unbound.

**Reader order** (`FUN_004445E0`): clear turn and pitch; read the two joystick
terms; compute the arrow terms; in Relative mode add arrows plus joystick to
pitch and turn, in Absolute mode pass those sums and settings `+0x28` to
`FUN_00444B90`; then mouse Y, the S/X term, mouse X, the console-only vertical
terms, the wheel step, throttle and fire. Every channel update is a signed
16-bit addition.

**Absolute mode** (Joystick setting Absolute, `FUN_00444B90`):
`magnitude = isqrt(pitch² + turn²)` (`FUN_00457730`) and
`bearing = asin(pitch / magnitude)` (`FUN_00457F70`), mirrored to
`-0x8000 - bearing` for leftward input. The arcsine table at `0x004D34D0` is
exactly `floor(asin(i/1024) / 3.14159 × 32768)` for `i = 0..1023`. The bearing
is a heading word: 0 faces world +X and `0x4000` world +Z, whichever way the
craft faces. Ground styles 0 and 4 subtract `(bearing - heading) ×
2·magnitude >> 15` from turn. Flying styles 1 and 3 do the same, but with
Absolute Mode enabled ("Full") a bearing more than a quarter turn off the nose
uses `±0x7FFF - offset` and a negated magnitude, and pitch becomes
`((2·magnitude - body_pitch) × (0x2000 - |turn|)) >> 15 + trunc(body_pitch/4)`.
Style 2 ignores the request. The arrow keys feed the same sums, so Absolute
mode makes them compass controls too. The saturated ratio
`(pitch ^ magnitude) | 0x7FFFFFFF` is -1 for straight-back input, which
therefore aims at bearing 0, or `-0x8000` with any leftward component, rather
than `-0x4000`.

**Pointer.** The window procedure `FUN_00495A00` answers `WM_SETCURSOR` with
`SetCursor(NULL)` only while the game is focused and full-screen
(`0x004FEE8C`, written by the display-mode routines `FUN_004A8C30` and
`FUN_004A8D90`), in menus and in play alike. Retail never confines the
pointer. DirectInput keeps reporting relative motion after it reaches the
screen edge.

### Port behaviour

- In focused play the port uses SDL relative mouse mode. It hides the pointer
  and keeps it in the window so motion keeps arriving at the edge, where a
  windowed retail game shows a free pointer. Menus leave the pointer free:
  hidden over a full-screen game as in retail, visible in a window. Losing
  focus, the F12 debug window and the tilde console free it at once.
- SDL's raw relative motion stands in for DirectInput mickeys. The reader
  terms, wheel step and button bindings are exact. Modern mice report many
  more counts per inch than 1999 mice, so the same gain feels much faster, and
  a fast flick can wrap the word just as it would in retail.
- Pads with an SDL controller mapping are numbered the way Windows' legacy
  joystick API numbers an XInput pad: left stick on X/Y, the south button (A)
  is button 1 and fires, the east button (B) is button 2 and thrusts. Other
  joysticks use their first two axes and their own button order. The port
  reads the first attached device every frame instead of on WinMM's 20 ms
  timer.
- The mouse thread's total runs in every game state, and the craft's value
  records follow it only while the craft's binding set is the active one
  (retail lab, packets written to `FUN_004AC430`: a pause or the map leaves
  the record where it was, and the next sample in play applies all the
  movement made meanwhile; 10 mickeys during a pause, then 1 mickey, read as
  `0x0BB8` at Sensitivity 10). A new local controller (`FUN_00442ED0`: a
  world that is not a campaign warp) starts the record and the reader's
  last-seen value at zero while the total carries on, so its first sample
  applies the whole scaled total (100 mickeys before the world, then 1,
  read as `0x6BD0`, which is 138 device mickeys); with no sample the reader
  reads nothing. The port keeps one `MouseReader` for the run, totals every
  motion event in any state, delivers it in play and resets the records at
  each such world. SDL reports motion only while the pointer is captured, so
  motion with the window in the background or the pointer free in a menu
  reaches the total only with `fixes.ignore_background_mouse` off, on
  Windows: a raw-input reader (an input sink on a window of its own, as
  DirectInput's background mouse) gives the unaccelerated device counts, and
  listens only while SDL has no capture, because the process has one raw
  mouse registration and SDL's relative mode takes it. Elsewhere the option
  has no effect.
- The Hover barrel moves by `-(pitch / 2)` once per callback, as in retail,
  instead of scaling by the 50 Hz tick. Keyboard aim speed follows the frame
  rate as it does in retail, and mouse aim is the same at any frame rate.

## Every binding set

Each screen installs one binding set; play installs the craft set together
with the in-play set. A set is 24 dwords: slots 0, 1, 2, 6 and 7 hold digital
tables for the keyboard, mouse buttons, joystick buttons, a digital console
pad and an analog console pad, and slots 13, 14 and 19 hold the analog tables
of the mouse, the joystick and the analog pad. A digital record names a
descriptor, up to four inputs that must be down and up to four that must be
up. The PC never creates a pad device, so the pad slots keep the console
version's layouts unused; they are listed below as that version's controls.
Pad inputs are PlayStation pad bit numbers plus one: Select, L3, R3, Start, Up,
Right, Down, Left, L2, R2, L1, R1, Triangle, Circle, Cross, Square.

The PlayStation release (PAL `SLES_005.45`) installs the same sets, so the
console column below is that version's actual layout. It has four pad device
types: 6 a digital pad, 7 a DualShock-class pad in digital mode, 8 an analog
pad and 9 a DualShock-class pad in analog mode, with the analog tables in
slots 20 and 21. Types 6 and 7 share one table and types 8 and 9 another; the
two have the same rows, and both match the PC's slot-6 copy row for row. The
PC keeps them as slot 6 (digital) and slot 7 (analog), with the analog table in
slot 19. The one difference is the craft sets' fire descriptor: a plain held
flag on the console, one with a callback on the PC.

| Screen (set) | Keyboard | Original console pad |
|---|---|---|
| Frontend menus (`0x004C0818`) | arrows move; ENTER (LALT up) or SPACE select; ESCAPE (no SHIFT) back; SHIFT+ESCAPE quit to the desktop; LALT+ENTER Full Screen toggle; 1–6 force deathmatch world 1–6 (the host, entering a network game) | D-pad moves, Cross selects, Triangle goes back |
| Intro movie (`0x004C0B28`, player `FUN_0042AAE0`) | ENTER or SPACE skip to the next mode (`FUN_0042ADA0`); ESCAPE runs the menu back handler | every button skips: Start, Select, D-pad, the four face buttons, L1, L2, R1, R2 |
| Attract demo (`0x004BEC70`, `FUN_00426320`) | ENTER applies, ESCAPE leaves, LEFT/RIGHT step a 16.16 value by one, LALT+ENTER | Cross, Triangle, Left/Right |
| In play (`0x004C2AD8`, beside the craft set) | SPACE or ENTER continue, and while session state `+0x296` is 4 or less skip the level opening; ESCAPE (no SHIFT) or P pause, also skipping the opening; SHIFT+ESCAPE abort the mission (`+0x28D`); M map (state above 4); T (LSHIFT up) toggles the Targetter (settings `+0x34`); LSHIFT+C/E/R/A/T/H/S/O/Q type cheat digits 1–9 (`FUN_00455BD0` compares eight digits with the table at `0x4D1330`); F8, F9, F11, F12 and LSHIFT+D run the [cheats](CHEATS.md)' actions, each gated by a bit of the session's cheat word `+0x1C4`; LALT+ENTER | Cross, Square, Circle or Triangle continue; Start pauses; Select opens the map; Start+Select aborts; R1 with Left, Right, Triangle, Circle, Cross, Square, R2, L1 or L2 types digits 1–9; Cross+R1 is the debug spawn; the right stick moves the camera (below) |
| Briefing (`0x004C2580`; "Press S to Save, Space to Continue") | S save; SPACE, ENTER, ESCAPE or N continue; SHIFT+ESCAPE abort | Triangle saves; Start or Cross continues; Start+Select aborts |
| In-game menus (`0x004C45B0`: the pause and save menus, and a suspended game's) | arrows; ENTER confirm; ESCAPE back; P pause; SHIFT+ESCAPE abort | D-pad; Cross; Triangle; Start; Start+Select |
| Full-screen map (`0x004C4730`) | M, ESCAPE, SPACE, ENTER, A or `/` close | Cross or Select closes |
| Craft (`0x004C4120`) | the keymap above; mouse and joystick in slots 1, 2, 13 and 14 | configuration 0 below |

The screen text names only keyboard keys: `Press S to Save, Space to
Continue` (global string 25, under the progress map) and `Press Fire`. The
string table also has `<Enter> select, <Escape> back` (id 19), but no PC menu
row names it and no code reads its slot. After a pad press the port names the
pad's buttons in string 25 (`fixes.pad_prompts`, on by default; not under the
PC original layout, where the pad does nothing there): `Press Y to Save, A to
Continue`, or `Press Triangle to Save, Cross to Continue` on a PlayStation
pad.

The briefing set's four continue records (ESCAPE with both Shifts up, SPACE,
N, and ENTER with Left Alt up) share `FUN_00455CC0`'s descriptor, which acts
when its count of satisfied records leaves zero, so a second continue key over
a held one does nothing. Each key continues the same way (labs `g149-n`,
`g149-return`, `g149-escape` and `g149-space`: the cue at pass 2000, the next
world built at 2054); the port runs all four.

### In-play callbacks

The in-play set's callbacks take the session and a key state; most act on a
press. The cheat actions test bits of the session's cheat word `+1C4`
([cheats](CHEATS.md)); the port runs all of them.

| Routine | Does |
| --- | --- |
| `FUN_00455AB0`, `FUN_00455AD0`, `FUN_00455AF0`, `FUN_00455B10`, `FUN_00455B30`, `FUN_00455B50`, `FUN_00455B70`, `FUN_00455B90`, `FUN_00455BB0` | type cheat digits 1 to 9 (`FUN_00455BD0`) |
| `FUN_00455C90` | unless the game is suspended (`004FE60C`), plays menu cue 3 and sets the abort flag `+28D`, which ends the mission in that pass ([the frontend after an abort](MENU_SYSTEM.md)); the port runs it in play, on the progress map and in the pause and save menus. FGDK's records split Escape on either Shift: SHIFT+ESCAPE aborts, ESCAPE with both Shifts up pauses or goes back |
| `FUN_004564B0` | unless suspended, plays cue 3 and pops a screen (`FUN_0043A9A0`) |
| `FUN_004565E0` | toggles the Targetter (settings `+34`); the port binds it |
| `FUN_00456420`, `FUN_00456440`, `FUN_00456460`, `FUN_00456480` | move the menu cursor up, down, left and right (`FUN_0043C4A0`, `FUN_0043C1E0`, `FUN_0043C6C0`, `FUN_0043C720`) |
| `FUN_00456590` | steps the session's body selector `+2B0` through 0..3 and gives it to the craft (`FUN_00447C70`) |
| `FUN_00455DB0` | with cheat 0 (word bit `1`), delivers `[2,3]/[3000,3000]` to the session's body `+2A8` through checked damage |
| `FUN_00455E20`, `FUN_00456050` | with cheat 1 (word bit `2`; the second on key state 2 only), play cue 3 and give the player every Cheats -> Weapons entry, the menu rows whose callback is `FUN_00455F50` |
| `FUN_00455EB0`, `FUN_00456070`, `FUN_00456100` | with cheat 2 (word bit `4`), give the living player power-up operations (`FUN_00413600`, amount above the operation byte): `0x33` with 200000 less the controller's fuel, `0x37` with 40000 less its health, and `0x35` with 100000 |
| `FUN_004562B0` | clears all six cheat enables (`FUN_00450FC0`) and pops a screen |
| `FUN_004564E0` | an in-play debug action: on a press, steps the controller's craft type (`+190`, `FUN_00447C60`) to the next of the 18 entries at `0x4D13B8` whose world mask has the current world, rebuilds the player as that type (`FUN_00447C20`, keeping it in phase 4), and stores its body handle at `+2A8` |

Both `FUN_004564E0` and `FUN_00456590` are developer debug actions whose descriptor slots at `0x004D06E8` and `0x004D06F0` are unreferenced in shipped retail data: direct E8/E9 scan of `.text` finds zero code xrefs, and neither is bound in table `0x004C26D0` or any other input set. Their private helpers `FUN_00447C20`, `FUN_00447C60`, and `FUN_00447C70` have no other callers and are excluded with them in `status.csv`.

After any pause, the resume `FUN_004512E0` sets session `+264` to 500,000
µs. The simulation chain's head `FUN_0044FE20` lowers it by each frame's
delta, and while it is above zero the craft reader `FUN_004445E0` returns
before its fire word (`+0x0C` of the motion vector), which stays zero
(`FUN_00456C90`). So for half a second after Continue, P, Escape or the
window's return, holding Return, the joystick's fire button or the right
mouse button fires nothing. The port gates the primary trigger the same
way, counting its frame deltas.

### Original console controller layouts

Five more craft sets (`0x004C4180`, `0x004C41E0`, `0x004C4240`, `0x004C42A0`,
`0x004C4300`) repeat the keyboard, mouse and joystick tables and differ only in
the pad slots: the console version's six controller configurations. The
console's Controls screen offers them as Controller Config (setting
`0x800E3AF4`), named Relative 1, Relative 2, Relative 3, Absolute 1, Absolute 2
and Absolute 3, and play installs the chosen set (`0x80087750`). The choice
also sets the Joystick word (settings `+0x08`, the PC's Joystick
Absolute/Relative option): Relative for 0–2 and Absolute for 3–5
(`0x800694D4`), so the console screen has no separate Joystick row. The PC
always uses configuration 0 (`FUN_004292A0` returns 0). In all six the D-pad
pitches and turns like the arrow keys, and R1 also works as a shift.

| Action | 0 Relative 1 | 1 Relative 2 | 2 Relative 3 | 3 Absolute 1 | 4 Absolute 2 | 5 Absolute 3 |
|---|---|---|---|---|---|---|
| Throttle (SPACE) | Square | Cross | Cross | Square | Cross | Cross |
| Reverse throttle (RSHIFT) | Circle | Circle | R1+Cross | R1+Square | R1+Cross | R1+Cross |
| Fire | Cross | Square | R2 | Cross | Square | R2 |
| Special weapon | Cross+L1+L2 | Square+R1+R2 | R1+R2 | R1+Cross | R1+Square | R1+R2 |
| Hover/VTOL (TAB) | Triangle | Triangle | Triangle | Triangle | R2 | Triangle |
| Next weapon | L2 | R2 | L2 | R2; R1+Down; R1+L2 | Circle; R1+Down; R1+L2 | Square; R1+Down; R1+L2 |
| Previous weapon | L1 | R1 | L1 | R1+R2; R1+Up; R1+L1 | R1+Circle; R1+Up; R1+L1 | R1+Square; R1+Up; R1+L1 |
| Beam in / collect (C) | R1 | L1 | Square | Circle | Triangle | Circle |
| Beam out / drop (D) | R2 | L2 | Circle | R1+Circle | R1+Triangle | R1+Circle |
| Next target (E) | R1+R2 | L1+L2 | R1+Square; R1+Circle | R1+Triangle | R1+R2 | R1+Triangle |
| Pitch fine (S/X) | | | | L2 / L1 | L2 / L1 | L2 / L1 |

Most single-button entries require R1 up, and fire requires the special
weapon's other buttons up, so a chord never also triggers its parts, as on
the keyboard. The console driver drops L3 and R3 (`0x800D07B4` keeps inputs 1
and 4–16), so neither stick click does anything.

The console driver stores the left stick as axes 0 and 1 and the right stick
as axes 2 and 3 (`0x800D07B4`, reordering libpad's right-stick-first buffer).
The craft's analog table (PC `0x004C40D8`, console `0x800149E8`) sends the left
stick's X and Y to the same turn and pitch channels as the PC joystick. Its
adapter row (`0x004CA528`) subtracts `0x80` from each axis, as the joystick's
subtracts `0x8000`, and the table scales by 32, so full deflection is about
±4096, the joystick's range, before the reader's dead zone. The in-play set's
analog table (PC `0x004C2A90`, console `0x80013748`) gives the right stick to
the chase camera: X, scaled by −8, feeds the parameter-3 controller
(`0x004F71C0`) and Y, scaled by +8, the parameter-4 controller (`0x004F71C8`).
`FUN_0040ED10` moves the eye sideways by distance × parameter 3 / 2048 and
adds parameter 4 to the `0x800` chase distance. Without a pad the PC keeps
both at zero.

### Controller detection

Retail probes up to 16 WinMM joysticks once, when input starts
(`FUN_004AC110`, through the device driver table at `0x004C5800`), and reads
them every 20 ms (`FUN_004AC2A0`). A failed read keeps the device's last state
and nothing probes again, so a joystick plugged in later is never seen and an
unplugged one keeps its last position and buttons.

The console follows pads continuously. libpad reads both ports, and a
multitap's four slots, and FGDK's poller (`0x800CFCD8`) runs every 8 ms. A
slot without a pad reads as input 31 alone (`0x800D0840`). A console-only set
(`0x800104B0`) binds input 31 of every device type to an absent flag, and
`0x8001A228` counts the open devices whose flag is clear. In play, past the
level opening, a count of zero takes the same pause steps as Start
(`0x8008B948`; Start's handler is `0x8008C334`), but the pause screen
(`0x80015750`) holds the single line "Suspended" instead of the pause menu. The in-game text
also has "Paused - please insert controller" (console text 108, PC 132); what
shows it is not traced.

The port opens every device SDL announces, at start-up and when one is
plugged in, as an SDL game controller when SDL has a mapping and as a plain
joystick otherwise, and drops it when it is removed. Each frame it reads the
device used last, or the first attached one until any is used. A button, or a
trigger or axis freshly pushed (a stick past half deflection), makes a device
the active one, and the buttons still held on the previous pad are released.
A lever or pedal resting at an end does not count, however it jitters: an
axis counts again only after coming back below three eighths, and its first
reading only records where it rests. SDL looks for
devices on its own thread (`SDL_JOYSTICK_THREAD`), so a scan on Windows does
not hold up a frame.

Plugging a controller in or out after start-up, and a change of the pad in
use (Xbox or PlayStation by SDL's pad type), reach the game as events. Session
replays record them, and `--input-replay` scripts them (`Pad Xbox`, `Pad
PlayStation`, `Pad:<control>`).

Unplugging the controller in use during play opens the pause menu
(`fixes.pad_removal_pause`, on by default), unless a key or mouse button was
pressed since its last button. Not in the level opening, the maps, a menu, a closing or attract
scene or a network game. Under the PC original layout the retail menus ignore
joysticks, so a replugged pad cannot continue; the keyboard does.

Plugging a controller in or out also shows one line at the top of the screen
for 2.5 s (`fixes.pad_notice`, on by default): the device's name where the
menu font can write it, else "Controller connected". It shows in play, the
menus and the maps, not over the movie, cinematics or loading cards.

### Console vibration

The console's Controls screen has a Vibration function row (0–15, settings
`+0x38`). Its item flags (8) differ from the other rows' (3); the condition
they select is not traced. The PC keeps the row hidden (flags 0), with the
setting at `+0x40`, default 15. Five craft contact callbacks submit a strength
scaled by the setting and clamped to `0xFF` (console `0x80077D50`,
`0x80077EDC`, `0x800781E0`, `0x800786B8` and `0x80078884`; PC `0x00447B9F`,
`0x00447D35`, `0x00447F4F`, `0x0044832B` and `0x00448513`). Each runs only
when the craft's controller lookup (`FUN_00443AF0`) succeeds:

| Callback | When | Strength |
|---|---|---|
| `FUN_00448280` | Hover/VTOL terrain strike | `vibration × (inward − 0x200) / 15` |
| `FUN_00447AF0` | dying bounce on terrain or water | the same |
| `FUN_00447C90` | static-object contact | the same |
| `FUN_00447D70` | pair contact with a body that is not a pickup (no capability `0xC00`) | `vibration × (d − 0x200) / 45`, `d` the integer root (`FUN_00457730`) of the two velocities' (`+9C..+A0`) squared difference, its low word compared as a signed short |
| `FUN_004484A0` | the craft's damage modifier, on every filtered hit (`FUN_00415040`, `FUN_00414E10`), dying or not | `vibration × (damage − 2000) / 15` |

`inward` is the speed into the contact normal (the Q12 dot product, negated),
and each strength must exceed its `0x200` or 2000 floor; all are clamped to
`0xFF`. The damage modifier also covers collision damage, which the common
response (`FUN_004141D0`) delivers through `FUN_00415040`, and the terrain
strike's selector-7 burn. Submission walks the output bindings (PC
`FUN_00471460`, console `0x800D5B10`) to each bound device's output hook (PC
`FUN_00494DE0`, console `0x800A6A10`). The PC registers its keyboard
(`0x004D4B68`), mouse (`0x004D6640`), WinMM joysticks (`0x004D6610`) and the
device at `0x004D6900` without an output hook, so `FUN_00494C90` installs the
zero-return `FUN_00438050` and the PC's strengths go nowhere.

On the console the pad's output routine (`0x800D090C`) stores the strength as
that pad's level (a byte store, so the last submission wins). The driver gives
libpad a two-byte actuator buffer per pad (`PadSetAct`) and aligns the
actuators on DualShock-class pads in libpad's stable state, resending every 25
polls. Each 8-ms poll turns the small motor on when the level is at least
`0x20, 0x60, 0xC0, 0x40, 0xA0, 0x80, 0xE0` indexed by the video frame mod 7
(`0x800EE848`; the frame count `0x800F1598` is advanced by the vertical-blank
callback `0x800DC79C`, 50 times a second on the PAL release): a level of `0xE0`
or more runs it every frame, and each `0x20` below that drops one frame in
seven. The poll then multiplies the level by 15/16 (`(level × 15) >> 4`), so a
full-strength hit buzzes for 30 polls, 240 ms, thinning out as it fades. The
large-motor byte is never written.

**Port.** A pad playing the Console original or Remastered layout is a
console pad, so it vibrates as the PlayStation's does
([`pad_vibration.rs`](../../crates/v2k-game/src/pad_vibration.rs)): every
callback above submits its strength, and a driver with the console's level,
8-ms polls, 50-Hz pattern and 15/16 fade runs the pad's small motor. Under the
PC original layout a pad is a WinMM joystick, which has no output hook, so it
stays still, as do plain joysticks under any layout. The vibration scale is the
PC's hidden `+0x40`, 15, since the PC shows and saves no Vibration row. Two
approximations: the motor is SDL's high-frequency (small) rumble at full speed,
the nearest SDL has to the DualShock's fixed-speed motor; and the port runs the
polls once a frame and sends the last poll's motor state, where the console
updates the pad on every poll.

## Binding sets and devices (STATIC)

Each device with bindings has an input state (`004DB0E8`, twelve slots); a
mode's binding block holds twelve button and twelve axis binding records, one
per device. Button bindings feed the matcher `FUN_00472320`; axis bindings
write value records that the frame pump stamps and drains each frame.

| Routine | Does |
| --- | --- |
| `FUN_00428FE0` | installs a mode's bindings for one device: creates the device's input state (`FUN_00472040`, kept at `004DB0E8`) on first use and sets its axes (`FUN_00428EE0`), then builds the mode's button bindings for it (`FUN_00471880`) and, from the table at `+30`, its axis bindings (`FUN_00471A40`) |
| `FUN_00428EE0` | sets a device input state's eight axes (`FUN_00472520`): each from its `004CA448` table entry, with `004CA5D0` and mode 2 |
| `FUN_00428EA0` | sets the analog gain `004CA5D0` (`(Sensitivity << 27) + 0x7FFFFFF`, from `FUN_0044E1F0` and `FUN_0043B8C0`) and reapplies it to every device input state (`FUN_00428EE0`), stopping at the first error |
| `FUN_004291A0` | frees every device input state (`004DB0E8`, twelve slots; `FUN_004724E0`) and clears its slot, from the input module's close (`FUN_0042A8C0`) and `FUN_0044F5B0` |
| `FUN_00429100` | appends a mode's twelve per-device button bindings to list `+08` (`FUN_00471C80`) and its twelve axis bindings to list `+14` (`FUN_00471CD0`), skipping empty entries |
| `FUN_00429160` | drops one reference from each of a mode's twelve button (`FUN_004719F0`) and twelve axis (`FUN_00471B80`) binding records |
| `FUN_00472040` | creates a device's input state (0xCC bytes, kept at `004DB0E8` by `FUN_00428FE0`): the device, a cleared 16-word state, eight axes at scale 0x40000000 and mode 2 (`+4C`, 12 bytes each), two empty binding lists, and `FUN_00472180` as the device's callback (`FUN_00494D80`); linked at the tail of the input-state list `004FB850` |
| `FUN_00471880` | builds a device's button bindings (from `FUN_00428FE0`): a 0x34-byte record holding the binding table (0x14-byte rows), the callback table, the device's input state and an argument, with a value record per row (`FUN_004712B0` into `004FB858`); a failure drops those made and frees it |
| `FUN_00471A40` | builds a device's axis bindings (from `FUN_00428FE0`): a 0x18-byte record holding the axis table (0x18-byte rows), the callbacks and the device's input state, with a reference record per row (`FUN_004712B0` into `004FB830`); a failure drops those made and frees it |
| `FUN_00472180` | a device's callback: copies the device's 16-word state into the input state (`+0C`), then updates the axis bindings (`FUN_004721F0`) when they are enabled (`+BC`) and runs the button matcher (`FUN_00472320`) when there are button bindings (`+AC`) |
| `FUN_004721F0` | updates a device's axis bindings: scales each of the eight raw axes ((raw + offset) × scale × gain, Q31), then for each binding row (axis, flags, offset, scale, gain) computes its value and, when it changed, writes it to the bound value record's `+14` (adding the change when the row's flag 1 is set) and notifies an armed record (`+20`, `FUN_00471760`) |
| `FUN_004715F0` | the frame pump's value step (from `FUN_00494070`): stamps every value record (`004FB858`) with the frame's clock (`+20/+24`, clearing `+28/+2C`), then drains the 32-entry event ring (`004FB870`, 0x28 bytes each, from `004FB83C` to `004FB854`): an event that turns its value on stores its time in its timing record, one that turns it off adds the time held; each event's value is written to its target and its callback runs with its argument, value and time; finally it reads the clock (`FUN_00495FF0`, `004FB840`) |
| `FUN_004717C0` | delivers one binding event: flag 2 stamps the device's shared event packet with the clock once (`FUN_00495FF0`); flag 1 writes the value to its target and runs its callback at once (argument, value, time); any other event is queued in the 32-entry ring (`004FB870`: target, callback, argument, value, time, timing record), and a full ring (31 queued) drops it |
| `FUN_00471400` | the time a value record has been held: while it is on (`+18`), adds the clock's advance since `+20/+24` to `+28/+2C` and moves `+20/+24` to now; returns the low word of the total (ten reads in `FUN_004445E0`) |
| `FUN_00428C10` | counts the devices with an input state (`004DB0E8`, twelve slots) whose value record at `004DB118` reads zero (`FUN_004715E0`) |
| `FUN_00428C60` | the same count over device slots 1, 2 and 8 only, for the menu's visibility mask |

The value record each device's count reads (`004DB118`, aimed at
`004DB148` by `FUN_00428B40`) changes only through the global set
`004BEE20`, which binds input 31, a device's absent flag, for the mouse and
the console slots 6 and 8. The PC's keyboard has an input state in every
mode with keys, and nothing binds its record, so `FUN_00428C10` never
counts zero on the PC: the suspension for a missing device (`FUN_00453AD0`
opening `0x4C5008` past phase 4) and the results screens' string 132
("Paused - please insert controller", `FUN_004514A0`) never show, and the
port has neither. `FUN_00428C60` sets visibility bit `0x10` with a mouse,
but no PC menu row carries that bit (the hidden Vibration row has none), so
it shows nothing either.

A value record with a period re-delivers its axis value only when its timer
fires (`FUN_00471540` arms it, `FUN_00471710` is the timer, `FUN_004715B0`
stops it). The period is the record's descriptor's third word. The PC's
axis descriptors are the zeroed `004FE660..004FE6C0` (mouse and joystick
axes, slot map `0x004CDB58`), which no code writes, so no PC axis is
throttled: every change is delivered at once, as in the port.

## Port controller layouts

The launcher's Options (Controls, Controller) choose how a standard game
controller plays. `port-config.json` keeps the choice as `controller_layout`,
and `--controller-layout` overrides it for one run. SDL names a pad's buttons
by position (the port sets `SDL_GAMECONTROLLER_USE_BUTTON_LABELS` to 0, so
Nintendo pads, whose prints swap A/B and X/Y, follow position too), so one
layout lands the same on PlayStation, Xbox, Switch and Steam Deck controls:
Cross is the bottom face button (Xbox A), Circle the
right one (B), Square the left one (X), Triangle the top one (Y), L1/R1 the
bumpers, L2/R2 the triggers, Start the Menu button and Select the View
button. A trigger counts as pressed past XInput's 30-of-255 threshold. Plain
joysticks, which SDL has no game-controller mapping for, always take the PC
path.

- **PC original** is retail PC. A pad is a WinMM joystick that
  only the craft reader consults: button 1 (A) fires, button 2 (B) thrusts
  and the left stick steers. The menus, the intro and the other screens ignore
  it, since no screen set has a joystick table.
- **Console original** evaluates the console's own sets on every screen the
  port has (`crates/v2k-game/src/pad_layout.rs`): the menus, the intro, the
  level opening, play (the in-play set and craft configuration 0, Relative
  1, the console's default), the full-screen map and the progress map (the
  console briefing set). The left stick reaches the craft reader at the
  console pad's 8-bit resolution, and the right stick drives `FUN_0040ED10`
  parameters 3 and 4. The steering mode stays the Joystick option's, whose
  default is the Relative that Relative 1 selects. In play the left stick
  click, which the console driver drops, shows or hides the port's controls
  list.
- **Remastered**, the default, is the port's own layout, menus included:

| Screen | Remastered (Xbox names) |
|---|---|
| Menus | D-pad or left stick move; A selects (Menu too on the frontend); B goes back; on a pause menu's root B or Menu resume, through its Continue row |
| Intro movie | any button skips |
| Level opening | A, B, X, Y or Menu skip |
| Flight | left stick or D-pad steer and pitch; LT throttle; RT fire; B reverse thrust; A Hover/VTOL; X beam in; Y beam out; LB/RB previous/next weapon; LB+RB special weapon; R3 next target; LS the port's controls list; right stick camera; Menu pause; View map |
| Full-screen map | View, B or A close it |
| Progress map | A or Menu continue; Y saves |

Both index fingers hold the two continuous actions, as the PC mouse's buttons
do (left thrusts, right fires), and the special weapon keeps the deliberate
chord both retail versions use.

Records follow FGDK's rule: a record is active while all of its "down"
inputs are held and none of its "up" inputs are. A held action lasts while
any of its records is active; any other action acts when a record becomes
active. When the screen changes, a record already satisfied by held buttons
starts active without acting, so a button held through a screen change does
not act on the new screen, while held flight controls carry over. Actions
the port has no owner for yet act on nothing: the console's continue after
the opening, the special weapon, next target and the debug spawn.
The cheat digits type as the keyboard's do. During the Intro2 opening the camera keeps zero parameters;
whether the console pad moves it there is not traced.

## Mode toggle + fuel

- Mode vars in the controller struct (`FUN_00443af0`): `+0x86` movement style
  (hover {0,4} / fly {1,3} / special 2); `+0x198` = discrete vehicle-body
  selector 0-3 (player=0), NOT a morph counter; **`+0x20d` = mode-change
  flag** (the toggle trigger); the mirrored style `*(*behavior+0x28)` indexes
  the integrator table. Full state machine: [PLAYER_CRAFT.md](PLAYER_CRAFT.md).
- **TAB** (`0x004442B0`) is the only keyboard writer of `+0x20d`. If linked to
  another entity it drives the convert/possess timer (`+0x70`) instead; else sets
  `+0x20d=1`. Consumed in `FUN_00446640` (`:35838`) → swaps hover integrator
  `FUN_00444CF0` ↔ fly `FUN_00445310`.
- **Fuel `+0x88`** (int 0..200000): burned **only in fly mode** by `FUN_00445A40`
  (`burn = |thrust|·(dt<<11)>>31`); warn `<10000`; **empty `<1` → forces `+0x20d=1`
  back to hover**; pickup type `0x33` is accepted below 190001 and caps the
  result at 200000.
- **An empty-fuel TAB appears refused, but retail implements it as an immediate
  VTOL callback round trip.** `FUN_004442B0` raises `+0x20d` unconditionally
  and `0x00447970` commits the fly style. The first `FUN_00445310` call sees
  `fuel < 1`, plays positional sound `0x31`, submits once-per-level resource
  event `0x0B` (table-selected Section-2 string `0xEC`,
  `You cannot fly without any fuel`), and requests Hover again. The port
  runs the same one-visit round trip. Keyboard down-edge filtering suppresses
  repeats. A pad's mode toggle is the same `FUN_004442B0` request, so during a
  possession it releases the body as TAB does.
  Direct string `0xDE` is a generic lethal-entity notification, not this fuel
  path; throttled low fuel remains direct string `0xE0`.
- **Initial/refill lifecycle (user-verified 2026-07-16):** the player begins
  with zero fuel and cannot enter VTOL. Type-`0x33` fuel pickups fill the tank;
  reaching zero in VTOL requests the automatic skimmer return on the following
  empty-fuel callback and blocks another switch until refilled. The Rust
  controller now implements the empty start, integer burn, delayed return, and
  exact pickup threshold/cap. Section-10 kind-4 contact, the physical rebound,
  the refill, and removal of the consumed cell are wired too; the 2026-07-17
  retail capture independently observed the same one-sample `0 -> 100000`
  refill and object disappearance. The direct positional pickup (`5`) and
  empty-VTOL (`0x31`) Section-11 cues are wired, as is the strict 70-tick
  non-positional low-fuel warning cadence using the same `0x31` sample.
  Full-tank and low-fuel HUD messages and the separate deduplicated gameplay-
  notification slot remain to be connected.

## Physics / feel constants (from `FUN_004445E0` + settings `0x4CB3D8`)

| Quantity | Value | Where |
|---|---|---|
| Pitch-channel scale (UP/DOWN) | 0xD80 (3456) | 0x4446AC/0x444706 |
| Sensitivity | 10 (default) | settings+0x2C |
| Joystick mode | 1=Relative default; 0=Absolute | settings+0x08 |
| Absolute Mode | 0=Half default; 1=Full (only consulted in Joystick Absolute mode) | settings+0x28 |
| Pitch-rate cap | 0x900 (2304) | S/X |
| Throttle clamp | 0x10000 | SPACE/RSHIFT |
| VTOL vertical rate | ±0xA00 (2560) | console pads only |
| Mouse axis gain | ±200 words per Sensitivity-scaled mickey, wrapping | slot-1 binding `0x004C2DE0`, gain `FUN_00428EA0` |
| Joystick axis | `axis(raw) >> 3`, dead zone ±2000 | slot-2 binding `0x004C2E90`, reader `0x0044463F` |
| Powered pitch coupling | cap 0x600, gain `-pitch/6`; dedicated SPACE binding active, S/X inactive, Self Righting >1. UP/DOWN and RSHIFT may coexist | FUN_00445310 |
| Default keyboard turn | held key ≈±0x8FF; `step=((turn*52/28)*(dt>>2))>>15`, heading subtracts it; VTOL roll subtracts it before one A690 damping pass | FUN_004445E0 → FUN_00420360 |
| Absolute joystick helper | `motion.turn -= (target−heading)·magnitude·2>>15`; Full flying also writes pitch | FUN_00444B90 |
| Body-pitch bound | no global ±0x1800 clamp in normal VTOL; its mode recurrence is exact. Roles of those constants in alternate branches remain open | FUN_0041A690 |
| Hover-height PD (fly) | P=24/1000, D=5/1000, window altErr∈[−299,999] | FUN_00445310 |

**Entity-sourced:** type 46's cumulative Section-12 record supplies Sub-A
`{1400,-300,3000}`, Sub-B `{0,500}`, Sub-C lift data, and Sub-D divisor 28.
Its constructor randomizes the persistent target to 3000..3298. There is no
Sub-F generic drag, forward-friction factor, or arbitrary Hover speed cap. This
is distinct from common `FUN_0044EC60` environment damping: effective flag bit 3
is set, and zero-wind first-world play uses Section-13 strength 3 and player mass
100 (factor 75 at a 20 ms tick).

## Verdict on prior recollection

| Claim | Verdict |
|---|---|
| SPACE = thrust(hover)/ascend(heli) | ✅ throttle channel: hover **forward propulsion**, fly ascent |
| LEFT/RIGHT = steer/turn | ✅ |
| ENTER = fire | ✅ foreground retail capture confirms Enter and right mouse |
| UP/DOWN = gun-elevation | ✅ in hover (barrel joint `weapon_state+8`); in fly the same channel = body tilt. *(2026-07-02: earlier ❌ verdict retracted — it read only the fly integrator)* |
| TAB = fuel-gated mode toggle | ✅ (user-verified 2026-07-03): empty tank leaves the craft in Hover; VTOL→Hover always allowed; VTOL also drains fuel. There is no gate on the press: the craft flies one empty-tank visit and `FUN_00445310` sends it back (above) |
| guns locked in heli | ✅ for **aim** (fly integrator forces barrel → 0 every frame); ❌ only for the trigger — fire works in both modes |

## Port status (updated 2026-10-09)

`v2k-game` in-game controls remapped to this scheme: LEFT/RIGHT steer (model yaws),
UP/DOWN aim in Hover or pitch the body in VTOL, SPACE/RSHIFT throttle, TAB Hover↔VTOL (VTOL burns
`fuel`, empty→Hover), with Enter/right mouse/joystick button 1 driving the recovered primary-fire
scheduler, class-1 particle, class-32 above-water flash/smoke, and global sound
88. Dev free-fly camera uses F11; Backquote/tilde toggles the Windows text
console, which starts hidden for a standalone game launch. Type-46 Hover steering,
planar drive/lateral correction, lift ordering, and signed-word position
integration now use the authored A/B/C/D data and recovered fixed-point path.
VTOL manual/assist lift, signed fuel burn, five-probe ceiling attenuation,
previous-basis projection, common underwater response, and the Space-versus-
RShift powered-pitch asymmetry are also ported from the July 16 traces. The
normal type-46 pitch, yaw, and bank recurrence is exact against the July 17
trace. Mouse, wheel and joystick input, the Joystick Absolute mode and the
per-callback Hover barrel step are ported (see
[mouse and joystick](#mouse-joystick-and-pointer)). Partial-frame key duty
cycles, the shared RNG stream, alternate terrain-target attitude state,
runtime turbo/session policy, S/X pitch render, and solid-ground
impact/destruction remain follow-ups.

Against [every binding set](#every-binding-set), the port does not yet bind
`/` or A to fire, the A+`/` special weapon, E (next target), T (Targetter) or
N on the briefing. The cheat digits and the cheat keys are bound
([cheats](CHEATS.md)); the port's own F11 free-fly camera and F12 debug window
give way to retail's F11 and F12 while the Repairs cheat is on in play. With the PC original layout a pad
works only in flight, through the PC joystick path. The Console original and
[Remastered](#port-controller-layouts) layouts bind every screen the port
has, the right-stick camera included, and their pads vibrate as the console's
do ([console vibration](#console-vibration)). Not ported: the console's other
five Controller Config layouts and the pause on removal.
