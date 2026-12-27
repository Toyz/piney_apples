//! The desktop's content: wallpapers, background music, movies, news
//! headlines, and the mails and their replies (`docs/engine/text.md`), from
//! the volume's generated tables (`piney_data::tables::desktop`,
//! `piney_data::tables::mail`), their text as the Shift-JIS the desktop
//! draws.

use piney_data::keyed::{Disc, Keyed, Source};
use piney_data::tables::sjis::encode;
use piney_data::tables::{desktop, mail as mails};
use piney_data::volume::Volume;

use crate::draw::kanji::written::own_words;
use crate::draw::kanji::{Names, str_len};

/// One of the overlay's tables as it loads it: disc data, never changed
/// after, so a state writes its key (the volume; for the mails, Parody
/// Mode too) and a load builds it again.
#[derive(Clone, Debug, PartialEq)]
pub struct Rows<T>(pub Vec<T>);

impl<T> std::ops::Deref for Rows<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

macro_rules! rows_of_volume {
    ($($t:ty => $of:ident),*) => {$(
        impl Disc for Rows<$t> {
            type Key = Volume;

            fn build(v: &Volume, _: &Source<'_>) -> piney_data::Result<Self> {
                Ok(Rows($of(*v)))
            }
        }
    )*};
}
rows_of_volume!(WallData => walls, WaveData => waves, StrData => streams, HtmlData => news);

/// The volume's table `of` makes, keyed.
pub fn rows<T>(v: Volume, of: fn(Volume) -> Vec<T>) -> Keyed<Rows<T>>
where
    Rows<T>: Disc<Key = Volume>,
{
    Keyed::with(v, Rows(of(v)))
}

/// The mailer's table as the overlay loads it: the volume's mails (Parody
/// Mode's or not). The rules' mails are the port's slots' ([`port_mail`]).
pub fn mail_table(v: Volume, parody: bool) -> Vec<Mail> {
    (0..mail_count(v)).map(|i| mail(v, i, parody)).collect()
}

/// A slot past the table that no rule's mail holds: nothing to show.
pub static NO_MAIL: Mail = Mail {
    no: -1,
    re_flg: 0,
    mail_flg: 0,
    title: Vec::new(),
    from: Vec::new(),
    from_no: 0,
    own_photo: None,
    lines: Vec::new(),
    one_res: None,
    two_res: None,
};

/// The characters across a mail of Japan's, all of one width.
const JAPANS_LINE: i32 = 20;

/// A rule's lines in the letters of volume `v`. They are laid out for
/// America's narrow ones: on a Japanese disc those too long are broken at a
/// space.
fn rule_lines(v: Volume, lines: &[String]) -> Vec<Vec<u8>> {
    let most = v.region().pick(i32::MAX, JAPANS_LINE);
    let shown = |s: &str| str_len(v, &own_words(v, s), &Names::default());
    let mut out = Vec::new();
    for line in lines {
        let mut now = String::new();
        for (k, word) in line.split(' ').enumerate() {
            if k > 0 && shown(&format!("{now} {word}")) > most {
                out.push(own_words(v, &std::mem::take(&mut now)));
            } else if k > 0 {
                now.push(' ');
            }
            now.push_str(word);
        }
        out.push(own_words(v, &now));
    }
    out
}

/// Not the game's: a rule's mail in slot `n` as volume `v`'s table holds a
/// mail (docs/port/rules.md); with replies it waits for an answer.
pub fn port_mail(v: Volume, n: u16, m: &piney_rules::MailText) -> Mail {
    let reply = |r: &piney_rules::Reply| ReMail {
        mail_flg: 0,
        title: own_words(v, &r.title),
        from: own_words(v, &r.from),
        lines: rule_lines(v, &r.lines),
    };
    Mail {
        no: i32::from(n),
        re_flg: i32::from(!m.replies.is_empty()),
        mail_flg: 0,
        title: own_words(v, &m.title),
        from: own_words(v, &m.from),
        from_no: m.photo,
        own_photo: m.picture.clone(),
        lines: rule_lines(v, &m.lines),
        one_res: m.replies.first().map(reply),
        two_res: m.replies.get(1).map(reply),
    }
}

impl Disc for Rows<Mail> {
    type Key = (Volume, bool);

    fn build(&(v, parody): &(Volume, bool), _: &Source<'_>) -> piney_data::Result<Self> {
        Ok(Rows(mail_table(v, parody)))
    }
}

