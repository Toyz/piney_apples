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
use piney_data::volume::Volume;
use piney_desktop::card::{self, Brought, Imported, Take};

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

/// Where the chooser is.
enum Stage {
    List,
    /// A source chosen: what it brings, waiting for the player's word.
    Confirm {
        source: PathBuf,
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
            Some(s) => format!("{}'s slot {}", b.part.name(), s + 1),
            None if b.replaces == 1 => format!("{}'s save", b.part.name()),
            None => format!("{}'s {} saves", b.part.name(), b.replaces),
        })
        .collect();
    if replaced.is_empty() {
        return "None of the saves in your save folder are replaced.".into();
    }
    format!(
        "This replaces {} in your save folder. They are moved to a backup folder beside it first, not deleted.",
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

    pub fn chosen(&self) -> usize {
        self.chosen
    }

    pub fn running(&self) -> bool {
        matches!(self.stage, Stage::Running { .. })
    }

    fn move_by(&mut self, by: isize) {
        let last = self.lines().len().saturating_sub(1);
        self.chosen = self.chosen.saturating_add_signed(by).min(last);
    }

    /// One press of the pad or a key; `card` the save folder, `free`
    /// whether an import can start now.
    pub fn act(&mut self, a: Action, card: &Path, free: bool) -> Option<Ask> {
        match (&self.stage, a) {
            (Stage::List, Action::Up) => self.move_by(-1),
            (Stage::List, Action::Down) => self.move_by(1),
            (Stage::List, Action::PrevPage) => self.move_by(-LIST_PAGE),
            (Stage::List, Action::NextPage) => self.move_by(LIST_PAGE),
            (Stage::List, Action::Choose) => {
                let line = self.lines().get(self.chosen).copied()?;
                return self.pick(line, card);
            }
            (Stage::List | Stage::Done(_), Action::Back) | (Stage::Done(_), Action::Choose) => return Some(Ask::Close),
            (Stage::Confirm { .. }, Action::Choose) if free => self.start(card.to_path_buf()),
            (Stage::Confirm { .. }, Action::Back) => self.stage = Stage::List,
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

    /// `source` read for what it would bring onto `card`: asked about, or
    /// why there is nothing to take said under the list.
    pub fn choose(&mut self, source: PathBuf, card: &Path) {
        match guarded(|| card::preview(&source, card, self.take)) {
            Ok(brought) => {
                self.note = None;
                self.stage = Stage::Confirm { source, brought };
            }
            Err(e) => {
                self.note = Some(e);
                self.stage = Stage::List;
            }
        }
    }

    /// The asked-about import started on a thread.
    fn start(&mut self, card: PathBuf) {
        let Stage::Confirm { source, .. } = &self.stage else { return };
        let (source, take) = (source.clone(), self.take);
        let (tx, rx) = channel();
        let from = source.clone();
        std::thread::spawn(move || {
            let _ = tx.send(guarded(|| card::import(&from, &card, take)));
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
        blocked(self.library.ready() > 0, self.game.is_some(), self.job.is_some())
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
        if let Some(i) = &self.importer {
            self.list_scroll.scroll_to_item(i.chosen());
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
        let (title, about) = match imp.take {
            Take::Part(v) => (
                format!("Import {} saves", v.name()),
                format!("{}'s saves from a PCSX2 memory card, copied into your save folder.", v.name()),
            ),
            Take::All { .. } => (
                "Import saves".to_string(),
                "The .hack saves on a PCSX2 memory card, copied into your save folder.".to_string(),
            ),
        };
        let (body, hints, buttons): (AnyElement, &str, Vec<AnyElement>) = match &imp.stage {
            Stage::List => (self.import_list(imp, cx), "A  choose     B  close", vec![]),
            Stage::Confirm { source, brought } => {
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
                        .w(relative(0.82))
                        .max_w(px(920.))
                        .max_h(relative(0.8))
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
                    "A folder memory card, or a save folder exported from one (BASLUS-...DOTHACK)".into(),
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
            .map(|path| Found { holds: card::holds(&path), path })
            .collect();
        let search = Search { cards, looked: vec![memcards] };
        let mut imp = Importer::new(Take::Part(Volume::Mut), search.clone(), false);
        assert_eq!(imp.lines(), [Line::Card(0), Line::Card(1)]);
        assert_eq!(imp.chosen(), 1, "the first card holding Mutation's saves");
        assert_eq!(imp.act(Action::Down, &card, true), None);
        assert_eq!(imp.act(Action::Choose, &card, true), None);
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

    fn b(part: Volume, slot: Option<usize>, saves: usize, replaces: usize) -> Brought {
        Brought { part, slot, saves, replaces }
    }

    #[test]
    fn what_is_said() {
        let card = Path::new("/home/kite/.config/PCSX2/memcards/Mcd001.ps2");
        let brought = [b(Volume::Inf, None, 3, 2), b(Volume::Mut, None, 1, 0)];
        assert_eq!(bring_text(card, &brought), "From Mcd001.ps2: Infection: 3 saves, Mutation: 1 save.");
        assert_eq!(
            replace_text(&brought),
            "This replaces Infection's 2 saves in your save folder. They are moved to a backup folder beside it first, not deleted."
        );
        assert_eq!(
            replace_text(&[b(Volume::Out, Some(11), 1, 1)]),
            "This replaces Outbreak's slot 12 in your save folder. They are moved to a backup folder beside it first, not deleted."
        );
        assert_eq!(replace_text(&brought[1..]), "None of the saves in your save folder are replaced.");
        let done = Imported { brought: brought.to_vec(), backup: Some("/data/memcard/backup-1765000000".into()) };
        assert_eq!(
            result_text(card, &done),
            "Imported from Mcd001.ps2: Infection: 3 saves, Mutation: 1 save. The saves it replaced are kept in backup-1765000000 beside your save folder."
        );
    }
}
