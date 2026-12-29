//! The toolset (docs/port/toolset.md): a window that shows the running world to
//! whoever makes a mod. The pointer flies through it, and says of any place of
//! the picture what is there and where, as a script has it.

mod world;

use std::cell::Cell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, Corners, FocusHandle, FontWeight, KeyDownEvent, KeyUpEvent,
    ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent,
    ScrollHandle, SharedString, Task, Window, canvas, div, point, prelude::*, px, size,
};
use piney_data::home::Places;
use piney_data::volume::Volume;
use piney_game::Command;
use piney_game::stage::{Here, Under};
use piney_rules::hook::Target;

use crate::app::widgets::{self, Segment};
use crate::{frame, theme};
use world::{News, Shown, World};

/// How often the window looks for a new frame.
const LOOK: Duration = Duration::from_millis(8);
/// How often it asks who is there, while that is shown.
const ASK: Duration = Duration::from_millis(500);
/// How far the eye flies in a frame with a key held, and with shift.
const PACE: f32 = 40.0;
const FAST: f32 = 4.0;
/// How far it goes for a step of the wheel, and turns for a point of a drag.
const STEP: f32 = 200.0;
const TURN: f32 = 0.0035;
/// A push that moves no farther than this is a click.
const STILL: f32 = 4.0;
/// How wide the column beside the picture is.
const COLUMN: f32 = 340.0;
/// How wide the first column of an answer is that has two.
const LEFT: f32 = 104.0;
/// How many places and answers are kept in it.
const KEPT: usize = 12;

/// The Root Towns by the game's numbers; the sixth is on Quarantine alone.
const TOWNS: [&str; 6] = ["Mac Anu", "Dun Loireag", "Carmina Gadelica", "Fort Ouph", "Net Slum", "Lia Fail"];

/// What the column shows under what the pointer is on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// Who and what is there.
    Here,
    /// The places taken.
    Places,
    /// Where one can go.
    Go,
    Console,
}

const TABS: [(Tab, &str); 4] =
    [(Tab::Here, "Here"), (Tab::Places, "Places"), (Tab::Go, "Go"), (Tab::Console, "Console")];

/// A line the console was given, and what it said to it.
#[derive(Clone, PartialEq)]
struct Said {
    line: String,
    answer: String,
}

/// The pointer pressed on the picture.
struct Drag {
    from: Point<Pixels>,
    last: Point<Pixels>,
    moved: bool,
}

pub struct Toolset {
    program: PathBuf,
    places: Places,
    volume: Volume,
    world: Result<World, String>,
    shown: Option<Shown>,
    /// Where the picture was last drawn.
    at: Rc<Cell<Bounds<Pixels>>>,
    drag: Option<Drag>,
    /// The keys that are held, of those that fly.
    held: Vec<String>,
    fast: bool,
    solids: bool,
    tab: Tab,
    here: Vec<Here>,
    asked: Option<Instant>,
    /// The places clicked at, the newest first.
    taken: Vec<String>,
    /// What the console said, the newest first, and the lines it has still to
    /// answer, in their order.
    said: Vec<Said>,
    unanswered: VecDeque<String>,
    /// The line being typed, whether the keys go there, and which of `said` it
    /// was taken from.
    line: String,
    typing: bool,
    back: Option<usize>,
    /// How far the column's page is scrolled.
    scroll: ScrollHandle,
    keys: FocusHandle,
    _look: Task<()>,
}

/// `new` before the others of `all`, once, and no more than are kept.
fn first<T: PartialEq>(all: &mut Vec<T>, new: T) {
    all.retain(|old| *old != new);
    all.insert(0, new);
    all.truncate(KEPT);
}

/// Which mod somebody is of, and what they are to a script.
fn kind(what: &Target) -> (Option<&str>, String) {
    match what {
        Target::Person { rule, who } => (Some(rule), format!("person {who}")),
        Target::Spot { rule, who } => (Some(rule), format!("spot {who}")),
        Target::Foe { rule: Some(rule), who: Some(who), .. } => (Some(rule), format!("foe {who}")),
        Target::Foe { boss, row, rule, .. } => {
            (rule.as_deref(), format!("{} {row}", if *boss { "boss" } else { "foe" }))
        }
        Target::Member(n) => (None, format!("member {n}")),
        Target::Npc(n) => (None, format!("look {n}")),
        Target::Object { kind, row, .. } => (None, format!("{kind:?} {row}")),
        Target::Other(kind) => (None, format!("other {kind}")),
        new => (None, format!("{new:?}")),
    }
}

