#!/usr/bin/env python3
"""crates/piney-battle's Skeith (src/boss.rs) against the game's boss.cpp and
boss01.cpp run natively in the Rust VU0 machine (tools/eemu_rs.so).

A case lays a party of one to three members out on the command lists
(tools/test_battle_rs.py's scene), builds Skeith with the game's own
constructor (ccBoss01::ccBoss01, gcmn 0x0047b410) at BOSS, and runs
ccBoss01::Main (0x0047bd50) frame after frame, with scripted affects on the
boss between frames (Kite's hits, the protect gauge, the drain's 13 and
21) and the menu's type changing (the member drain waits on menu 74). The
same case goes to battle_probe's `boss` request, and every frame is
compared: the acts, patterns and waits, the movement and position, the
target, HP and protect gauge, the flags, the animations' clips and frames,
the effects, the party's HP and hold, the calls (sounds, flashes, effects,
the menu's bar and cursor, the stream menu, the stage), camID and the
three cameras, the shake's slots and the boss camera, newlib's rand() and
ccRand's index.

What is not the game's here:
- The party's affects are off (affectFunc 0): the boss's hits and holds are
  compared by what EntryAffect stores (the hold), not their damage.
- The boss's files: GetCCSAdrs, GetChunkAdrsF and the clump are stand-ins;
  ccAnm's SetAnm and _AnimateForward follow the clips' lengths
  (battle_probe `bossclips`, read from x11 and xeffect) as
  piney_data::anim::forward_clip does.
- The effects: each ccBossEff*Create makes a stand-in whose m_bEnabled
  goes to 0 after the port's lifetime for its kind. test_effect_lives
  checks those lifetimes against the game's Create and Draw run natively.
- No stage fader (the calls are compared); W2P/P2W are identity.
- camera.cpp and the boss camera run natively in the game's own memory
  (`put_cams`): the case's cameras, the pad at rest.

    python3 tools/test_battle_boss_rs.py            the unit tests
    python3 tools/test_battle_boss_rs.py bulk N     N random cases
"""

import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402
from volume import va as inf_va  # noqa: E402  # Infection's addresses on PINEY_VOLUME's disc

import eemu  # noqa: E402
import test_anim  # noqa: E402

eemu.Machine = test_anim.machine_class()

import test_battle_enemy_ai_rs as eai  # noqa: E402
import test_battle_rs as rs  # noqa: E402
from test_battle_rs import F_ONE, NEW, SCN, fbits, ser_char  # noqa: E402

BOSS = 0x01300000               # the ccBoss01 (0x296b0 bytes)
FAKE = 0x01340000               # stand-in streams, chunks and effects
MGR = 0x01380000                # _g_bossEffManager (0x1038 bytes)
STAGE = 0x01390000              # the stage fader
PLW, PARTY = inf_va(0x007302E0), inf_va(0x00730310)
MENU = 0x01020000               # test_battle's ccMenu
BOSS_SIZE = 0x296B0
FIRST = volume.DISC == "infection-jp"   # Japan's Vol. 1
EARLY = volume.EARLY                    # Japan's Vols. 1 and 2


def at(o):
    """A member's own offset, by America's: ccChar's, ccBoss's (0x29350
    bytes there) or ccBoss01's. None where Japan's first two lack it."""
    if not EARLY or o < 0x170:
        return o
    try:
        return volume.member("ccBoss" if o < 0x29350 else "ccBoss01", o)
    except KeyError:
        return None


def own(cls, o):
    """A member's own offset in a later boss's class, by America's: ccBoss
    is 0x10 shorter on Japan's Vol. 2 and most classes stand as much
    lower; Cubia's core and gomoras lack members too (Vol. 1 has no
    Cubia, and what is asked of it there goes unused)."""
    if not EARLY or o < 0x29350:
        return at(o)
    return volume.member(cls, o) if cls.startswith("kyvia") and not FIRST else o - 0x10


def owned(cls, spec, base=0):
    """A list of (offset from base, kind) at the class's own offsets."""
    return [(own(cls, base + o), kind) for o, kind in spec]


def size_of(cls, size):
    """The class's size: America's, or the Japanese disc's own."""
    return volume.classes(volume.ELF)[cls][0] if EARLY else size


def engine_se(se):
    """A sound as the engine numbers it (volume.engine_se)."""
    return volume.engine_se(s32(se)) if FIRST else s32(se)


def menu_word(m, o):
    """A word of the menus' control; the stream menu asked for (+0x14) is
    number 72 on Japan's first three, America's 74."""
    v = s16(m.load(MENU + volume.member("ccMenuCtrl", o), 2))
    return v + 2 if volume.JAPAN and o == 0x14 and v == 0x1048 else v


# ccBossEffManager: its blur, the slots (no cinema before them on Japan's
# first two), its size; and where an effect keeps its vtable.
BLUR, SLOTS, MGR_SIZE = (0, 0x30, 0x1034) if EARLY else (4, 0x34, 0x1038)
EFF_VT = 4 if EARLY else 12


# The effect manager's blur (ccBossBlur at the manager's +4; docs/engine/
# boss.md "The blur"): the manager made by its own constructor, its m_exit
# (+0x2c) seeded with the case's word (what the heap leaves there), the
# callbacks' statics set, ccBossBlur::Main run at the end of the manager's
# pass with SetReflex recorded. Each boss harness uses these.
BLUR_STUBS = ("__ct__16ccDrawPacketCtrlFv", "Init__7ccLayerFsP6ccView", "__ct__16ccBufferSamplingFv",
              *(() if EARLY else ("__ct__19ccBossEffCinemaFadeFP13CinemaDataSet",)))
# The blur callback's statics (blurRad, init), as the compiler numbered them.
BLUR_STATICS = {"infection-jp": ("blurRad$898", "init$899"), "mutation-jp": ("blurRad$907", "init$908"),
                "outbreak-jp": ("blurRad$1179", "init$1180")}.get(volume.DISC, ("blurRad$1067", "init$1068"))


def blur_case(rnd):
    """The heap's word at m_exit, and ccBoss03BlurParamCB's statics."""
    rad = fbits(rnd.uniform(-3.14, 3.14))
    return {"blur": [rnd.choice((0, 0, rnd.getrandbits(32))), rnd.randrange(2), rad]}


def blur_tokens(case):
    return list(case["blur"])


def install_blur(game):
    """SetReflex recorded into game.blur_reflex, MakePacket left out."""
    m, sym = game.m, game.sym

    def reflex(mm, this, colour, *_):
        game.blur_reflex = [mm.f[12], mm.f[13], colour & 0xFFFFFFFF]
        return 0
    m.hooks[sym("SetReflex__16ccBufferSamplingFffUi")] = reflex
    m.hooks[sym("MakePacketBufferSampling__7ccLayerFP16ccBufferSampling" if FIRST else
                "MakePacket__16ccBufferSamplingFP7ccLayer")] = lambda mm, *a: 0
    game.blur_reflex = None


def blur_statics(game):
    """ccBoss03BlurParamCB's blurRad and (Infection and Mutation) its init
    flag; Outbreak's and Quarantine's start at the .bss's 0."""
    s = game.g.prog.symbol_named
    rad, init = (s(n) for n in BLUR_STATICS)
    return rad.value, init.value if init is not None else None


def make_manager(game, mgr, case):
    """ccBossEffManager::ccBossEffManager at mgr over the case's heap word."""
    m, sym = game.m, game.sym
    game.blur_reflex = None
    exit_word, init, rad = case["blur"]
    m.mem[mgr:mgr + MGR_SIZE] = bytes(MGR_SIZE)
    m.store(mgr + BLUR + 0x28, 4, exit_word)
    saved = {sym(n): m.hooks.get(sym(n)) for n in BLUR_STUBS}
    for n in BLUR_STUBS:
        m.hooks[sym(n)] = lambda mm, a, *_: a
    m.call(sym("__ct__16ccBossEffManagerFv"), (mgr,))
    for a, h in saved.items():
        if h is None:
            m.hooks.pop(a, None)
        else:
            m.hooks[a] = h
    rad_at, init_at = blur_statics(game)
    if init_at is not None:
        m.store(init_at, 1, init)
        m.store(rad_at, 4, rad)
    else:
        m.store(rad_at, 4, rad if init else 0)


