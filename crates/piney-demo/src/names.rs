//! The names DEMO.PRG's code gives its animations, objects and files, for
//! Infection (`volumeNum` 1): string literals of the overlay the code stores
//! into `ccOpening_Control`'s name arrays (`m_ico_D` +0x2c .. `m_window`
//! +0xa4) before each `ccAnm::SetAnm`; every animation is in `title1`. Slots
//! are indexed by the menu item: 0 New Game, 1 Load, 2 Option, 3 Parody
//! (shown only while `m_ParoFLG` is set, which Infection never does). `None`
//! is a null pointer in the array.

/// `SetVolCcs` (0x00405e80): the title's scene file for volume 1 (`title1`
/// .. `title4` by volume), also `DemoFileList[0]` (0x0040dc40,
/// `TITLE1.CCS`).
pub const TITLE_FILE: &str = "title1";

/// `SetVolCcs`'s scene file for a volume: `title1` .. `title4` by
/// `volumeNum`.
pub fn title_file(volume: piney_data::volume::Volume) -> &'static str {
    ["title1", "title2", "title3", "title4"][(volume.number() - 1) as usize]
}
/// `DemoFileWINDOWList` (0x0040dc70): the message window's file, loaded
/// with the title for the memory-card dialogs.
pub const WINDOW_FILE: &str = "xwindo10";
/// The overlay (`ccSetupDemo` loads `cdrom0:\DATA\DEMO.PRG`).
pub const PRG_PATH: &str = "DATA/DEMO.PRG";
/// The overlay's name in its header.
pub const PRG_NAME: &str = "demo.prg";

/// `SetStream` (0x00407670): the camera (`m_Camera`).
pub const CAMERA: &str = piney_data::names::ANM_XDTCAM00;
/// `Init` (0x00405f50): `m_Cur`'s texture, a `ccMask(10, 0)` on the title's
/// layer that nothing draws.
pub const CURSOR_TEXTURE: &str = piney_data::names::TEX_XGTCUR00;

/// `m_back[0..4]` as `SetBootMemCard` (0x004076f0) and `SetNeutral`
/// (0x00407950) set them for volume 1: the title logo, the backdrop, the
/// digits and copyright behind, and the screen-out (`A_BACK[0..4]`).
pub const BACK: [&str; 4] = [
    piney_data::names::ANM_XDT_NE01,
    piney_data::names::ANM_XDT_NE00,
    piney_data::names::ANM_XDT_NE09,
    piney_data::names::ANM_XDT_OU00,
];
/// `SetBootMemCard`'s `m_A_BOOT`: the screen-out again, squashed to half
/// height.
pub const BOOT: &str = piney_data::names::ANM_XDT_OU00;
/// `SetBootMemCard`'s scale for `m_A_BOOT` (`SetMatrix_PosRotXYZScale(0,
/// 0, scale)` on its ccAnm), float bits.
pub const BOOT_SCALE: [u32; 4] = [0x3f80_0000, 0x3f00_0000, 0x3f80_0000, 0x3f80_0000];
/// `SetBootMemCard` steps `A_BACK[3]` and `m_A_BOOT` this many times at once.
pub const BOOT_PRESTEP: u32 = 30;

/// `SetNeutral`: `m_menu`, each item at rest.
pub const MENU: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_NE02),
    Some(piney_data::names::ANM_XDT_NE03),
    Some(piney_data::names::ANM_XDT_NE04),
    Some(piney_data::names::ANM_XDT_NE05),
    None,
];
/// `SetNeutral`: `m_menu_Sel`, the item under the cursor.
pub const MENU_SEL: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_CH00),
    Some(piney_data::names::ANM_XDT_CH01),
    Some(piney_data::names::ANM_XDT_CH02),
    Some(piney_data::names::ANM_XDT_CH03),
    None,
];
/// `SetNeutral`: `m_ico`, the item's turning icon.
pub const ICO: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_IC00),
    Some(piney_data::names::ANM_XDT_IC01),
    Some(piney_data::names::ANM_XDT_IC02),
    Some(piney_data::names::ANM_XDT_IC03),
    None,
];
/// `SetNeutral`: `m_ico_D`, the dummies that place the icons at rest.
pub const ICO_D_NEUTRAL: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DN00),
    Some(piney_data::names::ANM_XDT_DN01),
    Some(piney_data::names::ANM_XDT_DN02),
    Some(piney_data::names::ANM_XDT_DN03),
    None,
];
/// The dummy objects `GetSubstAdrsF` finds in the `m_ico_D` animations.
pub const DAM_ICO: [&str; 5] = [
    piney_data::names::OBJ_DAM_ICO_00_,
    piney_data::names::OBJ_DAM_ICO_10_,
    piney_data::names::OBJ_DAM_ICO_20_,
    piney_data::names::OBJ_DAM_ICO_30_,
    piney_data::names::OBJ_DAM_ICO_40_,
];
/// The dummy objects in the `m_menu_D` animations.
pub const DAM_MEN: [&str; 5] = [
    piney_data::names::OBJ_DAM_MEN_00_,
    piney_data::names::OBJ_DAM_MEN_10_,
    piney_data::names::OBJ_DAM_MEN_20_,
    piney_data::names::OBJ_DAM_MEN_30_,
    piney_data::names::OBJ_DAM_MEN_40_,
];

