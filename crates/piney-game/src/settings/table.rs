//! The one table of settings ([`TABLE`]): for each, its key in
//! `settings.toml`, what it holds, its default, its section, its label and
//! line for players, and its flags. The launcher's Settings page, the file,
//! the game's flags and its console all read this; a new option (the Modern
//! renderer's, say) is a row here, and a [`Section`] if it wants its own.

use piney_data::save::offset;
use piney_data::volume::Volume as DiscVolume;

use piney_controls::PadButton;
use piney_controls::keyboard::{Bindings, Keycap, Named};

use super::keys;

/// The page's groups, each with its own Reset to defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Display,
    Sound,
    Controls,
    /// The pad's buttons and sticks on the keyboard.
    Keyboard,
    Gameplay,
}

impl Section {
    pub const ALL: [Section; 5] =
        [Section::Display, Section::Sound, Section::Controls, Section::Keyboard, Section::Gameplay];

    pub fn title(self) -> &'static str {
        match self {
            Section::Display => "Display",
            Section::Sound => "Sound",
            Section::Controls => "Controls",
            Section::Keyboard => "Keyboard",
            Section::Gameplay => "Gameplay",
        }
    }

    /// Its settings the page shows, in the table's order.
    pub fn settings(self) -> impl Iterator<Item = &'static Setting> {
        TABLE.iter().filter(move |s| s.section == self && s.on_page)
    }
}

/// Every setting, in [`TABLE`]'s order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Fullscreen,
    Renderer,
    RenderScale,
    PictureShape,
    HudScale,
    MinimapScale,
    MinimapAlone,
    DrawDistance,
    SmoothFar,
    ModTextures,
    ModModels,
    EnlargeTextures,
    Vsync,
    FpsCap,
    SmoothMotion,
    Deflicker,
    ScreenX,
    ScreenY,
    WindowWidth,
    WindowHeight,
    MainVolume,
    SeVolume,
    BgmVolume,
    VoiceVolume,
    AmbienceVolume,
    SoundOutput,
    Sound,
    ModSounds,
    Voice,
    Vibration,
    ControllerType,
    FieldCamera,
    InvertCameraY,
    InvertEyeViewY,
    LeftStickSensitivity,
    LeftStickDeadzone,
    RightStickSensitivity,
    RightStickDeadzone,
    MouseCamera,
    MouseSensitivity,
    MouseInvertY,
    FastForwardMode,
    FastForwardSpeed,
    FastForwardKey,
    FastForwardButton,
    SaveStateKey,
    LoadStateKey,
    StateSlotPreviousKey,
    StateSlotNextKey,
    StateButton,
    SaveStateButton,
    LoadStateButton,
    StateSlotPreviousButton,
    StateSlotNextButton,
    Rewind,
    RewindSeconds,
    RewindBudget,
    RewindKey,
    RewindButton,
    MovieText,
    ModText,
    AchievementNotices,
    DataDrainMovie,
    TownMap,
    DiscSpeed,
    KeyUp,
    KeyDown,
    KeyLeft,
    KeyRight,
    KeyCross,
    KeyCircle,
    KeySquare,
    KeyTriangle,
    KeyL1,
    KeyR1,
    KeyL2,
    KeyR2,
    KeyL3,
    KeyR3,
    KeyStart,
    KeySelect,
    KeyLeftStickUp,
    KeyLeftStickDown,
    KeyLeftStickLeft,
    KeyLeftStickRight,
    KeyLeftStickStrength,
    KeyRightStickUp,
    KeyRightStickDown,
    KeyRightStickLeft,
    KeyRightStickRight,
    KeyRightStickStrength,
}

impl Key {
    pub const COUNT: usize = TABLE.len();

    /// Its row.
    pub fn setting(self) -> &'static Setting {
        &TABLE[self as usize]
    }

    /// Every key, in the table's order.
    pub fn all() -> impl Iterator<Item = Key> {
        TABLE.iter().map(|s| s.key)
    }
}

/// A setting's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i32),
    Float(f64),
    /// A key, or none.
    Key(Option<Keycap>),
    /// A pad button, or none.
    Button(Option<PadButton>),
}

impl Value {
    pub fn as_bool(self) -> bool {
        match self {
            Value::Bool(b) => b,
            Value::Int(n) => n != 0,
            Value::Float(f) => f != 0.0,
            Value::Key(k) => k.is_some(),
            Value::Button(b) => b.is_some(),
        }
    }

    pub fn as_int(self) -> i32 {
        match self {
            Value::Bool(b) => i32::from(b),
            Value::Int(n) => n,
            Value::Float(f) => f.round() as i32,
            Value::Key(k) => i32::from(k.is_some()),
            Value::Button(b) => PadButton::mask(b).bits() as i32,
        }
    }

    pub fn as_float(self) -> f64 {
        match self {
            Value::Bool(b) => f64::from(u8::from(b)),
            Value::Int(n) => f64::from(n),
            Value::Float(f) => f,
            Value::Key(k) => f64::from(u8::from(k.is_some())),
            Value::Button(b) => f64::from(PadButton::mask(b).bits()),
        }
    }

