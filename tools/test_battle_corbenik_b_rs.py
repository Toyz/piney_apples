#!/usr/bin/env python3
"""crates/piney-battle's Corbenik, second form (src/boss/corbenik/second.rs,
stardust.rs, eff.rs) against Quarantine's boss08_b.cpp run natively in the
Rust VU0 machine (tools/eemu_rs.so), frame by frame with battle_probe's
`corbenikb`.

PINEY_VOLUME=quarantine is required. A case lays a party out as
tools/test_battle_corbenik_rs.py does, builds the second form with the
game's own constructor (ccBoss08_b::ccBoss08_b, its five roots inside it)
at BOSS and runs ccBoss08_b::Main frame after frame, the manager's pass
before each, with scripted affects (Kite's hits of types 1 and 3, a
skill's, the drain's 13, the stop's affects, a member down, the boss's HP
set to reach its thresholds, now and then an act forced). Compared each
frame: the acts, movement, place, target, HP, flags, clips, the form's own
members (stage, effects, barrier, its counts, the press's and root drain's
places, the random drive's), the roots, the elements and the press's
images, the effects' slots, the party, the calls, the menu, the blur,
camID, the three cameras, the shake's slots and the boss camera, newlib's
rand() and ccRand's index.

What is not the game's here (beyond the first form's harness):
- The boss camera is the game's (InitBossCamera, SetMode,
  SetFreeCamPosView, QuakeCam and CamMain run natively).
- A particle generator lives the case's `gen_life` frames
  (ccCheckParticleGenerator answers by when it was made).
- The WaveShock and the rings are stand-ins with the port's lives; the
  star dust, its bolts and laser rain, the transform and the drain run
  natively.

    PINEY_VOLUME=quarantine python3 tools/test_battle_corbenik_b_rs.py             the tests
    PINEY_VOLUME=quarantine python3 tools/test_battle_corbenik_b_rs.py bulk N [S]  N cases from seed S
"""

import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import test_battle_corbenik_rs as cb  # noqa: E402
import test_battle_enemy_ai_rs as eai  # noqa: E402
import test_battle_rs as rs  # noqa: E402
import test_battle_boss_rs as bb  # noqa: E402
from test_battle_boss_rs import f32s, listed, rnd_member, s16, s32  # noqa: E402
from test_battle_rs import F_ONE, SCN, fbits  # noqa: E402

BOSS = 0x01800000               # the ccBoss08_b (0xfa5e0 bytes, its roots inside)
BOSS_SIZE = 0xFA5E0
ROOT0, ROOT_SIZE = 0x294C0, 0x29360
ELEM0, AI0, ELEM_SIZE = 0xF75B0, 0xF8DB0, 0x180
MGR, WM = cb.MGR, cb.WM
PLW, PARTY, MENU = cb.PLW, cb.PARTY, cb.MENU

WAVE, RING = 0, 3
STAR, TRANSFORM, DRAIN, THUNDER = 28, 29, 30, 31


def eff_life(kind, a=None):
    return {WAVE: 45, RING: 20}[kind]


