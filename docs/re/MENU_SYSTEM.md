# V2000 Menu / Frontend System

Ground-truth investigation of the menu system (2026-06-09 → 2026-06-10;
**deep RE pass 2026-07-05**: sounds, render pass, scene/animation/timing,
input — all decoded to the byte level, adversarially verified).
Companion docs: `../port/crates/v2k-game/data/menu_tree.json` (screen tree),
`reference/menu_render_pass.json` (layout/fonts/context dumps),
`v2k-extract sounds` (regenerable canonical WAV pool), `MENU_FEEL_GAPS.md`
(ranked port-vs-original behavior diff).

## Status

| Area | Status |
|------|--------|
| Menu prop models (which/where stored) | ✓ DECODED |
| Settings registry map + runtime struct location | ✓ DECODED |
| Mode/game-state machine (descriptors) | ✓ DECODED |
| Menu screen engine (records, items, stack) | ✓ DECODED (record layout corrected 2026-07-05) |
| Full screen tree + string ids | ✓ DECODED (menu_tree.json, 34 screens) |
| Menu sounds (exact samples, params, volume math) | ✓ DECODED + WAVs exported |
| Menu music | ✓ DECODED — **frontend is silent**; CD music is in-game only |
| Text rendering (fonts, colors, typewriter) | ✓ DECODED — Section 4 = two sprite fonts |
| Prop ring placement math / transitions | ✓ DECODED |
| Camera / fog / background animation | ✓ DECODED (old "yaw target" reading corrected) |
| Key input incl. repeat semantics | ✓ DECODED — edge-triggered, **no auto-repeat** |
| Attract/demo sequence | ✓ DECODED (exit-action consumers found) |

## Time base (calibrates every number below)

- All engine clocks are **microseconds**: `FUN_00495FF0` = `timeGetTime()*1000`
  (int64). The frame pump `FUN_00494070` passes `delta_µs` to every
  update/render chain member. Min frame period (task+0x20) = **8000 µs**
  (125 fps cap); no fixed 30/60 Hz step — everything is delta-driven.
- Frontend clamps the frame delta to 0x1E848 = 125,000 µs (`0x004DB20C`,
  FUN_0042AA10).
- `0x004FED60` = **50 Hz tick counter**: 64-bit µs accumulator
  `0x004DB0E0` ÷ divisor `0x004BED80` = 20,000 µs (FUN_00428B00);
  reset to 0 at menu/AVI init (FUN_00428AD0).

**Port implementation (2026-07-17):** one `RetailTickClock` now carries the
sub-tick µs remainder and publishes a single wrapping integer snapshot to every
consumer in an active frame. Frontend, Intro2, post-intro, and gameplay advance
it once; the intro AVI, synchronous loading, and gameplay pause freeze it.
Successful level loads and confirmed frontend teardown reset it, and effect
tick cursors rebase at those boundaries. Klaus's phases and random sampling
follow its callbacks independently of this clock. The pause shell's authored
fly/typewriter clocks also remain delta-driven.

