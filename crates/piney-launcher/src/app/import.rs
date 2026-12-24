//! The save import's chooser, over the window: the PCSX2 memory cards found
//! on this machine ([`crate::pcsx2`]) with the parts' saves each holds,
//! and in Desktop Mode a file or a folder chosen through the system's
//! dialog; then what the import brings and what of the save folder it
//! replaces, asked before anything is written; then the import on a thread
//! and its result line. The pad and the keys work it as the disc finder.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, PathPromptOptions, SharedString, div, prelude::*, px, relative,
};
use piney_data::volume::{Region, Volume};
use piney_desktop::card::savesys::{INFO_COUNT, SaveDataInfo};
use piney_desktop::card::{self, Brought, Imported, Move, Moved, Offered, Take};

use super::{Banner, LIST_PAGE, Launcher, Look, Tone, banner_line, button, panel, shown_path, styled_button};
use crate::nav::Action;
use crate::pcsx2::{Found, Search};
use crate::theme;

/// Why an import cannot start now, if it cannot: nothing ready to play
/// (the build's discs name the save directories), a game holding the card,
/// or a build rewriting the discs.
pub(super) fn blocked(ready: bool, game: bool, building: bool) -> Option<&'static str> {
    match (ready, game, building) {
        (_, true, _) => Some("It waits until the game closes."),
        (_, _, true) => Some("It waits until the build finishes."),
        (false, ..) => Some("Build the game from your discs first."),
        (true, false, false) => None,
    }
}

/// A line of the list: a card found, or (Desktop Mode) a dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Card(usize),
    File,
    Folder,
}

/// What the window is asked to do for the chooser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The system's dialog for a file (`false`) or a folder.
    Dialog {
        folder: bool,
    },
    Close,
}

/// What an import writes: the source's save folders whole (lone slot
/// files into their own slots), or the saves picked into the slots picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Everything,
    Moves(Vec<Move>),
}

/// A place the focus can be while saves are picked: the line that brings
/// everything, one of the source's saves (by its place in `offered`), or
/// the button that imports the saves picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Everything,
    Save(usize),
    Go,
}

/// A source's saves slot by slot beside the port's twelve slots of each
/// part shown, which of them the player picked and the slot each goes to.
pub struct Picking {
    source: PathBuf,
    /// The parts shown, each with the port's slots (a used one's record).
    parts: Vec<(Volume, [Option<SaveDataInfo>; INFO_COUNT])>,
    /// The source's saves, by part and slot.
    offered: Vec<Offered>,
    /// The slot each offered save goes to, once picked.
    to: Vec<Option<usize>>,
    at: Spot,
    /// Whether the source holds save folders, which Everything brings
    /// whole (else lone slot files, each into its own slot).
    whole: bool,
    /// Why the import asked for could not be, said under the lists.
    note: Option<String>,
}

impl Picking {
    /// `source`'s saves that `take` takes beside the card's slots.
    fn new(source: PathBuf, card: &Path, take: Take) -> Result<Picking, String> {
        let mut offered = card::offered(&source, take).map_err(|e| e.to_string())?;
        offered.sort_by_key(|o| (o.part.id(), o.slot));
        let mut shown: Vec<Volume> = match take {
            Take::Part(v) => vec![v],
            Take::All { .. } => offered.iter().map(|o| o.part).collect(),
        };
        shown.dedup();
        let parts = shown.into_iter().map(|v| (v, card::slots(card, v))).collect();
        let at = if offered.is_empty() { Spot::Everything } else { Spot::Save(0) };
        let to = vec![None; offered.len()];
        let whole = card::holds(&source).is_ok_and(|h| !h.is_empty());
        Ok(Picking { source, parts, offered, to, at, whole, note: None })
    }

    /// The places the focus goes through, in order: Import only once a
    /// save is picked.
    pub fn spots(&self) -> Vec<Spot> {
        let saves = (0..self.offered.len()).map(Spot::Save);
        let go = self.to.iter().any(Option::is_some).then_some(Spot::Go);
        std::iter::once(Spot::Everything).chain(saves).chain(go).collect()
    }

    /// The saves picked, as the card's moves.
    pub fn moves(&self) -> Vec<Move> {
        self.offered
            .iter()
            .zip(&self.to)
            .filter_map(|(o, to)| to.map(|to| Move { part: o.part, from: o.slot, to }))
            .collect()
    }

    fn move_by(&mut self, by: isize) {
        let spots = self.spots();
        let here = spots.iter().position(|&s| s == self.at).unwrap_or(0);
        self.at = spots[here.saturating_add_signed(by).min(spots.len() - 1)];
    }

    /// The port's slots of part `v`.
    fn port(&self, v: Volume) -> [Option<SaveDataInfo>; INFO_COUNT] {
        self.parts.iter().find(|(p, _)| *p == v).map_or([None; INFO_COUNT], |(_, s)| *s)
    }

    /// The other pick of save `i`'s part that goes to `slot`, if one does.
    fn taken(&self, i: usize, slot: usize) -> Option<usize> {
        let part = self.offered[i].part;
        (0..self.offered.len()).find(|&j| j != i && self.offered[j].part == part && self.to[j] == Some(slot))
    }

    /// Where save `i` goes when picked: its own slot number if that is
    /// empty in the port, else the first empty one; failing those its own
    /// slot, else the first, written over. Never a slot another pick has.
    fn default_to(&self, i: usize) -> usize {
        let (own, port) = (self.offered[i].slot, self.port(self.offered[i].part));
        let free = |s: usize| self.taken(i, s).is_none();
        let empty = |s: usize| port[s].is_none() && free(s);
        std::iter::once(own)
            .filter(|&s| empty(s))
            .chain((0..INFO_COUNT).filter(|&s| empty(s)))
            .chain(std::iter::once(own).filter(|&s| free(s)))
            .chain((0..INFO_COUNT).filter(|&s| free(s)))
            .next()
            .unwrap_or(own)
    }

    /// Save `i` picked (to its default slot), or left out again.
    fn toggle(&mut self, i: usize) {
        self.to[i] = match self.to[i] {
            Some(_) => None,
            None => Some(self.default_to(i)),
        };
    }

