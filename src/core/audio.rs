//! Sound effects and music playback.
//!
//! Gameplay systems write [`PlaySound`] messages; a single playback system
//! drains them once per frame. That drain is the choke point for coalescing,
//! cooldowns, voice caps, and pitch variance — so frequent events (coin
//! bursts, multi-tower fire) stay cheap and don't stack into a wall of noise.
//!
//! Music is request-driven: something game-side (see `gameplay::music`) sets
//! the [`MusicRequest`] resource and this module makes reality match — one
//! looping track at a time, swapped only when the request changes. Core
//! stays ignorant of levels and waves.
//!
//! Replace the WAV files under `assets/sounds/` with your own clips; paths are
//! fixed by [`SoundKind::path`].

use bevy::audio::Volume;
use bevy::prelude::*;

const MAX_SFX_VOICES: usize = 16;
const PITCH_VARIANCE: f32 = 0.08;

/// One-shot SFX kinds that gameplay can request.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum SoundKind {
    TowerFire = 0,
    /// The Tesla Coil's electric zap — its own voice, not the shared fire clip.
    TeslaZap,
    /// The Frost Spire's critical hit: an enemy flash-freezing solid.
    Freeze,
    ProjectileImpact,
    EnemyDeath,
    CoinPickup,
    TowerPlace,
    Upgrade,
    NexusHit,
}

const SOUND_KIND_COUNT: usize = 9;

impl SoundKind {
    const ALL: [SoundKind; SOUND_KIND_COUNT] = [
        SoundKind::TowerFire,
        SoundKind::TeslaZap,
        SoundKind::Freeze,
        SoundKind::ProjectileImpact,
        SoundKind::EnemyDeath,
        SoundKind::CoinPickup,
        SoundKind::TowerPlace,
        SoundKind::Upgrade,
        SoundKind::NexusHit,
    ];

    fn path(self) -> &'static str {
        match self {
            SoundKind::TowerFire => "sounds/tower_fire.wav",
            SoundKind::TeslaZap => "sounds/tesla_zap.wav",
            SoundKind::Freeze => "sounds/freeze.wav",
            SoundKind::ProjectileImpact => "sounds/projectile_impact.wav",
            SoundKind::EnemyDeath => "sounds/enemy_death.wav",
            SoundKind::CoinPickup => "sounds/coin_pickup.wav",
            SoundKind::TowerPlace => "sounds/tower_place.wav",
            SoundKind::Upgrade => "sounds/upgrade.wav",
            SoundKind::NexusHit => "sounds/nexus_hit.wav",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    /// Minimum seconds between starts of this kind (after coalescing).
    fn cooldown(self) -> f32 {
        match self {
            SoundKind::TowerFire => 0.06,
            SoundKind::TeslaZap => 0.06,
            SoundKind::Freeze => 0.1,
            SoundKind::ProjectileImpact => 0.05,
            SoundKind::EnemyDeath => 0.08,
            SoundKind::CoinPickup => 0.04,
            SoundKind::TowerPlace => 0.0,
            SoundKind::Upgrade => 0.0,
            SoundKind::NexusHit => 0.0,
        }
    }

    fn volume(self) -> Volume {
        match self {
            SoundKind::TowerFire => Volume::Linear(0.35),
            SoundKind::TeslaZap => Volume::Linear(0.4),
            SoundKind::Freeze => Volume::Linear(0.5),
            SoundKind::ProjectileImpact => Volume::Linear(0.4),
            SoundKind::EnemyDeath => Volume::Linear(0.45),
            SoundKind::CoinPickup => Volume::Linear(0.3),
            SoundKind::TowerPlace => Volume::Linear(0.5),
            SoundKind::Upgrade => Volume::Linear(0.5),
            SoundKind::NexusHit => Volume::Linear(0.7),
        }
    }
}

/// Request a sound effect. Many writers; one reader in [`play_sounds`].
#[derive(Message, Clone, Copy, Debug)]
pub struct PlaySound(pub SoundKind);

/// Preloaded handles — playing never touches the asset server.
#[derive(Resource)]
struct SoundAssets {
    sfx: [Handle<AudioSource>; SOUND_KIND_COUNT],
}

impl FromWorld for SoundAssets {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        let sfx = SoundKind::ALL.map(|kind| server.load(kind.path()));
        Self { sfx }
    }
}

/// What should be looping right now. Menus are silent, runs play the default
/// ambient loop or the level's own soundtrack (see `gameplay::music`).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum MusicRequest {
    #[default]
    Silence,
    /// The asset path of a looping track, e.g. `"sounds/ambient.wav"`.
    Track(&'static str),
}

/// Cooldown clocks keyed by [`SoundKind`].
#[derive(Resource)]
struct SoundGate {
    last_played: [f32; SOUND_KIND_COUNT],
}

impl Default for SoundGate {
    fn default() -> Self {
        Self {
            last_played: [f32::NEG_INFINITY; SOUND_KIND_COUNT],
        }
    }
}

#[derive(Component)]
struct SfxVoice;

/// The one looping music entity, tagged with the request it satisfies.
#[derive(Component)]
struct Music(MusicRequest);

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySound>()
            .init_resource::<SoundAssets>()
            .init_resource::<SoundGate>()
            .init_resource::<MusicRequest>()
            // After Update writers so same-frame requests play this frame.
            .add_systems(PostUpdate, (apply_music_request, play_sounds));
    }
}

/// Makes playback match [`MusicRequest`]: despawns the current loop and
/// starts the requested one whenever they disagree. Loading through the
/// asset server on a swap is fine — track changes are rare.
fn apply_music_request(
    mut commands: Commands,
    request: Res<MusicRequest>,
    server: Res<AssetServer>,
    playing: Query<(Entity, &Music)>,
) {
    if playing.iter().any(|(_, music)| music.0 == *request) {
        return;
    }
    for (entity, _) in &playing {
        commands.entity(entity).despawn();
    }
    if let MusicRequest::Track(path) = *request {
        commands.spawn((
            Music(*request),
            AudioPlayer::new(server.load(path)),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.22)),
        ));
    }
}

fn play_sounds(
    mut commands: Commands,
    mut reader: MessageReader<PlaySound>,
    mut gate: ResMut<SoundGate>,
    time: Res<Time>,
    assets: Res<SoundAssets>,
    voices: Query<(), With<SfxVoice>>,
) {
    // Per-kind frame coalescing: many CoinPickup writes → one start.
    let mut requested = [false; SOUND_KIND_COUNT];
    for PlaySound(kind) in reader.read() {
        requested[kind.index()] = true;
    }

    let now = time.elapsed_secs();
    let mut voice_count = voices.iter().count();

    for kind in SoundKind::ALL {
        if !requested[kind.index()] {
            continue;
        }
        if voice_count >= MAX_SFX_VOICES {
            break;
        }
        let last = gate.last_played[kind.index()];
        if now - last < kind.cooldown() {
            continue;
        }

        // Light pitch variance so repeated clips don't sound robotic.
        let seed = now * 17.3 + kind.index() as f32 * 5.1;
        let pitch = 1.0 + seed.sin() * PITCH_VARIANCE;

        commands.spawn((
            SfxVoice,
            AudioPlayer::new(assets.sfx[kind.index()].clone()),
            PlaybackSettings::DESPAWN
                .with_volume(kind.volume())
                .with_speed(pitch),
        ));
        gate.last_played[kind.index()] = now;
        voice_count += 1;
    }
}
