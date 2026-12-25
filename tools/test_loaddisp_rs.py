#!/usr/bin/env python3
"""The loading display's words, against the game's own code run in eemu.

ccLoadDisp::townSetup, fieldSetup and serverSetup, then townDisp or fieldDisp
and serverDisp, for every town and server and for areas of random words.
Hooked: ccKanji::Disp (its text, place and colour recorded), GetTownType and
GetWordParamPtr (the case's town and words), the constructors' heap. Numbers only: each line's
length, FNV-1a hash, x and y as float bits, and colour. They go to
crates/piney-game/tests/loaddisp_fixture.txt (_mut from Mutation on, _jp
and _mut_jp on Japan's Vols. 1 and 2), which loaddisp.rs's test holds the port to.

    python3 tools/test_loaddisp_rs.py            check the fixture is the game's
    python3 tools/test_loaddisp_rs.py fixture    write it
"""

import os
import random
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402  # PINEY_VOLUME's disc (volume.py)
from volume import va  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ELF = volume.ELF
# One word is spelled another way from Mutation on.
SUFFIX = {"infection": "", "infection-jp": "_jp", "mutation-jp": "_mut_jp",
          "outbreak-jp": "_out_jp", "quarantine-jp": "_qua_jp"}.get(volume.DISC, "_mut")
FIXTURE = os.path.join(ROOT, "crates", "piney-game", "tests", f"loaddisp_fixture{SUFFIX}.txt")

GAME_P, WORLDMAN_P = va(0x003789CC), va(0x00378A7C)
GAME, WM, LD, CELLS, HEAP = 0x01840000, 0x01841000, 0x01842000, 0x01843000, 0x01850000
FIELDS = 24


def fnv(b):
    h = 0x811C9DC5
    for c in b:
        h = ((h ^ c) * 0x01000193) & 0xFFFFFFFF
    return h


class Display:
    def __init__(self):
        from image import Program
        from test_anim import machine_class
        self.p = Program(ELF, None)
        self.m = m = machine_class()(self.p)
        m.store(GAME_P, 4, GAME)
        m.store(WORLDMAN_P, 4, WM)

        def new(mm, size, *a):
            at, self.heap = self.heap, (self.heap + size + 15) & ~15
            m.mem[at:at + size] = bytes(size)
            return at

        def word(mm, *a):
            self.asked += 1
            return CELLS + 4 * (self.asked - 1)

        def disp(mm, k, text, *a):
            b = self.cstr(text)
            x, y = m.load(k + 0x40, 4), m.load(k + 0x44, 4)
            self.lines.append((len(b), fnv(b), x, y) + tuple(m.load(k + o, 4) & 0xFF for o in (0x68, 0x6C, 0x70)))
            return 0

        m.hooks[self.sym("__nw__FUi")] = new
        for name in ("__ct__8ccSpriteFv", "Init__7ccKanjiFii"):
            m.hooks[self.sym(name)] = lambda mm, k, *a: k
        m.hooks[self.sym("GetTownType__9WORLD_MANFv")] = lambda mm, *a: self.town
        m.hooks[self.sym("GetWordParamPtr__9WORLD_MANFi")] = word
        m.hooks[self.sym("Disp__7ccKanjiFPciff")] = disp

    def sym(self, name):
        return self.p.symbol_named(name).value

    def cstr(self, p):
        out = bytearray()
        while c := self.m.load(p + len(out), 1) & 0xFF:
            out.append(c)
        return bytes(out)

    def card(self, kind, server, town, words):
        """The lines of the town's card or the field's."""
        m = self.m
        m.mem[GAME:GAME + 0x100] = bytes(0x100)
        m.mem[LD:LD + 0x200] = bytes(0x200)
        m.store(GAME + 0x1C, 4, server)
        for i, w in enumerate(words):
            m.store(CELLS + 4 * i, 4, w)
        self.heap, self.asked, self.lines, self.town = HEAP, 0, [], town
        for f in (f"{kind}Setup", "serverSetup", f"{kind}Disp", "serverDisp"):
            m.call(self.sym(f"{f}__10ccLoadDispFv"), [LD])
        return self.lines


def fixture_lines():
    from areas import Data
    rng = random.Random(10)
    d = Display()
    data = Data(ELF)
    by_slot = [[w for w in data.words if w.slot == s] for s in range(3)]
    pointers = {}
    for group in "1234":
        for slot in "abc":
            s = d.p.symbol_named(f"word_{slot}{group}")
            for i in range(s.size // 0x30):
                pointers.setdefault(d.p.u32(s.value + 0x30 * i + 4), d.p.u32(s.value + 0x30 * i))
    out = [
        "# tools/test_loaddisp_rs.py: ccLoadDisp's card run in eemu (numbers only)",
        "# town TOWN SERVER | LEN HASH X Y R G B ...    field SERVER WORD WORD WORD | the same",
    ]
    text = lambda lines: " | ".join(" ".join(map(str, l)) for l in lines)  # noqa: E731
    for town in range(5):
        for server in range(5):
            out.append(f"town {town} {server} | {text(d.card('town', server, town, []))}")
    for k in range(FIELDS):
        ids = [rng.choice(s).ID for s in by_slot]
        lines = d.card("field", k % 5, 0, [pointers[i] for i in ids])
        out.append(f"field {k % 5} {ids[0]} {ids[1]} {ids[2]} | {text(lines)}")
    return out


@unittest.skipUnless(os.path.exists(ELF), "needs the extracted disc")
class LoadDispFixture(unittest.TestCase):
    def test_fixture_is_the_games(self):
        with open(FIXTURE) as f:
            have = f.read().splitlines()
        self.assertEqual(have, fixture_lines())


if __name__ == "__main__":
    if sys.argv[1:] == ["fixture"]:
        lines = fixture_lines()
        with open(FIXTURE, "w") as f:
            f.write("\n".join(lines) + "\n")
        print(f"{len(lines) - 2} cases -> {FIXTURE}")
    else:
        unittest.main()
