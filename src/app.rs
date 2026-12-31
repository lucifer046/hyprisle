//! The surface on the desktop: what Hyprland tells us, and what we tell it.
use crate::config::{self, data_dir, Config};
use crate::draw::glass::{pieces, Shape, REACH};
use crate::draw::gpu::Gpu;
use crate::draw::rect;
use crate::draw::shots::{Next, Shots};
use crate::keys::{self, Clip};
use crate::logic::i18n::tr;
use crate::logic::release::News;
use crate::logic::store;
use crate::panels::notifications::Tab;
use crate::panels::settings::{Page, Stage};
use crate::scene::{self, Scene, BANDS};
use crate::sources::notes::{self, Told};
use crate::sources::{self, Msg, Post};
use crate::sources::{agents, alttab, clips, devices, dock, facts, menu, omarchy, run, tray, update};
use crate::state::{Act, Cmd, Effect, Isle, Level, Panel, Pill, State, Timer};
use smithay_client_toolkit::background_effect::{BackgroundEffectHandler, BackgroundEffectState};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer as Alarm};
use smithay_client_toolkit::reexports::calloop::{channel, generic::Generic, EventLoop, Interest, LoopHandle, Mode, PostAction};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::pointer::{cursor_shape::CursorShapeManager, PointerEvent, PointerEventKind, PointerHandler, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::subcompositor::SubcompositorState;
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_callback, wl_keyboard::WlKeyboard, wl_output, wl_pointer, wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{Connection, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{Shape as Cursor, WpCursorShapeDeviceV1};
use wayland_protocols::wp::fractional_scale::v1::client::{wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1};
use wayland_protocols::wp::pointer_gestures::zv1::client::{
    zwp_pointer_gesture_hold_v1::{self, ZwpPointerGestureHoldV1},
    zwp_pointer_gestures_v1::ZwpPointerGesturesV1,
};
use wayland_protocols::wp::single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1;
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_hyprland::focus_grab::v1::client::{hyprland_focus_grab_manager_v1::HyprlandFocusGrabManagerV1, hyprland_focus_grab_v1};
use wayland_protocols_hyprland::global_shortcuts::v1::client::{hyprland_global_shortcut_v1, hyprland_global_shortcuts_manager_v1::HyprlandGlobalShortcutsManagerV1};
use wayland_protocols_hyprland::toplevel_export::v1::client::{hyprland_toplevel_export_frame_v1, hyprland_toplevel_export_manager_v1::HyprlandToplevelExportManagerV1};

type Fail = Box<dyn std::error::Error>;
/// The name that rules for layers in Hyprland go by.
const NAMESPACE: &str = "hyprisle";
/// Units for one that Hyprland reports, and for a step of the wheel: those of Chromium, and so of most programs. The settings of the
/// system for speed and direction are in what Hyprland reports, and count here as soon as they do anywhere else.
const AXIS: f32 = 12.0;
const STEP: f32 = 120.0;
/// How often the processor and the memory are looked at, and how often while somebody looks at them.
const PULSE: Duration = Duration::from_secs(3);
const PULSE_OPEN: Duration = Duration::from_millis(1500);
/// While the battery or the network is looked at.
const PULSE_FACTS: Duration = Duration::from_secs(6);
/// And while nobody can see it.
const PULSE_AWAY: Duration = Duration::from_secs(60);
/// How long after a panel was closed its memory is given back.
const REST: Duration = Duration::from_secs(5);
/// How often the graphics driver looks through what it keeps after a panel has opened or closed.
const STIR: Duration = Duration::from_millis(650);
/// How long the cities keep the time zones they had; twice a year they change.
const CITIES: Duration = Duration::from_secs(3600);

/// Ways to the threads that do things for us.
struct Hands {
    media: Sender<(String, Cmd)>,
    volume: Sender<f32>,
    light: Sender<f32>,
    loud: Sender<(Vec<u32>, f32)>,
    devices: Sender<devices::Ask>,
    facts: Sender<facts::Ask>,
    tray: Sender<tray::Ask>,
    icons: Sender<String>,
    look: Sender<()>,
    notes: notes::Line,
    keep: Sender<Vec<notes::Note>>,
    clips: Sender<clips::Ask>,
    menu: Sender<menu::Ask>,
    agents: Sender<agents::Ask>,
    /// What is ours and what is Omarchy's.
    share: Sender<(&'static str, bool, i32)>,
    weather: Sender<bool>,
    update: Sender<update::Ask>,
}

/// What has changed since the last frame.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Dirty {
    No,
    /// Only the bars that dance.
    Wave,
    All,
}

pub struct App {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    background: BackgroundEffectState,
    compositor: CompositorState,
    conn: Connection,
    qh: QueueHandle<App>,
    handle: LoopHandle<'static, App>,

    layer: LayerSurface,
    blur: Option<ExtBackgroundEffectSurfaceV1>,
    viewport: WpViewport,
    /// What is drawn on: a surface of its own on top of the layer. The layer is always as large as it may ever need to be, but
    /// it is a single clear pixel. Hyprland stretches a layer that changes its size, and a large picture takes memory; so
    /// only this one changes, together with what is on it.
    sheet: WlSurface,
    cover: WpViewport,
    grabs: Option<HyprlandFocusGrabManagerV1>,
    grab: Option<hyprland_focus_grab_v1::HyprlandFocusGrabV1>,
    cursors: Option<CursorShapeManager>,
    cursor: Option<WpCursorShapeDeviceV1>,
    /// What the pointer looks like, and the event that allows us to say so.
    looks: Option<(u32, Cursor)>,
    keyboard: Option<WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Tells when fingers lie on the touchpad without moving.
    gestures: Option<ZwpPointerGesturesV1>,
    hold: Option<ZwpPointerGestureHoldV1>,
    modifiers: Modifiers,

    scene: Scene,
    gpu: Option<Gpu>,
    /// The surface in logical units.
    size: (i32, i32),
    /// How much of its height is drawn on: all of it only while a panel is open.
    high: i32,
    pixel: WlBuffer,
    scale: f32,
    /// Hyprland has not asked for the next frame yet.
    waiting: bool,
    dirty: Dirty,
    /// Where the last frame had something.
    drawn: Vec<Shape>,
    blurred: Vec<(i32, i32, i32, i32)>,
    touch: Vec<(i32, i32, i32, i32)>,
    opened: Option<Panel>,
    /// The keys come to us.
    keys: bool,
    /// Where to go once Hyprland knows that they do not any more.
    after: Option<(String, bool)>,
    shots: Option<Shots>,
    /// We wake up for the next picture of a window.
    alarm: bool,

    clock: Clock,
    post: Post,
    hands: Hands,
    /// When the computer was last looked at, and the cities.
    pulse: Instant,
    cities: Instant,
    /// When memory was last given back, and whether a panel was open since.
    rested: Instant,
    full: bool,
    /// So many times more the graphics driver has to look through what it keeps.
    stir: u8,
    /// What we take the place of in Omarchy has been told so.
    alone: bool,
    /// How many notifications the plugin believes are on the strip.
    told: usize,
    /// The strip lies on top of a window that covers the screen.
    above: bool,
    /// Windows end below it.
    reserves: bool,
    /// Something moved in the last frame, so one more shows where it came to rest.
    moved: bool,
    /// Says when nobody has used the computer for a while.
    idlers: Option<ExtIdleNotifierV1>,
    idler: Option<ExtIdleNotificationV1>,
    seat: Option<WlSeat>,
    asked: std::collections::HashSet<String>,
    listening: bool,
    frames: u64,
    done: Option<Result<(), Fail>>,
    /// It ends because there is a new version.
    again: bool,
    /// Somebody listens for notifications already.
    hears: bool,
}

/// How it ended.
pub enum End {
    Quit,
    /// A new version is in place and should go on from here; perhaps with a panel open.
    Again(Option<&'static str>),
}

pub fn run(mut cfg: Config, exe: &Path, news: Option<News>, open: Option<&str>) -> Result<End, Fail> {
    let follow = cfg.margin < 0;
    if follow {
        cfg.margin = sources::desk::gap().unwrap_or(5);
    }
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<App>(&conn)?;
    let qh = queue.handle();
    let mut events: EventLoop<App> = EventLoop::try_new()?;
    let handle = events.handle();

    let (post, inbox) = channel::channel();
    sources::socket::listen(post.clone())?;
    sources::theme::set_blurred(sources::desk::blurs());
    let mut st = State::new(cfg.clone(), sources::theme::load((&cfg).into()), local_now());
    st.todos = store::load(&data_dir().join("todos.json"));
    st.own = store::load(&data_dir().join("events.json"));
    st.follow = follow;
    st.update.trouble = update::trouble(exe);
    sources::theme::set_look((&cfg).into());
    st.timer = Timer::from_kept(&store::load(&data_dir().join("timer.json")), utc_now());

    let kept = if cfg.notifications { notes::load(utc_now()) } else { vec![] };
    st.deck = crate::panels::notifications::Deck::new(kept.clone());

    let compositor = CompositorState::bind(&globals, &qh)?;
    let shell = LayerShell::bind(&globals, &qh).map_err(|_| "this desktop has no layer shell; Hyprisle is made for Hyprland")?;
    let surface = compositor.create_surface(&qh);
    let ports = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, Mine)?;
    let cover = ports.get_viewport(&surface, &qh, Mine);
    let pixel = globals.bind::<WpSinglePixelBufferManagerV1, _, _>(&qh, 1..=1, Mine)?.create_u32_rgba_buffer(0, 0, 0, 0, &qh, Mine);
    let (_, sheet) = SubcompositorState::bind(compositor.wl_compositor().clone(), &globals, &qh)?.create_subsurface(surface.clone(), &qh);
    let viewport = ports.get_viewport(&sheet, &qh, Mine);
    sheet.set_input_region(Some(Region::new(&compositor)?.wl_region()));
    if let Ok(m) = globals.bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, Mine) {
        m.get_fractional_scale(&surface, &qh, Mine);
    }
    let background = BackgroundEffectState::new(&globals, &qh);
    let blur = background.get_background_effect(&surface, &qh).ok();
    let layer = shell.create_layer_surface(&qh, surface, Layer::Top, Some(NAMESPACE), None);
    let size = (1440, scene::height(cfg.margin as f32, 1080.0) as i32);
    layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
    layer.set_size(0, size.1 as u32);
    layer.set_exclusive_zone(if cfg.reserve { cfg.margin + crate::panels::views::PILL_H as i32 } else { 0 });
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    // Until it is known where the glass is, nothing of it takes clicks.
    layer.set_input_region(Some(Region::new(&compositor)?.wl_region()));
    layer.commit();

    let mut app = App {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        background,
        compositor,
        conn: conn.clone(),
        handle: handle.clone(),
        layer,
        blur,
        viewport,
        sheet,
        cover,
        grabs: globals.bind(&qh, 1..=1, Mine).ok(),
        grab: None,
        cursors: CursorShapeManager::bind(&globals, &qh).ok(),
        cursor: None,
        looks: None,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        scene: Scene::new(st, 1.0, size.0 as f32, Instant::now()),
        gpu: None,
        size,
        high: scene::low(cfg.margin as f32) as i32,
        pixel,
        scale: 1.0,
        waiting: false,
        dirty: Dirty::All,
        drawn: vec![],
        blurred: vec![],
        touch: vec![],
        opened: None,
        keys: false,
        after: None,
        shots: globals.bind(&qh, 1..=2, Mine).ok().zip(globals.bind(&qh, 3..=4, Mine).ok()).map(|(e, d)| Shots::new(e, d)),
        alarm: false,
        clock: Clock::new()?,
        hands: Hands {
            media: sources::media::watch(post.clone()),
            volume: run::latest("set volume", |v| {
                drop(run::ask(&["pactl", "set-sink-mute", "@DEFAULT_SINK@", "0"]).and(run::ask(&["pactl", "set-sink-volume", "@DEFAULT_SINK@", &format!("{:.0}%", v * 100.0)])))
            }),
            light: run::latest("set brightness", sources::brightness::set),
            loud: run::latest("set loudness", sources::volume::set),
            devices: devices::watch(post.clone()),
            facts: facts::watch(post.clone()),
            tray: tray::watch(post.clone()),
            icons: sources::apps::watch(post.clone()),
            look: omarchy::watch(post.clone()),
            notes: if cfg.notifications { notes::watch(kept, post.clone()) } else { Default::default() },
            keep: keeper(),
            clips: clips::watch(post.clone()),
            menu: menu::watch(post.clone()),
            agents: agents::watch(post.clone()),
            share: omarchy::share(post.clone()),
            weather: sources::weather::watch(cfg.fahrenheit, post.clone()),
            update: update::watch(cfg.updates != "off", exe.to_path_buf(), post.clone()),
        },
        pulse: Instant::now(),
        cities: Instant::now(),
        rested: Instant::now(),
        full: true,
        stir: 0,
        alone: false,
        told: 0,
        above: false,
        reserves: cfg.reserve,
        moved: false,
        gestures: globals.bind(&qh, 3..=3, Mine).ok(),
        hold: None,
        idlers: globals.bind(&qh, 1..=2, Mine).ok(),
        idler: None,
        seat: None,
        asked: Default::default(),
        post: post.clone(),
        listening: false,
        frames: 0,
        done: None,
        again: false,
        hears: cfg.notifications,
        qh,
    };
    app.scene.st.stats.read(false);
    {
        if let Ok(m) = globals.bind::<HyprlandGlobalShortcutsManagerV1, _, _>(&app.qh, 1..=1, Mine) {
            m.register_shortcut("next".into(), "hyprisle".into(), "Switch windows".into(), "Alt+Tab".into(), &app.qh, Hop(false));
            m.register_shortcut("previous".into(), "hyprisle".into(), "Switch windows back".into(), "Alt+Shift+Tab".into(), &app.qh, Hop(true));
        }
    }
    sources::volume::watch(post.clone());
    sources::brightness::watch(post.clone());
    sources::desk::watch(post.clone());
    around(post.clone());
    sources::theme::watch(post);
    after_a_start(news, open.is_some());
    if open == Some("settings") {
        app.scene.st.page = Page::About;
        app.scene.act(Act::Open(Panel::Settings), Instant::now());
    }

    WaylandSource::new(conn, queue).insert(handle.clone()).map_err(|e| e.error)?;
    handle.insert_source(inbox, |e, _, app| {
        if let channel::Event::Msg(m) = e {
            app.hear(m);
        }
    })?;
    // SAFETY: a copy of a descriptor that is closed by nobody else.
    let ticks = unsafe { OwnedFd::from_raw_fd(libc::dup(app.clock.fd.as_raw_fd())) };
    handle.insert_source(Generic::new(ticks, Interest::READ, Mode::Level), |_, _, app: &mut App| {
        app.tick();
        Ok(PostAction::Continue)
    })?;
    app.clock.set(Duration::from_millis(1));
    while app.done.is_none() {
        events.dispatch(None, &mut app)?;
        app.settle();
    }
    sources::wave::stop();
    if app.scene.st.cfg.notifications {
        let _ = notes::save(&app.scene.st.deck.all);
    }
    if app.again {
        // The next one goes on with all of it, so nothing goes back to Omarchy in between.
        let _ = std::fs::remove_file(crate::config::socket());
        return Ok(End::Again(app.scene.st.update.wanted.then_some("settings")));
    }
    alttab::give_back();
    dock::show();
    omarchy::give_back();
    omarchy::show_bar();
    dock::shown();
    let _ = std::fs::remove_file(crate::config::socket());
    app.done.unwrap_or(Ok(())).map(|_| End::Quit)
}

impl App {
    /// After something has happened: bring everything else in line with it.
    fn settle(&mut self) {
        let later = std::mem::take(&mut self.scene.later);
        self.carry_out(later);
        let st = &self.scene.st;
        let listen = st.cfg.wave && !st.open.is_some_and(|p| st.host(p) == Isle::Pill) && !st.resting() && st.pill() == Pill::Media && st.track.as_ref().is_some_and(|t| t.playing);
        if listen != self.listening {
            self.listening = listen;
            if listen {
                sources::wave::listen(self.post.clone());
            } else {
                sources::wave::stop();
                self.scene.levels = [0.0; BANDS];
                self.dirty = Dirty::All;
            }
        }
        if st.open != self.opened {
            self.opened = st.open;
            (self.full, self.rested, self.stir) = (true, Instant::now(), 6);
            if self.opened == Some(Panel::System) {
                self.look();
            }
        }
        // On from one panel to another the keys stay with us. Alt+Tab needs them before there is anything to see.
        let keys = self.scene.st.open.is_some() || self.scene.st.wins.on();
        if keys != self.keys {
            self.keys = keys;
            self.grab_keys();
        }
        if let Some((window, minimized)) = self.after.take() {
            // Without the keys Hyprland goes back to where it was. Only then it can go somewhere else.
            self.conn.display().sync(&self.qh, After(window, minimized));
        }
        let (count, above) = (self.scene.st.deck.shown(), self.scene.st.above());
        if count != self.told && self.hands.notes.say(notes::Say::Count(count)) {
            self.told = count;
        }
        if above != self.above {
            self.above = above;
            self.layer.set_layer(if above { Layer::Overlay } else { Layer::Top });
            self.layer.commit();
        }
        if self.scene.st.reserves() != self.reserves {
            self.reserve();
        }
        self.stretch();
        self.point();
        self.draw();
        self.shoot();
        self.renewed();
    }
    /// A new version is in place. It starts when it disturbs nobody, or at once if somebody waits for it.
    fn renewed(&mut self) {
        let st = &self.scene.st;
        if st.update.stage != Stage::Ready || self.done.is_some() {
            return;
        }
        let quiet = st.open.is_none() && !st.wins.on() && !matches!(st.pill(), Pill::Note(_) | Pill::Toast | Pill::Level(_));
        if st.update.wanted || (quiet && !self.scene.alive(Instant::now())) {
            (self.again, self.done) = (true, Some(Ok(())));
        }
    }
    /// A setting is another one now: what that means outside of the picture.
    fn obey(&mut self, key: &'static str) {
        let now = Instant::now();
        let cfg = self.scene.st.cfg.clone();
        match key {
            "glass" | "black" | "border" | "accent" => {
                sources::theme::set_look((&cfg).into());
                self.scene.st.pal = sources::theme::load((&cfg).into());
            }
            "language" => crate::logic::i18n::choose(&cfg.language),
            "dim" => self.watch_idle(),
            "style" | "speed" | "animations" | "font" | "shadows" => self.scene.restyle(now),
            "margin" | "reserve" => {
                if self.scene.st.follow {
                    self.scene.st.cfg.margin = sources::desk::gap().unwrap_or(5);
                }
                self.move_strip();
            }
            "fahrenheit" => drop(self.hands.weather.send(cfg.fahrenheit)),
            "updates" => drop(self.hands.update.send(update::Ask::Watch(cfg.updates != "off"))),
            "replace_bar" | "replace_dock" | "notifications" | "clipboard" | "menu" | "switcher" => {
                let on = match key {
                    "replace_bar" => cfg.replace_bar,
                    "replace_dock" => cfg.replace_dock,
                    "notifications" => cfg.notifications,
                    "clipboard" => cfg.clipboard,
                    "menu" => cfg.menu,
                    _ => cfg.switcher,
                };
                if key == "notifications" && on && !std::mem::replace(&mut self.hears, true) {
                    self.hands.notes = notes::watch(self.scene.st.deck.all.clone(), self.post.clone());
                }
                let _ = self.hands.share.send((key, on, cfg.margin + crate::panels::views::PILL_H as i32));
            }
            "volume" | "brightness" => drop(self.hands.share.send(("levels", cfg.volume || cfg.brightness, 0))),
            _ => {}
        }
        self.scene.refresh(now);
        self.change();
    }
    /// Live pictures of the windows, as long as somebody looks at them.
    fn shoot(&mut self) {
        let (Some(shots), Some(gpu)) = (&mut self.shots, &mut self.gpu) else { return };
        if self.scene.st.open != Some(Panel::Windows) {
            shots.stop(gpu);
            // They are still seen while the panel closes.
            if !self.scene.shots.is_empty() && !self.scene.alive(Instant::now()) {
                self.scene.shots.clear();
                shots.clear();
            }
            return;
        }
        // Also while the panel still grows: the pictures should be there when it has arrived.
        if let (Next::Wait(d), false) = (shots.next(&self.scene.wanted(), self.scale, &self.qh), self.alarm) {
            let set = self.handle.insert_source(Alarm::from_duration(d), |_, _, app: &mut App| {
                app.alarm = false;
                TimeoutAction::Drop
            });
            self.alarm = set.is_ok();
        }
    }
    /// Tall enough for what is on it, and not more.
    fn stretch(&mut self) {
        let low = scene::low(self.scene.st.cfg.margin as f32);
        let all = self.scene.shapes(Instant::now()).into_iter().chain(self.scene.targets());
        // With room for a spring that goes too far. In steps, so that a panel that grows a little needs no new one.
        let deep = all.map(|s| s.rect.bottom()).fold(0.0, f32::max) + REACH;
        let open = self.scene.st.open.is_some() || deep > low;
        let step = ((deep + 40.0) / 160.0).ceil() as i32 * 160;
        let want = if open { step.min(self.size.1) } else { low as i32 };
        // From one panel to the next it only grows; two sizes at once are what takes the most memory.
        let want = if open && self.high > low as i32 { want.max(self.high) } else { want };
        if want != self.high && self.gpu.is_some() && !self.waiting {
            self.high = want;
            self.lay();
            self.dirty = Dirty::All;
        }
    }
    fn change(&mut self) {
        self.dirty = Dirty::All;
        self.wake();
    }
    /// See to it that we wake up when something changes by itself.
    fn wake(&mut self) {
        let minute = 60 - local_now().rem_euclid(60);
        let mut next = Duration::from_secs(minute as u64);
        let pulse = self.every().saturating_sub(self.pulse.elapsed());
        for d in [self.scene.st.wakes(), self.scene.blinks(Instant::now()), Some(pulse), (self.stir > 0).then_some(STIR)].into_iter().flatten() {
            next = next.min(d);
        }
        self.clock.set(next);
    }
    fn every(&self) -> Duration {
        if self.scene.st.open == Some(Panel::System) {
            PULSE_OPEN
        } else if matches!(self.scene.st.open, Some(Panel::Battery | Panel::Wifi)) {
            PULSE_FACTS
        } else if self.scene.st.resting() {
            PULSE_AWAY
        } else {
            PULSE
        }
    }
    /// See how busy the computer is.
    fn look(&mut self) {
        let st = &mut self.scene.st;
        st.stats.read(st.open == Some(Panel::System));
        self.pulse = Instant::now();
        self.scene.refresh(self.pulse);
        self.change();
    }
    fn tick(&mut self) {
        self.clock.clear();
        // A few milliseconds early is close enough, and saves waking up twice.
        if self.pulse.elapsed() + Duration::from_millis(60) >= self.every() {
            let st = &mut self.scene.st;
            st.stats.read(st.open == Some(Panel::System));
            self.pulse = Instant::now();
            let ask = match st.open {
                Some(Panel::System) if st.card.is_some() => Some(facts::Ask::Card),
                Some(Panel::Battery) => Some(facts::Ask::Cell),
                Some(Panel::Wifi) => Some(facts::Ask::Link),
                _ => None,
            };
            ask.map(|a| self.hands.facts.send(a));
        }
        if self.cities.elapsed() > CITIES {
            self.cities = Instant::now();
            around(self.post.clone());
        }
        if let Some(gone) = self.clock.slept() {
            self.scene.st.slept(gone);
        }
        self.scene.st.ahead = local_now() - utc_now();
        let done = self.scene.st.tick(local_now());
        self.scene.refresh(Instant::now());
        self.carry_out(done);
        self.change();
        if let Some(g) = &mut self.gpu {
            g.rest();
            if self.stir > 0 {
                self.stir -= 1;
                g.stir();
            }
        }
        // A moment after a panel was closed, and now and then: what was only needed for a while goes back to the system.
        let due = if self.full { REST } else { CITIES / 60 };
        if !self.keys && self.rested.elapsed() > due {
            if self.full {
                skia_safe::graphics::purge_all_caches();
                self.renew();
                self.stir = 0;
            }
            (self.full, self.rested) = (false, Instant::now());
            // SAFETY: it only gives back what nobody uses.
            unsafe { libc::malloc_trim(0) };
        }
    }
    fn hear(&mut self, m: Msg) {
        let now = Instant::now();
        let st = &mut self.scene.st;
        match m {
            // Nothing is laid out again for this, it comes too often.
            Msg::Levels(l) => {
                if self.listening {
                    self.scene.levels = l;
                    if self.dirty == Dirty::No {
                        self.dirty = Dirty::Wave;
                    }
                }
                return;
            }
            Msg::Track(t) => st.play(t),
            Msg::Cover(url, c) if st.track.as_ref().is_some_and(|t| t.art == url) => st.cover = c,
            Msg::Cover(..) => return,
            Msg::Sound(new, changed) => {
                // While it is dragged the slider knows better than the sound server, which is a little behind.
                let own = st.sliding.is_some_and(|s| s.0 == crate::state::Slide::Volume);
                let kept = (st.sound.volume, st.sound.muted);
                st.sound = new;
                if own {
                    (st.sound.volume, st.sound.muted) = kept;
                } else if changed && st.cfg.volume && st.open.is_none() {
                    st.show_level(Level::Volume { value: st.sound.volume, muted: st.sound.muted });
                }
            }
            Msg::Brightness(v, changed) => {
                if st.sliding.is_none() {
                    st.light = Some(v);
                    if changed && st.cfg.brightness && st.open.is_none() {
                        st.show_level(Level::Light(v));
                    }
                }
            }
            Msg::Desk(d) => {
                for w in &d.windows {
                    if self.asked.insert(w.class.clone()) {
                        let _ = self.hands.icons.send(w.class.clone());
                    }
                }
                let done = st.desk_told(d);
                self.carry_out(done);
            }
            Msg::Reloaded => {
                let gap = if st.follow { sources::desk::gap() } else { None };
                if let Some(m) = gap.filter(|m| *m != st.cfg.margin) {
                    st.cfg.margin = m;
                    self.move_strip();
                }
                let st = &self.scene.st;
                if st.cfg.switcher {
                    let post = self.post.clone();
                    sources::thread("alt+tab", move || alttab::take(&post));
                }
                if st.cfg.replace_dock {
                    sources::thread("dock", dock::take_key);
                }
                if !sources::theme::set_blurred(self.blur.is_some() && sources::desk::blurs()) {
                    return;
                }
                self.scene.st.pal = sources::theme::load((&self.scene.st.cfg).into());
            }
            Msg::AltTab(who) => st.wins.who = who,
            Msg::LevelsOurs(ours) => st.levels = ours,
            Msg::Urgent(address) => {
                let done = st.urgent(&address);
                self.carry_out(done);
            }
            Msg::Note(told) => {
                let done = self.note(told, now);
                self.carry_out(done);
            }
            Msg::Clips(t) => {
                // Everything else about it can wait until somebody opens the list.
                if matches!(t, clips::Told::Changed) && st.open != Some(Panel::Clips) {
                    return;
                }
                let done = st.clips_told(t);
                self.carry_out(done);
            }
            Msg::Menu(t) => st.start_told(t),
            Msg::App(class, a) => drop(st.apps.insert(class, a)),
            Msg::Net(n) => {
                // Another network: the list is not right any more.
                if n.wifi != st.net.wifi && st.open == Some(Panel::Wifi) {
                    let _ = self.hands.devices.send(devices::Ask::Networks);
                }
                st.net = n;
            }
            Msg::Bluetooth(b) => st.bluetooth = b,
            Msg::Power(p) => {
                st.power = p;
                if st.open == Some(Panel::Battery) {
                    let _ = self.hands.facts.send(facts::Ask::Cell);
                }
            }
            Msg::Networks(n) => st.networks = Some(n),
            Msg::Asked(what, failed) => {
                if what.is_some() && st.busy == what {
                    st.busy = None;
                    st.failed = what.filter(|_| failed);
                }
            }
            Msg::Weather(w) => st.weather = Some(w),
            Msg::Agents(a) => st.agents = a,
            Msg::Update(told) => {
                let done = st.update_told(told, update::failed);
                self.carry_out(done);
            }
            Msg::Cities(c) => st.cities = c,
            Msg::Switches(s) => st.switches = s,
            Msg::Fact(f) => st.learn(f),
            Msg::Near(n) => st.near = n,
            Msg::Bar(b) => (st.bar, st.extras) = (b.kinds, b.extras),
            Msg::Tray(t) => {
                if st.open == Some(Panel::Menu) && !st.menu.as_ref().is_some_and(|m| t.iter().any(|i| i.key == m.0)) {
                    st.act(Act::Close);
                }
                st.tray = t;
            }
            Msg::TrayMenu(key, lines) => {
                if lines.is_empty() {
                    return;
                }
                st.act(Act::Close);
                (st.menu, st.open) = (Some((key, lines)), Some(Panel::Menu));
            }
            Msg::Theme(p) => st.pal = *p,
            Msg::Paste(t) => return self.key(|s, now| s.typed(&t, now)),
            Msg::Say(words, answer) => {
                let _ = answer.send(self.command(&words, now));
            }
        }
        self.scene.refresh(now);
        self.change();
    }
    /// The space above the strip is another one now.
    fn move_strip(&mut self) {
        let cfg = &self.scene.st.cfg;
        let high = cfg.margin + crate::panels::views::PILL_H as i32;
        if cfg.replace_bar {
            sources::thread("bar", move || omarchy::hide_bar(high));
        }
        self.reserve();
        self.scene.refresh(Instant::now());
        self.change();
    }
    /// Keep windows from going under the strip, or let them.
    fn reserve(&mut self) {
        let st = &self.scene.st;
        self.reserves = st.reserves();
        self.layer.set_exclusive_zone(if self.reserves { st.cfg.margin + crate::panels::views::PILL_H as i32 } else { 0 });
        self.layer.commit();
    }
    /// Ask to be told when nobody is there any more. Hyprland does the counting.
    fn watch_idle(&mut self) {
        if let Some(i) = self.idler.take() {
            i.destroy();
        }
        self.scene.st.away.idle = false;
        let after = self.scene.st.cfg.dim.clamp(0, 24 * 60) as u32;
        if let (Some(m), Some(seat), true) = (&self.idlers, &self.seat, after > 0) {
            self.idler = Some(m.get_idle_notification(after * 60_000, seat, &self.qh, Mine));
        }
    }
    fn note(&mut self, told: Told, now: Instant) -> Vec<Effect> {
        let st = &mut self.scene.st;
        match told {
            Told::Hello => {
                st.deck.alone();
                (st.deck.on, st.deck.greeted, self.told) = (true, Some(now), 0);
            }
            Told::New(n, face) => return st.arrive(*n, face),
            Told::Face(key, face) => {
                if st.deck.get(key).is_some() {
                    st.deck.faces.insert(key, face);
                }
            }
            Told::Closed(id) => return st.taken_back(id),
            Told::Quiet(on) => st.switches.quiet = on,
            Told::Run(o) => return st.order(o),
            Told::Gone => {
                st.deck.alone();
                st.deck.on = false;
            }
        }
        vec![]
    }
    fn command(&mut self, words: &[String], now: Instant) -> String {
        let act = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["toggle"] => Act::Toggle,
            ["open", "notifications"] if self.scene.st.open == Some(Panel::Home) && self.scene.st.tab == Tab::Notes => Act::None,
            ["open" | "panel", "notifications"] => Act::Notes,
            // These come from our plugin in the shell of Omarchy.
            ["menu", route, live] => {
                let Some(mut m) = menu::read() else { return "The menu of Omarchy cannot be read.\n".into() };
                m.tell(live);
                let done = self.scene.start_called(route, m, now);
                self.carry_out(done);
                return String::new();
            }
            ["menu-more", live] => {
                let Some(done) = self.scene.st.start_news(live) else { return "closed\n".into() };
                self.carry_out(done);
                return String::new();
            }
            ["menu-close"] if self.scene.st.open == Some(Panel::Start) => Act::Close,
            ["menu-close"] | ["open", "menu"] if self.scene.st.open == Some(Panel::Start) || words[0] == "menu-close" => Act::None,
            ["level", what, value, ref more @ ..] => {
                let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| (v / 100.0).max(0.0)) else { return "no\n".into() };
                let level = if what == "light" { Level::Light(v) } else { Level::Volume { value: v, muted: more == ["1"] } };
                return if self.scene.st.level_told(level) { String::new() } else { "no\n".into() };
            }
            ["open" | "panel", "menu"] => Act::OmarchyMenu("root"),
            ["open" | "panel", ref rest @ ..] if rest.len() < 2 => {
                let p = match rest.first() {
                    None | Some(&"home") => Panel::Home,
                    Some(&"quick") => Panel::Quick,
                    Some(&"wifi") => Panel::Wifi,
                    Some(&"bluetooth") => Panel::Bluetooth,
                    Some(&"sound") => Panel::Sound,
                    Some(&"weather") => Panel::Weather,
                    Some(&"display") => Panel::Display,
                    Some(&"battery") => Panel::Battery,
                    Some(&"system") => Panel::System,
                    Some(&"clipboard") => Panel::Clips,
                    Some(&"windows") => Panel::Windows,
                    Some(&"agents") => Panel::Agents,
                    Some(&"settings") => Panel::Settings,
                    _ => return "There is home, quick, wifi, bluetooth, sound, display, battery, weather, system, agents, notifications, clipboard, menu, windows and settings.\n".into(),
                };
                // `panel` is for keys: it also closes it again.
                if words[0] == "open" && self.scene.st.open == Some(p) {
                    Act::None
                } else {
                    Act::Open(p)
                }
            }
            ["close"] => Act::Close,
            ["pause"] => Act::Media(Cmd::Toggle),
            ["next"] => Act::Media(Cmd::Next),
            ["previous"] => Act::Media(Cmd::Prev),
            ["timer", "stop"] => Act::TimerStop,
            ["timer", "pause"] => Act::TimerPause,
            ["timer", ref length @ ..] if !length.is_empty() => match crate::logic::quickadd::duration(&length.join(" ")) {
                Some(secs) => {
                    let done = self.scene.st.start(Timer::new(secs, false));
                    self.carry_out(done);
                    return String::new();
                }
                None => return "That is no length of time. Try: hyprisle timer 25, or 1h 30m\n".into(),
            },
            ["status"] => return self.status(),
            ["set", name, ref value @ ..] => {
                let Some(key) = config::KEYS.iter().find(|k| **k == name) else {
                    return format!("There is no setting {name}. These are: {}\n", config::KEYS.join(", "));
                };
                // A word may come without the quotes it would have in the file.
                let value = value.join(" ");
                let read = format!("v = {value}").parse::<toml::Table>().ok().and_then(|mut t| t.remove("v"));
                let done = self.scene.act(Act::Set(key, read.unwrap_or(toml::Value::String(value))), now);
                if done.is_empty() {
                    return format!("{name} cannot be that.\n");
                }
                self.carry_out(done);
                self.change();
                return "ok\n".into();
            }
            ["update"] => {
                let st = &mut self.scene.st;
                if let Some(why) = st.update.trouble {
                    return format!("{why}.\n");
                }
                let done = st.update();
                st.update.wanted = true;
                self.carry_out(done);
                self.scene.act(Act::Settings(Page::About), now);
                return "Looking. The settings show how it goes.\n".into();
            }
            ["quit"] => {
                self.done = Some(Ok(()));
                return String::new();
            }
            _ => return "Hyprisle does not know that. See: hyprisle --help\n".into(),
        };
        let done = self.scene.act(act, now);
        self.carry_out(done);
        String::new()
    }
    fn status(&self) -> String {
        let (chip, blur) = (
            self.gpu.as_ref().map(Gpu::name).unwrap_or_default(),
            match self.blur {
                Some(_) if sources::desk::blurs() => "by Hyprland",
                Some(_) => "off in Hyprland, so panels let almost nothing through",
                None => "not available",
            },
        );
        let memory = memory().map_or("unknown".into(), |(own, chip)| format!("{} MB ({} own, {} for graphics)", (own + chip) / 1024, own / 1024, chip / 1024));
        let shows = match self.scene.st.pill() {
            _ if self.scene.st.open == Some(Panel::Home) => "home panel",
            _ if self.scene.st.open == Some(Panel::Clips) => "clipboard",
            _ if self.scene.st.open == Some(Panel::Start) => "menu",
            _ if self.scene.st.open == Some(Panel::Windows) => "windows",
            _ if self.scene.st.open.is_some() => "a panel",
            Pill::Idle => "window or greeting",
            Pill::Media => "music",
            Pill::Timer => "timer",
            Pill::Toast => "a timer that ended",
            Pill::Note(_) => "a notification",
            Pill::Next(..) => "next event",
            Pill::Level(_) => "volume or brightness",
        };
        let who = |ours| if ours { "in Hyprisle" } else { "from Omarchy" };
        let (notes, copied, start, levels) = (who(self.scene.st.deck.on), who(self.scene.st.clips.ours), who(self.scene.st.start.ours), who(self.scene.st.levels));
        let tab = match self.scene.st.wins.who {
            alttab::Who::Hyprisle => "in Hyprisle",
            alttab::Who::Omarchy => "from Omarchy",
            alttab::Who::Own => "a shortcut of your own",
        };
        let st = &self.scene.st;
        let strip = match () {
            _ if st.resting() => "out of the way",
            _ if st.tucked() => "out of the way, only the middle pill is there",
            _ if st.leaves() => "called by the edge of the screen",
            _ => "there",
        };
        let u = &self.scene.st.update;
        let updates = match (&u.stage, u.newer()) {
            _ if u.trouble.is_some() => u.trouble.unwrap_or("").to_string(),
            (Stage::Failed(e), _) => e.clone(),
            (Stage::Fetching(v), _) => format!("fetching, {} %", (v * 100.0) as i32),
            (Stage::Ready, _) => "a new version is in place and starts in a quiet moment".into(),
            (Stage::Looking, _) => "looking".into(),
            (_, Some(r)) => format!("version {} is here", r.version),
            (Stage::Silence, _) => "GitHub did not answer".into(),
            (Stage::Looked, _) => "this is the newest version".into(),
            (Stage::Rest, _) => if self.scene.st.cfg.updates == "off" { "off" } else { "not looked yet" }.into(),
        };
        format!(
            "Hyprisle {}\nupdates: {updates}\nstrip: {strip}\nshows: {shows}\nnotifications: {notes}\nclipboard: {copied}\nmenu: {start}\nvolume and brightness: {levels}\nalt+tab: {tab}\nmemory: {memory}\ndrawn by: {chip}, scale {}\nblur: {blur}\nframes so far: {}\n",
            env!("CARGO_PKG_VERSION"),
            self.scale,
            self.frames
        )
    }
    fn carry_out(&mut self, all: Vec<Effect>) {
        let mut late: Vec<&'static str> = vec![];
        let st = &self.scene.st;
        for e in all {
            let saved = match e {
                Effect::Media(c) => {
                    if let Some(t) = &st.track {
                        let _ = self.hands.media.send((t.player.clone(), c));
                    }
                    Ok(())
                }
                Effect::SaveTodos => store::save(&data_dir().join("todos.json"), &st.todos),
                Effect::SaveEvents => store::save(&data_dir().join("events.json"), &st.own),
                Effect::SaveTimer => store::save(&data_dir().join("timer.json"), &st.timer.as_ref().map(|t| t.kept(utc_now())).unwrap_or_default()),
                Effect::Run(words) => {
                    run::go(words);
                    Ok(())
                }
                Effect::Switch(words) => {
                    let look = self.hands.look.clone();
                    sources::thread("switch", move || {
                        run::ask(&words.iter().map(String::as_str).collect::<Vec<_>>());
                        let _ = look.send(());
                    });
                    Ok(())
                }
                Effect::Desk(new, old) => {
                    sources::desk::send(new, old);
                    Ok(())
                }
                Effect::Focus(window, minimized) => {
                    self.after = Some((window, minimized));
                    Ok(())
                }
                Effect::Language => {
                    sources::desk::next_language();
                    Ok(())
                }
                Effect::OmarchyMenu(m) => {
                    omarchy::menu(m);
                    Ok(())
                }
                Effect::OmarchyPanel(id) => {
                    // Only the last word of it: whichever one is on the bar.
                    omarchy::panel(&if id.contains('.') { id } else { omarchy::widget(&id) });
                    Ok(())
                }
                Effect::Agents(a) => {
                    let _ = self.hands.agents.send(a);
                    Ok(())
                }
                Effect::Devices(a) => {
                    let _ = self.hands.devices.send(a);
                    Ok(())
                }
                Effect::Tray(a) => {
                    let _ = self.hands.tray.send(a);
                    Ok(())
                }
                Effect::Volume(v) => {
                    let _ = self.hands.volume.send(v);
                    Ok(())
                }
                Effect::Loud(streams, v) => {
                    let _ = self.hands.loud.send((streams, v));
                    Ok(())
                }
                Effect::Facts(a) => {
                    let _ = self.hands.facts.send(a);
                    Ok(())
                }
                Effect::Light(v) => {
                    let _ = self.hands.light.send(v);
                    Ok(())
                }
                Effect::Note(say) => {
                    if !self.hands.notes.say(say.clone()) {
                        // Without the shell of Omarchy these can still be done.
                        match say {
                            notes::Say::Exec(argv) => run::go(argv),
                            notes::Say::Open(url) => run::go(run::words(&["xdg-open", &url])),
                            _ => {}
                        }
                    }
                    Ok(())
                }
                Effect::SaveNotes => {
                    let _ = self.hands.keep.send(st.deck.all.clone());
                    Ok(())
                }
                Effect::Clips(ask) => {
                    let _ = self.hands.clips.send(ask);
                    Ok(())
                }
                Effect::Menu(ask) => {
                    let _ = self.hands.menu.send(ask);
                    Ok(())
                }
                Effect::Set(key, value) => {
                    late.push(key);
                    config::keep(key, &value)
                }
                Effect::Moves(key) => {
                    late.push(key);
                    Ok(())
                }
                Effect::SettingsFile => {
                    let file = config::file();
                    if !file.exists() {
                        let _ = std::fs::create_dir_all(config::config_dir());
                        let _ = std::fs::write(&file, "# Settings of Hyprisle. All of them are explained in config.example.toml beside this file.\n");
                    }
                    run::go(vec!["omarchy-launch-editor".into(), file.to_string_lossy().into_owned()]);
                    Ok(())
                }
                Effect::Update(ask) => {
                    let _ = self.hands.update.send(ask);
                    Ok(())
                }
                Effect::Tell(v) => {
                    if update::tell(v) {
                        say(tr("Hyprisle {} is here"), &v.to_string(), tr("The settings say what is new, and bring it."));
                    }
                    Ok(())
                }
                Effect::Secret(code) => {
                    notes::copy(code);
                    Ok(())
                }
                Effect::Chime => {
                    if st.cfg.sound {
                        chime();
                    }
                    Ok(())
                }
            };
            if let Err(e) = saved {
                eprintln!("hyprisle: cannot save: {e}");
            }
        }
        late.into_iter().for_each(|key| self.obey(key));
    }

    // ---- drawing ----

    fn draw(&mut self) {
        let now = Instant::now();
        self.scene.rest(now);
        let alive = self.scene.alive(now);
        if self.scene.stale {
            self.dirty = Dirty::All;
        }
        if self.waiting || (self.dirty == Dirty::No && !alive && !self.moved) {
            return;
        }
        let shapes = self.scene.shapes(now);
        // The blur follows the glass, clicks go by where it is headed.
        let blurred: Vec<_> = shapes.iter().flat_map(|s| pieces(*s, 1.0)).collect();
        if let Some(b) = self.blur.as_ref().filter(|_| blurred != self.blurred) {
            if let Some(r) = region(&self.compositor, &blurred) {
                b.set_blur_region(Some(r.wl_region()));
                self.blurred = blurred;
            }
        }
        let touch: Vec<_> = self.scene.targets().into_iter().chain(self.scene.edges().map(|rect| Shape { rect, radius: 0.0 })).flat_map(|s| pieces(s, 0.0)).collect();
        if touch != self.touch {
            if let Some(r) = region(&self.compositor, &touch) {
                self.layer.set_input_region(Some(r.wl_region()));
                self.touch = touch;
                self.layer.commit();
            }
        }
        // While it is away the time goes on, but there is nothing to draw.
        if self.scene.blank(now) && !self.moved && self.drawn.is_empty() {
            (self.dirty, self.scene.stale) = (Dirty::No, false);
            return;
        }
        let Some(gpu) = &mut self.gpu else { return };
        let k = self.scale;
        let part = match self.scene.wave() {
            Some(w) if self.dirty == Dirty::Wave && !alive => w.inset(-2.0, -2.0),
            _ => {
                // What is on its way in or out has no shape yet, but it is never taller than the strip.
                let strip = rect(0.0, 0.0, self.size.0 as f32, self.scene.st.cfg.margin as f32 + crate::panels::views::PILL_H + REACH + 10.0);
                shapes.iter().chain(&self.drawn).map(|s| s.rect.inset(-REACH - 6.0, -REACH - 6.0)).fold(strip, |a, b| {
                    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                    rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
                })
            }
        };
        let changed = ((part.x * k).floor() as i32, (part.y * k).floor() as i32, (part.w * k).ceil() as i32 + 1, (part.h * k).ceil() as i32 + 1);
        let surface = self.layer.wl_surface().clone();
        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        let scene = &mut self.scene;
        let r = gpu.frame(changed, |c| {
            c.scale((k, k));
            scene.draw(c, now);
        });
        // The sheet waits for its layer, so the glass and the blur behind it change at the same moment.
        surface.commit();
        self.frames += 1;
        (self.waiting, self.dirty, self.drawn, self.moved) = (true, Dirty::No, shapes, alive);
        self.scene.stale = false;
        if let Err(e) = r {
            self.done = Some(Err(e.into()));
        } else if !std::mem::replace(&mut self.alone, true) {
            // Only now that there is something in its place.
            let cfg = &self.scene.st.cfg;
            let (high, bar, notes, clips, menu) = (cfg.margin + crate::panels::views::PILL_H as i32, cfg.replace_bar, cfg.notifications, cfg.clipboard, cfg.menu);
            let (tab, no_dock, levels) = (cfg.switcher, cfg.replace_dock, cfg.volume || cfg.brightness);
            let post = self.post.clone();
            sources::thread("bar", move || {
                if bar {
                    omarchy::hide_bar(high);
                }
                if no_dock {
                    dock::hide();
                }
                if notes || clips || menu || levels {
                    omarchy::take(notes, clips, menu, levels, &post);
                }
                if tab {
                    alttab::take(&post);
                }
                if no_dock {
                    // After a login the shell may have started with its settings from before, and written them down again.
                    dock::hide();
                }
            });
        }
    }
    /// The surface has its size, or another scale.
    fn fit(&mut self) {
        self.cover.set_destination(self.size.0, self.size.1);
        self.layer.wl_surface().attach(Some(&self.pixel), 0, 0);
        self.layer.wl_surface().damage_buffer(0, 0, 1, 1);
        self.high = self.high.min(self.size.1);
        self.lay();
        self.scene.st.room = self.size.1 as f32 - self.scene.st.cfg.margin as f32 - 14.0;
        self.scene.rescale(self.scale);
        self.scene.resize(self.size.0 as f32, Instant::now());
        self.scene.refresh(Instant::now());
        self.change();
    }
    /// Begin anew with the graphics chip: only that gives back what the driver has kept for later. What is on the screen stays.
    fn renew(&mut self) {
        // Nothing may be left that lies on the chip.
        self.scene.shots.clear();
        if let (Some(s), Some(g)) = (&mut self.shots, &mut self.gpu) {
            s.stop(g);
            s.clear();
        }
        self.gpu = None;
        self.lay();
        self.dirty = Dirty::All;
    }
    /// Make the sheet as large as it should be.
    fn lay(&mut self) {
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        let size = (px(self.size.0), px(self.high));
        self.viewport.set_destination(self.size.0, self.high);
        match &mut self.gpu {
            Some(g) => g.resize(size),
            None => match Gpu::new(&self.conn, &self.sheet, size) {
                Ok(g) => self.gpu = Some(g),
                Err(e) => self.done = Some(Err(format!("cannot draw: {e}").into())),
            },
        }
    }
    fn rescale(&mut self, scale: f32) {
        if scale != self.scale && scale > 0.0 {
            self.scale = scale;
            if self.gpu.is_some() {
                self.fit();
            }
        }
    }

    // ---- focus ----

    /// While a panel is open it gets the keys, and a click anywhere else closes it.
    fn grab_keys(&mut self) {
        if let Some(g) = self.grab.take() {
            g.destroy();
        }
        self.layer.set_keyboard_interactivity(match (self.keys, &self.grabs) {
            (false, _) => KeyboardInteractivity::None,
            (true, Some(_)) => KeyboardInteractivity::OnDemand,
            (true, None) => KeyboardInteractivity::Exclusive,
        });
        if let Some(m) = self.grabs.as_ref().filter(|_| self.keys) {
            let g = m.create_grab(&self.qh, Mine);
            g.add_surface(self.layer.wl_surface());
            g.commit();
            self.grab = Some(g);
        }
        self.layer.commit();
    }
    fn point(&mut self) {
        let Some((device, (serial, now))) = self.cursor.as_ref().zip(self.looks) else { return };
        let want = match self.scene.over() {
            Some(Act::Field(_)) => Cursor::Text,
            Some(Act::None) | None => Cursor::Default,
            Some(_) => Cursor::Pointer,
        };
        if want != now {
            device.set_shape(serial, want);
            self.looks = Some((serial, want));
        }
    }
    fn key(&mut self, f: impl FnOnce(&mut Scene, Instant)) {
        f(&mut self.scene, Instant::now());
        self.change();
    }
    fn type_key(&mut self, e: KeyEvent) {
        if !self.keys {
            return;
        }
        let (done, clip) = keys::press(&mut self.scene, &e, self.modifiers, Instant::now());
        self.carry_out(done);
        match clip {
            Some(Clip::Paste) => paste(self.post.clone()),
            Some(Clip::Copy(t)) => copy(t),
            None => {}
        }
        self.change();
    }
}

