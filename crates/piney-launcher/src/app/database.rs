//! The Database page: a volume's items and equipment as `piney_codex`
//! reads them from the build. A volume button per built volume, a
//! category and a search box over a list of rows (`CAT ID`, name, price),
//! and the chosen row's detail: its comment, what it does, where it comes
//! from and what takes it, each item or skill it names a link, and the
//! console line that gives it (`item 10 3`) with Copy. A volume's
//! reference is read once, on a thread, the first time it is shown.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, HighlightStyle, InteractiveText, SharedString, StyledText,
    UnderlineStyle, UniformListScrollHandle, div, prelude::*, px, uniform_list,
};
use piney_codex::items::{Category, Item, ItemId};
use piney_codex::text::{Colour, Text};
use piney_codex::{Codex, Link, Piece};
use piney_data::volume::Volume;

use super::{Block, Focus, Launcher, Look, Target, Tone, banner, panel};
use crate::theme;

/// The list's and the detail's height.
const BROWSE_H: f32 = 440.;
/// A row of the list.
const ROW_H: f32 = 30.;

/// What the detail shows: the chosen row, or a skill one of its links
/// opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Row,
    Skill(u16),
}

/// The page's state.
pub struct Database {
    pub volume: Option<Volume>,
    loaded: HashMap<Volume, Result<Codex, String>>,
    loading: Option<(Volume, Receiver<Result<Codex, String>>)>,
    pub category: Option<Category>,
    pub query: String,
    /// The rows the category and search leave, in the codex's order.
    rows: Vec<ItemId>,
    pub selected: usize,
    pub shown: Shown,
    pub list: UniformListScrollHandle,
}

impl Default for Database {
    fn default() -> Database {
        Database {
            volume: None,
            loaded: HashMap::new(),
            loading: None,
            category: None,
            query: String::new(),
            rows: Vec::new(),
            selected: 0,
            shown: Shown::Row,
            list: UniformListScrollHandle::new(),
        }
    }
}

impl Database {
    /// The volume's reference, once read.
    pub fn codex(&self) -> Option<&Codex> {
        self.volume.and_then(|v| self.loaded.get(&v)).and_then(|r| r.as_ref().ok())
    }

    /// Why the volume's reference could not be read.
    fn failed(&self) -> Option<&str> {
        self.volume.and_then(|v| self.loaded.get(&v)).and_then(|r| r.as_ref().err()).map(String::as_str)
    }

    /// Volume `v` shown, its reference read on a thread from `disc` if it
    /// has not been.
    pub fn show(&mut self, v: Volume, disc: PathBuf) {
        self.volume = Some(v);
        self.shown = Shown::Row;
        if !self.loaded.contains_key(&v) && self.loading.as_ref().is_none_or(|(l, _)| *l != v) {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(Codex::open(v, &disc));
            });
            self.loading = Some((v, rx));
        }
        self.refilter();
    }

    /// A reference read in the meantime taken; whether one was.
    pub fn poll(&mut self) -> bool {
        let Some((v, rx)) = &self.loading else { return false };
        let Ok(got) = rx.try_recv() else { return false };
        self.loaded.insert(*v, got);
        self.loading = None;
        self.refilter();
        true
    }

    pub fn is_loading(&self) -> bool {
        self.loading.as_ref().is_some_and(|(v, _)| Some(*v) == self.volume)
    }

    /// The rows found again after the volume, category or search changed;
    /// the chosen row kept when it is still there.
    pub fn refilter(&mut self) {
        let keep = self.rows.get(self.selected).copied();
        self.rows = match self.codex() {
            Some(c) => c.search(&self.query, self.category).map(|i| i.id).collect(),
            None => Vec::new(),
        };
        self.selected = keep.and_then(|k| self.rows.iter().position(|&r| r == k)).unwrap_or(0);
        self.list.scroll_to_item(self.selected, gpui::ScrollStrategy::Center);
    }

    pub fn rows(&self) -> &[ItemId] {
        &self.rows
    }

    pub fn chosen(&self) -> Option<&Item> {
        let id = *self.rows.get(self.selected)?;
        self.codex()?.item(id)
    }

    /// The selection moved by `by` rows, kept in the list.
    pub fn move_by(&mut self, by: isize) {
        if self.rows.is_empty() {
            return;
        }
        self.selected = self.selected.saturating_add_signed(by).min(self.rows.len() - 1);
        self.shown = Shown::Row;
        self.list.scroll_to_item(self.selected, gpui::ScrollStrategy::Top);
    }

    /// The category before or after (None: all of them first).
    pub fn step_category(&mut self, forward: bool) {
        let all: Vec<Option<Category>> = std::iter::once(None).chain(Category::ALL.map(Some)).collect();
        let at = all.iter().position(|&c| c == self.category).unwrap_or(0);
        let n = all.len();
        self.category = all[if forward { (at + 1) % n } else { (at + n - 1) % n }];
        self.refilter();
    }

    /// A link followed: an item's row chosen (the search and category
    /// cleared when they hide it), a skill shown in the detail.
    pub fn follow(&mut self, link: Link) {
        match link {
            Link::Item(id) => {
                if !self.rows.contains(&id) {
                    self.query.clear();
                    self.category = None;
                    self.refilter();
                }
                if let Some(k) = self.rows.iter().position(|&r| r == id) {
                    self.selected = k;
                    self.list.scroll_to_item(k, gpui::ScrollStrategy::Center);
                }
                self.shown = Shown::Row;
            }
            Link::Skill(s) => self.shown = Shown::Skill(s),
        }
    }

    /// The detail's lines as they are drawn: headed groups of lines.
    pub fn detail(&self) -> Vec<(&'static str, Vec<Vec<Piece>>)> {
        let Some(c) = self.codex() else { return Vec::new() };
        match self.shown {
            Shown::Skill(s) => skill_detail(c, s),
            Shown::Row => self.chosen().map(|i| item_detail(c, i)).unwrap_or_default(),
        }
    }

    /// The links of the detail, in order: what `Target::DbLink(k)` is.
    pub fn links(&self) -> Vec<Link> {
        self.detail()
            .iter()
            .flat_map(|(_, lines)| lines.iter().flatten())
            .filter_map(|p| match p {
                Piece::Link(l, _) => Some(*l),
                Piece::Text(_) => None,
            })
            .collect()
    }
}

