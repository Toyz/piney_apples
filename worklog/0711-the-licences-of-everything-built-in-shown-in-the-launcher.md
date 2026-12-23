---
number: 711
title: The licences of everything built in, shown in the launcher and shipped with it
date: 2026-12-22
area: ui, build
files: crates/piney-launcher/build.rs, crates/piney-launcher/src/spdx.rs, crates/piney-launcher/src/licenses.rs, crates/piney-launcher/src/app/licenses_page.rs, crates/piney-launcher/appimage/RUNTIME.txt, .github/workflows/release.yml
started: 2026-12-22T15:51:19-07:00
took: 1h 17m
---

# 711. The licences of everything built in, shown in the launcher and shipped with it

Every project built into piney-apples is now listed with its licence's text
and its source: on a Licenses page in the launcher, and as
`licenses/THIRD-PARTY.txt` in the three downloads. Until now a release had
our own two licences and the typeface's. Most of the crates are MIT, BSD or
Apache, which all ask for their notice to go with a binary, so 0.1.15 and
those before it left out what they owed.

## Where the list comes from

The page follows notesy's, the maintainer's own notes program: `build.rs`
gathers the list during the build, so it cannot fall behind. The page and
the file are the same data (`--licenses FILE`). A release stops when a crate
has no text; another build warns.

| | projects | texts |
| --- | --- | --- |
| Linux | 506 | 276 |
| Windows | 363 | 195 |

Two of each are the typeface and the Rust standard library. On Linux 427 are
taken under MIT, 25 under Apache-2.0, 22 under Unicode-3.0. One is under the
MPL and one has the LGPL in it. None is under the GPL.

## What went wrong on the way

- **`cargo metadata` lists crates that are not in the program**: 554 on Linux
  where 504 are built, 427 on Windows where 361 are. It resolves optional
  features nobody turned on (`rav1e`, `quinn`, `dwrote`). `cargo tree` with
  normal edges gives the set; the metadata is only asked where the files are.
- **Asked offline, it fails on a clean machine** for Windows: the build
  itself never downloads those crates. A release would have stopped there.
  Found by running the Windows target's list from an empty cargo home.
- **A rule on names loses notices.** Dropping every file named for the GPL
  would also have dropped an LGPL text that is owed, and keeping only files
  named for the license taken loses `encoding_rs`'s `LICENSE-WHATWG`, its
  BSD notice. A file is left out only when it is named for an option not
  taken (`spdx::left`), and two GPL texts inside C libraries by their path.

## What a crate's license field does not say

cargo-deny reads that field, and it is not the whole of it:

- `wayland-protocols-plasma` is MIT, and is made from KDE's protocol files,
  some of them LGPL-2.1-or-later (`blur.xml` among those compiled in).
- Seven crates hold a C library, a data file or protocol files with a license
  of their own (FreeType, libwebp, Zstandard, hidapi, the gamepad
  database). `INSIDE` in `build.rs` names them.
- The AppImage starts with the AppImage project's runtime. The README called
  that MIT, which its own code is; it also has libfuse 3.15.0 linked in, which
  is LGPL-2.1, and squashfuse, Zstandard, zlib, mimalloc and musl. The
  runtime's own license file says so (mimalloc apart, which its Makefile
  links). `appimage/RUNTIME.txt` has their texts and sources, and goes in
  the AppImage.

## What was checked

- The launcher's 83 tests: every project has a text and an http source, a GNU
  text only where the license says so (`copyleft_is_named`), the shares add
  up to the whole (`the_shares_are_all_of_it`), nothing is lost in cutting a
  text (`a_text_in_pieces_is_the_whole_text`), and which files are left out
  (`the_files_of_what_was_left`).
- The Windows list gathered from here with a release's strictness. The Windows
  executable itself was not built.
- An AppImage made with `build.sh`: the five license files are in it.
- The page by keys and mouse in the isolated desktop at 1180x720 and at
  802x480, where the seventh page pushed itself off the column: a window
  under 560 high now spaces the pages closer. The Database page, which gave
  its search box and rows to `widgets.rs`, with Infection's data.

**Still unknown:** whether the Windows step of `release.yml` writes the file as it should: it runs for the first time with the next release.
