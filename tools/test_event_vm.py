#!/usr/bin/env python3
"""The event interpreter (crates/piney-event) against the game's own code.

The game's functions run in tools/eemu.py, extended here (EvMachine) with the
64-bit variable shifts dsllv, dsrlv and dsrav that the flag code uses. Main
alone is loaded; the few calls into overlays and into rendering are hooked
and answer from a world description both this file and the Rust test build
from the same seed. Everything the scripts read and write in ccSaveData is
the game's code at work: ccEventFlagSet, CheckOpen, SetCurrentOpen, Execute,
ccStartEvent, ccStartThEvent, NewMail, AddItem, SetGateList and the rest run
unhooked.

What is compared (in crates/piney-event/tests/vm.rs, against the fixture this
writes; the Rust side cannot run eemu):

- init: the boot's save (ccSaveData's constructor with ccSnd pointing at a
  constructed ccSound, then Init(1)) but for Init's text, against the port's
  SaveData::boot; the Rust side starts every case from SaveData::boot.
- flagset: ccEventFlagSet(n) for every script, from the boot save and from
  random saves: every byte of the slot (the 0x8530-byte saveData and the
  extension after it, where a disc has one), and the event manager's
  registers (mng_digest).
- startth, startev: ccStartThEvent on random saves; ccStartEvent(vol, flag)
  for volumes 1-4 and both flags.
- open: the header's and every block's CheckOpen at lv 2, walked with the
  game's SetCurrentOpen, for every script under random saves and worlds.
- cond: every condition of every script alone, under the same.
- sub: eventSub(n) at lv 2 run to its end, frames and save.
- play: every block of every script played with Execute at lv 2 in turn,
  whatever its conditions: the frames each takes, the save, the registers.
- desktop: a new game reaching the desktop. The boot's ccStartEvent(1, 0),
  then the desktop setup's ccStartThEvent and phases 0, 2 and 4 with the
  game's own ccThEvent running frame by frame (its Breath is the frame
  boundary), then play: the desktop asks CheckOperate for two operations
  and the player reads two mails. The phase after each frame, every hooked
  call with its frame, and the save three times.

The unit tests run each disc's own opening (OPENINGS) from its boot, its
title's New Game or CONVERT and its desktop (opening_run); `openings`
writes them as numbers for crates/piney-game's desktop::openings.

Calls outside the event and save code (message windows, streams, overlays,
name entry, menus, gcmn) are hooked and finish at once; the Rust test host
answers the same way.

    python3 tools/test_event_vm.py                 the unit tests
    python3 tools/test_event_vm.py fixture         write crates/piney-event/tests/vm_fixture.txt
                                                   (_jp, _mut_jp, _out_jp and _qua_jp: FIXTURE_DISCS)
    python3 tools/test_event_vm.py openings        write PINEY_VOLUME's opening_fixture*.txt
                                                   (and work/analysis/openings/convert_*.txt)

The fixture holds numbers only: offsets and bytes, seeds, event numbers,
frame counts. No script, message or label text goes in it.
"""

import os
import pickle
import random
import struct
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402  # PINEY_VOLUME's disc (volume.py)
from volume import va as inf_va  # noqa: E402
import test_save_init_rs  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ELF = volume.ELF
FIXTURE = os.path.join(ROOT, "crates", "piney-event", "tests", "vm_fixture{}.txt")
FIXTURE_DISCS = {"infection": "", "infection-jp": "_jp", "mutation-jp": "_mut_jp", "outbreak-jp": "_out_jp",
                 "quarantine-jp": "_qua_jp"}

M32 = 0xFFFFFFFF
M64 = (1 << 64) - 1
SAVE_SIZE = 0x8530
EXT_SIZE = test_save_init_rs.EXT_SIZE
# ccSaveData::timeIdolRankStr: Init's text, kept out of the fixture.
IDOL_TEXT = (0x6775, 0x683D)

# Scratch memory (eemu has flat RAM up to 32 MB).
SAVE = 0x01800000
EVMNG = 0x01810000
GAME = 0x01811000
WORLDMAN = 0x01812000
SYS = 0x01813000
ENT = 0x01814000
EOT = 0x01815000
TSCB = 0x01816000
TARGET = 0x01817000
BOSSTSCB = 0x01818000
ENEMY = 0x01819000
OPERATE_CHAR = 0x0181C000   # a command target's ccChar, its base at +0x100
OPERATE_SEED, OPERATE_CASES = 9, 600
CHUNK = 0x0181a000
MENU = 0x0181b000
DTMENU = 0x0181c000
STREAM = 0x0181d000
EXT = 0x0181e000                # a later volume's save extension
DEMO_SAVE = 0x01810000          # the save in the title's machine (GameEvents.demo)
HEAP = 0x01900000

# ccSaveData offsets (Infection's DWARF, docs/formats/save.md).
EVENT_FLAG, EVENT_STATUS = 0x54f8, 0x64f8
MAIL, MAIL_ORDER, NEWS, BBS = 0x2264, 0x2464, 0x2864, 0x28e4
ITEMS, IMP, SKILLS, TALK = 0x30, 0xcfc, 0x1ec4, 0x220c
MEMBER = 0x2220   # flag, call, call store, exp, save: 5 ints
TOWN_MOVE, DT_LISTS = 0x2234, 0x2238    # wallpaper[3], bgm[3], str[5]
GATE_LIST, GATE_MARK, WORD_LIST, GATE_ORDER = 0x4fe4, 0x5048, 0x523c, 0x5278
AREA_BAN, PROTECT, PLCOL, CRISIS = 0x6548, 0x65c8, 0x6771, 0x6772
PARTY_TIME, SPC, SPC_SIZE = 0x73b8, 0x7488, 0xdc
LAST_TOWN, CLEAR_FLAG, PARODY = 0x8426, 0x842a, 0x842b
EXT_TALK, EXT_SPC = SAVE_SIZE + 0x498, SAVE_SIZE + 0x4b4    # talkNum and spcParam of 18-20

# gcmn data the event code reads directly (the overlay is not loaded).
PARTY_MANAGER = inf_va(0x00730310)       # ccParty: memberChar[3], memberID[3] (+0x0c), num (+0x18)
SPC_MANAGER = inf_va(0x00730340)         # 5 x 0x2c, +0 code
PLW_PTR = inf_va(0x00730300)


def mng(inf_off):
    """The event manager's field at Infection's offset, on this disc."""
    return EVMNG + volume.member("ccEvent", inf_off)


def s16(v):
    v &= 0xFFFF
    return v - 0x10000 if v & 0x8000 else v


def s32(v):
    v &= M32
    return v - (1 << 32) if v & 0x80000000 else v


class SplitMix:
    """splitmix64, the generator the Rust test uses for the same seeds."""

    def __init__(self, seed):
        self.s = seed & M64

    def next(self):
        self.s = (self.s + 0x9E3779B97F4A7C15) & M64
        z = self.s
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
        return z ^ (z >> 31)

    def below(self, n):
        return self.next() % n

    def pick(self, seq):
        return seq[self.below(len(seq))]


def randomise_save(img, seed):
    """A random save over `img` (bytearray), member by member. The Rust test
    (tests/vm.rs, randomise_save) does exactly the same."""
    r = SplitMix(seed)

    def put(at, n, v):
        img[at:at + n] = (v & ((1 << (8 * n)) - 1)).to_bytes(n, "little")

    for n in range(512):
        x = r.next()
        f = r.next() & ((1 << 62) - 1) if x & 3 else 0
        if (x >> 2) & 7 == 0:
            f |= 1 << 62
        if (x >> 5) & 7 == 0:
            f |= 1 << 63
        put(EVENT_FLAG + 8 * n, 8, f)
    for i in range(80):
        put(EVENT_STATUS + i, 1, r.below(16) - 4)
    for i in range(512):
        put(MAIL + i, 1, r.pick((0, 0, 0, 1, 4, 5, 6)))
    k = r.below(64)
    for i in range(512):
        put(MAIL_ORDER + 2 * i, 2, r.below(512) if i < k else -1)
    for i in range(128):
        put(NEWS + i, 1, r.pick((0, 0, 1, 3)))
    for i in range(128 * 48):
        put(BBS + i, 1, r.pick((0, 0, 0, 1, 3, 7)))
    for i in range(5):
        v = r.next() & M32
        if i == 1 and r.below(2):
            v |= 0x80000000
        put(MEMBER + 4 * i, 4, v)
    put(TOWN_MOVE, 2, r.next())
    for i in range(11):
        put(DT_LISTS + 4 * i, 4, r.next())
    for i in range(25):
        put(GATE_LIST + 4 * i, 4, r.next())
        put(GATE_MARK + 4 * i, 4, r.next())
    for i in range(15):
        put(WORD_LIST + 4 * i, 4, r.next())
    for i in range(5 * 64):
        put(GATE_ORDER + 2 * i, 2, r.below(151) - 1)
    for i in range(32 * 4):
        put(AREA_BAN + i, 1, r.below(5) - 1)
    for i in range(5):
        put(PROTECT + 4 * i, 4, r.next())
    for i in range(18):
        put(TALK + i, 1, r.below(8))
    put(PLCOL, 1, r.below(2))
    put(CRISIS, 1, r.below(2))
    for pc in range(18):
        for k in range(40):
            at = ITEMS + 160 * pc + 4 * k
            if r.below(3):
                put(at, 2, -1)
                put(at + 2, 1, -1)
                put(at + 3, 1, 0)
            else:
                put(at, 2, r.below(100))
                put(at + 2, 1, r.below(16))
                put(at + 3, 1, r.below(100))
        for k in range(20):
            put(SKILLS + 40 * pc + 2 * k, 2, r.below(312) - 1 if k < 4 else -1)
        put(SPC + SPC_SIZE * pc + 0x14, 4, r.below(10_000_500))
        put(SPC + SPC_SIZE * pc + 0xda, 2, r.below(1100) - 50)
    for i in range(320):
        put(IMP + i, 1, r.below(100) if r.below(4) == 0 else 0)
    for i in range(17):
        put(PARTY_TIME + 4 * i, 4, r.below(7560 * 3))
    put(LAST_TOWN, 1, r.below(6))
    put(CLEAR_FLAG, 1, r.below(3))
    put(PARODY, 1, 1 if r.below(4) == 0 else 0)
    # Characters 18-20's, in the extension of a slot that has one.
    for k in range(3 if len(img) > SAVE_SIZE else 0):
        put(EXT_TALK + k, 1, r.below(8))
        put(EXT_SPC + SPC_SIZE * k + 0x14, 4, r.below(10_000_500))
        put(EXT_SPC + SPC_SIZE * k + 0xda, 2, r.below(1100) - 50)


