//! The SPU2's registers as libsd addresses them (`sceSdSetParam`,
//! `sceSdSetSwitch`, `sceSdSetAddr`): what the synthesizer ([`crate::hsyn`])
//! writes, a backend ([`crate::AudioBackend`]) plays and a [`Recorder`] logs,
//! so MODHSYN.IRX's writes recorded by `tools/iopemu.py` compare unchanged.

pub mod param {
    pub const VOLL: u16 = 0;
    pub const VOLR: u16 = 1;
    pub const PITCH: u16 = 2;
    pub const ADSR1: u16 = 3;
    pub const ADSR2: u16 = 4;
    pub const ENVX: u16 = 5;
}

pub mod switch {
    pub const KON: u16 = 0x15;
    pub const KOFF: u16 = 0x16;
    pub const ENDX: u16 = 0x17;
    pub const VMIXL: u16 = 0x18;
    pub const VMIXEL: u16 = 0x19;
    pub const VMIXR: u16 = 0x1a;
    pub const VMIXER: u16 = 0x1b;
}

pub mod addr {
    pub const SSA: u16 = 0x20;
    pub const LSAX: u16 = 0x21;
    pub const NAX: u16 = 0x22;
}

/// One libsd register write: `('p', entry, value)` for sceSdSetParam,
/// `('a', ...)` sceSdSetAddr, `('s', ...)` sceSdSetSwitch.
pub type Write = (char, u16, u32);

/// The libsd calls the synthesizer makes: a backend, or a [`Recorder`] for
/// checking against the module.
pub trait Regs {
    fn set_param(&mut self, entry: u16, value: u16);
    fn get_param(&mut self, entry: u16) -> u16;
    fn set_switch(&mut self, entry: u16, value: u32);
    fn get_switch(&mut self, entry: u16) -> u32;
    fn set_addr(&mut self, entry: u16, value: u32);
    /// `sceSdSetCoreAttr`; only the noise clock reaches it.
    fn set_core_attr(&mut self, entry: u16, value: u16);
}

/// A register file that only remembers and logs, as `tools/iopemu.py`'s
/// libsd stand-ins do: a get returns the last value set (so ENVX and ENDX
/// read 0).
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Recorder {
    pub log: Vec<Write>,
    values: std::collections::HashMap<(char, u16), u32>,
}

impl Regs for Recorder {
    fn set_param(&mut self, entry: u16, value: u16) {
        self.log.push(('p', entry, value as u32));
        self.values.insert(('p', entry), value as u32);
    }
    fn get_param(&mut self, entry: u16) -> u16 {
        self.values.get(&('p', entry)).copied().unwrap_or(0) as u16
    }
    fn set_switch(&mut self, entry: u16, value: u32) {
        self.log.push(('s', entry, value));
        self.values.insert(('s', entry), value);
    }
    fn get_switch(&mut self, entry: u16) -> u32 {
        self.values.get(&('s', entry)).copied().unwrap_or(0)
    }
    fn set_addr(&mut self, entry: u16, value: u32) {
        self.log.push(('a', entry, value));
        self.values.insert(('a', entry), value);
    }
    fn set_core_attr(&mut self, entry: u16, value: u16) {
        self.log.push(('c', entry, value as u32));
    }
}
