//! The signs in the strip and the panels, in five sets to choose from. They are drawn and not taken from a font, so they can show how full, how
//! loud or how strong something is, and wear the colours of the theme.
//!
//! All lie in a square of 24 units. The thin lines are those of Lucide (docs/licenses/lucide-ISC.txt), the others are our own.
use crate::draw::color::{Color, Palette};
use crate::draw::paint::{ink, Align, Painter, TextStyle};
use crate::draw::{rect, Rect};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{paint, path_utils, BlendMode, Canvas, ClipOp, Paint, PaintCap, PaintJoin, Path, PathBuilder, PathOp};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Menu,
    Cpu,
    /// How full it is, from 0 to 1.
    Memory(f32),
    Agents,
    Sun,
    Moon,
    CloudSun,
    CloudMoon,
    Cloud,
    Fog,
    Rain,
    Pour,
    Snow,
    Storm,
    /// So many of four bars.
    Wifi(u32),
    WifiOff,
    Wired,
    Bluetooth,
    BluetoothOff,
    Headphones,
    Speaker,
    Mouse,
    Keyboard,
    Phone,
    /// How loud it is, from 0 to 1.
    Sound(f32),
    Mute,
    Bell,
    Mic,
    MicOff,
    Camera,
    Record,
    Update,
    Gift,
    Alarm,
    Quiet,
    Awake,
    Unlocked,
    Calendar,
    Play,
    Pause,
    Next,
    Prev,
    Close,
    Add,
    Minus,
    Left,
    Right,
    Up,
    Down,
    Check,
    Timer,
    Focus,
    Music,
    Todo,
    Gpu,
    Disk,
    Heat,
    Network,
    Shot,
    Picker,
    Theme,
    Lock,
    Settings,
    Power,
    Saver,
    Balanced,
    Fast,
    App,
    Clear,
    Search,
    Clipboard,
    Text,
    Link,
    Picture,
    File,
    Files,
    Copy,
    Delete,
    Open,
    Globe,
    Refresh,
    Terminal,
    Drop,
    Strip,
    Pill,
    Swap,
    Info,
    Pills,
    Screen,
    Star,
    StarOff,
    Book,
    Bolt,
    Tune,
    Install,
    Snow2,
    Leave,
    History,
    Undo,
    Again,
    Chip,
    Clock,
    Page,
    Voice,
    Shield,
    Saves,
    Shapes,
    Key,
    Eye,
    Hidden,
    Switch,
    Pad,
    Package,
    Swatch,
    Play2,
    Move,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Dock,
    Corner,
    Pen,
    Pencil,
    Magic,
    Bug,
    Code,
    Qr,
    Laptop,
    Touch,
    Finger,
    Safe,
    Brain,
    Smile,
    Scan,
    Share,
    Turn,
    Inbox,
    Folder,
    Puzzle,
    Words,
    Flag,
    Server,
    Branch,
    Pulse,
    People,
    Layout,
    Layers,
    Columns,
    Square,
    Dashed,
    Letters,
    Contrast,
    Heart,
    Plug,
    Box,
    Cloud2,
    Sparkles,
    Battery,
    /// One that is not drawn here, like the mark of a program: a glyph of the icon font.
    Font(char),
}
impl Sign {
    /// These are the marks on buttons. With something round behind them they would look like something else.
    fn plain(self) -> bool {
        use Sign::*;
        matches!(self, Close | Add | Minus | Left | Right | Up | Down | Check | Play | Pause | Next | Prev | Search | Clear)
    }
    /// Omarchy names its icons by the glyph of a font. What means the same as one of ours is drawn like ours.
    #[rustfmt::skip]
    pub fn of(glyph: char) -> Sign {
        match glyph {
            '\u{E383}' | '\u{EB01}' | '\u{F0954}' => Sign::Clock,
            '\u{E615}' => Sign::Tune,
            '\u{E638}' | '\u{F057E}' => Sign::Sound(1.0),
            '\u{E659}' => Sign::Letters,
            '\u{E707}' | '\u{F01E3}' => Sign::Cloud2,
            '\u{E795}' | '\u{F489}' | '\u{F018D}' => Sign::Terminal,
            '\u{E90F}' | '\u{F0582}' => Sign::Box,
            '\u{EA74}' | '\u{F02FD}' => Sign::Info,
            '\u{EA78}' | '\u{F061A}' => Sign::Chip,
            '\u{EA7B}' | '\u{F0224}' => Sign::File,
            '\u{EB11}' => Sign::Shield,
            '\u{EBA2}' => Sign::Pulse,
            '\u{EBCF}' | '\u{F0E0C}' => Sign::Swatch,
            '\u{EC12}' => Sign::Voice,
            '\u{EC19}' | '\u{F08AE}' => Sign::Gpu,
            '\u{EF59}' | '\u{F023}' | '\u{F033E}' => Sign::Lock,
            '\u{EF70}' | '\u{F0EE0}' => Sign::Cpu,
            '\u{EFBA}' | '\u{F01BD}' => Sign::Touch,
            '\u{F005}' | '\u{F04CE}' => Sign::Star,
            '\u{F011}' | '\u{F0425}' => Sign::Power,
            '\u{F021}' | '\u{F0450}' | '\u{F0453}' => Sign::Refresh,
            '\u{F030}' | '\u{F0E51}' => Sign::Shot,
            '\u{F03D}' | '\u{F0567}' => Sign::Camera,
            '\u{F03E}' | '\u{F0976}' => Sign::Picture,
            '\u{F040}' => Sign::Pencil,
            '\u{F044}' => Sign::Pen,
            '\u{F047}' => Sign::Move,
            '\u{F07F}' | '\u{F0147}' | '\u{F014C}' => Sign::Clipboard,
            '\u{F09C}' | '\u{F0FC6}' => Sign::Unlocked,
            '\u{F0AC}' | '\u{F488}' | '\u{F01E7}' | '\u{F059F}' => Sign::Globe,
            '\u{F0DB}' | '\u{F0765}' => Sign::Columns,
            '\u{F114}' => Sign::Folder,
            '\u{F118}' => Sign::Smile,
            '\u{F11B}' | '\u{F02B4}' | '\u{F05BA}' | '\u{F0BC9}' => Sign::Play2,
            '\u{F11C}' | '\u{F030C}' => Sign::Keyboard,
            '\u{F15C}' => Sign::Page,
            '\u{F1AB}' | '\u{F0785}' => Sign::Words,
            '\u{F2D0}' | '\u{F05AF}' | '\u{F05B2}' | '\u{F0614}' => Sign::App,
            '\u{F405}' | '\u{F09D1}' => Sign::Book,
            '\u{F46A}' | '\u{F099B}' => Sign::Undo,
            '\u{F487}' | '\u{F0A66}' => Sign::Pills,
            '\u{F50E}' => Sign::Share,
            '\u{F0020}' | '\u{F088C}' => Sign::Alarm,
            '\u{F003B}' => Sign::Menu,
            '\u{F0045}' => Sign::ArrowDown,
            '\u{F004D}' => Sign::ArrowLeft,
            '\u{F0054}' => Sign::ArrowRight,
            '\u{F005D}' => Sign::ArrowUp,
            '\u{F0068}' | '\u{F00B5}' => Sign::Contrast,
            '\u{F006F}' => Sign::History,
            '\u{F0079}' | '\u{F0083}' | '\u{F008E}' => Sign::Battery,
            '\u{F009B}' => Sign::Quiet,
            '\u{F009C}' => Sign::Bell,
            '\u{F00AF}' => Sign::Bluetooth,
            '\u{F00C9}' | '\u{F020A}' => Sign::Picker,
            '\u{F00F0}' | '\u{F0B67}' => Sign::Calendar,
            '\u{F012C}' => Sign::Check,
            '\u{F0156}' => Sign::Close,
            '\u{F0176}' => Sign::Awake,
            '\u{F018F}' => Sign::Copy,
            '\u{F01C5}' | '\u{F04C3}' => Sign::Speaker,
            '\u{F01D6}' | '\u{F06F3}' | '\u{F0A5F}' => Sign::Server,
            '\u{F0208}' => Sign::Eye,
            '\u{F0209}' => Sign::Hidden,
            '\u{F0222}' => Sign::Files,
            '\u{F0237}' => Sign::Finger,
            '\u{F023B}' => Sign::Flag,
            '\u{F0249}' => Sign::Install,
            '\u{F029A}' => Sign::Balanced,
            '\u{F02CA}' => Sign::Disk,
            '\u{F0322}' | '\u{F06E7}' => Sign::Laptop,
            '\u{F032A}' => Sign::Saver,
            '\u{F0337}' => Sign::Link,
            '\u{F0343}' => Sign::Leave,
            '\u{F0349}' => Sign::Search,
            '\u{F035C}' | '\u{F056C}' => Sign::Strip,
            '\u{F036C}' => Sign::Mic,
            '\u{F0374}' => Sign::Minus,
            '\u{F0379}' => Sign::Screen,
            '\u{F0387}' => Sign::Music,
            '\u{F039F}' => Sign::Clear,
            '\u{F03CC}' => Sign::Open,
            '\u{F03D3}' | '\u{F08C7}' => Sign::Package,
            '\u{F03D8}' => Sign::Theme,
            '\u{F03E4}' => Sign::Pause,
            '\u{F0402}' => Sign::Pill,
            '\u{F040A}' => Sign::Play,
            '\u{F0415}' => Sign::Add,
            '\u{F0431}' => Sign::Puzzle,
            '\u{F0432}' => Sign::Qr,
            '\u{F044A}' => Sign::Record,
            '\u{F0493}' => Sign::Settings,
            '\u{F04B2}' | '\u{F0594}' => Sign::Moon,
            '\u{F04C5}' => Sign::Fast,
            '\u{F04D2}' => Sign::StarOff,
            '\u{F04E1}' => Sign::Swap,
            '\u{F050E}' => Sign::Switch,
            '\u{F050F}' => Sign::Heat,
            '\u{F051B}' => Sign::Timer,
            '\u{F052B}' => Sign::Branch,
            '\u{F0536}' => Sign::Layers,
            '\u{F058C}' => Sign::Drop,
            '\u{F05D8}' => Sign::Magic,
            '\u{F0607}' => Sign::Corner,
            '\u{F066F}' => Sign::People,
            '\u{F0674}' => Sign::Sparkles,
            '\u{F06A5}' => Sign::Plug,
            '\u{F06B0}' => Sign::Update,
            '\u{F0709}' => Sign::Again,
            '\u{F0763}' => Sign::Dashed,
            '\u{F0764}' => Sign::Square,
            '\u{F07F5}' => Sign::Safe,
            '\u{F07F8}' => Sign::Pad,
            '\u{F0831}' => Sign::Shapes,
            '\u{F08C0}' => Sign::Key,
            '\u{F0901}' => Sign::Snow2,
            '\u{F0928}' | '\u{F16BE}' => Sign::Wifi(4),
            '\u{F0966}' => Sign::Inbox,
            '\u{F09AA}' => Sign::Text,
            '\u{F09F8}' => Sign::Turn,
            '\u{F0A7A}' | '\u{F0B4C}' => Sign::Delete,
            '\u{F0D11}' => Sign::Scan,
            '\u{F0D6E}' => Sign::Code,
            '\u{F0E44}' => Sign::Gift,
            '\u{F10A9}' => Sign::Dock,
            '\u{F10AC}' | '\u{F14FB}' => Sign::Layout,
            '\u{F1104}' => Sign::Saves,
            '\u{F14DE}' => Sign::Bolt,
            '\u{F167A}' => Sign::Agents,
            '\u{F16A1}' => Sign::Bug,
            '\u{F16A4}' => Sign::Brain,
            _ => Sign::Font(glyph),
        }
    }
}
/// Which of the sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Line,
    Solid,
    Two,
    Live,
    Badge,
}
pub const SETS: [(&str, Set); 5] = [("line", Set::Line), ("solid", Set::Solid), ("two-tone", Set::Two), ("live", Set::Live), ("badge", Set::Badge)];
impl Set {
    /// What nobody knows is the usual one.
    pub fn of(name: &str) -> Set {
        SETS.iter().find(|s| s.0 == name).map_or(Set::Live, |s| s.1)
    }
}

/// What a sign is made of. The sets draw the same parts in their own way.
struct Art {
    /// All of it in thin lines.
    thin: &'static str,
    /// The form itself, lines and forms that are cut out of it, and lines beside it.
    body: &'static str,
    cut: &'static str,
    hole: &'static str,
    line: &'static str,
    /// What lies behind it, like the sun behind a cloud, and what falls out of it.
    sun: &'static str,
    wet: &'static str,
    /// It is switched off, so it is crossed out.
    off: bool,
    /// The form is that of the thin lines and gets as large as they are.
    fat: bool,
}
const NONE: Art = Art { thin: "", body: "", cut: "", hole: "", line: "", sun: "", wet: "", off: false, fat: false };

