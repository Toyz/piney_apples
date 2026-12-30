---
number: 884
title: The D-Bus library's two advisories
date: 2026-12-29
area: build
files: Cargo.lock
started: 2026-12-29T16:26:08-07:00
took: 48m
---

# 884. The D-Bus library's two advisories

`cargo deny check` was clean at one in the afternoon and failed at four, with the same lock file: two
advisories had come out, both for the library the launcher's window layer talks to the Linux desktop
with.

- **RUSTSEC-2026-0740**, `zbus` up to 5.19.1 and 6.9.0: a single message on the bus can end a program's
  connection or make it use up to 3 GiB of memory.
- **RUSTSEC-2026-0741**, `zvariant` 5.0.0 to 5.15.1, under `zbus` 5: untrusted data can use up memory
  or cause a panic.

Only the launcher on Linux has them, through GPUI's `gpui_platform_linux` and what that takes with it
(`accesskit_unix`, `ashpd`, `oo7`, `notify-rust`). No crate of the game does. Whoever would use them
has to be on the player's own desktop bus already. Release 0.1.18 has `zbus` 5.19.0 and 6.6.0 and
`zvariant` 5.15.1.

The lock file now has the first versions with the fix: `zbus` 5.19.2 and 6.10.0, `zvariant` 5.15.2, and
what those need beside them. 6.11.0 is out too, but was hours old, and the advisory asks for no more
than 6.10.0.

`cargo update` also turned eight crates that have nothing to do with it from `windows-sys` 0.61.2 to
older ones in the lock, which would have changed the Windows build. Those lines are as they were, and
`cargo metadata --locked` takes the file.

## Checked

`cargo deny check`: advisories, bans, licences and sources all right. The launcher's 98 tests pass.
Built and run on a desktop of its own with a bus of its own: it opens, moves, grows to the full screen
and back, shows its menu, is put away and closes, with `zbus` connected all the while and nothing in
its log.

**Still unknown:** nothing
