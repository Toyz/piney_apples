//! Associate overhead sprite groups with the actor that requested them.
//! No added fields in collected menu packets or the save schema.
use crate::spr::Obj;
use piney_render::Prim;
use std::cell::RefCell;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Cursor,
    Attack,
    Health,
    Broken,
    Protect(u8),
}
impl Kind {
    fn obj(self) -> Obj {
        match self {
            Self::Cursor | Self::Attack => Obj::TargetCursol,
            Self::Health => Obj::EneLife,
            _ => Obj::MenuProtect,
        }
    }
}
pub struct Group {
    pub id: u32,
    pub kind: Kind,
    pub pieces: Vec<Prim>,
}
#[derive(Default)]
struct Sample {
    ranges: Vec<(Kind, u32, usize, usize)>,
    groups: Vec<Group>,
}
thread_local! {static SAMPLE:RefCell<Option<Sample>>=const {RefCell::new(None)};}
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Group>) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            SAMPLE.set(None);
        }
    }
    let _reset = Reset;
    SAMPLE.set(Some(Sample::default()));
    let v = f();
    (v, SAMPLE.take().unwrap_or_default().groups)
}
pub(crate) fn track(kind: Kind, id: u32, start: usize, end: usize) {
    if id != 0 && end > start {
        SAMPLE.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.ranges.push((kind, id, start, end));
            }
        });
    }
}
pub(crate) fn packets(obj: Obj, count: usize, p: &[Prim]) {
    if count != p.len() {
        return;
    } // partial cull or shadow pass
    SAMPLE.with_borrow_mut(|s| {
        if let Some(s) = s {
            for &(kind, id, start, end) in &s.ranges {
                if kind.obj() != obj || (matches!(kind, Kind::Cursor | Kind::Attack) && end - start != 5) {
                    continue;
                }
                if let Some(pieces) = p.get(start..end) {
                    s.groups.push(Group { id, kind, pieces: pieces.to_vec() });
                }
            }
        }
    });
}
