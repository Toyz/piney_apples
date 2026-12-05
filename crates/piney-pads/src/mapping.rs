//! A gamecontrollerdb line read: which of a device's buttons (`bN`), axes
//! (`aN`, with `+`/`-` for a half and `~` for inverted) and hat directions
//! (`hH.M`, M of 1 up, 2 right, 4 down, 8 left) is which control of a
//! modern pad. Only the controls a PS2 pad has are kept.

/// A modern pad's control, by the mapping's name for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    South,
    East,
    West,
    North,
    Back,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    LeftX,
    LeftY,
    RightX,
    RightY,
}

impl Control {
    fn of(name: &str) -> Option<Control> {
        Some(match name {
            "a" => Control::South,
            "b" => Control::East,
            "x" => Control::West,
            "y" => Control::North,
            "back" => Control::Back,
            "start" => Control::Start,
            "leftstick" => Control::LeftStick,
            "rightstick" => Control::RightStick,
            "leftshoulder" => Control::LeftShoulder,
            "rightshoulder" => Control::RightShoulder,
            "lefttrigger" => Control::LeftTrigger,
            "righttrigger" => Control::RightTrigger,
            "dpup" => Control::DpadUp,
            "dpdown" => Control::DpadDown,
            "dpleft" => Control::DpadLeft,
            "dpright" => Control::DpadRight,
            "leftx" => Control::LeftX,
            "lefty" => Control::LeftY,
            "rightx" => Control::RightX,
            "righty" => Control::RightY,
            _ => return None,
        })
    }
}

/// Which half of an axis an input takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    Whole,
    Positive,
    Negative,
}

/// Where a control comes from on the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Button(usize),
    Axis { index: usize, half: Half, inverted: bool },
    Hat { hat: usize, mask: u8 },
}

impl Source {
    fn parse(s: &str) -> Option<Source> {
        let (half, rest) = match s.as_bytes().first()? {
            b'+' => (Half::Positive, &s[1..]),
            b'-' => (Half::Negative, &s[1..]),
            _ => (Half::Whole, s),
        };
        let (rest, inverted) = match rest.strip_suffix('~') {
            Some(r) => (r, true),
            None => (rest, false),
        };
        let (kind, n) = rest.split_at_checked(1)?;
        match kind {
            "b" => n.parse().ok().map(Source::Button),
            "a" => n.parse().ok().map(|index| Source::Axis { index, half, inverted }),
            "h" => {
                let (hat, mask) = n.split_once('.')?;
                Some(Source::Hat { hat: hat.parse().ok()?, mask: mask.parse().ok()? })
            }
            _ => None,
        }
    }
}

/// A line: its name and its controls' sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapping {
    pub name: String,
    pub binds: Vec<(Control, Source)>,
}

impl Mapping {
    /// `guid,name,control:source,...,platform:P,`; None for a line with
    /// fewer than the guid and name.
    pub fn parse(line: &str) -> Option<Mapping> {
        let mut parts = line.split(',');
        let _guid = parts.next()?;
        let name = parts.next()?.to_string();
        let binds = parts
            .filter_map(|p| p.split_once(':'))
            .filter_map(|(c, s)| Some((Control::of(c)?, Source::parse(s)?)))
            .collect();
        Some(Mapping { name, binds })
    }

    pub fn source(&self, c: Control) -> Option<Source> {
        self.binds.iter().find(|(k, _)| *k == c).map(|&(_, s)| s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_read() {
        let m = Mapping::parse(
            "030000004c050000e60c000000000000,PS5 Controller,a:b1,b:b2,dpup:h0.1,lefttrigger:a3,lefty:a1,misc1:b14,\
             x:-a2~,platform:Windows,",
        )
        .unwrap();
        assert_eq!(m.name, "PS5 Controller");
        assert_eq!(m.source(Control::South), Some(Source::Button(1)));
        assert_eq!(m.source(Control::DpadUp), Some(Source::Hat { hat: 0, mask: 1 }));
        assert_eq!(m.source(Control::LeftTrigger), Some(Source::Axis { index: 3, half: Half::Whole, inverted: false }));
        assert_eq!(m.source(Control::West), Some(Source::Axis { index: 2, half: Half::Negative, inverted: true }));
        // misc1 is no PS2 control.
        assert_eq!(m.binds.len(), 6);
    }
}
