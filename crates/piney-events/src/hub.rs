//! The hub and the raise. A session owns one [`Events`]; while it steps a
//! frame with observers attached, [`Events::listen`] puts a collector on
//! the thread, and [`raise`] from anywhere in the game code lands in it
//! (as `tracing`'s events reach the subscriber in scope). With no observer
//! nothing is put on the thread and a raise is one thread-local look. The
//! game never reads what was raised.

use std::cell::RefCell;

use crate::{Event, Frame, View};

/// Whoever listens: the journal, later achievements, presence, splits.
/// It gets each event and the save to look at, nothing to write.
pub trait Observer: Send {
    /// One event of frame `at`, in the order the game raised them.
    fn event(&mut self, at: Frame, event: &Event, view: &View<'_>);

    /// Frame `at`'s events are all told: write out what is held.
    fn flush(&mut self, _at: Frame) {}
}

/// An event as it was raised. No observer is told which foe of its kind it is
/// about: that means nothing outside the frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raised {
    pub event: Event,
    /// The foe's index in the battle's scene.
    pub foe: Option<usize>,
}

thread_local! {
    /// The frame's events while a session listens on this thread.
    static RAISED: RefCell<Option<Vec<Raised>>> = const { RefCell::new(None) };
}

/// The game did something: told to the session listening on this thread,
/// else dropped.
pub fn raise(event: Event) {
    note(Raised { event, foe: None });
}

/// [`raise`] of something a foe has to do with: the one with this index in the
/// battle's scene.
pub fn raise_of(foe: impl Into<Option<usize>>, event: Event) {
    note(Raised { event, foe: foe.into() });
}

fn note(raised: Raised) {
    RAISED.with_borrow_mut(|r| {
        if let Some(r) = r {
            r.push(raised);
        }
    });
}

/// Whether a session listens on this thread (a raise that costs more than
/// the event to make can ask first).
pub fn listening() -> bool {
    RAISED.with_borrow(Option::is_some)
}

/// A frame being listened to ([`Events::listen`]); [`Listening::finish`]
/// takes what was raised. Dropped unfinished (a panic), it lets go of the
/// thread all the same.
#[must_use]
pub struct Listening {
    on: bool,
    /// A collector already on the thread, put back afterwards.
    outer: Option<Vec<Raised>>,
}

impl Listening {
    /// The frame's events, in the order raised.
    pub fn finish(mut self) -> Vec<Raised> {
        self.restore()
    }

    fn restore(&mut self) -> Vec<Raised> {
        if !std::mem::take(&mut self.on) {
            return Vec::new();
        }
        let outer = self.outer.take();
        RAISED.with_borrow_mut(|r| std::mem::replace(r, outer)).unwrap_or_default()
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.restore();
    }
}

/// The observers a session tells, and what its own code raised outside a
/// listened frame (the power-on, before anyone was attached).
#[derive(Default)]
pub struct Events {
    observers: Vec<Box<dyn Observer>>,
    held: Vec<Event>,
}

impl Events {
    pub fn attach(&mut self, o: Box<dyn Observer>) {
        self.observers.push(o);
    }

    /// No one listens.
    pub fn is_empty(&self) -> bool {
        self.observers.is_empty()
    }

    /// An event the owner raises itself, told with the next frame's.
    pub fn raise(&mut self, event: Event) {
        self.held.push(event);
    }

    /// A frame begins: with observers attached, or `also` someone who takes
    /// what [`Listening::finish`] gives, [`raise`] on this thread lands in the
    /// returned frame until it is finished.
    pub fn listen(&self, also: bool) -> Listening {
        if self.observers.is_empty() && !also {
            return Listening { on: false, outer: None };
        }
        let outer = RAISED.with_borrow_mut(|r| r.replace(Vec::new()));
        Listening { on: true, outer }
    }

    /// Frame `at`'s events (those held, then `raised`) told to each
    /// observer, then each flushed. `view` is made only when there is
    /// something to tell.
    pub fn tell<'a>(&mut self, at: Frame, raised: &[Raised], view: impl FnOnce() -> View<'a>) {
        let held = std::mem::take(&mut self.held);
        if self.observers.is_empty() || (held.is_empty() && raised.is_empty()) {
            return;
        }
        let view = view();
        for o in &mut self.observers {
            for e in held.iter().chain(raised.iter().map(|r| &r.event)) {
                o.event(at, e, &view);
            }
            o.flush(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::{Foe, Volume};

    #[derive(Clone, Default)]
    struct Seen(Arc<Mutex<Vec<(Frame, Event)>>>);

    impl Observer for Seen {
        fn event(&mut self, at: Frame, event: &Event, view: &View<'_>) {
            assert_eq!(view.volume(), Volume::Out);
            self.0.lock().unwrap().push((at, event.clone()));
        }
    }

    fn fought(n: u16) -> Event {
        Event::Fought { foe: Foe::Enemy(n) }
    }

    /// Raised in a listened frame, an event reaches the observers with the
    /// frame's number, after what the owner held; outside one, or with no
    /// observer, it is dropped.
    #[test]
    fn raised_in_a_frame_is_told() {
        let seen = Seen::default();
        let mut hub = Events::default();
        raise(fought(1));
        assert!(!listening());
        let f = hub.listen(false);
        raise(fought(2));
        assert!(f.finish().is_empty(), "no observer: nothing collected");
        hub.attach(Box::new(seen.clone()));
        hub.raise(Event::VolumeStarted { volume: Volume::Out });
        let f = hub.listen(false);
        assert!(listening());
        raise(fought(3));
        raise(fought(4));
        let got = f.finish();
        assert!(!listening());
        hub.tell(Frame(9), &got, || View::new(Volume::Out, None));
        raise(fought(5));
        hub.tell(Frame(10), &[], || unreachable!("nothing to tell"));
        let seen = seen.0.lock().unwrap().clone();
        let want = vec![
            (Frame(9), Event::VolumeStarted { volume: Volume::Out }),
            (Frame(9), fought(3)),
            (Frame(9), fought(4)),
        ];
        assert_eq!(seen, want);
    }

    /// What a raise costs with no session listening, and a frame with no
    /// observer (a measurement: `cargo test --release -p piney-events
    /// raise_alone -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn raise_alone_costs() {
        let n = 10_000_000u32;
        let t = std::time::Instant::now();
        for k in 0..n {
            raise(fought(k as u16));
        }
        let per_raise = t.elapsed().as_nanos() as f64 / f64::from(n);
        let mut hub = Events::default();
        let t = std::time::Instant::now();
        for k in 0..n {
            let f = hub.listen(false);
            let got = f.finish();
            hub.tell(Frame(u64::from(k)), &got, || unreachable!());
        }
        let per_frame = t.elapsed().as_nanos() as f64 / f64::from(n);
        eprintln!("a raise alone {per_raise:.2} ns; a frame with no observer {per_frame:.2} ns");
    }

    /// A frame dropped unfinished (a panic in the step) leaves the thread
    /// as it was; a listened frame inside another keeps them apart.
    #[test]
    fn frames_nest_and_unwind() {
        let mut hub = Events::default();
        hub.attach(Box::new(Seen::default()));
        let outer = hub.listen(false);
        raise(fought(1));
        {
            let inner = hub.listen(false);
            raise(fought(2));
            drop(inner);
        }
        raise_of(7, fought(3));
        let got = outer.finish();
        assert_eq!(got, [(1, None), (3, Some(7))].map(|(n, foe)| Raised { event: fought(n), foe }));
        assert!(!listening());
    }
}
