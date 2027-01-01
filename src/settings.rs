// SPDX-License-Identifier: AGPL-3.0-only
//! Preferences in HKCU\Software\Volti and the "start with Windows" switch. The values keep the
//! names of Volti 1.x, so what was chosen there carries over by itself.
use crate::{lang::Lang, themes, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Security::Cryptography::*, System::Registry::*};

/// The program with sample devices leaves the real settings alone.
pub const ROOT: &str =
    if cfg!(feature = "demo") { r"Software\Volti Demo" } else { r"Software\Volti" };
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN_NAME: &str = if cfg!(feature = "demo") { "Volti Demo" } else { "Volti" };
pub const LIMIT_MIN: u8 = 5;
pub const LIMIT_MAX: u8 = 60;
const LIMIT: u8 = 20;
pub const NAME_MAX: usize = 24;

/// Registry key under HKEY_CURRENT_USER.
pub struct Key<'a>(pub &'a str);

impl Key<'_> {
    fn raw(&self, name: &str, kind: u32, buf: &mut [u8]) -> Option<usize> {
        let mut n = buf.len() as u32;
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(self.0).as_ptr(),
                wide(name).as_ptr(),
                kind,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut n,
            )
        };
        (code == 0).then_some(n as usize)
    }
    pub fn number(&self, name: &str) -> Option<u32> {
        let mut b = [0; 4];
        self.raw(name, RRF_RT_REG_DWORD, &mut b)?;
        Some(u32::from_le_bytes(b))
    }
    pub fn text(&self, name: &str) -> Option<String> {
        let mut b = [0u8; 1024];
        let n = self.raw(name, RRF_RT_REG_SZ, &mut b)?;
        let units: Vec<u16> =
            b[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(crate::string(&units))
    }
    pub fn binary(&self, name: &str) -> Option<Vec<u8>> {
        let mut b = [0u8; 64];
        let n = self.raw(name, RRF_RT_REG_BINARY, &mut b)?;
        Some(b[..n].to_vec())
    }
    fn set(&self, name: &str, kind: u32, data: &[u8]) -> bool {
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(self.0).as_ptr(),
                wide(name).as_ptr(),
                kind,
                data.as_ptr().cast(),
                data.len() as u32,
            ) == 0
        }
    }
    pub fn set_number(&self, name: &str, value: u32) -> bool {
        self.set(name, REG_DWORD, &value.to_le_bytes())
    }
    pub fn set_text(&self, name: &str, value: &str) -> bool {
        let bytes: Vec<u8> = wide(value).iter().flat_map(|c| c.to_le_bytes()).collect();
        self.set(name, REG_SZ, &bytes)
    }
    pub fn set_binary(&self, name: &str, value: &[u8]) -> bool {
        self.set(name, REG_BINARY, value)
    }
    /// True when the value no longer exists.
    pub fn delete(&self, name: &str) -> bool {
        unsafe {
            matches!(
                RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(self.0).as_ptr(), wide(name).as_ptr()),
                0 | 2
            )
        }
    }
}

/// SHA-256 as capital hexadecimal.
pub fn sha256(data: &[u8]) -> Option<String> {
    let mut out = [0u8; 32];
    let n = data.len() as u32;
    let code = unsafe {
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), n, out.as_mut_ptr(), 32)
    };
    (code == 0).then(|| hexadecimal(&out))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// The settings of each device are named after the SHA-256 of its id.
pub fn hash(id: &[u8]) -> String {
    // Without an answer from Windows the name only has to be different for each device.
    sha256(id).unwrap_or_else(|| {
        let mut out = [0u8; 32];
        for (i, b) in id.iter().enumerate() {
            out[i % 32] = out[i % 32].rotate_left(3) ^ b;
        }
        hexadecimal(&out)
    })
}

/// What is chosen for one device.
#[derive(Clone, PartialEq, Debug)]
pub struct Prefs {
    pub limit: u8,
    /// Shown beside the clock.
    pub tray: bool,
    /// Empty when the device keeps the name of its model.
    pub name: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { limit: LIMIT, tray: true, name: String::new() }
    }
}

