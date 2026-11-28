//! The launcher's window: the Library (the four volumes as cards, discs
//! added by the file picker or dropped on the window, the build with its
//! progress and cancel, Play), Settings (the game's own options) and Help
//! (the logs, the bug report). It reads a running build and game on a
//! short timer and draws what it finds.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use gpui::{
    AnyElement, App, ClickEvent, Context, ExternalPaths, FontWeight, IntoElement, PathPromptOptions, SharedString,
    Task, Window, div, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use piney_data::home::Places;
use piney_data::volume::Volume;

use crate::job::{self, BuildJob, Outcome, Playing};
use crate::library::{AutoRebuild, Check, Library, State, Why};
use crate::logs::{self, Kind};
use crate::options::{Options, ROWS};
use crate::report::{self, Facts};
use crate::theme;

/// The newest log's lines a bug report carries, and the Help page shows.
const REPORT_LINES: usize = 40;
const SHOWN_LINES: usize = 14;

/// The pages, as the left column lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Library,
    Settings,
    Help,
}

impl Page {
    const ALL: [Page; 3] = [Page::Library, Page::Settings, Page::Help];

    /// The page `--page` names.
    pub fn named(name: &str) -> Option<Page> {
        match name {
            "library" => Some(Page::Library),
            "settings" => Some(Page::Settings),
            "help" => Some(Page::Help),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Page::Library => "Library",
            Page::Settings => "Settings",
            Page::Help => "Logs and help",
        }
    }
}

/// A line for the player, and how it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    pub tone: Tone,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Note,
    Bad,
}

pub struct Launcher {
    exe: PathBuf,
    places: Places,
    /// Why the data folder cannot be written, when it cannot.
    unwritable: Option<String>,
    library: Library,
    page: Page,
    banner: Option<Banner>,
    job: Option<BuildJob>,
    /// The last build's failure and its log.
    failed: Option<(String, PathBuf)>,
    playing: Option<Playing>,
    options: Options,
    gpu: Option<String>,
    gpu_rx: Option<Receiver<String>>,
    log: Option<File>,
    _ticker: Task<()>,
}

