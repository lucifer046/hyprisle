//! The coding agents: what Omarchy writes down about them, one file for each, and its commands to bring that up to date.
use super::run::{self, words};
use super::{apps, thread, Msg, Post};
use crate::logic::date::Date;
use serde_json::Value;
use skia_safe::Image;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, SystemTime};

/// Older than this, all of it is counted again and not only the limits. Omarchy does so as often.
const OLD: Duration = Duration::from_secs(15 * 60);
const LOGOS: &str = "/usr/share/omarchy/shell/plugins/agents/assets";

#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub name: String,
    /// From 0 to 1.
    pub used: f32,
    /// In seconds since 1970. After that nothing of it is used any more.
    pub resets: Option<i64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Money {
    pub amount: f64,
    /// What was paid in, or what may be spent in a month; 0: unknown.
    pub of: f64,
    pub currency: String,
    /// Only counted on this computer.
    pub about: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub plan: String,
    /// One of several accounts: its id, and whether it is the one in use.
    pub account: Option<(String, bool)>,
    pub limits: Vec<Limit>,
    pub balance: Option<Money>,
    pub spend: Option<Money>,
    /// Why the numbers are not the latest.
    pub note: String,
    pub signed_out: bool,
    pub logo: Option<Image>,
}
#[derive(Clone, Debug, Default)]
pub struct Agents {
    pub list: Vec<Agent>,
    /// The tokens of each of the last days, the latest one at the end.
    pub days: Vec<(Date, u64)>,
    pub today: u64,
    pub prompts: u64,
    /// The model that was used most.
    pub model: String,
    /// The one that starts when no other is asked for; empty: none was chosen.
    pub chosen: String,
    /// They are being brought up to date.
    pub busy: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The panel was opened; whether the theme is dark.
    Look(bool),
    /// Count everything again.
    Fresh(bool),
    /// Start this one from now on; with another account of an agent, use that one too.
    Choose(String, Option<(String, String)>, bool),
}

impl Agent {
    /// The program that belongs to it, as Omarchy calls it.
    pub fn program(&self) -> Option<&'static str> {
        Some(match self.id.as_str() {
            "agy" => "agy",
            "claude" => "claude",
            "codex" => "codex",
            "copilot" => "copilot",
            "cursor" => "cursor-agent",
            "devin" => "devin",
            "grok" => "grok",
            "hermes" => "hermes",
            "kimi" => "kimi",
            "muse" => "muse",
            "opencode" => "opencode",
            "qwen" => "qwen",
            _ => return None,
        })
    }
    /// These have a key and no program; OpenCode works with them.
    fn by_key(&self) -> bool {
        ["fireworks", "openrouter", "deepseek", "minimax", "synthetic", "zai"].contains(&self.id.as_str())
    }
    pub fn choice(&self) -> Option<&'static str> {
        if self.by_key() {
            Some("opencode")
        } else {
            self.program()
        }
    }
    pub fn chosen(&self, by: &str) -> bool {
        self.choice() == Some(by) && self.account.as_ref().is_none_or(|a| a.1)
    }
    /// What starts it, in a terminal.
    pub fn start(&self) -> Option<Vec<String>> {
        if self.by_key() {
            return Some(words(&["omarchy-agent", "--provider", &self.id]));
        }
        let start = ["omarchy-agent", "--agent", self.program()?];
        Some(match &self.account {
            // Another account has to be the one in use first.
            Some((id, false)) => words(&[&["sh", "-c", "omarchy-agent-account-use \"$1\" \"$2\" >/dev/null && shift 2 && exec \"$@\"", "agent", &self.id, id], &start[..]].concat()),
            _ => words(&start),
        })
    }
}

