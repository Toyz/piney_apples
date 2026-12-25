#!/usr/bin/env python3
"""crates/piney-stream's effect tasks against the game's own, over every
stream of the disc.

The task_probe example plays every stream that has a scene with a task and
prints what each task did, pass by pass, with the cues its scene gave it; the
tasks with parts of their own it runs alone over the scene's cues, and those
with texts a second time in Parody Mode. The disc's task of the same scene
(found by the game's ccSetStreamDemoThread, its ccStartThread hooked) then
runs in eemu over the same cues (test_stream_rs.py's EffectTask), and every
pass must agree:

  - the scene's frame, `rand`'s state after the pass;
  - the primitives the GS draws, in order, each with its layer, blending,
    tests, scissor, texture and vertices; the parts drawn;
  - the hit marks and transfers started, the scene's fog and the view's divZ
    when they change, the lines of text, scFadeDef's live elements;
  - the objects taken out of the fog and the skill name's file and texture.

`rand` starts as the port's stood: the seed for a stream's first scene; for a
later one the state after the first pass, taken back the 216 numbers the
noise's lines draw as every task starts.

PINEY_WORKERS: the game's tasks run at once (4). PINEY_TASKS=STEM,..: these
scenes only. Skipped when the disc is not extracted or cargo is missing.
"""

import collections
import concurrent.futures
import difflib
import functools
import os
import shutil
import struct
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import volume  # noqa: E402

ROOT, ELF, ISO = volume.ROOT, volume.ELF, volume.ISO
PROFILE = "release"
TARGET = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target"))
EXAMPLE = os.path.join(TARGET, PROFILE, "examples", "task_probe")
WORKERS = int(os.environ.get("PINEY_WORKERS", "4"))
# newlib's rand: state * A + 1, and back.
LCG = 6364136223846793005
BACK = pow(LCG, -1, 1 << 64)
NOISE_RANDS = 216
# What a pass says of itself besides its `step` line, in the order compared.
WORDS = ("mark", "transfer", "divz", "fog", "text", "screen")

Scene = collections.namedtuple("Scene", "stream stem end kind first fogoff banner cues steps")


def rand_back(state, n):
    for _ in range(n):
        state = (state - 1) * BACK % (1 << 64)
    return state


def parse(text):
    """The probe's scenes: steps are {number: (step line, others)}."""
    scenes, streams = [], set()
    for line in text.splitlines():
        word, _, rest = line.partition(" ")
        if word == "scene":
            stream, stem, end, kind = rest.split()
            scenes.append(Scene(int(stream), stem, int(end), kind, stream not in streams, [], [], {}, []))
            streams.add(stream)
        elif word == "fogoff":
            name, found = rest.split()
            scenes[-1].fogoff.append((name, found == "1"))
        elif word == "banner":
            scenes[-1].banner.append(tuple(rest.split()))
        elif word == "cue":
            k, param, obj = map(int, rest.split())
            scenes[-1].cues.setdefault(k, []).append((param, obj))
        elif word == "step":
            scenes[-1].steps.append((rest, [], []))
        elif word == "|":
            scenes[-1].steps[-1][2].append(rest)
        else:
            scenes[-1].steps[-1][1].append(line)
    return scenes


@functools.lru_cache(maxsize=None)
def task_of(stem):
    """The function ccSetStreamDemoThread starts for the scene file `stem`,
    0 for none, and the view's divZ it leaves."""
    from test_stream_rs import Game
    g = Game()
    m, started = g.m, []
    ccs, layer, view, tscb = (g.malloc(m, n) for n in (0x190, 0x40, 0x300, 0x54))
    m.mem[ccs + 8:ccs + 8 + len(stem) + 1] = stem.encode() + b"\0"
    m.store(ccs + 0x154, 4, layer)
    m.store(layer + 0x2C, 4, view)

    def start(mm, func, *a):
        started.append(func)
        return tscb
    m.hooks[g.sym("ccStartThread__FPFPv_vii")] = start
    g.call("ccSetStreamDemoThread__FP8ccStream", (ccs,))
    return (started or [0])[0], m.load(view + 0x25C, 4)


def said(step):
    """A pass of the game's as the probe writes it: {word: [line]}."""
    out = {w: [] for w in WORDS}
    for line in step.marks:
        word, x, y, z, *rest, layer = line.split()
        obj = struct.unpack("<f", struct.pack("<I", int(x, 16)))[0]
        assert (int(y, 16), int(z, 16), layer) == (0, 0, "effLayer") and obj == int(obj), line
        out[word].append(" ".join([word, str(int(obj)), *rest]))
    if step.divz is not None:
        out["divz"].append(f"divz {step.divz:08x}")
    if step.fog is not None:
        a, b, low, high, colour = step.fog
        if low == high:                  # one F at every depth: no slope in the port
            a, b = 0, low
        out["fog"].append(f"fog {a:08x} {b:08x} {low:08x} {high:08x} {colour:06x}")
    out["text"] = [" ".join(["text", *map(str, t)]) for t in step.texts]
    out["screen"] = ["screen %d %d %d %d %08x %08x" % e for e in step.screen]
    return out