impl Launcher {
    pub fn new(exe: PathBuf, places: Places, unwritable: Option<String>, cx: &mut Context<Self>) -> Launcher {
        let log =
            unwritable.is_none().then(|| logs::fresh(&places.logs(), Kind::Launcher).ok().map(|(_, f)| f)).flatten();
        let library = Library::load(places.clone());
        let options = Options::load(places.settings());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(report::gpu_line());
        });
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        });
        let mut me = Launcher {
            exe,
            places,
            unwritable,
            library,
            page: Page::Library,
            banner: None,
            job: None,
            failed: None,
            playing: None,
            options,
            gpu: None,
            gpu_rx: Some(rx),
            log,
            _ticker: ticker,
        };
        me.note(&format!("piney-apples {}, data folder {}", crate::version(), me.places.root.display()));
        if me.unwritable.is_none() {
            remove_partial_build(&me.places.build());
            me.start_up();
        }
        me
    }

    pub fn show(&mut self, page: Page) {
        self.page = page;
    }

    /// A line in the launcher's log.
    pub fn note(&mut self, line: &str) {
        if let Some(f) = &mut self.log {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }

    /// At start: each card's state into the log, and a build of another
    /// version made again from the remembered discs.
    fn start_up(&mut self) {
        for v in Volume::ALL {
            let line = format!("{}: {:?}", v.name(), self.library.state(v));
            self.note(&line);
        }
        match self.library.auto_rebuild() {
            AutoRebuild::Nothing => self.note("auto rebuild: not needed"),
            AutoRebuild::Start(inputs) => {
                self.note(&format!("auto rebuild: started from {} disc(s)", inputs.len()));
                self.banner = Some(Banner {
                    tone: Tone::Note,
                    text: "piney apples was updated: the game is being made again from your discs.".into(),
                });
                self.start_build(inputs);
            }
            AutoRebuild::Waiting(missing) => {
                let names: Vec<&str> = missing.iter().map(|v| v.name()).collect();
                self.note(&format!("auto rebuild: waiting for {}", names.join(", ")));
                self.banner = Some(Banner {
                    tone: Tone::Bad,
                    text: format!(
                        "piney apples was updated and the game must be made again, but these discs are not where they were: {}. Point at them again.",
                        names.join(", ")
                    ),
                });
            }
        }
    }

    /// The timer: a build's and a game's end noticed, the adapter's line
    /// taken when it comes.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = self.job.is_some();
        if let Some(line) = self.gpu_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.gpu = Some(line);
            self.gpu_rx = None;
        }
        if let Some(outcome) = self.job.as_mut().and_then(BuildJob::finished) {
            let log = self.job.take().map(|j| j.log).unwrap_or_default();
            self.library.reload_build();
            self.note(&format!("build ended: {outcome:?}"));
            self.banner = Some(match &outcome {
                Outcome::Done => Banner { tone: Tone::Good, text: "The game is ready. Press Play.".into() },
                Outcome::Cancelled => {
                    Banner { tone: Tone::Note, text: "Build cancelled; the game is as it was before.".into() }
                }
                Outcome::Failed(e) => Banner { tone: Tone::Bad, text: format!("The build stopped: {e}") },
            });
            self.failed = match outcome {
                Outcome::Failed(e) => Some((e, log)),
                _ => None,
            };
        }
        if let Some(p) = &mut self.playing
            && let Ok(Some(status)) = p.child.try_wait()
        {
            let (v, log) = (p.volume, p.log.clone());
            self.playing = None;
            // The game writes the options as its menus change them.
            self.options = Options::load(self.places.settings());
            self.note(&format!("{} closed: {status}", v.name()));
            if !status.success() {
                self.banner = Some(Banner {
                    tone: Tone::Bad,
                    text: format!(
                        "{} closed with an error. Its log is kept ({}); Logs and help has the bug report.",
                        v.name(),
                        file_name(&log)
                    ),
                });
            }
            changed = true;
        }
        if changed || self.gpu.is_some() && self.gpu_rx.is_none() {
            cx.notify();
        }
    }

    fn start_build(&mut self, inputs: Vec<PathBuf>) {
        if self.job.is_some() || self.playing.is_some() || inputs.is_empty() {
            return;
        }
        match BuildJob::start(&self.places, inputs) {
            Ok(j) => {
                self.note(&format!("build started, log {}", j.log.display()));
                self.failed = None;
                self.job = Some(j);
            }
            Err(e) => self.banner = Some(Banner { tone: Tone::Bad, text: format!("The build could not start: {e}") }),
        }
    }

    /// Images the player gave (folders: their `.iso` files), each checked
    /// and said.
    pub fn add_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut said = Vec::new();
        let mut tone = Tone::Good;
        for path in expand(paths) {
            let added = self.library.add(&path);
            self.note(&format!("{}: {}", path.display(), added.message));
            if added.volume.is_none() {
                tone = Tone::Bad;
            }
            said.push(added.message);
        }
        let to_build =
            Volume::ALL.iter().any(|&v| matches!(self.library.state(v), State::ReadyToBuild | State::NeedsRebuild(_)));
        if to_build && self.job.is_none() {
            said.push("Press Build when your discs are in.".into());
        }
        if !said.is_empty() {
            self.banner = Some(Banner { tone, text: said.join(" ") });
        }
        cx.notify();
    }

    fn pick_discs(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this, cx| this.add_paths(paths, cx));
            }
        })
        .detach();
    }

    fn play(&mut self, v: Volume, cx: &mut Context<Self>) {
        if self.playing.is_some() || self.job.is_some() {
            return;
        }
        match job::play(&self.exe, &self.places, v, &[]) {
            Ok(p) => {
                self.note(&format!("{} started, log {}", v.name(), p.log.display()));
                self.banner = Some(Banner { tone: Tone::Good, text: format!("Playing {}.", v.name()) });
                self.playing = Some(p);
            }
            Err(e) => {
                self.banner = Some(Banner { tone: Tone::Bad, text: format!("{} could not start: {e}", v.name()) })
            }
        }
        cx.notify();
    }

    /// The bug report's facts as they stand.
    fn facts(&self) -> Facts {
        let logs_dir = self.places.logs();
        let newest = [Kind::Game, Kind::Build]
            .into_iter()
            .filter_map(|k| logs::latest(&logs_dir, k))
            .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        let discs = Volume::ALL
            .iter()
            .map(|&v| {
                let given = match self.library.disc(v).map(|d| &d.check) {
                    Some(Check::Found(id)) => id.boot.clone(),
                    Some(Check::Moved) => "moved".into(),
                    Some(Check::Changed(m)) => m.clone(),
                    None => "none".into(),
                };
                format!("{} ({given}): {}", v.name(), state_text(&self.library.state(v)))
            })
            .collect();
        Facts {
            version: crate::version(),
            build: piney_game::version(),
            os: report::os_line(),
            gpu: self.gpu.clone().unwrap_or_else(|| "(still being looked up)".into()),
            discs,
            log_name: newest.as_deref().map(file_name).unwrap_or_default(),
            log_tail: newest.map(|p| logs::last_lines(&p, REPORT_LINES)).unwrap_or_default(),
        }
    }

    fn report_text(&self) -> String {
        let (home, user) = report::who();
        self.facts().text(home.as_deref(), user.as_deref())
    }
}

