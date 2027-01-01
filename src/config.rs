//! The settings, and where things are kept.
use crate::draw::motion::{Motion, Speed, Style};
use crate::draw::signs::Set;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// `~/.config/hyprisle/config.toml`. What is not in it is as it is here.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The code of a language, such as "de"; that of the desktop if empty.
    pub language: String,
    /// What the greeting calls somebody.
    pub name: String,
    /// "springy" or "calm".
    pub style: String,
    /// "relaxed", "normal" or "snappy".
    pub speed: String,
    /// `false`: everything arrives at once.
    pub animations: bool,
    /// How much body the glass has, from 0.3 to 0.95.
    pub glass: f32,
    /// Black instead of coloured glass, in a dark theme: on an OLED screen those pixels are off.
    pub black: bool,
    /// How dark the shadows are and how round the corners, in percent.
    pub shadows: i32,
    pub corners: i32,
    /// The thin line around the glass: "off", "normal" or "clear".
    pub border: String,
    /// `#rrggbb`; that of the theme if empty.
    pub accent: String,
    /// How the signs in the strip are drawn: "line", "solid", "two-tone", "live" or "badge"; and the battery, if that is to be different.
    pub icons: String,
    pub battery_icon: String,
    /// The icons of programs grow under the pointer, and hop when one is opened.
    pub magnify: bool,
    pub hop: bool,
    /// A font family; the best one that is installed if empty.
    pub font: String,
    /// A clock with 24 hours.
    pub h24: bool,
    /// "monday", "sunday" or "saturday".
    pub week_starts: String,
    /// The pills, from left to right: "start", "apps", "cpu", "memory", "pill", "extras" and "status".
    pub order: Vec<String>,
    /// What the pill at the right shows, unless it is not in this list.
    pub status: Vec<String>,
    /// Only what is on the bar of Omarchy too, and in its order.
    pub same_bar: bool,
    /// Only a ring and a number for the processor and the memory.
    pub compact: bool,
    /// Units between two pills.
    pub gap: i32,
    /// When the strip leaves by itself: "never", "filled" (a window fills the screen), "windows" (there is one) or "always".
    pub hide: String,
    /// What stays at the edge meanwhile: a line that fades out ("fade"), one that stays ("stay"), or nothing ("off").
    pub line: String,
    /// How long that line is there before it fades out, in seconds.
    pub line_seconds: i32,
    /// How long the pointer has to be at the edge until the strip comes back, in milliseconds.
    pub touch: i32,
    /// The edge also calls the strip over a film or a game.
    pub over_film: bool,
    /// The strip moves by a pixel or two every few minutes, so that nothing burns into an OLED screen.
    pub shift: bool,
    /// Dim it after so many minutes without a key or the pointer; 0: never.
    pub dim: i32,
    /// Hide the bar of Omarchy while Hyprisle runs. It comes back when Hyprisle ends, however it ends.
    pub replace_bar: bool,
    /// Switch the dock of Omarchy off while Hyprisle runs. It comes back in the same way.
    pub replace_dock: bool,
    /// Show the notifications, instead of Omarchy.
    pub notifications: bool,
    /// Keep those that can wait to itself while a film or a game covers the screen.
    pub film_quiet: bool,
    /// Open what was copied here, instead of the window of Omarchy.
    pub clipboard: bool,
    /// Open the menu of Omarchy here, instead of its own window.
    pub menu: bool,
    /// Alt+Tab shows live pictures of all windows, instead of only going to the next one.
    pub switcher: bool,
    /// So many workspaces are always there.
    pub workspaces: i64,
    /// Show the title of the window in use when there is nothing else to say.
    pub title: bool,
    /// And without a title: "greeting", "date" or "dot".
    pub rest: String,
    /// The song that plays, and what comes next in the calendar.
    pub music: bool,
    pub events: bool,
    pub fahrenheit: bool,
    /// Keep windows from going under the pills.
    pub reserve: bool,
    /// Units between the pills and the edge of the screen; below 0: as many as Hyprland leaves around windows.
    pub margin: i32,
    /// Show changes of the volume and the brightness.
    pub volume: bool,
    pub brightness: bool,
    /// What comes out of the middle pill for a few seconds when it has just happened.
    pub moments: Vec<String>,
    /// Bars that dance to the music.
    pub wave: bool,
    pub focus_minutes: u32,
    /// The buttons for timers, in minutes.
    pub timers: Vec<u32>,
    /// A sound when a timer ends.
    pub sound: bool,
    /// New versions: "install" them, only "tell", or "off".
    pub updates: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            language: String::new(),
            name: String::new(),
            style: "springy".into(),
            speed: "normal".into(),
            animations: true,
            glass: 0.72,
            black: false,
            shadows: 100,
            corners: 100,
            border: "normal".into(),
            accent: String::new(),
            icons: "live".into(),
            battery_icon: String::new(),
            magnify: true,
            hop: true,
            font: String::new(),
            h24: true,
            week_starts: "monday".into(),
            order: ["start", "apps", "cpu", "memory", "pill", "extras", "status"].map(String::from).into(),
            status: STATUS.map(String::from).into(),
            same_bar: true,
            compact: false,
            gap: 8,
            hide: "filled".into(),
            line: "fade".into(),
            line_seconds: 2,
            touch: 150,
            over_film: true,
            shift: true,
            dim: 2,
            replace_bar: true,
            replace_dock: true,
            notifications: true,
            film_quiet: true,
            clipboard: true,
            menu: true,
            switcher: true,
            workspaces: 5,
            title: true,
            rest: "greeting".into(),
            music: true,
            events: true,
            fahrenheit: false,
            reserve: true,
            margin: -1,
            volume: true,
            brightness: true,
            moments: MOMENTS.map(String::from).into(),
            wave: true,
            focus_minutes: 25,
            timers: vec![5, 10],
            sound: true,
            updates: "install".into(),
        }
    }
}

