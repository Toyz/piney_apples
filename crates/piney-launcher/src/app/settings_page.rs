//! The Settings page: a section per group of piney-game's table (Display,
//! Sound, Controls, Keyboard, Gameplay), then the launcher's own (Saves,
//! Updates). Each row is a label, its line for players and a control that
//! fits what it holds (`Setting::kind`): a switch, choices side by side, a
//! slider, a stepper, or a key with its Clear. Left and right change the
//! row with the focus, A flips or cycles it (on a key: waits for the next
//! key pressed); a Reset to defaults asks first. The game's settings wait
//! while it runs. While the page shows, the sidebar lists its sections
//! under Settings: one jumps there, and the one at the top is marked.

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString,
    div, point, prelude::*, px, relative,
};
use piney_controls::{Keycap, PadButton};
use piney_data::volume::Volume;
use piney_game::settings::{Control, Key, Kind, Section, Setting, Value};
use piney_input::Buttons;

use super::{Block, Focus, Launcher, Look, Page, Target, Tone, banner, panel, widgets};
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
    /// The page's sections in its order: the game's, then the launcher's.
    pub fn all() -> impl Iterator<Item = Group> {
        Section::ALL.into_iter().map(Group::Game).chain([Group::Saves, Group::Updates])
    }

    pub fn title(self) -> &'static str {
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

/// Whether `k` is a pad button's row (the port's own pad controls).
pub(super) fn is_button(k: Key) -> bool {
    matches!(k.setting().kind, Kind::Button)
}

/// Whether `k` is set by pressing a key or a button, with a Clear beside.
pub(super) fn is_binding(k: Key) -> bool {
    is_key(k) || is_button(k)
}

/// The pad button a row waiting for one (`binding`) takes from the
/// buttons pressed since the last poll: the first of them, if any.
pub(super) fn pad_binding(binding: Option<Key>, pressed: Buttons) -> Option<(Key, PadButton)> {
    Some((binding.filter(|&k| is_button(k))?, PadButton::first_in(pressed)?))
}

/// Whether left and right change `t` (a binding row's move to its Clear).
pub(super) fn steps(t: Target) -> bool {
    match t {
        Target::Setting(k) => !is_binding(k),
        Target::UpdateCheck
        | Target::TextureUpscale
        | Target::TextureUpscaleScale
        | Target::Rule(_)
        | Target::RuleSetting(..) => true,
        _ => false,
    }
}

/// How far off the top a heading may sit and still count as there.
const SLACK: f32 = 1.;

/// The scroll offset that puts a heading laid out at `head` (unscrolled)
/// at the view's top `top`, kept within the page's `max` scroll.
pub(super) fn jump_offset(head: f32, top: f32, max: f32) -> f32 {
    (top - head).clamp(-max, 0.)
}

/// The section the sidebar marks, from its headings' tops on screen and
/// the view's top and bottom: the one jumped to while its heading shows
/// (the last few cannot reach the top), else the last whose heading has
/// reached the top, or the first while none has.
pub(super) fn section_at(heads: &[(Group, f32)], (top, bottom): (f32, f32), jumped: Option<Group>) -> Option<Group> {
    let shown = |y: f32| y >= top - SLACK && y < bottom;
    if let Some(&(g, _)) = heads.iter().find(|&&(g, y)| Some(g) == jumped && shown(y)) {
        return Some(g);
    }
    heads.iter().take_while(|&&(_, y)| y <= top + SLACK).last().or(heads.first()).map(|&(g, _)| g)
}

/// A key or button as a player reads it, or that there is none.
fn bound_label(v: Value) -> String {
    match v {
        Value::Key(cap) => cap.map_or_else(|| "no key".into(), Keycap::label),
        Value::Button(b) => b.map_or("no button", PadButton::label).into(),
        _ => String::new(),
    }
}

/// A slider's track, and its thumb.
const TRACK: f32 = 200.;
const THUMB: f32 = 16.;

impl Launcher {
    /// The page's blocks, top to bottom.
    pub(super) fn settings_blocks(&self) -> Vec<Block> {
        let mut b = vec![Block::SettingsNote];
        for g in Group::all() {
            b.push(Block::Heading(g));
            match g {
                Group::Game(section) => {
                    b.extend(section.settings().map(|s| Block::Setting(s.key)));
                    // Not the game's: the texture upscale rows belong with
                    // the game's own Display settings, not tucked into
                    // Updates.
                    if section == Section::Display {
                        b.push(Block::TextureUpscale);
                        b.push(Block::TextureUpscaleScale);
                    }
                }
                Group::Saves => {
                    b.push(Block::Saves);
                    b.extend(self.saves_move.is_some().then_some(Block::SavesMove));
                    b.push(Block::ImportSaves);
                }
                Group::Updates => b.push(Block::UpdateCheck),
            }
        }
        b
    }