/// Folders given: their `.iso` files; files as they are.
fn expand(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths
        .into_iter()
        .flat_map(|p| {
            if p.is_dir() {
                let mut isos: Vec<PathBuf> = std::fs::read_dir(&p)
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("iso")))
                    .collect();
                isos.sort();
                isos
            } else {
                vec![p]
            }
        })
        .collect()
}

/// A build cut short by the program closing leaves its chunk file behind.
fn remove_partial_build(build: &Path) {
    for e in std::fs::read_dir(build).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|x| x == "part") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A state, said on its card.
fn state_text(s: &State) -> &'static str {
    match s {
        State::NoDisc => "No disc",
        State::Moved(_) => "Disc moved",
        State::WantsInfection => "Needs Infection's disc too",
        State::ReadyToBuild => "Ready to build",
        State::NeedsRebuild(Why::OtherVersion) => "Needs rebuild (updated)",
        State::NeedsRebuild(Why::OtherDisc) => "Needs rebuild (new disc)",
        State::Ready => "Ready",
    }
}

fn state_tone(s: &State) -> gpui::Rgba {
    match s {
        State::Ready => theme::good(),
        State::ReadyToBuild | State::NeedsRebuild(_) => theme::accent(),
        State::Moved(_) | State::WantsInfection => theme::warn(),
        State::NoDisc => theme::muted(),
    }
}

/// A button: `label` lit on hover, `on` when clicked.
fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base = div()
        .id(id.into())
        .px_4()
        .py_1p5()
        .rounded_md()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into());
    if enabled {
        base.bg(theme::accent())
            .text_color(theme::ink_light())
            .border_1()
            .border_color(theme::rim_lit())
            .cursor_pointer()
            .hover(|s| s.bg(theme::accent_hover()))
            .on_click(on)
    } else {
        base.bg(theme::glass_dim()).text_color(theme::muted()).border_1().border_color(theme::rim())
    }
}

/// A pale glass panel.
fn panel() -> gpui::Div {
    div().bg(theme::glass()).border_1().border_color(theme::rim()).rounded_lg().text_color(theme::ink()).shadow_md()
}

