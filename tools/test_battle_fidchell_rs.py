#!/usr/bin/env python3
"""crates/piney-battle's Fidchell (src/boss/fidchell.rs, fidchell/eff.rs)
against Outbreak's boss04.cpp run natively in the Rust VU0 machine
(tools/eemu_rs.so), frame by frame with battle_probe's `fidchell`.

PINEY_VOLUME=outbreak is required: Fidchell is fought in Outbreak, and the
port plays it with Outbreak's code (gcmn 0x004a3470-0x004a900c, and the
base ccBoss under it).

A case lays a party of one to three members out on the command lists
(tools/test_battle_rs.py's scene), builds Fidchell with the game's own
constructor (ccBoss04::ccBoss04) at BOSS and runs ccBoss::Main frame after
frame, with ccBossEffManager::Draw's pass before each, scripted affects
between frames (Kite's hits, the protect gauge and its break, the drain's
13 and 21, a member down) and the menu's type changing. Compared each
frame: the acts, movement, place, target, HP and gauge, flags, clips,
Fidchell's own members (the prediction, its camera and fade, the spell's
steps), the effects' slots, the party's HP and hold, the calls (sounds,
flashes, cinema, stage, voices, skills, fly fonts, hit marks, the spells'
dust and bursts), the menu's words, camID, the three cameras, the shake's
slots and the boss camera, newlib's rand() and ccRand's index.

What is not the game's here:
- The party's affects are off (affectFunc 0): the boss's hits are compared
  by what EntryAffect stores and the rand() they draw.
- The files: GetCCSAdrs, GetChunkAdrsF, the clumps, lights and effect
  objects are stand-ins; ccAnm's SetAnm and _AnimateForward follow the
  clips' lengths (battle_probe `fidchellclips`, from x41 and xeffect). A
  thunder's ccEff has one pattern. DMY_center01 is the case's centre.
- The WaveShock, the magic squares, the force generators, the rings, the
  ice and the dead effect are stand-ins with the port's lives
  (test_effect_lives checks those against the game's); effSkillStart's
  controller is a stand-in whose endFlag comes after SKILL_START_LIFE. The
  meteors, the thunder storm and the rock towers run natively, drawing
  nothing.
- camera.cpp and the boss camera run natively over the case's cameras
  (test_battle_boss_rs.py `put_cams`), the pad at rest. W2P/P2W are
  identity and CollisionDetection finds nothing but in the case's push. A skill's request sets the caster's
  skillID and status 9 when cast through it (flag set), as the port's does.

    PINEY_VOLUME=outbreak python3 tools/test_battle_fidchell_rs.py             the tests
    PINEY_VOLUME=outbreak python3 tools/test_battle_fidchell_rs.py bulk N [S]  N cases from seed S
"""

import os
import random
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

BOSS = 0x01300000               # the ccBoss04 (0x29580 bytes)
FAKE = 0x01340000               # stand-in streams, chunks, objects and effects
MGR = 0x01380000                # _g_bossEffManager (0x1038 bytes)
STAGE = 0x01390000              # the stage fader
WM = 0x013B0000                 # worldman and its event area
HEAP = 0x01600000               # operator new and new[] for the spells
PLW, PARTY = inf_va(0x007302E0), inf_va(0x00730310)
MENU = 0x01020000               # test_battle's ccMenu
BOSS_SIZE = 0x29580

# The stand-in effects' kinds (battle_probe's eff_num) and the natives'.
WAVE, SQUARE, FORCE, RING, ICE, DEAD = 0, 1, 2, 3, 4, 5
METEO, STORM, TOWER = 13, 14, 15
SKILL_START_LIFE = 8


def eff_life(kind, a=None):
    """The Draws piney_battle::boss::Eff::draw gives a stand-in: `a` the
    magic square's n, or the force generator's (num, life)."""
    if kind == SQUARE:
        return 71 if a == 1 else 91
    if kind == FORCE:
        num, life = a
        return life + (num - 1) // 2 * 10 + 3
    return {WAVE: 45, RING: 20, ICE: 123, DEAD: 120}[kind]