def compare(scene):
    """(stem, kind, passes, what differs, the first bad pass's lines)."""
    from test_stream_rs import PART_FILES, EffectTask, fnv
    func, divz = task_of(scene.stem)
    bad, first, names = [], None, []
    if not func:
        return scene, 0, ["the game has no task for it"], None
    state = 1
    if not scene.first and scene.kind == "played" or scene.kind == "followed" and not scene.first:
        state = rand_back(int(scene.steps[0][0].split()[2]), NOISE_RANDS)
    name = scene.stem.removesuffix("p")
    run = EffectTask(func, scene.end, scene.cues, alike=True, parts=PART_FILES.get(name), follow=scene.kind == "followed" or name == "str0580",
                     parody=scene.kind == "parody", rand=state, stem=scene.stem)
    run.m.store(run.view + 0x25C, 4, divz)
    passes = 0

    def on_step(step):
        nonlocal first, passes
        passes += 1
        names.extend(step.names)
        if step.k >= len(scene.steps):
            if step.lines or step.parts or step.texts:
                bad.append(f"step {step.k}: the port has none, the game draws {len(step.lines)}")
            return
        if len(bad) > 6:
            return
        text = lambda lines: "".join(x + "\n" for x in lines).encode()  # noqa: E731
        # A scene's file is gone in its stream's last pass.
        frame = 0 if step.k > scene.end + 1 and scene.kind == "played" else min(step.k + 1, scene.end)
        if step.k > scene.end and scene.kind == "followed":
            # The next scene's by now: its task's lines have drawn from rand,
            # and its fades are in scFadeDef.
            frame, step.rand = scene.steps[step.k][0].split()[1:3]
            step.screen = step.screen if step.k == scene.end + 1 else []
        want = f"{step.k} {frame} {step.rand} {len(step.lines)} {fnv(text(step.lines)):016x}"
        if step.parts:
            want += f" {len(step.parts)} {fnv(text(step.parts)):016x}"
        if step.k == 0 and step.divz == divz:
            step.divz = None
        line, others, _ = scene.steps[step.k]
        have = {w: [x for x in others if x.split()[0] == w] for w in WORDS}
        diff = [] if line == want else [f"step {step.k}: the port's {line}, the game's {want}"]
        for w, lines in said(step).items():
            if lines != have[w]:
                diff.append(f"step {step.k}: the port's {have[w]}, the game's {lines}")
        if diff and first is None:
            first = (step.k, step.lines + step.parts)
        bad.extend(diff)

    try:
        run.run(on_step)
    except (RuntimeError, ValueError) as e:
        bad.append(f"after {passes} passes: {e!r}")
    # The last pass, which draws nothing, is not in the probe's record of a
    # task run alone, nor of a scene the next one follows at once.
    if passes != len(scene.steps) and scene.kind == "played" or passes < len(scene.steps):
        bad.append(f"{len(scene.steps)} passes, the game's {passes}")
    off = sorted(run.fog_off())
    if off != sorted(n for n, _ in scene.fogoff):
        bad.append(f"out of the fog: the port's {scene.fogoff}, the game's {off}")
    if [b[:2] for b in scene.banner] != sorted(set(names)):
        bad.append(f"the skill's name: the port's {scene.banner}, the game's {sorted(set(names))}")
    return scene, passes, bad, first


def probe(*args):
    p = subprocess.run([EXAMPLE, ISO, *args], stdout=subprocess.PIPE, text=True, check=True, cwd=ROOT)
    return parse(p.stdout)


@unittest.skipUnless(os.path.exists(ELF) and os.path.exists(ISO), "disc not extracted")
@unittest.skipUnless(shutil.which("cargo"), "no cargo")
class StreamTasks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        subprocess.run(["cargo", "build", "--quiet", "--release", "-p", "piney-stream", "--example", "task_probe"],
                       check=True, cwd=ROOT)

    def test_every_task(self):
        only = os.environ.get("PINEY_TASKS")
        scenes = probe(*(["--only", only] if only else []))
        self.assertTrue(scenes)
        bad, passes = [], 0
        with concurrent.futures.ProcessPoolExecutor(WORKERS) as pool:
            for scene, n, diff, first in pool.map(compare, scenes):
                passes += n
                if diff:
                    bad.append((scene, diff, first))
        for scene, diff, first in bad:
            print(f"stream {scene.stream} {scene.stem} ({scene.kind}):", *diff[:6], sep="\n  ")
        # The first bad scenes' primitives, the port's beside the game's.
        for scene, _, first in [b for b in bad if b[2]][:3]:
            again = [s for s in probe("--only", scene.stem, "--full") if s.kind == scene.kind]
            k, lines = first
            port = again[0].steps[k][2] if again else []
            print(f"{scene.stem} step {k}:")
            print(*list(difflib.unified_diff(port, lines, "port", "game", lineterm="", n=0))[:12], sep="\n")
        print(f"{len(scenes)} scenes, {passes} passes, {len(bad)} scenes differ")
        self.assertEqual([(s.stream, s.stem, s.kind) for s, *_ in bad], [])


if __name__ == "__main__":
    unittest.main()
