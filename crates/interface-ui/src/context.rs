//! How full a chat's context is, worked out once for every interface: the percent, what
//! is left or over, where the chat compacts on its own, how large each part of the bar is
//! and how worried the colour should be. Plain arithmetic with no web view in it, so it is
//! tested on the host.

/// How full the open thread's context is, and what of it is the user's instructions and
/// memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    /// The tokens the next request carries.
    pub total: u64,
    /// The tokens the model's window holds for them.
    pub limit: u64,
    /// What each kind of content takes, largest first.
    pub categories: Vec<(String, u64)>,
    /// The system prompt's parts, by their first line.
    pub instructions: Vec<String>,
    /// The memory files the agent reads.
    pub memory: Vec<String>,
}

impl Context {
    /// The share of the limit in use, 0 to 100.
    pub fn percent(&self) -> u64 {
        percent(self.total, self.limit)
    }

    /// The numbers behind the display, with `compact_at` the percent at which the chat
    /// compacts on its own (none while that is off).
    pub fn gauge(&self, compact_at: Option<u64>) -> Gauge {
        Gauge::new(self.total, self.limit, compact_at)
    }

    /// Takes in a count of the tokens the open thread now holds and the window it is
    /// measured against, keeping what the last full report said of the parts. A new
    /// window (another model was chosen) shows at once; the parts are read again by
    /// whoever asks for a report.
    pub fn observe(slot: &mut Option<Context>, total: u64, limit: u64) {
        let context = slot.get_or_insert_default();
        context.total = total;
        context.limit = limit;
    }
}

/// `total` as a share of `limit`, rounded down and held to 0 to 100; 0 without a limit.
pub fn percent(total: u64, limit: u64) -> u64 {
    (total.saturating_mul(100))
        .checked_div(limit)
        .unwrap_or(0)
        .min(100)
}

/// How near the chat is to being compacted, or to the end of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Room to spare.
    Calm,
    /// Within a step of the auto-compact point (or of the window's end when it is off).
    Near,
    /// At or past the auto-compact point, or over the window.
    Full,
}

/// How many percentage points before the auto-compact point the colour turns.
const NEAR: u64 = 10;
/// Where the colours turn when the chat is not compacted on its own.
const NEAR_WITHOUT: u64 = 80;
const FULL_WITHOUT: u64 = 95;

/// What the context display says, from the tokens in use and the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub total: u64,
    pub limit: u64,
    /// The share used, 0 to 100.
    pub percent: u64,
    /// The window's tokens not yet used.
    pub free: u64,
    /// The tokens past the window; 0 while inside it.
    pub over: u64,
    /// The auto-compact point as a percent and in tokens, when it is on.
    pub compact: Option<(u64, u64)>,
    pub tone: Tone,
}

impl Gauge {
    pub fn new(total: u64, limit: u64, compact_at: Option<u64>) -> Self {
        let percent = percent(total, limit);
        let compact = compact_at.map(|at| {
            let at = at.min(100);
            (at, limit.saturating_mul(at) / 100)
        });
        let over = if limit > 0 {
            total.saturating_sub(limit)
        } else {
            0
        };
        let tone = match compact {
            _ if over > 0 => Tone::Full,
            Some((at, _)) if percent >= at => Tone::Full,
            Some((at, _)) if percent + NEAR >= at => Tone::Near,
            None if percent >= FULL_WITHOUT => Tone::Full,
            None if percent >= NEAR_WITHOUT => Tone::Near,
            _ => Tone::Calm,
        };
        Gauge {
            total,
            limit,
            percent,
            free: limit.saturating_sub(total),
            over,
            compact,
            tone,
        }
    }

    /// `count` tokens as a share of the window, 0 to 100 (0 without a window).
    pub fn share(&self, count: u64) -> f64 {
        if self.limit == 0 {
            return 0.0;
        }
        (count as f64 * 100.0 / self.limit as f64).clamp(0.0, 100.0)
    }

