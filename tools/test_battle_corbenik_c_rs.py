#!/usr/bin/env python3
"""crates/piney-battle's Corbenik, third form (src/boss/corbenik/third.rs,
eye.rs, laser.rs) against Quarantine's boss08_c.cpp run natively in the
Rust VU0 machine (tools/eemu_rs.so), frame by frame with battle_probe's
`corbenikc`.

PINEY_VOLUME=quarantine (or quarantine-jp) is required. A case lays a party out as
tools/test_battle_corbenik_rs.py does, builds the third form with the
game's own constructor (ccBoss08_c::ccBoss08_c: its three killer eyes
inside it, its sixteen eyes new[]'d) at BOSS and runs ccBoss08_c::Main
frame after frame, the manager's pass before each, with scripted affects
(Kite's hits on the body and on the killer eyes, a skill's, the drain's
13, the stop's affects, a member down, the HP set to reach the half, now
and then an act forced). Compared each frame: the body's acts, movement,
place, target, HP, flags, clips and own members; each eye's and killer
eye's; the effects' slots, the party, the calls, the menu, the blur, camID,
the three cameras, the shake's slots and the boss camera, newlib's rand()
and ccRand's index.

What is not the game's here (beyond the second form's harness):
- ccBoss::Draw and SetMatrix_PosRotZYX run natively (the camera's fade
  from the active camera, game.area 1); the clip's draw only leaves its
  world matrix (+0) its local one (+0x40).
- DMY_dummy1 is a stand-in chunk with the file's place at +0x10
  (battle_probe `corbenikdummy`).
- ccBossEffExplode2Create and the arena's clump switch (CLUMP_SWITCH) only
  note themselves; the tera and reflected lasers, the eye birth and the
  charge's sparks run natively.

    PINEY_VOLUME=quarantine python3 tools/test_battle_corbenik_c_rs.py             the tests
    PINEY_VOLUME=quarantine python3 tools/test_battle_corbenik_c_rs.py bulk N [S]  N cases from seed S
"""

import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import volume  # noqa: E402
import test_battle_corbenik_rs as cb  # noqa: E402
import test_battle_corbenik_b_rs as cbb  # noqa: E402
import test_battle_enemy_ai_rs as eai  # noqa: E402
import test_battle_rs as rs  # noqa: E402
import test_battle_boss_rs as bb  # noqa: E402
from test_battle_boss_rs import f32s, listed, rnd_member, s16, s32  # noqa: E402
from test_battle_rs import F_ONE, SCN, fbits  # noqa: E402

BOSS = 0x01800000               # the ccBoss08_c (0xa4fb0 bytes, its killer eyes inside)
BOSS_SIZE = 0xA4FB0
KILLER0, KILLER_SIZE = 0x293A0, 0x293E0
EYE_SIZE = 0x293D0
SCRATCH = 0x01AC4000            # ccSys's matrix stack for SetMatrix_*
MGR, WM = cb.MGR, cb.WM
PLW, PARTY, MENU = cb.PLW, cb.PARTY, cb.MENU

WAVE, RING = 0, 3
TERA, REFRECT = 32, 33
ROW = 9
# What no name was carried to: the arena's clump switched on or off (gcmn),
# and the tera laser's glow, its falling sparks 0x60 after it.
CLUMP_SWITCH, TERA_GLOW = (0x0043A410, 0x0063F810) if volume.JAPAN else (0x0030AA40, 0x00515490)


def eff_life(kind, a=None):
    return {WAVE: 45, RING: 20}[kind]


def f32(bits):
    import struct
    return struct.unpack("<f", struct.pack("<I", bits & 0xFFFFFFFF))[0]


