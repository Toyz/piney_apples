//! The Database page drawn, in the look of Settings: the tabs under the
//! title, the volume (and on Keywords the server) as segmented controls on
//! one line, the keywords' address as one large line of three slots, the
//! search and the list (a `uniform_list`, so only the rows in view are laid
//! out), then the chosen row's heading and its sections, each a block of
//! the page with Settings' heading over it. Links are chips a name never
//! breaks across; where things are, place by place, is a table.

use std::ops::Range;

use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, div, img, prelude::*, px, uniform_list};
use piney_codex::describe::{Part, Table};
use piney_codex::keywords::{self as kw, Slot};
use piney_codex::text::{Colour, Text};
use piney_codex::{Codex, Piece};

use super::{Browse, MAP, Row, Tab};
use crate::app::widgets::{self, OnClick, Segment};
use crate::app::{Block, Focus, Launcher, Look, Target, panel};
use crate::theme;

/// The list's height: the items', and a keyword position's under the
/// address.
const LIST_H: f32 = 300.;
const PICK_H: f32 = 240.;
/// A row of the list.
const ROW_H: f32 = 30.;
/// A row's first column.
const KEY_W: f32 = 64.;
/// A table's place column.
const MARK_W: f32 = 44.;

/// The target of the detail's `k`th link.
pub fn link_target(k: usize) -> Target {
    Target::DbLink(k.min(usize::from(u8::MAX)) as u8)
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

/// A line of the game's text with its colours, wrapping at its spaces.
fn game_line(t: &Text) -> AnyElement {
    let words = t.spans().iter().flat_map(|s| {
        let c = colour(s.colour);
        s.text.split(' ').filter(|w| !w.is_empty()).map(move |w| div().text_color(c).child(w.to_string()))
    });
    div().flex().flex_wrap().gap_x_1().min_h(px(18.)).children(words).into_any_element()
}

/// A colour of the map as GPUI's.
fn rgb3(c: [u8; 3]) -> gpui::Rgba {
    gpui::rgb(u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]))
}