impl Launcher {
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = Page::ALL.into_iter().map(|p| {
            let lit = p == self.page;
            div()
                .id(SharedString::from(format!("page-{p:?}")))
                .px_4()
                .py_2()
                .rounded_md()
                .text_size(px(16.))
                .cursor_pointer()
                .when(lit, |d| {
                    d.bg(theme::accent()).border_1().border_color(theme::rim_lit()).font_weight(FontWeight::SEMIBOLD)
                })
                .when(!lit, |d| d.hover(|s| s.bg(theme::ring())))
                .child(p.title())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.page = p;
                    cx.notify();
                }))
        });
        div()
            .w(px(210.))
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .pt_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .mb_6()
                    .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).child("piney apples"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted_light())
                            .child("a native port of the .hack games"),
                    ),
            )
            .children(entries)
    }

    fn title_bar(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pt_6()
            .pb_3()
            .child(div().text_size(px(30.)).font_weight(FontWeight::SEMIBOLD).child(self.page.title()))
            .child(div().h(px(2.)).w(px(320.)).bg(linear_gradient(
                90.,
                linear_color_stop(theme::rim_lit(), 0.),
                linear_color_stop(theme::ring(), 1.),
            )))
    }

    fn banner_view(&self) -> Option<AnyElement> {
        let b = self.banner.as_ref()?;
        let mark = match b.tone {
            Tone::Good => theme::good(),
            Tone::Note => theme::accent(),
            Tone::Bad => theme::bad(),
        };
        Some(
            panel()
                .flex()
                .items_center()
                .gap_3()
                .px_4()
                .py_2()
                .child(div().w(px(6.)).h(px(22.)).rounded_sm().bg(mark))
                .child(div().text_size(px(15.)).child(b.text.clone()))
                .into_any_element(),
        )
    }

    fn library_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some() || self.playing.is_some();
        let intro = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .text_size(px(15.))
                    .text_color(theme::muted_light())
                    .child("Drop your North American .hack disc images (.iso) on this window, or add them here."),
            )
            .child(button(
                "add-discs",
                "Add discs",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.pick_discs(cx)),
            ));
        let strip = self.job.as_ref().map(|j| {
            let s = j.snapshot();
            panel()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .px_4()
                .py_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Building the game from your discs"))
                        .child(div().text_size(px(12.)).text_color(theme::muted()).truncate().child(s.line)),
                )
                .child(button(
                    "cancel",
                    "Cancel",
                    true,
                    cx.listener(|this, _: &ClickEvent, _, _| {
                        if let Some(j) = &this.job {
                            j.cancel();
                        }
                    }),
                ))
        });
        let failed = self.failed.as_ref().map(|(_, log)| {
            let dir = self.places.logs();
            panel()
                .flex()
                .items_center()
                .justify_between()
                .px_4()
                .py_2()
                .child(div().text_size(px(14.)).child(format!("The build's log is kept: {}", file_name(log))))
                .child(button("open-logs-failed", "Open logs folder", true, move |_, _, cx| open_folder(&dir, cx)))
        });
        let progress = self.job.as_ref().map(|j| j.snapshot().discs);
        let cards: Vec<AnyElement> =
            Volume::ALL.into_iter().map(|v| self.card(v, progress.map(|p| p[v as usize]), busy, cx)).collect();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(intro)
            .children(self.banner_view())
            .children(strip)
            .children(failed)
            .child(div().flex().flex_wrap().gap_4().children(cards))
    }

    fn card(&self, v: Volume, progress: Option<job::DiscProgress>, busy: bool, cx: &mut Context<Self>) -> AnyElement {
        let state = self.library.state(v);
        let disc = self.library.disc(v);
        let found = matches!(disc.map(|d| &d.check), Some(Check::Found(_)));
        let building = progress.is_some() && (found || self.library.is_built(v));
        let label = if building { "Building" } else { state_text(&state) };
        let tone = if building { theme::accent() } else { state_tone(&state) };
        let detail = match disc.map(|d| (&d.check, &d.path)) {
            Some((Check::Found(id), path)) => format!("{} - {}", id.boot, file_name(path)),
            Some((Check::Moved, path)) => format!("Not found: {}", path.display()),
            Some((Check::Changed(m), _)) => m.clone(),
            None if self.library.is_built(v) => "In the game; no disc image remembered".into(),
            None => v.executable().to_string(),
        };
        let playing = self.playing.as_ref().is_some_and(|p| p.volume == v);
        let action: AnyElement = if playing {
            div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child("Playing").into_any_element()
        } else {
            match &state {
                State::Ready => button(
                    SharedString::from(format!("play-{}", v.number())),
                    "Play",
                    !busy,
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.play(v, cx)),
                )
                .into_any_element(),
                State::ReadyToBuild | State::NeedsRebuild(_) => button(
                    SharedString::from(format!("build-{}", v.number())),
                    "Build",
                    !busy,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        let inputs = this.library.build_inputs();
                        this.start_build(inputs);
                        cx.notify();
                    }),
                )
                .into_any_element(),
                State::Moved(_) | State::NoDisc | State::WantsInfection => button(
                    SharedString::from(format!("locate-{}", v.number())),
                    if matches!(state, State::Moved(_)) { "Point at the disc" } else { "Add disc" },
                    !busy,
                    cx.listener(|this, _: &ClickEvent, _, cx| this.pick_discs(cx)),
                )
                .into_any_element(),
            }
        };
        let bar = progress.filter(|_| building).map(|p| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .h(px(8.))
                        .w_full()
                        .rounded_sm()
                        .bg(theme::glass_dim())
                        .child(div().h_full().rounded_sm().w(relative(p.fraction())).bg(theme::accent())),
                )
                .child(div().text_size(px(12.)).text_color(theme::muted()).child(p.text()))
        });
        panel()
            .flex_1()
            .min_w(px(190.))
            .h(px(250.))
            .p_4()
            .flex()
            .flex_col()
            .justify_between()
            .when(state == State::Ready, |d| d.border_color(theme::rim_lit()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(theme::muted())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("VOL. {}", v.number())),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .rounded_sm()
                                    .bg(tone)
                                    .text_color(theme::ink_light())
                                    .text_size(px(11.))
                                    .child(label),
                            ),
                    )
                    .child(div().text_size(px(28.)).font_weight(FontWeight::SEMIBOLD).child(v.name()))
                    .child(div().text_size(px(12.)).text_color(theme::muted()).child(detail)),
            )
            .children(bar)
            .child(div().flex().child(action))
            .into_any_element()
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = self.playing.is_some();
        let row = |id: String, label: &'static str, value: String, down: AnyElement, up: AnyElement| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .py_1()
                .border_b_1()
                .border_color(theme::glass_dim())
                .id(SharedString::from(id))
                .child(div().text_size(px(15.)).child(label))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(down)
                        .child(div().w(px(130.)).flex().justify_center().text_size(px(15.)).child(value))
                        .child(up),
                )
        };
        let rows = ROWS.iter().enumerate().map(|(i, r)| {
            let v = self.options.values.get(r.key).unwrap_or(0);
            let step = |up: bool| {
                button(
                    SharedString::from(format!("opt-{i}-{up}")),
                    if up { ">" } else { "<" },
                    !locked,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.options.step(&ROWS[i], up);
                        cx.notify();
                    }),
                )
                .into_any_element()
            };
            row(format!("row-{i}"), r.label, r.show(v), step(false), step(true))
        });
        let speed = |up: bool| {
            button(
                SharedString::from(format!("speed-{up}")),
                if up { ">" } else { "<" },
                !locked,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.options.step_disc_speed(up);
                    cx.notify();
                }),
            )
            .into_any_element()
        };
        let disc = row(
            "row-disc".into(),
            "Loading time between areas",
            self.options.disc_speed_text(),
            speed(false),
            speed(true),
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_size(px(14.)).text_color(theme::muted_light()).child(if locked {
                "Close the game to change these; it keeps its own copy while it runs.".to_string()
            } else {
                format!(
                    "The game's options, kept for all four parts in {}. The in-game Option menu changes the same file.",
                    file_name(&self.options.path)
                )
            }))
            .child(panel().flex().flex_col().px_4().py_2().children(rows).child(disc))
    }

    fn help_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let logs_dir = self.places.logs();
        let data_dir = self.places.root.clone();
        let facts = self.facts();
        let tail = facts.log_tail[facts.log_tail.len().saturating_sub(SHOWN_LINES)..].to_vec();
        let copy = cx.listener(|this, _: &ClickEvent, _, cx| {
            let text = this.report_text();
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            this.banner = Some(Banner { tone: Tone::Good, text: "The bug report is on the clipboard.".into() });
            cx.notify();
        });
        let github = cx.listener(|this, _: &ClickEvent, _, cx| {
            let url = report::issue_url("", &this.report_text());
            cx.open_url(&url);
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .children(self.banner_view())
            .child(
                panel()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(div().text_size(px(15.)).child(
                        "A bug report holds the version, your system and graphics card, your discs' ids and the last lines of the newest log, with your home folder and user name taken out. Nothing is sent by the program: you read it, then post it yourself.",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .child(button("copy-report", "Copy bug report", true, copy))
                            .child(button("github", "Report on GitHub", true, github))
                            .child(button("open-logs", "Open logs folder", true, move |_, _, cx| {
                                open_folder(&logs_dir, cx)
                            }))
                            .child(button("open-data", "Open data folder", true, move |_, _, cx| {
                                open_folder(&data_dir, cx)
                            })),
                    ),
            )
            .child(
                panel()
                    .flex()
                    .flex_col()
                    .p_4()
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if facts.log_name.is_empty() {
                        "No log yet".to_string()
                    } else {
                        format!("The end of {}", facts.log_name)
                    }))
                    .children(tail.into_iter().map(|l| {
                        div().text_size(px(12.)).text_color(theme::muted()).whitespace_nowrap().truncate().child(l)
                    })),
            )
    }

    fn unwritable_page(&self, why: &str) -> impl IntoElement {
        let dir = self.places.root.parent().map(Path::to_path_buf).unwrap_or_default();
        panel().p_6().flex().flex_col().gap_3().w(px(640.)).child(
            div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("piney apples cannot write beside itself"),
        ).child(div().text_size(px(15.)).child(format!(
            "It keeps the game it builds, your saves, settings and logs in a folder next to the program, and {} cannot be written to ({why}).",
            dir.display()
        ))).child(div().text_size(px(15.)).child(
            "Move the program to a folder you can write to, such as one in your home or Documents folder, and start it again.",
        ))
    }

    fn back_bar(&self) -> impl IntoElement {
        let status = match (&self.playing, &self.job) {
            (Some(p), _) => format!("Playing {}", p.volume.name()),
            (None, Some(_)) => "Building".to_string(),
            _ => "Ready".to_string(),
        };
        div()
            .w_full()
            .h(px(30.))
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .bg(theme::bar())
            .text_size(px(12.))
            .text_color(theme::muted_light())
            .child(status)
            .child(format!("piney apples {} - {}", crate::version(), self.places.root.display()))
    }
}

