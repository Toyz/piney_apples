---
number: 657
title: Issue 3 was 10d3d88's faces: the Status portrait and the panel face are one menuFace, and the reporter's build predates the fix
date: 2026-12-11
area: ui, world, volumes, test
files: crates/piney-game/src/session/tests/town_return.rs, crates/piney-game/src/area.rs, crates/piney-fieldui/src/lib.rs, BUGS.md
supersedes: 312
resolves: 477.1
started: 2026-12-11T14:21:48-07:00
took: 7m
---

# 657. Issue 3 was 10d3d88's faces: the Status portrait and the panel face are one menuFace, and the reporter's build predates the fix

The missing portrait in the report was a member's `menuFace` left unset by
the town. 10d3d88 (2026-09-28 10:45) fixed it. [[312]] and [[477]] ruled
that fix out for two reasons, and both were wrong:
- They read the report as the Status page's "big face", not the party
  panel's face. In fact both are the same face.
- They took the build to be newer than the fix. It was older.

## One face, two draws

`StatusMenuDisp` (INF gcmn 0x005362d0) sends the page's slot's `menuFace`
sprite. The party panel sends the same sprite. Its face is set only by the
constructor's `ccCheckMenuFaceNameParty`, by `SetMenuFace` (0x00526940) and
by the Party menu's add.

The port works the same way. Every `Obj::MenuFace(slot)` reads
`face_tex[slot]` (piney-fieldui `render.rs`), and a face of -1 draws no
texture. That leaves the Status page's portrait frame empty, as in the
screenshot. Before 10d3d88, the town taking a party over from a field
(`Session` handing `spcs` to `WorldMode`) set only Kite's face, so every
member's slot read -1 back in town.

## The reporter's build

[[656]] works out the date: on issue 2, the reporter called the build
"Older version", and that issue was fixed by 6edf655 (09-28 11:13). The
public main began at 3fa1e9e0 (09-28 00:29). Inside that window, only two
commits set the members' faces in a town: 10d3d88 itself and b18f78ff
(10:50). Every earlier one draws the reporter's screen.

## Reproduced

- **At 10d3d88**, with its one-line fix undone (`w.world_mut().set_spcs`
  for `w.set_spcs`), 10d3d88's own `event_11_gate_out_keeps_blackrose`
  fails: "her menu face", -1 against 15. With the fix it passes.
- **On main**, the same fault was rebuilt by setting only Kite's face in a
  Root Town, in both places that set faces now (`AreaMode::enter` and
  `FieldUi::menu_task_started`). These tests fail:
  - `faces_come_back_from_a_field`: slot 1 -1 against 2
  - `the_status_portraits_come_back_from_a_field`: "15's face", -1. The
    portrait sprite is still sent, with no texture behind it.
  - `the_status_portraits_follow_the_slots`
  - the new `the_members_faces_come_back_on_every_volume`

## Every volume

The new test takes the event's party into a field and back to a town with
`town 0`, on INF 25, MUT 105, OUT 205 and QUA 305. On the rebuilt fault,
each volume came back with Orca's slot at -1. On main, every volume keeps
`[2, -1]`.

Each volume's `ccMenuCtrl` constructor calls `ccCheckMenuFaceNameParty`:

| volume | constructor's call | `ccCheckMenuFaceNameParty` |
| --- | --- | --- |
| INF gcmn | 0x0051c7fc | 0x0056a930 |
| MUT gcmn | 0x0053a944 | 0x0058fef0 |
| OUT gcmn | 0x00535c8c | 0x0058bfa0 |
| QUA gcmn | 0x0042859c | 0x0047e8e0 |

The MUT, OUT and QUA names are xfer `order` matches. The call from each
constructor (scan xrefs) confirms them.

No new fix was needed.

**Still unknown:** nothing. Main has held the fix since 10d3d88. The only
thing not checked is which exact commit the reporter built, among those
from 3fa1e9e0 to 152f1675; all of them behave the same here.
