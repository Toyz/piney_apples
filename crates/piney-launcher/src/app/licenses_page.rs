//! The Licenses page, after notesy's: what piney apples is built from
//! ([`licenses`]), how much of it is under each licence (each narrows the
//! list to its own), a search, and the chosen project's source and licence
//! texts. A text is cut into pieces that take the focus in turn, so a pad scrolls
//! through it as it does through any page's rows.

use std::ops::Range;

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, SharedString, UniformListScrollHandle, div, prelude::*, px,
    uniform_list,
};

use super::{Action, Block, Focus, Launcher, Look, Target, panel, widgets};
use crate::licenses::{self, PARTS, Part, Share};
use crate::theme;

/// The list's height.
const LIST_H: f32 = 300.;
/// The lines a piece of a text has before the next paragraph starts a new
/// one.
const PIECE: usize = 12;

/// The page's state.
pub struct Licenses {
    query: String,
    shares: Vec<Share>,
    /// The share the list is narrowed to.
    share: Option<usize>,
    /// The parts the share and the search leave, by place in [`PARTS`].
    rows: Vec<usize>,
    selected: usize,
    list: UniformListScrollHandle,
    /// The chosen part's texts: a file's name over its first piece.
    pieces: Vec<(Option<&'static str>, String)>,
}

impl Default for Licenses {
    fn default() -> Licenses {
        let mut l = Licenses {
            query: String::new(),
            shares: licenses::shares(),
            share: None,
            rows: Vec::new(),
            selected: 0,
            list: UniformListScrollHandle::new(),
            pieces: Vec::new(),
        };
        l.refilter();
        l
    }
}

impl Licenses {
    fn chosen(&self) -> Option<&'static Part> {
        self.rows.get(self.selected).map(|&k| &PARTS[k])
    }

    /// The rows found again; the chosen one kept while it is among them.
    fn refilter(&mut self) {
        let keep = self.rows.get(self.selected).copied();
        self.rows =
            (0..PARTS.len()).filter(|&k| self.in_share(PARTS[k].license) && PARTS[k].matches(&self.query)).collect();
        self.choose(keep.and_then(|k| self.rows.iter().position(|&r| r == k)).unwrap_or(0));
        self.list.scroll_to_item(self.selected, gpui::ScrollStrategy::Center);
    }

    fn in_share(&self, license: &str) -> bool {
        match self.share.map(|k| self.shares[k].license) {
            None => true,
            Some(Some(l)) => l == license,
            Some(None) => self.shares.iter().all(|s| s.license != Some(license)),
        }
    }

    fn choose(&mut self, row: usize) {
        self.selected = row;
        self.pieces = self.chosen().map(|p| p.texts().flat_map(|(f, t)| pieces(f, t)).collect()).unwrap_or_default();
    }

    fn move_to(&mut self, row: usize) {
        self.choose(row);
        self.list.scroll_to_item(row, gpui::ScrollStrategy::Top);
    }
}

