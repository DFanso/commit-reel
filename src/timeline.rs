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

    pub fn duration(self) -> f32 {
        match self {
            Slide::Year => 4.5,
            Slide::Intro => 6.0,
            Slide::Summary => 10.0,
            _ => 12.6,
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
    fn slide_boundaries() {
        assert_eq!(at(0.0).slide, Slide::Year);
        assert_eq!(at(4.5).slide, Slide::Intro);
        assert_eq!(at(10.49).slide, Slide::Intro);
        assert_eq!(at(10.5).slide, Slide::Streak);
        assert_eq!(at(total() - 0.01).slide, Slide::Summary);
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
        assert_eq!(at(total() - 10.0 + 0.1).transition.unwrap().0, Slide::Languages);
    }

    #[test]
    fn at_clamps_out_of_range() {
        assert_eq!(at(-5.0).slide, Slide::Year);
        assert_eq!(at(total() + 10.0).slide, Slide::Summary);
        assert_eq!(at(total() + 10.0).index, Slide::ALL.len() - 1);
    }

    #[test]
    fn progress_and_index() {
        let st = at(10.5 + 12.6 / 2.0);
        assert_eq!(st.slide, Slide::Streak);
        assert_eq!(st.index, 2);
        assert!((st.progress - 0.5).abs() < 1e-3, "progress = {}", st.progress);
    }
}
