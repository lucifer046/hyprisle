//! Alt+Tab in Hyprland. Its shortcuts are exchanged while Hyprisle runs, in Hyprland itself: no file is changed, and with the
//! next `hyprctl reload` everything is as its files say.
use super::desk::ask;
use super::{Msg, Post};
use serde_json::Value;

/// Whose Alt+Tab it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Who {
    #[default]
    Omarchy,
    Hyprisle,
    /// Somebody has a shortcut of their own there, which stays.
    Own,
}
const NEXT: &str = "Switch windows";
const BACK: &str = "Switch windows back";

const SHIFT: i64 = 1;
const ALT: i64 = 8;
/// What Omarchy has there, so that it can be put back: with Alt, and with Shift too.
const OMARCHY: [(i64, &str); 2] = [
    (
        ALT,
        r#"
hl.unbind("ALT + TAB")
hl.bind("ALT + TAB", hl.dsp.window.cycle_next(), { description = "Focus on next window" })
hl.bind("ALT + TAB", hl.dsp.window.bring_to_top(), { description = "Reveal active window on top" })
"#,
    ),
    (
        ALT | SHIFT,
        r#"
hl.unbind("ALT + SHIFT + TAB")
hl.bind("ALT + SHIFT + TAB", hl.dsp.window.alter_zorder({ mode = "bottom" }), { description = "Reveal active window on top" })
hl.bind("ALT + SHIFT + TAB", hl.dsp.window.cycle_next({ next = false }), { description = "Focus on previous window" })
"#,
    ),
];
/// Ours. Should Hyprisle be gone without a word, they do what those of Omarchy do.
fn ours(pid: u32) -> String {
    format!(
        r#"
local function there()
  local f = io.open("/proc/{pid}/comm")
  local name = f and f:read("l")
  if f then f:close() end
  return name == "hyprisle"
end
local function key(id, first, second)
  return function()
    if there() then return hl.dispatch(hl.dsp.global("hyprisle:" .. id)) end
    hl.dispatch(first)
    hl.dispatch(second)
  end
end
hl.unbind("ALT + TAB")
hl.unbind("ALT + SHIFT + TAB")
hl.bind("ALT + TAB", key("next", hl.dsp.window.cycle_next(), hl.dsp.window.bring_to_top()), {{ description = "{NEXT}", repeating = true }})
hl.bind("ALT + SHIFT + TAB", key("previous", hl.dsp.window.alter_zorder({{ mode = "bottom" }}), hl.dsp.window.cycle_next({{ next = false }})), {{ description = "{BACK}", repeating = true }})
"#
    )
}

/// Whose they are, from the list of all shortcuts: those with these keys beside Tab.
fn whose(all: &Value, with: &[i64]) -> Who {
    let tab = |b: &&Value| b["key"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("tab")) && b["submap"].as_str().unwrap_or("").is_empty();
    let on = |b: &&Value| with.contains(&b["modmask"].as_i64().unwrap_or(0));
    let mut found: Vec<Who> = all.as_array().into_iter().flatten().filter(tab).filter(on).map(one).collect();
    found.dedup();
    match found[..] {
        [who] => who,
        // None at all: somebody has taken them out.
        _ => Who::Own,
    }
}
fn one(b: &Value) -> Who {
    let does = b["dispatcher"].as_str().unwrap_or("");
    if [NEXT, BACK].contains(&b["description"].as_str().unwrap_or("")) {
        Who::Hyprisle
    } else if ["cycle_next", "bring_to_top", "alter_zorder"].iter().any(|d| does.contains(d)) {
        Who::Omarchy
    } else {
        Who::Own
    }
}
fn now(with: &[i64]) -> Option<Who> {
    Some(whose(&serde_json::from_str(&ask("j/binds")?).ok()?, with))
}
/// Have Hyprland run this. `what` is for the log.
pub fn run(what: &str, code: &str) -> bool {
    match ask(&format!("eval {code}")) {
        Some(r) if r.trim() == "ok" => true,
        r => {
            eprintln!("hyprisle: {what}: {}", r.unwrap_or_else(|| "Hyprland does not answer".into()).trim());
            false
        }
    }
}

/// Alt+Tab comes to us from now on, unless somebody has given it another meaning.
pub fn take(post: &Post) {
    let who = match now(&[ALT, ALT | SHIFT]) {
        // Also if they are ours already: that may be an earlier Hyprisle.
        Some(Who::Omarchy | Who::Hyprisle) if run("Alt+Tab", &ours(std::process::id())) => Who::Hyprisle,
        Some(Who::Own) => Who::Own,
        _ => Who::Omarchy,
    };
    let _ = post.send(Msg::AltTab(who));
}
pub fn give_back() {
    // Each on its own: somebody may have taken one of them for something else in the meantime.
    for (with, code) in OMARCHY {
        if now(&[with]) == Some(Who::Hyprisle) {
            run("Alt+Tab", code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_shortcut_of_somebody_stays() {
        const BOTH: &[i64] = &[ALT, ALT | SHIFT];
        let b = |m: i64, key: &str, does: &str, says: &str| json!({"modmask": m, "key": key, "submap": "", "dispatcher": does, "description": says});
        let (next, prev) = (b(8, "TAB", "HL.Dispatcher(cycle_next)", "Focus on next window"), b(9, "TAB", "HL.Dispatcher(alter_zorder)", "Reveal"));
        let other = b(64, "TAB", "HL.Dispatcher(focus)", "Next workspace");
        assert_eq!(whose(&json!([other, next, prev]), BOTH), Who::Omarchy);
        assert_eq!(whose(&json!([other, b(8, "Tab", "function: 0x1", NEXT), b(9, "TAB", "function: 0x2", BACK)]), BOTH), Who::Hyprisle);
        assert_eq!(whose(&json!([next, b(9, "TAB", "HL.Dispatcher(exec_cmd)", "Mine")]), BOTH), Who::Own);
        assert_eq!(whose(&json!([b(8, "TAB", "x", "Mine"), b(9, "TAB", "function: 0x2", BACK)]), &[9]), Who::Hyprisle, "the other one is still ours");
        assert_eq!(whose(&json!([other]), BOTH), Who::Own);
    }
    #[test]
    fn what_hyprland_gets_is_complete() {
        let code = ours(42);
        assert!(code.contains("/proc/42/comm") && !code.contains("{{") && code.contains("hyprisle:"));
        assert_eq!((OMARCHY.iter().map(|o| o.1.matches("hl.bind(").count()).sum::<usize>(), code.matches("hl.bind(").count()), (4, 2));
    }
}