# camera.cpp in the game's own memory, the same for every boss harness
# (docs/engine/field-game.md "Three cameras"): the case lays the scheme
# (setCameraCtrlType), camID and tcam, bcam and ecam, the shake's slots
# free and the pad at rest; changeCamera, cameraGet/Set*, checkCameraID,
# checkCameraType, cameraShake, checkCameraShakeRange, InitBossCamera and
# the ccBossCam (SetMode, SetFreeCamPosView, QuakeCam, CheckMoveCamera,
# CamMain) run natively. After the constructor the case may put its draw
# camera into the active one and set bossCamSW. Each frame camID, the
# cameras, the shake's slots and the boss camera are compared.
CAMERAS = ("tcam", "bcam", "ecam")
CAMERA_CALLS = ("changeCamera__Fi", "cameraGetPos__FPfi", "cameraGetView__FPfi", "cameraGetRot__FPfi",
                "cameraGetRot2__FPfi", "cameraSetPos__FPfi", "cameraSetView__FPfi", "cameraSetRot__FPfi",
                "checkCameraID__Fv", "checkCameraType__Fv", "cameraShake__Fiiii", "checkCameraShakeRange__FPf",
                "InitBossCamera__6ccBossFff", "SetMode__9ccBossCamFifPfP6ccChar",
                "SetFreeCamPosView__9ccBossCamFPfPf", "QuakeCam__9ccBossCamFPf", "CamMain__9ccBossCamFv",
                *(() if EARLY else ("SetRotXLimit__9ccBossCamFf",)), "CheckMoveCamera__9ccBossCamFv")
# From Japan's Vol. 3 on a float at +0xdc of the ccBossCam (0x150 bytes) moves
# Xrot to the count 4 further, and from +0xf0 0x10 further
# (tools/test_bosscam_rs.py).
LATER = volume.AFTER_INF


def cam_off(o):
    """A ccBossCam member's (Infection's offset) offset on this volume."""
    if EARLY:
        return volume.member("ccBossCam", o)
    if not LATER or o < 0xDC:
        return o
    return o + 4 if o < 0xF0 else o + 0x10


# What the ccBossCam of Japan's Vol. 1 lacks (InitLock, ZrotCont and
# ZrotControlFlg; BasisRot and LimitRot, as its Vol. 2's does), as the port
# leaves it there.
NO_CAM = {**({1: 0, 0x100: 0, 0x129: 0} if FIRST else {}), **({0x104: 0, 0x108: F_ONE} if EARLY else {})}


def cam_case(rnd, draw):
    """The cameras as the field leaves them: a scheme, camera 1 active,
    tcam at the draw camera (`draw_case`'s eye, pitch and type), bcam and
    ecam about the arena; after the constructor bossCamSW kept (now and
    then cleared)."""
    def vec(r, lo, hi):
        return [fbits(rnd.uniform(-r, r)), fbits(rnd.uniform(-r, r)), fbits(rnd.uniform(lo, hi))]

    def cam(eye, deg1, kind):
        rot = [fbits(rnd.uniform(-0.6, 0.6)), 0, fbits(rnd.uniform(-3.1, 3.1)), 0]
        rot3 = [fbits(rnd.uniform(-0.6, 0.6)), 0, fbits(rnd.uniform(-3.1, 3.1)), 0]
        return eye + vec(2500, 0, 600) + rot + rot3 + [rnd.randrange(-0x8000, 0x8000), deg1, kind]
    x, y, z, deg1, kind = draw
    cams = [cam([x, y, z], deg1, kind)] + [cam(vec(2500, 0, 1500), rnd.choice((0, 0x800)), 3) for _ in range(2)]
    return {"scheme": rnd.randrange(4), "cam_id": 1, "cams": cams, "post": [0, int(rnd.random() >= 0.2)]}


def forced_post(draw):
    """The draw camera written into the active camera after the
    constructor, bossCamSW cleared so that CamMain leaves it."""
    return [1] + list(draw) + [0]


def cam_tokens(cams):
    return [cams["scheme"], cams["cam_id"]] + [w for c in cams["cams"] for w in c]


def put_cams(game, cams):
    """camera.cpp as the case lays it, before the constructor."""
    m, sym = game.m, game.sym
    for name in CAMERA_CALLS:
        m.hooks.pop(sym(name), None)
    m.call(sym("setCameraCtrlType__Fi"), (cams["scheme"],))
    for name, c in zip(CAMERAS, cams["cams"]):
        a = sym(name)
        m.mem[a:a + 0x70] = bytes(0x70)
        for k, w in enumerate(c[0:3] + [F_ONE] + c[3:6] + [F_ONE] + c[6:10]):
            m.store(a + 4 * k, 4, w)
        for k, w in enumerate(c[10:14]):
            m.store(a + 0x40 + 4 * k, 4, w)
        m.store(a + 0x58, 2, c[14] & 0xFFFF)
        m.store(a + 0x5A, 2, c[15] & 0xFFFF)
        m.store(a + 0x5C, 4, c[16] & 0xFFFFFFFF)
    m.call(sym("changeCamera__Fi"), (cams["cam_id"],))
    sf = sym("sfList")
    m.mem[sf:sf + 0x40] = bytes([0x0F, 0, 0, 0, 0, 0, 0, 0] * 8)
    pad = m.load(sym("ccSys"), 4) + 0x268
    m.mem[pad + 0x48:pad + 0x6C] = bytes(0x24)


def post_tokens(cams):
    return list(cams["post"])


def post_cams(game, boss, cams):
    """The case's writes after the constructor: the draw camera into the
    active one, and bossCamSW (with a boss camera)."""
    m = game.m
    post = cams["post"]
    if post[0]:
        a = m.load(game.sym("activeCamPtr"), 4)
        for k, w in enumerate(post[1:4] + [F_ONE]):
            m.store(a + 4 * k, 4, w)
        m.store(a + 0x5A, 2, post[4] & 0xFFFF)
        m.store(a + 0x5C, 4, post[5])
    if m.load(boss + 0x14C, 4):
        m.store(boss + 0x150, 4, post[-1])


def cams_state(game):
    """camID, each camera's eye, view, rot's x and z, deg and type, and
    the shake's slots (power, cycle, rot, time, dirc)."""
    m, sym = game.m, game.sym

    def cam(a):
        return [[m.load(a + 4 * k, 4) for k in range(3)], [m.load(a + 0x10 + 4 * k, 4) for k in range(3)],
                m.load(a + 0x20, 4), m.load(a + 0x28, 4), s16(m.load(a + 0x58, 2)), s16(m.load(a + 0x5A, 2)),
                s32(m.load(a + 0x5C, 4))]

    def nib(v):
        v &= 0xF
        return v - 16 if v & 8 else v
    sf = []
    for k in range(8):
        a = sym("sfList") + 8 * k
        b0, b1 = m.load(a, 1), m.load(a + 1, 1)
        sf.append([nib(b0), (b0 >> 4) & 0xF, b1 & 0xF, s16(m.load(a + 2, 2)), s16(m.load(a + 4, 2))])
    return [s16(m.load(sym("camID"), 2))] + [cam(sym(n)) for n in CAMERAS] + [sf]


def bosscam_state(game, boss):
    """The boss camera (+0x14c) and bossCamSW (+0x150), None without one:
    as battle_probe's bcam_json."""
    m = game.m
    c = m.load(boss + 0x14C, 4)
    if not c:
        return None

    def v3(o):
        return [m.load(c + o + 4 * k, 4) for k in range(3)]

    def ld(o, n=4, signed=False):
        if o in NO_CAM:
            return NO_CAM[o]
        return m.load(c + cam_off(o), n, signed)
    return [int(m.load(boss + 0x150, 4) != 0), m.load(c, 1), ld(1, 1), ld(2, 1),
            s32(m.load(c + 4, 4)), v3(0x10), v3(0x20), v3(0x30), v3(0x40), v3(0x50), v3(0xB0), v3(0xC0),
            m.load(c + 0xD8, 4), ld(0xDC), ld(0xE0, 2, True), ld(0xE2, 2, True), ld(0xE4, 2, True),
            ld(0xE8, 4, True), ld(0x100), ld(0x10C, 4, True), ld(0x128, 1), ld(0x129, 1), ld(0x104), ld(0x108)]


# ccBoss::Draw run natively (docs/engine/boss.md "The camera fade"): its
# transparency is setTransparency times ccGetCameraTransparency from the
# active camera (the case's draw camera: tcam, or the active one after
# the constructor), in a field (game.area 1: 7000 out over 600). Only the
# clip's drawing is left out.
DRAW_SCRATCH = 0x01AB1000       # ccSys's matrix stack (+604)
DRAW_STUBS = ("SetActiveLayer__9WORLD_MANFi", "SetFogBlend__9ccDrawEnvFfUi", "ResetFogBlend__9ccDrawEnvFv",
              "GetAmbient__9ccDrawEnvFPf", "SetAmbient__9ccDrawEnvFPf", "SleepDistantLight__9WORLD_MANFv",
              "Draw__5ccAnmFv")


