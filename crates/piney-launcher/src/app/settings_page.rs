//! The Settings page: a section per group of piney-game's table (Display,
//! Sound, Controls, Keyboard, Gameplay), then the launcher's own (Saves,
//! Updates). Each row is a label, its line for players and a control that
//! fits what it holds (`Setting::kind`): a switch, choices side by side, a
//! slider, a stepper, or a key with its Clear. Left and right change the
//! row with the focus, A flips or cycles it (on a key: waits for the next
//! key pressed); a Reset to defaults asks first. The game's settings wait
//! while it runs.

use gpui::{
    AnyElement, ClickEvent, Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString, div,
    prelude::*, px,
};
use piney_controls::Keycap;
use piney_game::settings::{Control, Key, Kind, Section, Setting, Value};

use super::{Block, Focus, Launcher, Look, Target, Tone, banner, panel, widgets};
use crate::found::game_mode;
use crate::theme;

/// A section of the page, and what its Reset to defaults resets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Game(Section),
    Saves,
    Updates,
}

impl Group {
    fn title(self) -> &'static str {
        match self {
            Group::Game(s) => s.title(),
            Group::Saves => "Saves",
            Group::Updates => "Updates",
        }
    }
}

/// Whether `k` is a key binding's row.
pub(super) fn is_key(k: Key) -> bool {
    matches!(k.setting().kind, Kind::Key)
}

/// Whether left and right change `t` (a key row's move to its Clear).
pub(super) fn steps(t: Target) -> bool {
    match t {
        Target::Setting(k) => !is_key(k),
        Target::UpdateCheck => true,
        _ => false,
    }
}

/// A key as a player reads it, or that there is none.
fn key_label(cap: Option<Keycap>) -> String {
    cap.map_or_else(|| "no key".into(), Keycap::label)
}

/// A slider's track, and its thumb.
const TRACK: f32 = 200.;
const THUMB: f32 = 16.;

impl Launcher {
    /// The page's blocks, top to bottom.
    pub(super) fn settings_blocks(&self) -> Vec<Block> {
        let mut b = vec![Block::SettingsNote];
        for section in Section::ALL {
            b.push(Block::Heading(Group::Game(section)));
            b.extend(section.settings().map(|s| Block::Setting(s.key)));
        }
        b.push(Block::Heading(Group::Saves));
        b.push(Block::Saves);
        b.extend(self.saves_move.is_some().then_some(Block::SavesMove));
        b.push(Block::Heading(Group::Updates));
        b.push(Block::UpdateCheck);
        b
    }

    /// A heading's targets: its Reset to defaults, or the question's
    /// answers while it asks. Saves has its own Reset to default.
    pub(super) fn heading_targets(&self, g: Group) -> Vec<Target> {
        match g {
            _ if self.confirm_reset == Some(g) => vec![Target::ConfirmReset(g), Target::CancelReset],
            Group::Saves => vec![],
            Group::Game(_) | Group::Updates => vec![Target::Reset(g)],
        }
    }

    /// Whether the game's settings can change now: not while it runs, as
    /// it keeps its own copy and writes the file as its menus change it.
    fn game_free(&self) -> bool {
        self.game.is_none()
    }

    /// Whether `g` has anything to reset, and can now.
    fn resettable(&self, g: Group) -> bool {
        match g {
            Group::Game(s) => self.game_free() && !self.options.is_default(s),
            Group::Updates => !self.config.check_for_updates || self.config.skip_version.is_some(),
            Group::Saves => false,
        }
    }

    /// Left or right (`Some(up)`) or A (None) on a row.
    pub(super) fn change_option(&mut self, t: Target, step: Option<bool>) {
        let written = match t {
            // The launcher's own: changeable while the game runs.
            Target::UpdateCheck => {
                let on = step.unwrap_or(!self.config.check_for_updates);
                if on != self.config.check_for_updates {
                    self.config.check_for_updates = on;
                    self.store_config();
                }
                Ok(())
            }
            Target::Setting(_) if !self.game_free() => Ok(()),
            // A key row: A waits for a key (or stops waiting); left and
            // right move to its Clear.
            Target::Setting(k) if is_key(k) => {
                if step.is_none() {
                    self.binding = if self.binding == Some(k) { None } else { Some(k) };
                }
                Ok(())
            }
            Target::Setting(k) => match step {
                Some(up) => self.options.step(k, up),
                None => self.options.cycle(k),
            },
            _ => Ok(()),
        };
        if let Err(e) = written {
            self.banner = banner(Tone::Bad, format!("The setting could not be saved: {e}"));
        }
    }

    /// `k` set to `v` by a click, a touch or a drag.
    fn set_option(&mut self, k: Key, v: Value) {
        if !self.game_free() {
            return;
        }
        self.show_focus = false;
        self.focus = Focus::On(Target::Setting(k));
        if let Err(e) = self.options.set(k, v) {
            self.banner = banner(Tone::Bad, format!("The setting could not be saved: {e}"));
        }
    }