impl Config {
    /// The settings, and what is wrong with the file if it cannot be read.
    pub fn load() -> (Config, Option<String>) {
        match std::fs::read_to_string(file()) {
            Ok(t) => match toml::from_str(&t) {
                Ok(c) => (c, None),
                Err(e) => (Config::default(), Some(e.to_string())),
            },
            Err(_) => (Config::default(), None),
        }
    }
    /// The same with one setting changed, unless that makes no sense.
    pub fn with(&self, key: &str, value: &toml::Value) -> Option<Config> {
        let mut all = toml::Table::try_from(self).ok()?;
        *all.get_mut(key)? = value.clone();
        all.try_into().ok()
    }
    /// What differs from this one in another, as it is there.
    pub fn changes(&self, to: &Config) -> Vec<(&'static str, toml::Value)> {
        let (Ok(a), Ok(b)) = (toml::Table::try_from(self), toml::Table::try_from(to)) else { return vec![] };
        KEYS.iter().filter(|k| a.get(**k) != b.get(**k)).filter_map(|k| Some((*k, b.get(*k)?.clone()))).collect()
    }
    /// The list with this in it, or without. They are in the order of `STATUS`, whatever is in the file.
    pub fn status_with(&self, what: &str, on: bool) -> toml::Value {
        switched(&STATUS, &self.status, what, on)
    }
    pub fn moments_with(&self, what: &str, on: bool) -> toml::Value {
        switched(&MOMENTS, &self.moments, what, on)
    }
    /// Is there anything that Omarchy should not show in its own display?
    pub fn levels(&self) -> bool {
        self.volume || self.brightness || self.tells("microphone")
    }
    /// Does it come out of the middle when this happens?
    pub fn tells(&self, what: &str) -> bool {
        self.moments.iter().any(|m| m == what)
    }
    pub fn shows(&self, what: &str) -> bool {
        self.status.iter().any(|s| s == what)
    }
    /// How the signs are drawn, and the battery.
    pub fn signs(&self) -> Set {
        Set::of(&self.icons)
    }
    pub fn battery_signs(&self) -> Set {
        Set::of(if self.battery_icon.is_empty() { &self.icons } else { &self.battery_icon })
    }
    /// How far a slider for this setting is, from 0 to 1.
    pub fn amount(&self, key: &str) -> f32 {
        let Some((_, from, to, _)) = AMOUNTS.iter().find(|a| a.0 == key) else { return 0.0 };
        let now = toml::Table::try_from(self).ok().and_then(|t| t.get(key).and_then(|v| v.as_float().or(v.as_integer().map(|n| n as f64))));
        ((now.unwrap_or(0.0) as f32 - from) / (to - from)).clamp(0.0, 1.0)
    }
    /// And what the setting is there, in full steps.
    pub fn at(key: &str, v: f32) -> toml::Value {
        let Some((_, from, to, step)) = AMOUNTS.iter().find(|a| a.0 == key) else { return 0.into() };
        let n = ((from + v * (to - from)) / step).round();
        // Hundredths stay hundredths in the file.
        if *step < 1.0 {
            ((n as f64) / (1.0 / *step as f64).round()).into()
        } else {
            ((n * step) as i64).into()
        }
    }
    pub fn motion(&self) -> Motion {
        Motion {
            style: if self.style == "calm" { Style::Calm } else { Style::Springy },
            speed: match self.speed.as_str() {
                "relaxed" => Speed::Relaxed,
                "snappy" => Speed::Snappy,
                _ => Speed::Normal,
            },
            reduced: !self.animations,
        }
    }
}

