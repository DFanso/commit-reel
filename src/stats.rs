use anyhow::{Context, Result};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Day {
    pub date: NaiveDate,
    pub count: u32,
    pub level: u8,
}

#[derive(Debug, Clone)]
pub struct Repo {
    pub stars: u32,
    /// `(name, bytes, linguist colour)`; the colour is GitHub's `Language.color`, may be null.
    pub languages: Vec<(String, u64, Option<String>)>,
}

#[derive(Debug, Clone)]
pub struct RawData {
    pub login: String,
    pub name: Option<String>,
    pub avatar: Vec<u8>,
    pub year: i32,
    pub today: NaiveDate,
    pub days: Vec<Day>,
    pub repos: Vec<Repo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Streak {
    pub days: u32,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeakMonth {
    pub index: usize,
    pub total: u32,
    pub days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lang {
    pub name: String,
    pub pct: f32,
    /// GitHub's linguist colour (e.g. `#3178c6`), unvalidated; absent in older JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Neutral grey for languages without a (valid) linguist colour.
pub const LANG_FALLBACK: &str = "#8b8b8b";

impl Lang {
    /// The language's colour as a safe SVG fill: `#` plus 3 or 6 hex digits, else `LANG_FALLBACK`.
    pub fn fill(&self) -> &str {
        match self.color.as_deref() {
            Some(c) if valid_hex(c) => c,
            _ => LANG_FALLBACK,
        }
    }
}

fn valid_hex(c: &str) -> bool {
    c.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 6) && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub login: String,
    pub display_name: String,
    pub year: i32,
    #[serde(with = "b64")]
    pub avatar: Vec<u8>,
    pub commits: u32,
    pub avg_per_day: f32,
    pub streak: Streak,
    pub months: [u32; 12],
    pub peak_month: Option<PeakMonth>,
    /// Monday first.
    pub weekdays: [u32; 7],
    pub best_weekday: Option<(usize, u32)>,
    pub stars: u32,
    pub languages: Vec<Lang>,
    /// Weeks starting Sunday; 255 marks cells outside the year range.
    pub grid: Vec<[u8; 7]>,
    pub power: String,
}

mod b64 {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(s).map_err(serde::de::Error::custom)
    }
}

pub fn power_tier(contribs: u32) -> &'static str {
    match contribs {
        0..=99 => "Warming Up",
        100..=499 => "Shipping",
        500..=1999 => "Grinder",
        2000..=4999 => "Machine",
        _ => "Supernova",
    }
}

fn days_in_month(year: i32, month0: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month0 + 1, 1).unwrap();
    let next = if month0 == 11 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month0 + 2, 1)
    }
    .unwrap();
    (next - first).num_days() as u32
}

fn longest_streak(days: &[Day]) -> Streak {
    let mut best = Streak { days: 0, start: None, end: None };
    let mut cur_len = 0u32;
    let mut cur_start: Option<NaiveDate> = None;
    for d in days {
        if d.count > 0 {
            if cur_len == 0 {
                cur_start = Some(d.date);
            }
            cur_len += 1;
            if cur_len > best.days {
                best = Streak { days: cur_len, start: cur_start, end: Some(d.date) };
            }
        } else {
            cur_len = 0;
        }
    }
    best
}

fn top_languages(repos: &[Repo]) -> Vec<Lang> {
    let mut bytes: HashMap<&str, u64> = HashMap::new();
    let mut colors: HashMap<&str, &str> = HashMap::new();
    for r in repos {
        for (name, n, color) in &r.languages {
            *bytes.entry(name.as_str()).or_default() += n;
            if let Some(c) = color {
                colors.entry(name.as_str()).or_insert(c.as_str());
            }
        }
    }
    let mut v: Vec<(&str, u64)> = bytes.into_iter().filter(|(_, n)| *n > 0).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    v.truncate(5);
    let total: u64 = v.iter().map(|(_, n)| n).sum();
    v.into_iter()
        .map(|(name, n)| Lang {
            name: name.to_string(),
            pct: (n as f64 / total as f64 * 100.0) as f32,
            color: colors.get(name).map(|c| c.to_string()),
        })
        .collect()
}

/// Last day counted for the report: `today`, but never past Dec 31 of `year`.
pub(crate) fn range_end(year: i32, today: NaiveDate) -> NaiveDate {
    match NaiveDate::from_ymd_opt(year, 12, 31) {
        Some(last) => today.min(last),
        None => today,
    }
}