impl Launcher {
    pub(in crate::app) fn database_view(&self, b: Block, cx: &mut Context<Self>) -> AnyElement {
        match b {
            Block::DbNote => self.db_note(),
            Block::DbTabs => self.db_tabs_view(cx),
            Block::DbHeader => self.db_header_view(cx),
            Block::DbAddress => self.db_address_view(cx),
            Block::DbFilter => self.db_filter_view(cx),
            Block::DbList => self.db_list_view(cx),
            Block::DbHead => self.db_head_view(cx),
            Block::DbSection(i) => self.db_section_view(usize::from(i), cx),
            Block::DbHere => self.db_here_view(cx),
            Block::DbEntry(k) => self.db_entry_view(usize::from(k), cx),
            Block::DbMore => div()
                .flex()
                .justify_center()
                .child(self.small_button(Target::DbMore, "Show more", Look::Secondary, true, cx))
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }

    fn db_note(&self) -> AnyElement {
        div()
            .text_size(px(14.))
            .text_color(theme::muted_light())
            .child(
                "Nothing is built yet. Add your discs on the Library page: the database reads the items, keywords and the rest from the build.",
            )
            .into_any_element()
    }

    /// A segment for target `t`, clicked as the pad chooses it.
    fn db_segment(&self, t: Target, label: impl Into<SharedString>, chosen: bool, cx: &mut Context<Self>) -> Segment {
        let on: OnClick =
            Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx)));
        Segment {
            id: SharedString::from(format!("{t:?}")),
            label: label.into(),
            chosen,
            lit: self.lit(t),
            on: Some(on),
        }
    }

    fn db_tabs_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = Tab::ALL.map(|t| self.db_segment(Target::DbTab(t), t.title(), self.db.tab == t, cx));
        widgets::tabs(tabs.into_iter().collect()).into_any_element()
    }

    /// The volume, and on Keywords the server, on one line.
    fn db_header_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let volumes = self
            .db_volumes()
            .into_iter()
            .map(|v| self.db_segment(Target::DbVolume(v), v.name(), self.db.volume == Some(v), cx))
            .collect();
        let servers = (self.db.tab == Tab::Keywords).then(|| self.db.codex()).flatten().map(|c| {
            let parts = c
                .servers()
                .into_iter()
                .map(|s| self.db_segment(Target::DbServer(s), c.server_label(s), self.db.server == s, cx));
            widgets::segmented(parts.collect())
        });
        let count = match self.db.tab {
            Tab::Items => Some(format!("{} rows", self.db.rows().len())),
            Tab::Recent => Some(match self.db.recent_lines().iter().filter(|l| !l.start).count() {
                1 => "1 entry".to_string(),
                n => format!("{n} entries"),
            }),
            _ => None,
        };
        let count = count
            .filter(|_| self.db.codex().is_some())
            .map(|c| div().text_size(px(13.)).text_color(theme::muted_light()).child(c));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .child(widgets::segmented(volumes))
            .children(servers)
            .children(count)
            .into_any_element()
    }

    /// The address, the page's hero: the server's symbol and three slots,
    /// a word each, as a Chaos Gate shows it; Random and Story areas.
    fn db_address_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(c) = self.db.codex() else { return div().into_any_element() };
        let address = self.db.current_address().unwrap_or_default();
        let slots: Vec<AnyElement> = Slot::ALL
            .into_iter()
            .map(|slot| {
                let t = Target::DbPick(slot);
                let word = c.keywords.word(address[slot as usize]).map(|w| w.text.plain()).unwrap_or_default();
                let open = self.db.picking && self.db.browse == Browse::Words(slot);
                div()
                    .id(SharedString::from(format!("{t:?}")))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .pt_1()
                    .rounded_md()
                    .border_2()
                    .border_color(if self.lit(t) { theme::focus() } else { theme::clear() })
                    .when(open, |d| d.bg(theme::hover()))
                    .cursor_pointer()
                    .hover(|d| d.bg(theme::hover()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::muted_light())
                            .child(format!("WORD {}", slot.letter())),
                    )
                    .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(word))
                    .child(div().h(px(2.)).rounded_full().bg(if open { theme::accent() } else { theme::clear() }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx)))
                    .into_any_element()
            })
            .collect();
        let stories_open = self.db.picking && self.db.browse == Browse::Stories;
        panel()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().items_center().justify_between().child(widgets::heading("Chaos Gate address")).child(
                div()
                    .flex()
                    .gap_2()
                    .child(self.small_button(Target::DbRandom, "Random", Look::Secondary, true, cx))
                    .child(self.small_button(
                        Target::DbStories,
                        if stories_open { "Close story areas" } else { "Story areas" },
                        Look::Secondary,
                        true,
                        cx,
                    )),
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_2()
                    .child(
                        div()
                            .px_1()
                            .pb_2()
                            .text_size(px(26.))
                            .text_color(theme::muted_light())
                            .child(c.server_symbol(self.db.server)),
                    )
                    .children(slots),
            )
            .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(
                "Choose a word to change it: its list opens below. The area the three words make on this server shows under the address.",
            ))
            .into_any_element()
    }

    /// A box with `<` and `>` round the category; a click on either steps it.
    fn db_stepper(&self, t: Target, label: String, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let step = |id: String, mark: &'static str, forward: bool, cx: &mut Context<Self>| {
            div()
                .id(SharedString::from(id))
                .px_2()
                .cursor_pointer()
                .text_color(theme::muted_light())
                .hover(|s| s.text_color(theme::ink_light()))
                .child(mark)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.show_focus = false;
                    this.focus = Focus::On(t);
                    this.db.step_category(forward);
                    cx.notify();
                }))
        };
        div()
            .flex()
            .items_center()
            .w(px(width))
            .flex_none()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(if self.lit(t) { theme::focus() } else { theme::line_strong() })
            .child(step(format!("{t:?}-prev"), "<", false, cx))
            .child(div().flex_1().text_center().text_size(px(14.)).truncate().child(label))
            .child(step(format!("{t:?}-next"), ">", true, cx))
            .into_any_element()
    }

    fn db_filter_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let category = (self.db.tab == Tab::Items).then(|| {
            let label = self.db.category.map_or("All categories".to_string(), |c| format!("{} {c}", c.number()));
            self.db_stepper(Target::DbCategory, label, 230., cx)
        });
        let box_lit = self.lit(Target::DbSearch) || self.focus == Focus::On(Target::DbSearch);
        let hint = match (self.db.tab, self.db.browse) {
            (Tab::Items, _) => "Search by name, or CAT ID".to_string(),
            (Tab::Keywords, Browse::Words(s)) => format!("Search the {} words", s.letter()),
            (Tab::Keywords, Browse::Stories) => "Search the story areas by number or word".to_string(),
            (Tab::Skills, _) => "Search the skills by name".to_string(),
            (Tab::Enemies, _) => "Search the enemies by name or level".to_string(),
            (Tab::Members, _) => "Search the characters by name".to_string(),
            (Tab::Trades, _) => "Search the trading PCs by name or kind".to_string(),
            (Tab::Recent, _) => String::new(),
        };
        let text = if self.db.query.is_empty() && !box_lit {
            div().text_color(theme::muted_light()).child(hint)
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
            .border_1()
            .border_color(if box_lit { theme::focus() } else { theme::line_strong() })
            .bg(theme::tile())
            .text_size(px(14.))
            .cursor_text()
            .child(text)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.focus = Focus::On(Target::DbSearch);
                cx.notify();
            }));
        div().flex().items_center().gap_2().children(category).child(search).into_any_element()
    }

    /// The list's column heads (none for one position's words).
    fn db_heads(&self) -> Option<[&'static str; 3]> {
        match (self.db.tab, self.db.browse) {
            (Tab::Items, _) => Some(["CAT ID", "Name", "Price"]),
            (Tab::Keywords, Browse::Words(_)) => None,
            (Tab::Keywords, Browse::Stories) => Some(["Area", "Address", ""]),
            (Tab::Skills, _) => Some(["", "Skill", "SP"]),
            (Tab::Enemies, _) => Some(["", "Enemy", "Level"]),
            (Tab::Members, _) => Some(["", "Character", "Class"]),
            (Tab::Trades, _) => Some(["", "PC", "Kind"]),
            (Tab::Recent, _) => None,
        }
    }

    fn db_list_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(v) = self.db.volume else { return div().into_any_element() };
        if self.db.is_loading() {
            return div()
                .text_color(theme::muted_light())
                .child(format!("Reading {}'s tables...", v.name()))
                .into_any_element();
        }
        if let Some(e) = self.db.failed() {
            let e = format!("{}'s tables could not be read: {e}", v.name());
            return div().text_color(theme::bad()).child(e).into_any_element();
        }
        let heads = self.db_heads().map(|[k, n, r]| {
            div()
                .flex()
                .gap_3()
                .px_3()
                .pt_2()
                .pb_1()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted_light())
                .when(!k.is_empty(), |d| d.child(div().w(px(KEY_W)).flex_none().child(k.to_uppercase())))
                .child(div().flex_1().child(n.to_uppercase()))
                .child(div().flex_none().child(r.to_uppercase()))
        });
        let body = if self.db.rows().is_empty() {
            let say = if self.db.query.trim().is_empty() {
                "Nothing here.".to_string()
            } else {
                format!("No rows match \"{}\".", self.db.query.trim())
            };
            div().px_3().py_3().text_size(px(14.)).text_color(theme::muted_light()).child(say).into_any_element()
        } else {
            uniform_list(
                "db-rows",
                self.db.rows().len(),
                cx.processor(|this, range: Range<usize>, _window, cx| this.db_rows(range, cx)),
            )
            .track_scroll(self.db.list.clone())
            .flex_1()
            .into_any_element()
        };
        let h = if self.db.tab == Tab::Keywords { PICK_H } else { LIST_H };
        panel().h(px(h)).flex_none().flex().flex_col().py_1().children(heads).child(body).into_any_element()
    }

    /// A row's columns: its key (none for a keyword), its name, its note.
    fn db_row_text(&self, c: &Codex, row: Row) -> Option<(Option<String>, String, String)> {
        Some(match row {
            Row::Item(id) => {
                let item = c.item(id)?;
                let name = item.name.plain();
                let name = if name.trim().is_empty() { "(no name)".to_string() } else { name };
                (Some(id.to_string()), name, format!("{} GP", item.price))
            }
            Row::Word(id) => (None, c.keywords.word(id)?.text.plain(), String::new()),
            Row::Story(code) => {
                let s = c.keywords.stories.iter().find(|s| s.code == code)?;
                let words = s.words.map_or_else(|| "(no address)".to_string(), |w| c.address(w));
                (Some(format!("{code}")), words, String::new())
            }
            Row::Skill(id) => {
                let s = c.skill(id)?;
                (None, s.name.plain(), format!("{}", s.sp))
            }
            Row::Enemy(id) => {
                let e = c.enemy(id)?;
                let note = if e.boss { format!("boss, {}", e.level) } else { format!("{}", e.level) };
                (None, e.name.plain(), note)
            }
            Row::Member(id) => {
                let m = c.members.get(usize::from(id))?;
                (None, m.name.plain(), m.job.map_or_else(String::new, |j| j.name().to_string()))
            }
            Row::Trader(id) => {
                let t = c.trader(id)?;
                (None, t.name.plain(), t.kind.name().to_string())
            }
            Row::RandomOffers => (None, "Random offers".to_string(), "Any list".to_string()),
            Row::Pc(id) => (None, c.pc_name(id), "Story PC".to_string()),
        })
    }

    /// The list's rows in `range`; the chosen one filled, and rimmed while
    /// the pad's focus is in the list.
    fn db_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(c) = self.db.codex() else { return Vec::new() };
        let lit = self.lit(Target::DbList);
        range
            .filter_map(|k| {
                let (key, name, note) = self.db_row_text(c, *self.db.rows().get(k)?)?;
                let chosen = k == self.db.selected;
                let quiet = if chosen { theme::ink_light() } else { theme::muted_light() };
                Some(
                    div()
                        .id(SharedString::from(format!("db-row-{k}")))
                        .w_full()
                        .h(px(ROW_H))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .rounded_md()
                        .cursor_pointer()
                        .border_2()
                        .border_color(if chosen && lit { theme::focus() } else { theme::clear() })
                        .when(chosen, |d| d.bg(theme::accent()))
                        .when(!chosen, |d| d.hover(|s| s.bg(theme::hover())))
                        .children(
                            key.map(|k| div().w(px(KEY_W)).flex_none().text_size(px(13.)).text_color(quiet).child(k)),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).child(name))
                        .child(div().flex_none().text_size(px(13.)).text_color(quiet).child(note))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.show_focus = false;
                            this.db.selected = k;
                            this.activate(Target::DbList, false, window, cx);
                        }))
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// The detail's name, the line under it and the game's own lines.
    fn db_head(&self, c: &Codex) -> Option<(String, String, Vec<Text>)> {
        if self.db.nothing_found() {
            return None;
        }
        match (self.db.tab, self.db.chosen_row()) {
            (Tab::Items, _) => {
                self.db.chosen().map(|i| (i.name.plain(), format!("{}  {}", i.id, i.id.category), i.comment.clone()))
            }
            (Tab::Skills, Some(Row::Skill(s))) => {
                c.skill(s).map(|s| (s.name.plain(), format!("{} SP", s.sp), Vec::new()))
            }
            (Tab::Enemies, Some(Row::Enemy(e))) => c.enemy(e).map(|e| {
                let kind = if e.boss { "Boss" } else { "Enemy" };
                (e.name.plain(), format!("{kind}, level {}", e.level), Vec::new())
            }),
            (Tab::Members, Some(Row::Member(m))) => c.members.get(usize::from(m)).map(|m| {
                let class = m.job.map_or_else(String::new, |j| j.name().to_string());
                (m.name.plain(), class, Vec::new())
            }),
            (Tab::Members, Some(Row::Pc(p))) => {
                Some((c.pc_name(p), "A PC the story's events stand somewhere".to_string(), Vec::new()))
            }
            (Tab::Trades, Some(Row::Trader(t))) => {
                c.trader(t).map(|t| (t.name.plain(), t.kind.name().to_string(), Vec::new()))
            }
            (Tab::Trades, Some(Row::RandomOffers)) => {
                Some(("Random offers".to_string(), "What a town may add to a PC's trade list".to_string(), Vec::new()))
            }
            (Tab::Skills | Tab::Enemies | Tab::Members | Tab::Trades | Tab::Recent, _) => None,
            (Tab::Keywords, _) => self.db.area().map(|a| {
                let name = a.story.map_or("A generated area".to_string(), |n| format!("Story area {n}"));
                let mut sub =
                    format!("{} {} on the {}", c.server_symbol(a.server), c.address(a.words), c.server_name(a.server));
                if let Some((_, spot)) = self.db.here.filter(|_| self.db.lit_column().is_some()) {
                    sub = format!("{sub}. You were on its {}: its column is lit below", spot.name());
                }
                (name, sub, Vec::new())
            }),
        }
    }

    /// The chosen row's heading: its name, the console line and Copy, its
    /// own lines.
    fn db_head_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(c) = self.db.codex() else { return div().into_any_element() };
        let Some((name, sub, comment)) = self.db_head(c) else {
            let say = if self.db.nothing_found() { "Nothing matches the search." } else { "Choose a row." };
            return div().mt_4().text_color(theme::muted_light()).child(say).into_any_element();
        };
        let console = self.db.console().map(|(line, note)| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_hover())
                        .child(line),
                )
                .child(self.small_button(Target::DbCopy, "Copy", Look::Secondary, true, cx))
                .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(note))
        });
        div()
            .mt_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(24.)).font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(div().text_size(px(14.)).text_color(theme::muted_light()).child(sub)),
            )
            .children(console)
            .children(
                (!comment.is_empty())
                    .then(|| div().flex().flex_col().text_size(px(14.)).children(comment.iter().map(game_line))),
            )
            .into_any_element()
    }

    /// Section `i`: Settings' heading with Hide or Show, then its parts on
    /// a panel.
    fn db_section_view(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let sections = self.db.sections();
        let Some(s) = sections.get(i) else { return div().into_any_element() };
        let t = Target::DbSection(i.min(usize::from(u8::MAX)) as u8);
        let folded = self.db.folded.contains(s.title);
        let head = div()
            .id(SharedString::from(format!("db-section-{}", s.title)))
            .flex()
            .items_end()
            .justify_between()
            .min_h(px(30.))
            .mt_2()
            .px_1()
            .rounded_sm()
            .border_1()
            .border_color(if self.lit(t) { theme::focus() } else { theme::clear() })
            .cursor_pointer()
            .child(widgets::heading(s.title))
            .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(if folded {
                "Show"
            } else {
                "Hide"
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx)));
        let body = (!folded).then(|| {
            let mut k = self.db.section_links(i).start;
            let parts: Vec<AnyElement> = if s.title == MAP {
                vec![self.db_map()]
            } else {
                s.parts
                    .iter()
                    .map(|p| match p {
                        Part::Line(l) => {
                            let at = k;
                            k += l.iter().filter(|p| matches!(p, Piece::Link(..))).count();
                            self.db_line(l, at, cx)
                        }
                        Part::Table(t) => {
                            let at = k;
                            k += t.rows.iter().flat_map(|r| &r.head).filter(|p| matches!(p, Piece::Link(..))).count();
                            self.db_table(t, at, cx)
                        }
                    })
                    .collect()
            };
            panel().px_4().py_3().flex().flex_col().gap_2().children(parts)
        });
        div().flex().flex_col().gap_2().child(head).children(body).into_any_element()
    }

    /// The field's map, its legend, and what it is.
    fn db_map(&self) -> AnyElement {
        let Some(image) = self.db.made.as_ref().and_then(|m| m.map.clone()) else { return div().into_any_element() };
        let side = px((kw::CELLS * super::MAP_SCALE) as f32);
        let swatch = |c: [u8; 3], label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().size(px(12.)).flex_none().rounded_sm().bg(rgb3(c)))
                .child(label)
        };
        let legend = div()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.))
            .child(swatch(kw::GROUND[0], "Low ground"))
            .child(swatch(kw::GROUND[4], "High ground"))
            .child(swatch(kw::SCENERY, "Trees, rocks and ruins"))
            .child(swatch(kw::ENTRANCE, "The dungeon's entrance"))
            .child(swatch(kw::START, "Where the party starts"))
            .child(
                div()
                    .pt_2()
                    .text_size(px(12.))
                    .text_color(theme::muted_light())
                    .child("The field from above as the game generates it from these words on this server."),
            );
        div().flex().gap_6().child(img(image).w(side).h(side).flex_none().rounded_sm()).child(legend).into_any_element()
    }

    /// A line: its text wrapping at its spaces, its links chips.
    fn db_line(&self, line: &[Piece], first: usize, cx: &mut Context<Self>) -> AnyElement {
        let mut k = first;
        let mut out: Vec<AnyElement> = Vec::new();
        // Whether the last piece ended in a space (or nothing came yet).
        let mut spaced = true;
        for p in line {
            match p {
                Piece::Text(s) => {
                    let mut words = s.split(' ').filter(|w| !w.is_empty());
                    // Text that joins what is before it with no space ("," after
                    // a chip or a number) stays with it: no gap, no break.
                    let joined = !spaced && !s.starts_with(' ');
                    spaced = s.ends_with(' ');
                    if joined && let Some(last) = out.pop() {
                        let first = words.next().map(str::to_string);
                        out.push(div().flex().items_center().child(last).children(first).into_any_element());
                    }
                    out.extend(words.map(|w| div().child(w.to_string()).into_any_element()));
                }
                Piece::Link(_, s) => {
                    let t = link_target(k);
                    let on: OnClick = Box::new(
                        cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx)),
                    );
                    out.push(widgets::chip(format!("db-link-{k}"), s.clone(), self.lit(t), on).into_any_element());
                    k += 1;
                    spaced = false;
                }
            }
        }
        div().flex().flex_wrap().items_center().gap_x_1().gap_y_1().text_size(px(14.)).children(out).into_any_element()
    }

    /// A table: its caption, its column heads, a row per thing with a mark
    /// under each place it is in.
    /// The place the Recent tab opened the area on has its column lit.
    fn db_table(&self, t: &Table, first: usize, cx: &mut Context<Self>) -> AnyElement {
        let lit = self.db.lit_column();
        let here: Vec<bool> = t.columns.iter().map(|c| lit.as_ref() == Some(c)).collect();
        // MARK_W fits the places' heads ("Field", "F10"); a longer head
        // ("Uncommon") widens every column alike, so the marks line up.
        let longest = t.columns.iter().map(|c| c.chars().count()).max().unwrap_or(0);
        let w = if longest <= 5 { MARK_W } else { longest as f32 * 8. + 12. };
        // A lit column is one band of tone, from its head down its rows.
        let mark_cell = |s: String, on: bool| {
            div()
                .w(px(w))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(on, |d| d.bg(theme::hover()))
                .child(s)
        };
        let heads = div()
            .flex()
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::muted_light())
            .child(div().flex_1().pb_1().child(t.caption.to_uppercase()))
            .children(t.columns.iter().zip(&here).map(|(c, &on)| {
                mark_cell(c.clone(), on).pb_1().when(on, |d| d.rounded_t_sm().text_color(theme::ink_light()))
            }));
        let mut k = first;
        let rows: Vec<AnyElement> = t
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let at = k;
                k += r.head.iter().filter(|p| matches!(p, Piece::Link(..))).count();
                div()
                    .flex()
                    .rounded_sm()
                    .when(i % 2 == 1, |d| d.bg(theme::page()))
                    .child(div().flex_1().min_w_0().py_0p5().child(self.db_line(&r.head, at, cx)))
                    .children(r.marks.iter().zip(&here).map(|(&m, &on)| {
                        mark_cell(if m { "●".into() } else { String::new() }, on).text_color(theme::accent_hover())
                    }))
                    .into_any_element()
            })
            .collect();
        div().flex().flex_col().pb_2().child(heads).children(rows).into_any_element()
    }
}

