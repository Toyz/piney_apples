// The Fairy's Orb: category 13, item 2.
const ORB = [13, 2];

// The party has come to another place. e.at and e.from (() on logging in)
// are a Town, a Field or a Floor; e.hidden is what the map there leaves out.
fn arrived(e) {
    let wanted = this.settings.where;
    let here = switch e.at.what {
        "Field" => wanted != "dungeons" && !out_of_its_dungeon(e),
        "Floor" => wanted != "fields",
        _ => false
    };
    if here && e.hidden.len() > 0 && orbs(e.bag) > this.settings.keep {
        use_item(global::ORB[0], global::ORB[1]);
    }
}

// The orb of the way in still shows the field.
fn out_of_its_dungeon(e) {
    e.from != () && e.from.what == "Floor" && e.from.area == e.at.area
}

fn orbs(bag) {
    let n = 0;
    for item in bag {
        if [item.cat, item.id] == global::ORB { n += item.count; }
    }
    n
}
