#!/usr/bin/env python3
"""The desktop's applications whole, crates/piney-desktop beside the game's
own code run in tools/eemu.py: each screen built by its constructor, then its
main run frame by frame under random pads. After every frame the screen's
members, its sounds, and every text (ccKanji::Disp) and packet
(ccSprite::MakePacket) it drew must be the same, places and sizes to the bit.

  - the mailer (MailList_control::MainMailer, INF desktop 0x00408350): random
    inboxes of plain mails and mails that wait for a reply, read, answered,
    left and refused;
  - the wallpapers (Acces_control::MainAcces_control, 0x00403c40), the audio
    (Audio_control::MainAudio_control, 0x00405700) and the news
    (Web_control::MainWebNews, 0x0040d1d0): random lists unlocked, every
    choice made. The tasks that load a file are done by the next frame;
  - the windows that refuse a movie without Japanese voices (OUT desktop
    0x00416040, on Outbreak and Quarantine).

Now and then a menu is closing (`CheckMenuType` is not -1), when only the
tests that do not ask see the pad.

Skipped when the disc is not extracted or cargo is missing.
"""
import functools
import json
import os
import random
import shutil
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_save_init_rs  # noqa: E402
import volume  # noqa: E402  # PINEY_VOLUME's disc (volume.py)
from test_desktop_rs import ELF, ISO, ask, build  # noqa: E402

SYS, SAVE, EV, THIS, HEAP = 0x01800000, 0x01810000, 0x01830000, 0x01840000, 0x01900000
GAME, MENU, LAYER, TSCB = 0x01850000, 0x01851000, 0x01852000, 0x01853000
OK, CANCEL = (0x20, 0x40) if volume.JAPAN else (0x40, 0x20)
UP, DOWN = 0x1000, 0x4000
FRAMES = 700


def pads(rng, frames=FRAMES):
    """Held keys as ccPad reports them (direct, push, unpush, repeat), and
    whether no menu is in the way."""
    out, held = [], 0
    while len(out) < frames:
        key = rng.choice([0, OK, OK, OK, CANCEL, UP, DOWN, DOWN])
        for _ in range(rng.choice([1, 2, 3, 3, 8, 20] if key & (OK | CANCEL) else [1, 2, 4, 12, 45])):
            out.append((key, key & ~held, held & ~key, key, int(rng.random() > 0.08)))
            held = key
    return out[:frames]


def strchr(m, s, c, *_):
    """The library's own is MMI code eemu does not run."""
    while m.load(s, 1) not in (c & 0xFF, 0):
        s += 1
    return s if m.load(s, 1) == c & 0xFF else 0


class PastItsArray(Exception):
    """The game drew a text from beyond an array it made: whatever the heap
    holds there, so there is nothing to compare from here on (Japan's Vol. 1
    shows a long reply over the text of a shorter one)."""


