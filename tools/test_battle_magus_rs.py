#!/usr/bin/env python3
"""crates/piney-battle's Magus (src/boss/magus.rs, magus/leaf.rs) against
Mutation's boss03.cpp run natively in the Rust VU0 machine
(tools/eemu_rs.so), frame by frame with battle_probe's `magus`.

PINEY_VOLUME=mutation is required: Magus is fought in Mutation, and the
port plays Mutation with Mutation's code (gcmn 0x0049da20-0x004a7974).

A case lays a party of one to three members out on the command lists
(tools/test_battle_rs.py's scene), builds Magus with the game's own
constructor (ccBoss03::ccBoss03, with its twelve ccBoss03Leaf) at BOSS and
runs ccBoss03::Main frame after frame, with ccBossEffManager::Draw's pass
before each, scripted affects between frames (Kite's hits on Magus and on
its leaves, the protect gauge and its break, the drain's 13 and 21) and the
menu's type changing. Compared each frame: Magus's acts, movement, place,
target, HP and gauge, flags, clips and own members (Mutation's layout);
its laser shocks; each leaf's acts, place, HP, lists, clip and own
members, its countdown, blink and burst; the effects' slots; the party's HP
and hold; the calls (sounds, flashes, cinema, stage, particles, skills, fly
fonts, hit marks); the menu's words; camID, the three cameras and the
shake's slots; newlib's rand() and ccRand's index.

What is not the game's here:
- The party's affects are off (affectFunc 0): Magus's hits are compared by
  what EntryAffect stores and the rand() they draw.
- The files: GetCCSAdrs, GetChunkAdrsF, the clumps and effect objects are
  stand-ins; ccAnm's SetAnm and _AnimateForward follow the clips' lengths
  (battle_probe `magusclips`, from x31 and xeffect). DMY_center01 is the
  case's centre. The body's leaves (EXT_ex31leaf*, OBJ_ex31ligh,
  OBJ_ex31les*) are stand-in objects: each leaf hangs at the case's place
  (its world matrix), and a shock's beam (ccHitCheckLM) misses every
  case's nth call.
- The WaveShock, the dead effect and a leaf's ring are stand-ins with the
  port's lives (test_effect_lives checks those against the game's); the
  needles (ccBossEffNeedle) run natively, drawing nothing.
- The particle generators, dust, bursts and fonts only note their start;
  camera.cpp runs natively over the case's cameras (test_battle_boss_rs.py
  `put_cams`); W2P/P2W are identity and CollisionDetection finds nothing. A skill's request sets the caster's
  skillID and status 9 when cast through it (flag set), as the port's
  request does.
- Some cases force a while of m_bDropping 0 with the laser reserved, a
  state the game never reaches (docs/engine/boss-magus.md), so that act
  30 and the leaves' Order(28) and act 23 run.

    PINEY_VOLUME=mutation python3 tools/test_battle_magus_rs.py             the tests
    PINEY_VOLUME=mutation python3 tools/test_battle_magus_rs.py bulk N [S]  N cases from seed S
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
from test_battle_boss_rs import f32s, listed, rnd_member, s16, s32  # noqa: E402
from test_battle_rs import F_ONE, SCN, fbits  # noqa: E402

BOSS = 0x01300000               # the ccBoss03 (Mutation's 0x52a70 bytes)
FAKE = 0x01360000               # stand-in streams, chunks, objects and effects
MGR = 0x01380000                # _g_bossEffManager (0x1038 bytes)
STAGE = 0x01390000              # the stage fader
WM = 0x013B0000                 # worldman and its event area's stream
SLAVES = 0x01400000             # operator new[]: the twelve ccBoss03Leaf
PLW, PARTY = inf_va(0x007302E0), inf_va(0x00730310)
MENU = 0x01020000               # test_battle's ccMenu
BOSS_SIZE = bb.size_of("ccBoss03", 0x52A70)
LEAF_SIZE = bb.size_of("ccBoss03Leaf", 0x29810)

# The stand-in effects' kinds (battle_probe's eff_num) and lives.
WAVE, DEAD, NEEDLE, RING = 0, 5, 11, 12


def eff_life(kind):
    """The Draws piney_battle::boss::Eff::draw gives a stand-in."""
    return {WAVE: 45, DEAD: 120, RING: 20}[kind]


def fvec(v):
    return [fbits(x) for x in v]


class Game(bb.BossGame):
    """The machine with Magus's hooks."""

    CLIPS = "magusclips"
    FAKE, HEAP, MGR, STAGE = FAKE, SLAVES, MGR, STAGE
    ANM_CHUNK = (0x94, 0xA8)    # anmChunk (+0x94, which a leaf's Order(28) reads) and +0xa8

    def own(self):
        self.gens = {}          # a particle generator -> its name
        self.center, self.push, self.frame_no = [0, 0, 0, F_ONE], [0, 0], 0
        self.miss, self.hit_calls = 0, 0
        self.subst = {}         # GetSubstAdrs's pattern -> the stand-in objects it finds

    def obj(self, name, pos=None):
        """A stand-in ccObj named `name` (its chunk's name at +0x90 + 8),
        with a parent and, given `pos`, that world place."""
        m = self.m
        o = self.alloc(0xB0)
        ch = self.alloc(8 + len(name) + 1)
        m.mem[ch + 8:ch + 8 + len(name)] = name.encode()
        m.store(o + 0x90, 4, ch)
        m.store(o + 0x80, 4, 1)
        for k in range(4):
            m.store(o + 0x10 * k + 4 * k, 4, F_ONE)
        if pos is not None:
            for k in range(3):
                m.store(o + 0x30 + 4 * k, 4, pos[k])
        return o

    def boss_hooks(self):
        out, hook, sym = self.out, self.hook, self.sym
        self.hook_new(scalar=False)
        self.hook_chunks()
        self.hook_objs()

        def reset(mm, r, n, *_):
            mm.store(r, 4, 0)
            mm.store(r + 4, 2, 0)
            mm.store(r + 6, 2, n & 0xFFFF)
            return 0
        hook("Reset__19ccSubstSearchResultFUs", reset)

        def subst(mm, anm, pat, r, *_):
            p = self.cstr(pat)
            objs = self.subst.get(p, [])
            tbl = self.alloc(8 * max(len(objs), 1))
            for k, o in enumerate(objs):
                mm.store(tbl + 8 * k, 4, o)
                mm.store(tbl + 8 * k + 4, 2, 2304)
            mm.store(r, 4, tbl)
            mm.store(r + 4, 2, len(objs))
            return 0
        hook("GetSubstAdrs__5ccAnmFPCcP19ccSubstSearchResult", subst)
        self.hook_anm_ct()
        self.nops(bb.CLUMP_NOPS + (
            "ApplyClump__5ccAnmFP7ccClumpP8ccStream", "Init__8ccEffObjFP10ccEffChunk",
            "Init__5ccObjFP10ccObjChunkPP7ccCoordUi", "_SetLWMatrix__7ccCoordFv", "__dla__FPv",
            "DrawParts__6ccBossFP5ccAnmi", "DrawBossEffect__6ccBossFv", "ccSqFade__FiUsiUc",
            "SetHitSW__9ccCharHitFi", "SetActiveLayer__9WORLD_MANFi", "Draw__5ccEffFPfUs", "Draw__5ccObjFf",
            "SetFogBlend__9ccDrawEnvFfUi", "ResetFogBlend__9ccDrawEnvFv", "SetType__6ccFontFi",
            "ccParticleExplode__FPfPffi", "DrawPartsClump__6ccBossFP7ccClump"))
        self.hook_push()
        self.hook_flash()
        hook("EntryFlash2__8ccScFadeFiiiffff",
             lambda mm, f, t0, t1, c, *_: out.append(["flash2", s32(t0), s32(t1), c & 0xFFFFFFFF]) or 0)
        self.hook_flash3()
        hook("ccSeOnNote__Fic", lambda mm, se, n, *_: out.append(["senote", s32(se), n & 0xFF]) or 0)
        hook("ccSeOn3DLoop__FiPf", lambda mm, se, *_: out.append(["seloop", s32(se)]) or 5)
        hook("ccSeOffLoop__Fii", lambda mm, se, *_: out.append(["seoff", s32(se)]) or 0)
        self.hook_notes((("ccEnemyEffDust__FPfif", "dust"),))
        hook("EntryAfterImageAnm__6ccBossFP5ccAnmPfPfP17ENTRYAFTERIMAGE_T",
             lambda mm, a0, a1, *a: out.append(["afterimage_leaf", s32(mm.load(a1 + 0x98, 4)),
                                                *bb.image_words(mm, mm.r[8] & 0xFFFFFFFF)]) or 0)
        hook("effSmokeRock__FPfPffiii", lambda mm, p, r, *a: out.append(["shock_burst", mm.load(r + 8, 4)]) or 0)

        def hit_lm(mm, *_):
            # One call a shock's Draw, in order: the case's misses.
            k = self.hit_calls
            self.hit_calls += 1
            miss = self.miss > 0 and (self.frame_no + k) % self.miss == 0
            mm.f[0] = 0xBF800000 if miss else fbits(0.5)
            return 0
        hook("ccHitCheckLM__FPfPfUi", hit_lm)

        tables = {sym("g_thunderGenerator"): ("g_thunder", sym("g_thunderForceField")),
                  sym("g_leafDeadGen"): ("g_leafDead", sym("g_leafDeadFF")),
                  sym("g_energyChargeGenerator"): ("g_energyCharge", sym("g_energyChargeForceField")),
                  sym("g_leafMarkerGen"): ("g_leafMarker", sym("g_leafMarkerFF"))}

        def gen_ct(mm, a, param, ff, *_):
            # What the constructor (not run) leaves that the makers read on:
            # distSW 1, gSync and syncPosType 0, pTexMod -1, no syncPos.
            self.gens[a] = (param, [ff] + [mm.r[k] & 0xFFFFFFFF for k in (7, 8, 9)])
            mm.store(a + 4, 1, 1)
            mm.store(a + 5, 1, 0)
            mm.store(a + 0x18, 4, 0)
            mm.store(a + 0x2C, 2, 0xFFFF)
            return a
        hook("__ct__19ccParticleGeneratorFP24ccParticleGeneratorParamP25ccParticleForceFieldParamP25"
             "ccParticleForceFieldParamP25ccParticleForceFieldParamP25ccParticleForceFieldParam", gen_ct)

        def held(mm, g):
            """The leaf member that keeps generator g: its marker's two,
            its charge."""
            for k in range(12):
                lf = leaf_of(mm, k)
                for j in range(2):
                    if mm.load(lf + bb.own("ccBoss03Leaf", 0x294A0) + 4 * j, 4) == g:
                        return ["marker", k, j]
                if mm.load(lf + bb.own("ccBoss03Leaf", 0x29650), 4) == g:
                    return ["charge", k]
            return None

        def gen_start(mm, a, *_):
            param, ffs = self.gens.get(a, (0, [0, 0, 0, 0]))
            base = max((b_ for b_ in tables if b_ <= param and (param - b_) % 0x38 == 0), default=None)
            if base is None:
                out.append(["particles", "?"])
                return 0
            name, ffb = tables[base]
            sync = mm.load(a + 0x18, 4)
            place = ["at"] + [mm.load(a + 0x60 + 4 * k, 4) for k in range(3)]
            if sync:
                ks = [k for k in range(12) if leaf_of(mm, k) + bb.own("ccBoss03Leaf", 0x29420) == sync]
                place = ["marker", ks[0]] if ks else ["?", sync]
            flags = mm.load(a + 4, 1)
            out.append(["particles", name, (param - base) // 0x38, [(f - ffb) // 0x20 for f in ffs if f],
                        flags & 1, (flags >> 1) & 1, s16(mm.load(a + 0x2C, 2)), place, held(mm, a)])
            return 0
        hook("startParticleGenerator__FP19ccParticleGenerator", gen_start)
        hook("ccCheckParticleGenerator__FP19ccParticleGenerator", lambda mm, *a: 1)

        def gen_kill(mm, g, *_):
            h = held(mm, g)
            out.append(["kill", h] if h else ["kill"])
            return 0
        hook("ParticleKill__19ccParticleGeneratorFv", gen_kill)
        # The countdown's number over a leaf.
        self.hook_count()
        for name, kind in (("ccBossEffWaveShockCreate__FPfPff", WAVE), ("ccBossEffDeadCreate__FPfPfi", DEAD),
                           ("ccBossEffAutoSamonRingCreate__FPfPfPfi", RING)):
            hook(name, self.stand_in(kind, lambda mm, a, kind=kind: eff_life(kind)))
        self.hook_skills()

    def effects_pass(self):
        self.manager_pass()

    def effects(self):
        return self.effects_by_vtable({self.sym("__vt__15ccBossEffNeedle"): NEEDLE})


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    for p in party:
        if rnd.random() < 0.2:
            p.cond[rnd.choice((8, 9, 10, 11, 13, 14))] = rnd.randrange(1, 100)
    frames = rnd.randrange(600, 3000) if rnd.random() < 0.7 else rnd.randrange(3000, 7000)
    max_pp = c.data.bosses[2]["maxPP"]
    script = []
    # Hits on the leaves, some hard enough to kill them, and on Magus;
    # the gauge set now and then (past half brings the laser).
    rough = rnd.random() < 0.5
    for f in sorted(rnd.sample(range(frames), min(frames // (8 if rough else 25), 300))):
        kind = rnd.choice((0, 1, 4, 5, 5, 5, 5))
        who = rnd.randrange(0, 12)
        p0 = {0: rnd.randrange(-1, 900), 1: rnd.randrange(0, max_pp + 1), 4: rnd.choice((0, 0, rnd.randrange(0, 300))),
              5: rnd.randrange(-1, 400 if rough else 150)}[kind]
        script.append((f, kind, who, p0))
    if rnd.random() < 0.45:
        f = rnd.randrange(frames // 3, frames)
        script += [(f, 2, 0, 0), (f, 3, 0, 0)]
        # Magus's own skills (pattern 10) end now and then (kind 6), so the
        # Epitaph's patterns go on.
        g = f + rnd.randrange(40, 160)
        while g < frames:
            script.append((g, 6, 0, 0))
            g += rnd.randrange(40, 160)
        if rnd.random() < 0.4:
            g = f + rnd.randrange(1, 600)
            while g < frames:
                script.append((g, 0, 0, rnd.randrange(300, 900)))
                g += rnd.randrange(2, 30)
    # Outside the game's reach (worklog 428): a while with m_bDropping 0
    # and the laser reserved each frame, so that a neutral with leaves down
    # takes act 30 and its leaves their act 23.
    if rnd.random() < 0.35:
        a = rnd.randrange(0, frames)
        script += [(g, 7, 0, 0) for g in range(a, min(frames, a + rnd.randrange(200, 1500)))]
    script.sort(key=lambda s: s[0])
    # A while when Magus is pushed out of something each frame (act 8).
    push = [0, 0]
    if rnd.random() < 0.4:
        a = rnd.randrange(0, frames)
        push = [a, a + rnd.randrange(60, 250)]
    menus = []
    a = 0
    while a < frames and rnd.random() < 0.7:
        a += rnd.randrange(20, 300)
        menus += [(a, rnd.choice((0, 5, 74))), (a + rnd.randrange(1, 60), -1)]
        a = menus[-1][0]
    center = [fbits(rnd.uniform(-300, 300)), fbits(rnd.uniform(-300, 300)), 0, F_ONE]
    leaves = [[fbits(rnd.uniform(-700, 700)), fbits(rnd.uniform(-1200, 200)), fbits(rnd.uniform(0, 500))]
              for _ in range(12)]
    # The shocks' objects' places, from their own draws (the cases' other
    # draws as before).
    srnd = random.Random(leaves[0][0])
    shocks = [[fbits(srnd.uniform(-700, 700)), fbits(srnd.uniform(-1200, 200)), fbits(srnd.uniform(500, 1500))]
              for _ in range(12)]
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center,
            "leaves": leaves, "shocks": shocks, "miss": rnd.choice((0, 0, 3, 5, 7)), "push": push,
            "rand": rnd.randrange(0, 1 << 63), "seed": rnd.randrange(1, 1 << 32), "mti": rnd.randrange(1, 624),
            "count": rnd.randrange(0, 1000)}
    # Drawn last, so the cases of a seed are the ones before the blur.
    case.update(bb.blur_case(rnd))
    case.update(bb.draw_case(rnd))
    return case


def leaf_of(m, k):
    return m.load(BOSS + bb.at(0x290), 4) + LEAF_SIZE * k


def run_game(game, case):
    m = game.m
    game.gens.clear()
    game.miss = case["miss"]
    game.push = case["push"]
    game.frame_no = 0
    game.hit_calls = 0
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM)
    # The font the countdown's number is written to: a stand-in.
    m.store(game.sym("font"), 4, game.alloc(0x200))
    m.store(WM + 0x800 + 420, 4, WM + 0x1000)
    game.subst = {
        "EXT_ex31leaf*": [game.obj("OBJ_ex31leaf" if k == 0 else f"OBJ_ex31leaf{k:02}", case["leaves"][k])
                          for k in range(12)],
        "OBJ_ex31ligh": [game.obj(f"OBJ_ex31ligh{k:02}") for k in range(12)],
        "OBJ_ex31les*": [game.obj(f"OBJ_ex31les{5 * k:02}", case["shocks"][k]) for k in range(12)],
    }
    party = case["party"]
    game.out.clear()
    m.call(game.sym("__ct__8ccBoss03Fv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]

    def leaf_hit(who, p0):
        # A leaf on the list, alive and shown.
        lf = leaf_of(m, who)
        if listed(game, lf) and s16(m.load(lf + 8, 2)) == 0 and m.load(lf + bb.at(0x1D4), 1) == 0:
            bb.hit(game, lf, p0)

    def grow_now(who, p0):
        m.store(BOSS + bb.own("ccBoss03", 0x526F4), 4, 0)
        m.store(BOSS + bb.own("ccBoss03", 0x526F8), 4, 1)
    acts = {0: lambda who, p0: bb.hit(game, BOSS, p0), 1: lambda who, p0: bb.set_gauge(game, BOSS, p0),
            2: lambda who, p0: bb.affect(game, BOSS, 13), 3: lambda who, p0: bb.affect(game, BOSS, 21),
            4: lambda who, p0: bb.set_restore(game, BOSS, p0), 5: leaf_hit,
            6: lambda who, p0: bb.stop_skill(game, BOSS), 7: grow_now}
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        game.frame_no = f
        game.hit_calls = 0
        for sf, kind, who, p0 in case["script"]:
            if sf == f and kind in acts:
                acts[kind](who, p0)
        game.effects_pass()
        m.call(game.sym("Main__8ccBoss03Fv"), (BOSS,))
        frames.append(game_state(game, len(party)))
    return frames


def fields(m, base, spec):
    """The members at `base` by (offset, kind): 'i' an int, 'h' a short,
    'b' a signed byte, 'u' an unsigned byte, 'f' a float's bits, 'v' a
    vector's x, y and z, 'n' an int's being other than -1, 'p' a pointer
    set."""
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
        elif kind == "n":
            out.append(int(s32(m.load(a, 4)) != -1))
        elif kind == "p":
            out.append(int(m.load(a, 4) != 0))
        elif kind == "q":
            g = m.load(a, 4)
            out.append(int(g != 0 and m.load(g + 5, 1) & 1))
        else:
            out += f32s(m, a, 3)
    return out


# ccBoss03's own members (Mutation's offsets): m_actCnt, m_bIsNeutralAnm,
# m_atkWait, m_fPrevRise, m_laserFlash, m_growInterval, m_bEpitaph,
# m_camID, m_shockIdx, m_bPrepareExplodeAll, m_bDropping, m_breserveLaser,
# m_bExplosion, m_dmgCount, m_bHighDrive, m_bReserveLeafDrop,
# m_explodeLeafNum, m_laserCount, m_leafGrowSE (a voice), +0x52720-c,
# m_blurRad, m_blurScale, m_bNoLeaf, m_camCount, m_vecPrevLaser,
# m_vecPrevDirc; ccBoss's actPos and actDirc, m_animateChase's fade,
# stopTime, stopCounter, patIndex, patNum.
MAGUS = bb.owned("ccBoss03", [
          (0x526C0, "i"), (0x526D0, "i"), (0x526D4, "i"), (0x526D8, "f"), (0x526DC, "i"), (0x526E0, "i"),
          (0x526E4, "i"), (0x526E8, "i"), (0x526EC, "i"), (0x526F0, "i"), (0x526F4, "i"), (0x526F8, "i"),
          (0x526FC, "i"), (0x52700, "i"), (0x52704, "i"), (0x5270C, "i"), (0x52710, "i"), (0x52714, "i"),
          (0x5271C, "n"), (0x52720, "i"), (0x52724, "i"), (0x52728, "i"), (0x5272C, "i"), (0x52730, "f"),
          (0x52734, "f"), (0x52A40, "i"), (0x52A44, "i"), (0x52A50, "v"), (0x52A60, "v"), (0x1B0, "v"),
          (0x1C0, "v"), (0x52540 + 0x120, "f"), (0x29328, "i"), (0x2932C, "i"), (0x20C, "i"), (0x210, "i")])
# A leaf's own: orderNum, m_actCnt, m_bAnmEnd, m_expCntr, m_expAlpha,
# m_expAlphaSpd, m_expBaseAlpha, m_expScale, m_expScaleSpd, m_vecRot,
# m_bPrepareExplode, m_bDrop, m_blinkInterval, m_blinkBaseTime, m_bBlink,
# m_bExplode, m_fShockScale, m_transparency, m_transSpd, m_exitAlpha, the
# marker's m_forbid, m_bInitAtOnce and fade, the burst's two DRAWSTATUS,
# m_charge.
LEAF = bb.owned("ccBoss03Leaf", [
         (0x2B8, "i"), (0x296B0, "i"), (0x296B4, "i"), (0x296B8, "i"), (0x296BC, "f"), (0x296C0, "f"),
         (0x296C4, "f"), (0x296C8, "f"), (0x296CC, "f"), (0x296D0, "v"), (0x297E0, "i"), (0x297E4, "i"),
         (0x297E8, "i"), (0x297EC, "i"), (0x297F0, "i"), (0x297F4, "i"), (0x297F8, "f"), (0x297FC, "f"),
         (0x29800, "f"), (0x29804, "f"), (0x29370 + 0x138, "i"), (0x29370 + 0x13C, "i"),
         (0x29370 + 0x120, "f")]
        + [(0x295E0 + 0x30 + 4 * k, "f") for k in range(6)] + [(0x295E0 + 0x48 + 4 * k, "f") for k in range(6)]
        + [(0x29650, "p"), (0x29420, "v"), (0x294A0, "q"), (0x294A4, "q")])


def leaf_state(game, a):
    m = game.m
    ld = lambda o, s=4, sg=False: m.load(a + bb.at(o), s, sg)  # noqa: E731
    clip = game.anms.get(ld(0xD4), [None, 0])
    return ([ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)]
            + f32s(m, a + 0x40, 3) + f32s(m, a + 0x60, 3)
            + [ld(0x70, 2, True), ld(0x74, 2, True), ld(0x1D0, 1, True), ld(0x1D1, 1, True), listed(game, a),
               clip[0] or "", clip[1] >> 8, ld(0x88), ld(0x8C)] + fields(m, a, LEAF))


def game_state(game, n):
    m = game.m
    a = BOSS
    ld = lambda o, s=4, sg=False: m.load(a + bb.at(o), s, sg)  # noqa: E731
    anm = ld(0xD4)
    wave = m.load(a + bb.own("ccBoss03", 0x29358), 4)
    clip = game.anms.get(anm, [None, 0])
    wclip = game.anms.get(wave, [None, 0])
    tgt = ld(0x78)
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    shocks = []
    for k in range(12):
        s = a + bb.own("ccBoss03", 0x52740) + 0x40 * k
        shocks.append([m.load(s + 0x30, 4, True), m.load(s + 0x34, 4), m.load(s + 0x38, 4, True),
                       m.load(s + 0x3C, 4, True)])
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "move": [ld(0x188), ld(0x18C)] + f32s(m, a + bb.at(0x190), 3),
        "tgt": [(tgt - SCN) // 0x1000 if tgt else -1, ld(0x180), ld(0x184)],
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
        "magus": fields(m, a, MAGUS),
        "shocks": shocks,
        "leaves": [leaf_state(game, leaf_of(m, k)) for k in range(12)],
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [bb.menu_word(m, o) for o in (0xFE, 0x100, 0x26, 0x14, 0xF0, 0xF2)],
        "blur": bb.blur_state(game, MGR),
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
        "cams": bb.cams_state(game),
        "bcam": bb.bosscam_state(game, BOSS),
    }


def request(game, case, pre):
    """The probe's `magus` request."""
    parts = (bb.party_tokens(game, "magus", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"], case["miss"]]
             + case["push"])
    for p in case["leaves"]:
        parts += p
    for p in case["shocks"]:
        parts += p
    parts += bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"])
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, 2)))


# The stand-ins' Creates as Magus calls them (pos and dirc aside): the
# WaveShock, the dead effect, a leaf's ring (model 195, DeadEffect's
# parameter (0.5, 1, 0, 40)).
CREATES = {
    WAVE: ("ccBossEffWaveShockCreate__FPfPff", "pd", [1.0], ()),
    DEAD: ("ccBossEffDeadCreate__FPfPfi", "pp", [], (0,)),
    RING: ("ccBossEffAutoSamonRingCreate__FPfPfPfi", "pdq", [], (195,)),
}


def native_life(game, kind):
    """As bb.native_life, the ring's parameter DeadEffect's; the game's own
    particle check (the cases hold every generator alive, the grow's
    charges; none is here, as Innis's harness measures them)."""
    name, ptrs, floats, ints = CREATES[kind]
    return bb.native_life(game, name, ptrs, floats, ints,
                          bb.NATIVE_VECS[:2] + (("q", (0.5, 1.0, 0.0, 40.0)),), fade=False,
                          each=bb.end_generator if bb.EARLY and kind == DEAD else bb.NOP)


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Magus", ("mutation",))
        cls.game = Game()

    def test_effect_lives(self):
        for kind, (name, *_) in CREATES.items():
            with self.subTest(name):
                self.assertEqual(native_life(self.game, kind), eff_life(kind))

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(7500 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=9500):
    rs.build()
    game = Game()
    acts = set()
    leaf_acts = set()
    for k in range(n):
        rnd = random.Random(seed0 + k)
        frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        acts |= {fr["act"][0] for fr in frames}
        leaf_acts |= {lf[2] for fr in frames for lf in fr["leaves"]}
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print("acts reached:", sorted(acts), "leaves':", sorted(leaf_acts))


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 9500)
    else:
        unittest.main()