POSITION_NUMS = (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 31, 40, 50)


class World:
    """A random world for the conditions: the mode and scene, the event
    manager's registers, the party, what is present, menus, pad, markers.
    The Rust test (tests/vm.rs, World) draws the same values in the same
    order."""

    def __init__(self, seed, stories):
        r = SplitMix(seed ^ 0x5EED5EED)
        self.status = r.pick((1, 2, 3, 5, 5, 5))
        self.area = r.below(3)
        self.server = r.below(5)
        self.town = r.below(6)
        self.field = r.below(4)
        self.dungeon = r.below(4)
        self.floor = r.below(4)
        self.block = r.below(6)
        self.phase = r.below(7) - 1
        self.msg_num = r.below(13)
        self.msg_select = r.below(4)
        self.operate = r.next() & ((1 << 29) - 1)
        self.operate_set = r.below(22) - 1
        if r.below(2):
            code, server, words, _ = stories[r.below(len(stories))]
            self.area_code_set = [0 if w is None else w for w in words]
            if r.below(2):
                self.server = server
        else:
            self.area_code_set = [r.below(40) - 1 for _ in range(3)]
        self.points = []
        for _ in range(16):
            if r.below(3) == 0:
                self.points.append((r.below(4), r.below(6), r.below(11)))
            else:
                self.points.append((-1, -1, -1))
        self.positions = [(r.below(4), r.below(6), POSITION_NUMS[k], float(r.below(500))) for k in range(16)]
        self.party = [0, r.pick((-1, -1) + tuple(range(1, 18))), r.pick((-1, -1) + tuple(range(1, 18)))]
        self.party_num = sum(1 for x in self.party if x != -1)
        self.spc = [x for x in self.party if x != -1] + [r.below(20) for _ in range(5)]
        self.spc = self.spc[:5]
        if r.below(2):
            self.target = (1 << r.pick((2, 3)), r.below(140), r.below(2))
        else:
            self.target = None
        self.chars = [(r.next() & M32, 125 + r.below(40)) for _ in range(r.below(4))]
        self.gimmicks = [(r.next() & M32, r.below(40), r.below(256)) for _ in range(r.below(3))]
        self.mc_num = r.below(2)
        self.boss_entry = r.below(17) - 1
        self.boss_task = r.pick((None, 0, 1))
        self.active = r.below(2)
        self.menu = r.pick((-1, -1, 0, 62))
        self.pad = r.next() & M32
        self.enemy_pp = [r.below(2) for _ in range(64)]
        self.town_marker_x = [float(r.below(500)) for _ in range(33)]


def machine_class():
    import eemu

    class EvMachine(eemu.Machine):
        """eemu.Machine plus dsllv, dsrlv and dsrav, and sqc2 of vf0."""

        def exec(self, pc, w):
            if w >> 26 == 0 and (w & 63) in (0x14, 0x16, 0x17):
                rs, rt, rd = (w >> 21) & 31, (w >> 16) & 31, (w >> 11) & 31
                sh = self.r[rs] & 63
                v = self.r[rt] & M64
                fn = w & 63
                if fn == 0x14:
                    out = (v << sh) & M64
                elif fn == 0x16:
                    out = v >> sh
                else:
                    out = (v - (1 << 64) if v >> 63 else v) >> sh
                self.set(rd, out & M64)
                return None
            if w >> 26 == 0x3E and (w >> 16) & 31 == 0:     # (0, 0, 0, 1)
                off = (w & 0xFFFF) - ((w & 0x8000) << 1)
                at = (self.r[(w >> 21) & 31] + off) & M32
                self.mem[at:at + 16] = struct.pack("<4f", 0, 0, 0, 1)
                return None
            return super().exec(pc, w)

        def call_nested(self, addr, args=()):
            """call() from inside a hook: the caller's registers are kept and
            the callee gets a stack well below the running code's."""
            saved = (list(self.r), list(self.f), self.hi, self.lo, self.hi1, self.lo1, self.fcr31, self.acc,
                     self.steps)
            try:
                self.r = [0] * 32
                self.r[28] = self.p.gp
                self.r[29] = eemu.STACK_TOP - 0x80000
                self.r[31] = eemu.RETURN_SENTINEL
                for i, a in enumerate(args[:8]):
                    self.set32(4 + i, a)
                pc, npc = addr, addr + 4
                while pc != eemu.RETURN_SENTINEL:
                    hook = self.hooks.get(pc)
                    if hook is not None:
                        self.set32(2, hook(self, *(self.r[4 + i] & 0xFFFFFFFF for i in range(4))))
                        pc = self.r[31] & 0xFFFFFFFF
                        npc = pc + 4
                        continue
                    target = self.exec(pc, self.load(pc, 4))
                    if target is eemu.ANNUL:
                        pc, npc = npc + 4, npc + 8
                    else:
                        pc, npc = npc, (target if target is not None else npc + 4)
                return self.r[2] & 0xFFFFFFFF
            finally:
                (self.r, self.f, self.hi, self.lo, self.hi1, self.lo1, self.fcr31, self.acc, self.steps) = saved

    return EvMachine