    /// Save `i` sent to the next slot `by`'s way that no other pick has,
    /// round the twelve; picked first if it was not.
    fn step(&mut self, i: usize, by: isize) {
        let Some(now) = self.to[i] else {
            self.to[i] = Some(self.default_to(i));
            return;
        };
        let n = INFO_COUNT as isize;
        let next = (1..n)
            .map(|k| (now as isize + by.signum() * k).rem_euclid(n) as usize)
            .find(|&s| self.taken(i, s).is_none());
        if let Some(s) = next {
            self.to[i] = Some(s);
        }
    }

    /// Save `i` sent to `slot`; a pick that had it takes save `i`'s old
    /// slot (or is left out, when save `i` was not picked).
    fn send(&mut self, i: usize, slot: usize) {
        if let Some(j) = self.taken(i, slot) {
            self.to[j] = self.to[i];
        }
        self.to[i] = Some(slot);
    }

    /// The pick of part `v` going to the port's `slot`, if one does.
    fn incoming(&self, v: Volume, slot: usize) -> Option<&Offered> {
        self.offered.iter().zip(&self.to).find(|(o, to)| o.part == v && **to == Some(slot)).map(|(o, _)| o)
    }
}

/// Where the chooser is.
enum Stage {
    List,
    /// A source chosen: its saves beside the port's, being picked.
    Slots(Picking),
    /// What the import brings, waiting for the player's word.
    Confirm {
        picking: Picking,
        plan: Plan,
        brought: Vec<Brought>,
    },
    Running {
        source: PathBuf,
        rx: Receiver<Result<Imported, String>>,
    },
    /// The result line.
    Done(Banner),
}

pub struct Importer {
    take: Take,
    search: Search,
    dialogs: bool,
    chosen: usize,
    stage: Stage,
    /// A source with nothing to take, said under the list.
    note: Option<String>,
}