/// `2027-01-02T22:00:00+00:00` or with a `Z`, in seconds since 1970.
fn moment(s: &str) -> Option<i64> {
    let day = Date::parse(s.get(..10)?)?;
    let two = |from: usize| s.get(from..from + 2)?.parse::<i64>().ok();
    let rest = s.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let ahead = match rest.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let n = |r: std::ops::Range<usize>| rest.get(r)?.parse::<i64>().ok();
            let m = n(1..3)? * 60 + n(4..6).or(n(3..5)).unwrap_or(0);
            if sign == '-' {
                -m
            } else {
                m
            }
        }
        _ => 0,
    };
    Some(day.at(two(11)? * 60 + two(14)? - ahead) + two(17)?)
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
fn count(v: &Value) -> u64 {
    v.as_f64().unwrap_or(0.0).max(0.0) as u64
}
fn limits(v: &Value) -> Vec<Limit> {
    let one = |l: &Value| {
        let used = l["percent"].as_f64().filter(|p| *p >= 0.0)? as f32;
        let (title, label) = (text(&l["title"]), text(&l["label"]));
        // `Weekly (7-day)`
        let name = if title.is_empty() { label.split(" (").next().unwrap_or("").to_string() } else { title };
        Some(Limit { name, used, resets: moment(&text(&l["resetsAt"])) })
    };
    v.as_array().into_iter().flatten().filter_map(one).collect()
}
fn money(v: &Value, amount: &str, of: &str) -> Option<Money> {
    let n = v[amount].as_f64().filter(|a| *a >= 0.0)?;
    let currency = Some(text(&v["currency"])).filter(|c| !c.is_empty()).unwrap_or("USD".into());
    Some(Money { amount: n, of: v[of].as_f64().unwrap_or(0.0).max(0.0), currency, about: v["estimated"] == true })
}
/// What there is to say about one, for each of its accounts.
fn lines(v: &Value) -> Vec<Agent> {
    let base = Agent { id: text(&v["id"]), name: text(&v["name"]), balance: money(&v["balance"], "remaining", "funded"), spend: money(&v["spend"], "amount", "cap"), ..Default::default() };
    let with = |from: &Value, plan: &str, account| {
        let note = text(&from["usageStatusText"]);
        let signed_out = ["Sign-in expired", "Waiting for auth"].contains(&note.as_str());
        Agent { plan: text(&from[plan]), limits: limits(&from["limits"]), signed_out, note, account, ..base.clone() }
    };
    match v["accounts"].as_array() {
        Some(all) if all.len() > 1 => all
            .iter()
            .map(|a| {
                let id = a["id"].as_str().map_or_else(|| a["id"].to_string(), String::from);
                let mut line = with(a, "plan", Some((id, a["active"] == true)));
                let label = Some(text(&a["label"])).filter(|l| !l.is_empty()).unwrap_or(text(&a["email"]));
                line.name = format!("{} {label}", line.name).trim().to_string();
                line
            })
            .collect(),
        _ => vec![with(v, "tierLabel", None)],
    }
}
/// `claude-opus-4-8-20260101` is called Opus 4.8.
fn model_name(id: &str) -> String {
    let mut out: Vec<String> = vec![];
    let mut number = false;
    for p in id.strip_prefix("claude-").unwrap_or(id).split('-').filter(|p| !p.is_empty()) {
        let digit = p.starts_with(|c: char| c.is_ascii_digit());
        if digit && p.len() == 8 && p.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        match out.last_mut() {
            Some(last) if digit && number => *last = format!("{last}.{p}"),
            _ => out.push(match p {
                "gpt" => "GPT".into(),
                "deepseek" => "DeepSeek".into(),
                _ => crate::logic::i18n::capital(p),
            }),
        }
        number = digit;
    }
    out.join(" ")
}
/// All of it together. `order`: where somebody has put them.
fn sum_up(all: &[Value], order: &[String]) -> Agents {
    let mut out = Agents::default();
    let (mut days, mut models) = (BTreeMap::<i64, u64>::new(), BTreeMap::<String, u64>::new());
    for v in all.iter().filter(|v| v["id"].is_string()) {
        for d in v["recentDays"].as_array().into_iter().flatten() {
            if let Some(day) = d["date"].as_str().and_then(Date::parse) {
                // It is called a count of messages, and is one of tokens.
                *days.entry(day.days()).or_default() += count(&d["messageCount"]);
            }
        }
        out.today += count(&v["todayTotalTokens"]);
        if v["hasPromptStats"] != false {
            out.prompts += count(&v["todayPrompts"]);
        }
        for (id, m) in v["modelUsage"].as_object().into_iter().flatten() {
            let n = ["inputTokens", "outputTokens", "cacheReadInputTokens", "cacheCreationInputTokens"].iter().map(|k| count(&m[*k])).sum::<u64>();
            *models.entry(model_name(id)).or_default() += n;
        }
        // Only those with something to show: others were merely used once.
        out.list.extend(lines(v).into_iter().filter(|a| !a.limits.is_empty() || !a.plan.is_empty() || a.account.is_some() || a.balance.is_some() || a.spend.is_some()));
    }
    let place = |a: &Agent| order.iter().position(|o| o.split('/').next() == Some(a.id.as_str())).unwrap_or(order.len());
    out.list.sort_by_key(place);
    let from = days.len().saturating_sub(7);
    out.days = days.into_iter().skip(from).map(|(d, n)| (Date::from_days(d), n)).collect();
    out.model = models.into_iter().max_by_key(|m| m.1).filter(|m| m.1 > 0).map(|m| m.0).unwrap_or_default();
    out
}

