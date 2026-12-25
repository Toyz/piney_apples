//! The window's small shared controls, in the look of the Settings page:
//! a section heading, a segmented control, a stepper, the tabs under a
//! page's title, a link chip, a row. Each takes its click as a closure (a
//! listener of the window's), and is lit by the pad's focus rim as the
//! other controls are.

use gpui::{AnyElement, App, ClickEvent, FontWeight, SharedString, Window, div, prelude::*, px};

use crate::theme;

/// What a click does.
pub type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A part of a segmented control or of the tabs.
pub struct Segment {
    pub id: SharedString,
    pub label: SharedString,
    pub chosen: bool,
    /// The pad's focus is on it.
    pub lit: bool,
    /// None: it cannot be chosen now.
    pub on: Option<OnClick>,
}

/// A section's heading: small capitals in the quiet colour, as Settings'
/// sections have them.
pub fn heading(title: &str) -> gpui::Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::muted_light())
        .child(title.to_uppercase())
}

/// Choices side by side in one rim, the chosen one filled (Settings'
/// choices).
pub fn segmented(parts: Vec<Segment>) -> gpui::Div {
    let parts = parts.into_iter().map(|s| {
        let chosen = s.chosen;
        let d = div()
            .id(s.id)
            .px_3()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(if s.lit { theme::focus() } else { theme::clear() })
            .text_size(px(14.))
            .whitespace_nowrap()
            .when(chosen, |d| d.bg(theme::accent()).text_color(theme::ink_light()).font_weight(FontWeight::SEMIBOLD))
            .when(!chosen, |d| d.text_color(theme::muted_light()))
            .child(s.label);
        match s.on {
            Some(on) if !chosen => d.cursor_pointer().hover(|h| h.bg(theme::hover())).on_click(on),
            Some(on) => d.cursor_pointer().on_click(on),
            None => d.opacity(0.5),
        }
    });
    div().flex().gap(px(2.)).p(px(2.)).rounded_md().border_1().border_color(theme::line_strong()).children(parts)
}

/// A value between two arrows, in one rim. An arrow with no click is at its
/// end, or waits.
pub fn stepper(id: &str, value: String, down: Option<OnClick>, up: Option<OnClick>) -> gpui::Div {
    let arrow = |sign: &'static str, on: Option<OnClick>| {
        let d = div()
            .id(SharedString::from(format!("{id}{sign}")))
            .w(px(30.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(16.))
            .child(sign);
        match on {
            Some(on) => d.text_color(theme::ink_light()).cursor_pointer().hover(|h| h.bg(theme::hover())).on_click(on),
            None => d.text_color(theme::muted_light()),
        }
    };
    let value = div()
        .w(px(124.))
        .flex()
        .justify_center()
        .border_l_1()
        .border_r_1()
        .border_color(theme::line())
        .text_size(px(14.))
        .child(value);
    div()
        .flex()
        .items_center()
        .h(px(30.))
        .rounded_md()
        .border_1()
        .border_color(theme::line_strong())
        .overflow_hidden()
        .child(arrow("<", down))
        .child(value)
        .child(arrow(">", up))
}

/// A page's tabs under its title: words, the chosen one bright with a bar
/// of the accent under it.
pub fn tabs(parts: Vec<Segment>) -> gpui::Div {
    let parts = parts.into_iter().map(|s| {
        let chosen = s.chosen;
        let d = div()
            .id(s.id)
            .flex()
            .flex_col()
            .gap_1()
            .px_1()
            .pt_1()
            .rounded_sm()
            .border_1()
            .border_color(if s.lit { theme::focus() } else { theme::clear() })
            .text_size(px(16.))
            .when(chosen, |d| d.text_color(theme::ink_light()).font_weight(FontWeight::SEMIBOLD))
            .when(!chosen, |d| d.text_color(theme::muted_light()).hover(|h| h.text_color(theme::ink_light())))
            .child(s.label)
            .child(div().h(px(2.)).rounded_full().bg(if chosen { theme::accent() } else { theme::clear() }));
        match s.on {
            Some(on) => d.cursor_pointer().on_click(on),
            None => d.opacity(0.5),
        }
    });
    div().flex().gap_6().border_b_1().border_color(theme::line()).children(parts)
}

