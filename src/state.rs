//! Everything that is known, and what an action does to it. Nothing here touches the desktop: what has to happen outside
//! comes back as an `Effect`.
use crate::config::Config;
use crate::draw::color::{Color, Palette};
use crate::logic::date::{countdown, Date};
use crate::logic::edit::TextBox;
use crate::logic::i18n::{self, tr};
use crate::logic::quickadd;
use crate::logic::stash::Sort;
use crate::logic::store::{KeptTimer, OwnEvent, Todo};
use crate::panels::clipboard::Clips;
use crate::panels::moments::{Moment, News};
use crate::panels::notifications::{Deck, Tab};
use crate::panels::settings::{Page, Update};
use crate::panels::start::Start;
use crate::panels::windows::Wins;
use crate::sources::{agents, apps::App, clips, desk::Desk, devices, facts, menu, notes, omarchy, stats::Stats, tray, update, volume::Sound, weather::Weather};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Todo,
    Agenda,
    Timer,
    /// The search in what was copied.
    Clips,
    /// And the one for programs and settings.
    Start,
    /// And the one for windows.
    Wins,
    /// And the one for settings.
    Find,
    /// What somebody is called.
    Name,
    /// The password of a network.
    Secret,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Toggle,
    Next,
    Prev,
    /// To this second.
    Seek(f64),
}

/// The pills of the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Isle {
    /// The menu of Omarchy and the workspaces.
    Start,
    Apps,
    Cpu,
    Memory,
    /// The one in the middle, which says what goes on.
    Pill,
    /// The tray, and what has a panel in Omarchy.
    Extras,
    Status,
}
impl Isle {
    pub fn named(s: &str) -> Option<Isle> {
        Some(match s {
            "start" => Isle::Start,
            "apps" => Isle::Apps,
            "cpu" => Isle::Cpu,
            "memory" => Isle::Memory,
            "pill" => Isle::Pill,
            "extras" => Isle::Extras,
            "status" => Isle::Status,
            _ => return None,
        })
    }
}

/// What a pill can grow into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Home,
    Quick,
    Wifi,
    Bluetooth,
    Sound,
    Weather,
    System,
    /// The menu of an icon in the tray.
    Menu,
    /// What was copied.
    Clips,
    /// The menu of Omarchy, and the programs.
    Start,
    /// Alt+Tab.
    Windows,
    /// The coding agents.
    Agents,
    /// Our own settings.
    Settings,
    Display,
    Battery,
}

/// What can be dragged to a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slide {
    Song,
    Volume,
    Light,
    Mic,
    /// The program that plays this stream.
    Program(u32),
    /// A setting that is a number.
    Amount(&'static str),
}

/// The switches of Omarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Quiet,
    Night,
    Awake,
}

/// What a click means.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    /// Open the home panel, or close it.
    Toggle,
    Close,
    Media(Cmd),
    Slide(Slide),
    /// Open this one, or close it.
    Open(Panel),
    /// A menu of Omarchy.
    OmarchyMenu(&'static str),
    /// A panel of Omarchy: the id of its widget, or only the last word of it.
    OmarchyPanel(String),
    /// A program, and whether the panel should be out of the way first.
    Run(&'static [&'static str]),
    Workspace(i64),
    /// So many workspaces further.
    Beside(i64),
    /// The windows of a program: go to the next one, or close the one that was used last.
    Window(String),
    CloseWindow(String),
    Language,
    Switch(Switch),
    Radio(bool),
    Join(usize),
    Bluetooth(bool),
    Device(String, bool),
    Output(String),
    Mute,
    /// The same for the microphone.
    Deaf,
    Input(String),
    Quieten(u32),
    /// Look for Bluetooth devices, and pair the one with this address.
    Scan,
    Pair(String),
    /// Change something about the displays or the battery, then look again.
    Change(Vec<String>, facts::Ask),
    /// Which display is shown.
    Screen(usize),
    /// This mode of power.
    Power(String),
    /// Something in the menu of Omarchy that is done at once.
    Entry(&'static [&'static str]),
    /// Louder or quieter by so many percent.
    Louder(i32),
    /// The same for the light of the display.
    Brighter(i32),
    /// The next power mode.
    Mode,
    Tray(String),
    TrayMenu(String),
    TrayChoose(i32),
    /// Minutes.
    Timer(u32),
    Focus,
    Stopwatch,
    TimerPause,
    TimerStop,
    Snooze,
    ToastClose,
    Field(Field),
    Submit(Field),
    TodoDone(usize),
    TodoDelete(usize),
    Day(Date),
    Month,
    EventDelete(usize),
    Tab(Tab),
    /// A click on a notification.
    Note(u64),
    /// One of its buttons.
    NotePress(u64, usize),
    NoteAway(u64),
    /// The list of them, or close it.
    Notes,
    NotesClear,
    /// Something that was copied: put it where somebody was writing, or only copy it again.
    Clip(u64),
    ClipCopy(u64),
    ClipOpen(u64),
    ClipAway(u64),
    /// All of them, after a question.
    ClipsClear,
    ClipsKeep,
    ClipsSort(Sort),
    /// Something in the menu: open it, start it, do it.
    Pick(String),
    StartBack,
    /// Uninstall a program, after a question.
    AppAway(String),
    AppStays,
    /// Start one of the coding agents, or make it the one that starts from now on.
    Agent(usize),
    AgentChoose(usize),
    AgentsFresh,
    /// A page of the settings.
    Settings(Page),
    /// One of them, by its name in the file.
    Set(&'static str, toml::Value),
    /// Open the list of what there is for a setting, or close it.
    Choose(&'static str),
    SettingsReset,
    /// Open the file they are in.
    SettingsFile,
    /// Look for a new version, or bring the one that was found.
    Update,
    /// Our page on GitHub.
    Page,
    /// To this window, by its address, or close it.
    Go(String),
    Shut(String),
}

/// What has to be done outside.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Media(Cmd),
    SaveTodos,
    SaveEvents,
    SaveTimer,
    /// Something is over that somebody waits for.
    Chime,
    Run(Vec<String>),
    /// Run it, then look at the switches again.
    Switch(Vec<String>),
    /// What Hyprland should do, in its new language and in the old one.
    Desk(String, String),
    /// To the window with this address, which may have been minimized.
    Focus(String, bool),
    Language,
    OmarchyMenu(&'static str),
    OmarchyPanel(String),
    Devices(devices::Ask),
    Facts(facts::Ask),
    Tray(tray::Ask),
    Volume(f32),
    /// These streams, or without any the microphone.
    Loud(Vec<u32>, f32),
    Light(f32),
    Note(notes::Say),
    SaveNotes,
    Clips(clips::Ask),
    Menu(menu::Ask),
    Agents(agents::Ask),
    /// Write a setting down, and do what it means outside.
    Set(&'static str, toml::Value),
    /// This setting is another one, for as long as its slider moves.
    Moves(&'static str),
    SettingsFile,
    Update(update::Ask),
    /// Say that there is this version.
    Tell(crate::logic::release::Version),
    /// Copy this, but do not keep it.
    Secret(String),
}

/// What plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// Its name on the bus.
    pub player: String,
    pub title: String,
    pub artist: String,
    pub art: String,
    pub playing: bool,
    /// In seconds, at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
}
impl Track {
    pub fn now(&self) -> f64 {
        let gone = if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        let v = self.position + gone;
        if self.duration > 0.0 {
            v.min(self.duration)
        } else {
            v
        }
    }
}

pub struct Cover {
    pub image: skia_safe::Image,
    /// The colour that covers most of it.
    pub color: Option<Color>,
}

/// Something the pill says for a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Volume {
        value: f32,
        muted: bool,
    },
    Light(f32),
    /// The microphone hears nothing, or hears again.
    Mic {
        deaf: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Timer {
    /// In seconds; 0 for a stopwatch.
    pub total: i64,
    /// When it ends, or for a stopwatch when it began.
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn new(secs: i64, focus: bool) -> Timer {
        Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus }
    }
    /// A stopwatch that has been going for so long.
    pub fn up(gone: Duration) -> Timer {
        let now = Instant::now();
        Timer { total: 0, ends: now.checked_sub(gone).unwrap_or(now), paused: None, focus: false }
    }
    pub fn counts_up(&self) -> bool {
        self.total == 0
    }
    /// What is left, or what has passed on a stopwatch.
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| if self.counts_up() { self.ends.elapsed() } else { self.ends.saturating_duration_since(Instant::now()) })
    }
    pub fn over(&self) -> bool {
        !self.counts_up() && self.paused.is_none() && self.left().is_zero()
    }
    /// The time to show, and how much of the ring is full.
    pub fn shown(&self) -> (String, f32) {
        let left = self.left().as_secs_f32();
        if self.counts_up() {
            (countdown(left as i64), left % 60.0 / 60.0)
        } else {
            (countdown(left.ceil() as i64), left / self.total as f32)
        }
    }
    pub fn kept(&self, utc: i64) -> KeptTimer {
        KeptTimer { total: self.total, left: self.left().as_millis() as i64, at: utc, paused: self.paused.is_some(), focus: self.focus }
    }
    pub fn from_kept(k: &KeptTimer, utc: i64) -> Option<Timer> {
        let left = Duration::from_millis(k.now(utc)? as u64);
        let mut t = if k.total == 0 { Timer::up(left) } else { Timer { total: k.total, ends: Instant::now() + left, paused: None, focus: k.focus } };
        t.paused = k.paused.then_some(left);
        Some(t)
    }
}