    /// The first of `g`'s rows that takes the focus (not its Reset).
    fn section_first(&self, g: Group) -> Option<Target> {
        self.blocks()
            .into_iter()
            .skip_while(|&b| b != Block::Heading(g))
            .skip(1)
            .take_while(|b| !matches!(b, Block::Heading(_)))
            .find_map(|b| self.targets(b).first().copied())
    }

    /// The section's heading at the top of the page, the focus on its
    /// first row (and the focus drawn there if a pad or key came).
    pub(super) fn jump_to(&mut self, g: Group) {
        let blocks = self.blocks();
        let Some(i) = blocks.iter().position(|&b| b == Block::Heading(g)) else { return };
        // The page's first child is its title.
        let laid = self.scroll.bounds_for_item(i + 1).map(|head| {
            let view = self.scroll.bounds();
            let y = jump_offset(f32::from(head.top()), f32::from(view.top()), f32::from(self.scroll.max_offset().y));
            self.scroll.set_offset(point(self.scroll.offset().x, px(y)));
            y
        });
        if laid.is_none() {
            self.scroll.scroll_to_top_of_item(i + 1);
        }
        self.jumped = laid.map(|y| (g, y));
        if let Some(t) = self.section_first(g) {
            self.focus = Focus::On(t);
            let (rows, _) = self.grid();
            if let Some(at) = Self::find(&rows, t) {
                self.last_at = at;
            }
        }
    }

    /// The section the sidebar marks while the page shows.
    pub(super) fn marked_section(&self) -> Option<Group> {
        if self.page != Page::Settings {
            return None;
        }
        let dy = f32::from(self.scroll.offset().y);
        let heads: Vec<(Group, f32)> = self
            .blocks()
            .into_iter()
            .enumerate()
            .filter_map(|(i, b)| match b {
                Block::Heading(g) => self.scroll.bounds_for_item(i + 1).map(|r| (g, f32::from(r.top()) + dy)),
                _ => None,
            })
            .collect();
        let view = self.scroll.bounds();
        // A jump holds until the page moves from where it put it.
        let jumped = self.jumped.filter(|&(_, y)| (y - dy).abs() < SLACK).map(|(g, _)| g);
        section_at(&heads, (f32::from(view.top()), f32::from(view.bottom())), jumped)
    }