/// A link to another row: a name in the accent colour on a faint tile,
/// never broken across lines.
pub fn chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    lit: bool,
    on: OnClick,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .flex_none()
        .whitespace_nowrap()
        .px_1p5()
        .rounded_sm()
        .border_1()
        .border_color(if lit { theme::focus() } else { theme::clear() })
        .bg(theme::faint())
        .text_color(theme::accent_hover())
        .cursor_pointer()
        .hover(|d| d.bg(theme::hover()))
        .child(label.into())
        .on_click(on)
}

/// A row as Settings has its rows: a panel, its line and a quieter line
/// under it on the left, a quiet word on the right, rimmed while the pad's
/// focus is on it; a click (`on`) anywhere on it.
pub fn row(
    id: impl Into<SharedString>,
    line: AnyElement,
    under: Option<String>,
    aside: String,
    lit: bool,
    on: Option<OnClick>,
) -> gpui::Stateful<gpui::Div> {
    let d = super::panel()
        .id(id.into())
        .flex()
        .items_center()
        .justify_between()
        .gap_6()
        .px_4()
        .py_2p5()
        .border_2()
        .border_color(if lit { theme::focus() } else { theme::clear() })
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(line)
                .children(under.map(|u| div().text_size(px(13.)).text_color(theme::muted_light()).child(u))),
        )
        .child(div().flex_none().text_size(px(13.)).text_color(theme::muted_light()).child(aside));
    match on {
        Some(on) => d.cursor_pointer().hover(|h| h.bg(theme::hover())).on_click(on),
        None => d,
    }
}

/// A search box: what is typed, a bar after it while the focus is on it,
/// else `hint`.
pub fn search_box(
    id: impl Into<SharedString>,
    query: &str,
    hint: impl Into<SharedString>,
    lit: bool,
    on: OnClick,
) -> gpui::Stateful<gpui::Div> {
    let text = if query.is_empty() && !lit {
        div().text_color(theme::muted_light()).child(hint.into())
    } else {
        div().child(format!("{query}{}", if lit { "|" } else { "" }))
    };
    div()
        .id(id.into())
        .flex_1()
        .min_w_0()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(if lit { theme::focus() } else { theme::line_strong() })
        .bg(theme::tile())
        .text_size(px(14.))
        .cursor_text()
        .child(text)
        .on_click(on)
}

/// A key typed on a page with a search box, into `query`: Backspace takes
/// the last letter back; whether it was taken.
pub fn type_into(query: &mut String, on_box: bool, key: &str, typed: Option<&str>) -> bool {
    if key == "backspace" && on_box {
        query.pop();
        return true;
    }
    // Space chooses on a button; in the box it is a letter.
    let letters = typed.filter(|s| !s.is_empty() && !s.chars().any(char::is_control) && (key != "space" || on_box));
    letters.is_some_and(|s| {
        query.push_str(s);
        true
    })
}

/// The height of a list's row.
const ROW_H: f32 = 30.;

/// A list's row: a name and a quieter note at its end, filled when chosen.
pub fn list_row(
    id: impl Into<SharedString>,
    key: Option<gpui::Div>,
    name: impl Into<SharedString>,
    note: impl Into<SharedString>,
    chosen: bool,
    lit: bool,
    on: OnClick,
) -> gpui::Stateful<gpui::Div> {
    let quiet = if chosen { theme::ink_light() } else { theme::muted_light() };
    div()
        .id(id.into())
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
        .children(key.map(|k| k.flex_none().text_size(px(13.)).text_color(quiet)))
        .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).child(name.into()))
        .child(div().flex_none().text_size(px(13.)).text_color(quiet).child(note.into()))
        .on_click(on)
}