    /// The key binding `k` given `cap`; one that had `cap` swaps with it.
    pub(super) fn bind_key(&mut self, k: Key, cap: Option<Keycap>) {
        self.binding = None;
        if !self.game_free() {
            return;
        }
        self.banner = match self.options.bind(k, cap) {
            Ok(Some((other, old))) => banner(
                Tone::Good,
                format!(
                    "{} was on {}: {} now has {}.",
                    key_label(cap),
                    other.setting().label,
                    other.setting().label,
                    key_label(old)
                ),
            ),
            Ok(None) => None,
            Err(e) => banner(Tone::Bad, format!("The setting could not be saved: {e}")),
        };
    }

    /// A key pressed while a row waits for one (GPUI's name for it):
    /// Escape stops waiting, a key that can be bound is bound, any other
    /// is refused with the row still waiting.
    pub(super) fn key_for_binding(&mut self, k: Key, name: &str) {
        match Keycap::parse(name) {
            _ if name == "escape" => self.binding = None,
            Some(Some(cap)) => self.bind_key(k, Some(cap)),
            _ => {
                let mut shown = name.to_string();
                if let Some(first) = shown.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                self.banner = banner(
                    Tone::Bad,
                    format!(
                        "{shown} cannot be used: Escape, F1, F11 and ` are the game's own, and only letters, digits, marks and the named keys can be. Press another key, or Escape to keep {}.",
                        key_label(self.options.get(k).as_key())
                    ),
                );
            }
        }
    }

    /// Shift or Ctrl pressed on its own while a row waits for a key: GPUI
    /// tells a modifier by itself only as a change of modifiers.
    pub(super) fn modifiers_for_binding(&mut self, m: &Modifiers) {
        let Some(k) = self.binding else { return };
        let named = if m.shift {
            "shift"
        } else if m.control {
            "control"
        } else {
            return;
        };
        self.bind_key(k, Keycap::parse(named).flatten());
    }

    /// A Reset to defaults: asked first, then done or not.
    pub(super) fn answer_reset(&mut self, t: Target) {
        match t {
            Target::Reset(g) if self.resettable(g) => {
                self.confirm_reset = Some(g);
                self.focus = Focus::On(Target::ConfirmReset(g));
            }
            Target::ConfirmReset(g) => {
                self.confirm_reset = None;
                self.focus = Focus::On(Target::Reset(g));
                let done = match g {
                    Group::Game(s) if self.game_free() => self.options.reset(s).map_err(|e| e.to_string()),
                    Group::Game(_) | Group::Saves => Err("close the game first".into()),
                    Group::Updates => {
                        self.config.check_for_updates = true;
                        self.config.skip_version = None;
                        self.config.store(&self.places).map_err(|e| e.to_string())
                    }
                };
                self.banner = match done {
                    Ok(()) => banner(Tone::Good, format!("{} is back to its defaults.", g.title())),
                    Err(e) => banner(Tone::Bad, format!("{} could not be reset: {e}", g.title())),
                };
            }
            Target::CancelReset => {
                if let Some(g) = self.confirm_reset.take() {
                    self.focus = Focus::On(Target::Reset(g));
                }
            }
            _ => {}
        }
    }

    pub(super) fn settings_note(&self) -> AnyElement {
        let text = if self.game_free() {
            "Kept for all four parts in settings.toml; each part's Option menu changes the same values. With a pad or the keys, left and right change a value and A switches it. On a key, A or a click waits for the key to put there."
        } else {
            "The game is running: its settings can change once it closes (it keeps its own copy until then). Saves and Updates can change now."
        };
        div().text_size(px(14.)).text_color(theme::muted_light()).child(text).into_any_element()
    }