class Screen:
    """An application of the desktop in eemu. `log` is the frame's draws and
    sounds, as the probe prints them."""

    CLASS = MAIN = None
    STATE = ()

    def __init__(self, p):
        from eemu import run_ctors
        self.p = p
        self.m = m = run_ctors(p)
        self.heap = HEAP
        self.log = []
        self.free = True
        g = lambda n: p.symbol_named(n).value  # noqa: E731
        for n, v in (("saveData", SAVE - 0x8000), ("ccSys", SYS), ("eventMng", EV), ("game", GAME), ("dtMenu", MENU)):
            m.store(g(n), 4, v)
        m.store(SYS, 4, 1)  # frameRate
        m.store(MENU + 6, 2, 0xffff)  # openReqNum: no menu asked for
        test_save_init_rs.place_save(m, SAVE - 0x8000, test_save_init_rs.fresh_slot(ELF), ELF)
        zero = lambda mm, *a: 0  # noqa: E731
        first = lambda mm, a0, *a: a0  # noqa: E731
        hooks = {
            "ccSeOn__Fi": lambda mm, a0, *a: self.log.append(["se", a0]) or 0,
            "__nw__FUi": self.alloc, "__nwa__FUi": self.alloc, "__dl__FPv": zero, "__dla__FPv": zero,
            "__construct_new_array": self.array, "__destroy_new_array": zero,
            "__ct__16ccDrawPacketCtrlFv": first, "Init__7ccLayerFsP6ccView": zero, "SetFrame__6ccViewFffffffff": zero,
            "SetTex__8ccSpriteFPcPci": zero, "__ct__6ccMaskFii": self.mask_init, "Init__7ccKanjiFii": self.kanji_init, "SendPacket__8ccSpriteFv": zero,
            "CheckMenuType__8ccDtMenuFv": lambda mm, *a: 0xffffffff if self.free else 12,
            "GetFrameRate__8ccSystemFv": lambda mm, *a: 1,
            "strchr": strchr, "__dt__5ccAnmFv": zero, "__dt__7ccClumpFv": zero,
            "Disp__7ccKanjiFPciff": self.disp, "MakePacket__8ccSpriteFii": self.packet,
        }
        hooks.update(self.hooks())
        for n, f in hooks.items():
            m.hooks[self.at(n)] = f

    def hooks(self):
        return {}

    def at(self, name):
        s = self.p.symbol_named(name)
        assert s is not None, name
        return s.value

    def alloc(self, m, n, *_):
        a = self.heap
        self.heap += (n + 31) & ~15
        m.mem[a:a + n] = bytes(n)
        return a

    def array(self, m, block, ctor, dtor, size, *_):
        """operator new[]'s kanji, as their constructor leaves them."""
        at = block + 16
        for k in range(m.r[8] & 0xffffffff):
            self.kanji_init(m, at + size * k)
        return at

    def mask_init(self, m, k, *_):
        self.white(m, k)
        return k

    def room(self, name, *callers):
        """A vector with room for every item, so the game never reallocates;
        its inserts are done here."""
        at = THIS + self.off(self.member(name))
        self.m.store(at, 4, 1024)
        self.m.store(at + 8, 4, self.alloc(self.m, 4096))
        for caller in callers:
            for va in volume.vector_inserts(caller, "desktop"):
                self.m.hooks[va] = self.insert

    @staticmethod
    def insert(m, vec, pos, n, valp):
        size, dat = m.load(vec + 4, 4), m.load(vec + 8, 4)
        items = [m.load(dat + 4 * k, 4) for k in range(size)]
        at = (pos - dat) // 4
        items[at:at] = [m.load(valp, 4)] * n
        for k, v in enumerate(items):
            m.store(dat + 4 * k, 4, v)
        m.store(vec + 4, 4, len(items))
        return pos

    @staticmethod
    def white(m, sprite):
        for i in range(4):
            m.store(sprite + 0x68 + 4 * i, 4, 0x80)

    def kanji_init(self, m, k, *_):
        """White, textured (1), with the drop shadow (0x10)."""
        self.white(m, k)
        m.store(k + 4, 4, 0x11)
        return 0

    def disp(self, m, k, text, count, *_):
        from eemu import _cstr
        if text < 0x1000:
            raise PastItsArray
        shadow = m.load(k + 4, 4) >> 4 & 1
        self.log.append(["text", _cstr(m, text).hex(), count - (1 << 32) if count >> 31 else count,
                         m.load(k + 0x40, 4), m.load(k + 0x44, 4),
                         [m.load(k + 0x68 + 4 * i, 1) for i in range(4)], shadow])
        return 0

    def packet(self, m, s, code, *_):
        self.log.append(["pkt", code, [m.load(s + o, 4) for o in (0x40, 0x44, 0x48, 0x4c, 0x34, 0x38)],
                         [m.load(s + o, 4, True) for o in (0x58, 0x5c, 0x60, 0x50, 0x54)], m.load(s + 0x74, 1)])
        return 0

    def member(self, name):
        return volume.classes(volume.INF_ELF)[self.CLASS][1][name]

    def state(self):
        out = []
        for name, size in self.STATE:
            try:
                out.append(self.m.load(THIS + self.off(self.member(name)), size, True))
            except KeyError:
                out.append(None)  # this disc's class has no such member
        return out

    def off(self, inf_off):
        return volume.member(self.CLASS, inf_off)

    def frame(self, n, pad):
        *keys, self.free = pad
        for o, v in zip((0x2cc, 0x2d0, 0x2d4, 0x2d8), keys, strict=True):
            self.m.store(SYS + o, 4, v)
        self.m.store(SYS + 0x358, 4, n)
        self.log = []
        r = self.m.call(self.at(self.MAIN), [THIS])
        return {"r": r - (1 << 32) if r >> 31 else r, "st": self.state(), "draws": self.log}