/// Writes the notifications down, and only the last state when many come at once: a disk may take its time.
fn keeper() -> std::sync::mpsc::Sender<Vec<notes::Note>> {
    let (tx, rx) = std::sync::mpsc::channel::<Vec<notes::Note>>();
    sources::thread("keep", move || {
        while let Ok(mut all) = rx.recv() {
            std::thread::sleep(Duration::from_millis(150));
            while let Ok(next) = rx.try_recv() {
                all = next;
            }
            if let Err(e) = notes::save(&all) {
                eprintln!("hyprisle: cannot save the notifications: {e}");
            }
        }
    });
    tx
}
fn say(title: &str, version: &str, more: &str) {
    run::go(run::words(&["notify-send", "-a", crate::logic::APP, "-i", "hyprisle", &title.replace("{}", version), more]));
}
/// What there is to say about the version that runs now, and when it has proved itself.
fn after_a_start(news: Option<News>, seen: bool) {
    sources::thread("news", move || {
        // Whoever shows notifications has to be there first.
        std::thread::sleep(Duration::from_secs(6));
        match news {
            Some(News::Updated) if !seen => say(tr("Hyprisle is now {}"), env!("CARGO_PKG_VERSION"), ""),
            Some(News::Failed(v)) => say(tr("Hyprisle {} did not start"), &v, tr("The version before it is back.")),
            _ => {}
        }
        std::thread::sleep(update::PROVED);
        update::proved();
    });
}
/// The cities of the world clock, and what else is on the bar of Omarchy.
fn around(post: Post) {
    sources::thread("around", move || {
        let _ = post.send(Msg::Bar(omarchy::bar()));
        let _ = post.send(Msg::Cities(omarchy::cities()));
    });
}
fn region(c: &CompositorState, all: &[(i32, i32, i32, i32)]) -> Option<Region> {
    let r = Region::new(c).ok()?;
    all.iter().for_each(|p| r.add(p.0, p.1, p.2, p.3));
    Some(r)
}

