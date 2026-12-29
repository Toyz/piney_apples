//! Not the game's: the console's game commands (`help` lists them): items,
//! gold, healing and `god`, the Chaos Gate's warp, the party, flags, `where`.

use std::fmt;

use piney_data::save::bag;

use super::*;

/// A command of the console's, as `help` and the toolset's window list it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: &'static str,
    /// What follows it; what is in brackets can be left out.
    pub args: &'static str,
    pub about: &'static str,
    /// More to know of it: its numbers, or where it works.
    pub more: &'static str,
}

/// A line of `help`: the command, two spaces or more, what it does.
impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<17} {}", format!("{} {}", self.name, self.args), self.about)?;
        if self.more.is_empty() { Ok(()) } else { write!(f, " ({})", self.more) }
    }
}

const fn command(name: &'static str, args: &'static str, about: &'static str, more: &'static str) -> Command {
    Command { name, args, about, more }
}

const COMMANDS: [Command; 20] = [
    command("item", "CAT ID [N]", "gives Kite an item", "category 15 is the key items; items finds the numbers"),
    command(
        "items",
        "[TEXT]",
        "finds an item's CAT and ID",
        "by name, by CAT ID or by category, 0-15; alone it lists the categories",
    ),
    command("core", "LETTER [N]", "gives Kite virus cores", "A-Z"),
    command("gold", "N", "gives Kite N gold", ""),
    command("heal", "", "fills the party's HP and SP", "in a field or dungeon"),
    command("god", "", "keeps the party's HP and SP full", "and gets the fallen up; on / off"),
    command("kill", "", "fells every enemy here", "in a field or dungeon"),
    command("protect", "", "breaks every enemy's protect", "for 60 seconds, for a Data Drain"),
    command(
        "gate",
        "A B C",
        "warps to an area of this server",
        "its three keywords or their ids, as the Chaos Gate does",
    ),
    command(
        "town",
        "N",
        "warps to a Root Town",
        "0 Mac Anu, 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Net Slum; 5 Lia Fail on Quarantine",
    ),
    command("infection", "N", "sets the bracelet's infection", "0-100"),
    command("address", "ID", "gives Kite a member's address", "call them with PERSONAL > Party"),
    command(
        "invite_party",
        "ID",
        "puts a character into the party",
        "whatever the story says; in a town now, at the gate, in a field with the next area",
    ),
    command("lead", "N", "puts a member under your pad", "1 or 2, and 0 for Kite again; in a field or dungeon"),
    command("exp", "N", "gives each member N experience", "in a field or dungeon; 1000 a level"),
    command("flag", "N [VALUE]", "shows event N's flag", "a hex VALUE sets it"),
    command("time", "", "shows the play time", ""),
    command("where", "", "shows where the game is", ""),
    command("fly", "", "flies an eye through the place", "by the pad, and tells what it looks at; on / off"),
    command("solids", "", "shows what is solid", "laid over the picture; on / off"),
];

/// Those the game's own window answers itself, and a session without one here.
const WITHOUT_A_WINDOW: [Command; 3] = [
    command("rules", "", "lists the rules that change play", "on or off, their settings, what they do"),
    command("rule", "ID [on|off]", "turns a rule on or off", "for this run; rule ID SETTING VALUE sets one of its own"),
    command("mods reload", "", "reads the mods' scripts again", ""),
];

/// The commands of a game that is played for another program ([`crate::stage`]).
pub fn commands() -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().chain(&WITHOUT_A_WINDOW)
}

impl Session {
    /// The mods' scripts read again, the rules in play being the new ones from
    /// the next frame on.
    fn mods_reload(&mut self) -> String {
        let again = piney_mods::reload();
        self.rules_replaced();
        again.to_string()
    }