class Mailer(Screen):
    CLASS, MAIN = "MailList_control", "MainMailer__16MailList_controlFv"
    STATE = (("MailMode", 4), ("preMode", 4), ("ResubMode", 4), ("ResMode", 4), ("PreResMode", 4), ("PrePos", 4),
             ("RePos", 4), ("PreResPos", 4), ("ResNo", 4), ("checkNo", 4), ("lock", 4), ("alpha", 4), ("mailNO", 4),
             ("MinMax", 4), ("reflg", 4), ("pushflg", 4), ("pushcnt", 4), ("RepeatCount", 2), ("NewMailNum", 2))

    def __init__(self, p, parody, order, states):
        super().__init__(p)
        m = self.m
        save = SAVE - 0x8000
        for i in range(512):
            m.store(save + 0x2264 + i, 1, 0)
            m.store(save + 0x2464 + 2 * i, 2, 0xffff)
        for i, (n, st) in enumerate(zip(order, states)):
            m.store(save + 0x2464 + 2 * i, 2, n)
            m.store(save + 0x2264 + n, 1, st)
        m.store(save + 0x842b, 1, parody)
        m.call(self.at("__ct__16MailList_controlFv"), [THIS])
        # The desktop's mask, as SetBack hands it over.
        mask = self.mask_init(m, self.alloc(m, 0x100))
        m.store(THIS + self.off(self.member("mask")), 4, mask)
        self.room("maillist", "AddMailList__16MailList_controlFv")
        m.call(self.at("AddMailList__16MailList_controlFv"), [THIS])

    def off(self, inf_off):
        return volume.mail_at(inf_off)

    def hooks(self):
        return {"SetPhot__16MailList_controlFv": self.set_phot,
                "SetResPhot__16MailList_controlFv": self.set_res_phot}

    def set_phot(self, m, *_):
        lst = m.load(THIS + self.off(self.member("maillist")) + 8, 4)
        mail = m.load(lst + 4 * m.load(THIS + self.off(self.member("mailNO")), 4), 4)
        return self.set_res_phot(m, photo=m.load(mail + 0x14, 4, True))

    def set_res_phot(self, m, *_, photo=0):
        """NowPhot would be the photo's clump; here its number, from 1."""
        m.store(THIS + self.off(self.member("NowPhot")), 4, photo + 1)
        return 0

    def state(self):
        return super().state() + [self.m.load(THIS + self.off(self.member("NowPhot")), 4) - 1]