/// A source's name as the chooser says it.
fn name_of(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn list(brought: &[Brought]) -> String {
    brought.iter().map(Brought::said).collect::<Vec<_>>().join(", ")
}

/// What a source brings, said.
pub(super) fn bring_text(source: &Path, brought: &[Brought]) -> String {
    format!("From {}: {}.", name_of(source), list(brought))
}

/// What of the save folder an import replaces, said: those saves are
/// kept in a backup folder beside it first.
pub(super) fn replace_text(brought: &[Brought]) -> String {
    let replaced: Vec<String> = brought
        .iter()
        .filter(|b| b.replaces > 0)
        .map(|b| match b.slot {
            Some(Moved { to, over: Some(o), .. }) => {
                format!("{} in {} slot {}", card::named(&o), b.part.name(), to + 1)
            }
            Some(m) => format!("{} slot {}", b.part.name(), m.to + 1),
            None if b.replaces == 1 => format!("{}'s save", b.part.name()),
            None => format!("{}'s {} saves", b.part.name(), b.replaces),
        })
        .collect();
    let kept = match brought.iter().map(|b| b.replaces).sum::<usize>() {
        0 => return "None of the saves in your save folder are replaced.".into(),
        1 => "It is",
        _ => "They are",
    };
    format!(
        "This replaces {} in your save folder. {kept} kept in a backup folder beside it first, not deleted.",
        replaced.join(", ")
    )
}

/// The result line: what was copied, and the backup folder kept.
pub(super) fn result_text(source: &Path, done: &Imported) -> String {
    let kept = done.backup.as_deref().map_or_else(String::new, |b| {
        format!(" The saves it replaced are kept in {} beside your save folder.", name_of(b))
    });
    format!("Imported from {}: {}.{kept}", name_of(source), list(&done.brought))
}

/// A play time (1/60 s) as hours, minutes and seconds.
pub(crate) fn time_text(playtime: i32) -> String {
    let s = playtime.max(0) / 60;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

impl Importer {
    /// The chooser for `take`'s saves over the cards `search` found; the
    /// system's dialogs offered when `dialogs`. The first card holding
    /// what is taken is chosen.
    pub fn new(take: Take, search: Search, dialogs: bool) -> Importer {
        let part = match take {
            Take::Part(v) => Some(v),
            Take::All { .. } => None,
        };
        let chosen = search.cards.iter().position(|c| c.has(part)).unwrap_or(0);
        Importer { take, search, dialogs, chosen, stage: Stage::List, note: None }
    }

    pub fn lines(&self) -> Vec<Line> {
        let dialogs = self.dialogs.then_some([Line::File, Line::Folder]).into_iter().flatten();
        (0..self.search.cards.len()).map(Line::Card).chain(dialogs).collect()
    }

    pub fn running(&self) -> bool {
        matches!(self.stage, Stage::Running { .. })
    }

    /// The item of the scrolled list the focus is on, if it is in one.
    pub fn scroll_item(&self) -> Option<usize> {
        match &self.stage {
            Stage::List => Some(self.chosen),
            Stage::Slots(p) => match p.at {
                Spot::Everything => Some(0),
                Spot::Save(i) => {
                    let o = p.offered[i];
                    let part = p.parts.iter().position(|(v, _)| *v == o.part)?;
                    // The Everything line, then each part's heading and twelve rows.
                    Some(1 + part * (INFO_COUNT + 1) + 1 + o.slot)
                }
                Spot::Go => None,
            },
            _ => None,
        }
    }

    fn move_by(&mut self, by: isize) {
        let last = self.lines().len().saturating_sub(1);
        self.chosen = self.chosen.saturating_add_signed(by).min(last);
    }

    /// One press of the pad or a key; `card` the save folder, `free`
    /// whether an import can start now.
    pub fn act(&mut self, a: Action, card: &Path, free: bool) -> Option<Ask> {
        match (&mut self.stage, a) {
            (Stage::List, Action::Up) => self.move_by(-1),
            (Stage::List, Action::Down) => self.move_by(1),
            (Stage::List, Action::PrevPage) => self.move_by(-LIST_PAGE),
            (Stage::List, Action::NextPage) => self.move_by(LIST_PAGE),
            (Stage::List, Action::Choose) => {
                let line = self.lines().get(self.chosen).copied()?;
                return self.pick(line, card);
            }
            (Stage::List | Stage::Done(_), Action::Back) | (Stage::Done(_), Action::Choose) => return Some(Ask::Close),
            (Stage::Slots(p), Action::Up) => p.move_by(-1),
            (Stage::Slots(p), Action::Down) => p.move_by(1),
            (Stage::Slots(p), Action::PrevPage) => p.move_by(-LIST_PAGE),
            (Stage::Slots(p), Action::NextPage) => p.move_by(LIST_PAGE),
            (Stage::Slots(p), Action::Left | Action::Right) => {
                if let Spot::Save(i) = p.at {
                    p.step(i, if a == Action::Left { -1 } else { 1 });
                }
            }
            (Stage::Slots(p), Action::Choose) => match p.at {
                Spot::Save(i) => p.toggle(i),
                Spot::Everything => self.confirm(Plan::Everything, card),
                Spot::Go => {
                    let moves = p.moves();
                    if !moves.is_empty() {
                        self.confirm(Plan::Moves(moves), card);
                    }
                }
            },
            (Stage::Slots(_), Action::Back) => self.stage = Stage::List,
            (Stage::Confirm { .. }, Action::Choose) if free => self.start(card.to_path_buf()),
            (Stage::Confirm { .. }, Action::Back) => {
                if let Stage::Confirm { picking, .. } = std::mem::replace(&mut self.stage, Stage::List) {
                    self.stage = Stage::Slots(picking);
                }
            }
            _ => {}
        }
        None
    }

    /// A line taken (by the pad, or a click).
    pub fn pick(&mut self, line: Line, card: &Path) -> Option<Ask> {
        if let Some(at) = self.lines().iter().position(|&l| l == line) {
            self.chosen = at;
        }
        match line {
            Line::Card(i) => {
                let path = self.search.cards.get(i)?.path.clone();
                self.choose(path, card);
                None
            }
            Line::File => Some(Ask::Dialog { folder: false }),
            Line::Folder => Some(Ask::Dialog { folder: true }),
        }
    }

    /// A place clicked while saves are picked: the focus put there and
    /// it taken, as A would.
    pub fn tap(&mut self, spot: Spot, card: &Path, free: bool) {
        if let Stage::Slots(p) = &mut self.stage {
            p.at = spot;
            self.act(Action::Choose, card, free);
        }
    }

    /// Save `i`'s slot arrows clicked: the focus put on it, its slot
    /// stepped as Left or Right would.
    pub fn tap_step(&mut self, i: usize, by: isize) {
        if let Stage::Slots(p) = &mut self.stage {
            p.at = Spot::Save(i);
            p.step(i, by);
        }
    }

    /// One of the port's slots clicked: the save the focus is on, if it
    /// is part `v`'s, sent there.
    pub fn tap_port(&mut self, v: Volume, slot: usize) {
        if let Stage::Slots(p) = &mut self.stage
            && let Spot::Save(i) = p.at
            && p.offered[i].part == v
        {
            p.send(i, slot);
        }
    }

    /// `source` read for its saves beside the card's slots, to be picked;
    /// or why there is nothing to take said under the list.
    pub fn choose(&mut self, source: PathBuf, card: &Path) {
        match guarded(|| Picking::new(source, card, self.take)) {
            Ok(p) => {
                self.note = None;
                self.stage = Stage::Slots(p);
            }
            Err(e) => {
                self.note = Some(e);
                self.stage = Stage::List;
            }
        }
    }

    /// What `plan` would bring onto `card`, asked about; or why not, said
    /// under the picks.
    fn confirm(&mut self, plan: Plan, card: &Path) {
        let Stage::Slots(mut picking) = std::mem::replace(&mut self.stage, Stage::List) else { return };
        let (take, source) = (self.take, picking.source.clone());
        let brought = guarded(|| {
            let done = match &plan {
                Plan::Everything => card::preview(&source, card, take),
                Plan::Moves(moves) => card::preview_moves(&source, card, take, moves),
            };
            done.map_err(|e| e.to_string())
        });
        self.stage = match brought {
            Ok(brought) => {
                picking.note = None;
                Stage::Confirm { picking, plan, brought }
            }
            Err(e) => {
                picking.note = Some(e);
                Stage::Slots(picking)
            }
        };
    }

    /// The asked-about import started on a thread.
    fn start(&mut self, card: PathBuf) {
        let Stage::Confirm { picking, plan, .. } = &self.stage else { return };
        let (source, take, plan) = (picking.source.clone(), self.take, plan.clone());
        let (tx, rx) = channel();
        let from = source.clone();
        std::thread::spawn(move || {
            let _ = tx.send(guarded(|| {
                let done = match &plan {
                    Plan::Everything => card::import(&from, &card, take),
                    Plan::Moves(moves) => card::import_moves(&from, &card, take, moves),
                };
                done.map_err(|e| e.to_string())
            }));
        });
        self.stage = Stage::Running { source, rx };
    }

    /// The import's end taken, when it has come: the result line, and
    /// for the log what happened. None while nothing changed.
    pub fn poll(&mut self) -> Option<String> {
        let Stage::Running { source, rx } = &self.stage else { return None };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("the import stopped".into()),
        };
        let line = match &result {
            Ok(done) => Banner { tone: Tone::Good, text: result_text(source, done) },
            Err(e) => Banner { tone: Tone::Bad, text: format!("Nothing was imported: {}", shown_path(Path::new(e))) },
        };
        let log = format!("import from {}: {}", source.display(), line.text);
        self.stage = Stage::Done(line);
        Some(log)
    }
}

/// `f` run, a panic (a disc's tables unreadable) made its error.
fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|e| {
        let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
        Err(why.unwrap_or_else(|| "the import failed".into()))
    })
}