class GameEvents:
    """A volume's event code in eemu (PINEY_VOLUME's, or `elf`), with
    scratch objects for everything it dereferences; from Mutation on the
    save extension (test_save_init_rs.EXT_SIZE bytes) at EXT, where the
    $gp pointer ccSaveData's constructor fills points."""

    def __init__(self, elf=ELF, overlay=None):
        from image import Program
        self.elf = elf
        self.p = Program(elf, overlay)
        self.m = machine_class()(self.p)
        if overlay:
            volume.overlay_init(self.m, self.p)
        self.sym = lambda n: self.p.symbol_named(n).value
        self.volume = self.p.u32(self.sym("volumeNum"))
        m = self.m
        for name, va in (("saveData", SAVE), ("eventMng", EVMNG), ("game", GAME), ("worldman", WORLDMAN),
                         ("ccSys", SYS), ("g_entCtrl", ENT), ("ccMenu", MENU), ("dtMenu", DTMENU)):
            m.store(self.sym(name), 4, va)
        self.ext_ptr = test_save_init_rs.extension_pointer(elf)
        if self.ext_ptr is not None:
            m.store(self.ext_ptr, 4, EXT)
        self.heap = HEAP
        self.calls = []            # (frame, name, args) of hooked calls, for the desktop trace
        self.frame = 0
        self.world = None
        for name in ("__nw__FUi", "__builtin_new"):
            s = self.p.symbol_named(name)
            if s is not None:
                m.hooks[s.value] = self.alloc
        self.hook("SimGenerateCode__9WORLD_MANFiii", lambda mm, this, a, b, c: self.log("generate_area", s32(a), s32(b), s32(c)))
        self.hook("ccClearGtHack__Fv", lambda mm, *a: self.log("clear_gate_hack"))
        self.fresh = self.boot_save()
        self.fresh_ext = test_save_init_rs.boot_extension(elf)

    def hook(self, name, fn):
        self.m.hooks[self.sym(name)] = fn

    def alloc(self, m, n, *_):
        a = self.heap
        self.heap += (n + 15) & ~15
        m.mem[a:a + n] = bytes(n)
        return a

    # --- the save --------------------------------------------------------------------------
    def boot_save(self):
        """ccSaveData's constructor and Init(1), as ccThMother runs them,
        with ccSnd pointing at a constructed ccSound (test_save_init_rs)."""
        self.set_save(test_save_init_rs.boot_save(self.elf))
        return self.save()

    def set_save(self, img):
        self.m.mem[SAVE:SAVE + SAVE_SIZE] = img

    def save(self):
        return bytes(self.m.mem[SAVE:SAVE + SAVE_SIZE])

    def set_slot(self, img):
        """ccSaveData and, from Mutation on, the extension after it (a slot
        file's layout)."""
        self.set_save(img[:SAVE_SIZE])
        if self.ext_ptr is not None:
            self.m.mem[EXT:EXT + EXT_SIZE] = bytes(img[SAVE_SIZE:SAVE_SIZE + EXT_SIZE]).ljust(EXT_SIZE, b"\0")

    def slot(self):
        ext = bytes(self.m.mem[EXT:EXT + EXT_SIZE]) if self.ext_ptr is not None else b""
        return self.save() + ext

    def init_mng(self):
        self.m.mem[EVMNG:EVMNG + 0x800] = bytes(0x800)
        self.m.call(self.sym("Init__7ccEventFv"), (EVMNG,))

    def operate_cases(self, seed, count):
        """CheckOperate (0x001b32f0) on random registers: the inputs and
        what the game's code answers, one tuple per case."""
        rnd = random.Random(seed)
        m = self.m
        char, base = OPERATE_CHAR, OPERATE_CHAR + 0x100
        out = []
        for _ in range(count):
            self.init_mng()
            operate = 0 if rnd.random() < 0.3 else rnd.getrandbits(64) & rnd.getrandbits(64)
            oset = -1 if rnd.random() < 0.5 else rnd.randrange(64)
            targets = [(-1, -1) if rnd.random() < 0.6 else (rnd.choice((-1, rnd.randrange(32))), rnd.randrange(-1, 60))
                       for _ in range(16)]
            ct = rnd.random() >= 0.25
            types, code = rnd.getrandbits(32) & rnd.getrandbits(32), rnd.randrange(-1, 60)
            live = [t for t in targets if t != (-1, -1)]
            if ct and live and rnd.random() < 0.4:
                ty, code = rnd.choice(live)
                types |= 1 << (ty & 31)
            num = rnd.choice((-1, 9, 9, rnd.randrange(64)))
            flag = rnd.randrange(2)
            m.store(mng(0x770), 8, operate)
            m.store(mng(0x778), 2, oset & 0xFFFF)
            m.store(mng(0x780), 4, 0)
            for k, (ty, c) in enumerate(targets):
                m.store(mng(0x40) + 4 * k, 2, ty & 0xFFFF)
                m.store(mng(0x42) + 4 * k, 2, c & 0xFFFF)
            m.store(char, 4, base)
            m.store(base + 8, 4, types)
            m.store(base + 0xc, 2, code & 0xFFFF)
            m.store(self.sym("cmndTarget"), 4, char if ct else 0)
            res = m.call(self.sym("CheckOperate__7ccEventFii"), (EVMNG, num & M32, flag)) & M32
            after = s32(m.load(mng(0x778), 2) | (0xFFFF0000 if m.load(mng(0x778), 2) & 0x8000 else 0))
            tset = int(m.load(mng(0x780), 4) == char)
            ts = ",".join(f"{ty}:{c}" for ty, c in targets)
            out.append((f"{operate:x}", oset, ts, int(ct), f"{types:x}", code, num, flag, res, after, tset))
        return out

    def mng_digest(self):
        """FNV-1a 64 of the event manager's registers, as mng_digest in
        tests/vm.rs builds them: enablePhase, msgSelect, msgNum,
        entryNpcNum, registNpcNum; target, entry, entryMc, areaCode; each
        evPos's floor, block and number; evPoint; currentOpen; operate,
        operateSet, areaCodeSet. Japanese Vol. 1's entryMc rows are three
        shorts."""
        m = self.m
        raw = bytearray()
        for off in (0xc, 0x10, 0x14, 0x18, 0x1c):
            raw += m.mem[mng(off):mng(off) + 4]
        raw += m.mem[mng(0x40):mng(0x1c0)]
        for k in range(16):
            raw += m.mem[mng(0x1c0) + 32 * k:mng(0x1c0) + 32 * k + 8]
        raw += m.mem[mng(0x3c0):mng(0x440)]
        raw += m.mem[mng(0x750):mng(0x780)]
        return fnv(raw)

    # --- bookkeeping -----------------------------------------------------------------------
    def flag_set(self, n, img):
        """ccEventFlagSet(n) on `img`; the save after it."""
        self.set_slot(img)
        self.init_mng()
        self.m.call(self.sym("ccEventFlagSet__Fi"), (n,))
        return self.slot()

    def events(self):
        """(event, script va) for every script in eventTbl."""
        tbl = self.sym("eventTbl")
        out = []
        for g in range(10):
            base = self.p.u32(tbl + 4 * g)
            if not base:
                continue
            for i in range(50):
                va = self.p.u32(base + 8 * i)
                if va:
                    out.append((50 * g + i, va))
        return out


    # --- conditions --------------------------------------------------------------------------
    def set_world(self, w):
        m = self.m
        st = lambda a, n, v: m.store(a, n, v & ((1 << (8 * n)) - 1))
        m.mem[GAME:GAME + 0x88] = bytes(0x88)
        for off, v in ((0, w.status), (0x14, w.area), (0x18, w.area), (0x1c, w.server), (0x20, w.town),
                       (0x24, w.field), (0x28, w.dungeon), (0x2c, w.floor), (0x30, w.block)):
            st(GAME + off, 4, v)
        st(mng(0xc), 4, w.phase)
        st(mng(0x10), 4, w.msg_select)
        st(mng(0x14), 4, w.msg_num)
        st(mng(0x8), 4, w.boss_entry)
        st(mng(0x770), 8, w.operate)
        st(mng(0x778), 2, w.operate_set)
        for k in range(3):
            st(mng(0x77a) + 2 * k, 2, w.area_code_set[k])
        for k, (fl, bl, num) in enumerate(w.points):
            st(mng(0x3c0) + 8 * k, 2, fl)
            st(mng(0x3c2) + 8 * k, 2, bl)
            st(mng(0x3c4) + 8 * k, 4, num)
        for k, (fl, bl, num, x) in enumerate(w.positions):
            a = mng(0x1c0) + 32 * k
            st(a, 2, fl)
            st(a + 2, 2, bl)
            st(a + 4, 4, num)
            m.mem[a + 0x10:a + 0x20] = struct.pack("<4f", x, 0.0, 0.0, 1.0)
        if w.target is not None:
            types, code, _ = w.target
            st(mng(0x780), 4, TARGET)
            st(TARGET, 4, TARGET + 0x100)
            st(TARGET + 0x108, 4, types)
            st(TARGET + 0x10c, 2, code)
        else:
            st(mng(0x780), 4, 0)
        if w.boss_task is None:
            st(mng(0x7bc), 4, 0)
        else:
            st(mng(0x7bc), 4, BOSSTSCB)
            st(BOSSTSCB + 0x14, 4, w.boss_task)
        for k in range(3):
            st(PARTY_MANAGER + 0xc + 4 * k, 4, w.party[k])
        st(PARTY_MANAGER + 0x18, 4, w.party_num)
        for k in range(5):
            st(SPC_MANAGER + 0x2c * k, 4, w.spc[k])
        m.mem[ENT:ENT + 0x2000] = bytes(0x2000)

        def chain(nodes, base):
            head = 0
            for i in reversed(range(len(nodes))):
                node = ENT + base + 0x200 * i
                data = node + 0x100
                types, code = nodes[i][0], nodes[i][1]
                st(node, 4, data)
                st(data + 8, 4, types)
                st(data + 0xc, 2, code)
                if len(nodes[i]) > 2:
                    st(node + 0xe0, 1, nodes[i][2])
                st(node + 0x1c4, 4, head)
                head = node
            return head
        st(ENT + 0x10, 4, len(w.chars))
        st(ENT + 0x14, 4, chain(w.chars, 0x200))
        st(ENT + 0x1c, 4, w.mc_num)
        st(ENT + 0x28, 4, len(w.gimmicks))
        st(ENT + 0x2c, 4, chain(w.gimmicks, 0x1000))
        st(SYS + 0x2d0, 4, w.pad)
        st(WORLDMAN + 0x430, 4, STREAM)
        st(PLW_PTR, 4, TARGET + 0x800)
        self.world = w

    def hook_world(self):
        """The overlay and rendering calls the conditions make, answered
        from self.world."""
        m = self.m
        marker_tbl = self.sym("markerEvTbl")
        names = [self.p.u32(marker_tbl + 4 * k) for k in range(33)]

        def check_target(mm, ptr, *_):
            return self.world.target[2] if self.world.target is not None and ptr == TARGET else 0

        def get_enemy(mm, this, code, *_):
            mm.store(ENEMY + 4, 4, ENEMY + 0x100)
            mm.store(ENEMY + 0x162, 2, self.world.enemy_pp[code & 63])
            return ENEMY

        def trans(mm, out, inp, *_):
            mm.mem[out:out + 16] = mm.mem[inp:inp + 16]
            return 0

        def dist(mm, a, b, *_):
            mm.f[0] = mm.load(a, 4)
            return 0

        def chunk(mm, stream, name, *_):
            x = self.world.town_marker_x[names.index(name)] if name in names else 0.0
            mm.mem[CHUNK + 0x10:CHUNK + 0x20] = struct.pack("<4f", x, 0.0, 0.0, 1.0)
            return CHUNK

        gcmn = {0x519920: check_target, 0x526150: lambda mm, *a: self.world.menu & M32,
                0x42df70: lambda mm, *a: self.world.active, 0x59b940: trans}
        for va, fn in gcmn.items():
            m.hooks[inf_va(va)] = fn
        # CheckMemberID and the gcmn data it reads: run the real function? It
        # lives in gcmn; answer as it does (memberID[i] == pc & 0xffff).
        m.hooks[inf_va(0x59cfe0)] = lambda mm, this, pc, *_: next(
            (i for i in range(3) if s32(mm.load(this + 0xc + 4 * i, 4)) == (pc & 0xFFFF)), -1) & M32
        self.hook("GetEnemy__7ccEventFi", get_enemy)
        self.hook("ccGetDist__FPfPf", dist)
        self.hook("GetChunkAdrsF__8ccStreamFPCci", chunk)

    def open_results(self, n, va):
        """The header's CheckOpen at lv 2, then each block's after its
        settings, stepping over the body with Execute at lv 0."""
        m = self.m
        co, ex = self.sym("CheckOpen__7ccEventFRPsiii"), self.sym("Execute__7ccEventFRPsiii")
        sc, clr = self.sym("SetCurrentOpen__7ccEventFPs"), self.sym("ClearCurrentOpen__7ccEventFv")
        m.store(EOT, 4, va)
        out = [m.call(co, (EVMNG, EOT, n, M32, 2))]
        m.call(clr, (EVMNG,))
        for b in range(62):
            eot = m.load(EOT, 4)
            if m.load(eot, 2, True) == -1:
                break
            while m.load(eot, 2, True) == -2:
                eot = m.call(sc, (EVMNG, eot))
            m.store(EOT, 4, eot)
            out.append(m.call(co, (EVMNG, EOT, n, b, 2)))
            m.call(ex, (EVMNG, EOT, n, b, 0))
        return out

    def condition_instances(self):
        """(event, [shorts]) of every condition in every script, in event
        order, the header's then each block's, as tools/evscript.py parses
        them."""
        import evscript
        ev = evscript.Events(ELF)
        out = []
        for n in sorted(ev.events):
            sc = ev.script(ev.events[n][0])
            for c in sc.header + [c for b in sc.blocks for c in b.conds]:
                out.append((n, [c.code] + list(c.args)))
        return out

    def condition(self, n, shorts):
        """One condition list [code, args..., 0] through CheckOpen at lv 2
        for event n, as an open condition (no settings)."""
        m = self.m
        raw = struct.pack(f"<{len(shorts) + 1}h", *shorts, 0)
        code = EOT + 0x100
        m.mem[code:code + len(raw)] = raw
        m.store(EOT, 4, code)
        return m.call(self.sym("CheckOpen__7ccEventFRPsiii"), (EVMNG, EOT, n, M32, 2))

    # --- the event task ------------------------------------------------------------------------
    def hook_play(self):
        """The calls a played block makes outside the event code: logged
        with the frame they happen in, and finished at once (windows close
        on the first Check, name entry's Main says done)."""
        m = self.m
        log = self.log
        noop = lambda mm, *a: 0
        for name in ("__ct__16ccDrawPacketCtrlFv", "Init__7ccLayerFsP6ccView", "SetFrame__6ccViewFffffffff",
                     "ccInitMenuWindow__FP7ccLayer", "Disp__9ccMessageFv", "Trans__8ccSpriteFv", "__dt__9ccMessageFv",
                     "__dt__8ccSpriteFv", "__dt__7ccLayerFv", "ccEvVoiceStop__Fv", "Close__9ccMessageFv"):
            self.hook(name, noop)
        self.hook("__ct__9ccMessageFv", lambda mm, this, *a: this)
        self.hook("SetFrameRate__8ccSystemFi", lambda mm, this, rate, *a: log("frame_rate", s32(rate)))
        paths = {"DEMO": 0, "DESKTOP": 1, "TOPPAGE": 2, "GCMN": 3}

        def overlay(mm, flag, path, *_):
            name = bytes(mm.mem[path:path + 64]).split(b"\0")[0].decode("latin-1")
            which = next(v for k, v in paths.items() if name.upper().endswith("\\" + k + ".PRG"))
            return log("overlay", which)
        self.hook("ccLoadOverlay__FiPc", overlay)
        self.hook("ccEventStream__Fii", lambda mm, num, flag, *a: log("stream", s32(num)))
        self.hook("Change__9ccMessageFP9ccMsgDataPcii",
                  lambda mm, this, data, voice, ev, *a: log("message", s32(ev), s16(mm.r[8])))
        self.hook("ChangeInfo__9ccMessageFPcPcPcPcii",
                  lambda mm, *a: log("info", s32(mm.r[9]), s16(mm.r[10])))
        self.hook("Check__9ccMessageFi", lambda mm, *a: 1)
        ctor, main, dtor = self.name_entry_calls()
        m.hooks[ctor] = lambda mm, this, *a: (log("name_entry"), this)[1]
        m.hooks[main] = lambda mm, *a: 1
        m.hooks[dtor] = noop
        for jal in self.ending_calls():
            m.hooks[jal] = noop
        self.hook("ccSeOn__Fi", lambda mm, se, *a: log("se", volume.engine_se(s32(se))))
        self.hook("ccSndEvRequest__Fiiii", lambda mm, c, a0, a1, a2: log("sound", s32(c), s32(a0), s32(a1), s32(a2)))
        self.hook("MenuBan__7ccEventFv", lambda mm, *a: log("menu_ban", 1))
        self.hook("MenuClr__7ccEventFv", lambda mm, *a: log("menu_ban", 0))

        def change(mm, this, num, sf, *_):
            mm.store(EVMNG + 0xc, 4, M32)        # ccDisableThEvent, inside ChangeRequest
            return log("change_request", s32(num), s32(sf))
        self.hook("ChangeRequest__6ccGameFii", change)
        # ChangeScene's own ChangeRequest(6, 7): the task disabled, the
        # scene left to the runtime.
        self.hook("ChangeScene__6ccGameFiiiiii", lambda mm, *a: mm.store(EVMNG + 0xc, 4, M32) or 0)
        self.hook("CheckMenuType__8ccDtMenuFv", lambda mm, *a: M32)

    def name_entry_calls(self):
        """DESKTOP.PRG's NameEntry_Control constructor, Main and destructor
        as Execute's name_entry case (156, Japanese Vol. 1's 149) calls them:
        the jal targets after its `__nw__`, but ccBreathThread (INF
        0x001b2098, 0x001b20c8, 0x001b20ec; MUT 0x001c7460, 0x001c7490,
        0x001c74b4)."""
        import evscript
        import mips
        case = evscript.Switch(self.p, "Execute__7ccEventFRPsiii").cases[149 if volume.DISC == "infection-jp" else 156]
        skip = {self.sym("__nw__FUi"), self.sym("ccBreathThread__Fi")}
        out = []
        for va in range(case, case + 0x100, 4):
            ins = mips.decode(self.p.u32(va), va)
            if ins.word >> 26 == 3 and ins.target not in skip:
                out.append(ins.target)
        return tuple(out[:3])

    def ending_calls(self):
        """What Quarantine's `ending_kanji` (169, QUA main 0x001c52e8, QUAJ
        0x001e88a0) calls: the player's place copied, two files read, a file
        list, the field's staff roll, and the files freed."""
        import evscript
        import mips
        cases = evscript.Switch(self.p, "Execute__7ccEventFRPsiii").cases
        if len(cases) <= 169:
            return ()
        case = cases[169]
        calls = (mips.decode(self.p.u32(va), va) for va in range(case, case + 0xB8, 4))
        return {ins.target for ins in calls if ins.word >> 26 == 3}

    SUB_STUBS = (
        "__ct__16ccDrawPacketCtrlFv", "SetFrame__6ccViewFffffffff", "Init__7ccLayerFsP6ccView", "__dt__7ccLayerFv",
        "cosf", "sinf", "fptosi", "ccDeleteThread__FP6ccTscb", "ccSleepAllThread__Fv", "ccWakeAllThread__Fv",
        "__dt__8ccSpriteFv", "Trans__8ccSpriteFv", "EntryFlash__8ccScFadeFiiffff", "EntryFade__8ccScFadeFiiiffff",
        "ContinueFade__8ccScFadeFiii", "changeCamera__Fi", "cameraSoftReset__Fv", "ccFileExistCheck__Fi",
        "ChangeArea__6ccGameFii", "ccSetFileListTown__Fv", "ccSetFileListTownDel__Fv",
        "ccSetFileListField__Fv", "ccSetFileListFieldDel__Fv", "ccSetFileListDungeon__Fv",
        "ccSetFileListDungeonDel__Fv", "ccSndBgmCtrl__Fv", "Quit__9WORLD_MANFv", "fieldSel__Fv",
        "dungeonSel__Fv", "Open__9ccMessageFP9ccMsgDataPcii",
        "GetSpc__7ccEventFi", "GetNpc__7ccEventFi", "effRemoveTrap__FPfii", "ccGetDirc__FPfPf",
        "RAD2DEG__Ff", "DEG2RAD__Fs", "sceVu0AddVector", "sceVu0SubVector")

    def hook_sub(self):
        """For playing whole events: everything Execute calls outside the
        event manager and the save is answered at once (windows close on
        the first Check, menus are closed, ShowMap is done, a started task
        finishes after one frame); calls into gcmn return 0."""
        m = self.m
        for name in self.SUB_STUBS:
            self.hook(name, lambda mm, *a: 0)
        if not volume.EARLY:
            self.hook("ccGetDircPL__FPf", lambda mm, *a: 0)
        self.hook("ShowMap__9WORLD_MANFv", lambda mm, *a: 1)
        # The rooms are the runtime's, but RoomSelect and GoPrevRoom end in
        # ChangeScene, whose ChangeRequest(6, 7) disables the task.
        for name in ("RoomSelect__9WORLD_MANFii", "GoPrevRoom__9WORLD_MANFv"):
            self.hook(name, lambda mm, *a: mm.store(EVMNG + 0xc, 4, M32) or 0)
        self.last_task = None

        def start_thread(mm, *a):
            t = self.alloc(mm, 0x60)
            self.last_task = t
            return t
        self.hook("ccStartThread__FPFPv_vii", start_thread)

        def breath(mm, n, *a):
            self.frame += s32(n) if s32(n) > 0 else 0
            if self.last_task is not None:
                mm.store(self.last_task + 0x14, 4, 1)
            # The desktop menu takes any request at once.
            mm.store(DTMENU + 6, 2, M32)
            return 0
        self.hook("ccBreathThread__Fi", breath)
        for va in (0x42e1d0, 0x4307f0, 0x430e70, 0x4312d0, 0x4316a0, 0x519630, 0x519700, 0x5199e0, 0x526940,
                   0x527950, 0x56b020, 0x5723e0, 0x572700, 0x581500, 0x5832e0, 0x5833a0, 0x59b980,
                   0x59cd60, 0x59ce80, 0x59cf60, 0x59eba0, 0x59f850, 0x5a0880, 0x5a0890, 0x5c8800, 0x5c8820):
            m.hooks[inf_va(va)] = lambda mm, *a: 0
        skill = "ccItemSkill{}__FP6ccCharP6ccCharii".format("Request" if volume.DISC == "infection-jp" else "Compel")
        m.hooks[volume.program(self.elf).symbol_named(skill).value] = lambda mm, *a: 0
        m.store(self.sym("cmndTarget"), 4, ENEMY + 0x800)
        m.store(ENEMY + 0x808, 2, 1)

    def sub_run(self, n):
        """eventSub(n) to its end: the frames its Breaths add up to."""
        self.frame = 0
        self.last_task = None
        self.m.call(self.sym("eventSub__Fi"), (n,), limit=50_000_000)
        return self.frame

    def has_messages(self, n):
        """Whether both message tables have an array for event n. Infection
        has none for the volume 2-4 story (events 100-149, 200-249,
        300-349): a message there reads a record at address 12 * msg, and
        is not compared."""
        for t in ("evMsgTbl", "evMsgTblp"):
            grp = self.p.u32(self.sym(t) + 4 * (n // 50))
            if not grp or not self.p.u32(grp + 4 * (n % 50)):
                return False
        return True

    def play_blocks(self, n, va):
        """Every block of event n played in turn with Execute at lv 2 (its
        settings applied, its conditions stepped over at lv 0): the frames
        each took."""
        m = self.m
        co, ex = self.sym("CheckOpen__7ccEventFRPsiii"), self.sym("Execute__7ccEventFRPsiii")
        sc = self.sym("SetCurrentOpen__7ccEventFPs")
        m.store(EOT, 4, va)
        m.call(co, (EVMNG, EOT, n, M32, 0))
        out = []
        for b in range(62):
            eot = m.load(EOT, 4)
            if m.load(eot, 2, True) == -1:
                break
            while m.load(eot, 2, True) == -2:
                eot = m.call(sc, (EVMNG, eot))
            m.store(EOT, 4, eot)
            m.call(co, (EVMNG, EOT, n, b, 0))
            self.frame = 0
            self.last_task = None
            # Null pointers read and written at low addresses start from zero
            # (the missing volume 2-4 message records are read from there).
            m.mem[0:0x1000] = bytes(0x1000)
            m.call(ex, (EVMNG, EOT, n, b, 2), limit=50_000_000)
            out.append(self.frame)
        return out

    # --- the boot and the title ------------------------------------------------------------
    def boot(self):
        """ccThMother (INF main 0x00167c14, MUT 0x00167d94, OUT 0x0016701c,
        QUA 0x00166eac): the boot save, ccEvent::Init, then
        ccStartEvent(volumeNum, 0), which on a later volume brings the
        earlier volumes' main stories forward and marks event
        100 * (volumeNum - 1) done (MUT 0x001ca9d0)."""
        self.set_slot(self.fresh + self.fresh_ext)
        self.init_mng()
        self.m.call(self.sym("ccStartEvent__Fii"), (self.volume, 0), limit=200_000_000)

    def demo(self, calls):
        """`calls` [(function, args)] with DEMO.PRG in (charTbl) on this
        machine's save and extension, in a machine of their own where the
        save is at DEMO_SAVE: character 0's name pointer, which NewGame and
        LoadGame write, is the address the port gives the save
        (piney_demo::newgame::SAVE_VA). What they do outside the save
        (display offset, sound settings, camera type) is answered with
        nothing."""
        from image import Program
        if not hasattr(self, "_demo"):
            p = Program(self.elf, "demo")
            dm = machine_class()(p)
            for name, va in (("saveData", DEMO_SAVE), ("game", GAME), ("ccSys", SYS)):
                dm.store(p.symbol_named(name).value, 4, va)
            if self.ext_ptr is not None:
                dm.store(self.ext_ptr, 4, EXT)
            for name in ("SetDisplayOffset__8ccSystemFii", "SetSoundEnv__10ccSaveDataFv", "setCameraCtrlType__Fi"):
                dm.hooks[p.symbol_named(name).value] = lambda mm, *a: 0
            self._demo = (p, dm)
        p, dm = self._demo
        dm.mem[DEMO_SAVE:DEMO_SAVE + SAVE_SIZE] = self.m.mem[SAVE:SAVE + SAVE_SIZE]
        dm.mem[EXT:EXT + EXT_SIZE] = self.m.mem[EXT:EXT + EXT_SIZE]
        for name, args in calls:
            dm.call(p.symbol_named(name).value, args)
        self.m.mem[SAVE:SAVE + SAVE_SIZE] = dm.mem[DEMO_SAVE:DEMO_SAVE + SAVE_SIZE]
        self.m.mem[EXT:EXT + EXT_SIZE] = dm.mem[EXT:EXT + EXT_SIZE]

    def title_new_game(self):
        """ccSetupDemo's NewGame(1), then New Game's NewGame(0) (ccThDemo's
        return 2, INF demo 0x00400900)."""
        self.demo([("NewGame__10ccSaveDataFi", (DEMO_SAVE, 1)), ("NewGame__10ccSaveDataFi", (DEMO_SAVE, 0))])

    def title_convert(self, card):
        """ccSetupDemo's NewGame(1); CONVERT's LoadInfoPrevReq and
        LoadDataPrevReq(0) by this volume's ccSaveSys code (tools/save.py)
        on `card`, the previous volume's slot 1; then ccThDemo's return 4,
        ccStartEventConvert and ConvGame (MUT demo 0x00413b38, 0x00413b44).
        The load's result, which must be "Load complete."."""
        import save
        self.demo([("NewGame__10ccSaveDataFi", (DEMO_SAVE, 1))])
        g = save.Game(self.elf, card)
        g.m.mem[save.SAVE:save.SAVE + SAVE_SIZE] = self.save()
        if g.ext:
            g.m.mem[save.EXT:save.EXT + EXT_SIZE] = self.m.mem[EXT:EXT + EXT_SIZE]
        g.request("LoadInfoPrevReq__9ccSaveSysFi", 0)
        result = g.request("LoadDataPrevReq__9ccSaveSysFi", 0)
        self.loaded = g.save_bytes()
        self.set_slot(self.loaded)
        self.demo([("ccStartEventConvert__Fv", ()), ("ConvGame__10ccSaveDataFv", (DEMO_SAVE,))])
        return result

    def desktop_run(self, extra=90, actions=()):
        """A game reaching the desktop from the save and event manager as
        the boot and the title left them (boot, title_*): ccSetupDesktop's
        ccStartThEvent and ccEnableThEvent(0), (2), (4), each requested once
        the task has settled the one before, with ccThEvent running until
        `extra` frames into play. `actions` are (play frame, what, value)
        done after that frame of play, as the desktop would: ("operate", n)
        calls ccEvent::CheckOperate(n, 0), ("read", mail) sets
        mailList[mail] = 4, ("news", n) webnewsList[n] = 3. Returns
        [(stage, frame, slot)], the phase after every frame, and the
        calls."""
        m = self.m
        m.mem[GAME:GAME + 0x88] = bytes(0x88)
        m.store(GAME, 4, 2)
        m.mem[DTMENU:DTMENU + 0x40] = bytes(0x40)
        m.store(DTMENU + 6, 2, M32)
        m.mem[TSCB:TSCB + 0x60] = bytes(0x60)
        self.calls, self.frame = [], 0
        m.call(self.sym("ccStartThEvent__Fv"), ())
        m.store(EVMNG + 0xc, 4, 0)
        snaps, phases = [], []
        state = {"stage": 0, "left": extra}

        class EndRun(Exception):
            pass

        def end_of_frame():
            self.frame += 1
            phase = s32(m.load(EVMNG + 0xc, 4))
            phases.append(phase)
            if state["stage"] == 0 and phase == 1:
                snaps.append((0, self.frame, self.slot()))
                m.store(EVMNG + 0xc, 4, 2)
                state["stage"] = 1
            elif state["stage"] == 1 and phase == 3:
                snaps.append((2, self.frame, self.slot()))
                m.store(EVMNG + 0xc, 4, 4)
                state["stage"] = 2
            elif state["stage"] == 2 and phase == 5:
                state["left"] -= 1
                done = extra - state["left"]
                for at, what, v in actions:
                    if at != done:
                        continue
                    if what == "operate":
                        go = m.call_nested(self.sym("CheckOperate__7ccEventFii"), (EVMNG, v, 0))
                        self.calls.append((self.frame, "check_operate", (v, go)))
                    elif what == "read":
                        m.mem[SAVE + MAIL + v] = 4
                    elif what == "news":
                        m.mem[SAVE + NEWS + v] = 3
                if state["left"] == 0:
                    snaps.append((4, self.frame, self.slot()))
                    raise EndRun

        def breath(n):
            for _ in range(n):
                end_of_frame()
            return 0
        self.hook("Breath__6ccTscbFi", lambda mm, tscb, n, *a: breath(n))
        self.hook("ccBreathThread__Fi", lambda mm, n, *a: breath(n))
        try:
            m.call(self.sym("ccThEvent__FP6ccTscb"), (TSCB,), limit=200_000_000)
        except EndRun:
            pass
        return snaps, phases, list(self.calls)

    def log(self, name, *args):
        self.calls.append((self.frame + 1, name, tuple(args)))
        return 0

    # --- story areas -----------------------------------------------------------------------
    def story_areas(self):
        """Every eventAreaInfo record as the gate instructions see it:
        (code, server, [word id or None] * 3, [(item, count)] * 4), from the
        game's GetEventAreaInfo and GetWordParamFromEvCode."""
        m = self.m
        info_fn = self.sym("GetEventAreaInfo__9WORLD_MANFi")
        word_fn = self.sym("GetWordParamFromEvCode__9WORLD_MANFii")
        base = self.sym("eventAreaInfo")
        out = []
        for i in range(126):
            code = s32(self.p.u32(base + 0x54 * i))
            info = m.call(info_fn, (WORLDMAN, code & M32))
            server = s32(m.load(info + 0x10, 4))
            words = []
            for k in range(3):
                w = m.call(word_fn, (WORLDMAN, code & M32, k))
                words.append(s32(m.load(w + 4, 4)) if w else None)
            items = [(s32(m.load(info + 0x34 + 8 * j, 4)), s32(m.load(info + 0x38 + 8 * j, 4))) for j in range(4)]
            out.append((code, server, words, items))
        return out


# The one save that cleared a volume we have: the user's PCSX2 export of
# Infection (worklog 338; not in the repository), slot 1, level 34,
# clearFlag 1, events 0-31 and 50-62 done. Its file is 0x8d84 bytes and the
# index sums all of them, so Infection's own load and Mutation's
# LoadDataPrevReq refuse it as it is (0x203f, the sum); its first 0x8530
# bytes are the ccSaveData, which Infection's own code then writes again.
CLEARED_INFECTION = os.path.join(ROOT, "work", "savecards", "BASLUS-20267DOTHACK", "dhdata01")


def written_card(elf, slot, load_game=False):
    """A card on which volume `elf`'s own code (tools/save.py) made its
    directory and saved `slot` (ccSaveData, then the extension) to slot 1:
    InitInfo, MakeDir, SaveDataReq(0). With `load_game` the record is
    first put in place as the title's Load does, LoadGame (INF main
    0x00175110) pointing its names at the save again."""
    import save
    g = save.Game(elf)
    for name in ("SetDisplayOffset__8ccSystemFii", "SetSoundEnv__10ccSaveDataFv", "setCameraCtrlType__Fi"):
        g.m.hooks[g.sym(name)] = lambda mm, *a: 0
    g.m.mem[save.SAVE:save.SAVE + SAVE_SIZE] = slot[:SAVE_SIZE]
    if g.ext:
        g.m.mem[save.EXT:save.EXT + EXT_SIZE] = slot[SAVE_SIZE:SAVE_SIZE + EXT_SIZE]
    if load_game:
        g.call("LoadGame__10ccSaveDataFv", save.SAVE)
    g.call("InitInfo__9ccSaveSysFv", save.SYS)
    g.call("MakeDir__7ccMcardFii", save.MC, 0, 0)
    result = g.request("SaveDataReq__9ccSaveSysFi", 0)
    return save.Card(g.card.files), result


def cleared_card(elf):
    """The card CONVERT reads on volume `elf`: the previous volume's
    directory, slot 1 a save that cleared it, written by that volume's own
    code. For Mutation it is the user's cleared Infection save. No cleared
    Mutation or Outbreak save exists, so each earlier disc carries it on:
    its boot and CONVERT of the card before, then its story brought forward
    as the next disc's boot does, ccStartEvent(volumeNum + 1, 0) (MUT
    0x001ca9d0: the main story replayed, clearFlag up to volumeNum).
    Japan's discs do the same from a new game on Vol. 1, each in a process of
    its own, since this module's layouts are PINEY_VOLUME's."""
    if volume.JAPAN:
        prev = JAPANESE[JAPANESE.index(volume.DISC) - 1]
        card = subprocess.run([sys.executable, __file__, "cleared"], env=dict(os.environ, PINEY_VOLUME=prev),
                              check=True, capture_output=True).stdout
        import save
        return save.Card(pickle.loads(card)), 0
    elfs = [volume.paths(n)[0] for n in volume.EXECUTABLES]
    prev = elfs[elfs.index(elf) - 1]
    if prev == volume.INF_ELF:
        with open(CLEARED_INFECTION, "rb") as f:
            record = f.read()[:SAVE_SIZE]
        return written_card(prev, record, load_game=True)
    g = GameEvents(prev, overlay="gcmn")
    g.hook_play()
    g.boot()
    card, _ = cleared_card(prev)
    g.title_convert(card)
    g.m.call(g.sym("ccStartEvent__Fii"), (g.volume + 1, 0), limit=200_000_000)
    return written_card(prev, g.slot())


JAPANESE = ("infection-jp", "mutation-jp", "outbreak-jp", "quarantine-jp")


def write_cleared(out):
    """This Japanese disc's cleared save on a card (cleared_card)."""
    g = GameEvents(overlay="gcmn")
    g.hook_play()
    g.boot()
    if volume.FIRST:
        g.title_new_game()
    else:
        g.title_convert(cleared_card(ELF)[0])
    g.m.call(g.sym("ccStartEvent__Fii"), (g.volume + 1, 0), limit=200_000_000)
    out.write(pickle.dumps(written_card(ELF, g.slot())[0].files))


def opening_run(kind, elf=ELF):
    """A game reaching the desktop and played into (OPENINGS) as the
    player starts it: `kind` "new" is New Game (the boot, NewGame(1),
    NewGame(0)); "convert" is CONVERT (the boot, NewGame(1), the previous
    volume's cleared save from cleared_card, ccStartEventConvert,
    ConvGame). GCMN.PRG is in, as the opening's overlay 3 leaves it
    (grunty_mail calls its ccPgAdultCheck). -> (game, the slot at the
    desktop's start, the desktop's snapshots, phases and calls)."""
    g = GameEvents(elf, overlay="gcmn")
    g.hook_play()
    g.boot()
    if kind == "new":
        g.title_new_game()
    else:
        card, _ = cleared_card(elf)
        g.title_convert(card)
    start = g.slot()
    o = OPENINGS[volume.DISC]
    snaps, phases, calls = g.desktop_run(extra=o.extra, actions=o.actions)
    return g, start, snaps, phases, calls


def mail_order(img):
    return [x for x in struct.unpack_from("<512h", img, MAIL_ORDER) if x != -1]


def write_opening(out, kind):
    """One opening_run as numbers, for crates/piney-game's desktop.rs
    (openings_match_the_game). `start HASH`: FNV-1a 64 of the slot at the
    desktop's start (ccSaveData, then the extension), which holds charTbl's
    rows and names, so only its hash is kept (NewGameLaterVolumes and
    ConvGameLaterVolumes compare those bytes); CONVERT's `loaded HEX` is the
    slot as LoadDataPrevReq left it. Then the phase after each frame,
    every hooked call and check_operate with its frame, and `save STAGE
    FRAME RUNS` over the start: what the events wrote."""
    g, start, snaps, phases, calls = opening_run(kind)
    o = OPENINGS[volume.DISC]
    w = out.write
    w(f"# {kind} game on volume {g.volume}: tools/test_event_vm.py openings\n")
    w("actions " + " ".join(f"{at}:{what}:{v}" for at, what, v in o.actions) + "\n")
    w(f"extra {o.extra}\n")
    if kind == "convert":
        w(f"loaded {g.loaded.hex()}\n")
    w(f"start {fnv(start):016x}\n")
    w("phases " + " ".join(map(str, phases)) + "\n")
    for frame, name, args in calls:
        w(f"call {frame} {name} {' '.join(map(str, args))}".rstrip() + "\n")
    for stage, frame, img in snaps:
        w(f"save {stage} {frame} {runs_text(diff_runs(start, img))}\n")


def diff_runs(a, b, gap=8):
    """[(offset, bytes of b)] covering every byte where b differs from a;
    runs closer than `gap` bytes are merged (the bytes between are equal in
    both, so applying the runs to a still gives b)."""
    out = []
    i, n = 0, len(a)
    while i < n:
        if a[i] != b[i]:
            j = i + 1
            last = i
            while j < n and j - last <= gap:
                if a[j] != b[j]:
                    last = j
                j += 1
            out.append((i, b[i:last + 1]))
            i = last + 1
        else:
            i += 1
    return out


def fnv(data):
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & M64
    return h


def run_text(off, bs):
    """OFFSET:HEX, or OFFSET:HEX*COUNT when the bytes are a short unit repeated."""
    for unit in range(1, 9):
        if len(bs) >= 3 * unit and len(bs) % unit == 0 and bs == bs[:unit] * (len(bs) // unit):
            return f"{off:x}:{bs[:unit].hex()}*{len(bs) // unit}"
    return f"{off:x}:{bs.hex()}"


def runs_text(runs):
    return " ".join(run_text(off, bs) for off, bs in runs)


# After the Nth frame of play: the player tries the address book (3) and the
# event answers; opens the mailer (1), which it allows; reads mails 4 and 5.
DESKTOP_ACTIONS = ((3, "operate", 3), (40, "operate", 1), (45, "read", 4), (46, "read", 5), (60, "operate", 3))
FLAGSET_SEEDS = (1, 2, 3)


class Opening:
    """A disc's opening on the desktop, read from its script (tools/
    evscript.py dis ELF EVENT): the event the boot opens (its header is
    `event_done 100 * (volumeNum - 1)`), what the player does after the
    Nth frame of play (as DESKTOP_ACTIONS), the frames played, and what the
    game's code gives: the mails its pass delivers (state 1, in order),
    CheckOperate's answers, the event's block bits and whether it closed,
    and eventStatus entries."""

    def __init__(self, event, actions, extra, mails, operate, blocks, closed, status=()):
        self.event, self.actions, self.extra = event, actions, extra
        self.mails, self.operate, self.blocks, self.closed, self.status = mails, operate, blocks, closed, status


OPENINGS = {
    # INFJ eventTblM101, event 1: Infection's without mail 320.
    "infection-jp": Opening(1, DESKTOP_ACTIONS, 90, (4, 5), ((3, 0), (1, 1), (3, 1)), 0x5, True),
    # MUTJ eventTblM201 (0x003270d0), event 101: Mutation's, with mail 320
    # (+0x70) and the board's news of the version for mail 374 and no
    # grunty_mail.
    "mutation-jp": Opening(101, ((3, "operate", 3), (40, "operate", 1), (45, "read", 320), (46, "read", 25),
                                 (60, "operate", 0)), 90, (320, 25), ((3, 1), (1, 1), (0, 1)), 0x1, False),
    # INF eventTblM101 (0x00317ec0), event 1: block 0 at phase 0 mails 4, 5
    # and 320 (+0x42..+0x4a) and add_operate 1 except 1 (+0x36); block 1
    # (+0xae, repeatable) answers a held operation; block 2 (+0xc6) once
    # mails 4 and 5 are read releases them and closes the event.
    "infection": Opening(1, DESKTOP_ACTIONS, 90, (4, 5, 320), ((3, 0), (1, 1), (3, 1)), 0x5, True),
    # MUT eventTblM201 (0x003360a0), event 101: block 0 has no setting and
    # plays in the setup's pass: name entry (+0x50), streams 23 and 24,
    # mail 374 (+0x70), grunty_mail (+0x80: mail 324 once a town's three
    # pens hold grown Grunty), mail 25 (+0x82). Nothing is held; blocks
    # 2-11 answer members saved and replies; the event goes on in the field.
    "mutation": Opening(101, ((3, "operate", 3), (40, "operate", 1), (45, "read", 374), (46, "read", 25), (60, "operate", 0)),
               90, (374, 25), ((3, 1), (1, 1), (0, 1)), 0x1, False),
    # OUT eventTblM301 (0x003340b0), event 201: block 0 at phase 0 mails 48
    # (+0x42) and 323 (+0x50); block 1 (+0x66, repeatable, eventStatus[0]
    # 0) holds operation 0; block 3 (+0xa0) answers it; block 2 (+0x80)
    # once news 19 is read releases it and sets eventStatus[0] to 1.
    "outbreak": Opening(201, ((3, "operate", 0), (40, "operate", 1), (45, "news", 19), (130, "operate", 0)),
               150, (48, 323), ((0, 0), (1, 1), (0, 1)), 0x5, False, ((0, 1),)),
    # OUTJ eventTblM301 (0x00344f00), event 201: Outbreak's, with two more
    # board posts and grunty_mail.
    "outbreak-jp": Opening(201, ((3, "operate", 0), (40, "operate", 1), (45, "news", 19), (130, "operate", 0)),
                           150, (48, 323), ((0, 0), (1, 1), (0, 1)), 0x5, False, ((0, 1),)),
    # QUA eventTblM401 (0x002306d0), event 301: block 1 at phase 0 mails 74
    # (+0x4c), 75 (+0x50), 372 (+0x54) and add_operate 1 except 1 (+0x148);
    # block 2 (+0x156) answers a held operation; block 3 (+0x16e) on mail
    # 74 read sets eventStatus[51]; block 4 (+0x18e) on 74 and 75 read
    # releases the operations (lastTown 3, town_move 4).
    "quarantine": Opening(301, ((3, "operate", 3), (40, "operate", 1), (45, "read", 74), (46, "read", 75), (130, "operate", 3)),
               150, (74, 75, 372), ((3, 0), (1, 1), (3, 1)), 0x1b, False, ((51, 1),)),
}
# QUAJ eventTblM401 (0x003633e0), event 301: America's, word for word.
OPENINGS["quarantine-jp"] = OPENINGS["quarantine"]
OPEN_SEEDS = tuple(range(100, 108))
SUB_SEEDS = (100, 101, 102)
PLAY_SEEDS = (200, 201, 202)


def write_fixture(out):
    # grunty_mail calls gcmn's ccPgAdultCheck.
    g = GameEvents(overlay="gcmn") if volume.AFTER_INF else GameEvents()
    boot = g.fresh + g.fresh_ext
    w = out.write
    w("# tools/test_event_vm.py fixture: the game's own event code in tools/eemu.py.\n")
    w("# Numbers only: offsets and bytes (hex), seeds, event numbers, frames.\n")
    w("# init OFFSET:BYTES...       the boot's save (constructor, Init(1)), its non-zero runs (BYTES*N: N times),\n")
    w("#                            but for timeIdolRankStr (+0x6775, 200 bytes: text, which the Rust side reads\n")
    w("#                            from the disc)\n")
    w("# area CODE SERVER W0 W1 W2 ITEM COUNT x4   eventAreaInfo as the gate code reads it (- no word)\n")
    w("# flagset 0 EVENT OFFSET:BYTES...  ccEventFlagSet(EVENT) on the boot save: every byte it changed\n")
    w("# flaghash SEED EVENT HASH MNG  the same on randomise_save(SEED): FNV-1a 64 of the save after,\n")
    w("#                            and of the event manager's registers (mng_digest)\n")
    textless = bytearray(boot)
    textless[IDOL_TEXT[0]:IDOL_TEXT[1]] = bytes(IDOL_TEXT[1] - IDOL_TEXT[0])
    runs = diff_runs(bytes(len(textless)), bytes(textless))
    for k in range(0, len(runs), 8):
        w("init " + runs_text(runs[k:k + 8]) + "\n")
    for code, server, words, items in g.story_areas():
        ws = " ".join("-" if v is None else str(v) for v in words)
        its = " ".join(f"{a} {b}" for a, b in items)
        w(f"area {code} {server} {ws} {its}\n")
    w("# open SEED EVENT HEX        CheckOpen at lv 2 for the header (bit 0) and each block (bit b + 1),\n")
    w("#                            on randomise_save(SEED) in World(SEED)\n")
    w("# cond SEED COUNT HEX        every condition of every script alone (event order, header then\n")
    w("#                            blocks), bit i the i-th, same save and world\n")
    events = g.events()
    for seed in (0,) + FLAGSET_SEEDS:
        base = bytearray(boot)
        if seed:
            randomise_save(base, seed)
        base = bytes(base)
        for n, _ in events:
            after = g.flag_set(n, base)
            if seed:
                w(f"flaghash {seed} {n} {fnv(after):016x} {g.mng_digest():016x}\n")
            else:
                w(f"flagset {seed} {n} {runs_text(diff_runs(base, after))}".rstrip() + "\n")
    w("# startth SEED HASH          ccStartThEvent on randomise_save(SEED): FNV-1a 64 of the save after\n")
    w("# startev VOL FLAG HASH      ccStartEvent(VOL, FLAG) on the boot save: FNV-1a 64 of the save after\n")
    for seed in FLAGSET_SEEDS:
        base = bytearray(boot)
        randomise_save(base, seed)
        g.set_slot(bytes(base))
        g.init_mng()
        g.m.call(g.sym("ccStartThEvent__Fv"), ())
        w(f"startth {seed} {fnv(g.slot()):016x}\n")
    for vol in (1, 2, 3, 4):
        for flag in (0, 1):
            g.set_slot(boot)
            g.init_mng()
            g.m.call(g.sym("ccStartEvent__Fii"), (vol, flag))
            w(f"startev {vol} {flag} {fnv(g.slot()):016x}\n")
    stories = g.story_areas()
    g.hook_world()
    for seed in OPEN_SEEDS:
        base = bytearray(boot)
        randomise_save(base, seed)
        world = World(seed, stories)
        for n, va in events:
            g.set_slot(bytes(base))
            g.init_mng()
            g.set_world(world)
            bits = g.open_results(n, va)
            v = sum(1 << i for i, x in enumerate(bits) if x)
            w(f"open {seed} {n} {v:x}\n")
    w("# desktop phases P...        a new game reaching the desktop (desktop_run): the phase after each frame\n")
    w("# desktop call FRAME NAME ARGS...   each call a played block made outside the event code, and\n")
    w("#                            the desktop's check_operate OPERATION RESULT (DESKTOP_ACTIONS)\n")
    w("# desktop save STAGE FRAME OFFSET:BYTES...  the save when phase STAGE settled (4: at the end),\n")
    w("#                            as runs over the boot save\n")
    g.hook_play()
    g.boot()
    snaps, phases, calls = g.desktop_run(actions=DESKTOP_ACTIONS)
    w("desktop phases " + " ".join(map(str, phases)) + "\n")
    for frame, name, args in calls:
        w(f"desktop call {frame} {name} {' '.join(map(str, args))}".rstrip() + "\n")
    for stage, frame, img in snaps:
        w(f"desktop save {stage} {frame} {runs_text(diff_runs(boot, img))}\n")
    w("# sub SEED EVENT FRAMES OFFSET:BYTES...  eventSub(EVENT) played to its end (hook_sub) on\n")
    w("#                            randomise_save(SEED) in World(SEED) with menus closed and input held:\n")
    w("#                            the frames it took and every byte of the save it changed\n")
    g.hook_sub()
    sub_blocks = 0
    for seed in SUB_SEEDS:
        base = bytearray(boot)
        randomise_save(base, seed)
        base = bytes(base)
        world = World(seed, stories)
        world.menu = -1
        world.pad = M32
        for n, va in events:
            g.set_slot(base)
            g.init_mng()
            g.set_world(world)
            m = g.m
            m.store(SYS + 0x2cc, 4, M32)
            m.store(SYS + 0x2b1, 1, 0xff)
            frames = g.sub_run(n)
            after = g.slot()
            ran = struct.unpack_from("<Q", after, EVENT_FLAG + 8 * n)[0] & ~struct.unpack_from("<Q", base, EVENT_FLAG + 8 * n)[0]
            sub_blocks += bin(ran & ((1 << 62) - 1)).count("1")
            w(f"sub {seed} {n} {frames} {runs_text(diff_runs(base, after))}".rstrip() + "\n")
    print(f"sub: {sub_blocks} blocks marked as run", file=sys.stderr)
    w("# play SEED EVENT F,F,... HASH MNG  every block played in turn at lv 2 (play_blocks), same setup\n")
    w("#                            as sub: the frames each block took, the save's and mng_digest's hash\n")
    for seed in PLAY_SEEDS:
        base = bytearray(boot)
        randomise_save(base, seed)
        base = bytes(base)
        world = World(seed, stories)
        world.menu = -1
        world.pad = M32
        for n, va in events:
            if not g.has_messages(n):
                continue
            g.set_slot(base)
            g.init_mng()
            g.set_world(world)
            g.m.store(SYS + 0x2cc, 4, M32)
            g.m.store(SYS + 0x2b1, 1, 0xff)
            frames = g.play_blocks(n, va)
            w(f"play {seed} {n} {','.join(map(str, frames)) or '-'} {fnv(g.slot()):016x} {g.mng_digest():016x}\n")
    conds = g.condition_instances()
    for seed in OPEN_SEEDS:
        base = bytearray(boot)
        randomise_save(base, seed)
        g.set_slot(bytes(base))
        g.init_mng()
        g.set_world(World(seed, stories))
        v = sum(1 << i for i, (n, sh) in enumerate(conds) if g.condition(n, sh))
        w(f"cond {seed} {len(conds)} {v:x}\n")
    w("# operate OPERATE SET T:C,...x16 CT TYPES CODE NUM FLAG RESULT SET' TARGET'  CheckOperate(NUM, FLAG)\n")
    w("#                            on eventMng's operate (hex), operateSet and target[16], with cmndTarget\n")
    w("#                            a character (CT 1: base type flags TYPES, code CODE) or NULL; its result,\n")
    w("#                            operateSet after and whether operateTarget was set\n")
    for case in g.operate_cases(OPERATE_SEED, OPERATE_CASES):
        w("operate " + " ".join(map(str, case)) + "\n")
    return 0


class EventVmTest(unittest.TestCase):
    """The harness itself: the game's code runs and says what is expected.
    The comparison with the port is crates/piney-event/tests/vm.rs, and
    for the openings crates/piney-game's desktop::openings."""

    @classmethod
    def setUpClass(cls):
        if not os.path.exists(ELF):
            raise unittest.SkipTest("no extracted Infection disc")
        cls.g = GameEvents()

    def test_boot_save_is_initialised(self):
        img = self.g.fresh
        self.assertEqual(struct.unpack_from("<hbb", img, ITEMS), (-1, -1, 0))
        self.assertEqual(struct.unpack_from("<h", img, MAIL_ORDER)[0], -1)
        self.assertEqual(struct.unpack_from("<h", img, SKILLS)[0], -1)

    def test_flag_set_event_1(self):
        """The opening, replayed: mails 4 and 5 read, its blocks marked."""
        out = self.g.flag_set(1, self.g.fresh)
        self.assertEqual(out[MAIL + 4], 4)
        self.assertEqual(out[MAIL + 5], 4)
        flags = struct.unpack_from("<Q", out, EVENT_FLAG + 8)[0]
        self.assertTrue(flags & (1 << 63))
        # Block 1 is repeatable, so only blocks 0 and 2 mark themselves.
        self.assertEqual(flags & 7, 5)

    def test_boot_opens_the_volume_s_story(self):
        """ccThMother's ccStartEvent(volumeNum, 0): the earlier volumes
        counted cleared (clearFlag volumeNum - 1) and event
        100 * (volumeNum - 1) done, which the opening's header waits for;
        the opening itself not yet run."""
        g = self.g
        g.boot()
        img = g.save()
        o = OPENINGS[volume.DISC]
        self.assertEqual(img[CLEAR_FLAG], g.volume - 1)
        done = [n for n in range(450) if struct.unpack_from("<Q", img, EVENT_FLAG + 8 * n)[0] >> 62 & 1]
        self.assertIn(o.event - 1, done)
        self.assertEqual(struct.unpack_from("<Q", img, EVENT_FLAG + 8 * o.event)[0], 0)

    def check_opening(self, kind):
        g, start, snaps, phases, calls = opening_run(kind)
        o = OPENINGS[volume.DISC]
        first = snaps[0][2]
        new = mail_order(first)[len(mail_order(start)):]
        if kind == "new":
            self.assertEqual(tuple(new), o.mails)
        else:
            # A carried save opens side events too (ccThEvent's eventSub
            # runs them before the volume's main story), and the opening
            # answers what the save holds: its own mails, in order, among.
            it = iter(new)
            self.assertTrue(all(m in it for m in o.mails), new)
        self.assertEqual([first[MAIL + k] for k in new], [1] * len(new))
        self.assertEqual(phases[snaps[0][1] - 1], 1)
        ops = [args for _, name, args in calls if name == "check_operate"]
        self.assertEqual(ops, list(o.operate))
        last = snaps[-1][2]
        flags = struct.unpack_from("<Q", last, EVENT_FLAG + 8 * o.event)[0]
        self.assertEqual(bool(flags >> 63 & 1), o.closed)
        blocks = flags & ((1 << 62) - 1)
        self.assertEqual(blocks if kind == "new" else blocks & o.blocks, o.blocks)
        for k, v in o.status:
            self.assertEqual(last[EVENT_STATUS + k], v, f"eventStatus[{k}]")
        return new, flags

    def test_new_game_desktop(self):
        """New Game on this disc: the boot, the title's NewGame(1) and
        NewGame(0), then the desktop, where the disc's own opening (OPENINGS)
        plays in the setup's pass and answers the player."""
        self.check_opening("new")

    @unittest.skipUnless(volume.JAPAN or os.path.exists(CLEARED_INFECTION), "no cleared Infection save (work/savecards)")
    def test_convert_desktop(self):
        """CONVERT on a later disc: the previous volume's cleared save
        (cleared_card) loaded and converted, then the same opening. On
        Mutation the save is the user's own: its Grunty pens give mail 324
        by grunty_mail and its saved Natsume mail 30 by event 101's block 10
        (+0x17c: member_saved 11, mail_member 30)."""
        if self.g.volume == 1:
            self.skipTest("Infection has no CONVERT (its title never asks for proccess 4, 7 and 9)")
        new, flags = self.check_opening("convert")
        if volume.DISC == "mutation":
            self.assertEqual(new, [374, 324, 25, 30])
            self.assertEqual(flags, 1 << 10 | 1)


OPENING_FIXTURE = os.path.join(ROOT, "crates", "piney-game", "tests", "opening_fixture{}.txt")
CONVERT_FIXTURE = os.path.join(ROOT, "work", "analysis", "openings", "convert_{}.txt")
SUFFIX = {"infection": "", "infection-jp": "_jp", "mutation": "_mut", "outbreak": "_out", "quarantine": "_qua",
          "mutation-jp": "_mut_jp", "outbreak-jp": "_out_jp", "quarantine-jp": "_qua_jp"}

if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "cleared":
        sys.exit(write_cleared(sys.stdout.buffer))
    if len(sys.argv) > 1 and sys.argv[1] == "fixture":
        with open(FIXTURE.format(FIXTURE_DISCS[volume.DISC]), "w") as f:
            sys.exit(write_fixture(f))
    if len(sys.argv) > 1 and sys.argv[1] == "openings":
        with open(OPENING_FIXTURE.format(SUFFIX[volume.DISC]), "w") as f:
            write_opening(f, "new")
        if volume.NAME != "infection" and (volume.JAPAN or os.path.exists(CLEARED_INFECTION)):
            os.makedirs(os.path.dirname(CONVERT_FIXTURE), exist_ok=True)
            with open(CONVERT_FIXTURE.format(volume.DISC), "w") as f:
                write_opening(f, "convert")
        sys.exit(0)
    unittest.main()
