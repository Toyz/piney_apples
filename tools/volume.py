"""The disc a harness runs the game's code from: PINEY_VOLUME names it
(infection, mutation, outbreak, quarantine, infection-jp or mutation-jp;
infection by default).

    ELF, ISO, DATA   the volume's executable, disc image and DATA.BIN
    va(inf_addr)     Infection's address of a global carried to the volume:
                     the generator's carry of it (piney-gen carry), else
                     the same symbol by name (a later volume's names come
                     from the `<elf>.syms` sidecar piney-gen syms writes),
                     the same offset into it
    member(cls, off) where the disc keeps the member Infection keeps at
                     `off` of class `cls` (Japan's debug types; the later
                     American discs are stripped and lay these out alike)
    NAME, JAPAN      the game, and whether the disc is the Japanese one
    LATER            whether its engine is American Mutation's or a later
                     one; the Japanese volumes' first ones are Infection's
                     but where JAPAN and FIRST say

A harness written against Infection keeps its addresses as Infection's and
passes each through va(), so that it runs on any volume whose code has the
same globals.
"""
import functools
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXECUTABLES = {"infection": "SLUS_202.67", "mutation": "SLUS_205.62", "outbreak": "SLUS_205.63",
               "quarantine": "SLUS_205.64", "infection-jp": "SLPS_251.21", "mutation-jp": "SLPS_251.43",
               "outbreak-jp": "SLPS_251.58", "quarantine-jp": "SLPS_252.02"}
DISC = os.environ.get("PINEY_VOLUME", "infection")
if DISC not in EXECUTABLES:
    raise SystemExit("PINEY_VOLUME=%s: want one of %s" % (DISC, ", ".join(EXECUTABLES)))
JAPAN = DISC.endswith("-jp")
# Japan's Vol. 1, the first of the eight discs made.
FIRST = DISC == "infection-jp"
# Japan's Vols. 1 and 2, made before America's Vol. 1 (Volume::early).
EARLY = DISC in ("infection-jp", "mutation-jp")
NAME = DISC.removesuffix("-jp")
AMERICAN_INFECTION = DISC == "infection"
# The engine of Japan's Vol. 4 or a later disc (Volume::later).
LATER = NAME != "infection" and not JAPAN or DISC == "quarantine-jp"
# Made after America's Infection: Japan's Vol. 3 on (Volume::after_inf).
AFTER_INF = LATER or DISC == "outbreak-jp"
# The characters that can walk in the party (spcAIParam's rows): Quarantine
# adds Tsukasa, Subaru and Sora, whose charTbl rows Mutation already has.
MEMBERS = 21 if NAME == "quarantine" else 18
# The disc whose names the program goes by: its own, or a stripped one's
# donor's (Volume::donor).
NAMED = {"mutation": "infection", "outbreak": "infection", "quarantine": "infection",
         "quarantine-jp": "outbreak-jp"}.get(DISC, DISC)
# ccSaveData's cameraMode, and the Flag Race's ranks and prizes: Japan's
# Vols. 3 and 4 have neither `voice` nor `strWinMode` before them.
SAVE_CAMERA_MODE, SAVE_RACE, SAVE_RACE_PRIZES = (0x842F, 0x8430, 0x8460) if JAPAN else (0x8431, 0x8432, 0x8462)


def paths(name):
    """(executable, disc image, DATA.BIN) of volume `name`."""
    disc = os.path.join(ROOT, "work", name, "disc")
    return (os.path.join(disc, EXECUTABLES[name]), os.path.join(ROOT, "work", name, name + ".iso"),
            os.path.join(disc, "DATA", "DATA.BIN"))


ELF, ISO, DATA = paths(DISC)
INF_ELF = paths("infection")[0]


@functools.lru_cache(maxsize=None)
def program(path, overlay="gcmn"):
    from image import Program
    return Program(path, overlay)