impl Launcher {
    /// Why an import cannot start now, if it cannot.
    pub(super) fn import_blocked(&self) -> Option<&'static str> {
        blocked(Region::ALL.into_iter().any(|r| self.library.ready(r) > 0), self.game.is_some(), self.job.is_some())
    }

    /// The chooser opened for `take`, the cards looked for afresh.
    pub(super) fn open_importer(&mut self, take: Take) {
        let search = guarded(|| Ok(Search::here(self.program.parent()))).unwrap_or_default();
        self.note(&format!("import: {} PCSX2 card(s) found in {} folder(s)", search.cards.len(), search.looked.len()));
        self.importer = Some(Importer::new(take, search, !crate::found::game_mode()));
        self.list_scroll.scroll_to_item(0);
    }

    /// What the chooser asked for, done.
    fn import_ask(&mut self, ask: Option<Ask>, cx: &mut Context<Self>) {
        match ask {
            Some(Ask::Close) => self.importer = None,
            Some(Ask::Dialog { folder }) => self.import_dialog(folder, cx),
            None => {}
        }
        if let Some(item) = self.importer.as_ref().and_then(Importer::scroll_item) {
            self.list_scroll.scroll_to_item(item);
        }
    }

    pub(super) fn act_in_importer(&mut self, a: Action, cx: &mut Context<Self>) {
        let (card, free) = (self.card(), self.import_blocked().is_none());
        let ask = self.importer.as_mut().and_then(|i| i.act(a, &card, free));
        self.import_ask(ask, cx);
    }

    /// The system's dialog for a card file, a slot file or a folder.
    fn import_dialog(&mut self, folder: bool, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn(async move |this, cx| {
            let answer = rx.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(Ok(Some(mut paths))) => {
                        let card = this.card();
                        if let (Some(p), Some(i)) = (paths.pop(), this.importer.as_mut()) {
                            i.choose(p, &card);
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(e)) => this.dialog_failed(&format!("{e:#}")),
                    Err(_) => this.dialog_failed("it closed without an answer"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The import's end noticed: whether anything changed.
    pub(super) fn poll_import(&mut self) -> bool {
        let Some(log) = self.importer.as_mut().and_then(Importer::poll) else { return false };
        self.note(&log);
        true
    }

    /// The chooser, over the window.
    pub(super) fn importer_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let imp = self.importer.as_ref()?;
        let (title, mut about) = match imp.take {
            Take::Part(v) => (
                format!("Import {} saves", v.name()),
                format!("{}'s saves from a PCSX2 memory card, copied into your save folder.", v.name()),
            ),
            Take::All { .. } => (
                "Import saves".to_string(),
                "The .hack saves on a PCSX2 memory card, copied into your save folder.".to_string(),
            ),
        };
        if matches!(imp.stage, Stage::Slots(_)) {
            about = "Pick the saves to bring and the slot each goes to. Nothing is written until you confirm.".into();
        }
        let wide = matches!(imp.stage, Stage::Slots(_));
        let (body, hints, buttons): (AnyElement, &str, Vec<AnyElement>) = match &imp.stage {
            Stage::List => (self.import_list(imp, cx), "A  choose     B  close", vec![]),
            Stage::Slots(p) => {
                let hints = match p.at {
                    Spot::Save(_) => "A  pick     Left / Right  slot     B  back",
                    Spot::Everything => "A  bring everything     B  back",
                    Spot::Go => "A  import     B  back",
                };
                let back = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.act_in_importer(Action::Back, cx);
                    cx.notify();
                });
                let go = cx.listener(|this, _: &ClickEvent, _, cx| {
                    let (card, free) = (this.card(), this.import_blocked().is_none());
                    if let Some(imp) = this.importer.as_mut() {
                        imp.tap(Spot::Go, &card, free);
                    }
                    cx.notify();
                });
                let label = match p.moves().len() {
                    0 => "Import".to_string(),
                    1 => "Import 1 save".to_string(),
                    n => format!("Import {n} saves"),
                };
                let buttons = vec![
                    styled_button("import-back", "Back", Look::Secondary, true, false, back).into_any_element(),
                    button("import-go", label, !p.moves().is_empty(), p.at == Spot::Go, go).into_any_element(),
                ];
                (self.import_picks(p, cx), hints, buttons)
            }
            Stage::Confirm { picking, brought, .. } => {
                let source = &picking.source;
                let blocked = self.import_blocked();
                let text = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_size(px(15.))
                    .child(bring_text(source, brought))
                    .child(replace_text(brought))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme::muted_light())
                            .child(format!("Save folder: {}", shown_path(&self.card()))),
                    )
                    .children(blocked.map(|b| div().text_color(theme::warn()).child(b)));
                let back = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.act_in_importer(Action::Back, cx);
                    cx.notify();
                });
                let go = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.act_in_importer(Action::Choose, cx);
                    cx.notify();
                });
                let buttons = vec![
                    styled_button("import-back", "Back", Look::Secondary, true, false, back).into_any_element(),
                    button("import-go", "Import", blocked.is_none(), self.show_focus, go).into_any_element(),
                ];
                (text.into_any_element(), "A  import     B  back", buttons)
            }
            Stage::Running { .. } => (div().text_size(px(15.)).child("Importing...").into_any_element(), "", vec![]),
            Stage::Done(line) => {
                let close = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.importer = None;
                    cx.notify();
                });
                let buttons = vec![button("import-done", "Close", true, self.show_focus, close).into_any_element()];
                (banner_line(line), "A  close", buttons)
            }
        };
        let close = cx.listener(|this, _: &ClickEvent, _, cx| {
            if !this.importer.as_ref().is_some_and(Importer::running) {
                this.importer = None;
            }
            cx.notify();
        });
        let buttons = if buttons.is_empty() && !imp.running() {
            vec![button("import-close", "Close", true, false, close).into_any_element()]
        } else {
            buttons
        };
        Some(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme::scrim())
                .child(
                    panel()
                        .w(relative(if wide { 0.9 } else { 0.82 }))
                        .max_w(px(if wide { 1080. } else { 920. }))
                        .max_h(relative(if wide { 0.9 } else { 0.8 }))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_5()
                        .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(about))
                        .child(body)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().text_size(px(12.)).text_color(theme::muted_light()).child(hints))
                                .child(div().flex().gap_2().children(buttons)),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The cards found and the dialogs' lines, the chosen one rimmed.
    fn import_list(&self, imp: &Importer, cx: &mut Context<Self>) -> AnyElement {
        let part = match imp.take {
            Take::Part(v) => Some(v),
            Take::All { .. } => None,
        };
        let lines = imp.lines().into_iter().enumerate().map(|(i, line)| {
            let chosen = i == imp.chosen;
            let (name, under, holds): (String, String, Option<&Found>) = match line {
                Line::Card(c) => {
                    let found = &imp.search.cards[c];
                    let folder = found.path.parent().map(shown_path).unwrap_or_default();
                    (name_of(&found.path), folder, Some(found))
                }
                Line::File => (
                    "Choose a file...".into(),
                    "A .ps2 memory card, or one slot file (dhdata01 to dhdata12)".into(),
                    None,
                ),
                Line::Folder => (
                    "Choose a folder...".into(),
                    "A folder memory card, or a save folder exported from one (BASLUS- or BISLPS-...DOTHACK)".into(),
                    None,
                ),
            };
            let aside: AnyElement = match holds.map(|f| &f.holds) {
                Some(Ok(parts)) if parts.is_empty() => {
                    div().text_size(px(13.)).text_color(theme::muted_light()).child("No .hack saves").into_any_element()
                }
                Some(Ok(parts)) => div()
                    .flex()
                    .gap_2()
                    .children(parts.iter().map(|&(v, n)| held(v, n, part.is_none_or(|p| p == v))))
                    .into_any_element(),
                Some(Err(_)) => {
                    div().text_size(px(13.)).text_color(theme::warn()).child("Cannot be read").into_any_element()
                }
                None => div().into_any_element(),
            };
            div()
                .id(SharedString::from(format!("import-line-{i}")))
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_1p5()
                .rounded_md()
                .cursor_pointer()
                .border_2()
                .border_color(if chosen { theme::focus() } else { theme::clear() })
                .when(chosen, |d| d.bg(theme::hover()))
                .hover(|s| s.bg(theme::hover()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(div().text_size(px(12.)).text_color(theme::muted_light()).truncate().child(under)),
                )
                .child(div().flex_none().child(aside))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let card = this.card();
                    let ask = this.importer.as_mut().and_then(|imp| imp.pick(line, &card));
                    this.import_ask(ask, cx);
                    cx.notify();
                }))
        });
        let empty = imp.search.cards.is_empty().then(|| {
            let looked = if imp.search.looked.is_empty() {
                "PCSX2's memcards folder is not on this computer".to_string()
            } else {
                format!("Looked in {}", imp.search.looked.iter().map(|p| shown_path(p)).collect::<Vec<_>>().join(", "))
            };
            let more =
                if imp.dialogs { "Choose the card below." } else { "Open piney apples in Desktop Mode to choose one." };
            div()
                .flex()
                .flex_col()
                .gap_1()
                .text_size(px(14.))
                .child("No PCSX2 memory card was found.")
                .child(div().text_color(theme::muted_light()).child(format!("{looked}. {more}")))
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .children(empty)
            .child(
                div()
                    .id("import-list")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .children(lines),
            )
            .children(imp.note.as_ref().map(|n| {
                banner_line(&Banner {
                    tone: Tone::Bad,
                    text: format!("Nothing to import: {}", shown_path(Path::new(n))),
                })
            }))
            .into_any_element()
    }
    /// The saves of the source beside the port's slots, part by part: the
    /// line that brings everything, then each part's heading and its twelve
    /// slots, the card's on the left and the save folder's on the right.
    fn import_picks(&self, p: &Picking, cx: &mut Context<Self>) -> AnyElement {
        let under = match (p.whole, self.importer.as_ref().map(|i| i.take)) {
            (true, Some(Take::Part(v))) => {
                format!(
                    "The card's {} save folder as it is, in place of yours. Yours is kept in a backup folder.",
                    v.name()
                )
            }
            (true, _) => {
                "The card's save folders as they are, in place of yours. Yours are kept in a backup folder.".into()
            }
            (false, _) => "Each save into its own slot number.".into(),
        };
        let everything = div()
            .id("import-everything")
            .flex()
            .flex_col()
            .px_3()
            .py_1p5()
            .rounded_md()
            .cursor_pointer()
            .border_2()
            .border_color(if p.at == Spot::Everything { theme::focus() } else { theme::clear() })
            .when(p.at == Spot::Everything, |d| d.bg(theme::hover()))
            .hover(|s| s.bg(theme::hover()))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("Bring everything"))
            .child(div().text_size(px(12.)).text_color(theme::muted_light()).child(under))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                let (card, free) = (this.card(), this.import_blocked().is_none());
                if let Some(imp) = this.importer.as_mut() {
                    imp.tap(Spot::Everything, &card, free);
                }
                cx.notify();
            }))
            .into_any_element();
        let mut rows = vec![everything];
        for &(v, port) in &p.parts {
            rows.push(part_heading(v, &name_of(&p.source)));
            rows.extend((0..INFO_COUNT).map(|slot| self.pick_row(p, v, slot, &port, cx)));
        }
        let none = p.offered.is_empty().then(|| {
            div().text_size(px(14.)).text_color(theme::muted_light()).child("No saves on it to pick one by one.")
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(
                div()
                    .id("import-picks")
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .children(rows),
            )
            .children(none)
            .children(p.note.as_ref().map(|n| {
                banner_line(&Banner {
                    tone: Tone::Bad,
                    text: format!("Nothing to import: {}", shown_path(Path::new(n))),
                })
            }))
            .into_any_element()
    }

    /// Slot `slot` of part `v`: the card's save there (pickable, with the
    /// slot it goes to), and the save folder's slot (what is there, or
    /// the pick coming into it and what that replaces).
    fn pick_row(
        &self,
        p: &Picking,
        v: Volume,
        slot: usize,
        port: &[Option<SaveDataInfo>; INFO_COUNT],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let accent = theme::volume(v);
        let label = |n: usize| {
            div()
                .w(px(52.))
                .flex_none()
                .text_size(px(12.))
                .text_color(theme::muted_light())
                .child(format!("Slot {}", n + 1))
        };
        let left: AnyElement = match p.offered.iter().position(|o| o.part == v && o.slot == slot) {
            None => div()
                .flex()
                .flex_1()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .border_2()
                .border_color(theme::clear())
                .opacity(0.45)
                .child(div().w(px(12.)).flex_none())
                .child(label(slot))
                .child(div().text_size(px(13.)).text_color(theme::muted_light()).child("Empty"))
                .into_any_element(),
            Some(i) => {
                let o = p.offered[i];
                let to = p.to[i];
                let chosen = p.at == Spot::Save(i);
                let replacing = to.is_some_and(|t| port[t].is_some());
                let arrow = |glyph: &'static str, by: isize| {
                    div()
                        .id(SharedString::from(format!("import-step-{i}-{by}")))
                        .px_1p5()
                        .rounded_sm()
                        .cursor_pointer()
                        .text_color(theme::muted_light())
                        .hover(|s| s.bg(theme::faint()).text_color(theme::ink_light()))
                        .child(glyph)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            if let Some(imp) = this.importer.as_mut() {
                                imp.tap_step(i, by);
                            }
                            cx.notify();
                        }))
                };
                let target = to.map(|t| {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_1()
                        .text_size(px(13.))
                        .child(arrow("‹", -1))
                        .child(
                            div()
                                .w(px(52.))
                                .text_center()
                                .text_color(if replacing { theme::warn() } else { theme::ink_light() })
                                .child(format!("to {}", t + 1)),
                        )
                        .child(arrow("›", 1))
                });
                div()
                    .id(SharedString::from(format!("import-save-{i}")))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .border_2()
                    .border_color(if chosen { theme::focus() } else { theme::clear() })
                    .when(chosen, |d| d.bg(theme::hover()))
                    .hover(|s| s.bg(theme::hover()))
                    .child(
                        div()
                            .size(px(12.))
                            .flex_none()
                            .rounded_full()
                            .border_2()
                            .border_color(if to.is_some() { accent } else { theme::line_strong() })
                            .when(to.is_some(), |d| d.bg(accent)),
                    )
                    .child(label(slot))
                    .child(save_text(&o.info))
                    .children(target)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let (card, free) = (this.card(), this.import_blocked().is_none());
                        if let Some(imp) = this.importer.as_mut() {
                            imp.tap(Spot::Save(i), &card, free);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            }
        };
        let aims = matches!(p.at, Spot::Save(i) if p.offered[i].part == v);
        let right = match (p.incoming(v, slot), port[slot]) {
            (Some(o), over) => {
                let (tag, mark) = match over {
                    Some(r) => (format!("Replaces {}", card::named(&r)), theme::warn()),
                    None => ("New".to_string(), theme::good()),
                };
                div().flex().flex_1().min_w_0().items_center().gap_2().child(save_text(&o.info)).child(pill(tag, mark))
            }
            (None, Some(r)) => div().flex().flex_1().min_w_0().child(save_text(&r)),
            (None, None) => {
                div().flex().flex_1().text_size(px(13.)).text_color(theme::muted_light()).opacity(0.6).child("Empty")
            }
        };
        let right = div()
            .id(SharedString::from(format!("import-port-{}-{slot}", v.id())))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .rounded_md()
            .border_2()
            .border_color(theme::clear())
            .when(aims, |d| d.cursor_pointer().hover(|s| s.bg(theme::hover())))
            .child(label(slot))
            .child(right)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(imp) = this.importer.as_mut() {
                    imp.tap_port(v, slot);
                }
                cx.notify();
            }));
        div()
            .flex()
            .gap_3()
            .child(left)
            .child(div().w(px(1.)).flex_none().bg(theme::line()))
            .child(right)
            .into_any_element()
    }
}

