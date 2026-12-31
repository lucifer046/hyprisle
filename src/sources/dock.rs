//! The dock of Omarchy. It is off while Hyprisle runs, by Omarchy's own setting, and comes back as it was.
use super::{alttab, desk, run};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

/// How the dock was before we switched it off. A dock that somebody has switched off has no such file, and stays off.
fn mark() -> PathBuf {
    crate::config::state_dir().join("dock-hidden")
}
fn visibility() -> Option<String> {
    run::ask(&["omarchy-dock", "visibility"]).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}
fn set(to: &str) {
    if run::ask(&["omarchy-dock", "visibility", to]).is_none() {
        eprintln!("hyprisle: the dock of Omarchy could not be set to {to}");
    }
}

/// Safe to ask for more than once: the shell keeps all of its settings in one file, and may still write down older ones.
pub fn hide() {
    let Some(now) = run::exists("omarchy-dock").then(visibility).flatten() else { return };
    if now != "off" {
        let _ = std::fs::create_dir_all(crate::config::state_dir());
        if std::fs::write(mark(), &now).is_err() {
            return;
        }
        set("off");
    }
    take_key();
}
/// What to set it to again, from what we have written down and how it is now.
fn back<'a>(was: &'a str, now: &str) -> Option<&'a str> {
    // Somebody may have switched it on in the meantime, in a way of their own.
    ["always", "first-app", "hidden"].into_iter().find(|v| *v == was.trim() && now == "off")
}
/// Before anything else goes back to Omarchy, because the shell writes the settings it knows, and has to know this one.
pub fn show() {
    give_key_back();
    let Ok(was) = std::fs::read_to_string(mark()) else { return };
    if let Some(to) = visibility().and_then(|now| back(&was, &now)) {
        set(to);
        std::thread::sleep(Duration::from_millis(250));
    }
}
/// After everything else has gone back.
pub fn shown() {
    if mark().exists() {
        show();
        let _ = std::fs::remove_file(mark());
    }
}

const SUPER: i64 = 64;
const THEIRS: &str = "Minimize window to the dock";
const OURS: &str = "Minimize window";
/// What Omarchy has on Super+M.
const OMARCHY: &str = r#"
hl.unbind("SUPER + M")
hl.bind("SUPER + M", hl.dsp.exec_cmd("omarchy-hyprland-window-minimize"), { description = "Minimize window to the dock" })
"#;
/// Omarchy minimizes nothing while its dock is off, because only that could bring it back. Here the pill of the programs and Alt+Tab
/// do. This does the same as `omarchy-hyprland-window-minimize`, with its mark of where the window was, so that Omarchy can put it
/// back too. Should Hyprisle be gone without a word, it leaves it to Omarchy.
fn ours(pid: u32) -> String {
    format!(
        r#"
local function there()
  local f = io.open("/proc/{pid}/comm")
  local name = f and f:read("l")
  if f then f:close() end
  return name == "hyprisle"
end
hl.unbind("SUPER + M")
hl.bind("SUPER + M", function()
  if not there() then return hl.dispatch(hl.dsp.exec_cmd("omarchy-hyprland-window-minimize")) end
{MINIMIZE}
end, {{ description = "{OURS}" }})
"#
    )
}
const MINIMIZE: &str = r#"
  local w = hl.get_active_window()
  if not w or not w.workspace or w.workspace.id < 1 then return end
  local from, window = tostring(w.workspace.id), "address:" .. w.address
  for _, tag in ipairs(w.tags or {}) do
    if tag:match("^omarchy%-minimized%-from%-%d+$") then hl.dispatch(hl.dsp.window.tag({ tag = "-" .. tag, window = window })) end
  end
  hl.dispatch(hl.dsp.window.tag({ tag = "+omarchy-minimized-from-" .. from, window = window }))
  hl.dispatch(hl.dsp.window.move({ workspace = "special:minimized", follow = false, window = window }))
  -- The pointer stays where it is.
  local still = hl.get_config("cursor.no_warps")
  hl.config({ cursor = { no_warps = true } })
  pcall(hl.dispatch, hl.dsp.focus({ workspace = from }))
  hl.config({ cursor = { no_warps = still } })
"#;

/// Whose Super+M is: `Some(true)` ours, `Some(false)` Omarchy's. Nothing if somebody has given it another meaning.
fn whose(all: &Value) -> Option<bool> {
    let on = |b: &&Value| b["modmask"] == SUPER && b["submap"].as_str().unwrap_or("").is_empty() && b["key"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("m"));
    let mut found = all.as_array()?.iter().filter(on);
    let (one, more) = (found.next()?, found.next());
    match one["description"].as_str() {
        _ if more.is_some() => None,
        Some(OURS) => Some(true),
        Some(THEIRS) => Some(false),
        _ => None,
    }
}
fn now() -> Option<bool> {
    whose(&serde_json::from_str(&desk::ask("j/binds")?).ok()?)
}
/// Super+M goes on working without the dock. After Hyprland has read its files again it has to be taken again.
pub fn take_key() {
    // Also if it is ours already: that may be an earlier Hyprisle.
    if visibility().as_deref() == Some("off") && now().is_some() {
        alttab::run("Super+M", &ours(std::process::id()));
    }
}
fn give_key_back() {
    if now() == Some(true) {
        alttab::run("Super+M", OMARCHY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_dock_comes_back_as_it_was() {
        assert_eq!(back("hidden\n", "off"), Some("hidden"));
        assert_eq!(back("hidden", "always"), None, "somebody has switched it on");
        assert_eq!((back("off", "off"), back("", "off"), back("; rm", "off")), (None, None, None));
    }
    #[test]
    fn a_shortcut_of_somebody_stays() {
        let b = |m: i64, key: &str, says: &str| json!({"modmask": m, "key": key, "submap": "", "description": says});
        assert_eq!(whose(&json!([b(65, "M", "Music"), b(64, "M", THEIRS)])), Some(false));
        assert_eq!(whose(&json!([b(64, "m", OURS)])), Some(true));
        assert_eq!(whose(&json!([b(64, "M", "Mail")])), None);
        assert_eq!(whose(&json!([b(64, "M", THEIRS), b(64, "M", "Mail")])), None);
        assert_eq!(whose(&json!([b(65, "M", "Music")])), None, "somebody has taken it out");
    }
    #[test]
    fn what_hyprland_gets_is_complete() {
        let code = ours(42);
        assert!(code.contains("/proc/42/comm") && code.contains(MINIMIZE) && !code.contains("{{") && code.contains(&format!("description = \"{OURS}\"")));
        assert!(OMARCHY.contains(&format!("description = \"{THEIRS}\"")));
    }
}