class Game(bb.BossGame):
    """The machine with Fidchell's hooks."""

    CLIPS = "fidchellclips"
    FAKE, HEAP, MGR, STAGE = FAKE, HEAP, MGR, STAGE
    ANM_CHUNK = (0xA8,)

    def own(self):
        self.starts = {}        # a stand-in skill start -> its count
        self.center, self.push, self.frame_no = [0, 0, 0, F_ONE], [0, 0], 0

    def boss_hooks(self):
        h, out, hook = self.m.hooks, self.out, self.hook
        self.hook_new()
        self.hook_chunks()
        self.nops(("__ct__7ccLightFsSc", "__ct__15ccBufferReverceFv"), bb.THIS)
        self.nops(bb.TEMPLATE_NOPS + ("DrawParts__6ccBossFP5ccAnmi", "SetFogBlend__9ccDrawEnvFfUi"))
        # One pattern, so the thunders' ccRand() % it holds.
        self.hook_eff_init()
        self.hook_anm_ct()
        self.hook_push()
        self.hook_flash()
        hook("ccSeOnNote__Fic", lambda mm, se, n, *_: out.append(["senote", s32(se), n & 0xFF]) or 0)
        hook("EntryAfterImage__6ccBossFP17ENTRYAFTERIMAGE_T", lambda mm, *a: out.append(["afterimage"]) or 0)
        # The skill's cinema and the arena's layer (unnamed in Outbreak).
        h[volume.callee("OnThinkSkill__8ccBoss04Fv", 0)] = \
            lambda mm, a, sid, *_: out.append(["cinema_skill", s32(sid)]) or 0
        h[volume.callee("OnThinkMagic__8ccBoss04Fv", 0)] = lambda mm, *a: out.append(["switch_layer"]) or 0
        hook("ccEvVoiceRequest__Fii", lambda mm, a, n, *_: out.append(["voice", s32(n)]) or 0)
        hook("ccEvVoiceStop__Fv", lambda mm, *a: out.append(["voice_stop"]) or 0)
        self.hook_notes(bb.SPELL_NOTES)

        # A magic square's n, a force generator's (num, life); a square
        # answers -1.
        def life(kind):
            return lambda mm, a: eff_life(kind, s32(a[1]) if kind == SQUARE
                                          else (s32(a[2]), s32(a[3])) if kind == FORCE else None)
        for name, kind in (("ccBossEffWaveShockCreate__FPfPff", WAVE), ("ccBossEffMagicSquareCreate__FPfi", SQUARE),
                           ("ccBossEffForceGeneratorCreate__FPfPffffiii", FORCE),
                           ("ccBossEffAutoSamonRingCreate__FPfPfPfi", RING), ("ccBossEffIceBreakCreate__FPff", ICE),
                           ("ccBossEffDeadCreate__FPfPfi", DEAD)):
            hook(name, self.stand_in(kind, life(kind), (lambda k: 0xFFFFFFFF) if kind == SQUARE else (lambda k: k)))

        def skill_start(mm, ch, sid, *_):
            out.append(["skill_start", s32(sid)])
            e = self.alloc(0xC0)
            self.starts[e] = 0
            return e
        hook("effSkillStart__FP6ccChariii", skill_start)
        self.hook_skills()

    def effects_pass(self):
        self.manager_pass(self.starts, SKILL_START_LIFE)

    def effects(self):
        return self.effects_by_vtable({self.sym("__vt__19ccBossEffMeteoSworm"): METEO,
                                       self.sym("__vt__21ccBossEffThunderStorm"): STORM,
                                       self.sym("__vt__18ccBossEffRockTower"): TOWER})


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    for p in party:
        if rnd.random() < 0.2:
            p.cond[rnd.choice((8, 9, 10, 11, 13, 14))] = rnd.randrange(1, 100)
    frames = rnd.randrange(800, 3000) if rnd.random() < 0.6 else rnd.randrange(3000, 7000)
    max_pp = c.data.bosses[3]["maxPP"]
    script = []
    rough = rnd.random() < 0.5
    for f in sorted(rnd.sample(range(frames), min(frames // (10 if rough else 30), 300))):
        kind = rnd.choice((0, 0, 1, 4, 6))
        p0 = {0: rnd.randrange(-1, 900), 1: rnd.randrange(0, max_pp + 1), 4: rnd.choice((0, 0, rnd.randrange(0, 300))),
              6: 0}[kind]
        script.append((f, kind, 0, p0))
    # A member down for a while now and then.
    if n > 1 and rnd.random() < 0.3:
        f = rnd.randrange(0, frames)
        who = rnd.randrange(1, n)
        script += [(f, 7, who, 1), (min(frames - 1, f + rnd.randrange(30, 600)), 7, who, 0)]
    if rnd.random() < 0.5:
        f = rnd.randrange(frames // 3, frames)
        script += [(f, 2, 0, 0), (f, 3, 0, 0)]
        g = f + rnd.randrange(40, 160)
        while g < frames:
            script.append((g, 6, 0, 0))
            g += rnd.randrange(40, 160)
        if rnd.random() < 0.4:
            g = f + rnd.randrange(1, 600)
            while g < frames:
                script.append((g, 0, 0, rnd.randrange(300, 900)))
                g += rnd.randrange(2, 30)
    script.sort(key=lambda s: s[0])
    push = [0, 0]
    if rnd.random() < 0.3:
        a = rnd.randrange(0, frames)
        push = [a, a + rnd.randrange(60, 250)]
    menus = []
    a = 0
    while a < frames and rnd.random() < 0.7:
        a += rnd.randrange(20, 300)
        menus += [(a, rnd.choice((0, 5, 74))), (a + rnd.randrange(1, 60), -1)]
        a = menus[-1][0]
    center = [fbits(rnd.uniform(-300, 300)), fbits(rnd.uniform(-300, 300)), 0, F_ONE]
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center, "push": push,
            "rand": rnd.randrange(0, 1 << 63), "seed": rnd.randrange(1, 1 << 32), "mti": rnd.randrange(1, 624),
            "count": rnd.randrange(0, 1000)}
    # Drawn last, so the cases of a seed are the ones before the blur.
    case.update(bb.blur_case(rnd))
    case.update(bb.draw_case(rnd))
    return case


def run_game(game, case):
    m = game.m
    game.starts.clear()
    game.push = case["push"]
    game.frame_no = 0
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM)
    party = case["party"]
    game.out.clear()
    m.call(game.sym("__ct__8ccBoss04Fv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]
    acts = {0: lambda who, p0: bb.hit(game, BOSS, p0), 1: lambda who, p0: bb.set_gauge(game, BOSS, p0),
            2: lambda who, p0: bb.affect(game, BOSS, 13), 3: lambda who, p0: bb.affect(game, BOSS, 21),
            4: lambda who, p0: bb.set_restore(game, BOSS, p0), 6: lambda who, p0: bb.stop_skill(game, BOSS),
            7: lambda who, p0: who < len(party) and bb.member_hp(game, who, p0)}
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        game.frame_no = f
        for sf, kind, who, p0 in case["script"]:
            if sf == f:
                acts[kind](who, p0)
        game.effects_pass()
        m.call(game.sym("Main__6ccBossFv"), (BOSS,))
        frames.append(game_state(game, len(party)))
    return frames


def game_state(game, n):
    m = game.m
    a = BOSS
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    anm = ld(0xD4)
    wave = ld(0x294A0)
    clip = game.anms.get(anm, [None, 0])
    wclip = game.anms.get(wave, [None, 0])
    tclip = game.anms.get(a + 0x29370, [None, 0])
    tgt = ld(0x78)
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    fid = ([tclip[0] or "", tclip[1] >> 8] + f32s(m, a + 0x29480, 3) + f32s(m, a + 0x29490, 3)
           + [int(ld(0x294A4) != 0), int(ld(0x294A8) != 0), int(ld(0x294AC) != 0), int(ld(0x29500) != 0),
              ld(0x29504, 4, True), ld(0x29508, 4, True), ld(0x2950C, 4, True), ld(0x29510, 4, True),
              ld(0x29514, 4, True), ld(0x29518), ld(0x2951C), ld(0x29520, 4, True)]
           + f32s(m, a + 0x29530, 3) + f32s(m, a + 0x29540, 3)
           + [ld(0x29550, 1, True), ld(0x29554), ld(0x29558), ld(0x2955C, 4, True), int(ld(0x29560) != 0),
              ld(0x29570, 4, True), ld(0x29328, 4, True), ld(0x2932C, 4, True), ld(0x20C, 4, True),
              ld(0x210, 4, True), ld(0x1D8, 1, True)] + f32s(m, a + 0x220, 3))
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "move": [ld(0x188), ld(0x18C)] + f32s(m, a + 0x190, 3),
        # Fidchell's own skill aims it at itself: the scene's last.
        "tgt": [n if tgt == BOSS else (tgt - SCN) // 0x1000 if tgt else -1, ld(0x180), ld(0x184)]
        + f32s(m, a + 0x160, 3),
        "pos": f32s(m, a + 0x40, 3),
        "posp": f32s(m, a + 0x50, 3),
        "dirc": f32s(m, a + 0x60, 3),
        "hp": [ld(0x70, 2, True), ld(0x74, 2, True)],
        "pp": [ld(0x140, 2, True), ld(0x142, 2, True)],
        "flags": [ld(0x1D0, 1, True), ld(0x1D1, 1, True), ld(0x1D2, 1, True), ld(0x1D3, 1, True),
                  ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x1D6, 1, True), ld(0x1D7, 1, True),
                  s32(ld(0x2BC)), s32(ld(0x29334)), int(ld(0x29338) != 0), ld(0x1A0, 2, True), listed(game, a)],
        "tr": [ld(0x88), ld(0x8C)],
        "anm": [clip[0] or "", clip[1] >> 8, m.load(anm + 0x9C, 2), wclip[0] or "", wclip[1] >> 8,
                m.load(wave + 0x9C, 2) if wave else 256],
        "fid": fid,
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [s16(m.load(MENU + 0xFE, 2)), s16(m.load(MENU + 0x100, 2)), s16(m.load(MENU + 0x26, 2)),
                 s16(m.load(MENU + 0x14, 2)), s16(m.load(MENU + 0xF0, 2)), s16(m.load(MENU + 0xF2, 2))],
        "blur": bb.blur_state(game, MGR),
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
        "cams": bb.cams_state(game),
        "bcam": bb.bosscam_state(game, BOSS),
    }


def request(game, case, pre):
    """The probe's `fidchell` request."""
    parts = (bb.party_tokens(game, "fidchell", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"]] + case["push"]
             + bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"]))
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, 3)))


# The stand-ins' Creates as Fidchell calls them (pos and dirc aside), each
# with its Draws until it clears m_bEnabled: the WaveShock, the magic
# squares 0, 1 and 2, the force generators (8, 100) and (16, 120), the ring
# (35), the ice (2.0), the dead effect.
CREATES = [
    ("ccBossEffWaveShockCreate__FPfPff", "pd", [1.0], (), (WAVE, None)),
    ("ccBossEffMagicSquareCreate__FPfi", "p", [], (0,), (SQUARE, 0)),
    ("ccBossEffMagicSquareCreate__FPfi", "p", [], (1,), (SQUARE, 1)),
    ("ccBossEffMagicSquareCreate__FPfi", "p", [], (2,), (SQUARE, 2)),
    ("ccBossEffForceGeneratorCreate__FPfPffffiii", "pr", [10.0, 200.0, 200.0], (8, 100, 8), (FORCE, (8, 100))),
    ("ccBossEffForceGeneratorCreate__FPfPffffiii", "pq", [16.666666, 1000.0, 1000.0], (16, 120, 5),
     (FORCE, (16, 120))),
    ("ccBossEffAutoSamonRingCreate__FPfPfPfi", "pds", [], (35,), (RING, None)),
    ("ccBossEffIceBreakCreate__FPff", "p", [2.0], (), (ICE, None)),
    ("ccBossEffDeadCreate__FPfPfi", "pp", [], (0,), (DEAD, None)),
]


def native_life(game, create):
    name, ptrs, floats, ints, _ = create
    return bb.native_life(game, name, ptrs, floats, ints)


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Fidchell", ("outbreak",))
        cls.game = Game()

    def test_effect_lives(self):
        for create in CREATES:
            kind, arg = create[4]
            with self.subTest(create[0], arg=arg):
                self.assertEqual(native_life(self.game, create), eff_life(kind, arg))

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(8100 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=9700):
    rs.build()
    game = Game()
    acts = set()
    preds = set()
    total = 0
    for k in range(n):
        rnd = random.Random(seed0 + k)
        frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        acts |= {fr["act"][0] for fr in frames}
        preds |= {fr["fid"][15] for fr in frames if fr["act"][0] == 5}
        total += len(frames) - 1
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print(f"{n} cases, {total} frames; acts reached:", sorted(acts), "spells:", sorted(preds))


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 9700)
    else:
        unittest.main()