impl Prefs {
    /// The two first devices of Volti have limits with names of their own.
    fn limit_name(id: &str, hash: &str) -> String {
        match id {
            "mouse" => "0Low".into(),
            "headset" => "1Low".into(),
            _ => format!("LimitTray{hash}Low"),
        }
    }
    pub fn load(key: &Key, id: &str, hash: &str) -> Self {
        let limit = key.number(&Self::limit_name(id, hash)).unwrap_or(LIMIT as u32);
        Self {
            limit: limit.clamp(LIMIT_MIN as u32, LIMIT_MAX as u32) as u8,
            tray: key.number(&format!("Tray{hash}")) != Some(0),
            name: short_name(&key.text(&format!("AliasTray{hash}")).unwrap_or_default()),
        }
    }
    pub fn save(&self, key: &Key, id: &str, hash: &str) -> bool {
        let alias = format!("AliasTray{hash}");
        let named = match self.name.as_str() {
            "" => key.delete(&alias),
            name => key.set_text(&alias, name),
        };
        named
            & key.set_number(&Self::limit_name(id, hash), self.limit as u32)
            & key.set_number(&format!("Tray{hash}"), self.tray as u32)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    /// The dark theme in use. There is only one light theme.
    pub dark: usize,
    /// Without `follow`: which of the two is on screen.
    pub use_light: bool,
    pub follow: bool,
    pub alerts: bool,
    /// Tray icons: the number instead of the device.
    pub number: bool,
    /// Only one tray icon, for the lowest level.
    pub lowest: bool,
    /// None follows Windows.
    pub lang: Option<Lang>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: themes::DARK,
            use_light: false,
            follow: false,
            alerts: true,
            number: false,
            lowest: false,
            lang: None,
        }
    }
}

