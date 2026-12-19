---
number: 662
title: The launcher's Rules page: every rule from its manifest, one stored form for all of them
date: 2026-12-19
area: ui, build
files: crates/piney-launcher/src/app/rules_page.rs, crates/piney-launcher/src/options.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/lib.rs
---

# 662. The launcher's Rules page: every rule from its manifest, one stored form for all of them

Rules had a Gameplay row each (`no_cheese_dungeons`, `old_worlds_mail`,
mapped by `RULE_ROWS`), and a rule without one, Fortune Wire at hand
([[661]]), had only a hand-written `rule.fortune_wire = on` line. That does
not scale to the #87 backports or to mods, so the launcher now has a
**Rules** page between Saves and Settings (`--page rules`) built from
`piney_rules::all()`: per rule its manifest's name, its `about` as a
sentence and its switch, then a row per setting of its own (a switch for a
`Value::Bool`, a number Left and Right step for a `Value::Int`; no bundled
rule has one yet). A Reset to defaults shows while any rule is set. The rows
wait while a game runs, as the game's settings do, and a note says a change
takes effect when the next game starts (the game reads its rules at start;
the console's `rule` changes the running one).

## One stored form

Every rule now lives in `settings.toml` as `rule.ID = on|off` and
`rule.ID.SETTING = VALUE`, under a `# Rules` heading. The two rows left the
settings table (74 rows now) and `RULE_ROWS` went; `RULE_ALIASES` reads the
old names as their rules' lines, and the file's writer rewrites them so on
the next store, a later line of a name winning (so a 0.1.14 file with
`no_cheese_dungeons = true` keeps Dungeons remember on). `store_rules` writes
rule lines alone and keeps every other line. In the game `Settings::rules`
went: the run's rules are the file's rule lines, and the console's
`rule ID on|off` sets them for the run whatever the rule.

The Helba rule's manifest name became "Helba's mail" (the row's old label;
her mail's title stays "Old Worlds") and its line the row's old help.

Measured in the isolated nested KWin at 1280x800, scale 1, with a portable
copy whose `settings.toml` held `rule.fortune_wire = on`: the page shows the
three rules, Fortune Wire on, Reset to defaults present.

Also fixed: `console::tests::tab_completes_the_commands` had failed since
9a479a8e, which added the `minimap_scale` command without the test's list;
CI runs only the launcher's tests, so it went unseen.

Tests: `settings::tests::rule_lines_and_the_old_rows` (aliases read and
rewritten, the last line winning, `store_rules` setting and taking out, the
other settings kept), `options::tests::writes_the_games_file` (a switch
written, read back and reset), `rules_page::tests::every_rule_has_a_row_and_a_sentence`,
the page order in `app::tests`.

**Still unknown:** whether the Rules page needs a mods section of its own once rules load from files (plans/event-language.md), or the list is enough
