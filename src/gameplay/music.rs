//! Chooses what music should play, based on game state.
//!
//! Core's audio module just loops whatever [`MusicRequest`] names; this
//! system owns the *policy*: menus are silent, levels without a soundtrack
//! get the stock ambient loop, and a level with [`catalog::Music`] plays its
//! theme through the build-up waves and drops into the boss track the moment
//! the final wave is unleashed. Music keeps playing through pause and the
//! victory-delay so the handoff never stutters.

use bevy::prelude::*;

use crate::core::audio::MusicRequest;
use crate::core::game_state::GameState;
use crate::gameplay::level::Level;
use crate::gameplay::waves::{WaveConfig, WavePhase, WaveState};

const AMBIENT: &str = "sounds/ambient.wav";

pub struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, direct_music);
    }
}

fn direct_music(
    state: Res<State<GameState>>,
    level: Option<Res<Level>>,
    config: Option<Res<WaveConfig>>,
    waves: Option<Res<WaveState>>,
    mut request: ResMut<MusicRequest>,
) {
    let desired = match state.get() {
        GameState::Playing | GameState::Paused => in_run_track(level, config, waves),
        _ => MusicRequest::Silence,
    };
    // Only write on a real change so the audio side sees clean transitions.
    if *request != desired {
        *request = desired;
    }
}

fn in_run_track(
    level: Option<Res<Level>>,
    config: Option<Res<WaveConfig>>,
    waves: Option<Res<WaveState>>,
) -> MusicRequest {
    let Some(level) = level else {
        return MusicRequest::Silence;
    };
    let Some(music) = &level.def.music else {
        return MusicRequest::Track(AMBIENT);
    };
    // The boss track takes over when the final wave actually spawns (not
    // during its countdown — the calm before the storm stays calm).
    let boss_wave_out = config.zip(waves).is_some_and(|(config, waves)| {
        waves.wave_index == config.waves.len() - 1
            && !matches!(waves.phase, WavePhase::Countdown(_))
    });
    MusicRequest::Track(if boss_wave_out { music.boss } else { music.theme })
}