class Game(cbb.Game):
    """The second form's machine with the third form's hooks."""

    def __init__(self):
        super().__init__()
        self.dummy = rs.ask(["corbenikdummy"])[0]
        sym = self.sym
        energy = sym("g_energyChargeGenerator")
        self.gens.update({sym("g_generateEyeGen"): "generate_eye", energy + 0x70: "laser_charge",
                          energy + 0xE0: "tera_charge", TERA_GLOW: "tera_glow", TERA_GLOW + 0x60: "tera_fall"})
        self.dead_gen = sym("BossDeadGenerator")
        self.dead_ff = sym("BossDeadForceField")
        self.hooks_c()

    def hooks_c(self):
        h, out, hook, sym = self.m.hooks, self.out, self.hook, self.sym
        unit = [F_ONE, 0, 0, 0, 0, F_ONE, 0, 0, 0, 0, F_ONE, 0, 0, 0, 0, F_ONE]

        def anm_ct(mm, a, *_):
            mm.mem[a:a + 0x110] = bytes(0x110)
            for k, w in enumerate(unit):
                mm.store(a + 4 * k, 4, w)
                mm.store(a + 0x40 + 4 * k, 4, w)
            mm.store(a + 0x8D, 1, 1)
            mm.store(a + 0x9C, 2, 256)
            self.anms[a] = [None, 0]
            return a
        hook("__ct__5ccAnmFv", anm_ct)
        # The clip's local matrix natively; ccBoss::Draw natively (its
        # camera fade), the clip's draw only leaving its world matrix.
        h.pop(sym("SetMatrix_PosRotZYX__7ccCoordFPfPf"), None)
        h.pop(sym("Draw__6ccBossFv"), None)

        def anm_draw(mm, a, *_):
            mm.mem[a:a + 0x40] = mm.mem[a + 0x40:a + 0x80]
            return 0
        hook("Draw__5ccAnmFv", anm_draw)
        self.nops(("GetAmbient__9ccDrawEnvFPf", "SetAmbient__9ccDrawEnvFPf", "SleepDistantLight__9WORLD_MANFv"))

        base_chunk = h[sym("GetChunkAdrsF__8ccStreamFPCci")]

        def chunk(mm, s, n, *a):
            name = self.cstr(n)
            if name != "DMY_dummy1":
                return base_chunk(mm, s, n, *a)
            c = self.alloc(32, name)
            for k in range(3):
                mm.store(c + 16 + 4 * k, 4, self.dummy[k])
            mm.store(c + 28, 4, F_ONE)
            return c
        hook("GetChunkAdrsF__8ccStreamFPCci", chunk)

        base_gen = h[sym("__ct__19ccParticleGeneratorFP24ccParticleGeneratorParamP25ccParticleForceFieldParam"
                         "P25ccParticleForceFieldParamP25ccParticleForceFieldParamP25ccParticleForceFieldParam")]

        def gen(mm, a, param, ff1, *rest):
            if param == self.dead_gen:
                out.append(["gen", "dead0"])
                return a
            if param == self.dead_gen + 0x38:
                out.append(["gen", "dead1a" if ff1 == self.dead_ff + 0xC0 else "dead1b"])
                return a
            return base_gen(mm, a, param, ff1, *rest)
        hook("__ct__19ccParticleGeneratorFP24ccParticleGeneratorParamP25ccParticleForceFieldParam"
             "P25ccParticleForceFieldParamP25ccParticleForceFieldParamP25ccParticleForceFieldParam", gen)
        hook("ParticleKill__19ccParticleGeneratorFv", lambda mm, *a: out.append(["gen_kill"]) or 0)
        hook("ccBossEffExplode2Create__FPf", lambda mm, *a: out.append(["explode2"]) or 0xFFFFFFFF)
        h[CLUMP_SWITCH] = lambda mm, ea, on, *_: out.append(["clump", int(on == 1)]) or 0
        hook("EntryFade__8ccScFadeFiiiffff",
             lambda mm, f, t, mode, colour, *_: out.append(["fade", s32(t), s32(mode), colour & 0xFFFFFFFF]) or 0)
        self.nops(("SetBlendTypeAfterImage__6ccBossFUc", "ChangeClut__5ccEffFP11ccClutChunkP11ccClutChunk",
                   "Draw__5ccObjFf", "Init__5ccObjFP10ccObjChunkPP7ccCoordUi", "SetBlendType__5ccAnmFUc"))

    def effects(self):
        return self.effects_by_vtable({
            self.sym("__vt__18ccBossEffTeraLaser"): TERA, self.sym("__vt__24ccBossEffRefrectionLaser"): REFRECT,
            self.sym("__vt__14ccBossEffDrain"): cbb.DRAIN})