/// `SetNewGame` (0x00408240): `A_APP[0]`'s decide animation.
pub const NEW_GAME_DECIDE: &str = piney_data::names::ANM_XDT_DE00;
/// `SetParodyGame` (0x00409d40): `A_APP[3]`'s.
pub const PARODY_DECIDE: &str = piney_data::names::ANM_XDT_DE03;

/// The dummies and window of a panel (Load or Option) opening or closing:
/// `m_ico_D`, `m_menu_D`, `m_window`, `m_back[0]` and `m_back[3]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Panel {
    #[serde(with = "piney_data::keyed::names_opt")]
    pub ico_d: [Option<&'static str>; 5],
    #[serde(with = "piney_data::keyed::names_opt")]
    pub menu_d: [Option<&'static str>; 5],
    #[serde(with = "piney_data::keyed::name")]
    pub window: piney_data::keyed::Name,
    #[serde(with = "piney_data::keyed::name")]
    pub back0: piney_data::keyed::Name,
    #[serde(with = "piney_data::keyed::name")]
    pub back3: piney_data::keyed::Name,
}

/// The dummies that move the icons and items aside for a panel.
const ICO_D_OPEN: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DO08),
    Some(piney_data::names::ANM_XDT_DO00),
    Some(piney_data::names::ANM_XDT_DO01),
    Some(piney_data::names::ANM_XDT_DO02),
    None,
];
const MENU_D_OPEN: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DO09),
    Some(piney_data::names::ANM_XDT_DO04),
    Some(piney_data::names::ANM_XDT_DO05),
    Some(piney_data::names::ANM_XDT_DO06),
    None,
];
const ICO_D_CLOSE: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DC08),
    Some(piney_data::names::ANM_XDT_DC00),
    Some(piney_data::names::ANM_XDT_DC01),
    Some(piney_data::names::ANM_XDT_DC02),
    None,
];
const MENU_D_CLOSE: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DC09),
    Some(piney_data::names::ANM_XDT_DC04),
    Some(piney_data::names::ANM_XDT_DC05),
    Some(piney_data::names::ANM_XDT_DC06),
    None,
];

/// `SetDataLoad` (0x004082c0) with `m_DatAct` 0: the load window opens.
pub const LOAD_OPEN: Panel = Panel {
    ico_d: ICO_D_OPEN,
    menu_d: MENU_D_OPEN,
    window: piney_data::names::ANM_XDT_OP01,
    back0: piney_data::names::ANM_XDT_OP00,
    back3: piney_data::names::ANM_XDT_OP03,
};
/// `SetDataLoad` with `m_DatAct` 1: it closes.
pub const LOAD_CLOSE: Panel = Panel {
    ico_d: ICO_D_CLOSE,
    menu_d: MENU_D_CLOSE,
    window: piney_data::names::ANM_XDT_CL01,
    back0: piney_data::names::ANM_XDT_CL00,
    back3: piney_data::names::ANM_XDT_CL03,
};
/// `SetOption(0)` (0x00408ba0): the option window opens.
pub const OPTION_OPEN: Panel = Panel {
    ico_d: ICO_D_OPEN,
    menu_d: MENU_D_OPEN,
    window: piney_data::names::ANM_XDT_OP02,
    back0: piney_data::names::ANM_XDT_OP00,
    back3: piney_data::names::ANM_XDT_OP03,
};
/// `SetOption(1)`: it closes.
pub const OPTION_CLOSE: Panel = Panel {
    ico_d: ICO_D_CLOSE,
    menu_d: MENU_D_CLOSE,
    window: piney_data::names::ANM_XDT_CL02,
    back0: piney_data::names::ANM_XDT_CL00,
    back3: piney_data::names::ANM_XDT_CL03,
};
/// `SetDataLoad`'s `m_menu`: the items while the load window is up (Load
/// decided).
pub const MENU_LOAD: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DE05),
    Some(piney_data::names::ANM_XDT_DE01),
    Some(piney_data::names::ANM_XDT_DE12),
    Some(piney_data::names::ANM_XDT_DE06),
    None,
];
/// `SetOption`'s `m_menu` (Option decided).
pub const MENU_OPTION: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DE05),
    Some(piney_data::names::ANM_XDT_DE11),
    Some(piney_data::names::ANM_XDT_DE02),
    Some(piney_data::names::ANM_XDT_DE06),
    None,
];