fn switched(all: &[&str], now: &[String], what: &str, on: bool) -> toml::Value {
    all.iter().filter(|s| if **s == what { on } else { now.iter().any(|n| n == *s) }).map(|s| toml::Value::from(*s)).collect::<Vec<_>>().into()
}

/// What can come out of the middle pill for a few seconds.
pub const MOMENTS: [&str; 10] = ["song", "headphones", "charger", "timer", "microphone", "recording", "keyboard", "calendar", "wifi", "copied"];
/// What there is for the pill at the right, in its order.
pub const STATUS: [&str; 12] = ["weather", "keyboard", "microphone", "network", "bluetooth", "sound", "display", "battery", "percent", "quick", "date", "clock"];
/// Settings that are a number between two ends, and in which steps a slider sets them.
pub const AMOUNTS: [(&str, f32, f32, f32); 5] = [("glass", 0.3, 0.95, 0.01), ("shadows", 0.0, 100.0, 5.0), ("corners", 0.0, 100.0, 5.0), ("gap", 2.0, 20.0, 1.0), ("line_seconds", 1.0, 10.0, 1.0)];
/// All settings by their names.
pub const KEYS: [&str; 53] = [
    "language",
    "name",
    "style",
    "speed",
    "animations",
    "glass",
    "black",
    "shadows",
    "corners",
    "border",
    "accent",
    "icons",
    "battery_icon",
    "magnify",
    "hop",
    "font",
    "h24",
    "week_starts",
    "order",
    "status",
    "same_bar",
    "compact",
    "gap",
    "hide",
    "line",
    "line_seconds",
    "touch",
    "over_film",
    "shift",
    "dim",
    "replace_bar",
    "replace_dock",
    "notifications",
    "film_quiet",
    "clipboard",
    "menu",
    "switcher",
    "workspaces",
    "title",
    "rest",
    "music",
    "events",
    "fahrenheit",
    "reserve",
    "margin",
    "volume",
    "brightness",
    "moments",
    "wave",
    "focus_minutes",
    "timers",
    "sound",
    "updates",
];

