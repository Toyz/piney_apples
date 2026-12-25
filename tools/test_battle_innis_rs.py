#!/usr/bin/env python3
"""crates/piney-battle's Innis (src/boss/innis.rs) against Mutation's boss02.cpp
and BreakMirror.cpp run natively in the Rust VU0 machine (tools/eemu_rs.so).

PINEY_VOLUME=mutation is required: Innis is Mutation's, and the port plays
Mutation with Mutation's code. The stripped executable's functions are
found through the carried names (tools/image.py, SLUS_205.62.syms).

A case lays a party of one to three members out on the command lists
(tools/test_battle_rs.py's scene), builds Innis with the game's own
constructor (ccBoss02::ccBoss02, MUT gcmn 0x004942c0, with its three
ccBoss02Slave and their BreakMirror) at BOSS, and runs ccBoss02::Main
(0x00495d50) frame after frame, with ccBossEffManager::Draw's pass over the
effects before each, scripted affects on the boss between frames (Kite's
hits, the protect gauge and its break, the drain's 13 and 21) and the
menu's type changing. The same case goes to battle_probe's `innis`
request, and every frame is compared: the acts, the action words and
Innis's own members, the movement and position, the target, HP and
protect gauge, the flags, the animations, the three images (their acts,
places, turns, flights and mirrors), the effects' slots, the blur's
colour, the party's HP and hold, the calls (sounds, flashes, cinema,
stage, particles, skills, fly fonts, hit marks, the shield), the menu's
words, camID, the three cameras, the shake's slots and the boss camera,
newlib's rand() and ccRand's index.

What is not the game's here:
- The party's affects are off (affectFunc 0): the boss's hits and holds
  are compared by what EntryAffect stores, not their damage.
- The boss's files: GetCCSAdrs, GetChunkAdrsF and the clumps are stand-ins;
  ccAnm's SetAnm and _AnimateForward follow the clips' lengths (battle_probe
  `innisclips`, from x21 and xeffect). DMY_center01 is the case's centre.
- The effects: the missiles (ccBossEff{Ice,Lightning,Blaze}Missile) and
  the rings (ccEffSamonRing) run natively, their drawing, particles,
  effIceRock and ccEnemyEffDust stubbed (so they draw nothing from rand);
  the WaveShock, the magic squares and the dead effect are stand-ins with
  the port's lives (test_effect_lives checks those against the game's).
- camera.cpp and the boss camera run natively over the case's cameras
  (test_battle_boss_rs.py `put_cams`), the pad at rest. W2P/P2W are
  identity, ccLandHitCheck answers the case's ground, CollisionDetection
  nothing.

    PINEY_VOLUME=mutation python3 tools/test_battle_innis_rs.py             the tests
    PINEY_VOLUME=mutation python3 tools/test_battle_innis_rs.py bulk N [S]  N cases from seed S
"""

import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from volume import va as inf_va  # noqa: E402

import eemu  # noqa: E402
import test_anim  # noqa: E402

eemu.Machine = test_anim.machine_class()

import test_battle_enemy_ai_rs as eai  # noqa: E402
import test_battle_rs as rs  # noqa: E402
import test_battle_boss_rs as bb  # noqa: E402
from test_battle_boss_rs import f32s, rnd_member, s16, s32  # noqa: E402
from test_battle_rs import F_ONE, SCN, fbits  # noqa: E402

BOSS = 0x01300000               # the ccBoss02 (0x295c0 bytes)
FAKE = 0x01340000               # stand-in streams, chunks and effects
MGR = 0x01380000                # _g_bossEffManager (0x1038 bytes)
STAGE = 0x01390000              # the stage fader
WM = 0x013B0000                 # worldman and its event area's stream
SLAVES = 0x01400000             # operator new[]: the three ccBoss02Slave
PLW, PARTY = inf_va(0x007302E0), inf_va(0x00730310)
MENU = 0x01020000               # test_battle's ccMenu
BOSS_SIZE = bb.size_of("ccBoss02", 0x295C0)
SLAVE_SIZE = bb.size_of("ccBoss02Slave", 0x29410)


