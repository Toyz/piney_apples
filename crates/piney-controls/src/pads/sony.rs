//! What we know of Sony's pads, and no more: their vendor and product ids,
//! and which of their HID buttons, axes and hat is which control. That is
//! the Windows line for each from the SDL_GameControllerDB that gilrs
//! bundles (zlib licence; gilrs-0.11.2/SDL_GameControllerDB), copied as it
//! is: on Windows its `bN` is HID button usage N+1, its `aN` the Nth
//! Generic Desktop axis in usage order and `h0` the hat switch, which is
//! how [`crate::pads::hid::layout`] numbers them.

pub const VENDOR: u16 = 0x054c;

/// A pad we read through HID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub product: u16,
    pub line: &'static str,
}

pub const MODELS: [Model; 5] = [
    Model {
        product: 0x05c4,
        line: "030000004c050000c405000000000000,PS4 Controller,a:b1,b:b2,back:b8,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b12,leftshoulder:b4,leftstick:b10,lefttrigger:a3,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b11,righttrigger:a4,rightx:a2,righty:a5,start:b9,touchpad:b13,x:b0,y:b3,platform:Windows,",
    },
    Model {
        product: 0x09cc,
        line: "030000004c050000cc09000000000000,PS4 Controller,a:b1,b:b2,back:b8,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b12,leftshoulder:b4,leftstick:b10,lefttrigger:a3,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b11,righttrigger:a4,rightx:a2,righty:a5,start:b9,touchpad:b13,x:b0,y:b3,platform:Windows,",
    },
    Model {
        product: 0x0ba0,
        line: "030000004c050000a00b000000000000,PS4 Controller,a:b1,b:b2,back:b8,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b12,leftshoulder:b4,leftstick:b10,lefttrigger:a3,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b11,righttrigger:a4,rightx:a2,righty:a5,start:b9,touchpad:b13,x:b0,y:b3,platform:Windows,",
    },
    Model {
        product: 0x0ce6,
        line: "030000004c050000e60c000000000000,PS5 Controller,a:b1,b:b2,back:b8,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b12,leftshoulder:b4,leftstick:b10,lefttrigger:a3,leftx:a0,lefty:a1,misc1:b14,rightshoulder:b5,rightstick:b11,righttrigger:a4,rightx:a2,righty:a5,start:b9,touchpad:b13,x:b0,y:b3,platform:Windows,",
    },
    Model {
        product: 0x0df2,
        line: "030000004c050000f20d000000000000,PS5 Controller,a:b1,b:b2,back:b8,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b12,leftshoulder:b4,leftstick:b10,lefttrigger:a3,leftx:a0,lefty:a1,misc1:b14,rightshoulder:b5,rightstick:b11,righttrigger:a4,rightx:a2,righty:a5,start:b9,touchpad:b13,x:b0,y:b3,platform:Windows,",
    },
];

/// The model with these ids, if it is one of Sony's we read.
pub fn model(vendor: u16, product: u16) -> Option<&'static Model> {
    (vendor == VENDOR).then(|| MODELS.iter().find(|m| m.product == product)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pads::mapping::{Control, Mapping, Source};

    /// Every line reads, names its own ids in its guid (bus, vendor and
    /// product little-endian, as SDL writes them), and gives every PS2
    /// control a source.
    #[test]
    fn the_lines() {
        for m in &MODELS {
            let guid = &m.line[..32];
            let le = |v: u16| format!("{:02x}{:02x}", v & 0xff, v >> 8);
            assert_eq!(&guid[8..12], le(VENDOR), "{guid}");
            assert_eq!(&guid[16..20], le(m.product), "{guid}");
            let map = Mapping::parse(m.line).unwrap();
            assert_eq!(map.binds.len(), 20, "{}", map.name);
            assert_eq!(map.source(Control::South), Some(Source::Button(1)));
        }
        assert!(model(VENDOR, 0x0ce6).is_some());
        assert!(model(0x045e, 0x0ce6).is_none());
    }
}
