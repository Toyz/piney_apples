//! Every volume's sound tables, printed (a check of their source).
fn main() {
    for v in piney_data::volume::Volume::AMERICAN {
        println!("{v}: {:#?}", piney_data::sound::tables_of(v));
    }
}