    /// A debug console line ([`crate::extra::console`]).
    pub(super) fn console_line(&mut self, line: &str) -> String {
        use piney_event::ScriptSave;
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| w.get(i).and_then(|s| s.parse::<i32>().ok());
        let Some(&cmd) = w.first() else { return String::new() };
        if cmd == "help" {
            return COMMANDS.map(|c| c.to_string()).join("\n");
        }
        if cmd == "where" {
            return Mode::title(self);
        }
        // A pad log's rules (the window writes them at power-on and as they
        // change), or the console's in a run with no window.
        if cmd == "rules" {
            return self.rules.describe();
        }
        if cmd == "rule" {
            return self.rules.apply_line(line).unwrap_or_else(|e| e.to_string());
        }
        if cmd == "mods" {
            return match w.get(1) {
                Some(&"reload") => self.mods_reload(),
                _ => "mods reload or mods watch [on|off]".into(),
            };
        }
        if cmd == "gate" {
            return self.gate(w.get(1..).unwrap_or_default().join(" ").as_str());
        }
        if cmd == "items" {
            return self.items(w.get(1..).unwrap_or_default().join(" ").as_str());
        }
        if cmd == "heal" {
            return match &mut self.stage {
                Stage::Area(a) => format!("healed {}", a.world_mut().heal_party()),
                _ => "heal works in a field or dungeon".into(),
            };
        }
        if cmd == "god" {
            self.god = !self.god;
            return format!("god mode {}", if self.god { "on" } else { "off" });
        }
        if cmd == "kill" {
            return match &mut self.stage {
                Stage::Area(a) => format!("{} felled", a.world_mut().harm_foes(9999)),
                _ => "kill works in a field or dungeon".into(),
            };
        }
        if cmd == "town" {
            use piney_data::world::Town;
            // Quarantine's disc alone has a sixth.
            let name = |n: i32| match Town::from_index(n) {
                Some(town) => Some(format!("{town:?}")),
                None => (0..self.env.volume.root_towns()).contains(&n).then(|| "LiaFail".into()),
            };
            let Some((n, town)) = num(1).and_then(|n| Some((n, name(n)?))) else {
                let sixth = if name(5).is_some() { ", 5 Lia Fail" } else { "" };
                return format!(
                    "town N (0 Mac Anu, 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Net Slum{sixth})"
                );
            };
            // As Gate Out's ChangeArea(0, town) goes: the scene's own
            // change, its event task disabled and its tasks asleep.
            let to = piney_world::area::kind::TOWN;
            match &mut self.stage {
                Stage::Area(a) => a.change_area(to, n),
                _ => return "town works in The World (a town, field or dungeon)".into(),
            }
            return format!("to {town}");
        }
        if cmd == "fly" {
            return self.fly();
        }
        if cmd == "solids" {
            return self.solids();
        }
        if cmd == "invite_party" {
            return self.invite_party(num(1));
        }
        if cmd == "lead" {
            return self.lead(num(1));
        }
        if cmd == "exp" {
            return match (&mut self.stage, num(1).filter(|n| (1..=30000).contains(n))) {
                (Stage::Area(a), Some(n)) => format!("{n} exp to {} members", a.give_exp(n as i16)),
                (_, None) => "exp N (1-30000; 1000 a level)".into(),
                _ => "exp works in a field or dungeon".into(),
            };
        }
        if cmd == "protect" {
            return match &mut self.stage {
                Stage::Area(a) => format!("{} protects broken for 60 s", a.world_mut().break_protects()),
                _ => "protect works in a field or dungeon".into(),
            };
        }
        let volume = self.env.volume;
        let Some(save) = self.save_mut() else { return "no save here yet".into() };
        match cmd {
            "item" => match (num(1), num(2)) {
                (Some(cat), Some(id)) => {
                    let n = num(3).unwrap_or(1);
                    bag::add_item(save, &bag::category_order(volume), 0, cat, id, n);
                    format!("item {cat} {id} x{n} to Kite")
                }
                _ => "item CAT ID [N]".into(),
            },
            "core" => {
                let letter = w.get(1).and_then(|s| s.chars().next()).map(|c| c.to_ascii_uppercase());
                match letter.filter(char::is_ascii_uppercase) {
                    Some(c) => {
                        let n = num(2).unwrap_or(1);
                        bag::add_important(save, i32::from(c as u8 - b'A'), n);
                        format!("Virus Core {c} x{n}")
                    }
                    None => "core LETTER [N]".into(),
                }
            }
            "infection" => match num(1) {
                Some(n) => {
                    let v = n.clamp(0, 100) as i16;
                    save.set_i16(piney_battle::rules::exp::SAVE_EROSION, v);
                    format!("infection {v}%")
                }
                None => {
                    format!("infection {}% (infection N sets it)", save.i16(piney_battle::rules::exp::SAVE_EROSION))
                }
            },
            "gold" => match num(1) {
                Some(n) => {
                    let g = save.gold(0).saturating_add(n).clamp(0, 9_999_999);
                    save.set_gold(0, g);
                    format!("gold {g}")
                }
                None => "gold N".into(),
            },
            "flag" => match num(1).and_then(|n| usize::try_from(n).ok()).filter(|&n| n < 512) {
                Some(n) => {
                    if let Some(v) = w.get(2).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()) {
                        save.set_event_flag(n, v);
                    }
                    format!("event {n}: {:#x}", save.event_flag(n))
                }
                None => "flag N [VALUE]".into(),
            },
            "address" => match num(1).filter(|id| (1..volume.characters() as i32).contains(id)) {
                Some(id) => {
                    save.add_party_member(id as usize);
                    format!("member address {id}")
                }
                None => {
                    let last = volume.characters() - 1;
                    format!("address ID (1-{last}: 2 Orca, 15 BlackRose, 1 Mia, 10 Elk...)")
                }
            },
            "time" => {
                let t = save.play_time() / 60;
                format!("play time {}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
            }
            _ => format!("unknown: {cmd} (help)"),
        }
    }

