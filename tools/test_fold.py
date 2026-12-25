#!/usr/bin/env python3
"""Tests for tools/fold.py on .hack//Infection (USA) and Japan's Vols. 1 and
2. Skipped where their executables are absent.
Run: python3 tools/test_fold.py"""

import os
import unittest

import fold
import volume


def there(*names):
    return all(os.path.exists(volume.paths(name)[0]) for name in names)


class TextTest(unittest.TestCase):
    def test_floats(self):
        for bits, plain, sure in ((0x3f800000, "1f", "1f"), (0x3c23d70a, None, "0.01f"), (0, None, "0f"),
                                  (0xc1200000, "-10f", "-10f"), (3, None, "4.2039e-45f")):
            self.assertEqual((fold.float_text(bits), fold.float_text(bits, True)), (plain, sure), hex(bits))

    def test_parameters(self):
        self.assertEqual(fold.parameters("SetMode__9ccBossCamFifPfP6ccChar"), (4, 1))
        self.assertEqual(fold.parameters("ccRandF__Ff"), (0, 1))
        self.assertEqual(fold.parameters("ccMenuInit__Fv"), (0, 0))
        self.assertIsNone(fold.parameters("sceVu0CopyVector"))

    def test_masks(self):
        self.assertEqual([fold.mask_field(m) for m in (1, 6, 5, 0, 0x80)], [(0, 1), (1, 2), None, None, (7, 1)])

    def test_what_a_compiler_chose_is_no_difference(self):
        old = ["  s0 = a1", ".12345:", "  if v0 == 3: goto .12345", "  f[sp + 0x58] = f0"]
        new = ["  s2 = a1", ".54321:", "  if v1 == 3: goto .54321", "  f[sp + 0x48] = f1"]
        self.assertEqual(fold.compare(old, new), [])
        new[2] = "  if v1 == 4: goto .54321"
        self.assertEqual([(gone, come) for _, gone, come in fold.compare(old, new)],
                         [(["if v0 == 3: goto .12345"], ["if v1 == 4: goto .54321"])])


@unittest.skipUnless(there("infection"), "needs work/infection/disc")
class InfectionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.disc = fold.Disc("infection", "gcmn")

    def test_members_flags_and_globals_have_their_names(self):
        lines = [x.strip() for x in self.disc.fold("ChatMessageOpenTreasureBox__4ccAIFv")]
        for line in ("v1 = this.bodyPtr.base.id",
                     "if !saveData.talkNum[1]: goto .92298",
                     "a1 = openTreasureBoxMessages[v1]",
                     "if this.manualSW: goto .922f4",
                     "ChatMessageModify__4ccAIFPcPcPcPc(this, a1, 0, 0, 0)",
                     "this.chatRequest = 1",
                     "sceVu0CopyVector(sp + 0x60, &this.bodyPtr.posP)",
                     "atan2f(; f[sp + 0x60], -f[sp + 0x64])"):
            self.assertIn(line, lines)

    def test_every_function_folds(self):
        count = 0
        for name in self.disc.functions:
            self.assertTrue(self.disc.fold(name), name)
            count += 1
        self.assertGreater(count, 2700)


@unittest.skipUnless(there("infection-jp", "mutation-jp"), "needs work/infection-jp and work/mutation-jp")
class JapanTest(unittest.TestCase):
    def test_a_class_that_moved_is_no_difference(self):
        """ccBoss01 lies 4 KB further on in Vol. 2; its own code is Vol. 1's
        but for the wandering, which asks the next point no more."""
        old, new = (fold.Disc(name, "gcmn") for name in ("infection-jp", "mutation-jp"))
        self.assertEqual(fold.compare(old.fold("Main__8ccBoss01Fv"), new.fold("Main__8ccBoss01Fv")), [])
        hunks = fold.compare(old.fold("OnThinkWander__8ccBoss01Fv"), new.fold("OnThinkWander__8ccBoss01Fv"))
        self.assertEqual([len(gone) + len(come) for _, gone, come in hunks], [6])


if __name__ == "__main__":
    unittest.main()
