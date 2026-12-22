//! What `Data_Control` (DEMO.PRG, DataControl.cpp) draws with: the texts and
//! the cursor texture, read once from the disc, for the boot's question
//! ([`crate::card`]) and the load screen ([`crate::dataload`]) alike
//! (`InfoMessage`, `YesNoDialogue`, `TimeAlphaCurDraw`). Texts are `ccKanji`
//! `Init(3, 16)` (the demo's own `ccKanji::ccKanji` 0x00403600) in
//! `ccSpriteColorTable[7]`; the messages are `saveSysMsg`, split by
//! `ccKanjiStrSeparate`, the other strings the overlay's `STR_` pointers.

use piney_data::keyed::{self, Disc, OwnKey, Source};
use piney_data::tables::sjis::encode;
use piney_data::tables::title;
use piney_data::volume::Volume;
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::kanji::{FontKey, Fonts};
use piney_render::TexRef;

/// `InfoMessage(pn, FLG)`: at most five lines with FLG, four without.
pub const LINES: usize = 5;
/// `ccKanji::Init(3, 16)`.
pub const KANJI_L: u32 = 3;
pub const KANJI_PACKETS: usize = 16;
/// Both screens' layers are framed `SetFrame(0, 0, 512, 384, 256, 192, 1,
/// ay)`, `ay` 6/7 (0x3f5b6db7).
pub const LAYER_AY: u32 = 0x3f5b_6db7;

/// The fonts, texts and cursor texture the screens draw with: disc data,
/// written as its [`DialogKey`].
#[derive(Clone)]
pub struct DialogAssets {
    key: DialogKey,
    pub fonts: Fonts,
    pub yes: Vec<u8>,
    pub no: Vec<u8>,
    pub highlight: Vec<u8>,
    pub lv: Vec<u8>,
    pub alltime: Vec<u8>,
    pub nodeta: Vec<u8>,
    /// `STR_NOFLG_DETA` "No Data Flag": CONVERT's save that has not
    /// cleared the previous volume.
    pub noflg_deta: Vec<u8>,
    pub memorycard: Vec<u8>,
    pub slot1: Vec<u8>,
    pub slot2: Vec<u8>,
    pub data: Vec<u8>,
    pub clear: Vec<u8>,
    pub parody: Vec<u8>,
    pub vol: Vec<u8>,
    /// By message number: `saveSysMsg[n]`'s first lines, up to the first
    /// empty one (at most [`LINES`]); `None` where the entry is null.
    pub messages: Vec<Option<Vec<Vec<u8>>>>,
    /// `TEX_xgtcur00` in `title1` (the cursors and the button), and its
    /// height.
    pub cursor: TexRef,
    pub cursor_h: i32,
}

/// What [`DialogAssets::read`] read them from.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DialogKey {
    volume: Volume,
    fonts: FontKey,
    title: String,
}

impl Disc for DialogAssets {
    type Key = DialogKey;

    fn build(key: &DialogKey, from: &Source<'_>) -> Result<Self> {
        let fonts = Fonts::build(&key.fonts, from)?;
        DialogAssets::read(key.volume, fonts, &*SceneFile::read(from.archive, &key.title)?)
    }
}

impl OwnKey for DialogAssets {
    fn own_key(&self) -> &DialogKey {
        &self.key
    }
}

impl serde::Serialize for DialogAssets {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        keyed::by_key::serialize(self, s)
    }
}

impl<'de> serde::Deserialize<'de> for DialogAssets {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        keyed::by_key::deserialize(d)
    }
}

impl DialogAssets {
    /// The volume's texts (`piney_data::tables::title`: the `STR_`
    /// pointers in `.sdata` at gp 0x003783ec on, demo.prg's `@1114` "#G"
    /// and `@1612` "Vol.", and `saveSysMsg`).
    pub fn read(volume: Volume, fonts: Fonts, title: &SceneFile) -> Result<Self> {
        // Each message's lines up to the first empty one (InfoMessage stops
        // there), at most LINES.
        let messages = title::of(volume)
            .save_sys_msg
            .iter()
            .map(|m| m.map(|lines| lines.iter().take(LINES).take_while(|l| !l.is_empty()).map(|l| encode(l)).collect()))
            .collect();
        let find = |name: &str| title.ccs.find_object(name).ok_or_else(|| Error::NotFound(name.to_string()));
        let texture = find(crate::names::CURSOR_TEXTURE)?;
        let (textures, _) = piney_data::texture::read(&title.ccs)?;
        let cursor = textures.iter().find(|t| t.object == texture);
        // The palette the texture's chunk names.
        let clut = cursor.map(|t| t.clut).ok_or_else(|| Error::NotFound(crate::names::CURSOR_TEXTURE.into()))?;
        let cursor_h = cursor.map_or(0, |t| t.height(0) as i32);
        let key = DialogKey { volume, fonts: *fonts.own_key(), title: title.stem.clone() };
        Ok(DialogAssets {
            key,
            fonts,
            yes: encode(title::shared().yes),
            no: encode(title::shared().no),
            highlight: encode(title::shared().highlight),
            lv: encode(title::shared().lv),
            alltime: encode(title::shared().alltime),
            nodeta: encode(title::shared().nodeta),
            noflg_deta: encode(title::shared().noflg_deta),
            memorycard: encode(title::shared().memorycard),
            slot1: encode(title::shared().slot1),
            slot2: encode(title::shared().slot2),
            data: encode(title::shared().data),
            clear: encode(title::shared().clear),
            parody: encode(title::shared().parody),
            vol: encode(title::shared().vol),
            messages,
            cursor: TexRef::Ccs { file: title.stem.clone(), texture, clut },
            cursor_h,
        })
    }

    /// `saveSysMsg[pn & 0xfff]`'s lines (`GetMessage` 0x00174300).
    pub fn message(&self, pn: u32) -> Option<&[Vec<u8>]> {
        self.messages.get((pn & 0xfff) as usize)?.as_deref()
    }
}
