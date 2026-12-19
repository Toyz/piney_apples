---
number: 672
title: piney-fieldui: one MenuDef table, the menus' shared helpers on MenuCtrl, one MenuTail
date: 2026-12-19
area: ui, build, test
files: crates/piney-fieldui/src/menus/mod.rs, crates/piney-fieldui/src/ctrl.rs, crates/piney-fieldui/src/talk.rs
started: 2026-12-19T15:58:44-07:00
took: 18m
---

# 672. piney-fieldui: one MenuDef table, the menus' shared helpers on MenuCtrl, one MenuTail

piney-fieldui's menus are now one table. Before, `menus::handler` matched on `CheckMenuType()` and `exception_disp` matched on `m.menu`, in parallel. Now `menus::MENUS` holds one `MenuDef` a menu: its numbers, its handler, and its `ExceptionDisp` page. Menu 84's double run is a flag on its row, not a block in a match arm. What every menu wrote for itself is now `MenuCtrl`'s and `Ctx`'s, and the pages' tails are one `MenuTail` trait. This closes the clean-up's fieldui item and piney-fieldui's part of the module-tree item: `menus/` was already the tree ([[669]], [[670]], [[671]] did the others).

## The table

```rust
pub struct MenuDef { ids: &'static [i16], run: Handler, twice: bool, disp: Option<Disp> }
```

88 rows, built with `MenuDef::new(&[57], gate::random_menu).disp(gate::new_menu_disp)`. The merchant's three numbers keep their `bool` as closures (`|m, x| merchant::merchant_menu(m, x, true)` for 24, `false` for 25 and 26). 84 is `.twice()`: its case in `ccThMenu`'s jump table (gcmn 0x006e0300) has no break, so `ItemBoxMenuT` runs once more as 85's case and the second answer counts. A `LazyLock` indexes the rows by number (0..92) once and asserts that no number appears twice. `MenuDef::of(t)` serves both `handler` (with the old order: the change check, `use_instead`, -1, then the def or `unported`) and `exception_disp`.

A one-off test was generated from HEAD's two matches, each arm turned into a fn pointer. It compared them with the table for menu numbers -5..200: 88 handlers and every page by `std::ptr::fn_addr_eq`, `twice` on 84 alone, and the merchant's numbers present. It passed and was deleted.

## What the menus shared

| was | copies | now |
| --- | --- | --- |
| `fn idx(m) { m.list_at(m.menu) }` | 21 | `MenuCtrl::cur` |
| `fn cursors(m)` / `init_cursors(m)`: both cursors' `init(true)` | 8, plus inline pairs | `MenuCtrl::init_cursors` (was `cursors_init`) |
| `fn back(m)`: back to the list's `prev` | 5, plus fountain's `back(m, prev)` | `MenuCtrl::back_to_list`, `back_to_prev` |
| `fn pushed_key(x)`: cancel or OK with its sound | 7 | `Ctx::pushed_key` |
| `talk::msg_check(m, x) != 0` | 7 calls | `MenuCtrl::msg_check(x) -> bool` |
| `let names = x.save.names(); m.msg.open_info(.., &names)` | 58 calls, 49 `let`s | `MenuCtrl::open_info(x, ..)`, `change_info` |

Two `info` wrappers that only forwarded (party_menus, registry) went. The rest each shape their own lines (gate's position, fountain's voice), so they stay as thin callers of `open_info` / `change_info`. `x.save.names()` is now read at the call instead of a few lines before it; nothing between the two wrote the names.

## The tails

`talk::Tail` and `talk::Then` each listed the same seven pages (Tail also had Registry) and dispatched them by hand: two parallel matches of their own. Now `talk::PageTail` holds the eight pages once, with a `From` for each page's `Tail`. `Tail` is `Closed { woke, then } | Page(PageTail)`, and `Then` is `Nothing | MsgClose | Page(PageTail)`. Pages build theirs with `Then::page(..)` and `talk::Tail::page(..)`. Each page module's `pub fn tail(m, t, x)` became `impl MenuTail for Tail { fn run(self, m, x) }`, with the same body. `PageTail::run` is the one dispatch, and `talk::tail` runs `Closed`'s part and then the page's. flag_race, leave and personal keep tails of other shapes (no return, or a `Cont` in), outside this family. The enums' serde shape changed. That is safe: a save state records the build that wrote it and is refused by any other.

## Checks

- `cargo clippy --workspace --all-targets` is clean. The fieldui diff is 895 lines in, 1,096 out, over 32 files.
- `cargo test -p piney-fieldui`: 22 + 12 pass.
- On all four volumes, all OK: tools/test_fieldui_rs.py (75 tests), test_fieldui_option_rs (12), test_fieldui_personal_rs (17), test_fieldui_shop_rs (34), test_fieldui_talk_rs (48), test_fieldui_trade_rs (11), test_chat_msg_rs (2) and test_save_init_rs (7). Every skip is per volume and was there before. test_fieldui_rs's five tutorial tests run only on Infection, the one volume with lesson events (`evMsgTblM1`), and pass there; they are the menus 75-85, with 84's double run. Its other five skips on Infection are Mutation-on books and the bracelet.

**Still unknown:** nothing
