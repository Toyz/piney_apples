//! The Mods page: the player's mods, those the program brings (its rules are
//! among them, each a mod to the player) and the cheats, each a card with its
//! picture, its name, its line and one switch. A card opens the mod's own
//! view, with what it is and its settings. The switches and settings are the
//! `rule.` lines of the game's `settings.toml`, read when a game starts, and
//! wait while it runs; a mod of the folder has a switch of its own beside
//! them (`piney_mods::switch`).

use std::path::PathBuf;

use gpui::{AnyElement, ClickEvent, Context, FontWeight, ObjectFit, SharedString, div, img, prelude::*, px};
use piney_mods::Mod;
use piney_rules::{Choice, Kind, Manifest, Setting, Value};

use super::{Block, Focus, Launcher, Look, Target, Tone, banner, game_mode, open_folder, panel, widgets};
use crate::theme;

/// A mod of the page's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    /// A rule built into the program, by its place in the registry.
    Rule(u8),
    /// One of [`piney_mods::shipped`].
    Ports(u8),
    /// One of the mods folder, of [`piney_mods::loaded`].
    Own(u8),
}

/// The page's parts, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Own,
    Ports,
    Cheats,
}

/// What the page has to say of a mod, whichever it is.
struct Card {
    name: String,
    version: String,
    author: String,
    about: String,
    icon: Option<PathBuf>,
    /// Its rules, by their places in the registry.
    rules: Vec<u8>,
    on: bool,
    /// Why it is not loaded.
    trouble: Option<String>,
}

/// Rule `i`'s manifest, by its place in the registry.
fn manifest(i: u8) -> Option<&'static Manifest> {
    piney_rules::all().get(usize::from(i)).map(|r| r.manifest())
}

/// Rule `i`'s setting `j`.
fn setting(i: u8, j: u8) -> Option<(&'static Manifest, &'static Setting)> {
    let m = manifest(i)?;
    Some((m, m.settings.get(usize::from(j))?))
}

/// A manifest's line as a sentence: its first letter up, a full stop.
fn sentence(about: &str) -> String {
    let mut c = about.chars();
    let first = c.next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default();
    sentence_end(&(first + c.as_str()))
}

/// `s` with a full stop at its end.
pub(super) fn sentence_end(s: &str) -> String {
    if s.ends_with('.') { s.to_string() } else { format!("{s}.") }
}

/// Where `r` stands in the registry.
fn place(r: &Manifest) -> Option<u8> {
    piney_rules::all().iter().position(|a| a.manifest().id == r.id)?.try_into().ok()
}

fn places(m: &Mod) -> Vec<u8> {
    m.rules.iter().filter_map(|r| place(r)).collect()
}

/// `0..n` as the page counts its mods.
fn numbered(n: usize) -> impl Iterator<Item = u8> {
    (0..=u8::MAX).take(n)
}

impl Which {
    fn of(self) -> Option<&'static Mod> {
        match self {
            Which::Rule(_) => None,
            Which::Ports(n) => piney_mods::shipped().get(usize::from(n)),
            Which::Own(n) => piney_mods::loaded().get(usize::from(n)),
        }
    }

    fn rules(self) -> Vec<u8> {
        match self {
            Which::Rule(i) => vec![i],
            _ => self.of().map(places).unwrap_or_default(),
        }
    }

    fn cheats(self) -> bool {
        self.rules().into_iter().filter_map(manifest).any(|m| m.cheat)
    }
}

impl Part {
    pub(super) const ALL: [Part; 3] = [Part::Own, Part::Ports, Part::Cheats];

    /// Its mods. Of those the program brings, a cheat is under Cheats, its
    /// mods there before its rules: Cheats in PERSONAL has most of those too.
    pub(super) fn mods(self) -> Vec<Which> {
        let rules = || numbered(piney_rules::bundled::ALL.len()).map(Which::Rule);
        let ports = || numbered(piney_mods::shipped().len()).map(Which::Ports);
        match self {
            Part::Own => numbered(piney_mods::loaded().len()).map(Which::Own).collect(),
            Part::Ports => rules().chain(ports()).filter(|w| !w.cheats()).collect(),
            Part::Cheats => ports().chain(rules()).filter(|w| w.cheats()).collect(),
        }
    }
}