class Other(Screen):
    """An application on a new save with some bytes set. Its loading tasks
    are done a frame after they start."""

    CTOR = ""

    def __init__(self, p, pokes):
        super().__init__(p)
        for at, v in pokes:
            self.m.store(SAVE - 0x8000 + at, 1, v)
        self.m.call(self.at(self.CTOR), [THIS])
        self.enter()

    def enter(self):
        raise NotImplementedError

    def hooks(self):
        zero = lambda mm, *a: 0  # noqa: E731
        return {n: zero for n in ("GetCCSAdrs__8ccStreamFPCc", "SetAnm__5ccAnmFP8ccStreamPcUi",
                                  "_AnimateForward__5ccAnmFUi", "ccDeleteThread__FP6ccTscb",
                                  "ccFileListDeleteOne__FP10ccFileList", "__dt__6ccMaskFv", "__dt__7ccLayerFv",
                                  "ccCheckThreadMovingName__FPc", "ccSleepAllThread__Fv", "ccWakeAllThread__Fv",
                                  "SetFrameRate__8ccSystemFi", "EntryFlash__8ccScFadeFiiffff",
                                  "EntryFlash3__8ccScFadeFiiiiffff", "CheckPhantomWall__13Acces_controlFP8WallData")
                if self.p.symbol_named(n)} | {"__ct__5ccAnmFv": lambda mm, a0, *a: a0, "ccStartThread__FPFPv_vii": lambda mm, *a: TSCB}

    def frame(self, n, pad):
        for at in (0x14, 0x18):  # param[0] and [1]: whichever says it is done
            self.m.store(TSCB + at, 4, 1)
        return super().frame(n, pad)

    def save(self, at):
        return self.m.load(SAVE - 0x8000 + at, 1)


