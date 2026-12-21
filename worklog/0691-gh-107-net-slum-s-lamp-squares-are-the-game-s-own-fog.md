---
number: 691
title: GH 107: Net Slum's lamp squares are the game's own fog
date: 2026-12-21
area: render, world, volumes
files: crates/piney-world/src/town/lia_fail.rs, plans/modern.md
started: 2026-12-21T08:35:56-07:00
took: 6m
---

# 691. GH 107: Net Slum's lamp squares are the game's own fog

GH 107 (Quarantine, "Lights in Net Slum have the square outline visible")
shows the street lamps' glows in Net Slum as light blue squares, faint
near the camera and plain further off. The port draws what the game
draws. The square comes from the game's own fog and blend.

## Which town and which piece

Net Slum is `game.town` 4: event 301 (QUA) has Helba warp the party
("Net Slum?") and block 8 runs `scene area=0 town=4`. The port's module
is `town/lia_fail.rs` (`ROOTTOWN05`, file `town05`, new in Outbreak),
named from `townNameTbl`. Note that `town/relic_city.rs` (`game.town` 5,
`town06`) is a different, wooded town, so the golden `town5-qua` shots
do not show Net Slum. The golden `town4-out` shot 0 shows the same
square on Outbreak.

The lamps' glows are the town's 19 `EFF_se1_1ef1` sprites at the omni
points. OUT gcmn 0x0043cf84 makes each with `ccEff::Init(chunk, 1)`.
`Init` (INF SLUS_202.67:0x0013ba20) stores PRIM as `fogSw << 5 | 0x54`,
so PRIM.FGE is set. Nothing in the constructor (0x0043c5e0) or `Draw`
(0x0043e8e0, two `ccEff::Draw(pos, pattern)` calls) clears it. Every
`STATICMODEL` row of the town is drawn with plain `Draw` too.

## Why the square shows

`TEX_sr5eff1` (128x128, PSMT8, a 32-bit CLUT) has alpha 0x80 on every
texel. The glow is the middle. The border is black (0,0,0) at full
alpha. The CLUT is CT32, so TEXA.AEM cannot make black transparent. The
alpha test's reference (0x70) passes every texel. The sprite blends
additively. `mc_DrawEff` (VU1 0x595, docs/engine/effects.md) writes the
GS FOG register from the centre's w:
`clamp(fogB + fogA * w, fMin, fMax)`. The town's
`SetFog(1500, 10000, 0, 75, 0x00f0c080)` gives F 255 up to 1500 and 63
from 10000. The GS mixes the fog before the blend. A distant glow's
black border therefore becomes up to 75% of 0x80c0f0, which is added to
the scene: the square. Near the camera F is 255 and the border stays
black. This matches the report's picture: the near lamp is clean and
the far one is boxed. Worklog [[231]] fixed a square of the same kind,
but there the gate had `SetFogSw(0)` and the port had missed it. Here
the game keeps the fog on.

Nothing in the port changes. The module doc now says this, and
plans/modern.md lists an opt-in "glows without fog" for the modern
renderer. Classic keeps the original look.

**Still unknown:** nothing. The claim rests on the code above (FGE set,
FOG written by `mc_DrawEff`, a CT32 CLUT with opaque black); no capture
from a PS2 was taken.
