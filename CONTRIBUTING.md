# Contributing to piney apples

Thanks for helping. piney apples is a native port of the four .hack PS2
games (Infection, Mutation, Outbreak, Quarantine), and accuracy is the
point: by default the port plays, looks and sounds exactly as the PS2
game does. Everything below follows from that.

## Reporting a bug

Use the launcher: **Logs and help**, then **Report on GitHub**. It opens
the bug form with your system, discs and the end of the log already
filled in (your home folder and user name taken out). Then say where you
were, what you did and what the PS2 game does there.

A recording is the most useful thing you can send. Open the console (F1),
type `pad_log`, play until the bug shows, then `pad_log stop`, and attach
the log and the `.card` folder it wrote (zipped). The maintainer can
replay your run frame for frame.
[Reporting a bug](docs/play/trouble.md#reporting-a-bug) has the details.

Never attach disc images, the game's executables or files taken from the
discs.

## Asking for a feature

Use the feature form. Ideas that change how the game plays are welcome,
but they go in as an optional rule (see below), off until the player
turns it on. Say which kind yours is: the launcher, presentation (how it
looks or sounds) or play.

## Pull requests

### What a change must keep

- **The PS2 behaviour by default.** With every new option at its default,
  the game must play and look exactly as before. A new setting defaults to
  what the PS2 game does. A change to the game's rules (drops, damage, AI,
  what a dungeon holds) is a rule in `piney-rules`, off by default, not a
  patch to the engine.
- **Bit-exact ports.** Ported game code does what the game's code does,
  down to the float operations (`piney_data::field::ee`, `libm`, `vu0`)
  and the order of random draws. If you port or fix game logic, say in the
  pull request where in the game's code it comes from (a virtual address
  in the executable, such as `INF SLUS_202.67:0x00123456`) and how you
  checked it.
- **Our own work.** Work only from the games themselves (their discs and
  executables, including the debug symbols Infection's executable
  carries) and this repository. Do not take code, data, tables, names or
  file formats from other projects: decompilations, emulators, fan
  servers, other ports or texture-pack tools. A change that does gets
  closed.
- **No game data.** Disc images, executables and extracted files never
  go in the repository; CI fails if they do. Tables the port needs are
  generated from the player's own discs by `piney-gen` at build time.

### How the code is written

- Idiomatic Rust: enums for the game's states, `Option` and `Result`,
  `match`, iterators. Not C-shaped code with magic numbers.
- Generated tables are typed structs (`piney-gen` writes them from the
  game's debug types), never raw byte rows.
- No `unsafe` (the workspace denies it). Clippy runs with the workspace's
  lints and must be clean.
- Comments say why, in a block of five to eight lines at most.
- `rustfmt.toml` sets the format: run `cargo fmt --all`.

### Checks

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test -p <each crate you touched>
```

CI runs formatting, clippy, the workspace's tests, the licence check
(`cargo deny`: no GPL, LGPL or AGPL crate may enter; see `deny.toml`) and
a Windows build of the launcher on every pull request.

Many tests read the games themselves and skip when the discs are not
there, as on CI. To run them, put your own disc images in `originals/`
and extract them under `work/` (both ignored by git), then run `cargo run
--release -p piney-gen -- gen` to make their tables;
[Running and checking](docs/port/building.md#running-and-checking) has the commands. A
change to what the tables hold is made with the same command, which also
writes `crates/piney-data/src/tables/made.rs`: commit that, so that every
build made before is made again.
The harnesses under `tools/` (Python) compare the port with the game's
own code run in an EE interpreter; the maintainer runs them across all
four volumes before merging.

### The pull request itself

- One topic per pull request, rebased on `main`.
- Commit messages say what changed and why, in plain words.
- Say which volumes you tested, and add screenshots for anything visible.
- Pull requests are labelled automatically by the paths they touch.
- However the code was written, you are responsible for it and should be
  able to explain any line of it.

The project's worklog (`worklog/`, how each piece was found out) is kept
with [cairns](https://github.com/Toyz/cairns);
[Running and checking](docs/port/building.md#running-and-checking) says how to install it.
If your change finds something new about the game, put the evidence in
the pull request, or add an entry with `cairns new` after rebasing on
`main`. Never number an entry by hand or edit `WORKLOG.md`: cairns writes
both, and `cairns check` must pass.

## License

The code is dual-licensed under MIT or Apache-2.0. By sending a
contribution you agree it is licensed the same way, as the README's
[License](README.md#license) section says. A change to the models or pictures
of the city of Lia Fail is under their own license,
[LICENSE-ART.txt](mods/lia-fail/LICENSE-ART.txt).
