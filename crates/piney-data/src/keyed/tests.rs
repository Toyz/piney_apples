use super::*;

/// Disc data for the tests: the square of its key, counted as built.
#[derive(Debug)]
struct Square(u64);

thread_local! {
    static BUILT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Disc for Square {
    type Key = u64;

    fn build(key: &u64, _: &Source<'_>) -> Result<Square> {
        BUILT.with(|b| b.set(b.get() + 1));
        if *key == 13 {
            return Err(Error::NotFound("13".into()));
        }
        Ok(Square(key * key))
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Row(u8);

static ROWS: [Row; 3] = [Row(1), Row(2), Row(3)];

impl Static for Row {
    fn all() -> Vec<&'static Row> {
        ROWS.iter().collect()
    }
}

/// A state as the tests write it: disc data twice over, a shared value of
/// the game's holding disc data, a def and a long array.
#[derive(Serialize, Deserialize)]
struct State {
    a: Keyed<Square>,
    b: Keyed<Square>,
    c: Keyed<Square>,
    shared: Vec<Shared<(u32, Keyed<Square>)>>,
    #[serde(with = "fixed")]
    row: &'static Row,
    #[serde(with = "fixed_opt")]
    none: Option<&'static Row>,
    #[serde(with = "array")]
    long: [u16; 40],
}

fn sq(k: &Keyed<Square>) -> u64 {
    let s: &Square = k;
    s.0
}

fn archive() -> Arc<Archive> {
    Arc::new(Archive::new(Vec::new()).unwrap())
}

fn state(archive: &Archive) -> State {
    let from = Source::new(archive, Volume::Inf);
    let a = Keyed::<Square>::build(7, &from).unwrap();
    let c = Keyed::<Square>::build(7, &from).unwrap();
    let one = Shared::new((5, a.clone()));
    State {
        b: a.clone(),
        a,
        c,
        shared: vec![one.clone(), one, Shared::new((6, Keyed::build(3, &from).unwrap()))],
        row: &ROWS[2],
        none: None,
        long: std::array::from_fn(|i| i as u16 * 3),
    }
}

fn put(s: &State) -> Vec<u8> {
    write(s, Volume::Inf).unwrap()
}

fn get(archive: Arc<Archive>, bytes: &[u8]) -> std::result::Result<State, String> {
    read(bytes, Against { archive, volume: Volume::Inf, disc: None, card: None })
}

/// Read back, each value is the one written, built again from its key, and
/// what was one value is one again while two equal ones stay two.
#[test]
fn a_state_reads_back_shared_as_it_was() {
    let archive = archive();
    let bytes = put(&state(&archive));
    BUILT.with(|b| b.set(0));
    let s = get(archive, &bytes).unwrap();
    assert_eq!(BUILT.with(std::cell::Cell::get), 3, "7 twice and 3, each built once");
    assert_eq!((sq(&s.a), sq(&s.c), *s.a.key()), (49, 49, 7));
    assert!(Keyed::ptr_eq(&s.a, &s.b));
    assert!(!Keyed::ptr_eq(&s.a, &s.c));
    assert!(Shared::ptr_eq(&s.shared[0], &s.shared[1]));
    let (five, first) = &*s.shared[0];
    assert!(*five == 5 && Keyed::ptr_eq(first, &s.a));
    let (six, three) = &*s.shared[2];
    assert_eq!((*six, sq(three)), (6, 9));
    assert!(std::ptr::eq(s.row, &ROWS[2]));
    assert_eq!(s.none, None);
    assert_eq!(s.long[39], 117);
}

/// The key is what is written, not the value it built.
#[test]
fn disc_data_is_written_as_its_key() {
    let archive = archive();
    let from = Source::new(&archive, Volume::Inf);
    let big = Keyed::<Square>::build(0x0123_4567, &from).unwrap();
    let bytes = write(&big, Volume::Inf).unwrap();
    let square = (0x0123_4567u64 * 0x0123_4567).to_le_bytes();
    assert!(!bytes.windows(4).any(|w| w == &square[..4]));
    assert_eq!(bytes.len(), 1 + 4, "the tag and the key's varint");
}

/// A cut short or changed state is an error, never a panic, and a key the
/// build cannot make again says which.
#[test]
fn a_damaged_state_is_an_error() {
    let archive = archive();
    let bytes = put(&state(&archive));
    for n in 0..bytes.len() {
        assert!(get(archive.clone(), &bytes[..n]).is_err(), "cut at {n}");
    }
    for n in 0..bytes.len() {
        let mut b = bytes.clone();
        b[n] ^= 0x5a;
        let _ = get(archive.clone(), &b);
    }
    let mut s = state(&archive);
    s.c = Keyed(Rc::new(Built { key: 13, value: Square(169) }));
    let e = get(archive, &put(&s)).err().unwrap();
    assert!(e.contains("Square 13: not found: 13"), "{e}");
    let row = put_row(&ROWS[1]);
    assert_eq!(get_row(&row), Ok(&ROWS[1]));
    let e = get_row(&[9]).err().unwrap();
    assert!(e.contains("9: no such one"), "{e}");
}

#[derive(Serialize, Deserialize)]
struct OneRow(#[serde(with = "fixed")] &'static Row);

fn put_row(r: &'static Row) -> Vec<u8> {
    write(&OneRow(r), Volume::Inf).unwrap()
}

fn get_row(b: &[u8]) -> std::result::Result<&'static Row, String> {
    read::<OneRow>(b, Against { archive: archive(), volume: Volume::Inf, disc: None, card: None }).map(|r| r.0)
}

/// A pool's states read back with the very values written, nothing built
/// again, sharing kept as a file keeps it (two equal values stay two); a
/// pooled state is refused without its pool; values no state from the
/// first kept on names are let go, and a slot freed is used again.
#[test]
fn a_pool_gives_back_its_values() {
    let archive = archive();
    let s = state(&archive);
    let mut pool = Pool::default();
    let first = pooled_body(&s, Volume::Inf, &mut pool, 0);
    assert_eq!(pool.len(), 3, "7, the other 7 and 3");
    assert!(first.len() < put(&s).len() + 4);
    BUILT.with(|b| b.set(0));
    let against = || Against { archive: archive.clone(), volume: Volume::Inf, disc: None, card: None };
    let back: State = read_pooled(&first, against(), &mut pool).unwrap();
    assert_eq!(BUILT.with(std::cell::Cell::get), 0, "nothing built");
    assert!(Keyed::ptr_eq(&back.a, &s.a) && Keyed::ptr_eq(&back.b, &s.a) && Keyed::ptr_eq(&back.c, &s.c));
    assert!(!Keyed::ptr_eq(&back.a, &back.c));
    assert!(Shared::ptr_eq(&back.shared[0], &back.shared[1]));
    assert!(Keyed::ptr_eq(&back.shared[0].1, &s.a));
    assert!(read::<State>(&first, against()).is_err(), "a pooled state read as a file's");
    // The next state names only a new 4: the three of the first are let go
    // once no state from 1 on is kept, and a 5 after takes a freed slot.
    let from = Source::new(&archive, Volume::Inf);
    let four = Keyed::<Square>::build(4, &from).unwrap();
    let next = pooled_body(&four, Volume::Inf, &mut pool, 1);
    assert_eq!(pool.len(), 4);
    pool.keep_from(1);
    assert_eq!(pool.len(), 1);
    let again: Keyed<Square> = read_pooled(&next, against(), &mut pool).unwrap();
    assert!(Keyed::ptr_eq(&again, &four));
    assert!(read_pooled::<State>(&first, against(), &mut pool).is_err(), "its values let go");
    let five = Keyed::<Square>::build(5, &from).unwrap();
    let _ = pooled_body(&five, Volume::Inf, &mut pool, 2);
    assert_eq!((pool.len(), pool.slots.len()), (2, 4), "a freed slot used again");
}

/// A floor entered five times builds its data five times; the pool keeps
/// one copy, the newest, and every state of the five reads it back. The
/// copies before it go with the game's last hold of them.
#[test]
fn a_key_met_again_is_kept_once() {
    let archive = archive();
    let from = Source::new(&archive, Volume::Inf);
    let mut pool = Pool::default();
    let mut bodies = Vec::new();
    let mut entered = Vec::new();
    for seq in 0..5 {
        let floor = Keyed::<Square>::build(7, &from).unwrap();
        bodies.push(pooled_body(&floor, Volume::Inf, &mut pool, seq));
        entered.push(Rc::downgrade(&floor.0));
    }
    assert_eq!((pool.len(), pool.slots.len()), (1, 1), "one copy, not five");
    assert!(entered[..4].iter().all(|w| w.upgrade().is_none()), "the older copies let go");
    let newest = entered[4].upgrade().unwrap();
    let against = || Against { archive: archive.clone(), volume: Volume::Inf, disc: None, card: None };
    for body in &bodies {
        let back: Keyed<Square> = read_pooled(body, against(), &mut pool).unwrap();
        assert!(Rc::ptr_eq(&back.0, &newest));
    }
    pool.keep_from(5);
    assert!(pool.is_empty() && pool.by_key.is_empty());
}

/// [`write_pooled`]'s body, in a buffer of its own.
fn pooled_body<T: Serialize>(value: &T, volume: Volume, pool: &mut Pool, seq: u64) -> Vec<u8> {
    let mut out = Vec::new();
    write_pooled(value, volume, pool, seq, &mut out).unwrap();
    out
}