def draw_case(rnd):
    """The active camera: in the arena (near the boss now and then), about
    it, 7000 out where the fade runs, or past it; its pitch; now and then
    the eye view (type 1, no fade)."""
    import math
    kind = rnd.randrange(4)
    if kind == 2:
        a, d = rnd.uniform(-math.pi, math.pi), rnd.uniform(6700, 7800)
        x, y = d * math.cos(a), d * math.sin(a)
    else:
        r = (500, 2500, 0, 9000)[kind]
        x, y = rnd.uniform(-r, r), rnd.uniform(-r, r)
    eye = [fbits(x), fbits(y), fbits(rnd.uniform(0, 600 if kind == 0 else 1500))]
    deg1 = rnd.choice((0, rnd.randrange(-0x2000, 0x4000)))
    draw = eye + [deg1, int(rnd.random() < 0.1)]
    return {"draw_cam": draw, "cam": cam_case(rnd, draw)}


# Cameras that fade whatever stands about the origin: 7360 out (half
# through the fade), 7680 and 2048 aside at a pitch, 512 off (the near
# fade), 9216 out (gone), and the eye view at 9216 (no fade).
FORCED_DRAW_CAMS = ([0x45e6_0000, 0, 0x4396_0000, 0, 0], [0x45f0_0000, 0x4500_0000, 0x4448_0000, 0x1000, 0],
                    [0x4400_0000, 0x4300_0000, 0x4348_0000, 0, 0], [0x4610_0000, 0, 0, 0, 0],
                    [0x4610_0000, 0, 0, 0, 1])


def forced_draw_cases(c, rnd_case, seed0):
    """A case for each forced camera (the rest of the case as drawn: its
    per-frame lists are as long as its frames)."""
    for k, cam in enumerate(FORCED_DRAW_CAMS):
        case = rnd_case(c, random.Random(seed0 + k))
        case["draw_cam"] = list(cam)
        case["cam"]["post"] = forced_post(cam)
        yield k, case


def draw_tokens(case):
    """The cameras' tokens (`cam_tokens`, `post_tokens`)."""
    return cam_tokens(case["cam"]) + post_tokens(case["cam"])


def install_draw(game):
    """ccBoss::Draw natively: its drawing calls left out."""
    m, sym = game.m, game.sym
    m.hooks.pop(sym("Draw__6ccBossFv"), None)
    for n in DRAW_STUBS:
        m.hooks.setdefault(sym(n), lambda mm, *a: 0)
    awake = game.g.prog.symbol_named("AwakeDistantLight__9WORLD_MANFv")
    m.hooks.setdefault(awake.value if awake else volume.callee("Draw__6ccBossFv", 0), lambda mm, *a: 0)


def own_fog(out):
    """A SetFogBlend hook that notes the boss's own blends, not those
    ccBoss::Draw makes as it draws (the hit flash, the condition tint)."""
    lo, hi = volume.span("Draw__6ccBossFv")

    def fog(mm, a, colour, *_):
        if not lo <= (mm.r[31] & 0xFFFFFFFF) < hi:
            out.append(["fog", mm.f[12], colour & 0xFFFFFFFF])
        return 0
    return fog


def put_draw_camera(game, case):
    """camera.cpp as the case lays it (`put_cams`); game.area 1; ccSys's
    matrix stack."""
    m, sym = game.m, game.sym
    put_cams(game, case["cam"])
    m.store(m.load(sym("game"), 4) + 0x14, 4, 1)
    m.store(m.load(sym("ccSys"), 4) + 604, 4, DRAW_SCRATCH)


def blur_main(game, mgr):
    """The end of the manager's pass: ccBossBlur::Main."""
    game.blur_reflex = None
    game.m.call(game.sym("Main__10ccBossBlurFv"), (mgr + BLUR,))


def blur_state(game, mgr, own=None):
    """The blur's members as battle_probe's ProbeBlur gives them: scale and
    its start, turn and its start, colour and its copy, enabled, m_exit,
    the callback (ccBoss03's by name, and `own`, a boss's (symbol, name)),
    blurRad, and the frame's SetReflex."""
    m = game.m
    b = mgr + BLUR
    func = m.load(b + 0x2C, 4)
    names = {game.sym("ccBoss03BlurParamCB__FPfPfPUi"): "boss03"}
    if own is not None:
        names[game.sym(own[0])] = own[1]
    name = 0 if func == 0 else names.get(func, hex(func))
    rad_at, init_at = blur_statics(game)
    inited = init_at is None or m.load(init_at, 1) != 0
    return ([m.load(b + o, 4) for o in (0x0C, 0x10, 0x14, 0x18, 0x1C, 0x20, 0x24, 0x28)] + [name]
            + [m.load(rad_at, 4) if inited else 0, game.blur_reflex])


def eff_life(kind, args):
    """The Draws piney_battle::boss::Eff::draw gives each kind (0 WaveShock,
    1 MagicSquare, 2 ForceGenerator [num, life], 3 AutoSamonRing, 4 IceBreak,
    5 Dead)."""
    if kind == 0:
        return 45
    if kind == 1:
        return 91
    if kind == 2:
        return args[1] + int((args[0] - 1) / 2) * 10 + 3
    if kind == 3:
        return 20
    if kind == 4:
        return 1 + 61 + 61
    return 120


def forward_clip(frames, looping, time, step):
    last = max(frames - 1, 0) << 8
    new = (time + step) & 0xFFFFFFFF
    ended = False
    if last < new:
        step = (step - (new - last)) & 0xFFFFFFFF
        new = last
        ended = True
    if new >> 8 != time >> 8:
        ended = False
        if new >> 8 >= max(frames - 1, 0):
            if looping:
                new = 0
            else:
                ended = True
    return new, ended


def s16(v):
    v &= 0xFFFF
    return v - 0x10000 if v & 0x8000 else v


def s32(v):
    v &= 0xFFFFFFFF
    return v - (1 << 32) if v & 0x80000000 else v


# The machine every boss harness runs: the game's battle code
# (test_battle_rs's Checks) with what each boss's harness stands in for the
# same way (the streams, ccAnm's clips, the stage fader, the calls noted),
# and helpers for what several share. A boss's Game names its clips and
# addresses and adds its own hooks in `boss_hooks`.
NOP = lambda mm, *a: 0  # noqa: E731
THIS = lambda mm, a, *_: a  # noqa: E731
# Left out in every boss's harness: drawing, the layers, the coords.
NOPS = ("DrawAfterImages__6ccBossFv", "DrawStageEffect__6ccBossFv", "Draw__5ccAnmFv", "Draw__6ccBossFv",
        "Init__7ccClumpFP12ccClumpChunk", "Init__7ccLayerFsP6ccView", "SetFrame__6ccViewFffffffff",
        "SetMatrix_PosRotZYX__7ccCoordFPfPf", "__dl__FPv", "__dt__7ccLayerFv")
# EntryAfterImageAnm's own ENTRYAFTERIMAGE_T for a null one, in the words
# `hook_after_images` notes (0x0045b460 on Infection).
ENTRY_IMAGE = [0x00505000, 0x42C80000, 0, 0x42200000, 0x3F800000, 0xBC4CCCCD, 0]


def image_words(m, t):
    """An ENTRYAFTERIMAGE_T at `t` up to `ss`, then its `scaleTime`."""
    return [m.load(t + o, 4) for o in (0, 4, 8, 12, 16, 20, 0x40)] if t else ENTRY_IMAGE


# The spells' dust and bursts Fidchell, Macha and Tarvos note.
SPELL_NOTES = (("effSmoke__FPfPffiiUsUs", "smoke"), ("effSmokeRock__FPfPffiii", "smokerock"),
               ("ccParticleExplode__FPfPffi", "explode"), ("effRadiateSomething2__FPfPffii", "radiate"),
               ("effFlareRing__FPfi", "flare"))
# The clumps' draws and matrices, left out by every boss but Skeith.
CLUMP_NOPS = ("SetMatrix_PosRotXYZScale__7ccCoordFPfPfPf", "SetMatrix_PosRotZYXScale__7ccCoordFPfPfPf",
              "Draw__7ccClumpFv", "SetTransparency__7ccClumpFf", "__dt__7ccClumpFv")
# The lights, the reversed buffer and the anm's render state, left out by
# Outbreak's and Quarantine's bosses (and Corbenik).
LIGHT_NOPS = ("Init__11ccOmniLightFP12ccLightChunk", "AddGrp__10ccLightGrpFP7ccLight",
              "DelGrp__10ccLightGrpFP7ccLight", "__dt__11ccOmniLightFv", "ccSetColor__FPfUif", "__dt__5ccAnmFv",
              "MakePacket__15ccBufferReverceFv", "SetRenderState__5ccAnmF20CC_RENDER_STATE_TYPEi")
