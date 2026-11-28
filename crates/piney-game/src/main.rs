//! piney-game: the game ([`piney_game::run`]) with the command line's
//! arguments (`--help` lists them).
#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    piney_game::run(std::env::args().skip(1))
}
