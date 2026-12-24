---
number: 732
title: Skeith of Japanese Vol. 1 and his camera
date: 2026-12-24
area: battle, volumes, test
files: crates/piney-battle/src/boss/skeith.rs, crates/piney-battle/src/boss/cam.rs, tools/test_battle_boss_rs.py, tools/test_bosscam_rs.py, tools/test_boss_effect_rs.py
took: 25m
---

# 732. Skeith of Japanese Vol. 1 and his camera

Skeith is the only boss of Japan's Vol. 1, and he now fights there by his own
rules, under his own camera. The code of the later bosses is on the disc and
nothing reaches it, so nothing of it was ported. That closes the fights of Vol.
1; the menus are next. The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md#skeith).

## What a player would see

- No bars and no name over his magic, and no shake from his wave.
- His Data Drain starts at once, where America waits 45 frames.
- Kite's Data Drain leaves him a tenth of his HP the moment it lands. America
  gives him 4500 after the scene.
- The camera swings round to him from wherever it was; America's starts out
  behind Kite in line with him. In schemes 0 and 1 L1 brings it near, not R2.

His acts, their tables and clips, his picture and his effects are America's.

## Two things in the original

`ccBossCam::CamMain` (INFJ gcmn 0x004373e0) reads its own heading back from the
camera list each frame (`cameraGetRot(r, 2)`), where America keeps it and adds
to it. It writes the turned heading back to `deg`, which nothing reads after.
The port keeps it so that the harness can compare the member.

`ccBossEffDead::Draw` (INFJ gcmn 0x0043e230) waits for `endFlag` (+0xf1) of its
last particle generator. `ccParticleCtrl::Main` (0x001b8ba0) sees the same flag
and frees the generator, so the effect reads freed memory and ends only because
nothing has written there yet. America asks `ccCheckParticleGenerator` whether
the generator is still listed. The port ends the effect with the generator on
both.

## Checks

On `infection-jp`, against the running program:

- `tools/test_battle_boss_rs.py`: its 6 cases, the blur, the effects' lives and
  250 random fights, every frame the same. In the first 60 of those (58,232
  frames) he drains in 51, casts in 34, sends the wave in 33 and dies in 16.
- `tools/test_bosscam_rs.py`: the four schemes and the long chase. Its sway is
  skipped: that camera has none.
- `tools/test_boss_effect_rs.py`: his six effects, his magic as a whole and the
  trails. Gorre's flash is skipped: nothing there makes it.

The offsets come from the disc's debug types (`volume.member`). `ccBoss` lost
`targetPosP` and the two reserved forbids, `ccBossCam` its `InitLock` and its
sway, the effect manager its cinema, and an effect two words of its base.

On the four American discs the camera, the fights and the effects still
match, and so does every other boss on its own disc.

`test_bosscam_rs.py` needed `world_probe` and did not build it: it had always run
after a harness that does. It builds it now.

**Still unknown:** nothing.