/// What the pointer is on: its name, and what is to be said of it.
fn on(under: &Under) -> [String; 2] {
    let Some(whom) = &under.whom else { return [under.what.clone(), String::new()] };
    let (rule, what) = kind(&whom.what);
    let what = rule.map_or(what.clone(), |rule| format!("{what} of {rule}"));
    match (&whom.name[..], &under.what[..]) {
        ("", "") => [what, String::new()],
        ("", solid) => [solid.into(), what],
        (name, "") => [name.into(), what],
        (name, solid) => [name.into(), format!("{what}, {solid}")],
    }
}

/// Where the game is, of its window's title: the place, and whether it is still
/// on the way there.
fn whereabouts(title: &str) -> String {
    let mut parts = title.split(" - ").skip_while(|p| *p == "The World");
    let place = parts.next().unwrap_or_default();
    let waits = parts.next().is_some_and(|p| p.starts_with("loading") || p.starts_with("fade out"));
    if waits { format!("{place}, on the way") } else { place.into() }
}

/// Everyone by the mod that put them there, the game's own last.
fn by_mod(here: &[Here]) -> Vec<(Option<&str>, Vec<&Here>)> {
    let mut all = std::collections::BTreeMap::<_, Vec<_>>::new();
    for h in here {
        let rule = kind(&h.what).0;
        all.entry((rule.is_none(), rule)).or_default().push(h);
    }
    all.into_iter().map(|((_, rule), of)| (rule, of)).collect()
}

/// The commands `line` may become, or the one whose arguments it has begun.
fn fitting(line: &str) -> Vec<&'static Command> {
    let begun = |c: &&Command| line.strip_prefix(c.name).is_some_and(|rest| rest.starts_with(' '));
    piney_game::commands().filter(|c| c.name.starts_with(line) || begun(c)).collect()
}

/// `c` typed, as far as nothing is left to choose.
fn typed(c: &Command) -> String {
    if c.args.is_empty() { c.name.into() } else { format!("{} ", c.name) }
}

/// `line` with the rest of the command it can only become, or as far as those
/// it can become agree.
fn completed(line: &str) -> Option<String> {
    let all = fitting(line);
    let (one, others) = all.split_first().filter(|(one, _)| line.len() <= one.name.len())?;
    let alike =
        |n: usize, c: &&Command| one.name.bytes().zip(c.name.bytes()).take(n).take_while(|(a, b)| a == b).count();
    let n = others.iter().fold(one.name.len(), alike);
    Some(if others.is_empty() { typed(one) } else { one.name[..n].into() })
}

/// A line of an answer in the two columns it has, if it has them: a run of
/// spaces is between them.
fn columns(line: &str) -> (&str, Option<&str>) {
    match line.split_once("  ") {
        Some((left, right)) if !left.is_empty() && !right.trim().is_empty() => (left, Some(right.trim())),
        _ => (line.trim(), None),
    }
}

/// Which way a key flies: ahead, to the right and up.
fn way(key: &str) -> Option<[f32; 3]> {
    Some(match key {
        "w" | "up" => [1.0, 0.0, 0.0],
        "s" | "down" => [-1.0, 0.0, 0.0],
        "d" | "right" => [0.0, 1.0, 0.0],
        "a" | "left" => [0.0, -1.0, 0.0],
        "e" => [0.0, 0.0, 1.0],
        "q" => [0.0, 0.0, -1.0],
        _ => return None,
    })
}

/// The largest picture 4 wide and 3 high within `b`, in its middle.
fn within(b: Bounds<Pixels>) -> Bounds<Pixels> {
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    let w = w.min(h * 4.0 / 3.0);
    let of = size(px(w), px(w * 0.75));
    Bounds::centered_at(b.center(), of)
}