/// The folder shown in the system's file manager (made first if need be).
fn open_folder(dir: &Path, cx: &mut App) {
    let _ = std::fs::create_dir_all(dir);
    cx.open_with_system(dir);
}

impl Render for Launcher {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match (&self.unwritable, self.page) {
            (Some(why), _) => self.unwritable_page(why).into_any_element(),
            (None, Page::Library) => self.library_page(cx).into_any_element(),
            (None, Page::Settings) => self.settings_page(cx).into_any_element(),
            (None, Page::Help) => self.help_page(cx).into_any_element(),
        };
        // The desktop's tunnel: faint rings behind everything.
        let rings = [900.0f32, 700.0, 520.0, 360.0].into_iter().map(|d| {
            div()
                .absolute()
                .top(px(330. - d / 2.))
                .left(px(760. - d / 2.))
                .size(px(d))
                .rounded_full()
                .border_2()
                .border_color(theme::ring())
        });
        div()
            .id("root")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .font_family(theme::FONT)
            .text_color(theme::ink_light())
            .bg(linear_gradient(
                170.,
                linear_color_stop(theme::field_top(), 0.),
                linear_color_stop(theme::field_bottom(), 1.),
            ))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if this.unwritable.is_none() {
                    this.add_paths(paths.paths().to_vec(), cx);
                }
            }))
            .drag_over::<ExternalPaths>(|s, _, _, _| s.border_2().border_color(theme::rim_lit()))
            .children(rings)
            .child(
                div().flex().flex_grow().min_h_0().child(self.sidebar(cx)).child(
                    div()
                        .id("page")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .px_6()
                        .pb_6()
                        .overflow_y_scroll()
                        .child(self.title_bar())
                        .child(content),
                ),
            )
            .child(self.back_bar())
    }
}