fn home(rest: &str) -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest)
}
fn state() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").filter(|s| !s.is_empty()).map_or_else(|| home(".local/state"), PathBuf::from).join("omarchy/agents")
}
fn json(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}
/// The files, and when the oldest of them was written.
fn files() -> (Vec<Value>, Option<SystemTime>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(state().join("usage")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    all.sort();
    let oldest = all.iter().filter_map(|p| p.metadata().ok()?.modified().ok()).min();
    (all.iter().filter_map(|p| json(p)).collect(), oldest)
}
fn logo(id: &str, dark: bool, had: &mut HashMap<PathBuf, Option<Image>>) -> Option<Image> {
    // It becomes part of a path.
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let name = |end: &str| Path::new(LOGOS).join(format!("{id}{end}.svg"));
    let p = Some(name("-light")).filter(|p| !dark && p.exists()).unwrap_or(name(""));
    had.entry(p.clone()).or_insert_with(|| apps::load(&p)).clone()
}

pub fn watch(post: Post) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    thread("agents", move || {
        let mut logos = HashMap::new();
        while let Ok(mut ask) = rx.recv() {
            // Only the last one matters, unless it would drop a choice.
            while !matches!(ask, Ask::Choose(..)) {
                let Ok(next) = rx.try_recv() else { break };
                ask = next;
            }
            let off = super::omarchy::agents_off();
            let mut tell = |dark: bool, busy: bool| {
                let (mut all, oldest) = files();
                all.retain(|v| !off.iter().any(|o| v["id"] == **o));
                let order: Vec<String> = json(&state().join("order.json")).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
                let mut a = sum_up(&all, &order);
                a.list.iter_mut().for_each(|l| l.logo = logo(&l.id, dark, &mut logos));
                a.chosen = std::fs::read_to_string(home(".config/omarchy/defaults/agent")).unwrap_or_default().trim().to_string();
                a.busy = busy;
                (post.send(Msg::Agents(a)).is_ok(), oldest)
            };
            let (dark, how) = match &ask {
                Ask::Choose(id, account, dark) => {
                    if let Some((agent, account)) = account {
                        run::ask(&["omarchy-agent-account-use", agent, account]);
                        run::ask(&["omarchy-agent-usage-update", "--limits-only", agent]);
                    }
                    run::ask(&["omarchy-default-agent", "--select", id]);
                    tell(*dark, false);
                    continue;
                }
                Ask::Look(dark) => (*dark, "--limits-only"),
                Ask::Fresh(dark) => (*dark, "--force"),
            };
            let (heard, oldest) = tell(dark, true);
            if !heard {
                return;
            }
            let old = oldest.and_then(|t| t.elapsed().ok()).is_none_or(|t| t > OLD);
            let mut cmd = vec!["omarchy-agent-usage-update"];
            if how == "--force" || !old {
                cmd.push(how);
            }
            off.iter().for_each(|o| cmd.extend(["--except", o]));
            run::ask(&cmd);
            tell(dark, false);
        }
    });
    tx
}

