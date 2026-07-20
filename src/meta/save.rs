//! Disk persistence for meta progression: level completion, skill points,
//! and unlocked skill nodes, in human-readable `save_1.ron` … `save_3.ron`
//! files next to the executable's working directory (alongside `assets/`).
//!
//! The game has three save slots; pressing Play on the main menu opens the
//! slot picker (`ui::screens::save_select`), which loads the chosen slot
//! into the `Progress` and `Skills` resources and records it in
//! [`ActiveSlot`]. From then on every change to either resource rewrites
//! that slot's file. Until a slot is chosen nothing is written, so browsing
//! menus can't touch a save. Deleting a file resets that slot.

use std::fs;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::gameplay::level::LEVELS;
use crate::meta::progress::Progress;
use crate::meta::skills::Skills;

pub const SLOT_COUNT: usize = 3;

/// Pre-slots saves lived in a single `save.ron`; it becomes slot 1.
const LEGACY_PATH: &str = "save.ron";

/// Which save slot this session plays on; `None` until the player picks one
/// from the slot screen, during which nothing is persisted.
#[derive(Resource, Default)]
pub struct ActiveSlot(pub Option<usize>);

#[derive(Serialize, Deserialize, Default)]
struct SaveData {
    completed: Vec<bool>,
    points: u32,
    unlocked: Vec<String>,
}

fn slot_path(slot: usize) -> String {
    format!("save_{}.ron", slot + 1)
}

fn read_slot(slot: usize) -> Option<SaveData> {
    let text = fs::read_to_string(slot_path(slot)).ok()?;
    ron::from_str(&text).ok()
}

/// What the slot picker shows for one slot.
pub struct SlotSummary {
    /// `None` for a fresh slot.
    pub progress: Option<(usize, u32)>,
}

/// Levels beaten and skill points banked, or `None` for a fresh slot.
pub fn summarize_slot(slot: usize) -> SlotSummary {
    SlotSummary {
        progress: read_slot(slot).map(|data| {
            let completed = data.completed.iter().filter(|done| **done).count();
            (completed, data.points)
        }),
    }
}

/// Deletes a slot's file, resetting it to a fresh slot. A missing file is
/// treated as success (the slot is already fresh).
pub fn delete_slot(slot: usize) {
    let path = slot_path(slot);
    match fs::remove_file(&path) {
        Ok(()) => info!("deleted save slot {}", slot + 1),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => warn!("failed to delete {path}: {error}"),
    }
}

/// Loads a slot (or defaults, for a fresh one) into the two live resources.
pub fn load_slot(slot: usize) -> (Progress, Skills) {
    let data = read_slot(slot).unwrap_or_default();
    let mut completed = data.completed;
    completed.resize(LEVELS.len(), false);
    (
        Progress { completed },
        Skills {
            points: data.points,
            unlocked: data.unlocked.into_iter().collect(),
        },
    )
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        // One-time migration: an old single-file save becomes slot 1.
        if fs::metadata(slot_path(0)).is_err()
            && let Ok(()) = fs::rename(LEGACY_PATH, slot_path(0))
        {
            info!("migrated {LEGACY_PATH} to {}", slot_path(0));
        }
        // Resources start blank; the slot picker fills them in.
        app.init_resource::<ActiveSlot>()
            .insert_resource(Progress::default())
            .insert_resource(Skills::default())
            // PostUpdate so a frame's award and purchase land in one write.
            .add_systems(PostUpdate, save_on_change);
    }
}

fn save_on_change(active: Res<ActiveSlot>, progress: Res<Progress>, skills: Res<Skills>) {
    let Some(slot) = active.0 else {
        return;
    };
    if !progress.is_changed() && !skills.is_changed() {
        return;
    }
    let mut unlocked: Vec<String> = skills.unlocked.iter().cloned().collect();
    unlocked.sort();
    let data = SaveData {
        completed: progress.completed.clone(),
        points: skills.points,
        unlocked,
    };
    let path = slot_path(slot);
    match ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()) {
        Ok(text) => {
            if let Err(error) = fs::write(&path, text) {
                warn!("failed to write {path}: {error}");
            }
        }
        Err(error) => warn!("failed to serialize save data: {error}"),
    }
}
