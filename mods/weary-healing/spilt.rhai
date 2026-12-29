// Somebody has been healed. What a mod gives itself, as here, no mod is told
// of, so this does not go round and round.
fn healed(e) {
    if e.on.what != "Member" || (e.from != "Spell" && e.from != "Item") { return; }
    let over = e.had + e.amount - e.most;
    let others = party().filter(|id| id != e.on.value);
    if over <= 0 || others.is_empty() { return; }
    let each = over / others.len();
    for id in others {
        if e.pool == "Hp" { heal(id, each, 0); } else { heal(id, 0, each); }
    }
}