/// An item's detail: what it does, where it comes from, what takes it.
fn item_detail(c: &Codex, i: &Item) -> Vec<(&'static str, Vec<Vec<Piece>>)> {
    let t = |s: String| vec![Piece::Text(s)];
    let mut price = vec![t(format!("Price {} GP", i.price))];
    if let Some(sell) = i.sell_price() {
        price.push(t(format!("A shop pays {sell} GP")));
    }
    let mut out = vec![("Price", price), ("What it does", c.describe_detail(i))];
    let sources: Vec<Vec<Piece>> = c.sources(i.id).iter().map(|s| c.describe_source(i.id, s)).collect();
    if !sources.is_empty() {
        out.push(("Where it comes from", sources));
    }
    let uses: Vec<Vec<Piece>> = c.uses(i.id).iter().map(|u| c.describe_use(u)).collect();
    if !uses.is_empty() {
        out.push(("What takes it", uses));
    }
    out
}

/// A skill's detail, and the items that give it.
fn skill_detail(c: &Codex, id: u16) -> Vec<(&'static str, Vec<Vec<Piece>>)> {
    let Some(s) = c.skill(id) else { return Vec::new() };
    let t = |s: String| vec![Piece::Text(s)];
    let mut what = vec![t(format!("{} SP, attack {}, accuracy {}, level {}", s.sp, s.attack, s.accuracy, s.level))];
    if !s.kinds.is_empty() {
        what.push(t(s.kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ")));
    }
    if !s.elements.is_empty() {
        let e: Vec<String> = s.elements.iter().map(|(e, v)| format!("{} {v}", e.name())).collect();
        what.push(t(e.join(", ")));
    }
    what.push(t(format!("Reach {}, radius {}{}", s.reach, s.radius, if s.on_party { ", on the party" } else { "" })));
    let help: Vec<Vec<Piece>> = s.help.iter().map(|l| t(l.plain())).collect();
    let given: Vec<Vec<Piece>> = c
        .items_with_skill(id)
        .map(|i| vec![Piece::Link(Link::Item(i.id), i.name.plain()), Piece::Text(format!("  ({})", i.id.category))])
        .collect();
    let mut out = vec![("Skill", what)];
    if !help.is_empty() {
        out.push(("Help", help));
    }
    if !given.is_empty() {
        out.push(("Given by", given));
    }
    out
}

/// A game text colour on the page.
fn colour(c: Option<Colour>) -> gpui::Rgba {
    match c {
        None => theme::ink_light(),
        Some(Colour::Yellow) => theme::focus(),
        Some(Colour::Red) => theme::bad(),
        Some(Colour::Green) => theme::good(),
        Some(Colour::Blue) => theme::accent_hover(),
    }
}

/// A line of the game's text with its colours.
fn game_line(t: &Text) -> AnyElement {
    let mut text = String::new();
    let mut runs = Vec::new();
    for s in t.spans() {
        let at = text.len();
        text.push_str(&s.text);
        if s.colour.is_some() {
            runs.push((at..text.len(), HighlightStyle { color: Some(colour(s.colour).into()), ..Default::default() }));
        }
    }
    div().child(StyledText::new(text).with_highlights(runs)).into_any_element()
}

impl Launcher {
    /// The page's blocks, top to bottom.
    pub(super) fn database_blocks(&self) -> Vec<Block> {
        if !self.library.any_built() {
            return vec![Block::DbNote];
        }
        vec![Block::DbVolumes, Block::DbFilter, Block::DbBrowse]
    }

    /// The volumes the page offers: those built.
    fn db_volumes(&self) -> Vec<Volume> {
        Volume::ALL.into_iter().filter(|&v| self.library.is_built(v)).collect()
    }

    pub(super) fn database_targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::DbVolumes => self.db_volumes().into_iter().map(Target::DbVolume).collect(),
            Block::DbFilter => vec![Target::DbCategory, Target::DbSearch],
            Block::DbBrowse => {
                let links = self.db.links().len().min(usize::from(u8::MAX) + 1);
                let mut t = vec![Target::DbList];
                if self.db.shown == Shown::Row && self.db.chosen().is_some() {
                    t.push(Target::DbCopy);
                }
                t.extend((0..links).map(link_target));
                t
            }
            _ => vec![],
        }
    }

    /// The page opened: the volume shown before, else the first built.
    pub(super) fn open_database(&mut self) {
        let built = self.db_volumes();
        let v = self.db.volume.filter(|v| built.contains(v)).or_else(|| built.first().copied());
        if let Some(v) = v {
            self.db_show(v);
        }
    }

    pub(super) fn db_show(&mut self, v: Volume) {
        let disc = self.places.build().join(piney_data::pack::disc_name(v));
        self.db.show(v, disc);
    }

    /// A target of the page acted on.
    pub(super) fn db_activate(&mut self, t: Target, cx: &mut Context<Self>) {
        match t {
            Target::DbVolume(v) => self.db_show(v),
            Target::DbCategory => self.db.step_category(true),
            Target::DbSearch | Target::DbList => {}
            Target::DbCopy => {
                if let Some(line) = self.db.chosen().map(|i| i.id.console()) {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(line.clone()));
                    self.banner =
                        banner(Tone::Good, format!("{line} is on the clipboard: paste it in the game's console (F1)."));
                }
            }
            Target::DbLink(k) => {
                if let Some(&l) = self.db.links().get(usize::from(k)) {
                    self.db.follow(l);
                    self.focus = Focus::On(Target::DbList);
                }
            }
            _ => {}
        }
    }

    /// A press with the focus in the list or the detail: the list moves
    /// its selection, the detail its links; true when it was taken.
    pub(super) fn db_act(&mut self, t: Target, a: super::Action) -> bool {
        use super::Action as A;
        let links = self.db.links().len();
        let copy = self.db.shown == Shown::Row && self.db.chosen().is_some();
        let first = if copy { Target::DbCopy } else { Target::DbLink(0) };
        match (t, a) {
            (Target::DbList, A::Up) if self.db.selected == 0 => self.focus = Focus::On(Target::DbSearch),
            (Target::DbList, A::Up) => self.db.move_by(-1),
            (Target::DbList, A::Down) => self.db.move_by(1),
            (Target::DbList, A::Right) if copy || links > 0 => self.focus = Focus::On(first),
            (Target::DbCategory, A::Left | A::Right) => self.db.step_category(a == A::Right),
            (Target::DbCopy, A::Down) if links > 0 => self.focus = Focus::On(Target::DbLink(0)),
            (Target::DbLink(0), A::Up) if copy => self.focus = Focus::On(Target::DbCopy),
            (Target::DbLink(k), A::Up) if k > 0 => self.focus = Focus::On(Target::DbLink(k - 1)),
            (Target::DbLink(k), A::Down) if usize::from(k) + 1 < links => {
                self.focus = Focus::On(Target::DbLink(k + 1));
            }
            (Target::DbCopy | Target::DbLink(_), A::Left) => self.focus = Focus::On(Target::DbList),
            (Target::DbCopy | Target::DbLink(_), A::Back) if self.db.shown != Shown::Row => {
                self.db.shown = Shown::Row;
                self.focus = Focus::On(Target::DbList);
            }
            (Target::DbCopy | Target::DbLink(_), A::Up | A::Down | A::Right) => {}
            _ => return false,
        }
        true
    }

    /// A key typed on the page: into the search box (Backspace takes the
    /// last letter back), the focus moved there; true when it was taken.
    pub(super) fn db_type(&mut self, key: &str, typed: Option<&str>) -> bool {
        let on_box = self.focus == Focus::On(Target::DbSearch);
        if key == "backspace" && on_box {
            self.db.query.pop();
            self.db.refilter();
            return true;
        }
        let Some(s) = typed.filter(|s| !s.is_empty() && s.chars().all(|c| !c.is_control())) else { return false };
        // Space chooses on a button; in the box it is a letter.
        if key == "space" && !on_box {
            return false;
        }
        self.db.query.push_str(s);
        self.db.refilter();
        self.focus = Focus::On(Target::DbSearch);
        true
    }

    /// Ctrl+V on the page: the clipboard's first line into the search box.
    pub(super) fn db_paste(&mut self, text: &str) {
        let line = text.lines().next().unwrap_or_default().trim();
        self.db.query.push_str(line);
        self.db.refilter();
        self.focus = Focus::On(Target::DbSearch);
    }

    pub(super) fn database_view(&self, b: Block, cx: &mut Context<Self>) -> AnyElement {
        match b {
            Block::DbNote => self.db_note(),
            Block::DbVolumes => self.db_volumes_view(cx),
            Block::DbFilter => self.db_filter_view(cx),
            Block::DbBrowse => self.db_browse_view(cx),
            _ => div().into_any_element(),
        }
    }

    fn db_note(&self) -> AnyElement {
        panel()
            .px_4()
            .py_3()
            .text_size(px(15.))
            .child(
                "Nothing is built yet. Add your discs on the Library page: the database reads the items, their ids and what they do from the build.",
            )
            .into_any_element()
    }

    fn db_volumes_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let buttons = self.db_volumes().into_iter().map(|v| {
            let look = if self.db.volume == Some(v) { Look::Primary } else { Look::Secondary };
            self.looked_button(Target::DbVolume(v), v.name(), look, true, cx)
        });
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(90.)).text_size(px(14.)).text_color(theme::muted_light()).child("Volume"))
            .children(buttons)
            .into_any_element()
    }

    fn db_filter_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let category = self.db.category.map_or("All categories".to_string(), |c| format!("{} {c}", c.number()));
        let cat_lit = self.lit(Target::DbCategory);
        let step = |id: &'static str, label: &'static str, forward: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .px_2()
                .cursor_pointer()
                .text_color(theme::muted_light())
                .hover(|s| s.text_color(theme::ink_light()))
                .child(label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.show_focus = false;
                    this.focus = Focus::On(Target::DbCategory);
                    this.db.step_category(forward);
                    cx.notify();
                }))
        };
        let stepper = div()
            .flex()
            .items_center()
            .w(px(240.))
            .flex_none()
            .py_1()
            .rounded_md()
            .border_2()
            .border_color(if cat_lit { theme::focus() } else { theme::line() })
            .bg(theme::tile())
            .child(step("db-cat-prev", "<", false, cx))
            .child(div().flex_1().text_center().text_size(px(14.)).child(category))
            .child(step("db-cat-next", ">", true, cx));
        let box_lit = self.focus == Focus::On(Target::DbSearch);
        let text = if self.db.query.is_empty() && !box_lit {
            div().text_color(theme::muted_light()).child("Type to search names, or CAT ID")
        } else {
            div().child(format!("{}{}", self.db.query, if box_lit { "|" } else { "" }))
        };
        let search = div()
            .id("db-search")
            .flex_1()
            .min_w_0()
            .px_3()
            .py_1()
            .rounded_md()
            .border_2()
            .border_color(if box_lit { theme::focus() } else { theme::line() })
            .bg(theme::tile())
            .text_size(px(14.))
            .cursor_text()
            .child(text)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.focus = Focus::On(Target::DbSearch);
                cx.notify();
            }));
        let n = self.db.rows().len();
        let count = self.db.codex().map_or(String::new(), |_| format!("{n} row{}", if n == 1 { "" } else { "s" }));
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(stepper)
            .child(search)
            .child(div().w(px(80.)).flex_none().text_size(px(13.)).text_color(theme::muted_light()).child(count))
            .into_any_element()
    }

    fn db_browse_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(v) = self.db.volume else { return div().into_any_element() };
        if self.db.is_loading() {
            return panel().px_4().py_3().child(format!("Reading {}'s tables...", v.name())).into_any_element();
        }
        if let Some(e) = self.db.failed() {
            let e = format!("{}'s tables could not be read: {e}", v.name());
            return panel().px_4().py_3().text_color(theme::bad()).child(e).into_any_element();
        }
        let list_lit = self.lit(Target::DbList);
        let list = uniform_list(
            "db-rows",
            self.db.rows().len(),
            cx.processor(|this, range: Range<usize>, _window, cx| this.db_rows(range, cx)),
        )
        .track_scroll(self.db.list.clone())
        .h(px(BROWSE_H - 4.));
        div()
            .flex()
            .gap_3()
            .h(px(BROWSE_H))
            .child(
                panel()
                    .w(relative_half())
                    .flex_none()
                    .h_full()
                    .border_2()
                    .border_color(if list_lit { theme::focus() } else { theme::line() })
                    .child(list),
            )
            .child(self.db_detail_view(cx))
            .into_any_element()
    }

    /// The list's rows in `range`.
    fn db_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(c) = self.db.codex() else { return Vec::new() };
        range
            .filter_map(|k| {
                let id = *self.db.rows().get(k)?;
                let item = c.item(id)?;
                let chosen = k == self.db.selected;
                let name = item.name.plain();
                Some(
                    div()
                        .id(SharedString::from(format!("db-row-{k}")))
                        .w_full()
                        .h(px(ROW_H))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .cursor_pointer()
                        .when(chosen, |d| d.bg(theme::accent()))
                        .when(!chosen, |d| d.hover(|s| s.bg(theme::hover())))
                        .child(
                            div()
                                .w(px(56.))
                                .flex_none()
                                .text_size(px(13.))
                                .text_color(if chosen { theme::ink_light() } else { theme::muted_light() })
                                .child(id.to_string()),
                        )
                        .child(
                            div().flex_1().min_w_0().truncate().text_size(px(14.)).child(if name.trim().is_empty() {
                                "(no name)".to_string()
                            } else {
                                name
                            }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(13.))
                                .text_color(if chosen { theme::ink_light() } else { theme::muted_light() })
                                .child(format!("{} GP", item.price)),
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.show_focus = false;
                            this.focus = Focus::On(Target::DbList);
                            this.db.selected = k;
                            this.db.shown = Shown::Row;
                            cx.notify();
                        }))
                        .into_any_element(),
                )
            })
            .collect()
    }

    fn db_detail_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let detail = panel().flex_1().min_w_0().h_full().p_4().flex().flex_col().gap_3();
        let Some(c) = self.db.codex() else { return detail.into_any_element() };
        let head = match self.db.shown {
            Shown::Skill(s) => c.skill(s).map(|s| (s.name.plain(), "Skill".to_string(), Vec::new(), None)),
            Shown::Row => self
                .db
                .chosen()
                .map(|i| (i.name.plain(), format!("{}  {}", i.id, i.id.category), i.comment.clone(), Some(i.id))),
        };
        let Some((name, sub, comment, id)) = head else {
            return detail.child(div().text_color(theme::muted_light()).child("No row.")).into_any_element();
        };
        let mut k = 0usize;
        let mut groups = Vec::new();
        for (title, lines) in self.db.detail() {
            let lines: Vec<AnyElement> = lines
                .into_iter()
                .map(|line| {
                    let first = k;
                    k += line.iter().filter(|p| matches!(p, Piece::Link(..))).count();
                    self.db_line(&line, first, cx)
                })
                .collect();
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::muted_light())
                            .child(title.to_uppercase()),
                    )
                    .children(lines),
            );
        }
        let console = id.map(|id| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .bg(theme::column())
                        .border_1()
                        .border_color(theme::line_strong())
                        .text_size(px(15.))
                        .child(id.console()),
                )
                .child(self.small_button(Target::DbCopy, "Copy", Look::Secondary, true, cx))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted_light())
                        .child("in the game's console (F1); a third number, a count"),
                )
        });
        let back = (self.db.shown != Shown::Row).then(|| {
            div()
                .id("db-back")
                .text_size(px(13.))
                .text_color(theme::accent_hover())
                .cursor_pointer()
                .child("Back to the row")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.db.shown = Shown::Row;
                    cx.notify();
                }))
        });
        detail
            .id("db-detail")
            .overflow_y_scroll()
            .children(back)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(sub)),
            )
            .children(console)
            .children(
                (!comment.is_empty())
                    .then(|| div().flex().flex_col().text_size(px(14.)).children(comment.iter().map(game_line))),
            )
            .children(groups)
            .into_any_element()
    }

    /// A line of the detail, its links (the `first`th of the detail's on)
    /// coloured, clickable, and lit while the focus is on one.
    fn db_line(&self, line: &[Piece], first: usize, cx: &mut Context<Self>) -> AnyElement {
        let mut text = String::new();
        let mut ranges = Vec::new();
        let mut runs = Vec::new();
        for p in line {
            match p {
                Piece::Text(s) => text.push_str(s),
                Piece::Link(_, s) => {
                    let at = text.len();
                    text.push_str(s);
                    let k = first + ranges.len();
                    let lit = self.lit(link_target(k));
                    let style = HighlightStyle {
                        color: Some(if lit { theme::page() } else { theme::accent_hover() }.into()),
                        background_color: lit.then(|| theme::focus().into()),
                        underline: Some(UnderlineStyle { thickness: px(1.), color: None, wavy: false }),
                        ..Default::default()
                    };
                    runs.push((at..text.len(), style));
                    ranges.push(at..text.len());
                }
            }
        }
        let styled = StyledText::new(text).with_highlights(runs);
        let me = cx.weak_entity();
        let text = InteractiveText::new(SharedString::from(format!("db-line-{first}-{}", self.db.selected)), styled)
            .on_click(ranges, move |ix, window, cx| {
                let t = link_target(first + ix);
                let _ = me.update(cx, |this, cx| this.activate(t, false, window, cx));
            });
        div().text_size(px(14.)).child(text).into_any_element()
    }
}

