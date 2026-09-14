//! System load tier classification with hysteresis to prevent boundary flicker.

use serde::{Deserialize, Serialize};

/// Gamified system load tier representing current resource intensity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum LoadTier {
    /// Quiet, low-utilization baseline (< 25% load).
    #[default]
    Zen,
    /// Healthy active workload (25%–50% load).
    Flow,
    /// Elevated sustained workload (50%–72% load).
    Charged,
    /// Heavy resource pressure (72%–88% load).
    Overdrive,
    /// Severe saturation (>= 88% load).
    Critical,
}

impl LoadTier {
    /// Returns a human-readable label for the tier.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Zen => "Zen",
            Self::Flow => "Flow",
            Self::Charged => "Charged",
            Self::Overdrive => "Overdrive",
            Self::Critical => "Critical",
        }
    }

    /// Maps a raw load percentage (`0.0..=100.0`) to a [`LoadTier`] without hysteresis.
    #[must_use]
    pub fn from_load_pct(load_pct: f32) -> Self {
        let pct = load_pct.clamp(0.0, 100.0);
        if pct < 25.0 {
            Self::Zen
        } else if pct < 50.0 {
            Self::Flow
        } else if pct < 72.0 {
            Self::Charged
        } else if pct < 88.0 {
            Self::Overdrive
        } else {
            Self::Critical
        }
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Zen => 0,
            Self::Flow => 1,
            Self::Charged => 2,
            Self::Overdrive => 3,
            Self::Critical => 4,
        }
    }

    const fn upper_threshold(self) -> f32 {
        match self {
            Self::Zen => 25.0,
            Self::Flow => 50.0,
            Self::Charged => 72.0,
            Self::Overdrive => 88.0,
            Self::Critical => 101.0,
        }
    }

    const fn lower_threshold(self) -> f32 {
        match self {
            Self::Zen => -1.0,
            Self::Flow => 25.0,
            Self::Charged => 50.0,
            Self::Overdrive => 72.0,
            Self::Critical => 88.0,
        }
    }
}

/// Tracks the active [`LoadTier`] using a hysteresis deadband to prevent rapid flickering.
#[derive(Debug, Clone)]
pub struct LoadTierTracker {
    current: LoadTier,
    hysteresis_margin: f32,
}

impl Default for LoadTierTracker {
    fn default() -> Self {
        Self::new(4.0)
    }
}

impl LoadTierTracker {
    /// Creates a new [`LoadTierTracker`] with the given deadband margin in percentage points.
    #[must_use]
    pub fn new(hysteresis_margin: f32) -> Self {
        Self {
            current: LoadTier::Zen,
            hysteresis_margin: hysteresis_margin.max(0.0),
        }
    }

    /// Returns the current [`LoadTier`].
    #[must_use]
    pub const fn current(&self) -> LoadTier {
        self.current
    }

    /// Updates the tracked tier from a composite load percentage (`0.0..=100.0`) and returns it.
    ///
    /// Stepping *down* to a calmer tier requires dropping at least `hysteresis_margin` below the
    /// boundary; stepping *up* triggers immediately once the threshold is crossed.
    pub fn update(&mut self, load_pct: f32) -> LoadTier {
        let pct = load_pct.clamp(0.0, 100.0);
        let candidate = LoadTier::from_load_pct(pct);

        if candidate.rank() > self.current.rank() {
            if pct >= self.current.upper_threshold() {
                self.current = candidate;
            }
        } else if candidate.rank() < self.current.rank() {
            // Require dropping cleanly below the lower boundary to avoid oscillating on noise.
            if pct < (self.current.lower_threshold() - self.hysteresis_margin) {
                self.current = candidate;
            }
        }

        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hysteresis_prevents_flicker_near_boundary() {
        let mut tracker = LoadTierTracker::new(4.0);
        assert_eq!(tracker.update(20.0), LoadTier::Zen);

        // Crosses 25% -> enters Flow.
        assert_eq!(tracker.update(26.0), LoadTier::Flow);

        // Dips slightly to 23% (within 4% deadband of 25%) -> stays Flow.
        assert_eq!(tracker.update(23.0), LoadTier::Flow);

        // Drops cleanly below 21% -> returns to Zen.
        assert_eq!(tracker.update(20.5), LoadTier::Zen);
    }
}
