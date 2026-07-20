//! Which levels have been completed, gating what the level selector offers.
//!
//! Deliberately plain data (no entity handles, no statics); loaded from and
//! saved to disk by `save.rs`.

use bevy::prelude::*;

use crate::gameplay::level::LEVELS;

#[derive(Resource)]
pub struct Progress {
    /// `completed[i]` is true once the level at index `i` has been beaten.
    pub completed: Vec<bool>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            completed: vec![false; LEVELS.len()],
        }
    }
}

impl Progress {
    /// A level is playable if it is the first one or its predecessor is beaten.
    pub fn is_unlocked(&self, index: usize) -> bool {
        index == 0 || self.completed.get(index - 1).copied().unwrap_or(false)
    }

    pub fn mark_completed(&mut self, index: usize) {
        if let Some(slot) = self.completed.get_mut(index) {
            *slot = true;
        }
    }

    /// Whether any level has ever been beaten on this save.
    pub fn any_completed(&self) -> bool {
        self.completed.iter().any(|done| *done)
    }
}