    /// The key a binding holds.
    pub fn as_key(self) -> Option<Keycap> {
        match self {
            Value::Key(k) => k,
            _ => None,
        }
    }

    /// The pad button a binding holds.
    pub fn as_button(self) -> Option<PadButton> {
        match self {
            Value::Button(b) => b,
            _ => None,
        }
    }
}

/// One entry of a choice: its value and how it reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub value: Value,
    pub label: &'static str,
}

const fn pick(n: i32, label: &'static str) -> Pick {
    Pick { value: Value::Int(n), label }
}

const fn pick_f(f: f64, label: &'static str) -> Pick {
    Pick { value: Value::Float(f), label }
}

/// How a choice shows a value not in its list: as its first entry (the
/// game's own menus' fields, where Init's value may be another), or as the
/// number and a unit (a speed the file or a flag gave).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other {
    AsFirst,
    Number(&'static str),
}

/// How a number reads on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Plain,
    /// With its sign: an offset.
    Signed,
    /// `3x`.
    Times,
    /// A fraction as `75%`.
    Percent,
}

/// What a setting holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// On or off.
    Switch,
    /// One of a list, in the page's order.
    Choice { picks: &'static [Pick], other: Other },
    /// A whole number, `min..=max` by `step`.
    Int { min: i32, max: i32, step: i32, show: Show },
    /// A number, `min..=max` by `step`.
    Float { min: f64, max: f64, step: f64, show: Show },
    /// The game's volumes: 0 to 256 in the Sound page's 32 steps of 8.
    Volume,
    /// A keyboard key for a pad's button or stick direction.
    Key,
    /// A pad button for one of the port's own controls (fast-forward, the
    /// save states, the rewind).
    Button,
}

/// The volumes' range and step (`(t << 8) / 32`).
pub const VOLUME_MAX: i32 = 256;
pub const VOLUME_STEP: i32 = 8;

/// How the page shows a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Switch,
    /// Two to four choices side by side.
    Segmented,
    /// A track with the value beside it.
    Slider,
    /// A longer list, a step at a time.
    Stepper,
    /// A key, set by pressing it.
    Key,
    /// A pad button, set by pressing it.
    Button,
}

/// The longest choice shown side by side.
const SEGMENTS: usize = 4;

impl Kind {
    pub const fn control(&self) -> Control {
        match self {
            Kind::Switch => Control::Switch,
            Kind::Choice { picks, .. } if picks.len() <= SEGMENTS => Control::Segmented,
            Kind::Choice { .. } => Control::Stepper,
            Kind::Int { .. } | Kind::Float { .. } | Kind::Volume => Control::Slider,
            Kind::Key => Control::Key,
            Kind::Button => Control::Button,
        }
    }
}

/// A field of the save's option block that a setting is kept in: the game's
/// own Option menus write it, and the file follows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveField {
    pub at: usize,
    pub width: Width,
}

impl SaveField {
    /// The field, where `volume`'s save has it ([`offset::option`]).
    pub fn on(self, volume: DiscVolume) -> Option<SaveField> {
        offset::option(volume, self.at).map(|at| SaveField { at, ..self })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Short,
    Byte,
}

/// A command-line flag of a setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flag {
    /// `--name` alone sets this value.
    Set(&'static str, Value),
    /// `--name VALUE`; the str names the value in `--help`.
    Takes(&'static str, &'static str),
    /// `--name [VALUE]` (the str names it), this value when none follows;
    /// a value given must be above 0.
    Optional(&'static str, &'static str, Value),
    /// `--name WORD`, each word a value.
    Words(&'static str, &'static [(&'static str, Value)]),
}

impl Flag {
    pub fn name(&self) -> &'static str {
        match *self {
            Flag::Set(n, _) | Flag::Takes(n, _) | Flag::Optional(n, ..) | Flag::Words(n, _) => n,
        }
    }
}

/// One setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub key: Key,
    /// Its name in the file, and the console's command for it.
    pub name: &'static str,
    pub section: Section,
    pub kind: Kind,
    pub default: Value,
    /// The default in the Steam Deck's Game Mode, where it differs.
    pub deck_default: Option<Value>,
    pub label: &'static str,
    /// One line for players.
    pub help: &'static str,
    pub flags: &'static [Flag],
    /// Kept in the save's option block too.
    pub save: Option<SaveField>,
    /// The console changes it in a running game.
    pub live: bool,
    /// Shown on the Settings page (the window's size is only remembered).
    pub on_page: bool,
}

impl Setting {
    const fn new(
        key: Key,
        name: &'static str,
        section: Section,
        kind: Kind,
        default: Value,
        label: &'static str,
        help: &'static str,
    ) -> Setting {
        Setting {
            key,
            name,
            section,
            kind,
            default,
            deck_default: None,
            label,
            help,
            flags: &[],
            save: None,
            live: false,
            on_page: true,
        }
    }

    const fn flags(self, flags: &'static [Flag]) -> Setting {
        Setting { flags, ..self }
    }

    /// The words its flag takes for its values, if it takes words.
    pub fn words(&self) -> &'static [(&'static str, Value)] {
        let words = |f: &Flag| if let Flag::Words(_, w) = *f { Some(w) } else { None };
        self.flags.iter().find_map(words).unwrap_or_default()
    }

