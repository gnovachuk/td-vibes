//! Disk persistence for meta progression: level completion, skill points,
//! and unlocked skill nodes, in a human-readable `save.ron` next to the
//! executable's working directory (alongside `assets/`).
//!
//! The plugin loads (or defaults) the `Progress` and `Skills` resources at
//! startup and rewrites the file whenever either changes. Deleting the file
//! resets the save.

use std::fs;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::level::LEVELS;
use crate::progress::Progress;
use crate::skills::Skills;

const SAVE_PATH: &str = "save.ron";

#[derive(Serialize, Deserialize, Default)]
struct SaveData {
    completed: Vec<bool>,
    points: u32,
    unlocked: Vec<String>,
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let data = fs::read_to_string(SAVE_PATH)
            .ok()
            .and_then(|text| ron::from_str::<SaveData>(&text).ok())
            .unwrap_or_default();
        let mut completed = data.completed;
        completed.resize(LEVELS.len(), false);
        app.insert_resource(Progress { completed })
            .insert_resource(Skills {
                points: data.points,
                unlocked: data.unlocked.into_iter().collect(),
            })
            // PostUpdate so a frame's award and purchase land in one write.
            .add_systems(PostUpdate, save_on_change);
    }
}

fn save_on_change(progress: Res<Progress>, skills: Res<Skills>) {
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
    match ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()) {
        Ok(text) => {
            if let Err(error) = fs::write(SAVE_PATH, text) {
                warn!("failed to write {SAVE_PATH}: {error}");
            }
        }
        Err(error) => warn!("failed to serialize save data: {error}"),
    }
}
