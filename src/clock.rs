pub const FIXED_STEP: f64 = 0.005;

#[derive(Default)]
pub struct Clock {
    remainder: f64,
    steps: u64,
}

impl Clock {
    pub fn advance(&mut self, frame_time: f64) -> usize {
        // Retain fractional steps while bounding catch-up work after a stall.
        self.remainder += frame_time.clamp(0.0, 0.25);
        let steps = (self.remainder / FIXED_STEP).floor() as usize;
        self.remainder -= steps as f64 * FIXED_STEP;
        self.steps += steps as u64;
        steps
    }

    pub fn time(&self) -> f64 {
        self.steps as f64 * FIXED_STEP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_retains_fractional_steps() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(0.003), 0);
        assert_eq!(clock.advance(0.003), 1);
        assert!((clock.remainder - 0.001).abs() < 1e-12);
        assert_eq!(clock.time(), FIXED_STEP);
    }

    #[test]
    fn clock_tracks_time_at_120_fps() {
        let mut clock = Clock::default();
        for _ in 0..1200 {
            clock.advance(1.0 / 120.0);
        }
        assert!((clock.time() - 10.0).abs() < FIXED_STEP);
    }

    #[test]
    fn clock_bounds_stalls_and_ignores_negative_time() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(-1.0), 0);
        assert_eq!(clock.advance(10.0), 50);
        assert_eq!(clock.time(), 0.25);
    }
}