def eff_life(kind, n=0):
    """The Draws piney_battle::boss::Eff::draw gives a stand-in: 0
    WaveShock, 1 MagicSquare (n), 5 Dead."""
    if kind == 0:
        return 45
    if kind == 1:
        return 71 if n == 1 else 91
    return 120


class Game(bb.BossGame):
    """The machine with Innis's hooks."""

    CLIPS = "innisclips"
    FAKE, HEAP, MGR, STAGE = FAKE, SLAVES, MGR, STAGE

    def own(self):
        self.gens = {}          # a particle generator -> its param
        self.shards = 0
        self.center, self.ground = [0, 0, 0, F_ONE], 0
        # The natives' kinds by vtable: the ring 6, the missiles 7-9.
        self.vtables = {self.sym(n): k for n, k in (
            ("__vt__14ccEffSamonRing", 6), ("__vt__19ccBossEffIceMissile", 7),
            ("__vt__25ccBossEffLightningMissile", 8), ("__vt__21ccBossEffBlazeMissile", 9))}

    def boss_hooks(self):
        out, hook, sym = self.out, self.hook, self.sym
        self.hook_new(scalar=False)
        self.hook_chunks()
        self.hook_objs()
        self.hook_anm_ct()
        self.nops(bb.CLUMP_NOPS + (
            "ApplyClump__5ccAnmFP7ccClumpP8ccStream", "DrawParts__6ccBossFP5ccAnmi", "DrawBossEffect__6ccBossFv",
            "Duplicate__5ccObjFUi", "ChangeClut__7ccModelFP11ccClutChunkP11ccClutChunk",
            "ChangeClut__7ccClumpFP11ccClutChunkP11ccClutChunk", "Duplicate__7ccClumpFUi",
            "ParticleKill__19ccParticleGeneratorFv", "effIceRock__FPfPfffi", "ccEnemyEffDust__FPfif",
            "ccSqFade__FiUsiUc", "changeCamera__Fi", "SetHitSW__9ccCharHitFi", "CollisionDetection__9ccCharHitFv"))

        def shard(mm, *_):
            self.shards += 1
            return 0
        hook("DrawPartsClump__6ccBossFP7ccClump", shard)
        self.hook_flash()
        hook("effResistantShield__FP6ccCharii", lambda mm, ch, magic, *a: out.append(["shield", s32(magic)]) or 0)

        def land(mm, *_):
            mm.f[0] = self.ground
            return 0
        hook("ccLandHitCheck__FPfUi", land)
        tables = {sym("InisFieldGenerator"): "InisField", sym("TornadoGenerator"): "Tornado",
                  sym("BurstGenerator"): "Burst"}

        def gen_ct(mm, a, param, *_):
            self.gens[a] = param
            return a
        hook("__ct__19ccParticleGeneratorFP24ccParticleGeneratorParamP25ccParticleForceFieldParamP25"
             "ccParticleForceFieldParamP25ccParticleForceFieldParamP25ccParticleForceFieldParam", gen_ct)

        def gen_start(mm, a, *_):
            param = self.gens.get(a, 0)
            for base, name in tables.items():
                if 0 <= param - base < 0x38 * 8 and (param - base) % 0x38 == 0:
                    out.append(["particles", name, (param - base) // 0x38])
            return 0
        hook("startParticleGenerator__FP19ccParticleGenerator", gen_start)
        # The magic square's life by its element (a1); the rings and the
        # missiles run natively.
        for name, kind in (("ccBossEffWaveShockCreate__FPfPff", 0), ("ccBossEffMagicSquareCreate__FPfi", 1),
                           ("ccBossEffDeadCreate__FPfPfi", 5)):
            hook(name, self.stand_in(kind, lambda mm, a, kind=kind: eff_life(kind, s32(mm.r[5]) if kind == 1 else 0)))
        hook("ccItemSkillRequest__FP6ccCharP6ccCharii", lambda mm, cp, tp, sid, *_: out.append(["skill", s32(sid)]) or 0)

    def effects_pass(self):
        self.manager_pass()

    def effects(self):
        return self.effects_by_vtable(self.vtables)


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    for p in party:
        if rnd.random() < 0.3:
            p.cond[rnd.choice((8, 9, 10, 11, 13, 14))] = rnd.randrange(1, 100)
    frames = rnd.randrange(400, 1800)
    script = []
    max_pp = 15000
    quiet = rnd.random() < 0.4
    if quiet:
        # A long fight left alone in one run of the patterns (the gauge set
        # once), where the images and the member drain come round.
        frames = rnd.randrange(2500, 4000)
        script.append((rnd.randrange(0, 30), 1, rnd.choice((rnd.randrange(3001, 10500),
                                                            rnd.randrange(10501, max_pp)))))
    for f in sorted(rnd.sample(range(frames), 0 if quiet else min(frames // 15, 90))):
        kind = rnd.choice((0, 0, 0, 1, 1, 4))
        p0 = {0: rnd.randrange(-1, 1200), 1: rnd.randrange(0, max_pp), 4: rnd.choice((0, 0, rnd.randrange(0, 300)))}[kind]
        script.append((f, kind, p0))
    if rnd.random() < (0.3 if quiet else 0.6):
        f = rnd.randrange(frames * 2 // 3, frames)
        script += [(f, 2, 0), (f, 3, 0)]
        if rnd.random() < 0.6:
            g = f + rnd.randrange(1, 60)
            while g < frames:
                script.append((g, 0, rnd.randrange(300, 900)))
                g += rnd.randrange(2, 10)
        script.sort(key=lambda s: s[0])
    menus = []
    a = 0
    while a < frames and rnd.random() < 0.8:
        a += rnd.randrange(20, 200)
        menus += [(a, rnd.choice((0, 5, 74))), (a + rnd.randrange(1, 60), -1)]
        a = menus[-1][0]
    center = [fbits(rnd.uniform(-300, 300)), fbits(rnd.uniform(-300, 300)), 0, F_ONE]
    ground = fbits(rnd.choice((0.0, -50.0, rnd.uniform(-40, 10))))
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center,
            "ground": ground,
            "rand": rnd.randrange(0, 1 << 63), "seed": rnd.randrange(1, 1 << 32), "mti": rnd.randrange(1, 624),
            "count": rnd.randrange(0, 1000)}
    # Drawn last, so the cases of a seed are the ones before the blur.
    case.update(bb.blur_case(rnd))
    case.update(bb.draw_case(rnd))
    return case


def run_game(game, case):
    m = game.m
    game.gens.clear()
    game.ground = case["ground"]
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM, ene_root=False)
    # worldman->+1092 (the event area) ->+420 (its stream)
    m.store(WM + 0x800 + 420, 4, WM + 0x1000)
    party = case["party"]
    game.out.clear()
    game.shards = 0
    m.call(game.sym("__ct__8ccBoss02Fv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]
    acts = {0: lambda p0: bb.hit(game, BOSS, p0), 1: lambda p0: bb.set_gauge(game, BOSS, p0),
            2: lambda p0: bb.affect(game, BOSS, 13), 3: lambda p0: bb.affect(game, BOSS, 21),
            4: lambda p0: bb.set_restore(game, BOSS, p0)}
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        game.shards = 0
        for sf, kind, p0 in case["script"]:
            if sf == f and kind in acts:
                acts[kind](p0)
        game.effects_pass()
        m.call(game.sym("Main__8ccBoss02Fv"), (BOSS,))
        frames.append(game_state(game, len(party)))
    return frames


def fields(m, base, spec):
    """The members at `base` by (offset, kind): 'i' an int, 'h' a short,
    'b' a signed byte, 'u' an unsigned byte, 'f' a float's bits, 'v' a
    vector's x, y and z."""
    out = []
    for off, kind in spec:
        a = base + off
        if kind == "i":
            out.append(m.load(a, 4, True))
        elif kind == "h":
            out.append(m.load(a, 2, True))
        elif kind == "b":
            out.append(m.load(a, 1, True))
        elif kind == "u":
            out.append(m.load(a, 1))
        elif kind == "f":
            out.append(m.load(a, 4))
        else:
            out += f32s(m, a, 3)
    return out


# ccBoss02's own members compared, from +0x29350 (Infection's DWARF):
# ActionFlg, Escape, EnyFlg, Enyint, Enyfloat, EntryFlg, EPITAPH_FLG, ddFlg,
# Hipos, NowMode, PatEndMode[3], PatEndFlg, LockTargetFlg, flg, MoveFlg,
# endFlg, temphi, Rotate, Dircsub, SubHi, ActionStartFlg, PosB, PosA, PFlg,
# pDist, cou, AFcou, NO, SubNO, MirrorPros, MonsterID, Alpha, BackStepDist,
# ExSpinBackFlg, EscapeActCou, DmgCount, CamDist, ZoomVec, ZoomView, CamPos,
# CamView, SkillID, QuakeVector, CamRot.z, RotVec, SubVec, Rot, SubRot.
INNIS = bb.owned("ccBoss02", [
         (0x20, "i"), (0x24, "u"), (0x25, "u"), (0x28, "i"), (0x2C, "f"), (0x30, "i"), (0x34, "i"),
         (0x38, "i"), (0x3C, "f"), (0x98, "i"), (0x9C, "i"), (0xA0, "i"), (0xA4, "i"), (0xA8, "u"),
         (0xAC, "i"), (0xB0, "i"), (0xB4, "i"), (0xB8, "i"), (0xBC, "i"), (0xC0, "f"), (0xC4, "f"),
         (0xC8, "f"), (0xCC, "f"), (0xD4, "f"), (0xD8, "f"), (0xDC, "u"), (0xE0, "f"), (0xEC, "i"),
         (0xF4, "i"), (0xFC, "i"), (0x100, "i"), (0x104, "i"), (0x108, "i"), (0x110, "f"), (0x114, "i"),
         (0x118, "u"), (0x11C, "i"), (0x120, "i"), (0x138, "f"), (0x140, "v"), (0x150, "v"), (0x160, "v"),
         (0x170, "v"), (0x1C0, "i"), (0x1D0, "v"), (0x208, "f"), (0x210, "v"), (0x220, "v"), (0x230, "f"),
         (0x234, "f")], base=0x29350)
# A ccBoss02Slave's: exit, drawSW, actNum, actProccess, actCount, pos, dirc,
# moveVector, targetDist, samonID, Dist, Dirc, Transparency, EnyFlg, Pos,
# spin, TargetPOS, StartCount, flg, EndFlg, orderNum, QuakeTime.
SLAVE = bb.owned("ccBoss02Slave", [
         (0x1D4, "b"), (0x1D5, "b"), (0x1A2, "h"), (0x1A4, "h"), (0x1A6, "h"), (0x40, "v"), (0x60, "v"),
         (0x190, "v"), (0x180, "f"), (0x29354, "i"), (0x29358, "f"), (0x2935C, "f"), (0x29360, "f"),
         (0x29364, "u"), (0x29370, "v"), (0x293B0, "v"), (0x293C0, "v"), (0x293D0, "i"), (0x293D8, "i"),
         (0x293DC, "u"), (0x2B8, "i"), (0x29400, "i"), (0x88, "f"), (0x8C, "f")])
# Its BreakMirror's: f, SetPointFlg, the first shard's VX, VZ, X, Z.
MIRROR = [(0x110, "b"), (0x111, "u"), (0x3F8, "f"), (0x4E8, "f"), (0x5D8, "f"), (0x6C8, "f")]

def game_state(game, n):
    m = game.m
    a = BOSS
    ld = lambda o, s=4, sg=False: m.load(a + bb.at(o), s, sg)  # noqa: E731
    anm = m.load(a + 0xD4, 4)
    wave = m.load(a + bb.own("ccBoss02", 0x29350), 4)
    clip = game.anms.get(anm, [None, 0])
    wclip = game.anms.get(wave, [None, 0])
    tgt = m.load(a + 0x78, 4)
    tpos = m.load(a + bb.own("ccBoss02", 0x295B0), 4)
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    slaves = []
    base = m.load(a + bb.at(0x290), 4)
    for k in range(3):
        s = base + SLAVE_SIZE * k
        sanm = game.anms.get(m.load(s + 0xD4, 4), [None, 0])
        mirror = m.load(s + bb.own("ccBoss02Slave", 0x293E0), 4)
        slaves.append(fields(m, s, SLAVE) + [sanm[0] or "", sanm[1] >> 8] + fields(m, mirror, MIRROR))
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "move": [ld(0x188), ld(0x18C)] + f32s(m, a + bb.at(0x190), 3),
        "tgt": [(tgt - SCN) // 0x1000 if tgt else -1, ld(0x180), ld(0x184),
                -1 if tpos == a + bb.own("ccBoss02", 0x29360) else (tpos - 0x40 - SCN) // 0x1000],
        "pos": f32s(m, a + 0x40, 3),
        "posp": f32s(m, a + 0x50, 3),
        "dirc": f32s(m, a + 0x60, 3),
        "hp": [ld(0x70, 2, True), ld(0x74, 2, True)],
        "pp": [ld(0x140, 2, True), ld(0x142, 2, True)],
        "flags": [ld(0x1D0, 1, True), ld(0x1D1, 1, True), ld(0x1D2, 1, True), ld(0x1D3, 1, True),
                  ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x1D6, 1, True), ld(0x1D7, 1, True),
                  s32(ld(0x2BC)), s32(ld(0x29334)), s32(ld(0x29338)), ld(0x1A0, 2, True)],
        "tr": [ld(0x88), ld(0x8C)],
        "anm": [clip[0] or "", clip[1] >> 8, wclip[0] or "", wclip[1] >> 8],
        "innis": fields(m, a, INNIS),
        "cams": bb.cams_state(game),
        "bcam": bb.bosscam_state(game, BOSS),
        "slaves": slaves,
        "shards": game.shards,
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [bb.menu_word(m, o) for o in (0xFE, 0x100, 0x26, 0x14, 0xF0, 0xF2)],
        "blur": bb.blur_state(game, MGR),
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
    }


def request(game, case, pre):
    """The probe's `innis` request."""
    parts = (bb.party_tokens(game, "innis", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"], case["ground"]]
             + bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"]))
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, 1)))


# The stand-ins' Creates as Innis calls them (pos and dirc aside): the
# WaveShock (AllAttack's, the Lightning's landing), the magic square by its
# element, the dead effect (BeginDeadEffect).
CREATES = {
    (0, 0): ("ccBossEffWaveShockCreate__FPfPff", "pd", [1.0], ()),
    (1, 0): ("ccBossEffMagicSquareCreate__FPfi", "p", [], (0,)),
    (1, 1): ("ccBossEffMagicSquareCreate__FPfi", "p", [], (1,)),
    (1, 2): ("ccBossEffMagicSquareCreate__FPfi", "p", [], (2,)),
    (5, 0): ("ccBossEffDeadCreate__FPfPfi", "pp", [], (0,)),
}


def native_life(game, key):
    name, ptrs, floats, ints = CREATES[key]
    return bb.native_life(game, name, ptrs, floats, ints, bb.NATIVE_VECS[:2], fade=False,
                          each=bb.end_generator if bb.EARLY and key[0] == 5 else bb.NOP)


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Innis", ("mutation",))
        cls.game = Game()

    def test_effect_lives(self):
        for (kind, n), (name, *_) in CREATES.items():
            with self.subTest(name, n=n):
                self.assertEqual(native_life(self.game, (kind, n)), eff_life(kind, n))

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(7100 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=9100):
    rs.build()
    game = Game()
    acts = set()
    for k in range(n):
        rnd = random.Random(seed0 + k)
        frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        acts |= {fr["act"][0] for fr in frames}
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print("acts reached:", sorted(acts))


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 9100)
    else:
        unittest.main()