/// The target of the detail's `k`th link.
fn link_target(k: usize) -> Target {
    Target::DbLink(k.min(usize::from(u8::MAX)) as u8)
}

/// Half the page's width for the list.
fn relative_half() -> gpui::DefiniteLength {
    gpui::relative(0.46)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(v: Volume) -> Option<Database> {
        if !piney_data::store::work_tables(v).join("battle.bin").is_file() {
            return None;
        }
        let mut db = Database { volume: Some(v), ..Database::default() };
        db.loaded.insert(v, Ok(Codex::of(v)));
        db.refilter();
        Some(db)
    }

    /// The category and the search narrow the rows; the chosen row stays
    /// chosen while it is there.
    #[test]
    fn filtering_keeps_the_choice() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        let all = db.rows().len();
        assert!(all > 1000, "{all}");
        db.step_category(true);
        assert_eq!(db.category, Some(Category::ALL[0]));
        assert!(db.rows().iter().all(|r| r.category == Category::ALL[0]));
        db.step_category(false);
        db.step_category(false);
        assert_eq!(db.category, Some(Category::ALL[15]));
        db.category = None;
        db.refilter();
        db.move_by(500);
        let chosen = db.chosen().map(|i| i.id).unwrap();
        db.query = chosen.to_string();
        db.refilter();
        assert_eq!(db.chosen().map(|i| i.id), Some(chosen));
        db.move_by(-10_000);
        assert_eq!(db.selected, 0);
    }

    /// A link to another item chooses its row, clearing a search that
    /// hides it; a skill's link shows the skill with its own links.
    #[test]
    fn links_lead_to_rows_and_skills() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        let with_skill = db.codex().unwrap().items.iter().position(|i| match &i.detail {
            piney_codex::items::Detail::Equipment(e) => !e.skills.is_empty(),
            piney_codex::items::Detail::Item { skill, .. } => skill.is_some(),
        });
        db.selected = with_skill.unwrap();
        let item = db.chosen().unwrap().id;
        let links = db.links();
        let skill = links.iter().find(|l| matches!(l, Link::Skill(_))).copied().unwrap();
        db.follow(skill);
        assert!(matches!(db.shown, Shown::Skill(_)));
        // The skill's "Given by" links back to the item.
        assert!(db.links().contains(&Link::Item(item)));
        db.query = "no item is called this".into();
        db.refilter();
        assert!(db.rows().is_empty());
        db.follow(Link::Item(item));
        assert_eq!(db.chosen().map(|i| i.id), Some(item));
        assert!(db.query.is_empty() && db.shown == Shown::Row);
    }
}
