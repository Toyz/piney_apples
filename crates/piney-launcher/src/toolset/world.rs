//! The world the toolset's window shows: the same program again in game mode,
//! played by asking ([`piney_game::stage`]). A process of its own, so that a mod
//! that brings the game down leaves the window standing. It ends with the
//! window: its asks stop coming.

use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use gpui::RenderImage;
use piney_data::home::Places;
use piney_data::volume::Volume;
use piney_game::stage::{self, Ask, Here, Move, Told};

use crate::job::{self, GAME_MODE};
use crate::logs::{self, Kind};

/// The vertical blanks of a second.
const BLANKS: f64 = 59.94;

/// A frame of it.
pub struct Shown {
    pub told: Told,
    pub picture: Arc<RenderImage>,
}

/// What the window wants of the frames to come.
#[derive(Default)]
struct Wants {
    /// Once: of the next frame.
    lines: Vec<String>,
    look: Option<[i32; 3]>,
    here: bool,
    by: Option<Move>,
    /// For as long as it holds: how far it flies in a frame, and the place of the
    /// picture that is asked about.
    pace: [f32; 3],
    point: Option<[f32; 2]>,
    ended: bool,
}

impl Wants {
    fn moved(&mut self, turned: [f32; 2], flown: [f32; 3]) {
        let by = self.by.get_or_insert_default();
        by.turned.iter_mut().zip(turned).for_each(|(all, more)| *all += more);
        by.flown.iter_mut().zip(flown).for_each(|(all, more)| *all += more);
    }

    /// What to ask for next; None when nobody looks any more.
    fn take(&mut self) -> Option<Ask> {
        if self.pace != [0.0; 3] {
            self.moved([0.0; 2], self.pace);
        }
        let ask = Ask {
            lines: std::mem::take(&mut self.lines),
            look: self.look.take(),
            here: std::mem::take(&mut self.here),
            eye: self.by.take(),
            point: self.point,
            ..Ask::default()
        };
        (!self.ended).then_some(ask)
    }
}

/// What has come of the asking that nobody has looked at yet.
#[derive(Default)]
pub struct News {
    /// The last frame.
    pub shown: Option<Shown>,
    pub here: Option<Vec<Here>>,
    /// What the console said.
    pub answers: Vec<String>,
    /// Why no more will come; empty when it has just ended.
    pub end: Option<String>,
}

/// The world as it is played.
pub struct World {
    wants: Arc<Mutex<Wants>>,
    came: Arc<Mutex<News>>,
    child: Child,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game's arguments: volume `v` of its region's build, Kite in its first town
/// with a new game's save, no card.
fn args(places: &Places, v: Volume) -> Vec<String> {
    let of = |s: &str| s.to_string();
    let build = places.build(v.region()).display().to_string();
    let mods = places.mods().display().to_string();
    let mut args = vec![of("--game"), build, of("--volume"), v.id().to_string(), of("--no-card"), of("--no-events")];
    args.extend([of("--mode"), of("world"), of("--stage"), of("--render-scale"), of("2")]);
    if places.mods().is_dir() {
        args.extend([of("--mods"), mods]);
    }
    args
}

impl World {
    /// Volume `v` played by `program`, what it has to say into a log.
    pub fn start(program: &Path, places: &Places, v: Volume) -> std::io::Result<World> {
        let (_, log) = logs::fresh(&places.logs(), Kind::Toolset)?;
        let mut command = Command::new(program);
        command.arg(GAME_MODE).args(args(places, v));
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
        job::no_console(&mut command);
        World::of(command)
    }

    fn of(mut command: Command) -> std::io::Result<World> {
        let mut child = command.spawn()?;
        let (Some(asks), Some(answers)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(std::io::Error::other("the game came without its pipes"));
        };
        let (wants, came) = (Arc::new(Mutex::new(Wants::default())), Arc::new(Mutex::new(News::default())));
        let (asked, told) = (wants.clone(), came.clone());
        std::thread::Builder::new().name("world".into()).spawn(move || {
            let end = play(asks, answers, &asked, &told);
            lock(&told).end = Some(end.map_or_else(|e| e.to_string(), |()| String::new()));
        })?;
        Ok(World { wants, came, child })
    }

    /// A line of the console, with the next frame.
    pub fn say(&self, line: impl Into<String>) {
        lock(&self.wants).lines.push(line.into());
    }

    /// Who and what is there, with the next frame.
    pub fn ask_here(&self) {
        lock(&self.wants).here = true;
    }

    /// The eye before a place, looking at it.
    pub fn look_at(&self, there: [i32; 3]) {
        lock(&self.wants).look = Some(there);
    }

    /// The eye turned to the left and up, and flown ahead, to the right and up.
    pub fn moved(&self, turned: [f32; 2], flown: [f32; 3]) {
        lock(&self.wants).moved(turned, flown);
    }

    /// How far it flies in every frame from here on.
    pub fn pace(&self, pace: [f32; 3]) {
        lock(&self.wants).pace = pace;
    }