/// A part's heading over its slots: its number and name in its colour,
/// and what each column is.
fn part_heading(v: Volume, card: &str) -> AnyElement {
    let column = |text: String| div().flex_1().px_3().text_size(px(12.)).text_color(theme::muted_light()).child(text);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pt_3()
        .pb_1()
        .child(
            div()
                .flex()
                .items_baseline()
                .gap_3()
                .px_3()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::volume(v))
                        .child(format!("VOL. {}", v.number())),
                )
                .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(v.name())),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(column(format!("On {card}")))
                .child(div().w(px(1.)).flex_none())
                .child(column("In your save folder".into())),
        )
        .into_any_element()
}

/// A save as its record says it: the name, its level and play time.
pub(super) fn save_text(info: &SaveDataInfo) -> AnyElement {
    let name = piney_data::tables::sjis::decode(info.name());
    let name = if name.trim().is_empty() { "No name".to_string() } else { name };
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_baseline()
        .gap_3()
        .child(div().min_w_0().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(name))
        .child(
            div().flex_none().text_size(px(12.)).text_color(theme::muted_light()).child(format!("Lv {}", info.level)),
        )
        .child(div().flex_none().text_size(px(12.)).text_color(theme::muted_light()).child(time_text(info.playtime)))
        .into_any_element()
}