    /// The console's `lead N`: the member in slot N of the party under the
    /// pad (plans/party-control.md); no N tells who is.
    fn lead(&mut self, slot: Option<i32>) -> String {
        let Stage::Area(a) = &mut self.stage else { return "lead works in a field or dungeon".into() };
        let slot = slot.map(|n| usize::try_from(n).unwrap_or(usize::MAX));
        if slot.is_some_and(|n| !a.world_mut().set_lead(n)) {
            return "lead N: 1 or 2, a member who is up, in a field or dungeon with no event on; 0 Kite".into();
        }
        let party = &a.world().combat().party;
        match party.ids[party.lead] {
            ..=0 => "Kite leads".into(),
            id => format!("{} leads", piney_data::tables::sjis::decode(&a.world().char_name(id))),
        }
    }

    /// The console's `gate A B C`: the Chaos Gate's own warp
    /// (`WORLD_MAN::SetGenerateCode`, [`SceneTo::Words`]) to the area the
    /// three keywords make on the server the party is on, from anywhere in
    /// The World. A keyword may be two words; ids are taken too.
    pub(super) fn gate(&mut self, text: &str) -> String {
        if !matches!(self.stage, Stage::Area(_)) {
            return "gate works in The World (a town, field or dungeon)".into();
        }
        let server = piney_data::world::Server::from_index(self.scene().server);
        let Some(codex) = self.codex() else { return "gate: no tables".into() };
        let Some(words) = codex.keywords.parse_address(text) else {
            return "gate A B C: three keywords, A B C in order (the launcher's Database lists them)".into();
        };
        let on = server.map_or_else(String::new, |s| format!(" on the {}", codex.server_name(s)));
        let said = format!("to {}{on}", codex.address(words));
        self.change_request(SceneTo::Words(words));
        said
    }

