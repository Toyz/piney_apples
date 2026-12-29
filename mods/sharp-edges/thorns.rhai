// A blow has landed on somebody, or missed them. Whose it was is `e.by`, which
// is () for a poison's; `e.amount` is () for a miss.
fn blow_landed(e) {
    if e.by == () || e.amount == () { return; }
    if e.by.what != "Foe" || e.on.what != "Member" { return; }
    // Back to whose blow it was. No rule is told of this one.
    harm("by", e.amount * this.settings.share / 100);
}