/// The volumes 2-4 menu (`m_NowVol` 2-4 in the `Set*` functions; the
/// names are in Infection's overlay too): five items, New Game, Load,
/// Option, the previous volume's save (`SetNextData`) and Parody.
pub mod later {
    use super::Panel;

    pub const MENU: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_NE02),
        Some(piney_data::names::ANM_XDT_NE03),
        Some(piney_data::names::ANM_XDT_NE04),
        Some(piney_data::names::ANM_XDT_NE06),
        Some(piney_data::names::ANM_XDT_NE15),
    ];
    pub const MENU_SEL: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_CH00),
        Some(piney_data::names::ANM_XDT_CH01),
        Some(piney_data::names::ANM_XDT_CH02),
        Some(piney_data::names::ANM_XDT_CH04),
        Some(piney_data::names::ANM_XDT_CH13),
    ];
    pub const ICO: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_IC00),
        Some(piney_data::names::ANM_XDT_IC01),
        Some(piney_data::names::ANM_XDT_IC02),
        Some(piney_data::names::ANM_XDT_IC04),
        Some(piney_data::names::ANM_XDT_IC03),
    ];
    pub const ICO_D_NEUTRAL: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DN00),
        Some(piney_data::names::ANM_XDT_DN01),
        Some(piney_data::names::ANM_XDT_DN02),
        Some(piney_data::names::ANM_XDT_DN04),
        Some(piney_data::names::ANM_XDT_DN13),
    ];
    const ICO_D_OPEN: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DO08),
        Some(piney_data::names::ANM_XDT_DO00),
        Some(piney_data::names::ANM_XDT_DO01),
        Some(piney_data::names::ANM_XDT_DO03),
        Some(piney_data::names::ANM_XDT_DO12),
    ];
    const MENU_D_OPEN: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DO09),
        Some(piney_data::names::ANM_XDT_DO04),
        Some(piney_data::names::ANM_XDT_DO05),
        Some(piney_data::names::ANM_XDT_DO07),
        Some(piney_data::names::ANM_XDT_DO16),
    ];
    const ICO_D_CLOSE: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DC08),
        Some(piney_data::names::ANM_XDT_DC00),
        Some(piney_data::names::ANM_XDT_DC01),
        Some(piney_data::names::ANM_XDT_DC03),
        Some(piney_data::names::ANM_XDT_DC12),
    ];
    const MENU_D_CLOSE: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DC09),
        Some(piney_data::names::ANM_XDT_DC04),
        Some(piney_data::names::ANM_XDT_DC05),
        Some(piney_data::names::ANM_XDT_DC07),
        Some(piney_data::names::ANM_XDT_DC16),
    ];
    pub const MENU_LOAD: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DE05),
        Some(piney_data::names::ANM_XDT_DE01),
        Some(piney_data::names::ANM_XDT_DE12),
        Some(piney_data::names::ANM_XDT_DE14),
        Some(piney_data::names::ANM_XDT_DE06),
    ];
    pub const MENU_OPTION: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DE05),
        Some(piney_data::names::ANM_XDT_DE11),
        Some(piney_data::names::ANM_XDT_DE02),
        Some(piney_data::names::ANM_XDT_DE14),
        Some(piney_data::names::ANM_XDT_DE06),
    ];
    pub const MENU_NEXT: [Option<&str>; 5] = [
        Some(piney_data::names::ANM_XDT_DE05),
        Some(piney_data::names::ANM_XDT_DE11),
        Some(piney_data::names::ANM_XDT_DE12),
        Some(piney_data::names::ANM_XDT_DE04),
        Some(piney_data::names::ANM_XDT_DE06),
    ];
    /// `SetParodyGame`: `A_APP[4]`'s decide animation.
    pub const PARODY_DECIDE: &str = piney_data::names::ANM_XDT_DE13;
    /// The dummies' objects: items 3 and 4 swap volume 1's 30 and 40 (the
    /// previous volume's save takes the Parody item's old place).
    pub const DAM_ICO: [&str; 5] = [
        piney_data::names::OBJ_DAM_ICO_00_,
        piney_data::names::OBJ_DAM_ICO_10_,
        piney_data::names::OBJ_DAM_ICO_20_,
        piney_data::names::OBJ_DAM_ICO_40_,
        piney_data::names::OBJ_DAM_ICO_30_,
    ];
    pub const DAM_MEN: [&str; 5] = [
        piney_data::names::OBJ_DAM_MEN_00_,
        piney_data::names::OBJ_DAM_MEN_10_,
        piney_data::names::OBJ_DAM_MEN_20_,
        piney_data::names::OBJ_DAM_MEN_40_,
        piney_data::names::OBJ_DAM_MEN_30_,
    ];

    /// A panel of volume `v`: the dummies above, the window, and the
    /// volume's backdrop (`op10`, `op20`, `op30` opening; `cl10` ...
    /// closing).
    pub fn panel(v: i16, open: bool, window: &'static str) -> Panel {
        let (ico_d, menu_d) = if open { (ICO_D_OPEN, MENU_D_OPEN) } else { (ICO_D_CLOSE, MENU_D_CLOSE) };
        let back0 = match (open, v) {
            (true, 2) => piney_data::names::ANM_XDT_OP10,
            (true, 3) => piney_data::names::ANM_XDT_OP20,
            (true, _) => piney_data::names::ANM_XDT_OP30,
            (false, 2) => piney_data::names::ANM_XDT_CL10,
            (false, 3) => piney_data::names::ANM_XDT_CL20,
            (false, _) => piney_data::names::ANM_XDT_CL30,
        };
        let back3 = if open { piney_data::names::ANM_XDT_OP03 } else { piney_data::names::ANM_XDT_CL03 };
        Panel { ico_d, menu_d, window, back0, back3 }
    }
}