    /// The widths, in percent of the bar, of parts of `counts` tokens: their share of the
    /// window, drawn smaller together when they add up to more than the window so the bar
    /// never runs past its end.
    pub fn widths(&self, counts: &[u64]) -> Vec<f64> {
        let sum: u64 = counts.iter().sum();
        let scale = if sum > self.limit && sum > 0 {
            self.limit as f64 / sum as f64
        } else {
            1.0
        };
        counts
            .iter()
            .map(|count| self.share(*count) * scale)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(total: u64, limit: u64) -> Context {
        Context {
            total,
            limit,
            ..Context::default()
        }
    }

    #[test]
    fn percent_rounds_down_and_stops_at_100() {
        assert_eq!(context(0, 200_000).percent(), 0);
        assert_eq!(context(82_000, 200_000).percent(), 41);
        assert_eq!(context(199_999, 200_000).percent(), 99);
        assert_eq!(context(200_000, 200_000).percent(), 100);
        assert_eq!(context(250_000, 200_000).percent(), 100);
    }

    #[test]
    fn no_window_is_empty_not_a_division() {
        let gauge = Gauge::new(5_000, 0, Some(80));
        assert_eq!((gauge.percent, gauge.free, gauge.over), (0, 0, 0));
        assert_eq!(gauge.share(100), 0.0);
        assert_eq!(gauge.widths(&[10, 20]), vec![0.0, 0.0]);
        assert_eq!(gauge.tone, Tone::Calm);
        assert_eq!(percent(u64::MAX, 3), 100);
    }

    #[test]
    fn free_and_over_are_each_other_s_remainder() {
        let inside = Gauge::new(150_000, 200_000, None);
        assert_eq!((inside.free, inside.over), (50_000, 0));
        let past = Gauge::new(230_000, 200_000, None);
        assert_eq!((past.free, past.over, past.percent), (0, 30_000, 100));
    }

    #[test]
    fn the_compact_point_is_a_percent_and_its_tokens() {
        assert_eq!(
            Gauge::new(0, 200_000, Some(80)).compact,
            Some((80, 160_000))
        );
        assert_eq!(
            Gauge::new(0, 200_000, Some(250)).compact,
            Some((100, 200_000))
        );
        assert_eq!(Gauge::new(0, 200_000, None).compact, None);
    }

    #[test]
    fn the_tone_steps_at_the_compact_point() {
        let tone = |used, at| Gauge::new(used, 100_000, at).tone;
        assert_eq!(tone(0, Some(80)), Tone::Calm);
        assert_eq!(tone(69_000, Some(80)), Tone::Calm);
        assert_eq!(tone(70_000, Some(80)), Tone::Near);
        assert_eq!(tone(79_999, Some(80)), Tone::Near);
        assert_eq!(tone(80_000, Some(80)), Tone::Full);
        assert_eq!(tone(120_000, Some(80)), Tone::Full);
        // Without auto-compact the window's own end is what is watched.
        assert_eq!(tone(79_000, None), Tone::Calm);
        assert_eq!(tone(80_000, None), Tone::Near);
        assert_eq!(tone(95_000, None), Tone::Full);
        // Past the window is full whatever the compact point says.
        assert_eq!(tone(100_001, Some(100)), Tone::Full);
    }

    #[test]
    fn parts_fit_the_bar() {
        let gauge = Gauge::new(150_000, 200_000, None);
        assert_eq!(gauge.widths(&[100_000, 50_000]), vec![50.0, 25.0]);
        // Parts that add up to more than the window shrink together.
        let over = Gauge::new(300_000, 200_000, None);
        let widths = over.widths(&[200_000, 100_000]);
        assert!((widths.iter().sum::<f64>() - 100.0).abs() < 1e-9);
        assert_eq!(over.share(500_000), 100.0);
    }

    #[test]
    fn a_new_window_replaces_the_old_one_and_keeps_the_parts() {
        let mut slot = None;
        Context::observe(&mut slot, 40_000, 200_000);
        slot.as_mut().unwrap().categories = vec![("messages".into(), 30_000)];
        // The same chat on another model: a smaller window, the same tokens.
        Context::observe(&mut slot, 40_000, 100_000);
        let context = slot.unwrap();
        assert_eq!((context.percent(), context.limit), (40, 100_000));
        assert_eq!(context.categories.len(), 1);
    }

    #[test]
    fn a_thread_switch_starts_from_nothing() {
        // The page drops the old thread's report when another opens; the first count of
        // the new one then stands alone, with none of the old parts.
        let mut slot = Some(Context {
            categories: vec![("tools".into(), 9)],
            ..context(90_000, 100_000)
        });
        slot.take();
        Context::observe(&mut slot, 10_000, 100_000);
        let context = slot.unwrap();
        assert_eq!(context.percent(), 10);
        assert!(context.categories.is_empty());
    }
}