fn build_grid(raw: &RawData) -> Vec<[u8; 7]> {
    let Some(start) = NaiveDate::from_ymd_opt(raw.year, 1, 1) else {
        return Vec::new();
    };
    let levels: HashMap<NaiveDate, u8> = raw.days.iter().map(|d| (d.date, d.level)).collect();
    let end = range_end(raw.year, raw.today);
    if end < start {
        return Vec::new();
    }
    let lead = start.weekday().num_days_from_sunday() as i64;
    let total = (end - start).num_days() + 1 + lead;
    let weeks = ((total + 6) / 7) as usize;
    let mut grid = vec![[255u8; 7]; weeks];
    for i in 0..(end - start).num_days() + 1 {
        let date = start + chrono::Duration::days(i);
        let slot = (i + lead) as usize;
        grid[slot / 7][slot % 7] = levels.get(&date).copied().unwrap_or(0).min(4);
    }
    grid
}

/// First word of the profile name, minus characters no bundled face has a glyph for
/// (CJK, emoji: they would render as tofu boxes). Falls back to `login` if nothing is left.
fn display_name(name: Option<&str>, login: &str) -> String {
    name.and_then(|n| n.split_whitespace().next())
        .map(|w| w.chars().filter(|c| crate::fonts::has_any_glyph(*c)).collect::<String>())
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| login.to_string())
}