/// A short word in its colour, as the Library's state pills.
fn pill(text: String, mark: gpui::Rgba) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .px_2()
        .rounded_sm()
        .bg(gpui::Rgba { a: 0.16, ..mark })
        .child(div().size(px(7.)).rounded_full().bg(mark))
        .child(div().text_size(px(12.)).text_color(theme::ink_light()).child(text))
        .into_any_element()
}

/// A part a card holds: its colour, its name and its saves; dimmed when
/// the import is another part's.
fn held(v: Volume, saves: usize, taken: bool) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .px_2()
        .rounded_sm()
        .bg(gpui::Rgba { a: 0.16, ..theme::volume(v) })
        .when(!taken, |d| d.opacity(0.4))
        .child(div().size(px(7.)).rounded_full().bg(theme::volume(v)))
        .child(div().text_size(px(12.)).text_color(theme::ink_light()).child(format!("{} {saves}", v.name())))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_waits_for_the_game_and_the_build() {
        assert_eq!(blocked(true, false, false), None);
        assert_eq!(blocked(true, true, false), Some("It waits until the game closes."));
        assert_eq!(blocked(true, false, true), Some("It waits until the build finishes."));
        assert_eq!(blocked(false, false, false), Some("Build the game from your discs first."));
        assert!(blocked(false, true, true).is_some());
    }

    /// A scratch folder beside the test binary, made empty.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::current_exe().unwrap().with_file_name(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The chooser as Game Mode has it (no dialogs), worked by presses
    /// alone: the card holding the part chosen first, A asks, A again
    /// while a game runs does nothing, A imports on the thread, the
    /// result line says what came and where the old saves went, A closes.
    #[test]
    fn game_mode_imports_by_the_pad() {
        // The parts' save folder names are in their tables: none without them (CI).
        if ![Volume::Inf, Volume::Mut].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        use piney_desktop::card::own_dir_name;
        let root = scratch("piney-launcher-import-pad");
        let (inf, mutation) = (own_dir_name(Volume::Inf), own_dir_name(Volume::Mut));
        let mut index = vec![0u8; 336];
        index[28] = 1;
        let dir = |name: &'static str| (name, vec![(name, index.clone()), ("dhdata02", vec![7u8; 0x8d84])]);
        let memcards = root.join("memcards");
        std::fs::create_dir_all(&memcards).unwrap();
        std::fs::write(memcards.join("Mcd001.ps2"), piney_data::ps2card::image(&[dir(inf)], false).unwrap()).unwrap();
        let both = piney_data::ps2card::image(&[dir(inf), dir(mutation)], false).unwrap();
        std::fs::write(memcards.join("Mcd002.ps2"), both).unwrap();
        let card = root.join("data").join("memcard").join("slot1");
        std::fs::create_dir_all(card.join(mutation)).unwrap();
        std::fs::write(card.join(mutation).join(mutation), &index).unwrap();
        let cards = crate::pcsx2::cards_in(&memcards)
            .into_iter()
            .map(|path| Found { holds: card::holds(&path).map_err(|e| e.to_string()), path })
            .collect();
        let search = Search { cards, looked: vec![memcards] };
        let mut imp = Importer::new(Take::Part(Volume::Mut), search.clone(), false);
        assert_eq!(imp.lines(), [Line::Card(0), Line::Card(1)]);
        assert_eq!(imp.chosen, 1, "the first card holding Mutation's saves");
        assert_eq!(imp.act(Action::Down, &card, true), None);
        assert_eq!(imp.act(Action::Choose, &card, true), None);
        assert!(matches!(&imp.stage, Stage::Slots(p) if p.at == Spot::Save(0)), "its saves to pick");
        imp.act(Action::Up, &card, true);
        assert_eq!(imp.act(Action::Choose, &card, true), None, "Bring everything");
        let Stage::Confirm { brought, .. } = &imp.stage else { panic!("not asking") };
        assert_eq!(brought, &[b(Volume::Mut, None, 1, 1)]);
        assert_eq!(imp.act(Action::Choose, &card, false), None);
        assert!(matches!(imp.stage, Stage::Confirm { .. }), "a game running: nothing written");
        imp.act(Action::Choose, &card, true);
        assert!(imp.running());
        let log = loop {
            if let Some(log) = imp.poll() {
                break log;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let Stage::Done(line) = &imp.stage else { panic!("no result") };
        assert_eq!(line.tone, Tone::Good, "{log}");
        assert!(
            line.text
                .starts_with("Imported from Mcd002.ps2: Mutation: 1 save. The saves it replaced are kept in backup-")
        );
        assert_eq!(std::fs::read(card.join(mutation).join("dhdata02")).unwrap(), vec![7u8; 0x8d84]);
        assert!(!card.join(inf).exists(), "only the part asked for");
        assert_eq!(imp.act(Action::Choose, &card, true), Some(Ask::Close));
        // Infection's card asked of for Mutation: said, nothing asked.
        let mut imp = Importer::new(Take::Part(Volume::Mut), search.clone(), false);
        imp.act(Action::Up, &card, true);
        imp.act(Action::Choose, &card, true);
        assert!(matches!(imp.stage, Stage::List) && imp.note.is_some());
        assert_eq!(imp.act(Action::Back, &card, true), Some(Ask::Close));
        // On the desktop the dialogs follow the cards.
        let mut imp = Importer::new(Take::All { hint: None }, search, true);
        assert_eq!(imp.lines()[2..], [Line::File, Line::Folder]);
        imp.act(Action::NextPage, &card, true);
        assert_eq!(imp.act(Action::Choose, &card, true), Some(Ask::Dialog { folder: true }));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A Library row offers Import saves beside Play once its part is
    /// built and current; Settings' row is the same in Game Mode as on the
    /// desktop.
    #[test]
    fn where_import_is_offered() {
        use crate::library::{State, Why};
        let row = super::super::row_targets(Volume::Out, &State::Ready);
        assert_eq!(row, [super::super::Target::Import(Some(Volume::Out)), super::super::Target::Volume(Volume::Out)]);
        for s in [State::NoDisc, State::ReadyToBuild, State::NeedsRebuild(Why::OtherVersion)] {
            assert_eq!(super::super::row_targets(Volume::Out, &s), [super::super::Target::Volume(Volume::Out)]);
        }
    }

    fn b(part: Volume, slot: Option<Moved>, saves: usize, replaces: usize) -> Brought {
        Brought { part, slot, saves, replaces }
    }

    /// A used slot's record for `name` at `level`.
    fn info(name: &str, level: i8) -> SaveDataInfo {
        let mut n = [0u8; 18];
        n[..name.len()].copy_from_slice(name.as_bytes());
        SaveDataInfo { status: 1, level, name: n, ..SaveDataInfo::default() }
    }

    /// Infection's save of `name` at `level`.
    fn save(name: &str, level: u8) -> Vec<u8> {
        use piney_data::save::offset;
        let mut s = piney_data::save::SaveData::new();
        s.bytes_mut()[..name.len()].copy_from_slice(name.as_bytes());
        s.set_u8(offset::SPC_PARAM + offset::SPC_LEVEL, level);
        s.bytes().to_vec()
    }

    /// The slot each save picked goes to.
    fn picks(imp: &Importer) -> Vec<Option<usize>> {
        let Stage::Slots(p) = &imp.stage else { panic!("not picking") };
        p.to.clone()
    }

    /// Saves picked by the pad: Kite (card slot 1) and Orca (3), the port's
    /// slot 1 holding BlackRose. A sends Kite to the first empty slot (2),
    /// Orca to its own (3); Left steps Orca past Kite's slot onto 1, over
    /// BlackRose. Import asks, naming BlackRose; B keeps the picks; A
    /// imports once no game runs, BlackRose kept in the backup. Then a
    /// port slot click and an arrow move a pick, A leaves it out, Bring
    /// everything asks for the whole folder, and B steps back out.
    #[test]
    fn saves_picked_by_the_pad() {
        if !piney_data::store::has_tables(Volume::Inf) {
            return;
        }
        use piney_desktop::card::own_dir_name;
        let root = scratch("piney-launcher-import-picks");
        let inf = own_dir_name(Volume::Inf);
        let (kite, orca, rose) = (save("Kite", 34), save("Orca", 50), save("BlackRose", 20));
        let mut index = vec![0u8; 336];
        index[0] = 1;
        index[28 * 2] = 1;
        let files = vec![(inf, index), ("dhdata01", kite.clone()), ("dhdata03", orca.clone())];
        let memcards = root.join("memcards");
        std::fs::create_dir_all(&memcards).unwrap();
        std::fs::write(memcards.join("Mcd001.ps2"), piney_data::ps2card::image(&[(inf, files)], false).unwrap())
            .unwrap();
        let card = root.join("data").join("memcard").join("slot1");
        std::fs::create_dir_all(card.join(inf)).unwrap();
        std::fs::write(card.join(inf).join("dhdata01"), &rose).unwrap();
        let mut port = vec![0u8; 336];
        port[..28].copy_from_slice(&info("BlackRose", 20).to_bytes());
        std::fs::write(card.join(inf).join(inf), &port).unwrap();
        let path = memcards.join("Mcd001.ps2");
        let search = Search {
            cards: vec![Found { holds: card::holds(&path).map_err(|e| e.to_string()), path }],
            looked: vec![memcards],
        };
        let mut imp = Importer::new(Take::Part(Volume::Inf), search.clone(), false);
        imp.act(Action::Choose, &card, true);
        let Stage::Slots(p) = &imp.stage else { panic!("not picking") };
        assert_eq!(p.spots(), [Spot::Everything, Spot::Save(0), Spot::Save(1)], "no Import before a pick");
        assert_eq!(
            p.offered.iter().map(|o| card::named(&o.info)).collect::<Vec<_>>(),
            ["Kite (level 34)", "Orca (level 50)"]
        );
        imp.act(Action::Choose, &card, true);
        assert_eq!(picks(&imp), [Some(1), None], "slot 1 is used: the first empty");
        imp.act(Action::Down, &card, true);
        imp.act(Action::Choose, &card, true);
        assert_eq!(picks(&imp), [Some(1), Some(2)], "its own slot, empty");
        imp.act(Action::Left, &card, true);
        assert_eq!(picks(&imp), [Some(1), Some(0)], "past Kite's slot");
        imp.act(Action::Down, &card, true);
        imp.act(Action::Choose, &card, true);
        let Stage::Confirm { brought, plan, .. } = &imp.stage else { panic!("not asking") };
        let moves = |m: &[(usize, usize)]| m.iter().map(|&(from, to)| Move { part: Volume::Inf, from, to }).collect();
        assert_eq!(plan, &Plan::Moves(moves(&[(0, 1), (2, 0)])));
        assert_eq!(brought.iter().map(|b| b.replaces).collect::<Vec<_>>(), [0, 1]);
        assert!(replace_text(brought).starts_with("This replaces BlackRose (level 20) in Infection slot 1"));
        imp.act(Action::Back, &card, true);
        assert_eq!(picks(&imp), [Some(1), Some(0)], "the picks kept");
        imp.act(Action::Choose, &card, true);
        imp.act(Action::Choose, &card, false);
        assert!(matches!(imp.stage, Stage::Confirm { .. }), "a game running: nothing written");
        imp.act(Action::Choose, &card, true);
        let log = loop {
            if let Some(log) = imp.poll() {
                break log;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let Stage::Done(line) = &imp.stage else { panic!("no result") };
        assert_eq!(line.tone, Tone::Good, "{log}");
        assert!(line.text.starts_with(
            "Imported from Mcd001.ps2: Kite (level 34) from slot 1 into Infection slot 2, Orca (level 50) from slot 3 into Infection slot 1. The saves it replaced are kept in backup-"
        ), "{}", line.text);
        let slot = |n: &str| std::fs::read(card.join(inf).join(n)).unwrap();
        assert_eq!((slot("dhdata01"), slot("dhdata02")), (orca, kite));
        let backup = std::fs::read_dir(card.parent().unwrap())
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("backup-"))
            .expect("a backup")
            .path();
        assert_eq!(std::fs::read(backup.join(inf).join("dhdata01")).unwrap(), rose);
        // Again: the mouse's port slot and arrows, a pick left out, everything.
        let mut imp = Importer::new(Take::Part(Volume::Inf), search, false);
        imp.act(Action::Choose, &card, true);
        imp.act(Action::Choose, &card, true);
        assert_eq!(picks(&imp), [Some(2), None], "slots 1 and 2 used now: the first empty");
        imp.tap_port(Volume::Inf, 5);
        imp.tap_step(0, 1);
        assert_eq!(picks(&imp), [Some(6), None]);
        imp.act(Action::Choose, &card, true);
        assert_eq!(picks(&imp), [None, None], "left out again");
        imp.act(Action::Up, &card, true);
        imp.act(Action::Choose, &card, true);
        let Stage::Confirm { brought, plan, .. } = &imp.stage else { panic!("not asking") };
        assert_eq!((plan, brought.as_slice()), (&Plan::Everything, &[b(Volume::Inf, None, 2, 2)][..]));
        imp.act(Action::Back, &card, true);
        imp.act(Action::Back, &card, true);
        assert_eq!(imp.act(Action::Back, &card, true), Some(Ask::Close));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_is_said() {
        let card = Path::new("/home/kite/.config/PCSX2/memcards/Mcd001.ps2");
        let brought = [b(Volume::Inf, None, 3, 2), b(Volume::Mut, None, 1, 0)];
        assert_eq!(bring_text(card, &brought), "From Mcd001.ps2: Infection: 3 saves, Mutation: 1 save.");
        assert_eq!(
            replace_text(&brought),
            "This replaces Infection's 2 saves in your save folder. They are kept in a backup folder beside it first, not deleted."
        );
        let (kite, rose) = (info("Kite", 34), info("BlackRose", 20));
        let moved = |from, to, over| Some(Moved { from, to, save: kite, over });
        let over = [b(Volume::Out, moved(2, 11, Some(rose)), 1, 1)];
        assert_eq!(
            replace_text(&over),
            "This replaces BlackRose (level 20) in Outbreak slot 12 in your save folder. It is kept in a backup folder beside it first, not deleted."
        );
        assert_eq!(over[0].said(), "Kite (level 34) from slot 3 into Outbreak slot 12");
        assert_eq!(b(Volume::Inf, moved(4, 4, None), 1, 0).said(), "Kite (level 34) in Infection slot 5");
        assert_eq!(time_text(60 * 3723), "1:02:03");
        assert_eq!(replace_text(&brought[1..]), "None of the saves in your save folder are replaced.");
        let done = Imported { brought: brought.to_vec(), backup: Some("/data/memcard/backup-1765000000".into()) };
        assert_eq!(
            result_text(card, &done),
            "Imported from Mcd001.ps2: Infection: 3 saves, Mutation: 1 save. The saves it replaced are kept in backup-1765000000 beside your save folder."
        );
    }
}