    const fn saved(self, at: usize, width: Width) -> Setting {
        Setting { save: Some(SaveField { at, width }), ..self }
    }

    const fn live(self) -> Setting {
        Setting { live: true, ..self }
    }

    const fn deck(self, v: Value) -> Setting {
        Setting { deck_default: Some(v), ..self }
    }

    const fn hidden(self) -> Setting {
        Setting { on_page: false, ..self }
    }
}

use Kind::{Choice, Float, Int, Switch, Volume};
use Value::{Bool, Int as I};

/// The sticks' sensitivity, dead zone and how far their keys push them,
/// as shares of the pad as it is.
const SENSITIVITY: Kind = Float { min: 0.25, max: 2.0, step: 0.05, show: Show::Percent };
const DEADZONE: Kind = Float { min: 0.0, max: 0.5, step: 0.05, show: Show::Percent };
const KEY_PUSH: Kind = Float { min: 0.1, max: 1.0, step: 0.05, show: Show::Percent };

const ON: Value = Bool(true);
const OFF: Value = Bool(false);
const WINDOW: Kind = Int { min: 320, max: 16384, step: 1, show: Show::Plain };
const ENGLISH_JAPANESE: &[(&str, Value)] =
    &[("en", I(1)), ("english", I(1)), ("jp", I(0)), ("ja", I(0)), ("japanese", I(0))];
/// `--dvd` alone: `crate::extra::dvd::DEFAULT_SPEED`.
const DVD: Value = Value::Float(crate::extra::dvd::DEFAULT_SPEED);

/// A key binding's row: the keyboard key for one of the pad's buttons or
/// stick directions ([`keys::KEYS`]), its default piney-controls'.
const fn key(k: Key, name: &'static str, label: &'static str, help: &'static str) -> Setting {
    let default = Bindings::DEFAULT.key(keys::bound(k));
    Setting::new(k, name, Section::Keyboard, Kind::Key, Value::Key(default), label, help)
}

/// A pad button's row for one of the port's own controls, live: the
/// console changes it in a running game.
const fn pad_button(
    k: Key,
    name: &'static str,
    default: Option<PadButton>,
    label: &'static str,
    help: &'static str,
) -> Setting {
    Setting::new(k, name, Section::Controls, Kind::Button, Value::Button(default), label, help).live()
}

