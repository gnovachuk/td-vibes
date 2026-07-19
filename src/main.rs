use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};

mod audio;
mod camera_shake;
mod cannon;
mod coins;
mod cursor;
mod economy;
mod enemy;
mod game_state;
mod grass;
mod grid;
mod level;
mod menu;
mod nexus;
mod palette;
mod progress;
mod projectile;
mod radial_menu;
mod range_overlay;
mod save;
mod selection;
mod skill_screen;
mod skills;
mod textures;
mod theme;
mod tower;
mod ui;
mod water;
mod waves;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Tower Defense".into(),
                resolution: (1280, 720).into(),
                resizable: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(palette::background()))
        .add_plugins((
            textures::TexturesPlugin,
            audio::AudioPlugin,
            camera_shake::CameraShakePlugin,
            game_state::GameStatePlugin,
            save::SavePlugin,
            grid::GridPlugin,
            level::LevelPlugin,
            grass::GrassPlugin,
            water::WaterPlugin,
            economy::EconomyPlugin,
            tower::TowerPlugin,
            enemy::EnemyPlugin,
            nexus::NexusPlugin,
            waves::WavesPlugin,
            projectile::ProjectilePlugin,
        ))
        .add_plugins((
            menu::MenuPlugin,
            skill_screen::SkillScreenPlugin,
            cannon::CannonPlugin,
            coins::CoinsPlugin,
            cursor::CursorPlugin,
            selection::SelectionPlugin,
            radial_menu::RadialMenuPlugin,
            range_overlay::RangeOverlayPlugin,
            ui::UiPlugin,
            theme::ThemePlugin,
        ))
        .add_systems(Startup, spawn_camera)
        .add_systems(Update, toggle_fullscreen)
        .run();
}

fn spawn_camera(mut commands: Commands) {
    // Always show at least the designed 1280x720 board area, whatever the
    // window or monitor resolution; extra space letterboxes with background.
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 1280.0,
                min_height: 720.0,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
}

/// F11 (or Cmd/Ctrl+F) toggles borderless fullscreen.
fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut windows: Query<&mut Window>) {
    let combo = (keys.pressed(KeyCode::SuperLeft)
        || keys.pressed(KeyCode::SuperRight)
        || keys.pressed(KeyCode::ControlLeft)
        || keys.pressed(KeyCode::ControlRight))
        && keys.just_pressed(KeyCode::KeyF);
    if !keys.just_pressed(KeyCode::F11) && !combo {
        return;
    }
    for mut window in &mut windows {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}