# Left out by the bosses built on Fidchell's harness (Gorre, Macha, Tarvos,
# Corbenik): the lights, the clumps, the fades, the font.
TEMPLATE_NOPS = LIGHT_NOPS + CLUMP_NOPS + (
    "ChangeClut__7ccClumpFP11ccClutChunkP11ccClutChunk", "__dla__FPv", "ccSqFade__FiUsiUc", "SetHitSW__9ccCharHitFi",
    "SetActiveLayer__9WORLD_MANFi", "Draw__5ccEffFPfUs", "ResetFogBlend__9ccDrawEnvFv", "SetType__6ccFontFi")


class BossGame:
    """The machine with what every boss's harness hooks alike."""

    CLIPS = ""          # battle_probe's request for the clips' lengths
    FAKE = MGR = STAGE = 0
    HEAP = None
    ANM_CHUNK = ()      # where SetAnm puts a stand-in chunk with frameMax (+0x10)

    def __init__(self):
        self.c = rs.Checks()
        g = self.c.game
        self.g, self.m = g, g.m
        self.clips = rs.ask([self.CLIPS])[0]
        self.names = {}         # a stand-in chunk or stream -> its name
        self.anms = {}          # a ccAnm -> [clip, time]
        self.effs = {}          # a stand-in effect -> [kind, count, life]
        self.out = []
        self.fake_at, self.heap_at = self.FAKE, self.HEAP
        self.own()
        self.hooks()
        install_blur(self)
        install_draw(self)

    def own(self):
        """The boss's own state, before its hooks."""

    def sym(self, name):
        return self.g.sym(name)

    def hook(self, name, fn):
        self.m.hooks[self.sym(name)] = fn

    def nops(self, names, fn=NOP):
        for name in names:
            self.hook(name, fn)

    def alloc(self, n, name=None):
        a = self.fake_at
        self.fake_at += (n + 15) & ~15
        self.m.mem[a:a + n] = bytes(n)
        if name is not None:
            self.names[a] = name
        return a

    def cstr(self, a):
        m = self.m
        out = bytearray()
        while m.mem[a]:
            out.append(m.mem[a])
            a += 1
        return out.decode("latin-1")

    def hooks(self):
        """EntryAffect and checkPartyAnnihilation run natively (the boss's
        bossAffectFunc, the party's store and hold); GameBattle's stand-ins
        go. Then the hooks every boss shares, and the boss's own."""
        m, h, out = self.m, self.m.hooks, self.out
        h.pop(self.sym("EntryAffect__6ccCharFP6ccCharssss"), None)
        h.pop(self.sym("checkPartyAnnihilation__Fv"), None)
        hook = self.hook
        self.nops(NOPS)
        self.nops(("__ct__7ccCoordFv", "__ct__16ccDrawPacketCtrlFv"), THIS)
        hook("GetCCSAdrs__8ccStreamFPCc", lambda mm, n, *_: self.alloc(16, self.cstr(n)))

        def set_anm(a, name):
            self.anms[a] = [name, 0]
            m.store(a + 0xAC, 4, 1)
            m.store(a + 0x98, 4, 0)
            if self.ANM_CHUNK:
                ch = self.alloc(32, name)
                m.store(ch + 0x10, 4, self.clips.get(name, [0, 0])[0])
                for o in self.ANM_CHUNK:
                    m.store(a + o, 4, ch)
        hook("SetAnm__5ccAnmFP10ccAnmChunkUi", lambda mm, a, ch, *_: set_anm(a, self.names.get(ch)) or 0)
        hook("SetAnm__5ccAnmFP8ccStreamPcUi", lambda mm, a, s, n, *_: set_anm(a, self.cstr(n)) or 0)

        def forward(mm, a, step, *_):
            clip, time = self.anms.get(a, [None, 0])
            frames, looping = self.clips.get(clip, [0, 0])
            new, ended = forward_clip(frames, looping, time, step & 0xFFFF)
            self.anms[a] = [clip, new]
            mm.store(a + 0x98, 4, new >> 8)
            return int(ended)
        hook("_AnimateForward__5ccAnmFUi", forward)

        def stage_init(mm, a, *_):
            mm.store(a + at(0x29340), 4, self.STAGE + 0x100)
            mm.store(a + at(0x29344), 4, self.STAGE)
            mm.store(a + at(0x29348), 1, 1)
            if not FIRST:
                mm.store(a + at(0x2934C), 4, 0)
            mm.store(a + at(0x2933C), 1, 1)
            return 0
        hook("InitStageEffect__6ccBossFv", stage_init)
        self.stage_on = False

        def begin_stage(mm, a, rgba, t0, t1, *_):
            out.append(["stage_begin", rgba & 0xFFFFFFFF, s32(t0), s32(t1), s32(mm.r[8])])
            self.stage_on = True
            return 0
        hook("BeginStageEffect__6ccBossFiiii", begin_stage)

        def end_stage(mm, a, ref, rgba, t, *_):
            i = s32(mm.load(ref, 4))
            if 0 <= i < 4 and self.stage_on:
                out.append(["stage_end", rgba & 0xFFFFFFFF, s32(t)])
                self.stage_on = False
            mm.store(ref, 4, 0xFFFFFFFF)
            return 0
        hook("EndStageEffect__6ccBossFRiii", end_stage)
        hook("ccSeOn3D__FiPf", lambda mm, se, p, *_: out.append(["se3d", engine_se(se)]) or 0)
        hook("ccSeOn__Fi", lambda mm, se, *_: out.append(["se", engine_se(se)]) or 0)
        hook("ccSeOn3DNote__FiPfc", lambda mm, se, p, n, *_: out.append(["se3dnote", engine_se(se), n & 0xFF]) or 0)
        if not EARLY:
            hook("OnCinemaMode__16ccBossEffManagerFi", lambda mm, a, n, *_: out.append(["cinema", s32(n)]) or 0)
            hook("OffCinemaMode__16ccBossEffManagerFv", lambda mm, *a: out.append(["cinema", -99]) or 0)
        if not FIRST:
            hook("ccClearSpcCondition__Fv", lambda mm, *a: out.append(["clear_spc"]) or 0)
        hook("ccEntryFlyFontNum__FiiPfffi" if FIRST else "ccEntryFlyFontNew__FiiPfP6ccCharff",
             lambda mm, k, n, *_: out.append(["flyfont", s32(k), s32(n)]) or 0)
        hook("ccHitMarkDisp__FP6ccCharP6ccChar", lambda mm, *a: out.append(["hitmark"]) or 0)
        # W2P/P2W are identity.
        copy = lambda mm, o, i, *_: mm.mem.__setitem__(slice(o, o + 16), mm.mem[i:i + 16]) or 0  # noqa: E731
        hook("ccTransPosW2P__FPfPf", copy)
        hook("ccTransPosP2W__FPfPf", copy)
        self.hook_after_images()
        self.boss_hooks()

    def boss_hooks(self):
        """The boss's own hooks."""

    # What several bosses' harnesses hook alike, each called by those that do.

    def hook_new(self, scalar=True):
        """operator new[] (and with `scalar`, new) from the boss's heap."""
        def new(mm, n, *_):
            a = self.heap_at
            self.heap_at += (n + 15) & ~15
            mm.mem[a:a + n] = bytes(n)
            return a
        if scalar:
            self.hook("__nw__FUi", new)
        self.hook("__nwa__FUi", new)

    def hook_chunks(self):
        """GetChunkAdrsF: a stand-in chunk; DMY_center01 at the case's centre
        (game.center)."""
        def chunk(mm, s, n, *_):
            name = self.cstr(n)
            a = self.alloc(32, name)
            if name == "DMY_center01":
                for k in range(4):
                    mm.store(a + 16 + 4 * k, 4, self.center[k])
            return a
        self.hook("GetChunkAdrsF__8ccStreamFPCci", chunk)

    def hook_anm_ct(self):
        """ccAnm::ccAnm: the object cleared, its speed 256, no clip."""
        def anm_ct(mm, a, *_):
            mm.mem[a:a + 0x110] = bytes(0x110)
            mm.store(a + 0x9C, 2, 256)
            self.anms[a] = [None, 0]
            return a
        self.hook("__ct__5ccAnmFv", anm_ct)

    def hook_push(self):
        """CollisionDetection finds nothing but in the case's push frames
        (game.push, game.frame_no)."""
        def collide(mm, hit, *_):
            if self.push[0] <= self.frame_no < self.push[1]:
                mm.mem[hit + 0x30:hit + 0x40] = bytes(16)
                return 1
            return 0
        self.hook("CollisionDetection__9ccCharHitFv", collide)

    def hook_objs(self):
        """GetObjAdrsF and GetSubstAdrsF: a stand-in object each (Mutation's
        bosses)."""
        self.hook("GetObjAdrsF__7ccClumpFPCciP19ccSubstSearchResult", lambda mm, *a: self.alloc(0x100))
        self.hook("GetSubstAdrsF__5ccAnmFPCcb", lambda mm, *a: self.alloc(0x100))

    def hook_flash3(self):
        """EntryFlash3 noted with its three times and t0's colour."""
        def flash3(mm, f, t_in, t_out, hold, *_):
            self.out.append(["flash3", s32(t_in), s32(t_out), s32(hold), mm.r[8] & 0xFFFFFFFF])
            return 0
        self.hook("EntryFlash3__8ccScFadeFiiiiffff", flash3)

    def hook_count(self):
        """A countdown's number over a character: its place always on
        screen, the number noted."""
        self.hook("ccCalcTagPos__FRA4_fRA4_iPf", lambda mm, *a: 1)
        self.hook("MakeSignedNum__6ccFontFil", lambda mm, f, k, n, *_: self.out.append(["count", s32(n)]) or 0)

    def hook_flash(self):
        self.hook("EntryFlash__8ccScFadeFiiffff",
                  lambda mm, f, t, c, *_: self.out.append(["flash", s32(t), c & 0xFFFFFFFF]) or 0)

    def hook_skills(self):
        """ccItemSkillRequest and Compel noted; cast through it (flag set),
        _ccSkillRequest's caster side: skillID, skillStatus 9 and
        targetChar (gcmn 0x00572b78)."""
        def skill(mm, cp, tp, sid, flag, *_):
            self.out.append(["skill", s32(sid), int(flag != 0)])
            if flag:
                mm.store(cp + 0x7C, 2, sid & 0xFFFF)
                mm.store(cp + 0x7E, 2, 9)
                mm.store(cp + 0x78, 4, tp)
            return 0
        self.hook("ccItemSkillRequest__FP6ccCharP6ccCharii", skill)
        self.hook("ccItemSkillCompel__FP6ccCharP6ccCharii", skill)

    def hook_eff_init(self):
        """ccEff::Init: one pattern (+0x30), so a ccRand() % it holds."""
        def eff_init(mm, e, *_):
            mm.store(e + 0x30, 4, 1)
            return 0
        self.hook("Init__5ccEffFP10ccEffChunki", eff_init)

    def hook_notes(self, pairs):
        """Calls that only note themselves: (name, key) each."""
        for name, key in pairs:
            self.hook(name, lambda mm, *a, key=key: self.out.append([key]) or 0)

    def hook_after_images(self):
        """EntryAfterImage noted with its ENTRYAFTERIMAGE_T (up to `ss`, and
        `scaleTime`) and the blend its manager has at the time (+0x29028),
        which InitAfterImage leaves at 1."""
        blend = at(0x2D0) + (0x28028 if FIRST else 0x29028)

        def init(mm, a, *_):
            mm.store(a + blend, 4, 1)
            return 0
        self.hook("InitAfterImage__6ccBossFP5ccAnmi", init)

        def after_image(mm, a, t, *_):
            self.out.append(["afterimage", *image_words(mm, t), mm.load(a + blend, 4)])
            return 0
        self.hook("EntryAfterImage__6ccBossFP17ENTRYAFTERIMAGE_T", after_image)

    def hook_plane(self):
        """ccHitCheckLM finds the plane z 0: -1 short of a point above it."""
        def land(mm, sp, ep, mask, *_):
            z = mm.load(ep + 8, 4)
            below = (z & 0x7FFFFFFF) == 0 or z >> 31 == 1
            mm.f[0] = 0 if below else 0xBF800000
            return 0
        self.hook("ccHitCheckLM__FPfPfUi", land)

    def stand_in(self, kind, life, ret=lambda k: k):
        """A ccBossEff*Create stood in for: a 16-byte effect, m_bEnabled
        set, in the manager's first free slot, enabled for `life(mm, args)`
        of the manager's passes; it answers `ret(slot)` (-1 when full)."""
        def create(mm, *a):
            e = self.alloc(16)
            mm.store(e, 1, 1)
            self.effs[e] = [kind, 0, life(mm, a)]
            for k in range(1024):
                if mm.load(self.MGR + SLOTS + 4 * k, 4) == 0:
                    mm.store(self.MGR + SLOTS + 4 * k, 4, e)
                    self.out.append(["eff", kind, k])
                    return ret(k)
            self.out.append(["eff", kind, -1])
            return 0xFFFFFFFF
        return create

    def slots(self):
        """The manager's slots in use: (slot, effect)."""
        m = self.m
        for k in range(1024):
            e = m.load(self.MGR + SLOTS + 4 * k, 4)
            if e:
                yield k, e

    def effects_by_vtable(self, vt):
        """Each slot's [slot, kind, enabled]: a stand-in's kind, a native's
        by its vtable (vt: vtable -> kind, -1 when not listed)."""
        m = self.m
        return [[k, self.effs[e][0] if e in self.effs else vt.get(m.load(e + EFF_VT, 4), -1), m.load(e, 1)]
                for k, e in self.slots()]

    def manager_pass(self, starts=None, start_life=0):
        """ccBossEffManager::Draw's loop: a disabled effect freed, a
        stand-in's life counted, a native effect's Draw (vtable +8) run;
        then the skill starts' lives (`starts`: effect -> count, endFlag
        bit 3 of +0x60 from `start_life`) and ccBossBlur::Main."""
        m = self.m
        # Read slot by slot: a native Draw may fill a later slot this pass.
        for k in range(1024):
            e = m.load(self.MGR + SLOTS + 4 * k, 4)
            if not e:
                continue
            if not m.load(e, 1):
                m.store(self.MGR + SLOTS + 4 * k, 4, 0)
                continue
            st = self.effs.get(e)
            if st is not None:
                st[1] += 1
                if st[1] >= st[2]:
                    m.store(e, 1, 0)
                continue
            m.call(m.load(m.load(e + EFF_VT, 4) + 8, 4), (e,))
        for e in starts or ():
            starts[e] += 1
            if starts[e] >= start_life:
                m.store(e + 0x60, 1, m.load(e + 0x60, 1) | 8)
        blur_main(self, self.MGR)


