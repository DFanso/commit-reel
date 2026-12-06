use chrono::{Datelike, NaiveDate};

/// GitHub login: 1-39 chars of ASCII alphanumerics and single interior hyphens.
pub fn login(s: &str) -> bool {
    if s.is_empty() || s.len() > 39 {
        return false;
    }
    let mut prev = '-';
    for c in s.chars() {
        if c == '-' {
            if prev == '-' {
                return false;
            }
        } else if !c.is_ascii_alphanumeric() {
            return false;
        }
        prev = c;
    }
    prev != '-'
}

pub fn music(s: &str) -> bool {
    matches!(s, "techno" | "acoustic" | "lofi" | "off")
}

/// January renders still target the previous (just-finished) year.
pub fn render_year(today: NaiveDate) -> i32 {
    if today.month() == 1 { today.year() - 1 } else { today.year() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn logins() {
        for ok in ["a", "DFanso", "a-b", "a1-2b", &"x".repeat(39)] { assert!(login(ok), "{ok}"); }
        for bad in ["", "-a", "a-", "a--b", "a_b", "a.b", "ünï", &"x".repeat(40), "../etc", "a b"] { assert!(!login(bad), "{bad}"); }
    }
    #[test] fn musics() { for m in ["techno","acoustic","lofi","off"] { assert!(music(m)); } for m in ["", "Techno", "/etc/passwd", "x.mp3"] { assert!(!music(m)); } }
    #[test] fn year_rule() {
        let d = |y, m, dd| chrono::NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(render_year(d(2027, 1, 31)), 2026);
        assert_eq!(render_year(d(2027, 2, 1)), 2027);
        assert_eq!(render_year(d(2026, 12, 6)), 2026);
    }
}
