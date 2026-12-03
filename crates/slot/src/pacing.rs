use std::time::{Duration, Instant};

pub const UI_PERIOD: Duration = Duration::from_nanos(16_666_667);

#[derive(Clone, Copy, Debug)]
pub struct FrameClock {
    pub period: Duration,
    pub fallback_frames: u64,
}

impl Default for FrameClock {
    fn default() -> Self {
        Self {
            period: UI_PERIOD,
            fallback_frames: 0,
        }
    }
}

pub(crate) fn native_period(fps: f64) -> Duration {
    if fps.is_finite() && fps > 0.0 {
        Duration::try_from_secs_f64(1.0 / fps)
            .ok()
            .filter(|period| !period.is_zero() && period.as_nanos() <= u128::from(u64::MAX))
            .unwrap_or(UI_PERIOD)
    } else {
        UI_PERIOD
    }
}

/// Native game deadlines do not follow swap returns. At most two frames may be
/// committed before one presentation, compensating a slightly slower panel.
pub struct FramePacer {
    clock: FrameClock,
    next: Instant,
    pub dropped: u64,
}

impl FramePacer {
    pub fn new(now: Instant) -> Self {
        Self {
            clock: FrameClock::default(),
            next: now,
            dropped: 0,
        }
    }

    fn sync(&mut self, clock: FrameClock, now: Instant) -> bool {
        let fallback = clock.fallback_frames != self.clock.fallback_frames;
        if fallback {
            // Recover immediately: sleeping another native period would let the
            // fallback worker win again, leaving the frontend chasing it forever.
            self.next = now;
        } else if clock.period != self.clock.period {
            self.next = now;
        }
        self.clock = clock;
        fallback
    }

    pub fn deadline(&mut self, clock: FrameClock, now: Instant) -> Instant {
        self.sync(clock, now);
        self.next
    }

    pub fn due(&mut self, clock: FrameClock, now: Instant) -> u32 {
        self.sync(clock, now);
        let Some(late) = now.checked_duration_since(self.next) else {
            return 0;
        };
        let debt = late.as_nanos() / clock.period.as_nanos();
        if debt > 2 {
            self.dropped += debt as u64;
            self.next = now;
            1
        } else {
            (debt as u32 + 1).min(2)
        }
    }

    /// A fallback frame acknowledges an arriving tick itself. Rebase instead of
    /// also paying the frontend's old debt for frames already run autonomously.
    pub fn stepped(&mut self, clock: FrameClock, now: Instant) -> bool {
        if self.sync(clock, now) {
            self.next = now + clock.period;
            return false;
        }
        self.next += clock.period;
        true
    }
}

const PRESENT_MARGIN: Duration = Duration::from_micros(1500);
const PRESENT_WORK_WINDOW: usize = 32;
/// No display flips faster than this, so a learned period under it is noise.
const PRESENT_PERIOD_MIN: Duration = Duration::from_micros(16_000);

/// Paces presents at the display's refresh on a screen whose swap cannot
/// report its vsync — the H700's fbdev, where a swap only blocks when it
/// misses the flip. The plan wakes early enough that the frame's work and
/// swap finish just before the next expected flip, and the true refresh
/// period is learned from the swaps that blocked on one. KMS reports real
/// vblanks and paces from those instead.
pub struct PresentPacer {
    period: Duration,
    work: Duration,
    works: [Duration; PRESENT_WORK_WINDOW],
    next: usize,
    last_return: Option<Instant>,
}

impl PresentPacer {
    pub fn new() -> Self {
        Self {
            period: Duration::from_micros(16_760),
            work: Duration::from_millis(4),
            works: [Duration::from_millis(4); PRESENT_WORK_WINDOW],
            next: 0,
            last_return: None,
        }
    }

    /// When to wake so the frame in front of us swaps on the next flip. The
    /// anchor is the last swap's return; without one there is nothing to pace
    /// from and the frame goes out at once.
    pub fn plan(&self, now: Instant) -> Option<Instant> {
        let delay = self.period.saturating_sub(self.work + PRESENT_MARGIN);
        self.last_return
            .map(|last| last + delay)
            .filter(|at| *at > now)
    }

