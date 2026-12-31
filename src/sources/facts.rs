//! What a panel has to know beyond what announces itself: the displays, the battery in detail, the network in detail and the second
//! graphics card. It is asked for when such a panel opens, while it is open, and after something was changed.
use super::run;
use super::{thread, Msg, Post};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Screens,
    Cell,
    Link,
    Card,
    /// Do this first, then look.
    Do(Vec<String>, Box<Ask>),
}
#[derive(Clone, Debug)]
pub enum Fact {
    /// The displays, and how large text is.
    Screens(Vec<Screen>, i64),
    Cell(Cell),
    Link(Link),
    Card(Option<Card>),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub name: String,
    pub title: String,
    /// It belongs to the computer itself.
    pub own: bool,
    pub focused: bool,
    pub size: (i64, i64),
    pub rate: f64,
    pub scale: f64,
    /// Quarter turns.
    pub turn: i64,
    /// What else it can do at this size, from the fastest on.
    pub rates: Vec<f64>,
}
impl Screen {
    /// The scales that Hyprland takes: the picture has to consist of whole points.
    pub fn scales(&self) -> Vec<f64> {
        let mut g = (self.size.0 * 120, self.size.1 * 120);
        while g.1 != 0 {
            g = (g.1, g.0 % g.1);
        }
        let clean = |s: f64| (((s * 120.0).round() as i64).max(1)..=g.0).find(|k| g.0 % k == 0).map(|k| k as f64 / 120.0);
        // Below this there is no room for a window any more.
        let fits = |s: &f64| self.size.0.min(self.size.1) as f64 / s >= 480.0;
        let mut all: Vec<f64> = [1.0, 1.25, 1.6, 2.0, 3.0, 4.0].into_iter().filter_map(clean).filter(fits).chain([self.scale]).collect();
        all.sort_by(f64::total_cmp);
        all.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        all
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    /// As Omarchy writes them, with their units.
    pub rate: String,
    pub size: String,
    pub health: String,
    pub holding: bool,
    /// Where charging stops, and whether it does: "on", "off", or "once" for a single full charge. Without a word: it cannot.
    pub limit: Option<i64>,
    pub limits: String,
    /// The last 24 hours: how full it was, and whether it was on the mains for most of the hour.
    pub hours: Vec<Option<(f32, bool)>>,
    /// Seconds with the screen on, and how many percent were used in these hours.
    pub screen: i64,
    pub used: i64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub ip: String,
    pub gateway: String,
    pub speed: String,
    /// Milliseconds to the router, and to the internet.
    pub near: Option<f64>,
    pub far: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    /// `None`: it sleeps. Asking how busy it is would wake it up.
    pub busy: Option<(f32, f32)>,
    /// How much of its memory is used, and how much there is.
    pub memory: Option<(u64, u64)>,
}

fn home(rest: &str) -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest)
}
pub fn watch(post: Post) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    thread("facts", move || {
        while let Ok(first) = rx.recv() {
            let mut all = vec![first];
            while let Ok(a) = rx.try_recv() {
                // Twice the same question has one answer.
                if !all.contains(&a) {
                    all.push(a);
                }
            }
            for a in all {
                let look = match a {
                    Ask::Do(words, then) => {
                        if run::ask(&words.iter().map(String::as_str).collect::<Vec<_>>()).is_none() {
                            eprintln!("hyprisle: {} did not work", words.first().map_or("", String::as_str));
                        }
                        *then
                    }
                    a => a,
                };
                let fact = match look {
                    Ask::Cell => Fact::Cell(cell(&run::ask(&["omarchy-battery-status", "--shell"]).unwrap_or_default(), &usage(), now())),
                    Ask::Link => Fact::Link(link(&run::ask(&["omarchy-network-status", "--verbose"]).unwrap_or_default())),
                    Ask::Card => Fact::Card(card()),
                    _ => Fact::Screens(
                        screens(&run::ask(&["hyprctl", "monitors", "-j"]).unwrap_or_default()),
                        text_size(&std::fs::read_to_string(home(".config/omarchy/shell.toml")).unwrap_or_default()),
                    ),
                };
                if post.send(Msg::Fact(fact)).is_err() {
                    return;
                }
            }
        }
    });
    tx
}
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
fn screens(t: &str) -> Vec<Screen> {
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    let one = |m: &Value| {
        let text = |k: &str| m[k].as_str().unwrap_or("").trim().to_string();
        let size = (m["width"].as_i64()?, m["height"].as_i64()?);
        let name = text("name");
        // These names go into commands.
        name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)).then_some(())?;
        let start = format!("{}x{}@", size.0, size.1);
        let mut rates: Vec<f64> = m["availableModes"].as_array().into_iter().flatten().filter_map(|m| m.as_str()?.strip_prefix(&start)?.strip_suffix("Hz")?.parse().ok()).collect();
        rates.sort_by(|a, b| b.total_cmp(a));
        rates.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        Some(Screen {
            own: ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p)),
            title: if text("model").is_empty() { name.clone() } else { text("model") },
            name,
            focused: m["focused"] == true,
            size,
            rate: m["refreshRate"].as_f64()?,
            scale: m["scale"].as_f64()?,
            turn: m["transform"].as_i64()?,
            rates,
        })
    };
    v.as_array().into_iter().flatten().filter_map(one).collect()
}
/// How large the text of Omarchy is; without a word of it in the file it has its usual size.
fn text_size(t: &str) -> i64 {
    toml::from_str::<toml::Table>(t).ok().and_then(|t| t.get("font")?.get("base-size")?.as_integer()).unwrap_or(12)
}
/// Lines of a name, a tab and a value.
fn field<'a>(t: &'a str, name: &str) -> &'a str {
    t.lines().find_map(|l| l.split_once('\t').filter(|f| f.0 == name)).map_or("", |f| f.1.trim())
}
fn usage() -> Value {
    let dir = std::env::var_os("XDG_STATE_HOME").filter(|d| !d.is_empty()).map_or_else(|| home(".local/state"), PathBuf::from);
    std::fs::read_to_string(dir.join("omarchy/battery/usage.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn cell(t: &str, usage: &Value, now: i64) -> Cell {
    let own = |k| field(t, k).to_string();
    let hour = now - now.rem_euclid(3600);
    let mut c = Cell { rate: own("rate"), size: own("size"), health: own("health"), holding: field(t, "state") == "holding", ..Default::default() };
    if field(t, "limit_supported") == "1" {
        c.limits = own("limit_state");
        c.limit = field(t, "limit_end").parse().ok().filter(|l| (1..100).contains(l));
    }
    for i in (0..24).rev() {
        let h = &usage[(hour - i * 3600).to_string()];
        c.hours.push(h["level"].as_f64().map(|l| (l as f32 / 100.0, h["plugged"].as_i64().unwrap_or(0) > 1800)));
        c.screen += h["screen"].as_i64().unwrap_or(0).min(3600);
        c.used += h["used"].as_i64().unwrap_or(0);
    }
    c
}
fn link(t: &str) -> Link {
    let own = |k| field(t, k).to_string();
    let speed = if own("bitrate").is_empty() { own("speed") } else { own("bitrate") };
    let round = |s: &str| s.split_once(' ').and_then(|(n, unit)| Some(format!("{:.0} {}", n.parse::<f64>().ok()?, unit.replace("Bit", "bit"))));
    Link { ip: own("ip"), gateway: own("gateway"), speed: round(&speed).unwrap_or(speed), near: field(t, "router_ping_ms").parse().ok(), far: field(t, "internet_ping_ms").parse().ok() }
}
/// A card of Nvidia. Those of the others are read together with the processor.
fn card() -> Option<Card> {
    let is = |p: &PathBuf, f: &str, what: &str| std::fs::read_to_string(p.join(f)).is_ok_and(|t| t.trim().starts_with(what));
    let p = std::fs::read_dir("/sys/bus/pci/devices").ok()?.flatten().map(|e| e.path()).find(|p| is(p, "class", "0x03") && is(p, "vendor", "0x10de"))?;
    if !is(&p, "power/runtime_status", "active") {
        return Some(Card { name: "Nvidia".into(), ..Default::default() });
    }
    asked(&run::ask(&["nvidia-smi", "--query-gpu=name,utilization.gpu,temperature.gpu,memory.used,memory.total", "--format=csv,noheader,nounits"])?)
}
fn asked(t: &str) -> Option<Card> {
    let mut f = t.lines().next()?.split(',').map(str::trim);
    let name = f.next()?.trim_start_matches("NVIDIA ").trim_start_matches("GeForce ").trim_end_matches(" Laptop GPU").to_string();
    let mut next = || f.next()?.parse::<f32>().ok();
    let busy = next().zip(next()).map(|(v, t)| (v / 100.0, t));
    // In units of 1024 × 1024.
    let memory = next().zip(next()).map(|(used, all)| ((used as u64) << 20, (all as u64) << 20)).filter(|m| m.1 > 0);
    Some(Card { name, busy, memory })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn displays_as_hyprland_lists_them() {
        let m = json!([{"name": "eDP-1", "model": "Panel ", "width": 2880, "height": 1800, "refreshRate": 120.0, "scale": 2, "transform": 0, "focused": true,
            "availableModes": ["2880x1800@60.00Hz", "2880x1800@120.00Hz", "1920x1200@120.00Hz", "2880x1800@119.99Hz"]}, {"name": "a; b", "width": 1, "height": 1}, {}]);
        let s = screens(&m.to_string());
        assert_eq!(s.len(), 1, "a name that could be a command is not taken");
        assert!(s[0].own && s[0].title == "Panel" && s[0].rates == [120.0, 60.0], "{s:?}");
        assert_eq!(s[0].scales(), [1.0, 1.25, 1.6, 2.0, 3.0]);
        assert!(screens("nonsense").is_empty());
    }
    #[test]
    fn a_scale_is_one_that_hyprland_takes() {
        let s = Screen { size: (1920, 1080), scale: 1.5, ..Default::default() };
        for v in s.scales() {
            assert!((1920.0 / v).fract() < 1e-6 && (1080.0 / v).fract() < 1e-6, "{v}");
        }
        assert!(s.scales().contains(&1.5), "the one in use is always there");
    }
    #[test]
    fn the_battery_and_its_last_day() {
        let t = "percentage\t80%\nstate\tholding\nrate\t0W\nsize\t59Wh\ntime\t\nhealth\t82%\nlimit_supported\t1\nlimit_state\ton\nlimit_end\t80";
        let u = json!({"7200": {"screen": 3600, "plugged": 3600, "used": 0, "level": 80}, "3600": {"screen": 1200, "plugged": 0, "used": 12, "level": 40}});
        let c = cell(t, &u, 7300);
        assert!(c.holding && c.limit == Some(80) && c.limits == "on" && c.health == "82%");
        assert_eq!((c.hours.len(), c.hours[22], c.hours[23], c.hours[0]), (24, Some((0.4, false)), Some((0.8, true)), None));
        assert_eq!((c.screen, c.used), (4800, 12));
        assert_eq!(cell("", &json!(null), 0).limit, None);
    }
    #[test]
    fn the_network_and_the_text() {
        let l = link("ip\t10.0.0.7\ngateway\t10.0.0.1\nbitrate\t292.5 MBit/s\nrouter_ping_ms\t1.68\ninternet_ping_ms\t");
        assert_eq!((l.ip.as_str(), l.speed.as_str(), l.near, l.far), ("10.0.0.7", "292 Mbit/s", Some(1.68), None));
        assert_eq!((text_size("[font]\nbase-size = 15\n"), text_size(""), text_size("= x")), (15, 12, 12));
        assert_eq!(asked("NVIDIA GeForce RTX 4060 Laptop GPU, 7, 44, 512, 8188\n"), Some(Card { name: "RTX 4060".into(), busy: Some((0.07, 44.0)), memory: Some((512 << 20, 8188 << 20)) }));
    }
}
