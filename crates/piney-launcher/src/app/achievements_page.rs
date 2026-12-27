//! The Achievements page: the port's sets (piney-achievements), each
//! achievement a row, and which of them the player has, from the list the
//! game writes as it is played. A hidden one says nothing of itself until it
//! is earned.

use std::time::SystemTime;

use gpui::{AnyElement, div, prelude::*, px};
use piney_achievements::ledger::Entry;
use piney_achievements::{Achievement, Ledger, Set, set};
use piney_data::home::Places;

use super::database::recent::ago;
use super::{Block, Launcher, Target, widgets};
use crate::theme;

/// The page's state.
#[derive(Default)]
pub struct Achievements {
    /// The player's list, read again when the game has written it.
    ledger: Option<Ledger>,
    written: Option<SystemTime>,
}

impl Achievements {
    /// The list read, if it is not the one on the page; whether it was.
    pub fn poll(&mut self, places: &Places) -> bool {
        let path = places.achievements();
        let written = path.metadata().and_then(|m| m.modified()).ok();
        if self.ledger.is_some() && self.written == written {
            return false;
        }
        self.written = written;
        self.ledger = Some(Ledger::open(path));
        true
    }

    fn earned(&self, set: &Set, a: &Achievement) -> Option<Entry> {
        self.ledger.as_ref()?.earned(&set.key(a))
    }

    /// How many of `sets`' the player has and what they are worth, each of all.
    fn total(&self, sets: &[Set]) -> Total {
        let mut t = Total::default();
        for (set, a) in sets.iter().flat_map(|s| s.all.iter().map(move |a| (s, a))) {
            let has = self.earned(set, a).is_some();
            t.earned += u32::from(has);
            t.all += 1;
            t.points += if has { a.points } else { 0 };
            t.of += a.points;
        }
        t
    }
}

#[derive(Default, Debug, PartialEq)]
struct Total {
    earned: u32,
    all: u32,
    points: u32,
    of: u32,
}

/// What a row says: its name, the line under it, and the word at its end.
fn says(a: &Achievement, earned: Option<Entry>, progress: Option<(u32, u32)>) -> (&str, String, String) {
    match earned {
        Some(e) => (&a.name, a.about.clone(), format!("{}, {}", e.volume.name(), ago(e.time))),
        None if a.hidden => ("Hidden", "Part of the story".into(), format!("{} points", a.points)),
        None => {
            let so_far = progress.filter(|p| p.0 > 0).map(|(n, of)| format!(" ({n} of {of})")).unwrap_or_default();
            (&a.name, format!("{}{so_far}", a.about), format!("{} points", a.points))
        }
    }
}

fn at(i: u8, j: u8) -> Option<(&'static Set, &'static Achievement)> {
    let set = set::bundled().get(usize::from(i))?;
    Some((set, set.all.get(usize::from(j))?))
}

impl Launcher {
    pub(super) fn achievement_blocks(&self) -> Vec<Block> {
        let sets = (0..=u8::MAX).zip(set::bundled());
        let rows = sets.flat_map(|(i, s)| {
            let of = (0..=u8::MAX).zip(&s.all).map(move |(j, _)| Block::Achievement(i, j));
            std::iter::once(Block::AchievementSet(i)).chain(of)
        });
        std::iter::once(Block::AchievementsNote).chain(rows).collect()
    }

    /// What of all there is the player has, in words and as a bar.
    pub(super) fn achievements_note(&self) -> AnyElement {
        let page = &self.achievements;
        let t = page.total(set::bundled());
        let kept_off = page.ledger.as_ref().is_some_and(Ledger::is_kept_off);
        let line = if kept_off {
            "The list of what you have earned (achievements.json) could not be read, so it is left as it is and nothing new is added to it.".to_string()
        } else {
            format!("You have {} of {}, worth {} of {} points.", t.earned, t.all, t.points, t.of)
        };
        let share = t.points as f32 / t.of.max(1) as f32;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_size(px(15.)).when(kept_off, |d| d.text_color(theme::warn())).child(line))
            .child(
                div()
                    .h(px(8.))
                    .w_full()
                    .rounded_sm()
                    .bg(theme::faint())
                    .child(div().h_full().w(gpui::relative(share)).rounded_sm().bg(theme::accent())),
            )
            .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(
                "The game keeps them as you play, in every volume, with rules and mods on as well. To be told in the game too, turn on Achievement notices in Settings.",
            ))
            .into_any_element()
    }

    pub(super) fn achievement_set(&self, i: u8) -> AnyElement {
        let Some(s) = set::bundled().get(usize::from(i)) else { return div().into_any_element() };
        let t = self.achievements.total(std::slice::from_ref(s));
        div()
            .mt_4()
            .flex()
            .justify_between()
            .child(widgets::heading(&s.name))
            .child(
                div().text_size(px(13.)).text_color(theme::muted_light()).child(format!("{} of {}", t.earned, t.all)),
            )
            .into_any_element()
    }

    pub(super) fn achievement_row(&self, i: u8, j: u8) -> AnyElement {
        let Some((s, a)) = at(i, j) else { return div().into_any_element() };
        let earned = self.achievements.earned(s, a);
        let progress = self.achievements.ledger.as_ref().and_then(|l| s.progress(a, l));
        let (name, under, aside) = says(a, earned, progress);
        let mark = div().flex_none().size(px(10.)).rounded_full().border_1();
        let mark = match earned {
            Some(_) => mark.border_color(theme::good()).bg(theme::good()),
            None => mark.border_color(theme::line_strong()),
        };
        let line = div()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(15.))
            .when(earned.is_none(), |d| d.text_color(theme::muted_light()))
            .child(mark)
            .child(name.to_string())
            .into_any_element();
        let lit = self.lit(Target::Achievement(i, j));
        // The rows sit as close as Settings' (6 px), the page's gap 12.
        widgets::row(format!("achievement-{i}-{j}"), line, Some(under), aside, lit, None).mt(px(-6.)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use piney_data::volume::Volume;

    use super::*;

    fn a(hidden: bool) -> Achievement {
        let text = format!(
            "id = \"t\"\nname = \"T\"\n[[achievement]]\nid = \"a\"\nname = \"Oink\"\nabout = \"Get it\"\npoints = 5\nhidden = {hidden}\nwhen = {{ level = 2 }}\n"
        );
        Set::read(&text).unwrap().all.remove(0)
    }

    #[test]
    fn a_hidden_one_says_nothing_until_it_is_earned() {
        let hidden = a(true);
        let (name, under, aside) = says(&hidden, None, None);
        assert_eq!((name, under.as_str(), aside.as_str()), ("Hidden", "Part of the story", "5 points"));
        let e = Entry { volume: Volume::MutJp, time: 0 };
        let (name, under, aside) = says(&hidden, Some(e), None);
        assert_eq!((name, under.as_str()), ("Oink", "Get it"));
        assert!(aside.starts_with(&Volume::MutJp.name()), "{aside}");
    }

    #[test]
    fn one_that_counts_says_how_far_it_is() {
        let open = a(false);
        assert_eq!(says(&open, None, Some((0, 3))).1, "Get it");
        assert_eq!(says(&open, None, Some((2, 3))).1, "Get it (2 of 3)");
    }

    #[test]
    fn the_total_is_of_all_the_sets() {
        let t = Achievements::default().total(set::bundled());
        assert_eq!((t.earned, t.points), (0, 0));
        assert_eq!(t.all as usize, set::bundled().iter().map(|s| s.all.len()).sum::<usize>());
        assert!(t.of > 0);
    }
}
