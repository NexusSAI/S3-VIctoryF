//! Key and pad remapping, read once from `victory-input.toml`.
//!
//! `VICTORY_INPUT_CONFIG` names the file, else `victory-input.toml` in the
//! working directory is used. A missing file leaves the built-in defaults (the
//! English WASD layout); a malformed file is logged and the defaults are used.
//! The keyboard table drives the stand-in pad the title sees while no real pad
//! is connected; the gamepad table maps the host's XInput buttons onto the
//! buttons the title reads.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;

use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};

/// The stand-in pad's buttons and the bit the title reads for each.
const BUTTONS: [(&str, u32); 14] = [
    ("menu", MENU),
    ("view", VIEW),
    ("a", A),
    ("b", B),
    ("x", X),
    ("y", Y),
    ("up", UP),
    ("down", DOWN),
    ("left", LEFT),
    ("right", RIGHT),
    ("left_shoulder", LEFT_SHOULDER),
    ("right_shoulder", RIGHT_SHOULDER),
    ("left_stick", LEFT_STICK),
    ("right_stick", RIGHT_STICK),
];

/// Actions that are not buttons: the triggers and the eight stick directions.
const AXES: [&str; 10] = [
    "left_trigger",
    "right_trigger",
    "left_up",
    "left_down",
    "left_left",
    "left_right",
    "right_up",
    "right_down",
    "right_left",
    "right_right",
];

/// The English layout: WASD on the left stick, as it always was.
const WASD: [(&str, u8); 24] = [
    ("menu", 0x1B),
    ("view", 0x09),
    ("a", 0x0D),
    ("b", 0x08),
    ("x", b'X'),
    ("y", b'Y'),
    ("up", 0x26),
    ("down", 0x28),
    ("left", 0x25),
    ("right", 0x27),
    ("left_shoulder", b'Q'),
    ("right_shoulder", b'E'),
    ("left_stick", b'F'),
    ("right_stick", b'H'),
    ("left_trigger", b'Z'),
    ("right_trigger", b'C'),
    ("left_up", b'W'),
    ("left_down", b'S'),
    ("left_left", b'A'),
    ("left_right", b'D'),
    ("right_up", b'I'),
    ("right_down", b'K'),
    ("right_left", b'J'),
    ("right_right", b'L'),
];

/// The French layout: ZQSD on the left stick. Z and Q move, so the left
/// shoulder and the left trigger take the keys they leave free.
const AZERTY: [(&str, u8); 4] = [
    ("left_up", b'Z'),
    ("left_left", b'Q'),
    ("left_shoulder", b'A'),
    ("left_trigger", b'W'),
];

/// The host buttons `[gamepad.buttons]` may name.
const HOST_BUTTONS: [&str; 14] = [
    "start",
    "back",
    "a",
    "b",
    "x",
    "y",
    "dpad_up",
    "dpad_down",
    "dpad_left",
    "dpad_right",
    "left_shoulder",
    "right_shoulder",
    "left_stick",
    "right_stick",
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Preset {
    Wasd,
    Azerty,
}

impl Preset {
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "wasd" | "english" | "qwerty" => Some(Self::Wasd),
            "azerty" | "fr" | "french" | "zqsd" | "qzsd" => Some(Self::Azerty),
            _ => None,
        }
    }
}

/// A key name to a virtual key; `None` for `none`/an empty name.
pub(super) fn parse_key(name: &str) -> Result<Option<u8>, String> {
    let name = name.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    let upper = name.to_ascii_uppercase();
    let vk = match upper.as_str() {
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "TAB" => 0x09,
        "BACK" | "BACKSPACE" => 0x08,
        "SPACE" => 0x20,
        "UP" | "ARROWUP" => 0x26,
        "DOWN" | "ARROWDOWN" => 0x28,
        "LEFT" | "ARROWLEFT" => 0x25,
        "RIGHT" | "ARROWRIGHT" => 0x27,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PRIOR" => 0x21,
        "PAGEDOWN" | "NEXT" => 0x22,
        "INSERT" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        _ => {
            let bytes = name.as_bytes();
            if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
                bytes[0].to_ascii_uppercase()
            } else if let Some(number) = upper.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) {
                if (1..=24).contains(&number) {
                    0x70 + number - 1
                } else {
                    return Err(format!("unknown key `{name}`"));
                }
            } else {
                return Err(format!("unknown key `{name}`"));
            }
        }
    };
    Ok(Some(vk))
}

/// The canonical action name a settings file uses, if it is one.
fn action(name: &str) -> Option<&'static str> {
    let name = name.trim();
    BUTTONS
        .iter()
        .find(|(action, _)| action.eq_ignore_ascii_case(name))
        .map(|(action, _)| *action)
        .or_else(|| AXES.iter().find(|action| action.eq_ignore_ascii_case(name)).copied())
}

/// The bit the title reads for a button action.
pub(super) fn title_button(name: &str) -> Option<u32> {
    let name = action(name)?;
    BUTTONS.iter().find(|(action, _)| *action == name).map(|&(_, bit)| bit)
}