# A case's run, as every boss's harness lays it.

def seed_rands(game, case):
    """newlib's rand() at the case's state, ccRand's table from its seed at
    its index."""
    m = game.m
    game.g.set_rand(case["rand"])
    mt = eai.sgenrand(case["seed"])
    for k in range(624):
        m.store(eai.MT + 8 * k, 8, mt[k])
    m.store(eai.MTI, 4, case["mti"])


def lay_party(game, party, plw, party_at):
    """The party on the command lists' scene, Kite the player (plw +0x20),
    the party's members and ids (party_at), each member's +0x94 cleared."""
    m = game.m
    game.c.scene.put(party, list(range(len(party))), [])
    m.store(plw + 0x20, 4, SCN)
    for k in range(3):
        m.store(party_at + 4 * k, 4, SCN + 0x1000 * k if k < len(party) else 0)
        m.store(party_at + 12 + 4 * k, 4, party[k].id if k < len(party) else 0xFFFFFFFF)
    m.store(party_at + 24, 4, len(party))
    for k in range(len(party)):
        m.store(SCN + 0x1000 * k + 0x94, 4, 0)


def reset_menu(game, case, menu):
    """No menu up, test_battle's ccMenu cleared, ccSys's count at the case's;
    ccSys's address."""
    m = game.m
    game.g.env.menu_type = -1
    m.mem[menu:menu + 0x240] = bytes(0x240)
    sys_ = m.load(game.sym("ccSys"), 4)
    m.store(sys_ + 0x358, 4, case["count"])
    return sys_


def begin_case(game, case, boss, size, menu, plw, party_at, wm=None, ene_root=True):
    """A case laid out: the scene reset (new objects at NEW), the stand-ins'
    and heap's places back, the centre (if the case has one), the boss's
    memory cleared, the cameras, the manager and the stage fader; worldman
    (wm) and its event area; the party and the command lists' ends
    (cmndEneRoot cleared with `ene_root`), the rands, the menu. ccSys's
    address."""
    c, m = game.c, game.m
    c.reset()
    c.scene.new_at = NEW
    game.fake_at, game.heap_at = game.FAKE, game.HEAP
    game.effs.clear()
    game.anms.clear()
    game.out.clear()
    game.stage_on = False
    if "center" in case:
        game.center = case["center"]
    m.mem[boss:boss + size] = bytes(size)
    put_draw_camera(game, case)
    make_manager(game, game.MGR, case)
    m.store(game.sym("_g_bossEffManager"), 4, game.MGR)
    m.store(game.sym("scFadeDef"), 4, game.STAGE + 0x200)
    if wm is not None:
        m.store(game.sym("worldman"), 4, wm)
        m.store(wm + 1092, 4, wm + 0x800)
    party = case["party"]
    lay_party(game, party, plw, party_at)
    m.store(game.sym("cmndPcLast"), 4, SCN + 0x1000 * (len(party) - 1))
    m.store(game.sym("cmndEneLast"), 4, 0)
    if ene_root:
        m.store(game.sym("cmndEneRoot"), 4, 0)
    m.store(inf_va(0x00378C5C), 4, 0)
    seed_rands(game, case)
    return reset_menu(game, case, menu)