    /// A section's heading, its Reset to defaults on the right, or the
    /// question it asks before resetting.
    pub(super) fn heading_view(&self, g: Group, cx: &mut Context<Self>) -> AnyElement {
        let title = widgets::heading(g.title());
        let right = if self.confirm_reset == Some(g) {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_size(px(14.)).child(format!("Reset {} to its defaults?", g.title())))
                .child(self.small_button(Target::ConfirmReset(g), "Reset", Look::Primary, true, cx))
                .child(self.small_button(Target::CancelReset, "Cancel", Look::Secondary, true, cx))
                .into_any_element()
        } else if g == Group::Saves {
            div().into_any_element()
        } else {
            self.small_button(Target::Reset(g), "Reset to defaults", Look::Secondary, self.resettable(g), cx)
        };
        div()
            .flex()
            .items_end()
            .justify_between()
            .min_h(px(34.))
            .mt_5()
            .px_1()
            .child(title)
            .child(right)
            .into_any_element()
    }

    /// A quieter, smaller button than the page's actions.
    pub(super) fn small_button(
        &self,
        t: Target,
        label: &'static str,
        look: Look,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx));
        super::styled_button(SharedString::from(format!("{t:?}")), label, look, enabled, self.lit(t), on)
            .px_3()
            .py_0p5()
            .text_size(px(13.))
            .into_any_element()
    }

    /// A row of the game's table.
    pub(super) fn setting_row(&self, k: Key, cx: &mut Context<Self>) -> AnyElement {
        let s = k.setting();
        let free = self.game_free();
        let v = self.options.get(k);
        let control = match s.kind.control() {
            Control::Switch => self.switch(Target::Setting(k), v.as_bool(), free, cx),
            Control::Segmented => self.segmented(s, v, free, cx),
            Control::Slider => self.slider(s, v, free, cx),
            Control::Stepper => self.stepper(s, v, free, cx),
            Control::Key => self.keycap(k, v.as_key(), free, cx),
        };
        self.row(Some(Target::Setting(k)), s.label, s.help, control)
    }

    /// The update check's row: the launcher's own, changeable any time.
    pub(super) fn update_check_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let control = self.switch(Target::UpdateCheck, self.config.check_for_updates, true, cx);
        self.row(
            Some(Target::UpdateCheck),
            "Check for a new version at start",
            "Asks GitHub for the newest version's number once; nothing is downloaded or sent.",
            control,
        )
    }

    /// The save folder's row: where the saves are, and Change, Open and
    /// Reset to default (in Game Mode only the reset: the system's folder
    /// dialog is not where a pad reaches).
    pub(super) fn saves_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let free = self.game_free();
        let which = if self.config.save_folder.is_some() { "chosen by you" } else { "the default, in the data folder" };
        let mut help = format!("{} ({which})", super::shown_path(&self.card()));
        if game_mode() {
            help.push_str(". To choose another folder, open piney apples in Desktop Mode.");
        }
        let desk = !game_mode();
        let buttons = div()
            .flex()
            .gap_2()
            .children(desk.then(|| self.small_button(Target::ChangeSaves, "Change", Look::Secondary, free, cx)))
            .children(desk.then(|| self.small_button(Target::OpenSaves, "Open", Look::Secondary, true, cx)))
            .child(self.small_button(
                Target::ResetSaves,
                "Reset to default",
                Look::Secondary,
                free && self.config.save_folder.is_some(),
                cx,
            ))
            .into_any_element();
        // Its buttons take the focus, not the row.
        self.row(None, "Save folder", &help, buttons)
    }

    /// A row: the label and its line on the left, the control on the right,
    /// rimmed while the focus is on `rim`.
    fn row(&self, rim: Option<Target>, label: &str, help: &str, control: AnyElement) -> AnyElement {
        panel()
            .flex()
            .items_center()
            .justify_between()
            .gap_6()
            .px_4()
            .py_2p5()
            .border_2()
            .border_color(if rim.is_some_and(|t| self.lit(t)) { theme::focus() } else { theme::clear() })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(div().text_size(px(15.)).child(label.to_string()))
                    .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(help.to_string())),
            )
            .child(div().flex_none().child(control))
            .into_any_element()
    }

    /// On and off: a track with a knob, its word beside it.
    fn switch(&self, t: Target, on: bool, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let track = div()
            .id(SharedString::from(format!("switch-{t:?}")))
            .w(px(44.))
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .px(px(3.))
            .rounded_full()
            .border_1()
            .when(on, |d| d.justify_end().bg(theme::accent()).border_color(theme::accent()))
            .when(!on, |d| d.justify_start().bg(theme::faint()).border_color(theme::line_strong()))
            .child(div().size(px(16.)).rounded_full().bg(if on { theme::ink_light() } else { theme::muted_light() }))
            .when(enabled, |d| {
                d.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.show_focus = false;
                    this.focus = Focus::On(t);
                    this.change_option(t, None);
                    cx.notify();
                }))
            });
        div()
            .flex()
            .items_center()
            .gap_3()
            .when(!enabled, |d| d.opacity(0.5))
            .child(div().w(px(28.)).text_size(px(14.)).text_color(theme::muted_light()).child(if on {
                "On"
            } else {
                "Off"
            }))
            .child(track)
            .into_any_element()
    }

    /// Two to four choices side by side, the chosen one filled.
    fn segmented(&self, s: &'static Setting, v: Value, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let Kind::Choice { picks, .. } = s.kind else { return div().into_any_element() };
        // A value not listed shows as its nearest pick (Init's camera, say).
        let chosen = picks.iter().position(|p| p.value == v).unwrap_or(0);
        let k = s.key;
        let parts = picks
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let value = p.value;
                let on: Option<widgets::OnClick> = enabled.then(|| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_option(k, value);
                        cx.notify();
                    })) as widgets::OnClick
                });
                widgets::Segment {
                    id: SharedString::from(format!("{k:?}-{i}")),
                    label: p.label.into(),
                    chosen: i == chosen,
                    lit: false,
                    on,
                }
            })
            .collect();
        widgets::segmented(parts).when(!enabled, |d| d.opacity(0.5)).into_any_element()
    }

    /// A track filled to the value, a thumb on it and the value beside it.
    /// A press or a drag anywhere on the track sets the step under it.
    fn slider(&self, s: &'static Setting, v: Value, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some((count, at)) = s.slider(v) else { return div().into_any_element() };
        let k = s.key;
        let frac = if count > 1 { at as f32 / (count - 1) as f32 } else { 0. };
        let left = frac * (TRACK - THUMB);
        let spots = (0..count).map(|i| {
            let value = s.slider_value(i);
            div()
                .flex_1()
                .h_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.set_option(k, value);
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                    if e.pressed_button == Some(MouseButton::Left) && this.options.get(k) != value {
                        this.set_option(k, value);
                        cx.notify();
                    }
                }))
        });
        let track = div()
            .relative()
            .w(px(TRACK))
            .h(px(24.))
            .flex_none()
            .child(div().absolute().top(px(10.)).left_0().w(px(TRACK)).h(px(4.)).rounded_full().bg(theme::faint()))
            .child(
                div()
                    .absolute()
                    .top(px(10.))
                    .left_0()
                    .w(px(left + THUMB / 2.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(theme::accent()),
            )
            .child(
                div()
                    .absolute()
                    .top(px((24. - THUMB) / 2.))
                    .left(px(left))
                    .size(px(THUMB))
                    .rounded_full()
                    .bg(theme::ink_light()),
            )
            .when(enabled, |d| d.cursor_pointer().child(div().absolute().inset_0().flex().children(spots)));
        div()
            .flex()
            .items_center()
            .gap_3()
            .when(!enabled, |d| d.opacity(0.5))
            .child(track)
            .child(div().w(px(52.)).flex().justify_end().text_size(px(14.)).child(s.show(v)))
            .into_any_element()
    }

    /// A key binding: the key in a box (or the wait for one, in the accent
    /// colour), a click starting the wait, and Clear beside it.
    fn keycap(&self, k: Key, cap: Option<Keycap>, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.binding == Some(k);
        let shown = match cap {
            _ if waiting => "Press a key".to_string(),
            Some(c) => c.label(),
            None => "Not set".to_string(),
        };
        let field = div()
            .id(SharedString::from(format!("{k:?}-key")))
            .w(px(184.))
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .border_1()
            .border_color(if waiting { theme::accent() } else { theme::line_strong() })
            .text_size(px(14.))
            .text_color(match cap {
                _ if waiting => theme::accent(),
                Some(_) => theme::ink_light(),
                None => theme::muted_light(),
            })
            .child(shown)
            .when(enabled, |d| {
                d.cursor_pointer().hover(|h| h.bg(theme::hover())).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        this.activate(Target::Setting(k), false, window, cx);
                        cx.notify();
                    },
                ))
            });
        div()
            .flex()
            .items_center()
            .gap_2()
            .when(!enabled, |d| d.opacity(0.5))
            .child(field)
            .child(self.small_button(Target::ClearKey(k), "Clear", Look::Secondary, enabled && cap.is_some(), cx))
            .into_any_element()
    }

    /// A longer list a step at a time: the value between two arrows.
    fn stepper(&self, s: &'static Setting, v: Value, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let k = s.key;
        let arrow = |up: bool, cx: &mut Context<Self>| {
            let can = enabled && s.step(v, up) != v;
            div()
                .id(SharedString::from(format!("{k:?}-{up}")))
                .w(px(30.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(16.))
                .text_color(if can { theme::ink_light() } else { theme::muted_light() })
                .child(if up { ">" } else { "<" })
                .when(can, |d| {
                    d.cursor_pointer().hover(|h| h.bg(theme::hover())).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.set_option(k, k.setting().step(this.options.get(k), up));
                            cx.notify();
                        },
                    ))
                })
        };
        div()
            .flex()
            .items_center()
            .h(px(30.))
            .rounded_md()
            .border_1()
            .border_color(theme::line_strong())
            .overflow_hidden()
            .when(!enabled, |d| d.opacity(0.5))
            .child(arrow(false, cx))
            .child(
                div()
                    .w(px(124.))
                    .flex()
                    .justify_center()
                    .border_l_1()
                    .border_r_1()
                    .border_color(theme::line())
                    .text_size(px(14.))
                    .child(s.show(v)),
            )
            .child(arrow(true, cx))
            .into_any_element()
    }
}
