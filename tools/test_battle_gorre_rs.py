#!/usr/bin/env python3
"""crates/piney-battle's Gorre (src/boss/gorre.rs, gorre/brother.rs) against
Outbreak's boss05.cpp run natively in the Rust VU0 machine (tools/eemu_rs.so),
frame by frame with battle_probe's `gorre`.

PINEY_VOLUME=outbreak is required: Gorre is fought in Outbreak, and the port
plays it with Outbreak's code (gcmn 0x00497010-0x0049e590, and the base
ccBoss under it, each of the two ccBoss05Brothers too).

A case lays a party of one to three members out on the command lists
(tools/test_battle_rs.py's scene), builds Gorre with the game's own
constructor (ccBoss05::ccBoss05) at BOSS - which builds both brothers in
turn, `operator new[]`'d - and runs ccBoss05::Main frame after frame (which
runs each brother's own Main under it), with ccBossEffManager::Draw's pass
before each, scripted affects between frames (Kite's on Gorre and on either
brother: hits, the drain's 13 and 21, heals; a member down) and the menu's
type changing. Compared each frame: Gorre's own acts, movement, place,
target, HP, flags, clips and pattern; each brother's the same, plus its
own formation offset (`m_posB`) and id; the effects alive (Gorre's and
both brothers', unordered, and their slots left out of the calls: the
game keeps one manager array the three share, the port keeps each its
own), the lists, the party's HP and hold, the calls (sounds, flashes,
cinema, stage, skills, fly fonts, hit marks), the menu's words, camID, the
three cameras, the shake's slots and the boss camera, newlib's rand() and
ccRand's index.

What is not the game's here:
- The party's affects are off (affectFunc 0): the boss's hits are compared
  by what EntryAffect stores and the rand() they draw.
- The files: GetCCSAdrs, GetChunkAdrsF, the clumps, lights and effect
  objects are stand-ins; ccAnm's SetAnm and _AnimateForward follow the
  clips' lengths (battle_probe `gorreclips`, from x51 and xeffect).
  DMY_center01 is the case's centre.
- The WaveShock, the FinalPhotonFlash and the dead effect are stand-ins
  with the port's lives (test_effect_lives checks those against the
  game's Create and Draw run natively); effSkillStart's controller is a
  stand-in whose endFlag comes after SKILL_START_LIFE.
- camera.cpp and the boss camera run natively over the case's cameras
  (test_battle_boss_rs.py `put_cams`), the pad at rest. W2P/P2W are
  identity and CollisionDetection finds nothing but in the case's push. A skill's request sets the caster's
  skillID and status 9 when cast through it (flag set), as the port's does.

    PINEY_VOLUME=outbreak python3 tools/test_battle_gorre_rs.py             the tests
    PINEY_VOLUME=outbreak python3 tools/test_battle_gorre_rs.py bulk N [S]  N cases from seed S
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

BOSS = 0x01300000               # the ccBoss05 (0x29410 bytes)
FAKE = 0x01340000               # stand-in streams, chunks, objects and effects
MGR = 0x01380000                # _g_bossEffManager (0x1038 bytes): shared by Gorre and both brothers
STAGE = 0x01390000              # the stage fader
WM = 0x013B0000                 # worldman and its event area
HEAP = 0x01600000               # operator new and new[] for the two brothers
PLW, PARTY = inf_va(0x007302E0), inf_va(0x00730310)
MENU = 0x01020000               # test_battle's ccMenu
BOSS_SIZE = 0x29410

# The brothers' scripted affects: the kind's EntryAffect type and p1.
BROTHER_AFFECTS = {5: (1, 1), 10: (1, 0), 11: (1, 2), 6: (13, 0), 8: (7, 0), 9: (21, 0)}

# The stand-in effects' kinds (battle_probe's eff_num).
WAVE, DEAD, FINAL = 0, 5, 16
SKILL_START_LIFE = 8


def eff_life(kind):
    """The Draws piney_battle::boss::Eff::draw gives a stand-in, measured
    against the game's own Create and Draw run natively
    (test_effect_lives): the WaveShock (45), the dead effect (120), and
    ccBossEffFinalPhotonFlashCreate's (72: 1000.0 counted down by 100.0 a
    Draw, 11 calls to go under 0, then 61 more before m_bEnabled clears)."""
    return {WAVE: 45, DEAD: 120, FINAL: 72}[kind]


class Game(bb.BossGame):
    """The machine with Gorre's hooks."""

    CLIPS = "gorreclips"
    FAKE, HEAP, MGR, STAGE = FAKE, HEAP, MGR, STAGE
    ANM_CHUNK = (0xA8,)

    def own(self):
        self.starts = {}        # a stand-in skill start -> its count
        self.center, self.push, self.frame_no = [0, 0, 0, F_ONE], [0, 0], 0

    def boss_hooks(self):
        m, h, out, hook = self.m, self.m.hooks, self.out, self.hook
        self.hook_new()
        self.hook_chunks()
        self.nops(("__ct__7ccLightFsSc", "__ct__15ccBufferReverceFv"), bb.THIS)
        self.nops(bb.TEMPLATE_NOPS + ("SetFogBlend__9ccDrawEnvFfUi",))
        self.hook_anm_ct()
        self.hook_push()
        self.hook_flash()
        hook("ccSeOnNote__Fic", lambda mm, se, n, *_: out.append(["senote", s32(se), n & 0xFF]) or 0)

        # A brother's trail and wave: which brother, the anm's frameNow, its
        # place and turn (`EntryAfterImageAnm(+0xd4, p, +0x40, +0x60)`,
        # `anmw.SetMatrix_PosRotZYX(+0x40, +0x60)` then `DrawParts`).
        def shown(key, who, anm, *words):
            k = next((j for j in range(2) if br_of(m, j) == who), -1)
            pos = [m.load(who + 0x40 + 4 * j, 4) for j in range(3)]
            out.append([key, k, s32(m.load(anm + 0x98, 4))] + pos + [m.load(who + 0x68, 4), *words])
            return 0
        hook("EntryAfterImage__6ccBossFP17ENTRYAFTERIMAGE_T",
             lambda mm, who, t, *a: shown("afterimage", who, mm.load(who + 0xD4, 4), *bb.image_words(mm, t)))
        hook("DrawParts__6ccBossFP5ccAnmi", lambda mm, who, anm, *a: shown("drawparts", who, anm))
        # SwitchLayer is unnamed in Outbreak's build (0x00417db0, cited in
        # docs/engine/boss-fidchell.md's covers): OnThinkKerse calls it as
        # the 1st and 2nd unnamed callee, OnThinkSkill and OnThinkMagic as
        # the 1st and 3rd (the 2nd is the skill-name cinema helper,
        # 0x004733b0, not compared here).
        switch_layer = lambda mm, *a: out.append(["switch_layer"]) or 0  # noqa: E731
        for fn, idxs in (("OnThinkKerse__8ccBoss05Fv", (0, 1)), ("OnThinkSkill__8ccBoss05Fv", (0, 2)),
                         ("OnThinkMagic__8ccBoss05Fv", (0, 2))):
            for i in idxs:
                h[volume.callee(fn, i)] = switch_layer
        self.nops(("ccEvVoiceRequest__Fii", "ccEvVoiceStop__Fv"))
        # A brother's shield against the kind it resists: noted with its
        # kind, no element (its shape: test_effect_skill_rs's brothershield).
        hook("effResistantShield__FP6ccCharii", lambda mm, ch, magic, *a: out.append(["shield", s32(magic)]) or 0)
        for name, kind in (("ccBossEffWaveShockCreate__FPfPff", WAVE), ("ccBossEffFinalPhotonFlashCreate__FPf", FINAL),
                           ("ccBossEffDeadCreate__FPfPfi", DEAD)):
            hook(name, self.stand_in(kind, lambda mm, a, kind=kind: eff_life(kind)))

        def skill_start(mm, ch, sid, *_):
            out.append(["skill_start", s32(sid)])
            e = self.alloc(0xC0)
            self.starts[e] = 0
            return e
        hook("effSkillStart__FP6ccChariii", skill_start)
        self.hook_skills()

    def effects_pass(self):
        """ccBossEffManager::Draw's pass, shared by Gorre and both
        brothers."""
        self.manager_pass(self.starts, SKILL_START_LIFE)

    def effects(self):
        """Every alive (kind, enabled) pair in the shared manager, sorted:
        the port keeps Gorre's and each brother's own separate, so slot
        index cannot be compared, only which kinds are alive."""
        m = self.m
        return sorted((self.effs[e][0], m.load(e, 1)) for _, e in self.slots() if e in self.effs)