/// The Recent tab's parts.
impl Launcher {
    /// Where the party is (playing now) or was last: the address panel's
    /// look, its place as large as the address's words, Open on Keywords.
    fn db_here_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(v) = self.db.volume else { return div().into_any_element() };
        let quiet = |s: String| div().text_size(px(14.)).text_color(theme::muted_light()).child(s);
        if self.db.is_loading() {
            return quiet(format!("Reading {}'s tables...", v.name())).into_any_element();
        }
        if let Some(e) = self.db.failed() {
            let e = format!("{}'s tables could not be read: {e}", v.name());
            return div().text_color(theme::bad()).child(e).into_any_element();
        }
        let playing = self.playing_volume() == Some(v);
        let (head, body): (&str, Vec<AnyElement>) = match &self.db.recent.here {
            Some(h) => (
                if playing { "You are here" } else { "Last seen" },
                vec![
                    div()
                        .text_size(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(h.title.clone())
                        .into_any_element(),
                    quiet(format!("{}, {}", h.sub, super::recent::ago(h.time))).into_any_element(),
                ],
            ),
            None if self.db.recent_lines().is_empty() => (
                "Nothing yet",
                vec![quiet(format!(
                    "Play {}: the areas you enter, the foes you fight and the items you get show here as they happen, newest first.",
                    v.name()
                ))
                .into_any_element()],
            ),
            None => (
                if playing { "You are here" } else { "Last seen" },
                vec![quiet("Not in The World yet.".to_string()).into_any_element()],
            ),
        };
        let open = self
            .db
            .recent
            .here
            .as_ref()
            .and_then(|h| h.spot)
            .map(|_| self.small_button(Target::DbHere, "Open on Keywords", Look::Secondary, true, cx));
        panel()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().flex().items_center().justify_between().child(widgets::heading(head)).children(open))
            .children(body)
            .into_any_element()
    }

    /// Entry `k` (newest first): a play's start as a section's heading, any
    /// other a row whose names are chips; the row opens its subject.
    fn db_entry_view(&self, k: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(line) = self.db.recent_lines().get(k) else { return div().into_any_element() };
        let when = super::recent::ago(line.time);
        if line.start {
            return div()
                .flex()
                .items_end()
                .justify_between()
                .min_h(px(30.))
                .mt_2()
                .px_1()
                .child(widgets::heading(&piney_codex::plain(&line.pieces)))
                .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(when))
                .into_any_element();
        }
        let t = Target::DbEntry(k.min(usize::from(u16::MAX)) as u16);
        let words: Vec<AnyElement> = line
            .pieces
            .iter()
            .enumerate()
            .flat_map(|(i, p)| -> Vec<AnyElement> {
                match p {
                    Piece::Text(s) => s
                        .split(' ')
                        .filter(|w| !w.is_empty())
                        .map(|w| div().child(w.to_string()).into_any_element())
                        .collect(),
                    Piece::Link(l, name) => {
                        let l = *l;
                        let on: OnClick = Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.show_focus = false;
                            this.db.follow(l);
                            this.db_landed();
                            cx.notify();
                        }));
                        vec![widgets::chip(format!("db-entry-{k}-{i}"), name.clone(), false, on).into_any_element()]
                    }
                }
            })
            .collect();
        let line_el = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_1()
            .gap_y_1()
            .text_size(px(15.))
            .children(words)
            .into_any_element();
        let on: Option<OnClick> = line.link.map(|_| -> OnClick {
            Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx)))
        });
        let under = Some(line.sub.clone()).filter(|s| !s.is_empty());
        // The rows sit as close as Settings' (6 px), the page's gap 12.
        widgets::row(format!("db-entry-{k}"), line_el, under, when, self.lit(t), on).mt(px(-6.)).into_any_element()
    }
}