def overlay_init(m, prog):
    """The overlay's .data as mwLoadOverlay leaves it (INF main 0x001002c0):
    after the read and the .bss clear it runs the static initialisers in
    the header's constructor table (`__initialize_cpp_rts`). A machine
    built from the file lacks their writes: from Outbreak on gcmn's set
    makePacket's bounds (OUT 0x0073d680) and the condition icons' y (OUT
    0x0073d730), which the file holds as 0. Only their writes to .data are
    kept; the objects they build in .bss and main (menuList, ccSpcManager,
    the damage list) the harnesses set up as their scenarios need."""
    import struct
    ov = prog.overlay
    lo = ov.text + ov.text_size
    hi = lo + ov.data_size
    before = bytes(m.mem)
    for a in range(ov.ctor_start, ov.ctor_end, 4):
        m.call(struct.unpack("<I", ov.read(a, 4))[0], (), limit=50_000_000)
    data = bytes(m.mem[lo:hi])
    m.mem[:len(before)] = before
    m.mem[lo:hi] = data


# Tables whose length the code states: the function whose loop walks it.
# NewGame copies every charTbl row into the save (INF demo 0x001772f8,
# slti 18; MUT 0x00176578, OUT 0x00175d20, QUA 0x00175bb0, slti 21).
WALKERS = {"charTbl": "NewGame__10ccSaveDataFi"}


def loop_rows(prog, func, name):
    """The count of the loop in `func` that walks global `name`: the
    `slti t, i, N` whose `t` the loop's backward branch tests, where the
    loop's body builds `name`'s address (mips.track_lui)."""
    import mips
    f, table = prog.symbol_named(func), prog.symbol_named(name).value
    insns = [mips.decode(prog.u32(va), va) for va in range(f.value, f.value + f.size, 4)]
    built = mips.track_lui(insns, prog.gp)
    uses = [pc for pc, a in built.items() if a == table]
    counts = {
        insns[k - 1].imm
        for k, ins in enumerate(insns)
        if ins.cond and ins.target is not None and k
        and insns[k - 1].mnemonic == "slti" and insns[k - 1].writes[0] in ins.reads
        and any(ins.target <= pc < ins.pc for pc in uses)
    }
    assert len(counts) == 1, (func, name, counts)
    return counts.pop()


