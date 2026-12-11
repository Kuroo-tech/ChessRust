use chess_core::CompactMove;

use super::{MATE_THRESHOLD, ScoreBound, SearchError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Key {
    pub position: u64,
    pub history: u64,
    pub halfmoves: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Entry {
    pub key: Key,
    pub best: Option<CompactMove>,
    pub bound: ScoreBound,
    pub depth: u8,
    pub age: u8,
    score: i32,
}

impl Entry {
    pub fn new(
        key: Key,
        best: Option<CompactMove>,
        bound: ScoreBound,
        depth: u8,
        age: u8,
        score: i32,
        ply: u8,
    ) -> Self {
        // Store distance from the entry position, independent of the current root.
        let score = score + mate_sign(score) * i32::from(ply);
        Self {
            key,
            best,
            bound,
            depth,
            age,
            score,
        }
    }

    pub fn score(self, ply: u8) -> i32 {
        self.score - mate_sign(self.score) * i32::from(ply)
    }
}

fn mate_sign(score: i32) -> i32 {
    if score.abs() >= MATE_THRESHOLD {
        score.signum()
    } else {
        0
    }
}

pub(super) struct Table {
    slots: Vec<Option<Entry>>,
}

impl Table {
    pub fn new(bytes: usize) -> Result<Self, SearchError> {
        let count = bytes / size_of::<Option<Entry>>();
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(count)
            .map_err(|_| SearchError::Allocation)?;
        slots.resize(count, None);
        Ok(Self { slots })
    }

    pub fn bytes(&self) -> usize {
        self.slots.capacity() * size_of::<Option<Entry>>()
    }

    fn index(&self, key: Key) -> usize {
        ((key.position ^ key.history.rotate_left(19) ^ u64::from(key.halfmoves))
            % self.slots.len() as u64) as usize
    }

    pub fn get(&self, key: Key) -> Option<Entry> {
        if self.slots.is_empty() {
            return None;
        }
        self.slots[self.index(key)].filter(|entry| entry.key == key)
    }

    pub fn store(&mut self, entry: Entry) {
        if self.slots.is_empty() {
            return;
        }
        let index = self.index(entry.key);
        if self.slots[index].is_none_or(|old| {
            if old.key == entry.key {
                entry.depth > old.depth
                    || (entry.depth == old.depth
                        && (entry.bound == ScoreBound::Exact || old.bound != ScoreBound::Exact))
            } else {
                entry.depth >= old.depth || entry.age > old.age
            }
        }) {
            self.slots[index] = Some(entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_key_collision_replacement_and_mate_normalization() {
        let mut tt = Table::new(size_of::<Option<Entry>>()).unwrap();
        let a = Key {
            position: 45,
            history: 7,
            halfmoves: 9,
        };
        let b = Key { history: 8, ..a };
        let c = Key { halfmoves: 10, ..a };
        let mate = Entry::new(a, None, ScoreBound::Exact, 5, 1, 31_990, 6);
        tt.store(mate);
        assert_eq!(tt.get(a).unwrap().score(2), 31_994);
        assert_eq!(tt.get(b), None);
        assert_eq!(tt.get(c), None);
        tt.store(Entry::new(b, None, ScoreBound::Upper, 4, 1, 55, 4));
        assert_eq!(tt.get(a), Some(mate));
        tt.store(Entry::new(b, None, ScoreBound::Lower, 4, 2, 55, 4));
        assert_eq!(tt.get(a), None);
        assert_eq!(tt.get(b).unwrap().bound, ScoreBound::Lower);
        assert_eq!(tt.get(b).unwrap().score(11), 55);
        assert_eq!(
            Entry::new(c, None, ScoreBound::Exact, 3, 1, -31_990, 6).score(2),
            -31_994
        );
    }
}
