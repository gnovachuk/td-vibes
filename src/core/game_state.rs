//! The `GameState` state machine and the Escape pause toggle. Screen UI for
//! each state lives in `crate::ui::screens`; starting, restarting, and
//! exiting runs is handled by `crate::gameplay::run`.

use bevy::prelude::*;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    #[default]
    MainMenu,
    /// The save-slot picker (see `ui::screens::save_select`); Play lands here.
    SaveSelect,
    /// The skill-tree hub (see `ui::screens::skill_screen`); victories land here.
    Skills,
    LevelSelect,
    Playing,
    /// Escape during play. Gameplay systems all gate on `Playing`, so the
    /// whole simulation freezes while the pause overlay is up.
    Paused,
    GameOver,
    Victory,
}

pub struct GameStatePlugin;

impl Plugin for GameStatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>().add_systems(
            Update,
            toggle_pause
                .run_if(in_state(GameState::Playing).or_else(in_state(GameState::Paused))),
        );
    }
}

/// Escape toggles between `Playing` and `Paused`.
fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    next_state.set(match state.get() {
        GameState::Playing => GameState::Paused,
        _ => GameState::Playing,
    });
}