def killer_at(k):
    return BOSS + KILLER0 + KILLER_SIZE * k


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    frames = rnd.randrange(800, 3000) if rnd.random() < 0.6 else rnd.randrange(3000, 6000)
    max_hp = c.data.bosses[ROW]["maxHP"]
    script = []
    nsk = len(c.data.skills)
    rough = rnd.random() < 0.5
    for f in sorted(rnd.sample(range(frames), min(frames // (8 if rough else 25), 400))):
        kind = rnd.choice((0, 0, 0, 9, 10, 13, 5, 6, 15, 15, 15))
        who = rnd.randrange(1, nsk) if kind == 10 else rnd.randrange(3) if kind == 15 else 0
        p0 = rnd.randrange(-1, 900) if rnd.random() < 0.8 else rnd.randrange(900, 6000)
        p1 = rnd.randrange(1, nsk) if kind == 15 and rnd.random() < 0.5 else 0
        if kind in (5, 6, 13):
            p0 = 0
        script.append((f, kind, who, p0, p1))
    if rnd.random() < 0.6:
        f = rnd.randrange(0, frames // 2)
        script.append((f, 14, 0, rnd.choice((max_hp // 2 + 10, max_hp // 2 - 10, 50)), 0))
    if rnd.random() < 0.2:
        script.append((rnd.randrange(0, frames), 2, 0, 0, 0))
    if n > 1 and rnd.random() < 0.3:
        f = rnd.randrange(0, frames)
        who = rnd.randrange(1, n)
        script += [(f, 7, who, 1, 0), (min(frames - 1, f + rnd.randrange(30, 600)), 7, who, 0, 0)]
    if rnd.random() < 0.3:
        for _ in range(rnd.randrange(1, 3)):
            script.append((rnd.randrange(0, frames), 16, rnd.randrange(3), rnd.randrange(1, 200), 0))
    if rnd.random() < 0.6:
        for _ in range(rnd.randrange(1, 4)):
            act = rnd.choice((1, 2, 3, 3, 4, 4, 5, 5, 6, 8, 14, 20, 20, 21))
            script.append((rnd.randrange(0, frames), 8, 0, act, 0))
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
    # camera.cpp as the case lays it; a field's game.area: ccBoss::Draw's
    # fade from 7000 over 600.
    cb.statics(game, cam_id=False, denv=True)
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM)
    m.store(sys_ + 604, 4, SCRATCH)
    party = case["party"]
    game.out.clear()
    m.call(game.sym("__ct__10ccBoss08_cFv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    eyes = m.load(BOSS + 656, 4)
    frames = [game_state(game, len(party), eyes)]
    acts = cb.form_acts(game, party)
    acts[16] = lambda who, p0: cb.set_hp(game, killer_at(who % 3), p0)
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        game.frame_no = f
        for sf, kind, who, p0, p1 in case["script"]:
            if sf != f:
                continue
            if kind == 15:
                # A killer eye hit, with skill p1.
                bb.hit(game, killer_at(who % 3), p0, p1)
            elif kind in acts:
                acts[kind](who, p0)
        game.effects_pass()
        m.call(game.sym("Main__10ccBoss08_cFv"), (BOSS,))
        frames.append(game_state(game, len(party), eyes))
    return frames




def target_of(n, tgt):
    if tgt == 0:
        return -1
    if tgt == BOSS:
        return n
    if SCN <= tgt < SCN + 0x1000 * 3:
        return (tgt - SCN) // 0x1000
    return -2


def eye_state(game, a):
    m = game.m
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    return ([ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1D0, 1, True)] + f32s(m, a + 0x40, 3)
            + f32s(m, a + 0x60, 3) + f32s(m, a + 0x29350, 3) + f32s(m, a + 0x29380, 3)
            + [ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x88), ld(0x8C), ld(0x293B0)]
            + f32s(m, a + 0x293A0, 3) + f32s(m, a + 0x293C0, 3) + [ld(0x293B4), ld(0x293B8)]
            + f32s(m, a + 0x1B0, 3))


def killer_state(game, a, n):
    m = game.m
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    clip = game.anms.get(ld(0xD4), [None, 0])
    return ([ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)] + f32s(m, a + 0x40, 3)
            + f32s(m, a + 0x50, 3) + f32s(m, a + 0x60, 3)
            + [ld(0x70, 2, True), ld(0x74, 2, True), ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x1D6, 1, True),
               ld(0x1D0, 1, True), ld(0x88), ld(0x8C), ld(0x188), ld(0x18C)] + f32s(m, a + 0x190, 3)
            + [target_of(n, ld(0x78)), listed(game, a), int(ld(0x29350) != 0)] + f32s(m, a + 0x293B0, 3)
            + [ld(0x293C0), ld(0x293C4), clip[0] or "", clip[1] >> 8, ld(0x29328, 4, True), ld(0x20C, 4, True)]
            + f32s(m, a + 0x1B0, 3))


def game_state(game, n, eyes):
    m = game.m
    a = BOSS
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    anm = ld(0xD4)
    clip = game.anms.get(anm, [None, 0])
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    third = ([ld(0xA4F44, 4, True), ld(0xA4F48, 4, True), int(ld(0xA4F4C) != 0)] + f32s(m, a + 0xA4F60, 3)
             + f32s(m, a + 0xA4F70, 3) + [int(ld(0xA4F80) != 0), ld(0xA4F88, 4, True), ld(0xA4F8C, 4, True),
                                          int(ld(0xA4F90) != 0)]
             + f32s(m, a + 0xA4FA0, 3) + f32s(m, a + 0x1B0, 3)
             + [[int(ld(0x29358 + 4 * k) != 0) for k in range(16)]]
             + [ld(0x29328, 4, True), ld(0x2932C, 4, True), ld(0x20C, 4, True), ld(0x210, 4, True)])
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "move": [ld(0x188), ld(0x18C)] + f32s(m, a + 0x190, 3),
        "tgt": [target_of(n, ld(0x78)), ld(0x180), ld(0x184)] + f32s(m, a + 0x160, 3),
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
        "third": third,
        "eyes": [eye_state(game, eyes + EYE_SIZE * k) for k in range(16)],
        "killers": [killer_state(game, killer_at(k), n) for k in range(3)],
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [bb.menu_word(m, o) for o in (0xFE, 0x100, 0x26, 0x14, 0xF0, 0xF2, 0x0C)],
        "blur": cbb.blur_state(game),
        "cams": bb.cams_state(game),
        "bcam": bb.bosscam_state(game, BOSS),
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
    }


def request(game, case, pre):
    parts = (bb.party_tokens(game, "corbenikc", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"], case["gen_life"]]
             + bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"]))
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, ROW)))


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Corbenik", ("quarantine",))
        cls.game = Game()

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(9100 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=10300):
    rs.build()
    game = Game()
    acts = set()
    kacts = set()
    total = 0
    for k in range(n):
        rnd = random.Random(seed0 + k)
        frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        acts |= {fr["act"][0] for fr in frames}
        kacts |= {kl[0] for fr in frames for kl in fr["killers"]}
        total += len(frames) - 1
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print(f"{n} cases, {total} frames; acts reached:", sorted(acts), "killer acts:", sorted(kacts))


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 10300)
    else:
        unittest.main()
