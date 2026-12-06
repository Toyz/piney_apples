//! xinput1_4's calls, through windows-sys: the crate's only unsafe code.
//! xinput1_4 ships with Windows 8 and later, every Windows the Rust
//! toolchain still builds for. Only the documented calls are used; the
//! undocumented ones that give a pad's vendor and product (by ordinal) are
//! not, so an XInput pad has no ids.
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS};
use windows_sys::Win32::UI::Input::XboxController::{
    BATTERY_DEVTYPE_GAMEPAD, XINPUT_BATTERY_INFORMATION, XINPUT_CAPABILITIES, XINPUT_FLAG_ALL, XINPUT_GAMEPAD,
    XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT,
    XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X,
    XINPUT_GAMEPAD_Y, XINPUT_STATE, XINPUT_VIBRATION, XInputGetBatteryInformation, XInputGetCapabilities,
    XInputGetState, XInputSetState, XUSER_MAX_COUNT,
};

use super::reader::Api;
use super::{Battery, Capabilities, Gamepad, NOT_CONNECTED, SLOTS, State, bits};

// Our copies of Microsoft's values, held to windows-sys's.
const _: () = {
    assert!(SLOTS as u32 == XUSER_MAX_COUNT && NOT_CONNECTED == ERROR_DEVICE_NOT_CONNECTED);
    let pairs = [
        (bits::DPAD_UP, XINPUT_GAMEPAD_DPAD_UP),
        (bits::DPAD_DOWN, XINPUT_GAMEPAD_DPAD_DOWN),
        (bits::DPAD_LEFT, XINPUT_GAMEPAD_DPAD_LEFT),
        (bits::DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_RIGHT),
        (bits::START, XINPUT_GAMEPAD_START),
        (bits::BACK, XINPUT_GAMEPAD_BACK),
        (bits::LEFT_THUMB, XINPUT_GAMEPAD_LEFT_THUMB),
        (bits::RIGHT_THUMB, XINPUT_GAMEPAD_RIGHT_THUMB),
        (bits::LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_SHOULDER),
        (bits::RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_SHOULDER),
        (bits::A, XINPUT_GAMEPAD_A),
        (bits::B, XINPUT_GAMEPAD_B),
        (bits::X, XINPUT_GAMEPAD_X),
        (bits::Y, XINPUT_GAMEPAD_Y),
    ];
    let mut i = 0;
    while i < pairs.len() {
        assert!(pairs[i].0 == pairs[i].1);
        i += 1;
    }
};

/// xinput1_4.
#[derive(Debug)]
pub struct XInput;

fn gamepad(g: &XINPUT_GAMEPAD) -> Gamepad {
    Gamepad {
        buttons: g.wButtons,
        triggers: [g.bLeftTrigger, g.bRightTrigger],
        thumbs: [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY],
    }
}

impl Api for XInput {
    fn state(&self, slot: u8) -> Result<State, u32> {
        let mut s = XINPUT_STATE::default();
        // SAFETY: `s` is a live XINPUT_STATE the call writes and nothing
        // else holds; a slot past 3 is an error code, not a fault.
        match unsafe { XInputGetState(u32::from(slot), &mut s) } {
            ERROR_SUCCESS => Ok(State { packet: s.dwPacketNumber, pad: gamepad(&s.Gamepad) }),
            code => Err(code),
        }
    }

    fn capabilities(&self, slot: u8) -> Option<Capabilities> {
        let mut c = XINPUT_CAPABILITIES::default();
        // SAFETY: as in `state`, for an XINPUT_CAPABILITIES.
        let code = unsafe { XInputGetCapabilities(u32::from(slot), XINPUT_FLAG_ALL, &mut c) };
        (code == ERROR_SUCCESS).then_some(Capabilities { kind: c.Type, subtype: c.SubType, flags: c.Flags })
    }

    fn battery(&self, slot: u8) -> Option<Battery> {
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        // SAFETY: as in `state`, for an XINPUT_BATTERY_INFORMATION.
        let code = unsafe { XInputGetBatteryInformation(u32::from(slot), BATTERY_DEVTYPE_GAMEPAD, &mut b) };
        (code == ERROR_SUCCESS).then_some(Battery { kind: b.BatteryType, level: b.BatteryLevel })
    }

    fn vibrate(&self, slot: u8, [left, right]: [u16; 2]) -> Result<(), u32> {
        let v = XINPUT_VIBRATION { wLeftMotorSpeed: left, wRightMotorSpeed: right };
        // SAFETY: `v` is a live XINPUT_VIBRATION the call only reads.
        match unsafe { XInputSetState(u32::from(slot), &v) } {
            ERROR_SUCCESS => Ok(()),
            code => Err(code),
        }
    }
}