    /// A swap came back. `work` is the time the frame took before the swap;
    /// `blocked` says the swap waited on the display. Returns whether the
    /// present missed its flip by more than half a period.
    pub fn swapped(&mut self, work: Duration, blocked: bool) -> bool {
        self.swapped_at(Instant::now(), work, blocked)
    }

    /// The same, timed from a caller-supplied moment, so tests can be exact.
    pub fn swapped_at(&mut self, now: Instant, work: Duration, blocked: bool) -> bool {
        let seen = self.last_return.map(|last| now - last);
        let mut missed = false;
        if let Some(seen) = seen {
            missed = seen > self.period.mul_f64(1.5);
            if blocked
                && seen >= Duration::from_millis(12)
                && seen < Duration::from_millis(22)
                && seen < self.period
            {
                // Learn only ever faster. Letting the period drift upward is
                // what once walked it onto a ~21.7 ms alias of the refresh
                // and locked the presents into a 46/s stammer; a slower
                // guess only wakes late, and the next blocked swap pulls it
                // back to the true flip.
                self.period = self.period.mul_f64(0.95) + seen.mul_f64(0.05);
                self.period = self.period.max(PRESENT_PERIOD_MIN);
            }
        }
        self.works[self.next] = work;
        self.next = (self.next + 1) % PRESENT_WORK_WINDOW;
        self.work = self.works.iter().copied().max().unwrap_or(work);
        self.last_return = Some(now);
        missed
    }
}

const FLIP_WATCH_WINDOW: u32 = 40;
const FLIP_WATCH_LONGS: u32 = 20;
const FLIP_WATCH_WARMUP: u32 = 90;
const FLIP_WATCH_MASK: u64 = (1 << FLIP_WATCH_WINDOW) - 1;

/// Watches for the alias lock. One swap blocking well past a flip is nothing
/// — a heavy frame misses flips too — but the swaps blocking long over a
/// window of forty holding half of them means the plan has locked onto a
/// slower alias of the refresh: the alternating lock holds barely every
/// other swap long, so a run of consecutive long ones never builds. The
/// watch first watches warmup swaps without counting, for a plan just
/// re-anchored blocks on its way back to the flips and must not wake the
/// watch against itself.
pub struct FlipWatch {
    window: u64,
    longs: u32,
    warmup: u32,
}

impl FlipWatch {
    pub fn new() -> Self {
        Self {
            window: 0,
            longs: 0,
            warmup: FLIP_WATCH_WARMUP,
        }
    }

    /// `long` says this swap blocked well past a flip. Returns whether the
    /// window holds enough long swaps to be the alias lock.
    pub fn swapped(&mut self, long: bool) -> bool {
        if self.warmup > 0 {
            self.warmup -= 1;
            self.window = (self.window << 1) & FLIP_WATCH_MASK;
            return false;
        }
        let leaving = (self.window >> (FLIP_WATCH_WINDOW - 1)) & 1;
        self.window = ((self.window << 1) | long as u64) & FLIP_WATCH_MASK;
        self.longs = self.longs + long as u32 - leaving as u32;
        self.longs >= FLIP_WATCH_LONGS
    }
}