impl Stats {
    pub fn from_raw(raw: &RawData) -> Stats {
        let commits: u32 = raw.days.iter().map(|d| d.count).sum();

        let elapsed = NaiveDate::from_ymd_opt(raw.year, 1, 1)
            .map(|s| (range_end(raw.year, raw.today) - s).num_days() + 1)
            .unwrap_or(1)
            .max(1);
        let avg_per_day = commits as f32 / elapsed as f32;

        let mut months = [0u32; 12];
        let mut weekdays = [0u32; 7];
        for d in &raw.days {
            months[d.date.month0() as usize] += d.count;
            weekdays[d.date.weekday().num_days_from_monday() as usize] += d.count;
        }

        let peak_month = months
            .iter()
            .enumerate()
            .rev()
            .max_by_key(|(_, t)| **t)
            .filter(|(_, t)| **t > 0)
            .map(|(i, t)| PeakMonth { index: i, total: *t, days: days_in_month(raw.year, i as u32) });
        // `rev` + max_by_key returns the last max; prefer the earliest on ties.
        let peak_month = peak_month.map(|p| {
            let first = months.iter().position(|t| *t == p.total).unwrap();
            PeakMonth { index: first, days: days_in_month(raw.year, first as u32), ..p }
        });

        let best_weekday = weekdays
            .iter()
            .enumerate()
            .rev()
            .max_by_key(|(_, c)| **c)
            .filter(|(_, c)| **c > 0)
            .map(|(i, c)| (weekdays.iter().position(|x| x == c).unwrap_or(i), *c));

        let display_name = display_name(raw.name.as_deref(), &raw.login);

        Stats {
            login: raw.login.clone(),
            display_name,
            year: raw.year,
            avatar: raw.avatar.clone(),
            commits,
            avg_per_day,
            streak: longest_streak(&raw.days),
            months,
            peak_month,
            weekdays,
            best_weekday,
            stars: raw.repos.iter().map(|r| r.stars).sum(),
            languages: top_languages(&raw.repos),
            grid: build_grid(raw),
            power: power_tier(commits).to_string(),
        }
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Stats> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn raw(year: i32, today: NaiveDate, days: Vec<Day>, repos: Vec<Repo>) -> RawData {
        RawData { login: "octo".into(), name: None, avatar: vec![1, 2, 3], year, today, days, repos }
    }

    fn day(date: NaiveDate, count: u32) -> Day {
        Day { date, count, level: if count == 0 { 0 } else { 2 } }
    }

    fn repo(langs: &[(&str, u64)]) -> Repo {
        Repo { stars: 1, languages: langs.iter().map(|(n, b)| (n.to_string(), *b, None)).collect() }
    }

    fn name_of(name: &str) -> String {
        let mut r = raw(2026, d(2026, 3, 1), vec![], vec![]);
        r.name = Some(name.into());
        Stats::from_raw(&r).display_name
    }

    #[test]
    fn display_name_drops_unsupported_glyphs() {
        assert_eq!(name_of("\u{738b}\u{5c0f}\u{660e}"), "octo");
        let n = name_of("Tom & \"Jerry\" <dev> \u{1f680}");
        assert!(!n.contains('\u{1f680}') && n == n.trim(), "{n:?}");
        // the first word is taken before filtering, so an emoji-only first word means login
        assert_eq!(name_of("\u{1f680} Tom"), "octo");
        assert_eq!(name_of("Tom\u{1f680}"), "Tom");
        // accented Latin and Vietnamese are in Archivo and kept
        assert_eq!(name_of("\u{141}ukasz Zo\u{eb}"), "\u{141}ukasz");
        assert_eq!(name_of("Nguy\u{1ec5}n"), "Nguy\u{1ec5}n");
        // Inter and JetBrains Mono cover Cyrillic, so resvg falls back and it is kept
        assert_eq!(name_of("\u{41f}\u{451}\u{442}\u{440}"), "\u{41f}\u{451}\u{442}\u{440}");
        assert_eq!(name_of("\u{41f}\u{451}\u{442}\u{440} Ivanov"), "\u{41f}\u{451}\u{442}\u{440}");
        assert_eq!(name_of("\u{738b}\u{5c0f}\u{660e}"), "octo");
        assert_eq!(name_of("\u{738b}\u{5c0f}\u{660e} Wang"), "octo");
        assert_eq!(name_of("Jo\u{738b}hn Smith"), "John");
        assert_eq!(name_of("Tom & \"Jerry\" <dev> \u{1f680}"), "Tom");
    }

    #[test]
    fn longest_streak_with_dates() {
        let counts = [1, 1, 0, 1, 1, 1, 0];
        let days = counts.iter().enumerate().map(|(i, c)| day(d(2026, 1, 1 + i as u32), *c)).collect();
        let s = Stats::from_raw(&raw(2026, d(2026, 1, 7), days, vec![]));
        assert_eq!(s.streak, Streak { days: 3, start: Some(d(2026, 1, 4)), end: Some(d(2026, 1, 6)) });
    }

    #[test]
    fn empty_calendar() {
        let s = Stats::from_raw(&raw(2026, d(2026, 3, 1), vec![], vec![]));
        assert_eq!(s.commits, 0);
        assert_eq!(s.avg_per_day, 0.0);
        assert_eq!(s.streak, Streak { days: 0, start: None, end: None });
        assert!(s.peak_month.is_none());
        assert!(s.best_weekday.is_none());
        assert!(s.languages.is_empty());
        assert_eq!(s.power, "Warming Up");
    }

    #[test]
    fn monthly_and_peak() {
        let days = vec![day(d(2026, 3, 1), 5), day(d(2026, 7, 4), 20), day(d(2026, 7, 5), 30)];
        let s = Stats::from_raw(&raw(2026, d(2026, 12, 31), days, vec![]));
        assert_eq!(s.months[6], 50);
        assert_eq!(s.months[2], 5);
        assert_eq!(s.peak_month, Some(PeakMonth { index: 6, total: 50, days: 31 }));
    }

    #[test]
    fn best_weekday_monday_first() {
        let days = vec![day(d(2026, 1, 7), 50), day(d(2026, 1, 5), 3)];
        let s = Stats::from_raw(&raw(2026, d(2026, 1, 31), days, vec![]));
        assert_eq!(s.best_weekday.unwrap().0, 2);
        assert_eq!(s.best_weekday.unwrap().1, 50);
        assert_eq!(s.weekdays[0], 3);
    }

    #[test]
    fn average_uses_days_elapsed() {
        let days = vec![day(d(2026, 1, 2), 60), day(d(2026, 1, 9), 40)];
        let s = Stats::from_raw(&raw(2026, d(2026, 1, 10), days, vec![]));
        assert_eq!(s.avg_per_day, 10.0);
    }

    #[test]
    fn past_year_average_uses_full_year() {
        let days = vec![day(d(2025, 3, 1), 365)];
        let s = Stats::from_raw(&raw(2025, d(2026, 12, 6), days, vec![]));
        assert_eq!(s.avg_per_day, 1.0);
    }

    #[test]
    fn past_year_grid_stops_at_dec_31() {
        let s = Stats::from_raw(&raw(2025, d(2026, 12, 6), vec![], vec![]));
        // 2025: Jan 1 is Wednesday (3), Dec 31 is Wednesday: 3 + 365 = 368 cells = 53 weeks.
        assert_eq!(s.grid.len(), 53);
        let last = s.grid[52];
        assert_eq!(last[3], 0);
        assert_eq!(last[4..], [255, 255, 255]);
    }

    #[test]
    fn language_percentages_sum_to_100() {
        let repos = vec![
            repo(&[("A", 700), ("B", 300), ("C", 100)]),
            repo(&[("D", 50), ("E", 40), ("F", 30), ("G", 20), ("A", 100)]),
        ];
        let s = Stats::from_raw(&raw(2026, d(2026, 6, 1), vec![], repos));
        assert_eq!(s.languages.len(), 5);
        assert_eq!(s.languages[0].name, "A");
        assert_eq!(s.languages[1].name, "B");
        let sum: f32 = s.languages.iter().map(|l| l.pct).sum();
        assert!((sum - 100.0).abs() < 0.01, "sum {sum}");
        assert!(s.languages.windows(2).all(|w| w[0].pct >= w[1].pct));
    }

    #[test]
    fn fewer_than_five_languages() {
        let repos = vec![repo(&[("Rust", 90), ("Go", 10)])];
        let s = Stats::from_raw(&raw(2026, d(2026, 6, 1), vec![], repos));
        assert_eq!(s.languages.len(), 2);
        assert!((s.languages[0].pct - 90.0).abs() < 0.01);
    }

    #[test]
    fn aggregation_keeps_first_language_colour() {
        let c = |s: &str| Some(s.to_string());
        let repos = vec![
            Repo { stars: 0, languages: vec![("Rust".into(), 50, None), ("C".into(), 10, c("#555555"))] },
            Repo { stars: 0, languages: vec![("Rust".into(), 50, c("#dea584")), ("C".into(), 10, c("#000000"))] },
            Repo { stars: 0, languages: vec![("Rust".into(), 5, c("#ffffff")), ("Text".into(), 1, None)] },
        ];
        let s = Stats::from_raw(&raw(2026, d(2026, 6, 1), vec![], repos));
        let col = |n: &str| s.languages.iter().find(|l| l.name == n).unwrap().color.clone();
        assert_eq!(col("Rust"), c("#dea584"), "first non-null wins");
        assert_eq!(col("C"), c("#555555"));
        assert_eq!(col("Text"), None);
    }

    #[test]
    fn language_fill_validates() {
        let l = |c: Option<&str>| Lang { name: "X".into(), pct: 1.0, color: c.map(String::from) };
        assert_eq!(l(Some("#3178c6")).fill(), "#3178c6");
        assert_eq!(l(Some("#F05138")).fill(), "#F05138");
        assert_eq!(l(Some("#abc")).fill(), "#abc");
        for bad in [None, Some(""), Some("#"), Some("3178c6"), Some("#3178c"), Some("#3178c6ff"), Some("#ggg"), Some("red"), Some("#abc\"/>")] {
            assert_eq!(l(bad).fill(), LANG_FALLBACK, "{bad:?}");
        }
    }

    #[test]
    fn old_json_without_language_colour_loads() {
        let l: Lang = serde_json::from_str(r#"{"name":"Rust","pct":30.0}"#).unwrap();
        assert_eq!(l.color, None);
        assert_eq!(l.fill(), LANG_FALLBACK);
    }

    #[test]
    fn display_name_and_grid() {
        let mut r = raw(2026, d(2026, 1, 8), vec![Day { date: d(2026, 1, 1), count: 1, level: 3 }], vec![]);
        r.name = Some("Ada Lovelace".into());
        let s = Stats::from_raw(&r);
        assert_eq!(s.display_name, "Ada");
        // 2026-01-01 is a Thursday (index 4 with Sunday first).
        assert_eq!(s.grid[0][..4], [255, 255, 255, 255]);
        assert_eq!(s.grid[0][4], 3);
        assert_eq!(s.grid[0][5], 0);
        // Jan 8 is a Thursday: cells after it in the last week are outside.
        assert_eq!(s.grid.len(), 2);
        assert_eq!(s.grid[1][4], 0);
        assert_eq!(s.grid[1][5], 255);
    }

    #[test]
    fn stats_json_roundtrip() {
        let days = vec![day(d(2026, 2, 3), 7)];
        let repos = vec![repo(&[("Rust", 90), ("Go", 10)])];
        let s = Stats::from_raw(&raw(2026, d(2026, 6, 1), days, repos));
        let path = std::env::temp_dir().join(format!("commit-reel-stats-{}.json", std::process::id()));
        s.save(&path).unwrap();
        let loaded = Stats::load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(loaded, s);
        assert_eq!(loaded.avatar, vec![1, 2, 3]);
    }

    #[test]
    fn power_tiers() {
        assert_eq!(power_tier(99), "Warming Up");
        assert_eq!(power_tier(100), "Shipping");
        assert_eq!(power_tier(499), "Shipping");
        assert_eq!(power_tier(500), "Grinder");
        assert_eq!(power_tier(2000), "Machine");
        assert_eq!(power_tier(5000), "Supernova");
    }

    #[test]
    fn fixtures_load() {
        for f in ["sample", "empty", "extreme"] {
            let s = Stats::load(format!("fixtures/{f}.json")).unwrap_or_else(|e| panic!("{f}: {e:#}"));
            assert!(!s.grid.is_empty(), "{f}");
        }
        let s = Stats::load("fixtures/sample.json").unwrap();
        assert_eq!(s.commits, 10717);
        assert_eq!(s.streak.days, 73);
        assert_eq!(s.languages.len(), 5);
        assert!(s.avatar.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
