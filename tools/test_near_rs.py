#!/usr/bin/env python3
"""The triangles at the camera's edge against the game's own programs:
crates/piney-render's Edge::fate against what mc_DrawTriSFast (unlit rigid
models partly in view) and mc_DrawTriLC (lit ones) do with a strip.

Random strips around the camera, their vertices behind it, beside the GS's
primitive space and nearer and farther than the view's divZ, go through
tools/vu.py's VU1 (its flags reaching FMAND and FSAND four pairs later, as
in test_shadow_rs.py's Flagged): mc01_Start00 or mc02_Start00 into the
program, a batch of up to 48. Read back are, for each triangle, whether its
last vertex kicks it (XYZ2's ADC), and of mc_DrawTriSFast the vertices it
marks for mc_ScissorTriPolyXYZ and the fans that one sends. The near_probe
example says the same of the same vertices.

A fan is compared by what it covers: points of the frame are inside it
exactly when the triangle, cut at w = 8, is there; so on the frame nothing
but the near plane cuts.

Skipped when the disc is not extracted or cargo is missing.
PINEY_NEAR_CASES sets the number of strips (default 1500).
"""

import collections
import os
import random
import shutil
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402  # PINEY_VOLUME's disc (volume.py)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ELF = volume.ELF
TARGET = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target"))
EXAMPLE = os.path.join(TARGET, "release", "examples", "near_probe")

FOCAL = 600.0
WIDTH, HEIGHT = 512.0, 448.0
NEAR, FAR = 8.0, 1048576.0
FAN, FLUSH = 0xC3, 0x81


def depth(w):
    """A depth as the game's: over w, the larger the nearer."""
    return 10.0 * w + 8.0e6