class Walls(Other):
    CLASS, MAIN = "Acces_control", "MainAcces_control__13Acces_controlFv"
    CTOR = "__ct__13Acces_controlFv"
    STATE = (("pushflg", 4), ("pushcnt", 4), ("listNO", 4), ("Accesmode", 4), ("wallProccess", 4), ("ChangeFlg", 4),
             ("MinMax", 4), ("KillFlg", 4), ("RepeatCount", 2))

    def enter(self):
        self.room("wallList", "AddWallList__13Acces_controlFv")
        self.m.call(self.at("AddWallList__13Acces_controlFv"), [THIS])
        up = self.at("WallTbl") + 0x18 * self.save(0x2236)
        self.m.call(self.at("ControlDataSet__13Acces_controlFP7ccLayerP5ccAnmP8WallData"),
                    [THIS, LAYER, LAYER + 0x100, up])

    def state(self):
        up = self.m.load(THIS + self.off(self.member("OldWall")), 4)
        return super().state() + [(up - self.at("WallTbl")) // 0x18, self.save(0x2236)]


class Music(Other):
    CLASS, MAIN = "Audio_control", "MainAudio_control__13Audio_controlFv"
    CTOR = "__ct__13Audio_controlFv"
    STATE = (("pushflg", 4), ("pushcnt", 4), ("ClearFlg", 4), ("listNO", 4), ("Accesmode", 4), ("MinMax", 4),
             ("KillFlg", 1), ("NowNum", 4), ("PreviewCount", 4), ("RepeatCount", 2), ("AccsMode", 4), ("loadFlag", 1))

    def hooks(self):
        return super().hooks() | {
            "ccSndMoviePlayer__Fii": self.movie_player, "SimplePlayStream__13Audio_controlFi": self.play_stream,
            "ccStartThread__FPFPv_vii": self.start}

    def start(self, m, entry, priority, *_):
        """Priority 2 is the refusal's; it asks for the fade menu, which
        `dtMenu` has taken by the next frame."""
        self.refused |= priority == 2
        return TSCB

    def frame(self, n, pad):
        self.m.store(MENU + 6, 2, 0xffff)
        self.refused = False
        return super().frame(n, pad)

    def movie_player(self, m, on, bgm, *_):
        self.bgm = bgm
        return 0

    def play_stream(self, m, this, stream, *_):
        self.log.append(["movie", stream, self.bgm])
        return 0

    def enter(self):
        self.room("WaveList", "AddWaveList__13Audio_controlFv")
        self.room("StrList", "AddStrList__13Audio_controlFv")
        self.room("StrNumList")
        self.m.call(self.at("AddWaveList__13Audio_controlFv"), [THIS])
        self.m.call(self.at("AddStrList__13Audio_controlFv"), [THIS])
        self.m.call(self.at("ControlDataSet__13Audio_controlFP7ccLayer"), [THIS, LAYER])

    def state(self):
        return super().state() + [self.save(0x2237), int(self.refused)]


class Refusal(Screen):
    """The task that refuses a movie, its windows closed on the frames
    given: when each opened with what, and when it ended."""

    def __init__(self, p, closes):
        super().__init__(p)
        self.closes, self.now, self.shown, self.ended = closes, 0, [], None
        end = volume.span("StartStream__13Audio_controlFv", "desktop")[1]
        self.m.call(end + 15 & ~15, [TSCB])
        self.told = self.m.load(MENU + 0x10, 2)

    def hooks(self):
        return {"Breath__6ccTscbFi": self.breath, "ChangeInfo__9ccMessageFPcPcPcPcii": self.info,
                "Check__9ccMessageFi": lambda m, *a: int(self.now in self.closes),
                "Close__9ccMessageFv": lambda m, *a: self.log.append(["close", self.now]) or 0,
                "ccDeleteThread__FP6ccTscb": self.end}

    def breath(self, m, task, n, *_):
        self.now += n
        assert self.now < 10000, "a window never closed"
        return 0

    def info(self, m, this, *lines):
        from eemu import _cstr
        lines = [*lines[:3], m.r[8] & 0xffffffff]
        self.shown.append([self.now, [_cstr(m, a).hex() if a else None for a in lines]])
        return 0

    def end(self, m, *_):
        self.ended = self.now
        return 0


class Headlines(Other):
    CLASS, MAIN = "Web_control", "MainWebNews__11Web_controlFv"
    CTOR = "__ct__11Web_controlFv"
    STATE = (("Webmode", 4), ("pushflg", 4), ("pushcnt", 4), ("listNO", 4), ("Hi", 4), ("PreMode", 4), ("MinMax", 4),
             ("KillFlg", 1), ("subkill", 1), ("NewWebNum", 4), ("HtmlProccess", 4), ("RepeatCount", 2))

    def enter(self):
        self.room("htmllist", "AddHtmlList__11Web_controlFv")
        self.m.call(self.at("AddHtmlList__11Web_controlFv"), [THIS])
        self.m.call(self.at("SetData__11Web_controlFP8ccStreamP7ccLayer"), [THIS, LAYER + 0x100, LAYER])

    def state(self):
        return super().state() + [sum(self.save(0x2864 + i) == 3 for i in range(128))]


@unittest.skipUnless(os.path.exists(ELF) and os.path.exists(ISO) and shutil.which("cargo"),
                     "needs the extracted disc and cargo")
class AppsAgainstGame(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from image import Program
        build()
        cls.p = Program(ELF, "desktop")

    def setUp(self):
        self.seen = set()

    def compare(self, screen, request, keys, what):
        """Every frame of `keys` on both, leaving (-1) and coming back too;
        `seen` gathers what the main returned."""
        got = ask([request] + ["pad %d %d %d %d %d" % k for k in keys] + ["end"])
        for g in got:
            g["draws"] = [["se", volume.own_se(e[1])] if e[0] == "se" else e for e in g["draws"]]
        for f, (k, g) in enumerate(zip(keys, got)):
            try:
                want = screen.frame(f, k)
            except PastItsArray:
                return f
            got_st = [b if a is not None else None for a, b in zip(want["st"], g["st"], strict=True)]
            self.assertEqual(want["st"], got_st, f"{what} frame {f}: members")
            self.seen.add(want["r"])
            self.assertEqual(want["r"], g["r"], f"{what} frame {f}: return")
            for kind in ("se", "text", "pkt", "movie"):
                self.assertEqual([x for x in want["draws"] if x[0] == kind], [x for x in g["draws"] if x[0] == kind],
                                 f"{what} frame {f}: {kind}")
        return len(keys)

    @functools.lru_cache
    def replies(self, parody):
        """Mail numbers of the table that wait for a reply, and the rest."""
        tbl = self.p.symbol_named("MailTblp" if parody else "MailTbl").value
        start, end = volume.span("AddMailList__16MailList_controlFv", "desktop")
        n = next(w & 0xffff for w in (self.p.u32(a) for a in range(start, end, 4))
                 if w >> 26 == 0x0a and (w & 0xffff) > 100)
        ask_for = [k for k in range(n) if self.p.u32(tbl + 0x48 * k + 4) == 1]
        return ask_for, [k for k in range(n) if k not in set(ask_for)]

    def test_mailer(self):
        rng = random.Random(41)
        ran = 0
        for trial in range(int(os.environ.get("TRIALS", "8"))):
            parody = trial % 4 == 3
            reply, plain = self.replies(parody)
            order = rng.sample(reply, min(len(reply), 5)) + rng.sample(plain, 3 if trial % 2 else 14)
            rng.shuffle(order)
            states = [rng.choice([1, 2, 2, 2, 3]) for _ in order]
            keys = pads(rng)
            req = f"appmail {int(parody)} {' '.join(map(str, order))} ; {' '.join(map(str, states))}"
            ran += self.compare(Mailer(self.p, int(parody), order, states), req, keys, f"mailer {trial}")
        self.assertGreater(ran, 1000)

    def run_other(self, screen, app, pokes, seed, modes):
        """Trials of an application on saves that `pokes(rng)` fills, which
        must have been in each of `modes`."""
        rng = random.Random(seed)
        ran = 0
        for trial in range(int(os.environ.get("TRIALS", "6"))):
            with_bytes = pokes(rng, trial)
            req = " ".join(["apprun", app] + [f"{a} {v}" for a, v in with_bytes])
            ran += self.compare(screen(self.p, with_bytes), req, pads(rng), f"{app} {trial}")
        self.assertGreater(ran, 1000)
        self.assertLessEqual(modes, self.seen)

    def test_wallpapers(self):
        self.run_other(Walls, "acces", lambda rng, trial: [
            (0x2238 + i, rng.randrange(256) & rng.randrange(256)) for i in range(12)], 43, {1, 3, -1})

    def test_audio(self):
        self.run_other(Music, "audio", lambda rng, trial: [
            (0x2244 + i, rng.randrange(256) & rng.randrange(256)) for i in range(32)] + [
            (0x842a, rng.randrange(5)), (0x842b, int(trial % 3 == 2)), (0x842c, trial % 2)], 47, {1, 2, 4, 5, 6, -1})

    @unittest.skipUnless(not volume.JAPAN and volume.NAME in ("outbreak", "quarantine"), "only Outbreak and Quarantine refuse a movie")
    def test_refusal(self):
        for seed in range(6):
            rng = random.Random(seed)
            got = ask(["refusal"] + ["push %d" % rng.choice([0, 0, OK, CANCEL]) for _ in range(400)] + ["end"])[0]
            turns = [f for f in range(1, len(got)) if got[f][2] != got[f - 1][2]] + [len(got) - 1]
            want = Refusal(self.p, turns)
            self.assertEqual(want.log, [["se", 16], ["close", turns[-1]]])
            self.assertEqual([f for f, (_, _, _, se) in enumerate(got) if 16 in se], [0])
            self.assertEqual(want.shown, [[f, got[f][2]] for f in [0] + turns[:-1]])
            self.assertEqual(want.ended, turns[-1])
            self.assertEqual([want.told, *got[-1][:2]], [1, False, True])
            self.assertEqual({g[1] for g in got[:-1]}, {False})

    def test_news(self):
        self.run_other(Headlines, "news", lambda rng, trial: [
            (0x2864 + i, rng.choice([0, 1, 1, 3])) for i in range(128)], 53, {1, 2, 3, 4, -1})


if __name__ == "__main__":
    unittest.main()
