// A foe has come into the fight: e.foe is { boss, row }, its row in the
// game's table. game_table(...) answers with what stands there in play, so the HP
// told are what tables/foes.toml has made of them.
fn foe_met(e) {
    let foe = if !e.foe.boss {
        game_table(`battle.enemies.${e.foe.row}.param`)
    } else if this.settings.bosses {
        game_table(`battle.bosses.${e.foe.row}`)
    };
    if foe != () {
        note(`${foe.base.name}, level ${foe.base.level}, ${foe.max_hp} HP`);
    }
}
