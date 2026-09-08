//! Fixed-capacity circular history buffer for telemetry trends.

use std::collections::VecDeque;

/// Generic fixed-capacity circular buffer retaining the most recent `N` items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingBuffer<T> {
    items: VecDeque<T>,
    capacity: usize,
}

impl<T> RingBuffer<T> {
    /// Creates a new [`RingBuffer`] with the given maximum capacity.
    ///
    /// A capacity of `0` is clamped to `1` to preserve valid ring semantics.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            items: VecDeque::with_capacity(cap),
            capacity: cap,
        }
    }

    /// Pushes a new item, evicting the oldest item if at capacity.
    pub fn push(&mut self, value: T) {
        if self.items.len() == self.capacity {
            self.items.pop_front();
        }
        self.items.push_back(value);
    }

    /// Returns an iterator over stored items from oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    /// Returns the most recently pushed item, if any.
    #[must_use]
    pub fn latest(&self) -> Option<&T> {
        self.items.back()
    }

    /// Returns the number of items currently stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the buffer contains no items.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the configured maximum capacity.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Removes all items from the buffer.
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl RingBuffer<f32> {
    /// Computes the arithmetic mean of stored `f32` values, or `0.0` if empty.
    #[must_use]
    pub fn average(&self) -> f32 {
        if self.items.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.items.iter().copied().sum();
        sum / self.items.len() as f32
    }
}

impl RingBuffer<f64> {
    /// Computes the arithmetic mean of stored `f64` values, or `0.0` if empty.
    #[must_use]
    pub fn average(&self) -> f64 {
        if self.items.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.items.iter().copied().sum();
        sum / self.items.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_evicts_oldest_and_computes_average() {
        let mut buf: RingBuffer<f32> = RingBuffer::new(3);
        assert!(buf.is_empty());
        assert_eq!(buf.average(), 0.0_f32);

        buf.push(10.0_f32);
        buf.push(20.0_f32);
        buf.push(30.0_f32);
        assert_eq!(buf.len(), 3);
        assert_eq!(buf.latest(), Some(&30.0));
        assert!((buf.average() - 20.0).abs() < f32::EPSILON);

        buf.push(40.0_f32);
        let collected: Vec<f32> = buf.iter().copied().collect();
        assert_eq!(collected, vec![20.0, 30.0, 40.0]);
        assert!((buf.average() - 30.0).abs() < f32::EPSILON);
    }
}
