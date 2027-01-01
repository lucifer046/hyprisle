//! What goes on in the system. Each source has a thread of its own that sleeps until something happens, and reports it.
pub mod agents;
pub mod alttab;
pub mod apps;
pub mod brightness;
pub mod clips;
pub mod desk;
pub mod devices;
pub mod dock;
pub mod facts;
pub mod media;
pub mod menu;
pub mod notes;
pub mod omarchy;
pub mod recorder;
pub mod run;
pub mod socket;
pub mod stats;
pub mod theme;
pub mod tray;
pub mod update;
pub mod volume;
pub mod wave;
pub mod weather;

use crate::draw::color::Palette;
use crate::scene::BANDS;
use crate::state::{Cover, Track};
use smithay_client_toolkit::reexports::calloop::channel::Sender;

pub enum Msg {
    Track(Option<Track>),
    /// The address it came from, and the picture.
    Cover(String, Option<Cover>),
    /// And whether to say so.
    Sound(volume::Sound, bool),
    Brightness(f32, bool),
    Desk(desk::Desk),
    /// Hyprland has read its files again.
    Reloaded,
    AltTab(alttab::Who),
    /// A window that wants to be looked at.
    Urgent(String),
    Note(notes::Told),
    Clips(clips::Told),
    Menu(menu::Told),
    /// Whether Omarchy asks us before it shows the volume or the brightness.
    LevelsOurs(bool),
    /// The class of a window, and what program that is.
    App(String, apps::App),
    Net(devices::Net),
    Bluetooth(devices::Bluetooth),
    Power(devices::Power),
    Networks(Vec<devices::Network>),
    /// Something that was asked for is done: a network or a device, and whether it has failed.
    Asked(Option<String>, bool),
    Weather(weather::Weather),
    Agents(agents::Agents),
    Update(update::Told),
    Cities(Vec<(String, i64)>),
    Switches(omarchy::Switches),
    Bar(omarchy::Bar),
    Fact(facts::Fact),
    /// Devices that could be paired.
    Near(Vec<devices::Device>),
    /// The screen is recorded, and for how long already; or not any more.
    Recording(Option<std::time::Duration>),
    Tray(Vec<tray::Item>),
    TrayMenu(String, Vec<tray::Line>),
    Levels([f32; BANDS]),
    Theme(Box<Palette>),
    Paste(String),
    /// A command from a terminal, and where the answer goes.
    Say(Vec<String>, std::sync::mpsc::Sender<String>),
}

pub type Post = Sender<Msg>;

/// Our threads do little; the usual 8 MB for each would only look bad in a list of processes.
pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).stack_size(512 << 10).spawn(f) {
        eprintln!("hyprisle: {name}: {e}");
    }
}
