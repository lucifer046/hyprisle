//! The sound: the outputs, how loud, and whether somebody listens to a microphone.
use super::{thread, Msg, Post};
use libpulse_binding as pulse;
use pulse::callbacks::ListResult;
use pulse::context::subscribe::{Facility, InterestMaskSet};
use pulse::context::{Context, FlagSet, State};
use pulse::mainloop::standard::{IterateResult, Mainloop};
use pulse::proplist::properties::APPLICATION_NAME;
use pulse::volume::Volume;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    /// 1 is 100 %.
    pub volume: f32,
    pub muted: bool,
    pub output: String,
    /// Name for the system, and for people.
    pub outputs: Vec<(String, String)>,
    pub inputs: Vec<(String, String)>,
    /// The microphone that is used, how loud it is, and whether it hears nothing.
    pub input: String,
    pub mic: f32,
    pub deaf: bool,
    pub programs: Vec<Program>,
    /// Programs that listen to a microphone.
    pub listening: Vec<String>,
}

/// A program that plays something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    /// All that it plays at the same time.
    pub streams: Vec<u32>,
}
/// How loud something is to be: these streams, or without any the microphone.
pub fn set(to: (Vec<u32>, f32)) {
    let v = format!("{:.0}%", to.1 * 100.0);
    if to.0.is_empty() {
        super::run::ask(&["pactl", "set-source-mute", "@DEFAULT_SOURCE@", "0"]);
        super::run::ask(&["pactl", "set-source-volume", "@DEFAULT_SOURCE@", &v]);
    }
    for s in to.0.iter().map(u32::to_string) {
        super::run::ask(&["pactl", "set-sink-input-mute", &s, "0"]);
        super::run::ask(&["pactl", "set-sink-input-volume", &s, &v]);
    }
}
pub fn watch(post: Post) {
    thread("volume", move || loop {
        // The sound server may start later than we do, or be restarted.
        run(&post);
        std::thread::sleep(Duration::from_secs(3));
    });
}

fn run(post: &Post) -> Option<()> {
    let mut main = Mainloop::new()?;
    let context = Rc::new(RefCell::new(Context::new(&main, "Hyprisle")?));
    context.borrow_mut().connect(None, FlagSet::NOFLAGS, None).ok()?;
    let step = |main: &mut Mainloop| matches!(main.iterate(true), IterateResult::Success(_));
    loop {
        if !step(&mut main) {
            return None;
        }
        match context.borrow().get_state() {
            State::Ready => break,
            State::Failed | State::Terminated => return None,
            _ => {}
        }
    }
    // Set when something has changed: asking for it from inside of a callback is not allowed.
    let news = Rc::new(Cell::new(true));
    let told = news.clone();
    context.borrow_mut().set_subscribe_callback(Some(Box::new(move |what, _, _| {
        if matches!(what, Some(Facility::Sink | Facility::Server | Facility::Source | Facility::SourceOutput | Facility::SinkInput)) {
            told.set(true);
        }
    })));
    context.borrow_mut().subscribe(InterestMaskSet::SINK | InterestMaskSet::SERVER | InterestMaskSet::SOURCE | InterestMaskSet::SOURCE_OUTPUT | InterestMaskSet::SINK_INPUT, |_| {});
    let last: Rc<RefCell<Option<Sound>>> = Rc::default();
    let asking = Rc::new(Cell::new(false));
    loop {
        if !asking.get() && news.replace(false) {
            asking.set(true);
            ask(&context.borrow(), last.clone(), asking.clone(), post.clone());
        }
        if !step(&mut main) || !matches!(context.borrow().get_state(), State::Ready) {
            return None;
        }
    }
}
/// The answers come in the order of the questions, so the last one completes it.
fn ask(c: &Context, last: Rc<RefCell<Option<Sound>>>, asking: Rc<Cell<bool>>, post: Post) {
    let i = c.introspect();
    let new = Rc::new(RefCell::new(Sound::default()));
    // The numbers of what are microphones and not the sound of the speakers.
    let real: Rc<RefCell<Vec<u32>>> = Rc::default();
    let n = new.clone();
    i.get_server_info(move |s| {
        let mut n = n.borrow_mut();
        n.output = s.default_sink_name.as_deref().unwrap_or_default().into();
        n.input = s.default_source_name.as_deref().unwrap_or_default().into();
    });
    let (n, r) = (new.clone(), real.clone());
    i.get_source_info_list(move |s| {
        if let ListResult::Item(s) = s {
            if s.monitor_of_sink.is_none() {
                r.borrow_mut().push(s.index);
                let mut n = n.borrow_mut();
                let name = s.name.as_deref().unwrap_or_default().to_string();
                if name == n.input {
                    (n.mic, n.deaf) = (s.volume.avg().0 as f32 / Volume::NORMAL.0 as f32, s.mute);
                }
                n.inputs.push((name, s.description.as_deref().unwrap_or_default().into()));
            }
        }
    });
    let n = new.clone();
    i.get_source_output_info_list(move |o| {
        if let ListResult::Item(o) = o {
            let name = o.proplist.get_str(APPLICATION_NAME).unwrap_or_default();
            // Without the name of a program it is a part of the sound system itself.
            if !o.corked && !name.is_empty() && name != "Hyprisle" && real.borrow().contains(&o.source) && !n.borrow().listening.contains(&name) {
                n.borrow_mut().listening.push(name);
            }
        }
    });
    let n = new.clone();
    i.get_sink_input_info_list(move |p| {
        if let ListResult::Item(p) = p {
            let name = p.proplist.get_str(APPLICATION_NAME).unwrap_or_default();
            if name.is_empty() || name == "Hyprisle" || !p.has_volume {
                return;
            }
            let all = &mut n.borrow_mut().programs;
            match all.iter_mut().find(|o| o.name == name) {
                Some(o) => o.streams.push(p.index),
                None => all.push(Program { name, volume: p.volume.avg().0 as f32 / Volume::NORMAL.0 as f32, muted: p.mute, streams: vec![p.index] }),
            }
        }
    });
    i.get_sink_info_list(move |s| match s {
        ListResult::Item(s) => {
            let mut n = new.borrow_mut();
            let name = s.name.as_deref().unwrap_or_default().to_string();
            if name == n.output {
                (n.volume, n.muted) = (s.volume.avg().0 as f32 / Volume::NORMAL.0 as f32, s.mute);
            }
            n.outputs.push((name, s.description.as_deref().unwrap_or_default().into()));
        }
        _ => {
            asking.set(false);
            let now = new.borrow().clone();
            let mut last = last.borrow_mut();
            if last.as_ref() == Some(&now) {
                return;
            }
            // Another output is not a change of the volume, and neither is the first look.
            let show = last.as_ref().is_some_and(|l| l.output == now.output && (l.volume, l.muted) != (now.volume, now.muted));
            *last = Some(now.clone());
            let _ = post.send(Msg::Sound(now, show));
        }
    });
}
