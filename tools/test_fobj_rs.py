#!/usr/bin/env python3
"""The port's F_Obj records against the game's ccStream::DecodeF_Obj (INF
SLUS_202.67:0x0014e950; PINEY_VOLUME's own) run in eemu (the Rust eemu_rs
when it is built into tools/, as test_anim.machine_class picks).

The fobj_probe example lists every F_Obj record (0x0101) of the disc:
DATA.BIN's (the desktop's xddesk01, the enemies eex1, eii1 and elgx and,
from Outbreak on, the ending's book) and every stream file's (the title's,
the openings', every scene the stream tables name in either language, and
Outbreak's STREAM/STRT.BIN). For each it gives what piney_data::anim::FObj
makes of the record: the local matrix, localtp and dispSW, as a plain
object and as a part. For DATA.BIN it also gives, where each record holds,
what each user hands the draw: the desktop's Anm::local_of after a step,
and the bodies' Animation::local_bits_at and entry_locals_at. The streams'
scenes call FObj alone (piney_stream::scene); test_stream_rs plays them.

Each distinct record runs through DecodeF_Obj itself, natively, with
ccCoord::SetMatrix_PosRotZYXScale and libvu0 under it: the record comes in
through a hooked ccRingBufferTh::ReadStruct, and the stream's index names
one plain ccObj (type 0x100) whose +0xa1 part flag is 0, then 1. The
object's matrix (+0x40, 16 words), localtp (+0x88), worldtp (+0x84),
dispSW (+0xa2) and matCalcSW (+0x8d) are read back and compared word for
word.

Skipped when the disc is not extracted or cargo is missing.
"""

import os
import shutil
import struct
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402  # PINEY_VOLUME's disc (volume.py)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ELF = volume.ELF
ISO = volume.ISO
TARGET = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target"))
EXAMPLE = os.path.join(TARGET, "release", "examples", "fobj_probe")

STREAM, READER, INDEX, OBJ, SYS, MATS = 0x01800000, 0x01801000, 0x01802000, 0x01803000, 0x01804000, 0x01805000
TYPE_OBJ = 0x100
STALE = 0xDEADBEEF
# The DATA.BIN files with F_Obj records: the enemies' and the desktop's on
# every disc, the ending's from America's Outbreak on and on Japan's Vol. 4.
DATA_FILES = {"eex1.cmp", "eii1.cmp", "elgx.cmp", "xddesk01.cmp"} | (
    {"ending.cmp"} if volume.DISC in ("outbreak", "quarantine", "quarantine-jp") else set())


def build():
    subprocess.run([shutil.which("cargo"), "build", "--release", "-q", "-p", "piney-stream", "--example",
                    "fobj_probe"], cwd=ROOT, check=True)


class DecodeFObj:
    """DecodeF_Obj on one plain ccObj."""

    def __init__(self):
        from image import Program
        from test_anim import machine_class
        self.prog = Program(ELF)
        self.m = m = machine_class()(self.prog)
        sym = lambda n: self.prog.symbol_named(n).value     # noqa: E731
        self.fn = sym("DecodeF_Obj__8ccStreamFv")
        m.hooks[sym("ReadStruct__14ccRingBufferThFPvUi")] = self.read
        # SetMatrix_PosRotZYXScale's scratch matrix comes off ccSys's
        # matrix stack (+0x25c).
        m.store(sym("ccSys"), 4, SYS)
        m.store(SYS + 0x25C, 4, MATS)
        m.store(STREAM + 0xA4, 4, READER)
        m.store(STREAM + 0x9C, 4, INDEX)
        m.store(INDEX + 4, 4, OBJ)      # index entry 0's object
        self.record = b""

    def read(self, m, _reader, buf, n, *_):
        assert n == 52
        m.mem[buf:buf + 52] = self.record
        return 0

    def run(self, words, part):
        """(matrix, localtp, worldtp, dispSW, matCalcSW) after the record."""
        m = self.m
        self.record = struct.pack("<13I", 0, STALE, *words)
        for k in range(0x40, 0xB0, 4):
            m.store(OBJ + k, 4, STALE)
        m.store(OBJ + 0x8C, 4, 0)       # no succession, matCalcSW 0
        m.store(OBJ + 0x8E, 2, TYPE_OBJ)
        m.store(OBJ + 0xA1, 1, part)
        m.call(self.fn, (STREAM,))
        matrix = tuple(m.load(OBJ + 0x40 + 4 * k, 4) for k in range(16))
        return (matrix, m.load(OBJ + 0x88, 4), m.load(OBJ + 0x84, 4), m.load(OBJ + 0xA2, 1),
                m.load(OBJ + 0x8D, 1))


@unittest.skipUnless(os.path.exists(ELF) and os.path.exists(ISO) and shutil.which("cargo"),
                     "needs the extracted disc and cargo")
class FObjAgainstGame(unittest.TestCase):
    def test_every_record(self):
        """Every record's local matrix, localtp and dispSW; for DATA.BIN's,
        what the desktop's Anm and the bodies' poses hand the draw where
        each holds."""
        build()
        self.game, self.matrix_of, self.held = DecodeFObj(), {}, {}
        self.data, self.files, self.runs, self.parts = {}, [], 0, 0
        with subprocess.Popen([EXAMPLE, ISO], stdout=subprocess.PIPE, text=True, cwd=ROOT) as p:
            for line in p.stdout:
                self.check(line.split())
        self.assertEqual(p.returncode, 0)
        # Japan's Vols. 1 and 2 have no elgx.cmp.
        files = DATA_FILES - {"elgx.cmp"} if volume.EARLY else DATA_FILES
        self.assertEqual(set(self.data), files)
        self.assertEqual(set(self.held), {"anm", "bits", "entry"})
        records = sum(self.data.values()) + sum(n for _, n in self.files)
        print(f"{volume.DISC}: {records} records ({self.runs} run in the game, the streams' each once) in "
              f"{len(files)} DATA.BIN files and {len(self.files)} stream files "
              f"({len({n for n, _ in self.files})} names), {self.parts} on parts; held {self.held}")

    def check(self, f):
        """One probe line against the game."""
        if f[0] == "file":
            self.files.append((f[1], int(f[2])))
            return
        key = (f[1], f[2], int(f[3]))
        if f[0] != "rec":
            self.held[f[0]] = self.held.get(f[0], 0) + 1
            self.assertEqual(tuple(int(x, 16) for x in f[4:20]), self.matrix_of[key], (f[0], key))
            return
        part, words = int(f[5]), tuple(int(x, 16) for x in f[6:17])
        local, tp, disp = tuple(int(x, 16) for x in f[17:33]), int(f[33], 16), (int(f[34]), int(f[35]))
        (matrix, ltp, wtp, sw, calc), (_, _, _, sw_part, _) = (self.game.run(words, k) for k in (0, 1))
        self.assertEqual(local, matrix, key)
        self.assertEqual((tp, tp), (ltp, wtp), key)
        self.assertEqual(disp, (sw, sw_part), key)
        self.assertEqual(calc, 1, key)
        self.runs += 1
        self.parts += part
        if f[2] != "-":
            self.data[f[1]] = self.data.get(f[1], 0) + 1
            self.matrix_of[key] = matrix


if __name__ == "__main__":
    unittest.main()
