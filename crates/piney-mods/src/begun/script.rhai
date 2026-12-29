// A script has a function for each thing it wants to hear of. The page named in
// mod.toml has them all, and all that a script can do.
//
// While you work on it, open the game's console (the key above Tab) and type
// `mods watch`: from then on this file is read again whenever you save it, and
// what print writes is shown there, as is every fault.

// The party has come to another town, field or floor of a dungeon.
fn arrived(e) {
    // `this.saved` is kept with the player's save. A variable is not kept from
    // one call to the next.
    if this.saved == () {
        this.saved = 0;
    }
    this.saved += 1;
    print(e.at);
    if this.settings.say {
        note(`Places so far: ${this.saved}`);
    }
}