TIMED = (0, 1, 2, 4, 5, 6, 8, 9, 10, 11, 12, 13)


def buff(p0):
    """Kind 12's word as battle_probe's `buff` reads it: (field, value -8..7,
    time in tens of frames)."""
    w = p0 & 0xFFFF
    return w & 0xF, ((w >> 4) & 0xF ^ 8) - 8, (w >> 8) * 10


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    for p in party:
        if rnd.random() < 0.2:
            p.cond[rnd.choice((8, 9, 10, 11, 13, 14))] = rnd.randrange(1, 100)
    frames = rnd.randrange(800, 3000) if rnd.random() < 0.6 else rnd.randrange(3000, 7000)
    max_pp = c.data.bosses[4]["maxPP"]
    script = []
    rough = rnd.random() < 0.5
    # Gorre's own (0-4) and the brothers' (5 a hit with the normal attack's
    # skill, 10 with none, 11 with skill 2, a spell, 6 a drain, 8 a heal,
    # 12 a buff or debuff through its `param`, 9 the drain's 21 - after
    # which Gorre's block is theirs too, so no more pokes at Gorre's).
    # A quiet case (no hits on the brothers, the gauge untouched) runs the
    # Normal table through to its Talk.
    quiet = rnd.random() < 0.15
    reset = rnd.randrange(frames // 2, frames) if rnd.random() < 0.3 and not quiet else frames
    hard = rnd.random() < 0.3
    for f in sorted(rnd.sample(range(frames), min(frames // (10 if rough else 30), 300))):
        kinds = (0, 8) if quiet else (0, 0, 1, 4, 5, 5, 10, 11, 8, 12) if f < reset else (0, 5, 5, 10, 11, 8, 12, 12)
        kind = 6 if rnd.random() < 0.02 and not quiet else rnd.choice(kinds)
        p0 = {0: rnd.randrange(-1, 900), 1: rnd.randrange(0, max_pp + 1),
              4: rnd.choice((0, 0, rnd.randrange(0, 300))), 5: rnd.randrange(0, 4000 if hard else 900),
              10: rnd.randrange(0, 900), 11: rnd.randrange(0, 900), 6: 0, 8: rnd.randrange(0, 500),
              12: rnd.choice(TIMED) | rnd.randrange(16) << 4 | rnd.randrange(1, 128) << 8}[kind]
        script.append((f, kind, rnd.randrange(2), p0))
    if reset < frames:
        script.append((reset, 9, rnd.randrange(2), 0))
    # A member down for a while now and then.
    if n > 1 and rnd.random() < 0.3:
        f = rnd.randrange(0, frames)
        who = rnd.randrange(1, n)
        script += [(f, 7, who, 1), (min(frames - 1, f + rnd.randrange(30, 600)), 7, who, 0)]
    if rnd.random() < 0.5:
        f = rnd.randrange(frames // 3, frames)
        script += [(f, 2, 0, 0), (f, 3, 0, 0)]
    script.sort(key=lambda s: s[0])
    push = [0, 0]
    if rnd.random() < 0.3:
        a = rnd.randrange(0, frames)
        push = [a, a + rnd.randrange(60, 250)]
    menus = []
    a = 0
    while a < frames and rnd.random() < 0.7:
        a += rnd.randrange(20, 300)
        menus += [(a, rnd.choice((0, 5, 72))), (a + rnd.randrange(1, 60), -1)]
        a = menus[-1][0]
    center = [fbits(rnd.uniform(-300, 300)), fbits(rnd.uniform(-300, 300)), 0, F_ONE]
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center,
            "push": push,
            "rand": rnd.randrange(0, 1 << 63), "seed": rnd.randrange(1, 1 << 32), "mti": rnd.randrange(1, 624),
            "count": rnd.randrange(0, 1000)}
    # Drawn last, so the cases of a seed are the ones before the blur.
    case.update(bb.blur_case(rnd))
    case.update(bb.draw_case(rnd))
    return case


def br_of(m, k):
    return m.load(BOSS + 0x29350 + 4 * k, 4)


def run_game(game, case):
    m = game.m
    game.starts.clear()
    game.push = case["push"]
    game.frame_no = 0
    sys_ = bb.begin_case(game, case, BOSS, BOSS_SIZE, MENU, PLW, PARTY, WM)
    party = case["party"]
    game.out.clear()
    m.call(game.sym("__ct__8ccBoss05Fv"), (BOSS,))
    bb.post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]

    def buffed(who, p0):
        # Through the brother's `param` (+4), as ccSkillModifyCondition
        # writes a buff: temp and time of the field.
        k, v, t = buff(p0)
        pa = m.load(br_of(m, min(who, 1)) + 4, 4)
        m.store(pa + 0x20 + 2 * k, 2, v & 0xFFFF)
        m.store(pa + 0x40 + 2 * k, 2, t & 0xFFFF)

    def brother(kind):
        ty, p1 = BROTHER_AFFECTS[kind]
        ea = game.sym("EntryAffect__6ccCharFP6ccCharssss")
        return lambda who, p0: m.call(ea, (br_of(m, min(who, 1)), SCN, ty, p0 & 0xFFFF, p1, 0))
    acts = {0: lambda who, p0: bb.hit(game, BOSS, p0), 1: lambda who, p0: bb.set_gauge(game, BOSS, p0),
            2: lambda who, p0: bb.affect(game, BOSS, 13), 3: lambda who, p0: bb.affect(game, BOSS, 21),
            4: lambda who, p0: bb.set_restore(game, BOSS, p0),
            7: lambda who, p0: who < len(party) and bb.member_hp(game, who, p0), 12: buffed}
    acts.update((kind, brother(kind)) for kind in BROTHER_AFFECTS)
    for f in range(case["frames"]):
        bb.frame_start(game, case, f, sys_)
        game.frame_no = f
        for sf, kind, who, p0 in case["script"]:
            if sf == f and kind in acts:
                acts[kind](who, p0)
        game.effects_pass()
        m.call(game.sym("Main__8ccBoss05Fv"), (BOSS,))
        frames.append(game_state(game, len(party)))
    return frames


def char_fields(game, a, has_pat_mode):
    """A `ccBoss`/`ccChar`'s generic fields, the same shape Rust's
    `part_json` gives for Gorre and for each brother: `pat_mode` is
    Gorre's own member (ccBoss05+0x29408); for a brother that memory is
    the middle of `m_posB`, so it is not read - the port's own default
    (0, never touched) is used on both sides instead."""
    m = game.m
    ld = lambda o, s=4, sg=False: m.load(a + o, s, sg)  # noqa: E731
    anm = ld(0xD4)
    clip = game.anms.get(anm, [None, 0])
    tgt = ld(0x78)
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "move": [ld(0x188), ld(0x18C)] + f32s(m, a + 0x190, 3),
        "tgt": [(tgt - SCN) // 0x1000 if tgt else -1, ld(0x180), ld(0x184)] + f32s(m, a + 0x160, 3),
        "pos": f32s(m, a + 0x40, 3),
        "posp": f32s(m, a + 0x50, 3),
        "dirc": f32s(m, a + 0x60, 3),
        "hp": [ld(0x70, 2, True), ld(0x74, 2, True)],
        # Through the character's own `param` (+4): the drain's 21 hands
        # both brothers Gorre's (SendMessage's SetBaseParam).
        "pp": [s16(m.load(ld(4) + 0x60, 2)), s16(m.load(ld(4) + 0x62, 2))],
        "flags": [ld(0x1D0, 1, True), ld(0x1D1, 1, True), ld(0x1D2, 1, True), ld(0x1D3, 1, True),
                  ld(0x1D4, 1, True), ld(0x1D5, 1, True), ld(0x1D6, 1, True), ld(0x1D7, 1, True),
                  s32(ld(0x2BC)), s32(ld(0x29334)), int(ld(0x29338) != 0), ld(0x1D8, 1, True)],
        "tr": [ld(0x88), ld(0x8C)],
        "anm": [clip[0] or "", clip[1] >> 8, m.load(anm + 0x9C, 2)],
        "pat": [s32(ld(0x20C)), s32(ld(0x210)), s32(ld(0x29408)) if has_pat_mode else 0],
        "param": param_block(m, a),
    }


def param_block(m, a):
    """Whose ccBossParam the character's `param` (+4) points at - its own
    (+0xe0) or Gorre's, as the drain's 21 sets both brothers' - and the
    whole block: real, temp, time, PP, PPcount, PPrestore."""
    p = m.load(a + 4, 4)
    at = "own" if p == a + 0xE0 else "gorre" if p == BOSS + 0xE0 else "other"
    shorts = [s16(m.load(p + 2 * k, 2)) for k in range(0x33)]
    return [at, shorts[0:16], shorts[16:32], shorts[32:48]] + shorts[48:51]


def game_state(game, n):
    m = game.m
    gorre = char_fields(game, BOSS, True)
    brs = []
    for k in range(2):
        br = br_of(m, k)
        f = char_fields(game, br, False)
        f["posb"] = f32s(m, br + 0x29400, 3)
        f["id"] = s32(m.load(br + 0x2B4, 4))
        brs.append(f)
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    gorre["eff"] = game.effects()
    gorre["party"] = party
    gorre["out"] = list(game.out)
    gorre["menu"] = [s16(m.load(MENU + 0xFE, 2)), s16(m.load(MENU + 0x100, 2)), s16(m.load(MENU + 0x26, 2)),
                     s16(m.load(MENU + 0x14, 2)), s16(m.load(MENU + 0xF0, 2)), s16(m.load(MENU + 0xF2, 2))]
    gorre["listed"] = [listed(game, a) for a in (BOSS, br_of(m, 0), br_of(m, 1))]
    gorre["blur"] = bb.blur_state(game, MGR)
    gorre["rand"] = game.g.rand_now()
    gorre["cc"] = s32(m.load(eai.MTI, 4))
    gorre["cams"] = bb.cams_state(game)
    gorre["bcam"] = bb.bosscam_state(game, BOSS)
    gorre["br0"], gorre["br1"] = brs
    return gorre


def request(game, case, pre):
    """The probe's `gorre` request."""
    parts = (bb.party_tokens(game, "gorre", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"]] + case["push"]
             + bb.list_tokens(case["script"]) + bb.list_tokens(case["menus"]))
    parts += bb.blur_tokens(case)
    parts += bb.draw_tokens(case)
    return " ".join(str(x) for x in parts)


def no_slots(a, b_):
    """An effect's slot in the manager: one array for the three in the game,
    each its own in the port (as "eff" above), so not compared."""
    for side in (a, b_):
        side["out"] = [o[:2] if o and o[0] == "eff" else o for o in side["out"]]


def compare(game, case, label):
    return bb.compare_frames(label, run_game(game, case), request(game, case, bb.boss_char(game, 4)), no_slots)


CREATES = [
    ("ccBossEffWaveShockCreate__FPfPff", "pd", [1.0], (), WAVE),
    ("ccBossEffFinalPhotonFlashCreate__FPf", "p", [], (), FINAL),
    ("ccBossEffDeadCreate__FPfPfi", "pp", [], (0,), DEAD),
]


def native_life(game, create):
    name, ptrs, floats, ints, _ = create
    return bb.native_life(game, name, ptrs, floats, ints, bb.NATIVE_VECS[:2])


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        bb.needs(cls, "Gorre", ("outbreak",))
        cls.game = Game()

    def test_effect_lives(self):
        for create in CREATES:
            kind = create[4]
            with self.subTest(create[0]):
                self.assertEqual(native_life(self.game, create), eff_life(kind))

    def test_forced_cameras(self):
        """ccBoss::Draw's fade against cameras in and about the fade band
        (bb.FORCED_DRAW_CAMS): the brothers fade, Gorre in its Kerse
        (worklog 455)."""
        for k, case in bb.forced_draw_cases(self.game.c, rnd_case, 9910):
            compare(self.game, case, f"camera {k}")

    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(8500 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=9900):
    rs.build()
    game = Game()
    acts = set()
    shields, shown = {}, {}
    total = bad = shared = buffed = 0
    for k in range(n):
        rnd = random.Random(seed0 + k)
        try:
            frames = compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        except AssertionError as e:
            bad += 1
            print(str(e) if bad == 1 else str(e).splitlines()[0], flush=True)
            continue
        acts |= {fr["act"][0] for fr in frames}
        for fr in frames:
            for o in fr["out"]:
                if o and o[0] == "shield":
                    shields[o[1]] = shields.get(o[1], 0) + 1
                if o and o[0] in ("afterimage", "drawparts"):
                    shown[(o[0], o[1])] = shown.get((o[0], o[1]), 0) + 1
            # Frames with the brothers on Gorre's block, and of those with
            # a buff or debuff running on it.
            on_gorre = all(fr[b]["param"][0] == "gorre" for b in ("br0", "br1"))
            shared += on_gorre
            buffed += on_gorre and any(fr["param"][3])
        total += len(frames) - 1
        print(f"case {seed0 + k} ok ({len(frames) - 1} frames)", flush=True)
    print(f"{n} cases, {bad} mismatched, {total} frames matched; acts reached:", sorted(acts),
          "shields by kind:", shields, "trails and waves by brother:", shown, f"brothers on Gorre's block: {shared} frames, {buffed} with a buff running")


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 9900)
    else:
        unittest.main()
