use bevy::prelude::*;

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
mod projectile;
mod radial_menu;
mod range_overlay;
mod selection;
mod textures;
mod tower;
mod ui;
mod waves;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Tower Defense".into(),
                resolution: (1280, 720).into(),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(palette::BACKGROUND))
        .add_plugins((
            textures::TexturesPlugin,
            game_state::GameStatePlugin,
            grid::GridPlugin,
            level::LevelPlugin,
            grass::GrassPlugin,
            economy::EconomyPlugin,
            tower::TowerPlugin,
            enemy::EnemyPlugin,
            nexus::NexusPlugin,
            waves::WavesPlugin,
            projectile::ProjectilePlugin,
        ))
        .add_plugins((
            menu::MenuPlugin,
            coins::CoinsPlugin,
            cursor::CursorPlugin,
            selection::SelectionPlugin,
            radial_menu::RadialMenuPlugin,
            range_overlay::RangeOverlayPlugin,
            ui::UiPlugin,
        ))
        .add_systems(Startup, spawn_camera)
        .run();
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}
