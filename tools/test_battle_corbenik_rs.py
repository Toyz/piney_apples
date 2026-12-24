#!/usr/bin/env python3
"""crates/piney-battle's Corbenik, first form (src/boss/corbenik/first.rs,
seed.rs, eff.rs) against Quarantine's boss08.cpp run natively in the Rust
VU0 machine (tools/eemu_rs.so), frame by frame with battle_probe's
`corbenik`.

PINEY_VOLUME=quarantine is required: Corbenik is fought in Quarantine, and
the port plays it with Quarantine's code (gcmn 0x003acbd0-0x003b1a40, its
effects at 0x00376440-0x0037dec0, and the base ccBoss under it).

A case lays a party of one to three members out on the command lists
(tools/test_battle_rs.py's scene), builds Corbenik with the game's own
constructor (ccBoss08::ccBoss08, its eight seeds inside it) at BOSS and
runs ccBoss08::Main frame after frame, with ccBossEffManager::Draw's pass
before each, scripted affects between frames (Kite's hits of types 1 and 3
on the body and on the seeds, a skill's or a spell's, the stop's affects,
a member down, now and then an act forced), and the menu's type changing.
The land under the seeds ends past the case's x. Compared each frame: the
acts, movement, place, target, HP, flags, clips, Corbenik's own members
(the dead effect, the stage, the counts, the leap, the shake), each seed's
(acts, place, throw, HP, flags, lists, fade, clip, count, blink, spin, the
land, the burst, the charge, the flush), the effects' slots, the party's
HP and hold, the calls, the menu's words, the blur, camID, the three
cameras and the shake's slots, newlib's rand() and ccRand's index.

What is not the game's here:
- The party's affects are off (affectFunc 0): the boss's hits are compared
  by what EntryAffect stores and the rand() they draw.
- The files: GetCCSAdrs, GetChunkAdrsF, the clumps and effect objects are
  stand-ins; ccAnm's SetAnm and _AnimateForward follow the clips' lengths
  (battle_probe `corbenikclips`, from x81 and xeffect). DMY_center01 is the
  case's centre.
- The WaveShock and the dead effect are stand-ins with the port's lives;
  the wave and the flush run natively. The particles' generators are
  stand-ins that only note themselves (ccCheckParticleGenerator: any made
  one lives); the burst, the shield, the after-images and the count's font
  only note themselves.
- camera.cpp runs natively over the case's cameras (test_battle_boss_rs.py
  `put_cams`); the first form makes no boss camera (cmn_bossCam stays 0).
  W2P/P2W are identity and CollisionDetection finds nothing. ccHitCheckLM finds the plane z 0 short of the case's x.

    PINEY_VOLUME=quarantine python3 tools/test_battle_corbenik_rs.py             the tests
    PINEY_VOLUME=quarantine python3 tools/test_battle_corbenik_rs.py bulk N [S]  N cases from seed S
"""

import os
import random
import struct
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402
from volume import va as inf_va  # noqa: E402

import eemu  # noqa: E402
import test_anim  # noqa: E402

eemu.Machine = test_anim.machine_class()

import test_battle_enemy_ai_rs as eai  # noqa: E402
import test_battle_rs as rs  # noqa: E402
import test_battle_boss_rs as bb  # noqa: E402
from test_battle_boss_rs import f32s, listed, rnd_member, s16, s32  # noqa: E402
from test_battle_rs import F_ONE, SCN, fbits  # noqa: E402

BOSS = 0x01800000               # the ccBoss08 (0x1732c0 bytes, its seeds inside)
FAKE = 0x01A00000               # stand-in streams, chunks, objects and effects
MGR = 0x01A80000                # _g_bossEffManager (0x1038 bytes)
STAGE = 0x01A90000              # the stage fader
WM = 0x01AB0000                 # worldman and its event area
FONT = 0x01AC1000               # font's
DENV = 0x01AC3000               # ccDrawEnv::active's stand-in (the second and third forms)
HEAP = 0x01B00000               # operator new for the wave, the flush and the clips
PLW, PARTY = inf_va(0x007302E0), inf_va(0x00730310)
MENU = 0x01020000               # test_battle's ccMenu
BOSS_SIZE = 0x1732C0
SEED0, SEED_SIZE = 0x29350, 0x293D0

# The stand-in effects' kinds (battle_probe's eff_num) and the natives'.
WAVE, DEAD = 0, 5
CWAVE, FLUSH = 26, 27


def seed_at(k):
    return BOSS + SEED0 + SEED_SIZE * k


def eff_life(kind, a=None):
    """The Draws piney_battle::boss::Eff::draw gives a stand-in."""
    return {WAVE: 45, DEAD: 120}[kind]


