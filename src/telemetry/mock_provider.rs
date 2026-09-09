//! Deterministic mock telemetry provider for unit and integration testing.

use std::collections::VecDeque;

use crate::error::TelemetryError;

use super::{SystemSnapshot, TelemetryProvider};

/// Scripted [`TelemetryProvider`] returning preconfigured snapshots in FIFO order.
#[derive(Debug, Default)]
pub struct MockTelemetryProvider {
    queue: VecDeque<Result<SystemSnapshot, TelemetryError>>,
}

impl MockTelemetryProvider {
    /// Creates a provider seeded with a sequence of snapshots.
    #[must_use]
    pub fn new(snapshots: Vec<SystemSnapshot>) -> Self {
        Self {
            queue: snapshots.into_iter().map(Ok).collect(),
        }
    }

    /// Creates a provider seeded with explicit `Result` items (allowing error injection).
    #[must_use]
    pub fn with_results(results: Vec<Result<SystemSnapshot, TelemetryError>>) -> Self {
        Self {
            queue: results.into(),
        }
    }

    /// Appends another snapshot to the back of the queue.
    pub fn push_snapshot(&mut self, snapshot: SystemSnapshot) {
        self.queue.push_back(Ok(snapshot));
    }

    /// Returns the number of remaining scripted samples.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.queue.len()
    }
}

impl TelemetryProvider for MockTelemetryProvider {
    fn sample(&mut self) -> Result<SystemSnapshot, TelemetryError> {
        self.queue
            .pop_front()
            .unwrap_or(Err(TelemetryError::NoMoreSamples))
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn empty_snapshot(cpu: f32) -> SystemSnapshot {
        SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: cpu,
            total_memory_bytes: 16 * 1024 * 1024 * 1024,
            used_memory_bytes: 8 * 1024 * 1024 * 1024,
            total_swap_bytes: 4 * 1024 * 1024 * 1024,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "test-host".to_string(),
            os_version: "Windows 11".to_string(),
            groups: Vec::new(),
            processes: Vec::new(),
        }
    }

    #[test]
    fn yields_scripted_snapshots_then_errors() {
        let mut provider =
            MockTelemetryProvider::new(vec![empty_snapshot(12.5), empty_snapshot(45.0)]);
        assert_eq!(provider.remaining(), 2);

        let first = provider.sample();
        assert!(first.is_ok());
        if let Ok(snap) = first {
            assert!((snap.total_cpu_pct - 12.5).abs() < f32::EPSILON);
        }

        let second = provider.sample();
        assert!(second.is_ok());

        let exhausted = provider.sample();
        assert!(matches!(exhausted, Err(TelemetryError::NoMoreSamples)));
    }
}
