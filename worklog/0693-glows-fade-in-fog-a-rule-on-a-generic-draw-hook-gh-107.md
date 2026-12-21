---
number: 693
title: Glows fade in fog: a rule on a generic Draw hook (GH 107)
date: 2026-12-21
area: render, build, ui
files: crates/piney-rules/src/bundled/glows_fade.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/action.rs, crates/piney-gs/src/lib.rs, crates/piney-game/src/session/settings.rs
started: 2026-12-21T10:04:21-07:00
took: 16m
---

# 693. Glows fade in fog: a rule on a generic Draw hook (GH 107)

Net Slum's lamp squares (GH 107) are the PS2's own drawing ([[691]]), so the fix is a rule: **Glows fade in fog** (`glows_fade`, off by default) on a new generic hook, `Draw`, whose action `Look` changes how the port draws. With the rule off the frames are the GS's: Outbreak's Net Slum shots (`town_shots`, town 4) are byte-identical to the goldens of 690. With it on, the lamps' squares are gone.

![rule off: the far lamp's square](0693-glows-fade-in-fog-a-rule-on-a-generic-draw-hook-gh-107/net-slum-rule-off.png)
![rule on: the lamp fades into the fog](0693-glows-fade-in-fog-a-rule-on-a-generic-draw-hook-gh-107/net-slum-rule-on.png)

## The hook and the action

`Hook::Draw(Draw { stage })` asks how the frames are drawn. `Session::ask_looks` raises it on the first frame of each stage (title, desktop, top page, The World), and again on the first frame after the rules change. The answer is kept until the next ask. When no rule listens, it builds no view, so a run with no rule on is unchanged (`no_rule_on_plays_as_main` passes).

`Action::Look(Look)` is the answer, and `Look::GlowsFade` is the first look. The session keeps the looks as `piney_draw::Looks`, and `Mode::looks` hands them out. lib.rs passes them to the GS after each step (`Gs::set_looks`), in the window and headless alike.

## What the GS does with it

For a primitive with PRIM.FGE whose blend is additive (`(Cs - 0) * C + Cd`, `convert::additive`: `Blend::ADD` and `ADD_FIX`), the GS uses black as FOGCOL. The fog stage `(Cs F + FOGCOL (0xff - F)) >> 8` then only scales the glow down with distance. The black border stays black, and adding black changes nothing.

Without the rule the border takes the fog colour (0x80c0f0 in Net Slum) and is added over the scene, which is the square. Other primitives are untouched: across the eight shots the pixels that differ all lie in the top 130 rows, where the lamps are.

## First tries, dropped

The first try put the looks on `piney_draw::Frame`. That broke `no_rule_on_plays_as_main`: its fixtures hash each frame's `Debug` text, so a new field changes every hash, even when it holds the default. The looks now live on the GS and the mode instead.

The try before that, a Display setting (`glow_fog`), was dropped in favour of a rule on a hook, as the user asked.

Tests:
- `glows_fade::the_draw_hook_asks_for_fading_glows_only_with_the_rule_on`
- piney-gs `a_fogged_glow_adds_the_fog_unless_glows_fade`
- `town_shots` takes `PINEY_RULES` lines for shots under a rule

**Still unknown:** nothing.