fn text(s: Option<&str>) -> Vec<u8> {
    s.map(encode).unwrap_or_default()
}

/// A two-line comment's lines (the second empty when there is one line).
fn two(c: Option<&[&str]>) -> (Vec<u8>, Vec<u8>) {
    let line = |k: usize| c.and_then(|l| l.get(k)).map_or(Vec::new(), |t| encode(t));
    (line(0), line(1))
}

/// `WallData` (0x18 bytes).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WallData {
    pub title: Vec<u8>,
    /// +0x04 `No`.
    pub no: i32,
    /// +0x0c: the CCS file (`DATA.BIN` stem), e.g. `xddwal00`.
    pub name: String,
    /// +0x10: its animation, e.g. `ANM_xddwal00_a`.
    pub anm_name: String,
    /// +0x14: the artist, and after its NUL the caption
    /// (`ccKanjiStrSeparate(comment, 1)`).
    pub comment: Vec<u8>,
    pub comment2: Vec<u8>,
}

/// The volume's wallpapers (`WallTbl`, up to its terminator).
pub fn walls(v: Volume) -> Vec<WallData> {
    desktop::of(v)
        .walls
        .iter()
        .map(|w| {
            let (comment, comment2) = two(w.comment);
            WallData {
                title: text(w.title),
                no: w.no,
                name: w.name.unwrap_or_default().to_string(),
                anm_name: w.anm_name.unwrap_or_default().to_string(),
                comment,
                comment2,
            }
        })
        .collect()
}

/// `WallTbl[i]` (the last one past the end).
pub fn wall(v: Volume, i: usize) -> WallData {
    let mut all = walls(v);
    let i = i.min(all.len() - 1);
    all.swap_remove(i)
}

/// `WaveData` (0x18 bytes): one piece of background music.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WaveData {
    pub title: Vec<u8>,
    pub category: i32,
    pub field_type: i32,
    pub bg_num: i32,
    /// Two lines, NUL-separated, as `WallData`'s.
    pub comment: Vec<u8>,
    pub comment2: Vec<u8>,
    pub no: i32,
}

/// The volume's jukebox (`Wave`, up to its terminator).
pub fn waves(v: Volume) -> Vec<WaveData> {
    desktop::of(v)
        .waves
        .iter()
        .map(|w| {
            let (comment, comment2) = two(w.comment);
            WaveData {
                title: text(w.title),
                category: w.category,
                field_type: w.field_type,
                bg_num: w.bg_num,
                comment,
                comment2,
                no: w.no,
            }
        })
        .collect()
}

/// `StrData` (0xc bytes): one movie.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StrData {
    pub name: Vec<u8>,
    /// Two lines, NUL-separated.
    pub comment: Vec<u8>,
    pub comment2: Vec<u8>,
    /// The stream `SimplePlayStream` plays.
    pub str_num: i32,
}

/// The volume's movies (`Stream`, up to its terminator).
pub fn streams(v: Volume) -> Vec<StrData> {
    desktop::of(v)
        .streams
        .iter()
        .map(|m| {
            let (comment, comment2) = two(m.comment);
            StrData { name: text(m.name), comment, comment2, str_num: m.str_num }
        })
        .collect()
}

/// A movie's volume: 1 + the number of `AddStrList`'s bounds it is at or
/// above.
pub fn stream_volume(v: Volume, i: usize) -> i32 {
    1 + desktop::of(v).stream_volumes.iter().take_while(|&&b| i as i32 >= b).count() as i32
}

/// `HtmlData` (0x1c bytes): one news headline and its page.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HtmlData {
    pub no: i32,
    pub flg: i32,
    pub title: Vec<u8>,
    /// The CCS file holding the page image, e.g. `xddn_010`.
    pub ccs_name: String,
    /// The page's texture in it.
    pub chunk: String,
    /// Page height in pixels (`hight`).
    pub height: i32,
}

/// The volume's news (`HtmlTbl`, up to its terminator).
pub fn news(v: Volume) -> Vec<HtmlData> {
    desktop::of(v)
        .news
        .iter()
        .map(|h| HtmlData {
            no: h.no,
            flg: h.flg,
            title: text(h.title),
            ccs_name: h.ccs_name.unwrap_or_default().to_string(),
            chunk: h.chunk.unwrap_or_default().to_string(),
            height: h.hight,
        })
        .collect()
}

