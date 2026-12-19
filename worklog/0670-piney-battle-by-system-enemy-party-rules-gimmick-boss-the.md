---
number: 670
title: piney-battle by system: enemy, party, rules, gimmick, boss; the boss rows in the registry
date: 2026-12-19
area: battle, build, test
files: crates/piney-battle/src/lib.rs, crates/piney-battle/src/boss/defs.rs, crates/piney-battle/src/boss/mod.rs
started: 2026-12-19T14:50:37-07:00
took: 36m
---

# 670. piney-battle by system: enemy, party, rules, gimmick, boss; the boss rows in the registry

piney-battle's `src/` root went from 42 files and one folder to 12 files and five folders, one per system. The last two hand-written per-code matches over the bosses became fields of the `BossDef` registry that already stood for `bossFunc`. This is piney-battle's part of the clean-up's module-tree item, after piney-effect's [[669]] and piney-world's [[521]].

## The tree

`git mv`, so every file keeps its history:

| folder | what | modules |
| --- | --- | --- |
| `enemy/` | `ccEnemy` and the entry control | `ai` (was enemy_ai), `motion` (enemy_motion), `entry`, `races`, `blocks`, `breath`, `weapon` |
| `party/` | Kite and the members | `kite`, `ride`, `fellow`, `ai` (party_ai), `chat` (party_chat), `motion` (party_motion), `ai_move`, `follow`, `navi`, `frame` |
| `rules/` | common.cpp, skill.cpp, useitem.cpp | `affect`, `damage`, `skill`, `flow`, `item`, `exp`, `drain`, `spring`, `restock` |
| `gimmick/` | the dungeon's objects | `mod.rs` (was gimmick.rs), `gimetc`, `prim` |
| `boss/` | `ccBoss` and its classes | `mod.rs` (was boss.rs); the boss modules were already here |

The shared core stays at the root: `tables`, `param`, `chara`, `scene`, `event`, `evparty`, `marker`, `camera`, `world`, `geom`, `rand`, `lib`. Five modules lost their prefix inside their folder. A file that took one with `use crate::enemy_ai::{self, ..}` now names its sibling bare (`ai::`) inside the folder. Outside it, the import becomes `use piney_battle::enemy::{self, ai::{..}}` with `enemy::ai::` at the uses, so `enemy::ai` and `party::ai` never meet as a bare `ai`. piney-world's combat/mod.rs needs both. One script rewrote `crate::` and `piney_battle::` paths, brace groups included, across the workspace (198 files), plus the path mentions in docs/, tools' docstrings, UNKNOWNS.md and BUGS.md. Worklog entries were left as written. battle_probe keeps its own `enemy_ai`, `enemy_motion` and `party_ai` command modules. Bare names there were rewritten only in the files that bind the library's module, because main.rs's `enemy_ai::handle` is the probe's. docs/engine/battle.md's port table and frame order now give the new paths.

## The boss registry

`defs::BOSSES` was already `bossFunc` as data: one `BossDef` a code, with its class, look, `make`, systems and steps. Two matches outside it were left:

- `Boss::own_row` returned the code, or for Corbenik's later forms a row picked by `std::ptr::eq` against two defs.
- `fight_rows(code)` matched on the code for the `bossTbl` rows a fight reads (piney-codex's sources use them).

`BossDef` now has `row: Option<usize>` and `rows: &'static [usize]`, written in each def from the boss modules' constants. Innis's images' row 10 was a literal in `Slave::new`; it is now `innis::SLAVE_ROW`, beside a new `innis::ROW`. Kyvia's come from `Fight::rows`, now a `const fn` returning `[usize; 7]` (with `Fight::row` and `gomora::row` const), so `&kyvia::Fight::Second.rows()` stands in a static. `own_row` is `self.def.row`, and `fight_rows` is `BossDef::of(code).map_or(&[], |d| d.rows)`. `Fight::of_code` stays for battle_probe.

`row` keeps what `own_row` returned. Kyvia's third fight is row 14, its code, which the events name it by, though its constructor reads row 13's param (QUA gcmn 0x003d0bec, `Fight::row`). The field's doc says so.

A one-off test kept the two old matches and compared them with the fields: `fight_rows` for codes -4..40, and `row` for every def in `ALL`. It passed and was deleted. `each_code_one_def` now also holds that a code's `row` is its code, that its `rows` are not empty, and that no other def has rows. While there, `quake_on`'s doc comment, which had slid onto `fight_rows`, went back on `quake_on`.

## Checks

- `cargo clippy --workspace --all-targets` is clean.
- `cargo doc` on piney-battle and its users has no broken link naming a moved module. Two links the rewrite broke were fixed: races's `ai::init_enemy`, and piney-world dust.rs's `piney_battle::enemy::motion::Call::DustCtrl`. piney-battle's 13 older broken links (`Boss::pending`, `main` and the like) are untouched.
- `cargo test -p piney-battle -p piney-codex`: 163, 5 and 22 pass.
- The harnesses for every battle_probe file the rewrite touched and for each behaviour-adjacent piece, on all four volumes: tools/test_battle_enemy_ai_rs.py (4 tests), test_battle_enemy_motion_rs (5), test_battle_spawn_rs (6), test_battle_kite_rs (5), test_battle_party_ai_rs (7). Also test_battle_innis_rs (2, Mutation; it skips the other three) and test_battle_kyvia_rs (4, Mutation to Quarantine). All OK. The other 17 battle harnesses' code moved without a change but its paths; the workspace build is the check for those.

**Still unknown:** nothing
