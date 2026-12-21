//! Bounded LRU. Text layouts used to grow to 8192 COM objects.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

pub const TEXT_CACHE_CAP: usize = 512;

pub struct Lru<K, V> {
    cap: usize,
    map: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K: Clone + Eq + Hash, V> Lru<K, V> {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        if !self.map.contains_key(key) {
            return None;
        }
        self.touch(key);
        self.map.get(key)
    }

    pub fn insert(&mut self, key: K, value: V) {
        if self.map.contains_key(&key) {
            self.touch(&key);
            self.map.insert(key, value);
            return;
        }
        while self.map.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }

    fn touch(&mut self, key: &K) {
        if let Some(i) = self.order.iter().position(|k| k == key) {
            self.order.remove(i);
        }
        self.order.push_back(key.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cache_cap_is_512() {
        assert_eq!(TEXT_CACHE_CAP, 512);
    }

    #[test]
    fn insert_past_cap_evicts_oldest() {
        let mut l = Lru::new(2);
        l.insert(1, "a");
        l.insert(2, "b");
        l.insert(3, "c");
        assert_eq!(l.len(), 2);
        assert!(l.get(&1).is_none());
        assert_eq!(l.get(&2), Some(&"b"));
        assert_eq!(l.get(&3), Some(&"c"));
    }

    #[test]
    fn get_refreshes_recency() {
        let mut l = Lru::new(2);
        l.insert(1, "a");
        l.insert(2, "b");
        assert_eq!(l.get(&1), Some(&"a"));
        l.insert(3, "c");
        assert!(l.get(&2).is_none(), "2 should be the LRU victim");
        assert_eq!(l.get(&1), Some(&"a"));
        assert_eq!(l.get(&3), Some(&"c"));
    }
}
