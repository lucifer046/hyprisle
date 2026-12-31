//! Hyprisle: a strip of glass pills at the top of the screen, and what opens from them.
mod app;
mod config;
mod draw;
mod keys;
mod logic;
mod panels;
mod render;
mod scene;
mod sources;
mod state;

use sources::socket;
use std::process::ExitCode;

const HELP: &str = "\
Hyprisle

  hyprisle                 start it (the installer lets systemd do that)
  hyprisle toggle          open the home panel, or close it
  hyprisle open | close
  hyprisle open quick      also: wifi, bluetooth, sound, weather, system, agents, notifications, clipboard, menu, windows, settings
  hyprisle timer 25        start a timer; also 1h 30m, 90s, stop, pause
  hyprisle pause | next | previous
  hyprisle status          what it shows, and how much memory it takes
  hyprisle set glass 0.5   change a setting, by its name in the file
  hyprisle update          look for a new version and put it in place
  hyprisle quit
  hyprisle bar-back        give the bar, dock, notifications, clipboard, menu and Alt+Tab back to Omarchy
  hyprisle --render DIR    draw every view to a picture; `hard` puts them over a page of text, `clear` over nothing
  hyprisle --version

Settings: hyprisle open settings, or ~/.config/hyprisle/config.toml
";

fn main() -> ExitCode {
    // Our threads do little, so they can share. A heap for each of them would only be kept and never filled.
    // SAFETY: nothing else runs yet.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, 2) };
    // Large pictures get memory of their own, that goes back as soon as they do; and Skia need not remember what they look
    // like in full, because we keep them small.
    // SAFETY: nothing else runs yet.
    unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, 256 << 10) };
    skia_safe::graphics::set_resource_cache_total_bytes_limit(1 << 20);
    // Once a new version has taken this place, the system would say that the file is gone.
    let exe = std::env::current_exe().unwrap_or_default();
    let open = std::env::var("HYPRISLE_OPEN").ok();
    std::env::remove_var("HYPRISLE_OPEN");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cfg, wrong) = config::Config::load();
    speak();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {}
        ["--help" | "-h" | "help"] => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        ["--version" | "-V"] => {
            println!("Hyprisle {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        // systemd runs this whenever Hyprisle has ended, also after a crash.
        ["bar-back"] => {
            sources::alttab::give_back();
            sources::dock::show();
            sources::omarchy::give_back();
            sources::omarchy::show_bar();
            sources::dock::shown();
            return ExitCode::SUCCESS;
        }
        ["--render", dir] => return done(render::all(dir.as_ref(), &cfg, render::Behind::Sky).map_err(Into::into)),
        ["--render", dir, "hard"] => return done(render::all(dir.as_ref(), &cfg, render::Behind::Page).map_err(Into::into)),
        ["--render", dir, "clear"] => return done(render::all(dir.as_ref(), &cfg, render::Behind::Nothing).map_err(Into::into)),
        _ => {
            return match socket::ask(&args) {
                Some(s) => {
                    print!("{s}");
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("Hyprisle is not running. Start it: systemctl --user start hyprisle");
                    ExitCode::FAILURE
                }
            }
        }
    }
    if let Some(e) = wrong {
        eprintln!("hyprisle: the settings cannot be read, so everything is as usual:\n{e}");
    }
    if socket::ask(&["status".into()]).is_some() {
        eprintln!("Hyprisle is already running.");
        return ExitCode::FAILURE;
    }
    let news = sources::update::begin(&exe);
    draw::gpu::stay_on_the_chip_of_the_screen();
    match app::run(cfg, &exe, news, open.as_deref()) {
        Ok(app::End::Again(open)) => {
            sources::update::start_again(&exe, open);
            ExitCode::FAILURE
        }
        r => done(r.map(drop)),
    }
}
fn done(r: Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hyprisle: {e}");
            ExitCode::FAILURE
        }
    }
}
/// In the language of the desktop.
fn speak() {
    let name = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    crate::logic::i18n::set_language(crate::logic::i18n::detect(&name));
}