impl Launcher {
    /// The page's blocks, top to bottom: every mod, or the one opened.
    pub(super) fn mods_blocks(&self) -> Vec<Block> {
        let Some(w) = self.mod_open else {
            let part = |p: Part| std::iter::once(Block::ModsPart(p)).chain(p.mods().into_iter().map(Block::ModCard));
            return std::iter::once(Block::ModsNote).chain(Part::ALL.into_iter().flat_map(part)).collect();
        };
        let rules = w.rules();
        let own = |i: u8| {
            let settings = numbered(manifest(i).map_or(0, |m| m.settings.len()));
            // The mod's own switch is the one rule's.
            let row = (rules.len() > 1).then_some(Block::Rule(i));
            row.into_iter().chain(settings.map(move |j| Block::RuleSetting(i, j)))
        };
        [Block::ModsBack, Block::ModHead(w)].into_iter().chain(rules.iter().flat_map(|&i| own(i))).collect()
    }

    pub(super) fn mods_targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::ModsNote if !self.options.rules_default() => vec![Target::RulesReset],
            Block::ModCard(w) => vec![Target::OpenMod(w), Target::SwitchMod(w)],
            Block::ModsBack => vec![Target::ModsBack],
            Block::ModHead(w) => {
                let folder = matches!(w, Which::Own(_)) && !game_mode();
                [Some(Target::SwitchMod(w)), folder.then_some(Target::ModFolder(w)), self.reset_of(w)]
                    .into_iter()
                    .flatten()
                    .collect()
            }
            Block::Rule(i) => vec![Target::Rule(i)],
            Block::RuleSetting(i, j) => vec![Target::RuleSetting(i, j)],
            // A console's shell has no file manager.
            Block::ModsPart(Part::Own) if !game_mode() => vec![Target::AddPack, Target::NewMod, Target::OpenMods],
            _ => vec![],
        }
    }

    /// The Reset of `w`'s settings, while one of them is set.
    fn reset_of(&self, w: Which) -> Option<Target> {
        let set = |i: &u8| manifest(*i).is_some_and(|m| self.options.rule_is_set(m));
        w.rules().iter().any(set).then_some(Target::ResetMod(w))
    }

    fn card_of(&self, w: Which) -> Option<Card> {
        let is_on = |&i: &u8| manifest(i).is_some_and(|m| self.options.rules.is_on(m));
        let rules = w.rules();
        if let Which::Rule(i) = w {
            let m = manifest(i)?;
            return Some(Card {
                name: m.name.into(),
                version: String::new(),
                author: String::new(),
                about: sentence(m.about),
                icon: None,
                on: is_on(&i),
                rules,
                trouble: None,
            });
        }
        let m = w.of()?;
        let off = matches!(w, Which::Own(_)) && self.mods_off.contains(&m.id);
        let trouble =
            m.fault.as_ref().filter(|_| !off).map(|f| format!("Not loaded: {}", sentence_end(&f.to_string())));
        Some(Card {
            name: m.name.clone(),
            version: m.version.clone(),
            author: m.author.clone(),
            about: m.about.clone(),
            icon: m.icon.clone(),
            on: !off && (rules.is_empty() || rules.iter().any(is_on)),
            rules,
            trouble,
        })
    }

    /// `w`'s own view, from its top.
    pub(super) fn open_mod(&mut self, w: Which) {
        self.mod_open = Some(w);
        self.scroll.scroll_to_item(0);
        self.focus = self.first_focus();
    }

    /// Back to the list, at the card of the mod that was open; whether one was.
    pub(super) fn close_mod(&mut self) -> bool {
        let Some(w) = self.mod_open.take() else { return false };
        self.focus = Focus::On(Target::OpenMod(w));
        if let Some(at) = self.blocks().iter().position(|b| *b == Block::ModCard(w)) {
            // The page's first child is its title.
            self.scroll.scroll_to_item(at + 1);
        }
        true
    }

    /// `w`'s one switch: on, it is loaded and does something. Which of
    /// several rules are on is left as the player had it.
    pub(super) fn switch_mod(&mut self, w: Which) {
        let Some(card) = self.card_of(w).filter(|_| self.game_free()) else { return };
        let on = !card.on;
        if let (Which::Own(_), Some(m)) = (w, w.of()) {
            if let Err(e) = piney_mods::switch(&self.places.mods(), &m.id, on) {
                self.banner = banner(Tone::Bad, format!("The mod's switch could not be saved: {e}"));
                return;
            }
            if on {
                self.mods_off.remove(&m.id)
            } else {
                self.mods_off.insert(m.id.clone())
            };
            if !on || self.card_of(w).is_some_and(|c| c.on) {
                return;
            }
        }
        for i in card.rules {
            self.set_rule(Target::Rule(i), Value::Bool(on));
        }
    }

    /// The folder of `w`; the mods folder for one that is a zip in it.
    pub(super) fn open_mod_folder(&self, w: Which, cx: &mut Context<Self>) {
        let mods = self.places.mods();
        let own = w.of().map(|m| mods.join(&m.folder)).filter(|d| d.is_dir());
        open_folder(&own.unwrap_or(mods), cx);
    }

    /// A mod begun for the player to write, and its folder opened.
    pub(super) fn new_mod(&mut self, cx: &mut Context<Self>) {
        match piney_mods::begin(&self.places.mods(), "My mod", piney_mods::Language::Lua) {
            Ok(folder) => {
                let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.note(&format!("mod {name} begun"));
                let text = format!("{name} is begun in the mods folder. It is here when piney apples starts again.");
                self.say_of_pack(Tone::Good, text);
                open_folder(&folder, cx);
            }
            Err(e) => self.say_of_pack(Tone::Bad, format!("A mod could not be begun: {e}.")),
        }
    }

    /// `w`'s settings back to their defaults; its switches stay.
    pub(super) fn reset_mod(&mut self, w: Which) {
        if !self.game_free() {
            return;
        }
        for m in w.rules().into_iter().filter_map(manifest) {
            if let Err(e) = self.options.reset_rule_settings(m) {
                self.banner = banner(Tone::Bad, format!("The mod's settings could not be saved: {e}"));
            }
        }
        self.focus = Focus::On(Target::SwitchMod(w));
    }

    /// Left or right (`Some(up)`) or A (None) on a rule's row: a switch
    /// set that way or flipped, a number a step, a choice the next (A goes
    /// round).
    pub(super) fn change_rule(&mut self, t: Target, step: Option<bool>) {
        let rules = &self.options.rules;
        match t {
            Target::Rule(i) => {
                let Some(m) = manifest(i) else { return };
                self.set_rule(t, Value::Bool(step.unwrap_or(!rules.is_on(m))));
            }
            Target::RuleSetting(i, j) => {
                let Some((m, s)) = setting(i, j) else { return };
                let now = rules.value(m, s);
                self.set_rule(t, step.map_or_else(|| s.kind.cycle(&now), |up| s.kind.step(&now, up)));
            }
            _ => {}
        }
    }

    /// The switch or the setting of `t` set to `v` and stored, if it is
    /// another than it has.
    fn set_rule(&mut self, t: Target, v: Value) {
        if !self.game_free() {
            return;
        }
        let o = &mut self.options;
        let stored = match (t, v) {
            (Target::Rule(i), Value::Bool(on)) => match manifest(i) {
                Some(m) if o.rules.is_on(m) != on => o.set_rule(m, on),
                _ => Ok(()),
            },
            (Target::RuleSetting(i, j), v) => match setting(i, j) {
                Some((m, s)) if o.rules.value(m, s) != v => o.set_rule_setting(m, s.name, v),
                _ => Ok(()),
            },
            _ => Ok(()),
        };
        if let Err(e) = stored {
            self.banner = banner(Tone::Bad, format!("The rule could not be saved: {e}"));
        }
    }

    /// A click that sets `t` to `v`; None while the game runs.
    fn sets(&self, t: Target, v: Value, cx: &mut Context<Self>) -> Option<widgets::OnClick> {
        self.game_free().then(|| {
            Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.show_focus = false;
                this.focus = Focus::On(t);
                this.set_rule(t, v.clone());
                cx.notify();
            })) as widgets::OnClick
        })
    }

    /// Every rule back to its default.
    pub(super) fn reset_rules(&mut self) {
        if !self.game_free() {
            return;
        }
        if let Err(e) = self.options.reset_rules() {
            self.banner = banner(Tone::Bad, format!("The rules could not be saved: {e}"));
        }
        self.focus = self.first_focus();
    }

    /// The page's note, and its Reset to defaults when a rule is set.
    pub(super) fn mods_note(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut text = String::from(
            "Mods change how the game plays, looks or sounds. With all of them off it plays as the PS2 game did. A change takes effect the next time a game starts.",
        );
        if !self.game_free() {
            text.push_str(" The switches wait while the game runs.");
        }
        let reset = (!self.options.rules_default())
            .then(|| self.small_button(Target::RulesReset, "Reset to defaults", Look::Secondary, self.game_free(), cx));
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .px_1()
            .child(div().flex_1().min_w_0().text_size(px(14.)).text_color(theme::muted_light()).child(text))
            .children(reset)
            .into_any_element()
    }

    /// A part's heading and its line; over the player's own what is being
    /// made of a texture pack, and the folder they go in.
    pub(super) fn mods_part(&self, p: Part, cx: &mut Context<Self>) -> AnyElement {
        let quiet = theme::muted_light();
        let (title, text, colour) = match (p, self.pack_running(), &self.pack_done) {
            (Part::Own, Some(text), _) => ("Yours", text, quiet),
            (Part::Own, None, Some(b)) => {
                ("Yours", b.text.clone(), if b.tone == Tone::Bad { theme::warn() } else { quiet })
            }
            (Part::Own, None, None) => {
                let none = if piney_mods::loaded().is_empty() { "None yet. " } else { "" };
                let text =
                    format!("{none}A mod put into the mods folder is here, and on, when piney apples starts again.");
                ("Yours", text, quiet)
            }
            (Part::Ports, ..) => ("Bundled", "These come with piney apples.".into(), quiet),
            (Part::Cheats, ..) => {
                ("Cheats", "These make the game easier, or harder, than it was made to be.".into(), quiet)
            }
        };
        let buttons = (p == Part::Own && !game_mode()).then(|| {
            let free = self.pack_can_be_added();
            let pack = self.small_button(Target::AddPack, "Add PCSX2 texture pack", Look::Secondary, free, cx);
            let folder = self.small_button(Target::OpenMods, "Open mods folder", Look::Secondary, true, cx);
            let new = self.small_button(Target::NewMod, "New mod", Look::Secondary, true, cx);
            div().flex().flex_none().gap_2().child(pack).child(new).child(folder)
        });
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap_4()
            .mt_4()
            .px_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(widgets::heading(title))
                    .child(div().text_size(px(14.)).text_color(colour).child(text)),
            )
            .children(buttons)
            .into_any_element()
    }

    /// A mod in the list: a click opens it, or is its switch's.
    pub(super) fn mod_card(&self, w: Which, cx: &mut Context<Self>) -> AnyElement {
        let Some(card) = self.card_of(w) else { return panel().into_any_element() };
        let (open, switch) = (Target::OpenMod(w), Target::SwitchMod(w));
        let opens =
            |id: &str, cx: &mut Context<Self>| {
                div().id(SharedString::from(format!("{id}-{open:?}"))).flex().items_center().cursor_pointer().on_click(
                    cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(open, false, window, cx)),
                )
            };
        let settings: usize = card.rules.iter().filter_map(|&i| manifest(i)).map(|m| m.settings.len()).sum();
        let has = match settings {
            0 => String::new(),
            1 => "1 setting".into(),
            n => format!("{n} settings"),
        };
        let small = |text: String| div().text_size(px(13.)).text_color(theme::muted_light()).child(text);
        let words = div().flex().flex_col().flex_1().min_w_0().gap_0p5().child(name_line(&card, px(15.))).child(
            match &card.trouble {
                Some(why) => small(why.clone()).text_color(theme::warn()),
                None => small(card.about.clone()),
            },
        );
        let rim =
            |d: gpui::Div, lit: bool| d.border_2().border_color(if lit { theme::focus() } else { theme::clear() });
        rim(panel(), self.lit(open))
            .flex()
            .items_center()
            .pr_2()
            .hover(|d| d.bg(theme::hover()))
            .child(opens("card", cx).flex_1().min_w_0().gap_4().pl_3().py_2p5().child(tile(&card, 44.)).child(words))
            .child(opens("settings", cx).flex_none().px_4().py_2p5().child(small(has)))
            .child(rim(div(), self.lit(switch)).flex_none().rounded_md().p_1().child(self.switch(
                switch,
                card.on,
                self.game_free(),
                cx,
            )))
            .into_any_element()
    }

    pub(super) fn mods_back(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .child(self.small_button(Target::ModsBack, "< All mods", Look::Secondary, true, cx))
            .into_any_element()
    }

    /// The top of a mod's own view: what it is, whose, what it brings, and its
    /// switch.
    pub(super) fn mod_head(&self, w: Which, cx: &mut Context<Self>) -> AnyElement {
        let Some(card) = self.card_of(w) else { return panel().into_any_element() };
        let line = |text: String| div().text_size(px(14.)).text_color(theme::muted_light()).child(text);
        let free = self.game_free();
        // A mod of one rule has two lines on it, the rule's the plainer.
        let rule = match card.rules[..] {
            [i] => manifest(i).map(|m| sentence(m.about)).filter(|s| !s.eq_ignore_ascii_case(&card.about)),
            _ => None,
        };
        let from = (!matches!(w, Which::Own(_))).then(|| "It comes with piney apples.".to_string());
        let cheat =
            w.cheats().then(|| "A cheat: with it on the game is easier, or harder, than it was made to be.".into());
        let brings = w.of().into_iter().flat_map(brings).map(String::from);
        let folder = matches!(w, Which::Own(_)) && !game_mode();
        let buttons = [
            folder.then(|| self.small_button(Target::ModFolder(w), "Open its folder", Look::Secondary, true, cx)),
            self.reset_of(w).map(|t| self.small_button(t, "Reset to defaults", Look::Secondary, free, cx)),
        ];
        let any = buttons.iter().any(Option::is_some);
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_1p5()
            .child(name_line(&card, px(20.)))
            .children(card.trouble.clone().map(|why| line(why).text_color(theme::warn())))
            .children((!card.about.is_empty()).then(|| line(card.about.clone()).text_color(theme::ink_light())))
            .children(rule.into_iter().chain(cheat).chain(from).chain(brings).map(line))
            .when(any, |d| d.child(div().flex().gap_2().pt_1().children(buttons.into_iter().flatten())));
        let switch = Target::SwitchMod(w);
        panel()
            .flex()
            .items_start()
            .gap_5()
            .p_4()
            .border_2()
            .border_color(if self.lit(switch) { theme::focus() } else { theme::clear() })
            .child(tile(&card, 88.))
            .child(words)
            .child(div().flex_none().child(self.switch(switch, card.on, free, cx)))
            .into_any_element()
    }

    /// A rule's row in a mod of several: its name, its line, its switch; quiet
    /// while the mod is off.
    pub(super) fn rule_row(&self, i: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = manifest(i) else { return panel().into_any_element() };
        let on = self.options.rules.is_on(m);
        let control = self.switch(Target::Rule(i), on, self.game_free(), cx);
        let quiet = self.mod_open.and_then(|w| self.card_of(w)).is_some_and(|c| !c.on);
        div()
            .when(quiet, |d| d.opacity(0.6))
            .child(self.row(Some(Target::Rule(i)), m.name, &sentence(m.about), control))
            .into_any_element()
    }

    /// One of a rule's own settings, set in under its row where it has one;
    /// quiet while the rule is off, though it can be set then too.
    pub(super) fn rule_setting_row(&self, i: u8, j: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some((m, s)) = setting(i, j) else { return panel().into_any_element() };
        let v = self.options.rules.value(m, s);
        let t = Target::RuleSetting(i, j);
        let control = match (&s.kind, &v) {
            (Kind::Choice(all), _) => self.rule_choice(t, all, &v, cx),
            (Kind::Number { .. }, _) => self.rule_number(t, &s.kind, &v, cx),
            (Kind::Switch(_), v) => self.switch(t, *v == Value::Bool(true), self.game_free(), cx),
        };
        let open = self.mod_open.and_then(|w| Some((w, self.card_of(w)?)));
        let on = self.options.rules.is_on(m) && open.as_ref().is_none_or(|(_, c)| c.on);
        div()
            .when(open.is_some_and(|(_, c)| c.rules.len() > 1), |d| d.pl_6())
            .when(!on, |d| d.opacity(0.6))
            .child(self.row(Some(t), s.label, &sentence(s.help), control))
            .into_any_element()
    }

    /// A choice's names side by side, as Settings has them.
    fn rule_choice(&self, t: Target, all: &[Choice], v: &Value, cx: &mut Context<Self>) -> AnyElement {
        let parts = all.iter().map(|c| {
            let value = Value::Word(c.name.to_string());
            widgets::Segment {
                id: SharedString::from(format!("{t:?}-{}", c.name)),
                label: c.label.into(),
                chosen: value == *v,
                lit: false,
                on: self.sets(t, value, cx),
            }
        });
        widgets::segmented(parts.collect()).when(!self.game_free(), |d| d.opacity(0.5)).into_any_element()
    }

    /// A number between its two arrows, as Settings has them.
    fn rule_number(&self, t: Target, kind: &Kind, v: &Value, cx: &mut Context<Self>) -> AnyElement {
        let mut arrow = |up: bool| {
            let to = kind.step(v, up);
            if to == *v { None } else { self.sets(t, to, cx) }
        };
        let (down, up) = (arrow(false), arrow(true));
        widgets::stepper(&format!("{t:?}"), v.to_string(), down, up)
            .when(!self.game_free(), |d| d.opacity(0.5))
            .into_any_element()
    }
}