    /// The page's sections under Settings in the sidebar, smaller and set
    /// in: the marked one in the accent, the pad's focus rimmed.
    pub(super) fn section_links(&self, compact: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let marked = self.marked_section();
        let groups: Vec<Group> = Group::all().collect();
        let last = groups.len() - 1;
        groups
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                let focused = self.show_focus && self.focus == Focus::Section(g) && self.finder.is_none();
                let on = marked == Some(g);
                div()
                    .id(SharedString::from(format!("section-{g:?}")))
                    .ml_4()
                    .px_3()
                    .py(px(if compact { 2. } else { 4. }))
                    .mb(px(if i == last {
                        8.
                    } else if compact {
                        1.
                    } else {
                        2.
                    }))
                    .rounded_md()
                    .text_size(px(14.))
                    .cursor_pointer()
                    .border_2()
                    .border_color(if focused { theme::focus() } else { theme::clear() })
                    .text_color(if on { theme::accent() } else { theme::muted_light() })
                    .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .hover(|s| s.bg(theme::hover()))
                    .child(g.title())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.show_focus = false;
                        this.jump_to(g);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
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
    pub(super) fn game_free(&self) -> bool {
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
            // Not the game's.
            Target::TextureUpscale => {
                let on = step.unwrap_or(!self.config.texture_upscale);
                if on != self.config.texture_upscale {
                    self.config.texture_upscale = on;
                    self.store_config();
                }
                Ok(())
            }
            Target::TextureUpscaleScale => {
                let at = self.config.texture_upscale_scale;
                let next = match step {
                    Some(up) if up => (at + 1).min(4),
                    Some(_) => at.saturating_sub(1).max(2),
                    // A plain click/A press cycles 2 -> 3 -> 4 -> 2.
                    None => if at >= 4 { 2 } else { at + 1 },
                };
                if next != at {
                    self.config.texture_upscale_scale = next;
                    self.store_config();
                }
                Ok(())
            }
            Target::Setting(_) if !self.game_free() => Ok(()),
            // A key or button row: A waits for one (or stops waiting);
            // left and right move to its Clear.
            Target::Setting(k) if is_binding(k) => {
                if step.is_none() {
                    self.binding = if self.binding == Some(k) { None } else { Some(k) };
                }
                Ok(())
            }
            Target::Setting(k) => self.options.change(k, step),
            Target::Rule(_) | Target::RuleSetting(..) => {
                self.change_rule(t, step);
                Ok(())
            }
            Target::SwitchMod(w) => {
                self.switch_mod(w);
                Ok(())
            }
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

    /// The binding `k` given `v` (a key or a button); a row of its kind
    /// that had it swaps with it. A button the game no longer gets is said.
    pub(super) fn bind(&mut self, k: Key, v: Value) {
        self.binding = None;
        if !self.game_free() {
            return;
        }
        self.banner = match self.options.bind(k, v) {
            Ok(Some((other, old))) => banner(
                Tone::Good,
                format!(
                    "{} was on {}: {} now has {}.",
                    bound_label(v),
                    other.setting().label,
                    other.setting().label,
                    bound_label(old)
                ),
            ),
            Ok(None) => self.taken_note(k),
            Err(e) => banner(Tone::Bad, format!("The setting could not be saved: {e}")),
        };
    }

    /// What a pad row now takes from the game, if anything: its button
    /// when the game reads it, or with no hold button that the others act
    /// alone.
    fn taken_note(&self, k: Key) -> Option<super::Banner> {
        let file = &self.options.file;
        if k == Key::StateButton && file.get(k) == Value::Button(None) {
            return banner(
                Tone::Note,
                "No hold button: the save, load, slot and rewind buttons act alone, and the game no longer gets them. One left at its default is not used: set each you want.",
            );
        }
        let b = file.get(k).as_button().filter(|b| b.game_reads() && file.takes_from_game(k))?;
        banner(Tone::Note, format!("The game no longer gets {}: it is the {} now.", b.label(), k.setting().label))
    }

    /// A key pressed while a row waits for one (GPUI's name for it):
    /// Escape stops waiting, a key that can be bound is bound, any other
    /// is refused with the row still waiting.
    pub(super) fn key_for_binding(&mut self, k: Key, name: &str) {
        match Keycap::parse(name) {
            _ if name == "escape" => self.binding = None,
            _ if is_button(k) => {
                self.banner = banner(
                    Tone::Bad,
                    format!(
                        "This row takes a gamepad button: press one on the pad, or Escape to keep {}.",
                        bound_label(self.options.get(k))
                    ),
                );
            }
            Some(Some(cap)) => self.bind(k, Value::Key(Some(cap))),
            _ => {
                let mut shown = name.to_string();
                if let Some(first) = shown.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                self.banner = banner(
                    Tone::Bad,
                    format!(
                        "{shown} cannot be used: Escape, F1, F11 and ` are the game's own, and only letters, digits, marks and the named keys can be. Press another key, or Escape to keep {}.",
                        bound_label(self.options.get(k))
                    ),
                );
            }
        }
    }

    /// Shift or Ctrl pressed on its own while a row waits for a key: GPUI
    /// tells a modifier by itself only as a change of modifiers.
    pub(super) fn modifiers_for_binding(&mut self, m: &Modifiers) {
        let Some(k) = self.binding.filter(|&k| is_key(k)) else { return };
        let named = if m.shift {
            "shift"
        } else if m.control {
            "control"
        } else {
            return;
        };
        self.bind(k, Value::Key(Keycap::parse(named).flatten()));
    }

    /// The pad's buttons pressed since the last poll, while a button row
    /// waits: the first is bound. Whether one was.
    pub(super) fn buttons_for_binding(&mut self, pressed: Buttons) -> bool {
        let Some((k, b)) = pad_binding(self.binding, pressed) else { return false };
        self.bind(k, Value::Button(Some(b)));
        true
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

    /// Not the game's: the texture upscale row, changeable any time (it
    /// only acts once Upscale now is pressed).
    pub(super) fn texture_upscale_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let control = self.switch(Target::TextureUpscale, self.config.texture_upscale, true, cx);
        self.row(
            Some(Target::TextureUpscale),
            "Upscale textures with AI (Real-ESRGAN)",
            "Redraws every built disc's textures larger, once, with Real-ESRGAN (downloaded the first time), \
             installed as a mod. Your discs and the game's own files are never changed; needs a Vulkan \
             graphics card.",
            control,
        )
    }

    /// Not the game's: how many times larger (2x-4x) the texture upscale
    /// option makes each texture, a step at a time; off (greyed out)
    /// unless the upscale itself is on. Only acts once Upscale now is
    /// pressed.
    pub(super) fn texture_upscale_scale_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let n = self.config.texture_upscale_scale;
        let enabled = self.config.texture_upscale;
        let arrow = |up: bool, cx: &mut Context<Self>| {
            let can = enabled && if up { n < 4 } else { n > 2 };
            div()
                .id(SharedString::from(format!("texture-upscale-scale-{up}")))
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
                            this.change_option(Target::TextureUpscaleScale, Some(up));
                            cx.notify();
                        },
                    ))
                })
        };
        let stepper = div()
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
                    .w(px(60.))
                    .flex()
                    .justify_center()
                    .border_l_1()
                    .border_r_1()
                    .border_color(theme::line())
                    .text_size(px(14.))
                    .child(format!("{n}x")),
            )
            .child(arrow(true, cx));
        // Re-running does not need a full disc rebuild (only whichever
        // discs are already known), so it can go right away.
        let can_now = enabled
            && !self.busy()
            && self.upscale_job.is_none()
            && Volume::ALL.into_iter().any(|v| self.library.disc(v).is_some());
        let row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(stepper)
            .child(self.small_button(Target::TextureUpscaleNow, "Upscale now", Look::Secondary, can_now, cx));
        // Not the game's: a running upscale's own progress, done / total
        // textures, the same bar the disc build's own view uses.
        let progress = self.upscale_job.as_ref().and_then(|j| j.snapshot().progress);
        let control = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(row)
            .children(progress.map(|(done, total)| {
                let fraction = if total == 0 { 0.0 } else { done as f32 / total as f32 };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .h(px(6.))
                            .w(px(290.))
                            .rounded_sm()
                            .bg(theme::faint())
                            .child(div().h_full().rounded_sm().w(relative(fraction)).bg(theme::accent())),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted_light())
                            .child(format!("{done} / {total}")),
                    )
            }))
            .into_any_element();
        self.row(
            Some(Target::TextureUpscaleScale),
            "Texture upscale factor",
            "How many times larger each texture becomes (2x sharper but lighter, 4x sharpest but more VRAM \
             and a slower upscale). Changing it only acts once you press Upscale now again.",
            control,
        )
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
            Control::Key | Control::Button => self.binding_field(k, v, free, cx),
        };
        let help = match v.as_button() {
            _ if self.binding != Some(k) || !is_button(k) => s.help.to_string(),
            Some(b) => format!("Press the gamepad button to put here; {} or Escape keeps it as it is.", b.label()),
            None => "Press the gamepad button to put here, or Escape to leave it unset.".into(),
        };
        self.row(Some(Target::Setting(k)), s.label, &help, control)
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

    /// The save import's row: every part's saves from a PCSX2 card, by the
    /// chooser (the cards found; in Desktop Mode also a file or folder).
    pub(super) fn import_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let blocked = self.import_blocked();
        let mut help = String::from(
            "Copy your .hack saves from a PCSX2 memory card into the save folder. Saves it replaces are kept in a backup folder beside it.",
        );
        if let Some(why) = blocked {
            help = format!("{help} {why}");
        }
        let button = self.small_button(Target::Import(None), "Import", Look::Secondary, blocked.is_none(), cx);
        self.row(None, "Import from PCSX2", &help, button)
    }

    /// A row: the label and its line on the left, the control on the right,
    /// rimmed while the focus is on `rim`.
    pub(super) fn row(&self, rim: Option<Target>, label: &str, help: &str, control: AnyElement) -> AnyElement {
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
    pub(super) fn switch(&self, t: Target, on: bool, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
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

    /// A key or button binding: it in a box (or the wait for one, in the
    /// accent colour), a click starting the wait, and Clear beside it.
    fn binding_field(&self, k: Key, v: Value, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.binding == Some(k);
        let set = v.as_bool();
        let shown = match waiting {
            true if is_button(k) => "Press a button".to_string(),
            true => "Press a key".to_string(),
            false => k.setting().show(v),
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
            .text_color(match (waiting, set) {
                (true, _) => theme::accent(),
                (false, true) => theme::ink_light(),
                (false, false) => theme::muted_light(),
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
            .child(self.small_button(Target::Clear(k), "Clear", Look::Secondary, enabled && set, cx))
            .into_any_element()
    }

    /// A longer list a step at a time: the value between two arrows.
    fn stepper(&self, s: &'static Setting, v: Value, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let k = s.key;
        let arrow = |up: bool| {
            (enabled && s.step(v, up) != v).then(|| {
                Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_option(k, k.setting().step(this.options.get(k), up));
                    cx.notify();
                })) as widgets::OnClick
            })
        };
        let (down, up) = (arrow(false), arrow(true));
        widgets::stepper(&format!("{k:?}"), s.show(v), down, up).when(!enabled, |d| d.opacity(0.5)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: Group = Group::Game(Section::Display);
    const KEYBOARD: Group = Group::Game(Section::Keyboard);

    #[test]
    fn the_sections_in_page_order() {
        let titles: Vec<&str> = Group::all().map(Group::title).collect();
        assert_eq!(titles, ["Display", "Sound", "Controls", "Keyboard", "Gameplay", "Saves", "Updates"]);
    }

    #[test]
    fn a_jump_puts_the_heading_at_the_top() {
        // The view's top at 40, the page able to scroll 2000.
        assert_eq!(jump_offset(40., 40., 2000.), 0.);
        assert_eq!(jump_offset(940., 40., 2000.), -900.);
        // Near the end: as far as the page goes.
        assert_eq!(jump_offset(2600., 40., 2000.), -2000.);
    }

    #[test]
    fn the_section_at_the_top_is_marked() {
        let heads =
            |dy: f32| Group::all().enumerate().map(|(i, g)| (g, 100. + 400. * i as f32 + dy)).collect::<Vec<_>>();
        let view = (40., 640.);
        // At the top, no heading has reached it yet: the first.
        assert_eq!(section_at(&heads(0.), view, None), Some(DISPLAY));
        // Scrolled to a heading exactly, and part-way into its section.
        assert_eq!(section_at(&heads(-1260.), view, None), Some(KEYBOARD));
        assert_eq!(section_at(&heads(-1400.), view, None), Some(KEYBOARD));
        // A heading just under the top is not there yet.
        assert_eq!(section_at(&heads(-1255.), view, None), Some(Group::Game(Section::Controls)));
        assert_eq!(section_at(&[], view, None), None);
    }

    #[test]
    fn a_jump_is_marked_while_its_heading_shows() {
        // At the page's end Saves' heading cannot reach the top.
        let heads = [(Group::Game(Section::Gameplay), 30.), (Group::Saves, 300.), (Group::Updates, 420.)];
        let view = (40., 640.);
        assert_eq!(section_at(&heads, view, Some(Group::Saves)), Some(Group::Saves));
        assert_eq!(section_at(&heads, view, None), Some(Group::Game(Section::Gameplay)));
        // One jumped to but out of sight: the top's.
        assert_eq!(section_at(&heads, view, Some(DISPLAY)), Some(Group::Game(Section::Gameplay)));
    }

    /// Fast-forward's rows, then the save states', then the rewind's close
    /// Controls, worked as the page works them by the pad: Left and Right
    /// step the speed, A switches hold and toggle, A on a key row and then
    /// a key puts it there (the key Cross had: Cross takes Space), and a
    /// button row is pressed, not stepped; the file reads back so.
    #[test]
    fn fast_forward_by_the_pad() {
        use Key::{
            FastForwardButton as Button, FastForwardKey as FfKey, FastForwardMode as Mode, FastForwardSpeed as Speed,
        };
        let rows: Vec<Key> = Section::Controls.settings().map(|s| s.key).collect();
        let states = [Key::SaveStateKey, Key::LoadStateKey, Key::StateSlotPreviousKey, Key::StateSlotNextKey];
        let pad = [
            Key::StateButton,
            Key::SaveStateButton,
            Key::LoadStateButton,
            Key::StateSlotPreviousButton,
            Key::StateSlotNextButton,
        ];
        let rewind = [Key::Rewind, Key::RewindSeconds, Key::RewindBudget, Key::RewindKey, Key::RewindButton];
        assert!(rows.ends_with(&[&[Mode, Speed, FfKey, Button][..], &states, &pad, &rewind].concat()), "{rows:?}");
        for k in [Mode, Speed] {
            assert!(steps(Target::Setting(k)) && !is_binding(k), "{k:?} steps by Left and Right");
        }
        for k in [FfKey, Button, Key::RewindKey, Key::RewindButton].into_iter().chain(states).chain(pad) {
            assert!(is_binding(k) && !steps(Target::Setting(k)), "{k:?} is pressed, not stepped");
        }
        assert!(is_button(Button) && is_button(Key::RewindButton) && pad.iter().all(|&k| is_button(k)));
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-fast-forward-test");
        let _ = std::fs::remove_dir_all(&dir);
        let mut o = crate::options::Options::load(dir.join("settings.toml"));
        let shown = |o: &crate::options::Options, k: Key| k.setting().show(o.get(k));
        assert_eq!([Mode, Speed, FfKey, Button].map(|k| shown(&o, k)), ["Hold", "3x", "Space", "R3"], "the defaults");
        assert_eq!(states.map(|k| shown(&o, k)), ["F5", "F8", "F6", "F7"], "the save states' keys");
        assert_eq!(pad.map(|k| shown(&o, k)), ["L3", "R1", "L1", "Left", "Right"], "and buttons, as before");
        assert_eq!(rewind.map(|k| shown(&o, k)), ["On", "1 min", "256 MB", "R", "L2"], "the rewind's");
        // Right, Right on the speed: 4x, then Max; a third stays at Max.
        for want in ["4x", "Max", "Max"] {
            o.change(Speed, Some(true)).unwrap();
            assert_eq!(shown(&o, Speed), want);
        }
        o.change(Speed, Some(false)).unwrap();
        assert_eq!(shown(&o, Speed), "4x");
        // A on the mode: Toggle; the button cleared.
        o.change(Mode, None).unwrap();
        o.bind(Button, Value::Button(None)).unwrap();
        assert_eq!(shown(&o, Button), "Not set");
        // A on the key row waits; Enter pressed is put there, Cross's.
        let (enter, space) = (Keycap::parse("enter").flatten(), Keycap::parse("space").flatten());
        assert_eq!(o.bind(FfKey, Value::Key(enter)).unwrap(), Some((Key::KeyCross, Value::Key(space))));
        let back = crate::options::Options::load(dir.join("settings.toml"));
        assert_eq!(
            [Mode, Speed, FfKey, Button, Key::KeyCross].map(|k| back.get(k)),
            [Value::Int(1), Value::Int(4), Value::Key(enter), Value::Button(None), Value::Key(space)]
        );
        assert!(!back.is_default(Section::Controls));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A button row bound with the pad alone, as the window does it: A on
    /// the row (Cross, its press counted) starts the wait; Cross still held
    /// is no press; the next button pressed is bound, and one already on
    /// another of the pad rows swaps. A key row or no wait takes no button.
    #[test]
    fn a_button_bound_by_the_pad() {
        let mut presses = crate::nav::Presses::default();
        let cross = Buttons::CROSS;
        assert_eq!(presses.feed(cross, cross), cross, "A on the row: a press, which starts the wait");
        let waiting = Some(Key::SaveStateButton);
        let still = presses.feed(cross, Buttons::NONE);
        assert_eq!(pad_binding(waiting, still), None, "Cross still held from the A");
        let r2 = presses.feed(cross | Buttons::R2, Buttons::NONE);
        assert_eq!(pad_binding(waiting, r2), Some((Key::SaveStateButton, PadButton::R2)));
        // A tap between two polls counts; so does Cross pressed again.
        assert_eq!(presses.feed(Buttons::NONE, Buttons::L1), Buttons::L1);
        assert_eq!(
            pad_binding(waiting, presses.feed(cross, Buttons::NONE)),
            Some((Key::SaveStateButton, PadButton::Cross))
        );
        assert_eq!(pad_binding(Some(Key::SaveStateKey), Buttons::R1), None, "a key row waits for a key");
        assert_eq!(pad_binding(None, Buttons::R1), None);
        // Bound: L3, the hold button's, swaps; the file has both by name.
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-pad-binding-test");
        let _ = std::fs::remove_dir_all(&dir);
        let mut o = crate::options::Options::load(dir.join("settings.toml"));
        let (l3, r1) = (Value::Button(Some(PadButton::L3)), Value::Button(Some(PadButton::R1)));
        assert_eq!(o.bind(Key::SaveStateButton, l3).unwrap(), Some((Key::StateButton, r1)));
        assert_eq!(o.bind(Key::SaveStateButton, l3).unwrap(), None, "pressed again: kept");
        let back = crate::options::Options::load(dir.join("settings.toml"));
        assert_eq!([Key::StateButton, Key::SaveStateButton].map(|k| back.get(k)), [r1, l3]);
        assert!(back.file.takes_from_game(Key::StateButton), "R1 held lets the pad go: the game loses it");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