impl Settings {
    /// Index of the theme on screen.
    pub fn theme(&self, windows_light: bool) -> usize {
        if if self.follow { windows_light } else { self.use_light } {
            themes::LIGHT
        } else {
            self.dark
        }
    }
    /// Shows this theme from now on, whatever Windows uses.
    pub fn pick_theme(&mut self, index: usize) {
        self.follow = false;
        self.use_light = index == themes::LIGHT;
        if !self.use_light {
            self.dark = index;
        }
    }
    pub fn load(key: &Key) -> Self {
        let flag = |name: &str, default: bool| key.number(name).map_or(default, |v| v != 0);
        let theme = |name: &str| key.text(name).map(|t| themes::saved(&t));
        let mut s = Self::default();
        if let Some(theme) = theme("Theme") {
            s.pick_theme(theme);
        }
        s.follow = flag("ThemeAuto", false);
        if s.follow || s.use_light {
            s.dark = theme("ThemeDark").filter(|t| *t != themes::LIGHT).unwrap_or(s.dark);
        }
        s.alerts = flag("BatteryAlerts", true);
        s.number = key.text("TrayIconStyle").as_deref() == Some("number");
        s.lowest = flag("TrayLowestOnly", false);
        s.lang = key.text("Language").and_then(|code| Lang::from_code(&code));
        s
    }
    pub fn save(&self, key: &Key) -> bool {
        let name = |index: usize| themes::THEMES[index].name;
        let lang = match self.lang {
            Some(lang) => key.set_text("Language", lang.code()),
            None => key.delete("Language"),
        };
        lang & key.set_text("Theme", name(if self.use_light { themes::LIGHT } else { self.dark }))
            & key.set_text("ThemeDark", name(self.dark))
            & key.set_text("ThemeLight", name(themes::LIGHT))
            & key.set_number("ThemeAuto", self.follow as u32)
            & key.set_number("BatteryAlerts", self.alerts as u32)
            & key.set_text("TrayIconStyle", if self.number { "number" } else { "device" })
            & key.set_number("TrayLowestOnly", self.lowest as u32)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Startup {
    On,
    Off,
    /// The Run entry exists but Windows ignores it (switched off in Task Manager or Settings).
    Blocked,
    /// The Run entry opens a copy of Volti somewhere else.
    Elsewhere,
}

/// What Windows will really do at sign-in. `approved` is the StartupApproved value.
pub fn startup_state(run: Option<&str>, approved: Option<&[u8]>, exe: &str) -> Startup {
    let Some(line) = run.map(str::trim).filter(|l| !l.is_empty()) else {
        return Startup::Off;
    };
    let program = match line.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => line.split(" --").next().unwrap_or(line),
    };
    if program.to_lowercase() != exe.to_lowercase() {
        Startup::Elsewhere
    } else if approved.and_then(|a| a.first()).is_some_and(|b| b & 1 != 0) {
        Startup::Blocked
    } else {
        Startup::On
    }
}

pub fn startup(exe: &str) -> Startup {
    startup_state(
        Key(RUN).text(RUN_NAME).as_deref(),
        Key(APPROVED).binary(RUN_NAME).as_deref(),
        exe,
    )
}

/// Changes both places and answers whether Windows now agrees.
pub fn set_startup(on: bool, exe: &str) -> bool {
    switch(&Key(RUN), &Key(APPROVED), on, exe)
}

fn switch(run: &Key, approved: &Key, on: bool, exe: &str) -> bool {
    let done = if on {
        let mut allowed = [0; 12];
        allowed[0] = 2;
        run.set_text(RUN_NAME, &format!("\"{exe}\" --background"))
            & approved.set_binary(RUN_NAME, &allowed)
    } else {
        run.delete(RUN_NAME) & approved.delete(RUN_NAME)
    };
    let state =
        startup_state(run.text(RUN_NAME).as_deref(), approved.binary(RUN_NAME).as_deref(), exe);
    done && state == if on { Startup::On } else { Startup::Off }
}

pub fn short_name(text: &str) -> String {
    text.trim().chars().take(NAME_MAX).collect::<String>().trim_end().into()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A registry key of its own, removed at the end.
    pub struct Temp(String);
    impl Temp {
        pub fn new(name: &str) -> Self {
            Self(format!(r"Software\VoltiTest-{}-{name}", std::process::id()))
        }
        pub fn key(&self) -> Key<'_> {
            Key(&self.0)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.0).as_ptr()) };
        }
    }
    fn hash_of(id: &str) -> String {
        hash(id.as_bytes())
    }

    #[test]
    fn hashes_are_those_of_the_first_version() {
        assert_eq!(
            hash_of("mouse"),
            "47C5C28CAE2574CDF5A194FE7717DE68F8276F4BF83E653830925056AEB32A48"
        );
        assert_eq!(
            hash_of("headset"),
            "DF31CE5AAB9E6548DCE8C6E6EE47FDC5C6D1836DD85359C08E8798A5507610B4"
        );
    }

    #[test]
    fn settings_round_trip() {
        let t = Temp::new("round");
        assert_eq!(Settings::load(&t.key()), Settings::default());
        for (dark, use_light, follow) in [(1, true, true), (2, true, false), (3, false, true)] {
            let s = Settings {
                dark,
                use_light,
                follow,
                alerts: false,
                number: true,
                lowest: true,
                lang: Some(Lang::Zh),
            };
            assert!(s.save(&t.key()));
            assert_eq!(Settings::load(&t.key()), s);
        }
        assert!(Settings::default().save(&t.key()));
        assert_eq!(Settings::load(&t.key()), Settings::default());
    }

    #[test]
    fn what_was_chosen_in_the_first_version_carries_over() {
        let t = Temp::new("old");
        let k = t.key();
        for (name, value) in [
            ("Theme", "Dracula"),
            ("TrayIconStyle", "ring"),
            ("Language", "pt-BR"),
            ("Layout", "board"),
        ] {
            k.set_text(name, value);
        }
        for (name, value) in
            [("0Low", 25), ("0Critical", 20), ("1Critical", 10), ("BatteryAlerts", 0)]
        {
            k.set_number(name, value);
        }
        let s = Settings::load(&k);
        assert_eq!(themes::THEMES[s.theme(true)].name, "Dracula");
        assert_eq!((s.alerts, s.number, s.lang), (false, false, Some(Lang::Pt)));

        let keyboard = r"receiver:\\?\HID#VID_046D&PID_C547#HIDPP01-KEYBOARD";
        k.set_text(
            &format!("AliasTray{}", hash_of("mouse")),
            "  Mouse da mesa com um nome comprido ",
        );
        k.set_number(&format!("LimitTray{}Low", hash_of(keyboard)), 35);
        k.set_number(&format!("Tray{}", hash_of(keyboard)), 0);
        let load = |id: &str| Prefs::load(&k, id, &hash_of(id));
        assert_eq!(
            (load("mouse").limit, load("mouse").name.as_str()),
            (25, "Mouse da mesa com um nom")
        );
        assert_eq!(load("headset"), Prefs::default());
        assert_eq!(load(keyboard), Prefs { limit: 35, tray: false, name: String::new() });
    }

    #[test]
    fn preferences_of_a_device_round_trip() {
        let t = Temp::new("device");
        for id in ["mouse", "headset", "xinput:1"] {
            let prefs = Prefs { limit: 33, tray: false, name: "Fone é ótimo".into() };
            assert!(prefs.save(&t.key(), id, &hash_of(id)));
            assert_eq!(Prefs::load(&t.key(), id, &hash_of(id)), prefs);
            assert!(Prefs::default().save(&t.key(), id, &hash_of(id)));
            assert_eq!(Prefs::load(&t.key(), id, &hash_of(id)), Prefs::default());
        }
    }

    #[test]
    fn damaged_settings_fall_back() {
        let t = Temp::new("damaged");
        let k = t.key();
        k.set_number("ThemeAuto", 1);
        k.set_text("ThemeDark", "White"); // the light theme in the dark slot
        k.set_text("Language", "xx");
        k.set_number("0Low", 900);
        k.set_number("1Low", 0);
        let s = Settings::load(&k);
        assert_eq!((s.dark, s.lang), (themes::DARK, None));
        assert_eq!(Prefs::load(&k, "mouse", "A").limit, LIMIT_MAX);
        assert_eq!(Prefs::load(&k, "headset", "B").limit, LIMIT_MIN);
    }

    #[test]
    fn following_windows_keeps_the_dark_theme_of_the_first_version() {
        let t = Temp::new("follow");
        let k = t.key();
        k.set_text("Theme", "Solarized Light");
        k.set_number("ThemeAuto", 1);
        k.set_text("ThemeDark", "Gruvbox");
        k.set_text("ThemeLight", "Solarized Light");
        let s = Settings::load(&k);
        let name = |light| themes::THEMES[s.theme(light)].name;
        assert_eq!((name(false), name(true)), ("Gruvbox", "White"));
    }

    #[test]
    fn picking_a_theme_stops_following_windows() {
        let mut s = Settings { follow: true, ..Settings::default() };
        s.pick_theme(themes::find("Gruvbox").unwrap());
        assert!(!s.follow);
        assert_eq!(themes::THEMES[s.theme(true)].name, "Gruvbox");
    }

    #[test]
    fn theme_choice() {
        let mut s = Settings::default();
        let (dark, light) = (themes::find("Copper").unwrap(), themes::LIGHT);
        s.pick_theme(dark);
        assert_eq!(s.theme(false), dark);
        assert_eq!(s.theme(true), dark, "without following Windows the chosen one counts");
        s.pick_theme(light);
        assert_eq!(s.theme(false), light);
        s.follow = true;
        assert_eq!(s.theme(false), dark);
        assert_eq!(s.theme(true), light);
    }

    const EXE: &str = r"C:\Users\x\Programs\Volti\Volti.exe";
    const LINE: &str = r#""C:\Users\x\Programs\Volti\Volti.exe" --background"#;

    #[test]
    fn startup_tells_the_truth() {
        assert_eq!(startup_state(None, None, EXE), Startup::Off);
        assert_eq!(startup_state(None, Some(&[2, 0, 0]), EXE), Startup::Off);
        assert_eq!(startup_state(Some(LINE), None, EXE), Startup::On);
        assert_eq!(startup_state(Some(LINE), Some(&[2, 0, 0, 0]), EXE), Startup::On);
        assert_eq!(startup_state(Some(LINE), Some(&[6, 0, 0, 0]), EXE), Startup::On);
        assert_eq!(startup_state(Some(LINE), Some(&[]), EXE), Startup::On);
        // Switched off in Task Manager: an odd number and the date.
        let off = [3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(startup_state(Some(LINE), Some(&off), EXE), Startup::Blocked);
        assert_eq!(startup_state(Some(LINE), Some(&[7]), EXE), Startup::Blocked);
    }

    #[test]
    fn startup_notices_another_copy() {
        let other = r#""C:\Downloads\Volti.exe" --background"#;
        assert_eq!(startup_state(Some(other), None, EXE), Startup::Elsewhere);
        let shout = LINE.to_uppercase();
        assert_eq!(startup_state(Some(&shout), None, EXE), Startup::On);
        // A longer path that merely starts the same is another program.
        let longer = r#""C:\Users\x\Programs\Volti\Volti.exe.bak" --background"#;
        assert_eq!(startup_state(Some(longer), None, EXE), Startup::Elsewhere);
    }

    #[test]
    fn switching_startup_fixes_both_places() {
        // Uses the real function against throwaway keys.
        let (run, approved) = (Temp::new("run"), Temp::new("approved"));
        run.key().set_text(RUN_NAME, LINE);
        approved.key().set_binary(RUN_NAME, &[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(switch(&run.key(), &approved.key(), true, EXE));
        assert_eq!(run.key().text(RUN_NAME).as_deref(), Some(LINE));
        assert_eq!(approved.key().binary(RUN_NAME).unwrap()[0], 2);
        assert!(switch(&run.key(), &approved.key(), false, EXE));
        assert_eq!(run.key().text(RUN_NAME), None);
        assert_eq!(approved.key().binary(RUN_NAME), None);
        assert!(switch(&run.key(), &approved.key(), false, EXE), "already off");
        assert!(switch(&run.key(), &approved.key(), true, EXE));
    }
}