/// Made up, for pictures and tests.
pub fn sample(now: i64) -> Agents {
    let l = |name: &str, used, mins: i64| Limit { name: name.into(), used, resets: Some(now + mins * 60) };
    let a = |id: &str, name: &str, plan: &str, limits| Agent { id: id.into(), name: name.into(), plan: plan.into(), limits, logo: logo(id, true, &mut HashMap::new()), ..Default::default() };
    let money = |amount, of| Some(Money { amount, of, currency: "USD".into(), about: false });
    let today = Date::of(now).days();
    Agents {
        list: vec![
            a("claude", "Claude", "Max", vec![l("Session", 0.42, 133), l("Weekly", 0.68, 3300)]),
            a("codex", "Codex", "Plus", vec![l("Session", 0.93, 47), l("Weekly", 0.31, 7100)]),
            Agent { balance: money(7.4, 20.0), ..a("openrouter", "OpenRouter", "", vec![]) },
            Agent { signed_out: true, note: "Sign-in expired".into(), ..a("grok", "Grok", "SuperGrok", vec![]) },
        ],
        days: [21, 64, 38, 0, 87, 112, 46].iter().zip(today - 6..).map(|(n, d)| (Date::from_days(d), n * 1_000_000)).collect(),
        today: 46_300_000,
        prompts: 38,
        model: "Opus 5.6".into(),
        chosen: "claude".into(),
        busy: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn moments() {
        let at = |s| moment(s).unwrap();
        assert_eq!(at("1970-01-02T00:00:01+00:00"), 86401);
        assert_eq!(at("2027-01-02T22:00:00Z"), at("2027-01-03T03:30:00.123456+05:30"));
        assert_eq!(at("2027-01-02T22:00:00Z"), at("2027-01-02T17:00:00-0500"));
        assert!(["", "soon", "2027-01-02", "2027-01-02Tab:cd:ef", "2027-01-02T22:00é"].iter().all(|s| moment(s).is_none()));
    }
    #[test]
    fn names_of_models() {
        for (id, name) in [("claude-opus-4-8", "Opus 4.8"), ("claude-haiku-5-5-20260101", "Haiku 5.5"), ("gpt-5.6-sol", "GPT 5.6 Sol"), ("", "")] {
            assert_eq!(model_name(id), name);
        }
    }
    #[test]
    fn what_omarchy_writes_down() {
        let day = |d: &str, n: u64| json!({"date": d, "messageCount": n});
        let one = json!({"id": "claude", "name": "Claude", "tierLabel": "Pro", "todayTotalTokens": 5, "todayPrompts": 2, "usageStatusText": "",
            "limits": [{"label": "Weekly (7-day)", "percent": 0.5, "resetsAt": ""}, {"label": "Broken"}],
            "recentDays": [day("2026-12-30", 1), day("2026-12-31", 5)], "modelUsage": {"claude-opus-5-6": {"inputTokens": 3}}});
        let two = json!({"id": "codex", "name": "Codex", "recentDays": [day("2026-12-31", 7)], "limits": [], "tierLabel": "", "todayPrompts": 9, "hasPromptStats": false});
        let three = json!({"id": "grok", "name": "Grok", "accounts": [
            {"id": "a", "label": "Work", "plan": "Super", "active": true, "limits": []},
            {"id": 7, "email": "x@example.org", "active": false, "usageStatusText": "Sign-in expired"}]});
        let all = sum_up(&[one, two, three, json!("odd"), json!(null)], &["grok/x".into()]);
        assert_eq!(all.list.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Grok Work", "Grok x@example.org", "Claude"], "one that was only used says nothing");
        assert_eq!(all.list[2].limits, [Limit { name: "Weekly".into(), used: 0.5, resets: None }]);
        assert!(all.list[1].signed_out && !all.list[0].signed_out);
        assert_eq!((all.days.iter().map(|d| d.1).collect::<Vec<_>>(), all.prompts, all.model.as_str()), (vec![1, 12], 2, "Opus 5.6"));
        assert!(all.list[0].chosen("grok") && !all.list[1].chosen("grok"));
        assert_eq!(all.list[0].start().unwrap(), ["omarchy-agent", "--agent", "grok"]);
        assert_eq!(all.list[1].start().unwrap()[4..], ["grok", "7", "omarchy-agent", "--agent", "grok"]);
    }
    #[test]
    fn keys_belong_to_opencode() {
        let a = Agent { id: "zai".into(), ..Default::default() };
        assert_eq!((a.choice(), a.start().unwrap()), (Some("opencode"), words(&["omarchy-agent", "--provider", "zai"])));
        assert_eq!(Agent { id: "local".into(), ..Default::default() }.start(), None);
    }
}
