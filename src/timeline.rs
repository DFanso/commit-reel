//! Slide schedule for the reel: which slide is on screen at time `t`, and how far
//! through it we are, including the cross-fade into the next slide.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slide {
    Year,
    Intro,
    Streak,
    Commits,
    Month,
    Day,
    Stars,
    Languages,
    Summary,
}

pub const TRANSITION: f32 = 0.6;

/// Playback speed of the video relative to the slide timeline. The slides are timed
/// against the reference recording; the encoded reel plays them this much faster.
pub const SPEED: f32 = 1.6;

impl Slide {
    pub const ALL: [Slide; 9] = [
        Slide::Year,
        Slide::Intro,
        Slide::Streak,
        Slide::Commits,
        Slide::Month,
        Slide::Day,
        Slide::Stars,
        Slide::Languages,
        Slide::Summary,
    ];

    /// Seconds on screen. Taken from the reference recording's slide starts (year 3.2,
    /// intro 7.7, streak 13.6, commits 26.2, month 38.8, day 51.3, stars 63.9, languages
    /// 76.4, ad 88.9 (dropped), summary 99.6), so each slide's beats, which are measured
    /// from those starts, land where the recording has them. The summary holds 10.4 s,
    /// keeping the reel at 96.1 s.
    pub fn duration(self) -> f32 {
        match self {
            Slide::Year => 4.5,
            Slide::Intro => 5.9,
            Slide::Streak | Slide::Commits | Slide::Day => 12.6,
            Slide::Month | Slide::Stars | Slide::Languages => 12.5,
            Slide::Summary => 10.4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlideTime {
    pub slide: Slide,
    /// Seconds since the start of `slide`.
    pub local: f32,
    /// Index of `slide` within `Slide::ALL`.
    pub index: usize,
    /// 0..1 of the way through `slide`.
    pub progress: f32,
    /// Present during the first `TRANSITION` seconds of every slide except the first:
    /// the previous slide (the tile's origin) and the 0..1 progress of the transition.
    pub transition: Option<(Slide, f32)>,
}

pub fn total() -> f32 {
    Slide::ALL.iter().map(|s| s.duration()).sum()
}

/// Length of the encoded video in seconds: the timeline played at `SPEED`.
pub fn video_secs() -> f32 {
    total() / SPEED
}

/// Timeline time shown at `secs` into the encoded video.
pub fn at_video(secs: f32) -> f32 {
    secs * SPEED
}

pub fn at(t: f32) -> SlideTime {
    let total = total();
    // Keep t strictly inside [0, total) so the last instant of Summary is returned.
    let t = t.clamp(0.0, total - 1e-4);
    let last = Slide::ALL.len() - 1;

    let mut start = 0.0_f32;
    let mut index = last;
    for (i, s) in Slide::ALL.iter().enumerate() {
        let end = start + s.duration();
        if t < end || i == last {
            index = i;
            break;
        }
        start = end;
    }

    let slide = Slide::ALL[index];
    let dur = slide.duration();
    let local = (t - start).max(0.0);
    let progress = (local / dur).clamp(0.0, 1.0);

    let transition = (index > 0 && local < TRANSITION)
        .then(|| (Slide::ALL[index - 1], (local / TRANSITION).clamp(0.0, 1.0)));

    SlideTime {
        slide,
        local,
        index,
        progress,
        transition,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_duration() {
        assert!((total() - 96.1).abs() < 1e-3, "total = {}", total());
    }

    #[test]
    fn video_is_sped_up() {
        assert!((video_secs() - 96.1 / 1.6).abs() < 1e-3, "video = {}", video_secs());
        assert!((video_secs() - 60.0).abs() < 0.1);
        assert!((at_video(video_secs()) - total()).abs() < 1e-3);
    }

    #[test]
    fn slide_boundaries() {
        assert_eq!(at(0.0).slide, Slide::Year);
        assert_eq!(at(4.5).slide, Slide::Intro);
        assert_eq!(at(10.39).slide, Slide::Intro);
        assert_eq!(at(10.4).slide, Slide::Streak);
        assert_eq!(at(total() - 0.01).slide, Slide::Summary);
    }

    /// Slide starts follow the reference recording's (minus its 3.2 s loading screen, and
    /// minus the 10.7 s ad slide for the summary), so every beat lines up with it.
    #[test]
    fn starts_match_reference() {
        let reference: [f32; 9] = [3.2, 7.7, 13.6, 26.2, 38.8, 51.3, 63.9, 76.4, 99.6];
        let mut start = 0.0_f32;
        for (s, r) in Slide::ALL.iter().zip(reference) {
            let r = if *s == Slide::Summary { r - 3.2 - (99.6 - 88.9) } else { r - 3.2 };
            assert!((start - r).abs() < 1e-3, "{s:?} starts at {start}, reference {r}");
            start += s.duration();
        }
    }

    #[test]
    fn transition_window() {
        let (prev, p) = at(4.5 + 0.3).transition.expect("transition active");
        assert_eq!(prev, Slide::Year);
        assert!((p - 0.5).abs() < 0.01, "p = {p}");
        assert_eq!(at(0.1).transition, None);
        assert_eq!(at(4.4).transition, None);
        assert_eq!(at(4.5 + 0.7).transition, None);
        assert_eq!(at(total() - 0.1).transition, None);
        assert_eq!(at(total() - Slide::Summary.duration() + 0.1).transition.unwrap().0, Slide::Languages);
    }

    #[test]
    fn at_clamps_out_of_range() {
        assert_eq!(at(-5.0).slide, Slide::Year);
        assert_eq!(at(total() + 10.0).slide, Slide::Summary);
        assert_eq!(at(total() + 10.0).index, Slide::ALL.len() - 1);
    }

    #[test]
    fn progress_and_index() {
        let st = at(10.4 + 12.6 / 2.0);
        assert_eq!(st.slide, Slide::Streak);
        assert_eq!(st.index, 2);
        assert!((st.progress - 0.5).abs() < 1e-3, "progress = {}", st.progress);
    }
}