/// `m_back[0..4]` for a volume: its logo and backdrop (`ne01`/`ne00`,
/// `ne11`/`ne10`, `ne21`/`ne20`, `ne31`/`ne30`), the digits and the
/// screen-out.
pub fn back(v: i16) -> [&'static str; 4] {
    match v {
        2 => [
            piney_data::names::ANM_XDT_NE11,
            piney_data::names::ANM_XDT_NE10,
            piney_data::names::ANM_XDT_NE09,
            piney_data::names::ANM_XDT_OU00,
        ],
        3 => [
            piney_data::names::ANM_XDT_NE21,
            piney_data::names::ANM_XDT_NE20,
            piney_data::names::ANM_XDT_NE09,
            piney_data::names::ANM_XDT_OU00,
        ],
        4 => [
            piney_data::names::ANM_XDT_NE31,
            piney_data::names::ANM_XDT_NE30,
            piney_data::names::ANM_XDT_NE09,
            piney_data::names::ANM_XDT_OU00,
        ],
        _ => BACK,
    }
}

/// `SetNextData` on volume 1 (never reached: its menu has no such item).
pub const MENU_NEXT: [Option<&str>; 5] = [
    Some(piney_data::names::ANM_XDT_DE05),
    Some(piney_data::names::ANM_XDT_DE11),
    Some(piney_data::names::ANM_XDT_DE12),
    Some(piney_data::names::ANM_XDT_DE06),
    None,
];

/// `PlayOpeningStream`'s stream and its last frame by volume, plain and
/// with `m_ParoFLG`.
pub fn opening_stream(v: i16, parody: bool) -> (i32, u32) {
    match (v, parody) {
        (2, false) => (21, 450),
        (2, true) => (22, 490),
        (3, false) => (50, 450),
        (3, true) => (51, 490),
        (4, false) => (75, 450),
        (4, true) => (76, 490),
        (_, false) => OPENING_STREAM,
        (_, true) => OPENING_STREAM_PARODY,
    }
}

/// The logo movies `LogoMain` (0x00404540) plays by `m_LogoAct`, and the
/// opening movie, on the disc under `PSS/` (`strFileOpen` prefixes
/// `\PSS\`). The flag is `ccDecodeMpeg`'s second argument: play the audio.
pub const LOGO_MOVIES: [(&str, bool); 4] =
    [("PSS/LOGO_B.PSS", false), ("PSS/LOGO_C.PSS", false), ("PSS/LOGO_H.PSS", false), ("PSS/OPENING.PSS", true)];

/// The logo movies for a volume: the opening movie is each disc's own
/// (`opening.pss`, `opening2.pss`, `opening3.pss`, `opening4.pss` in its
/// DEMO.PRG).
pub fn logo_movie(v: i16, act: usize) -> Option<(&'static str, bool)> {
    let (path, audio) = *LOGO_MOVIES.get(act)?;
    let path = match (act, v) {
        (3, 2) => "PSS/OPENING2.PSS",
        (3, 3) => "PSS/OPENING3.PSS",
        (3, 4) => "PSS/OPENING4.PSS",
        _ => path,
    };
    Some((path, audio))
}

/// `PlayOpeningStream` (0x004066b0) for volume 1: the stream number
/// (`ccThExecuteStream`'s parameter, `ccRequestLoadStream(n)`: the
/// `STREAMDATA` list `streamTbl[n]`, `title1` then `title1_st1`, or
/// `title1_st2` for 1) and the frame `PlayOpeningStream` counts it to,
/// plain and with `m_ParoFLG`.
pub const OPENING_STREAM: (i32, u32) = (0, 410);
pub const OPENING_STREAM_PARODY: (i32, u32) = (1, 450);