class Game(cb.Game):
    """The first form's machine with the second form's hooks."""

    def __init__(self):
        self.gen_made = {}
        self.gen_life = 1 << 30
        self.frame_no = 0
        super().__init__()
        sym = self.sym
        self.gens = {sym("MagicSquareGenerator") + 0x188: "ring", sym("MagicSquareGenerator"): "square",
                     sym("g_seedShotSmokeGen"): "smoke", sym("g_energyChargeGenerator"): "charge",
                     sym("g_transformGen"): "transform"}
        self.drain_gen = sym("g_rootDrainGen")
        self.drain_ff = sym("g_rootDrainFF")
        self.hooks_b()

    def hooks_b(self):
        out, hook = self.out, self.hook
        self.nops(("Init__5ccObjFP10ccObjChunkPP7ccCoordUi", "Draw__5ccObjFf", "__dt__5ccObjFv",
                   "ApplyClump__5ccAnmFP7ccClumpP8ccStream", "SetRenderState__7ccModelF20CC_RENDER_STATE_TYPEi",
                   "SetBlendType__5ccAnmFUc", "SetBlendType__5ccEffFi", "SetMatrix_PosRotXYZ__7ccCoordFPfPf",
                   # The laser rain's fog under each segment: its picture.
                   "SetFogBlend__9ccDrawEnvFfUi"))
        hook("EntryFlash2__8ccScFadeFiiiffff",
             lambda mm, f, a, b_, c, *_: out.append(["flash3", s32(a), s32(b_), -1, c & 0xFFFFFFFF]) or 0)
        self.hook_notes((("effRadiateSomething__FPfPffii", "radiate"), ("effRadiateSomething2__FPfPffii", "radiate2"),
                         ("effSmoke__FPfPffiiUsUs", "smoke")))
        self.hook_after_image_kind()
        hook("ccEntryFlyFontNum__FiiPfffi", lambda mm, k, n, *_: out.append(["flyfont", s32(k), s32(n)]) or 0)
        for name, kind in (("ccBossEffWaveShockCreate__FPfPff", WAVE), ("ccBossEffAutoSamonRingCreate__FPfPfPfi", RING)):
            hook(name, self.stand_in(kind, lambda mm, a, kind=kind: eff_life(kind)))

        def gen(mm, a, param, ff1, *_):
            if param == self.drain_gen:
                name = "drain0"
            elif param == self.drain_gen + 0x38:
                name = "drain1a" if ff1 == self.drain_ff + 192 else "drain1b"
            elif param == self.drain_gen + 0x70:
                name = "drain2"
            else:
                name = self.gens.get(param, hex(param))
            out.append(["gen", name])
            self.gen_made[a] = self.frame_no
            return a
        hook("__ct__19ccParticleGeneratorFP24ccParticleGeneratorParamP25ccParticleForceFieldParam"
             "P25ccParticleForceFieldParamP25ccParticleForceFieldParamP25ccParticleForceFieldParam", gen)

        def check(mm, g, *_):
            if not g or g not in self.gen_made:
                return int(g != 0)
            return int(self.frame_no - self.gen_made[g] < self.gen_life)
        hook("ccCheckParticleGenerator__FP19ccParticleGenerator", check)

    def effects(self):
        return self.effects_by_vtable({
            self.sym("__vt__22ccBossEffStarDustFlash"): STAR, self.sym("__vt__18ccBossEffTransform"): TRANSFORM,
            self.sym("__vt__14ccBossEffDrain"): DRAIN, self.sym("__vt__17ccBossEffThunder3"): THUNDER})


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    frames = rnd.randrange(800, 3000) if rnd.random() < 0.6 else rnd.randrange(3000, 6000)
    max_hp = c.data.bosses[8]["maxHP"]
    script = []
    nsk = len(c.data.skills)
    rough = rnd.random() < 0.5
    for f in sorted(rnd.sample(range(frames), min(frames // (8 if rough else 25), 400))):
        kind = rnd.choice((0, 0, 0, 9, 10, 13, 5, 6))
        who = rnd.randrange(1, nsk) if kind == 10 else 0
        p0 = rnd.randrange(-1, 900) if rnd.random() < 0.8 else rnd.randrange(900, 6000)
        if kind in (5, 6, 13):
            p0 = 0
        script.append((f, kind, who, p0))
    # The thresholds: half, a fifth, the barrier's count.
    if rnd.random() < 0.7:
        f = rnd.randrange(0, frames // 2)
        script.append((f, 14, 0, rnd.choice((max_hp // 2 + 10, max_hp // 5 + 10, max_hp // 6))))
    if rnd.random() < 0.2:
        script.append((rnd.randrange(0, frames), 2, 0, 0))
    if n > 1 and rnd.random() < 0.3:
        f = rnd.randrange(0, frames)
        who = rnd.randrange(1, n)
        script += [(f, 7, who, 1), (min(frames - 1, f + rnd.randrange(30, 600)), 7, who, 0)]
    if rnd.random() < 0.7:
        for _ in range(rnd.randrange(1, 4)):
            act = rnd.choice((3, 4, 4, 5, 5, 6, 7, 11, 14, 16, 17, 18, 20, 20, 21, 22, 22, 23, 24))
            script.append((rnd.randrange(0, frames), 8, 0, act))
    script.sort(key=lambda s: s[0])
    menus = []
    a = 0
    while a < frames and rnd.random() < 0.7:
        a += rnd.randrange(20, 300)
        menus += [(a, rnd.choice((0, 5, 74))), (a + rnd.randrange(1, 60), -1)]
        a = menus[-1][0]
    center = [fbits(rnd.uniform(-300, 300)), fbits(rnd.uniform(-300, 300)), 0, F_ONE]
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center,
            "gen_life": rnd.randrange(30, 400),
            "rand": rnd.randrange(0, 1 << 63), "seed": rnd.randrange(1, 1 << 32), "mti": rnd.randrange(1, 624),
            "count": rnd.randrange(0, 1000)}
    case.update(bb.blur_case(rnd))
    case.update(bb.draw_case(rnd))
    return case


def run_game(game, case):
    m = game.m
    game.gen_made.clear()
    game.gen_life = case["gen_life"]
    game.frame_no = 0
    cb.statics(game, denv=True)
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM)
    party = case["party"]
    game.out.clear()
    m.call(game.sym("__ct__10ccBoss08_bFv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]
    acts = cb.form_acts(game, party)
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        game.frame_no = f
        for sf, kind, who, p0 in case["script"]:
            if sf == f and kind in acts:
                acts[kind](who, p0)
        game.effects_pass()
        m.call(game.sym("Main__10ccBoss08_bFv"), (BOSS,))
        frames.append(game_state(game, len(party)))
    return frames


def root_state(game, k):
    m = game.m
    a = BOSS + ROOT0 + ROOT_SIZE * k
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    clip = game.anms.get(ld(0xD4), [None, 0])
    return ([ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)] + f32s(m, a + 0x40, 3)
            + f32s(m, a + 0x60, 3) + [ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x88), clip[0] or "",
                                      clip[1] >> 8, ld(0x29350, 4, True)])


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
    second = ([ld(0x2935C, 4, True), int(ld(0x29360) != 0), int(ld(0x29364) != 0), int(ld(0x29410) != 0),
               int(ld(0x29414) != 0), ld(0x29418, 4, True), ld(0x29430), int(ld(0x29434) != 0),
               int(ld(0x29438) != 0), ld(0x2943C, 4, True), ld(0x294B4, 4, True), int(ld(0x294B8) != 0),
               int(ld(0x294BC) != 0)] + f32s(m, a + 0x1B0, 3) + [ld(0x1C0)] + f32s(m, a + 0xFA5C0, 3)
              + [ld(0xFA5D0), ld(0xFA5D4), ld(0xFA5D8, 4, True), ld(0xFA5DC, 4, True), ld(0x29328, 4, True),
                 ld(0x2932C, 4, True), ld(0x20C, 4, True), ld(0x210, 4, True), ld(0x1C8)])
    elements = [[ld(ELEM0 + ELEM_SIZE * k + 64, 4, True), ld(ELEM0 + ELEM_SIZE * k + 68)]
                + f32s(m, a + ELEM0 + ELEM_SIZE * k, 3) for k in range(16)]
    ais = [[ld(AI0 + ELEM_SIZE * k + 356), ld(AI0 + ELEM_SIZE * k + 360), ld(AI0 + ELEM_SIZE * k + 68)]
           + f32s(m, a + AI0 + ELEM_SIZE * k, 3) for k in range(16)]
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
                  s32(ld(0x2BC)), s32(ld(0x29334)), int(ld(0x29338) != 0), ld(0x1A0, 2, True),
                  listed(game, a)],
        "tr": [ld(0x88), ld(0x8C)],
        "anm": [clip[0] or "", clip[1] >> 8, m.load(anm + 0x9C, 2)],
        "second": second,
        "roots": [root_state(game, k) for k in range(5)],
        "elements": elements,
        "ai": ais,
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [s16(m.load(MENU + 0xFE, 2)), s16(m.load(MENU + 0x100, 2)), s16(m.load(MENU + 0x26, 2)),
                 s16(m.load(MENU + 0x14, 2)), s16(m.load(MENU + 0xF0, 2)), s16(m.load(MENU + 0xF2, 2)),
                 s16(m.load(MENU + 0x0C, 2))],
        "blur": blur_state(game),
        "cams": bb.cams_state(game),
        "bcam": bb.bosscam_state(game, BOSS),
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
    }


def blur_state(game):
    return bb.blur_state(game, MGR, ("boss08BBlurParamCB__FPfPfPUi", "boss08b"))


def request(game, case, pre):
    parts = (bb.party_tokens(game, "corbenikb", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"], case["gen_life"]]
             + bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"]))
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, 8)))


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Corbenik", ("quarantine",))
        cls.game = Game()

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(8900 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=10100):
    rs.build()
    game = Game()
    acts = set()
    total = 0
    for k in range(n):
        rnd = random.Random(seed0 + k)
        frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        acts |= {fr["act"][0] for fr in frames}
        total += len(frames) - 1
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print(f"{n} cases, {total} frames; acts reached:", sorted(acts))


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 10100)
    else:
        unittest.main()