/// A timer that has ended. It stays until somebody has seen it, or for some minutes.
#[derive(Clone, Debug)]
pub struct Toast {
    pub title: String,
    pub body: String,
    pub until: Instant,
}

/// What the pill shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Level(Level),
    /// A notification.
    Note(u64),
    Toast,
    /// Something that has just happened.
    Moment(Moment),
    /// The screen is recorded since then.
    Recording(Instant),
    Timer,
    Media,
    /// Something in the calendar: when it starts, and what it is.
    Next(i64, String),
    Idle,
}

/// How long a paused song stays in the pill.
const PAUSED: Duration = Duration::from_secs(60);
/// How long a change of the volume or the brightness is shown.
const LEVEL: Duration = Duration::from_millis(1600);
/// How long before something in the calendar the pill speaks of it, in seconds.
const SOON: i64 = 10 * 60;

pub struct State {
    pub cfg: Config,
    pub pal: Palette,
    /// Local time, in seconds as if it was UTC.
    pub now: i64,
    /// How far that is ahead of UTC, in seconds.
    pub ahead: i64,
    pub open: Option<Panel>,
    /// The pointer is on the pill.
    pub over: bool,
    /// How the strip hides.
    pub away: crate::hide::Hiding,
    /// The setting whose choices are open, and where its button is in the panel.
    pub choice: Option<(&'static str, f32)>,
    /// How tall a panel may be, and how wide the screen is.
    pub room: f32,
    pub wide: f32,
    pub track: Option<Track>,
    pub cover: Option<Cover>,
    pub paused_at: Option<Instant>,
    pub level: Option<(Level, Instant)>,
    pub timer: Option<Timer>,
    pub toast: Option<Toast>,
    pub news: News,
    pub deck: Deck,
    pub tab: Tab,
    pub clips: Clips,
    pub start: Start,
    pub wins: Wins,
    pub todos: Vec<Todo>,
    pub own: Vec<OwnEvent>,
    /// The day that is chosen in the calendar, and whether all of its month is shown.
    pub day: Date,
    pub month: bool,
    pub field: Option<Field>,
    pub drafts: HashMap<Field, TextBox>,
    /// What is being dragged, and where to.
    pub sliding: Option<(Slide, f32)>,

    pub desk: Desk,
    pub apps: HashMap<String, App>,
    pub net: devices::Net,
    pub bluetooth: devices::Bluetooth,
    pub power: devices::Power,
    pub sound: Sound,
    /// How bright the screen is; `None`: that cannot be changed.
    pub light: Option<f32>,
    /// Omarchy asks us before it shows one of these two.
    pub levels: bool,
    pub weather: Option<Weather>,
    pub cities: Vec<(String, i64)>,
    pub switches: omarchy::Switches,
    /// What is on the bar of Omarchy, in its order; nothing: nobody knows.
    pub bar: Vec<String>,
    pub extras: Vec<omarchy::Extra>,
    pub tray: Vec<tray::Item>,
    /// Whose menu is open, and what is in it.
    pub menu: Option<(String, Vec<tray::Line>)>,
    /// `None`: nobody has looked yet.
    pub networks: Option<Vec<devices::Network>>,
    /// The network whose password is being typed.
    pub joins: Option<String>,
    /// Devices that could be paired.
    pub near: Vec<devices::Device>,
    pub screens: Vec<facts::Screen>,
    pub screen: usize,
    /// How large text is in Omarchy.
    pub letters: i64,
    pub cell: facts::Cell,
    pub link: facts::Link,
    pub card: Option<facts::Card>,
    /// What was asked for and is not done yet: a network or a device.
    pub busy: Option<String>,
    pub failed: Option<String>,
    pub stats: Stats,
    pub agents: agents::Agents,
    /// The page of the settings, and whether somebody was asked if all of them should go.
    pub page: Page,
    pub sure: bool,
    /// The space above the strip is as in Hyprland.
    pub follow: bool,
    pub update: Update,
}

impl State {
    pub fn new(cfg: Config, pal: Palette, now: i64) -> State {
        State {
            cfg,
            pal,
            now,
            ahead: 0,
            open: None,
            over: false,
            away: Default::default(),
            choice: None,
            room: 2000.0,
            wide: 1440.0,
            track: None,
            cover: None,
            paused_at: None,
            level: None,
            timer: None,
            toast: None,
            news: News::default(),
            deck: Deck::default(),
            tab: Tab::Todos,
            clips: Clips::default(),
            start: Start::default(),
            wins: Wins::default(),
            todos: vec![],
            own: vec![],
            day: Date::of(now),
            month: false,
            field: None,
            drafts: HashMap::new(),
            sliding: None,
            desk: Desk::default(),
            apps: HashMap::new(),
            net: Default::default(),
            bluetooth: Default::default(),
            power: Default::default(),
            sound: Sound::default(),
            light: None,
            levels: false,
            weather: None,
            cities: vec![],
            switches: Default::default(),
            bar: vec![],
            extras: vec![],
            tray: vec![],
            menu: None,
            networks: None,
            joins: None,
            near: vec![],
            screens: vec![],
            screen: 0,
            letters: 12,
            cell: Default::default(),
            link: Default::default(),
            card: None,
            busy: None,
            failed: None,
            stats: Stats::default(),
            agents: Default::default(),
            page: Page::default(),
            sure: false,
            follow: false,
            update: Update::default(),
        }
    }
    /// The pills that somebody has chosen, from left to right.
    pub fn row(&self) -> Vec<Isle> {
        let mut v: Vec<Isle> = vec![];
        for i in self.cfg.order.iter().filter_map(|n| Isle::named(n)) {
            if !v.contains(&i) {
                v.push(i);
            }
        }
        if !v.contains(&Isle::Pill) {
            v.insert(v.len() / 2, Isle::Pill);
        }
        v
    }
    /// The pill a panel grows from.
    pub fn host(&self, p: Panel) -> Isle {
        let wish = match p {
            Panel::Home | Panel::Clips | Panel::Windows | Panel::Settings => Isle::Pill,
            Panel::Start => Isle::Start,
            Panel::System => Isle::Cpu,
            Panel::Menu | Panel::Agents => Isle::Extras,
            _ => Isle::Status,
        };
        if self.isles().contains(&wish) {
            wish
        } else {
            Isle::Pill
        }
    }
    /// Something about the computer that was asked for.
    pub fn learn(&mut self, f: facts::Fact) {
        match f {
            facts::Fact::Screens(all, letters) => {
                (self.screens, self.letters) = (all, letters);
                if self.screen >= self.screens.len() {
                    self.screen = self.screens.iter().position(|s| s.focused).unwrap_or(0);
                }
            }
            facts::Fact::Cell(c) => self.cell = c,
            facts::Fact::Link(l) => self.link = l,
            facts::Fact::Card(c) => self.card = c,
        }
    }
    /// Where something of ours is on the bar of Omarchy; `None`: somebody does not want it there.
    pub fn place(&self, what: &str) -> Option<usize> {
        let kinds: &[&str] = match what {
            "keyboard" => &["keyboard-layout"],
            "sound" => &["audio"],
            "display" => &["monitor"],
            "battery" => &["power", "battery"],
            w @ ("weather" | "network" | "bluetooth" | "microphone") => &[w],
            _ => return Some(0),
        };
        let at = self.bar.iter().position(|k| kinds.contains(&k.as_str()));
        // Nobody misses a microphone that was never there.
        at.or_else(|| ((self.bar.is_empty() || !self.cfg.same_bar) && what != "microphone").then_some(0))
    }
    /// Is this in the pill at the right?
    pub fn shows(&self, what: &str) -> bool {
        self.cfg.shows(what) && self.place(what).is_some()
    }
    /// What there is in the way of extras, without what is not in use right now.
    pub fn extras(&self) -> impl Iterator<Item = &omarchy::Extra> {
        self.extras.iter().filter(|e| match e.id.rsplit('.').next() {
            Some("camera") => self.switches.camera,
            Some("mv7plus") => self.sound.inputs.iter().any(|i| i.1.contains("MV7")),
            _ => true,
        })
    }
    /// The programs with windows, in the order of their first one: the class, and how many it has.
    pub fn programs(&self) -> Vec<(&str, usize)> {
        let mut v: Vec<(&str, usize)> = vec![];
        for w in &self.desk.windows {
            match v.iter_mut().find(|p| p.0 == w.class) {
                Some(p) => p.1 += 1,
                None => v.push((&w.class, 1)),
            }
        }
        v
    }
    pub fn window(&self) -> Option<&crate::sources::desk::Window> {
        self.desk.windows.iter().find(|w| w.address == self.desk.active)
    }
    /// The value of a slider, also while it is dragged.
    pub fn slide(&self, s: Slide, now: f32) -> f32 {
        self.sliding.filter(|d| d.0 == s).map_or(now, |d| d.1)
    }
    /// It was dragged to here.
    pub fn slid(&mut self, s: Slide, v: f32) -> Vec<Effect> {
        match s {
            // The player is told once it is let go.
            Slide::Song => vec![],
            Slide::Volume => {
                (self.sound.volume, self.sound.muted) = (v, false);
                vec![Effect::Volume(v)]
            }
            Slide::Light => {
                self.light = Some(v);
                vec![Effect::Light(v)]
            }
            Slide::Mic => {
                (self.sound.mic, self.sound.deaf) = (v, false);
                vec![Effect::Loud(vec![], v)]
            }
            Slide::Program(id) => {
                let Some(p) = self.sound.programs.iter_mut().find(|p| p.streams.first() == Some(&id)) else { return vec![] };
                (p.volume, p.muted) = (v, false);
                vec![Effect::Loud(p.streams.clone(), v)]
            }
            Slide::Amount(key) => {
                let set = self.set(key, Config::at(key, v));
                set.iter().map(|_| Effect::Moves(key)).collect()
            }
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    /// The song, unless it has been paused for a while.
    pub fn music(&self) -> Option<&Track> {
        self.track.as_ref().filter(|t| t.playing || self.paused_at.is_some_and(|p| p.elapsed() < PAUSED))
    }
    pub fn music_color(&self) -> Color {
        self.cover.as_ref().and_then(|c| c.color).unwrap_or(self.pal.accent)
    }
    pub fn pill(&self) -> Pill {
        match &self.level {
            Some((l, until)) if Instant::now() < *until => Pill::Level(*l),
            _ => self.rests(),
        }
    }
    /// Does the middle pill hang from the edge of the screen? It does for everything that wants to be seen, and for a panel of its own.
    pub fn hangs(&self) -> bool {
        self.open.is_some_and(|p| self.host(p) == Isle::Pill) || matches!(self.pill(), Pill::Level(_) | Pill::Note(_) | Pill::Toast | Pill::Moment(_))
    }
    /// What it shows apart from what only comes for a moment.
    pub fn rests(&self) -> Pill {
        match self.deck.front() {
            Some(n) => Pill::Note(n.key),
            None => self.below(),
        }
    }
    /// And without a notification.
    pub fn below(&self) -> Pill {
        if self.toast.as_ref().is_some_and(|t| Instant::now() < t.until) {
            return Pill::Toast;
        }
        self.moment().map_or_else(|| self.calm(), Pill::Moment)
    }
    /// What is there when nothing wants to be seen: always a pill.
    pub fn calm(&self) -> Pill {
        if let Some(since) = self.records() {
            return Pill::Recording(since);
        }
        if self.timer.is_some() {
            return Pill::Timer;
        }
        if self.cfg.music && self.music().is_some() {
            return Pill::Media;
        }
        let soon = self.own.iter().filter(|_| self.cfg.events).filter(|e| crate::logic::date::minutes(e.start) != 0 && (-60..=SOON).contains(&(e.start - self.now))).min_by_key(|e| e.start);
        soon.map_or(Pill::Idle, |e| Pill::Next(e.start, e.title.clone()))
    }
    /// How long until something changes by itself, apart from what moves. `None`: only with the next minute.
    pub fn wakes(&self) -> Option<Duration> {
        let now = Instant::now();
        let seconds = self.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| {
            // A hair after the full second, when the text is another one.
            let part = t.left().subsec_nanos() as u64;
            Duration::from_nanos(if t.counts_up() { 1_000_000_000 - part } else { part.max(1) }) + Duration::from_millis(2)
        });
        let song = self.track.as_ref().filter(|t| t.playing && t.duration > 0.0).map(|_| Duration::from_secs(1));
        let recorded = self.records().filter(|_| !self.resting()).map(|t| Duration::from_nanos(1_000_000_000 - t.elapsed().subsec_nanos() as u64) + Duration::from_millis(2));
        let ends = [self.level.map(|l| l.1), self.toast.as_ref().map(|t| t.until), self.paused_at.map(|p| p + PAUSED), self.wins.due];
        let ends = ends.into_iter().chain(self.news_next()).flatten().filter(|t| *t > now).chain(self.hides_next()).map(|t| t.saturating_duration_since(now) + Duration::from_millis(2));
        ends.chain(seconds).chain(recorded).chain(song).chain(self.deck.wakes()).min()
    }
    /// The computer has slept for so long. The time of a timer went on.
    pub fn slept(&mut self, gone: Duration) {
        if let Some(t) = self.timer.as_mut().filter(|t| t.paused.is_none()) {
            t.ends = t.ends.checked_sub(gone).unwrap_or_else(Instant::now);
        }
    }
    pub fn show_level(&mut self, l: Level) {
        self.level = Some((l, Instant::now() + LEVEL));
    }
    /// Omarchy is about to show this. The answer: whether it can be seen here instead. It is also asked about what we cannot
    /// see ourselves: a screen with a cable, or a volume that is raised somewhere on its way.
    pub fn level_told(&mut self, l: Level) -> bool {
        let (wanted, slider) = match l {
            Level::Volume { .. } => (self.cfg.volume, matches!(self.open, Some(Panel::Quick | Panel::Sound))),
            Level::Light(_) => (self.cfg.brightness, self.open == Some(Panel::Quick) && self.light.is_some()),
            Level::Mic { .. } => (self.cfg.tells("microphone"), self.open == Some(Panel::Sound)),
        };
        if wanted && self.open.is_none() {
            self.show_level(l);
        }
        wanted && (self.open.is_none() || slider)
    }
    /// The song has changed, or what it does.
    pub fn play(&mut self, t: Option<Track>) {
        self.song_news(t.as_ref());
        let plays = |t: &Option<Track>| t.as_ref().is_some_and(|t| t.playing);
        self.paused_at = match (plays(&self.track), plays(&t)) {
            (_, true) => None,
            (true, false) => Some(Instant::now()),
            _ => self.paused_at,
        };
        if self.track.as_ref().map(|t| &t.art) != t.as_ref().map(|t| &t.art) {
            self.cover = None;
        }
        self.track = t;
    }
    /// Time has passed.
    pub fn tick(&mut self, now: i64) -> Vec<Effect> {
        // Whoever looks at today wants to see the new day at midnight.
        if self.day == self.today() {
            self.day = Date::of(now);
        }
        let before = std::mem::replace(&mut self.now, now);
        self.time_news(before);
        self.show_wins();
        let mut done = self.deck.tick(now - self.ahead);
        let Some(t) = self.timer.take_if(|t| t.over()) else { return done };
        let title = if t.focus { tr("Focus is over") } else { tr("Time is up") };
        self.toast = Some(Toast { title: title.into(), body: i18n::exact(t.total), until: Instant::now() + Duration::from_secs(180) });
        done.extend([Effect::SaveTimer, Effect::Chime]);
        done
    }
    /// The pointer is on the pill, or not any more.
    pub fn hover(&mut self, over: bool) {
        if self.over != over {
            self.over = over;
            self.deck.hover(over);
        }
    }

    // ---- the calendar ----

    pub fn first_day(&self) -> usize {
        match self.cfg.week_starts.as_str() {
            "sunday" => 6,
            "saturday" => 5,
            _ => 0,
        }
    }
    pub fn weeks(&self) -> usize {
        if !self.month {
            return 1;
        }
        let first = Date::new(self.day.y, self.day.m, 1);
        ((first.days() - first.week_start(self.first_day()).days()) as usize + self.day.month_len() as usize).div_ceil(7)
    }
    /// The things of a day, with their places in the list, in order.
    pub fn agenda(&self, day: Date) -> Vec<(usize, &OwnEvent)> {
        let mut v: Vec<_> = self.own.iter().enumerate().filter(|e| Date::of(e.1.start) == day).collect();
        v.sort_by_key(|e| e.1.start);
        v
    }

    // ---- what a click does ----

    pub fn act(&mut self, a: Act) -> Vec<Effect> {
        if a != Act::SettingsReset {
            self.sure = false;
        }
        if !matches!(a, Act::None | Act::Choose(_)) {
            self.choice = None;
        }
        match a {
            Act::None | Act::Slide(_) => vec![],
            Act::Toggle => self.act(Act::Open(Panel::Home)),
            Act::Open(p) if self.open == Some(p) => self.act(Act::Close),
            Act::Open(p) => {
                let mut done = self.act(Act::Close);
                self.open = Some(p);
                self.failed = None;
                self.news.hush();
                match p {
                    Panel::Home => {
                        self.day = self.today();
                        self.toast = None;
                        // What somebody has missed comes first.
                        done.extend(self.deck.tidy());
                        self.tab = if self.deck.unseen() > 0 { Tab::Notes } else { Tab::Todos };
                    }
                    Panel::Settings => drop(self.drafts.insert(Field::Name, TextBox::new(&self.cfg.name))),
                    Panel::Wifi => done.extend([Effect::Devices(devices::Ask::Networks), Effect::Facts(facts::Ask::Link)]),
                    Panel::Display => {
                        self.screen = usize::MAX;
                        done.push(Effect::Facts(facts::Ask::Screens));
                    }
                    Panel::Battery => done.push(Effect::Facts(facts::Ask::Cell)),
                    Panel::System => done.push(Effect::Facts(facts::Ask::Card)),
                    Panel::Clips => done.extend(self.open_clips()),
                    Panel::Windows => self.open_wins(),
                    Panel::Agents => done.extend(self.ask_agents(agents::Ask::Look(self.pal.dark))),
                    _ => {}
                }
                done
            }
            Act::Close => {
                let read = self.open == Some(Panel::Home) && self.tab == Tab::Notes;
                if self.open == Some(Panel::Clips) {
                    self.close_clips();
                }
                if self.open == Some(Panel::Start) {
                    self.close_start();
                }
                self.close_wins();
                self.drafts.remove(&Field::Find);
                self.drafts.remove(&Field::Secret);
                (self.joins, self.near) = (None, vec![]);
                self.open = None;
                self.month = false;
                self.field = None;
                self.sliding = None;
                if read {
                    self.deck.seen()
                } else {
                    vec![]
                }
            }
            Act::Tab(t) => {
                let read = self.tab == Tab::Notes && t != self.tab;
                self.tab = t;
                self.field = None;
                match t {
                    Tab::Notes => self.deck.tidy(),
                    Tab::Todos if read => self.deck.seen(),
                    Tab::Todos => vec![],
                }
            }
            a @ (Act::Note(_) | Act::NotePress(..) | Act::NoteAway(_) | Act::Notes | Act::NotesClear) => self.note_act(a),
            a @ (Act::Clip(_) | Act::ClipCopy(_) | Act::ClipOpen(_) | Act::ClipAway(_) | Act::ClipsClear | Act::ClipsKeep | Act::ClipsSort(_)) => self.clip_act(a),
            a @ (Act::Pick(_) | Act::StartBack | Act::AppAway(_) | Act::AppStays) => self.start_act(a),
            Act::Go(address) => self.go_to(address),
            Act::Shut(address) => vec![Effect::Desk(format!("hl.dsp.window.close({{ window = \"address:{address}\" }})"), format!("closewindow address:{address}"))],
            Act::OmarchyMenu(m) => self.leave(Effect::OmarchyMenu(m)),
            Act::OmarchyPanel(id) => self.leave(Effect::OmarchyPanel(id)),
            Act::Agent(i) => match self.agents.list.get(i).and_then(|a| a.start()) {
                Some(words) => self.leave(Effect::Run(words)),
                None => vec![],
            },
            Act::AgentChoose(i) => {
                let Some(a) = self.agents.list.get(i) else { return vec![] };
                let Some(choice) = a.choice() else { return vec![] };
                let (id, account) = (a.id.clone(), a.account.clone().filter(|a| !a.1).map(|a| a.0));
                // The star moves at once.
                self.agents.chosen = choice.into();
                if account.is_some() {
                    for (n, other) in self.agents.list.iter_mut().enumerate().filter(|o| o.1.id == id) {
                        other.account.iter_mut().for_each(|a| a.1 = n == i);
                    }
                }
                vec![Effect::Agents(agents::Ask::Choose(choice.into(), account.map(|a| (id, a)), self.pal.dark))]
            }
            Act::Settings(p) => {
                self.page = p;
                if self.open != Some(Panel::Settings) {
                    return self.act(Act::Open(Panel::Settings));
                }
                self.drafts.remove(&Field::Find);
                self.field = None;
                vec![]
            }
            Act::Set(key, value) => self.set(key, value),
            Act::Choose(key) => {
                self.choice = if self.choice.is_some_and(|c| c.0 == key) { None } else { Some((key, 0.0)) };
                self.field = None;
                vec![]
            }
            Act::SettingsReset => self.reset_settings(),
            Act::SettingsFile => self.leave(Effect::SettingsFile),
            Act::Update => self.update(),
            Act::Page => match update::repo() {
                Some(r) => self.leave(Effect::Run(vec!["xdg-open".into(), format!("https://github.com/{r}")])),
                None => vec![],
            },
            Act::AgentsFresh => self.ask_agents(agents::Ask::Fresh(self.pal.dark)),
            Act::Run(words) => self.leave(Effect::Run(words.iter().map(|w| w.to_string()).collect())),
            Act::Workspace(n) => vec![Effect::Desk(format!("hl.dsp.focus({{ workspace = \"{n}\" }})"), format!("workspace {n}"))],
            Act::Beside(by) => {
                let n = (self.desk.workspace + by).max(1);
                if n == self.desk.workspace {
                    vec![]
                } else {
                    self.act(Act::Workspace(n))
                }
            }
            Act::Window(class) => {
                let mut all: Vec<_> = self.desk.windows.iter().filter(|w| w.class == class).collect();
                all.sort_by_key(|w| w.recent);
                // Somebody who is there already wants the next one: the one that was used longest ago.
                let to = if all.first().is_some_and(|w| w.address == self.desk.active) { all.last() } else { all.first() };
                if let Some(w) = to.filter(|w| w.minimized) {
                    return vec![Effect::Focus(w.address.clone(), true)];
                }
                to.map(|w| Effect::Desk(format!("hl.dsp.focus({{ window = \"address:{}\" }})", w.address), format!("focuswindow address:{}", w.address))).into_iter().collect()
            }
            Act::CloseWindow(class) => {
                let last = self.desk.windows.iter().filter(|w| w.class == class).min_by_key(|w| w.recent);
                last.map(|w| Effect::Desk(format!("hl.dsp.window.close({{ window = \"address:{}\" }})", w.address), format!("closewindow address:{}", w.address))).into_iter().collect()
            }
            Act::Language => vec![Effect::Language],
            Act::Switch(s) => {
                let (on, tool) = match s {
                    Switch::Quiet => (&mut self.switches.quiet, "omarchy-toggle-notification-silencing"),
                    Switch::Night => (&mut self.switches.night, "omarchy-toggle-nightlight"),
                    Switch::Awake => (&mut self.switches.awake, "omarchy-toggle-idle"),
                };
                // It is shown at once, and looked at again when it is done.
                *on = !*on;
                vec![Effect::Switch(vec![tool.into()])]
            }
            Act::Radio(on) => {
                self.net.radio = Some(on);
                self.networks = None;
                vec![Effect::Devices(devices::Ask::Radio(on)), Effect::Devices(devices::Ask::Networks)]
            }
            Act::Join(i) => {
                let Some(n) = self.networks.as_ref().and_then(|n| n.get(i)).cloned() else { return vec![] };
                if n.used || self.busy.is_some() {
                    return vec![];
                }
                self.drafts.remove(&Field::Secret);
                if n.secure && !n.known {
                    (self.joins, self.field, self.failed) = (Some(n.name), Some(Field::Secret), None);
                    return vec![];
                }
                self.joins = None;
                (self.busy, self.failed) = (Some(n.name.clone()), None);
                vec![Effect::Devices(devices::Ask::Join(n)), Effect::Devices(devices::Ask::Networks)]
            }
            Act::Bluetooth(on) => {
                self.bluetooth.on = Some(on);
                vec![Effect::Devices(devices::Ask::Bluetooth(on))]
            }
            Act::Device(path, on) => {
                if self.busy.is_some() {
                    return vec![];
                }
                (self.busy, self.failed) = (Some(path.clone()), None);
                vec![Effect::Devices(devices::Ask::Device(path, on))]
            }
            Act::Output(name) => vec![Effect::Run(["pactl", "set-default-sink", &name].map(String::from).into())],
            Act::Mute => {
                self.sound.muted = !self.sound.muted;
                vec![Effect::Run(["pactl", "set-sink-mute", "@DEFAULT_SINK@", if self.sound.muted { "1" } else { "0" }].map(String::from).into())]
            }
            Act::Deaf => {
                self.sound.deaf = !self.sound.deaf;
                vec![Effect::Run(["pactl", "set-source-mute", "@DEFAULT_SOURCE@", if self.sound.deaf { "1" } else { "0" }].map(String::from).into())]
            }
            Act::Input(name) => vec![Effect::Run(["pactl", "set-default-source", &name].map(String::from).into())],
            Act::Quieten(id) => {
                let Some(p) = self.sound.programs.iter_mut().find(|p| p.streams.first() == Some(&id)) else { return vec![] };
                p.muted = !p.muted;
                let to = if p.muted { "1" } else { "0" };
                p.streams.iter().map(|s| Effect::Run(["pactl", "set-sink-input-mute", &s.to_string(), to].map(String::from).into())).collect()
            }
            Act::Scan if self.busy.is_none() => {
                (self.busy, self.failed) = (Some(devices::SCAN.into()), None);
                vec![Effect::Devices(devices::Ask::Scan)]
            }
            Act::Pair(address) if self.busy.is_none() => {
                (self.busy, self.failed) = (Some(address.clone()), None);
                vec![Effect::Devices(devices::Ask::Pair(address))]
            }
            Act::Scan | Act::Pair(_) => vec![],
            Act::Change(words, then) => vec![Effect::Facts(facts::Ask::Do(words, Box::new(then)))],
            Act::Screen(i) => {
                self.screen = i;
                vec![]
            }
            Act::Power(mode) => {
                self.power.mode = mode.clone();
                vec![Effect::Devices(devices::Ask::Mode(mode))]
            }
            Act::Entry(words) => self.leave(Effect::Run(words.iter().map(|w| w.to_string()).collect())),
            Act::Louder(by) => {
                let v = (self.sound.volume + by as f32 / 100.0).clamp(0.0, 1.0);
                self.slid(Slide::Volume, v)
            }
            Act::Brighter(by) => match self.light {
                // A dark display cannot be made brighter by somebody who sees nothing.
                Some(v) => self.slid(Slide::Light, (v + by as f32 / 100.0).clamp(0.05, 1.0)),
                None => vec![],
            },
            Act::Mode => {
                let all = &self.power.modes;
                let Some(next) = all.iter().position(|m| *m == self.power.mode).and_then(|i| all.get((i + 1) % all.len())).cloned() else { return vec![] };
                self.power.mode = next.clone();
                vec![Effect::Devices(devices::Ask::Mode(next))]
            }
            Act::Tray(key) => vec![Effect::Tray(tray::Ask::Click(key))],
            Act::TrayMenu(key) => vec![Effect::Tray(tray::Ask::Menu(key))],
            Act::TrayChoose(id) => {
                let Some((key, _)) = self.menu.clone() else { return vec![] };
                self.leave(Effect::Tray(tray::Ask::Choose(key, id)))
            }
            Act::Media(c) => vec![Effect::Media(c)],
            Act::Timer(minutes) => self.start(Timer::new(minutes as i64 * 60, false)),
            Act::Focus => self.start(Timer::new(self.cfg.focus_minutes as i64 * 60, true)),
            Act::Stopwatch => self.start(Timer::up(Duration::ZERO)),
            Act::Snooze => self.start(Timer::new(5 * 60, false)),
            Act::TimerPause => {
                let Some(t) = &mut self.timer else { return vec![] };
                match t.paused.take() {
                    Some(left) => t.ends = if t.counts_up() { Timer::up(left).ends } else { Instant::now() + left },
                    None => t.paused = Some(t.left()),
                }
                vec![Effect::SaveTimer]
            }
            Act::TimerStop => {
                self.timer = None;
                vec![Effect::SaveTimer]
            }
            Act::ToastClose => {
                self.toast = None;
                vec![]
            }
            Act::Field(f) => {
                self.field = Some(f);
                vec![]
            }
            Act::Submit(f) => self.submit(f),
            Act::TodoDone(i) => {
                let Some(t) = self.todos.get_mut(i) else { return vec![] };
                t.done = !t.done;
                vec![Effect::SaveTodos]
            }
            Act::TodoDelete(i) if i < self.todos.len() => {
                self.todos.remove(i);
                vec![Effect::SaveTodos]
            }
            Act::EventDelete(i) if i < self.own.len() => {
                self.own.remove(i);
                vec![Effect::SaveEvents]
            }
            Act::TodoDelete(_) | Act::EventDelete(_) => vec![],
            Act::Day(d) => {
                self.day = d;
                vec![]
            }
            Act::Month => {
                self.month = !self.month;
                vec![]
            }
        }
    }
    /// Something else opens now, so what is open here closes.
    fn ask_agents(&mut self, ask: agents::Ask) -> Vec<Effect> {
        self.agents.busy = true;
        vec![Effect::Agents(ask)]
    }
    pub fn leave(&mut self, e: Effect) -> Vec<Effect> {
        let mut done = self.act(Act::Close);
        done.push(e);
        done
    }
    pub fn start(&mut self, t: Timer) -> Vec<Effect> {
        self.timer = Some(t);
        self.toast = None;
        vec![Effect::SaveTimer]
    }
    /// Enter in a text field.
    fn submit(&mut self, f: Field) -> Vec<Effect> {
        let text = self.drafts.get(&f).map(|t| t.text.trim().to_string()).unwrap_or_default();
        if text.is_empty() {
            return vec![];
        }
        let done = match f {
            Field::Clips | Field::Start | Field::Wins | Field::Find | Field::Name => return vec![],
            Field::Secret => {
                let Some(name) = self.joins.take().filter(|_| self.busy.is_none()) else { return vec![] };
                // Spaces can belong to it.
                let secret = self.drafts.remove(&f).map(|t| t.text).unwrap_or_default();
                (self.busy, self.failed, self.field) = (Some(name.clone()), None, None);
                vec![Effect::Devices(devices::Ask::Enter(name, devices::Secret(secret))), Effect::Devices(devices::Ask::Networks)]
            }
            Field::Todo => {
                self.todos.insert(0, Todo { text, done: false, day: self.today() });
                vec![Effect::SaveTodos]
            }
            Field::Timer => match quickadd::duration(&text) {
                Some(secs) => {
                    self.field = None;
                    self.start(Timer::new(secs, false))
                }
                // Not a time: it stays, to be corrected.
                None => return vec![],
            },
            Field::Agenda => {
                let Some(e) = quickadd::parse(&text, self.today(), self.day) else { return vec![] };
                self.day = e.day;
                self.own.push(OwnEvent { title: e.title, start: e.day.at(e.minutes.unwrap_or(0)) });
                vec![Effect::SaveEvents]
            }
        };
        self.drafts.remove(&f);
        done
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::draw::color::rgb;

    pub fn state() -> State {
        // A Wednesday, half past nine.
        let now = Date::new(2026, 12, 30).at(9 * 60 + 30);
        // It stands still, so that it is known where everything is.
        State::new(Config { margin: 5, shift: false, ..Default::default() }, Palette::new(true, rgb(0x7fbbb3), 0.7), now)
    }
    #[test]
    fn the_icons_are_those_of_the_bar_of_omarchy() {
        let mut st = state();
        for w in ["network", "sound", "display", "battery", "clock"] {
            assert!(st.shows(w), "{w}: nobody knows what is there, so all of it is");
        }
        st.bar = ["power", "monitor", "network", "clock"].map(String::from).into();
        assert!(st.shows("network") && !st.shows("sound") && st.shows("clock") && st.shows("quick"));
        assert!(st.place("battery") < st.place("display") && st.place("display") < st.place("network"), "in their order");
        st.cfg.same_bar = false;
        assert!(st.shows("sound") && !st.shows("microphone"));
        st.cfg.status.retain(|s| s != "sound");
        assert!(!st.shows("sound"));
    }
    #[test]
    fn a_password_goes_nowhere_when_the_panel_closes() {
        let mut st = state();
        st.act(Act::Open(Panel::Wifi));
        (st.joins, st.field) = (Some("Home".into()), Some(Field::Secret));
        st.drafts.insert(Field::Secret, TextBox::new("hunter22"));
        st.act(Act::Open(Panel::Quick));
        assert!(st.joins.is_none() && !st.drafts.contains_key(&Field::Secret));
        assert!(st.act(Act::Submit(Field::Secret)).is_empty());
    }
    #[test]
    fn programs_the_microphone_and_the_light() {
        let mut st = state();
        st.sound.programs = vec![crate::sources::volume::Program { name: "Player".into(), volume: 1.0, muted: true, streams: vec![4, 9] }];
        assert_eq!(st.slid(Slide::Program(4), 0.5), [Effect::Loud(vec![4, 9], 0.5)]);
        assert!(!st.sound.programs[0].muted && st.slid(Slide::Program(5), 0.5).is_empty());
        assert_eq!(st.act(Act::Quieten(4)).len(), 2, "all that it plays");
        assert_eq!(st.slid(Slide::Mic, 0.3), [Effect::Loud(vec![], 0.3)]);
        assert!(st.act(Act::Brighter(5)).is_empty(), "there is no light to change");
        st.light = Some(0.07);
        assert_eq!(st.act(Act::Brighter(-5)), [Effect::Light(0.05)]);
    }
    pub fn song(playing: bool) -> Track {
        Track {
            player: "player".into(),
            title: "A Song".into(),
            artist: "Somebody".into(),
            art: String::new(),
            playing,
            position: 60.0,
            duration: 240.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
        }
    }

    #[test]
    fn what_matters_most_is_on_top() {
        let mut st = state();
        assert_eq!(st.pill(), Pill::Idle);
        st.own.push(OwnEvent { title: "Lunch".into(), start: st.now + 300 });
        assert!(matches!(st.pill(), Pill::Next(_, t) if t == "Lunch"));
        st.play(Some(song(true)));
        assert_eq!(st.pill(), Pill::Media);
        st.act(Act::Timer(10));
        assert_eq!(st.pill(), Pill::Timer);
        st.show_level(Level::Light(0.5));
        assert_eq!((st.pill(), st.rests()), (Pill::Level(Level::Light(0.5)), Pill::Timer));
    }
    #[test]
    fn what_cannot_be_seen_here_stays_with_omarchy() {
        let (loud, light) = (Level::Volume { value: 1.3, muted: false }, Level::Light(0.4));
        let mut st = state();
        assert!(st.level_told(loud) && st.pill() == Pill::Level(loud));
        assert!(st.level_told(light) && st.pill() == Pill::Level(light) && st.light.is_none(), "another screen may be meant");
        (st.level, st.cfg.volume) = (None, false);
        assert!(!st.level_told(loud) && st.level_told(light), "each of them for itself");
        (st.level, st.cfg.volume) = (None, true);
        for (panel, volume, brightness) in [(Panel::Quick, true, true), (Panel::Sound, true, false), (Panel::Home, false, false)] {
            (st.open, st.light) = (Some(panel), Some(0.4));
            assert_eq!((st.level_told(loud), st.level_told(light)), (volume, brightness), "{panel:?} has a slider or not");
            assert!(st.level.is_none());
        }
    }
    #[test]
    fn the_volume_is_seen_over_a_film() {
        let mut st = state();
        st.desk.full = true;
        assert!(!st.above());
        st.show_level(Level::Light(0.5));
        assert!(st.above() && st.isles() == [Isle::Pill]);
        st.level = Some((Level::Light(0.5), Instant::now()));
        assert!(!st.above(), "and goes again");
    }
    #[test]
    fn a_paused_song_stays_for_a_while() {
        let mut st = state();
        st.play(Some(song(false)));
        assert_eq!(st.pill(), Pill::Idle, "it did not play before");
        st.play(Some(song(true)));
        st.play(Some(song(false)));
        assert_eq!(st.pill(), Pill::Media);
        st.paused_at = Instant::now().checked_sub(PAUSED);
        assert_eq!(st.pill(), Pill::Idle);
    }
    #[test]
    fn a_timer_ends_with_a_message() {
        let mut st = state();
        assert_eq!(st.act(Act::Timer(1)), [Effect::SaveTimer]);
        assert_eq!(st.tick(st.now), []);
        st.timer.as_mut().unwrap().ends = Instant::now();
        assert_eq!(st.tick(st.now), [Effect::SaveTimer, Effect::Chime]);
        assert_eq!((st.pill(), st.timer.is_none()), (Pill::Toast, true));
        st.act(Act::Snooze);
        assert_eq!(st.pill(), Pill::Timer);
    }
    #[test]
    fn a_paused_timer_keeps_its_time() {
        let mut st = state();
        st.act(Act::Timer(10));
        st.act(Act::TimerPause);
        let left = st.timer.as_ref().unwrap().left();
        assert!(left > Duration::from_secs(599) && st.wakes().is_none(), "nothing runs while it is paused");
        let kept = st.timer.as_ref().unwrap().kept(1000);
        assert_eq!(Timer::from_kept(&kept, 5000).unwrap().left().as_secs(), left.as_secs(), "also over a restart");
        st.act(Act::TimerPause);
        assert!(st.timer.as_ref().unwrap().paused.is_none() && st.wakes().is_some());
    }
    #[test]
    fn a_timer_that_ended_while_we_were_away_is_gone() {
        let kept = Timer::new(60, false).kept(1000);
        assert!(Timer::from_kept(&kept, 1030).is_some() && Timer::from_kept(&kept, 1100).is_none());
    }
    #[test]
    fn a_timer_goes_on_while_the_computer_sleeps() {
        let mut st = state();
        st.act(Act::Timer(10));
        st.slept(Duration::from_secs(540));
        assert!(st.timer.as_ref().unwrap().left() <= Duration::from_secs(60));
    }
    #[test]
    fn nothing_wakes_an_idle_pill() {
        assert_eq!(state().wakes(), None);
    }
    fn window(address: &str, class: &str, recent: i64) -> crate::sources::desk::Window {
        crate::sources::desk::Window { address: address.into(), class: class.into(), title: class.into(), workspace: 1, recent, ..Default::default() }
    }
    #[test]
    fn a_click_on_a_program_goes_round_its_windows() {
        let mut st = state();
        st.desk.windows = vec![window("0x1", "foot", 0), window("0x2", "web", 1), window("0x3", "foot", 2)];
        st.desk.active = "0x1".into();
        assert_eq!(st.programs(), [("foot", 2), ("web", 1)]);
        let goes = |e: Vec<Effect>| matches!(&e[..], [Effect::Desk(_, old)] if old.starts_with("focuswindow")).then(|| e[0].clone());
        assert!(matches!(goes(st.act(Act::Window("web".into()))), Some(Effect::Desk(new, _)) if new.contains("0x2")));
        assert!(matches!(goes(st.act(Act::Window("foot".into()))), Some(Effect::Desk(new, _)) if new.contains("0x3")), "it is there already");
        assert_eq!(st.act(Act::Window("gone".into())), []);
        st.desk.windows[1].minimized = true;
        assert_eq!(st.act(Act::Window("web".into())), [Effect::Focus("0x2".into(), true)], "back to the workspace in front");
    }
    #[test]
    fn one_panel_at_a_time() {
        let mut st = state();
        st.act(Act::Toggle);
        st.act(Act::Open(Panel::Quick));
        assert_eq!(st.open, Some(Panel::Quick));
        st.act(Act::OmarchyMenu("root"));
        assert_eq!(st.open, None, "the menu of Omarchy takes its place");
        st.cfg.order = vec!["cpu".into(), "nonsense".into(), "cpu".into()];
        assert_eq!((st.isles(), st.host(Panel::Quick)), (vec![Isle::Pill, Isle::Cpu], Isle::Pill));
    }
    #[test]
    fn a_new_network_with_a_password_is_left_to_omarchy() {
        let mut st = state();
        let n = |name: &str, secure, known| devices::Network { name: name.into(), strength: 3, secure, known, used: false };
        st.networks = Some(vec![n("New", true, false), n("Home", true, true)]);
        assert_eq!(st.act(Act::Join(0)), [], "it needs a password first");
        assert!(st.field == Some(Field::Secret) && st.act(Act::Submit(Field::Secret)).is_empty());
        st.drafts.insert(Field::Secret, TextBox::new("open sesame "));
        let done = st.act(Act::Submit(Field::Secret));
        assert!(matches!(&done[0], Effect::Devices(devices::Ask::Enter(_, s)) if s.0 == "open sesame "));
        assert!(st.joins.is_none() && !st.drafts.contains_key(&Field::Secret) && st.busy.is_some());
        st.busy = None;
        assert_eq!(st.act(Act::Join(1)).len(), 2);
        assert_eq!(st.busy.as_deref(), Some("Home"));
        assert_eq!(st.act(Act::Join(1)), [], "one after the other");
    }
    #[test]
    fn midnight_turns_the_page() {
        let mut st = state();
        st.tick(Date::new(2026, 12, 31).at(0));
        assert_eq!(st.day, Date::new(2026, 12, 31));
        st.act(Act::Day(Date::new(2027, 2, 3)));
        st.tick(Date::new(2027, 1, 1).at(0));
        assert_eq!(st.day, Date::new(2027, 2, 3), "unless another day is looked at");
    }
}