    /// Which place of the picture is asked about from here on.
    pub fn point(&self, point: Option<[f32; 2]>) {
        lock(&self.wants).point = point;
    }

    /// What has come since the last time.
    pub fn news(&self) -> News {
        let mut came = lock(&self.came);
        let end = came.end.clone();
        std::mem::replace(&mut came, News { end, ..News::default() })
    }
}

impl Drop for World {
    fn drop(&mut self) {
        lock(&self.wants).ended = true;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Frame after frame at the game's own speed. Nothing is held while it waits for
/// one: the window asks for its next while this one is drawn.
fn play(
    mut asks: impl Write,
    answers: impl Read,
    wants: &Mutex<Wants>,
    came: &Mutex<News>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut answers = BufReader::with_capacity(1 << 20, answers);
    let mut due = Instant::now();
    loop {
        let ask = lock(wants).take();
        let Some(ask) = ask else { return Ok(()) };
        writeln!(asks, "{}", serde_json::to_string(&ask)?)?;
        asks.flush()?;
        let (mut told, rgba) = stage::answer(&mut answers)?;
        due += Duration::from_secs_f64(f64::from(told.blanks.max(1)) / BLANKS);
        let picture = picture(told.size, rgba).ok_or("a picture of another size than it says")?;
        {
            let mut came = lock(came);
            came.answers.extend(told.answers.iter().filter(|a| !a.is_empty()).cloned());
            came.here = told.here.take().or_else(|| came.here.take());
            came.shown = Some(Shown { told, picture });
        }
        let now = Instant::now();
        // Late, it goes on from now: nothing is caught up with.
        due = due.max(now);
        std::thread::sleep(due - now);
    }
}

/// Its picture as the window's library has them: blue first, and nothing seen
/// through.
fn picture([w, h]: [u32; 2], mut rgba: Vec<u8>) -> Option<Arc<RenderImage>> {
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    let frame = image::Frame::new(image::RgbaImage::from_raw(w, h, rgba)?);
    Some(Arc::new(RenderImage::new(vec![frame])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_add_up_until_they_are_asked_for() {
        let mut w = Wants { pace: [1.0, 0.0, 0.0], ..Wants::default() };
        w.moved([0.1, 0.0], [0.0; 3]);
        w.moved([0.2, 0.5], [0.0, 2.0, 0.0]);
        w.lines.push("where".into());
        (w.look, w.here) = (Some([1, 2, 3]), true);
        let ask = w.take().unwrap();
        assert_eq!((ask.look, ask.here), (Some([1, 2, 3]), true));
        let by = ask.eye.unwrap();
        assert!((by.turned[0] - 0.3).abs() < 1e-6);
        assert_eq!((by.turned[1], by.flown, ask.lines), (0.5, [1.0, 2.0, 0.0], vec!["where".to_string()]));
        // The pace goes on, the rest was once; standing still the eye is let be.
        assert_eq!(w.take().unwrap().eye.unwrap().flown, [1.0, 0.0, 0.0]);
        w.pace = [0.0; 3];
        assert_eq!(w.take().unwrap(), Ask::default());
        w.ended = true;
        assert!(w.take().is_none());
    }

    /// Answers that come only while the window could ask, and end after the last.
    struct Answers<'a>(&'a [u8], &'a Mutex<Wants>, &'a Mutex<News>);

    impl Read for Answers<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            assert!(self.1.try_lock().is_ok() && self.2.try_lock().is_ok(), "held while a frame is waited for");
            self.0.read(buf)
        }
    }

    #[test]
    fn the_window_can_ask_while_a_frame_is_drawn() {
        let told = Told { answers: vec!["yes".into()], blanks: 1, size: [1, 1], ..Told::default() };
        let words = serde_json::to_vec(&told).unwrap();
        let mut one = [&b"\0pineyA1"[..], &(words.len() as u32).to_le_bytes(), &words].concat();
        one.extend([1, 2, 3, 4]);
        let (wants, came) = (Mutex::new(Wants::default()), Mutex::new(News::default()));
        lock(&wants).lines.push("where".into());
        let mut asked = Vec::new();
        let end = play(&mut asked, Answers(&one.repeat(3), &wants, &came), &wants, &came);
        assert!(end.is_err(), "the answers ended");
        assert_eq!(lock(&came).answers, ["yes"; 3]);
        let asks: Vec<Ask> =
            asked.split(|&b| b == b'\n').filter_map(|line| serde_json::from_slice(line).ok()).collect();
        assert_eq!((asks.len(), &asks[0].lines[..]), (4, &["where".to_string()][..]));
        lock(&wants).ended = true;
        assert!(play(Vec::new(), &[][..], &wants, &came).is_ok());
    }

    #[test]
    fn a_picture_is_blue_first() {
        let p = picture([2, 1], vec![1, 2, 3, 0, 4, 5, 6, 128]).unwrap();
        assert_eq!(p.as_bytes(0), Some(&[3, 2, 1, 255, 6, 5, 4, 255][..]));
        assert!(picture([2, 2], vec![0; 8]).is_none());
    }
}