/// `text` in pieces of whole paragraphs, `file` named over the first.
fn pieces(file: &'static str, text: &str) -> Vec<(Option<&'static str>, String)> {
    let mut out: Vec<(Option<&'static str>, String)> = Vec::new();
    for paragraph in text.split("\n\n").map(|p| p.trim_matches('\n')).filter(|p| !p.trim().is_empty()) {
        match out.last_mut() {
            Some((_, last)) if last.lines().count() < PIECE => {
                last.push_str("\n\n");
                last.push_str(paragraph);
            }
            last => {
                let name = last.is_none().then_some(file);
                out.push((name, paragraph.to_string()));
            }
        }
    }
    out
}

impl Launcher {
    pub(super) fn licenses_blocks(&self) -> Vec<Block> {
        let texts = (0..self.licenses.pieces.len()).filter_map(|k| u16::try_from(k).ok()).map(Block::LicText);
        let top = [Block::LicNote, Block::LicShares, Block::LicSearch, Block::LicList, Block::LicHead];
        top.into_iter().chain(texts).collect()
    }

    pub(super) fn licenses_targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::LicShares => {
                (0..self.licenses.shares.len()).filter_map(|k| u8::try_from(k).ok()).map(Target::LicShare).collect()
            }
            Block::LicSearch => vec![Target::LicSearch],
            Block::LicList if !self.licenses.rows.is_empty() => vec![Target::LicList],
            Block::LicHead if self.licenses.chosen().is_some() => vec![Target::LicSource],
            Block::LicText(k) => vec![Target::LicText(k)],
            _ => vec![],
        }
    }

    pub(super) fn licenses_activate(&mut self, t: Target, cx: &mut Context<Self>) {
        match (t, self.licenses.chosen()) {
            (Target::LicSource, Some(p)) => cx.open_url(p.source),
            (Target::LicShare(k), _) => {
                let k = usize::from(k);
                self.licenses.share = (self.licenses.share != Some(k)).then_some(k);
                self.licenses.refilter();
            }
            _ => {}
        }
    }

    /// The list's own steps, before the page's; whether it took `a`.
    pub(super) fn licenses_act(&mut self, t: Target, a: Action) -> bool {
        let l = &mut self.licenses;
        match (t, a) {
            (Target::LicList, Action::Up) if l.selected > 0 => l.move_to(l.selected - 1),
            (Target::LicList, Action::Down) if l.selected + 1 < l.rows.len() => l.move_to(l.selected + 1),
            // Chosen: on to what is under the list.
            (Target::LicList, Action::Choose | Action::Right) => self.focus = Focus::On(Target::LicSource),
            (Target::LicSource | Target::LicText(_), Action::Back) => self.focus = Focus::On(Target::LicList),
            _ => return false,
        }
        true
    }

    /// A key typed on the page: into the search box, the focus there.
    pub(super) fn licenses_type(&mut self, key: &str, typed: Option<&str>) -> bool {
        let on_box = self.focus == Focus::On(Target::LicSearch);
        let taken = widgets::type_into(&mut self.licenses.query, on_box, key, typed);
        if taken {
            self.licenses.refilter();
            self.focus = Focus::On(Target::LicSearch);
        }
        taken
    }

    pub(super) fn licenses_paste(&mut self, text: &str) {
        self.licenses.query.push_str(text.lines().next().unwrap_or_default().trim());
        self.licenses.refilter();
        self.focus = Focus::On(Target::LicSearch);
    }

    pub(super) fn licenses_view(&self, b: Block, cx: &mut Context<Self>) -> AnyElement {
        match b {
            Block::LicNote => {
                let note = if PARTS.is_empty() {
                    "This build was made without the list of what is in it."
                } else {
                    licenses::INTRO
                };
                div().text_size(px(14.)).text_color(theme::muted_light()).child(note).into_any_element()
            }
            Block::LicShares => self.licenses_shares(cx),
            Block::LicSearch => {
                let lit = self.focus == Focus::On(Target::LicSearch);
                let hint = "Search by name or license";
                let on = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.focus = Focus::On(Target::LicSearch);
                    cx.notify();
                });
                let search = widgets::search_box("lic-search", &self.licenses.query, hint, lit, Box::new(on));
                div().flex().child(search).into_any_element()
            }
            Block::LicList => self.licenses_list(cx),
            Block::LicHead => self.licenses_head(cx),
            Block::LicText(k) => self.licenses_text(k),
            _ => div().into_any_element(),
        }
    }

    /// The licences as one bar, each as wide as its share, and under it each
    /// one's name and number, which narrows the list to it. One that asks
    /// for more than its notice is in the warning colour.
    fn licenses_shares(&self, cx: &mut Context<Self>) -> AnyElement {
        let shares = &self.licenses.shares;
        let colour = |k: usize| match shares[k] {
            s if s.asks_more() => theme::warn(),
            Share { license: None, .. } => theme::line_strong(),
            _ => theme::share(k),
        };
        let faded = |k: usize| self.licenses.share.is_some_and(|on| on != k);
        let bar = (0..shares.len()).map(|k| {
            // A share of one in five hundred is still seen.
            div()
                .h_full()
                .min_w(px(5.))
                .flex_basis(px(0.))
                .flex_grow(shares[k].parts as f32)
                .rounded_sm()
                .bg(colour(k))
                .when(faded(k), |d| d.opacity(0.3))
        });
        let legend =
            (0..shares.len()).filter_map(|k| Some((k, Target::LicShare(u8::try_from(k).ok()?)))).map(|(k, t)| {
                let on = cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.show_focus = false;
                    this.activate(t, false, window, cx);
                });
                let chosen = self.licenses.share == Some(k);
                div()
                    .id(SharedString::from(format!("lic-share-{k}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .border_2()
                    .border_color(if self.lit(t) { theme::focus() } else { theme::clear() })
                    .text_size(px(13.))
                    .cursor_pointer()
                    .when(chosen, |d| d.bg(theme::accent()))
                    .when(!chosen, |d| d.hover(|s| s.bg(theme::hover())))
                    .child(div().size(px(8.)).rounded_full().bg(if chosen { theme::ink_light() } else { colour(k) }))
                    .child(shares[k].license.unwrap_or("Other"))
                    .child(
                        div()
                            .text_color(if chosen { theme::ink_light() } else { theme::muted_light() })
                            .child(shares[k].parts.to_string()),
                    )
                    .on_click(on)
            });
        let mut licenses: Vec<&str> = PARTS.iter().flat_map(|p| p.license.split(" AND ")).collect();
        licenses.sort_unstable();
        licenses.dedup();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::heading(&format!("Built with {} projects under {} licenses", PARTS.len(), licenses.len())))
            .child(div().flex().gap(px(3.)).h(px(8.)).w_full().children(bar))
            .child(div().flex().flex_wrap().gap_x_2().gap_y_1().children(legend))
            .into_any_element()
    }

    fn licenses_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let body = if self.licenses.rows.is_empty() {
            let say = match self.licenses.share {
                Some(_) => "Nothing under this license has that name. Choose the license again to search them all.",
                None => "Nothing here has that in its name or license.",
            };
            div().px_3().py_3().text_size(px(14.)).text_color(theme::muted_light()).child(say).into_any_element()
        } else {
            uniform_list(
                "lic-rows",
                self.licenses.rows.len(),
                cx.processor(|this, range: Range<usize>, _window, cx| this.licenses_rows(range, cx)),
            )
            .track_scroll(&self.licenses.list)
            .flex_1()
            .into_any_element()
        };
        panel().h(px(LIST_H)).flex_none().flex().flex_col().py_1().child(body).into_any_element()
    }

    fn licenses_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let lit = self.lit(Target::LicList);
        range
            .filter_map(|row| {
                let p = &PARTS[*self.licenses.rows.get(row)?];
                let on = cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.show_focus = false;
                    this.licenses.choose(row);
                    this.activate(Target::LicList, false, window, cx);
                });
                let chosen = row == self.licenses.selected;
                let row =
                    widgets::list_row(format!("lic-row-{row}"), None, p.title(), p.license, chosen, lit, Box::new(on));
                Some(row.into_any_element())
            })
            .collect()
    }

    /// The chosen part: its name, what it is, its licence, what is inside
    /// it, who made it, and its source.
    fn licenses_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(p) = self.licenses.chosen() else { return div().into_any_element() };
        let quiet = |s: String| div().text_size(px(14.)).text_color(theme::muted_light()).child(s);
        div()
            .mt_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(24.)).font_weight(FontWeight::SEMIBOLD).child(p.title()))
                    .children((!p.about.is_empty()).then(|| div().text_size(px(15.)).child(p.about)))
                    .child(quiet(p.choice().unwrap_or_else(|| p.license.to_string())))
                    .children((!p.inside.is_empty()).then(|| quiet(format!("Has inside it: {}", p.inside))))
                    .children((!p.authors.is_empty()).then(|| quiet(format!("By {}", p.authors)))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(self.small_button(Target::LicSource, "Open its source", Look::Secondary, true, cx))
                    .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(p.source)),
            )
            .into_any_element()
    }

    fn licenses_text(&self, k: u16) -> AnyElement {
        let Some((file, text)) = self.licenses.pieces.get(usize::from(k)) else { return div().into_any_element() };
        let piece = panel()
            .px_4()
            .py_3()
            .border_2()
            .border_color(if self.lit(Target::LicText(k)) { theme::focus() } else { theme::clear() })
            .text_size(px(13.))
            .child(text.clone());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(file.map(|f| widgets::heading(f).mt_2()))
            .child(piece)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_narrows_the_list_and_keeps_the_choice() {
        let mut l = Licenses::default();
        assert_eq!(l.rows.len(), PARTS.len());
        let serde = l.rows.iter().position(|&k| PARTS[k].name == "serde").unwrap();
        l.move_to(serde);
        l.query = "SERDE".into();
        l.refilter();
        assert!(l.rows.len() > 1 && l.rows.len() < 20, "{}", l.rows.len());
        assert_eq!(l.chosen().map(|p| p.name), Some("serde"));
        l.query = "no such thing".into();
        l.refilter();
        assert!(l.chosen().is_none() && l.pieces.is_empty());
        l.query = "lgpl".into();
        l.refilter();
        assert!(l.rows.iter().all(|&k| PARTS[k].license.contains("LGPL")));
        l.query.clear();
        for k in 0..l.shares.len() {
            l.share = Some(k);
            l.refilter();
            assert_eq!(l.rows.len(), l.shares[k].parts, "{:?}", l.shares[k]);
        }
    }

    /// Nothing of a text is lost in cutting it, and its name is said once.
    #[test]
    fn a_text_in_pieces_is_the_whole_text() {
        let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        for (file, text) in PARTS.iter().flat_map(Part::texts) {
            let cut = pieces(file, text);
            assert_eq!(words(&cut.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n")), words(text));
            assert_eq!(cut.iter().filter(|(f, _)| f.is_some()).count(), 1, "{file}");
        }
    }
}