#[rustfmt::skip]
fn art(s: Sign) -> Art {
    match s {
        Sign::Menu => Art { thin: "M4 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM4 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z", body: "M5.4 3h3.2a2.4 2.4 0 0 1 2.4 2.4v3.2a2.4 2.4 0 0 1 -2.4 2.4h-3.2a2.4 2.4 0 0 1 -2.4 -2.4v-3.2a2.4 2.4 0 0 1 2.4 -2.4zM15.4 3h3.2a2.4 2.4 0 0 1 2.4 2.4v3.2a2.4 2.4 0 0 1 -2.4 2.4h-3.2a2.4 2.4 0 0 1 -2.4 -2.4v-3.2a2.4 2.4 0 0 1 2.4 -2.4zM5.4 13h3.2a2.4 2.4 0 0 1 2.4 2.4v3.2a2.4 2.4 0 0 1 -2.4 2.4h-3.2a2.4 2.4 0 0 1 -2.4 -2.4v-3.2a2.4 2.4 0 0 1 2.4 -2.4zM15.4 13h3.2a2.4 2.4 0 0 1 2.4 2.4v3.2a2.4 2.4 0 0 1 -2.4 2.4h-3.2a2.4 2.4 0 0 1 -2.4 -2.4v-3.2a2.4 2.4 0 0 1 2.4 -2.4z", ..NONE },
        Sign::Cpu => Art { thin: "M12 20v2M12 2v2M17 20v2M17 2v2M2 12h2M2 17h2M2 7h2M20 12h2M20 17h2M20 7h2M7 20v2M7 2v2M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2zM9 8h6a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z", body: "M8.4 4.6h7.2a3.8 3.8 0 0 1 3.8 3.8v7.2a3.8 3.8 0 0 1 -3.8 3.8h-7.2a3.8 3.8 0 0 1 -3.8 -3.8v-7.2a3.8 3.8 0 0 1 3.8 -3.8z", line: "M9 1.6v2M9 20.4v2M1.6 9h2M20.4 9h2M15 1.6v2M15 20.4v2M1.6 15h2M20.4 15h2", hole: "M10.6 9h2.8a1.6 1.6 0 0 1 1.6 1.6v2.8a1.6 1.6 0 0 1 -1.6 1.6h-2.8a1.6 1.6 0 0 1 -1.6 -1.6v-2.8a1.6 1.6 0 0 1 1.6 -1.6z", ..NONE },
        Sign::Memory(_) => Art { thin: "M6 19v-3M10 19v-3M14 19v-3M18 19v-3M8 11V9M16 11V9M12 11V9M2 15h20M2 7a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v1.1a2 2 0 0 0 0 3.837V17a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-5.1a2 2 0 0 0 0-3.837Z", body: "M4.8 5.5h14.4a2.8 2.8 0 0 1 2.8 2.8v5.4a2.8 2.8 0 0 1 -2.8 2.8h-14.4a2.8 2.8 0 0 1 -2.8 -2.8v-5.4a2.8 2.8 0 0 1 2.8 -2.8z", hole: "M6.5 8.6h0.9a0.9 0.9 0 0 1 0.9 0.9v3a0.9 0.9 0 0 1 -0.9 0.9h-0.9a0.9 0.9 0 0 1 -0.9 -0.9v-3a0.9 0.9 0 0 1 0.9 -0.9zM11.55 8.6h0.9a0.9 0.9 0 0 1 0.9 0.9v3a0.9 0.9 0 0 1 -0.9 0.9h-0.9a0.9 0.9 0 0 1 -0.9 -0.9v-3a0.9 0.9 0 0 1 0.9 -0.9zM16.6 8.6h0.9a0.9 0.9 0 0 1 0.9 0.9v3a0.9 0.9 0 0 1 -0.9 0.9h-0.9a0.9 0.9 0 0 1 -0.9 -0.9v-3a0.9 0.9 0 0 1 0.9 -0.9z", line: "M6 19.5v-1M10 19.5v-1M14 19.5v-1M18 19.5v-1", ..NONE },
        Sign::Agents => Art { thin: "M12 8V4H8M6 8h12a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2zM2 14h2M20 14h2M15 13v2M9 13v2", body: "M8 7.6h8a4.4 4.4 0 0 1 4.4 4.4v3.8a4.4 4.4 0 0 1 -4.4 4.4h-8a4.4 4.4 0 0 1 -4.4 -4.4v-3.8a4.4 4.4 0 0 1 4.4 -4.4zM10.3 3.4a1.7 1.7 0 1 1 3.4 0a1.7 1.7 0 1 1 -3.4 0z", hole: "M8.9 11.6h0a1.3 1.3 0 0 1 1.3 1.3v1.6a1.3 1.3 0 0 1 -1.3 1.3h0a1.3 1.3 0 0 1 -1.3 -1.3v-1.6a1.3 1.3 0 0 1 1.3 -1.3zM15.1 11.6h0a1.3 1.3 0 0 1 1.3 1.3v1.6a1.3 1.3 0 0 1 -1.3 1.3h0a1.3 1.3 0 0 1 -1.3 -1.3v-1.6a1.3 1.3 0 0 1 1.3 -1.3z", line: "M12 5v2.6M1.7 12.6v3M22.3 12.6v3", ..NONE },
        Sign::Sun => Art { thin: "M8 12a4 4 0 1 1 8 0a4 4 0 1 1 -8 0zM12 2v2M12 20v2M0 0m4.93 4.93 1.41 1.41M0 0m17.66 17.66 1.41 1.41M2 12h2M20 12h2M0 0m6.34 17.66-1.41 1.41M0 0m19.07 4.93-1.41 1.41", body: "M7.1 12a4.9 4.9 0 1 1 9.8 0a4.9 4.9 0 1 1 -9.8 0z", line: "M12 1.8v1.8M12 20.4v1.8M4.8 4.8l1.3 1.3M17.9 17.9l1.3 1.3M1.8 12h1.8M20.4 12h1.8M4.8 19.2l1.3-1.3M17.9 6.1l1.3-1.3", ..NONE },
        Sign::Moon => Art { thin: "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z", body: "M20.7 14.3A8.8 8.8 0 1 1 9.7 3.3a.7.7 0 0 1 .9.8 7.2 7.2 0 0 0 9.3 9.3.7.7 0 0 1 .8.9z", ..NONE },
        Sign::CloudSun => Art { thin: "M12 2v2M0 0m4.93 4.93 1.41 1.41M20 12h2M0 0m19.07 4.93-1.41 1.41M15.947 12.65a4 4 0 0 0-5.925-4.128M13 22H7a5 5 0 1 1 4.9-6H13a3 3 0 0 1 0 6Z", sun: "M10.6 8a4.6 4.6 0 1 1 9.2 0a4.6 4.6 0 1 1 -9.2 0z", body: "M7.6 20h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 12.2 3.95 3.95 0 0 0 7.6 20z", ..NONE },
        Sign::CloudMoon => Art { thin: "M10.188 8.5A6 6 0 0 1 16 4a1 1 0 0 0 6 6 6 6 0 0 1-3 5.197M13 16a3 3 0 1 1 0 6H7a5 5 0 1 1 4.9-6Z", sun: "M13.79 2.57A5.4 5.4 0 1 1 12.67 11.49 4.5 4.5 0 0 0 13.79 2.57z", body: "M7.6 20h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 12.2 3.95 3.95 0 0 0 7.6 20z", ..NONE },
        Sign::Cloud => Art { thin: "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z", body: "M7.6 18.6h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 10.8 3.95 3.95 0 0 0 7.6 18.6z", ..NONE },
        Sign::Fog => Art { thin: "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M16 17H7M17 21H9", body: "M7.6 15.8h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 8 3.95 3.95 0 0 0 7.6 15.8z", line: "M6 19h12M8.6 22h6.8", ..NONE },
        Sign::Rain => Art { thin: "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M8 19v1M8 14v1M16 19v1M16 14v1M12 21v1M12 16v1", body: "M7.6 15.8h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 8 3.95 3.95 0 0 0 7.6 15.8z", wet: "M8 19v1.4M12 19.8v2.2M16 19v1.4", ..NONE },
        Sign::Pour => Art { thin: "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M16 14v6M8 14v6M12 16v6", body: "M7.6 15.8h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 8 3.95 3.95 0 0 0 7.6 15.8z", wet: "M8 18.8l-1.2 3.2M12.4 18.8l-1.2 3.2M16.8 18.8l-1.2 3.2", ..NONE },
        Sign::Snow => Art { thin: "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M8 15h.01M8 19h.01M12 17h.01M12 21h.01M16 15h.01M16 19h.01", body: "M7.6 15.8h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 8 3.95 3.95 0 0 0 7.6 15.8z", line: "M8 19.4h.01M12 21.6h.01M16 19.4h.01", ..NONE },
        Sign::Storm => Art { thin: "M6 16.326A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 .5 8.973M0 0m13 12-3 5h4l-3 5", body: "M7.6 15.2h9.6a4.4 4.4 0 0 0 .75-8.73A6.4 6.4 0 0 0 5.75 7.4 3.95 3.95 0 0 0 7.6 15.2z", sun: "M13.4 14l-4.6 5.4h2.9l-1.1 4 5-5.8h-3z", ..NONE },
        Sign::Wifi(_) => Art { thin: "M12 20h.01M2 8.82a15 15 0 0 1 20 0M5 12.859a10 10 0 0 1 14 0M8.5 16.429a5 5 0 0 1 7 0", body: "M12 19.6L2.4 8.9a14.4 14.4 0 0 1 19.2 0z", ..NONE },
        Sign::WifiOff => Art { thin: "M12 20h.01M8.5 16.429a5 5 0 0 1 7 0M5 12.859a10 10 0 0 1 5.17-2.69M19 12.859a10 10 0 0 0-2.007-1.523M2 8.82a15 15 0 0 1 4.177-2.643M22 8.82a15 15 0 0 0-11.288-3.764M0 0m2 2 20 20", body: "M12 19.6L2.4 8.9a14.4 14.4 0 0 1 19.2 0z", off: true, ..NONE },
        Sign::Wired => Art { thin: "M0 0m15 20 3-3h2a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h2l3 3zM6 8v1M10 8v1M14 8v1M18 8v1", body: "M6.2 3.6h11.6a2.8 2.8 0 0 1 2.8 2.8v7.4a2.8 2.8 0 0 1-2.8 2.8h-1.4l-2 3a1.6 1.6 0 0 1-1.3.7h-2.2a1.6 1.6 0 0 1-1.3-.7l-2-3H6.2a2.8 2.8 0 0 1-2.8-2.8V6.4a2.8 2.8 0 0 1 2.8-2.8z", cut: "M8 7.4v2.4M12 7.4v2.4M16 7.4v2.4", ..NONE },
        Sign::Bluetooth => Art { thin: "M0 0m7 7 10 10-5 5V2l5 5L7 17", body: "M12 1.6h0a7.2 7.2 0 0 1 7.2 7.2v6.4a7.2 7.2 0 0 1 -7.2 7.2h0a7.2 7.2 0 0 1 -7.2 -7.2v-6.4a7.2 7.2 0 0 1 7.2 -7.2z", cut: "M7.8 8.2l8.4 7.6L12 19.6V4.4l4.2 3.8-8.4 7.6", ..NONE },
        Sign::BluetoothOff => Art { thin: "M0 0m17 17-5 5V12l-5 5M0 0m2 2 20 20M14.5 9.5 17 7l-5-5v4.5", body: "M12 1.6h0a7.2 7.2 0 0 1 7.2 7.2v6.4a7.2 7.2 0 0 1 -7.2 7.2h0a7.2 7.2 0 0 1 -7.2 -7.2v-6.4a7.2 7.2 0 0 1 7.2 -7.2z", cut: "M7.8 8.2l8.4 7.6L12 19.6V4.4l4.2 3.8-8.4 7.6", off: true, ..NONE },
        Sign::Headphones => Art { thin: "M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3", body: "M4.8 12.8h0.6a2.4 2.4 0 0 1 2.4 2.4v3.6a2.4 2.4 0 0 1 -2.4 2.4h-0.6a2.4 2.4 0 0 1 -2.4 -2.4v-3.6a2.4 2.4 0 0 1 2.4 -2.4zM18.6 12.8h0.6a2.4 2.4 0 0 1 2.4 2.4v3.6a2.4 2.4 0 0 1 -2.4 2.4h-0.6a2.4 2.4 0 0 1 -2.4 -2.4v-3.6a2.4 2.4 0 0 1 2.4 -2.4z", line: "M4.4 14v-2a7.6 7.6 0 0 1 15.2 0v2", ..NONE },
        Sign::Speaker => Art { thin: "M6 2h12a2 2 0 0 1 2 2v16a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-16a2 2 0 0 1 2 -2zM12 6h.01M8 14a4 4 0 1 1 8 0a4 4 0 1 1 -8 0zM12 14h.01", body: "M8.5 2h7a4 4 0 0 1 4 4v12a4 4 0 0 1 -4 4h-7a4 4 0 0 1 -4 -4v-12a4 4 0 0 1 4 -4z", hole: "M8.2 14.4a3.8 3.8 0 1 1 7.6 0a3.8 3.8 0 1 1 -7.6 0zM10.5 6.6a1.5 1.5 0 1 1 3 0a1.5 1.5 0 1 1 -3 0z", ..NONE },
        Sign::Mouse => Art { thin: "M12 2h0a7 7 0 0 1 7 7v6a7 7 0 0 1 -7 7h0a7 7 0 0 1 -7 -7v-6a7 7 0 0 1 7 -7zM12 6v4", body: "M12 2h0a6.5 6.5 0 0 1 6.5 6.5v7a6.5 6.5 0 0 1 -6.5 6.5h0a6.5 6.5 0 0 1 -6.5 -6.5v-7a6.5 6.5 0 0 1 6.5 -6.5z", cut: "M12 6.2v3.4", ..NONE },
        Sign::Keyboard => Art { thin: "M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2z", body: "M5.2 5.4h13.6a3.4 3.4 0 0 1 3.4 3.4v6.4a3.4 3.4 0 0 1 -3.4 3.4h-13.6a3.4 3.4 0 0 1 -3.4 -3.4v-6.4a3.4 3.4 0 0 1 3.4 -3.4z", cut: "M6 9.6h.01M10 9.6h.01M14 9.6h.01M18 9.6h.01M8 14.4h8", ..NONE },
        Sign::Phone => Art { thin: "M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-16a2 2 0 0 1 2 -2zM12 18h.01", body: "M9.2 1.8h5.6a3.4 3.4 0 0 1 3.4 3.4v13.6a3.4 3.4 0 0 1 -3.4 3.4h-5.6a3.4 3.4 0 0 1 -3.4 -3.4v-13.6a3.4 3.4 0 0 1 3.4 -3.4z", cut: "M10.6 18.4h2.8", ..NONE },
        Sign::Sound(_) => Art { thin: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298zM16 9a5 5 0 0 1 0 6M19.364 18.364a9 9 0 0 0 0-12.728", body: "M2.5 10A1.8 1.8 0 0 1 4.3 8.2H7l4.3-3.6A1.05 1.05 0 0 1 13 5.4v13.2a1.05 1.05 0 0 1-1.7.8L7 15.8H4.3A1.8 1.8 0 0 1 2.5 14z", ..NONE },
        Sign::Mute => Art { thin: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298zM22 9L16 15M16 9L22 15", body: "M2.5 10A1.8 1.8 0 0 1 4.3 8.2H7l4.3-3.6A1.05 1.05 0 0 1 13 5.4v13.2a1.05 1.05 0 0 1-1.7.8L7 15.8H4.3A1.8 1.8 0 0 1 2.5 14z", line: "M16.8 9.4l5 5.2M21.8 9.4l-5 5.2", ..NONE },
        Sign::Bell => Art { thin: "M10.268 21a2 2 0 0 0 3.464 0M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326", body: "M12 2.8a6.2 6.2 0 0 0-6.2 6.2c0 4-1.3 5.7-2.3 6.8a1.2 1.2 0 0 0 .9 2h15.2a1.2 1.2 0 0 0 .9-2c-1-1.1-2.3-2.8-2.3-6.8A6.2 6.2 0 0 0 12 2.8z", line: "M10.2 21h3.6", ..NONE },
        Sign::MicOff => Art { thin: "M12 19v3M19 10v2a7 7 0 0 1-.8 3.2M16.9 16.9A7 7 0 0 1 5 12v-2M15 9.3V5a3 3 0 0 0-5.7-1.3M9 9v3a3 3 0 0 0 5.1 2.1M0 0m2 2 20 20", body: "M12 1.8h0a3.8 3.8 0 0 1 3.8 3.8v5.4a3.8 3.8 0 0 1 -3.8 3.8h0a3.8 3.8 0 0 1 -3.8 -3.8v-5.4a3.8 3.8 0 0 1 3.8 -3.8z", line: "M4.9 11.4a7.1 7.1 0 0 0 14.2 0M12 18.6v3", off: true, ..NONE },
        Sign::Mic => Art { thin: "M12 19v3M19 10v2a7 7 0 0 1-14 0v-2M12 2h0a3 3 0 0 1 3 3v7a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-7a3 3 0 0 1 3 -3z", body: "M12 1.8h0a3.8 3.8 0 0 1 3.8 3.8v5.4a3.8 3.8 0 0 1 -3.8 3.8h0a3.8 3.8 0 0 1 -3.8 -3.8v-5.4a3.8 3.8 0 0 1 3.8 -3.8z", line: "M4.9 11.4a7.1 7.1 0 0 0 14.2 0M12 18.6v3", ..NONE },
        Sign::Camera => Art { thin: "M0 0m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2z", body: "M5.6 5.8h6.2a3.8 3.8 0 0 1 3.8 3.8v4.8a3.8 3.8 0 0 1 -3.8 3.8h-6.2a3.8 3.8 0 0 1 -3.8 -3.8v-4.8a3.8 3.8 0 0 1 3.8 -3.8zM17 10.2l3.6-2.4a1 1 0 0 1 1.6.8v6.8a1 1 0 0 1-1.6.8L17 13.8z", ..NONE },
        Sign::Record => Art { thin: "M2 12a10 10 0 1 1 20 0a10 10 0 1 1 -20 0zM10 12a2 2 0 1 1 4 0a2 2 0 1 1 -4 0z", body: "M2.2 12a9.8 9.8 0 1 1 19.6 0a9.8 9.8 0 1 1 -19.6 0z", hole: "M8 12a4 4 0 1 1 8 0a4 4 0 1 1 -8 0z", ..NONE },
        Sign::Update => Art { thin: "M2 12a10 10 0 1 1 20 0a10 10 0 1 1 -20 0zM0 0m16 12-4-4-4 4M12 16V8", body: "M2.2 12a9.8 9.8 0 1 1 19.6 0a9.8 9.8 0 1 1 -19.6 0z", cut: "M12 16.6V7.8M8.2 11.4L12 7.6l3.8 3.8", ..NONE },
        Sign::Gift => Art { thin: "M4 8h16a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-16a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1zM12 8v13M19 12v7a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-7M7.5 8a2.5 2.5 0 0 1 0-5A4.8 8 0 0 1 12 8a4.8 8 0 0 1 4.5-5 2.5 2.5 0 0 1 0 5", body: "M4.4 13.4h15.2v4.8a3 3 0 0 1-3 3H7.4a3 3 0 0 1-3-3zM4.2 7.6h15.6a1.6 1.6 0 0 1 1.6 1.6v1.4a1.6 1.6 0 0 1 -1.6 1.6h-15.6a1.6 1.6 0 0 1 -1.6 -1.6v-1.4a1.6 1.6 0 0 1 1.6 -1.6z", cut: "M12 7.6v14", line: "M12 7c-1-2.6-2.6-4.2-4.2-4.2A2.1 2.1 0 0 0 5.8 5c0 1.2 1 2 2.2 2zM12 7c1-2.6 2.6-4.2 4.2-4.2a2.1 2.1 0 0 1 2 2.2c0 1.2-1 2-2.2 2z", ..NONE },
        Sign::Alarm => Art { thin: "M4 13a8 8 0 1 1 16 0a8 8 0 1 1 -16 0zM12 9v4l2 2M5 3 2 6M0 0m22 6-3-3M6.38 18.7 4 21M17.64 18.67 20 21", body: "M3.4 13a8.6 8.6 0 1 1 17.2 0a8.6 8.6 0 1 1 -17.2 0z", cut: "M12 8.8V13l2.8 1.8", line: "M4.6 3L1.9 5.7M19.4 3l2.7 2.7", ..NONE },
        Sign::Quiet => Art { thin: "M10.268 21a2 2 0 0 0 3.464 0M17 17H4a1 1 0 0 1-.74-1.673C4.59 13.956 6 12.499 6 8a6 6 0 0 1 .258-1.742M0 0m2 2 20 20M8.668 3.01A6 6 0 0 1 18 8c0 2.687.77 4.653 1.707 6.05", body: "M2.2 12a9.8 9.8 0 1 1 19.6 0a9.8 9.8 0 1 1 -19.6 0z", cut: "M8 12h8", ..NONE },
        Sign::Awake => Art { thin: "M10 2v2M14 2v2M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1M6 2v2", body: "M4 9.2h13v6a4.8 4.8 0 0 1-4.8 4.8H8.8A4.8 4.8 0 0 1 4 15.2z", line: "M17 10.8h1.3a2.6 2.6 0 0 1 0 5.2H17M7.6 3v2.8M13 3v2.8", ..NONE },
        Sign::Unlocked => Art { thin: "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2zM7 11V7a5 5 0 0 1 9.9-1", body: "M7 10.4h10a3.4 3.4 0 0 1 3.4 3.4v4.6a3.4 3.4 0 0 1 -3.4 3.4h-10a3.4 3.4 0 0 1 -3.4 -3.4v-4.6a3.4 3.4 0 0 1 3.4 -3.4z", cut: "M12 14.6v2.8", line: "M7.4 10V7.2a4.6 4.6 0 0 1 9-1.4", ..NONE },
        Sign::Calendar => Art { thin: "M8 2v4M16 2v4M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2zM3 10h18", body: "M7 4.2h10a4 4 0 0 1 4 4v9.4a4 4 0 0 1 -4 4h-10a4 4 0 0 1 -4 -4v-9.4a4 4 0 0 1 4 -4z", cut: "M7.2 10.4h9.6", line: "M8 2.2v3M16 2.2v3", ..NONE },
        Sign::Play => Art { thin: "M6 3L20 12L6 21L6 3z", body: "M6 3L20 12L6 21L6 3z", fat: true, ..NONE },
        Sign::Pause => Art { thin: "M15 4H17A1 1 0 0 1 18 5V19A1 1 0 0 1 17 20H15A1 1 0 0 1 14 19V5A1 1 0 0 1 15 4zM7 4H9A1 1 0 0 1 10 5V19A1 1 0 0 1 9 20H7A1 1 0 0 1 6 19V5A1 1 0 0 1 7 4z", body: "M15 4H17A1 1 0 0 1 18 5V19A1 1 0 0 1 17 20H15A1 1 0 0 1 14 19V5A1 1 0 0 1 15 4zM7 4H9A1 1 0 0 1 10 5V19A1 1 0 0 1 9 20H7A1 1 0 0 1 6 19V5A1 1 0 0 1 7 4z", fat: true, ..NONE },
        Sign::Next => Art { thin: "M5 4L15 12L5 20L5 4zM19 5L19 19", body: "M5 4L15 12L5 20L5 4z", line: "M19 5L19 19", fat: true, ..NONE },
        Sign::Prev => Art { thin: "M19 20L9 12L19 4L19 20zM5 19L5 5", body: "M19 20L9 12L19 4L19 20z", line: "M5 19L5 5", fat: true, ..NONE },
        Sign::Close => Art { thin: "M18 6L6 18M6 6L18 18", line: "M18 6L6 18M6 6L18 18", fat: true, ..NONE },
        Sign::Add => Art { thin: "M5 12H19M12 5V19", line: "M5 12H19M12 5V19", fat: true, ..NONE },
        Sign::Minus => Art { thin: "M5 12H19", line: "M5 12H19", fat: true, ..NONE },
        Sign::Left => Art { thin: "M15 18L9 12L15 6", line: "M15 18L9 12L15 6", fat: true, ..NONE },
        Sign::Right => Art { thin: "M9 18L15 12L9 6", line: "M9 18L15 12L9 6", fat: true, ..NONE },
        Sign::Up => Art { thin: "M18 15L12 9L6 15", line: "M18 15L12 9L6 15", fat: true, ..NONE },
        Sign::Down => Art { thin: "M6 9L12 15L18 9", line: "M6 9L12 15L18 9", fat: true, ..NONE },
        Sign::Check => Art { thin: "M20 6L9 17L4 12", line: "M20 6L9 17L4 12", fat: true, ..NONE },
        Sign::Timer => Art { thin: "M10 2L14 2M12 14L15 11M4 14A8 8 0 1 1 20 14A8 8 0 1 1 4 14z", body: "M4 14A8 8 0 1 1 20 14A8 8 0 1 1 4 14z", cut: "M12 14L15 11", line: "M10 2L14 2", fat: true, ..NONE },
        Sign::Focus => Art { thin: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12zM22 12L18 12M6 12L2 12M12 6L12 2M12 22L12 18", line: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12zM22 12L18 12M6 12L2 12M12 6L12 2M12 22L12 18", fat: true, ..NONE },
        Sign::Music => Art { thin: "M9 18V5L21 3V16M3 18A3 3 0 1 1 9 18A3 3 0 1 1 3 18zM15 16A3 3 0 1 1 21 16A3 3 0 1 1 15 16z", body: "M3 18A3 3 0 1 1 9 18A3 3 0 1 1 3 18zM15 16A3 3 0 1 1 21 16A3 3 0 1 1 15 16z", line: "M9 18V5L21 3V16", fat: true, ..NONE },
        Sign::Todo => Art { thin: "M4 5H8A1 1 0 0 1 9 6V10A1 1 0 0 1 8 11H4A1 1 0 0 1 3 10V6A1 1 0 0 1 4 5zM3 17L5 19L9 15M13 6H21M13 12H21M13 18H21", body: "M4 5H8A1 1 0 0 1 9 6V10A1 1 0 0 1 8 11H4A1 1 0 0 1 3 10V6A1 1 0 0 1 4 5z", line: "M3 17L5 19L9 15M13 6H21M13 12H21M13 18H21", fat: true, ..NONE },
        Sign::Gpu => Art { thin: "M2 21V3M2 5H20A2 2 0 0 1 22 7V15A2 2 0 0 1 20 17H2.26M7 17V20A1 1 0 0 0 8 21H13A1 1 0 0 0 14 20V17M14 11A2 2 0 1 1 18 11A2 2 0 1 1 14 11zM6 11A2 2 0 1 1 10 11A2 2 0 1 1 6 11z", body: "M14 11A2 2 0 1 1 18 11A2 2 0 1 1 14 11zM6 11A2 2 0 1 1 10 11A2 2 0 1 1 6 11z", line: "M2 21V3M2 5H20A2 2 0 0 1 22 7V15A2 2 0 0 1 20 17H2.26M7 17V20A1 1 0 0 0 8 21H13A1 1 0 0 0 14 20V17", fat: true, ..NONE },
        Sign::Disk => Art { thin: "M22 12L2 12M5.45 5.11L2 12V18A2 2 0 0 0 4 20H20A2 2 0 0 0 22 18V12L18.55 5.11A2 2 0 0 0 16.76 4H7.24A2 2 0 0 0 5.45 5.11zM6 16L6.01 16M10 16L10.01 16", body: "M5.45 5.11L2 12V18A2 2 0 0 0 4 20H20A2 2 0 0 0 22 18V12L18.55 5.11A2 2 0 0 0 16.76 4H7.24A2 2 0 0 0 5.45 5.11z", cut: "M22 12L2 12M6 16L6.01 16M10 16L10.01 16", fat: true, ..NONE },
        Sign::Heat => Art { thin: "M14 4V14.54A4 4 0 1 1 10 14.54V4A2 2 0 0 1 14 4z", body: "M14 4V14.54A4 4 0 1 1 10 14.54V4A2 2 0 0 1 14 4z", fat: true, ..NONE },
        Sign::Network => Art { thin: "M21 16L17 20L13 16M17 20V4M3 8L7 4L11 8M7 4V20", line: "M21 16L17 20L13 16M17 20V4M3 8L7 4L11 8M7 4V20", fat: true, ..NONE },
        Sign::Shot => Art { thin: "M14.5 4H9.5L7 7H4A2 2 0 0 0 2 9V18A2 2 0 0 0 4 20H20A2 2 0 0 0 22 18V9A2 2 0 0 0 20 7H17L14.5 4zM9 13A3 3 0 1 1 15 13A3 3 0 1 1 9 13z", body: "M14.5 4H9.5L7 7H4A2 2 0 0 0 2 9V18A2 2 0 0 0 4 20H20A2 2 0 0 0 22 18V9A2 2 0 0 0 20 7H17L14.5 4z", hole: "M9 13A3 3 0 1 1 15 13A3 3 0 1 1 9 13z", fat: true, ..NONE },
        Sign::Picker => Art { thin: "M12 9L3.586 17.414A2 2 0 0 0 3 18.828V20.172A2 2 0 0 1 2.414 21.586A2 2 0 0 1 3.828 21H5.172A2 2 0 0 0 6.586 20.414L15 12M18 9L18.4 9.4A1 1 0 1 1 15.4 12.4L11.6 8.6A1 1 0 1 1 14.6 5.6L15 6L18.4 2.6A1 1 0 1 1 21.4 5.6zM2 22L2.414 21.586", body: "M18 9L18.4 9.4A1 1 0 1 1 15.4 12.4L11.6 8.6A1 1 0 1 1 14.6 5.6L15 6L18.4 2.6A1 1 0 1 1 21.4 5.6z", line: "M12 9L3.586 17.414A2 2 0 0 0 3 18.828V20.172A2 2 0 0 1 2.414 21.586A2 2 0 0 1 3.828 21H5.172A2 2 0 0 0 6.586 20.414L15 12M2 22L2.414 21.586", fat: true, ..NONE },
        Sign::Theme => Art { thin: "M12 22A1 1 0 0 1 12 2A10 9 0 0 1 22 11A5 5 0 0 1 17 16H14.75A1.75 1.75 0 0 0 13.35 18.8L13.65 19.2A1.75 1.75 0 0 1 12.25 22zM13 6.5A0.5 0.5 0 1 1 14 6.5A0.5 0.5 0 1 1 13 6.5zM17 10.5A0.5 0.5 0 1 1 18 10.5A0.5 0.5 0 1 1 17 10.5zM6 12.5A0.5 0.5 0 1 1 7 12.5A0.5 0.5 0 1 1 6 12.5zM8 7.5A0.5 0.5 0 1 1 9 7.5A0.5 0.5 0 1 1 8 7.5z", body: "M12 22A1 1 0 0 1 12 2A10 9 0 0 1 22 11A5 5 0 0 1 17 16H14.75A1.75 1.75 0 0 0 13.35 18.8L13.65 19.2A1.75 1.75 0 0 1 12.25 22z", hole: "M13 6.5A0.5 0.5 0 1 1 14 6.5A0.5 0.5 0 1 1 13 6.5zM17 10.5A0.5 0.5 0 1 1 18 10.5A0.5 0.5 0 1 1 17 10.5zM6 12.5A0.5 0.5 0 1 1 7 12.5A0.5 0.5 0 1 1 6 12.5zM8 7.5A0.5 0.5 0 1 1 9 7.5A0.5 0.5 0 1 1 8 7.5z", fat: true, ..NONE },
        Sign::Lock => Art { thin: "M5 11H19A2 2 0 0 1 21 13V20A2 2 0 0 1 19 22H5A2 2 0 0 1 3 20V13A2 2 0 0 1 5 11zM7 11V7A5 5 0 0 1 17 7V11", body: "M5 11H19A2 2 0 0 1 21 13V20A2 2 0 0 1 19 22H5A2 2 0 0 1 3 20V13A2 2 0 0 1 5 11z", line: "M7 11V7A5 5 0 0 1 17 7V11", fat: true, ..NONE },
        Sign::Settings => Art { thin: "M12.22 2H11.78A2 2 0 0 0 9.78 4V4.18A2 2 0 0 1 8.78 5.91L8.35 6.16A2 2 0 0 1 6.35 6.16L6.2 6.08A2 2 0 0 0 3.47 6.81L3.25 7.19A2 2 0 0 0 3.98 9.92L4.13 10.02A2 2 0 0 1 5.13 11.74V12.25A2 2 0 0 1 4.13 13.99L3.98 14.08A2 2 0 0 0 3.25 16.81L3.47 17.19A2 2 0 0 0 6.2 17.92L6.35 17.84A2 2 0 0 1 8.35 17.84L8.78 18.09A2 2 0 0 1 9.78 19.82V20A2 2 0 0 0 11.78 22H12.22A2 2 0 0 0 14.22 20V19.82A2 2 0 0 1 15.22 18.09L15.65 17.84A2 2 0 0 1 17.65 17.84L17.8 17.92A2 2 0 0 0 20.53 17.19L20.75 16.8A2 2 0 0 0 20.02 14.07L19.87 13.99A2 2 0 0 1 18.87 12.25V11.75A2 2 0 0 1 19.87 10.01L20.02 9.92A2 2 0 0 0 20.75 7.19L20.53 6.81A2 2 0 0 0 17.8 6.08L17.65 6.16A2 2 0 0 1 15.65 6.16L15.22 5.91A2 2 0 0 1 14.22 4.18V4A2 2 0 0 0 12.22 2zM9 12A3 3 0 1 1 15 12A3 3 0 1 1 9 12z", body: "M12.22 2H11.78A2 2 0 0 0 9.78 4V4.18A2 2 0 0 1 8.78 5.91L8.35 6.16A2 2 0 0 1 6.35 6.16L6.2 6.08A2 2 0 0 0 3.47 6.81L3.25 7.19A2 2 0 0 0 3.98 9.92L4.13 10.02A2 2 0 0 1 5.13 11.74V12.25A2 2 0 0 1 4.13 13.99L3.98 14.08A2 2 0 0 0 3.25 16.81L3.47 17.19A2 2 0 0 0 6.2 17.92L6.35 17.84A2 2 0 0 1 8.35 17.84L8.78 18.09A2 2 0 0 1 9.78 19.82V20A2 2 0 0 0 11.78 22H12.22A2 2 0 0 0 14.22 20V19.82A2 2 0 0 1 15.22 18.09L15.65 17.84A2 2 0 0 1 17.65 17.84L17.8 17.92A2 2 0 0 0 20.53 17.19L20.75 16.8A2 2 0 0 0 20.02 14.07L19.87 13.99A2 2 0 0 1 18.87 12.25V11.75A2 2 0 0 1 19.87 10.01L20.02 9.92A2 2 0 0 0 20.75 7.19L20.53 6.81A2 2 0 0 0 17.8 6.08L17.65 6.16A2 2 0 0 1 15.65 6.16L15.22 5.91A2 2 0 0 1 14.22 4.18V4A2 2 0 0 0 12.22 2z", hole: "M9 12A3 3 0 1 1 15 12A3 3 0 1 1 9 12z", fat: true, ..NONE },
        Sign::Power => Art { thin: "M12 2V12M18.4 6.6A9 9 0 1 1 5.63 6.64", line: "M12 2V12M18.4 6.6A9 9 0 1 1 5.63 6.64", fat: true, ..NONE },
        Sign::Saver => Art { thin: "M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.48 19 2C20 4 21 6.18 21 10C21 15.5 16.22 20 11 20zM2 21C2 18 3.85 15.64 7.08 15C9.5 14.52 12 13 13 12", body: "M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.48 19 2C20 4 21 6.18 21 10C21 15.5 16.22 20 11 20z", line: "M2 21C2 18 3.85 15.64 7.08 15C9.5 14.52 12 13 13 12", fat: true, ..NONE },
        Sign::Balanced => Art { thin: "M16 16L19 8L22 16C21.13 16.65 20.08 17 19 17S16.87 16.65 16 16zM2 16L5 8L8 16C7.13 16.65 6.08 17 5 17S2.87 16.65 2 16zM7 21H17M12 3V21M3 7H5C7 7 10 6 12 5C14 6 17 7 19 7H21", body: "M16 16L19 8L22 16C21.13 16.65 20.08 17 19 17S16.87 16.65 16 16zM2 16L5 8L8 16C7.13 16.65 6.08 17 5 17S2.87 16.65 2 16z", line: "M7 21H17M12 3V21M3 7H5C7 7 10 6 12 5C14 6 17 7 19 7H21", fat: true, ..NONE },
        Sign::Fast => Art { thin: "M12 14L16 10M3.34 19A10 10 0 1 1 20.66 19", line: "M12 14L16 10M3.34 19A10 10 0 1 1 20.66 19", fat: true, ..NONE },
        Sign::App => Art { thin: "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4zM10 4V8M2 8H22M6 4V8", body: "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4z", cut: "M10 4V8M2 8H22M6 4V8", fat: true, ..NONE },
        Sign::Clear => Art { thin: "M11 12H3M16 6H3M16 18H3M19 10L15 14M15 10L19 14", line: "M11 12H3M16 6H3M16 18H3M19 10L15 14M15 10L19 14", fat: true, ..NONE },
        Sign::Search => Art { thin: "M21 21L16.66 16.66M3 11A8 8 0 1 1 19 11A8 8 0 1 1 3 11z", line: "M21 21L16.66 16.66M3 11A8 8 0 1 1 19 11A8 8 0 1 1 3 11z", fat: true, ..NONE },
        Sign::Clipboard => Art { thin: "M9 2H15A1 1 0 0 1 16 3V5A1 1 0 0 1 15 6H9A1 1 0 0 1 8 5V3A1 1 0 0 1 9 2zM16 4H18A2 2 0 0 1 20 6V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V6A2 2 0 0 1 6 4H8M12 11H16M12 16H16M8 11H8.01M8 16H8.01", body: "M9 2H15A1 1 0 0 1 16 3V5A1 1 0 0 1 15 6H9A1 1 0 0 1 8 5V3A1 1 0 0 1 9 2z", line: "M16 4H18A2 2 0 0 1 20 6V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V6A2 2 0 0 1 6 4H8M12 11H16M12 16H16M8 11H8.01M8 16H8.01", fat: true, ..NONE },
        Sign::Text => Art { thin: "M12 4V20M4 7V5A1 1 0 0 1 5 4H19A1 1 0 0 1 20 5V7M9 20H15", line: "M12 4V20M4 7V5A1 1 0 0 1 5 4H19A1 1 0 0 1 20 5V7M9 20H15", fat: true, ..NONE },
        Sign::Link => Art { thin: "M10 13A5 5 0 0 0 17.54 13.54L20.54 10.54A5 5 0 0 0 13.47 3.47L11.75 5.18M14 11A5 5 0 0 0 6.46 10.46L3.46 13.46A5 5 0 0 0 10.53 20.53L12.24 18.82", line: "M10 13A5 5 0 0 0 17.54 13.54L20.54 10.54A5 5 0 0 0 13.47 3.47L11.75 5.18M14 11A5 5 0 0 0 6.46 10.46L3.46 13.46A5 5 0 0 0 10.53 20.53L12.24 18.82", fat: true, ..NONE },
        Sign::Picture => Art { thin: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3zM7 9A2 2 0 1 1 11 9A2 2 0 1 1 7 9zM21 15L17.914 11.914A2 2 0 0 0 15.086 11.914L6 21", body: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", cut: "M21 15L17.914 11.914A2 2 0 0 0 15.086 11.914L6 21", hole: "M7 9A2 2 0 1 1 11 9A2 2 0 1 1 7 9z", fat: true, ..NONE },
        Sign::File => Art { thin: "M15 2H6A2 2 0 0 0 4 4V20A2 2 0 0 0 6 22H18A2 2 0 0 0 20 20V7zM14 2V6A2 2 0 0 0 16 8H20", body: "M15 2H6A2 2 0 0 0 4 4V20A2 2 0 0 0 6 22H18A2 2 0 0 0 20 20V7z", cut: "M14 2V6A2 2 0 0 0 16 8H20", fat: true, ..NONE },
        Sign::Files => Art { thin: "M20 7H17A2 2 0 0 1 15 5V2M9 18A2 2 0 0 1 7 16V4A2 2 0 0 1 9 2H16L20 6V16A2 2 0 0 1 18 18zM3 7.6V20.4A1.6 1.6 0 0 0 4.6 22H14.4", body: "M9 18A2 2 0 0 1 7 16V4A2 2 0 0 1 9 2H16L20 6V16A2 2 0 0 1 18 18z", cut: "M20 7H17A2 2 0 0 1 15 5V2", line: "M3 7.6V20.4A1.6 1.6 0 0 0 4.6 22H14.4", fat: true, ..NONE },
        Sign::Copy => Art { thin: "M10 8H20A2 2 0 0 1 22 10V20A2 2 0 0 1 20 22H10A2 2 0 0 1 8 20V10A2 2 0 0 1 10 8zM4 16C2.9 16 2 15.1 2 14V4C2 2.9 2.9 2 4 2H14C15.1 2 16 2.9 16 4", body: "M10 8H20A2 2 0 0 1 22 10V20A2 2 0 0 1 20 22H10A2 2 0 0 1 8 20V10A2 2 0 0 1 10 8zM4 16C2.9 16 2 15.1 2 14V4C2 2.9 2.9 2 4 2H14C15.1 2 16 2.9 16 4", fat: true, ..NONE },
        Sign::Delete => Art { thin: "M3 6H21M19 6V20C19 21 18 22 17 22H7C6 22 5 21 5 20V6M8 6V4C8 3 9 2 10 2H14C15 2 16 3 16 4V6M10 11L10 17M14 11L14 17", body: "M8 6V4C8 3 9 2 10 2H14C15 2 16 3 16 4V6", line: "M3 6H21M19 6V20C19 21 18 22 17 22H7C6 22 5 21 5 20V6M10 11L10 17M14 11L14 17", fat: true, ..NONE },
        Sign::Open => Art { thin: "M15 3H21V9M10 14L21 3M18 13V19A2 2 0 0 1 16 21H5A2 2 0 0 1 3 19V8A2 2 0 0 1 5 6H11", line: "M15 3H21V9M10 14L21 3M18 13V19A2 2 0 0 1 16 21H5A2 2 0 0 1 3 19V8A2 2 0 0 1 5 6H11", fat: true, ..NONE },
        Sign::Globe => Art { thin: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12zM12 2A14.5 14.5 0 0 0 12 22A14.5 14.5 0 0 0 12 2M2 12H22", body: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12z", cut: "M2 12H22", hole: "M12 2A14.5 14.5 0 0 0 12 22A14.5 14.5 0 0 0 12 2", fat: true, ..NONE },
        Sign::Refresh => Art { thin: "M3 12A9 9 0 0 1 12 3A9.75 9.75 0 0 1 18.74 5.74L21 8M21 3V8H16M21 12A9 9 0 0 1 12 21A9.75 9.75 0 0 1 5.26 18.26L3 16M8 16H3V21", line: "M3 12A9 9 0 0 1 12 3A9.75 9.75 0 0 1 18.74 5.74L21 8M21 3V8H16M21 12A9 9 0 0 1 12 21A9.75 9.75 0 0 1 5.26 18.26L3 16M8 16H3V21", fat: true, ..NONE },
        Sign::Terminal => Art { thin: "M7 11L9 9L7 7M11 13H15M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", body: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", cut: "M7 11L9 9L7 7M11 13H15", fat: true, ..NONE },
        Sign::Drop => Art { thin: "M12 22A7 7 0 0 0 19 15C19 13 18 11.1 16 9.5S12.5 5.5 12 3C11.5 5.5 10 7.9 8 9.5C6 11.1 5 13 5 15A7 7 0 0 0 12 22z", body: "M12 22A7 7 0 0 0 19 15C19 13 18 11.1 16 9.5S12.5 5.5 12 3C11.5 5.5 10 7.9 8 9.5C6 11.1 5 13 5 15A7 7 0 0 0 12 22z", fat: true, ..NONE },
        Sign::Strip => Art { thin: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3zM3 9H21", body: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", cut: "M3 9H21", fat: true, ..NONE },
        Sign::Pill => Art { thin: "M10.5 20.5L20.5 10.5A4.95 4.95 0 1 0 13.5 3.5L3.5 13.5A4.95 4.95 0 1 0 10.5 20.5zM8.5 8.5L15.5 15.5", body: "M10.5 20.5L20.5 10.5A4.95 4.95 0 1 0 13.5 3.5L3.5 13.5A4.95 4.95 0 1 0 10.5 20.5z", cut: "M8.5 8.5L15.5 15.5", fat: true, ..NONE },
        Sign::Swap => Art { thin: "M8 3L4 7L8 11M4 7H20M16 21L20 17L16 13M20 17H4", line: "M8 3L4 7L8 11M4 7H20M16 21L20 17L16 13M20 17H4", fat: true, ..NONE },
        Sign::Info => Art { thin: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12zM12 16V12M12 8H12.01", body: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12z", cut: "M12 16V12M12 8H12.01", fat: true, ..NONE },
        Sign::Pills => Art { thin: "M10 22V7A1 1 0 0 0 9 6H4A2 2 0 0 0 2 8V20A2 2 0 0 0 4 22H16A2 2 0 0 0 18 20V15A1 1 0 0 0 17 14H2M15 2H21A1 1 0 0 1 22 3V9A1 1 0 0 1 21 10H15A1 1 0 0 1 14 9V3A1 1 0 0 1 15 2z", body: "M15 2H21A1 1 0 0 1 22 3V9A1 1 0 0 1 21 10H15A1 1 0 0 1 14 9V3A1 1 0 0 1 15 2z", line: "M10 22V7A1 1 0 0 0 9 6H4A2 2 0 0 0 2 8V20A2 2 0 0 0 4 22H16A2 2 0 0 0 18 20V15A1 1 0 0 0 17 14H2", fat: true, ..NONE },
        Sign::Screen => Art { thin: "M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3zM8 21L16 21M12 17L12 21", body: "M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3z", line: "M8 21L16 21M12 17L12 21", fat: true, ..NONE },
        Sign::Star => Art { thin: "M11.525 2.295A0.53 0.53 0 0 1 12.475 2.295L14.785 6.974A2.123 2.123 0 0 0 16.38 8.134L21.546 8.89A0.53 0.53 0 0 1 21.84 9.794L18.104 13.432A2.123 2.123 0 0 0 17.493 15.31L18.375 20.45A0.53 0.53 0 0 1 17.604 21.01L12.986 18.582A2.122 2.122 0 0 0 11.013 18.582L6.396 21.01A0.53 0.53 0 0 1 5.626 20.45L6.507 15.311A2.122 2.122 0 0 0 5.896 13.432L2.16 9.795A0.53 0.53 0 0 1 2.454 8.889L7.619 8.134A2.122 2.122 0 0 0 9.216 6.974z", body: "M11.525 2.295A0.53 0.53 0 0 1 12.475 2.295L14.785 6.974A2.123 2.123 0 0 0 16.38 8.134L21.546 8.89A0.53 0.53 0 0 1 21.84 9.794L18.104 13.432A2.123 2.123 0 0 0 17.493 15.31L18.375 20.45A0.53 0.53 0 0 1 17.604 21.01L12.986 18.582A2.122 2.122 0 0 0 11.013 18.582L6.396 21.01A0.53 0.53 0 0 1 5.626 20.45L6.507 15.311A2.122 2.122 0 0 0 5.896 13.432L2.16 9.795A0.53 0.53 0 0 1 2.454 8.889L7.619 8.134A2.122 2.122 0 0 0 9.216 6.974z", fat: true, ..NONE },
        Sign::StarOff => Art { thin: "M8.34 8.34L2 9.27L7 14.14L5.82 21L12 17.77L18.18 21L17.59 17.57M18.42 12.76L22 9.27L15.09 8.27L12 2L10.56 4.91M2 2L22 22", line: "M8.34 8.34L2 9.27L7 14.14L5.82 21L12 17.77L18.18 21L17.59 17.57M18.42 12.76L22 9.27L15.09 8.27L12 2L10.56 4.91M2 2L22 22", fat: true, ..NONE },
        Sign::Book => Art { thin: "M12 7V21M3 18A1 1 0 0 1 2 17V4A1 1 0 0 1 3 3H8A4 4 0 0 1 12 7A4 4 0 0 1 16 3H21A1 1 0 0 1 22 4V17A1 1 0 0 1 21 18H15A3 3 0 0 0 12 21A3 3 0 0 0 9 18z", body: "M3 18A1 1 0 0 1 2 17V4A1 1 0 0 1 3 3H8A4 4 0 0 1 12 7A4 4 0 0 1 16 3H21A1 1 0 0 1 22 4V17A1 1 0 0 1 21 18H15A3 3 0 0 0 12 21A3 3 0 0 0 9 18z", cut: "M12 7V21", fat: true, ..NONE },
        Sign::Bolt => Art { thin: "M4 14A1 1 0 0 1 3.22 12.37L13.12 2.17A0.5 0.5 0 0 1 13.98 2.63L12.06 8.65A1 1 0 0 0 13 10H20A1 1 0 0 1 20.78 11.63L10.88 21.83A0.5 0.5 0 0 1 10.02 21.37L11.94 15.35A1 1 0 0 0 11 14z", body: "M4 14A1 1 0 0 1 3.22 12.37L13.12 2.17A0.5 0.5 0 0 1 13.98 2.63L12.06 8.65A1 1 0 0 0 13 10H20A1 1 0 0 1 20.78 11.63L10.88 21.83A0.5 0.5 0 0 1 10.02 21.37L11.94 15.35A1 1 0 0 0 11 14z", fat: true, ..NONE },
        Sign::Tune => Art { thin: "M21 4L14 4M10 4L3 4M21 12L12 12M8 12L3 12M21 20L16 20M12 20L3 20M14 2L14 6M8 10L8 14M16 18L16 22", line: "M21 4L14 4M10 4L3 4M21 12L12 12M8 12L3 12M21 20L16 20M12 20L3 20M14 2L14 6M8 10L8 14M16 18L16 22", fat: true, ..NONE },
        Sign::Install => Art { thin: "M12 15V3M21 15V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V15M7 10L12 15L17 10", line: "M12 15V3M21 15V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V15M7 10L12 15L17 10", fat: true, ..NONE },
        Sign::Snow2 => Art { thin: "M10 20L8.75 17.5L6 18M10 4L8.75 6.5L6 6M14 20L15.25 17.5L18 18M14 4L15.25 6.5L18 6M17 21L14 15H10M17 3L14 9L15.5 12M2 12H8.5L10 9M20 10L18.5 12L20 14M22 12H15.5L14 15M4 10L5.5 12L4 14M7 21L10 15L8.5 12M7 3L10 9H14", line: "M10 20L8.75 17.5L6 18M10 4L8.75 6.5L6 6M14 20L15.25 17.5L18 18M14 4L15.25 6.5L18 6M17 21L14 15H10M17 3L14 9L15.5 12M2 12H8.5L10 9M20 10L18.5 12L20 14M22 12H15.5L14 15M4 10L5.5 12L4 14M7 21L10 15L8.5 12M7 3L10 9H14", fat: true, ..NONE },
        Sign::Leave => Art { thin: "M16 17L21 12L16 7M21 12H9M9 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3H9", line: "M16 17L21 12L16 7M21 12H9M9 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3H9", fat: true, ..NONE },
        Sign::History => Art { thin: "M3 12A9 9 0 1 0 12 3A9.75 9.75 0 0 0 5.26 5.74L3 8M3 3V8H8M12 7V12L16 14", line: "M3 12A9 9 0 1 0 12 3A9.75 9.75 0 0 0 5.26 5.74L3 8M3 3V8H8M12 7V12L16 14", fat: true, ..NONE },
        Sign::Undo => Art { thin: "M3 12A9 9 0 1 0 12 3A9.75 9.75 0 0 0 5.26 5.74L3 8M3 3V8H8", line: "M3 12A9 9 0 1 0 12 3A9.75 9.75 0 0 0 5.26 5.74L3 8M3 3V8H8", fat: true, ..NONE },
        Sign::Again => Art { thin: "M21 12A9 9 0 1 1 12 3C14.52 3 16.93 4 18.74 5.74L21 8M21 3V8H16", line: "M21 12A9 9 0 1 1 12 3C14.52 3 16.93 4 18.74 5.74L21 8M21 3V8H16", fat: true, ..NONE },
        Sign::Chip => Art { thin: "M18 12H20M18 16H20M18 20H20M18 4H20M18 8H20M4 12H6M4 16H6M4 20H6M4 4H6M4 8H6M8 2A2 2 0 0 0 6 4V20A2 2 0 0 0 8 22H16A2 2 0 0 0 18 20V4A2 2 0 0 0 16 2H14.5C14.224 2 14.006 2.227 13.938 2.495A2 2 0 0 1 10.062 2.495C9.994 2.227 9.776 2 9.5 2z", body: "M8 2A2 2 0 0 0 6 4V20A2 2 0 0 0 8 22H16A2 2 0 0 0 18 20V4A2 2 0 0 0 16 2H14.5C14.224 2 14.006 2.227 13.938 2.495A2 2 0 0 1 10.062 2.495C9.994 2.227 9.776 2 9.5 2z", line: "M18 12H20M18 16H20M18 20H20M18 4H20M18 8H20M4 12H6M4 16H6M4 20H6M4 4H6M4 8H6", fat: true, ..NONE },
        Sign::Clock => Art { thin: "M12 6V12L16 14M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12z", body: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12z", cut: "M12 6V12L16 14", fat: true, ..NONE },
        Sign::Page => Art { thin: "M15 2H6A2 2 0 0 0 4 4V20A2 2 0 0 0 6 22H18A2 2 0 0 0 20 20V7zM14 2V6A2 2 0 0 0 16 8H20M10 9H8M16 13H8M16 17H8", body: "M15 2H6A2 2 0 0 0 4 4V20A2 2 0 0 0 6 22H18A2 2 0 0 0 20 20V7z", cut: "M14 2V6A2 2 0 0 0 16 8H20M10 9H8M16 13H8M16 17H8", fat: true, ..NONE },
        Sign::Voice => Art { thin: "M2 10V13M6 6V17M10 3V21M14 8V15M18 5V18M22 10V13", line: "M2 10V13M6 6V17M10 3V21M14 8V15M18 5V18M22 10V13", fat: true, ..NONE },
        Sign::Shield => Art { thin: "M20 13C20 18 16.5 20.5 12.34 21.95A1 1 0 0 1 11.67 21.94C7.5 20.5 4 18 4 13V6A1 1 0 0 1 5 5C7 5 9.5 3.8 11.24 2.28A1.17 1.17 0 0 1 12.76 2.28C14.51 3.81 17 5 19 5A1 1 0 0 1 20 6z", body: "M20 13C20 18 16.5 20.5 12.34 21.95A1 1 0 0 1 11.67 21.94C7.5 20.5 4 18 4 13V6A1 1 0 0 1 5 5C7 5 9.5 3.8 11.24 2.28A1.17 1.17 0 0 1 12.76 2.28C14.51 3.81 17 5 19 5A1 1 0 0 1 20 6z", fat: true, ..NONE },
        Sign::Saves => Art { thin: "M10 7.75A0.75 0.75 0 0 1 11.142 7.112L14.806 9.361A0.75 0.75 0 0 1 14.806 10.639L11.142 12.889A0.75 0.75 0 0 1 10 12.249zM12 17V21M8 21H16M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3z", body: "M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3z", hole: "M10 7.75A0.75 0.75 0 0 1 11.142 7.112L14.806 9.361A0.75 0.75 0 0 1 14.806 10.639L11.142 12.889A0.75 0.75 0 0 1 10 12.249z", line: "M12 17V21M8 21H16", fat: true, ..NONE },
        Sign::Shapes => Art { thin: "M8.3 10A0.7 0.7 0 0 1 7.674 8.921L11.4 3A0.7 0.7 0 0 1 12.598 2.957L16.3 8.9A0.7 0.7 0 0 1 15.728 10zM4 14H9A1 1 0 0 1 10 15V20A1 1 0 0 1 9 21H4A1 1 0 0 1 3 20V15A1 1 0 0 1 4 14zM14 17.5A3.5 3.5 0 1 1 21 17.5A3.5 3.5 0 1 1 14 17.5z", body: "M8.3 10A0.7 0.7 0 0 1 7.674 8.921L11.4 3A0.7 0.7 0 0 1 12.598 2.957L16.3 8.9A0.7 0.7 0 0 1 15.728 10zM4 14H9A1 1 0 0 1 10 15V20A1 1 0 0 1 9 21H4A1 1 0 0 1 3 20V15A1 1 0 0 1 4 14zM14 17.5A3.5 3.5 0 1 1 21 17.5A3.5 3.5 0 1 1 14 17.5z", fat: true, ..NONE },
        Sign::Key => Art { thin: "M2.586 17.414A2 2 0 0 0 2 18.828V21A1 1 0 0 0 3 22H6A1 1 0 0 0 7 21V20A1 1 0 0 1 8 19H9A1 1 0 0 0 10 18V17A1 1 0 0 1 11 16H11.172A2 2 0 0 0 12.586 15.414L13.4 14.6A6.5 6.5 0 1 0 9.4 10.6zM16 7.5A0.5 0.5 0 1 1 17 7.5A0.5 0.5 0 1 1 16 7.5z", body: "M2.586 17.414A2 2 0 0 0 2 18.828V21A1 1 0 0 0 3 22H6A1 1 0 0 0 7 21V20A1 1 0 0 1 8 19H9A1 1 0 0 0 10 18V17A1 1 0 0 1 11 16H11.172A2 2 0 0 0 12.586 15.414L13.4 14.6A6.5 6.5 0 1 0 9.4 10.6z", hole: "M16 7.5A0.5 0.5 0 1 1 17 7.5A0.5 0.5 0 1 1 16 7.5z", fat: true, ..NONE },
        Sign::Eye => Art { thin: "M2.062 12.348A1 1 0 0 1 2.062 11.652A10.75 10.75 0 0 1 21.938 11.652A1 1 0 0 1 21.938 12.348A10.75 10.75 0 0 1 2.062 12.348M9 12A3 3 0 1 1 15 12A3 3 0 1 1 9 12z", body: "M2.062 12.348A1 1 0 0 1 2.062 11.652A10.75 10.75 0 0 1 21.938 11.652A1 1 0 0 1 21.938 12.348A10.75 10.75 0 0 1 2.062 12.348", hole: "M9 12A3 3 0 1 1 15 12A3 3 0 1 1 9 12z", fat: true, ..NONE },
        Sign::Hidden => Art { thin: "M10.733 5.076A10.744 10.744 0 0 1 21.938 11.651A1 1 0 0 1 21.938 12.347A10.747 10.747 0 0 1 20.494 14.837M14.084 14.158A3 3 0 0 1 9.842 9.916M17.479 17.499A10.75 10.75 0 0 1 2.062 12.348A1 1 0 0 1 2.062 11.652A10.75 10.75 0 0 1 6.508 6.509M2 2L22 22", line: "M10.733 5.076A10.744 10.744 0 0 1 21.938 11.651A1 1 0 0 1 21.938 12.347A10.747 10.747 0 0 1 20.494 14.837M14.084 14.158A3 3 0 0 1 9.842 9.916M17.479 17.499A10.75 10.75 0 0 1 2.062 12.348A1 1 0 0 1 2.062 11.652A10.75 10.75 0 0 1 6.508 6.509M2 2L22 22", fat: true, ..NONE },
        Sign::Switch => Art { thin: "M12 12A3 3 0 1 1 18 12A3 3 0 1 1 12 12zM9 5H15A7 7 0 0 1 22 12V12A7 7 0 0 1 15 19H9A7 7 0 0 1 2 12V12A7 7 0 0 1 9 5z", body: "M9 5H15A7 7 0 0 1 22 12V12A7 7 0 0 1 15 19H9A7 7 0 0 1 2 12V12A7 7 0 0 1 9 5z", hole: "M12 12A3 3 0 1 1 18 12A3 3 0 1 1 12 12z", fat: true, ..NONE },
        Sign::Pad => Art { thin: "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4zM2 14H22M12 20V14", body: "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4z", cut: "M2 14H22M12 20V14", fat: true, ..NONE },
        Sign::Package => Art { thin: "M11 21.73A2 2 0 0 0 13 21.73L20 17.73A2 2 0 0 0 21 16V8A2 2 0 0 0 20 6.27L13 2.27A2 2 0 0 0 11 2.27L4 6.27A2 2 0 0 0 3 8V16A2 2 0 0 0 4 17.73zM12 22V12M3.29 7L12 12L20.71 7M7.5 4.27L16.5 9.42", body: "M11 21.73A2 2 0 0 0 13 21.73L20 17.73A2 2 0 0 0 21 16V8A2 2 0 0 0 20 6.27L13 2.27A2 2 0 0 0 11 2.27L4 6.27A2 2 0 0 0 3 8V16A2 2 0 0 0 4 17.73z", cut: "M12 22V12M3.29 7L12 12L20.71 7M7.5 4.27L16.5 9.42", fat: true, ..NONE },
        Sign::Swatch => Art { thin: "M11 17A4 4 0 0 1 3 17V5A2 2 0 0 1 5 3H9A2 2 0 0 1 11 5zM16.7 13H19A2 2 0 0 1 21 15V19A2 2 0 0 1 19 21H7M7 17H7.01M11 8L13.3 5.7A2.4 2.4 0 0 1 16.704 5.704L18.6 7.6A2.4 2.4 0 0 1 18.626 11.034L9.9 19.8", body: "M11 17A4 4 0 0 1 3 17V5A2 2 0 0 1 5 3H9A2 2 0 0 1 11 5z", cut: "M7 17H7.01", line: "M16.7 13H19A2 2 0 0 1 21 15V19A2 2 0 0 1 19 21H7M11 8L13.3 5.7A2.4 2.4 0 0 1 16.704 5.704L18.6 7.6A2.4 2.4 0 0 1 18.626 11.034L9.9 19.8", fat: true, ..NONE },
        Sign::Play2 => Art { thin: "M6 11L10 11M8 9L8 13M15 12L15.01 12M18 10L18.01 10M17.32 5H6.68A4 4 0 0 0 2.702 8.59C2.696 8.642 2.692 8.691 2.685 8.742C2.604 9.416 2 14.456 2 16A3 3 0 0 0 5 19C6 19 6.5 18.5 7 18L8.414 16.586A2 2 0 0 1 9.828 16H14.172A2 2 0 0 1 15.586 16.586L17 18C17.5 18.5 18 19 19 19A3 3 0 0 0 22 16C22 14.455 21.396 9.416 21.315 8.742C21.308 8.692 21.304 8.642 21.298 8.591A4 4 0 0 0 17.32 5z", body: "M17.32 5H6.68A4 4 0 0 0 2.702 8.59C2.696 8.642 2.692 8.691 2.685 8.742C2.604 9.416 2 14.456 2 16A3 3 0 0 0 5 19C6 19 6.5 18.5 7 18L8.414 16.586A2 2 0 0 1 9.828 16H14.172A2 2 0 0 1 15.586 16.586L17 18C17.5 18.5 18 19 19 19A3 3 0 0 0 22 16C22 14.455 21.396 9.416 21.315 8.742C21.308 8.692 21.304 8.642 21.298 8.591A4 4 0 0 0 17.32 5z", cut: "M6 11L10 11M8 9L8 13M15 12L15.01 12M18 10L18.01 10", fat: true, ..NONE },
        Sign::Move => Art { thin: "M12 2V22M15 19L12 22L9 19M19 9L22 12L19 15M2 12H22M5 9L2 12L5 15M9 5L12 2L15 5", line: "M12 2V22M15 19L12 22L9 19M19 9L22 12L19 15M2 12H22M5 9L2 12L5 15M9 5L12 2L15 5", fat: true, ..NONE },
        Sign::ArrowUp => Art { thin: "M5 12L12 5L19 12M12 19V5", line: "M5 12L12 5L19 12M12 19V5", fat: true, ..NONE },
        Sign::ArrowDown => Art { thin: "M12 5V19M19 12L12 19L5 12", line: "M12 5V19M19 12L12 19L5 12", fat: true, ..NONE },
        Sign::ArrowLeft => Art { thin: "M12 19L5 12L12 5M19 12H5", line: "M12 19L5 12L12 5M19 12H5", fat: true, ..NONE },
        Sign::ArrowRight => Art { thin: "M5 12H19M12 5L19 12L12 19", line: "M5 12H19M12 5L19 12L12 19", fat: true, ..NONE },
        Sign::Dock => Art { thin: "M2 8H22M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4zM6 16H18", body: "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4z", cut: "M2 8H22M6 16H18", fat: true, ..NONE },
        Sign::Corner => Art { thin: "M21 11A8 8 0 0 0 13 3M21 15V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3H9", line: "M21 11A8 8 0 0 0 13 3M21 15V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3H9", fat: true, ..NONE },
        Sign::Pen => Art { thin: "M12 3H5A2 2 0 0 0 3 5V19A2 2 0 0 0 5 21H19A2 2 0 0 0 21 19V12M18.375 2.625A1 1 0 0 1 21.375 5.625L12.362 14.639A2 2 0 0 1 11.509 15.144L8.636 15.984A0.5 0.5 0 0 1 8.016 15.364L8.856 12.491A2 2 0 0 1 9.362 11.639z", body: "M18.375 2.625A1 1 0 0 1 21.375 5.625L12.362 14.639A2 2 0 0 1 11.509 15.144L8.636 15.984A0.5 0.5 0 0 1 8.016 15.364L8.856 12.491A2 2 0 0 1 9.362 11.639z", line: "M12 3H5A2 2 0 0 0 3 5V19A2 2 0 0 0 5 21H19A2 2 0 0 0 21 19V12", fat: true, ..NONE },
        Sign::Pencil => Art { thin: "M21.174 6.812A1 1 0 0 0 17.188 2.825L3.842 16.174A2 2 0 0 0 3.342 17.004L2.021 21.356A0.5 0.5 0 0 0 2.644 21.978L6.997 20.658A2 2 0 0 0 7.827 20.161zM15 5L19 9", body: "M21.174 6.812A1 1 0 0 0 17.188 2.825L3.842 16.174A2 2 0 0 0 3.342 17.004L2.021 21.356A0.5 0.5 0 0 0 2.644 21.978L6.997 20.658A2 2 0 0 0 7.827 20.161z", cut: "M15 5L19 9", fat: true, ..NONE },
        Sign::Magic => Art { thin: "M21.64 3.64L20.36 2.36A1.21 1.21 0 0 0 18.64 2.36L2.36 18.64A1.21 1.21 0 0 0 2.36 20.36L3.64 21.64A1.2 1.2 0 0 0 5.36 21.64L21.64 5.36A1.2 1.2 0 0 0 21.64 3.64M14 7L17 10M5 6V10M19 14V18M10 2V4M7 8H3M21 16H17M11 3H9", line: "M21.64 3.64L20.36 2.36A1.21 1.21 0 0 0 18.64 2.36L2.36 18.64A1.21 1.21 0 0 0 2.36 20.36L3.64 21.64A1.2 1.2 0 0 0 5.36 21.64L21.64 5.36A1.2 1.2 0 0 0 21.64 3.64M14 7L17 10M5 6V10M19 14V18M10 2V4M7 8H3M21 16H17M11 3H9", fat: true, ..NONE },
        Sign::Bug => Art { thin: "M8 2L9.88 3.88M14.12 3.88L16 2M9 7.13V6.13A3.003 3.003 0 1 1 15 6.13V7.13M12 20C8.7 20 6 17.3 6 14V11A4 4 0 0 1 10 7H14A4 4 0 0 1 18 11V14C18 17.3 15.3 20 12 20M12 20V11M6.53 9C4.6 8.8 3 7.1 3 5M6 13H2M3 21C3 18.9 4.7 17.1 6.8 17M20.97 5C20.97 7.1 19.37 8.8 17.47 9M22 13H18M17.2 17C19.3 17.1 21 18.9 21 21", body: "M12 20C8.7 20 6 17.3 6 14V11A4 4 0 0 1 10 7H14A4 4 0 0 1 18 11V14C18 17.3 15.3 20 12 20", cut: "M12 20V11", line: "M8 2L9.88 3.88M14.12 3.88L16 2M9 7.13V6.13A3.003 3.003 0 1 1 15 6.13V7.13M6.53 9C4.6 8.8 3 7.1 3 5M6 13H2M3 21C3 18.9 4.7 17.1 6.8 17M20.97 5C20.97 7.1 19.37 8.8 17.47 9M22 13H18M17.2 17C19.3 17.1 21 18.9 21 21", fat: true, ..NONE },
        Sign::Code => Art { thin: "M18 16L22 12L18 8M6 8L2 12L6 16M14.5 4L9.5 20", line: "M18 16L22 12L18 8M6 8L2 12L6 16M14.5 4L9.5 20", fat: true, ..NONE },
        Sign::Qr => Art { thin: "M4 3H7A1 1 0 0 1 8 4V7A1 1 0 0 1 7 8H4A1 1 0 0 1 3 7V4A1 1 0 0 1 4 3zM17 3H20A1 1 0 0 1 21 4V7A1 1 0 0 1 20 8H17A1 1 0 0 1 16 7V4A1 1 0 0 1 17 3zM4 16H7A1 1 0 0 1 8 17V20A1 1 0 0 1 7 21H4A1 1 0 0 1 3 20V17A1 1 0 0 1 4 16zM21 16H18A2 2 0 0 0 16 18V21M21 21V21.01M12 7V10A2 2 0 0 1 10 12H7M3 12H3.01M12 3H12.01M12 16V16.01M16 12H17M21 12V12.01M12 21V20", body: "M4 3H7A1 1 0 0 1 8 4V7A1 1 0 0 1 7 8H4A1 1 0 0 1 3 7V4A1 1 0 0 1 4 3zM17 3H20A1 1 0 0 1 21 4V7A1 1 0 0 1 20 8H17A1 1 0 0 1 16 7V4A1 1 0 0 1 17 3zM4 16H7A1 1 0 0 1 8 17V20A1 1 0 0 1 7 21H4A1 1 0 0 1 3 20V17A1 1 0 0 1 4 16z", line: "M21 16H18A2 2 0 0 0 16 18V21M21 21V21.01M12 7V10A2 2 0 0 1 10 12H7M3 12H3.01M12 3H12.01M12 16V16.01M16 12H17M21 12V12.01M12 21V20", fat: true, ..NONE },
        Sign::Laptop => Art { thin: "M18 5A2 2 0 0 1 20 7V15.526A2 2 0 0 0 20.212 16.423L21.28 18.55A1 1 0 0 1 20.38 20H3.62A1 1 0 0 1 2.72 18.55L3.788 16.423A2 2 0 0 0 4 15.526V7A2 2 0 0 1 6 5zM20.054 15.987H3.946", body: "M18 5A2 2 0 0 1 20 7V15.526A2 2 0 0 0 20.212 16.423L21.28 18.55A1 1 0 0 1 20.38 20H3.62A1 1 0 0 1 2.72 18.55L3.788 16.423A2 2 0 0 0 4 15.526V7A2 2 0 0 1 6 5z", cut: "M20.054 15.987H3.946", fat: true, ..NONE },
        Sign::Touch => Art { thin: "M22 14A8 8 0 0 1 14 22M18 11V10A2 2 0 0 0 16 8A2 2 0 0 0 14 10M14 10V9A2 2 0 0 0 12 7A2 2 0 0 0 10 9V10M10 9.5V4A2 2 0 0 0 8 2A2 2 0 0 0 6 4V14M18 11A2 2 0 1 1 22 11V14A8 8 0 0 1 14 22H12C9.2 22 7.5 21.14 6.01 19.66L2.41 16.06A2 2 0 0 1 5.24 13.24L7 15", line: "M22 14A8 8 0 0 1 14 22M18 11V10A2 2 0 0 0 16 8A2 2 0 0 0 14 10M14 10V9A2 2 0 0 0 12 7A2 2 0 0 0 10 9V10M10 9.5V4A2 2 0 0 0 8 2A2 2 0 0 0 6 4V14M18 11A2 2 0 1 1 22 11V14A8 8 0 0 1 14 22H12C9.2 22 7.5 21.14 6.01 19.66L2.41 16.06A2 2 0 0 1 5.24 13.24L7 15", fat: true, ..NONE },
        Sign::Finger => Art { thin: "M12 10A2 2 0 0 0 10 12C10 13.02 9.9 14.51 9.74 16M14 13.12C14 15.5 14 19.5 13 22M17.29 21.02C17.41 20.42 17.72 18.72 17.79 18M2 12A10 10 0 0 1 20 6M2 16H2.01M21.8 16C22 14 21.931 10.646 21.8 10M5 19.5C5.5 18 6 15 6 12A6 6 0 0 1 6.34 10M8.65 22C8.86 21.34 9.1 20.68 9.22 20M9 6.8A6 6 0 0 1 18 12V14", line: "M12 10A2 2 0 0 0 10 12C10 13.02 9.9 14.51 9.74 16M14 13.12C14 15.5 14 19.5 13 22M17.29 21.02C17.41 20.42 17.72 18.72 17.79 18M2 12A10 10 0 0 1 20 6M2 16H2.01M21.8 16C22 14 21.931 10.646 21.8 10M5 19.5C5.5 18 6 15 6 12A6 6 0 0 1 6.34 10M8.65 22C8.86 21.34 9.1 20.68 9.22 20M9 6.8A6 6 0 0 1 18 12V14", fat: true, ..NONE },
        Sign::Safe => Art { thin: "M20 13C20 18 16.5 20.5 12.34 21.95A1 1 0 0 1 11.67 21.94C7.5 20.5 4 18 4 13V6A1 1 0 0 1 5 5C7 5 9.5 3.8 11.24 2.28A1.17 1.17 0 0 1 12.76 2.28C14.51 3.81 17 5 19 5A1 1 0 0 1 20 6zM9 12L11 14L15 10", body: "M20 13C20 18 16.5 20.5 12.34 21.95A1 1 0 0 1 11.67 21.94C7.5 20.5 4 18 4 13V6A1 1 0 0 1 5 5C7 5 9.5 3.8 11.24 2.28A1.17 1.17 0 0 1 12.76 2.28C14.51 3.81 17 5 19 5A1 1 0 0 1 20 6z", cut: "M9 12L11 14L15 10", fat: true, ..NONE },
        Sign::Brain => Art { thin: "M12 5A3 3 0 1 0 6.003 5.125A4 4 0 0 0 3.477 10.895A4 4 0 0 0 4.033 17.483A4 4 0 1 0 12 18zM12 5A3 3 0 1 1 17.997 5.125A4 4 0 0 1 20.523 10.895A4 4 0 0 1 19.967 17.483A4 4 0 1 1 12 18zM15 13A4.5 4.5 0 0 1 12 9A4.5 4.5 0 0 1 9 13M17.599 6.5A3 3 0 0 0 17.998 5.125M6.003 5.125A3 3 0 0 0 6.401 6.5M3.477 10.896A4 4 0 0 1 4.062 10.5M19.938 10.5A4 4 0 0 1 20.523 10.896M6 18A4 4 0 0 1 4.033 17.484M19.967 17.484A4 4 0 0 1 18 18", body: "M12 5A3 3 0 1 0 6.003 5.125A4 4 0 0 0 3.477 10.895A4 4 0 0 0 4.033 17.483A4 4 0 1 0 12 18zM12 5A3 3 0 1 1 17.997 5.125A4 4 0 0 1 20.523 10.895A4 4 0 0 1 19.967 17.483A4 4 0 1 1 12 18z", cut: "M17.599 6.5A3 3 0 0 0 17.998 5.125M6.003 5.125A3 3 0 0 0 6.401 6.5M3.477 10.896A4 4 0 0 1 4.062 10.5M19.938 10.5A4 4 0 0 1 20.523 10.896M6 18A4 4 0 0 1 4.033 17.484M19.967 17.484A4 4 0 0 1 18 18", line: "M15 13A4.5 4.5 0 0 1 12 9A4.5 4.5 0 0 1 9 13", fat: true, ..NONE },
        Sign::Smile => Art { thin: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12zM8 14S9.5 16 12 16S16 14 16 14M9 9L9.01 9M15 9L15.01 9", body: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12z", cut: "M8 14S9.5 16 12 16S16 14 16 14M9 9L9.01 9M15 9L15.01 9", fat: true, ..NONE },
        Sign::Scan => Art { thin: "M3 7V5A2 2 0 0 1 5 3H7M17 3H19A2 2 0 0 1 21 5V7M21 17V19A2 2 0 0 1 19 21H17M7 21H5A2 2 0 0 1 3 19V17M7 8H15M7 12H17M7 16H13", line: "M3 7V5A2 2 0 0 1 5 3H7M17 3H19A2 2 0 0 1 21 5V7M21 17V19A2 2 0 0 1 19 21H17M7 21H5A2 2 0 0 1 3 19V17M7 8H15M7 12H17M7 16H13", fat: true, ..NONE },
        Sign::Share => Art { thin: "M15 5A3 3 0 1 1 21 5A3 3 0 1 1 15 5zM3 12A3 3 0 1 1 9 12A3 3 0 1 1 3 12zM15 19A3 3 0 1 1 21 19A3 3 0 1 1 15 19zM8.59 13.51L15.42 17.49M15.41 6.51L8.59 10.49", body: "M15 5A3 3 0 1 1 21 5A3 3 0 1 1 15 5zM3 12A3 3 0 1 1 9 12A3 3 0 1 1 3 12zM15 19A3 3 0 1 1 21 19A3 3 0 1 1 15 19z", line: "M8.59 13.51L15.42 17.49M15.41 6.51L8.59 10.49", fat: true, ..NONE },
        Sign::Turn => Art { thin: "M17 2L21 6L17 10M3 11V10A4 4 0 0 1 7 6H21M7 22L3 18L7 14M21 13V14A4 4 0 0 1 17 18H3", line: "M17 2L21 6L17 10M3 11V10A4 4 0 0 1 7 6H21M7 22L3 18L7 14M21 13V14A4 4 0 0 1 17 18H3", fat: true, ..NONE },
        Sign::Inbox => Art { thin: "M22 12L16 12L14 15L10 15L8 12L2 12M5.45 5.11L2 12V18A2 2 0 0 0 4 20H20A2 2 0 0 0 22 18V12L18.55 5.11A2 2 0 0 0 16.76 4H7.24A2 2 0 0 0 5.45 5.11z", body: "M5.45 5.11L2 12V18A2 2 0 0 0 4 20H20A2 2 0 0 0 22 18V12L18.55 5.11A2 2 0 0 0 16.76 4H7.24A2 2 0 0 0 5.45 5.11z", cut: "M22 12L16 12L14 15L10 15L8 12L2 12", fat: true, ..NONE },
        Sign::Folder => Art { thin: "M20 20A2 2 0 0 0 22 18V8A2 2 0 0 0 20 6H12.1A2 2 0 0 1 10.41 5.1L9.6 3.9A2 2 0 0 0 7.93 3H4A2 2 0 0 0 2 5V18A2 2 0 0 0 4 20z", body: "M20 20A2 2 0 0 0 22 18V8A2 2 0 0 0 20 6H12.1A2 2 0 0 1 10.41 5.1L9.6 3.9A2 2 0 0 0 7.93 3H4A2 2 0 0 0 2 5V18A2 2 0 0 0 4 20z", fat: true, ..NONE },
        Sign::Puzzle => Art { thin: "M15.39 4.39A1 1 0 0 0 17.07 3.916A2.5 2.5 0 1 1 20.084 6.931A1 1 0 0 0 19.61 8.611L21.293 10.293A2.414 2.414 0 0 1 21.293 13.707L19.61 15.39A1 1 0 0 1 17.93 14.916A2.5 2.5 0 1 0 14.916 17.931A1 1 0 0 1 15.39 19.611L13.707 21.293A2.414 2.414 0 0 1 10.293 21.293L8.61 19.61A1 1 0 0 0 6.93 20.084A2.5 2.5 0 1 1 3.916 17.069A1 1 0 0 0 4.39 15.389L2.707 13.707A2.414 2.414 0 0 1 2.707 10.293L4.39 8.61A1 1 0 0 1 6.07 9.084A2.5 2.5 0 1 0 9.084 6.069A1 1 0 0 1 8.61 4.389L10.293 2.707A2.414 2.414 0 0 1 13.707 2.707z", body: "M15.39 4.39A1 1 0 0 0 17.07 3.916A2.5 2.5 0 1 1 20.084 6.931A1 1 0 0 0 19.61 8.611L21.293 10.293A2.414 2.414 0 0 1 21.293 13.707L19.61 15.39A1 1 0 0 1 17.93 14.916A2.5 2.5 0 1 0 14.916 17.931A1 1 0 0 1 15.39 19.611L13.707 21.293A2.414 2.414 0 0 1 10.293 21.293L8.61 19.61A1 1 0 0 0 6.93 20.084A2.5 2.5 0 1 1 3.916 17.069A1 1 0 0 0 4.39 15.389L2.707 13.707A2.414 2.414 0 0 1 2.707 10.293L4.39 8.61A1 1 0 0 1 6.07 9.084A2.5 2.5 0 1 0 9.084 6.069A1 1 0 0 1 8.61 4.389L10.293 2.707A2.414 2.414 0 0 1 13.707 2.707z", fat: true, ..NONE },
        Sign::Words => Art { thin: "M5 8L11 14M4 14L10 8L12 5M2 5H14M7 2H8M22 22L17 12L12 22M14 18H20", line: "M5 8L11 14M4 14L10 8L12 5M2 5H14M7 2H8M22 22L17 12L12 22M14 18H20", fat: true, ..NONE },
        Sign::Flag => Art { thin: "M4 22V4A1 1 0 0 1 4.4 3.2A6 6 0 0 1 8 2C11 2 13 4 15.333 4Q17.333 4 18.4 3.2A1 1 0 0 1 20 4V14A1 1 0 0 1 19.6 14.8A6 6 0 0 1 16 16C13 16 11 14 8 14A6 6 0 0 0 4 15.528", line: "M4 22V4A1 1 0 0 1 4.4 3.2A6 6 0 0 1 8 2C11 2 13 4 15.333 4Q17.333 4 18.4 3.2A1 1 0 0 1 20 4V14A1 1 0 0 1 19.6 14.8A6 6 0 0 1 16 16C13 16 11 14 8 14A6 6 0 0 0 4 15.528", fat: true, ..NONE },
        Sign::Server => Art { thin: "M4 2H20A2 2 0 0 1 22 4V8A2 2 0 0 1 20 10H4A2 2 0 0 1 2 8V4A2 2 0 0 1 4 2zM4 14H20A2 2 0 0 1 22 16V20A2 2 0 0 1 20 22H4A2 2 0 0 1 2 20V16A2 2 0 0 1 4 14zM6 6L6.01 6M6 18L6.01 18", body: "M4 2H20A2 2 0 0 1 22 4V8A2 2 0 0 1 20 10H4A2 2 0 0 1 2 8V4A2 2 0 0 1 4 2zM4 14H20A2 2 0 0 1 22 16V20A2 2 0 0 1 20 22H4A2 2 0 0 1 2 20V16A2 2 0 0 1 4 14z", cut: "M6 6L6.01 6M6 18L6.01 18", fat: true, ..NONE },
        Sign::Branch => Art { thin: "M6 3L6 15M15 6A3 3 0 1 1 21 6A3 3 0 1 1 15 6zM3 18A3 3 0 1 1 9 18A3 3 0 1 1 3 18zM18 9A9 9 0 0 1 9 18", line: "M6 3L6 15M15 6A3 3 0 1 1 21 6A3 3 0 1 1 15 6zM3 18A3 3 0 1 1 9 18A3 3 0 1 1 3 18zM18 9A9 9 0 0 1 9 18", fat: true, ..NONE },
        Sign::Pulse => Art { thin: "M22 12H19.52A2 2 0 0 0 17.59 13.46L15.24 21.82A0.25 0.25 0 0 1 14.76 21.82L9.24 2.18A0.25 0.25 0 0 0 8.76 2.18L6.41 10.54A2 2 0 0 1 4.49 12H2", line: "M22 12H19.52A2 2 0 0 0 17.59 13.46L15.24 21.82A0.25 0.25 0 0 1 14.76 21.82L9.24 2.18A0.25 0.25 0 0 0 8.76 2.18L6.41 10.54A2 2 0 0 1 4.49 12H2", fat: true, ..NONE },
        Sign::People => Art { thin: "M16 21V19A4 4 0 0 0 12 15H6A4 4 0 0 0 2 19V21M16 3.128A4 4 0 0 1 16 10.872M22 21V19A4 4 0 0 0 19 15.13M5 7A4 4 0 1 1 13 7A4 4 0 1 1 5 7z", body: "M5 7A4 4 0 1 1 13 7A4 4 0 1 1 5 7z", line: "M16 21V19A4 4 0 0 0 12 15H6A4 4 0 0 0 2 19V21M16 3.128A4 4 0 0 1 16 10.872M22 21V19A4 4 0 0 0 19 15.13", fat: true, ..NONE },
        Sign::Layout => Art { thin: "M4 3H9A1 1 0 0 1 10 4V11A1 1 0 0 1 9 12H4A1 1 0 0 1 3 11V4A1 1 0 0 1 4 3zM15 3H20A1 1 0 0 1 21 4V7A1 1 0 0 1 20 8H15A1 1 0 0 1 14 7V4A1 1 0 0 1 15 3zM15 12H20A1 1 0 0 1 21 13V20A1 1 0 0 1 20 21H15A1 1 0 0 1 14 20V13A1 1 0 0 1 15 12zM4 16H9A1 1 0 0 1 10 17V20A1 1 0 0 1 9 21H4A1 1 0 0 1 3 20V17A1 1 0 0 1 4 16z", body: "M4 3H9A1 1 0 0 1 10 4V11A1 1 0 0 1 9 12H4A1 1 0 0 1 3 11V4A1 1 0 0 1 4 3zM15 3H20A1 1 0 0 1 21 4V7A1 1 0 0 1 20 8H15A1 1 0 0 1 14 7V4A1 1 0 0 1 15 3zM15 12H20A1 1 0 0 1 21 13V20A1 1 0 0 1 20 21H15A1 1 0 0 1 14 20V13A1 1 0 0 1 15 12zM4 16H9A1 1 0 0 1 10 17V20A1 1 0 0 1 9 21H4A1 1 0 0 1 3 20V17A1 1 0 0 1 4 16z", fat: true, ..NONE },
        Sign::Layers => Art { thin: "M12.83 2.18A2 2 0 0 0 11.17 2.18L2.6 6.08A1 1 0 0 0 2.6 7.91L11.18 11.82A2 2 0 0 0 12.84 11.82L21.42 7.92A1 1 0 0 0 21.42 6.09zM2 12A1 1 0 0 0 2.58 12.91L11.18 16.82A2 2 0 0 0 12.83 16.82L21.41 12.92A1 1 0 0 0 22 12M2 17A1 1 0 0 0 2.58 17.91L11.18 21.82A2 2 0 0 0 12.83 21.82L21.41 17.92A1 1 0 0 0 22 17", body: "M12.83 2.18A2 2 0 0 0 11.17 2.18L2.6 6.08A1 1 0 0 0 2.6 7.91L11.18 11.82A2 2 0 0 0 12.84 11.82L21.42 7.92A1 1 0 0 0 21.42 6.09z", line: "M2 12A1 1 0 0 0 2.58 12.91L11.18 16.82A2 2 0 0 0 12.83 16.82L21.41 12.92A1 1 0 0 0 22 12M2 17A1 1 0 0 0 2.58 17.91L11.18 21.82A2 2 0 0 0 12.83 21.82L21.41 17.92A1 1 0 0 0 22 17", fat: true, ..NONE },
        Sign::Columns => Art { thin: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3zM12 3V21", body: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", cut: "M12 3V21", fat: true, ..NONE },
        Sign::Square => Art { thin: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", body: "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3z", fat: true, ..NONE },
        Sign::Dashed => Art { thin: "M5 3A2 2 0 0 0 3 5M19 3A2 2 0 0 1 21 5M21 19A2 2 0 0 1 19 21M5 21A2 2 0 0 1 3 19M9 3H10M9 21H10M14 3H15M14 21H15M3 9V10M21 9V10M3 14V15M21 14V15", line: "M5 3A2 2 0 0 0 3 5M19 3A2 2 0 0 1 21 5M21 19A2 2 0 0 1 19 21M5 21A2 2 0 0 1 3 19M9 3H10M9 21H10M14 3H15M14 21H15M3 9V10M21 9V10M3 14V15M21 14V15", fat: true, ..NONE },
        Sign::Letters => Art { thin: "M21 14H16M16 16V12.5A2.5 2.5 0 0 1 21 12.5V16M4.5 13H10.5M3 16L7.5 7L12 16", line: "M21 14H16M16 16V12.5A2.5 2.5 0 0 1 21 12.5V16M4.5 13H10.5M3 16L7.5 7L12 16", fat: true, ..NONE },
        Sign::Contrast => Art { thin: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12zM12 18A6 6 0 0 0 12 6V18z", body: "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12z", hole: "M12 18A6 6 0 0 0 12 6V18z", fat: true, ..NONE },
        Sign::Heart => Art { thin: "M19 14C20.49 12.54 22 10.79 22 8.5A5.5 5.5 0 0 0 16.5 3C14.74 3 13.5 3.5 12 5C10.5 3.5 9.26 3 7.5 3A5.5 5.5 0 0 0 2 8.5C2 10.8 3.5 12.55 5 14L12 21zM3.22 12H9.5L10 11L12 15.5L14 8.5L15.5 12H20.77", body: "M19 14C20.49 12.54 22 10.79 22 8.5A5.5 5.5 0 0 0 16.5 3C14.74 3 13.5 3.5 12 5C10.5 3.5 9.26 3 7.5 3A5.5 5.5 0 0 0 2 8.5C2 10.8 3.5 12.55 5 14L12 21z", cut: "M3.22 12H9.5L10 11L12 15.5L14 8.5L15.5 12H20.77", fat: true, ..NONE },
        Sign::Plug => Art { thin: "M12 22V17M9 8V2M15 8V2M18 8V13A4 4 0 0 1 14 17H10A4 4 0 0 1 6 13V8z", body: "M18 8V13A4 4 0 0 1 14 17H10A4 4 0 0 1 6 13V8z", line: "M12 22V17M9 8V2M15 8V2", fat: true, ..NONE },
        Sign::Box => Art { thin: "M21 8A2 2 0 0 0 20 6.27L13 2.27A2 2 0 0 0 11 2.27L4 6.27A2 2 0 0 0 3 8V16A2 2 0 0 0 4 17.73L11 21.73A2 2 0 0 0 13 21.73L20 17.73A2 2 0 0 0 21 16zM3.3 7L12 12L20.7 7M12 22V12", body: "M21 8A2 2 0 0 0 20 6.27L13 2.27A2 2 0 0 0 11 2.27L4 6.27A2 2 0 0 0 3 8V16A2 2 0 0 0 4 17.73L11 21.73A2 2 0 0 0 13 21.73L20 17.73A2 2 0 0 0 21 16z", cut: "M3.3 7L12 12L20.7 7M12 22V12", fat: true, ..NONE },
        Sign::Cloud2 => Art { thin: "M12 13V21M4 14.899A7 7 0 1 1 15.71 8H17.5A4.5 4.5 0 0 1 20 16.242M8 17L12 13L16 17", line: "M12 13V21M4 14.899A7 7 0 1 1 15.71 8H17.5A4.5 4.5 0 0 1 20 16.242M8 17L12 13L16 17", fat: true, ..NONE },
        Sign::Sparkles => Art { thin: "M9.937 15.5A2 2 0 0 0 8.5 14.063L2.365 12.481A0.5 0.5 0 0 1 2.365 11.519L8.5 9.936A2 2 0 0 0 9.937 8.5L11.519 2.365A0.5 0.5 0 0 1 12.482 2.365L14.063 8.5A2 2 0 0 0 15.5 9.937L21.635 11.518A0.5 0.5 0 0 1 21.635 12.482L15.5 14.063A2 2 0 0 0 14.063 15.5L12.481 21.635A0.5 0.5 0 0 1 11.518 21.635zM20 3V7M22 5H18M4 17V19M5 18H3", body: "M9.937 15.5A2 2 0 0 0 8.5 14.063L2.365 12.481A0.5 0.5 0 0 1 2.365 11.519L8.5 9.936A2 2 0 0 0 9.937 8.5L11.519 2.365A0.5 0.5 0 0 1 12.482 2.365L14.063 8.5A2 2 0 0 0 15.5 9.937L21.635 11.518A0.5 0.5 0 0 1 21.635 12.482L15.5 14.063A2 2 0 0 0 14.063 15.5L12.481 21.635A0.5 0.5 0 0 1 11.518 21.635z", line: "M20 3V7M22 5H18M4 17V19M5 18H3", fat: true, ..NONE },
        Sign::Battery => Art { thin: "M10 14V10M22 14V10M6 14V10M4 6H16A2 2 0 0 1 18 8V16A2 2 0 0 1 16 18H4A2 2 0 0 1 2 16V8A2 2 0 0 1 4 6z", body: "M4 6H16A2 2 0 0 1 18 8V16A2 2 0 0 1 16 18H4A2 2 0 0 1 2 16V8A2 2 0 0 1 4 6z", cut: "M10 14V10M6 14V10", line: "M22 14V10", fat: true, ..NONE },
        Sign::Font(_) => NONE,
    }
}

const ACROSS: &str = "M3.4 3.4l17.2 17.2";
const RUNE: &str = "M6.8 7.4l10.4 9.2-5.2 4.6V2.8l5.2 4.6L6.8 16.6";
const WAVES: [&str; 2] = ["M16.3 9a4.3 4.3 0 0 1 0 6", "M19 6.3a8.1 8.1 0 0 1 0 11.4"];
/// From the dot outwards.
const BARS: [&str; 2] = ["M6.6 13.6a7.9 7.9 0 0 1 10.8 0", "M2.6 9.2a13.6 13.6 0 0 1 18.8 0"];
const THIN_BARS: [&str; 4] = ["M12 20h.01", "M8.5 16.429a5 5 0 0 1 7 0", "M5 12.859a10 10 0 0 1 14 0", "M2 8.82a15 15 0 0 1 20 0"];
const THIN_CONE: &str = "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z";
const THIN_WAVES: [&str; 2] = ["M16 9a5 5 0 0 1 0 6", "M19.364 18.364a9 9 0 0 0 0-12.728"];
const BOLT: &str = "M13.6 3.2L6.4 13.2h4.6l-.9 7.6 7.4-10.2h-4.7z";
/// How much is left of the colour where there could be more, but is not.
const FAINT: f32 = 0.3;
/// Below this size there is no room for something round behind a sign.
const SMALL: f32 = 12.0;

struct Pen<'a, 'c> {
    p: &'a Painter<'c>,
    c: &'a Palette,
    col: Color,
}
impl Pen<'_, '_> {
    fn canvas(&self) -> &Canvas {
        self.p.canvas
    }
    fn draw(&self, d: &str, how: &Paint) {
        if let Some(path) = Path::from_svg(d).filter(|_| !d.is_empty()) {
            self.canvas().draw_path(&path, how);
        }
    }
    fn fill(&self, d: &str, col: Color) {
        self.draw(d, &ink(col));
    }
    fn stroke(&self, d: &str, width: f32, col: Color) {
        let mut p = ink(col);
        p.set_style(paint::Style::Stroke).set_stroke_width(width).set_stroke_cap(PaintCap::Round).set_stroke_join(PaintJoin::Round);
        self.draw(d, &p);
    }
    /// Something that things can be cut out of. The glass is seen through the cut.
    fn sheet(&self, wide: f32, draw: impl FnOnce()) {
        let all = skia_safe::Rect::from_ltrb(-1.0, -1.0, wide + 1.0, 25.0);
        self.canvas().save_layer(&SaveLayerRec::default().bounds(&all));
        draw();
        self.canvas().restore();
    }
    fn erase(&self, draw: impl FnOnce()) {
        let mut p = Paint::default();
        p.set_blend_mode(BlendMode::DstOut);
        self.canvas().save_layer(&SaveLayerRec::default().paint(&p));
        draw();
        self.canvas().restore();
    }
    fn dim(&self, there: bool) -> Color {
        self.col.alpha(self.col.a * if there { 1.0 } else { FAINT })
    }
    fn warm(&self, s: Sign) -> Color {
        if s == Sign::CloudMoon {
            self.c.dim
        } else {
            self.c.warn
        }
    }
    /// Wi-Fi as a wedge that is filled as far as it reaches.
    fn wedge(&self, d: &str, bars: u32, col: Color) {
        let form = |col| {
            let mut p = ink(col);
            p.set_style(paint::Style::StrokeAndFill).set_stroke_width(2.0).set_stroke_join(PaintJoin::Round);
            self.draw(d, &p);
        };
        if bars >= 4 {
            return form(col);
        }
        form(self.dim(false));
        let reach = [0.0, 8.0, 11.0, 14.0][bars as usize];
        self.canvas().save();
        self.canvas().clip_path(&Path::circle((12.0, 20.6), reach, None), ClipOp::Intersect, true);
        form(col);
        self.canvas().restore();
    }

    fn thin(&self, s: Sign) {
        let (w, a) = (1.9, art(s));
        match s {
            Sign::Wifi(bars) => THIN_BARS.iter().zip(1..).for_each(|(d, n)| self.stroke(d, w, self.dim(bars >= n))),
            Sign::Sound(v) => {
                self.stroke(THIN_CONE, w, self.col);
                THIN_WAVES.iter().zip(1..).for_each(|(d, n)| self.stroke(d, w, self.dim(waves(v) >= n)));
            }
            _ => self.stroke(a.thin, w, self.col),
        }
    }
    /// A form with what is cut out of it, as one path: there are many of them in a panel, and a layer for each would be slow.
    fn cast(&self, a: &Art, w: f32) {
        thread_local!(static CAST: RefCell<HashMap<usize, Path>> = RefCell::default());
        let path = CAST.with_borrow_mut(|all| all.entry(a.thin.as_ptr() as usize).or_insert_with(|| cast(a, w)).clone());
        self.canvas().draw_path(&path, &ink(self.col));
    }
    fn solid(&self, s: Sign) {
        let (a, w) = (art(s), 2.3);
        if a.fat {
            return self.cast(&a, w);
        }
        match s {
            Sign::Wifi(bars) => return self.wedge(a.body, bars, self.col),
            Sign::Sound(v) => WAVES.iter().zip(1..).for_each(|(d, n)| self.stroke(d, w, self.dim(waves(v) >= n))),
            _ => {}
        }
        let whole = || {
            self.fill(a.sun, self.warm(s));
            if !a.sun.is_empty() {
                self.erase(|| self.stroke(a.body, 1.8, Color::BLACK));
            }
            self.fill(a.body, if a.off { self.dim(false) } else { self.col });
            if !a.cut.is_empty() || !a.hole.is_empty() || a.off {
                self.erase(|| {
                    self.stroke(a.cut, 2.1, Color::BLACK);
                    self.fill(a.hole, Color::BLACK);
                    if a.off {
                        self.stroke(ACROSS, 5.4, Color::BLACK);
                    }
                });
            }
        };
        if [a.sun, a.cut, a.hole].iter().all(|d| d.is_empty()) && !a.off {
            self.fill(a.body, self.col);
        } else {
            self.sheet(24.0, whole);
        }
        self.stroke(a.line, w, self.col);
        self.stroke(a.wet, w, self.c.accent);
        if a.off {
            self.stroke(ACROSS, w, self.col);
        }
    }
    fn two(&self, s: Sign) {
        // On the accent itself there is no second colour.
        let other = if self.col == self.c.on_accent { self.col } else { self.c.accent };
        let (a, w, tint) = (art(s), 1.8, other.alpha(0.42));
        match s {
            Sign::Menu => {
                let part = |x: f32, y: f32, col| self.p.fill(rect(x, y, 8.0, 8.0), 2.4, col);
                [(3.0, 3.0), (13.0, 13.0)].iter().for_each(|p| part(p.0, p.1, self.col));
                [(13.0, 3.0), (3.0, 13.0)].iter().for_each(|p| part(p.0, p.1, other.alpha(0.75)));
                return;
            }
            Sign::Wifi(bars) => {
                self.fill(a.body, tint);
                self.p.circle(12.0, 18.4, 2.0, self.dim(bars >= 1));
                self.stroke("M6 13a9 9 0 0 1 12 0", w, self.dim(bars >= 2));
                self.stroke("M2.2 8.8a14.6 14.6 0 0 1 19.6 0", w, self.dim(bars >= 3));
                return;
            }
            Sign::Sound(v) => WAVES.iter().zip(1..).for_each(|(d, n)| self.stroke(d, w, self.dim(waves(v) >= n))),
            _ => {}
        }
        if !a.sun.is_empty() {
            self.sheet(24.0, || {
                self.fill(a.sun, self.warm(s));
                self.erase(|| self.fill(a.body, Color::BLACK));
            });
        }
        self.fill(a.body, tint);
        if a.fat {
            return self.stroke(a.thin, w, self.col);
        }
        self.stroke(a.body, w, self.col);
        self.stroke(a.cut, w, self.col);
        self.fill(a.hole, self.col);
        self.stroke(a.line, w, self.col);
        self.stroke(a.wet, w, self.c.accent);
        if a.off {
            self.stroke(ACROSS, 2.2, self.col);
        }
    }
    fn live(&self, s: Sign) {
        let part = |x: f32, y: f32, w: f32, h: f32, q: f32| self.p.stroke(rect(x, y, w, h), q, 2.4, self.col);
        match s {
            Sign::Menu => {
                [(3.0, 3.0), (3.0, 13.0), (13.0, 13.0)].iter().for_each(|p| self.p.fill(rect(p.0, p.1, 8.0, 8.0), 2.6, self.col));
                self.p.circle(17.0, 7.0, 4.0, self.c.accent);
            }
            Sign::Cpu => {
                part(3.8, 3.8, 16.4, 16.4, 5.2);
                self.stroke(art(s).line, 2.4, self.col);
                self.p.fill(rect(9.4, 9.4, 5.2, 5.2), 1.6, self.c.accent);
            }
            Sign::Memory(v) => {
                part(1.2, 4.4, 21.6, 13.4, 4.2);
                self.p.fill(rect(5.0, 8.2, (14.0 * v.clamp(0.0, 1.0)).max(2.4), 5.8), 1.3, self.c.accent);
                self.stroke("M6 20.8v-.5M10 20.8v-.5M14 20.8v-.5M18 20.8v-.5", 2.2, self.col);
            }
            Sign::Wifi(bars) => {
                self.p.circle(12.0, 18.2, 2.3, self.dim(bars >= 1));
                BARS.iter().zip(2..).for_each(|(d, n)| self.stroke(d, 2.9, self.dim(bars >= n)));
            }
            Sign::Bluetooth => self.stroke(RUNE, 2.5, self.col),
            Sign::BluetoothOff => {
                self.sheet(24.0, || {
                    self.stroke(RUNE, 2.5, self.dim(false));
                    self.erase(|| self.stroke(ACROSS, 5.4, Color::BLACK));
                });
                self.stroke(ACROSS, 2.5, self.col);
            }
            _ => self.solid(s),
        }
    }
}
fn cast(a: &Art, w: f32) -> Path {
    let read = |d: &str| Path::from_svg(d).unwrap_or_default();
    let line = |d: &str, w: f32| {
        let mut p = Paint::default();
        p.set_style(paint::Style::Stroke).set_stroke_width(w).set_stroke_cap(PaintCap::Round).set_stroke_join(PaintJoin::Round);
        let mut b = PathBuilder::new();
        path_utils::fill_path_with_paint(&read(d), &p, &mut b, None, None);
        b.detach()
    };
    let steps =
        [(line(a.body, 1.8), PathOp::Union), (line(a.cut, 2.0), PathOp::Difference), (read(a.hole), PathOp::Difference), (line(a.line, if a.body.is_empty() { w + 0.2 } else { w }), PathOp::Union)];
    steps.iter().fold(read(a.body), |all, (part, how)| all.op(part, *how).unwrap_or(all))
}
/// How many of the two waves beside the speaker are heard.
fn waves(v: f32) -> usize {
    ((v * 3.0) as usize).min(2)
}

/// How wide a sign gets, if it is `size` high.
pub fn wide(set: Set, size: f32) -> f32 {
    (size * if set == Set::Badge { 1.2 } else { 1.06 }).ceil()
}
/// One in the middle of `a`.
pub fn draw(p: &Painter, c: &Palette, set: Set, s: Sign, a: Rect, size: f32, col: Color) {
    if let Sign::Font(glyph) = s {
        return p.icon(glyph, a, size, col);
    }
    let pen = Pen { p, c, col };
    let set = if set == Set::Badge && (size < SMALL || col == c.on_accent || s.plain()) { Set::Solid } else { set };
    let place = |size: f32, wide: f32, draw: &dyn Fn()| {
        let k = size / 24.0;
        p.canvas.save();
        p.canvas.translate((a.cx() - wide * k / 2.0, a.cy() - size / 2.0)).scale((k, k));
        draw();
        p.canvas.restore();
    };
    match set {
        Set::Line => place(size, 24.0, &|| pen.thin(s)),
        Set::Solid => place(size, 24.0, &|| pen.solid(s)),
        Set::Two => place(size, 24.0, &|| pen.two(s)),
        Set::Live => place(size, 24.0, &|| pen.live(s)),
        Set::Badge => {
            p.circle(a.cx(), a.cy(), size * 0.6, behind(c, col));
            place(size * 0.72, 24.0, &|| pen.solid(s));
        }
    }
}
/// What warns also does so behind its sign.
fn behind(c: &Palette, col: Color) -> Color {
    let own = [c.warn, c.bad, c.good].contains(&col);
    (if own { col } else { c.accent }).alpha(0.26)
}

/// How full the battery is, from 0 to 1, whether it is on the mains, and whether its number is wanted.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub full: f32,
    pub plugged: bool,
    pub number: bool,
}
/// Does this set write the number into the battery?
pub fn numbered(set: Set) -> bool {
    matches!(set, Set::Live | Set::Badge)
}
pub fn battery_wide(set: Set, size: f32) -> f32 {
    (size * if set == Set::Badge { 1.2 } else { 1.25 }).ceil()
}
pub fn battery(p: &Painter, c: &Palette, set: Set, b: Cell, a: Rect, size: f32, col: Color) {
    let pen = Pen { p, c, col };
    let v = b.full.clamp(0.0, 1.0);
    let text = format!("{:.0}", v * 100.0);
    let k = size / 24.0 * if set == Set::Badge { 1.2 } else { 1.0 };
    let wide = if set == Set::Badge { 24.0 } else { 30.0 };
    p.canvas.save();
    p.canvas.translate((a.cx() - wide * k / 2.0, a.cy() - 12.0 * k)).scale((k, k));
    let (body, nub) = (rect(1.4, 5.4, 23.6, 13.2), rect(26.4, 9.6, 2.0, 4.8));
    let level = |a: Rect, least: f32| rect(a.x, a.y, (a.w * v).max(least), a.h);
    let zap = |x: f32, y: f32, k: f32, col: Color, around: f32| {
        p.canvas.save();
        p.canvas.translate((x - 12.0 * k, y - 12.0 * k)).scale((k, k));
        pen.stroke(BOLT, 1.0 + around, col);
        pen.fill(BOLT, col);
        p.canvas.restore();
    };
    let write = |x: f32, size: f32, col: Color| p.text(&text, rect(x - 15.0, 0.0, 30.0, 24.0), TextStyle { size, weight: 800, align: Align::Center, color: col, wrap: false });
    // Cut out where it is full, and drawn where it is empty: so it can always be seen.
    let through = |full: Rect, draw: &dyn Fn(Color)| {
        p.clipped(full, || pen.erase(|| draw(Color::BLACK)));
        p.clipped(rect(full.right(), 0.0, 30.0, 24.0), || draw(col));
    };
    match set {
        Set::Line | Set::Two => {
            let edge = if b.plugged && col == c.good { c.text } else { col };
            p.stroke(body, 4.6, 1.8, edge);
            p.fill(nub, 1.0, edge);
            if set == Set::Line && b.plugged {
                zap(13.2, 12.0, 0.62, col, 0.0);
            } else {
                let ink = if set == Set::Two && [c.text, c.dim].contains(&col) { c.accent } else { col };
                let full = level(rect(4.2, 8.2, 18.0, 7.6), 2.4);
                pen.sheet(30.0, || {
                    p.fill(full, 2.1, ink);
                    if b.plugged {
                        through(full, &|col| zap(13.2, 12.0, 0.44, col, 0.0));
                    }
                });
            }
        }
        Set::Solid | Set::Live => pen.sheet(30.0, || {
            p.fill(body, 4.6, pen.dim(false));
            p.fill(nub, 1.0, col.alpha(col.a * 0.45));
            let full = level(body, 2.0);
            p.clipped(full, || p.fill(body, 4.6, col));
            if b.number && set == Set::Live {
                // It makes room for the bolt.
                let x = if b.plugged && text.len() > 2 { 11.4 } else { body.cx() };
                through(full, &|col| write(x, if text.len() > 2 { 9.6 } else { 11.0 }, col));
                if b.plugged {
                    pen.erase(|| zap(25.0, 6.4, 0.46, Color::BLACK, 5.0));
                    zap(25.0, 6.4, 0.46, col, 0.0);
                }
            } else if b.plugged {
                through(full, &|col| zap(13.2, 12.0, 0.62, col, 0.0));
            }
        }),
        Set::Badge => {
            let ink = if [c.text, c.dim].contains(&col) { c.accent } else { col };
            p.ring(12.0, 12.0, 10.4, 2.4, v, ink, pen.dim(false));
            if b.plugged {
                zap(12.0, 12.0, 0.56, ink, 0.0);
            } else if b.number {
                write(12.0, if text.len() > 2 { 7.8 } else { 9.6 }, col);
            } else {
                zap(12.0, 12.0, 0.5, pen.dim(false), 0.0);
            }
        }
    }
    p.canvas.restore();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::color::rgb;
    use crate::draw::paint::Fonts;

    #[rustfmt::skip]
    const ALL: [Sign; 159] = [
        Sign::Menu, Sign::Cpu, Sign::Memory(0.5), Sign::Agents, Sign::Sun, Sign::Moon, Sign::CloudSun, Sign::CloudMoon, Sign::Cloud, Sign::Fog,
        Sign::Rain, Sign::Pour, Sign::Snow, Sign::Storm, Sign::Wifi(2), Sign::WifiOff, Sign::Wired, Sign::Bluetooth, Sign::BluetoothOff, Sign::Headphones,
        Sign::Speaker, Sign::Mouse, Sign::Keyboard, Sign::Phone, Sign::Sound(0.5), Sign::Mute, Sign::Bell, Sign::Mic, Sign::MicOff, Sign::Camera, Sign::Record,
        Sign::Update, Sign::Gift, Sign::Alarm, Sign::Quiet, Sign::Awake, Sign::Unlocked, Sign::Calendar, Sign::Play, Sign::Pause, Sign::Next,
        Sign::Prev, Sign::Close, Sign::Add, Sign::Minus, Sign::Left, Sign::Right, Sign::Up, Sign::Down, Sign::Check, Sign::Timer,
        Sign::Focus, Sign::Music, Sign::Todo, Sign::Gpu, Sign::Disk, Sign::Heat, Sign::Network, Sign::Shot, Sign::Picker, Sign::Theme,
        Sign::Lock, Sign::Settings, Sign::Power, Sign::Saver, Sign::Balanced, Sign::Fast, Sign::App, Sign::Clear, Sign::Search, Sign::Clipboard,
        Sign::Text, Sign::Link, Sign::Picture, Sign::File, Sign::Files, Sign::Copy, Sign::Delete, Sign::Open, Sign::Globe, Sign::Refresh,
        Sign::Terminal, Sign::Drop, Sign::Strip, Sign::Pill, Sign::Swap, Sign::Info, Sign::Pills, Sign::Screen, Sign::Star, Sign::StarOff,
        Sign::Book, Sign::Bolt, Sign::Tune, Sign::Install, Sign::Snow2, Sign::Leave, Sign::History, Sign::Undo, Sign::Again, Sign::Chip,
        Sign::Clock, Sign::Page, Sign::Voice, Sign::Shield, Sign::Saves, Sign::Shapes, Sign::Key, Sign::Eye, Sign::Hidden, Sign::Switch,
        Sign::Pad, Sign::Package, Sign::Swatch, Sign::Play2, Sign::Move, Sign::ArrowUp, Sign::ArrowDown, Sign::ArrowLeft, Sign::ArrowRight, Sign::Dock,
        Sign::Corner, Sign::Pen, Sign::Pencil, Sign::Magic, Sign::Bug, Sign::Code, Sign::Qr, Sign::Laptop, Sign::Touch, Sign::Finger,
        Sign::Safe, Sign::Brain, Sign::Smile, Sign::Scan, Sign::Share, Sign::Turn, Sign::Inbox, Sign::Folder, Sign::Puzzle, Sign::Words,
        Sign::Flag, Sign::Server, Sign::Branch, Sign::Pulse, Sign::People, Sign::Layout, Sign::Layers, Sign::Columns, Sign::Square, Sign::Dashed,
        Sign::Letters, Sign::Contrast, Sign::Heart, Sign::Plug, Sign::Box, Sign::Cloud2, Sign::Sparkles, Sign::Battery,
    ];
    /// How much of a picture of 60 x 60 is covered, and whether something touches its edge.
    fn covered(draw: impl FnOnce(&Painter, &Palette)) -> (usize, bool) {
        let mut s = skia_safe::surfaces::raster_n32_premul((60, 60)).unwrap();
        let fonts = Fonts::new("");
        draw(&Painter { canvas: s.canvas(), fonts: &fonts, size: (60.0, 60.0) }, &Palette::new(true, rgb(0x7fbbb3), 0.7));
        let i = s.image_snapshot();
        let px = i.peek_pixels().unwrap();
        let on = |x: i32, y: i32| px.get_color((x, y)).a() > 40;
        let all = (0..60).flat_map(|y| (0..60).map(move |x| (x, y)));
        (all.clone().filter(|p| on(p.0, p.1)).count(), all.filter(|p| p.0 % 59 < 5 || p.1 % 59 < 5).any(|p| on(p.0, p.1)))
    }
    #[test]
    fn every_sign_is_there_in_every_set_and_stays_in_its_place() {
        for (name, set) in SETS {
            for s in ALL {
                let (n, out) = covered(|p, c| draw(p, c, set, s, rect(0.0, 0.0, 60.0, 60.0), 40.0, c.text));
                assert!(n > 90 && !out, "{name} {s:?}: {n} {out}");
            }
        }
    }
    #[test]
    fn a_form_is_written_so_that_it_can_be_read() {
        for s in ALL {
            let a = art(s);
            for d in [a.thin, a.body, a.cut, a.hole, a.line, a.sun, a.wet].into_iter().filter(|d| !d.is_empty()) {
                assert!(Path::from_svg(d).is_some_and(|p| !p.is_empty()), "{s:?} {d}");
            }
            assert!(!a.thin.is_empty() && !(a.body.is_empty() && a.line.is_empty()), "{s:?}");
        }
    }
    #[test]
    fn more_is_more() {
        for (name, set) in SETS {
            let cell = |full| covered(|p, c| battery(p, c, set, Cell { full, plugged: false, number: false }, rect(0.0, 0.0, 60.0, 60.0), 40.0, c.text)).0;
            assert!(cell(1.0) >= cell(0.1), "{name}");
        }
        assert_eq!((waves(0.1), waves(0.5), waves(1.3)), (0, 1, 2));
    }
    #[test]
    fn a_name_that_nobody_knows_is_the_usual_one() {
        assert!(Set::of("two-tone") == Set::Two && Set::of("sparkling") == Set::Live);
    }
}
