//! The weather from wttr.in, for the place Omarchy has in its settings, or where the computer seems to be.
use super::{run, thread, Msg, Post};
use serde_json::Value;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    pub place: String,
    pub temp: i32,
    pub feels: i32,
    pub code: u32,
    pub says: String,
    pub wind: i32,
    pub humidity: i32,
    /// Minutes after midnight.
    pub sunrise: i64,
    pub sunset: i64,
    /// Date, lowest, highest, what it is like, chance of rain.
    pub days: Vec<(String, i32, i32, u32, i32)>,
    /// Hour, temperature, what it is like; from this moment on.
    pub hours: Vec<(i64, i32, u32)>,
}

/// The answer takes other units.
pub fn watch(mut fahrenheit: bool, post: Post) -> Sender<bool> {
    let (tx, rx) = channel::<bool>();
    thread("weather", move || {
        let mut wait = 10;
        loop {
            let rest = match fetch(fahrenheit) {
                Some(w) => {
                    wait = 10;
                    if post.send(Msg::Weather(w)).is_err() {
                        return;
                    }
                    30 * 60
                }
                // Not online yet, perhaps.
                None => {
                    let now = wait;
                    wait = (wait * 2).min(15 * 60);
                    now
                }
            };
            match rx.recv_timeout(Duration::from_secs(rest)) {
                Ok(f) => fahrenheit = f,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    tx
}
fn fetch(fahrenheit: bool) -> Option<Weather> {
    let place = run::ask(&["omarchy-weather-location"]).unwrap_or_default().trim().to_string();
    let safe: String = place.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let text = run::ask(&["curl", "-fsS", "--max-time", "12", "--max-filesize", "2000000", "--proto", "=https", &format!("https://wttr.in/{safe}?format=j1")])?;
    let now = crate::logic::date::minutes(crate::app::local_now());
    parse(&serde_json::from_str(&text).ok()?, &place, fahrenheit, now)
}
fn parse(v: &Value, place: &str, fahrenheit: bool, now: i64) -> Option<Weather> {
    let v = if v["data"].is_object() { &v["data"] } else { v };
    let n = |v: &Value| v.as_str().and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0);
    let unit = if fahrenheit { "F" } else { "C" };
    let c = v["current_condition"].get(0)?;
    let days = v["weather"].as_array()?;
    let sun = days.first()?["astronomy"].get(0)?;
    let most = |d: &Value, k: &str| d["hourly"].as_array().into_iter().flatten().map(|h| n(&h[k])).max().unwrap_or(0);
    let noon = |d: &Value| d["hourly"].get(4).map_or(0, |h| n(&h["weatherCode"])) as u32;
    let hour = |day: usize, h: &Value| (n(&h["time"]) as i64 / 100 + 24 * day as i64, n(&h[format!("temp{unit}")]), n(&h["weatherCode"]) as u32);
    let hours = days.iter().take(2).enumerate().flat_map(|(i, d)| d["hourly"].as_array().into_iter().flatten().map(move |h| (i, h)));
    let near = v["nearest_area"].get(0).and_then(|a| a["areaName"].get(0)?["value"].as_str()).unwrap_or("");
    Some(Weather {
        place: if place.is_empty() { near.into() } else { place.into() },
        temp: n(&c[format!("temp_{unit}")]),
        feels: n(&c[format!("FeelsLike{unit}")]),
        code: n(&c["weatherCode"]) as u32,
        says: c["weatherDesc"].get(0).and_then(|d| d["value"].as_str()).unwrap_or("").trim().into(),
        wind: n(&c["windspeedKmph"]),
        humidity: n(&c["humidity"]),
        sunrise: half_day(sun["sunrise"].as_str().unwrap_or("")).unwrap_or(6 * 60),
        sunset: half_day(sun["sunset"].as_str().unwrap_or("")).unwrap_or(18 * 60),
        days: days.iter().map(|d| (d["date"].as_str().unwrap_or("").into(), n(&d[format!("mintemp{unit}")]), n(&d[format!("maxtemp{unit}")]), noon(d), most(d, "chanceofrain"))).collect(),
        hours: hours.map(|(i, h)| hour(i, h)).filter(|h| h.0 * 60 > now).take(5).collect(),
    })
}
/// `06:41 AM`
fn half_day(t: &str) -> Option<i64> {
    let (time, half) = t.trim().split_once(' ')?;
    let (h, m) = time.split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    Some((h % 12 + if half.eq_ignore_ascii_case("pm") { 12 } else { 0 }) * 60 + m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_report_is_read() {
        let day = |d: &str| {
            json!({"date": d, "mintempC": "9", "maxtempC": "21", "astronomy": [{"sunrise": "06:41 AM", "sunset": "05:20 PM"}],
            "hourly": (0..8).map(|i| json!({"time": (i * 300).to_string(), "tempC": (10 + i).to_string(), "weatherCode": "116", "chanceofrain": (i * 5).to_string()})).collect::<Vec<_>>()})
        };
        let v = json!({"current_condition": [{"temp_C": "17", "FeelsLikeC": "16", "weatherCode": "113", "weatherDesc": [{"value": "Sunny "}], "windspeedKmph": "11", "humidity": "40"}],
            "weather": [day("2026-12-30"), day("2026-12-31")]});
        let w = parse(&v, "Somewhere", false, 19 * 60).unwrap();
        assert_eq!((w.temp, w.says.as_str(), w.sunrise, w.sunset), (17, "Sunny", 401, 1040));
        assert_eq!(w.hours.iter().map(|h| h.0).collect::<Vec<_>>(), [21, 24, 27, 30, 33]);
        assert_eq!(w.days[1], ("2026-12-31".into(), 9, 21, 116, 35));
        assert!(parse(&json!({}), "", false, 0).is_none());
    }
}
