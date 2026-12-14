use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasteStackMode {
    Fifo,
    Lifo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasteStackSnapshot {
    pub enabled: bool,
    pub mode: PasteStackMode,
    pub clip_ids: Vec<i64>,
}

pub struct PasteStack {
    pub enabled: bool,
    pub mode: PasteStackMode,
    pub queue: VecDeque<i64>,
}

impl Default for PasteStack {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: PasteStackMode::Fifo,
            queue: VecDeque::new(),
        }
    }
}

impl PasteStack {
    pub fn push(&mut self, clip_id: i64) {
        self.queue.push_back(clip_id);
    }

    pub fn pop_next(&mut self) -> Option<i64> {
        match self.mode {
            PasteStackMode::Fifo => self.queue.pop_front(),
            PasteStackMode::Lifo => self.queue.pop_back(),
        }
    }

    pub fn remove(&mut self, clip_id: i64) {
        if let Some(pos) = self.queue.iter().position(|&id| id == clip_id) {
            self.queue.remove(pos);
        }
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    pub fn snapshot(&self) -> PasteStackSnapshot {
        PasteStackSnapshot {
            enabled: self.enabled,
            mode: self.mode,
            clip_ids: self.queue.iter().copied().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fifo_and_lifo() {
        let mut stack = PasteStack::default();
        stack.push(1);
        stack.push(2);
        stack.push(3);

        assert_eq!(stack.pop_next(), Some(1));
        stack.mode = PasteStackMode::Lifo;
        assert_eq!(stack.pop_next(), Some(3));
        assert_eq!(stack.pop_next(), Some(2));
        assert_eq!(stack.pop_next(), None);
    }

    #[test]
    fn test_remove_and_clear() {
        let mut stack = PasteStack::default();
        stack.push(10);
        stack.push(20);
        stack.push(30);
        stack.remove(20);
        assert_eq!(stack.snapshot().clip_ids, vec![10, 30]);
        stack.clear();
        assert!(stack.snapshot().clip_ids.is_empty());
    }
}