fn quiet(text: impl Into<SharedString>) -> gpui::Div {
    div().text_size(px(13.)).text_color(theme::muted_light()).child(text.into())
}

/// A line the console was given with its answer under it.
fn answered(said: &Said) -> gpui::Div {
    let lines = said.answer.lines().map(|l| match columns(l) {
        (left, Some(right)) => div()
            .flex()
            .gap_3()
            .child(div().flex_none().w(px(LEFT)).text_size(px(13.)).child(left.to_string()))
            .child(quiet(right.to_string()).flex_1().min_w_0()),
        (all, None) => quiet(all.to_string()),
    });
    let line = div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(said.line.clone());
    div().flex().flex_col().gap_1().px_3().pb_3().border_b_1().border_color(theme::line()).child(line).children(lines)
}

/// Where in `b` a point is, 0 to 1 across and down.
fn place(b: Bounds<Pixels>, p: Point<Pixels>) -> Option<[f32; 2]> {
    let off = p - b.origin;
    let at = [f32::from(off.x) / f32::from(b.size.width), f32::from(off.y) / f32::from(b.size.height)];
    at.iter().all(|v| (0.0..=1.0).contains(v)).then_some(at)
}

impl Toolset {
    pub fn new(program: PathBuf, places: Places, volume: Volume, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let look = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                if this.update_in(cx, |this, window, cx| this.look(window, cx)).is_err() {
                    break;
                }
            }
        });
        let keys = cx.focus_handle();
        window.focus(&keys, cx);
        // A key let go in another window is never told of.
        cx.observe_window_activation(window, |this, _, _| this.let_go()).detach();
        let world = World::start(&program, &places, volume).map_err(|e| e.to_string());
        Toolset {
            program,
            places,
            volume,
            world,
            shown: None,
            at: Rc::default(),
            drag: None,
            held: Vec::new(),
            fast: false,
            solids: false,
            tab: Tab::Here,
            here: Vec::new(),
            asked: None,
            taken: Vec::new(),
            said: Vec::new(),
            unanswered: VecDeque::new(),
            line: String::new(),
            typing: false,
            back: None,
            scroll: ScrollHandle::new(),
            keys,
            _look: look,
        }
    }

    /// The newest frame taken in, the one before it let go.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(world) = &self.world else { return };
        let News { shown, here, answers, end } = world.news();
        if self.tab == Tab::Here && self.asked.is_none_or(|at| at.elapsed() > ASK) {
            self.asked = Some(Instant::now());
            world.ask_here();
        }
        for answer in answers {
            let line = self.unanswered.pop_front().unwrap_or_default();
            first(&mut self.said, Said { line, answer });
        }
        if let Some(here) = here {
            self.here = here;
        }
        if let Some(new) = shown {
            let old = self.shown.replace(new);
            if let Some(old) = old {
                let _ = window.drop_image(old.picture);
            }
            cx.notify();
        }
        if let Some(end) = end {
            self.world = Err(if end.is_empty() { "it has ended".into() } else { end });
            cx.notify();
        }
    }

    /// The world begun anew.
    fn again(&mut self, cx: &mut Context<Self>) {
        (self.solids, self.drag) = (false, None);
        self.held.clear();
        self.unanswered.clear();
        // The one before ends first: they would share the program's folder.
        self.world = Err(String::new());
        self.world = World::start(&self.program, &self.places, self.volume).map_err(|e| e.to_string());
        cx.notify();
    }

    fn say(&mut self, line: &str) {
        if let Ok(world) = &self.world {
            world.say(line);
            self.unanswered.push_back(line.into());
        }
    }

    /// The typed line said, its answer to be seen; `help` has the commands
    /// again.
    fn enter(&mut self) {
        let line = std::mem::take(&mut self.line);
        self.back = None;
        match line.trim() {
            "" => {}
            "help" => self.said.clear(),
            line => self.say(line),
        }
        self.to_the_top();
    }

    /// The line said before the one that is there, or after it.
    fn recall(&mut self, before: bool) {
        self.back = match self.back {
            None => before.then_some(0),
            Some(n) if before => Some(n + 1),
            Some(n) => n.checked_sub(1),
        }
        .map(|n| n.min(self.said.len().saturating_sub(1)));
        self.line = self.back.and_then(|n| self.said.get(n)).map(|s| s.line.clone()).unwrap_or_default();
    }

    fn to_the_top(&self) {
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    /// The keys go to the console's line from here on.
    fn type_in(&mut self) {
        self.typing = true;
        self.let_go();
    }

    fn let_go(&mut self) {
        self.held.clear();
        self.fly();
    }

    /// The eye flown the way the held keys say.
    fn fly(&self) {
        let pace = if self.fast { PACE * FAST } else { PACE };
        let all = self.held.iter().filter_map(|k| way(k));
        let sum = all.fold([0.0; 3], |sum, by| std::array::from_fn(|k| sum[k] + by[k] * pace));
        if let Ok(world) = &self.world {
            world.pace(sum);
        }
    }

    fn key_down(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        if self.typing {
            match key {
                "escape" => self.typing = false,
                "enter" => self.enter(),
                "up" | "down" => self.recall(key == "up"),
                "tab" => {
                    if let Some(line) = completed(&self.line) {
                        self.line = line;
                    }
                }
                _ => {
                    if widgets::type_into(&mut self.line, true, key, e.keystroke.key_char.as_deref()) {
                        self.back = None;
                        self.to_the_top();
                    }
                }
            }
            cx.notify();
        } else if way(key).is_some() && !self.held.iter().any(|k| k == key) {
            self.held.push(key.into());
            self.fly();
        }
    }

    fn shifted(&mut self, e: &ModifiersChangedEvent) {
        self.fast = e.modifiers.shift;
        self.fly();
    }

    fn key_up(&mut self, e: &KeyUpEvent) {
        self.held.retain(|k| *k != e.keystroke.key);
        self.fly();
    }

    fn pressed(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        self.typing = false;
        self.drag = Some(Drag { from: e.position, last: e.position, moved: false });
        cx.notify();
    }

    /// The picture turned as if it were held, or the place under the pointer
    /// asked about.
    fn moved(&mut self, e: &MouseMoveEvent) {
        let Ok(world) = &self.world else { return };
        world.point(place(self.at.get(), e.position));
        let Some(drag) = self.drag.as_mut().filter(|_| e.dragging()) else { return };
        let off = e.position - drag.from;
        drag.moved |= f32::from(off.x).hypot(f32::from(off.y)) > STILL;
        if drag.moved {
            let by = e.position - drag.last;
            drag.last = e.position;
            world.moved([f32::from(by.x) * TURN, f32::from(by.y) * TURN], [0.0; 3]);
        }
    }

    /// A click takes the place under it: on the clipboard, and in the list.
    fn released(&mut self, _: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take().filter(|d| !d.moved) else { return };
        let Some(under) = self.under().filter(|_| place(self.at.get(), drag.from).is_some()) else { return };
        let [x, y, z] = under.at;
        self.take(format!("{{ x = {x}, y = {y}, z = {z} }}"), cx);
    }

    fn take(&mut self, place: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(place.clone()));
        first(&mut self.taken, place);
        cx.notify();
    }

    fn under(&self) -> Option<&Under> {
        self.shown.as_ref()?.told.under.as_ref()
    }

    fn wheel(&mut self, e: &ScrollEvent) {
        let steps = f32::from(e.delta.pixel_delta(px(20.)).y) / 20.0;
        if let Ok(world) = &self.world {
            world.moved([0.0; 2], [steps * STEP, 0.0, 0.0]);
        }
    }

    /// The picture, as large as fits.
    fn picture(&self, cx: &mut Context<Self>) -> AnyElement {
        let base = div().id("picture").flex_1().min_w_0().h_full().bg(theme::column());
        let picture = match (&self.world, &self.shown) {
            (Ok(_), Some(shown)) => shown.picture.clone(),
            (world, _) => {
                let text = match world {
                    Ok(_) => format!("{} begins", self.volume.title()),
                    Err(e) => format!("The world is not running: {e}"),
                };
                let text = div().text_size(px(15.)).text_color(theme::muted_light()).child(text);
                return base.flex().items_center().justify_center().child(text).into_any_element();
            }
        };
        let at = self.at.clone();
        base.cursor_crosshair()
            .child(
                canvas(
                    move |b, _, _| {
                        at.set(within(b));
                        at.get()
                    },
                    move |_, at, window, _| {
                        let _ = window.paint_image(at, at, Corners::default(), picture, 0, false);
                    },
                )
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e, _, cx| this.pressed(e, cx)))
            .on_mouse_move(cx.listener(|this, e, _, _| this.moved(e)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e, _, cx| this.released(e, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| this.drag = None))
            .on_scroll(cx.listener(|this, e, _, _| this.wheel(e)))
            .into_any_element()
    }

    /// What the pointer is on, and under it what the chosen tab has.
    fn column(&self, cx: &mut Context<Self>) -> AnyElement {
        let place = self.shown.as_ref().map(|s| whereabouts(&s.told.place)).unwrap_or_default();
        let [name, what] = self.under().map_or(["Nothing under the pointer".into(), String::new()], on);
        let at = self.under().map(|u| format!("x {}  y {}  z {}", u.at[0], u.at[1], u.at[2])).unwrap_or_default();
        let part = |id: &'static str, label: &'static str, chosen, on: widgets::OnClick| Segment {
            id: id.into(),
            label: label.into(),
            chosen,
            lit: false,
            on: Some(on),
        };
        let solid = |on| Box::new(cx.listener(move |this: &mut Self, _, _, _| this.solid(on)));
        let solids = widgets::segmented(vec![
            part("solids-off", "As it is played", !self.solids, solid(false)),
            part("solids-on", "What is solid", self.solids, solid(true)),
        ]);
        let tabs = TABS.map(|(tab, label)| {
            let open = cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                this.typing = tab == Tab::Console;
                this.let_go();
                this.to_the_top();
                cx.notify();
            });
            part(label, label, self.tab == tab, Box::new(open))
        });
        let line = |text: String| div().h(px(20.)).truncate().child(quiet(text));
        let page = match self.tab {
            Tab::Here => self.here_page(cx),
            Tab::Places => self.places_page(cx),
            Tab::Go => self.go_page(cx),
            Tab::Console => self.console_page(cx),
        };
        let above = div()
            .flex()
            .flex_col()
            .gap_1()
            .px_4()
            .pt_4()
            .child(line(place))
            .child(div().h(px(26.)).truncate().text_size(px(17.)).child(name))
            .child(line(what))
            .child(line(at))
            .child(div().py_2().child(solids))
            .child(widgets::tabs(tabs.into()))
            .children((self.tab == Tab::Console).then(|| self.console_line(cx)));
        div()
            .w(px(COLUMN))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(theme::line())
            .child(above)
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(page),
            )
            .into_any_element()
    }

    /// Everyone and everything there, by the mod that put it; a click looks at
    /// it.
    fn here_page(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        for (rule, all) in by_mod(&self.here) {
            rows.push(widgets::heading(rule.unwrap_or("The game's own")).into_any_element());
            rows.extend(all.into_iter().enumerate().map(|(n, h)| {
                let there = h.at;
                let look = cx.listener(move |this, _, _, _| {
                    if let Ok(world) = &this.world {
                        world.look_at(there);
                    }
                });
                let what = kind(&h.what).1;
                let (name, note) = if h.name.is_empty() { (what, String::new()) } else { (h.name.clone(), what) };
                let id = format!("here-{}-{n}", rule.unwrap_or_default());
                widgets::list_row(id, None, name, note, false, false, Box::new(look)).into_any_element()
            }));
        }
        rows
    }

    fn places_page(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let hint = "Click in the picture: the place under the pointer is put on the clipboard, and kept here.";
        let hint = self.taken.is_empty().then(|| quiet(hint).into_any_element());
        let taken = self.taken.iter().enumerate().map(|(n, place)| {
            let again = place.clone();
            let copy = cx.listener(move |this, _, _, cx| this.take(again.clone(), cx));
            let row =
                widgets::list_row(format!("place-{n}"), None, place.clone(), "copy", false, false, Box::new(copy));
            row.into_any_element()
        });
        hint.into_iter().chain(taken).collect()
    }

    fn go_page(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let towns = TOWNS.into_iter().zip(0..self.volume.root_towns()).map(|(name, n)| {
            let go = cx.listener(move |this, _, _, _| this.say(&format!("town {n}")));
            widgets::list_row(format!("town-{n}"), None, name, "", false, false, Box::new(go)).into_any_element()
        });
        let row = |id: &'static str, name: &'static str, note: &'static str, on: widgets::OnClick| {
            widgets::list_row(id, None, name, note, false, false, on).into_any_element()
        };
        let kite = Box::new(cx.listener(|this, _, _, _| {
            if this.shown.as_ref().is_some_and(|s| s.told.flies) {
                this.say("fly");
            }
        }));
        let reload = Box::new(cx.listener(|this, _, _, _| this.say("mods reload")));
        let again = Box::new(cx.listener(|this, _, _, cx| this.again(cx)));
        let mut rows = vec![widgets::heading("Root Towns").into_any_element()];
        rows.extend(towns);
        rows.extend([
            widgets::heading("The world").into_any_element(),
            row("kite", "Back behind Kite", "", kite),
            row("reload", "Read the scripts again", "", reload),
            row("again", "Start anew", "models too", again),
        ]);
        rows
    }

    /// Where the console's lines are typed, above what is scrolled.
    fn console_line(&self, cx: &mut Context<Self>) -> gpui::Div {
        let on = cx.listener(|this, _, _, cx| {
            this.type_in();
            cx.notify();
        });
        let line = widgets::search_box("line", &self.line, "Type a command", self.typing, Box::new(on));
        div().flex().pt_3().child(line)
    }

    /// What was said last and every command there is, or while a line is typed
    /// those it may become.
    fn console_page(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let commands = fitting(&self.line);
        let alone = commands.len() == 1;
        let mut rows = Vec::new();
        if self.line.is_empty() && !self.said.is_empty() {
            rows.push(widgets::heading("Answers").into_any_element());
            rows.extend(self.said.iter().map(|s| answered(s).into_any_element()));
        }
        rows.push(widgets::heading("Commands").into_any_element());
        if commands.is_empty() {
            rows.push(quiet("None begins like that.").px_3().into_any_element());
        }
        let commands = commands.into_iter().map(|c| self.command(c, alone, cx));
        rows.push(div().flex().flex_col().children(commands).into_any_element());
        rows
    }

    /// A command's row, with all there is to know of it when it is the one
    /// chosen; a click says it, or types it where there is more to say.
    fn command(&self, c: &'static Command, alone: bool, cx: &mut Context<Self>) -> AnyElement {
        let choose = cx.listener(move |this, _, _, cx| {
            this.line = typed(c);
            if c.args.is_empty() {
                this.enter();
            } else {
                this.type_in();
            }
            cx.notify();
        });
        let name = div()
            .flex()
            .gap_2()
            .text_size(px(14.))
            .child(c.name)
            .child(div().text_color(theme::muted_light()).child(c.args));
        div()
            .id(c.name)
            .w_full()
            .flex_none()
            .px_3()
            .py_1p5()
            .rounded_md()
            .cursor_pointer()
            .hover(|d| d.bg(theme::hover()))
            .child(name)
            .child(quiet(c.about))
            .children((alone && !c.more.is_empty()).then(|| quiet(c.more)))
            .on_click(choose)
            .into_any_element()
    }

    fn solid(&mut self, on: bool) {
        if self.solids != on {
            self.solids = on;
            self.say("solids");
        }
    }
}