    /// The volume's reference, built the first time it is asked for.
    pub(super) fn codex(&mut self) -> Option<&piney_codex::Codex> {
        if self.codex.is_none() {
            let v = crate::open_disc(&self.env.iso).and_then(|mut d| d.volume()).ok()?;
            self.codex = Some(piney_codex::Codex::of(v));
        }
        self.codex.as_ref()
    }

    /// The console's `items [TEXT]`: the volume's items `item CAT ID`
    /// takes ([`piney_codex`]), found by name or by `CAT ID`, or a whole
    /// category; with no text the sixteen categories.
    pub(super) fn items(&mut self, query: &str) -> String {
        match self.codex() {
            Some(codex) => items_answer(codex, query),
            None => "items: no tables".into(),
        }
    }

    /// The console's `invite_party ID`: one of the characters into the party
    /// whatever the story says ([`crate::mode::area::AreaMode::invite`]).
    pub(super) fn invite_party(&mut self, id: Option<i32>) -> String {
        let Some(id) = id.filter(|id| (1..=20).contains(id)) else {
            return "invite_party ID (1-20: 2 Orca, 15 BlackRose, 1 Mia, 10 Elk...)".into();
        };
        let Stage::Area(a) = &mut self.stage else {
            return "invite_party works in The World (a town, field or dungeon)".into();
        };
        let party = a.world().party();
        match a.invite(id) {
            Some(j) if j.later => format!("{id} in slot {}: with the next area", j.slot),
            Some(j) => format!("{id} in slot {}", j.slot),
            None if party.contains(&id) => format!("{id} is in the party already ({party:?})"),
            None => format!("no room for {id}: the party is {party:?} (PERSONAL > Party to remove one)"),
        }
    }
}

/// The most rows `items` lists at once.
pub(super) const ITEMS_SHOWN: usize = 40;

/// `items`' answer: two columns, the console line and the item's name
/// and price, as `help`'s are drawn; a lone `CAT ID` with its comment.
pub(super) fn items_answer(codex: &piney_codex::Codex, query: &str) -> String {
    use piney_codex::items::{Category, ItemId};
    let row = |i: &piney_codex::items::Item| {
        let line = i.id.console();
        format!("{line:<17} {} ({} GP)", i.name.ascii(), i.price)
    };
    if query.is_empty() {
        let mut out: Vec<String> = Category::ALL
            .iter()
            .map(|&c| format!("items {:<11} {} ({} rows)", c.number(), c.name(), codex.search("", Some(c)).count()))
            .collect();
        out.push("items TEXT  the items whose name has TEXT; item CAT ID [N] gives one".into());
        return out.join("\n");
    }
    let mut words = query.split_whitespace().map(|s| s.parse::<i32>().ok());
    let exact = match (words.next(), words.next(), words.next()) {
        (Some(Some(c)), Some(Some(id)), None) => Some((Category::from_number(c), u16::try_from(id).ok())),
        _ => None,
    };
    if let Some((cat, id)) = exact {
        let item = cat.zip(id).and_then(|(category, id)| codex.item(ItemId { category, id }));
        let Some(item) = item else { return format!("no item {query} in {}", codex.volume.title()) };
        let mut out = vec![row(item)];
        out.extend(item.comment.iter().map(|l| format!("  {}", l.ascii())));
        return out.join("\n");
    }
    let category = query.parse::<i32>().ok().and_then(Category::from_number);
    let found: Vec<&piney_codex::items::Item> = match category {
        Some(c) => codex.search("", Some(c)).collect(),
        None => codex.search(query, None).filter(|i| !i.name.is_empty()).collect(),
    };
    if found.is_empty() {
        return format!("no item named like {query} in {}", codex.volume.title());
    }
    let mut out: Vec<String> = found.iter().take(ITEMS_SHOWN).map(|i| row(i)).collect();
    if found.len() > ITEMS_SHOWN {
        out.push(format!("... {} more: a longer TEXT narrows it", found.len() - ITEMS_SHOWN));
    }
    out.join("\n")
}
