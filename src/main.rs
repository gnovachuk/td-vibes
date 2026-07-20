use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};

mod core;
#[cfg(feature = "dev")]
mod dev;
mod gameplay;
mod meta;
mod ui;

use crate::core::palette;

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Tower Defense".into(),
                resolution: (1280, 720).into(),
                resizable: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(palette::background()))
        // Engine-side infrastructure and meta progression.
        .add_plugins((
            core::textures::TexturesPlugin,
            core::audio::AudioPlugin,
            core::camera::CameraPlugin,
            core::camera_shake::CameraShakePlugin,
            core::game_state::GameStatePlugin,
            core::cursor::CursorPlugin,
            core::theme::ThemePlugin,
            meta::save::SavePlugin,
        ))
        // Cosmetic scenery: shader water/ice, grass, trees, snowfall, and
        // the Neon District's canals, billboards, rain, signs, and FX.
        .add_plugins((
            gameplay::scenery::grass::GrassPlugin,
            gameplay::scenery::water::WaterPlugin,
            gameplay::scenery::ice::IcePlugin,
            gameplay::scenery::snow::SnowPlugin,
            gameplay::scenery::trees::TreesPlugin,
            gameplay::scenery::canal::CanalPlugin,
            gameplay::scenery::holo::HoloPlugin,
            gameplay::scenery::rain::RainPlugin,
            gameplay::scenery::signs::SignsPlugin,
            gameplay::scenery::neonfx::NeonFxPlugin,
        ))
        // Gameplay: the simulation, no UI.
        .add_plugins((
            gameplay::run::RunPlugin,
            gameplay::level::LevelPlugin,
            gameplay::music::MusicPlugin,
            gameplay::economy::EconomyPlugin,
            gameplay::tower::TowerPlugin,
            gameplay::enemy::EnemyPlugin,
            gameplay::nexus::NexusPlugin,
            gameplay::waves::WavesPlugin,
            gameplay::projectile::ProjectilePlugin,
            gameplay::coins::CoinsPlugin,
            gameplay::cannon::CannonPlugin,
            gameplay::selection::SelectionPlugin,
            gameplay::shadows::ShadowsPlugin,
            gameplay::range_overlay::RangeOverlayPlugin,
        ))
        // UI: screens, HUD, and in-world menus.
        .add_plugins((
            ui::widgets::WidgetsPlugin,
            ui::hud::HudPlugin,
            ui::screens::main_menu::MainMenuPlugin,
            ui::screens::save_select::SaveSelectPlugin,
            ui::screens::level_select::LevelSelectPlugin,
            ui::screens::pause::PauseScreenPlugin,
            ui::screens::end::EndScreenPlugin,
            ui::screens::skill_screen::SkillScreenPlugin,
            ui::radial_menu::RadialMenuPlugin,
            ui::upgrade_panel::UpgradePanelPlugin,
        ))
        .add_systems(Update, toggle_fullscreen);

    #[cfg(feature = "dev")]
    app.add_plugins(dev::DevToolsPlugin);

    app.run();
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