pub fn file() -> PathBuf {
    config_dir().join("config.toml")
}
/// Write one setting down. Everything else in the file stays as it is, also what somebody has noted there.
pub fn keep(key: &str, value: &toml::Value) -> std::io::Result<()> {
    let odd = |e: String| std::io::Error::new(std::io::ErrorKind::InvalidData, e);
    std::fs::create_dir_all(config_dir())?;
    // It may be a link to a folder with the settings of many programs, and should stay one.
    let file = file().canonicalize().unwrap_or_else(|_| file());
    let old = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    // It could not be read at the start either, so what is in there had no effect. It is kept beside the new one.
    let readable = toml::from_str::<Config>(&old).is_ok();
    if !readable {
        std::fs::write(file.with_extension("toml.unreadable"), &old)?;
    }
    let new = changed(if readable { &old } else { "" }, key, value).map_err(odd)?;
    let beside = file.with_extension("toml.new");
    std::fs::write(&beside, new)?;
    std::fs::rename(&beside, &file)
}
fn changed(old: &str, key: &str, value: &toml::Value) -> Result<String, String> {
    let mut all: toml_edit::DocumentMut = old.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let new: toml_edit::Value = value.to_string().parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    match all.get_mut(key).and_then(|i| i.as_value_mut()) {
        Some(v) => {
            // With the spaces and the note behind it.
            let around = v.decor().clone();
            *v = new;
            *v.decor_mut() = around;
        }
        None => all[key] = toml_edit::value(new),
    }
    Ok(all.to_string())
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
fn base(var: &str, usual: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(usual))
}
pub fn config_dir() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("hyprisle")
}
/// To-dos, events and the timer.
pub fn data_dir() -> PathBuf {
    base("XDG_DATA_HOME", ".local/share").join("hyprisle")
}
/// What we have to remember about the desktop.
pub fn state_dir() -> PathBuf {
    base("XDG_STATE_HOME", ".local/state").join("hyprisle")
}
/// Where Omarchy keeps the theme that is on.
pub fn theme_dir() -> PathBuf {
    base("XDG_STATE_HOME", ".local/state").join("omarchy/current")
}
pub fn socket() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("hyprisle.sock")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_file_may_say_only_what_is_different() {
        let c: Config = toml::from_str("style = \"calm\"\nmargin = 2").unwrap();
        assert_eq!(c, Config { style: "calm".into(), margin: 2, ..Default::default() });
        assert!(toml::from_str::<Config>("stile = \"calm\"").is_err(), "a slip is reported");
    }
    #[test]
    fn every_setting_has_its_name_in_the_list() {
        let all = toml::Table::try_from(Config::default()).unwrap();
        assert!(all.len() == KEYS.len() && KEYS.iter().all(|k| all.contains_key(*k)));
    }
    #[test]
    fn one_setting_changes_and_the_rest_stays() {
        let old = "# mine\nh24 = true   # like at home\norder = [\n  \"cpu\",\n]\n";
        let new = changed(old, "h24", &false.into()).unwrap();
        assert_eq!(new, old.replace("true ", "false "));
        let new = changed(&new, "margin", &8.into()).unwrap();
        assert_eq!(new, old.replace("true ", "false ") + "margin = 8\n");
        let new = changed("", "timers", &toml::Value::try_from([5, 10]).unwrap()).unwrap();
        assert_eq!(toml::from_str::<Config>(&new).unwrap(), Config::default());
    }
    #[test]
    fn changes_must_make_sense() {
        let c = Config::default();
        let calm = c.with("style", &"calm".into()).unwrap();
        assert_eq!(calm, Config { style: "calm".into(), ..Default::default() });
        assert_eq!(calm.changes(&c), [("style", "springy".into())]);
        assert!(c.with("style", &5.into()).is_none() && c.with("stile", &"calm".into()).is_none());
    }
    #[test]
    fn the_example_says_what_is_built_in() {
        assert_eq!(toml::from_str::<Config>(include_str!("../packaging/config.example.toml")).unwrap(), Config::default());
    }
}
