//! A gamepad's input report as its descriptor describes it: the axes (the
//! Generic Desktop X to Wheel usages, numbered in usage order as a mapping
//! line's `a0`, `a1`...), the hat switches (`h0`...) and the buttons (the
//! Button page's usage n is `b(n-1)`). Nothing here knows a pad's maker.

use super::descriptor::{Content, Descriptor, Field, Report, usage};

/// An axis: its Generic Desktop usage, its field and its logical range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Axis {
    pub usage: u16,
    pub field: Field,
}

/// The report a pad is read from, and where its controls are in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub id: u8,
    pub numbered: bool,
    /// Its data's length in bytes, after the id.
    pub len: usize,
    /// In usage order: the index is the mapping's `aN`.
    pub axes: Vec<Axis>,
    pub hats: Vec<Field>,
    /// Variable button fields by usage, or arrays of button usages.
    pub buttons: Vec<Field>,
    /// One more than the highest button usage's index.
    pub button_count: usize,
}

/// A report's controls, decoded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Logical values, in [`Layout::axes`]' order.
    pub axes: Vec<i32>,
    /// Each hat as directions: 1 up, 2 right, 4 down, 8 left; 0 centred.
    pub hats: Vec<u8>,
    /// Indexed by button usage minus one.
    pub buttons: Vec<bool>,
}

/// Whether `f` sits in a joystick's or a game pad's application collection.
fn in_a_pad(f: &Field) -> bool {
    f.application.is_some_and(|a| a.page == usage::GENERIC_DESKTOP && matches!(a.id, usage::JOYSTICK | usage::GAME_PAD))
}

impl Layout {
    /// The first input report in a joystick's or a game pad's collection
    /// that has X and Y: the one the pad sends by default.
    pub fn of(desc: &Descriptor) -> Option<Layout> {
        desc.inputs.iter().find_map(|r| Layout::of_report(r, desc.numbered))
    }

    fn of_report(r: &Report, numbered: bool) -> Option<Layout> {
        let fields = || r.fields.iter().filter(|f| in_a_pad(f));
        let desktop = |f: &&Field, lo: u16, hi: u16| matches!(f.content, Content::Value(u) if u.page == usage::GENERIC_DESKTOP && (lo..=hi).contains(&u.id));
        let mut axes: Vec<Axis> = fields()
            .filter(|f| desktop(f, usage::X, usage::WHEEL))
            .filter_map(|f| match f.content {
                Content::Value(u) => Some(Axis { usage: u.id, field: f.clone() }),
                Content::Array(_) => None,
            })
            .collect();
        axes.sort_by_key(|a| a.usage);
        axes.dedup_by_key(|a| a.usage);
        if !(axes.iter().any(|a| a.usage == usage::X) && axes.iter().any(|a| a.usage == usage::X + 1)) {
            return None;
        }
        let hats = fields().filter(|f| desktop(f, usage::HAT_SWITCH, usage::HAT_SWITCH)).cloned().collect();
        let is_button = |f: &&Field| match &f.content {
            Content::Value(u) => u.page == usage::BUTTON,
            Content::Array(us) => us.iter().any(|u| u.page == usage::BUTTON),
        };
        let buttons: Vec<Field> = fields().filter(is_button).cloned().collect();
        let button_count = buttons
            .iter()
            .flat_map(|f| match &f.content {
                Content::Value(u) => vec![u.id],
                Content::Array(us) => us.iter().filter(|u| u.page == usage::BUTTON).map(|u| u.id).collect(),
            })
            .max()
            .map_or(0, usize::from);
        Some(Layout { id: r.id, numbered, len: r.bits.div_ceil(8) as usize, axes, hats, buttons, button_count })
    }

    /// The report's data when `report` (as read, its id first when the
    /// reports are numbered) is this layout's; None for another report.
    pub fn data<'a>(&self, report: &'a [u8]) -> Option<&'a [u8]> {
        if self.numbered {
            match report.split_first() {
                Some((&id, rest)) if id == self.id => Some(rest),
                _ => None,
            }
        } else {
            Some(report)
        }
    }

    /// A report decoded; None when it is another report or too short.
    pub fn decode(&self, report: &[u8]) -> Option<State> {
        let data = self.data(report)?;
        if data.len() < self.len {
            return None;
        }
        let axes = self.axes.iter().map(|a| a.field.value(data)).collect::<Option<Vec<_>>>()?;
        let hats = self.hats.iter().map(|h| h.value(data).map(|v| hat(h, v))).collect::<Option<Vec<_>>>()?;
        let mut buttons = vec![false; self.button_count];
        for f in &self.buttons {
            let v = f.value(data)?;
            let on = match &f.content {
                Content::Value(u) => (v != 0).then_some(u.id),
                Content::Array(us) => usize::try_from(v - f.logical_min)
                    .ok()
                    .and_then(|i| us.get(i))
                    .filter(|u| u.page == usage::BUTTON && (f.logical_min..=f.logical_max).contains(&v))
                    .map(|u| u.id),
            };
            if let Some(id) = on.filter(|&id| id > 0) {
                buttons[usize::from(id) - 1] = true;
            }
        }
        Some(State { axes, hats, buttons })
    }
}

/// A hat switch's value as directions. The Usage Tables' hat switch: the
/// logical minimum is north (up), each step on is the next position
/// clockwise, evenly spaced round the circle; a value outside the logical
/// range is no direction (the null state).
fn hat(f: &Field, v: i32) -> u8 {
    let positions = f.logical_max - f.logical_min + 1;
    if positions < 4 || !(f.logical_min..=f.logical_max).contains(&v) {
        return 0;
    }
    let angle = (v - f.logical_min) * 360 / positions;
    let mut dirs = 0;
    if angle <= 45 || angle >= 315 {
        dirs |= 1;
    }
    if (45..=135).contains(&angle) {
        dirs |= 2;
    }
    if (135..=225).contains(&angle) {
        dirs |= 4;
    }
    if (225..=315).contains(&angle) {
        dirs |= 8;
    }
    dirs
}

#[cfg(test)]
mod tests;
