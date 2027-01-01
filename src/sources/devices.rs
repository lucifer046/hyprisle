//! Network, Bluetooth, battery and power mode, from the services of the system. They say when something changes.
use super::run::{self, words};
use super::{thread, Msg, Post};
use futures_lite::{future, future::block_on, StreamExt};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use zbus::{Connection, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub wired: bool,
    /// The name of the network, and how strong it is, from 0 to 4.
    pub wifi: Option<(String, u8)>,
    /// Whether the radio is on; `None`: there is none.
    pub radio: Option<bool>,
}
impl Net {
    pub fn online(&self) -> bool {
        self.wired || self.wifi.is_some()
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bluetooth {
    /// `None`: there is none.
    pub on: Option<bool>,
    pub devices: Vec<Device>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub connected: bool,
    pub battery: Option<u8>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub plugged: bool,
    pub charging: bool,
    pub minutes: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Power {
    pub battery: Option<Battery>,
    pub mode: String,
    pub modes: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub name: String,
    pub strength: u8,
    pub secure: bool,
    pub known: bool,
    pub used: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Radio(bool),
    /// Which networks there are.
    Networks,
    Join(Network),
    /// One that needs a password.
    Enter(String, Secret),
    /// Look for devices that are not paired yet, and pair one.
    Scan,
    Pair(String),
    Bluetooth(bool),
    Device(String, bool),
    Mode(String),
}

/// A password. It is never written anywhere, not even by mistake.
#[derive(Clone, PartialEq)]
pub struct Secret(pub String);
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("(a password)")
    }
}

type All = HashMap<String, OwnedVariant>;
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const NM: &str = "org.freedesktop.NetworkManager";
const PROFILES: &str = "org.freedesktop.UPower.PowerProfiles";

pub fn watch(post: Post) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    let answers = post.clone();
    thread("devices ask", move || {
        let Ok(c) = block_on(Connection::system()) else { return };
        for a in rx {
            carry_out(&c, a, &answers);
        }
    });
    thread("devices", move || {
        if let Err(e) = block_on(follow(&post)) {
            eprintln!("hyprisle: no network, Bluetooth or battery: {e}");
        }
    });
    tx
}