def frame_start(game, case, f, sys_):
    """A frame's start: the out cleared, ccSys's count, the menu up at f."""
    game.out.clear()
    game.m.store(sys_ + 0x358, 4, case["count"] + 1 + f)
    now = [v for k, v in case["menus"] if k <= f]
    game.g.env.menu_type = now[-1] if now else -1


# The script's affects every boss's harness has, on `boss` from Kite.

def hit(game, boss, p0, skill=0, by=None):
    game.m.call(game.sym("EntryAffect__6ccCharFP6ccCharssss"),
                (boss, SCN if by is None else by, 1, p0 & 0xFFFF, skill & 0xFFFF, 0))


def affect(game, boss, kind, p0=0, skill=0):
    """EntryAffect(boss, Kite, kind, p0, skill): 13 and 21 the drain's, 3 a
    hold."""
    game.m.call(game.sym("EntryAffect__6ccCharFP6ccCharssss"), (boss, SCN, kind, p0 & 0xFFFF, skill & 0xFFFF, 0))


def set_gauge(game, boss, p0):
    """The protect gauge (PP, +0x140)."""
    game.m.store(boss + 0xE0 + 0x60, 2, p0 & 0xFFFF)


def set_restore(game, boss, p0):
    """The gauge's restore (+0x142)."""
    game.m.store(boss + 0xE0 + 0x62, 2, p0 & 0xFFFF)


def stop_skill(game, boss):
    """skillID and skillStatus cleared."""
    game.m.store(boss + 0x7C, 2, 0)
    game.m.store(boss + 0x7E, 2, 0)


def member_hp(game, who, p0):
    """Member `who`'s HP (0 down)."""
    game.m.store(SCN + 0x1000 * who + 8, 2, p0 & 0xFFFF)


def set_act(game, boss, p0):
    """The act (+0x1a2) at p0, its process and count at 0."""
    m = game.m
    m.store(boss + at(0x1A2), 2, p0 & 0xFFFF)
    m.store(boss + at(0x1A4), 2, 0)
    m.store(boss + at(0x1A6), 2, 0)


def listed(game, ch):
    """Whether ch is on the enemies' command list (cmndEneRoot, +0xbc)."""
    m = game.m
    a = m.load(game.sym("cmndEneRoot"), 4)
    n = 0
    while a and n < 64:
        if a == ch:
            return 1
        a = m.load(a + 0xBC, 4)
        n += 1
    return 0


def f32s(m, a, n):
    return [m.load(a + 4 * k, 4) for k in range(n)]


def boss_char(game, r):
    """A boss's ccChar as SetBaseParam leaves it (bossTbl row r), at the
    origin: the probe makes the boss on it as the game did."""
    import types
    row = dict(game.c.data.bosses[r])
    ch = types.SimpleNamespace()
    ch.row = row
    ch.type = row.get("type", 0x80)
    ch.id, ch.level, ch.exp = r, row.get("level", 1), 0
    ch.real = list(row["elm"])
    ch.temp, ch.time = [0] * 16, [0] * 16
    ch.PP = ch.PPcount = ch.PPrestore = 0
    ch.HP, ch.SP, ch.maxHP, ch.maxSP = row["maxHP"], row["maxSP"], row["maxHP"], row["maxSP"]
    ch.cond = [0] * 16
    ch.speed_value = F_ONE
    ch.ent_root = 0
    ch.pos = [0, 0, 0, F_ONE]
    ch.pos_p = [0, 0, 0, F_ONE]
    ch.width = row.get("width", 0)
    return ch


def char_tokens(game, case, pre, va=False):
    """The party and the boss's character as a probe request reads them,
    then the slots (with `va`, the members' addresses too)."""
    b = game.c.b
    party = case["party"]
    chars = [ser_char(p, b) for p in party] + [ser_char(pre, b)]
    n = len(party)
    members = [k if k < n else -1 for k in range(3)]
    ids = [party[k].id if k < n else -1 for k in range(3)]
    vas = [SCN + 0x1000 * k if k < n else 0 for k in range(3)] if va else []
    return [len(chars)] + chars + [n] + list(range(n)) + members + ids + vas + [n]


def party_tokens(game, name, case, pre, va=False):
    """The head of a boss's probe request: its name, the characters and
    slots (char_tokens), the centre and Kite's place."""
    return ([name] + char_tokens(game, case, pre, va) + case["center"][:3] + list(case["party"][0].pos)
            + [0, 0, 0, 0])


def list_tokens(rows):
    """A list of rows as the probe reads it: the count, then each row."""
    out = [len(rows)]
    for r in rows:
        out += list(r)
    return out


# The vectors a stand-in's native Create is given, made in this order: pos,
# dirc, two turns, a ring's param.
NATIVE_VECS = (("p", (100.0, -200.0, 0.0, 1.0)), ("d", (0.0, 0.0, 0.5, 0.0)), ("r", (1.5707964, 0, 0, 1.0)),
               ("q", (1.5707964, 0, 0, -1.0)), ("s", (0.0, 0.33333334, 10.0, 0.0)))


def native_life(game, name, ptrs, floats, ints, vecs=NATIVE_VECS, fade=True, each=NOP):
    """The Draws the game's effect runs until it clears m_bEnabled: its
    Create `name` run natively (the stand-in unhooked) on the vectors
    `ptrs` names, `floats` in f12 on and `ints` after them, then the Draw of
    what it put in the manager, frame after frame (the particles' check
    native too). `fade`: scFadeDef at the stage fader; `each(m, e)` before
    every Draw."""
    m, sym = game.m, game.sym
    game.fake_at, game.heap_at = game.FAKE, game.HEAP
    m.mem[game.MGR:game.MGR + MGR_SIZE] = bytes(MGR_SIZE)
    m.store(sym("_g_bossEffManager"), 4, game.MGR)
    if fade:
        m.store(sym("scFadeDef"), 4, game.STAGE + 0x200)
    made_vecs = {}
    for key, v in vecs:
        a = game.alloc(16)
        for k, x in enumerate(v):
            m.store(a + 4 * k, 4, fbits(x))
        made_vecs[key] = a
    args = tuple(made_vecs[c] for c in ptrs) + tuple(ints)
    for k, x in enumerate(floats):
        m.f[12 + k] = fbits(x)
    stand_in = m.hooks.pop(sym(name))
    try:
        k = s32(m.call(sym(name), args))
    finally:
        m.hooks[sym(name)] = stand_in
    # The effect the id names (a magic square's -1: the one it made).
    made = [e for _, e in game.slots()]
    e = m.load(game.MGR + SLOTS + 4 * k, 4) if k >= 0 else made[0]
    draw = m.load(m.load(e + EFF_VT, 4) + 8, 4)
    check = sym("ccCheckParticleGenerator__FP19ccParticleGenerator")
    alive = m.hooks.pop(check, None)
    n = 0
    try:
        while m.load(e, 1) and n < 2000:
            each(m, e)
            m.call(draw, (e,))
            n += 1
    finally:
        if alive is not None:
            m.hooks[check] = alive
    m.mem[game.MGR:game.MGR + MGR_SIZE] = bytes(MGR_SIZE)
    return n


def diffs(a, b_, path=""):
    """Where two JSON values part: the paths and both sides."""
    if isinstance(a, list) and isinstance(b_, list) and len(a) == len(b_):
        out = []
        for k, (x, y) in enumerate(zip(a, b_)):
            out += diffs(x, y, f"{path}[{k}]")
        return out
    if isinstance(a, dict) and isinstance(b_, dict):
        out = []
        for k in a:
            out += diffs(a[k], b_.get(k), f"{path}.{k}")
        return out
    return [] if a == b_ else [f"{path}: game {a} port {b_}"]