impl Render for Toolset {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let framed = frame::drawn(window);
        let resizes = framed && cfg!(target_os = "linux");
        let bar = framed.then(|| frame::title_bar(window, |window: &mut Window, _: &mut App| window.remove_window()));
        div()
            .id("toolset")
            .track_focus(&self.keys)
            .on_key_down(cx.listener(|this, e, _, cx| this.key_down(e, cx)))
            .on_key_up(cx.listener(|this, e, _, _| this.key_up(e)))
            .on_modifiers_changed(cx.listener(|this, e, _, _| this.shifted(e)))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .font_family(theme::FONT)
            .text_color(theme::ink_light())
            .bg(theme::page())
            .when(framed && !window.is_maximized(), |d| d.border_1().border_color(theme::line_strong()))
            .when(resizes, |d| {
                d.child(frame::resize_band()).on_mouse_down(MouseButton::Left, |e, window, _| {
                    frame::press(e.position, window);
                })
            })
            .children(bar)
            .child(div().flex().flex_1().min_h_0().child(self.picture(cx)).child(self.column(cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn the_picture_keeps_its_shape() {
        assert_eq!(within(bounds(10., 20., 1000., 600.)), bounds(110., 20., 800., 600.));
        assert_eq!(within(bounds(0., 0., 400., 900.)), bounds(0., 300., 400., 300.));
        let b = bounds(110., 20., 800., 600.);
        assert_eq!(place(b, point(px(510.), px(170.))), Some([0.5, 0.25]));
        assert_eq!(place(b, point(px(100.), px(170.))), None);
    }

    #[test]
    fn a_place_taken_again_is_first_and_once() {
        let mut all = Vec::new();
        (0..20).for_each(|n| first(&mut all, n.to_string()));
        first(&mut all, "15".into());
        assert_eq!((all.len(), &all[..3]), (KEPT, &["15", "19", "18"].map(String::from)[..]));
    }

    #[test]
    fn a_line_becomes_a_command() {
        let names = |line| fitting(line).into_iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names("").len(), piney_game::commands().count());
        assert_eq!(names("item"), ["item", "items"]);
        assert_eq!(names("item 1"), ["item"]);
        assert_eq!(names("mods r"), ["mods reload"]);
        assert!(names("nothing").is_empty());
        assert_eq!(completed("got"), None);
        assert_eq!(completed("ga").as_deref(), Some("gate "));
        assert_eq!(completed("ru").as_deref(), Some("rule"));
        assert_eq!(completed("h").as_deref(), Some("heal"));
        assert_eq!(completed("gate Hidden"), None);
    }

    #[test]
    fn an_answer_has_its_columns() {
        assert_eq!(columns("item 1 23         Sword (5 GP)"), ("item 1 23", Some("Sword (5 GP)")));
        assert_eq!(columns("  as the game says it"), ("as the game says it", None));
        assert_eq!(columns("to LiaFail"), ("to LiaFail", None));
    }

    #[test]
    fn who_is_there_goes_by_mod() {
        let here = |what, name: &str| Here { what, name: name.into(), at: [0; 3] };
        let person = |rule: &str, who: &str| Target::Person { rule: rule.into(), who: who.into() };
        let all = [
            here(Target::Member(0), "Kite"),
            here(person("zoo", "keeper"), "Ann"),
            here(Target::Spot { rule: "bank".into(), who: "sign".into() }, ""),
            here(person("zoo", "guest"), ""),
        ];
        let groups: Vec<_> = by_mod(&all).into_iter().map(|(rule, of)| (rule, of.len())).collect();
        assert_eq!(groups, [(Some("bank"), 1), (Some("zoo"), 2), (None, 1)]);
        let said = |n: usize, what: &str| on(&Under { at: [0; 3], what: what.into(), whom: Some(all[n].clone()) });
        assert_eq!(said(1, ""), ["Ann", "person keeper of zoo"]);
        assert_eq!(said(2, "Floor"), ["Floor", "spot sign of bank"]);
        assert_eq!(said(0, ""), ["Kite", "member 0"]);
        assert_eq!(on(&Under { at: [0; 3], what: "Wall".into(), whom: None }), ["Wall", ""]);
    }

    #[test]
    fn the_place_is_named_without_its_numbers() {
        assert_eq!(whereabouts("The World - Mac Anu - play 7 - Kite at (0, 1, 2) act 2"), "Mac Anu");
        assert_eq!(whereabouts("The World - Net Slum - loading 3"), "Net Slum, on the way");
        assert_eq!(whereabouts("desktop - frame 9 - icon 1"), "desktop");
        assert_eq!(whereabouts(""), "");
    }

    #[test]
    fn keys_of_both_kinds_fly() {
        assert_eq!((way("w"), way("e")), (way("up"), Some([0.0, 0.0, 1.0])));
        assert_eq!(way("space"), None);
    }
}