async fn follow(post: &Post) -> zbus::Result<()> {
    let c = Connection::system().await?;
    let bus = zbus::fdo::DBusProxy::new(&c).await?;
    for from in [NM, "org.freedesktop.UPower", "org.bluez", PROFILES] {
        for what in ["interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'", "interface='org.freedesktop.DBus.ObjectManager'"] {
            bus.add_match_rule(format!("type='signal',sender='{from}',{what}").as_str().try_into()?).await?;
        }
        // One of them may be started later.
        bus.add_match_rule(format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{from}'").as_str().try_into()?).await?;
    }
    let mut news = MessageStream::from(&c);
    let (mut net, mut blue, mut power) = (None, None, None);
    loop {
        let new = network(&c).await;
        if net.as_ref() != Some(&new) {
            net = Some(new.clone());
            let _ = post.send(Msg::Net(new));
        }
        let new = bluetooth(&c).await;
        if blue.as_ref() != Some(&new) {
            blue = Some(new.clone());
            let _ = post.send(Msg::Bluetooth(new));
        }
        let new = self::power(&c).await;
        if power.as_ref() != Some(&new) {
            power = Some(new.clone());
            if post.send(Msg::Power(new)).is_err() {
                return Ok(());
            }
        }
        // Something is always said several times, so wait a little and take it all together.
        if news.next().await.is_none() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
        while let Some(Some(_)) = future::poll_once(news.next()).await {}
    }
}
async fn all(c: &Connection, name: &str, path: &str, interface: &str) -> Option<All> {
    c.call_method(Some(name), path, Some(PROPERTIES), "GetAll", &interface).await.ok()?.body().deserialize().ok()
}
fn text(a: &All, k: &str) -> String {
    match a.get(k).map(|v| &**v) {
        Some(Variant::Str(s)) => s.to_string(),
        Some(Variant::ObjectPath(s)) => s.to_string(),
        _ => String::new(),
    }
}
fn flag(a: &All, k: &str) -> bool {
    matches!(a.get(k).map(|v| &**v), Some(Variant::Bool(true)))
}
fn number(a: &All, k: &str) -> f64 {
    match a.get(k).map(|v| &**v) {
        Some(Variant::U8(n)) => *n as f64,
        Some(Variant::U32(n)) => *n as f64,
        Some(Variant::I64(n)) => *n as f64,
        Some(Variant::F64(n)) => *n,
        _ => 0.0,
    }
}
async fn network(c: &Connection) -> Net {
    let Some(nm) = all(c, NM, "/org/freedesktop/NetworkManager", NM).await else { return Net::default() };
    let mut net = Net { wired: text(&nm, "PrimaryConnectionType") == "802-3-ethernet", ..Default::default() };
    let devices: Vec<OwnedObjectPath> = nm.get("Devices").and_then(|v| v.try_clone().ok()?.try_into().ok()).unwrap_or_default();
    for d in devices {
        let Some(w) = all(c, NM, d.as_str(), &format!("{NM}.Device.Wireless")).await else { continue };
        if w.is_empty() {
            continue;
        }
        net.radio = Some(flag(&nm, "WirelessEnabled"));
        let point = text(&w, "ActiveAccessPoint");
        if point.len() > 1 {
            if let Some(p) = all(c, NM, &point, &format!("{NM}.AccessPoint")).await {
                let name: Vec<u8> = p.get("Ssid").and_then(|v| v.try_clone().ok()?.try_into().ok()).unwrap_or_default();
                net.wifi = Some((String::from_utf8_lossy(&name).into_owned(), bars(number(&p, "Strength") as u8)));
            }
        }
    }
    net
}
fn bars(percent: u8) -> u8 {
    match percent {
        0..=15 => 0,
        16..=35 => 1,
        36..=55 => 2,
        56..=75 => 3,
        _ => 4,
    }
}
async fn bluetooth(c: &Connection) -> Bluetooth {
    type Objects = HashMap<OwnedObjectPath, HashMap<String, All>>;
    let r = c.call_method(Some("org.bluez"), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await;
    let Some(objects) = r.ok().and_then(|r| r.body().deserialize::<Objects>().ok()) else { return Bluetooth::default() };
    let on = objects.values().filter_map(|o| o.get("org.bluez.Adapter1")).map(|a| flag(a, "Powered")).reduce(|a, b| a || b);
    let mut devices: Vec<Device> = objects
        .iter()
        .filter_map(|(path, o)| {
            let d = o.get("org.bluez.Device1").filter(|d| flag(d, "Paired"))?;
            let battery = o.get("org.bluez.Battery1").map(|b| number(b, "Percentage") as u8);
            Some(Device { path: path.to_string(), name: text(d, "Alias"), kind: text(d, "Icon"), connected: flag(d, "Connected"), battery })
        })
        .collect();
    devices.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
    Bluetooth { on, devices }
}
async fn power(c: &Connection) -> Power {
    let mut p = Power::default();
    if let Some(d) = all(c, "org.freedesktop.UPower", "/org/freedesktop/UPower/devices/DisplayDevice", "org.freedesktop.UPower.Device").await.filter(|d| flag(d, "IsPresent")) {
        let up = all(c, "org.freedesktop.UPower", "/org/freedesktop/UPower", "org.freedesktop.UPower").await.unwrap_or_default();
        let charging = number(&d, "State") == 1.0;
        let left = number(&d, if charging { "TimeToFull" } else { "TimeToEmpty" }) as i64 / 60;
        p.battery = Some(Battery { percent: number(&d, "Percentage").round() as u8, plugged: !flag(&up, "OnBattery"), charging, minutes: Some(left).filter(|m| *m > 0) });
    }
    if let Some(a) = all(c, PROFILES, "/org/freedesktop/UPower/PowerProfiles", PROFILES).await {
        p.mode = text(&a, "ActiveProfile");
        let list: Vec<HashMap<String, OwnedVariant>> = a.get("Profiles").and_then(|v| v.try_clone().ok()?.try_into().ok()).unwrap_or_default();
        p.modes = list.iter().map(|l| text(l, "Profile")).collect();
    }
    p
}

fn carry_out(c: &Connection, a: Ask, post: &Post) {
    let device = |path: &str, what: &str| block_on(c.call_method(Some("org.bluez"), path, Some("org.bluez.Device1"), what, &())).map(drop);
    let what = match &a {
        Ask::Join(n) => Some(n.name.clone()),
        Ask::Device(path, _) | Ask::Pair(path) | Ask::Enter(path, _) => Some(path.clone()),
        Ask::Scan => Some(SCAN.into()),
        _ => None,
    };
    let failed = match a {
        Ask::Radio(on) => run::ask(&["nmcli", "radio", "wifi", if on { "on" } else { "off" }]).is_none(),
        Ask::Networks => {
            let known = run::ask(&["nmcli", "-t", "-f", "NAME", "connection", "show"]).unwrap_or_default();
            let all = run::ask(&["nmcli", "-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list"]).unwrap_or_default();
            let _ = post.send(Msg::Networks(networks(&all, &known)));
            false
        }
        Ask::Join(n) if n.known => run::ask(&["nmcli", "connection", "up", "id", &n.name]).is_none(),
        Ask::Join(n) => run::ask(&["nmcli", "device", "wifi", "connect", &n.name]).is_none(),
        // Not as a word of the command, where every program could read it.
        Ask::Enter(name, secret) => run::tell(&["omarchy-network-wifi", "connect", "--password-stdin", "--", &name], &secret.0).is_none(),
        Ask::Scan => {
            let found = run::ask(&["omarchy-bluetooth", "scan", "--timeout", "8", "--json"]);
            let _ = post.send(Msg::Near(near(found.as_deref().unwrap_or(""))));
            found.is_none()
        }
        Ask::Pair(address) => {
            let failed = run::ask(&["omarchy-bluetooth", "pair", &address, "--json"]).is_none();
            if !failed {
                let _ = post.send(Msg::Near(vec![]));
            }
            failed
        }
        Ask::Bluetooth(on) => {
            let (tool, on) = ("omarchy-bluetooth-power", if on { "on" } else { "off" });
            let args = if run::exists(tool) { words(&[tool, on]) } else { words(&["bluetoothctl", "power", on]) };
            run::ask(&args.iter().map(String::as_str).collect::<Vec<_>>()).is_none()
        }
        Ask::Device(path, true) => device(&path, "Connect").is_err(),
        Ask::Device(path, false) => device(&path, "Disconnect").is_err(),
        Ask::Mode(m) => {
            let tool = "omarchy-powerprofiles-set";
            let source = block_on(power(c)).battery.map_or("ac", |b| if b.plugged { "ac" } else { "battery" });
            // Omarchy remembers a mode for each source of power.
            if run::exists(tool) {
                run::ask(&[tool, source, &m]).is_none()
            } else {
                run::ask(&["powerprofilesctl", "set", &m]).is_none()
            }
        }
    };
    let _ = post.send(Msg::Asked(what, failed));
}
/// The mode that saves power.
pub const SAVER: &str = "power-saver";
/// What is busy while devices are looked for.
pub const SCAN: &str = "scan";
fn near(t: &str) -> Vec<Device> {
    let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
    let text = |d: &serde_json::Value, k: &str| d[k].as_str().unwrap_or("").to_string();
    let new = v.as_array().into_iter().flatten().filter(|d| d["paired"] != true && !text(d, "label").is_empty() && !text(d, "address").is_empty());
    new.map(|d| Device { path: text(d, "address"), name: text(d, "label"), kind: text(d, "icon"), connected: false, battery: None }).collect()
}
/// What `nmcli -t` says: fields with colons between them, and `\:` for a real one.
fn networks(all: &str, known: &str) -> Vec<Network> {
    let known: Vec<String> = known.lines().map(|l| l.replace("\\:", ":")).collect();
    let mut out: Vec<Network> = vec![];
    for l in all.lines() {
        let mut f = l.splitn(4, ':');
        let (Some(used), Some(signal), Some(security), Some(name)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
        let name = name.replace("\\:", ":").replace("\\\\", "\\");
        if name.is_empty() {
            continue;
        }
        let n = Network { strength: bars(signal.parse().unwrap_or(0)), secure: !security.is_empty() && security != "--", known: known.contains(&name), used: used == "*", name };
        // A network with several stations is there once, with the best of them.
        match out.iter_mut().find(|o| o.name == n.name) {
            Some(o) => {
                o.strength = o.strength.max(n.strength);
                o.used |= n.used;
            }
            None => out.push(n),
        }
    }
    out.sort_by_key(|n| (!n.used, !n.known, std::cmp::Reverse(n.strength)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_can_be_paired_and_a_password_that_nobody_sees() {
        let t = r#"[{"address": "AA:BB", "label": "Mouse", "icon": "input-mouse", "paired": false}, {"address": "CC:DD", "label": "Old", "paired": true}, {"label": "?"}]"#;
        let n = near(t);
        assert!(n.len() == 1 && n[0].name == "Mouse" && n[0].path == "AA:BB" && near("").is_empty());
        assert!(!format!("{:?}", Ask::Enter("Home".into(), Secret("hunter22".into()))).contains("hunter22"));
    }
    #[test]
    fn networks_as_nmcli_lists_them() {
        let all = " :80:WPA2:Cafe\\: upstairs\n*:60:WPA2:Home\n :90:WPA2:Home\n :30::Free\n :99:WPA2:\nbroken";
        let n = networks(all, "Home\nlo");
        assert_eq!(n.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Home", "Cafe: upstairs", "Free"]);
        assert!(n[0].used && n[0].known && n[0].strength == 4 && !n[2].secure && n[1].secure);
    }
}