class NearAgainstGame(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not os.path.exists(ELF):
            raise unittest.SkipTest("no disc")
        if not shutil.which("cargo"):
            raise unittest.SkipTest("no cargo")
        subprocess.run([shutil.which("cargo"), "build", "--release", "-q", "-p", "piney-render",
                        "--example", "near_probe"], cwd=ROOT, check=True)
        import test_shadow_rs
        import vu
        from eemu import f_from_py
        cls.F = staticmethod(f_from_py)
        cls.vu1 = vu.Microcode(ELF).vu1

        class Run(test_shadow_rs.flagged(vu.Vu)):
            pass
        cls.Run = Run
        # What each XGKICK sends is looked at here by its place.
        cls.packet = test_shadow_rs.gif_packet
        test_shadow_rs.gif_packet = lambda u, addr: (addr, [list(q) for q in u.mem[addr:addr + 260]])
        cls.module = test_shadow_rs

    @classmethod
    def tearDownClass(cls):
        if hasattr(cls, "module"):
            cls.module.gif_packet = cls.packet

    def machine(self, program, div_z):
        F, u = self.F, self.Run(self.vu1)
        # x and y in the middle of the primitive space, w the depth, for
        # positions of 4096 a unit.
        rows = [(FOCAL, 0, 0, 0), (0, FOCAL, 0, 0), (2048.0, 2048.0, 10.0, 1.0), (0, 0, 8.0e6, 0)]
        for r, row in enumerate(rows):
            u.vf[r + 1] = [F(v * (4096.0 if r < 3 else 1.0)) for v in row]
        u.vf[13] = [F(v) for v in (0.0, 0.0, 0.0, NEAR)]
        u.vf[14] = [F(v) for v in (4095.0, 4095.0, 0.0, FAR)]
        u.vf[15] = [F(v) for v in (0.0, 255.0, 255.0, 0.0)]
        u.vf[16] = [F(div_z), 0, self.vu1.labels[program], F(1.0)]
        # ccSetMatrixPacket's planes (0x0013e514-0x0013e5cc).
        u.vf[30] = [0, 0, F(depth(FAR) / -FAR), F(-1.0)]
        u.vf[31] = [F(4095.0), F(4095.0), F(depth(NEAR) / NEAR), F(1.0)]
        return u

    def strip(self, program, start, vertices, flags, div_z):
        """Which vertices kick, which are marked, and the fans."""
        u = self.machine(program, div_z)
        u.top = 0
        n = len(vertices)
        u.mem[0] = [n | 0x8000, 0, 0, 0]
        for i, (p, flag) in enumerate(zip(vertices, flags)):
            at = 9 + 4 * i
            u.mem[at] = [c & 0xFFFFFFFF for c in p] + [flag]
            u.mem[at + 1] = [128] * 4 if program == "mc_DrawTriSFast" else [0, 0, 64, flag]
            u.mem[at + 2] = [0, 0, 0x3D800000, 0]
        u.run(self.vu1.labels[start])
        _, sent = u.sent[0]
        kicked = [not sent[4 + 4 * i][3] & 0x8000 for i in range(n)]
        marked = [bool(u.mem[11 + 4 * i][3] & 0xFFFF) for i in range(n)]
        fans = []
        for addr, qs in u.sent[1:]:
            if addr == FAN:
                count = qs[0][0] & 0x7FFF
                fans.append([(qs[4 + 4 * i][0] / 16, qs[4 + 4 * i][1] / 16) for i in range(count)])
        return kicked, marked, fans

    def port(self, asked):
        lines = "".join("%s %s\n" % (edge, " ".join("%08x" % self.F(v) for q in tri for v in q)) for edge, tri in asked)
        out = subprocess.run([EXAMPLE], input=lines, capture_output=True, text=True, check=True).stdout.split()
        self.assertEqual(len(out), len(asked))
        return out

    def compare(self, program, start, edge):
        rng = random.Random(61)
        asked, want, seen = [], [], collections.Counter()
        points = 0
        for _ in range(int(os.environ.get("PINEY_NEAR_CASES", 1500))):
            n = rng.randint(3, 14)
            div_z = rng.choice([1000.0, 1000.0, 500.0, 3000.0])
            depths = [lambda: rng.randint(-2000, 3500), lambda: rng.randint(-60, 200),
                      lambda: rng.randint(int(div_z) - 100, int(div_z) + 100)]
            vertices = [(rng.randint(-5000, 5000), rng.randint(-1500, 1500), rng.choice(depths)()) for _ in range(n)]
            flags = [1, 1] + [int(rng.random() < 0.15) for _ in range(n - 2)]
            kicked, marked, fans = self.strip(program, start, vertices, flags, div_z)
            fans = iter(fans)
            self.assertFalse(any(kicked[:2]))
            for k in range(2, n):
                if flags[k]:
                    self.assertFalse(kicked[k] or (edge == "nearer" and marked[k]))
                    continue
                corners = vertices[k - 2:k + 1]
                # The frame's own corner is what the port's x and y are from.
                asked.append((edge + " " + "%08x" % self.F(div_z),
                              [(FOCAL * x + WIDTH / 2 * z, FOCAL * y + HEIGHT / 2 * z, 0.0, float(z))
                               for x, y, z in corners]))
                fate = "whole" if kicked[k] else "cut" if edge == "nearer" and marked[k] else "gone"
                want.append(fate)
                seen[fate] += 1
                if fate == "cut":
                    points += self.covers(rng, corners, next(fans))
            self.assertIsNone(next(fans, None))
        got = self.port(asked)
        wrong = [(a, w, g) for a, w, g in zip(asked, want, got) if w != g]
        self.assertEqual(wrong, [], "%d of %d" % (len(wrong), len(want)))
        print("%s: %d triangles, %s; %d points of the cut ones" % (program, len(want), dict(seen), points))
        return seen

    def covers(self, rng, corners, fan):
        """The fan against the triangle cut at w = 8, at points of the frame."""
        def side(a, b, p):
            return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
        tested = 0
        for _ in range(12):
            p = (2048 + rng.uniform(-WIDTH / 2, WIDTH / 2), 2048 + rng.uniform(-HEIGHT / 2, HEIGHT / 2))
            # The ray through p: where the triangle's plane is on it, and
            # how near the point is to an edge.
            d = ((p[0] - 2048) / FOCAL, (p[1] - 2048) / FOCAL, 1.0)
            a, b, c = corners
            det3 = lambda u, v, w: (u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])  # noqa: E731
                                    + u[2] * (v[0] * w[1] - v[1] * w[0]))
            whole = det3(a, b, c)
            parts = [det3(d, b, c), det3(a, d, c), det3(a, b, d)]
            total = sum(parts)
            if not whole or not total or min(abs(v / total) for v in parts) < 0.01:
                continue
            depth_there = whole / total
            if abs(depth_there - NEAR) < 1.0:
                continue
            inside = all(v / total > 0 for v in parts) and depth_there > NEAR
            sides = [side(fan[0], fan[i], p) for i in range(1, len(fan))]
            in_fan = False
            for i in range(1, len(fan) - 1):
                s = [side(fan[0], fan[i], p), side(fan[i], fan[i + 1], p), side(fan[i + 1], fan[0], p)]
                area = side(fan[0], fan[i], fan[i + 1])
                if abs(area) > 1 and min(abs(v) for v in s) < abs(area) * 1e-3:
                    break
                in_fan = in_fan or all(v > 0 for v in s) or all(v < 0 for v in s)
            else:
                self.assertEqual(in_fan, inside, (corners, fan, p, depth_there, sides))
                tested += 1
        return tested

    def test_unlit(self):
        seen = self.compare("mc_DrawTriSFast", "mc01_Start00", "nearer")
        self.assertTrue(all(seen[f] > 100 for f in ("whole", "cut", "gone")), seen)

    def test_lit(self):
        seen = self.compare("mc_DrawTriLC", "mc02_Start00", "drop")
        self.assertTrue(all(seen[f] > 100 for f in ("whole", "gone")), seen)


if __name__ == "__main__":
    unittest.main()
