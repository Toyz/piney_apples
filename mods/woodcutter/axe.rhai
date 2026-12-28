// The Health Drink: category 10, item 0.
const DRINK = [10, 0];

// A face button is pushed while a shoulder button is held.
fn chord(e) {
    if e.hold != "L2" || e.press != "Square" || e.on != () { return; }
    // None in a town or a dungeon: the two buttons do what they always do.
    let near = scenery(position(0), this.settings.reach);
    if near.is_empty() { return; }
    let id = near[0].id;
    clear_scenery(id, true);
    taken();

    let cut = so_far(this.saved);
    cut.felled += 1;
    if cut.felled % 3 == 0 {
        give_item(0, global::DRINK[0], global::DRINK[1], 1);
        note_item(global::DRINK[0], global::DRINK[1], 1);
    }
    if this.settings.for_good {
        let field = name_of(place());
        if field in cut.gone { cut.gone[field].push(id); } else { cut.gone.set(field, [id]); }
    }
    this.saved = cut;
}

// A thing has the same number whenever its field is made, so what was cut
// down before can go again.
fn arrived(e) {
    if e.at.what != "Field" || !this.settings.for_good { return; }
    let gone = so_far(this.saved).gone;
    let field = name_of(e.at);
    if field in gone { clear_scenery(gone[field], true); }
}

fn so_far(saved) {
    if saved == () { #{ felled: 0, gone: #{} } } else { saved }
}

fn name_of(field) {
    `${field.area.server}: ${field.area.words}`
}