class Game(bb.BossGame):
    """The machine with Corbenik's hooks."""

    CLIPS = "corbenikclips"
    FAKE, HEAP, MGR, STAGE = FAKE, HEAP, MGR, STAGE
    ANM_CHUNK = (0xA8, 0x94)

    def own(self):
        self.center, self.hole = [0, 0, 0, F_ONE], 1e30
        sym = self.sym
        self.gens = {sym("MagicSquareGenerator") + 0x188: "ring", sym("MagicSquareGenerator"): "square",
                     sym("g_seedShotSmokeGen"): "smoke", sym("g_energyChargeGenerator"): "charge"}

    def boss_hooks(self):
        h, out, hook = self.m.hooks, self.out, self.hook
        self.hook_new()
        self.hook_chunks()
        self.nops(("__ct__7ccLightFsSc", "__ct__15ccBufferReverceFv"), bb.THIS)
        self.nops(bb.TEMPLATE_NOPS + ("DrawParts__6ccBossFP5ccAnmi", "CamMain__9ccBossCamFv",
                                      "CollisionDetection__9ccCharHitFv"))
        self.hook_eff_init()
        self.hook_anm_ct()
        hook("GetSubstAdrsF__5ccAnmFPCcb", lambda mm, anm, n, *_: self.alloc(0xA0, self.cstr(n)))

        def land(mm, sp, ep, mask, *_):
            # The plane z 0 short of the case's hole (x past it).
            z = mm.load(ep + 8, 4)
            below = (z & 0x7FFFFFFF) == 0 or z >> 31 == 1
            x = struct.unpack("<f", struct.pack("<I", mm.load(ep, 4)))[0]
            mm.f[0] = 0 if below and x <= self.hole else 0xBF800000
            return 0
        hook("ccHitCheckLM__FPfPfUi", land)
        self.hook_flash()
        self.hook_flash3()
        hook("ccSeOnNote__Fic", lambda mm, se, n, *_: out.append(["senote", s32(se), n & 0xFF]) or 0)
        hook("EntryAfterImageAnm__6ccBossFP5ccAnmPfPfP17ENTRYAFTERIMAGE_T",
             lambda mm, *a: out.append(["afterimage_anm", *bb.image_words(mm, mm.r[8] & 0xFFFFFFFF)]) or 0)
        # The arena's layer and the skill's cinema (unnamed in Quarantine).
        h[volume.callee("OnThinkMagic__8ccBoss07Fv", 0)] = lambda mm, *a: out.append(["switch_layer"]) or 0
        h[volume.callee("OnThinkMagic__8ccBoss07Fv", 1)] = \
            lambda mm, a, sid, *_: out.append(["cinema_skill", s32(sid)]) or 0
        hook("effResistantShield__FP6ccCharii", lambda mm, ch, magic, *_: out.append(["shield", s32(magic)]) or 0)
        hook("effExplode3__FPfPffi", lambda mm, p, r, kind, *_: out.append(["burst", s32(kind)]) or 0)
        hook("SetFogBlend__9ccDrawEnvFfUi", bb.own_fog(out))

        def gen(mm, a, param, *_):
            out.append(["gen", self.gens.get(param, hex(param))])
            return a
        hook("__ct__19ccParticleGeneratorFP24ccParticleGeneratorParamP25ccParticleForceFieldParam"
             "P25ccParticleForceFieldParamP25ccParticleForceFieldParamP25ccParticleForceFieldParam", gen)
        self.hook_notes((("ParticleDelete__19ccParticleGeneratorFv", "gen_del"),))
        hook("ccCheckParticleGenerator__FP19ccParticleGenerator", lambda mm, g, *_: int(g != 0))
        self.nops(("startParticleGenerator__FP19ccParticleGenerator",
                   "SetRenderState__5ccEffF20CC_RENDER_STATE_TYPEi", "SetScaleAnm__15ccAnimateObjectFfff"))
        self.hook_count()
        for name, kind in (("ccBossEffWaveShockCreate__FPfPff", WAVE), ("ccBossEffDeadCreate__FPfPfi", DEAD)):
            hook(name, self.stand_in(kind, lambda mm, a, kind=kind: eff_life(kind)))
        self.hook_skills()

    def effects_pass(self):
        self.manager_pass()

    def effects(self):
        return self.effects_by_vtable({self.sym("__vt__13ccBossEffWave"): CWAVE,
                                       self.sym("__vt__14ccBossEffFlush"): FLUSH})


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    for p in party:
        if rnd.random() < 0.2:
            p.cond[rnd.choice((8, 9, 10, 11, 13, 14))] = rnd.randrange(1, 100)
    frames = rnd.randrange(800, 3000) if rnd.random() < 0.6 else rnd.randrange(3000, 6000)
    script = []
    rough = rnd.random() < 0.5
    nsk = len(c.data.skills)
    for f in sorted(rnd.sample(range(frames), min(frames // (8 if rough else 25), 400))):
        kind = rnd.choice((0, 0, 9, 10, 11, 11, 11, 12, 12, 13, 5, 6))
        who = 0
        if kind == 10:
            who = rnd.randrange(1, nsk)
        elif kind in (11, 12):
            who = rnd.randrange(8) + 8 * rnd.choice((0, 0, rnd.randrange(1, min(nsk, 4000))))
        p0 = rnd.randrange(-1, 900) if rnd.random() < 0.85 else rnd.randrange(900, 4000)
        if kind in (5, 6, 13):
            p0 = 0
        script.append((f, kind, who, p0))
    if n > 1 and rnd.random() < 0.3:
        f = rnd.randrange(0, frames)
        who = rnd.randrange(1, n)
        script += [(f, 7, who, 1), (min(frames - 1, f + rnd.randrange(30, 600)), 7, who, 0)]
    # Acts forced now and then, from where no pattern would start them, and
    # ones no table holds (not the flash, pollen and body press, 3-5: the
    # port leaves those out, nothing in the game entering them).
    if rnd.random() < 0.4:
        for _ in range(rnd.randrange(1, 3)):
            act = rnd.choice((6, 7, 12, 14, 16, 17, 18, 20, 21, 22))
            script.append((rnd.randrange(0, frames), 8, 0, act))
    script.sort(key=lambda s: s[0])
    menus = []
    a = 0
    while a < frames and rnd.random() < 0.7:
        a += rnd.randrange(20, 300)
        menus += [(a, rnd.choice((0, 5, 74))), (a + rnd.randrange(1, 60), -1)]
        a = menus[-1][0]
    center = [fbits(rnd.uniform(-300, 300)), fbits(rnd.uniform(-300, 300)), 0, F_ONE]
    hole = fbits(rnd.uniform(-600, 900)) if rnd.random() < 0.4 else fbits(1e30)
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center,
            "hole": hole,
            "rand": rnd.randrange(0, 1 << 63), "seed": rnd.randrange(1, 1 << 32), "mti": rnd.randrange(1, 624),
            "count": rnd.randrange(0, 1000)}
    case.update(bb.blur_case(rnd))
    case.update(bb.draw_case(rnd))
    return case


def statics(game, cam_id=True, denv=False):
    """What every form of Corbenik sets before a case's own: camID 1
    (`cam_id`), the font's stand-in, no boss camera; with `denv`,
    ccDrawEnv::active's stand-in and boss08BBlurParamCB's blurRad from 0,
    as the port's statics start."""
    m, sym = game.m, game.sym
    if cam_id:
        m.store(sym("camID"), 2, 1)
    m.mem[FONT:FONT + 0x100] = bytes(0x100)
    m.store(sym("font"), 4, FONT)
    if denv:
        m.mem[DENV:DENV + 0x200] = bytes(0x200)
        m.store(sym("active__9ccDrawEnv"), 4, DENV)
        m.store(sym("blurRad$1026"), 4, 0)
    m.store(sym("cmn_bossCam__10ccIBossEff"), 4, 0)


def set_hp(game, ch, p0):
    """A character's HP (+0x70) at p0."""
    game.m.store(ch + 0x70, 2, p0 & 0xFFFF)


def form_acts(game, party):
    """The script's kinds every form of Corbenik takes, on BOSS: (who, p0)
    each."""
    return {0: lambda who, p0: bb.hit(game, BOSS, p0), 2: lambda who, p0: bb.affect(game, BOSS, 13),
            5: lambda who, p0: bb.affect(game, BOSS, 5), 6: lambda who, p0: bb.affect(game, BOSS, 6),
            7: lambda who, p0: who < len(party) and bb.member_hp(game, who, p0),
            8: lambda who, p0: bb.set_act(game, BOSS, p0), 9: lambda who, p0: bb.affect(game, BOSS, 3, p0),
            10: lambda who, p0: bb.hit(game, BOSS, p0, who), 13: lambda who, p0: bb.stop_skill(game, BOSS),
            14: lambda who, p0: set_hp(game, BOSS, p0)}


def run_game(game, case):
    m = game.m
    game.hole = struct.unpack("<f", struct.pack("<I", case["hole"]))[0]
    statics(game)
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM)
    party = case["party"]
    game.out.clear()
    m.call(game.sym("__ct__8ccBoss08Fv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]
    acts = form_acts(game, party)
    # A seed (who % 8) hit, or held, with skill who // 8.
    acts[11] = lambda who, p0: bb.hit(game, seed_at(who % 8), p0, who // 8)
    acts[12] = lambda who, p0: bb.affect(game, seed_at(who % 8), 3, p0, who // 8)
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        for sf, kind, who, p0 in case["script"]:
            if sf == f and kind in acts:
                acts[kind](who, p0)
        game.effects_pass()
        m.call(game.sym("Main__8ccBoss08Fv"), (BOSS,))
        frames.append(game_state(game, len(party)))
    return frames


def seed_state(game, k):
    m = game.m
    a = seed_at(k)
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    clip = game.anms.get(ld(0xD4), [None, 0])
    return ([ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)] + f32s(m, a + 0x40, 3)
            + f32s(m, a + 0x50, 3) + f32s(m, a + 0x60, 3) + f32s(m, a + 0x190, 3)
            + [ld(0x70, 2, True), ld(0x74, 2, True), ld(0x1D0, 1, True), ld(0x1D1, 1, True), ld(0x1D4, 1, True),
               ld(0x1D5, 1, True), ld(0x1D6, 1, True), s32(ld(0x2BC)), listed(game, a), ld(8, 2, True),
               ld(0x88), ld(0x8C), clip[0] or "", clip[1] >> 8, ld(0x293B4, 4, True), ld(0x293B8, 4, True),
               ld(0x293BC, 2), ld(0x293C0, 2), int(ld(0x293C4) != 0), int(ld(0x293C8) != 0),
               int(ld(0x29350) != 0), int(ld(0x293B0) != 0)])


def game_state(game, n):
    m = game.m
    a = BOSS
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    anm = ld(0xD4)
    clip = game.anms.get(anm, [None, 0])
    tgt = ld(0x78)
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    first = ([int(ld(0x1731D4) != 0), ld(0x1731D8, 4, True), ld(0x1731E4, 4, True), ld(0x1732A8, 4, True),
              int(ld(0x1732AC) != 0), int(ld(0x1732B0) != 0), ld(0x1732B4, 4, True)]
             + f32s(m, a + 0x173260, 3) + f32s(m, a + 0x173270, 3) + f32s(m, a + 0x173280, 3)
             + [ld(0x173290), ld(0x1B8), ld(0x29328, 4, True), ld(0x2932C, 4, True), ld(0x20C, 4, True),
                ld(0x210, 4, True), ld(0x1C8)])
    blur = bb.blur_state(game, MGR)
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "move": [ld(0x188), ld(0x18C)] + f32s(m, a + 0x190, 3),
        "tgt": [n if tgt == BOSS else (tgt - SCN) // 0x1000 if tgt else -1, ld(0x180), ld(0x184)]
        + f32s(m, a + 0x160, 3),
        "pos": f32s(m, a + 0x40, 3),
        "posp": f32s(m, a + 0x50, 3),
        "dirc": f32s(m, a + 0x60, 3),
        "hp": [ld(0x70, 2, True), ld(0x74, 2, True)],
        "flags": [ld(0x1D0, 1, True), ld(0x1D1, 1, True), ld(0x1D2, 1, True), ld(0x1D3, 1, True),
                  ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x1D6, 1, True), ld(0x1D7, 1, True),
                  s32(ld(0x2BC)), s32(ld(0x29334)), int(ld(0x29338) != 0), ld(0x1A0, 2, True), listed(game, a)],
        "tr": [ld(0x88), ld(0x8C)],
        "anm": [clip[0] or "", clip[1] >> 8, m.load(anm + 0x9C, 2)],
        "first": first,
        "seeds": [seed_state(game, k) for k in range(8)],
        "cams": bb.cams_state(game),
        "bcam": bb.bosscam_state(game, BOSS),
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [s16(m.load(MENU + 0xFE, 2)), s16(m.load(MENU + 0x100, 2)), s16(m.load(MENU + 0x26, 2)),
                 s16(m.load(MENU + 0x14, 2)), s16(m.load(MENU + 0xF0, 2)), s16(m.load(MENU + 0xF2, 2)),
                 s16(m.load(MENU + 0x0C, 2))],
        "blur": blur,
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
    }


def request(game, case, pre):
    """The probe's `corbenik` request."""
    parts = (bb.party_tokens(game, "corbenik", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"], case["hole"]]
             + bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"]))
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, 7)))


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Corbenik", ("quarantine",))
        cls.game = Game()

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(8800 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=9900):
    rs.build()
    game = Game()
    acts = set()
    seed_acts = set()
    off_land = 0
    total = 0
    for k in range(n):
        rnd = random.Random(seed0 + k)
        frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        acts |= {fr["act"][0] for fr in frames}
        seed_acts |= {s[0] for fr in frames for s in fr["seeds"]}
        off_land += sum(1 for fr in frames for s in fr["seeds"] if s[33])
        total += len(frames) - 1
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print(f"{n} cases, {total} frames; acts reached:", sorted(acts), "seeds':", sorted(seed_acts),
          f"seed-frames off the land: {off_land}")


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 9900)
    else:
        unittest.main()
