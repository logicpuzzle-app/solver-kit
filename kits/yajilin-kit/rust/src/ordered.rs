use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// The hasher for the tables keyed by cell ids. The standard one is built to withstand
/// hostile keys and costs more than everything else a lookup here does. No result
/// depends on the order of a table, so the choice of hasher changes none.
#[derive(Clone, Copy, Default)]
pub struct IdHasher(u64);

impl IdHasher {
    fn add(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(word));
        }
    }
    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }
    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }
    fn write_i32(&mut self, value: i32) {
        self.add(value as u64);
    }
    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }
    fn write_i64(&mut self, value: i64) {
        self.add(value as u64);
    }
    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }
}

pub type IdMap<K, V> = HashMap<K, V, BuildHasherDefault<IdHasher>>;
pub type IdSet<K> = std::collections::HashSet<K, BuildHasherDefault<IdHasher>>;

#[derive(Clone, Debug, Default)]
pub struct OrderedSet {
    order: Vec<i64>,
    index: IdMap<i64, usize>,
}

impl OrderedSet {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert(&mut self, key: i64) -> bool {
        if self.index.contains_key(&key) {
            return false;
        }
        self.index.insert(key, self.order.len());
        self.order.push(key);
        true
    }
    pub fn contains(&self, key: i64) -> bool {
        self.index.contains_key(&key)
    }
    pub fn remove(&mut self, key: i64) -> bool {
        let Some(at) = self.index.remove(&key) else {
            return false;
        };
        self.order.remove(at);
        for i in at..self.order.len() {
            self.index.insert(self.order[i], i);
        }
        true
    }
    pub fn clear(&mut self) {
        self.order.clear();
        self.index.clear();
    }
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = i64> + '_ {
        self.order.iter().copied()
    }
}

#[derive(Clone, Debug)]
pub struct OrderedMap<V> {
    order: Vec<i64>,
    index: IdMap<i64, usize>,
    values: Vec<V>,
}

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            index: IdMap::default(),
            values: Vec::new(),
        }
    }
}

impl<V> OrderedMap<V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert(&mut self, key: i64, value: V) -> Option<V> {
        if let Some(&at) = self.index.get(&key) {
            return Some(std::mem::replace(&mut self.values[at], value));
        }
        self.index.insert(key, self.order.len());
        self.order.push(key);
        self.values.push(value);
        None
    }
    pub fn get(&self, key: i64) -> Option<&V> {
        self.index.get(&key).map(|&at| &self.values[at])
    }
    pub fn get_mut(&mut self, key: i64) -> Option<&mut V> {
        self.index.get(&key).copied().map(|at| &mut self.values[at])
    }
    pub fn contains_key(&self, key: i64) -> bool {
        self.index.contains_key(&key)
    }
    pub fn remove(&mut self, key: i64) -> Option<V> {
        let at = self.index.remove(&key)?;
        self.order.remove(at);
        let value = self.values.remove(at);
        for i in at..self.order.len() {
            self.index.insert(self.order[i], i);
        }
        Some(value)
    }
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (i64, &V)> {
        self.order.iter().copied().zip(self.values.iter())
    }
}