def compare_frames(label, g_frames, line, same=None):
    """The game's frames against the probe's answer to `line`, frame by
    frame (`same` first makes both sides comparable); the game's frames."""
    p_frames = rs.ask([line])[0]
    for f, (a, b_) in enumerate(zip(g_frames, p_frames)):
        a = rs.norm(a)
        if same is not None:
            same(a, b_)
        for k in a:
            if a[k] != b_.get(k):
                d = "\n  ".join(diffs(a[k], b_.get(k))[:12])
                raise AssertionError(f"{label} frame {f - 1}: {k}\n  {d}\n act {a.get('act')} port {b_.get('act')}\n"
                                     f" out {a.get('out')}\n port {b_.get('out')}")
    if len(g_frames) != len(p_frames):
        raise AssertionError(f"{label}: {len(g_frames)} game frames, {len(p_frames)} port frames")
    return g_frames


def needs(cls, name, volumes):
    """setUpClass's checks: the boss's volume and the extracted disc; then
    the probe built."""
    if volume.NAME not in volumes:
        raise unittest.SkipTest(f"{name} is {' and '.join(v.capitalize() + chr(39) + 's' for v in volumes)}: "
                                f"PINEY_VOLUME={' or '.join(volumes)}")
    if not (os.path.exists(rs.ELF) and os.path.exists(rs.ISO)):
        raise unittest.SkipTest("the disc is not extracted")
    rs.build()


class Game(BossGame):
    """The machine with Skeith's hooks."""

    CLIPS = "bossclips"
    FAKE, MGR, STAGE = FAKE, MGR, STAGE

    def own(self):
        self.b = self.c.b

    def boss_hooks(self):
        m, out = self.m, self.out
        hook, nop, this = self.hook, NOP, THIS
        hook("__construct_array", lambda mm, a, *_: a)
        hook("GetChunkAdrsF__8ccStreamFPCci", lambda mm, s, n, *_: self.alloc(16, self.cstr(n)))
        hook("GetObjAdrsF__7ccClumpFPCciP19ccSubstSearchResult", lambda mm, *a: self.alloc(0x100))
        hook("ApplyClump__5ccAnmFP7ccClumpP8ccStream", nop)
        hook("__ct__9ccLatticeFii", this)
        self.hook_anm_ct()
        self.nops(("DrawParts__6ccBossFP5ccAnmi", "NextVertex__9ccLatticeFv", "SetPos__9ccLatticeFPfi",
                   "Disp__9ccLatticeFv", "MakePacket__15ccBufferReverceFv", "ccSqFade__FiUsiUc",
                   "SetHitSW__9ccCharHitFi", "CollisionDetection__9ccCharHitFv"))
        hook("__ct__15ccBufferReverceFv", this)

        def center(mm, a, *_):
            for k in range(4):
                mm.store(a + at(0x1E0) + 4 * k, 4, self.center[k])
                mm.store(a + at(0x1F0) + 4 * k, 4, self.center[k])
            return 0
        hook("InitCenterPos__6ccBossFv", center)

        # the stage fader: one element, on from EntryFlash3 to DeleteFade
        def flash3(mm, f, t0, t1, t2, *_):
            if f == STAGE:
                self.stage_on = True
            return 0
        hook("EntryFlash3__8ccScFadeFiiiiffff", flash3)
        hook("CheckFade__8ccScFadeFi", lambda mm, f, i, *_: int(self.stage_on and i == 0))

        def delete_fade(mm, f, i, *_):
            if f == STAGE:
                self.stage_on = False
            return 0
        hook("DeleteFade__8ccScFadeFi", delete_fade)
        self.hook_flash()
        # Unnamed in Outbreak's build (0x00417db0, as test_battle_gorre_rs.py
        # finds it): OnMagicAtk's only unnamed callee. Not on Japan's first two.
        named = volume.program(volume.ELF).symbol_named("SwitchLayer__11EVENTAREAB0Fv")
        if not EARLY:
            layer = named.value if named else volume.callee("OnMagicAtk__8ccBoss01Fv", 0)
            m.hooks[layer] = lambda mm, *a: out.append(["switch_layer"]) or 0

        # Kind 2's (num, life), kind 3's ring by its last argument.
        def life(kind):
            return lambda mm, a: eff_life(kind, [s32(mm.r[6]), s32(mm.r[7])] if kind == 2
                                          else [s32(mm.r[7])] if kind == 3 else [])
        for kind, name in enumerate(("ccBossEffWaveShockCreate__FPfPff", "ccBossEffMagicSquareCreate__FPfi",
                                     "ccBossEffForceGeneratorCreate__FPfPffffiii",
                                     "ccBossEffAutoSamonRingCreate__FPfPfPfi", "ccBossEffIceBreakCreate__FPff",
                                     "ccBossEffDeadCreate__FPfPfi")):
            hook(name, self.stand_in(kind, life(kind)))
        hook("ccItemSkillRequest__FP6ccCharP6ccCharii",
             lambda mm, cp, tp, sid, *_: out.append(["skill", s32(sid)]) or 0)

    def effects_pass(self):
        """The manager's pass: Skeith's effects are all stand-ins."""
        self.manager_pass()

    def effects(self):
        return self.effects_by_vtable({})


def rnd_member(c, rnd, slot):
    """A party member standing near the arena's centre, alive."""
    b, tb = c.b, c.tb
    pc = tb.rnd_pc(b, c.data, rnd)
    pc.type = 7 if slot == 0 else 6
    pc.cond = [0] * 16
    pc.HP = rnd.randrange(50, 2000)
    pc.maxHP = max(pc.HP, rnd.randrange(50, 2000))
    pc.pos = [fbits(rnd.uniform(-900, 900)), fbits(rnd.uniform(-900, 900)), 0, F_ONE]
    pc.pos_p = list(pc.pos)
    pc.width = fbits(rnd.uniform(20, 60))
    return pc