/// The keyboard's stand-in pad.
pub(super) struct KeyboardMap {
    bindings: BTreeMap<&'static str, u8>,
}

impl KeyboardMap {
    fn defaults(preset: Preset) -> Self {
        let mut bindings: BTreeMap<&'static str, u8> = WASD.into_iter().collect();
        if preset == Preset::Azerty {
            for (action, key) in AZERTY {
                bindings.insert(action, key);
            }
        }
        Self { bindings }
    }

    fn set(&mut self, name: &str, key: &str, path: &Path) {
        let Some(name) = action(name) else {
            tracing::warn!(file = %path.display(), action = name, "victory-input: no such action");
            return;
        };
        match parse_key(key) {
            Ok(Some(vk)) => {
                self.bindings.insert(name, vk);
            }
            Ok(None) => {
                self.bindings.remove(name);
            }
            Err(error) => {
                tracing::warn!(file = %path.display(), %error, "victory-input: key not understood");
            }
        }
    }

    fn on(&self, keys: &[KeyState], action: &str) -> f32 {
        self.bindings
            .get(action)
            .is_some_and(|vk| keys.iter().any(|k| k.virtual_key == *vk)) as u8 as f32
    }

    /// The buttons a held virtual key presses (a key may be bound twice).
    pub(super) fn buttons_for(&self, vk: u8) -> u32 {
        BUTTONS
            .iter()
            .filter(|(action, _)| self.bindings.get(*action) == Some(&vk))
            .fold(0, |all, &(_, bit)| all | bit)
    }

    pub(super) fn pad(&self, keys: &[KeyState]) -> PadState {
        PadState {
            buttons: BUTTONS
                .iter()
                .filter(|(action, _)| self.on(keys, action) != 0.0)
                .fold(0, |all, &(_, bit)| all | bit),
            left_trigger: self.on(keys, "left_trigger"),
            right_trigger: self.on(keys, "right_trigger"),
            left_x: self.on(keys, "left_right") - self.on(keys, "left_left"),
            left_y: self.on(keys, "left_up") - self.on(keys, "left_down"),
            right_x: self.on(keys, "right_right") - self.on(keys, "right_left"),
            right_y: self.on(keys, "right_up") - self.on(keys, "right_down"),
        }
    }
}

/// How host XInput buttons and axes reach the title.
pub(super) struct GamepadMap {
    /// Host button name -> title action; `None` lets the button do nothing.
    pub(super) targets: BTreeMap<&'static str, Option<&'static str>>,
    pub(super) swap_sticks: bool,
    pub(super) swap_triggers: bool,
    pub(super) invert_left_x: bool,
    pub(super) invert_left_y: bool,
    pub(super) invert_right_x: bool,
    pub(super) invert_right_y: bool,
}

impl GamepadMap {
    fn defaults() -> Self {
        Self {
            targets: HOST_BUTTONS.iter().map(|&name| (name, default_target(name))).collect(),
            swap_sticks: false,
            swap_triggers: false,
            invert_left_x: false,
            invert_left_y: false,
            invert_right_x: false,
            invert_right_y: false,
        }
    }

    fn set(&mut self, host: &str, target: &str, path: &Path) {
        let host = host.trim();
        let Some(host) = HOST_BUTTONS.iter().find(|name| name.eq_ignore_ascii_case(host)).copied()
        else {
            tracing::warn!(file = %path.display(), button = host, "victory-input: no such host button");
            return;
        };
        let target = target.trim();
        let target = if target.is_empty() || target.eq_ignore_ascii_case("none") {
            None
        } else {
            match action(target) {
                Some(action) => Some(action),
                None => {
                    tracing::warn!(file = %path.display(), button = host, action = target, "victory-input: no such title button");
                    return;
                }
            }
        };
        self.targets.insert(host, target);
    }
}

/// The default title action of a host button.
fn default_target(host: &str) -> Option<&'static str> {
    Some(match host {
        "start" => "menu",
        "back" => "view",
        "a" => "a",
        "b" => "b",
        "x" => "x",
        "y" => "y",
        "dpad_up" => "up",
        "dpad_down" => "down",
        "dpad_left" => "left",
        "dpad_right" => "right",
        "left_shoulder" => "left_shoulder",
        "right_shoulder" => "right_shoulder",
        "left_stick" => "left_stick",
        "right_stick" => "right_stick",
        _ => return None,
    })
}

pub(super) struct KeyMap {
    pub(super) keyboard: KeyboardMap,
    pub(super) gamepad: GamepadMap,
}

impl KeyMap {
    fn defaults() -> Self {
        Self {
            keyboard: KeyboardMap::defaults(Preset::Wasd),
            gamepad: GamepadMap::defaults(),
        }
    }

    fn load() -> Self {
        let path = std::env::var_os("VICTORY_INPUT_CONFIG")
            .map_or_else(|| PathBuf::from("victory-input.toml"), PathBuf::from);
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<FileConfig>(&text) {
                Ok(file) => Self::from_file(file, &path),
                Err(error) => {
                    tracing::warn!(file = %path.display(), %error, "victory-input: cannot parse this file; using the defaults");
                    Self::defaults()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                tracing::info!(file = %path.display(), "victory-input: no such file; using the defaults");
                Self::defaults()
            }
            Err(error) => {
                tracing::warn!(file = %path.display(), %error, "victory-input: cannot read this file; using the defaults");
                Self::defaults()
            }
        }
    }

