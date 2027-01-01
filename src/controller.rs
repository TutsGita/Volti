// SPDX-License-Identifier: AGPL-3.0-only
//! Xbox-style controllers through XInput, which only tells four steps.
use crate::{battery::Step, wide};
use std::{mem::transmute, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HMODULE},
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    UI::Input::XboxController::XINPUT_BATTERY_INFORMATION,
};

/// Alkaline and rechargeable batteries tell a level. Cables and unknown types do not.
pub fn step(battery: u8, level: u8) -> Option<Step> {
    match (battery, level) {
        (2 | 3, 0) => Some(Step::Empty),
        (2 | 3, 1) => Some(Step::Low),
        (2 | 3, 2) => Some(Step::Medium),
        (2 | 3, 3) => Some(Step::Full),
        _ => None,
    }
}

/// Bluetooth already tells the percentage of an Xbox controller, so XInput would show it twice.
pub fn repeated(xinput: usize, bluetooth: usize) -> bool {
    xinput > 0 && xinput <= bluetooth
}

type Battery = unsafe extern "system" fn(u32, u8, *mut XINPUT_BATTERY_INFORMATION) -> u32;

/// The library is loaded only while there is a controller to ask.
#[derive(Default)]
pub struct XInput {
    library: Option<(HMODULE, Battery)>,
}

impl XInput {
    /// Slot, counted from 1, and level of each controller.
    pub fn scan(&mut self, paths: &[String]) -> Vec<(u32, Step)> {
        // Windows marks with this the HID side of an XInput controller.
        if !paths.iter().any(|p| p.contains("&IG_")) {
            self.unload();
            return vec![];
        }
        let Some((_, battery)) = self.load() else { return vec![] };
        (0..4)
            .filter_map(|slot| unsafe {
                let mut info = XINPUT_BATTERY_INFORMATION { BatteryType: 0, BatteryLevel: 0 };
                let ok = battery(slot, 0, &mut info) == 0;
                let step = step(info.BatteryType, info.BatteryLevel).filter(|_| ok)?;
                Some((slot + 1, step))
            })
            .collect()
    }

    fn load(&mut self) -> Option<(HMODULE, Battery)> {
        if self.library.is_none() {
            unsafe {
                let name = wide("xinput1_4.dll");
                let library =
                    LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
                if library.is_null() {
                    return None;
                }
                match GetProcAddress(library, c"XInputGetBatteryInformation".as_ptr().cast()) {
                    Some(f) => self.library = Some((library, transmute::<_, Battery>(f))),
                    None => {
                        FreeLibrary(library);
                    }
                }
            }
        }
        self.library
    }

    fn unload(&mut self) {
        if let Some((library, _)) = self.library.take() {
            unsafe { FreeLibrary(library) };
        }
    }
}

impl Drop for XInput {
    fn drop(&mut self) {
        self.unload();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps() {
        assert_eq!(step(2, 0), Some(Step::Empty));
        assert_eq!(step(2, 1), Some(Step::Low));
        assert_eq!(step(3, 2), Some(Step::Medium));
        assert_eq!(step(3, 3), Some(Step::Full));
        for (battery, level) in [(0, 0), (1, 3), (0xFF, 3), (2, 4), (3, 9)] {
            assert_eq!(step(battery, level), None, "{battery} {level}");
        }
    }

    #[test]
    fn the_same_controller_shows_once() {
        assert!(repeated(1, 1));
        assert!(repeated(2, 2));
        assert!(!repeated(1, 0));
        assert!(!repeated(2, 1), "one is in Bluetooth, the other in its own receiver");
        assert!(!repeated(0, 1));
    }
}