def carried_rows(prog, ref, name, row):
    """How many `row`-byte rows global `name` has in a stripped volume's
    Program `prog`, whose sidecar carries its donor's name with the donor's
    size (the donor's Program `ref`). Where the code states the count
    (WALKERS), the code's; else, where the next global is the donor's
    neighbour too, the donor's size plus however much the gap grew, rounded
    up to a row and at most the gap; where that neighbour sits elsewhere, or
    the table went from the overlay to main, up to the next global; where it
    has no name here, the donor's size, at most the gap. As piney-gen's
    placement and manifest do."""
    import bisect

    if name in WALKERS:
        return loop_rows(prog, WALKERS[name], name)

    def following(p, va):
        i = bisect.bisect_right(p._starts, va)
        return p.symbols[i] if i < len(p.symbols) else None

    def in_overlay(p, va):
        return p.overlay is not None and va >= p.overlay.base

    s, r = prog.symbol_named(name), ref.symbol_named(name)
    n, rn = following(prog, s.value), following(ref, r.value)
    gap, ref_gap = n.value - s.value, rn.value - r.value
    if n.name == rn.name:
        rows = min(-(-(r.size + gap - ref_gap) // row), gap // row)
    elif prog.symbol_named(rn.name) is not None or in_overlay(prog, s.value) != in_overlay(ref, r.value):
        rows = gap // row
    else:
        rows = min(r.size, gap) // row
    return max(rows, 0)


CARRY_FILES = {"mutation": "mut_", "outbreak": "out", "quarantine": "qua"}
SECTIONS = {"main": 0, "gcmn": 1, "demo": 2, "desktop": 3, "toppage": 4}


@functools.lru_cache(maxsize=None)
def carry():
    """The generator's carry of Infection's globals to this volume
    (work/analysis/carry/<volume>.json, piney-gen carry; a Japanese disc's,
    piney-gen places): by section, the rows (Infection's address, its size,
    the volume's address), sorted."""
    import json
    if JAPAN:
        rows = places()
    else:
        rows = json.load(open(os.path.join(ROOT, "work", "analysis", "carry", CARRY_FILES[NAME] + ".json")))
    out = {}
    for section, inf, size, here in rows:
        out.setdefault(section, []).append((inf, size, here))
    for v in out.values():
        v.sort()
    return out


def places():
    """A Japanese disc's rows (crates/piney-gen/src/japan/<disc>.tsv), those
    it lacks left out."""
    path = os.path.join(ROOT, "crates", "piney-gen", "src", "japan", DISC + ".tsv")
    with open(path) as f:
        cells = [line.split("\t") for line in f if not line.startswith("#")]
    return [(SECTIONS[c[0]], int(c[1], 16), int(c[3], 16), int(c[2], 16)) for c in cells if c[1] != "-" and c[2] != "-"]


def carried(inf_addr, overlay, others=False):
    """The carry's place for `inf_addr`: in the overlay's rows, then main's
    (with `others`, in the other overlays'); None where no carried global
    holds it."""
    import bisect
    c = carry()
    own = [SECTIONS.get(overlay, 1), 0]
    for section in [k for k in c if k not in own] if others else own:
        rows = c.get(section, [])
        i = bisect.bisect_right(rows, (inf_addr, 1 << 32, 0)) - 1
        if i >= 0:
            inf, size, here = rows[i]
            if inf <= inf_addr < inf + max(size, 1):
                return here + (inf_addr - inf)
    return None


def inf_of(here, overlay="gcmn"):
    """The reverse of va(): Infection's address of the carried global that
    holds the volume's `here` (the overlay's rows, then main's), or `here`
    itself where none does, for a harness that reports the game's pointers
    as the port names them."""
    if AMERICAN_INFECTION:
        return here
    c = carry()
    for section in (SECTIONS.get(overlay, 1), 0):
        # the last to start: a global shorter here than in Infection seems to run into the next
        held = [(at, inf) for inf, size, at in c.get(section, []) if at <= here < at + max(size, 1)]
        if held:
            at, inf = max(held)
            return inf + (here - at)
    return here


def va(inf_addr, overlay="gcmn"):
    """Infection's `inf_addr` in this volume: where the carry put the global
    that holds it (the generator's own finding, which also tells apart the
    names that repeat), else by the symbol's carried name."""
    if AMERICAN_INFECTION:
        return inf_addr
    here = carried(inf_addr, overlay)
    if here is not None:
        return here
    # The overlays share their addresses: another's global only where this
    # one has nothing there.
    hit = program(INF_ELF, overlay).symbol_at(inf_addr, 0)
    if hit is None:
        here = carried(inf_addr, overlay, others=True)
        if here is not None:
            return here
        raise KeyError("no Infection symbol holds 0x%08x" % inf_addr)
    sym, off = hit
    # The sidecar files a name under the overlay it was carried from, which
    # may not be the one asked for (a toppage global in main's .sbss).
    for ov in (overlay, "gcmn", "demo", "desktop", "toppage"):
        here = program(ELF, ov).symbol_named(sym.name)
        if here is not None:
            return here.value + off
    raise KeyError("%s (Infection 0x%08x) is not in %s" % (sym.name, inf_addr, NAME))


def va_here(inf_addr, overlay="gcmn"):
    """`va`, or None where this disc has no such global."""
    try:
        return va(inf_addr, overlay)
    except KeyError:
        return None


@functools.lru_cache(maxsize=None)
def classes(path):
    """{class: [size, {member: offset}]} of an executable's debug types, the
    first declaration of each name; kept beside the disc in work/."""
    import json
    cache = os.path.join(os.path.dirname(os.path.dirname(path)), "members.json")
    if os.path.exists(cache) and os.path.getmtime(cache) > os.path.getmtime(path):
        with open(cache, encoding="utf-8") as f:
            return json.load(f)
    import dwarf1
    import elf
    out = {}
    for d in dwarf1.Dwarf(elf.Elf(path)).dies.values():
        if d.tag not in dwarf1.AGGREGATES or not d.name or d.name in out:
            continue
        members = {c.name: dwarf1.member_offset(c) for c in d.children if c.tag == dwarf1.TAG_member and c.name}
        if members:
            out[d.name] = [d.attrs.get(dwarf1.AT_byte_size), members]
    with open(cache, "w", encoding="utf-8") as f:
        json.dump(out, f)
    return out


def member(cls, off):
    """This disc's offset of what Infection keeps at `off` of class `cls`:
    Japan's Vol. 4 by its Vol. 3's types."""
    if not JAPAN:
        return off
    at, name = max((at, name) for name, at in classes(INF_ELF)[cls][1].items() if at <= off)
    here = classes(paths(NAMED)[0])[cls][1].get(name)
    if here is None:
        raise KeyError("%s::%s (Infection +0x%x) is not in %s" % (cls, name, off, DISC))
    return here + off - at


# ccSkill: from Mutation on a vector at +0x70 (where the target stood when
# the skill was asked for) moves the creator and all after it 0x10 on.
SKILL_SIZE = 0xC0 if LATER else 0xB0


def skill_at(inf_off):
    """ccSkill's field at Infection's offset `inf_off`, in this volume."""
    return inf_off if not LATER or inf_off < 0x70 else inf_off + 0x10


def ai_at(inf_off):
    """ccAI's field at Infection's offset `inf_off`, in this volume. From
    Japan's Vol. 3 on an int at +0x24 (the attack command's target) moves
    chatText to actSkill 4 on, and two shorts after actSkill (+0x9a,
    +0x9c) move lastMarker to noTurnRange 8 on; posOld on stays."""
    if not AFTER_INF or inf_off < 0x24 or inf_off >= 0xD0:
        return inf_off
    return inf_off + (4 if inf_off < 0x96 else 8)


def callee(caller, nth, overlay="gcmn", name=None):
    """The `nth` (from 0) of the functions without a name that the
    volume's function `caller` calls, in the order of its calls: how a
    harness finds a function a later volume adds (piney-gen's
    `callee_table` finds their tables the same way). Japan's Vols. 3 and 4
    name it `name`."""
    import struct
    p = program(ELF, overlay)
    own = p.symbol_named(name) if name else None
    if own is not None:
        return own.value
    start, end = span(caller, overlay)
    out = []
    for a in range(start, end, 4):
        w = struct.unpack("<I", p.read(a, 4))[0]
        if w >> 26 == 3:
            t = (w & 0x03FFFFFF) << 2
            hit = p.symbol_at(t, 0)
            if not (hit and hit[1] == 0):
                out.append(t)
    return out[nth]


def note_hit():
    """`ccAI::receiveDamage(damage)`, the AI's record of a hit, new with
    Japan's Vol. 3 (MUT gcmn 0x005c1a60)."""
    return callee("Influence__FP6ccChar", 0, name="receiveDamage__4ccAIFi")


def found(name, caller, nth, overlay="gcmn"):
    """The volume's function `name`; where the carry did not name it (a
    leaf too short to place), the `nth` unnamed function `caller` calls,
    checked to have Infection's opcodes in any order (xfer.shape: the
    later compiler schedules them anew)."""
    import struct
    import xfer
    here = program(ELF, overlay).symbol_named(name)
    if here is not None:
        return here.value
    inf = program(INF_ELF, overlay).symbol_named(name)
    at = callee(caller, nth, overlay)
    p = program(ELF, overlay)

    def ops(prog, a, n):
        return sorted(xfer.shape(struct.unpack("<%dI" % n, prog.read(a, 4 * n))))
    want = ops(program(INF_ELF, overlay), inf.value, inf.size // 4)
    if ops(p, at, inf.size // 4) != want:
        raise KeyError("%s: %s's call %d at 0x%08x is not it" % (name, caller, nth, at))
    return at


def vector_inserts(caller, overlay="gcmn"):
    """The `vector_pod<Ui>::insert`s the volume's `caller` calls: by name,
    or by code where Outbreak's and Quarantine's desktop overlay holds its
    own copy, stripped (OUT 0x00414260): it reports "vector::insert length
    error" before its first `jr $ra`."""
    import struct
    p = program(ELF, overlay)
    start, end = span(caller, overlay)

    def is_insert(t):
        if "insert" in (p.name_at(t) or ""):
            return True
        hi = {}
        for a in range(t, t + 0x400, 4):
            w = struct.unpack("<I", p.read(a, 4))[0]
            if w == 0x03E00008:                                 # jr $ra
                return False
            if w >> 26 == 0x0F:                                 # lui
                hi[(w >> 16) & 31] = (w & 0xFFFF) << 16
            elif w >> 26 == 0x09 and (w >> 21) & 31 in hi:      # addiu on a lui
                at = (hi[(w >> 21) & 31] + ((w & 0xFFFF) ^ 0x8000) - 0x8000) & 0xFFFFFFFF
                if p.mapped(at) and p.cstr(at, 32).startswith(b"vector::insert length error"):
                    return True
        return False
    calls = (struct.unpack("<I", p.read(a, 4))[0] for a in range(start, end, 4))
    return sorted({(w & 0x03FFFFFF) << 2 for w in calls if w >> 26 == 3 and is_insert((w & 0x03FFFFFF) << 2)})


def number():
    """The disc's `volumeNum` (1-4), as the executable holds it."""
    import struct
    p = program(ELF)
    return struct.unpack("<i", p.read(p.symbol_named("volumeNum").value, 4))[0]


def port_id():
    """The number the port's probes name this disc by
    (piney_data::volume::Volume::id)."""
    return number() + 4 * JAPAN


def own_result(r):
    """This disc's own number for `ccSaveSys.result` `r` of the engine's
    (America's): Japan's `saveSysMsg` words once what America words for each
    card slot (piney_data::card_message)."""
    if not JAPAN or r < 0:
        return r
    n = r & 0xfff
    return r - sum(second <= n for second in (6, 20, 22, 27, 33, 37))


# The sound rows Japan's Vol. 1 lacks (piney_data::sound::number).
MISSING_SE = (70, *range(99, 104), 196, 197, 213, 214, 232, 233, 234, 236) if DISC == "infection-jp" else ()


def own_se(n):
    """This disc's own row of `seData` for the engine's sound `n` (the later
    discs' numbers)."""
    return n - sum(m < n for m in MISSING_SE)


def engine_se(own):
    """The engine's number for this disc's own sound row `own`."""
    return next(n for n in range(own, own + 32) if n not in MISSING_SE and own_se(n) == own)


def own_texture(n):
    """This disc's own row of `particleCcsAnmTbl` for the engine's texture
    `n`: Japan's Vol. 1 has not got 59-66 yet."""
    return n - 8 if DISC == "infection-jp" and n >= 67 else n


def engine_texture(own):
    """The engine's number for this disc's own texture `own` (-1: none)."""
    return own + 8 if DISC == "infection-jp" and own >= 59 else own


def own_root(n):
    """This disc's own `ccEntryParam.entRoot` for the engine's `n`, who
    placed an object: America's 0 (an event), 1 (a corpse) and 2 (a portal)
    are 2, 0 and 1 on Japan's Vol. 1."""
    return (n + 2) % 3 if DISC == "infection-jp" and 0 <= n <= 2 else n


def engine_root(own):
    """The engine's number for this disc's own `entRoot` `own`."""
    return (own + 1) % 3 if DISC == "infection-jp" and 0 <= own <= 2 else own


def own_op(code):
    """This disc's own code for event instruction `code` as Infection numbers
    it: Japan's Vol. 1 lacks seven of them
    (piney_event::official::LATER_CODES)."""
    if DISC != "infection-jp":
        return code
    missing = (46, 47, 82, 99, 109, 129, 152)
    assert code not in missing and code <= 163, code
    return code - sum(m < code for m in missing)


def card_dir():
    """The disc's save directory on the memory card, without its leading
    `/`: `mcDirName[volumeNum - 1]` as the executable holds them."""
    import struct
    p = program(ELF)
    n = struct.unpack("<i", p.read(p.symbol_named("volumeNum").value, 4))[0]
    ptr = struct.unpack("<I", p.read(p.symbol_named("mcDirName").value + 4 * (n - 1), 4))[0]
    b = p.read(ptr, 64)
    return b[:b.index(0)].decode().lstrip("/")


# A slot file on the card: ccSaveData, and from Mutation on its extension.
SLOT_SIZE = 0x8530 + 0x854 if LATER else 0x8530


def mail_at(inf_off):
    """A MailList_control field's offset in this volume: from Mutation on
    PhotName holds 30 photos (Infection's 27), so Tempstream (+0x7c) and
    what follows move 12 bytes on. Japan's first three discs state their
    own; its Vol. 4 is America's (QUAJ desktop 0x00438eb0)."""
    if JAPAN and not LATER:
        return member("MailList_control", inf_off)
    return inf_off if not LATER or inf_off < 0x7C else inf_off + 0xC


def item_list_at(save, ext, cid):
    """Character `cid`'s item list: in ccSaveData at `save`, or from
    Mutation on for characters 18-20 in the extension at `ext` (the block
    the constructor allocates, its lists first)."""
    if cid < 18:
        return save + 0x30 + 160 * cid
    return ext + 160 * (cid - 18)


def skill_list_at(save, ext, cid):
    """Character `cid`'s skill list, as [`item_list_at`]."""
    if cid < 18:
        return save + 0x1EC4 + 40 * cid
    return ext + 0x420 + 40 * (cid - 18)


# The remarks Mutation adds (piney_battle::party::chat::Remark), unnamed in
# its code but on Japan's Vol. 3: our name, the caller and which of its
# unnamed callees, whether it takes the item's code, and Vol. 3's name.
REMARKS = (("ChatMessagePhysicalTolerance", "ChatMessageAttack__4ccAIFP6ccCharii", 1, False,
            "ChatMessagePhysicGuard__4ccAIFv"),
           ("ChatMessageMagicTolerance", "ChatMessageAttack__4ccAIFP6ccCharii", 2, False,
            "ChatMessageMagicGuard__4ccAIFv"),
           ("ChatMessageUseItem", "UseItem__4ccAIFiP6ccChar", 2, True,
            "ChatMessageUseItem__4ccAIFi"),
           ("ChatMessageUseLastItem", "UseItem__4ccAIFiP6ccChar", 1, True,
            "ChatMessageUseLastItem__4ccAIFi"),
           ("ChatMessageOnlyBuff", "ChatCommandBuffPlz__4ccAIFv", 2, False,
            "ChatMessageOutOfBuff__4ccAIFv"),
           ("ChatMessageOnlyDebuff", "ChatCommandDeBuffPlz__4ccAIFv", 1, False,
            "ChatMessageOutOfDebuff__4ccAIFv"))


def remarks():
    """{address: (our name, takes the item's code)} of the remark
    functions; none on Infection."""
    if not AFTER_INF:
        return {}
    if JAPAN:
        return {span(own)[0]: (name, item) for name, _, _, item, own in REMARKS}
    return {callee(c, n): (name, item) for name, c, n, item, _ in REMARKS}


def last_menu_list():
    """`menuList`'s last row: 88 on Infection, 92 from Mutation on (its
    `InitMenuList` loop, 93 rows), 85 on Japan's Vol. 1, 86 on its Vol. 2
    and 88 on its Vol. 3."""
    return {"infection-jp": 85, "mutation-jp": 86}.get(DISC, 92 if LATER else 88)


def own_menu(n):
    """This disc's own number for the engine's menu `n`, America's: Japan's
    first three volumes have neither Voiceover (19) nor Movie Text (20), and
    Vol. 1 no Area Information (87) either: it says 85 for no menu (88)."""
    if not JAPAN or n <= 18:
        return n
    return 85 if FIRST and n == 88 else n - 2


def engine_menu(own):
    """The engine's number for this disc's own menu `own`."""
    if not JAPAN or own <= 18:
        return own
    return 88 if FIRST and own == 85 else own + 2


def menu_at(inf_off):
    """ccMenuCtrl's field at Infection's offset `inf_off`, in this volume.
    From Mutation on a short at +0x12c moves protect and protectCnt 2 on,
    and protectChar and all after it 4 on. From Outbreak on a word after
    dummyTarget moves itemNum and trapNum 8 on (DataDrainMenu, OUT gcmn
    0x0054ca44: itemNum at +0x240)."""
    if JAPAN:
        return member("ccMenuCtrl", inf_off)
    if not LATER or inf_off < 0x12C:
        return inf_off
    if inf_off >= 0x238 and NAME in ("outbreak", "quarantine"):
        return inf_off + 8
    return inf_off + (2 if inf_off < 0x15C else 4)


def unused_list():
    """From Japan's Vol. 3 on (`SBUF_Buff` there), the buff and debuff
    searches' candidate list (33 words): the address the first `sw $zero` of
    SearchBuffUnusedFellow writes; None on Infection."""
    import struct
    if not AFTER_INF:
        return None
    p = program(ELF)
    if JAPAN:
        return p.symbol_named("SBUF_Buff").value
    start, end = span("SearchBuffUnusedFellow__4ccAIFi")
    hi = None
    for a in range(start, end, 4):
        w = struct.unpack("<I", p.read(a, 4))[0]
        if w >> 16 == 0x3C01:                       # lui $at, hi
            hi = (w & 0xFFFF) << 16
        elif hi is not None and w >> 16 == 0xAC20:  # sw $zero, lo($at)
            return (hi + ((w & 0xFFFF) ^ 0x8000) - 0x8000) & 0xFFFFFFFF
    raise KeyError("no candidate list in SearchBuffUnusedFellow")


def loop_head(name, overlay="gcmn"):
    """Where the endless loop ending the volume's thread function `name`
    starts over: the target of its last `b` back. A harness enters the
    thread's frames there (ccThEntryCtrl's: INF 0x00431b08; OUT 0x00442728,
    its prologue shorter since Outbreak walks the lists in a function of
    their own)."""
    import struct
    p = program(ELF, overlay)
    start, end = span(name, overlay)
    for a in range(end - 4, start - 4, -4):
        w = struct.unpack("<I", p.read(a, 4))[0]
        off = ((w & 0xFFFF) ^ 0x8000) - 0x8000
        if w >> 16 == 0x1000 and off < 0:
            return a + 4 + 4 * off
    raise KeyError("%s ends in no loop in %s" % (name, NAME))


def span(name, overlay="gcmn"):
    """The volume's function `name`: (its first address, the one past its
    last), for a harness that tells callers apart by where they return to."""
    sym = program(ELF, overlay).symbol_named(name)
    if sym is None:
        raise KeyError("%s is not in %s" % (name, NAME))
    return sym.value, sym.value + sym.size