/// A mod's name, its version and whose it is.
fn name_line(card: &Card, size: gpui::Pixels) -> gpui::Div {
    let small = |text: String| div().flex_none().text_size(px(13.)).text_color(theme::muted_light()).child(text);
    let by = (!card.author.is_empty()).then(|| format!("by {}", card.author));
    let version = Some(card.version.clone()).filter(|v| !v.is_empty());
    div()
        .flex()
        .items_baseline()
        .gap_2()
        .child(div().text_size(size).font_weight(FontWeight::SEMIBOLD).child(card.name.clone()))
        .children([version, by].into_iter().flatten().map(small))
}

/// A mod's picture `side` across, or the first letter of its name; bright
/// while it is on and loaded.
fn tile(card: &Card, side: f32) -> gpui::Div {
    let bright = card.on && card.trouble.is_none();
    let d = div().size(px(side)).flex_none().rounded_md().overflow_hidden();
    if let Some(path) = card.icon.clone() {
        let picture = img(path).size(px(side)).rounded_md().object_fit(ObjectFit::Contain);
        return d.child(picture.when(!bright, |p| p.opacity(0.4)));
    }
    let letter = card.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
    d.flex()
        .items_center()
        .justify_center()
        .text_size(px(side * 0.45))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|d| match bright {
            true => d.bg(theme::accent()).text_color(theme::ink_light()),
            false => d.bg(theme::faint()).text_color(theme::muted_light()),
        })
        .child(letter)
}

