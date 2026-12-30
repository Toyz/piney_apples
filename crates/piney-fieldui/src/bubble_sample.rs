//! Transient links between ChatMsg's layout, text upload and window sprites.
//! No text leaves the UI and no new fields enter a save or a frame.
use piney_render::Prim;
use std::cell::RefCell;

#[derive(Default)]
pub struct Bubble {
    pub slot: u8,
    pub who: u32,
    pub life: i16,
    pub width: i16,
    pub lift: i32,
    pub upload: Option<u32>,
    pub pieces: Vec<Prim>,
}
thread_local! { static ROWS: RefCell<Option<Vec<Bubble>>> = const { RefCell::new(None) }; }

thread_local! { static REASONS: std::cell::Cell<[usize;4]> = const {std::cell::Cell::new([0;4])}; }
pub(crate) fn reason(index: usize) {
    if ROWS.with_borrow(Option::is_some) {
        let mut r = REASONS.get();
        r[index] += 1;
        REASONS.set(r);
    }
}
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Bubble>, [usize; 4]) {
    REASONS.set([0; 4]);
    struct End;
    impl Drop for End {
        fn drop(&mut self) {
            ROWS.set(None);
        }
    }
    let _end = End;
    ROWS.set(Some(Vec::new()));
    let result = f();
    (result, ROWS.take().unwrap_or_default(), REASONS.take())
}
pub(crate) fn layout(slot: u8, who: u32, life: i16, width: i16, lift: i32) {
    ROWS.with_borrow_mut(|v| {
        if let Some(rows) = v {
            rows.push(Bubble { slot, who, life, width, lift, ..Default::default() });
        }
    });
}
pub(crate) fn label(slot: u8, id: u32) {
    ROWS.with_borrow_mut(|v| {
        if let Some(rows) = v
            && let Some(b) = rows.iter_mut().find(|b| b.slot == slot)
        {
            b.upload = Some(id);
        }
    });
}
pub(crate) fn windows(expected: usize, packets: &[Prim]) {
    ROWS.with_borrow_mut(|v| {
        if let Some(rows) = v {
            // Skip the entire batch after any partial cull. A shifted slice
            // could otherwise move part of the next speaker's box.
            if expected == packets.len() && packets.len() == 7 * rows.len() {
                for (b, p) in rows.iter_mut().zip(packets.chunks_exact(7)) {
                    b.pieces = p.to_vec();
                }
            }
        }
    });
}