impl Default for FlipWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for PresentPacer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_plan_wakes_before_the_next_flip() {
        let start = Instant::now();
        let mut pacer = PresentPacer::new();
        assert_eq!(pacer.plan(start), None, "no swap yet, nothing to pace from");
        pacer.swapped(Duration::from_millis(3), false);
        let now = Instant::now();
        let at = pacer.plan(now).expect("pace from the last swap");
        let delay = at - now;
        // A 16.76 ms guess less the 4 ms work estimate and the margin.
        assert!(delay > Duration::from_millis(10), "{delay:?}");
        assert!(delay < Duration::from_millis(13), "{delay:?}");
    }

    #[test]
    fn present_plan_passes_when_the_wake_has_already_gone() {
        let mut pacer = PresentPacer::new();
        pacer.swapped(Duration::from_millis(4), false);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(
            pacer.plan(Instant::now()),
            None,
            "late already, show the frame at once"
        );
    }

    #[test]
    fn blocked_swaps_learn_the_display_period() {
        let mut pacer = PresentPacer::new();
        let mut at = Instant::now();
        pacer.swapped_at(at, Duration::from_millis(4), false);
        // Each swap blocked on a real ~16.6 ms flip; the blend picks it up.
        for _ in 0..24 {
            at += Duration::from_micros(16_600);
            pacer.swapped_at(at, Duration::from_millis(4), true);
        }
        assert!(
            pacer.period < Duration::from_micros(16_760),
            "{:?}",
            pacer.period
        );
        let planned = pacer.plan(at).expect("pace from the last swap");
        let delay = planned - at;
        // About 16.6 ms less the 4 ms work estimate and the margin.
        assert!(delay > Duration::from_millis(10), "{delay:?}");
        assert!(delay < Duration::from_millis(13), "{delay:?}");
    }

    #[test]
    fn learning_never_walks_the_period_onto_a_slower_alias() {
        let mut pacer = PresentPacer::new();
        let mut at = Instant::now();
        pacer.swapped_at(at, Duration::from_millis(4), false);
        // The alias lock's signature: blocked swaps a third past the flip,
        // over and over. The period must not chase them.
        for _ in 0..40 {
            at += Duration::from_micros(21_700);
            pacer.swapped_at(at, Duration::from_millis(4), true);
        }
        assert!(
            pacer.period <= Duration::from_micros(16_760),
            "{:?}",
            pacer.period
        );
    }

    #[test]
    fn learning_stops_at_the_display_floor() {
        let mut pacer = PresentPacer::new();
        let mut at = Instant::now();
        pacer.swapped_at(at, Duration::from_millis(4), false);
        for _ in 0..200 {
            at += Duration::from_millis(12);
            pacer.swapped_at(at, Duration::from_millis(4), true);
        }
        assert!(pacer.period >= PRESENT_PERIOD_MIN, "{:?}", pacer.period);
    }

    #[test]
    fn a_window_half_of_long_swaps_fires_the_flip_watch() {
        let mut watch = FlipWatch::new();
        for _ in 0..FLIP_WATCH_WARMUP {
            watch.swapped(true);
            watch.swapped(false);
        }
        for _ in 0..FLIP_WATCH_WINDOW {
            watch.swapped(true);
            watch.swapped(false);
        }
        assert!(
            watch.swapped(true),
            "every other swap long is the alternating alias lock"
        );
    }

    #[test]
    fn all_long_swaps_fire_the_flip_watch_within_the_window() {
        let mut watch = FlipWatch::new();
        for _ in 0..FLIP_WATCH_WARMUP {
            watch.swapped(true);
        }
        for _ in 0..FLIP_WATCH_LONGS - 1 {
            assert!(!watch.swapped(true));
        }
        assert!(
            watch.swapped(true),
            "the lock cannot hold longer than the window fills"
        );
    }

    #[test]
    fn isolated_long_swaps_never_wake_the_flip_watch() {
        let mut watch = FlipWatch::new();
        for _ in 0..400 {
            watch.swapped(true);
            for _ in 0..7 {
                watch.swapped(false);
            }
        }
        assert!(
            watch.longs < FLIP_WATCH_LONGS / 2,
            "a healthy window stays near empty: {} longs",
            watch.longs
        );
    }

    #[test]
    fn the_warmup_keeps_a_reanchor_from_waking_the_watch() {
        let mut watch = FlipWatch::new();
        for _ in 0..FLIP_WATCH_WARMUP {
            assert!(!watch.swapped(true), "warmup swaps never count");
        }
        for _ in 0..FLIP_WATCH_LONGS - 1 {
            assert!(!watch.swapped(true));
        }
        assert!(watch.swapped(true), "counting begins once the warmup ends");
    }

    #[test]
    fn a_long_gap_reports_a_missed_flip() {
        let mut pacer = PresentPacer::new();
        pacer.swapped(Duration::from_millis(4), false);
        std::thread::sleep(Duration::from_millis(40));
        assert!(
            pacer.swapped(Duration::from_millis(4), false),
            "over one and a half periods since the last swap"
        );
    }

    #[test]
    fn invalid_core_rates_fall_back_to_ui_rate() {
        for fps in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-20, 1e30] {
            assert_eq!(native_period(fps), UI_PERIOD);
        }
        assert_eq!(native_period(50.0), Duration::from_millis(20));
    }

    fn simulate(panel_hz: f64) -> (u64, u64, u64) {
        let start = Instant::now();
        let mut now = start;
        let clock = FrameClock {
            period: native_period(59.7275),
            ..FrameClock::default()
        };
        let mut pacer = FramePacer::new(start);
        let panel = Duration::from_secs_f64(1.0 / panel_hz);
        let mut committed = 0;
        let mut presented = 0;
        while now < start + Duration::from_secs(60) {
            now = now.max(pacer.deadline(clock, now));
            let due = pacer.due(clock, now);
            for _ in 0..due {
                committed += 1;
                now += Duration::from_millis(2);
                assert!(pacer.stepped(clock, now));
            }
            if due > 0 {
                presented += 1;
                now += Duration::from_millis(1);
                let scans = (now - start).as_nanos() / panel.as_nanos() + 1;
                now = start + panel * scans as u32;
            }
        }
        (committed, presented, pacer.dropped)
    }

    #[test]
    fn actual_steps_stay_native_at_slow_60_and_120_hz_swaps() {
        for hz in [59.56, 60.0, 120.15] {
            let (committed, presented, dropped) = simulate(hz);
            assert!(
                (committed as f64 - 60.0 * 59.7275).abs() <= 2.0,
                "{hz}: {committed}"
            );
            assert_eq!(dropped, 0, "{hz}: ordinary panel drift lost game time");
            assert!(presented <= committed);
            if hz < 59.7275 {
                assert!(
                    presented < committed,
                    "slow scanout did not skip a presentation"
                );
            }
        }
    }

    #[test]
    fn long_stalls_rebase_but_minor_debt_gets_two_steps() {
        let start = Instant::now();
        let clock = FrameClock::default();
        let mut pacer = FramePacer::new(start);
        assert_eq!(pacer.due(clock, start + clock.period), 2);
        let later = start + Duration::from_secs(2);
        assert_eq!(pacer.due(clock, later), 1);
        assert!(pacer.dropped > 100);
        pacer.stepped(clock, later);
        assert_eq!(pacer.due(clock, later), 0);
    }

    #[test]
    fn changing_between_ui_and_native_period_resets_the_phase() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(start);
        let native = FrameClock {
            period: native_period(50.0),
            ..FrameClock::default()
        };
        let resumed = start + Duration::from_secs(20);
        assert_eq!(pacer.due(native, resumed), 1);
        assert!(pacer.stepped(native, resumed));
        assert_eq!(pacer.due(native, resumed), 0);
        let menu = resumed + Duration::from_millis(5);
        assert_eq!(pacer.due(FrameClock::default(), menu), 1);
        assert_eq!(pacer.dropped, 0, "a mode change was treated as game debt");
    }

    #[test]
    fn fallback_recovery_does_not_replay_its_already_committed_frames() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(start);
        let clock = FrameClock {
            fallback_frames: 12,
            ..FrameClock::default()
        };
        let recovered = start + Duration::from_millis(200);
        assert_eq!(pacer.deadline(clock, recovered), recovered);
        assert_eq!(pacer.due(clock, recovered), 1);
        assert!(!pacer.stepped(
            FrameClock {
                fallback_frames: 13,
                ..clock
            },
            recovered
        ));
        assert_eq!(
            pacer.due(
                FrameClock {
                    fallback_frames: 13,
                    ..clock
                },
                recovered
            ),
            0
        );
        assert_eq!(
            pacer.due(
                FrameClock {
                    fallback_frames: 13,
                    ..clock
                },
                recovered + clock.period
            ),
            1
        );
    }
}
