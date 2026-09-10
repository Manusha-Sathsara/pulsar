//! User watchlist for pinning and tracking specific applications.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Stores pinned application names (normalized) for focused monitoring.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watchlist {
    pinned: BTreeSet<String>,
}

impl Watchlist {
    /// Creates an empty watchlist.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Normalizes an app name for consistent watchlist lookup.
    #[must_use]
    pub fn normalize(name: &str) -> String {
        let lower = name.trim().to_ascii_lowercase();
        lower
            .strip_suffix(".exe")
            .map_or(lower.clone(), ToString::to_string)
    }

    /// Adds an application name to the watchlist. Returns `true` if newly inserted.
    pub fn add(&mut self, name: &str) -> bool {
        let key = Self::normalize(name);
        if key.is_empty() {
            return false;
        }
        self.pinned.insert(key)
    }

    /// Removes an application name from the watchlist. Returns `true` if it was present.
    pub fn remove(&mut self, name: &str) -> bool {
        let key = Self::normalize(name);
        self.pinned.remove(&key)
    }

    /// Toggles an application name in the watchlist. Returns `true` if now pinned.
    pub fn toggle(&mut self, name: &str) -> bool {
        let key = Self::normalize(name);
        if key.is_empty() {
            return false;
        }
        if self.pinned.contains(&key) {
            self.pinned.remove(&key);
            false
        } else {
            self.pinned.insert(key);
            true
        }
    }

    /// Returns `true` if the application name is currently watchlisted.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        let key = Self::normalize(name);
        self.pinned.contains(&key)
    }

    /// Returns all pinned application names in sorted order.
    #[must_use]
    pub fn items(&self) -> Vec<String> {
        self.pinned.iter().cloned().collect()
    }

    /// Returns the number of watchlisted applications.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pinned.len()
    }

    /// Returns `true` if no applications are watchlisted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pinned.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_remove_toggle_and_contains_normalize_names() {
        let mut wl = Watchlist::new();
        assert!(wl.is_empty());

        assert!(wl.add("Chrome.exe"));
        assert!(!wl.add("chrome"));
        assert!(wl.contains("CHROME.EXE"));
        assert_eq!(wl.len(), 1);

        assert!(!wl.toggle("chrome"));
        assert!(!wl.contains("chrome"));
        assert!(wl.is_empty());

        assert!(wl.toggle("firefox.exe"));
        assert!(wl.contains("firefox"));
        assert!(wl.remove("Firefox"));
        assert!(wl.is_empty());
    }
}