def rnd_case(c, rnd):
    n = rnd.randrange(1, 4)
    party = [rnd_member(c, rnd, k) for k in range(n)]
    frames = rnd.randrange(300, 1500)
    script = []
    # hits from Kite, the gauge now and then, the drain late
    for f in sorted(rnd.sample(range(frames), min(frames // 20, 60))):
        kind = rnd.choice((0, 0, 0, 1, 4))
        p0 = {0: rnd.randrange(-1, 400), 1: rnd.randrange(0, 300), 4: rnd.randrange(0, 200)}[kind]
        script.append((f, kind, p0))
    if rnd.random() < 0.6:
        f = rnd.randrange(frames // 3, frames)
        script += [(f, 2, 0), (f, 3, 0)]
        # and now and then Kite finishing it off (4500 HP after the 21)
        if rnd.random() < 0.5:
            g = f + rnd.randrange(1, 60)
            while g < frames:
                script.append((g, 0, rnd.randrange(150, 400)))
                g += rnd.randrange(2, 12)
        script.sort(key=lambda s: s[0])
    menus = []
    if rnd.random() < 0.5:
        for _ in range(rnd.randrange(1, 4)):
            a = rnd.randrange(0, frames)
            menus += [(a, rnd.choice((0, 5, 74))), (a + rnd.randrange(1, 40), -1)]
        menus.sort()
    center = [fbits(rnd.uniform(-200, 200)), fbits(rnd.uniform(-200, 200)), 0, F_ONE]
    seed = rnd.randrange(1, 1 << 32)
    case = {"party": party, "frames": frames, "script": script, "menus": menus, "center": center,
            "rand": rnd.randrange(0, 1 << 63), "seed": seed, "mti": rnd.randrange(1, 624), "count": rnd.randrange(0, 1000)}
    # Drawn last, so the cases of a seed are the ones before the blur.
    case.update(blur_case(rnd))
    case.update(draw_case(rnd))
    return case


def run_game(game, case):
    c, m = game.c, game.m
    c.reset()
    game.fake_at = FAKE
    game.effs.clear()
    game.anms.clear()
    game.out.clear()
    game.stage_on = False
    m.mem[BOSS:BOSS + BOSS_SIZE] = bytes(BOSS_SIZE)
    put_draw_camera(game, case)
    make_manager(game, MGR, case)
    m.store(game.sym("_g_bossEffManager"), 4, MGR)
    m.store(game.sym("scFadeDef"), 4, STAGE + 0x200)
    party = case["party"]
    lay_party(game, party, PLW, PARTY)
    # the command lists' ends, for ccEntryCmnd: the party's last, no enemies
    m.store(inf_va(0x00378C4C), 4, SCN + 0x1000 * (len(party) - 1))
    m.store(inf_va(0x00378C54), 4, 0)
    m.store(inf_va(0x00378C5C), 4, 0)
    game.center = case["center"]
    seed_rands(game, case)
    sys_ = reset_menu(game, case, MENU)
    m.call(game.sym("__ct__8ccBoss01Fv"), (BOSS,))
    post_cams(game, BOSS, case["cam"])
    frames = [game_state(game, len(party))]
    acts = {0: lambda p0: hit(game, BOSS, p0), 1: lambda p0: set_gauge(game, BOSS, p0),
            2: lambda p0: affect(game, BOSS, 13), 3: lambda p0: affect(game, BOSS, 21),
            4: lambda p0: set_restore(game, BOSS, p0)}
    for f in range(case["frames"]):
        frame_start(game, case, f, sys_)
        for sf, kind, p0 in case["script"]:
            if sf == f:
                acts[kind](p0)
        game.effects_pass()
        m.call(game.sym("Main__8ccBoss01Fv"), (BOSS,))
        # the menu's bar, as Main writes it
        frames.append(game_state(game, len(party)))
    return frames


def game_state(game, n):
    m = game.m
    a = BOSS
    ld = lambda o, s=4, sg=False: m.load(a + at(o), s, sg) if at(o) is not None else 0  # noqa: E731
    anm = m.load(a + 0xD4, 4)
    wave = ld(0x29358)
    clip = game.anms.get(anm, [None, 0])
    wclip = game.anms.get(wave, [None, 0])
    tgt = m.load(a + 0x78, 4)
    party = []
    for k in range(n):
        va = SCN + 0x1000 * k
        party.append([s16(m.load(va + 0x70, 2)), s16(m.load(va + 10, 2)), s16(m.load(va + 8, 2))])
    return {
        "act": [ld(0x1A2, 2, True), ld(0x1A4, 2, True), ld(0x1A6, 2, True)],
        "pat": [pat_tbl(ld(0x208)), s32(ld(0x20C)), s32(ld(0x210)), s32(ld(0x29644))],
        "stop": [s32(ld(0x29328)), s32(ld(0x2932C)), ld(0x1D2, 1, True), ld(0x1A0, 2, True)],
        "move": [ld(0x188), ld(0x18C), ld(0x190), ld(0x194), ld(0x198)],
        "tgt": [(tgt - SCN) // 0x1000 if tgt else -1, ld(0x180), ld(0x184)],
        "pos": [ld(0x40), ld(0x44), ld(0x48)],
        "posp": [ld(0x50), ld(0x54), ld(0x58)],
        "dirc": ld(0x68),
        "hp": [ld(0x70, 2, True), ld(0x74, 2, True)],
        "pp": [ld(0x140, 2, True), ld(0x142, 2, True)],
        "flags": [ld(0x1D8, 1, True), ld(0x1D3, 1, True), ld(0x1D7, 1, True), s32(ld(0x2BC)), ld(0x1D6, 1, True),
                  ld(0x1D5, 1, True), ld(0x1D4, 1, True), ld(0x1D0, 1, True), s32(ld(0x29334)), s32(ld(0x29338)),
                  ld(0x1D1, 1, True)],
        "anm": [clip[0] or "", clip[1] >> 8],
        "wave": [wclip[0] or "", wclip[1] >> 8, m.load(wave + 0x9C, 2)],
        "tr": [ld(0x29380 + 0x120), ld(0x8C), ld(0x88)],
        "center": [ld(0x200), ld(0x204)],
        "eff": game.effects(),
        "party": party,
        "out": list(game.out),
        "menu": [menu_word(m, o) for o in (0xFE, 0x100, 0x26, 0x14, 0xF0, 0xF2)],
        "blur": blur_state(game, MGR),
        "rand": game.g.rand_now(),
        "cc": s32(m.load(eai.MTI, 4)),
        "cams": cams_state(game),
        "bcam": bosscam_state(game, BOSS),
    }


def pat_tbl(p):
    return {inf_va(0x005EB430): 0, inf_va(0x005EB490): 1, inf_va(0x005EB530): 2}.get(p, -1)


def request(game, case, pre):
    """The probe's `boss` request: the scene as the constructor found it."""
    parts = (party_tokens(game, "boss", case, pre)
             + [case["rand"], case["seed"], case["mti"], case["count"], case["frames"]]
             + list_tokens(case["script"]) + list_tokens(case["menus"]))
    parts += blur_tokens(case)
    parts += draw_tokens(case)
    return " ".join(str(x) for x in parts)


def compare(game, case, label):
    return compare_frames(label, run_game(game, case), request(game, case, boss_char(game, 0)))


# Skeith's calls (the arguments ccBoss01 passes; pos and dirc aside)
CREATES = {
    0: ("ccBossEffWaveShockCreate__FPfPff", "pd", [1.0], ()),
    1: ("ccBossEffMagicSquareCreate__FPfi", "p", [], (0,)),
    2: ("ccBossEffForceGeneratorCreate__FPfPffffiii", "pd", [10.0, 200.0, 200.0], (8, 100, 8)),
    3: ("ccBossEffAutoSamonRingCreate__FPfPfPfi", "pdq", [], (35,)),
    4: ("ccBossEffIceBreakCreate__FPff", "p", [2.0], ()),
    5: ("ccBossEffDeadCreate__FPfPfi", "pp", [], (0,)),
}


def end_generator(m, e):
    """The death's last generator (+8 Pgp) ended (its endFlag): Japan's
    Vol. 1 reads the flag itself, after the generator is freed, where
    America's asks whether it is still listed."""
    g = m.load(e + 8, 4)
    if g:
        m.store(g + 0xF1, 1, 1)


def skeith_life(game, kind):
    """native_life for Skeith's kind: its ring's param OnMagicAtk's
    (0, 1/3, 10)."""
    name, ptrs, floats, ints = CREATES[kind]
    vecs = NATIVE_VECS[:2] + (("q", (0.0, 1.0 / 3, 10.0, 0.0)),)
    each = end_generator if EARLY and kind == 5 else NOP
    return native_life(game, name, ptrs, floats, ints, vecs, fade=False, each=each)


class Against(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (os.path.exists(rs.ELF) and os.path.exists(rs.ISO)):
            raise unittest.SkipTest("the disc is not extracted")
        rs.build()
        cls.game = Game()

    def test_effect_lives(self):
        for kind, (name, _, _, ints) in CREATES.items():
            args = list(ints[:2]) if kind == 2 else []
            with self.subTest(name):
                self.assertEqual(skeith_life(self.game, kind), eff_life(kind, args))

    def test_blur_main(self):
        """ccBossBlur::Main (INF gcmn 0x00461200) on blurs in any state,
        the callback's statics too, against battle_probe's `bossblur`:
        every branch of the ease (from above and below 1, the turn from
        either side of 0 or 0), the exit, the callback."""
        game, m = self.game, self.game.m
        rnd = random.Random(4321)
        exits = 0
        for k in range(200):
            scale0 = fbits(rnd.choice((rnd.uniform(0.9, 1.1), 1.0)))
            turn0 = fbits(rnd.choice((rnd.uniform(-0.3, 0.3), 0.0)))
            state = [fbits(rnd.uniform(0.9, 1.1)) if rnd.random() < 0.3 else scale0, scale0,
                     fbits(rnd.uniform(-0.3, 0.3)) if rnd.random() < 0.3 else turn0, turn0,
                     rnd.getrandbits(32), rnd.getrandbits(32), rnd.randrange(2),
                     rnd.choice((0, 0, 0, rnd.getrandbits(32))), rnd.randrange(2)]
            case = {"blur": [state[7], rnd.randrange(2), fbits(rnd.uniform(-3.14, 3.14))]}
            make_manager(game, MGR, case)
            b = MGR + BLUR
            for o, v in zip((0x0C, 0x10, 0x14, 0x18, 0x1C, 0x20, 0x24, 0x28), state):
                m.store(b + o, 4, v)
            m.store(b + 0x2C, 4, game.sym("ccBoss03BlurParamCB__FPfPfPUi") if state[8] else 0)
            frames = rnd.randrange(1, 80)
            g = []
            for _ in range(frames):
                blur_main(game, MGR)
                g.append(blur_state(game, MGR))
            req = ["bossblur"] + state + case["blur"][1:] + [frames]
            p = rs.ask([" ".join(str(x) for x in req)])[0]
            self.assertEqual(rs.norm(g), p, f"blur case {k}")
            exits += any(f[7] == 1 for f in g) and state[7] == 0
        self.assertGreater(exits, 5)

    @unittest.skipIf(volume.JAPAN and not FIRST, "Skeith fights in Vol. 1 alone; Japan's Vols. 2 and 3 "
                     "keep versions of him between Vol. 1's and America's that nothing starts")
    def test_cases(self):
        for seed in range(6):
            rnd = random.Random(7000 + seed)
            compare(self.game, rnd_case(self.game.c, rnd), f"case {seed}")


def bulk(n, seed0=9000):
    rs.build()
    game = Game()
    for k in range(n):
        rnd = random.Random(seed0 + k)
        compare(game, rnd_case(game.c, rnd), f"case {seed0 + k}")
        print(f"case {seed0 + k} ok", flush=True)


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "bulk":
        bulk(int(sys.argv[2]))
    else:
        unittest.main()
