use chrono::{Datelike, Days, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub type Play = (u64, String, String);
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Detail {
    pub seconds: u32,
    pub skipped: bool,
    pub genre: String,
    pub lang: String,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub plays: Vec<Play>,
    pub details: BTreeMap<usize, Detail>,
}
#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Share {
    pub period: i32,
    pub through: String,
    pub plays: u32,
    pub days: usize,
    pub artists: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_artists: Vec<String>,
}
#[derive(Default)]
pub struct Report {
    pub summary: Share,
    pub seconds: u64,
    pub unique: usize,
    pub longest: u64,
    pub first: String,
    pub peak: String,
    pub record: String,
    pub streak: usize,
    pub delta: String,
    pub heat: Vec<i32>,
    pub dates: Vec<String>,
    pub lists: Vec<Vec<(String, u32)>>,
    pub trend: String,
    pub span: String,
    pub measured: bool,
}
type Counts = HashMap<String, u32>;
fn count(m: &mut Counts, s: &str) {
    let s = s.trim();
    if !s.is_empty() {
        *m.entry(s.to_owned()).or_default() += 1;
    }
}
fn top(m: Counts) -> Vec<(String, u32)> {
    let mut v = m.into_iter().collect::<Vec<_>>();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(10);
    v
}
fn song(a: &str, t: &str) -> String {
    if a.is_empty() {
        t.into()
    } else {
        format!("{t}  ·  {a}")
    }
}
pub fn duration(s: u64) -> String {
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
pub fn report(h: &History, period: i32, today: NaiveDate) -> Report {
    let mut r = Report::default();
    let start = match period {
        0 => today,
        1 => today - Days::new(6),
        2 => today - Days::new(29),
        3 => today - Days::new(364),
        _ => h
            .plays
            .first()
            .and_then(|e| Local.timestamp_opt(e.0 as i64, 0).single())
            .map(|x| x.date_naive().min(today))
            .unwrap_or(today),
    };
    let length = (today - start).num_days() + 1;
    let prev = start
        .checked_sub_days(Days::new(length as u64))
        .unwrap_or(start);
    let mut tracks = Counts::new();
    let mut artists = Counts::new();
    let mut genres = Counts::new();
    let mut langs = Counts::new();
    let mut skips = Counts::new();
    let mut old = Counts::new();
    let mut hours = [0u32; 24];
    let mut prior = 0;
    let mut days = BTreeMap::<NaiveDate, u32>::new();
    let mut session = 0;
    let mut last = 0u64;
    let mut early = Counts::new();
    let mut late = Counts::new();
    let mut recent = std::collections::HashSet::new();
    for (i, (ts, a, t)) in h.plays.iter().enumerate() {
        let Some(dt) = Local.timestamp_opt(*ts as i64, 0).single() else {
            continue;
        };
        let d = dt.date_naive();
        if d > today {
            continue;
        }
        let label = song(a, t);
        if d < today - Days::new(30) {
            count(&mut old, &label)
        } else {
            recent.insert(label.clone());
        }
        if d < start {
            if d >= prev {
                prior += 1
            }
            continue;
        }
        if r.summary.plays == 0 {
            r.first = label.clone();
        }
        r.summary.plays += 1;
        *days.entry(d).or_default() += 1;
        hours[dt.hour() as usize] += 1;
        count(&mut tracks, &label);
        count(&mut artists, a);
        if (d - start).num_days() * 2 < length {
            count(&mut early, a)
        } else {
            count(&mut late, a)
        }
        if let Some(m) = h.details.get(&i) {
            r.measured = true;
            if m.skipped {
                count(&mut skips, &label)
            }
            for tag in m.genre.split(',') {
                count(&mut genres, tag)
            }
            count(&mut langs, &m.lang);
            let s = m.seconds as u64;
            r.seconds += s;
            if ts.saturating_sub(last) > 1800 {
                session = 0
            }
            session += s;
            r.longest = r.longest.max(session);
            last = ts.saturating_add(s);
        }
    }
    old.retain(|k, n| *n >= 3 && !recent.contains(k));
    r.unique = tracks.len();
    r.summary.period = period;
    r.summary.through = today.to_string();
    r.summary.days = days.len();
    r.summary.artists = artists.len();
    r.span = format!(
        "{}  —  {}",
        start.format("%d.%m.%y"),
        today.format("%d.%m.%y")
    );
    r.delta = if period == 4 || prior == 0 {
        String::new()
    } else {
        format!(
            "{:+.0}%",
            100. * (r.summary.plays as f64 / prior as f64 - 1.)
        )
    };
    if let Some((day, n)) = days.iter().max_by_key(|(_, n)| **n) {
        r.record = format!("{}  ·  {}", day.format("%d.%m.%y"), n)
    }
    if let Some((hour, _)) = hours
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .max_by_key(|(_, n)| **n)
    {
        r.peak = format!("{hour:02}:00 – {:02}:00", (hour + 1) % 24)
    }
    let mut run = 0;
    let mut prev_day = None;
    for d in days.keys() {
        run = if prev_day == d.pred_opt() { run + 1 } else { 1 };
        r.streak = r.streak.max(run);
        prev_day = Some(*d);
    }
    if let (Some(x), Some(y)) = (top(early).first(), top(late).first()) {
        r.trend = format!("{}  →  {}", x.0, y.0)
    }
    let offset = 6 - today.weekday().num_days_from_monday() as i64;
    for i in 0..364i64 {
        let n = 363 - i - offset;
        if n < 0 || n >= length {
            r.heat.push(-1);
            r.dates.push(String::new());
            continue;
        }
        let d = today - Days::new(n as u64);
        let hits = days.get(&d).copied().unwrap_or(0);
        r.heat.push(hits as i32);
        r.dates.push(format!("{}  ·  {hits}", d.format("%d.%m.%Y")));
    }
    let top_artists_list = top(artists);
    r.summary.top_artists = top_artists_list
        .iter()
        .filter(|(s,_)| !crate::profile_card::has_local_path_hint(s) && !s.contains("://")
            && !s.chars().any(char::is_control) && s.chars().count()<=96)
        .take(8)
        .map(|(name, _)| name.clone())
        .collect();
    r.lists = vec![
        top(tracks),
        top_artists_list,
        top(genres),
        top(langs),
        top(skips),
        top(old),
    ];
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (History, NaiveDate) {
        let today = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        let mut h = History::default();
        for (i, d) in [50, 49, 48, 7, 1, 0, 0].iter().enumerate() {
            let at = (today - Days::new(*d))
                .and_hms_opt(12, i as u32, 0)
                .unwrap()
                .and_local_timezone(Local)
                .unwrap()
                .timestamp() as u64;
            h.plays
                .push((at, "Artist".into(), if i < 3 { "A" } else { "B" }.into()));
            h.details.insert(
                i,
                Detail {
                    seconds: 40,
                    skipped: i == 6,
                    genre: "Jazz".into(),
                    lang: "uk".into(),
                },
            );
        }
        (h, today)
    }
    #[test]
    fn windows() {
        let (h, t) = fixture();
        let r = report(&h, 1, t);
        assert_eq!(r.summary.plays, 3);
        assert_eq!(r.seconds, 120);
        assert_eq!(r.longest, 80);
        assert_eq!(r.streak, 2);
        assert_eq!(r.lists[4][0].1, 1);
        assert_eq!(r.lists[5][0].1, 3);
        assert_eq!(r.heat.iter().filter(|x| **x >= 0).count(), 7);
        assert_eq!(report(&h, 0, t).summary.plays, 2);
        assert_eq!(report(&h, 4, t).summary.plays, 7);
    }
    #[test]
    fn legacy() {
        let (mut h, t) = fixture();
        h.details.clear();
        let r = report(&h, 4, t);
        assert!(!r.measured);
        assert_eq!(r.summary.artists, 1);
    }
    #[test]
    fn empty() {
        let r = report(&History::default(), 0, Local::now().date_naive());
        assert_eq!(r.summary.plays, 0);
        assert!(r.peak.is_empty());
    }
}