/// What a mod has beside its rules, a line each.
fn brings(m: &Mod) -> impl Iterator<Item = &'static str> {
    [
        (
            m.textures.is_some() || !m.pictures.is_empty(),
            "Brings textures of its own, drawn while Textures of mods is on (Settings, Display).",
        ),
        (!m.models.is_empty(), "Brings models of its own, drawn while Models of mods is on (Settings, Display)."),
        (!m.moves.is_empty() || !m.move_sets.is_empty(), "Brings movements of its own."),
        (m.sounds.is_some(), "Brings sounds of its own, played while Sounds of mods is on (Settings, Sound)."),
        (!m.tables.is_empty(), "Changes numbers of the game's own."),
        (!m.disc.is_empty(), "Brings its own versions of files of the disc."),
        (m.text.is_some(), "Brings a translation, shown while Texts of mods is on (Settings, Gameplay)."),
    ]
    .into_iter()
    .filter_map(|(has, line)| has.then_some(line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_has_a_row_and_a_sentence() {
        for (i, r) in piney_rules::all().iter().enumerate() {
            let m = r.manifest();
            assert_eq!(manifest(i as u8).map(|x| x.id), Some(m.id));
            let s = sentence(m.about);
            assert!(s.starts_with(|c: char| c.is_uppercase()) && s.ends_with('.'), "{s}");
            for s in m.settings {
                // A skill's name may begin with a number (2128 Drain).
                assert!(!s.label.starts_with(char::is_lowercase) && !s.help.is_empty(), "{}: {s:?}", m.id);
            }
        }
        assert_eq!(sentence("done."), "Done.");
    }

    /// Every mod the program brings is on the page once, by what it does: the
    /// ones it is itself, then its mods, and the cheats apart. Its mods are off
    /// until the player wants them.
    #[test]
    fn only_cheats_are_under_the_cheats_heading() {
        piney_mods::load_shipped();
        let name = |w: &Which| w.of().map_or_else(|| manifest(w.rules()[0]).unwrap().name.into(), |m| m.name.clone());
        let (rules, cheats) = (Part::Ports.mods(), Part::Cheats.mods());
        assert!(rules.iter().all(|w| !w.cheats()) && cheats.iter().all(|w| w.cheats()));
        assert_eq!(rules.last().map(name).as_deref(), Some("Back to Lia Fail"));
        assert_eq!(cheats.first().map(name).as_deref(), Some("Cheats in PERSONAL"));
        assert!(piney_mods::shipped().iter().flat_map(|m| &m.rules).all(|r| !r.on_by_default));
        assert_eq!(rules.len() + cheats.len(), piney_rules::bundled::ALL.len() + piney_mods::shipped().len());
    }
}