**Port frame pump:** the main loop runs `FUN_00494070`'s gate on a
whole-millisecond clock (`RetailFramePump`): a frame starts only once 8000 µs
have passed, every delta is whole milliseconds as `timeGetTime` gives, and the
port sleeps until the next frame is due instead of polling. It replaced an
early 16-ms sleep limiter that retail never had. OpenGL presentation keeps its
vsync, so a 60-Hz display still paces frames at about 16.7 ms. Retail's
high-frame-rate failures at the 125-fps cap belong to port fixes, such as
[`beam_commands`](PLAYER_CRAFT.md#beam-attachment-and-weight-interaction-resolved-2026-07-13).

## Opening AVI playback

`BANNERHI.AVI` and `BANNERLO.AVI` contain the complete Grolier, Frontier and
V2000 idents: 314 frames at 15 Hz, respectively 640x480 and 320x240, with
22,050-Hz stereo unsigned 8-bit PCM. Both repository files are byte-identical
to the installed retail copies. Their Microsoft Video 1 / CRAM frames carry
RGB555 blocks and can retain pixels from earlier frames.

The port's [AVI decoder](../../crates/v2k-formats/src/avi.rs) owns both the
block stream and its dependency history. A zero flag word is a valid two- or
eight-color block while image blocks remain; it is only an end marker after
all blocks have been consumed. The former unconditional early return left
stale image regions in 155 high-resolution frames and one low-resolution
frame. Independently, the presentation loop's direct wall-clock frame requests
could omit delta predecessors after a stall. `decode_frame` now catches up
every missing packet, caches repeated requests and resets/replays backward
requests. Empty packets hold the previous picture.

Cold startup opens the PCM device paused and starts audio and the video clock
only after frame zero is presented. Sound/music initialization therefore cannot
consume the beginning of the movie. Presentation borrows the decoded image
instead of copying the entire RGBA buffer on every display refresh.

Both complete variants match FFmpeg's RGB555 output at every AVI timestamp,
including requests that display only every third frame. Reference extraction
must use `-fps_mode passthrough` and retain frame PTS: the high-resolution file
has twelve empty packets at indices 181..192, which FFmpeg's default constant-
frame-rate output can resample. Both concatenated PCM streams also match
FFmpeg byte-for-byte (923,144 bytes). Focused synthetic tests cover zero-word
blocks, skipped dependencies, repeated/empty frames and backward requests.
An optimized hidden OpenGL check makes 428 presentations across both tiers,
including skipped, repeated and backward requests. Scheduled-versus-sequential
image mismatches fall from 116 before the repair to zero; every rendered RGB
pixel matches the decoder output. The Grolier ghosted-text corruption is
visibly reproduced before the change and absent afterward.
These checks establish decoder correctness; they do not measure device-level
audio underruns.

## Layer 1 — Mode state machine (FGDK task descriptors)

The game's top-level state (intro AVI → menu → game → results) is driven by
**14-dword mode descriptors** in `.data`, staged into the active mode object by
`FUN_004942C0(mode_obj, descriptor)`. Switch helpers: `FUN_0042A9B0(session,
desc)` / `FUN_00456680(session, desc)`. **`FUN_0042A9B0(session, NULL)` =
quit to desktop** (`FUN_00495ED0`).

Descriptor layout (pairs of `{value, ctx}`): [1] init handler, [4] → primary
chain (null-terminated fn-ptr list), [6] → preceding chain, [8] per-frame tick
(`FUN_00428D00` = display-surface upkeep, not animation), [9] mode object,
[10] exit handler, [12] aux handler. `004942E0` runs [6] before [4]; for
the in-game descriptor [6] drives simulation and [4] presents the world.
See the [active world frame order](LOADING_TRANSITIONS.md#active-world-frame-and-presentation-order).

| Addr | Mode | Init | Primary chain |
|------|------|------|--------------|
| 0x4CA7C0 | Intro AVI player | FUN_0042AAE0 | 0x4CA758 → FUN_0042AE00 |
| 0x4CA7F8 | **Frontend menu** | FUN_0042B230 | 0x4CA760 → 42AA40,42AA60,42B870,42AA80,42BA30,42AA90,42AAB0; render 0x4CA788 → 42B5D0 |
| 0x4C9840 | Attract/demo loader | FUN_00426320 | 0x4C9830 → FUN_004263F0 |
| 0x4D0918 | In-game | FUN_004515E0 | 0x4D07A8 |
| 0x4D0950/0988/09C0/09F8 | Results A/B/C | 0x00453330/00451390/00451420 | via ptr table 0x4D0DA0 |

The late-demo differential closes the promotional page inside this same mode
system. Retail event dispatcher `0044FCD0`, predecessor descriptor `004D0A30`,
phase/flag selector `00453E00`, and switch helper `00456680` correspond to demo
`0044F4D0`, `004CAA00`, `00453560`, and `00455FE0`; their control path is the
same and the switch pair is instruction-exact. Both select completion/
progression descriptor retail `004D0AA0` / demo `004CAA70`. Its content slot is
the actual delta: retail `FUN_00454390` renders normal progression/result
content, while demo `DEMO_00453AF0` reads and draws all twelve appended X3
strings at global ids `300..311`. The paired initializers load system overlay
51 and exit pair `004556A0` / `00454FF0` is instruction-exact. Thus the demo
reuses normal completion activation and substitutes page content; the exact
Level-15 input writer and post-Space destination remain unclassified.

`0x004DB200`: 0 = intro AVI, 1 = **scene-only intro** (3.0 s), 2 =
interactive menu. **There is NO palette/alpha fade during state 1**: the 3D
scene, background flash, fog animation and Klaus actor all run normally, but
FUN_0042BA30 skips the screen renderer (FUN_0043AA40) and FUN_0042B5D0 skips
menu input/animation (FUN_0043C7F0, so the props' spin `0x004DCEB0` stands
still too). The draw FUN_0042BA30 sets state 2 once the 50-Hz clock
`0x004FED60` passes 150 and draws that pass without the screen; the next
pass's tick starts the ring's fly-in and its draw shows the ring. In the lab
the clock passes 150 at pass 152 and the ring is first drawn at pass 153; the
port ends the intro in the same draw (`MenuShell::end_cold_entry`). The
perceived "fade-in" = 3 s of live scene, then the UI flies in over 0.63 s.

## Layer 2 — Global resource pools (cumulative ids)

Pool pointer array base `0x004FE620`, one slot per section: `pool[k]` at
`0x4FE620 + 4k`. Populated by LoadPreload `FUN_00493860` from the PRELOAD.DAT
15×53 count matrix (level order = `PTR0x004D0020`); per-level cumulative
base at `level_record+0x10+type*8`, count at `+0x14+type*8`.

| Slot | Section | Contents / menu-relevant bases |
|------|---------|-------------------------------|
| 0x4FE620 | S0 | live display block ptrs: [0..5] ≈ x0,y0,**width**,**height**,center_x,center_y (code tests ÷640/480) |
| 0x4FE624 | S1 | **layout points** (packed s16 x,y) — see Text & layout |
| 0x4FE628 | S2 | strings: L2 #0–120, L3 #121–302, L4 #303–304, L5 #305–309 |
| 0x4FE62C | S3 | sprites: L0:0, L1:11, L2:42, L3:419, **L5:1285** (+37), L6:1322 … L51:3733 |
| 0x4FE630 | S4 | **fonts** (2 records, L2 only): [0] green normal, [1] yellow selected |
| 0x4FE638 | S6 | shade ramps |
| 0x4FE63C | S7 | colors (clear color = entry 32; menu terminal depth-fade color at ctx+0x7C = entry 55 = RGB555 pure red) |
| 0x4FE640 | S8 | models: L2 0–12, L3 13–314, **L5 315–323 = menu props** |
| 0x4FE648 | S10 | terrain |
| 0x4FE64C | S11 | **sounds: L2 ids 0–6, L3 ids 7–109** (all other levels: 0) |
| 0x4FE650 | S12(§16 types) | entity type records (`g_resource_table`) |

Level-5 menu prop model global ids: 315 flags, 316 screenop, 317 screeno2,
318 sfxopt, 319 sfxopt2, 320 slopt, 321 pcontrol, 322 psjoypad, 323 multipc.
(L3 props: 41 = `player4` vehicle, 75 = `optexit`, 73 = `optionsh` backdrop.)
`multipc` itself authors three opcode-`0x22` sprite ribbons using global sprite
608, radiating from its hub to the three computer branches. They are model
geometry: rotating with the Network prop is intentional. Their projected
endpoints and per-endpoint depth-fade bytes must remain attached to the body;
the frontend fade turns their white source toward Section-7 entry 55 red.
`FUN_00459000` passes that raw size short (`0x000C`) to `FUN_004594C0`; it is
not `FUN_00470840`-decoded. Packed decode would collapse 12 to 0 and force
the 1px perpendicular guard. The small authored size keeps the links as
narrow patterned ribbons rather than the sprite's 64×16 card.

## Layer 3 — Menu screen engine

### Screen record (0x38 bytes, .data/.rdata) — corrected 2026-07-05

```
+0x00 ptr  item_array
+0x04 s16  initial selection index
+0x08 u32  flags (see below)
+0x0C ptr  on-open callback (called when screen becomes top)
+0x10 ptr  on-switch-away callback(direction ±1)
+0x14      row groups: EXACTLY 3 × 10 bytes {u16 flags, u16 pos_id,
           u16 step_id, u16 window_rows, u16 item_count}
+0x34 ptr  per-tick callback(dt_µs), only when top-of-stack, no transition
```

Row-group fields: `pos_id`/`step_id` index the **Section-1 layout-point pool**
(`0x004FE624`, packed s16 x,y): pos = row start (px), step = per-item delta.
`window_rows` = max simultaneously visible rows (scrolling window) — the old
"col_base" reading was wrong. Row-group flags: bit0 = center text
horizontally, bit1 = 3D-prop ring row (x-coord becomes ring angle),
bit3 = typewriter reveal, bit4 = suppress re-reveal on scroll-into-view.
`menu_tree.json`'s 4th "group" is a garbage read past +0x32.

Screen flags: **4** = selection wrap (ring/list wraps last↔first). NOTE:
the static-RE guess that the wrap "jumps ±count×200 → spins the long way
around" was WRONG — user ground truth (2026-07-05, original hardware) is
that the ring loops CONTINUOUSLY: stepping off the last item rotates one
notch forward into the first (an infinite carousel), not a spin back to the
start. The port bumps the scroll interpolator by the circular-shortest
delta. **0x08** = fly transition in the IN-GAME (pause) context,
**0x10** = draw full-screen backdrop prop first (`FUN_0043B130`: global model
73 `optionsh`, angle 0, y=0x1004 → z=2900, projection center = layout pt5,
shade 0x1E00+z). `optionsh` contains two mirrored model-74 `anim` children;
their decorated side is local -Z. Retail's angle-zero menu basis presents that
side to the camera, equivalent to a π root turn in the port's identity-based
model convention. Without it the authored-plane cull rejects the emblem,
dark-green fill, inner frame, and hazard-tape faces and exposes only their
back-side pipes/light. **0x20** = fly transition only at the screen's base depth
(frontend depth 2 / in-game depth 1 — deeper pushes don't re-fly),
**0x40** = fly transition in the FRONTEND context, **0x80** = left/right act
as up/down (ring), **0x100** = up/down invoke the selected item's select_cb.
Context chosen by `FUN_00456780(FUN_0044F3D0())` session test. Bit0 (0x1) is
never tested in the nav/render cluster (legacy).

### Item record (0x1C bytes)

```
+0x00 u32  flags    (visibility mask vs FUN_0043CBA0(); bit3 = non-selectable)
+0x04 ptr  draw_cb(rt, ctx, reveal_s16, pos_ptr(s16 x,y in/out),
                   flags{bit0=selected→yellow font, bit1=centered,
                   bit3=measure-only/invisible}, id, arg)
+0x08 u32  id: string id | global model id (draw=FUN_0043B410) |
           packed {aux_hi16, string_id_lo16} (spinner items)
+0x0C u32  arg: live settings ptr (value rows) / label string id (props)
+0x10 ptr  select_cb(ctx, action, arg1, arg2)   action: 0=left 1=right 2=fire
+0x14 u32  arg1     (spinner: max value; cheat: weapon code)
+0x18 u32  arg2     (submenu: target screen record; spinner: settings ptr)
```

After each item the engine advances pos by the step point. Only the TOP
screen of the stack is rendered (no parents behind).

### Runtime state (BSS)

- A push starts on the screen record's `+4` row and steps past hidden rows
  (item flag 8) in `FUN_0043C7F0`'s switch. Only the four Yes/No
  confirmations (`0x4C4E78` Replay this World, `0x4C4DD0` Quit Game,
  `0x4C1598` Overwrite, `0x4C1660` Format) set it, to 3: they open on No
  (the lab's Replay this World screen shows No selected, then Yes after Up).

- `0x004DCEDC` = depth in the screen stack; slots at `0x4DCA10 + depth*8`
  = `{screen_ptr, s16 sel_index, s16 window_scroll}` (max 10 deep).
- `0x004DCEBC` (ring/horizontal) / `0x004DCEC0` (list/vertical) =
  selection scroll interpolators: cursor moves add ±200/step; each tick
  `FUN_0043C7F0` takes `((dt << 13) * (val * 5 / 4)) >> 31` off each, at
  least one unit toward zero → **time constant τ ≈ 0.21 s**. The lab's watch
  after Right at pass 300 reads 200, then 181, 164, 149 … 2, 1 and 0 at pass
  345; the port keeps both as these integers (`scroll_decay_step`). Lists shift by `step.dy × val/200` px (whole list slides;
  the highlight itself snaps instantly via font swap). Ring:
  `x_angle = floor(65535/(count·200)) · (val + (idx−sel)·200)`.
- `0x004DCEB0` = ring prop spin angle, a 16-bit word:
  `+= ((dt << 11) * 20000) >> 31` (0x17D at 20 ms) ≈ 19,073 units/s → **one
  revolution per 3.436 s** (single axis; b4/b8 = 0). The lab's watch: 0 until
  the first tick after the cold entry (pass 153, 0x17D), 0x69A7 after pass
  395; the port's word (`prop_spin_step`) matches. Nothing resets it: the
  frontend, pause, suspended and save menus all run `FUN_0043C7F0`, so each
  menu continues the last one's turn (lab `g143-spin`: 0x9F3B from the game's
  start at 432 through play to the abort's frontend entry at 1305, then
  0x17D on the card's pass and 0x2FA on the next). The port carries it from
  menu to menu.
  `FUN_0042A2E0` turns it
  into `[sin a, 0, -cos a; 0, 1, 0; cos a, 0, sin a]`, a quarter turn ahead of
  the port's yaw basis: the port draws the props at `a + 0x4000`, the only
  offset (in steps of 0x100) whose ring at pass 395 matches the lab's.
- `0x004DCEC4/0x004DCEC8` = ms since screen open / since last scroll (typewriter).
- `0x004CB4E0` = **fly transition clock**: armed to 0x7000 by
  `FUN_0043A8E0` on a push or pop, from the flags of the screen on top
  before the switch. The frontend tests 0x40 and play (session `+289`)
  0x08; with 0x20 also set the screen flies only when popped from its base
  depth (2 in the frontend, 1 in play). So in play only the pause roots
  (`0x4D1090`, `0x4D1190`, `0x4C5008`) fly, and only as they close: Cheats,
  Options and every other pause submenu switch at once (the lab's Cheats
  screen types in two passes after Return). Decays ≈ 45,776/s → **0.6264 s per leg**. While nonzero the stack
  does NOT switch (tick early-outs) and prop labels/typewriter are held.
  Each pass takes `((dt << 11) * 48000) >> 31` off the clock (915 at
  20 ms, so a leg is 32 passes), which stops at zero; the port keeps it as
  that integer (`fly_clock_step`).
  Fly-out: selected prop depth y = 0xDAC − (0x7000−clk)/16 (pulls toward
  camera), others y = 0xDAC + (0x7000−clk)/2 (recede), each a 16-bit word,
  and `FUN_0043AA40` also lowers a receding prop's projection centre by
  (0x7000−clk)/64 pixels, so the rest of the ring sinks out of the bottom of
  the frame as it recedes. The model draw's root test (`FUN_00465870`) then
  rejects a prop whose sphere has left the frame: near depth `z + radius`
  must pass 0x3F, and with `c = z + radius` both
  `-radius·c <= cx·c + x·focal_x < (width + radius)·c` and
  `-radius·c <= cy·c - y·focal_y < (height + radius)·c` must hold, over the
  display block (`0x004FEED0`: focals, width, height, the row's centre). A
  rejected prop's model is not walked, so its type-3 vertices draw no words.
  At 640x480 `multipc` (radius 192, item 6 of the idle ring) is drawn through
  the 24th pass of a fly-out and rejected from the 25th. Then the stack
  switches, DCEC4 resets, clock re-arms for fly-in: props at y = 0xDAC +
  clk/2. Full ring↔submenu transition ≈ 1.25 s, then text types on.
  Prop-draw anim channels (`FUN_0043B610`): ch0 = 0x004FED60 (50 Hz tick),
  ch1-2 = (0x7000−clk) during fly-out / clk during fly-in. This is visible in
  L5 `screenop`: its stream applies op-0x5C Y rotation from callback operand
  `0x81` before instancing `screeno2` (global model 317). The monitor therefore
  turns from 0→0x7000 while leaving the ring and unwinds 0x7000→0 while flying
  into Display, on top of the continuously advancing 0x004DCEB0 root spin.
- Settings struct base = **0x4CB3D8** (.data): +0 Sound, +4 Ambient,
  +8 Joystick Mode, +0x10 Resolution, +0x1C Full Screen, +0x24 Self
  Righting, +0x28 Full Analogue, +0x2C Sensitivity, +0x30 Camera,
  +0x34 Targetter, +0x38 HUD, +0x3C Language. Accessor `FUN_0043C7C0()`.
  Initialized values read directly from `.data` are 15,15,1,0,1,1,1,1,
  0,1,0,10,6,1,1,0,15 for offsets +0x00..+0x40 respectively (including
  the unused gaps at +0x0C/+0x20). In particular Active Camera starts at 6,
  not 0, and Self Righting is a 0-15 strength rather than a boolean.

### Core engine functions

| Function | Role |
|----------|------|
| FUN_0043A960(screen) | push/open screen |
| FUN_0043B850 / FUN_0043A9A0 | back/pop (returns depth; arms fly-out) |
| FUN_0043C1E0 / FUN_0043C4A0 | cursor down / up (sound 0 only when it moves) |
| FUN_0043C6C0 / FUN_0043C720 | cursor left / right (or spinner dec/inc) |
| FUN_0043C450(ctx, action) | invoke selected item's select_cb |
| FUN_0043C780 | select dispatcher (throws 0xC00-0xC02 exit codes) |
| FUN_0043CBA0 | current item-visibility mask |
| FUN_0043AA40 | screen renderer (row groups, scroll, reveal, transitions) |
| FUN_0043C7F0 | screen-engine tick (all interpolators above) |
| FUN_0043B3E0 → FUN_0043B1C0 | draw text item |
| FUN_0043B410 | draw 3D prop item (ring math below) |
| FUN_0043B650/B690/B740 | setting rows (label + value / spinner bar) |
| FUN_0043B7C0(ctx,dir,max,&val) | spinner: sound 1 on change, 0 at limit |
| FUN_0043B820 | open submenu (sound 3) |
| FUN_0043BB20 | save/load slot rows (multi-line, writes back pos.y) |
| FUN_0042BD60 | main-ring select: prop anim cmd 4 + open submenu |
| FUN_0042BBF0 | ring vehicle select → start game (+ **CD disc check**, see Music) |
| FUN_0042D010 | Exit prop → quit |

## Text rendering & fonts (Section 4 = FONTS)

**OVL Section 4 of level 2 contains the two menu fonts** (loader
`FUN_004ABA70`, handler table 0x4CE0D8 + 4·0x10 — FORMAT_DOCUMENTATION's old
"difficulty-scaled entity stats" reading was wrong; see corrections there).
Font record: 0x40 header; +0x10 fixed-point scale divisor = 100 (running pen
coordinates use 1/100 px); +0x14/+0x18 line advance+gap (lo-res:
(1041+244)/100 = 12.85 px wrap step); +0x2C fallback char 0x7F; +0x38 →
256×8-byte glyph metrics
{s16 advance, s16 kern, s16 xoff, s16 yoff}, where advance/kern use the
fixed-point pen units but xoff/yoff are signed whole pixels; +0x3C → 256×u32 glyph **sprite
ids** into the global Section-3 pool. Font 0 = GREEN glyphs (normal rows);
font 1 = same metrics, sprite ids **+173** = YELLOW glyphs (selected row).
**Selection highlight = font swap only — no palette math, no pulsing.**
Metrics (lo-res): space 2.00 px, '0' 5.00+1.00 kern, 'A' 6.00+1.00,
'M' 8.00+1.00.

Pipeline: `FUN_0043B3E0` → `FUN_0043B1C0(rt, pos, flags, reveal, label,
value)` → `FUN_00470AE0` (word-wrap at spaces, wrap width = 60% of screen
width) / `FUN_00470A70` (single line) → `FUN_00470B60` per glyph →
`FUN_00470F30` blit at `(pen_x/100 + xoff, pen_y/100 + yoff − sprite_h + 1)`
— **y is the baseline**. The pen stays in 1/100-px units and each glyph's
position truncates. `FUN_00470F80` measures every advance plus every kern but
the last, truncated to whole pixels; `FUN_0043B1C0` (flag 2) and the loading
text `FUN_0042B040` centre at `x − width/2` with that halving truncated, while
`FUN_00452790`'s presets above 9 start at `(screen width − width) / 2`. The
glyphs are `0x04`-flagged records drawn through the `FUN_0047AD90` blit, so
they use palette row 28, not the brightest row. With those rules the port's
frontend label, copyright banner and both logos match DirectDraw trace frame
`324003` pixel for pixel (2026-10-07). Sprite resolver callback = 0x4291D0 =
`return 0x004FE62C[id]` (passing NULL = measure-only pass, used to measure
scrolled-out items). Setting rows: value string = `string_pool[label_id + 1 +
*value_ptr]`, drawn right-aligned at `label_x + pt7.x (185)`. FUN_0043B740
draws "Off" at value 0; otherwise it passes `filled=value−1` to FUN_0043B690.
FUN_0043B690 treats the packed row-id high word as the **total glyph width**
(Sound/Ambient = 14, Sensitivity = 15): it builds `[0x1B, 0x1C..., 0x1D]` to
exactly that width, then overwrites the first `filled` glyphs with 0x1E. Thus
the fill overwrites the left cap as soon as `filled>0`, and can overwrite the
right cap when `filled == width`. Glyphs: 0x1B '[' cap, 0x1C empty, 0x1D ']'
cap, 0x1E filled block (L2 sprites 42–45 / yellow 215–218). **No arrow
sprites on spinner rows.** Sensitivity and Active Camera skip the `B740`
"Off" wrapper: their records call `FUN_0043B690` directly (packed widths 15
and 10), so value 0 is an empty bar and value N fills N glyphs; Sound, Ambient,
Self Righting and the hidden Vibration row go through `B740`. A vertical
clip rect `[row_y0 − step.dy, row_y0 + 5·step.dy]` is set per text row group.

The bar is ordinary text: `FUN_0043B690` hands its glyph string to
`FUN_0043B1C0`, which right-aligns and draws it like any value string, so the
five-pixel cells meet edge to edge. A filled run is one solid block and an
empty run one continuous outline (lab Controls screen, passes 760 to 940).
Rows sit on the layout points with no extra offset.

**Draw order.** `FUN_0043AA40` blits every row, label and the bottom sprites
straight to the surface (`FUN_00470F30` calls the sprite fill slot through
thunk `0047A7A0`), while each prop and the `optionsh` panel only append to
the primitive queue. The frontend chain at `0x4CA760` resets that queue
(`42AA40`), queues the hangar scene (`42B870`: Klaus and the billboard),
runs the UI pass (`42BA30`) and only then drains the queue (`42AA90`). The
pause chains (`0x4D0768`, `0x4D07A8`) drain the world first, then reset,
draw the menu (`4514A0` → `AA40`) and drain again. Either way every menu
model paints over the menu's text. Where `optionsh`'s half-additive fill
(sprite 628) covers a row, the row's pixel becomes `fill + text / 2`: the
selected row's yellow `(255,251,132)` becomes `(139,165,90)`, the green
`(66,227,66)` becomes about `(41,153,57)`.

**Opening the pause.** The pass whose Escape or P opens the pause still runs
the play tick, then draws through `0x4D0768`: that tick's world and HUD
without the captions (`452CB0`), with the menu's first frame over it. No tick
runs again until the menu has flown out after Continue (lab: Escape at pass
1100 runs tick 598 and shows that world without its caption; Return at 1200
resumes with tick 599 at pass 1232). That tick's own outcome wins over the
request, as `FUN_00494050` keeps only the last mode asked for: a game over
(`FUN_0044FEB0`) goes to the frontend and a spare craft (event 3) respawns,
neither opening the menu (lab: the respawn's frames and random words match
the run without Escape); a route's `+290` waits under the menu and leaves
for the closing leg on the first tick after Continue; a Cheats skip's event 2
goes straight to the leg. Each keeps the sound mask (see
[FACTORY_AUDIO.md](FACTORY_AUDIO.md#map-and-pause-masking)).

**Under the menu.** Every paused pass draws the world and HUD again, after
the menu's input, with that pass's frame time (`44FE20` runs in the pause
too): the radar's markers (`44B000`) draw their coverage words
(`0x44B071`) anew, so blips outside the radar's coverage keep flickering;
the ground and sea draws (`431890`, from `0x42F999` and `0x431A7C`) each
advance the infection motion (`FUN_00433530`) by the frame-time word; and
model draws keep rolling their random points (`FUN_0040A980`). Lab, Level 1
paused from pass 1294 to 1678: four radar words a pass (plus the menu's two
`004954F1` words first on a Return), and at pass 1490 the infection
table's 128-word refill; a Volcano (world 31) pause adds
`FUN_0040A980`'s words each pass. The port draws the world live in
every paused pass the same way, word for word with retail through that
route (pass 1899) and a Volcano pause through pass 2249. The pass whose
tick resumes play draws nothing.

**Typewriter reveal** (row flag 8): each item's text truncated to
`(strlen+1)·reveal >> 15` chars, `reveal = clamp((DCEC4_ms − idx·100)·100,
0, 0x7FFF)` — 100 ms stagger per item, each types on over 327.67 ms, starting
only after the fly-in clock reaches 0. Items scrolled into view re-type via
DCEC8 unless row flag 0x10. Labels grow from the row origin. Value-column
text and bars right-align that same prefix at `label_x + pt7.x` so the
option appears from the right.

**Layout points** (L2 variant0, 320×240): pt0=(160,155) ring
anchor/projection center, pt1=(?,55) billboard y, pt3=(67,105) settings-list
start, pt4=(0,14) row step, pt5=(160,106) backdrop projection center,
pt6=(160,170) settings-screen prop center, pt7=(185,0) value column,
pt12=(160,220) prop-label/bottom-text anchor. System2 scalars 2/3 supply the
selected canvas; each high tier has its own Section1 points:

| Tier/canvas | List start pt3 | Row step pt4.y | Prop center pt6 | Value offset pt7.x | Bottom anchor pt12 |
| --- | --- | --- | --- | --- | --- |
| 1 / 640×480 | (134,212) | 27 | (320,360) | 370 | (320,420) |
| 2 / 800×600 | (167,265) | 27 | (400,450) | 462 | (400,540) |
| 3 / 1024×768 | (214,339) | 43 | (512,576) | 592 | (512,708) |

All three high fonts retain the same native pixels and metrics: A/N are
11×14 with advance 11/kern 1; p is 9×14 with advance 9/kern 1 and yoff 4; the
filled bar glyph is 10×20 with advance 10/kern 0. Their wrap line step is
25.69 pixels. These metrics are independent from the authored row steps
27/27/43. The
canonical parser-backed `menu_text_submission` control checks the three
selected canvases, metrics and spacing; the glyph decoder never applies a
presentation-dependent scale.

`UiSubmissionPolicy::NativeCanvas` maps complete High Native menu/story
compositions through the selected centred authored canvas. Above the original
outputs, it uses the port's continuous readability scale, bounded by the
complete-canvas fit: up to 1.8 at 1080p and 3.6 at 4K, or 1.40625/2.8125 for
the 1024×768 tier. Glyphs, sprite art, bars, row clips and frontend prop
anchors/pixel focal lengths share that mapping. Intrinsic decoding and font
metrics remain unchanged. `FitAuthoredCanvas` preserves Low and 4:3/Stretched;
their physical viewport enlargement remains separate from logical submission,
with Classic optionally composing through its authored framebuffer first.

Gameplay corner groups use `NativeHud { anchor }`, sharing sprite/clip scale
and model anchor/pixel focal length without fitting their unused complete
canvas. High Native `WorldOverlay` messages use actual viewport percentage
anchors and this HUD glyph scale, with wrapping bounded by available width,
baseline adjustment and drawable clipping. Matching original displays retain
the authored message submission. Overlay51/results prompts use
`AuthoredCanvas`, preserving their text/backdrop composition. The M modal,
entity icons and status panel retain their separate centred fit. World lenses,
full-frame video, background images and retained pause underlays keep their
dedicated policies. Matching 640×480, 800×600 and 1024×768 layouts retain their
original geometry; growth beyond them is a modern port-owned extension, not
retail acceptance. The scale and mode boundaries are owned by
[Render presentation](RENDER_PIPELINE.md#colour-depth-and-resolution).
High Resolution/Scaling changes stage the selected system layouts and
font, projection, HUD/radar/map-status snapshots before atomic publication,
without replacing intrinsic glyph pixels or advancing world/effect clocks.
Low/High artwork and renderer replacement remain their existing launch-time
boundaries. High layout selection retains the 1024×768 ceiling. The exact
resource transaction and invariant-byte checks are owned by
[System-overlay layout refresh](SYSTEM_OVERLAY_LAYOUTS.md).
The port's centered camera must convert pt5/pt6 into world-Y offsets rather
than treating them as ordinary model positions: angle-0 FUN_0043B410 still
contributes local Y=-0x140, placing the screen prop visibly below pt6.

## 3D prop ring (FUN_0043B410)

Position: `(X,Y,Z) = (800·sin θ, −320·cos θ, y_in − 1200·cos θ)`, θ = item
x-coord as 16-bit angle (0x10000 = turn) via quarter-sine u16 table 0x4D14D0;
`y_in` = 0xDAC (3500) for ring rows; instance scale = 800. Ring of 7:
angular step = floor(65535/1400)·200 = 9200 (≈50.5°); **selected prop at
θ=0 = front (Z≈2300), lowest and closest** — distinguished ONLY by position
+ its label (yellow font, centered at pt12, only when transition clock==0).
All props spin about one axis via 0x004DCEB0 (3.436 s/rev). The ring row has
flags `0x03`. Before **every** flag-`0x02` item callback, `FUN_0043AA40` resets
the local depth-fade pair to
`near=min(world_ctx.near-0x900,0x200), far=0x200`; `FUN_0043B410` then shifts
that fresh pair by only the current prop's root Z before calling
`FUN_00470A10`. Ring roots therefore do not accumulate. The terminal color at
local context `+0x7C` is copied from the menu world context and is Section-7
entry 55, RGB555 `0x7C00` pure red. This path is separate from the Section-6
light table at context `+0x48`. Ring labels: L2 strings
26 'New Game', 27 'Display', 28 'Load Game', 29 'Network', 30 'Sounds',
31 'Controls', 66 'Exit'. Interpreter context template 0x4CB460 (0x80 bytes):
identity matrix, dwords[15..17] = (0x49,0x49,−0x49) light vector, +0x48 →
16 Section-6 color ids, +0x64 = 0x4D4A78 transform table, +0x68/6C/70 =
sprite/palette/model pool resolvers (0x4291D0/E0/F0), +0x74/78 initial local
near/far −0x200/0x200, +0x7C terminal depth-fade color.

## Menu 3D scene, camera, background

> **Scene composition CONFIRMED 2026-07-06 (read-only RE workflow):** both
> menu entities spawn **co-located at world origin (0,0,0)** with a pure 90°
> yaw (heading +0xA2=0x4000, pitch/roll 0) and **NO per-entity scale**
> (record scale fields +0x18/+0x1C = 0; the spawn record is fully zeroed).
> So the whole visible layout — big creature backdrop behind, low-center
> craft — is entirely in each **model's own local geometry**, not entity
> placement: a renderer draws BOTH models at origin, yaw 90°, no extra scale.
> Entity type (entity+0x58) = the record's class field (constructor-driven
> model attach via type_record[+0xC]). The camera is a **chase camera locked
> to the first type-1 `flag` anchor** (`FUN_0042B5D0` scans entity+0x58==1 →
> `FUN_0040ED10`→`FUN_0040F3A0` spring, game_logic.c:4472). The accepted
> `20260724-202233-menu-poses` sweep proves that the frontend trailing
> distance is the fixed **0x800=2048 raw**: camera eye `[0,0,-2048]` and
> focus `[0,0,249]` remain unchanged across every Active Camera value 0..10.
> The frontend call supplies zero dynamic camera arguments, so the gameplay
> Active Camera setting must not be added to this scene. The `0xC00` word is
> the pre-normalization direction basis, not the camera distance. Look-at =
> entity_pos + 250·forward. The tracked flag stays at origin, but Klaus is
> separately pinned to the camera: `FUN_0042C090` writes private view XYZ and
> `FUN_0040F9C0` identifies him for `FUN_0040ED10` to transform back to world
> coordinates. His private view Z is `0xA00` at rest, not the camera's `0x800`
> trailing distance; the submenu-away pose reaches `0x1400`.
> **NO terrain and NO water are rendered** (heightmap ptr NULL,
> terrain-scatter skipped, world-ctx terrain index 0, water 0) → black
> background behind the models. **Backdrop model RESOLVED 2026-07-06:** the
> type→model chain is `0x004FE650[type]` (**Section-12** per-type records,
> 0x128 B) `+0xC` = model index → `0x004FE640[idx]` (**Section-8** models).
> `0x004FE640`/`0x004FE650` are entries [8]/[12] of the section-pointer
> table `0x004FE620[N]`, concatenated across preloaded OVLs — so L2's 2
> Section-12 records = types 0,1 and L3's 128 = types 2-129 (why the entity
> catalog starts at type 2). **BACKDROP (type 0) = L2 Section-12 record 0
> (type_tag 0xE0, activation dist 99999) +0xC = model 1 = GLOBAL MODEL 1 =
> `klaus`** — the hierarchical bat-wing pterosaur (op-0x5C/op-0x0E assembly of
> the L2 parts: `ptersectklaus` body, `pteranasetheadklaus` head/beak,
> `insectwing1a-5aklaus` nested wing chains, `insectjawklaus`,
> `insecttail1-3klaus`). Type 1 +0xC = model 145 = L3 `flag` (a minimal
> camera anchor; the visible craft is the separate ring `player4` prop).
> The part names (**pteranodon** head, pterosaur body, wings, jaw, tail) match
> the game's bony membranous bat-wing creature, so the type-0→model-1→`klaus`
> binding is high-confidence.
>
> **HIERARCHY/POSE RESOLVED 2026-07-11:** op-0x5C is an oriented mount
> (`[orientation code, axis, packed angle]`), not a second three-vertex mount.
> The engine stores its basis vectors as columns, so the Rust row-major child
> transform must transpose that basis once. The menu entity callback
> `FUN_0040D320` reads its per-entity animation words, and `FUN_0042C660`
> seeds Klaus's folded rest pose (notably vars 3/4/5/11 = F000/F800/E800/F000).
> With those values the nested wings arc down both sides and the head/body
> match the original silhouette. At idle `FUN_0042C710` adds the live,
> staggered 2.02–5.24 s sine pose. Its primary packed phase is restarted by
> Intro Sequence commands 4/1 and bends the pose through fly-out/fly-in; a secondary
> random 0..0xFFFF phase adds the same twitch to channels 6/7 with a divisor
> in 0x20..0x3F. The complete Klaus hierarchy is enclosed in one authored
> sorted group. With callback 1 equal to zero, model 1 uses vertex slot 12's
> local Z `0xA00`, giving an idle outer key `0x1400` after the private view Z
> is added. The flame at `0xC00` therefore composites over the whole group.
> The former claim that geometric head/torso depth should mask the emblem
> was incorrect; internal body and matte groups cannot sort independently
> against it. See [authored painter groups](RENDER_PIPELINE.md#authored-model-painter-groups).
> In the final camera-relative view Klaus needs the effective 180° root
> turn: head toward the viewer, tail away (confirmed against the original
> runtime on 2026-07-11).
>
> **SPRITE-FACE TEXTURING RESOLVED 2026-07-11:** Klaus's sprite-backed faces
> are real textured primitives, not representative flat colours. Its global
> sprites 393–413 literally contain the ribs, teeth, bright wing rails and
> dark membrane panels. The original rasterizer synthesizes triangle/quad UVs
> from the sprite dimensions; Gouraud 0xA3/0xA4 commands additionally carry
> per-corner normal refs. The port now preserves those UVs/corner normals,
> mirrored mapping and transparent index zero and caches the decoded textures.
> **DEPTH-FADE COLOR/TIMING CORRECTION 2026-09-05:** menu init
> `FUN_0042B230` installs cumulative Section-7 entry 55 at world-context
> `+0x7C`; both retail presentation tiers author RGB555 `0x7C00`, decoded as
> `(248,0,0)`. The `0x500`/`0x800` billboard-frame pins change the live near
> plane, and the raster path blends the resulting per-vertex fade bytes toward
> that red terminal color. They do not alter the Section-6 light lookup, face
> RGB, or emissive color. The former port-wide material pulse was correctly
> removed, but the conclusion that no red model pulse remained was wrong: the
> authentic effect is this depth fade, independent of the additive billboard.
> For each flag-`0x02` prop row item, `FUN_0043AA40` rebuilds the pair as
> `[min(world_near-0x900,0x200), 0x200]` before `FUN_0043B410` adds that item's
> root Z. In the ring branch, frame 0 produces a `-0x400/+0x200` red band,
> frame 4 produces `-0x100/+0x200`, and idle `0xC00` collapses it to an equal
> `+0x200` step. Roots never accumulate. `optionsh` alone uses its equal
> `0x1E00/0x1E00` pair plus root; the following flags-`0x03` submenu decoration
> resets from the live world near plane instead of inheriting the panel shift.
> Submenu command 4 selects private state 1, whose `FUN_0042D210` result is 4,
> so the receded branch replaces the ring's low pins with upper clamps. Once
> world near reaches `0xB00`, the same row formula becomes equal `0x200/0x200`
> and the decoration's red band disappears without changing its material.
> `FUN_0042B5D0` evolves the planes from the state query before C090 consumes
> the pending command; Klaus and the current emblem use that evolved pair.
> After `FUN_0042D030` advances, `FUN_0042B870` queries the updated state and
> pins or clamps near; later AA40 rows consume that resulting near.
> Klaus and each opaque menu hierarchy carry their own recovered planes/color
> into `ModelDraw`; later submissions do not inherit a prior prop's state.

- Init `FUN_0042B230`: draw window 52×30 cells (`FUN_004330D0(0x1E,0x1E)`),
  spawns two entities via `FUN_00438080` (type 1 → `0x004DB1E0` = the
  `flag` camera anchor; type 0 → `0x004DB1DC` = persistent Klaus),
  both heading 0x4000 (90°), flag |= 0x10000000; installs world context 0x4CA838
  (0x2A dwords → BSS 0x4FEC40 via FUN_00433BD0). **The constants
  0x4CA888=−100 / 0x4CA88C=50 / 0x4CA890=−50 are the LIGHT/SHADOW DIRECTION
  vector (ctx +0x50/54/58), not camera position** (installer derives shadow
  slope ratios from them). Context: +0x5C..0x98 = 16 Section-6 shade indices
  (menu: grayscale 0–7), +0xA4 = water enable (menu: 0). Background preload
  worker spawned via FUN_0042D7F0, awaited by FUN_0042D830.
- CAMERA: `FUN_0042B5D0` finds the first type-1 entity and renders the world
  around it via `FUN_0040ED10(handle,0,0,0,dt)` — camera focus = the `flag`
  anchor's position plus its 250-raw forward look-at. The accepted full
  0..10 setting sweep holds the frontend eye/focus at `[0,0,-2048]` /
  `[0,0,249]`; Active Camera (settings+0x30) affects the gameplay chase camera,
  not this frontend call. Camera/viewport fields refresh every frame from the
  Section-0 display block (FUN_0042B870 → globals 0x004FEED0).
- MENU PROP PROJECTION: `FUN_0043B130`/`FUN_0043B410` replace the render
  context's projection centre per prop row (layout pt0 for the ring, pt5 for
  `optionsh`, pt6 for the submenu prop). The model keeps its authored local Y
  while its depth changes; depth-dependent model translation gives the right
  root pixel but subtly bends articulated geometry and fly trajectories.
- DEPTH FADE (once misread as "camera yaw targets"): camera-struct +0x74/+0x78
  (0x4D055C/60, init 0x1000/0x1400) are near/far, fed to `FUN_00470A10`
  (sets the 0x1000000/(far−near) interpolator); +0x7C is the terminal color,
  initialized to Section-7 entry 55 pure red. `FUN_0042D210` returns an integer
  state query, not the boolean inferred by the decompiler. Both fade callers
  compare EAX **exactly to 1** (`0042B615`, `0042B9AE`). Before C090 consumes
  the pending command, `FUN_0042B5D0` evolves the pair from its incoming delta:
  query 1 uses `far=max(far-dt_us/1000,0x1000)` and
  `near=min(near+dt_us/200,0xC00)`; any other result uses
  `far=min(far+dt_us/200,0x1900)` and `near=min(near+dt_us/200,0x1500)`.
  Constants `004CA8E0/004CA8E4` hold `0x1000/0x1900`. These integer divisions
  precede B5D0's 125,000-µs world-callback clamp and retain no fractional remainder.
  Klaus and the current emblem are queued from the evolved pair. After
  `FUN_0042D030` advances the emblem, `FUN_0042B870` queries the post-C090
  state: result 1 pins near to `0x500` on returned frame 0 or `0x800` on frame 4;
  other results use `near=min(near,0xF00)` or `min(near,0x1200)` respectively.
  Other frames leave near unchanged. The later prop rows consume this suffix
  in the same frontend update. Command 4's state 1 returns 4, so a descending
  submenu decoration naturally loses the red band as near reaches `0xB00`.
  The receded branch is live; it must not be replaced by a truthiness test.
  Ring attacks remain red depth fade, not Section-6 or emissive-material changes.
- BACKGROUND BILLBOARD (`FUN_0042D030`, table 0x4CA938, 9 × {hi_sprite,
  lo_sprite, duration_µs}): sprites 1294–1299 (L5 flame/'V2000' emblem;
  low-resolution alternatives 420–425 in L3), durations ms 0/120/80/80/80/80/180/140/
  180 → **loop ≈ 940 ms**; sequence = flash decaying to base with two
  flickers. On wrap it plays **sound pool id 57 (0x39)** — one low ~230 Hz
  rumble/zap per cycle (658 ms; regenerate it with `v2k-extract sounds`).
  .data initial state (frame=8, accum=2,000,000) makes it fire once
  immediately at menu entry. The shipped software material flag `0x10`
  composites source + destination; the dormant alternate backend callback
  `0x0048BA20` independently maps that state to D3D `ONE/ONE`. The emblem is
  therefore **additive**, not an ordinary opaque/alpha quad. Its root-queue
  key `0xC00` is in front of Klaus's complete idle group at `0x1400`; the
  body's own surface Z must not cut holes in the red/yellow emblem. Ring
  props retain their separate queue keys. AA40 aliases the same world queue;
  its row flags do not themselves create an enclosing group.
  C090 consumes raw zoom `Z` (rest `0xFFFF`) and signed presentation height
  `Y`, Section-0 entries 1/2/3 (`focal_y`, framebuffer `W/H`), Section-1
  point 1's `layout_y`, and reference sprite **420**'s metadata `rw/rh`.
  With `q31(a,b) = (i64(a)*i64(b)) >> 31`, it computes
  `S = q31(Z << 15, 0x20500 - 32*Y)` and `P = rw*S`, then
  `x = W/2 - (((P >> 16) - (P >> 31)) >> 1)` and
  `y = layout_y + trunc(-Y / (H < 480 ? 24 : 11))`.
  Above 480 lines it additionally subtracts
  `((trunc(W*rw/640) - rw)*S) >> 17` from x and
  `trunc((trunc(rh*H/480) - rh)/2)` from y. D030 independently sizes the
  **selected frame sprite** using its metadata `fw/fh`:
  `h = ((((focal_y << 6) >> 8)*S) >> 16)` and `w = trunc(fw*h/fh)`.
  These are signed integer operations: division truncates toward zero,
  shifts are arithmetic, 32-bit operations wrap except for q31's explicitly
  widened product, and the submitted corners wrap to signed 16-bit values.
  The reference width determines the left edge; the raster width does not
  recenter it. Rest scale is **132349**, preserving the raw zoom endpoint.
  The port computes this authored integer rectangle before viewport mapping.
  At rest, tiers 0/1/2/3 produce `(x,y,w,h)` of `(109,55,102,129)`,
  `(218,110,206,258)`, `(273,121,258,323)`, and `(349,138,330,413)`.
  AA20's software scaler EF10 samples metadata bounds
  `(dimension << 16)-1`; all selected flame frames have matching decoded
  rectangles (102×128 in tier 0, 203×254 in tiers 1–3), so no source crop is
  required. Matched retail-frame position acceptance remains open,
  separately from the recovered arithmetic and group-depth clipping.
  Port validation matches 62 submitted rectangles to an independent integer
  oracle. All differences in 60 paired tier/phase GL frames stay inside the
  old/new emblem bounds; 89 of 91 standard scene controls are unchanged,
  with only the two frontend menu scenes differing. Cinematic, gameplay and
  Klaus-only controls remain identical in that billboard comparison. Selected
  tier font/layout submission follows the separate explicit UI policy above.
- CINEMATIC EMBLEM (`FUN_004537F0`, every Intro2 frame): the same table and
  D030 at unit scale (`S = 0x10000`, so `h = (focal_y << 6) >> 8`) with
  queue key **-10000**, below every other key of the frame: it drains last
  and adds over everything, Klaus's cover included. Its origin is `x = 0`,
  `y = H - rh` (reference sprite 420), less `trunc(H/10)` above 480 lines.
  Loading the Intro2 world empties the 1294–1299 slots (written to zero at
  `00493B45`) before the first cinematic frame, so D030 takes each entry's
  420–425 alternative: 16-colour 102×129 frames in tiers 1–3, a 101×128 quad
  at `(0,351)` on the 640×480 tier. A TTD recording of retail Intro2 matches
  this pixel for pixel at tick 13 (frame 425 over the cover) and tick 4003
  (frame 423 over the grey final card).
- BOTTOM SPRITES (`FUN_0042B040(rt,0,1,0)` every frame): global sprite ids
  1290 (Frontier logo, x=0), 1292 (copyright line, centered), and 1291
  (Grolier logo, right), each at y = screen_h − sprite_h. Variant-0 dimensions
  are 54×33 / 155×14 / 46×22; variants 1–3 are 110×68 / 309×28 / 115×56.
  `FUN_0042B040` submits those native dimensions in the selected framebuffer;
  it writes them straight to the surface in the UI pass, before
  `FUN_0042AA90` drains the sorted queue, so every model paints over them
  (New Game's approaching craft covers the copyright line in the lab's pass
  420). They stay through the game start's fly-out, New Game's and the
  attract demo's alike (the lab's snapshots to pass 3031; the port's frames
  3005 and 3031 and New Game's 395 equal the lab's in the bottom 40 rows).
  The pass whose tick starts the game skips its draw chain, and the next
  drawn frame (the lab's snapshot at 3032 and 431, the port's frames 3033
  and 432) has none.
  any later monitor stretch scales the complete row with the framebuffer.
  The port's High Native footer independently uses the readability scale above
  the original outputs (1.8 at 1080p, 3.6 at 4K), keeping the actual left/centre/right
  bottom-edge anchors. Matching original presets, Low and 4:3/Stretched retain
  their existing submission; 4:3/Stretched physically enlarge the complete
  logical row with or without Classic. This Native growth is a port-owned
  extension, not retail acceptance. `FUN_0042B040`'s text mode
  (strings 34 'Loading'/35 'Retrying', blink (tick/20)&1) is the loading
  screen, not the interactive menu.
- FRAME COMPOSITION (presentation chain order): 42AA40 display-list reset → 42AA60
  latch clear color (S7 entry 32) → 42B870 3D world pass (hangar scene +
  billboard queue + fog pins) → 42AA80 begin surface → 42BA30 UI pass
  (screens via 0043AA40 if state 2: backdrop model → group0 → group1 text →
  group2 props; then bottom sprites) → 42AA90 depth-sort + execute display
  list → 42AAB0 present. Control chain 42B5D0 = camera drift + entity tick +
  menu tick + attract countdown.

## Persistent Klaus animation ("Intro Sequence" behavior)

The type-0/global-model-1 Klaus entity carries named behavior **"Intro
Sequence"** (behavior table 0x4C8AC0 entry 52 → descriptor 0x4CA8E8 →
FUN_0042BEE0 → block {ctor FUN_0042BFD0, update FUN_0042C090, dtor
FUN_0042C050}). State block (0x24 bytes, `0x004DB214`): [0] state,
[1] spin phase (+= dt/32 → 2.097 s full spin), [2]/[3] idle-twitch phase/rate
(random 32..63 → 2.1–4.1 s cycle, triggered p=1/32 per callback when phase zero
in states 0/1/3),
[4] whole-model transition progress (`+0x10`, 0..0xFFFF), [5] background zoom,
[6].lo/hi X/Y offset, [7].lo Z. Executable `0042BFD0..0042C043` clears the
whole allocation, then sets twitch divisor 30, zoom 0xFFFF and Z=0xA00.
Progress, phases and Y therefore start at zero; the entity transform receives
`Y offset + 0x40`. `0042BFB9` queues command 1 after behavior installation.
This behavior does **not** own the visible `player4` ring craft or the type-1
`flag` camera anchor.

Commands (`FUN_0042CEA0(n)` → the single pending word `0x004DB210`):

| Command | Callback-owned state change |
|---|---|
| 1 | Enter state 0. If previously state 1, restart spin at 1 and play sound 0x57; otherwise set render-admission bit 0x800, Z=0xA00 and zoom=0xFFFF. Preserve transition progress, which state 0 then drains. |
| 2 | Enter state 2 and reset transition progress to zero; advance it in the same callback. |
| 3 | Set render-admission bit 0x800, enter state 0, set progress and zoom to 0xFFFF, and immediately write animation channel 1=0xFFFF; drain private progress later in that callback. |
| 4 | Enter state 1, restart spin at 1 and play sound 0x57. |
| 5 | Enter state 3; zoom decays by `dt_us/8`, saturating at zero (about 524 ms from full). It does not start the opening morph. |

Commands 2/3 are reachable: the former claim that only 1/4/5 existed omitted
retail callers absent from the extracted C. Direct executable calls are
`0045190C` and `00454FD1` for command 2, and `00453D33` for command 3.
Bit 0x800 enables rendering (`FUN_00411400`), so setting it shows Klaus;
clearing it at the end of state 2 removes him from the model submission.

The transition increment is the unsigned shift `step = dt_us >> 4`, with
no retained fractional remainder. State 2 adds it to the signed dword
progress; only a result **greater than** 0xFFFF sets progress=0, state=4,
and clears render-admission bit 0x800. States 0/3 subtract it when progress
is nonzero, clamping a negative signed result to zero. State 1 and state 4
leave progress unchanged. The nominal full interval is 1,048,576 µs, with
callback quantization; this is not a smoothstep or a fixed jaw angle.
`FUN_0042D210` is an integer query: private states 1, 3 and 4 return 4, 5
and 2 respectively; all other states return 1 when progress is zero, otherwise
0. Exact PE `0042D210..0042D23F` preserves these distinct results; the extracted
C's `bool` return loses them. Frontend fade callers compare exactly to 1.
A closing owner waiting for that result therefore follows progress, not a
one-second timer.

`FUN_0042C090` uses its supplied integer microsecond delta directly. The
frontend and the normal world scheduler cap their paths at 125,000 µs;
the callback itself does not clamp. State 1
holds while phase ≤0x6000, then computes
`step = (q31(dt_us << 12, 0x15F4 - Z) * 4) / 3` using C truncation, adds
`step` to Z (cap 0x1400), and adds `step/2` to Y. States 0/3 settle with
`q31(dt_us << 12, 700)` for negative Y,
`q31(dt_us << 12, 2*Y + 400)` for positive Y,
`q31(dt_us << 11, 2500)` below Z=0xA00, and
`q31(dt_us << 12, Z - 0x230)` above it, clamping crossings to rest. The former
τ≈393/524/262-ms descriptions are useful intuition only, not the algorithm.
State 3 drains zoom by integer `dt_us/8`, saturating at zero.
The billboard consumes raw zoom and Y through the integer layout above;
these presentation terms do not change the entity's private Z range
0xA00..0x1400.
At the start of each callback C090 first copies `0x004DB218` to animation
channel 2 and runs C610/C710 with the previous primary/twitch phases and
transition progress. Only
after that pose is recorded does it consume `0x004DB210`, advance phases,
start a random twitch, and update the entity transform. The port retains a
pre-update render snapshot and a single pending command word to preserve this
one-callback boundary. Command 3 is the explicit exception: its immediate
channel-1 write presents the full 0xFFFF morph although the private progress
has already decreased by callback return. `0x004DB218` is 1 in the interactive frontend and 0
after game-start commit until the frontend is initialized again.

States 0/1/3 each call `Random_Next` once per C090 invocation, including
`dt_us == 0` and callbacks whose twitch phase is still nonzero. If that word
passes `(sample & 0x1F) == 0` and the already-advanced phase is zero, C090
sets the phase to 1 and consumes a second word for divisor
`32 + (sample >> 11)`. States 2/4 consume no words. Command 2 is consumed
before this switch, so the synchronous opening prime also consumes none.
`Random_Next`/`FUN_00457930` updates the single process word `0x004F7308`
with `state = state*214013 + 2531011` and returns `state >> 16`; Klaus has no
private RNG state. The port's `MenuShell::update` and
`Intro2PresentationStage::advance` consume the caller's shared stream at each
callback through `KlausEffects`, with no 50-Hz catch-up or sampling rebase on a
world-clock reset. Commands 4 and selected-state command 1 resolve their whoosh
synchronously before twitch sampling. Audio submission may follow later; its
alias random words are already consumed even without an audio device.

The accepted `20260717-032945-menu-intro2-level1.jsonl` trace also proves that
the same type-0 entity, component root, task wrapper, state pointer, and C090
callback survive the frontend -> Intro2 -> Level-1 sequence. The port therefore
retains that state across world loads. Transition commands must preserve
primary/twitch phase and Y easing except where the command table explicitly
writes a field; they do not reset the process RNG. Direct `--level 50` entry
is the intentional shell-less path.

The executable distinguishes the following transition owners:

| Owner | Exact ordering and boundary |
|---|---|
| In-game descriptor `004D0918`, init `FUN_004515E0` → `FUN_00451710` | In the normal `world+0x28E == 0` branch, scan the persistent entities; for type 0, queue command 2, store its handle at `world+0x2AC`, then call `FUN_00412D80(Klaus, 125000)` at `00451920`. This is world-load setup, including Intro2; it follows the frontend's command-5 fly-off. |
| `FUN_00453C20` | Restore the type-1 anchor and type-0 Klaus basis, retain Klaus at `world+0x2AC`, then queue command 3 at `00453D33`. No synthetic elapsed callback occurs in this helper. `004D0A30` init `FUN_00453BA0` calls it when `+0x28E == 0`; `FUN_00453E00` and `FUN_004555A0` also call it on their first transition latch and subsequently poll `FUN_0042D210`. |
| Completion/progression descriptor `004D0AA0`, init `FUN_00454EE0` | When `+0x28E == 0` and `+0x292 == 0`, `FUN_00454FA0` locates type 0, queues command 2 at `00454FD1`, then requests `FUN_00412D80(Klaus, 1)` before returning to setup. |
| Separate descriptor `004D0AD8`, init `FUN_004557D0`, callback `FUN_004558A0` | Initialization queues command 4 and model state 1. The callback advances the global clock and menu transition first; with `+0x28B == 0`, `+0x297 == 0`, and counter `+0x2C8 == 0`, it queues command 1, selects model state 0, sets counter 1, then ticks Klaus. Later callbacks add `dt_us/1000` and switch to `004D0AA0` at counter >=1001. `+0x297 != 0` selects `004D0918` instead. This counter is separate from morph progress. |

`FUN_00428B00` only advances the global clock; it cannot queue command 3.
For normal Intro2 completion, `FUN_004503C0` sets `world+0x290` when session
phase 1/2 exceeds tick 0x10CC. The next `FUN_0044FFA0` clears that flag and
sends event 2 (`00450089..004500A9`); `FUN_0044FCD0` selects `004D0A30`.
Its command-3 close is polled by `FUN_00453E00`. For phase 2 and campaign
slot 0x26 (Intro2), readiness sets session phase 5 and selects `004D0918`;
the special slot-0x25 branch preserves its phase. The ensuing world-load
initializer requests command 2. Thus the normal bridge closes before the
first-world load and opens after it, whereas the New Game frontend first
finishes command 5 and only starts the opening at Intro2 load setup.
The `12D80` prime requests above pass through the ordinary entity scheduler:
the actual callback delta also depends on retained cadence/detail state and
the `+0xB6` first-pass byte. If C090 receives 125000 µs with command 2, private
progress becomes 7812 while channel 1 retains the pre-command pose. Do not
replace that setup with an arbitrary visible-frame advance, or infer that
both sides of every load use `4558A0` because their durations look alike.
The in-game model pass `FUN_00453760` submits the ordinary entity list while
`world+0x28A == 0`, so the montage is already advancing behind Klaus. With
the final black-card flag set it submits Klaus alone through `FUN_004113E0`.
The command-2 render-bit clear removes the remaining Klaus submission;
the observed Intro2 tick-44 reveal is a capture landmark, not a fixed gate.
At New Game commit `42CF40` switches session `+0xD0` to game context
`4D04E8` and requests descriptor `4D0918`. The frontend `4CA760` chain
(`42B870` scene, `42D030` rotating billboard, `42BA30` menu/props) ceases;
there is no separate halo-freeze command. Model state remains zero through
both mouth handoffs. Their black cover polygons must use the
[authored painter groups](RENDER_PIPELINE.md#authored-model-painter-groups),
otherwise geometric depth hides parts of Klaus in both directions.

`4515E0` sets the game fade planes to `0x1E00/0x2800`; `453C20` preserves
them while enforcing minima `0xF00/0x1400`. In the lab, Intro2's planes
`0xC00/0x1800` read `0xF00/0x1800` from pass 801, when its close begins;
Level 1's own `0xD00/0x1500` stand after its load. The port raises the
world's fog planes to those minima when Intro2's close or a world's closing
leg begins (`raise_closing_fade_planes`), and draws Klaus there in the
world's queue ([Klaus over a world](RENDER_PIPELINE.md)). `453570` installs
those planes and selects terminal colour through `2E8D0` (runtime level `+0xB0`, initialized
by `2E570` from Section 13 `+0x54`, the sky palette index). Handoff rendering
therefore stops using the evolving frontend planes and red terminal colour.
`453BA0` additionally sets world `+0x274=1` and selects world callback
descriptor `4D08C8`; its `44FE20` callback consumes that latch and calls
`428AD0` to reset the 50 Hz clock before the first closing actor callback.
The port resets/rebases that clock at the same transition rather than
continuing the completed Intro2 timeline.

The port runs the first-world `Playing` pass throughout command 2's opening,
with Klaus retained as its task and final presentation cover. Before that load,
`4D08C8 -> 4D0710 -> 50C00` advances Klaus, eye/focus and physical particles;
the ordinary actors, camera proxy, static programs and contacts stay suspended.
The [world-frame contract](LOADING_TRANSITIONS.md#live-worlds-beneath-the-klaus-cover)
owns this distinction and the next-visit Intro2 exit latch.

The visible idle motion is an **anim-var pose**, not rigid rotation: per tick
FUN_0042C660 resets vars {1:0, 3:0xF000, 4:0xF800, 5:0xE800, 6:0, 7:0x800,
8:0, 9:0, 10:0xF800, 11:0xF000}, then FUN_0042C710 adds quarter-sine sway
terms at periods 2.62 s (leg-staggered phases −0x4800/−0x7800/−0xA800),
2.91 s, 2.02 s, 5.24 s, amplitudes ±0x400..0x1000, scaled by a cubic
envelope of spin phase (max when idle, →0 during a spin), plus spin-transient
terms at phase·3/2. Random twitch drives vars 7/6 only. C710 writes the low
word of private `+0x10` directly to channel 1 after C660 resets it; retain it
as unsigned 0..0xFFFF at the authored model expressions, despite the C
pointer's `short` storage type. This channel drives Klaus's root, head and jaw
morph expressions. Channel 9 is a separate spin term
`q31(sin_q31(min(primary_phase, 0x7FFF)), 0x1000)`, consumed by the head's
`0x5C` jaw mount; a synthetic addition to channel 9 does not reproduce the
channel-1 morph. The head also composes the authored `0x1C` rotation using its
register expression derived from channel 1. Channel 6's idle contribution is
`q31(sin_q31(tick*250 + 0x4000), (0xFFFF-progress)/50)`, with signed division,
so a full transition suppresses that sway. Var 2 =
`0x004DB218` (1 in menu, 0 once game start commits).
The port now uses the executable's 4,096-entry quarter-sine table exactly
(including its low-two-bit mask), repeated-word Q31 values, signed narrowing,
and phase-zero one-LSB corrections. Matching a particular captured twitch
onset additionally requires matching the other consumers of the shared RNG.

## Menu sounds — exact ground truth

`FUN_0042A860(id)` = `FUN_004958C0(0x004FE64C[id], &0x4CA6C8)`; param block
0x4CA6C8 = {vol 0x10000, freq 0x10000, pan 0, 1} — **full volume, native
22050 Hz, centre pan, one-shot**. No settings gating in the path; muting is
purely master volume. Type-5 aliases resolve recursively with freq/vol
multipliers and randomized frequency variance. Each alias hop first computes
`f = (f * multiplier) >> 16`, then `a = (f * variance) >> 16`, retaining the
low 32 bits of each result. It consumes **one random word even when variance
is zero**, computes signed `d = (i32)(rand16 * a wrapping32) >> 16`, then
adds `d` if its low bit is one or subtracts `d` if even. This sign comes from
the perturbation, not the random word. The next hop consumes that modulated
frequency. `004956B0` separately scales volume, including the executable's
low-byte mask when incoming volume is at least `0x10000`; unity skips that
helper. Final `004957C0` Hz conversion wraps `f * 22050` in 32 bits before its
unsigned shift by 16, then `004AD0A0` clamps Hz to 100..100000.

| Id | Trigger | Resolved sample | Character |
|----|---------|--------------------------------------|-----------|
| 0 | cursor move (only when it moves), spinner at limit | L2 blob 0, 55.4 ms | instant-attack high tick (~2.0→1.8 kHz) |
| 1 | spinner value change | L2 blob 1, 167.8 ms | swelling blip, peak at ~120 ms |
| 2 | save/load & network feedback (slot select, errors) — **not** generic left/right | L2 blob 2, 182.9 ms | descending whoop 1.67→1.04 kHz |
| 3 | select / open submenu / back / confirm | L2 alias 3 → **blob 0, identical to id 0** (variance 0) | same 55 ms tick |
| 57 (0x39) | background flame-cycle wrap, every 940 ms | L3 blob (via alias 52), 658 ms | low ~230 Hz rumble/zap |
| 0x57 (87) | prop whoosh (cmd 4 select-spin; cmd 1 while spinning) | L3 alias 80 → blob 16 (global 87 → 23), multiplier `0xB333`, variance `0x3333`; **12348..18521 Hz** → about 297..446 ms | broadband rising swoosh |

Unused L2 extras: id 4 = alias dup of blob 0, id 5 = alias of blob 1,
id 6 = alias→alias→blob 0 with ±25% pitch variance.

Complete call-site catalog (39 sites, byte-scan verified): sound 0 also fires
from the attract-mode key slots; sound 3 from every pause-menu select
(FUN_00456380), Continue, Replay, Quit-confirm, cheat applies, game start
(FUN_0042BBF0 — which also fires prop cmd 5, so **ring select = sound 3 +
whoosh 0x57 together**); sound 0x57 also plays per enabled vehicle-upgrade
bit at game start (FUN_00450FC0 ×6). In-game pause sites gated by
`0x004FE60C==0` (not multiplayer).

**Volume math** (FUN_00495830): master `0x004FBE6C` (init 0xFFFF); Sound
setting s (0–15) applied as `FUN_00495910(s·0x1111)` (live, on every spinner
change). Per buffer: `linear = clamp(vol_16.16 · (master>>8)/255, 0,
0x10000)`; `SetVolume(10000·ln(linear/65536)/ln(65536))` hundredths-of-dB —
each halving of linear = −6.25 dB; s=15 → 0 dB, s=8 → −5.66 dB, s=1 →
−24.4 dB, s=0 → −100 dB (plays silently, not stopped). **Ambient setting is
a pure on/off gate for CD music** (only `!= 0` is ever tested); its 1–15
magnitude is never used.

Playback engine: FUN_004958C0 → FUN_00495480 (alias resolve, per-blob lazy
DirectSoundBuffer + DuplicateSoundBuffer, max 24 active), FUN_004957C0
SetFrequency/SetPan/volume, Play non-looping; finished buffers GC'd on next
dispatch.

The port resolves native requests through `sound::resolve_sound_playback`
using the canonical global `SoundPool` and caller-owned random stream, then
submits `ResolvedSoundPlayback` without further RNG. Resolution precedes
missing-device or voice-allocation failures, as the native alias recursion
precedes PCM/buffer creation. Older world sound wrappers still use their
separate pitch policy pending native request ownership at those call sites.

Positional requests have a distinct admission phase: `0044F450` → `0044C790`
appends a logical one-shot without resolving aliases. `0044C970` later tests
wrapped signed-word deltas against `0x2000`, applies all three Q31 view rows,
then computes integer distance, volume and pan. Distance through `0x100` keeps
full volume; larger audible distances use `(0x2000-distance)/0x2000`.
Inaudible requests consume no alias or warble words and one-shots are discarded
by `0044C940`. The Intro2 presentation table places this pass (`00453AA0`)
after the emblem and before `00452CB0`'s commands/captions. Alias resolution at
queue time would therefore consume words in the wrong phase.

`sound::resolve_positional_sound` owns that integer admission for one-shots;
`EntityPositionalAudio` retains constructor loops and their audible-only
sound-11 warble in live-list order. Each warble rollover consumes two shared
words before initial alias resolution, including a first audible zero-dt
callback. Existing loops retune through `004957C0` without revisiting aliases;
culling stops their voice but preserves warble state. Logical admission also
runs without SDL, so device availability cannot change the process RNG.

## Music — the frontend menu is SILENT

**No CD music plays in the frontend menu**, at cold boot or after quitting a
game. The only creator of the music descriptor (session+0x298) is
Music_SelectTrack `FUN_00456AF0`, called once from game-session level load
(FUN_00451710 ← in-game mode init FUN_004515E0). Return-to-frontend
(FUN_0044FEB0) stops the CD, rewinds the descriptor and frees it.

In-game track selection: world = Section13[level]+0x48 → **track = world+1**
(worlds 1–6 → tracks 2–7). Overrides by session mode byte +0x296: mode==4 &&
world!=6 && rand-even → track 8; mode ≤ 2 → track 9. Loop: MCI play
from position to track end; a 1.5 s poll (FUN_00456A00, countdown at
session+0x29C, counted down by `FUN_00456A80`) restarts the track when
`status cdaudio mode` ≠ "playing". `FUN_00456AC0` pauses the track (its
position kept, `FUN_00496890`), `FUN_00456A00` plays it on from there when
Ambient is on and pauses it otherwise, and
`FUN_00456BA0` stops and frees it.
Ambient==0 pauses (position saved), results screens pause/resume.
Overlay-51 occupancy (`004D0AA0`) uses that same cursor so Ambient cannot
restart the track while the card is up; `FUN_004558A0`'s restore of
`004D0918` returns the zero/nonzero gate.

**CD disc check (copy protection, NOT an easter egg):** FUN_0042BBF0 (game
start), network-host and save-slot paths verify the disc fingerprint via
FUN_00496BF0/FUN_00496DE0: ≥9 CD entries, total length ≥ 4500 s, and track
lengths [471,438,463,357,357,303,211,182] s (= ripped tracks 02–09 ±1 s).
The old "hidden multi-key cheat check" reading of FUN_00496DE0 was wrong —
it reads CD track durations, no scancodes involved.

## Key input — edge-triggered, NO auto-repeat

Main key table at **0x4C05A0** (not 0x4C05F0 — the old doc missed the first
4 rows), 16 × 20-byte rows, zero-terminated at 0x4C06E0. Row =
`{slot_ptr, required_scancodes u32 (up to 4 packed DIK bytes, ALL must be
down), 0, excluded_scancodes u32 (up to 4 packed, NONE may be down), 0}`:

| Keys | Slot | Handler |
|------|------|---------|
| Esc (excl. both Shifts) | 0x4CA6E8 | FUN_0042BAD0 — sound 3 + pop one screen + prop cmd 1 if depth<3. Original runtime ground truth (2026-07-11): root-ring Esc is inert; quit requires the Exit prop. The earlier static interpretation that its action-8 write commits at the root was wrong. |
| LShift+Esc / RShift+Esc | 0x4CA6F0 | FUN_0042BAA0 — instant quit to desktop |
| Return (excl. Alt), Space | 0x4CA6E0 | FUN_0042BD90 — select |
| Up 0xC8 / Down 0xD0 / Left 0xCB / Right 0xCD | 0x4CA6F8/700/708/710 | FUN_0042BB30/BB60/BB90/BBC0 |
| Alt+Enter (0x1C38, both required) | 0x4CA718 | FUN_0042D5D0 fullscreen |
| 1–6 (0x02–0x07) | 0x4CA720–748 | FUN_0042D240..D290 (0x004DB228=1..6) |

Registration: menu init → `FUN_00428F70(ctx, &0x4C0818, mode)`; descriptor
0x4C0818: +0x00 key table, +0x18/+0x1C two **joystick tables**
(0x4C06F8/0x4C0788: codes 0x0D→exit, 0x0F→select, 5/7/8/6→up/down/left/right
— button/POV ids for two device mappings). Matcher `FUN_00472320`: takes a
256-bit currently-down bitmap; per row computes `match = all required ∧ none
excluded`; rows sharing a slot accumulate a per-slot match counter; the
handler fires only on counter **transitions** (0↔1) with state 1=press /
0=release. **There is no repeat timer anywhere: one press = one action.**
All nav/select handlers act on the press edge only (the press-state argument is nonzero) and
reset the attract timers on both edges. Results-screen table 0x4C439C
(7 rows: Return, arrows, P, Alt+Enter → slots 0x4D06A0+).

## Attract / demo

`0x004DB21C` decrements by dt_µs/1000 (ms); first timeout 60,000 ms, then
reload value `0x004DB204` becomes 10,000 ms. Any key press OR release
restores both to 60,000. On expiry (FUN_0042B5D0, only when
`0x004FE60C==0 && 0x004F741C==0`): pop one screen (FUN_0043A9A0); if now
at the ring (depth<2): exit action `0x004DB224 = 4`, overwritten to 1 with
p=1/8, and prop cmd 5 (fly-off, bg zooms out 524 ms). Exit actions are
consumed by the MAIN-RING screen record 0x4C0CF8's callbacks (+0x0C =
FUN_0042CED0 handles 6/7 = 0xC01/0xC02 throws; +0x10 = FUN_0042CFA0 handles
1/2/4/5 → FUN_0042CF40 → FUN_0044F650/FUN_0044F8B0 game start with mode code
= action; 8 → quit). Direct-slot override 0x004DB228 (keys 1–6) applies
when 0x004F73B8 != 0.

### Late-demo idle-attract selector (STATIC DIFFERENTIAL 2026-08-02)

Version Tracking pairs retail `FUN_0044F650` with demo `DEMO_0044EE50`:
the loader's control flow and its table-record contract match, but the
`sub_mode == 4` selector has a deliberately smaller table in the demo. This
is the 7-in-8 idle-attract auto-play path above, not manual New Game and not
evidence for the later demo-ending route.

Both builds consume exactly one `Random_Next()` value, derive an unsigned index
from its low 16 bits, copy the selected record's `+0x0A` dword and `+0x0E` word
to the loader receiver at `+0x38` and `+0x3C`, and pass its byte `+0x00` to the
common state initializer (`FUN_0042E3B0` retail / `DEMO_0042DE00` demo).
`FUN_0042E3B0` stores that byte as the current logical control/campaign slot;
the corresponding gameplay-overlay id is slot + 12. The copied `+0x0A` dword,
`+0x0E` word, and other record fields remain unnamed.

| Build | Loader / table | Index calculation | Selected logical slots (`+0x00`) |
|---|---|---|---|
| Retail | `0x0044F650` / `0x004D0CC8`, 12 × 16-byte records | `((rng & 0xFFFF) * 12) >> 16` | `7, 27, 2, 3, 5, 6, 11, 12, 31, 11, 24, 26` |
| German demo | `0x0044EE50` / `0x004CAC98`, 2 × 16-byte records | `((rng & 0xFFFF) << 1) >> 16` | `2, 3` |

The shared caller (`FUN_0042CF40` retail / `DEMO_0042C990` demo) passes the
front-end sub-mode directly to this loader. Both demo records also carry an
unclassified word `0x005A` at `+0x08` where the corresponding retail records
carry `0x0058`; this comparison does not name that tuning field. Do not copy
the demo's two-entry attract restriction into manual New Game or treat it as
proof of the inter-world demo-end branch. The independent completion-mode
trace below proves that the promotional page is a renderer substitution, not
an attract-table policy.

### The attract demo in the port

Ported in `attract_demo.rs`; the phase-4 world rides the closing scene's
cinematic path (`closing_scene.rs`).

**The countdown.** `FUN_0042A890` sets the reload `004DB204` to 60,000 ms at
startup, and every frontend entry (`FUN_0042B230`) copies it into the
countdown `004DB21C`. Each `FUN_0042B5D0` visit, after the actor walk and the
screen tick, takes the frame's microseconds (clamped to 125 ms) over 1000,
truncated, from the countdown while it is nonzero, the window is active
(`004FE60C`) and no network game is open (`004F741C`); Klaus's state only
steers the craft's drift in the same routine. The frontend's handlers for
Return and Space (not with Alt), Escape (with or without Shift) and the
arrows (`FUN_0042BD90`, `FUN_0042BAD0`, `FUN_0042BAA0`, `FUN_0042BB30` to
`FUN_0042BBC0`) set both words to 60,000 on every press and release; their
joystick rows reach the same handlers (`FUN_00472320` calls a descriptor's
handler whenever its count of satisfied records crosses zero, either way),
so the port resets on a pad's menu actions when they start and when their
last record ends. Below 1 both become 10,000 and `FUN_0043A9A0` starts one screen's
pop, returning the depth it pops from: at the ring (depth 1) the game starts
in mode 4, or in mode 1 when one random word's low three bits are zero, and
Klaus gets command 5 (the ring flies off as for New Game, without its cue);
from depth 2 Klaus gets command 1; deeper the pop is all. The init's own pass
counts, so after a return the next demo starts 500 passes after the init.

**Mode 1** takes `FUN_0044F650`'s default branch, as New Game does: Intro2
(campaign slot `0x26`, `+34` 1), played in phase 1. Its end (`0x10CC`) or a
skip sets `+290`; `FUN_00453E00` sees phase 1 and calls `FUN_0044FEB0` at
once, so the frontend comes back with no Klaus closing leg.

**Mode 4** draws one random word and takes row `(word & 0xFFFF) * 3 >> 14`
of the 12-row table at `004D0CC8` (its index in `004F72C4`). Each 16-byte
row is:

| Offset | Size | Meaning |
|---|---|---|
| `+00` | byte | logical world (`FUN_0042E3B0`; overlay = world + 12) |
| `+01` | byte | the demo player's projectile method, its Sub-E runtime `+10`: a weapon selector of the table at `004CDC08` |
| `+02` | byte | the player type's Sub-E `+17`, the auxiliary command after each shot |
| `+03` | byte | the word the Sub-E runtime's binding `+0C` points at: the weapon record's `+08` selector for that method |
| `+04` | dword | times 1000, the player type's Sub-E cadence `+04` (µs) |
| `+08` | word | the Sub-E runtime's sound `+20`, the method's firing sound |
| `+0A` | 3 words | copied to session `+38`/`+3C`: the player's arrival |

| Rows | World | Method | Selector | Cadence | Sound | Aux |
|---|---|---|---|---|---|---|
| 0, 4, 10 | 7, 5, 24 | 14 | 6 | 100 ms | 78 | 0 |
| 1, 5 | 27, 6 | 13 | 7 | 100 ms | 77 | 0 |
| 6, 9 | 11 | (no player) | | | | |
| 2, 3 | 2, 3 | 18 | 0 | 50 ms | 88 | 1 |
| 7, 11 | 12, 26 | 12 | 8 | 100 ms | 76 | 0 |
| 8 | 31 | 12 | 8 | 30 ms | 76 | 0 |

Methods 12, 13 and 14 are the finite-ammunition weapons of `004CDC08` with
those selectors and sounds; method 18 with sound 88 and auxiliary 1 is type
46's own Sub-E (authored at 75 ms). `FUN_004503C0` makes these writes on
every visit while the player exists, the Sub-E ones into type 46's shared
record. They arm the demo player, which is no ordinary player:
`FUN_00451AF0` builds it through `FUN_004438A0` with phase 4's flag, which
takes the behavior choices from type 51's record (class 7, the network peer
craft's) instead of type 46's (class 24, Player Control), and phase 4
installs no craft keys (`FUN_00453330` adds the craft table only in phase
5). The lab's row-0 run shows that craft flying over world 7 and firing at
the creatures.

The world plays in phase 4: the HUD off (`FUN_004515E0`), Klaus's command 2
opening over it (`FUN_00451710`), authored behaviors left on (only phases
below 4 clear them), the emblem drawn below phase 5 (`FUN_004537F0`), and
`FUN_00452CB0`'s records from global string `0x77` instead of the world's:
`\t<    *, *,16,30,   15>Demo`, the caption. Its CD track
(`FUN_00456AF0`) is 8 when the world's style is not 6 and a random word is
even (drawn after the craft, the authored actors and the radar: `FUN_00451710`
calls it after `FUN_0042E570` and `FUN_00451C00`), and the world's own (style + 1) otherwise; phases below 3 select
track 9, which Intro2 (loaded in phases 1 and 2 only) plays. `FUN_00451710` moves the
persistent class-1 proxy up 0x200 and along Z by `0x700 - far`, from the
player when the world has one (its arrival lifted by `FUN_00451C00` to 0x200
above the ground) and otherwise from wherever it stood, keeping its velocity.
The frontend builds that proxy at the origin once, and the frontend's actor
walk keeps moving it by its velocity between worlds. From the origin this
gives Intro2's traced start `[0, 0x200, -0x1100]`.

`FUN_004503C0`'s phase-4 visit, after the contacts: past clock `0xB22` it
sets `+290` and does nothing else. Otherwise its subject countdown
(`004F72D8`, zero after every load) drops by the visit's microseconds over
1000 and, once negative, in world style 6 or on an odd random word, restarts
at `2000 + (word >> 5)` ms with the subject (`+308`, null at every game
start) reset and the live list walked: each body with a nonzero state word
without `0x4000` that has capability bit 8, or in style 6 a type record with
Sub-F, draws a word; a word whose low three bits are zero takes it and ends
the walk, and otherwise it is taken only while the subject does not resolve.
On an even word outside style 6 the subject becomes the player for
`4000 + (word >> 5)` ms. The proxy then follows the subject as in the
closing scene.

The world ends through `+290`, from that clock or from any in-play continue
or pause key (Space, Return, Escape, P: `FUN_00455D30` and `FUN_00455D60`
call `FUN_00452770` below phase 5). A key's handler runs before that pass's
`FUN_0044FFA0`, which consumes `+290` at once and switches to `4D0A30`
without a draw; the clock's `+290` waits for the next pass. `4D0A30`'s
`FUN_00453E00` sees phase 4 and calls `FUN_0044FEB0` on its first visit, so
the frontend's init follows one pass later, again with no Klaus leg.

**Retail lab at 640x480, 20-ms passes, `--skip-intro` probes:**

- Idle frontend: the countdown expires at pass 3000 (word `0x91AD`: mode 4),
  the row word `0x8BBF` picks row 6 (world 11) and the world loads at 3033;
  `+290` is consumed at 5885 after 2852 ticks, the frontend's init is at
  5886, and the second demo loads at 6418 (row 3, world 3). The port, from
  a cold start, draws the same mode word at 3000 and row word at 3032 (its
  frontend stream is in lockstep, below), loads world 11 at 3033, returns at
  5885 and 5886, and loads the second demo at 6418 (its row differs: the
  demo world's own stream is not in lockstep, below).
  Klaus's cover and the emblem at 3040 and 3060 match up to his twitch, as
  does the "Demo" caption; the camera's subjects are random draws and differ.
- **The frontend's random stream.** Every idle frontend pass in the lab draws
  one word for Klaus's visit and then three from `multipc`'s type-3 vertex
  (slot 40, record `[3, 26, 0, 38]`): the far-pass handler `FUN_0046E0E0` or
  the near-pass `FUN_0046E020`, alternating in a 48-pass cycle, three
  `FUN_00457930` calls either way. The vertex is the shared first endpoint of
  the prop's three `0x22` sprite-608 sparks, so it is visited once a draw (the
  slot cache), at the first spark. The port's ring draws now take those words
  from the process generator (see
  [type 3](FORMAT_DOCUMENTATION.md#per-vertex-type_flag-transform-table--decoded-2026-06-10)).
- **The frontend's stream from a cold start.** The port's process word after
  every frame from 1 to 3032 equals the lab's after the same pass (the idle
  frontend run, `--skip-intro`, 20-ms steps): the mode word `0x91AD` at 3000
  and the row word `0x8BBF` at 3032 are retail's, so the first demo is mode 4,
  row 6, world 11. Frame 3033 builds the world, whose stream is not yet in
  lockstep. The pieces, each from the lab:
  - The init's pass. `FUN_0042B230` builds the frontend's two actors (the
    class-1 proxy and Klaus) only while fewer than two actors live
    (`FUN_00468D00` over `004DB090`), so only the process's first entry
    draws their two `FUN_00425680` words. Its pass runs no frontend tick.
  - The card's pass. The lab's stub counts the card callback's message pump
    as a pass, so the next pass holds the callback (its 7,800-us clock step
    and Klaus visit) and the init's pump call going on to the first frontend
    tick and draw, with that call's 20,000-us delta but without
    `FUN_0042AA10`'s clock step (the clock stays 0, `004DB20C` keeps its
    last value). The next pump call's delta spans both passes: 40,000 us for
    the clock, the idle countdown, the emblem and Klaus. A return from a
    world runs the same way (the lab's re-entry at 5886: the card and first
    tick at 5887, 40,000 us at 5888). The port draws the card, then that
    frame's own frontend draw (the lab's snapshot keeps the first present),
    and carries the card frame's delta into the next.
  - The cold entry ends in the draw at the clock's 151, pass 152; the ring
    is first drawn at 153 (above, `FUN_0042BA30`).
  - The game start's fly-out. The receding props sink by `(0x7000-clk)/64`
    and the root test rejects them once they leave the frame (above, under
    the fly clock): `multipc` takes its last words at 3024.
  - The game start's pass. `FUN_004942E0` skips the draw chain of the pass
    whose tick switched descriptors (3032), so the emblem does not advance
    there; that tick's depth-fade evolution still runs.
  The New Game path matches the lab the same way through frame 431 (Return at
  400; Intro2 loads at 432 in both). After a return from a demo world the
  emblem's sound falls on the lab's passes; Klaus's twitches part, as the
  stream does in the world.
- **The frontend after a game over.** `FUN_0044FFA0` calls `FUN_0044FEB0`
  in the pass that finds the last craft's wreck gone, and `FUN_004942E0`
  installs the frontend (`FUN_0042B230`) in that pass, drawing no world, so
  it is the init's pass and the card is the next (lab `g120-gameover`: the
  game over at 1479, the card at 1480, the menu's entry events at 1481). The
  port runs the init on the game-over frame; its frames from 1482, the
  ring's fly-in included, are the lab's pixel for pixel.
  - The fly-in's clock. `FUN_0042B230` leaves the fly clock (`0x004CB4E0`)
    at zero, so the card pass's `FUN_0043C7F0` takes nothing off it before
    the root's push arms 0x7000; the next pass takes 1,831 (its 40,000 us),
    then 915 a pass (lab `p138-fly`: 0 at the start of 1480, 0x7000 at
    1481, 26,841 at 1482, zero from 1512). The port arms the clock on the
    card pass's step in the same way.
    That pass also runs the first frontend frame's draw (the ring takes its
    words), but the card is what it leaves on screen: the menu's first
    visible frame is the next pass's (lab `p138-quick2`, pass 1316; the
    save menu's abort, pass 2061).
  - The rest of the game-over pass: `FUN_0042E980`'s sweep (`FUN_0042EA00`)
    frees every body whose type word `+0x58` is not 0 or 1, and `44FFA0`
    still runs the campaign selector (`FUN_0042DD10`) over that empty world,
    so the casualty row queues text `0xD4` and `FUN_00456960` (from
    `0042E074`; no `0x3E`, the body is gone). Its `FUN_00433E30` draws
    27,999 radar words (`FUN_0044A890` for each darkened cell) and 7 from
    `FUN_004337E0`'s subscribers (`FUN_00440950`'s queued `0x3E` requests).
    The port's game-over frame now removes the same bodies and runs the
    selector before the frontend init, matching the lab word for word
    through 1479.
  - The card's pass. `FUN_0044FEB0` frees no one-shot record (its only
    `FUN_0044C940` is the abort's, before those seven are queued), and the
    frontend draw (`FUN_0042B870`) runs the positional mixer
    (`FUN_0044C970`, `0044CC1C`) with the frontend camera (`0x4FEEE8`) after
    the world draw and before the menu's (`FUN_0042D030`). The first record,
    at (0x5980, −832, 0x3880) and rate 0x11006, starts at volume 0x89E8 and
    pan 0x1E82 (one word, `FUN_004958C0`); the other six are beyond 0x2000
    on an axis, and `FUN_0044C940` frees all seven (lab `g120-sndfe`). The
    port's teardown keeps the queued records, and its frontend draw mixes
    them through the frontend camera's viewport, matching the lab word for
    word through pass 1700. Idle demos ending, a key out of a world or
    Intro2 demo, and Quit from the pause menu reach the teardown with no
    record, so only a game over carries them.
- **The frontend after an abort.** Shift+Escape (`FUN_00455C90`, bound in
  play, under the progress map and in the in-game menus; the console's
  Start+Select) plays cue 3 (one word) and sets `+28D`; the mode's chain head
  (`FUN_0044FE20`) clears it and calls `FUN_0044FEB0` in the same pass.
  - In play (lab `g143-shift-rng`, abort at 1305): `FUN_0044FFA0` still
    runs. Klaus's walk takes `FUN_0042CEA0`'s command 1 (one word, plus the
    twitch divisor's when its sample's low five bits are 0 and the twitch
    phase is 0); with no body and no spare craft in the copied boot record,
    `FUN_0044FEB0` runs again and the selector queues text `0xD4` and
    `FUN_00456960`, whose radar and subscriber words come as after a game
    over. The pass draws 28,008 words, the card's 6, then 4 a pass.
  - From the pause menu, the save menu or the progress map (labs
    `g143-pause`, `g143-save`, `g143-map`): the pass draws the cue's word
    alone and installs the frontend with no menu or map tick or draw.
  - The card keeps the last world frame in play and the pause menu's frame
    from the pause menu; under the progress map and its save menu it keeps
    nothing and is drawn over black (labs `g143-shift` 1306, `g143-pause`
    1366, `g143-map` 2001, `g143-save` 2061).
  - No resume runs, so the pause's sound mask (`4F72D0` bit 8) stays set
    (lab `g143-pause-mask`, still 8 at 1400); the map's exit
    (`FUN_004556A0`) clears it (lab `g143-map-mask`).
  - Klaus is one actor throughout: the frontend keeps his phases, and a
    Klaus selected in the save menu keeps his place, so the card's visit
    takes command 1 with the whoosh `0x57` (6 words).
  - The port matches each lab's process word at every pass from the abort
    through the card and into the menu, and plain Escape still pauses (lab
    `g143-plain`). Its four cards are the labs' pixel for pixel, and so is
    the menu, its fly-in included.
- **Held: the demo world's stream.** The second demo's row word is drawn
  after 2,852 world ticks, so it is retail's only if every draw of the demo
  world is. From 3033 the port parts at once (the lab's idle run to 6450,
  `rng` logged with callers; the port's word per frame):
  - The world's construction (3033) draws 46,117 words in the lab and 46,116
    in the port. The radar's 45,898 (`0044A6B6`) and the 48 fish's
    `FUN_00425680` and `FUN_00424220` words match; the actors are built in
    another order (retail interleaves the Type18s and Type28s as authored, the
    port builds the four Type28s first); each Type28 draws three words in the
    lab (`FUN_00425680`, then `00406146` twice) and two in the port, and the
    port's other construction words (its Type111s and Type61s) come to 11
    against the lab's 8 lone `FUN_00425680` words.
  - The first tick (3034) draws 249 words in the lab, 128 of them from
    `FUN_00433530` at its end; the port drew 122 and had no such block (it
    now takes those 128 from the shared stream at its terrain draw).
  - Every later tick in the lab opens with `FUN_00412DA0`'s random gate, two
    words for each of 45 to 47 actors (`00412E44`, `00412E9D`), and the
    actors' own visits follow; the port's demo world draws from its owners
    in its own order (fish, ground actors, Defecate Virus) without that gate.
  Matching the second row needs the world's whole visit order in lockstep
  with retail's one process word, so the port's second and later demos keep
  their own rows.
- Mode 1 (`004DB224` written to 1 before the ring's pop): Intro2 loads at
  3033, the frontend's init is at 7336 and the next demo loads at 7868, in
  the lab and in the port; the last Intro2 frames (7330, 7334) are identical.
- Space at pass 3300 in world 11: no frame at 3300 or 3301 in either, and
  the frontend from 3303 in both.
- On the first pass after the frontend's init retail draws its load card
  (Klaus, "Loading" and the branding over the last presented frame, the
  world's emblem included); the port draws the same card there, on every
  frontend entry, and then the frame's first frontend draw (see
  [the frontend's card](LOADING_TRANSITIONS.md#the-frontends-card)). The
  card's pixels outside Klaus's edges and shading cover the same 35,000
  pixels as retail's; the world beneath is the last frame, unchanged.

**The demo player.** `FUN_00451AF0` builds it before any other body of the
world (before the gate helpers and the authored records). `FUN_004438A0`'s
request is the controller's: type 46, the controller's pose (the boot record
`0x004D0B30`: `(0x4D00, -500, 0x3A00)`, heading `0x4000`) and, at `+0x48`,
type 51's `+0x118` list (class 7 at weight 10, alternate class 25). The
context keeps that list, so `FUN_0040C690`'s reselection draws from it too.
The body has type 46's components (A, B, C, D, E, G, J, O) and draws seven
words: Sub-G's `FUN_0041B8C0`, Sub-A's `FUN_00420450`, the class selector,
then the Sub-G and Sub-A words of each B6C0 task's `FUN_00406070`. The
constructor's tail writes Sub-G `+0x41` from controller `+0x20C` (the Self
Righting word), the Sub-J capacity and Sub-O `+0x10/+0x14`; `FUN_00443560`
then moves it to the session record's position (the row's arrival) with the
record's velocity (zero), attitude (`0x4000`, 0, 0), health 40000 and active
weapon (selector 1, so Sub-E's method word is 1 until the first visit).

It flies as the class-7 flyers do (search, wander, chase, Aim And Fire), with
type 46's flight: its search range is type 46's zero (unbounded) with
capability mask 8, and so is its chase range; Sub-G's `FUN_0041B210` takes the
capability-1 branch (the lowest of five waved-surface probes, the height
attenuation skipped in phase 4 because `FUN_00456F10` returns the phase, then
the upward-speed divisor); Sub-G `+0x41` eases the pitch toward
`(word - 1) * 0x2800 / 15`. With Sub-O, `FUN_00401430` adds two target
corrections around the component dispatch: the first writes `0x8000` into
type 46's shared Sub-G `+0x1C` (the target limit) and adjusts Sub-G `+0x1E`,
then births the class-19 downwash (`FUN_00440E80`, strength 1000) from the
pose before Sub-G and advances the fan word Sub-O's `+0x0C` binds (model
variable 8); the second clears Sub-E's method word (runtime `+0x10`) and
restores it only when its result is below `elapsed / 500` and Sub-G `+0x3C`
is clear, so the craft fires only while lined up on its target. Both
corrections act only while the private record tracks a body (Chase, not
Wander). ADE0's Aim and Chase constructors each end in `FUN_00406070`, which
draws its Sub-G and Sub-A words before the same-pass Aim, once per
constructor; the port draws them in the handoff itself, as for every Sub-G
flyer.

`FUN_00451AF0` builds the craft before `FUN_0042E570` loads the world, so
`FUN_004104B0` finds no terrain map (the lab reads a null slot at the craft's
spawn on a cold start and again at the next demo) and marks it fully above
the surface without comparing it with the sea.

`FUN_004503C0`'s writes arm it on each visit; the first visit follows the
first world tick, so the first Aim fires the boot weapon. The type record
keeps the writes (cadence, gate mode 1, auxiliary command), so a later
demo's craft starts from the previous row's.

**Retail lab, row 0, 20-ms passes** (the row forced and the shared random
word seeded at the craft's construction, `0x8BBF572E`, and at the first tick,
where retail's draw pass has spent 129 more words on `FUN_00456AF0` and
`FUN_00433530`): the craft's position, velocity and attitude match the lab's
every tick through tick 8, and within one raw unit through tick 175 once its
view-detail bits are held as retail's (the port's phase-4 camera classifies it
coarse from the third tick, so its scheduler waits). They parted where
retail's craft kills its target, at a time when the port's craft could not
fire undrawn. Its transform-only pass (`FUN_0040A9F0` with Sub-G) now runs,
and that comparison has not been run again.

**Retail lab, row 10, cold start** (the row word written at pass 3032): the
craft's position, velocity and state match the lab's from tick 1, its random
words and the camera's first subject (the craft) with them; its position
matches exactly through tick 242 and its velocity to one raw unit, first at
tick 236 (Z). At tick 241 retail's craft goes coarse (the camera's next pick,
4741 ms after its first): `FUN_00412DA0` banks its elapsed in `+6C` (20000,
40000, 60000) and steps it with 80000, then 40000 and 20000. The port's
first coarse steps are 40000, 40000 and 80000.

`FUN_00433530` advances the terrain's infection motion by the frame-time word
`0x004D04E4`, not by the pass's step. The exe's data starts that word at
100000, and only `FUN_0044FE20`, the head of every world task list
(`004D0700/10/20`), writes it, with its pass's delta. A load pass still runs
the previous mode's list before the switch, so a world loaded from the
frontend draws its load frame with the stale word: on a cold start the
first demo's two advances take 1562 each, its selector refill falls at the
first of them, and the next one comes 210 passes later rather than 211. With
that word the cold demo of row 11 holds the craft and the random state with
the lab's through tick 766 (it parted at tick 195 before), and through 784
once ADE0 draws its constructor words
([ACTOR_TASK_PROGRAMS](ACTOR_TASK_PROGRAMS.md)). At tick 784 retail's
method-12 bolt from tick 761 hits the chasing Type30: `FUN_00424650` aims it
at the led point with no gravity lift, since `FUN_0044EA60` calls method 12
straight. At the end of tick 797 retail then births one more weather flake
(`FUN_0042DB70`'s shortfall counts fewer survivors): the port's downwash
debris fell under the meteor scatter's gravity onto bilinear ground, where
`FUN_004423C0` subtracts the whole gravity word `0x004DCEE0` and lands it on
`FUN_0043DB60`'s ground (bilinear only while drawn last frame). With that the
random stream holds draw for draw through tick 850, where a dying body kept
its randomized Sub-A speed: `FUN_00404120`'s tail writes target speed 1.
That holds through tick 1203, where the flyer family (types 14, 39, 41, 108)
take `FUN_00411AD0`'s static contacts in an ordinary world too, a finished
corpse keeping its style's null hooks. That holds through tick 1336, where a
body's death scatter spared its last attacker: `FUN_00416F90` follows `+60`
only for a body whose capability word `+64` has bit `0x40`, else the body owns
its death. That holds through tick 1794, the campaign abort, whose terrain
pass `FUN_00433E30` burns every cell holding an object of the active biome
(any kind but 8) through `FUN_004337E0` and its listeners (radar, crater),
repeats a kind-10 burn `word % 6` times, and redraws the radar pixel of each
cell it darkens. A fire trail's `FUN_0043F350` update births its child as
class 40 behind a class 38 and class 41 behind any other parent; with that,
the particle pool matches the lab's slot for slot (class, age, position)
through tick 2071 and the random stream draw for draw through tick 2052.
Past that, retail depends on memory it never writes. The body constructor
under `FUN_00438080` writes a new body's mass word `+B0` but leaves the word
`+B2` beside it as the heap left it, and the scheduler adds `+B2` to the mass
at the body's first callback and clears it afterwards. In one lab run 11 of
the 48 new bodies start with leftovers there (`0x0040`, `0x001A`, `0x2000`,
`0xF720`; `0x2000` is the high half of the lab heap's own addresses), and the
leftovers change with the lab's own hooks: one more hook in the same scenario
takes the type-39 Hive child born at tick 1997 from a full first lift to
none. With `0xF720` there, `FUN_0041B210` divides the child's first lift by a
mass of 63364 and adds nothing, where the port, which starts the word at 0,
adds 61 to the vertical speed. The child becomes the craft's pursuit target
at tick 2020, so the craft's aim point sits 28 higher in the port, its
steering (`FUN_0041F660`) turns 2 further and its climb control
(`FUN_0041A690`) pitches 33 further, and the random stream parts at tick
2053. With that run's three leftovers (the children born at ticks 1896, 1997
and 2098) placed in the port, the port holds the random stream, the particle
pool, the craft and the craft's `FUN_00411400` rating with that run through
tick 2175, its end; against a run whose leftover gives the full first lift,
the port holds the random stream through tick 2110.

`FUN_00411400` reads the camera context that `FUN_0040F350` fills from
`FUN_0040F3A0`'s spring eye and axes. The port passes the chase camera's own
words (the eye, and the up axis's Q31 Z at context `+28`) rather than its
rounded floating-point pose, whose `+28` word differed from the first tick;
they match the lab's context word for word until the simulation parts. The
opening reads the same context, so Intro2's draw, its hidden passes behind
Klaus and Klaus's own window also take the opening camera's spring words. On
the Intro2 and Level 1 lockstep runs the rounded pose's `+28` word differed on
most frames, but it never rated a body differently from the exact one.

With the people's `FUN_00411AD0` static phase and the fish's
[terrain and water phases](FISH_RUNTIME.md#terrain-and-water-contact), the
cold demo of row 10 holds the random words with the lab's draw for draw
through pass 3309 (tick 258, the end of the lab's run), the camera's second
pick at pass 3290 included. Without the fish's phases the walk at pass 3257
reached two class 45/46 embers before the water spray (`FUN_0043E8A0`): the
Zebrafish's entry burst at pass 3056 takes slots 191-194 in retail, and every
later allocation took other slots. The first fish to part is Type62
`04F40001` at pass 3090, whose X velocity turns back up in the port (62 to
72) where retail's keeps falling (51).

A demo after a played world builds the same craft: every return to the
frontend (`FUN_0044FEB0`) copies the boot record `0x004D0B30` back over the
session record and the controller.

**Damage and death.** An attached particle's hit lands under the flyer
custody (OpenV2K `acaa9a07`), and the craft's damage runs the player's
modifier `FUN_004484A0`; the scheduler parks only the damage paths that still
have no owner. Its
death is the player's own: the craft is the controller's body, so
`FUN_00410C10` reaches class 25's `FUN_00447280` with a controller (hold
drop, wreck burst, text `D9` at the boot record's zero lives, the 3000 ms
wreck), after which the session returns to the frontend in the game-over frame
(OpenV2K `ef0b54c2`).

Its fans turn only through the first correction's word; `FUN_00420920`'s fan
loop and Player Control's `FUN_00420A50` never run under class 7.

## Screen tree highlights (full tree in ../port/crates/v2k-game/data/menu_tree.json)

- **0x4C0CF8 = MAIN MENU RING** (flags 0xC4, 7 prop items): `player4`(start),
  `slopt`(save/load → 0x4C1740), `screenop`(Display → 0x4C14D0),
  `sfxopt`(Sounds → 0x4C12F0), `psjoypad`(Controls → 0x4C13D0),
  `optexit`(quit), `multipc`(Network → 0x4C11D0). Row group [3,0,4,7,7]
  (centered+ring, pos pt0, step pt4, window 7, count 7).
- 0x4C14D0 Display: Rendering/Resolution/Bilinear/Display/Active
  Camera/Targetter (groups [8,3,4,5,6]+[3,6,4,1,1] — typewriter list +
  centered prop). 0x4C12F0 Sounds: Sound, Ambient. 0x4C13D0 Controls:
  Absolute Mode, Sensitivity, Joystick, Self Righting (+hidden Vibration,
  flags=0), psjoypad prop.
- 0x4D1090 / 0x4D1190 = pause menus (Continue, Options, Mission Briefing,
  Player Status → 0x4C4FB0, Replay, Cheats → 0x4D0FE8, Quit → 0x4C4DD0).
- 0x4D0FE8 Cheats: Skip to %s World, Weapons → 0x4C4B48 (26 weapons,
  codes 0x3E7xx), Repairs, Cargo, Complete this/All Worlds, Disable All;
  every row's action, the codes and the selector are in [CHEATS.md](CHEATS.md).
- Settings bindings: +0x14 Rendering (FUN_0043CC70), +0x18 Bilinear,
  +0x1C Display window/fullscreen, +0x10 Resolution (max = display-mode
  count FUN_00493EB0). Packed ids: lo16 = label string id, value strings
  follow (Sound 46 → Off/On 47/48; Self Righting 42 → Off/Level/Angled
  43-45; Joystick 52 → Absolute/Relative 53/54).

### Display changes and the startup display search

Each Display callback (`FUN_0043CBF0` Resolution, `FUN_0043CC70` Rendering,
`FUN_0043CCA0` Bilinear, `FUN_0043CCD0` window/full screen) calls
`FUN_0043CC40` when its value changed. That passes `min(Resolution, 3)` to
`FUN_0044E0E0`, which releases the current display and starts one built from
the settings (`FUN_0042D2A0`). If the new display fails, it is freed and the
previous one started again; the menu value stays as chosen. On success
`FUN_00493A40` reloads the resolution tier's resources if the tier changed.
Alt+Enter (`FUN_0042D5D0`) stores `Full Screen = (Full Screen == 0)` and
rebuilds the display the same way.

`FUN_0042D2A0` copies the Section-5 record that the Resolution word selects
(width, height, 16 bpp) and adds the Rendering, Bilinear and Full Screen
words. `FUN_004A8D90` starts it:

- **In a Window** calls `IDirectDraw::SetCooperativeLevel(hwnd, DDSCL_NORMAL)`.
  It sizes the window's client area to the record at the window's current
  corner, then moves the frame into the work area (`SPI_GETWORKAREA`): first
  onto its right and bottom edges, then its left and top ones.
- **Full Screen** saves the window's style and rectangle, makes the window a
  `WS_POPUP` without caption or frame, then calls
  `SetCooperativeLevel(hwnd, 0x51)` (`FULLSCREEN | EXCLUSIVE | ALLOWMODEX`)
  and `SetDisplayMode(width, height, 16, 0, 0)` (vtable `+0x50`, `+0x54`).
  Retail full screen is therefore a real display-mode change to the selected
  record.

`FUN_00494720` starts the display again once the window is no longer minimized.

Startup instead runs `FUN_0044E2E0` -> `FUN_0042D340`. Beginning with the
saved values it tries every display mode (the Section-5 count), then the
other window mode, then the other renderer, then the other Bilinear value,
and keeps the first combination that starts; the settings then hold that
combination. Error `0xA08` shows `V2000 cannot run in the desktop. Trying
full screen...` (windowed) or `V2000 cannot run in this mode...` once.

The port's Display row adds Borderless after retail's In a Window (string 6)
and Full Screen (string 7). Its Resolution row lists sizes rather than the
four records; [colour depth and resolution](RENDER_PIPELINE.md#colour-depth-and-resolution)
gives the lists and the tier each size draws with. All sizes are physical
pixels: the process is per-monitor DPI aware.

- The settings keep retail's words: Full Screen is 0 for In a Window and 1 for
  both covering values, and Resolution holds the tier. Borderless and the
  exact size are port preferences in `port-config.json`. A saved port full
  screen from before Borderless existed (word 1, no Borderless preference)
  loads as Full Screen at its saved resolution.
- In a Window takes the client size and retail's work-area placement.
- Full Screen switches the window's display to the chosen mode through SDL,
  which picks the desktop's colour depth and refresh rate for it. The mode
  must be one the display reports, and a mode SDL would substitute is
  rejected. SDL restores the desktop mode when the game leaves Full Screen,
  exits, or loses focus; it minimizes the window then and sets the mode again
  when the window is restored.
- Borderless covers the window's desktop without changing its mode. Its
  Resolution row has the desktop's size as its only entry, so Left and Right
  only sound the limit; the saved resolution waits for the next mode.
- A change that cannot start restores the previous window, display mode and
  tier resources, and the setting stays as chosen, as in `FUN_0044E0E0`.
  Alt+Enter goes from In a Window to Full Screen and from either covering
  value to In a Window.

At startup the port follows `FUN_0042D340` from the saved choice. It tries
every Resolution entry of the saved Display value, beginning at the saved
size or the next listed one and wrapping, then does the same for the other
Display values in row order, wrapping as the incremented word does (after
Full Screen come Borderless, whose only entry is the desktop, then In a
Window). It keeps the first display
that starts. The settings hold it without being written: retail writes its
registry only from `FUN_00448CF0` (`FUN_00449140`, when a game is saved), and
the port's next settings save writes it. The renderer has already fallen back
by then, because only its backend can fail to start, and Bilinear never
changes the display. The port has no counterpart to error `0xA08` or its
messages.

The port's Rendering row offers Software (retail string 9) and OpenGL. The
retail Direct3D table is not ported, so the second value names the renderer
the port actually runs. A change replaces the renderer at once and keeps the
current one when the new backend cannot start, as `FUN_0044E0E0` does; the
port creates the replacement before dropping the old renderer, and opens its
window where the old one was (a full-screen game stays on its display). At startup
only the backend can fail, so OpenGL falls back to Software unless
`--renderer` forced a choice, and the backend that started is saved.

### Port Network screens

`0x4C11D0`, `0x4C1198`, `0x4C10F0` and `0x4C1160` run as retail's network
screens ([MULTIPLAYER.md](MULTIPLAYER.md#the-frontend)). The port fills the
one connection row with its own transport and inserts a port-owned address
prompt (screen id 1) between that row and the session list, standing in for
DirectPlay's TCP/IP dialog; the extracted screen JSON is unchanged. Keys 1-6
force the hosted arena on every frontend screen as retail's do, except while
the prompt takes typing; the port's quick-load on 1-3 stays, except on the
network screens.

### Complete frontend audit (runtime-confirmed 2026-07-17)

The independent 60-Hz captures `20260717-032247-complete-menu-audit` and
`20260717-032451-complete-menu-audit` bound the interactive settings paths as
well as the Load process-loss boundary:

- Across eight complete root↔submenu transitions (Display twice, Sounds once,
  and Load twice, including their returns where applicable), the first sampled
  nonzero fly clock reached the stack commit after 616.246–633.260 ms. The
  commit reset the clock to `0x7000`; the first sampled zero followed after
  633.051–633.669 ms. Those 60-Hz bounds include up to one sample of endpoint
  latency and agree with the statically recovered **626.4 ms per leg**.
- Bilinear changed `1→0` at 24,783.355 ms and `0→1` at 41,783.815 ms in
  the first capture, with Display still topmost and no fly/stack transition.
  It is a live setting mutation, not a screen transition. The static rasterizer
  audit proves the value has no render-path consumer; retail remains point
  sampled regardless of this menu value.
- The second capture traversed Sound through every integer `15↓0↑15`.
  The sampled DirectSound master was exactly `sound * 0x1111` for values 1–15
  (`0xFFFF` at 15) and zero at Off.
- Ambient independently traversed every integer `15↓0↑15` while the
  DirectSound master remained `0xFFFF`. Its magnitude does not scale effects;
  the static call-site evidence remains the basis for its zero/nonzero CD-music
  gate, and the frontend has no CD playback to change.
- Both Load attempts ended at the expected retail process-loss boundary. The
  first unreadable sample followed the final readable slot-screen sample by
  one 60-Hz interval (16.5–17.1 ms), and the inspector stopped about 0.5 s
  later by design. The later focused WinDbg capture
  `20260802-031147-load-shutdown-boundary.txt` proves that this is an orderly
  LaserLock authentication failure, not a fault or corrupt save: all mixed-mode
  MCI topology checks passed, the authentication pair failed, and retail
  cleared its run flag before successfully validating every `Slot00` record.
  This process loss is evidence about retail, **not behavior for the port to
  emulate**.

### Frontend Load sequence and slot count (runtime-confirmed 2026-07-17)

Selecting `slopt` from the root does not jump directly to the slot list. The
normal root-to-submenu fly first targets **0x4C1740**: after the 0.6264-second
fly-out commits, its `slopt`/`optionsh` access screen remains visible for the
complete 0.6264-second fly-in. Its item draw callback **FUN_0043B9A0** waits
for `0x004CB4E0 == 0`, probes the card state, then replaces the top screen
with **0x4C1D28** without another fly.

0x4C1D28's row group contains **15 rendered rows, but 14 playable save
slots**. Rows 0..13 have the selection callback and map through the probe table
to `Slot00`..`Slot13`. Row 14 takes `FUN_0043BB20`'s special branch, renders
resource string 80 (**"Used for game settings"**), and has no selection
callback in the extracted menu tree. It is an informational settings row, not
a `Slot14` file. This corrects both the old three-slot assumption and the later
interpretation of all 15 rows as game saves.

Neither list has a heading. `FUN_0043B9A0` is the only code that shows them:
row argument 0 replaces the access screen with the Load list 0x4C1D28,
argument 1 with the Save list **0x4C1F08**. Both records carry flag 0x10
(the optionsh panel) and no screen callback. The Load list's items are the
fifteen `FUN_0043BB20` rows and the slopt prop; the Save list's are the
fifteen rows only, with no prop. The port takes the prop and panel from
those records and draws no title; the lab's Load list at pass 900 (port
frame 1300) has none, and the port's frame matches it in that band.

For playable rows, `FUN_00448E70` classifies missing/unavailable (states 1/2),
corrupt (3), and header/state probe-valid (4) files. `FUN_0043BB20` draws
each row's number (`%d`, the row plus one), then in the name column (layout
point 9) nothing for states 0..2, the **"Corrupt"** resource string (79) for
state 3, and for state 4 the saved 32-byte name (`FUN_00449080`) with the
slot's rank in the rank column (point 10, `FUN_004490D0`). The probe keeps
that rank as the score `FUN_00456EF0` computes from the saved state: the
worlds saved in its 37 control words (`+0x1B4`, bit 0) plus its controller
byte `+0x126` (state `+0x14A`). `FUN_00456E50` names a score from global
strings 286..299 ("< 0>Absolute Beginner" .. "<90>Elite", ascending): the
last row whose number is at most the score, stopping at an equal one, or
"Error: No ranking" when none is; retail spells rank 40 "Competant". The
settings row draws string 80 in the name column. In the lab a save of the
Alpine world reads "3   Alpine   Trainee", as the port's row does. Every one
of the fourteen playable item records retains its selection callback and normal
enabled flag; missing and corrupt rows are selectable feedback targets, not
disabled menu items. Only the settings row lacks a callback.

`FUN_0043BFC0` re-probes on selection. States 1/2 play menu feedback sound 2
and remain on the list; state 3 plays sound 2 and enters retail feedback screen
`0x4C1890`; only state 4 calls `FUN_00448BD0` and continues the load. The port
preserves the selectable blank/corrupt rows and blocks every non-loadable row
with sound 2. It also exposes structurally readable but unsupported legacy
saves as **"Unsupported: <name>"** and blocks them the same way. Missing rows
stay on the list after sound 2. Corrupt, unsupported, and probe-valid but
tail-invalid rows now show the decoded **Access Failed** screen at `0x4C1890`;
frontend Select acknowledges it silently while Back plays sound 3, and both
restore the existing Load rows. A successful frontend Load dispatch is likewise
silent. The probe does not read the tail group; the full loader does. The port therefore requires
at least one CRC-valid header, state, and tail copy before a native row can
dispatch, and a tail-invalid file keeps the ordinary state-4 label while
remaining occupied and non-loadable.

Cancelling the frontend Load list is an ordinary stack return, not a synthetic
overlay dismissal. The port retains the access screen as the list's depth-2
owner; Back pops to depth 1, runs the normal 0.6264-second fly-out/fly-in, and
issues Intro Sequence command 1 so the ring and its front-end prop/background
return to their baseline state. Pause Save owns its list directly, so Back only
dismisses that overlay without popping the pause root. `FUN_0043BF30` routes a
probe-valid occupied Save row through decoded screen `0x4C1598` (**Overwrite
game?**, Yes/No); corrupt rows and empty rows advance directly to `0x4C17B0`
(**Saving game**). No or Back exits the Save flow. Yes authorizes the selected
write, which resolves to `0x4C1820` (**Game Saved**) or `0x4C1890` (**Access Failed**).
The campaign-map Save route writes its complete native checkpoint through
`SaveManager::write_checkpoint` to `SlotNN` directly beside the running port
executable. This portable placement adapter is independent of the data root,
working directory, and retail Save Path. Data-root, parent, `data-root/saves`,
and registry-selected originals remain read-only imports even when a row is
explicitly saved again. The [save storage policy](SAVE_AND_SETTINGS.md#native-save-scope-and-restoration-boundary-confirmed)
owns placement and retirement of same-directory portable shadows after success.
The portable compatibility API remains separate.
Both paths reject an occupied row without an explicit overwrite disposition.
Pause Select supplies sound 3 for confirmation and result actions; either
result acknowledgement returns to the pause root. The port's disk write
is synchronous, so the progress state is represented exactly but is not yet
guaranteed to remain visible for one rendered frame.

The exact eight-record framing, CRC fallback, logical-to-global `+12` mapping,
portable-JSON fallback, and payload contract live only in the authoritative
[native save format](FORMAT_DOCUMENTATION.md#save-file-format). Legacy
`data-root/saves/SlotNN` checkpoints remain loadable when no executable-directory
slot exists. Within those legacy imports, native checkpoints precede portable
JSON and direct/parent/registry native saves, including a corrupt checkpoint
that must not silently fall back to an older save. Executable-directory slots
have first precedence, and imported files are never migrated or deleted. Native player/controller, inventory, cargo
and campaign restoration and its remaining boundaries are documented in
[SAVE_AND_SETTINGS.md](SAVE_AND_SETTINGS.md#native-save-scope-and-restoration-boundary-confirmed).

The two independent 60-Hz audits `20260717-032247-complete-menu-audit` and
`20260717-032451-complete-menu-audit` both captured the access-screen boundary,
the zero-clock replacement, and the expected retail process loss after a Load
selection.

### Copy protection

The process loss after a retail Load selection comes from the game's copy
protection. The Rust port has no media or copy-protection checks.

The NoCD05 Alpine failure is a [short overlay read followed by an
error-dialog callback crash](RETAIL_DATA_INTEGRITY.md#nocd05-alpine-load-failure),
not a protection failure. Its missing-file text is stale CRT errno from EOF;
the requested file opens successfully.

## Other frontend and mode routines (STATIC)

### Frontend modes and the sheet

| Routine | Does |
| --- | --- |
| `FUN_00426F00` | from startup (`FUN_0044E2E0`): when `FUN_00426F80` allows it (always), routes through the menu (`FUN_0042A940`) unless `FUN_00438050` is non-zero, which would stage the attract sheet mode copied from `004C9840`; `FUN_00438050` always returns 0, so that mode, its draw chain and its key table `004C9810` never run |
| `FUN_0042ADC0` | switches the session to the frontend menu (`004CA7F8`) through `FUN_0042A9B0` |
| `FUN_0042AE50` | the intro movie mode's exit: when the movie ran (`004CA6C0`), stops and destroys it, closes its screen and restores the saved display device and screen (`004DB1D0`); then the common exit `FUN_0042AAC0`, and `004DB200` becomes 1 |
| `FUN_0042AAC0` | a mode's exit: frees its input set (`FUN_00471C10`) and releases its binding tables (`FUN_00429160`) |
| `FUN_0042D500` | builds the intro movie's display description from the settings: the mode string (`004FE628 +4BC` or `+4C0` by settings word `+10`), the five-word screen descriptor from `004FE634`, the settings bytes `+14`, `+18` and `+1C`, and flag `+12` when either of the last two is zero; it then opens and closes the named file (`FUN_004B3C00`, `FUN_004B3B10`) |
| `FUN_00426200` | the options menu's accept: shows HUD sprite 3 and, when the language word changed, reloads overlays 4, 5 and 12 and the HUD set for the new language, then returns to the menu (`FUN_0042A940`) |
| `FUN_00426E60` | the sheet mode's update: advances the clock `004DB0CC` and the ripple's two spring words (`004DB0C8`, kept to 16 bits, and the decaying `004DB0C0`), and after 30 s (`004DB0C4`) returns to the menu (`FUN_0042A940`) |
| `FUN_00426680` | draws the frontend's rippling sheet as flat strips through `FUN_0047A960`, unrolling it in three phases and shaping each corner with `FUN_00426890`, until the draw call fails |
| `FUN_00426890` | maps a point of the 160-by-104 sheet to the screen at the given depth, with a travelling sine ripple from the clock `004DB0CC` |
| `FUN_004269D0` | the same sheet textured with a sprite from the table at `004FE62C +0x1414`, through `FUN_0047AAE0` |
| `FUN_00426CB0` | the textured counterpart of `FUN_00426890`, also giving each corner's texture coordinates |
| `FUN_0042BF20` | builds the frontend craft's Primary through `FUN_00401020` (record `FUN_0042BFD0`, tick `FUN_0042C090`, destructor `FUN_0042C050`), seeds Sub-K variable 2 from `004DB218` and sets `004DB210` |
| `FUN_0042C610` | poses the frontend craft: the folded rest angles (`FUN_0042C660`), the idle sway (`FUN_0042C710`, gain 100) and, while a click pose runs, that pose with a gain that falls over 48 steps |

### In-game modes

The descriptors are the 14-dword mode descriptors of Layer 1 above; `0x4D0A68`
is the full-screen map and `0x4D0A30` the predecessor descriptor.

| Routine | Does |
| --- | --- |
| `FUN_004559E0` | installs a mode's binding sets: a fresh input list at `+4`, the given table registered at `+8` (`FUN_00428F70`, `FUN_00429100`) with the global set `004FED00`, optionally a second table at `+68`, then the mode's binding set replaced (`FUN_00494530`); a failure frees what it made |
| `FUN_00455990` | a mode's exit handler: frees the mode's input set and scene object and, when the session's `+297` is set, queues menu command 1 (`FUN_0042CEA0`) and runs `FUN_0042CEB0(1)`; clears `+297` |
| `FUN_004532E0` | the exit handler of mode descriptor `0x4D0918`: clears the session's `+2AC` and, unless its phase (`+296`) is 1, 2 or 4, stores the player's body handle at `+2A8` (`FUN_00443AC0`) |
| `FUN_00453AD0` | the preceding step of mode descriptor `0x4D0950` (chain `0x4D0848`): when `FUN_00428C10` counts no device and the phase is above 4, opens screen `0x4C5008` (`FUN_0043A960`) and runs `FUN_004513E0`; then clears the block at `004FE820` (`FUN_004383D0`) |
| `FUN_00453B20` | the exit handler of mode descriptor `0x4D0950`: drops the references `004F71C0` and `004F71C8`, frees the mode's input set and scene object (and the second scene object `+68` when the phase is above 4), and clears `004F718C` and `004F7190` |
| `FUN_00453D40` | the final card's text, a step of the primary chain `0x4D0728`: during the opening (phase below 3, `+28E` clear) after tick 4000, types strings 550 and 551 (`FUN_00452790`) on the mode's record, timed from that tick |
| `FUN_00453EE0` | the exit handler of the predecessor descriptor `0x4D0A30`: clears the final-card state `+28A` and mask bit 0x20 (`FUN_0044F400`), stops the music (`FUN_00456BA0`), records the current world index (`+2B4`) and `+34` (`+2B8`); unless `+28E` is set, frees every particle (`FUN_00441B10`) and removes the world's entities (`FUN_0042E980`); unless `+292` is set, removes them through `FUN_0042E960`, which also sets the world's level `+C4` to `+34` |
| `FUN_0044FD60` | an in-game event handler (from the dispatcher `FUN_0044FCD0`): for the event the session names at `+4`, clears `+289` and returns to the menu (`FUN_0042A940`); for any other, switches to the results mode from the table `0x4D0DA0`, indexed by the session's `+268`, whether `+260` is positive, and the network flag `004FE60C` |
| `FUN_004514A0` | a presentation step of the results chains `0x4D0768` and `0x4D080C`: draws the screen (`FUN_0043AA40`) and, when `FUN_00428C10` counts no device, string 132 as one line at the layout's lower left |
| `FUN_00451580` | the exit handler of mode descriptor `0x4D09F8`: frees the mode's input set (`FUN_00471C10`, `+4`) and scene object (`FUN_00429160`, `+8`), clears `004F718C` and `004F7190`, hands the Self Righting setting to the controller (`FUN_00448450`), and runs the music poll (`FUN_00456A00`) |
| `FUN_00453F70` | the init handler of the map descriptor `0x4D0A68`: clears the map's frame count (`004F72EC`), sets mask bit 2 (`FUN_0044F3E0`), pauses the music (`FUN_00456AC0`), sets the application word (`FUN_00494050`, the mode's `+C`) and, when that succeeds, installs the map's binding set `0x4C4730` (`FUN_004559E0`) |
| `FUN_004542E0` | the map descriptor's tick: the display-surface upkeep (`FUN_00428D00`), forcing a clear to colour entry 85 during the map's first two frames (`004F72EC` 1 and 2) |
| `FUN_00454330` | the exit handler of the map descriptor: frees the mode's input set and scene object, restores the application word (`FUN_00494050`, the mode's `+8`), runs the music poll (`FUN_00456A00`) and clears mask bit 2 (`FUN_0044F400`) |

### Suspended game

A window that goes inactive in play suspends the game. The in-play mode's
deactivate hook `FUN_004513E0` raises the pause count (`FUN_0044F600`), and
event 5 picks from the table `0x4D0DA0` the suspended mode `0x4D09C0`, whose
entry `FUN_00451390` pauses the CD track (`FUN_00456AC0`) and opens the
suspended screen `0x4C5008`: the pause menu's frame with the single row
"Suspended" (global string 122). It installs no keys. Both suspended modes
(`0x4D09C0`, `0x4D0988`) share the pause mode's (`0x4D09F8`) update
(`0x4D0850`, `FUN_00451480`) and draw list (`0x4D0768`), so the world and
HUD under the screen are drawn live each pass, as under the pause, and the
frame loop keeps running while the window is inactive. The deactivating pass
installs the mode and already draws that list with the screen's first frame,
without a tick (lab `g131-suspend`, pass 1300). The same hooks stay in place (`FUN_004513E0`, `FUN_00451400`); its
exit `FUN_00451550` clears them and runs the music poll (`FUN_00456A00`).
Mode `0x4D0988`, with the same handlers, is the table's pick for an
inactive window with no pause count.

`FUN_00451400`, the activate hook, flushes the menu's pending step
(`FUN_0043C7F0`) and pops the top screen (`FUN_0043A9A0`). As the root, the
suspended screen flies out over `0x7000` first (`FUN_0043A8E0`); then its
callback `FUN_00450E40` runs the resume `FUN_004512E0`, which ends the pause,
returns the in-play mode and sets the half-second fire lockout
([controls](CONTROLS.md#in-play-callbacks)). Deactivating over the pause
menu stacks the suspended screen on it at once; activating pops it at once,
the resume only lowers the count, and the pause menu shows again with its
typewriter restarted. The retail lab shows all of it: play stops on the
deactivating pass, the screen flies in, and play resumes 32 passes (640 ms)
after the activation; over the pause menu play stays stopped and the menu
returns on the next frame. The activation's pass there presents nothing:
the resume returns the pause mode inside that pass's update. Both hooks'
push and pop land after the pass's menu step (`FUN_0043C7F0`), so the
typewriter clock DCEC4 ends that pass at 0 while DCEC8 counts on (lab
`g131-typewriter`). The port matches these runs word for word (`g131-suspend`
and `g131-suspend-pause`, passes 1290 to 1599) and pixel for pixel at every
captured pass (`g131-suspend-shots`: 1299 to 1532; `g131-suspend-pause`:
1399 to 1560).

One retail lock is not reproduced: a deactivation during the pause menu's
closing fly-out is ignored by the screen stack (`FUN_0043A960` takes no push
while a pop waits), and once the fly-out ends retail sits in the suspended
mode with no screen and no keys. The port logs it and resumes play.

The pause menu's keys (`0x4C4360`, set `0x4C45B0`): arrows, Return and
Shift+Escape as in [controls](CONTROLS.md#every-binding-set), Escape
`FUN_004564B0` (cue 3 and a pop; at the root that pop flies out and
resumes, as Continue does) and P `FUN_004564A0`, which `FUN_0043A9F0`
turns into the whole stack's collapse: the depth goes to 1 and the root
pops silently with its fly-out, then play resumes. The lab measures 32
passes from either key to play. The same table serves the progress map's
save menu (`FUN_004557D0`), where P pops `0x4D1090` into `FUN_00450E60`
without Continue's `+297`, and Klaus takes the screen back to the map.

### Progress map

In phase 5 every world exit (`+290`) goes through Klaus. Descriptor
`4D0A30`'s entry `FUN_00453BA0` runs `FUN_00453C20`: the class-1 proxy on
the player, at rest, and Klaus's closing command 3 over the world; its tick
`FUN_00453E00` waits for Klaus (`FUN_0042D210`) and switches to the map
`4D0AA0`. The map's entry `FUN_00454EE0` sets pause mask 8, loads overlay 51
and, unless `+292` (Replay this World) is set, queues Klaus's command 2 with
one actor visit (`FUN_00454FA0`); with `+28E` it goes straight to the load.
Space (`FUN_00455CC0`) and S (`FUN_00455CF0`, which also sets `+28B`) play
sound 3 and set `+294`. The map's tick `FUN_004555A0` leaves at once with
`+292` or `+28E`; with `+294` it runs `FUN_00453C20` again, waits for Klaus
and switches to the load `4D0918`, or with `+28B` to the save menu
`4D0AD8`. Its exit `FUN_004556A0` takes the entry snapshot unless `+292`.
The save menu's entry `FUN_004557D0` gives Klaus command 4 and opens
`0x4D1090`; its tick `FUN_004558A0` loads the next world once Continue set
`+297`, and after P (or Escape at the root, which clears `+28B` through
`FUN_00450E60`) gives Klaus command 1 and returns to the map after 1000 ms.

The map has no world under it: after its entry the live list holds only
Klaus and the camera proxy, and its list (`4D07E8`) has no terrain or sky
callback (`FUN_00453570` only sets up the view). The list resets the
primitive queue (`FUN_0042AA40`), queues the actors (`FUN_00453760`), starts
the scene (`FUN_0042AA80`), draws the map's links, nodes and labels and then
the prompt ("Press S to Save, Space to Continue", global string 25)
straight through the device (`FUN_00454390`), and only then drains the queue
(`FUN_0042AA90`). Klaus's iris is opaque, so he covers the map and the
prompt alike: the map shows only while he is open. The save menu's list
(`4D0810`) drains Klaus, then queues and drains the menu over him. The
loading card is drawn over him too (`FUN_0042AF00` drains Klaus first).

The map's nodes come from the 37 campaign words (`FUN_00454FF0`): a world
shows once bit 4 is set (`FUN_0042EDA0`), with bit 1 (saved) as well, and
the session's next world (`+34`) blinks whatever its bits. Bit 4 is set on
the current slot by every world install (`FUN_0042E570`, before its time
trophy check), so each world played shows from the next map on. A world
without a time limit also claims its time trophy there (bit 8), which draws
sprite 532 beside the node. The lab's Cheats skip from world 1 to 2 shows
both: world 1 with bits `0x0C` (written at the load, `0042E6BD` then
`0042ED73`), world 2 blinking. The port set bit 8 but not bit 4, so a
played world never showed until saved, after a skip and an ordinary route
alike. The prompt is centred as `(width - text width) / 2`, one signed
division (both `FUN_00454390` and `FUN_00452790`).

Each switch above selects the next descriptor, whose entry runs on the next
frame with its first tick. `FUN_00453E00` checks Klaus after the leg's
visit (`FUN_00450C00`) in the same frame; `FUN_004555A0` checks before its
own visit. The Cheats selector's `+28C` dispatches event 2 at the end of its
own `FUN_0044FFA0` visit, a frame before an ordinary route's `+290` would.

The retail lab (Cheats Skip to World at 1548, 20-ms passes, Klaus's state
block at `[004DB214]` and the session flags dumped every pass): Klaus's
command 3 is queued at 1549 and first runs at 1550; his morph reaches zero
in 1602; the map's entry and first visit run in 1603 (morph 1250 at 1604),
so Klaus covers the map while he opens. Space or S at 1620 queues command 3,
whose first callback shows the full open pose: the map and prompt appear at
1620 and are covered again from 1629 as the iris closes, with Klaus's tip
rising from the bottom from 1631. His morph is zero after 1672; in 1673 the
map switches, and the next world loads at 1674 (with Space at 1608 instead:
the map and prompt at 1608 to 1616, the load at 1662). Nothing of the map
or its prompt shows during the load, the glide or play. After S: the save
menu's entry at 1674 (command 4, phase 626 at 1675), P at 1720, the root's
fly-out ending in 1751 with command 1, the return clock reaching 1001 in
1801 and the map's entry in 1802 (morph 2500 at 1804); Klaus is hidden
again from 1856.

The port runs the same legs (`campaign_map.rs`, `ClosingSceneDestination::ProgressMap`):
the exit leg as for phase 3, Klaus over the map and its save menu, and
Klaus carried into the next world's opening. With the lab's keys at 20-ms
steps its Klaus morph and phase match every pass above, and its frames
match the lab's at 1720, 1740, 1770 and 1810 to 1850.

Three presentation details, from lab snapshots at 640x480:

- A pass whose tick switches descriptors draws nothing: `FUN_00456680`
  stages the next descriptor (`FUN_004942C0` sets the mode's pending
  word) and `FUN_004942E0` skips the draw chain while it is pending. The
  leg's switch to the map (1602), the map's switch to the load or the save
  menu (1673) and the save menu's return to the map (1801) present nothing;
  the next pass, with the new descriptor's entry and first tick, presents.
  The save menu's first pass shows Klaus over black (the menu is still far
  out on its fly-in). `FUN_004557D0` pushes `0x4D1090` with `FUN_0043A960`
  from an empty stack on the switch pass, which only marks the push
  (`0x004DCED0`); the first `FUN_004558A0`'s `FUN_0043C7F0` finds the clock
  at zero, pushes the screen and arms `0x7000` after its step, so that pass
  draws the full clock (the lab: `0x7000` at 1674, zero at 1706). Escape's
  pass in a world runs a `FUN_0043C7F0` after the push, so the pause menu's
  first drawn pass already shows `0x6C6D` (the lab: Escape at 1100, `0x6C6D`
  drawn at 1101). Every exit leg (`4D0A30`) switches this way: its
  update `FUN_00453E00` runs after the world callbacks' Klaus visit
  (`FUN_00450C00`) in the same pass, so it switches on the pass whose visit
  closes him. After Intro2 the lab's leg switches at 853 (no snapshot), the
  first world loads at 854 and its card shows Klaus and "Loading"
  ([loading card](LOADING_TRANSITIONS.md#loading-screen-display-fun_0042b040)).
- The map's blink clock (session `+270`, `FUN_00454460` blinks the current
  slot on odd `+270 / 100`) is advanced by `FUN_0044FE20`, the one callback
  of the map's world callback set (`004D0720`, installed by `FUN_00494050`
  from session word 3). The world callbacks run before the mode pump stages
  a switch, so on the map's first pass `44FE20` adds to the leg's value and
  the entry `FUN_00454EE0` then zeroes it: the first frame draws 0, each
  later one 20 more at 20-ms passes (a lab watch on `+270`: written at
  `0044FE59` every pass, and by `00454F00` once at 1603). The port advances
  the map clock before the entry, so its blink frames match the lab's.
- The prompt (`FUN_00454390`) draws in font 0 of `004FE630`, the green one;
  the world's messages (`FUN_00452790`) use font 1, the yellow one.
- Klaus is pinned to the camera at his private view position: `0042BFB9`
  gives the entity transform his Y offset plus 0x40, at his Z. His Y offset
  moves him in view space, so the shift on screen follows his depth.

Klaus's twitch
divisor starts from a fresh shell's, as the existing exit legs do. The
map's tick resets the eye's springs and runs ED10 over the proxy with the
world's terrain, the save menu's runs it on without a reset, and both draw
Klaus as a world frame ([Klaus over a world](RENDER_PIPELINE.md#entity-model-visibility)).

| Routine | Does |
| --- | --- |
| `FUN_00454C00` | the progress map's point transform (from `FUN_00454520`): rotates (x, y) by a Q15 sine and cosine and scales each axis by the screen's scale (`004FE620`) over 256 |
| `FUN_00455430` | finds a world's node in the progress map's node list (`004FE600`, built by `FUN_00454FF0`), returning the link before it |
| `FUN_00455460` | finds the progress map's route between two worlds in either direction, searching each node's link list (`+14`) for a link whose ends (`+10`, `+14`) carry the two world numbers |

### Network screen

| Routine | Does |
| --- | --- |
| `FUN_0043D0E0` | the Network screen's entry: clears its lists (`FUN_0043D1B0`, `FUN_0043D070`) and enumerates the DirectPlay service providers (`FUN_0046C8C0`) through `FUN_0043D110` |
| `FUN_0043D110` | the service-provider callback: copies each provider's name (`004DCA68`, 0x44 bytes apart) and connection (`004DCAA8`), shows its row (`004CB2F8`, 0x1C bytes apart: flag 4 set, 8 clear), and stops after six (code `0x100`) |
| `FUN_0043D210` | a Network row's draw (`0x4C10D8`): records the local name (`FUN_00439010`) and drains the inbound queue (`FUN_004695E0`) every frame; once its text has typed on (reveal `0x7FFF`) and the local slot is known (`004F7378`), gives every entity a handle under it (`FUN_00410BB0`) and sets `004DCEAC` to 1; then draws its string |
| `FUN_0043CD50` | the Network screen's Host item, on selection: checks the disc as the game start does (the track fingerprint, plus `FUN_004B3474` equal to three times `FUN_004B335D`) and quits to the desktop when it fails; then hosts a session named after the computer (`FUN_0046CB50`; a failure plays menu sound 2), gives every entity a handle under the local slot (`FUN_00410BB0`), resets the multiplayer state (`FUN_00439290`) and raises code `0xC02` |
| `FUN_0043D0A0` | the Host item's draw: its string (`004FE628` by id) through `FUN_0043B1C0` |

### Save write, cheats and status rows

| Routine | Does |
| --- | --- |
| `FUN_0043BA50` | the save write that `FUN_0043B9A0` runs once the **Saving game** screen has flown in: `FUN_00449110` always returns 2, so its branches to `0x4C19E0` and `0x4C1660` never run; inside an error scope it writes slot `004CB3F8` (`FUN_00448CF0`) and replaces the screen with **Game Saved** (`0x4C1820`); an error plays menu sound 2 and replaces it with `0x4C1900` for code `0xA404`, else with **Access Failed** (`0x4C1890`) |
| `FUN_00450D70` | the Cheats world selector's callback: left and right step the world number (`004D04E0`) between 1 and the maximum, skipping 13, 15, 16, 17, 29 and 32, with menu sound 1 (sound 0 at a limit); selecting plays sound 3, sets session `+28C`, clears the fly clocks (`FUN_0043C7D0`) and runs Skip to World (`FUN_004512E0`) |
| `FUN_00450E80` | the Cheats world selector's draw: string 138 formatted with the world's name, string 152 + the world number (string 127 when absent) |
| `FUN_00450EF0` | the progress map save menu's Save Game row (`0x4D1090`): `%s: %s %s` with its label, the session's text at `+14` (`FUN_00456C10`) and the rank (`FUN_00456E20`, the name of `FUN_00456EF0`'s score over a fresh controller snapshot and the world's control words); nothing without a session. Session `+14` is the name `FUN_00451FB0` writes at each world load and at the map's exit, there the destination's; in the port it is the map checkpoint's name |
| `FUN_004561A0` | "Replay this World?" (`0x4C4E78`) Yes: menu sound 3, the menu emptied at once (`FUN_0043C7D0`) and play resumed (`FUN_004512E0`), then the session restored from the entry snapshot (`FUN_00448E50`, `FUN_0042ECC0`, `FUN_00443560`, the cheats again through `FUN_0044F830`), `+292` set and `+290` leaving the world. Klaus closes over it (`4D0A30`), the map's first tick leaves at once for `+292` (`FUN_004555A0`) and the snapshot's world loads with Klaus opening over it; the hint history is kept. The snapshot is the one `FUN_00448E30` copied at the last map exit, the New Game or the loaded save; a New Game's restores the first world as it began, without cheats. The map's pass with `+292` still visits Klaus (`FUN_004555A0` stages the load, then visits) and draws nothing, so the load comes a pass after the leg's switch: Yes at 1640 in the lab, the leg's switch at 1694 (no frame), the map's pass at 1695 (no frame), the load and its card at 1696; the port matches each pass |

## Decompilation artifacts & tools

| File | Contents | Tool |
|------|----------|------|
| `menu_system.c` | 189 fns: settings/action cluster | `tools/ghidra_decompile_menu.py` |
| `menu_mode_handlers.c` | 204 fns: mode-descriptor handlers | `tools/ghidra_decompile_mode_handlers.py` |
| `menu_nav.c` | 88 fns: navigation/item cluster | `tools/ghidra_decompile_menu_nav.py` |
| `menu_item_callbacks.c` | 119 fns: draw/select callbacks | `tools/ghidra_decompile_menu_callbacks.py` |
| `../port/crates/v2k-game/data/menu_tree.json` | 34 screens, labeled items | `tools/extract_menu_tree.py` |
| `reference/menu_mode_descriptors.json` | mode descriptors | `tools/menu_mode_descriptors.py` |
| `reference/menu_render_pass.json` | screen records, layout points, fonts, ctx template, bg table, camera clamps | `tools/menu_re_render_dump.py` (2026-07-05) |
| `v2k-extract sounds` output | canonical 110-slot pool and 52 regenerable WAVs; menu call-site analysis is recorded above | shared Rust runtime/export pipeline |
| (scene .data dumps) | tick divisor, fog clamps, bg table, world contexts, behavior entries | `tools/menu_re_scene_dump.py` (2026-07-05) |
| (key tables) | 0x4C05A0 main, 0x4C439C results, joystick tables | `tools/menu_re_keytable.py` (2026-07-05) |

## Remaining open questions (none port-blocking)

1. (Answered: mode 2 is New Game, 1 the idle Intro2, 4 the attract world,
   whose player runs type 51's class 7; see the attract demo above.)
2. Process-global RNG ownership for remaining world sound wrappers. Klaus's
   callback cadence and immediate whoosh alias ordering are implemented; other
   sounds must also resolve at their native call boundary.
3. How >640-wide modes scale the layout points (explicit compensation exists
   only for the billboard quad; needs a runtime check).
4. Exact name-entry editing behavior in `FUN_004494A0`; ordinary saved-name
   rendering, the `"%s\Slot%02d"` path, playable-row mapping, Load cancellation,
   and the occupied-slot confirmation/result screens are resolved above.