/// `ccReMailData` (0x14 bytes).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReMail {
    pub mail_flg: i32,
    pub title: Vec<u8>,
    pub from: Vec<u8>,
    /// The body's lines, NUL-separated in the table.
    pub lines: Vec<Vec<u8>>,
}

/// `ccMailData` (0x48 bytes).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mail {
    pub no: i32,
    pub re_flg: i32,
    pub mail_flg: i32,
    pub title: Vec<u8>,
    pub from: Vec<u8>,
    pub from_no: i32,
    /// Not the game's: a mod's picture in the photo's place.
    pub own_photo: Option<String>,
    pub lines: Vec<Vec<u8>>,
    /// The two replies `__sinit_mailtbl.cpp` copies in from `ReMail`.
    pub one_res: Option<ReMail>,
    pub two_res: Option<ReMail>,
}

fn remail_of(r: &mails::ReMailData) -> ReMail {
    ReMail {
        mail_flg: r.mail_flg,
        title: text(r.title),
        from: text(r.from),
        lines: r.sentence.iter().map(|l| encode(l)).collect(),
    }
}

/// How many mails the volume's `MailTbl` holds: 326 on Infection, 375 from
/// Mutation on.
pub fn mail_count(v: Volume) -> usize {
    mails::of(v).mails.len()
}

/// `ReMail[k]` or `ReMailp[k]` (the last one past the end).
pub fn remail(v: Volume, k: usize, parody: bool) -> ReMail {
    let t = mails::of(v);
    let rows = if parody { t.remails_parody } else { t.remails };
    remail_of(&rows[k.min(rows.len() - 1)])
}

/// `MailTbl[i]` or `MailTblp[i]`, with the replies its static initialiser
/// links in.
pub fn mail(v: Volume, i: usize, parody: bool) -> Mail {
    let t = mails::of(v);
    let (rows, replies) = if parody { (t.mails_parody, t.replies_parody) } else { (t.mails, t.replies) };
    let i = i.min(rows.len() - 1);
    let m = &rows[i];
    let [one, two] = replies[i];
    Mail {
        no: m.no,
        re_flg: m.re_flg,
        mail_flg: m.mail_flg,
        title: text(m.title),
        from: text(m.from),
        from_no: m.from_no,
        own_photo: None,
        lines: m.sentence.iter().map(|l| encode(l)).collect(),
        one_res: one.map(|k| remail(v, k as usize, parody)),
        two_res: two.map(|k| remail(v, k as usize, parody)),
    }
}

#[cfg(test)]
mod tests {
    use piney_data::store::has_tables;
    use piney_data::volume::Region;
    use piney_rules::MailText;
    use piney_rules::bundled::{old_worlds, unlisted_areas};

    use super::*;
    use crate::draw::kanji::written::{Letters, written};

    /// The port's own mails fit a Japanese disc's lines, in letters its font
    /// has.
    #[test]
    fn the_ports_mails_suit_the_disc() {
        let discs = [Volume::InfJp, Volume::QuaJp];
        if !discs.into_iter().all(has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        for v in discs {
            for m in [old_worlds::mail(Region::Japan), unlisted_areas::mail(Region::Japan)] {
                for t in m.lines.iter().chain([&m.title, &m.from]) {
                    assert_eq!(written(t, "", v, Letters::Lines).1, [], "{v}: {t}");
                }
                assert_eq!(port_mail(v, 500, &m).lines.len(), m.lines.len(), "{v}: {}", m.title);
            }
        }
    }

    /// A mail in English on a Japanese disc is in full width, its long lines
    /// broken at a space; on America's it is as it was written.
    #[test]
    fn a_mail_in_english_is_broken_for_japans_letters() {
        if ![Volume::Inf, Volume::InfJp].into_iter().all(has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let line = "held together by #YBIOS dumps#W,";
        let m = MailText { title: "Old".into(), from: "Helba".into(), lines: vec![line.into()], ..MailText::default() };
        assert_eq!(port_mail(Volume::Inf, 500, &m).lines, [encode(line)]);
        let wide = ["held together by", "#YBIOS dumps#W,"].map(|l| own_words(Volume::InfJp, l));
        assert_eq!(port_mail(Volume::InfJp, 500, &m).lines, wide);
    }
}