    fn from_file(file: FileConfig, path: &Path) -> Self {
        let preset = match file.preset.as_deref() {
            None => Preset::Wasd,
            Some(name) => Preset::parse(name).unwrap_or_else(|| {
                tracing::warn!(file = %path.display(), preset = name, "victory-input: no such preset; using wasd");
                Preset::Wasd
            }),
        };
        let mut map = Self {
            keyboard: KeyboardMap::defaults(preset),
            gamepad: GamepadMap::defaults(),
        };
        for (name, key) in &file.keyboard.buttons {
            map.keyboard.set(name, key, path);
        }
        for (side, key) in &file.keyboard.triggers {
            let name = match side.trim() {
                "left" => "left_trigger",
                "right" => "right_trigger",
                other => {
                    tracing::warn!(file = %path.display(), trigger = other, "victory-input: no such trigger");
                    continue;
                }
            };
            map.keyboard.set(name, key, path);
        }
        for (name, key) in &file.keyboard.sticks {
            map.keyboard.set(name, key, path);
        }
        for (host, target) in &file.gamepad.buttons {
            map.gamepad.set(host, target, path);
        }
        map.gamepad.swap_sticks = file.gamepad.swap_sticks;
        map.gamepad.swap_triggers = file.gamepad.swap_triggers;
        map.gamepad.invert_left_x = file.gamepad.invert_left_x;
        map.gamepad.invert_left_y = file.gamepad.invert_left_y;
        map.gamepad.invert_right_x = file.gamepad.invert_right_x;
        map.gamepad.invert_right_y = file.gamepad.invert_right_y;
        tracing::info!(file = %path.display(), preset = ?preset, "victory-input: remapping read");
        map
    }
}

pub(super) fn keymap() -> &'static KeyMap {
    static MAP: LazyLock<KeyMap> = LazyLock::new(KeyMap::load);
    &MAP
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileConfig {
    preset: Option<String>,
    keyboard: FileKeyboard,
    gamepad: FileGamepad,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileKeyboard {
    buttons: BTreeMap<String, String>,
    triggers: BTreeMap<String, String>,
    sticks: BTreeMap<String, String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileGamepad {
    buttons: BTreeMap<String, String>,
    swap_sticks: bool,
    swap_triggers: bool,
    invert_left_x: bool,
    invert_left_y: bool,
    invert_right_x: bool,
    invert_right_y: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(vk: u8) -> Vec<KeyState> {
        vec![KeyState { virtual_key: vk, ..Default::default() }]
    }

    #[test]
    fn wasd_and_azerty_move_the_left_stick_differently() {
        let wasd = KeyboardMap::defaults(Preset::Wasd);
        assert_eq!(wasd.pad(&keys(b'W')).left_y, 1.0);
        assert_eq!(wasd.pad(&keys(b'A')).left_x, -1.0);
        let azerty = KeyboardMap::defaults(Preset::Azerty);
        assert_eq!(azerty.pad(&keys(b'Z')).left_y, 1.0);
        assert_eq!(azerty.pad(&keys(b'Q')).left_x, -1.0);
        assert_eq!(azerty.pad(&keys(b'A')).buttons, LEFT_SHOULDER);
        // The right stick and the right trigger do not move.
        assert_eq!(azerty.pad(&keys(b'I')).right_y, 1.0);
        assert_eq!(azerty.pad(&keys(b'C')).right_trigger, 1.0);
    }

    #[test]
    fn a_file_can_rebind_and_disable_actions() {
        let file: FileConfig = toml::from_str(
            r#"
preset = "wasd"
[keyboard.sticks]
left_up = "ArrowUp"
left_down = "none"
[keyboard.triggers]
left = "F1"
[gamepad.buttons]
a = "b"
start = "none"
"#,
        )
        .unwrap();
        let map = KeyMap::from_file(file, Path::new("test.toml"));
        assert_eq!(map.keyboard.pad(&keys(0x26)).left_y, 1.0);
        assert_eq!(map.keyboard.pad(&keys(b'S')).left_y, 0.0);
        assert_eq!(map.keyboard.pad(&keys(0x70)).left_trigger, 1.0);
        assert_eq!(map.gamepad.targets["a"], Some("b"));
        assert_eq!(map.gamepad.targets["start"], None);
        assert_eq!(map.gamepad.targets["b"], Some("b"));
    }

    #[test]
    fn unknown_names_are_reported_and_leave_the_defaults() {
        let file: FileConfig = toml::from_str(
            r#"
[keyboard.buttons]
menu = "NoSuchKey"
[gamepad.buttons]
a = "NoSuchButton"
"#,
        )
        .unwrap();
        let map = KeyMap::from_file(file, Path::new("test.toml"));
        assert_eq!(map.keyboard.pad(&keys(0x1B)).buttons, MENU);
        assert_eq!(map.gamepad.targets["a"], Some("a"));
    }
}
