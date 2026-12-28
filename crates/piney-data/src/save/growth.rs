//! `GROWTH_PARAM`: the record of a ranch, its young Grunty and which grown
//! ones it has (`saveData.growth[5]`, one a server).

use super::{SaveData, offset};

/// A ranch's Grunty record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Growth {
    /// 0-3 young, 4 grown.
    pub level: i16,
    pub size: i16,
    pub smell: i16,
    pub crooked: i16,
    pub cruel: i16,
    pub iq: i16,
    pub pure: i16,
    /// The grown kinds this ranch has (1 each).
    pub ty: [i16; 3],
    /// The food it asks for, as a line (3, 5, ... 33; -1 fresh).
    pub food_num: i32,
}

impl Growth {
    fn at(town: i32) -> usize {
        offset::GROWTH + offset::GROWTH_SIZE * town.clamp(0, 4) as usize
    }

    pub fn read(save: &SaveData, town: i32) -> Growth {
        let a = Growth::at(town);
        let s = |k: usize| save.i16(a + 2 * k);
        Growth {
            level: s(0),
            size: s(1),
            smell: s(2),
            crooked: s(3),
            cruel: s(4),
            iq: s(5),
            pure: s(6),
            ty: [s(7), s(8), s(9)],
            food_num: save.i32(a + 0x14),
        }
    }

    pub fn write(&self, save: &mut SaveData, town: i32) {
        let a = Growth::at(town);
        let [size, smell, crooked, cruel, iq, pure] = self.shown();
        let shorts = [self.level, size, smell, crooked, cruel, iq, pure].into_iter().chain(self.ty);
        for (k, v) in shorts.enumerate() {
            save.set_i16(a + 2 * k, v);
        }
        save.set_i32(a + 0x14, self.food_num);
    }

    /// size .. pure, as the menus list them.
    pub fn shown(&self) -> [i16; 6] {
        let [smell, crooked, cruel, iq, pure] = self.stats();
        [self.size, smell, crooked, cruel, iq, pure]
    }

    /// smell .. pure.
    pub fn stats(&self) -> [i16; 5] {
        [self.smell, self.crooked, self.cruel, self.iq, self.pure]
    }
}