// ---- helpers of the system ----

/// `wl-copy` and `wl-paste` come with Omarchy.
fn copy(text: String) {
    sources::thread("copy", move || {
        if let Ok(mut p) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(text.as_bytes());
            }
            let _ = p.wait();
        }
    });
}
fn paste(post: Post) {
    sources::thread("paste", move || {
        let Ok(mut p) = Command::new("wl-paste").args(["--no-newline", "--type", "text"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let mut out = vec![];
        if let Some(o) = p.stdout.take() {
            let _ = o.take(64 << 10).read_to_end(&mut out);
        }
        let _ = p.wait();
        let _ = post.send(Msg::Paste(String::from_utf8_lossy(&out).into_owned()));
    });
}
fn chime() {
    const SOUND: &str = "/usr/share/sounds/freedesktop/stereo/complete.oga";
    sources::thread("chime", || {
        if std::path::Path::new(SOUND).exists() {
            let _ = Command::new("pw-play").arg(SOUND).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    });
}
/// Our own share of the memory, and what the graphics chip holds for us, in KB. On a chip without memory of its own that is
/// the same memory, so both count.
fn memory() -> Option<(u64, u64)> {
    let number = |l: &str| l.split_whitespace().next()?.parse::<u64>().ok();
    let all = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    let own = all.lines().find_map(|l| number(l.strip_prefix("Pss:")?))?;
    let mut clients = std::collections::HashMap::new();
    for f in std::fs::read_dir("/proc/self/fdinfo").ok()?.flatten() {
        let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
        // Several descriptors may belong to one and the same.
        let Some(id) = t.lines().find_map(|l| l.strip_prefix("drm-client-id:")) else { continue };
        let held = t.lines().filter_map(|l| number(l.strip_prefix("drm-resident-")?.split_once(':')?.1)).sum::<u64>();
        clients.insert(id.trim().to_string(), held);
    }
    Some((own, clients.values().sum()))
}
pub fn utc_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// Seconds as if local time was UTC.
pub fn local_now() -> i64 {
    let now = utc_now();
    // SAFETY: plain numbers that the function fills in.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        // Notices when somebody travels to another time zone.
        libc::tzset();
        libc::localtime_r(&now, &mut t);
        now + t.tm_gmtoff
    }
}

/// Wakes us up once, also right after the computer has slept through the moment.
struct Clock {
    fd: OwnedFd,
    asleep: Duration,
}
impl Clock {
    fn new() -> std::io::Result<Clock> {
        // SAFETY: a new descriptor that nobody else owns.
        let fd = unsafe { libc::timerfd_create(libc::CLOCK_BOOTTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Clock { fd: unsafe { OwnedFd::from_raw_fd(fd) }, asleep: Self::asleep() })
    }
    fn set(&self, after: Duration) {
        let after = after.max(Duration::from_millis(1));
        let at = libc::timespec { tv_sec: after.as_secs() as _, tv_nsec: after.subsec_nanos() as _ };
        let t = libc::itimerspec { it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 }, it_value: at };
        // SAFETY: our own descriptor and a value that lives through the call.
        unsafe { libc::timerfd_settime(self.fd.as_raw_fd(), 0, &t, std::ptr::null_mut()) };
    }
    fn clear(&self) {
        let mut n = [0u8; 8];
        // SAFETY: eight bytes is what a timer hands out.
        unsafe { libc::read(self.fd.as_raw_fd(), n.as_mut_ptr() as *mut _, 8) };
    }
    /// How long the computer has slept since it started.
    fn asleep() -> Duration {
        let read = |id| unsafe {
            let mut t: libc::timespec = std::mem::zeroed();
            libc::clock_gettime(id, &mut t);
            Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
        };
        let awake = read(libc::CLOCK_MONOTONIC);
        read(libc::CLOCK_BOOTTIME).saturating_sub(awake)
    }
    /// It has slept for so long since this was last asked.
    fn slept(&mut self) -> Option<Duration> {
        let now = Self::asleep();
        let gone = now.saturating_sub(std::mem::replace(&mut self.asleep, now));
        (gone > Duration::from_millis(500)).then_some(gone)
    }
}

// ---- what Wayland says ----

/// For the protocols the toolkit does not know.
#[derive(Clone, Copy)]
pub struct Mine;
macro_rules! silent {
    ($($t:ty),*) => { $(impl Dispatch2<$t, App> for Mine {
        fn event(&self, _: &mut App, _: &$t, _: <$t as wayland_client::Proxy>::Event, _: &Connection, _: &QueueHandle<App>) {}
    })* };
}
/// A shortcut: on to the next window, or back.
struct Hop(bool);
impl Dispatch2<hyprland_global_shortcut_v1::HyprlandGlobalShortcutV1, App> for Hop {
    fn event(&self, app: &mut App, _: &hyprland_global_shortcut_v1::HyprlandGlobalShortcutV1, e: hyprland_global_shortcut_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if let hyprland_global_shortcut_v1::Event::Pressed { .. } = e {
            let done = app.scene.alt_tab(self.0, Instant::now());
            app.carry_out(done);
            app.change();
        }
    }
}
struct After(String, bool);
impl Dispatch2<wl_callback::WlCallback, App> for After {
    fn event(&self, _: &mut App, _: &wl_callback::WlCallback, _: wl_callback::Event, _: &Connection, _: &QueueHandle<App>) {
        sources::desk::focus(self.0.clone(), self.1);
    }
}
impl Dispatch2<hyprland_toplevel_export_frame_v1::HyprlandToplevelExportFrameV1, App> for Mine {
    fn event(&self, app: &mut App, f: &hyprland_toplevel_export_frame_v1::HyprlandToplevelExportFrameV1, e: hyprland_toplevel_export_frame_v1::Event, conn: &Connection, qh: &QueueHandle<App>) {
        let (Some(shots), Some(gpu)) = (&mut app.shots, &mut app.gpu) else { return };
        // The old picture has to go before the new one takes its place, or there would be two for a moment.
        if let (hyprland_toplevel_export_frame_v1::Event::Ready { .. }, Some(w)) = (&e, shots.at()) {
            app.scene.shots.remove(w);
        }
        if let Some((window, picture)) = shots.told(f, e, gpu, conn, qh) {
            if let Some(p) = picture {
                app.scene.shots.insert(window, p);
            }
            app.dirty = Dirty::All;
        }
    }
}
silent!(
    ZwpPointerGesturesV1,
    WpSinglePixelBufferManagerV1,
    ExtIdleNotifierV1,
    WlBuffer,
    WpViewporter,
    WpViewport,
    WpFractionalScaleManagerV1,
    HyprlandFocusGrabManagerV1,
    HyprlandGlobalShortcutsManagerV1,
    HyprlandToplevelExportManagerV1,
    ZwpLinuxDmabufV1,
    ZwpLinuxBufferParamsV1
);
impl Dispatch2<ZwpPointerGestureHoldV1, App> for Mine {
    fn event(&self, app: &mut App, _: &ZwpPointerGestureHoldV1, e: zwp_pointer_gesture_hold_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if let zwp_pointer_gesture_hold_v1::Event::Begin { .. } = e {
            app.scene.halt(Instant::now());
            app.wake();
        }
    }
}
impl Dispatch2<wp_fractional_scale_v1::WpFractionalScaleV1, App> for Mine {
    fn event(&self, app: &mut App, _: &wp_fractional_scale_v1::WpFractionalScaleV1, e: wp_fractional_scale_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e {
            app.rescale(scale as f32 / 120.0);
        }
    }
}
impl Dispatch2<hyprland_focus_grab_v1::HyprlandFocusGrabV1, App> for Mine {
    /// Somebody clicked somewhere else.
    fn event(&self, app: &mut App, g: &hyprland_focus_grab_v1::HyprlandFocusGrabV1, _: hyprland_focus_grab_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if app.grab.as_ref() == Some(g) {
            let done = app.scene.act(Act::Close, Instant::now());
            app.carry_out(done);
            app.change();
        }
    }
}

impl Dispatch2<ExtIdleNotificationV1, App> for Mine {
    fn event(&self, app: &mut App, i: &ExtIdleNotificationV1, e: ext_idle_notification_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if app.idler.as_ref() == Some(i) {
            app.scene.st.away.idle = matches!(e, ext_idle_notification_v1::Event::Idled);
            app.scene.refresh(Instant::now());
            app.change();
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {
        self.waiting = false;
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, o: &wl_output::WlOutput) {
        if let Some(name) = self.outputs.info(o).and_then(|i| i.name) {
            sources::desk::on_screen(&name);
        }
        // On a low screen there is less room for a panel.
        let tall = self.outputs.info(o).and_then(|i| i.logical_size).map_or(1080, |s| s.1);
        let want = scene::height(self.scene.st.cfg.margin as f32, tall as f32) as i32;
        if want != self.size.1 {
            self.layer.set_size(0, want as u32);
            self.layer.commit();
        }
    }
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &wl_output::WlOutput) {}
}
impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        // The screen it was on is gone. systemd starts us again, on one that is there.
        self.done = Some(Err("the screen is gone".into()));
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        let new = (c.new_size.0.max(1) as i32, c.new_size.1.max(1) as i32);
        if new != self.size || self.gpu.is_none() {
            self.size = new;
            self.fit();
        }
    }
}
impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: WlSeat, c: Capability) {
        if self.seat.is_none() {
            self.seat = Some(seat.clone());
            self.watch_idle();
        }
        if c == Capability::Keyboard && self.keyboard.is_none() {
            let repeat = Box::new(|app: &mut App, _: &WlKeyboard, e: KeyEvent| {
                app.type_key(e);
            });
            self.keyboard = self.seats.get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat).ok();
        }
        if c == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seats.get_pointer(qh, &seat).ok();
            self.hold = self.gestures.as_ref().zip(self.pointer.as_ref()).map(|(g, p)| g.get_hold_gesture(p, qh, Mine));
            self.cursor = self.cursors.as_ref().zip(self.pointer.as_ref()).map(|(m, p)| m.get_shape_device(p, qh));
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, c: Capability) {
        if c == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release();
            }
        }
        if c == Capability::Pointer {
            if let Some(d) = self.cursor.take() {
                d.destroy();
            }
            if let Some(h) = self.hold.take() {
                h.destroy();
            }
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        let (now, ours) = (Instant::now(), self.layer.wl_surface().clone());
        for e in events.iter().filter(|e| e.surface == ours) {
            let (x, y) = (e.position.0 as f32, e.position.1 as f32);
            match e.kind {
                PointerEventKind::Enter { serial } => {
                    // It may still look like it did on the window it came from.
                    if let Some(d) = &self.cursor {
                        d.set_shape(serial, Cursor::Default);
                    }
                    self.looks = Some((serial, Cursor::Default));
                    let done = self.scene.moved(x, y, now);
                    self.carry_out(done);
                }
                PointerEventKind::Leave { .. } => {
                    self.looks = None;
                    self.scene.left(now);
                }
                PointerEventKind::Motion { .. } => {
                    let done = self.scene.moved(x, y, now);
                    self.carry_out(done);
                }
                PointerEventKind::Press { button: BTN_LEFT, .. } => {
                    let done = self.scene.pressed(now);
                    self.carry_out(done);
                }
                PointerEventKind::Release { button: b @ (BTN_RIGHT | BTN_MIDDLE), .. } => {
                    let done = self.scene.other(b == BTN_MIDDLE, now);
                    self.carry_out(done);
                }
                PointerEventKind::Release { button: BTN_LEFT, .. } => {
                    let done = self.scene.released(now);
                    self.carry_out(done);
                }
                PointerEventKind::Axis { time, vertical, source, .. } => {
                    use wl_pointer::AxisSource;
                    let by = vertical.absolute as f32 * AXIS;
                    let done = match source {
                        _ if vertical.stop => {
                            self.scene.lift(time, now);
                            vec![]
                        }
                        Some(AxisSource::Finger) if by != 0.0 => self.scene.drag(by, time, now),
                        // A step says itself how long it is; older compositors only count them.
                        Some(AxisSource::Wheel) if vertical.value120 != 0 => self.scene.wheel(vertical.value120 as f32, true, now),
                        Some(AxisSource::Wheel) if vertical.discrete != 0 => self.scene.wheel(vertical.discrete as f32 * STEP, true, now),
                        source => self.scene.wheel(by, source == Some(AxisSource::Wheel), now),
                    };
                    self.carry_out(done);
                }
                _ => {}
            }
        }
        self.wake();
    }
}
impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, e: KeyEvent) {
        self.type_key(e);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, _: KeyEvent) {}
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, m: Modifiers, _: RawModifiers, _: u32) {
        self.modifiers = m;
        if !m.alt && self.scene.st.wins.held {
            let done = self.scene.alt_up(Instant::now());
            self.carry_out(done);
            self.change();
        }
    }
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}
impl BackgroundEffectHandler for App {
    fn background_effect_state(&mut self) -> &mut BackgroundEffectState {
        &mut self.background
    }
    fn update_capabilities(&mut self) {}
}
impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_dispatch2!(App);
delegate_registry!(App);
