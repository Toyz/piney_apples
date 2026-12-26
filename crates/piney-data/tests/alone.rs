//! A disc in use is all there is, as it is for a player: a volume whose disc
//! is not beside it has no tables, though the tools' copy is on this machine.
//! Alone in its file, as the registered discs are the whole process's.

use piney_data::store::{Table, has_tables, use_disc};
use piney_data::tables::voice::Voice;
use piney_data::volume::Volume;

#[test]
fn a_disc_in_use_ends_the_tools_copies() {
    use_disc(Volume::InfJp, "/nonexistent/infection-jp.disc".into()).unwrap();
    assert!(has_tables(Volume::InfJp));
    for v in Volume::PLAYED.into_iter().filter(|&v| v != Volume::InfJp) {
        assert!(!has_tables(v), "{v}");
        let e = Voice::try_of(v).unwrap_err().to_string();
        assert!(e.contains("not among those in use"), "{e}");
    }
}