/// Every setting, grouped by section.
pub const TABLE: [Setting; 91] = [
    Setting::new(
        Key::Fullscreen,
        "fullscreen",
        Section::Display,
        Switch,
        OFF,
        "Fullscreen",
        "Fill the screen, no border. In the game F11 or Alt+Enter switches; on by default in Steam Deck Game Mode.",
    )
    .deck(ON)
    .flags(&[Flag::Set("--fullscreen", ON), Flag::Set("--windowed", OFF)])
    .live(),
    Setting::new(
        Key::Renderer,
        "renderer",
        Section::Display,
        Choice { picks: &[pick(0, "Classic"), pick(1, "Modern")], other: Other::AsFirst },
        I(0),
        "Renderer",
        "What draws the picture: Classic, or Modern, the same picture with more of the work left to the graphics card.",
    )
    .flags(&[Flag::Words("--renderer", &[("classic", I(0)), ("modern", I(1))])]),
    Setting::new(
        Key::RenderScale,
        "render_scale",
        Section::Display,
        Int { min: 1, max: 8, step: 1, show: Show::Times },
        I(1),
        "Render scale",
        "Draw at this many times the PS2's resolution. What is more than the window can show smooths the edges.",
    )
    .flags(&[Flag::Takes("--render-scale", "N")])
    .live(),
    Setting::new(
        Key::PictureShape,
        "picture_shape",
        Section::Display,
        Choice { picks: &[pick(0, "4:3"), pick(1, "Stretched"), pick(2, "Wide")], other: Other::AsFirst },
        I(0),
        "Picture shape",
        "The PS2's 4:3, pulled to fill the window, or Wide: more of The World at both sides, the HUD in its corners.",
    )
    .flags(&[Flag::Words("--picture-shape", &[("4:3", I(0)), ("stretched", I(1)), ("wide", I(2))])])
    .live(),
    Setting::new(
        Key::HudScale,
        "hud_scale",
        Section::Display,
        Float { min: 0.5, max: 1.0, step: 0.05, show: Show::Percent },
        Value::Float(1.0),
        "HUD size",
        "The panels and maps over the game, smaller and each toward its corner.",
    )
    .flags(&[Flag::Takes("--hud-scale", "N")])
    .live(),
    Setting::new(
        Key::MinimapScale,
        "minimap_scale",
        Section::Display,
        Float { min: 0.5, max: 1.0, step: 0.05, show: Show::Percent },
        Value::Float(1.0),
        "Minimap size",
        "The map in the top right corner, as a share of the HUD size, so it can be smaller than the party's panels.",
    )
    .flags(&[Flag::Takes("--minimap-scale", "N")])
    .live(),
    // Not the game's: the minimap's size is its own, not a share of the HUD's
    // ([`crate::settings::Display::hud`]).
    Setting::new(
        Key::MinimapAlone,
        "minimap_alone",
        Section::Display,
        Switch,
        OFF,
        "Minimap alone",
        "The minimap's size is its own, not a share of the HUD size.",
    )
    .flags(&[Flag::Set("--minimap-alone", ON)])
    .live(),

    // Not the game's: the visibility distances' multiplier.
    Setting::new(
        Key::DrawDistance,
        "draw_distance",
        Section::Display,
        Float { min: 1.0, max: 3.0, step: 0.05, show: Show::Percent },
        Value::Float(1.0),
        "Draw distance",
        "How far off the people, enemies, objects and land stay drawn, times the game's own; the fog and the distance softening move out with it. The further, the more work for the computer.",
    )
    .flags(&[Flag::Takes("--draw-distance", "N")])
    .live(),
    // Not the game's: its TEX1 leaves the textures' smaller levels unread.
    Setting::new(
        Key::SmoothFar,
        "smooth_far_textures",
        Section::Display,
        Switch,
        OFF,
        "Smooth far textures",
        "Draw what is far off or seen at a slant from smaller copies of its textures, so it shimmers less. The PS2 did not.",
    )
    .flags(&[Flag::Set("--smooth-far-textures", ON)])
    .live(),
    // Not the game's: a mod's folder may hold pictures of its own.
    Setting::new(
        Key::ModTextures,
        "mod_textures",
        Section::Display,
        Switch,
        ON,
        "Textures of mods",
        "Draw the pictures the mods in the mods folder bring in place of the game's own textures.",
    )
    .flags(&[Flag::Set("--no-mod-textures", OFF)])
    .live(),
    // Not the game's.
    Setting::new(
        Key::ModModels,
        "mod_models",
        Section::Display,
        Switch,
        ON,
        "Models of mods",
        "Draw the shapes the mods in the mods folder bring in place of the game's own models.",
    )
    .flags(&[Flag::Set("--no-mod-models", OFF)])
    .live(),
    // Not the game's.
    Setting::new(
        Key::EnlargeTextures,
        "enlarge_textures",
        Section::Display,
        Choice { picks: &[pick(0, "Off"), pick(1, "2x"), pick(2, "4x")], other: Other::AsFirst },
        I(0),
        "Sharper textures",
        "Draw the game's textures and its text at two or four times their size, their edges kept clean. A new place takes a few seconds to come to it.",
    )
    .flags(&[Flag::Words("--enlarge-textures", &[("off", I(0)), ("2x", I(1)), ("4x", I(2))])])
    .live(),
    Setting::new(
        Key::Vsync,
        "vsync",
        Section::Display,
        Switch,
        ON,
        "Vsync",
        "Show each picture on the display's refresh, so it never tears.",
    )
    .flags(&[Flag::Set("--no-vsync", OFF)])
    .live(),
    Setting::new(
        Key::FpsCap,
        "fps_cap",
        Section::Display,
        Choice {
            picks: &[
                pick(0, "No cap"),
                pick(30, "30"),
                pick(60, "60"),
                pick(90, "90"),
                pick(120, "120"),
                pick(144, "144"),
                pick(165, "165"),
                pick(240, "240"),
            ],
            other: Other::Number(""),
        },
        I(0),
        "Frame rate cap",
        "The most pictures a second the window shows. It adds none: the game makes 60 a second on the desktop and 30 in The World, as on the PS2.",
    )
    .flags(&[Flag::Takes("--fps-cap", "N")])
    .live(),
    Setting::new(
        Key::SmoothMotion,
        "smooth_motion",
        Section::Display,
        Switch,
        OFF,
        "Smooth motion",
        "Show the pictures on an even beat, the PS2's 59.94 a second. It adds none in between yet, so The World still moves at 30. A lower frame rate cap goes before it.",
    )
    .live(),
    Setting::new(
        Key::Deflicker,
        "deflicker",
        Section::Display,
        Switch,
        OFF,
        "TV softening",
        "Mix each line with the one above, as the PS2 did for an interlaced TV. Off shows it sharp.",
    )
    .flags(&[Flag::Set("--deflicker", ON)])
    .live(),
    // The Screen page: x by 3 within -48..=48, y by 1 within -16..=16.
    Setting::new(
        Key::ScreenX,
        "screen_x",
        Section::Display,
        Int { min: -48, max: 48, step: 3, show: Show::Signed },
        I(0),
        "Picture position, across",
        "Moves the picture left or right, as the game's Adjust Screen does.",
    )
    .saved(offset::SCREEN_X, Width::Short),
    Setting::new(
        Key::ScreenY,
        "screen_y",
        Section::Display,
        Int { min: -16, max: 16, step: 1, show: Show::Signed },
        I(0),
        "Picture position, up and down",
        "Moves the picture up or down, as the game's Adjust Screen does.",
    )
    .saved(offset::SCREEN_Y, Width::Short),
    Setting::new(Key::WindowWidth, "window_width", Section::Display, WINDOW, I(960), "Window width", "")
        .flags(&[Flag::Takes("--window-width", "N")])
        .hidden(),
    Setting::new(Key::WindowHeight, "window_height", Section::Display, WINDOW, I(720), "Window height", "")
        .flags(&[Flag::Takes("--window-height", "N")])
        .hidden(),
    Setting::new(
        Key::MainVolume,
        "main_volume",
        Section::Sound,
        Volume,
        I(VOLUME_MAX),
        "Main volume",
        "Everything the game plays.",
    )
    .saved(offset::MAIN_VOL, Width::Short),
    Setting::new(
        Key::SeVolume,
        "se_volume",
        Section::Sound,
        Volume,
        I(VOLUME_MAX),
        "Sound effects",
        "Menus, footsteps, battles.",
    )
    .saved(offset::SE_VOL, Width::Short),
    Setting::new(Key::BgmVolume, "bgm_volume", Section::Sound, Volume, I(VOLUME_MAX), "Music", "The background music.")
        .saved(offset::BGM_VOL, Width::Short),
    // Not the game's: it plays every line at one volume, and most of
    // the ambience with the music.
    Setting::new(
        Key::VoiceVolume,
        "voice_volume",
        Section::Sound,
        Volume,
        I(VOLUME_MAX),
        "Voices",
        "What people say. A movie's voices are part of its sound and stay as they are.",
    )
    .flags(&[Flag::Takes("--voice-volume", "N")])
    .live(),
    Setting::new(
        Key::AmbienceVolume,
        "ambience_volume",
        Section::Sound,
        Volume,
        I(VOLUME_MAX),
        "Ambience",
        "Wind, rain, a field at night, a town's water, the tone of a corrupted place.",
    )
    .flags(&[Flag::Takes("--ambience-volume", "N")])
    .live(),
    Setting::new(
        Key::SoundOutput,
        "sound_output",
        Section::Sound,
        Choice { picks: &[pick(1, "Stereo"), pick(0, "Mono")], other: Other::AsFirst },
        I(1),
        "Output",
        "Stereo, or mono for a single speaker.",
    )
    .saved(offset::OUTPUT, Width::Short),
    // Not the game's: the PS2 has one way to play its sound.
    Setting::new(
        Key::Sound,
        "sound",
        Section::Sound,
        Choice { picks: &[pick(0, "Classic"), pick(1, "Modern")], other: Other::AsFirst },
        I(0),
        "Sound quality",
        "Classic plays as the PS2's sound chip does. Modern keeps the treble the chip takes off, and turns loud music down where the chip cuts it off.",
    )
    .flags(&[Flag::Words("--sound", &[("classic", I(0)), ("modern", I(1))])])
    .live(),
    // Not the game's: a mod's folder may hold recordings.
    Setting::new(
        Key::ModSounds,
        "mod_sounds",
        Section::Sound,
        Switch,
        ON,
        "Sounds of mods",
        "Play the recordings the mods in the mods folder bring in place of the game's own music and voices.",
    )
    .flags(&[Flag::Set("--no-mod-sounds", OFF)])
    .live(),
    Setting::new(
        Key::Voice,
        "voice",
        Section::Sound,
        Choice { picks: &[pick(1, "English"), pick(0, "Japanese")], other: Other::AsFirst },
        I(1),
        "Voices",
        "The language the characters speak.",
    )
    .saved(offset::VOICE, Width::Byte)
    .flags(&[Flag::Words("--voice", ENGLISH_JAPANESE)]),
    Setting::new(Key::Vibration, "vibration", Section::Controls, Switch, ON, "Vibration", "The controller's rumble.")
        .saved(offset::VIBRATION, Width::Byte),
    // camType: A turns with the stick's x and zooms with its y, B turns
    // and tilts with the stick and zooms with R1 / R2; 1 turns the other
    // way to 2 (`setCameraCtrlType`).
    Setting::new(
        Key::ControllerType,
        "controller_type",
        Section::Controls,
        Choice { picks: &[pick(0, "A-1"), pick(1, "A-2"), pick(2, "B-1"), pick(3, "B-2")], other: Other::AsFirst },
        I(0),
        "Camera controls",
        "A: the right stick turns and zooms. B: it turns and tilts, R1 and R2 zoom. 1 and 2 turn opposite ways.",
    )
    .saved(offset::CAM_TYPE, Width::Byte),
    // cameraMode: 3 following, 1 the eye view (L2 switches it).
    Setting::new(
        Key::FieldCamera,
        "field_camera",
        Section::Controls,
        Choice { picks: &[pick(3, "Follow"), pick(1, "Eye view")], other: Other::AsFirst },
        I(3),
        "Field camera",
        "Behind Kite, or through his eyes. L2 switches it in the game.",
    )
    .saved(offset::CAMERA_MODE, Width::Byte),
    // Not the game's: its four schemes never turn up and down round
    // ([`piney_world::camera::Turn`]).
    Setting::new(
        Key::InvertCameraY,
        "invert_camera_y",
        Section::Controls,
        Switch,
        OFF,
        "Invert camera Y (3rd person)",
        "Behind Kite, the right stick's up and down the other way round, and the mouse's: the tilt with controls B, the zoom with A.",
    )
    .live(),
    Setting::new(
        Key::InvertEyeViewY,
        "invert_eye_view_y",
        Section::Controls,
        Switch,
        OFF,
        "Invert camera Y (1st person)",
        "Through Kite's eyes (L2), the right stick's up and down the other way round, and the mouse's.",
    )
    .live(),
    Setting::new(
        Key::LeftStickSensitivity,
        "left_stick_sensitivity",
        Section::Controls,
        SENSITIVITY,
        Value::Float(1.0),
        "Left stick sensitivity",
        "How far a push of the stick goes: all the way Kite runs, part-way he walks. 100% is the pad as it is.",
    ),
    Setting::new(
        Key::LeftStickDeadzone,
        "left_stick_deadzone",
        Section::Controls,
        DEADZONE,
        Value::Float(0.0),
        "Left stick dead zone",
        "How far the stick moves before it counts, for a stick that drifts at rest. 0% counts every move.",
    ),
    Setting::new(
        Key::RightStickSensitivity,
        "right_stick_sensitivity",
        Section::Controls,
        SENSITIVITY,
        Value::Float(1.0),
        "Right stick sensitivity",
        "How fast the camera turns for a push of the stick. 100% is the pad as it is.",
    ),
    Setting::new(
        Key::RightStickDeadzone,
        "right_stick_deadzone",
        Section::Controls,
        DEADZONE,
        Value::Float(0.0),
        "Right stick dead zone",
        "How far the stick moves before the camera turns. 0% counts every move.",
    ),
    Setting::new(
        Key::MouseCamera,
        "mouse_camera",
        Section::Controls,
        Switch,
        OFF,
        "Mouse camera",
        "The mouse turns the camera (as the right stick). The pointer is held while the game has the window, and let go for the console, the quit prompt or another window.",
    ),
    Setting::new(
        Key::MouseSensitivity,
        "mouse_sensitivity",
        Section::Controls,
        Float { min: 0.1, max: 4.0, step: 0.1, show: Show::Percent },
        Value::Float(1.0),
        "Mouse sensitivity",
        "How fast the camera turns for a move of the mouse.",
    ),
    Setting::new(
        Key::MouseInvertY,
        "mouse_invert_y",
        Section::Controls,
        Switch,
        OFF,
        "Invert mouse up and down",
        "Moving the mouse forward tilts the camera the other way.",
    ),
    // Not the game's: the port runs more of its frames for each one shown
    // (`crate::extra::fast`).
    Setting::new(
        Key::FastForwardMode,
        "fast_forward_mode",
        Section::Controls,
        Choice { picks: &[pick(0, "Hold"), pick(1, "Toggle")], other: Other::AsFirst },
        I(0),
        "Fast-forward",
        "Hold: the game runs fast while the key or button is held. Toggle: one press turns it on, the next off.",
    )
    .live(),
    Setting::new(
        Key::FastForwardSpeed,
        "fast_forward_speed",
        Section::Controls,
        Choice { picks: &[pick(2, "2x"), pick(3, "3x"), pick(4, "4x"), pick(0, "Max")], other: Other::AsFirst },
        I(3),
        "Fast-forward speed",
        "How many of the game's frames run for each one shown. Max runs as many as the computer can. The game plays exactly as at normal speed.",
    )
    .live(),
    Setting::new(
        Key::FastForwardKey,
        "fast_forward_key",
        Section::Controls,
        Kind::Key,
        Value::Key(Some(Keycap::Named(Named::Space))),
        "Fast-forward key",
        "The keyboard key for fast-forward.",
    )
    .live(),
    pad_button(
        Key::FastForwardButton,
        "fast_forward_button",
        Some(PadButton::R3),
        "Fast-forward button",
        "The gamepad button for fast-forward. The game does not get the one chosen; it never reads L3 or R3 (the sticks pressed in).",
    ),
    // Not the game's: save states (`crate::extra::states`), kept for the run.
    Setting::new(
        Key::SaveStateKey,
        "save_state_key",
        Section::Controls,
        Kind::Key,
        Value::Key(Some(Keycap::Named(Named::F5))),
        "Save state key",
        "Keeps the whole running game, at any moment, in the state slot chosen. Not the game's own save: each volume's ten slots are files in the port's folder, kept between plays.",
    )
    .live(),
    Setting::new(
        Key::LoadStateKey,
        "load_state_key",
        Section::Controls,
        Kind::Key,
        Value::Key(Some(Keycap::Named(Named::F8))),
        "Load state key",
        "Puts the game back as the slot chosen kept it; play goes on from there exactly as it would have.",
    )
    .live(),
    Setting::new(
        Key::StateSlotPreviousKey,
        "state_slot_previous_key",
        Section::Controls,
        Kind::Key,
        Value::Key(Some(Keycap::Named(Named::F6))),
        "Previous state slot key",
        "Chooses the state slot before (0 to 9).",
    )
    .live(),
    Setting::new(
        Key::StateSlotNextKey,
        "state_slot_next_key",
        Section::Controls,
        Kind::Key,
        Value::Key(Some(Keycap::Named(Named::F7))),
        "Next state slot key",
        "Chooses the state slot after (0 to 9).",
    )
    .live(),
    pad_button(
        Key::StateButton,
        "state_button",
        Some(PadButton::L3),
        "State hold button",
        "Held on the gamepad, the four buttons below save, load and choose the slot, and the rewind button rewinds; the game sees none of the pad meanwhile. Not set: each of them you set acts alone, and the game no longer gets it.",
    ),
    pad_button(
        Key::SaveStateButton,
        "save_state_button",
        Some(PadButton::R1),
        "Save state button",
        "With the hold button held (or alone, with no hold button), saves a state into the slot chosen.",
    ),
    pad_button(
        Key::LoadStateButton,
        "load_state_button",
        Some(PadButton::L1),
        "Load state button",
        "With the hold button held (or alone, with no hold button), loads the slot chosen.",
    ),
    pad_button(
        Key::StateSlotPreviousButton,
        "state_slot_previous_button",
        Some(PadButton::Left),
        "Previous state slot button",
        "With the hold button held (or alone, with no hold button), chooses the slot before.",
    ),
    pad_button(
        Key::StateSlotNextButton,
        "state_slot_next_button",
        Some(PadButton::Right),
        "Next state slot button",
        "With the hold button held (or alone, with no hold button), chooses the slot after.",
    ),
    // Not the game's: rewind (`crate::extra::rewind`), states kept as play goes on.
    Setting::new(
        Key::Rewind,
        "rewind",
        Section::Controls,
        Switch,
        ON,
        "Rewind",
        "Keeps recent play so the rewind key or button can run the game back through it. Off, nothing is kept.",
    )
    .live(),
    Setting::new(
        Key::RewindSeconds,
        "rewind_seconds",
        Section::Controls,
        Choice {
            picks: &[pick(15, "15 s"), pick(30, "30 s"), pick(60, "1 min"), pick(120, "2 min"), pick(300, "5 min"), pick(600, "10 min")],
            other: Other::Number(" s"),
        },
        I(60),
        "Rewind reaches back",
        "How much recent play the rewind keeps.",
    )
    .live(),
    Setting::new(
        Key::RewindBudget,
        "rewind_memory",
        Section::Controls,
        Choice {
            picks: &[
                pick(64, "64 MB"),
                pick(128, "128 MB"),
                pick(256, "256 MB"),
                pick(512, "512 MB"),
                pick(1024, "1 GB"),
                pick(2048, "2 GB"),
            ],
            other: Other::Number(" MB"),
        },
        I(256),
        "Rewind memory",
        "The most memory the rewind keeps play in; past it, the oldest goes first. A minute of play takes about 15 to 30 MB (the desktop under 1), a movie playing about 250. The game takes up to 50 MB more while the rewind is on.",
    )
    .live(),
    Setting::new(
        Key::RewindKey,
        "rewind_key",
        Section::Controls,
        Kind::Key,
        Value::Key(Some(Keycap::Char('r'))),
        "Rewind key",
        "Held, the game runs back through recent play; let go, it plays on from there.",
    )
    .live(),
    pad_button(
        Key::RewindButton,
        "rewind_button",
        Some(PadButton::L2),
        "Rewind button",
        "Held with the state hold button, or alone when that is not set: the game runs back while it is held.",
    ),
    // strWinMode: the Movie Text option, the window over the movies.
    Setting::new(
        Key::MovieText,
        "message_window",
        Section::Gameplay,
        Switch,
        ON,
        "Movie text",
        "The text window over the story's movies.",
    )
    .saved(offset::STR_WIN_MODE, Width::Byte),
    // Not the game's: a mod's folder may hold a translation. The tables and
    // the scripts are read once a run.
    Setting::new(
        Key::ModText,
        "mod_text",
        Section::Gameplay,
        Switch,
        ON,
        "Texts of mods",
        "Show the translations the mods in the mods folder bring in place of the game's own words. A change is seen when the game is started again.",
    )
    .flags(&[Flag::Set("--no-mod-text", OFF)]),
    // Not the game's: the port's achievements (`crate::extra::earned`).
    Setting::new(
        Key::AchievementNotices,
        "achievement_notices",
        Section::Gameplay,
        Switch,
        OFF,
        "Achievement notices",
        "Say so at the top left of the picture when an achievement is earned. The Achievements page lists them either way.",
    )
    .live(),
    Setting::new(
        Key::DataDrainMovie,
        "data_drain_movie",
        Section::Gameplay,
        Switch,
        ON,
        "Data Drain movie",
        "Play the full movie each time Kite uses Data Drain.",
    )
    .saved(offset::DRAIN_DEMO, Width::Byte),
    // mapMode[0], the towns' map: 0 shown, 1 hidden (the map button).
    Setting::new(
        Key::TownMap,
        "map_mode",
        Section::Gameplay,
        Choice { picks: &[pick(0, "Shown"), pick(1, "Hidden")], other: Other::AsFirst },
        I(0),
        "Town map",
        "The map in a town's corner. The map button switches it in the game.",
    )
    .saved(offset::MAP_MODE, Width::Byte),
    // Not the game's: issue #81, `crate::extra::dvd`.
    Setting::new(
        Key::DiscSpeed,
        "disc_speed",
        Section::Gameplay,
        Choice {
            picks: &[
                pick_f(0.0, "Instant"),
                pick_f(1.0, "1x DVD"),
                pick_f(1.5, "1.5x DVD"),
                pick_f(2.0, "2x DVD"),
                pick_f(2.5, "2.5x DVD"),
                pick_f(3.0, "3x DVD"),
                pick_f(4.0, "4x DVD"),
                pick_f(6.0, "6x DVD"),
                pick_f(8.0, "8x DVD"),
            ],
            other: Other::Number("x DVD"),
        },
        Value::Float(0.0),
        "Loading time between areas",
        "Instant, or the loading screens stay up as long as a PS2 disc at that speed took.",
    )
    .flags(&[Flag::Optional("--dvd", "SPEED", DVD), Flag::Optional("--cdrom", "SPEED", DVD)]),
    key(Key::KeyUp, "key_up", "D-pad up", "Also moves the cursor in menus."),
    key(Key::KeyDown, "key_down", "D-pad down", "Also moves the cursor in menus."),
    key(Key::KeyLeft, "key_left", "D-pad left", "Also moves the cursor in menus."),
    key(Key::KeyRight, "key_right", "D-pad right", "Also moves the cursor in menus."),
    key(Key::KeyCross, "key_cross", "Cross", "The pad's Cross button."),
    key(Key::KeyCircle, "key_circle", "Circle", "The pad's Circle button."),
    key(Key::KeySquare, "key_square", "Square", "The pad's Square button."),
    key(Key::KeyTriangle, "key_triangle", "Triangle", "The pad's Triangle button."),
    key(Key::KeyL1, "key_l1", "L1", "The left shoulder button."),
    key(Key::KeyR1, "key_r1", "R1", "The right shoulder button."),
    key(Key::KeyL2, "key_l2", "L2", "The left trigger."),
    key(Key::KeyR2, "key_r2", "R2", "The right trigger."),
    key(Key::KeyL3, "key_l3", "L3", "Pressing the left stick in."),
    key(Key::KeyR3, "key_r3", "R3", "Pressing the right stick in."),
    key(Key::KeyStart, "key_start", "Start", "The pad's Start button."),
    key(Key::KeySelect, "key_select", "Select", "The pad's Select button."),
    key(Key::KeyLeftStickUp, "key_left_stick_up", "Left stick up", "Pushes the stick all the way: Kite runs."),
    key(Key::KeyLeftStickDown, "key_left_stick_down", "Left stick down", "Pushes the stick all the way: Kite runs."),
    key(Key::KeyLeftStickLeft, "key_left_stick_left", "Left stick left", "Pushes the stick all the way: Kite runs."),
    key(Key::KeyLeftStickRight, "key_left_stick_right", "Left stick right", "Pushes the stick all the way: Kite runs."),
    Setting::new(
        Key::KeyLeftStickStrength,
        "key_left_stick_strength",
        Section::Keyboard,
        KEY_PUSH,
        Value::Float(1.0),
        "Left stick keys: how far",
        "How far the left stick's keys push it: 100% all the way (Kite runs), less part-way (he walks).",
    ),
    key(Key::KeyRightStickUp, "key_right_stick_up", "Right stick up", "Moves the camera."),
    key(Key::KeyRightStickDown, "key_right_stick_down", "Right stick down", "Moves the camera."),
    key(Key::KeyRightStickLeft, "key_right_stick_left", "Right stick left", "Moves the camera."),
    key(Key::KeyRightStickRight, "key_right_stick_right", "Right stick right", "Moves the camera."),
    Setting::new(
        Key::KeyRightStickStrength,
        "key_right_stick_strength",
        Section::Keyboard,
        KEY_PUSH,
        Value::Float(1.0),
        "Right stick keys: camera speed",
        "How far the right stick's keys push it: 100% turns the camera fastest.",
    ),
];
