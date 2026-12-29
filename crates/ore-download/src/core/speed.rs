//! Pure EWMA transfer throughput and ETA estimator.

/// Exponentially Weighted Moving Average (EWMA) byte-rate estimator.
#[derive(Debug, Clone)]
pub struct SpeedEstimator {
    alpha: f64,
    smoothed_bps: f64,
    initialized: bool,
}

impl Default for SpeedEstimator {
    fn default() -> Self {
        Self {
            alpha: 0.30,
            smoothed_bps: 0.0,
            initialized: false,
        }
    }
}

impl SpeedEstimator {
    /// Updates throughput using `delta_bytes` transferred over `elapsed_secs`.
    pub fn record(&mut self, delta_bytes: u64, elapsed_secs: f64) -> u64 {
        if elapsed_secs <= 0.0 {
            return self.current_bps();
        }
        let instant = (delta_bytes as f64) / elapsed_secs;
        if !self.initialized {
            self.smoothed_bps = instant;
            self.initialized = true;
        } else {
            self.smoothed_bps = self.alpha * instant + (1.0 - self.alpha) * self.smoothed_bps;
        }
        self.current_bps()
    }

    /// Returns the current smoothed speed in bytes per second.
    pub fn current_bps(&self) -> u64 {
        self.smoothed_bps.max(0.0).round() as u64
    }
}

/// Estimates remaining seconds given `downloaded`, `total`, and smoothed `speed_bps`.
pub fn estimate_eta_secs(downloaded: u64, total: u64, speed_bps: u64) -> Option<u64> {
    if total == 0 || downloaded >= total || speed_bps == 0 {
        return None;
    }
    let remaining = total.saturating_sub(downloaded);
    Some(remaining.div_ceil(speed_bps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ewma_speed_and_eta_behave_smoothly() {
        let mut est = SpeedEstimator::default();
        assert_eq!(est.record(1000, 0.5), 2000);
        let next = est.record(2000, 0.5); // instant = 4000 -> 0.3*4000 + 0.7*2000 = 2600
        assert_eq!(next, 2600);
        assert_eq!(estimate_eta_secs(2000, 12000, 2000), Some(5));
        assert_eq!(estimate_eta_secs(12000, 12000, 2000), None);
        assert_eq!(estimate_eta_secs(100, 1000, 0), None);
    }
}
