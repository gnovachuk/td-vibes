//! Ambient one-off effects for the Neon District: the nexus scan pulse and
//! the rare glitch shimmer.
//!
//! Scan pulse (`Scenery::ScanPulse`): every few seconds a thin cyan ring
//! sweeps out from the nexus across the whole board and fades — the city
//! keeping watch over its heart. The ring is a procedurally generated
//! annulus texture (sprites dodge the alpha-blended-mesh bug, and tint to
//! exact palette colors like `CircleTexture` does).
//!
//! Glitch (`Scenery::Glitch`): once in a while, one or two board-wide
//! magenta shimmer bands blink across the screen for a fraction of a second
//! — the holo-grid hiccuping. Deliberately rare and faint.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::palette;
use crate::gameplay::level::{Level, LevelEntity, Rng, Scenery};

/// The pulse rides above the ground but below towers and enemies.
const PULSE_Z: f32 = 2.6;
/// Seconds between scan pulses.
const PULSE_EVERY: f32 = 7.0;
/// Seconds one pulse takes to cross the board and fade.
const PULSE_LIFE: f32 = 2.6;

/// Glitch bands sit above everything in the world, below the UI.
const GLITCH_Z: f32 = 8.5;
/// Mean seconds between glitch moments (randomized widely).
const GLITCH_EVERY: f32 = 11.0;
const GLITCH_LIFE: f32 = 0.14;

/// A white annulus texture; tint and size it via `Sprite`.
#[derive(Resource)]
struct RingTexture(Handle<Image>);

#[derive(Component)]
struct ScanRing {
    timer: Timer,
    /// Radius at full fade, sized to swallow the whole board.
    max_radius: f32,
}

#[derive(Component)]
struct GlitchBand {
    timer: Timer,
}

/// Countdown clocks; ticking only while the level declares the effect.
#[derive(Resource, Default)]
struct FxClocks {
    pulse: f32,
    glitch: f32,
}

pub struct NeonFxPlugin;

impl Plugin for NeonFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FxClocks>()
            .add_systems(PreStartup, create_ring_texture)
            .add_systems(
                Update,
                (run_scan_pulse, run_glitch).run_if(in_state(GameState::Playing)),
            );
    }
}

fn create_ring_texture(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(RingTexture(images.add(ring_image())));
}

/// A one-pixel-soft annulus: outer edge at the sprite rim, ~7% thick.
fn ring_image() -> Image {
    const SIZE: u32 = 256;
    let center = SIZE as f32 / 2.0;
    let outer = center - 1.0;
    let inner = outer * 0.93;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 + 0.5 - center;
            let dy = y as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha =
                (outer - dist + 0.5).clamp(0.0, 1.0) * (dist - inner + 0.5).clamp(0.0, 1.0);
            let i = ((y * SIZE + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn run_scan_pulse(
    mut commands: Commands,
    time: Res<Time>,
    ring: Res<RingTexture>,
    level: Res<Level>,
    mut clocks: ResMut<FxClocks>,
    mut rings: Query<(Entity, &mut ScanRing, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut scan, mut transform, mut sprite) in &mut rings {
        if scan.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = scan.timer.fraction();
        // Ease out: fast off the nexus, slowing as it reaches the rim.
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        let radius = 20.0 + eased * scan.max_radius;
        sprite.custom_size = Some(Vec2::splat(radius * 2.0));
        sprite.color = sprite.color.with_alpha(0.30 * (1.0 - t));
        transform.translation.z = PULSE_Z;
    }

    if !level.def.scenery.iter().any(|s| matches!(s, Scenery::ScanPulse)) {
        return;
    }
    clocks.pulse -= time.delta_secs();
    if clocks.pulse > 0.0 {
        return;
    }
    clocks.pulse = PULSE_EVERY;
    let board = grid::board_size();
    commands.spawn((
        ScanRing {
            timer: Timer::from_seconds(PULSE_LIFE, TimerMode::Once),
            max_radius: board.length() / 2.0,
        },
        LevelEntity,
        Sprite {
            image: ring.0.clone(),
            color: palette::neon_cyan().with_alpha(0.30),
            custom_size: Some(Vec2::splat(40.0)),
            ..default()
        },
        Transform::from_translation(level.nexus_position().extend(PULSE_Z)),
    ));
}

fn run_glitch(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    mut clocks: ResMut<FxClocks>,
    mut bands: Query<(Entity, &mut GlitchBand, &mut Sprite)>,
) {
    for (entity, mut band, mut sprite) in &mut bands {
        if band.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        // A hard blink-out halfway through reads more "digital" than a fade.
        let visible = band.timer.fraction() < 0.5;
        sprite.color = sprite.color.with_alpha(if visible { 0.07 } else { 0.035 });
    }

    if !level.def.scenery.iter().any(|s| matches!(s, Scenery::Glitch)) {
        return;
    }
    clocks.glitch -= time.delta_secs();
    if clocks.glitch > 0.0 {
        return;
    }
    let mut rng = Rng::from_time();
    clocks.glitch = GLITCH_EVERY * rng.range(0.5, 1.8);
    let board = grid::board_size();
    let bands_now = 1 + (rng.next_f32() * 2.0) as u32;
    for _ in 0..bands_now {
        let y = rng.range(-board.y / 2.0, board.y / 2.0);
        let height = rng.range(3.0, 9.0);
        commands.spawn((
            GlitchBand {
                timer: Timer::from_seconds(GLITCH_LIFE, TimerMode::Once),
            },
            LevelEntity,
            Sprite::from_color(
                palette::neon_magenta().with_alpha(0.07),
                Vec2::new(board.x + 40.0, height),
            ),
            Transform::from_xyz(rng.range(-8.0, 8.0), y, GLITCH_Z),
        ));
    }
}
